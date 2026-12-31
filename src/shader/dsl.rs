use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use mlua::{
    Error, FromLua, Function, IntoLua, Lua, MetaMethod, MultiValue, Table, UserData,
    UserDataMethods, Value, Variadic,
};

use crate::shader::codegen::{MAX_TEXTURES, MAX_UNIFORMS, generate};
use crate::shader::transpile::transpile_shader_source;
use crate::shader::types::{
    Arena, BinaryOp, Builtin, Expr, Func, Node, Stmt, Ty, UnaryOp, Uniform, swizzle_index,
};

type SharedArena = Rc<RefCell<Arena>>;

#[derive(Clone, Debug)]
pub struct TextureBinding {
    pub name: String,
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct ShaderSpec {
    name: String,
    uniforms: Vec<Uniform>,
    textures: Vec<TextureBinding>,
    values: Vec<[f32; 4]>,
    glsl: String,
}

impl ShaderSpec {
    pub fn raw(name: String, glsl: String) -> Self {
        Self {
            name,
            uniforms: Vec::new(),
            textures: Vec::new(),
            values: Vec::new(),
            glsl,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn uniforms(&self) -> &[Uniform] {
        &self.uniforms
    }

    pub fn textures(&self) -> &[TextureBinding] {
        &self.textures
    }

    pub fn values(&self) -> &[[f32; 4]] {
        &self.values
    }

    pub fn values_mut(&mut self) -> &mut [[f32; 4]] {
        &mut self.values
    }

    pub fn glsl(&self) -> &str {
        &self.glsl
    }

    pub fn set_uniform(&mut self, name: &str, values: [f32; 4]) -> bool {
        let Some(slot) = self.uniforms.iter().position(|u| u.name == name) else {
            return false;
        };
        self.values[slot] = values;
        true
    }
}

#[derive(Clone)]
struct ExprHandle {
    arena: SharedArena,
    expr: Expr,
}

#[derive(Clone)]
struct BranchHandle {
    arena: SharedArena,
    cond: Option<Expr>,
    body: Vec<Stmt>,
    next: Option<Box<BranchHandle>>,
}

impl UserData for BranchHandle {}

struct ShaderEnv {
    arena: SharedArena,
    textures: Rc<HashMap<String, usize>>,
}

struct UniformProxy {
    arena: SharedArena,
    slots: Rc<HashMap<String, (usize, Ty)>>,
}

fn runtime<T>(message: impl Into<String>) -> mlua::Result<T> {
    Err(Error::RuntimeError(message.into()))
}

fn expr_value(lua: &Lua, arena: &SharedArena, expr: Expr) -> mlua::Result<Value> {
    ExprHandle {
        arena: arena.clone(),
        expr,
    }
    .into_lua(lua)
}

fn capture_block<T>(
    arena: &SharedArena,
    f: impl FnOnce() -> mlua::Result<T>,
) -> mlua::Result<(T, Vec<Stmt>)> {
    let saved = arena.borrow_mut().take_statements();
    let result = f();
    let body = arena.borrow_mut().take_statements();
    arena.borrow_mut().restore_statements(saved);
    Ok((result?, body))
}

fn number_value(value: &Value) -> Option<f32> {
    if let Some(n) = value.as_number() {
        return Some(n as f32);
    }
    value.as_integer().map(|i| i as f32)
}

fn to_expr(_lua: &Lua, value: Value, arena: &SharedArena) -> mlua::Result<Expr> {
    if let Some(n) = number_value(&value) {
        return Ok(arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![n])));
    }
    if let Some(flag) = value.as_boolean() {
        return Ok(arena
            .borrow_mut()
            .add(Node::Const(Ty::Bool, vec![if flag { 1.0 } else { 0.0 }])));
    }
    if let Some(ud) = value.as_userdata() {
        let handle = ud.borrow::<ExprHandle>()?;
        if !Rc::ptr_eq(&handle.arena, arena) {
            return runtime("shader expression belongs to a different shader");
        }
        return Ok(handle.expr);
    }
    if let Some(table) = value.as_table() {
        let mut args = Vec::new();
        for item in table.clone().sequence_values::<Value>() {
            args.push(to_expr(_lua, item?, arena)?);
        }
        if (1..=4).contains(&args.len()) {
            let ty = Ty::from_components(args.len()).unwrap();
            return Ok(arena.borrow_mut().add(Node::Construct(ty, args)));
        }
        return runtime("shader table must contain 1 to 4 numeric components");
    }
    runtime("expected shader expression, number, or numeric table")
}

fn bool_expr(lua: &Lua, value: Value, arena: &SharedArena, context: &str) -> mlua::Result<Expr> {
    let expr = to_expr(lua, value, arena)?;
    let ty = arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
    if ty != Ty::Bool {
        return runtime(format!(
            "{} condition must be bool; use s.eq/s.lt/s.gt/...",
            context
        ));
    }
    Ok(expr)
}

fn scalar_expr(lua: &Lua, value: Value, arena: &SharedArena, context: &str) -> mlua::Result<Expr> {
    let expr = to_expr(lua, value, arena)?;
    let ty = arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
    if ty != Ty::Scalar {
        return runtime(format!("{} expects a float", context));
    }
    Ok(expr)
}

fn body_function(value: &Value, context: &str) -> mlua::Result<Function> {
    value
        .as_function()
        .cloned()
        .ok_or_else(|| Error::RuntimeError(format!("{} body must be a function", context)))
}

fn run_body(arena: &SharedArena, body: &Function) -> mlua::Result<Vec<Stmt>> {
    let (_, statements) = capture_block(arena, || {
        let _ = body.call::<MultiValue>(())?;
        Ok(())
    })?;
    Ok(statements)
}

fn capture_loop_body<T>(
    arena: &SharedArena,
    f: impl FnOnce() -> mlua::Result<T>,
) -> mlua::Result<T> {
    arena.borrow_mut().enter_loop();
    let result = f();
    arena.borrow_mut().exit_loop();
    result
}

fn loop_control_value(lua: &Lua, arena: &SharedArena, is_break: bool) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |_, args| {
        if !args.is_empty() {
            return runtime(if is_break {
                "loop_break takes no arguments"
            } else {
                "loop_continue takes no arguments"
            });
        }
        if !arena.borrow().in_loop() {
            return runtime(if is_break {
                "loop_break outside loop"
            } else {
                "loop_continue outside loop"
            });
        }
        arena.borrow_mut().push_stmt(if is_break {
            Stmt::Break
        } else {
            Stmt::Continue
        });
        Ok(Value::Nil)
    })
}

