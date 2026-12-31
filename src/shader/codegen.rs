use std::collections::HashMap;

use crate::shader::types::{
    Arena, BinaryOp, Builtin, Expr, Func, Node, Stmt, Ty, UnaryOp, Uniform,
};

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

float sd_ellipse(vec2 p, vec2 c, vec2 radii) {
    vec2 r = max(abs(radii), vec2(0.0001));
    vec2 q = abs(p - c);
    float k0 = length(q / r);
    return (k0 - 1.0) * min(r.x, r.y);
}

float sd_triangle(vec2 p, vec2 a, vec2 b, vec2 c) {
    vec2 e0 = b - a;
    vec2 e1 = c - b;
    vec2 e2 = a - c;
    vec2 v0 = p - a;
    vec2 v1 = p - b;
    vec2 v2 = p - c;
    vec2 pq0 = v0 - e0 * clamp(dot(v0, e0) / max(dot(e0, e0), 0.0001), 0.0, 1.0);
    vec2 pq1 = v1 - e1 * clamp(dot(v1, e1) / max(dot(e1, e1), 0.0001), 0.0, 1.0);
    vec2 pq2 = v2 - e2 * clamp(dot(v2, e2) / max(dot(e2, e2), 0.0001), 0.0, 1.0);
    float s = sign(e0.x * e2.y - e0.y * e2.x);
    vec2 d = min(min(vec2(dot(pq0, pq0), s * (v0.x * e0.y - v0.y * e0.x)),
                     vec2(dot(pq1, pq1), s * (v1.x * e1.y - v1.y * e1.x))),
                 vec2(dot(pq2, pq2), s * (v2.x * e2.y - v2.y * e2.x)));
    return -sqrt(max(d.x, 0.0)) * sign(d.y);
}

float sd_hexagon(vec2 p, vec2 c, float r) {
    vec2 q = abs(p - c);
    const vec3 k = vec3(-0.866025404, 0.5, 0.577350269);
    q -= 2.0 * min(dot(k.xy, q), 0.0) * k.xy;
    q -= vec2(clamp(q.x, -k.z * r, k.z * r), r);
    return length(q) * sign(q.y);
}

float sd_star5(vec2 p, vec2 c, float r, float inner) {
    vec2 q = p - c;
    const vec2 k1 = vec2(0.809016994, -0.587785252);
    const vec2 k2 = vec2(-k1.x, k1.y);
    q.x = abs(q.x);
    q -= 2.0 * max(dot(k1, q), 0.0) * k1;
    q -= 2.0 * max(dot(k2, q), 0.0) * k2;
    q.x = abs(q.x);
    q.y -= r;
    float rf = clamp(inner / max(r, 0.0001), 0.0, 1.0);
    vec2 ba = rf * vec2(-k1.y, k1.x) - vec2(0.0, 1.0);
    float h = clamp(dot(q, ba) / max(dot(ba, ba), 0.0001), 0.0, r);
    return length(q - ba * h) * sign(q.y * ba.x - q.x * ba.y);
}

float sd_rhombus(vec2 p, vec2 c, float r) {
    vec2 q = abs(p - c);
    return (q.x + q.y - max(r, 0.0)) * 0.707106781;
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

    for (slot, var) in arena.vars().iter().enumerate() {
        if var.loop_var {
            continue;
        }
        lines.push(format!(
            "    {} v{} = {};",
            var.ty.glsl(),
            slot,
            initial_value(var.ty)
        ));
    }

    let mut next_temp = 0usize;
    emit_statements(
        arena,
        arena.statements(),
        texture_count,
        &mut next_temp,
        &mut lines,
        1,
    )?;
    let mut cache = HashMap::new();
    let result = emit(
        arena,
        root,
        texture_count,
        &mut cache,
        &mut next_temp,
        &mut lines,
    )?;
    lines.push(format!("    out_color = {};", result));
    lines.push("}".to_string());
    Ok(lines.join("\n"))
}

fn initial_value(ty: Ty) -> &'static str {
    match ty {
        Ty::Bool => "false",
        Ty::Scalar => "0.0",
        Ty::Vec2 => "vec2(0.0)",
        Ty::Vec3 => "vec3(0.0)",
        Ty::Vec4 => "vec4(0.0)",
    }
}

