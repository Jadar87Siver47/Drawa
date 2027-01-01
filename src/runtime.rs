use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use bytemuck::{Pod, Zeroable};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use wgpu::naga::ShaderStage;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, Buffer, BufferDescriptor, BufferUsages,
    Color, ColorTargetState, ColorWrites, CommandEncoderDescriptor, CurrentSurfaceTexture, Device,
    DeviceDescriptor, Extent3d, FragmentState, Instance, LoadOp, MipmapFilterMode,
    MultisampleState, Origin3d, PipelineLayoutDescriptor, PresentMode, PrimitiveState, Queue,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor,
    Sampler, SamplerDescriptor, ShaderModule, ShaderModuleDescriptor, ShaderSource, ShaderStages,
    StoreOp, Surface, SurfaceColorSpace, SurfaceConfiguration, SurfaceTargetUnsafe,
    TexelCopyBufferLayout, TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor,
    TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
    VertexAttribute, VertexBufferLayout, VertexState, VertexStepMode,
};
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, Event, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::{CursorIcon, Fullscreen, Window, WindowBuilder};

use crate::shader::codegen::MAX_TEXTURES;

pub struct PostPass<'a> {
    pub name: &'a str,
    pub source: &'a str,
    pub textures: usize,
    pub values: &'a [[f32; 4]],
}

const VERTEX: &str = r#"
struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs(@builtin(vertex_index) index: u32) -> Out {
    let px = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
    var out: Out;
    out.position = vec4f(px[index], 0.0, 1.0);
    out.uv = vec2f((px[index].x + 1.0) * 0.5, (1.0 - px[index].y) * 0.5);
    return out;
}
"#;

const BLIT_FRAGMENT: &str = r#"
@group(0) @binding(0) var frame: texture_2d<f32>;
@group(0) @binding(1) var frame_sampler: sampler;

struct In {
    @location(0) uv: vec2f,
};

@fragment
fn fs(input: In) -> @location(0) vec4f {
    return textureSample(frame, frame_sampler, input.uv);
}
"#;

fn batch_shader(width: u32, height: u32) -> String {
    format!(
        r#"
struct Out {{
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
}};

@vertex
fn vs(
    @builtin(vertex_index) vertex: u32,
    @location(0) rect: vec4f,
    @location(1) color: vec4f,
) -> Out {{
    let corners = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    let point = rect.xy + corners[vertex] * rect.zw;
    let size = vec2f({:?}, {:?});
    var out: Out;
    out.position = vec4f(point.x / size.x * 2.0 - 1.0, point.y / size.y * 2.0 - 1.0, 0.0, 1.0);
    out.color = color;
    return out;
}}

@fragment
fn fs(input: Out) -> @location(0) vec4f {{
    return input.color;
}}
"#,
        width.max(1) as f32,
        height.max(1) as f32,
    )
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct RectInstance {
    pub rect: [f32; 4],
    pub color: [f32; 4],
}

pub const BATCH_CAPACITY: usize = 16384;

fn dirty_rects(
    uploaded: &[u8],
    pixels: &[u8],
    width: usize,
    height: usize,
    row_bytes: usize,
) -> Vec<(usize, usize, usize, usize)> {
    const TILE: usize = 32;
    let tiles_x = width.div_ceil(TILE);
    let tiles_y = height.div_ceil(TILE);
    let mut tiles = vec![None; tiles_x * tiles_y];
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    for ty in 0..tiles_y {
        let y0 = ty * TILE;
        let y1 = (y0 + TILE).min(height);
        if (y0..y1).all(|y| {
            let start = y * row_bytes;
            pixels[start..start + row_bytes] == uploaded[start..start + row_bytes]
        }) {
            continue;
        }
        for tx in 0..tiles_x {
            let x0 = tx * TILE;
            let x1 = (x0 + TILE).min(width);
            let b0 = x0 * 4;
            let b1 = x1 * 4;
            let dirty = (y0..y1).any(|y| {
                let start = y * row_bytes;
                pixels[start + b0..start + b1] != uploaded[start + b0..start + b1]
            });
            if dirty {
                tiles[ty * tiles_x + tx] = Some((x0, x1 - 1));
                min_x = min_x.min(x0);
                max_x = max_x.max(x1 - 1);
                min_y = min_y.min(y0);
                max_y = max_y.max(y1 - 1);
            }
        }
    }
    if max_x < min_x {
        return Vec::new();
    }
    let mut rects = Vec::new();
    let mut ty = 0;
    while ty < tiles_y {
        let mut tx = 0;
        while tx < tiles_x {
            let Some((x0, _)) = tiles[ty * tiles_x + tx] else {
                tx += 1;
                continue;
            };
            let mut tx_end = tx;
            while tx_end + 1 < tiles_x && tiles[ty * tiles_x + tx_end + 1].is_some() {
                tx_end += 1;
            }
            let rect_x1 = tiles[ty * tiles_x + tx_end].unwrap().1;
            let mut y_end = ty;
            while y_end + 1 < tiles_y
                && (tx..=tx_end).all(|column| tiles[(y_end + 1) * tiles_x + column].is_some())
            {
                y_end += 1;
            }
            rects.push((x0, ty * TILE, rect_x1, ((y_end + 1) * TILE).min(height) - 1));
            tx = tx_end + 1;
        }
        ty += 1;
    }
    if rects.len() > 8 {
        return vec![(min_x, min_y, max_x, max_y)];
    }
    rects
}

struct PostPipeline {
    source: String,
    pipeline: RenderPipeline,
    bind_groups: [BindGroup; 3],
    globals: Buffer,
    params: Buffer,
}

#[derive(Default)]
pub struct MouseState {
    pub dx: f64,
    pub dy: f64,
    pub x: f64,
    pub y: f64,
    pub button: Option<String>,
    pub pressed: HashSet<String>,
    pub held: HashSet<String>,
    pub wheel_x: f64,
    pub wheel_y: f64,
    pub last_key: Option<String>,
    pub text: String,
}

fn append_text(target: &mut String, text: &str) {
    target.extend(text.chars().filter(|character| !character.is_control()));
}

fn frame_scale(
    window_width: u32,
    window_height: u32,
    frame_width: u32,
    frame_height: u32,
) -> (f64, f64) {
    let scale_x = if window_width == 0 {
        1.0
    } else {
        frame_width as f64 / window_width as f64
    };
    let scale_y = if window_height == 0 {
        1.0
    } else {
        frame_height as f64 / window_height as f64
    };
    (scale_x, scale_y)
}

fn create_render_texture(
    device: &Device,
    label: &str,
    width: u32,
    height: u32,
    usage: TextureUsages,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage,
        view_formats: &[],
    })
}