fn branch_to_stmts(branch: BranchHandle) -> Vec<Stmt> {
    match branch.cond {
        None => branch.body,
        Some(cond) => {
            let else_body = branch
                .next
                .map(|next| branch_to_stmts(*next))
                .unwrap_or_default();
            vec![Stmt::If {
                cond,
                then_body: branch.body,
                else_body,
            }]
        }
    }
}

fn branch_from_value(arena: &SharedArena, value: Value) -> mlua::Result<Option<BranchHandle>> {
    if value.is_nil() {
        return Ok(None);
    }
    if let Some(function) = value.as_function() {
        let body = run_body(arena, function)?;
        return Ok(Some(BranchHandle {
            arena: arena.clone(),
            cond: None,
            body,
            next: None,
        }));
    }
    if let Some(userdata) = value.as_userdata() {
        if let Ok(branch) = userdata.borrow::<BranchHandle>() {
            let branch = branch.clone();
            if !Rc::ptr_eq(&branch.arena, arena) {
                return runtime("shader branch belongs to a different shader");
            }
            return Ok(Some(branch));
        }
        return Ok(None);
    }
    Ok(None)
}

fn var_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != 1 {
            return runtime("var expects one initial value");
        }
        let init = to_expr(lua, args[0].clone(), &arena)?;
        let ty = arena.borrow().ty(init).map_err(Error::RuntimeError)?;
        let slot = arena.borrow_mut().add_var(ty, false);
        let expr = arena.borrow_mut().add(Node::Var(slot));
        arena.borrow_mut().push_stmt(Stmt::Assign {
            var: slot,
            expr: init,
        });
        expr_value(lua, &arena, expr)
    })
}

fn if_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() < 2 {
            return runtime("if expects condition and body");
        }
        let cond = bool_expr(lua, args[0].clone(), &arena, "if")?;
        let body = body_function(&args[1], "if")?;
        let then_body = run_body(&arena, &body)?;

        let else_body = if args.len() == 2 {
            Vec::new()
        } else if args.len() == 3 {
            match &args[2] {
                Value::Function(func) => run_body(&arena, func)?,
                value => match branch_from_value(&arena, value.clone())? {
                    Some(branch) => branch_to_stmts(branch),
                    None => Vec::new(),
                },
            }
        } else {
            // Chain form: (cond, body, cond2, body2, ..., [elseBody])
            let mut index = 2usize;
            let mut pending: Option<Expr> = None;
            let mut current: Option<BranchHandle> = None;
            while index < args.len() {
                let value = args[index].clone();
                index += 1;
                if index == args.len()
                    && let Value::Function(func) = &value
                {
                    let statements = run_body(&arena, func)?;
                    let else_branch = BranchHandle {
                        arena: arena.clone(),
                        cond: None,
                        body: statements,
                        next: None,
                    };
                    current = Some(match current {
                        Some(prev) => append_branch(prev, else_branch),
                        None => else_branch,
                    });
                    break;
                }
                if pending.is_none() {
                    if let Some(branch) = branch_from_value(&arena, value.clone())? {
                        current = Some(match current {
                            Some(prev) => append_branch(prev, branch),
                            None => branch,
                        });
                    } else {
                        pending = Some(bool_expr(lua, value, &arena, "if")?);
                    }
                } else {
                    let func = body_function(&value, "if")?;
                    let statements = run_body(&arena, &func)?;
                    let branch = BranchHandle {
                        arena: arena.clone(),
                        cond: pending.take(),
                        body: statements,
                        next: None,
                    };
                    current = Some(match current {
                        Some(prev) => append_branch(prev, branch),
                        None => branch,
                    });
                }
            }
            if pending.is_some() {
                return runtime("if chain is missing a body function");
            }
            match current {
                Some(branch) => branch_to_stmts(branch),
                None => Vec::new(),
            }
        };

        arena.borrow_mut().push_stmt(Stmt::If {
            cond,
            then_body,
            else_body,
        });
        Ok(Value::Nil)
    })
}

fn append_branch(mut head: BranchHandle, tail: BranchHandle) -> BranchHandle {
    let mut next_slot = &mut head.next;
    while next_slot.is_some() {
        next_slot = &mut next_slot.as_mut().unwrap().next;
    }
    *next_slot = Some(Box::new(tail));
    head
}

fn elif_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if !(2..=3).contains(&args.len()) {
            return runtime("elif expects condition, body, [else]");
        }
        let cond = bool_expr(lua, args[0].clone(), &arena, "elif")?;
        let body = body_function(&args[1], "elif")?;
        let then_body = run_body(&arena, &body)?;
        let next = match args.get(2) {
            Some(value) => branch_from_value(&arena, value.clone())?.map(Box::new),
            None => None,
        };
        let branch = BranchHandle {
            arena: arena.clone(),
            cond: Some(cond),
            body: then_body,
            next,
        };
        branch.into_lua(lua)
    })
}

fn else_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != 1 {
            return runtime("else expects one body function");
        }
        let body = body_function(&args[0], "else")?;
        let statements = run_body(&arena, &body)?;
        let branch = BranchHandle {
            arena: arena.clone(),
            cond: None,
            body: statements,
            next: None,
        };
        branch.into_lua(lua)
    })
}

fn while_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != 2 {
            return runtime("while expects condition and body");
        }
        let cond = bool_expr(lua, args[0].clone(), &arena, "while")?;
        let body = body_function(&args[1], "while")?;
        let body = capture_loop_body(&arena, || run_body(&arena, &body))?;
        arena.borrow_mut().push_stmt(Stmt::While { cond, body });
        Ok(Value::Nil)
    })
}