fn emit(
    arena: &Arena,
    expr: Expr,
    texture_count: usize,
    cache: &mut HashMap<Expr, String>,
    next_temp: &mut usize,
    lines: &mut Vec<String>,
) -> Result<String, String> {
    if let Some(name) = cache.get(&expr) {
        return Ok(name.clone());
    }
    let node = arena.get(expr).clone();
    let ty = arena.ty(expr)?;
    let name = format!("t{}", *next_temp);
    *next_temp += 1;
    cache.insert(expr, name.clone());

    let value = match node {
        Node::Const(node_ty, values) => format_const(node_ty, &values),
        Node::Uniform(slot, _) => format!("p_{}", slot),
        Node::Builtin(Builtin::Uv) => "in_uv".to_string(),
        Node::Builtin(Builtin::Pixel) => "(in_uv * globals.u_resolution.xy)".to_string(),
        Node::Builtin(Builtin::Resolution) => "globals.u_resolution.xy".to_string(),
        Node::Builtin(Builtin::Time) => "globals.u_time.x".to_string(),
        Node::Builtin(Builtin::Delta) => "globals.u_time.y".to_string(),
        Node::Var(slot) => format!("v{}", slot),
        Node::Unary(op, inner) => {
            let a = emit(arena, inner, texture_count, cache, next_temp, lines)?;
            match op {
                UnaryOp::Neg => format!("(-{})", a),
                UnaryOp::Not => format!("(!{})", a),
            }
        }
        Node::Binary(op, a, b) => {
            let lhs = emit(arena, a, texture_count, cache, next_temp, lines)?;
            let rhs = emit(arena, b, texture_count, cache, next_temp, lines)?;
            match op {
                BinaryOp::Mod => format!("mod({}, {})", lhs, rhs),
                _ => format!("({} {} {})", lhs, op.glsl(), rhs),
            }
        }
        Node::Construct(construct_ty, args) => {
            let mut values = Vec::new();
            for arg in args {
                values.push(emit(arena, arg, texture_count, cache, next_temp, lines)?);
            }
            format!("{}({})", construct_ty.glsl(), values.join(", "))
        }
        Node::Call(Func::Select, args) => {
            let cond = emit(arena, args[0], texture_count, cache, next_temp, lines)?;
            let yes = emit(arena, args[1], texture_count, cache, next_temp, lines)?;
            let no = emit(arena, args[2], texture_count, cache, next_temp, lines)?;
            format!("({} ? {} : {})", cond, yes, no)
        }
        Node::Call(func, args) => {
            let mut values = Vec::new();
            for arg in args {
                values.push(emit(arena, arg, texture_count, cache, next_temp, lines)?);
            }
            format!("{}({})", func.glsl(), values.join(", "))
        }
        Node::Swizzle(inner, indices) => {
            let base = emit(arena, inner, texture_count, cache, next_temp, lines)?;
            format!("{}.{}", base, swizzle_suffix(&indices))
        }
        Node::Texture(coord, slot, linear) => {
            let uv = emit(arena, coord, texture_count, cache, next_temp, lines)?;
            texture_expr(texture_count, slot, linear, &uv)?
        }
    };

    lines.push(format!("    {} {} = {};", ty.glsl(), name, value));
    Ok(name)
}

fn inline_expr(arena: &Arena, expr: Expr, texture_count: usize) -> Result<String, String> {
    let node = arena.get(expr).clone();
    Ok(match node {
        Node::Const(node_ty, values) => format_const(node_ty, &values),
        Node::Uniform(slot, _) => format!("p_{}", slot),
        Node::Builtin(Builtin::Uv) => "in_uv".to_string(),
        Node::Builtin(Builtin::Pixel) => "(in_uv * globals.u_resolution.xy)".to_string(),
        Node::Builtin(Builtin::Resolution) => "globals.u_resolution.xy".to_string(),
        Node::Builtin(Builtin::Time) => "globals.u_time.x".to_string(),
        Node::Builtin(Builtin::Delta) => "globals.u_time.y".to_string(),
        Node::Var(slot) => format!("v{}", slot),
        Node::Unary(op, inner) => {
            let a = inline_expr(arena, inner, texture_count)?;
            match op {
                UnaryOp::Neg => format!("(-{})", a),
                UnaryOp::Not => format!("(!{})", a),
            }
        }
        Node::Binary(op, a, b) => {
            let lhs = inline_expr(arena, a, texture_count)?;
            let rhs = inline_expr(arena, b, texture_count)?;
            match op {
                BinaryOp::Mod => format!("mod({}, {})", lhs, rhs),
                _ => format!("({} {} {})", lhs, op.glsl(), rhs),
            }
        }
        Node::Construct(construct_ty, args) => {
            let mut values = Vec::new();
            for arg in args {
                values.push(inline_expr(arena, arg, texture_count)?);
            }
            format!("{}({})", construct_ty.glsl(), values.join(", "))
        }
        Node::Call(Func::Select, args) => {
            let cond = inline_expr(arena, args[0], texture_count)?;
            let yes = inline_expr(arena, args[1], texture_count)?;
            let no = inline_expr(arena, args[2], texture_count)?;
            format!("({} ? {} : {})", cond, yes, no)
        }
        Node::Call(func, args) => {
            let mut values = Vec::new();
            for arg in args {
                values.push(inline_expr(arena, arg, texture_count)?);
            }
            format!("{}({})", func.glsl(), values.join(", "))
        }
        Node::Swizzle(inner, indices) => {
            let base = inline_expr(arena, inner, texture_count)?;
            format!("{}.{}", base, swizzle_suffix(&indices))
        }
        Node::Texture(coord, slot, linear) => {
            let uv = inline_expr(arena, coord, texture_count)?;
            texture_expr(texture_count, slot, linear, &uv)?
        }
    })
}

