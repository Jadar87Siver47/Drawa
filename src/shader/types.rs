#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Bool,
    Scalar,
    Vec2,
    Vec3,
    Vec4,
}

impl Ty {
    pub fn glsl(self) -> &'static str {
        match self {
            Ty::Bool => "bool",
            Ty::Scalar => "float",
            Ty::Vec2 => "vec2",
            Ty::Vec3 => "vec3",
            Ty::Vec4 => "vec4",
        }
    }

    pub fn components(self) -> usize {
        match self {
            Ty::Bool => 1,
            Ty::Scalar => 1,
            Ty::Vec2 => 2,
            Ty::Vec3 => 3,
            Ty::Vec4 => 4,
        }
    }

    pub fn is_numeric(self) -> bool {
        self != Ty::Bool
    }

    pub fn is_vector(self) -> bool {
        matches!(self, Ty::Vec2 | Ty::Vec3 | Ty::Vec4)
    }

    pub fn from_components(n: usize) -> Option<Self> {
        match n {
            1 => Some(Ty::Scalar),
            2 => Some(Ty::Vec2),
            3 => Some(Ty::Vec3),
            4 => Some(Ty::Vec4),
            _ => None,
        }
    }
}

pub fn common_ty(a: Ty, b: Ty) -> Option<Ty> {
    if a == b {
        return Some(a);
    }
    if !a.is_numeric() || !b.is_numeric() {
        return None;
    }
    if a == Ty::Scalar {
        return Some(b);
    }
    if b == Ty::Scalar {
        return Some(a);
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Expr(pub usize);

#[derive(Clone, Debug)]
pub struct VarInfo {
    pub ty: Ty,
    pub loop_var: bool,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Assign {
        var: usize,
        expr: Expr,
    },
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    For {
        var: usize,
        start: Expr,
        stop: Expr,
        step: Expr,
        body: Vec<Stmt>,
    },
    Break,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Atan,
    Abs,
    Sign,
    Floor,
    Ceil,
    Fract,
    Sqrt,
    Exp,
    Log,
    Pow,
    Min,
    Max,
    Clamp,
    Mix,
    Smoothstep,
    Step,
    Dot,
    Cross,
    Length,
    Distance,
    Normalize,
    Reflect,
    Select,
    SdfCircle,
    SdfBox,
    SdfRoundBox,
    SdfSegment,
    SdfCapsule,
    SdfRing,
    SdfEllipse,
    SdfTriangle,
    SdfHexagon,
    SdfStar,
    SdfRhombus,
    SdfSmin,
    SdfSmax,
    SdfFill,
    SdfOutline,
}

impl Func {
    pub fn glsl(self) -> &'static str {
        match self {
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Atan => "atan",
            Func::Abs => "abs",
            Func::Sign => "sign",
            Func::Floor => "floor",
            Func::Ceil => "ceil",
            Func::Fract => "fract",
            Func::Sqrt => "sqrt",
            Func::Exp => "exp",
            Func::Log => "log",
            Func::Pow => "pow",
            Func::Min => "min",
            Func::Max => "max",
            Func::Clamp => "clamp",
            Func::Mix => "mix",
            Func::Smoothstep => "smoothstep",
            Func::Step => "step",
            Func::Dot => "dot",
            Func::Cross => "cross",
            Func::Length => "length",
            Func::Distance => "distance",
            Func::Normalize => "normalize",
            Func::Reflect => "reflect",
            Func::Select => "select",
            Func::SdfCircle => "sd_circle",
            Func::SdfBox => "sd_box",
            Func::SdfRoundBox => "sd_round_box",
            Func::SdfSegment => "sd_segment",
            Func::SdfCapsule => "sd_capsule",
            Func::SdfRing => "sd_ring",
            Func::SdfEllipse => "sd_ellipse",
            Func::SdfTriangle => "sd_triangle",
            Func::SdfHexagon => "sd_hexagon",
            Func::SdfStar => "sd_star5",
            Func::SdfRhombus => "sd_rhombus",
            Func::SdfSmin => "sd_smin",
            Func::SdfSmax => "sd_smax",
            Func::SdfFill => "sd_fill",
            Func::SdfOutline => "sd_outline",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Uv,
    Pixel,
    Resolution,
    Time,
    Delta,
}

impl Builtin {
    pub fn ty(self) -> Ty {
        match self {
            Builtin::Uv | Builtin::Pixel | Builtin::Resolution => Ty::Vec2,
            Builtin::Time | Builtin::Delta => Ty::Scalar,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Node {
    Const(Ty, Vec<f32>),
    Uniform(usize, Ty),
    Builtin(Builtin),
    Unary(UnaryOp, Expr),
    Binary(BinaryOp, Expr, Expr),
    Construct(Ty, Vec<Expr>),
    Call(Func, Vec<Expr>),
    Swizzle(Expr, Vec<u8>),
    Texture(Expr, Option<usize>, bool),
    Var(usize),
}

#[derive(Default, Debug)]
pub struct Arena {
    nodes: Vec<Node>,
    vars: Vec<VarInfo>,
    statements: Vec<Stmt>,
    loop_depth: usize,
}

impl Arena {
    pub fn add(&mut self, node: Node) -> Expr {
        let id = self.nodes.len();
        self.nodes.push(node);
        Expr(id)
    }

    pub fn get(&self, expr: Expr) -> &Node {
        &self.nodes[expr.0]
    }

    pub fn add_var(&mut self, ty: Ty, loop_var: bool) -> usize {
        let slot = self.vars.len();
        self.vars.push(VarInfo { ty, loop_var });
        slot
    }

    pub fn vars(&self) -> &[VarInfo] {
        &self.vars
    }

    pub fn push_stmt(&mut self, stmt: Stmt) {
        self.statements.push(stmt);
    }

    pub fn statements(&self) -> &[Stmt] {
        &self.statements
    }

    pub fn take_statements(&mut self) -> Vec<Stmt> {
        std::mem::take(&mut self.statements)
    }

    pub fn restore_statements(&mut self, statements: Vec<Stmt>) {
        self.statements = statements;
    }

    pub fn enter_loop(&mut self) {
        self.loop_depth += 1;
    }

    pub fn exit_loop(&mut self) {
        self.loop_depth = self.loop_depth.saturating_sub(1);
    }

    pub fn in_loop(&self) -> bool {
        self.loop_depth > 0
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn ty(&self, expr: Expr) -> Result<Ty, String> {
        match self.get(expr) {
            Node::Const(ty, _) | Node::Uniform(_, ty) => Ok(*ty),
            Node::Builtin(b) => Ok(b.ty()),
            Node::Unary(op, inner) => {
                let ty = self.ty(*inner)?;
                match op {
                    UnaryOp::Neg if ty.is_numeric() => Ok(ty),
                    UnaryOp::Not if ty == Ty::Bool => Ok(Ty::Bool),
                    _ => Err(format!("invalid unary operand type {}", ty.glsl())),
                }
            }
            Node::Binary(op, a, b) => {
                let ta = self.ty(*a)?;
                let tb = self.ty(*b)?;
                match op {
                    BinaryOp::Add
                    | BinaryOp::Sub
                    | BinaryOp::Mul
                    | BinaryOp::Div
                    | BinaryOp::Mod => common_ty(ta, tb).ok_or_else(|| {
                        format!("cannot {} {} and {}", op.glsl(), ta.glsl(), tb.glsl())
                    }),
                    BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge => {
                        if ta == Ty::Scalar && tb == Ty::Scalar {
                            Ok(Ty::Bool)
                        } else {
                            Err(format!(
                                "comparison requires scalars, got {} and {}",
                                ta.glsl(),
                                tb.glsl()
                            ))
                        }
                    }
                    BinaryOp::And | BinaryOp::Or => {
                        if ta == Ty::Bool && tb == Ty::Bool {
                            Ok(Ty::Bool)
                        } else {
                            Err(format!(
                                "logical operator requires bool, got {} and {}",
                                ta.glsl(),
                                tb.glsl()
                            ))
                        }
                    }
                }
            }
            Node::Construct(ty, args) => {
                let mut total = 0;
                for arg in args {
                    let arg_ty = self.ty(*arg)?;
                    if !arg_ty.is_numeric() {
                        return Err("cannot construct vector from bool".into());
                    }
                    total += arg_ty.components();
                }
                if total == ty.components() {
                    Ok(*ty)
                } else {
                    Err(format!(
                        "vector constructor expects {} components, got {}",
                        ty.components(),
                        total
                    ))
                }
            }
            Node::Call(f, args) => self.call_ty(*f, args),
            Node::Swizzle(inner, indices) => {
                let ty = self.ty(*inner)?;
                if !ty.is_vector() {
                    return Err(format!("cannot swizzle {}", ty.glsl()));
                }
                if indices.is_empty() || indices.len() > 4 {
                    return Err("swizzle must contain 1 to 4 components".into());
                }
                let limit = ty.components() as u8;
                if indices.iter().any(|i| *i >= limit) {
                    return Err(format!("swizzle out of range for {}", ty.glsl()));
                }
                Ty::from_components(indices.len()).ok_or_else(|| "invalid swizzle size".into())
            }
            Node::Texture(coord, _, _) => {
                if self.ty(*coord)? == Ty::Vec2 {
                    Ok(Ty::Vec4)
                } else {
                    Err("texture coordinate must be vec2".into())
                }
            }
            Node::Var(slot) => self
                .vars
                .get(*slot)
                .map(|var| var.ty)
                .ok_or_else(|| format!("unknown shader variable {}", slot)),
        }
    }

    fn call_ty(&self, f: Func, args: &[Expr]) -> Result<Ty, String> {
        let tys: Vec<Ty> = args.iter().map(|e| self.ty(*e)).collect::<Result<_, _>>()?;
        match f {
            Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Abs
            | Func::Sign
            | Func::Floor
            | Func::Ceil
            | Func::Fract
            | Func::Sqrt
            | Func::Exp
            | Func::Log
            | Func::Normalize => {
                if tys.len() != 1 || !tys[0].is_numeric() {
                    Err(format!("{} expects one numeric argument", f.glsl()))
                } else {
                    Ok(tys[0])
                }
            }
            Func::Length => {
                if tys.len() == 1 && tys[0].is_vector() {
                    Ok(Ty::Scalar)
                } else {
                    Err("length expects one vector argument".into())
                }
            }
            Func::Distance => {
                if tys.len() == 2 && tys[0].is_vector() && tys[0] == tys[1] {
                    Ok(Ty::Scalar)
                } else {
                    Err("distance expects two matching vector arguments".into())
                }
            }
            Func::Dot => {
                if tys.len() == 2 && tys[0].is_vector() && tys[0] == tys[1] {
                    Ok(Ty::Scalar)
                } else {
                    Err("dot expects two matching vector arguments".into())
                }
            }
            Func::Cross => {
                if tys.len() == 2 && tys[0] == Ty::Vec3 && tys[1] == Ty::Vec3 {
                    Ok(Ty::Vec3)
                } else {
                    Err("cross expects two vec3 arguments".into())
                }
            }
            Func::Reflect => {
                if tys.len() == 2 && tys[0].is_vector() && tys[0] == tys[1] {
                    Ok(tys[0])
                } else {
                    Err("reflect expects two matching vector arguments".into())
                }
            }
            Func::Pow | Func::Min | Func::Max | Func::Step | Func::Atan => {
                if tys.len() != 2 {
                    return Err(format!("{} expects two arguments", f.glsl()));
                }
                let mut out = common_ty(tys[0], tys[1])
                    .ok_or_else(|| format!("invalid {} operands", f.glsl()))?;
                if f == Func::Step && tys[0] == Ty::Scalar && tys[1].is_vector() {
                    out = tys[1];
                }
                Ok(out)
            }
            Func::Clamp | Func::Mix => {
                if tys.len() != 3 {
                    return Err(format!("{} expects three arguments", f.glsl()));
                }
                let mut common = common_ty(tys[0], tys[1])
                    .ok_or_else(|| format!("invalid {} operands", f.glsl()))?;
                if f == Func::Mix && tys[2] == Ty::Scalar {
                    return Ok(common);
                }
                common = common_ty(common, tys[2])
                    .ok_or_else(|| format!("invalid {} operands", f.glsl()))?;
                Ok(common)
            }
            Func::Smoothstep => {
                if tys.len() != 3 {
                    return Err("smoothstep expects three arguments".into());
                }
                if tys[0] == Ty::Scalar && tys[1] == Ty::Scalar && tys[2].is_numeric() {
                    Ok(tys[2])
                } else {
                    let a = common_ty(tys[0], tys[1]).ok_or("invalid smoothstep edges")?;
                    common_ty(a, tys[2]).ok_or_else(|| "invalid smoothstep operands".into())
                }
            }
            Func::Select => {
                if tys.len() != 3 || tys[0] != Ty::Bool {
                    return Err("select expects bool, a, b".into());
                }
                common_ty(tys[1], tys[2]).ok_or_else(|| "select branches must match".into())
            }
            Func::SdfCircle => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Scalar],
                "sdfcircle expects point, center, radius",
            ),
            Func::SdfBox => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Vec2],
                "sdfbox expects point, center, half_size",
            ),
            Func::SdfRoundBox => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Vec2, Ty::Scalar],
                "sdfroundbox expects point, center, half_size, radius",
            ),
            Func::SdfSegment => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Vec2],
                "sdfsegment expects point, a, b",
            ),
            Func::SdfCapsule => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Vec2, Ty::Scalar],
                "sdfcapsule expects point, a, b, radius",
            ),
            Func::SdfRing => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Scalar, Ty::Scalar],
                "sdfring expects point, center, radius, thickness",
            ),
            Func::SdfEllipse => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Vec2],
                "sdfellipse expects point, center, radii",
            ),
            Func::SdfTriangle => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Vec2, Ty::Vec2],
                "sdftriangle expects point, a, b, c",
            ),
            Func::SdfHexagon => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Scalar],
                "sdfhexagon expects point, center, radius",
            ),
            Func::SdfStar => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Scalar, Ty::Scalar],
                "sdfstar expects point, center, radius, inner",
            ),
            Func::SdfRhombus => sdf_scalar(
                &tys,
                &[Ty::Vec2, Ty::Vec2, Ty::Scalar],
                "sdfrhombus expects point, center, radius",
            ),
            Func::SdfSmin => sdf_scalar(
                &tys,
                &[Ty::Scalar, Ty::Scalar, Ty::Scalar],
                "smin expects distance, distance, smoothness",
            ),
            Func::SdfSmax => sdf_scalar(
                &tys,
                &[Ty::Scalar, Ty::Scalar, Ty::Scalar],
                "smax expects distance, distance, smoothness",
            ),
            Func::SdfFill => sdf_scalar(
                &tys,
                &[Ty::Scalar, Ty::Scalar],
                "sdffill expects distance, softness",
            ),
            Func::SdfOutline => sdf_scalar(
                &tys,
                &[Ty::Scalar, Ty::Scalar, Ty::Scalar],
                "sdfoutline expects distance, width, softness",
            ),
        }
    }
}

fn sdf_scalar(tys: &[Ty], expected: &[Ty], message: &str) -> Result<Ty, String> {
    if tys != expected {
        return Err(message.into());
    }
    Ok(Ty::Scalar)
}

impl BinaryOp {
    pub fn glsl(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Mod => "mod",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
        }
    }
}

pub fn swizzle_index(ty: Ty, ch: char) -> Option<u8> {
    let names = match ty {
        Ty::Vec2 => ["xy", "rg", "st"],
        Ty::Vec3 => ["xyz", "rgb", "stp"],
        Ty::Vec4 => ["xyzw", "rgba", "stpq"],
        _ => return None,
    };
    for name in names {
        if let Some(pos) = name.find(ch) {
            return Some(pos as u8);
        }
    }
    None
}

#[derive(Clone, Debug)]
pub struct Uniform {
    pub name: String,
    pub glsl_name: String,
    pub ty: Ty,
    pub default: [f32; 4],
}