fn for_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        let (start_arg, stop_arg, step_arg, body_arg) = match args.as_slice() {
            [stop, body] if body.as_function().is_some() => {
                (Value::Number(0.0), stop.clone(), None, body.clone())
            }
            [start, stop, body] if body.as_function().is_some() => {
                (start.clone(), stop.clone(), None, body.clone())
            }
            [start, stop, step, body] => (
                start.clone(),
                stop.clone(),
                Some(step.clone()),
                body.clone(),
            ),
            _ => {
                return runtime(
                    "for expects (stop, body), (start, stop, body), or (start, stop, step, body)",
                );
            }
        };
        let start = scalar_expr(lua, start_arg, &arena, "for start")?;
        let stop = scalar_expr(lua, stop_arg, &arena, "for stop")?;
        let step = match step_arg {
            Some(value) => scalar_expr(lua, value, &arena, "for step")?,
            None => arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![1.0])),
        };
        let invalid_step = match arena.borrow().get(step) {
            Node::Const(Ty::Scalar, values) => values.first().copied().unwrap_or(0.0) == 0.0,
            _ => false,
        };
        if invalid_step {
            return runtime("for step must not be zero");
        }
        let body = body_function(&body_arg, "for")?;
        let slot = arena.borrow_mut().add_var(Ty::Scalar, true);
        let item = arena.borrow_mut().add(Node::Var(slot));
        let item_value = expr_value(lua, &arena, item)?;
        let body = capture_loop_body(&arena, || {
            let (_, body) = capture_block(&arena, || {
                let _ = body.call::<MultiValue>(item_value)?;
                Ok(())
            })?;
            Ok(body)
        })?;
        arena.borrow_mut().push_stmt(Stmt::For {
            var: slot,
            start,
            stop,
            step,
            body,
        });
        Ok(Value::Nil)
    })
}

fn binary_expr(
    lua: &Lua,
    args: (Value, Value),
    arena: &SharedArena,
    op: BinaryOp,
) -> mlua::Result<Value> {
    let lhs = to_expr(lua, args.0, arena)?;
    let rhs = to_expr(lua, args.1, arena)?;
    let expr = arena.borrow_mut().add(Node::Binary(op, lhs, rhs));
    expr_value(lua, arena, expr)
}

impl UserData for ExprHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("set", |lua, this, value: Value| {
            let ty = this
                .arena
                .borrow()
                .ty(this.expr)
                .map_err(Error::RuntimeError)?;
            let slot = match this.arena.borrow().get(this.expr) {
                Node::Var(slot) => *slot,
                _ => return runtime("set expects a shader variable from s.var"),
            };
            let expr = to_expr(lua, value, &this.arena)?;
            let value_ty = this.arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
            if value_ty != ty {
                return runtime(format!(
                    "shader variable expects {}, got {}",
                    ty.glsl(),
                    value_ty.glsl()
                ));
            }
            this.arena
                .borrow_mut()
                .push_stmt(Stmt::Assign { var: slot, expr });
            Ok(())
        });
        methods.add_meta_function(MetaMethod::Add, |lua, args: (Value, Value)| {
            let arena = match args.0.as_userdata() {
                Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                None => match args.1.as_userdata() {
                    Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                    None => return runtime("shader expression required"),
                },
            };
            binary_expr(lua, args, &arena, BinaryOp::Add)
        });
        methods.add_meta_function(MetaMethod::Sub, |lua, args: (Value, Value)| {
            let arena = match args.0.as_userdata() {
                Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                None => match args.1.as_userdata() {
                    Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                    None => return runtime("shader expression required"),
                },
            };
            binary_expr(lua, args, &arena, BinaryOp::Sub)
        });
        methods.add_meta_function(MetaMethod::Mul, |lua, args: (Value, Value)| {
            let arena = match args.0.as_userdata() {
                Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                None => match args.1.as_userdata() {
                    Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                    None => return runtime("shader expression required"),
                },
            };
            binary_expr(lua, args, &arena, BinaryOp::Mul)
        });
        methods.add_meta_function(MetaMethod::Div, |lua, args: (Value, Value)| {
            let arena = match args.0.as_userdata() {
                Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                None => match args.1.as_userdata() {
                    Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                    None => return runtime("shader expression required"),
                },
            };
            binary_expr(lua, args, &arena, BinaryOp::Div)
        });
        methods.add_meta_function(MetaMethod::Mod, |lua, args: (Value, Value)| {
            let arena = match args.0.as_userdata() {
                Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                None => match args.1.as_userdata() {
                    Some(ud) => ud.borrow::<ExprHandle>()?.arena.clone(),
                    None => return runtime("shader expression required"),
                },
            };
            binary_expr(lua, args, &arena, BinaryOp::Mod)
        });
        methods.add_meta_function(MetaMethod::Unm, |lua, value: Value| {
            let arena = value
                .as_userdata()
                .ok_or_else(|| Error::RuntimeError("shader expression required".into()))?
                .borrow::<ExprHandle>()?
                .arena
                .clone();
            let inner = to_expr(lua, value, &arena)?;
            let expr = arena.borrow_mut().add(Node::Unary(UnaryOp::Neg, inner));
            expr_value(lua, &arena, expr)
        });
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            let ty = this
                .arena
                .borrow()
                .ty(this.expr)
                .map_err(Error::RuntimeError)?;
            let mut indices = Vec::new();
            for ch in key.chars() {
                indices.push(swizzle_index(ty, ch).ok_or_else(|| {
                    Error::RuntimeError(format!("invalid swizzle '{}' for {}", key, ty.glsl()))
                })?);
            }
            if indices.is_empty() || indices.len() > 4 {
                return runtime("swizzle must contain 1 to 4 components");
            }
            let expr = this
                .arena
                .borrow_mut()
                .add(Node::Swizzle(this.expr, indices));
            expr_value(lua, &this.arena, expr)
        });
    }
}

fn make_fn<F>(lua: &Lua, f: F) -> mlua::Result<Value>
where
    F: Fn(&Lua, Variadic<Value>) -> mlua::Result<Value> + 'static,
{
    lua.create_function(f)?.into_lua(lua)
}