fn texture_expr(
    texture_count: usize,
    slot: Option<usize>,
    linear: bool,
    uv: &str,
) -> Result<String, String> {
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
    Ok(format!(
        "texture(sampler2D({}, {}), {})",
        texture, sampler, uv
    ))
}

fn swizzle_suffix(indices: &[u8]) -> String {
    indices
        .iter()
        .map(|i| match i {
            0 => 'x',
            1 => 'y',
            2 => 'z',
            3 => 'w',
            _ => 'x',
        })
        .collect()
}

fn emit_statements(
    arena: &Arena,
    statements: &[Stmt],
    texture_count: usize,
    next_temp: &mut usize,
    lines: &mut Vec<String>,
    indent: usize,
) -> Result<(), String> {
    for stmt in statements {
        emit_stmt(arena, stmt, texture_count, next_temp, lines, indent)?;
        if matches!(stmt, Stmt::Break | Stmt::Continue) {
            break;
        }
    }
    Ok(())
}

fn emit_stmt(
    arena: &Arena,
    stmt: &Stmt,
    texture_count: usize,
    next_temp: &mut usize,
    lines: &mut Vec<String>,
    indent: usize,
) -> Result<(), String> {
    let pad = "    ".repeat(indent);
    match stmt {
        Stmt::Assign { var, expr } => {
            let mut cache = HashMap::new();
            let value = emit(arena, *expr, texture_count, &mut cache, next_temp, lines)?;
            lines.push(format!("{}v{} = {};", pad, var, value));
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            let condition = inline_expr(arena, *cond, texture_count)?;
            lines.push(format!("{}if ({}) {{", pad, condition));
            emit_statements(
                arena,
                then_body,
                texture_count,
                next_temp,
                lines,
                indent + 1,
            )?;
            if else_body.is_empty() {
                lines.push(format!("{}}}", pad));
            } else {
                lines.push(format!("{}}} else {{", pad));
                emit_statements(
                    arena,
                    else_body,
                    texture_count,
                    next_temp,
                    lines,
                    indent + 1,
                )?;
                lines.push(format!("{}}}", pad));
            }
        }
        Stmt::While { cond, body } => {
            let condition = inline_expr(arena, *cond, texture_count)?;
            lines.push(format!("{}while ({}) {{", pad, condition));
            emit_statements(arena, body, texture_count, next_temp, lines, indent + 1)?;
            lines.push(format!("{}}}", pad));
        }
        Stmt::For {
            var,
            start,
            stop,
            step,
            body,
        } => {
            let var_ty = arena
                .vars()
                .get(*var)
                .ok_or_else(|| format!("unknown loop variable {}", var))?
                .ty;
            let start = inline_expr(arena, *start, texture_count)?;
            let stop = inline_expr(arena, *stop, texture_count)?;
            let descending = matches!(
                arena.get(*step),
                Node::Const(Ty::Scalar, values) if values.first().is_some_and(|value| *value < 0.0)
            );
            let step = inline_expr(arena, *step, texture_count)?;
            let cmp = if descending { '>' } else { '<' };
            lines.push(format!(
                "{}for ({} v{} = {}; v{} {} {}; v{} += {}) {{",
                pad,
                var_ty.glsl(),
                var,
                start,
                var,
                cmp,
                stop,
                var,
                step
            ));
            emit_statements(arena, body, texture_count, next_temp, lines, indent + 1)?;
            lines.push(format!("{}}}", pad));
        }
        Stmt::Break => lines.push(format!("{}break;", pad)),
        Stmt::Continue => lines.push(format!("{}continue;", pad)),
    }
    Ok(())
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
