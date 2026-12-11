use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::sync::mpsc;

use wgpu::naga::ShaderStage;
use wgpu::{
    Backends, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout,
    BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, Buffer,
    BufferDescriptor, BufferUsages, Color, ColorTargetState, ColorWrites, CommandEncoderDescriptor,
    Device, DeviceDescriptor, Extent3d, FragmentState, Instance, InstanceDescriptor, LoadOp,
    MapMode, MipmapFilterMode, MultisampleState, Origin3d, PipelineLayoutDescriptor, PollType,
    PrimitiveState, Queue, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, Sampler, SamplerDescriptor, ShaderModule, ShaderModuleDescriptor,
    ShaderSource, ShaderStages, StoreOp, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, VertexAttribute,
    VertexBufferLayout, VertexState, VertexStepMode,
};

use crate::runtime::{MouseState, PostPass, RectInstance};
use crate::shader::codegen::MAX_TEXTURES;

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

struct PostPipeline {
    source: String,
    pipeline: RenderPipeline,
    bind_groups: [BindGroup; 3],
    globals: Buffer,
    params: Buffer,
}

pub struct Runtime {
    device: Device,
    queue: Queue,
    frame_width: u32,
    frame_height: u32,
    fb_width: u32,
    fb_height: u32,
    frame: Texture,
    frame_view: TextureView,
    output: Texture,
    output_view: TextureView,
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
    blit_bind_group: BindGroup,
    blit_post_bind_groups: [BindGroup; 2],
    batch_buffer: Buffer,
    batch_frame_pipeline: RenderPipeline,
    post_layout: BindGroupLayout,
    post_pipelines: HashMap<String, PostPipeline>,
    fb: File,
    readback: Buffer,
    readback_stride: u32,
    closed: bool,
}

fn align_up(value: u32, align: u32) -> u32 {
    value.div_ceil(align) * align
}

fn framebuffer_size() -> (u32, u32, u16) {
    let size = std::fs::read_to_string("/sys/class/graphics/fb0/virtual_size")
        .ok()
        .and_then(|text| {
            let mut parts = text.trim().split(',');
            let w = parts.next()?.trim().parse::<u32>().ok()?;
            let h = parts.next()?.trim().parse::<u32>().ok()?;
            Some((w, h))
        })
        .unwrap_or((320, 240));
    let bpp = std::fs::read_to_string("/sys/class/graphics/fb0/bits_per_pixel")
        .ok()
        .and_then(|text| text.trim().parse::<u16>().ok())
        .unwrap_or(16);
    (size.0.max(1), size.1.max(1), bpp)
}