fn func_value(lua: &Lua, arena: &SharedArena, func: Func, arity: usize) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != arity {
            return runtime(format!("{} expects {} arguments", func.glsl(), arity));
        }
        let mut exprs = Vec::new();
        for arg in args {
            exprs.push(to_expr(lua, arg, &arena)?);
        }
        let expr = arena.borrow_mut().add(Node::Call(func, exprs));
        expr_value(lua, &arena, expr)
    })
}

fn compare_value(lua: &Lua, arena: &SharedArena, op: BinaryOp) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != 2 {
            return runtime("comparison expects two arguments");
        }
        let lhs = to_expr(lua, args[0].clone(), &arena)?;
        let rhs = to_expr(lua, args[1].clone(), &arena)?;
        let expr = arena.borrow_mut().add(Node::Binary(op, lhs, rhs));
        arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
        expr_value(lua, &arena, expr)
    })
}

fn not_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != 1 {
            return runtime("not expects one argument");
        }
        let inner = to_expr(lua, args[0].clone(), &arena)?;
        let expr = arena.borrow_mut().add(Node::Unary(UnaryOp::Not, inner));
        arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
        expr_value(lua, &arena, expr)
    })
}

fn coerce_vec4(lua: &Lua, value: Value, arena: &SharedArena) -> mlua::Result<Expr> {
    let root = to_expr(lua, value, arena)?;
    let root_ty = arena.borrow().ty(root).map_err(Error::RuntimeError)?;
    Ok(match root_ty {
        Ty::Vec4 => root,
        Ty::Vec3 => {
            let one = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![1.0]));
            let r = arena.borrow_mut().add(Node::Swizzle(root, vec![0]));
            let g = arena.borrow_mut().add(Node::Swizzle(root, vec![1]));
            let b = arena.borrow_mut().add(Node::Swizzle(root, vec![2]));
            arena
                .borrow_mut()
                .add(Node::Construct(Ty::Vec4, vec![r, g, b, one]))
        }
        Ty::Vec2 => {
            let zero = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![0.0]));
            let one = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![1.0]));
            let x = arena.borrow_mut().add(Node::Swizzle(root, vec![0]));
            let y = arena.borrow_mut().add(Node::Swizzle(root, vec![1]));
            arena
                .borrow_mut()
                .add(Node::Construct(Ty::Vec4, vec![x, y, zero, one]))
        }
        Ty::Scalar => {
            let one = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![1.0]));
            arena
                .borrow_mut()
                .add(Node::Construct(Ty::Vec4, vec![root, root, root, one]))
        }
        Ty::Bool => return runtime("fragment shader must return vec4, got bool"),
    })
}

fn constructor_value(lua: &Lua, arena: &SharedArena, ty: Ty) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        let mut exprs = Vec::new();
        for arg in args {
            exprs.push(to_expr(lua, arg, &arena)?);
        }
        let expr = arena.borrow_mut().add(Node::Construct(ty, exprs));
        arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
        expr_value(lua, &arena, expr)
    })
}

fn texture_value(
    lua: &Lua,
    arena: &SharedArena,
    textures: &Rc<HashMap<String, usize>>,
    linear: bool,
) -> mlua::Result<Value> {
    let arena = arena.clone();
    let textures = textures.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        let (slot, coord_arg) = match args.as_slice() {
            [] => (None, None),
            [Value::String(name)] => {
                let name = name.to_str()?.to_string();
                let slot = textures.get(&name).copied().ok_or_else(|| {
                    Error::RuntimeError(format!("unknown shader texture '{}'", name))
                })?;
                (Some(slot), None)
            }
            [arg] => (None, Some(arg.clone())),
            [Value::String(name), arg] => {
                let name = name.to_str()?.to_string();
                let slot = textures.get(&name).copied().ok_or_else(|| {
                    Error::RuntimeError(format!("unknown shader texture '{}'", name))
                })?;
                (Some(slot), Some(arg.clone()))
            }
            _ => return runtime("tex expects [texture], [uv] or [texture, uv]"),
        };
        let coord = if let Some(arg) = coord_arg {
            to_expr(lua, arg, &arena)?
        } else {
            arena.borrow_mut().add(Node::Builtin(Builtin::Uv))
        };
        let expr = arena.borrow_mut().add(Node::Texture(coord, slot, linear));
        arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
        expr_value(lua, &arena, expr)
    })
}

fn saturate_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != 1 {
            return runtime("sat expects one argument");
        }
        let value = to_expr(lua, args[0].clone(), &arena)?;
        let zero = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![0.0]));
        let one = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![1.0]));
        let expr = arena
            .borrow_mut()
            .add(Node::Call(Func::Clamp, vec![value, zero, one]));
        expr_value(lua, &arena, expr)
    })
}

fn sum_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != 2 {
            return runtime("sum expects count and function");
        }
        let count = number_value(&args[0])
            .ok_or_else(|| Error::RuntimeError("sum count must be a number".into()))?
            as usize;
        if count > 64 {
            return runtime("sum count must be at most 64");
        }
        let func = Function::from_lua(args[1].clone(), lua)?;
        let mut acc = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![0.0]));
        for i in 0..count {
            let index = arena
                .borrow_mut()
                .add(Node::Const(Ty::Scalar, vec![i as f32]));
            let item = expr_value(lua, &arena, index)?;
            let value: Value = func.call(item)?;
            let expr = to_expr(lua, value, &arena)?;
            acc = arena
                .borrow_mut()
                .add(Node::Binary(BinaryOp::Add, acc, expr));
        }
        expr_value(lua, &arena, acc)
    })
}

