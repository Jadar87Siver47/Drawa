use std::collections::HashMap;

use crate::shader::types::{Arena, BinaryOp, Builtin, Expr, Func, Node, Ty, UnaryOp, Uniform};

pub const MAX_UNIFORMS: usize = 32;
pub const MAX_TEXTURES: usize = 8;

const SDF_HELPERS: &str = r#"
float sd_circle(vec2 p, vec2 c, float r) {
    return length(p - c) - r;
}

float sd_box(vec2 p, vec2 c, vec2 half_size) {
    vec2 d = abs(p - c) - half_size;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
}

float sd_round_box(vec2 p, vec2 c, vec2 half_size, float r) {
    return sd_box(p, c, half_size) - r;
}

float sd_segment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

float sd_capsule(vec2 p, vec2 a, vec2 b, float r) {
    return sd_segment(p, a, b) - r;
}

float sd_ring(vec2 p, vec2 c, float r, float thickness) {
    return abs(length(p - c) - r) - max(thickness, 0.0) * 0.5;
}

float sd_smin(float a, float b, float k) {
    float smoothness = max(k, 0.0);
    float h = max(smoothness - abs(a - b), 0.0) / max(smoothness, 1e-6);
    return min(a, b) - h * h * smoothness * 0.25;
}

float sd_smax(float a, float b, float k) {
    return -sd_smin(-a, -b, k);
}

float sd_fill(float d, float softness) {
    float e = max(softness, 1e-6);
    return 1.0 - smoothstep(-e, e, d);
}

float sd_outline(float d, float width, float softness) {
    float e = max(softness, 1e-6);
    float half_width = max(width, 0.0) * 0.5;
    return 1.0 - smoothstep(half_width - e, half_width + e, abs(d));
}
"#;

pub fn generate(
    arena: &Arena,
    root: Expr,
    uniforms: &[Uniform],
    texture_count: usize,
) -> Result<String, String> {
    if uniforms.len() > MAX_UNIFORMS {
        return Err(format!("too many uniforms: {}", uniforms.len()));
    }
    if texture_count > MAX_TEXTURES {
        return Err(format!("too many textures: {}", texture_count));
    }
    let root_ty = arena.ty(root)?;
    if root_ty != Ty::Vec4 {
        return Err(format!(
            "fragment shader must return vec4, got {}",
            root_ty.glsl()
        ));
    }

    let mut lines = vec![
        "#version 450".to_string(),
        "layout(set = 0, binding = 0) uniform texture2D u_frame;".to_string(),
        "layout(set = 0, binding = 1) uniform sampler u_sampler_nearest;".to_string(),
        "layout(set = 0, binding = 4) uniform sampler u_sampler_linear;".to_string(),
        "layout(set = 0, binding = 2) uniform Globals {".to_string(),
        "    vec4 u_resolution;".to_string(),
        "    vec4 u_time;".to_string(),
        "} globals;".to_string(),
        "layout(std140, set = 0, binding = 3) uniform Params {".to_string(),
        format!("    vec4 values[{}];", MAX_UNIFORMS),
        "} params;".to_string(),
        "layout(location = 0) in vec2 in_uv;".to_string(),
        "layout(location = 0) out vec4 out_color;".to_string(),
    ];

    for slot in 0..texture_count {
        lines.push(format!(
            "layout(set = 0, binding = {}) uniform texture2D u_tex{};",
            5 + slot,
            slot
        ));
    }

    for (slot, uniform) in uniforms.iter().enumerate() {
        let swizzle = match uniform.ty {
            Ty::Scalar => ".x",
            Ty::Vec2 => ".xy",
            Ty::Vec3 => ".xyz",
            Ty::Vec4 => ".xyzw",
            Ty::Bool => ".x",
        };
        lines.push(format!(
            "#define p_{} params.values[{}]{}",
            slot, slot, swizzle
        ));
    }

    lines.push(SDF_HELPERS.to_string());
    lines.push("void main() {".to_string());

    let mut cache = HashMap::new();
    let result = emit(arena, root, texture_count, &mut cache, &mut lines)?;
    lines.push(format!("    out_color = {};", result));
    lines.push("}".to_string());
    Ok(lines.join("\n"))
}