fn create_blit_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    view: &TextureView,
    sampler: &Sampler,
) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("blit bind group"),
        layout,
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(view),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn create_batch_pipeline(
    device: &Device,
    layout: &wgpu::PipelineLayout,
    shader: &ShaderModule,
    format: TextureFormat,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("batch"),
        layout: Some(layout),
        vertex: VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: std::mem::size_of::<RectInstance>() as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &[
                    VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 0,
                        shader_location: 0,
                    },
                    VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 16,
                        shader_location: 1,
                    },
                ],
            })],
        },
        fragment: Some(FragmentState {
            module: shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            })],
        }),
        primitive: PrimitiveState::default(),
        depth_stencil: None,
        multisample: MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub fn cursor_name(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "default" | "arrow" => Some("default"),
        "crosshair" => Some("crosshair"),
        "pointer" | "hand" => Some("pointer"),
        "text" => Some("text"),
        "move" => Some("move"),
        "wait" => Some("wait"),
        "progress" => Some("progress"),
        "notallowed" | "not-allowed" => Some("notAllowed"),
        "grab" => Some("grab"),
        "grabbing" => Some("grabbing"),
        "none" => Some("none"),
        _ => None,
    }
}

fn cursor_icon(name: &str) -> Option<(CursorIcon, bool)> {
    Some(match name {
        "default" => (CursorIcon::Default, true),
        "crosshair" => (CursorIcon::Crosshair, true),
        "pointer" => (CursorIcon::Pointer, true),
        "text" => (CursorIcon::Text, true),
        "move" => (CursorIcon::Move, true),
        "wait" => (CursorIcon::Wait, true),
        "progress" => (CursorIcon::Progress, true),
        "notAllowed" => (CursorIcon::NotAllowed, true),
        "grab" => (CursorIcon::Grab, true),
        "grabbing" => (CursorIcon::Grabbing, true),
        "none" => (CursorIcon::Default, false),
        _ => return None,
    })
}