fn range_value(lua: &Lua, arena: &SharedArena) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if !(2..=3).contains(&args.len()) {
            return runtime("range expects start, stop, [step] or count and function");
        }
        if let Some(func) = args.get(1).and_then(Value::as_function) {
            let count = number_value(&args[0])
                .ok_or_else(|| Error::RuntimeError("range count must be a number".into()))?
                as usize;
            if count > 64 {
                return runtime("range count must be at most 64");
            }
            let mut acc = arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![0.0]));
            for i in 0..count {
                let index = arena
                    .borrow_mut()
                    .add(Node::Const(Ty::Scalar, vec![i as f32]));
                let item = expr_value(lua, &arena, index)?;
                let value: Value = func.call(item)?;
                let expr = to_expr(lua, value, &arena)?;
                acc = arena
                    .borrow_mut()
                    .add(Node::Binary(BinaryOp::Add, acc, expr));
            }
            return expr_value(lua, &arena, acc);
        }
        let start = number_value(&args[0])
            .ok_or_else(|| Error::RuntimeError("range start must be a number".into()))?;
        let stop = number_value(&args[1])
            .ok_or_else(|| Error::RuntimeError("range stop must be a number".into()))?;
        let step = args.get(2).and_then(number_value).unwrap_or(1.0);
        if step == 0.0 {
            return runtime("range step must not be zero");
        }
        let mut values = Vec::new();
        let mut current = start;
        let limit = 64;
        while ((step > 0.0 && current < stop) || (step < 0.0 && current > stop))
            && values.len() < limit
        {
            values.push(current);
            current += step;
        }
        let mut items = Vec::with_capacity(values.len());
        for value in values {
            items.push(arena.borrow_mut().add(Node::Const(Ty::Scalar, vec![value])));
        }
        let table = lua.create_table_with_capacity(items.len(), 0)?;
        for (index, item) in items.into_iter().enumerate() {
            table.set(index + 1, expr_value(lua, &arena, item)?)?;
        }
        Ok(Value::Table(table))
    })
}

fn copy_args(lua: &Lua, arena: &SharedArena, args: Vec<Value>) -> mlua::Result<Vec<Expr>> {
    let mut exprs = Vec::with_capacity(args.len());
    for arg in args {
        exprs.push(to_expr(lua, arg, arena)?);
    }
    Ok(exprs)
}

fn component_call_value(
    lua: &Lua,
    arena: &SharedArena,
    func: Func,
    passthrough: bool,
) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        let exprs = copy_args(lua, &arena, args)?;
        if !exprs.is_empty()
            && !exprs
                .iter()
                .all(|expr| arena.borrow().ty(*expr).is_ok_and(|ty| ty == Ty::Scalar))
        {
            let ty = arena.borrow().ty(exprs[0]).map_err(Error::RuntimeError)?;
            if ty.is_vector()
                && (exprs.len() == 1
                    || (passthrough
                        && exprs[1..].iter().all(|expr| {
                            arena
                                .borrow()
                                .ty(*expr)
                                .is_ok_and(|other| other == ty || other == Ty::Scalar)
                        })))
            {
                let expr = arena.borrow_mut().add(Node::Call(func, exprs));
                arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
                return expr_value(lua, &arena, expr);
            }
            let mut components = Vec::with_capacity(ty.components());
            for index in 0..ty.components() {
                let mut call_args = Vec::with_capacity(exprs.len());
                for expr in &exprs {
                    let other = arena.borrow().ty(*expr).map_err(Error::RuntimeError)?;
                    if other == Ty::Scalar {
                        call_args.push(*expr);
                    } else if other == ty {
                        call_args.push(
                            arena
                                .borrow_mut()
                                .add(Node::Swizzle(*expr, vec![index as u8])),
                        );
                    } else {
                        return runtime(format!(
                            "{} expects matching vector or scalar arguments",
                            func.glsl()
                        ));
                    }
                }
                components.push(arena.borrow_mut().add(Node::Call(func, call_args)));
            }
            let expr = arena.borrow_mut().add(Node::Construct(ty, components));
            arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
            return expr_value(lua, &arena, expr);
        }
        let expr = arena.borrow_mut().add(Node::Call(func, exprs));
        arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
        expr_value(lua, &arena, expr)
    })
}

fn func_or_component_value(
    lua: &Lua,
    arena: &SharedArena,
    func: Func,
    arity: usize,
) -> mlua::Result<Value> {
    let arena = arena.clone();
    make_fn(lua, move |lua, args| {
        let args: Vec<Value> = args.into_iter().collect();
        if args.len() != arity {
            return runtime(format!("{} expects {} arguments", func.glsl(), arity));
        }
        let exprs = copy_args(lua, &arena, args)?;
        let first = arena.borrow().ty(exprs[0]).map_err(Error::RuntimeError)?;
        if first.is_vector() {
            let mut components = Vec::with_capacity(first.components());
            for index in 0..first.components() {
                let mut call_args = Vec::with_capacity(exprs.len());
                for expr in &exprs {
                    let ty = arena.borrow().ty(*expr).map_err(Error::RuntimeError)?;
                    if ty == Ty::Scalar {
                        call_args.push(*expr);
                    } else if ty == first {
                        call_args.push(
                            arena
                                .borrow_mut()
                                .add(Node::Swizzle(*expr, vec![index as u8])),
                        );
                    } else {
                        return runtime(format!(
                            "{} expects matching vector or scalar arguments",
                            func.glsl()
                        ));
                    }
                }
                components.push(arena.borrow_mut().add(Node::Call(func, call_args)));
            }
            let expr = arena.borrow_mut().add(Node::Construct(first, components));
            arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
            return expr_value(lua, &arena, expr);
        }
        let expr = arena.borrow_mut().add(Node::Call(func, exprs));
        arena.borrow().ty(expr).map_err(Error::RuntimeError)?;
        expr_value(lua, &arena, expr)
    })
}

fn builtin_value(lua: &Lua, arena: &SharedArena, builtin: Builtin) -> mlua::Result<Value> {
    let expr = arena.borrow_mut().add(Node::Builtin(builtin));
    expr_value(lua, arena, expr)
}