impl Runtime {
    pub fn new(width: u32, height: u32, _title: &str) -> Result<Self, String> {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
            .try_init();
        if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none() {
            // SAFETY: draw.open runs before the GPU/audio threads are spawned and Mesa
            // reads this variable when the EGL display is created below.
            unsafe { std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1") };
        }
        let (fb_width, fb_height, bpp) = framebuffer_size();
        if bpp != 16 {
            return Err(format!(
                "/dev/fb0 has {bpp} bpp, only 16-bit RGB565 is supported"
            ));
        }

        let mut instance_desc = InstanceDescriptor::new_without_display_handle_from_env();
        instance_desc.backends = Backends::GL;
        let instance = Instance::new(instance_desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("no GPU adapter for framebuffer output: {e}"))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))
                .map_err(|e| e.to_string())?;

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
        let output = device.create_texture(&TextureDescriptor {
            label: Some("framebuffer output"),
            size: Extent3d {
                width: fb_width,
                height: fb_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let output_view = output.create_view(&TextureViewDescriptor::default());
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
        let batch_frame_pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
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
                    format: TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let batch_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("batch buffer"),
            size: (crate::runtime::BATCH_CAPACITY * std::mem::size_of::<RectInstance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let post_layout = post_layout(&device);

        let readback_stride = align_up(fb_width * 4, 256);
        let readback = device.create_buffer(&BufferDescriptor {
            label: Some("framebuffer readback"),
            size: (readback_stride as u64) * (fb_height as u64),
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let fb = OpenOptions::new()
            .write(true)
            .open("/dev/fb0")
            .map_err(|e| format!("cannot open /dev/fb0: {e}"))?;

        Ok(Self {
            device,
            queue,
            frame_width,
            frame_height,
            fb_width,
            fb_height,
            frame,
            frame_view,
            output,
            output_view,
            post_a,
            post_a_view,
            post_b,
            post_b_view,
            dummy_view,
            nearest,
            linear,
            vertex,
            blit_pipeline,
            blit_bind_group,
            blit_post_bind_groups,
            batch_buffer,
            batch_frame_pipeline,
            post_layout,
            post_pipelines: HashMap::new(),
            fb,
            readback,
            readback_stride,
            closed: false,
        })
    }

    pub fn set_title(&self, _title: &str) {}

    pub fn set_vsync(&mut self, _enabled: bool) {}

    pub fn resize(&mut self, _width: u32, _height: u32) -> Result<(), String> {
        Err("draw.resize is not supported by the framebuffer runtime".into())
    }

    pub fn set_fullscreen(&self, _enabled: bool) {}

    pub fn set_resizable(&self, _enabled: bool) {}

    pub fn set_cursor(&self, name: &str) -> Result<(), String> {
        crate::runtime::cursor_name(name)
            .map(|_| ())
            .ok_or_else(|| format!("unknown cursor '{name}'"))
    }

    pub fn set_ime_allowed(&self, _enabled: bool) {}

    pub fn close(&mut self) {
        self.closed = true;
    }

    pub fn pump(
        &mut self,
        _held: &mut HashSet<String>,
        _pressed: &mut HashSet<String>,
        mouse: &mut MouseState,
    ) -> bool {
        mouse.dx = 0.0;
        mouse.dy = 0.0;
        mouse.wheel_x = 0.0;
        mouse.wheel_y = 0.0;
        !self.closed
    }

    pub fn render(
        &mut self,
        pixels: &[u8],
        passes: &[PostPass<'_>],
        time: f32,
        delta: f32,
        batch: Option<(&[RectInstance], [f32; 4])>,
    ) -> Result<(), String> {
        let mut frame_from_batch = false;
        if let Some((rects, clear)) = batch {
            if !rects.is_empty() {
                self.queue
                    .write_buffer(&self.batch_buffer, 0, bytemuck::cast_slice(rects));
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
            if pixels.len() < width * height * 4 {
                return Err("frame buffer too small".into());
            }
            self.queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &self.frame,
                    mip_level: 0,
                    origin: Origin3d::ZERO,
                    aspect: TextureAspect::All,
                },
                bytemuck::cast_slice(&pixels[..width * height * 4]),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width as u32 * 4),
                    rows_per_image: Some(self.frame_height),
                },
                Extent3d {
                    width: self.frame_width,
                    height: self.frame_height,
                    depth_or_array_layers: 1,
                },
            );
        }

        let mut globals = [0.0f32; 8];
        globals[0] = self.fb_width as f32;
        globals[1] = self.fb_height as f32;
        globals[4] = time;
        globals[5] = delta;
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());

        if passes.is_empty() {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.output_view,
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
                    view: &self.output_view,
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
        encoder.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                texture: &self.output,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.readback_stride),
                    rows_per_image: Some(self.fb_height),
                },
            },
            Extent3d {
                width: self.fb_width,
                height: self.fb_height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = self.readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        receiver
            .recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        {
            let data = slice.get_mapped_range().map_err(|e| e.to_string())?;
            let row_bytes = self.fb_width as usize * 4;
            let stride = self.readback_stride as usize;
            let mut out = Vec::with_capacity(self.fb_width as usize * self.fb_height as usize * 2);
            for y in 0..self.fb_height as usize {
                let row = &data[y * stride..y * stride + row_bytes];
                for px in row.chunks_exact(4) {
                    let value: u16 = ((px[0] as u16 >> 3) << 11)
                        | ((px[1] as u16 >> 2) << 5)
                        | (px[2] as u16 >> 3);
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
            self.fb
                .seek(SeekFrom::Start(0))
                .map_err(|e| e.to_string())?;
            self.fb.write_all(&out).map_err(|e| e.to_string())?;
            self.fb.flush().ok();
        }
        self.readback.unmap();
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