pub struct Runtime {
    window: Arc<Window>,
    surface: Surface<'static>,
    device: Device,
    queue: Queue,
    config: SurfaceConfiguration,
    frame: Texture,
    frame_view: TextureView,
    frame_width: u32,
    frame_height: u32,
    uploaded: Vec<u8>,
    upload_scratch: Vec<u8>,
    #[allow(dead_code)]
    post_a: Texture,
    post_a_view: TextureView,
    #[allow(dead_code)]
    post_b: Texture,
    post_b_view: TextureView,
    dummy_view: TextureView,
    nearest: Sampler,
    linear: Sampler,
    vertex: ShaderModule,
    blit_pipeline: RenderPipeline,
    blit_layout: BindGroupLayout,
    blit_bind_group: BindGroup,
    blit_post_bind_groups: [BindGroup; 2],
    batch_buffer: Buffer,
    batch_pipeline: RenderPipeline,
    batch_frame_pipeline: RenderPipeline,
    vsync_supported: bool,
    no_vsync_supported: bool,
    fallback_mode: PresentMode,
    post_layout: BindGroupLayout,
    post_pipelines: HashMap<String, PostPipeline>,
    closed: bool,
    event_loop: EventLoop<()>,
}

impl Runtime {
    pub fn new(width: u32, height: u32, title: &str) -> Result<Self, String> {
        let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
        let window = Arc::new(
            WindowBuilder::new()
                .with_title(title)
                .with_inner_size(PhysicalSize::new(width.max(1), height.max(1)))
                .build(&event_loop)
                .map_err(|e| e.to_string())?,
        );
        let instance = Instance::default();
        let raw_display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
        let raw_window = window.window_handle().map_err(|e| e.to_string())?.as_raw();
        let surface = unsafe {
            instance.create_surface_unsafe(SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(raw_display),
                raw_window_handle: raw_window,
            })
        }
        .map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| e.to_string())?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))
                .map_err(|e| e.to_string())?;
        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| format.is_srgb())
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| "no surface format".to_string())?;
        let vsync_supported = capabilities.present_modes.contains(&PresentMode::AutoVsync);
        let no_vsync_supported = capabilities
            .present_modes
            .contains(&PresentMode::AutoNoVsync);
        let fallback_mode = capabilities
            .present_modes
            .first()
            .copied()
            .ok_or_else(|| "no present mode".to_string())?;
        let size = window.inner_size();
        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            desired_maximum_frame_latency: 2,
            present_mode: if vsync_supported {
                PresentMode::AutoVsync
            } else {
                fallback_mode
            },
            alpha_mode: capabilities
                .alpha_modes
                .first()
                .copied()
                .ok_or_else(|| "no alpha mode".to_string())?,
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let frame_width = width.max(1);
        let frame_height = height.max(1);
        let frame = device.create_texture(&TextureDescriptor {
            label: Some("draw frame"),
            size: Extent3d {
                width: frame_width,
                height: frame_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST
                | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let frame_view = frame.create_view(&TextureViewDescriptor::default());
        let create_post_texture = |label: &str| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width: frame_width,
                    height: frame_height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        let post_a = create_post_texture("post a");
        let post_a_view = post_a.create_view(&TextureViewDescriptor::default());
        let post_b = create_post_texture("post b");
        let post_b_view = post_b.create_view(&TextureViewDescriptor::default());
        let dummy = device.create_texture(&TextureDescriptor {
            label: Some("post dummy"),
            size: Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &dummy,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &[0u8; 4],
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let dummy_view = dummy.create_view(&TextureViewDescriptor::default());
        let nearest = device.create_sampler(&SamplerDescriptor {
            label: Some("nearest"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let linear = device.create_sampler(&SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });

        let vertex = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("fullscreen vertex"),
            source: ShaderSource::Wgsl(VERTEX.into()),
        });
        let blit_fragment = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("blit fragment"),
            source: ShaderSource::Wgsl(BLIT_FRAGMENT.into()),
        });
        let blit_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("blit layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let blit_pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("blit pipeline layout"),
            bind_group_layouts: &[Some(&blit_layout)],
            immediate_size: 0,
        });
        let blit_pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("blit"),
            layout: Some(&blit_pipeline_layout),
            vertex: VertexState {
                module: &vertex,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(FragmentState {
                module: &blit_fragment,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let blit_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("blit bind group"),
            layout: &blit_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&frame_view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&nearest),
                },
            ],
        });
        let blit_post_bind_groups = [&post_a_view, &post_b_view].map(|view| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("post blit bind group"),
                layout: &blit_layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(view),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&nearest),
                    },
                ],
            })
        });
        let batch_shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("batch shader"),
            source: ShaderSource::Wgsl(batch_shader(frame_width, frame_height).into()),
        });
        let batch_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("batch pipeline layout"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let create_batch_pipeline = |format: TextureFormat| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("batch"),
                layout: Some(&batch_layout),
                vertex: VertexState {
                    module: &batch_shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(VertexBufferLayout {
                        array_stride: std::mem::size_of::<RectInstance>() as u64,
                        step_mode: VertexStepMode::Instance,
                        attributes: &[
                            VertexAttribute {
                                format: wgpu::VertexFormat::Float32x4,
                                offset: 0,
                                shader_location: 0,
                            },
                            VertexAttribute {
                                format: wgpu::VertexFormat::Float32x4,
                                offset: 16,
                                shader_location: 1,
                            },
                        ],
                    })],
                },
                fragment: Some(FragmentState {
                    module: &batch_shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                primitive: PrimitiveState::default(),
                depth_stencil: None,
                multisample: MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let batch_pipeline = create_batch_pipeline(format);
        let batch_frame_pipeline = create_batch_pipeline(TextureFormat::Rgba8Unorm);
        let batch_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("batch buffer"),
            size: (BATCH_CAPACITY * std::mem::size_of::<RectInstance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let post_layout = post_layout(&device);

        Ok(Self {
            event_loop,
            window,
            surface,
            device,
            queue,
            config,
            frame,
            frame_view,
            frame_width,
            frame_height,
            uploaded: vec![0; (frame_width as usize) * (frame_height as usize) * 4],
            upload_scratch: Vec::new(),
            post_a,
            post_a_view,
            post_b,
            post_b_view,
            dummy_view,
            nearest,
            linear,
            vertex,
            blit_pipeline,
            blit_layout,
            blit_bind_group,
            blit_post_bind_groups,
            batch_buffer,
            batch_pipeline,
            batch_frame_pipeline,
            vsync_supported,
            no_vsync_supported,
            fallback_mode,
            post_layout,
            post_pipelines: HashMap::new(),
            closed: false,
        })
    }

    pub fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        let present_mode = if enabled && self.vsync_supported {
            PresentMode::AutoVsync
        } else if !enabled && self.no_vsync_supported {
            PresentMode::AutoNoVsync
        } else if self.vsync_supported {
            PresentMode::AutoVsync
        } else {
            self.fallback_mode
        };
        if self.config.present_mode != present_mode {
            self.config.present_mode = present_mode;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        let width = width.max(1);
        let height = height.max(1);
        let _ = self
            .window
            .request_inner_size(PhysicalSize::new(width, height));
        if width == self.frame_width && height == self.frame_height {
            return Ok(());
        }
        self.frame_width = width;
        self.frame_height = height;
        self.uploaded = vec![0; (width as usize) * (height as usize) * 4];
        let frame = create_render_texture(
            &self.device,
            "draw frame",
            width,
            height,
            TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST
                | TextureUsages::RENDER_ATTACHMENT,
        );
        self.frame_view = frame.create_view(&TextureViewDescriptor::default());
        self.frame = frame;
        self.post_a = create_render_texture(
            &self.device,
            "post a",
            width,
            height,
            TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
        );
        self.post_a_view = self.post_a.create_view(&TextureViewDescriptor::default());
        self.post_b = create_render_texture(
            &self.device,
            "post b",
            width,
            height,
            TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
        );
        self.post_b_view = self.post_b.create_view(&TextureViewDescriptor::default());
        self.blit_bind_group = create_blit_bind_group(
            &self.device,
            &self.blit_layout,
            &self.frame_view,
            &self.nearest,
        );
        self.blit_post_bind_groups = [&self.post_a_view, &self.post_b_view].map(|view| {
            create_blit_bind_group(&self.device, &self.blit_layout, view, &self.nearest)
        });
        let batch_shader = self.device.create_shader_module(ShaderModuleDescriptor {
            label: Some("batch shader"),
            source: ShaderSource::Wgsl(batch_shader(width, height).into()),
        });
        let batch_layout = self
            .device
            .create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("batch pipeline layout"),
                bind_group_layouts: &[],
                immediate_size: 0,
            });
        self.batch_pipeline = create_batch_pipeline(
            &self.device,
            &batch_layout,
            &batch_shader,
            self.config.format,
        );
        self.batch_frame_pipeline = create_batch_pipeline(
            &self.device,
            &batch_layout,
            &batch_shader,
            TextureFormat::Rgba8Unorm,
        );
        self.post_pipelines.clear();
        Ok(())
    }

    pub fn set_fullscreen(&self, enabled: bool) {
        let fullscreen = if enabled {
            let monitor = self.window.current_monitor();
            Some(Fullscreen::Borderless(monitor))
        } else {
            None
        };
        self.window.set_fullscreen(fullscreen);
    }

    pub fn set_resizable(&self, enabled: bool) {
        self.window.set_resizable(enabled);
    }

    pub fn set_cursor(&self, name: &str) -> Result<(), String> {
        let canonical = cursor_name(name).ok_or_else(|| format!("unknown cursor '{name}'"))?;
        let (icon, visible) =
            cursor_icon(canonical).ok_or_else(|| format!("unknown cursor '{name}'"))?;
        self.window.set_cursor_visible(visible);
        self.window.set_cursor_icon(icon);
        Ok(())
    }

    pub fn set_ime_allowed(&self, enabled: bool) {
        self.window.set_ime_allowed(enabled);
    }

    pub fn close(&mut self) {
        self.closed = true;
    }

    pub fn pump(
        &mut self,
        held: &mut HashSet<String>,
        pressed: &mut HashSet<String>,
        mouse: &mut MouseState,
    ) -> bool {
        let window = self.window.clone();
        let window_id = window.id();
        let window_size = window.inner_size();
        let frame_width = self.frame_width;
        let frame_height = self.frame_height;
        let (mouse_scale_x, mouse_scale_y) = frame_scale(
            window_size.width,
            window_size.height,
            frame_width,
            frame_height,
        );
        mouse.dx = 0.0;
        mouse.dy = 0.0;
        mouse.wheel_x = 0.0;
        mouse.wheel_y = 0.0;
        self.event_loop.set_control_flow(ControlFlow::Poll);
        let status = self.event_loop.pump_events(
            Some(Duration::ZERO),
            |event: Event<()>, elwt: &EventLoopWindowTarget<()>| match event {
                Event::WindowEvent {
                    window_id: id,
                    event,
                } if id == window_id => match event {
                    WindowEvent::CloseRequested => elwt.exit(),
                    WindowEvent::KeyboardInput { event, .. } => {
                        if let Some(name) = key_name(event.physical_key)
                            && !event.repeat
                        {
                            match event.state {
                                ElementState::Pressed => {
                                    mouse.last_key = Some(name.to_string());
                                    pressed.insert(name.to_string());
                                    held.insert(name.to_string());
                                }
                                ElementState::Released => {
                                    held.remove(name);
                                }
                            }
                        }
                        if event.state == ElementState::Pressed
                            && let Some(text) = event.text
                        {
                            append_text(&mut mouse.text, &text);
                        }
                    }
                    WindowEvent::Ime(Ime::Commit(text)) => {
                        append_text(&mut mouse.text, &text);
                    }
                    WindowEvent::Focused(false) => {
                        held.clear();
                        pressed.clear();
                        mouse.pressed.clear();
                        mouse.held.clear();
                        mouse.button = None;
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        let x = position.x * mouse_scale_x;
                        let y = position.y * mouse_scale_y;
                        mouse.dx += x - mouse.x;
                        mouse.dy += y - mouse.y;
                        mouse.x = x;
                        mouse.y = y;
                    }
                    WindowEvent::MouseInput { button, state, .. } => {
                        if let Some(name) = mouse_button_name(button) {
                            match state {
                                ElementState::Pressed => {
                                    mouse.button = Some(name.to_string());
                                    mouse.pressed.insert(name.to_string());
                                    mouse.held.insert(name.to_string());
                                }
                                ElementState::Released => {
                                    mouse.held.remove(name);
                                }
                            }
                        }
                    }
                    WindowEvent::MouseWheel { delta, .. } => match delta {
                        MouseScrollDelta::LineDelta(x, y) => {
                            mouse.wheel_x += x as f64;
                            mouse.wheel_y += y as f64;
                        }
                        MouseScrollDelta::PixelDelta(position) => {
                            mouse.wheel_x += position.x * mouse_scale_x;
                            mouse.wheel_y += position.y * mouse_scale_y;
                        }
                    },
                    _ => {}
                },
                _ => {}
            },
        );
        !self.closed && !matches!(status, PumpStatus::Exit(_))
    }

    pub fn render(
        &mut self,
        pixels: &[u8],
        passes: &[PostPass<'_>],
        time: f32,
        delta: f32,
        batch: Option<(&[RectInstance], [f32; 4])>,
    ) -> Result<(), String> {
        let size = self.window.inner_size();
        let surface_width = size.width.max(1);
        let surface_height = size.height.max(1);
        if surface_width != self.config.width || surface_height != self.config.height {
            self.config.width = surface_width;
            self.config.height = surface_height;
            self.surface.configure(&self.device, &self.config);
        }
        let mut frame_from_batch = false;
        if let Some((rects, clear)) = batch {
            if !rects.is_empty() {
                self.queue
                    .write_buffer(&self.batch_buffer, 0, bytemuck::cast_slice(rects));
            }
            if passes.is_empty() {
                let surface_texture = match self.surface.get_current_texture() {
                    CurrentSurfaceTexture::Success(texture)
                    | CurrentSurfaceTexture::Suboptimal(texture) => texture,
                    CurrentSurfaceTexture::Timeout
                    | CurrentSurfaceTexture::Occluded
                    | CurrentSurfaceTexture::Outdated
                    | CurrentSurfaceTexture::Lost
                    | CurrentSurfaceTexture::Validation => {
                        self.surface.configure(&self.device, &self.config);
                        return Ok(());
                    }
                };
                let view = surface_texture
                    .texture
                    .create_view(&TextureViewDescriptor::default());
                let mut encoder = self
                    .device
                    .create_command_encoder(&CommandEncoderDescriptor::default());
                {
                    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                        label: None,
                        color_attachments: &[Some(RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: LoadOp::Clear(Color {
                                    r: clear[0] as f64,
                                    g: clear[1] as f64,
                                    b: clear[2] as f64,
                                    a: clear[3] as f64,
                                }),
                                store: StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    if !rects.is_empty() {
                        pass.set_pipeline(&self.batch_pipeline);
                        pass.set_vertex_buffer(0, self.batch_buffer.slice(..));
                        pass.draw(0..6, 0..rects.len() as u32);
                    }
                }
                self.queue.submit(Some(encoder.finish()));
                self.queue.present(surface_texture);
                return Ok(());
            }
            let mut encoder = self
                .device
                .create_command_encoder(&CommandEncoderDescriptor::default());
            {
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: &self.frame_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: LoadOp::Clear(Color {
                                r: clear[0] as f64,
                                g: clear[1] as f64,
                                b: clear[2] as f64,
                                a: clear[3] as f64,
                            }),
                            store: StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                if !rects.is_empty() {
                    pass.set_pipeline(&self.batch_frame_pipeline);
                    pass.set_vertex_buffer(0, self.batch_buffer.slice(..));
                    pass.draw(0..6, 0..rects.len() as u32);
                }
            }
            self.queue.submit(Some(encoder.finish()));
            frame_from_batch = true;
        }
        if !frame_from_batch {
            let width = self.frame_width as usize;
            let height = self.frame_height as usize;
            let row_bytes = width * 4;
            if pixels.len() < row_bytes * height {
                return Err("frame buffer too small".into());
            }
            let rects = dirty_rects(
                &self.uploaded,
                &pixels[..row_bytes * height],
                width,
                height,
                row_bytes,
            );
            for (x0, y0, x1, y1) in rects {
                let rect_width = x1 - x0 + 1;
                let rect_rows = y1 - y0 + 1;
                let data: &[u8] = if rect_width == width {
                    &pixels[y0 * row_bytes..(y1 + 1) * row_bytes]
                } else {
                    let row_len = rect_width * 4;
                    if self.upload_scratch.len() < row_len * rect_rows {
                        self.upload_scratch.resize(row_len * rect_rows, 0);
                    }
                    for row in 0..rect_rows {
                        let src = (y0 + row) * row_bytes + x0 * 4;
                        self.upload_scratch[row * row_len..(row + 1) * row_len]
                            .copy_from_slice(&pixels[src..src + row_len]);
                    }
                    &self.upload_scratch[..row_len * rect_rows]
                };
                self.queue.write_texture(
                    TexelCopyTextureInfo {
                        texture: &self.frame,
                        mip_level: 0,
                        origin: Origin3d {
                            x: x0 as u32,
                            y: y0 as u32,
                            z: 0,
                        },
                        aspect: TextureAspect::All,
                    },
                    data,
                    TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(rect_width as u32 * 4),
                        rows_per_image: Some(rect_rows as u32),
                    },
                    Extent3d {
                        width: rect_width as u32,
                        height: rect_rows as u32,
                        depth_or_array_layers: 1,
                    },
                );
                for y in y0..=y1 {
                    let start = y * row_bytes + x0 * 4;
                    self.uploaded[start..start + rect_width * 4]
                        .copy_from_slice(&pixels[start..start + rect_width * 4]);
                }
            }
        }

        let mut globals = [0.0f32; 8];
        globals[0] = self.config.width as f32;
        globals[1] = self.config.height as f32;
        globals[4] = time;
        globals[5] = delta;

        let surface_texture = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(texture)
            | CurrentSurfaceTexture::Suboptimal(texture) => texture,
            CurrentSurfaceTexture::Timeout
            | CurrentSurfaceTexture::Occluded
            | CurrentSurfaceTexture::Outdated
            | CurrentSurfaceTexture::Lost
            | CurrentSurfaceTexture::Validation => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
        };
        let view = surface_texture
            .texture
            .create_view(&TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());

        if passes.is_empty() {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &self.blit_bind_group, &[]);
            pass.draw(0..3, 0..1);
        } else {
            let mut source_id = 0usize;
            let mut dest_id = 1usize;
            for shader in passes {
                let rebuild = self
                    .post_pipelines
                    .get(shader.name)
                    .map(|pipeline| pipeline.source != shader.source)
                    .unwrap_or(true);
                if rebuild {
                    let pipeline =
                        self.create_post_pipeline(shader.name, shader.source, shader.textures)?;
                    self.post_pipelines
                        .insert(shader.name.to_string(), pipeline);
                }
                let pipeline = self.post_pipelines.get(shader.name).unwrap();
                let mut params = [[0.0f32; 4]; 32];
                for (slot, value) in shader.values.iter().take(32).enumerate() {
                    params[slot] = *value;
                }
                self.queue
                    .write_buffer(&pipeline.globals, 0, bytemuck::cast_slice(&globals));
                self.queue
                    .write_buffer(&pipeline.params, 0, bytemuck::cast_slice(&params));
                let target = if dest_id == 1 {
                    &self.post_a_view
                } else {
                    &self.post_b_view
                };
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: LoadOp::Clear(Color::BLACK),
                            store: StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&pipeline.pipeline);
                pass.set_bind_group(0, &pipeline.bind_groups[source_id], &[]);
                pass.draw(0..3, 0..1);
                source_id = dest_id;
                dest_id = if dest_id == 1 { 2 } else { 1 };
            }
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &self.blit_post_bind_groups[source_id - 1], &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
        self.queue.present(surface_texture);
        Ok(())
    }

    fn create_post_pipeline(
        &self,
        name: &str,
        source: &str,
        textures: usize,
    ) -> Result<PostPipeline, String> {
        let fragment = self.device.create_shader_module(ShaderModuleDescriptor {
            label: Some(name),
            source: ShaderSource::Glsl {
                shader: source.into(),
                stage: ShaderStage::Fragment,
                defines: &[],
            },
        });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("post pipeline layout"),
                bind_group_layouts: &[Some(&self.post_layout)],
                immediate_size: 0,
            });
        let pipeline = self
            .device
            .create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: VertexState {
                    module: &self.vertex,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(FragmentState {
                    module: &fragment,
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                primitive: PrimitiveState::default(),
                depth_stencil: None,
                multisample: MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
        let globals = self.device.create_buffer(&BufferDescriptor {
            label: Some("globals"),
            size: 32,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let params = self.device.create_buffer(&BufferDescriptor {
            label: Some("params"),
            size: 512,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let make_bind_group = |source_view: &TextureView| {
            let mut entries = vec![
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(source_view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&self.nearest),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Buffer(globals.as_entire_buffer_binding()),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Buffer(params.as_entire_buffer_binding()),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::Sampler(&self.linear),
                },
            ];
            for slot in 0..MAX_TEXTURES {
                let view = if slot < textures {
                    &self.frame_view
                } else {
                    &self.dummy_view
                };
                entries.push(BindGroupEntry {
                    binding: 5 + slot as u32,
                    resource: BindingResource::TextureView(view),
                });
            }
            self.device.create_bind_group(&BindGroupDescriptor {
                label: Some("post bind group"),
                layout: &self.post_layout,
                entries: &entries,
            })
        };
        let bind_groups = [
            make_bind_group(&self.frame_view),
            make_bind_group(&self.post_a_view),
            make_bind_group(&self.post_b_view),
        ];
        Ok(PostPipeline {
            source: source.to_string(),
            pipeline,
            bind_groups,
            globals,
            params,
        })
    }
}

fn post_layout(device: &Device) -> BindGroupLayout {
    let mut entries = vec![
        BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 1,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 2,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 3,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 4,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ];
    for slot in 0..MAX_TEXTURES {
        entries.push(BindGroupLayoutEntry {
            binding: 5 + slot as u32,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
    }
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("post layout"),
        entries: &entries,
    })
}

fn mouse_button_name(button: MouseButton) -> Option<&'static str> {
    match button {
        MouseButton::Left => Some("left"),
        MouseButton::Middle => Some("middle"),
        MouseButton::Right => Some("right"),
        _ => None,
    }
}

fn key_name(key: PhysicalKey) -> Option<&'static str> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    Some(match code {
        KeyCode::ArrowLeft => "left",
        KeyCode::ArrowRight => "right",
        KeyCode::ArrowUp => "up",
        KeyCode::ArrowDown => "down",
        KeyCode::Space => "space",
        KeyCode::Enter | KeyCode::NumpadEnter => "enter",
        KeyCode::Escape => "escape",
        KeyCode::Tab => "tab",
        KeyCode::Backspace => "backspace",
        KeyCode::Delete => "delete",
        KeyCode::ShiftLeft => "shift",
        KeyCode::ShiftRight => "rshift",
        KeyCode::ControlLeft => "ctrl",
        KeyCode::ControlRight => "rctrl",
        KeyCode::AltLeft => "alt",
        KeyCode::AltRight => "ralt",
        KeyCode::KeyA => "a",
        KeyCode::KeyB => "b",
        KeyCode::KeyC => "c",
        KeyCode::KeyD => "d",
        KeyCode::KeyE => "e",
        KeyCode::KeyF => "f",
        KeyCode::KeyG => "g",
        KeyCode::KeyH => "h",
        KeyCode::KeyI => "i",
        KeyCode::KeyJ => "j",
        KeyCode::KeyK => "k",
        KeyCode::KeyL => "l",
        KeyCode::KeyM => "m",
        KeyCode::KeyN => "n",
        KeyCode::KeyO => "o",
        KeyCode::KeyP => "p",
        KeyCode::KeyQ => "q",
        KeyCode::KeyR => "r",
        KeyCode::KeyS => "s",
        KeyCode::KeyT => "t",
        KeyCode::KeyU => "u",
        KeyCode::KeyV => "v",
        KeyCode::KeyW => "w",
        KeyCode::KeyX => "x",
        KeyCode::KeyY => "y",
        KeyCode::KeyZ => "z",
        KeyCode::Digit0 => "0",
        KeyCode::Digit1 => "1",
        KeyCode::Digit2 => "2",
        KeyCode::Digit3 => "3",
        KeyCode::Digit4 => "4",
        KeyCode::Digit5 => "5",
        KeyCode::Digit6 => "6",
        KeyCode::Digit7 => "7",
        KeyCode::Digit8 => "8",
        KeyCode::Digit9 => "9",
        KeyCode::F1 => "f1",
        KeyCode::F2 => "f2",
        KeyCode::F3 => "f3",
        KeyCode::F4 => "f4",
        KeyCode::F5 => "f5",
        KeyCode::F6 => "f6",
        KeyCode::F7 => "f7",
        KeyCode::F8 => "f8",
        KeyCode::F9 => "f9",
        KeyCode::F10 => "f10",
        KeyCode::F11 => "f11",
        KeyCode::F12 => "f12",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_text_skips_control_characters() {
        let mut text = String::new();
        append_text(&mut text, "a\r\nб\t");
        assert_eq!(text, "aб");
    }

    #[test]
    fn frame_scale_maps_window_to_frame_pixels() {
        assert_eq!(frame_scale(100, 50, 200, 100), (2.0, 2.0));
        assert_eq!(frame_scale(0, 0, 10, 10), (1.0, 1.0));
    }

    #[test]
    fn cursor_names_are_normalized() {
        assert_eq!(cursor_name("POINTER"), Some("pointer"));
        assert_eq!(cursor_name("not-allowed"), Some("notAllowed"));
        assert_eq!(cursor_name("bogus"), None);
    }
}

#[cfg(test)]
mod dirty_tests {
    use super::dirty_rects;

    #[test]
    fn dirty_rects_cover_all_changes() {
        let (width, height) = (97, 61);
        let row_bytes = width * 4;
        let base = vec![0u8; row_bytes * height];
        let mut frame = base.clone();
        for (x, y) in [(1, 1), (2, 1), (10, 9), (40, 30), (96, 60), (33, 5)] {
            let i = y * row_bytes + x * 4;
            frame[i..i + 4].copy_from_slice(&[1, 2, 3, 4]);
        }
        let rects = dirty_rects(&base, &frame, width, height, row_bytes);
        let mut covered = vec![false; width * height];
        for (x0, y0, x1, y1) in rects {
            assert!(x0 <= x1 && y0 <= y1 && x1 < width && y1 < height);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    covered[y * width + x] = true;
                }
            }
        }
        for y in 0..height {
            for x in 0..width {
                let i = y * row_bytes + x * 4;
                if frame[i..i + 4] != base[i..i + 4] {
                    assert!(covered[y * width + x], "uncovered change at ({x}, {y})");
                }
            }
        }
        assert!(dirty_rects(&base, &base, width, height, row_bytes).is_empty());
    }
}