impl UserData for ShaderEnv {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            match key.as_str() {
                "uv" => builtin_value(lua, &this.arena, Builtin::Uv),
                "pixel" => builtin_value(lua, &this.arena, Builtin::Pixel),
                "resolution" => builtin_value(lua, &this.arena, Builtin::Resolution),
                "time" => builtin_value(lua, &this.arena, Builtin::Time),
                "delta" => builtin_value(lua, &this.arena, Builtin::Delta),
                "var" | "let" => var_value(lua, &this.arena),
                "if" | "if_" | "when" | "cond" => if_value(lua, &this.arena),
                "elif" | "elseif" => elif_value(lua, &this.arena),
                "else" | "else_" => else_value(lua, &this.arena),
                "while" | "while_" | "loop_while" | "loopwhile" => while_value(lua, &this.arena),
                "for" | "for_" | "loop" | "repeat_n" => for_value(lua, &this.arena),
                "loop_break" => loop_control_value(lua, &this.arena, true),
                "loop_continue" => loop_control_value(lua, &this.arena, false),
                "vec2" | "v2" => constructor_value(lua, &this.arena, Ty::Vec2),
                "vec3" | "v3" => constructor_value(lua, &this.arena, Ty::Vec3),
                "vec4" | "v4" => constructor_value(lua, &this.arena, Ty::Vec4),
                "tex" | "sample" => texture_value(lua, &this.arena, &this.textures, false),
                "texlinear" | "samplelinear" => {
                    texture_value(lua, &this.arena, &this.textures, true)
                }
                "sin" => component_call_value(lua, &this.arena, Func::Sin, false),
                "cos" => component_call_value(lua, &this.arena, Func::Cos, false),
                "tan" => component_call_value(lua, &this.arena, Func::Tan, false),
                "atan2" => func_or_component_value(lua, &this.arena, Func::Atan, 2),
                "abs" => component_call_value(lua, &this.arena, Func::Abs, false),
                "sign" => component_call_value(lua, &this.arena, Func::Sign, false),
                "floor" => component_call_value(lua, &this.arena, Func::Floor, false),
                "ceil" => component_call_value(lua, &this.arena, Func::Ceil, false),
                "fract" => component_call_value(lua, &this.arena, Func::Fract, false),
                "sqrt" => component_call_value(lua, &this.arena, Func::Sqrt, false),
                "exp" => component_call_value(lua, &this.arena, Func::Exp, false),
                "log" => component_call_value(lua, &this.arena, Func::Log, false),
                "pow" => func_or_component_value(lua, &this.arena, Func::Pow, 2),
                "min" => func_or_component_value(lua, &this.arena, Func::Min, 2),
                "max" => func_or_component_value(lua, &this.arena, Func::Max, 2),
                "clamp" => func_or_component_value(lua, &this.arena, Func::Clamp, 3),
                "mix" | "lerp" => func_value(lua, &this.arena, Func::Mix, 3),
                "smoothstep" => func_value(lua, &this.arena, Func::Smoothstep, 3),
                "step" => func_value(lua, &this.arena, Func::Step, 2),
                "sdfcircle" => func_value(lua, &this.arena, Func::SdfCircle, 3),
                "sdfbox" => func_value(lua, &this.arena, Func::SdfBox, 3),
                "sdfroundbox" => func_value(lua, &this.arena, Func::SdfRoundBox, 4),
                "sdfsegment" => func_value(lua, &this.arena, Func::SdfSegment, 3),
                "sdfcapsule" => func_value(lua, &this.arena, Func::SdfCapsule, 4),
                "sdfring" => func_value(lua, &this.arena, Func::SdfRing, 4),
                "sdfellipse" => func_value(lua, &this.arena, Func::SdfEllipse, 3),
                "sdftriangle" => func_value(lua, &this.arena, Func::SdfTriangle, 4),
                "sdfhexagon" => func_value(lua, &this.arena, Func::SdfHexagon, 3),
                "sdfstar" => func_value(lua, &this.arena, Func::SdfStar, 4),
                "sdfrhombus" => func_value(lua, &this.arena, Func::SdfRhombus, 3),
                "smin" => func_value(lua, &this.arena, Func::SdfSmin, 3),
                "smax" => func_value(lua, &this.arena, Func::SdfSmax, 3),
                "sdffill" => func_value(lua, &this.arena, Func::SdfFill, 2),
                "sdfoutline" => func_value(lua, &this.arena, Func::SdfOutline, 3),
                "dot" => func_value(lua, &this.arena, Func::Dot, 2),
                "cross" => func_value(lua, &this.arena, Func::Cross, 2),
                "length" | "len" => func_value(lua, &this.arena, Func::Length, 1),
                "distance" => func_value(lua, &this.arena, Func::Distance, 2),
                "normalize" => func_value(lua, &this.arena, Func::Normalize, 1),
                "reflect" => func_value(lua, &this.arena, Func::Reflect, 2),
                "sat" | "saturate" => saturate_value(lua, &this.arena),
                "eq" => compare_value(lua, &this.arena, BinaryOp::Eq),
                "ne" => compare_value(lua, &this.arena, BinaryOp::Ne),
                "lt" => compare_value(lua, &this.arena, BinaryOp::Lt),
                "lte" => compare_value(lua, &this.arena, BinaryOp::Le),
                "gt" => compare_value(lua, &this.arena, BinaryOp::Gt),
                "gte" => compare_value(lua, &this.arena, BinaryOp::Ge),
                "and_" => compare_value(lua, &this.arena, BinaryOp::And),
                "or_" => compare_value(lua, &this.arena, BinaryOp::Or),
                "not_" => not_value(lua, &this.arena),
                "select" | "sel" => func_value(lua, &this.arena, Func::Select, 3),
                "sum" => sum_value(lua, &this.arena),
                "range" => range_value(lua, &this.arena),
                _ => runtime(format!("unknown shader field '{}'", key)),
            }
        });
    }
}

impl UserData for UniformProxy {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            let slot = this
                .slots
                .get(&key)
                .ok_or_else(|| Error::RuntimeError(format!("unknown uniform '{}'", key)))?;
            let expr = this.arena.borrow_mut().add(Node::Uniform(slot.0, slot.1));
            expr_value(lua, &this.arena, expr)
        });
    }
}

fn uniform_value(value: Value) -> mlua::Result<(Ty, [f32; 4])> {
    if let Some(n) = number_value(&value) {
        return Ok((Ty::Scalar, [n, 0.0, 0.0, 0.0]));
    }
    if let Some(table) = value.as_table() {
        let mut values = [0.0; 4];
        let mut count = 0;
        for item in table.clone().sequence_values::<Value>() {
            if count >= 4 {
                return runtime("uniform vector must have 2 to 4 components");
            }
            values[count] = number_value(&item?)
                .ok_or_else(|| Error::RuntimeError("uniform component must be a number".into()))?;
            count += 1;
        }
        if !(2..=4).contains(&count) {
            return runtime("uniform vector must have 2 to 4 components");
        }
        return Ok((Ty::from_components(count).unwrap(), values));
    }
    runtime("uniform default must be a number or numeric table")
}