fn emit(
    arena: &Arena,
    expr: Expr,
    texture_count: usize,
    cache: &mut HashMap<Expr, String>,
    lines: &mut Vec<String>,
) -> Result<String, String> {
    if let Some(name) = cache.get(&expr) {
        return Ok(name.clone());
    }
    let node = arena.get(expr).clone();
    let ty = arena.ty(expr)?;
    let name = format!("t{}", cache.len());
    cache.insert(expr, name.clone());

    let value = match node {
        Node::Const(node_ty, values) => format_const(node_ty, &values),
        Node::Uniform(slot, _) => format!("p_{}", slot),
        Node::Builtin(Builtin::Uv) => "in_uv".to_string(),
        Node::Builtin(Builtin::Pixel) => "(in_uv * globals.u_resolution.xy)".to_string(),
        Node::Builtin(Builtin::Resolution) => "globals.u_resolution.xy".to_string(),
        Node::Builtin(Builtin::Time) => "globals.u_time.x".to_string(),
        Node::Builtin(Builtin::Delta) => "globals.u_time.y".to_string(),
        Node::Unary(op, inner) => {
            let a = emit(arena, inner, texture_count, cache, lines)?;
            match op {
                UnaryOp::Neg => format!("(-{})", a),
                UnaryOp::Not => format!("(!{})", a),
            }
        }
        Node::Binary(op, a, b) => {
            let lhs = emit(arena, a, texture_count, cache, lines)?;
            let rhs = emit(arena, b, texture_count, cache, lines)?;
            match op {
                BinaryOp::Mod => format!("mod({}, {})", lhs, rhs),
                _ => format!("({} {} {})", lhs, op.glsl(), rhs),
            }
        }
        Node::Construct(construct_ty, args) => {
            let mut values = Vec::new();
            for arg in args {
                values.push(emit(arena, arg, texture_count, cache, lines)?);
            }
            format!("{}({})", construct_ty.glsl(), values.join(", "))
        }
        Node::Call(Func::Select, args) => {
            let cond = emit(arena, args[0], texture_count, cache, lines)?;
            let yes = emit(arena, args[1], texture_count, cache, lines)?;
            let no = emit(arena, args[2], texture_count, cache, lines)?;
            format!("({} ? {} : {})", cond, yes, no)
        }
        Node::Call(func, args) => {
            let mut values = Vec::new();
            for arg in args {
                values.push(emit(arena, arg, texture_count, cache, lines)?);
            }
            format!("{}({})", func.glsl(), values.join(", "))
        }
        Node::Swizzle(inner, indices) => {
            let base = emit(arena, inner, texture_count, cache, lines)?;
            let suffix: String = indices
                .iter()
                .map(|i| match i {
                    0 => 'x',
                    1 => 'y',
                    2 => 'z',
                    3 => 'w',
                    _ => 'x',
                })
                .collect();
            format!("{}.{}", base, suffix)
        }
        Node::Texture(coord, slot, linear) => {
            let uv = emit(arena, coord, texture_count, cache, lines)?;
            let sampler = if linear {
                "u_sampler_linear"
            } else {
                "u_sampler_nearest"
            };
            let texture = match slot {
                Some(slot) if slot < texture_count => format!("u_tex{}", slot),
                Some(slot) => return Err(format!("texture slot {} is not declared", slot)),
                None => "u_frame".to_string(),
            };
            format!("texture(sampler2D({}, {}), {})", texture, sampler, uv)
        }
    };

    lines.push(format!("    {} {} = {};", ty.glsl(), name, value));
    Ok(name)
}

fn format_const(ty: Ty, values: &[f32]) -> String {
    match ty {
        Ty::Bool => {
            if values.first().copied().unwrap_or(0.0) != 0.0 {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Ty::Scalar => format_float(values.first().copied().unwrap_or(0.0)),
        _ => format!(
            "{}({})",
            ty.glsl(),
            values
                .iter()
                .map(|v| format_float(*v))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn format_float(value: f32) -> String {
    let text = format!("{:?}", value);
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{}.0", text)
    }
}