fn resolve_shader_name(
    lua: &Lua,
    arena: &SharedArena,
    slots: &HashMap<String, (usize, Ty)>,
    textures: &Rc<HashMap<String, usize>>,
    key: &str,
) -> mlua::Result<Option<Value>> {
    let value = match key {
        "uv" => builtin_value(lua, arena, Builtin::Uv)?,
        "pixel" => builtin_value(lua, arena, Builtin::Pixel)?,
        "resolution" => builtin_value(lua, arena, Builtin::Resolution)?,
        "time" => builtin_value(lua, arena, Builtin::Time)?,
        "delta" => builtin_value(lua, arena, Builtin::Delta)?,
        "var" | "let" => var_value(lua, arena)?,
        "if" | "if_" | "when" | "cond" => if_value(lua, arena)?,
        "elif" | "elseif" => elif_value(lua, arena)?,
        "else" | "else_" => else_value(lua, arena)?,
        "while" | "while_" | "loop_while" | "loopwhile" => while_value(lua, arena)?,
        "for" | "for_" | "loop" | "repeat_n" => for_value(lua, arena)?,
        "loop_break" => loop_control_value(lua, arena, true)?,
        "loop_continue" => loop_control_value(lua, arena, false)?,
        "vec2" | "v2" => constructor_value(lua, arena, Ty::Vec2)?,
        "vec3" | "v3" => constructor_value(lua, arena, Ty::Vec3)?,
        "vec4" | "v4" => constructor_value(lua, arena, Ty::Vec4)?,
        "tex" | "sample" => texture_value(lua, arena, textures, false)?,
        "texlinear" | "samplelinear" => texture_value(lua, arena, textures, true)?,
        "sin" => component_call_value(lua, arena, Func::Sin, false)?,
        "cos" => component_call_value(lua, arena, Func::Cos, false)?,
        "tan" => component_call_value(lua, arena, Func::Tan, false)?,
        "atan" | "atan2" => func_or_component_value(lua, arena, Func::Atan, 2)?,
        "abs" => component_call_value(lua, arena, Func::Abs, false)?,
        "sign" => component_call_value(lua, arena, Func::Sign, false)?,
        "floor" => component_call_value(lua, arena, Func::Floor, false)?,
        "ceil" => component_call_value(lua, arena, Func::Ceil, false)?,
        "fract" => component_call_value(lua, arena, Func::Fract, false)?,
        "sqrt" => component_call_value(lua, arena, Func::Sqrt, false)?,
        "exp" => component_call_value(lua, arena, Func::Exp, false)?,
        "log" => component_call_value(lua, arena, Func::Log, false)?,
        "pow" => func_or_component_value(lua, arena, Func::Pow, 2)?,
        "min" => func_or_component_value(lua, arena, Func::Min, 2)?,
        "max" => func_or_component_value(lua, arena, Func::Max, 2)?,
        "clamp" => func_or_component_value(lua, arena, Func::Clamp, 3)?,
        "mix" | "lerp" => func_value(lua, arena, Func::Mix, 3)?,
        "smoothstep" => func_value(lua, arena, Func::Smoothstep, 3)?,
        "step" => func_value(lua, arena, Func::Step, 2)?,
        "sdfcircle" => func_value(lua, arena, Func::SdfCircle, 3)?,
        "sdfbox" => func_value(lua, arena, Func::SdfBox, 3)?,
        "sdfroundbox" => func_value(lua, arena, Func::SdfRoundBox, 4)?,
        "sdfsegment" => func_value(lua, arena, Func::SdfSegment, 3)?,
        "sdfcapsule" => func_value(lua, arena, Func::SdfCapsule, 4)?,
        "sdfring" => func_value(lua, arena, Func::SdfRing, 4)?,
        "sdfellipse" => func_value(lua, arena, Func::SdfEllipse, 3)?,
        "sdftriangle" => func_value(lua, arena, Func::SdfTriangle, 4)?,
        "sdfhexagon" => func_value(lua, arena, Func::SdfHexagon, 3)?,
        "sdfstar" => func_value(lua, arena, Func::SdfStar, 4)?,
        "sdfrhombus" => func_value(lua, arena, Func::SdfRhombus, 3)?,
        "smin" => func_value(lua, arena, Func::SdfSmin, 3)?,
        "smax" => func_value(lua, arena, Func::SdfSmax, 3)?,
        "sdffill" => func_value(lua, arena, Func::SdfFill, 2)?,
        "sdfoutline" => func_value(lua, arena, Func::SdfOutline, 3)?,
        "dot" => func_value(lua, arena, Func::Dot, 2)?,
        "cross" => func_value(lua, arena, Func::Cross, 2)?,
        "length" | "len" => func_value(lua, arena, Func::Length, 1)?,
        "distance" => func_value(lua, arena, Func::Distance, 2)?,
        "normalize" => func_value(lua, arena, Func::Normalize, 1)?,
        "reflect" => func_value(lua, arena, Func::Reflect, 2)?,
        "sat" | "saturate" => saturate_value(lua, arena)?,
        "eq" => compare_value(lua, arena, BinaryOp::Eq)?,
        "ne" => compare_value(lua, arena, BinaryOp::Ne)?,
        "lt" => compare_value(lua, arena, BinaryOp::Lt)?,
        "lte" => compare_value(lua, arena, BinaryOp::Le)?,
        "gt" => compare_value(lua, arena, BinaryOp::Gt)?,
        "gte" => compare_value(lua, arena, BinaryOp::Ge)?,
        "and_" => compare_value(lua, arena, BinaryOp::And)?,
        "or_" => compare_value(lua, arena, BinaryOp::Or)?,
        "not_" => not_value(lua, arena)?,
        "select" | "sel" => func_value(lua, arena, Func::Select, 3)?,
        "sum" => sum_value(lua, arena)?,
        "range" => range_value(lua, arena)?,
        _ => {
            if let Some(slot) = slots.get(key) {
                let expr = arena.borrow_mut().add(Node::Uniform(slot.0, slot.1));
                expr_value(lua, arena, expr)?
            } else {
                return Ok(None);
            }
        }
    };
    Ok(Some(value))
}

fn sanitize_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        out.insert(0, 'u');
    }
    out
}

pub fn compile_shader(lua: &Lua, name: String, spec: Table) -> mlua::Result<ShaderSpec> {
    let mut uniforms = Vec::new();
    let mut slots = HashMap::new();
    let mut textures = Vec::new();
    let mut texture_slots = HashMap::new();

    if let Some(table) = spec.get::<Option<Table>>("textures")? {
        for entry in table.pairs::<String, Value>() {
            let (key, value) = entry?;
            if texture_slots.contains_key(&key) {
                return runtime(format!("duplicate texture '{}'", key));
            }
            if textures.len() >= MAX_TEXTURES {
                return runtime(format!("too many textures: maximum is {}", MAX_TEXTURES));
            }
            let source = match value {
                Value::String(source) => source.to_str()?.to_string(),
                _ => return runtime("texture source must be \"source\""),
            };
            if source != "source" {
                return runtime("texture source must be \"source\"");
            }
            texture_slots.insert(key.clone(), textures.len());
            textures.push(TextureBinding { name: key, source });
        }
    }

    if let Some(table) = spec.get::<Option<Table>>("uniforms")? {
        for entry in table.pairs::<String, Value>() {
            let (key, value) = entry?;
            if slots.contains_key(&key) {
                return runtime(format!("duplicate uniform '{}'", key));
            }
            if uniforms.len() >= MAX_UNIFORMS {
                return runtime(format!("too many uniforms: maximum is {}", MAX_UNIFORMS));
            }
            let (ty, default) = uniform_value(value)?;
            let slot = uniforms.len();
            uniforms.push(Uniform {
                name: key.clone(),
                glsl_name: sanitize_name(&key),
                ty,
                default,
            });
            slots.insert(key, (slot, ty));
        }
    }

    let frag_value: Value = spec.get("frag")?;
    let arena = Rc::new(RefCell::new(Arena::default()));
    let texture_slots = Rc::new(texture_slots);
    let env = ShaderEnv {
        arena: arena.clone(),
        textures: texture_slots.clone(),
    };
    let slots = Rc::new(slots);
    let proxy = UniformProxy {
        arena: arena.clone(),
        slots: slots.clone(),
    };

    let env_table = lua.create_table()?;
    let globals = lua.globals();
    let arena_for_env = arena.clone();
    let slots_for_env = slots.clone();
    let textures_for_env = texture_slots.clone();
    for key in [
        "uv",
        "pixel",
        "resolution",
        "time",
        "delta",
        "var",
        "let",
        "when",
        "cond",
        "loop",
        "loop_while",
        "loopwhile",
        "loop_break",
        "loop_continue",
        "repeat_n",
        "vec2",
        "vec3",
        "vec4",
        "v2",
        "v3",
        "v4",
        "tex",
        "sample",
        "texlinear",
        "samplelinear",
        "sin",
        "cos",
        "tan",
        "atan",
        "atan2",
        "abs",
        "sign",
        "floor",
        "ceil",
        "fract",
        "sqrt",
        "exp",
        "log",
        "pow",
        "min",
        "max",
        "clamp",
        "mix",
        "lerp",
        "smoothstep",
        "step",
        "dot",
        "cross",
        "length",
        "len",
        "distance",
        "normalize",
        "reflect",
        "sat",
        "saturate",
        "eq",
        "ne",
        "lt",
        "lte",
        "gt",
        "gte",
        "and_",
        "or_",
        "not_",
        "select",
        "sel",
        "sum",
        "range",
        "sdfcircle",
        "sdfbox",
        "sdfroundbox",
        "sdfsegment",
        "sdfcapsule",
        "sdfring",
        "sdfellipse",
        "sdftriangle",
        "sdfhexagon",
        "sdfstar",
        "sdfrhombus",
        "smin",
        "smax",
        "sdffill",
        "sdfoutline",
    ] {
        if let Some(value) =
            resolve_shader_name(lua, &arena_for_env, &slots_for_env, &textures_for_env, key)?
        {
            env_table.set(key, value)?;
        }
    }
    // Lua-like names without underscores in shader env (keywords can't be used as globals in source).
    let meta = lua.create_table()?;
    meta.set(
        "__index",
        lua.create_function(move |lua, (_, key): (Value, String)| {
            if let Some(value) =
                resolve_shader_name(lua, &arena_for_env, &slots_for_env, &textures_for_env, &key)?
            {
                return Ok(value);
            }
            globals.get::<Value>(key)
        })?,
    )?;
    let _ = env_table.set_metatable(Some(meta));
    let arena_for_coerce = arena.clone();
    env_table.set(
        "__shadran_vec4",
        lua.create_function(move |lua, value: Value| {
            let expr = coerce_vec4(lua, value, &arena_for_coerce)?;
            expr_value(lua, &arena_for_coerce, expr)
        })?,
    )?;

    let frag = match frag_value {
        Value::Function(function) => {
            let _ = function.set_environment(env_table);
            function
        }
        Value::String(source) => {
            let source = source.to_str()?;
            let transpiled = transpile_shader_source(&source).map_err(Error::RuntimeError)?;
            let wrapped = format!("return function (s, u)\n{}\nend", transpiled);
            lua.load(&wrapped)
                .set_environment(env_table)
                .into_function()?
                .call(())?
        }
        _ => return runtime("fragment shader must be a function or source string"),
    };

    let result: Value = frag.call((env, proxy))?;
    let root = coerce_vec4(lua, result, &arena)?;
    let glsl =
        generate(&arena.borrow(), root, &uniforms, textures.len()).map_err(Error::RuntimeError)?;
    let values = uniforms.iter().map(|u| u.default).collect();

    Ok(ShaderSpec {
        name,
        uniforms,
        textures,
        values,
        glsl,
    })
}
