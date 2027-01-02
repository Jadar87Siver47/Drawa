use rapier2d::dynamics::{
    CCDSolver, FixedJointBuilder, GenericJoint, ImpulseJointHandle, ImpulseJointSet,
    IntegrationParameters, IslandManager, MultibodyJointSet, PinSlotJointBuilder,
    PrismaticJointBuilder, RevoluteJointBuilder, RigidBody, RigidBodyActivation, RigidBodyBuilder,
    RigidBodyHandle, RigidBodySet, RopeJointBuilder, SoftBodyBuilder, SoftBodyHandle, SoftBodySet,
    SpringJointBuilder,
};
use rapier2d::geometry::{
    ActiveCollisionTypes, Ball, BroadPhaseBvh, Collider, ColliderBuilder, ColliderHandle,
    ColliderSet, Cuboid, Group, InteractionGroups, InteractionTestMode, NarrowPhase, Ray,
};
use rapier2d::math::{Pose, Vector};
use rapier2d::parry::query::ShapeCastOptions;
use rapier2d::pipeline::{PhysicsPipeline, QueryFilter, QueryFilterFlags, QueryPipeline};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

const ELECTRIC_K: f64 = 2_000.0;
const MAGNETIC_K: f64 = 2_000.0;
const MAX_EM_FORCE: f64 = 1_000_000.0;
const ARC_K: f64 = 1_000.0;
const ARC_IMPULSE: f64 = 0.25;
const DEFAULT_BREAKDOWN: f64 = 500.0;
const MAX_FIELDS: usize = 1024;

pub type CustomFieldFn = Rc<dyn Fn(f64, f64, f64, f64, f64, f64) -> (f64, f64, f64)>;
pub type ModelForceFn = Rc<dyn Fn(&Particle, f64) -> (f64, f64, f64)>;
pub type ModelBodyForceFn = Rc<dyn Fn(&Body, f64) -> (f64, f64, f64)>;
pub type ModelPhaseFn = Rc<dyn Fn(&Particle) -> Option<ParticlePhase>>;
pub type PhaseEventFn = Rc<dyn Fn(&Particle, ParticlePhase, ParticlePhase)>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ShapeKind {
    #[default]
    Circle,
    Box,
    Triangle,
    Capsule,
    Polygon,
    Edge,
    Polyline,
}

#[derive(Clone, Debug)]
pub struct BodyPart {
    pub shape: ShapeKind,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub radius: f64,
    pub half_w: f64,
    pub half_h: f64,
    pub verts: [Vec2; 3],
    pub points: Vec<Vec2>,
    pub capsule_half_height: f64,
    pub capsule_vertical: bool,
}

impl Default for BodyPart {
    fn default() -> Self {
        Self {
            shape: ShapeKind::Circle,
            x: 0.0,
            y: 0.0,
            angle: 0.0,
            radius: 1.0,
            half_w: 1.0,
            half_h: 1.0,
            verts: [Vec2::new(0.0, 0.0); 3],
            points: Vec::new(),
            capsule_half_height: 0.0,
            capsule_vertical: true,
        }
    }
}

impl BodyPart {
    pub fn from_body(body: &Body) -> Self {
        Self {
            shape: body.shape,
            x: 0.0,
            y: 0.0,
            angle: 0.0,
            radius: body.radius,
            half_w: body.half_w,
            half_h: body.half_h,
            verts: body.verts,
            points: body.points.clone(),
            capsule_half_height: body.capsule_half_height,
            capsule_vertical: body.capsule_vertical,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BodyType {
    #[default]
    Dynamic,
    Static,
    Kinematic,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub used: bool,
    pub id: usize,
    pub shape: ShapeKind,
    pub kind: BodyType,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub vx: f64,
    pub vy: f64,
    pub omega: f64,
    pub fx: f64,
    pub fy: f64,
    pub torque: f64,
    pub mass: f64,
    pub inv_mass: f64,
    pub inertia: f64,
    pub inv_inertia: f64,
    pub restitution: f64,
    pub friction: f64,
    pub linear_damping: f64,
    pub angular_damping: f64,
    pub gravity_scale: f64,
    pub sleeping: bool,
    pub sleep_time: f64,
    pub can_sleep: bool,
    pub category: u32,
    pub mask: u32,
    pub sensor: bool,
    pub ccd: bool,
    pub charge: f64,
    pub resistance: f64,
    pub pole: f64,
    pub temperature: f64,
    pub thermal_conductivity: f64,
    pub radius: f64,
    pub half_w: f64,
    pub half_h: f64,
    pub verts: [Vec2; 3],
    pub points: Vec<Vec2>,
    pub capsule_half_height: f64,
    pub capsule_vertical: bool,
    pub parts: Vec<BodyPart>,
    pub sprite: String,
    pub sprite_scale: f64,
    pub has_sprite: bool,
    pub color: String,
    pub has_color: bool,
    pub lifetime: Option<f64>,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            used: false,
            id: 0,
            shape: ShapeKind::Circle,
            kind: BodyType::Dynamic,
            x: 0.0,
            y: 0.0,
            angle: 0.0,
            vx: 0.0,
            vy: 0.0,
            omega: 0.0,
            fx: 0.0,
            fy: 0.0,
            torque: 0.0,
            mass: 0.001,
            inv_mass: 0.0,
            inertia: 0.0,
            inv_inertia: 0.0,
            restitution: 0.0,
            friction: 0.5,
            linear_damping: 0.0,
            angular_damping: 0.0,
            gravity_scale: 1.0,
            sleeping: false,
            sleep_time: 0.0,
            can_sleep: true,
            category: u32::MAX,
            mask: u32::MAX,
            sensor: false,
            ccd: false,
            charge: 0.0,
            resistance: 1.0,
            pole: 0.0,
            temperature: 20.0,
            thermal_conductivity: 1.0,
            radius: 1.0,
            half_w: 1.0,
            half_h: 1.0,
            verts: [Vec2::new(0.0, 0.0); 3],
            points: Vec::new(),
            capsule_half_height: 0.0,
            capsule_vertical: true,
            parts: Vec::new(),
            sprite: String::new(),
            sprite_scale: 1.0,
            has_sprite: false,
            color: String::new(),
            has_color: false,
            lifetime: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum JointKind {
    #[default]
    Distance,
    Spring,
    Pin,
    Prismatic,
    PinSlot,
    Rope,
    Weld,
    Motor,
}

#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub used: bool,
    pub id: usize,
    pub kind: JointKind,
    pub a: usize,
    pub b: usize,
    pub rest: f64,
    pub stiffness: f64,
    pub damping: f64,
    pub local_a: Vec2,
    pub local_b: Vec2,
    pub rest_angle: f64,
    pub motor_speed: f64,
    pub max_torque: f64,
    pub axis: Vec2,
    pub limits_enabled: bool,
    pub limit_min: f64,
    pub limit_max: f64,
    pub break_force: f64,
}

impl Default for Joint {
    fn default() -> Self {
        Self {
            used: false,
            id: 0,
            kind: JointKind::Distance,
            a: 0,
            b: 0,
            rest: 0.0,
            stiffness: 1.0,
            damping: 0.0,
            local_a: Vec2::new(0.0, 0.0),
            local_b: Vec2::new(0.0, 0.0),
            rest_angle: 0.0,
            motor_speed: 0.0,
            max_torque: 0.0,
            axis: Vec2::new(1.0, 0.0),
            limits_enabled: false,
            limit_min: 0.0,
            limit_max: 0.0,
            break_force: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub a: usize,
    pub b: usize,
    pub nx: f64,
    pub ny: f64,
    pub px: f64,
    pub py: f64,
    pub sensor: bool,
}

impl Default for Contact {
    fn default() -> Self {
        Self {
            a: 0,
            b: 0,
            nx: 0.0,
            ny: 0.0,
            px: 0.0,
            py: 0.0,
            sensor: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Arc {
    pub a: usize,
    pub b: usize,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub current: f64,
    pub voltage: f64,
    pub resistance: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FieldKind {
    #[default]
    Magnet,
    Vortex,
    Wind,
    Drag,
    Buoyancy,
    Electric,
    Magnetic,
    Heat,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Falloff {
    Constant,
    #[default]
    Linear,
    Inverse,
    Gaussian,
    Smooth,
}

#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub age: f64,
    pub duration: f64,
    pub color: [f64; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub used: bool,
    pub id: usize,
    pub kind: FieldKind,
    pub fn_id: usize,
    pub shape: ShapeKind,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub radius: f64,
    pub half_w: f64,
    pub half_h: f64,
    pub strength: f64,
    pub falloff: Falloff,
    pub max_force: f64,
    pub direction: f64,
    pub category: u32,
    pub mask: u32,
    pub enabled: bool,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            used: false,
            id: 0,
            kind: FieldKind::Magnet,
            fn_id: 0,
            shape: ShapeKind::Circle,
            x: 0.0,
            y: 0.0,
            angle: 0.0,
            radius: 1.0,
            half_w: 1.0,
            half_h: 1.0,
            strength: 0.0,
            falloff: Falloff::Linear,
            max_force: 0.0,
            direction: 0.0,
            category: u32::MAX,
            mask: u32::MAX,
            enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub id: usize,
    pub x: f64,
    pub y: f64,
    pub nx: f64,
    pub ny: f64,
    pub t: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactEventKind {
    Started,
    Ended,
}

#[derive(Clone, Copy, Debug)]
pub struct ContactEvent {
    pub kind: ContactEventKind,
    pub a: usize,
    pub b: usize,
    pub sensor: bool,
    pub px: f64,
    pub py: f64,
    pub nx: f64,
    pub ny: f64,
}

#[derive(Clone, Copy, Debug)]
pub enum QueryShape {
    Point,
    Circle { radius: f64 },
    Box { width: f64, height: f64, angle: f64 },
}

#[derive(Clone, Debug)]
pub struct WorldSnapshot {
    pub gravity: Vec2,
    pub sleep_enabled: bool,
    pub breakdown: f64,
    pub max_bodies: usize,
    pub max_particles: usize,
    pub max_effects: usize,
    pub bounds: Option<(f64, f64, f64, f64)>,
    pub auto_remove_out_of_bounds: bool,
    pub paused: bool,
    pub time_scale: f64,
    pub substeps: usize,
    pub fixed_step: Option<f64>,
    pub bodies: Vec<Body>,
    pub joints: Vec<Joint>,
    pub fields: Vec<Field>,
    pub particle_systems: Vec<ParticleSystem>,
}

#[derive(Clone, Debug)]
pub struct SoftBodyEntry {
    pub id: usize,
    pub handle: Option<SoftBodyHandle>,
    pub color: [f64; 4],
    pub line_width: f64,
    pub filled: bool,
}

pub const MIN_PARTICLE_TEMPERATURE: f64 = -273.15;
pub const MAX_PARTICLE_TEMPERATURE: f64 = 10_000.0;
pub const PHASE_HYSTERESIS: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParticleKind {
    Powder,
    Fluid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParticlePhase {
    #[default]
    Solid,
    Liquid,
    Gas,
}

impl ParticlePhase {
    pub fn for_kind(kind: ParticleKind) -> Self {
        match kind {
            ParticleKind::Powder => Self::Solid,
            ParticleKind::Fluid => Self::Liquid,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub mass: f64,
    pub temperature: f64,
    pub phase: ParticlePhase,
    pub wetness: f64,
    pub burning: bool,
    pub fuel: f64,
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            mass: 0.0,
            temperature: 20.0,
            phase: ParticlePhase::Solid,
            wetness: 0.0,
            burning: false,
            fuel: 0.0,
        }
    }
}

#[derive(Clone, Default)]
pub struct PhysicsModel {
    pub used: bool,
    pub id: usize,
    pub category: u32,
    pub mask: u32,
    pub force: Option<ModelForceFn>,
    pub body_force: Option<ModelBodyForceFn>,
    pub phase: Option<ModelPhaseFn>,
    pub on_phase: Option<PhaseEventFn>,
}

#[derive(Clone, Debug)]
pub struct ParticleSystem {
    pub id: usize,
    pub used: bool,
    pub kind: ParticleKind,
    pub radius: f64,
    pub smoothing: f64,
    pub spacing: f64,
    pub pressure: f64,
    pub viscosity: f64,
    pub fluidity: f64,
    pub friction: f64,
    pub cohesion: f64,
    pub damping: f64,
    pub gravity_scale: f64,
    pub restitution: f64,
    pub particle_mass: f64,
    pub max_particles: usize,
    pub collision: bool,
    pub coupling: f64,
    pub category: u32,
    pub mask: u32,
    pub charge: f64,
    pub pole: f64,
    pub max_velocity: f64,
    pub color: [f64; 4],
    pub solid_color: [f64; 4],
    pub liquid_color: [f64; 4],
    pub gas_color: [f64; 4],
    pub fire_color: [f64; 4],
    pub temperature: f64,
    pub ambient: f64,
    pub cooling: f64,
    pub conduction: f64,
    pub density: f64,
    pub ignition: Option<f64>,
    pub burn_heat: f64,
    pub burn_rate: f64,
    pub freeze: Option<f64>,
    pub boil: Option<f64>,
    pub metaballs: bool,
    pub particles: Vec<Particle>,
}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self {
            id: 0,
            used: false,
            kind: ParticleKind::Powder,
            radius: 2.0,
            smoothing: 6.0,
            spacing: 4.5,
            pressure: 0.0,
            viscosity: 0.2,
            fluidity: 1.0,
            friction: 0.7,
            cohesion: 0.0,
            damping: 0.02,
            gravity_scale: 1.0,
            restitution: 0.02,
            particle_mass: 1.0,
            max_particles: 4096,
            collision: true,
            coupling: 1.0,
            category: u32::MAX,
            mask: u32::MAX,
            charge: 0.0,
            pole: 0.0,
            max_velocity: 4000.0,
            color: [0.85, 0.75, 0.55, 1.0],
            solid_color: [0.85, 0.75, 0.55, 1.0],
            liquid_color: [1.0, 0.35, 0.08, 1.0],
            gas_color: [0.9, 0.95, 1.0, 0.45],
            fire_color: [1.0, 0.55, 0.1, 0.95],
            temperature: 20.0,
            ambient: 20.0,
            cooling: 0.25,
            conduction: 2.0,
            density: 1.0,
            ignition: None,
            burn_heat: 0.0,
            burn_rate: 1.0,
            freeze: None,
            boil: None,
            metaballs: true,
            particles: Vec::new(),
        }
    }
}

fn clamp_particle_speed(particle: &mut Particle, limit: f64) {
    if limit <= 0.0 {
        return;
    }
    let speed_sq = particle.vx * particle.vx + particle.vy * particle.vy;
    let limit_sq = limit * limit;
    if speed_sq > limit_sq && speed_sq > 1e-18 {
        let factor = limit / speed_sq.sqrt();
        particle.vx *= factor;
        particle.vy *= factor;
    }
}

fn particle_collider_contact(
    collider: &Collider,
    particle: Particle,
    prev_x: f64,
    prev_y: f64,
    radius: f64,
) -> Option<(f64, f64, f64, f64, f64)> {
    let shape = collider.shape();
    let pose = collider.position();
    let x = particle.x;
    let y = particle.y;
    let point = vector(Vec2::new(x, y));
    let center = pose.translation;
    let fallback_normal = || {
        let dx = x - center.x as f64;
        let dy = y - center.y as f64;
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1e-9 {
            (dx / len, dy / len)
        } else {
            (0.0, -1.0)
        }
    };

    if prev_x.is_finite() && prev_y.is_finite() {
        let dir_x = x - prev_x;
        let dir_y = y - prev_y;
        let len = (dir_x * dir_x + dir_y * dir_y).sqrt();
        if len > 1e-9 {
            let dir_x = dir_x / len;
            let dir_y = dir_y / len;
            let ray = Ray::new(
                vector(Vec2::new(prev_x, prev_y)),
                vector(Vec2::new(dir_x, dir_y)),
            );
            if let Some(hit) = shape.cast_ray_and_get_normal(pose, &ray, len as f32, false) {
                let t = hit.time_of_impact as f64;
                let raw_nx = hit.normal.x as f64;
                let raw_ny = hit.normal.y as f64;
                let nlen = (raw_nx * raw_nx + raw_ny * raw_ny).sqrt();
                if t.is_finite() && t >= 0.0 && t <= len && nlen > 1e-9 {
                    let nx = raw_nx / nlen;
                    let ny = raw_ny / nlen;
                    let dot = nx * dir_x + ny * dir_y;
                    if dot < -1e-4 {
                        let qx = prev_x + dir_x * t;
                        let qy = prev_y + dir_y * t;
                        let penetration = ((qx - x) * nx + (qy - y) * ny).max(0.0) + radius;
                        return Some((nx, ny, penetration, qx, qy));
                    }
                }
            }
        }
    }

    if shape.project_point(pose, point, true).is_inside {
        let sphere_radius = shape.compute_local_bounding_sphere().radius as f64;
        let max_toi = sphere_radius * 3.0 + radius * 4.0 + 32.0;
        let mut best: Option<(f64, f64, f64, f64, f64)> = None;
        for step in 0..24 {
            let angle = step as f64 * (std::f64::consts::TAU / 24.0);
            let dx = angle.cos();
            let dy = angle.sin();
            let ray = Ray::new(point, vector(Vec2::new(dx, dy)));
            if let Some(hit) = shape.cast_ray_and_get_normal(pose, &ray, max_toi as f32, false) {
                let t = hit.time_of_impact as f64;
                let raw_nx = hit.normal.x as f64;
                let raw_ny = hit.normal.y as f64;
                let nlen = (raw_nx * raw_nx + raw_ny * raw_ny).sqrt();
                if nlen <= 1e-9 || !t.is_finite() || t <= 1e-6 {
                    continue;
                }
                let nx = raw_nx / nlen;
                let ny = raw_ny / nlen;
                let align = nx * dx + ny * dy;
                let align = if align >= 0.0 { align } else { -align };
                if align <= 0.2 {
                    continue;
                }
                let sign = if nx * dx + ny * dy >= 0.0 { 1.0 } else { -1.0 };
                let nx = nx * sign;
                let ny = ny * sign;
                let depth = (t * align).max(0.0);
                let replace = match best {
                    Some((best_depth, _, _, _, _)) => depth < best_depth,
                    None => true,
                };
                if replace {
                    best = Some((depth, nx, ny, x + dx * t, y + dy * t));
                }
            }
        }
        if let Some((depth, nx, ny, qx, qy)) = best {
            return Some((nx, ny, depth + radius, qx, qy));
        }
        let (nx, ny) = fallback_normal();
        return Some((nx, ny, radius + 1.0, x - nx * 0.5, y - ny * 0.5));
    }

    let projection = shape.project_point(pose, point, false);
    let px = projection.point.x as f64;
    let py = projection.point.y as f64;
    let dx = x - px;
    let dy = y - py;
    let distance = (dx * dx + dy * dy).sqrt();
    if distance > 1e-9 {
        if distance <= radius {
            return Some((dx / distance, dy / distance, radius - distance, px, py));
        }
        None
    } else {
        let (nx, ny) = fallback_normal();
        Some((nx, ny, radius, px, py))
    }
}

fn poly6_2d(r2: f64, h: f64) -> f64 {
    let h2 = h * h;
    if r2 >= h2 {
        return 0.0;
    }
    let diff = h2 - r2;
    4.0 / (std::f64::consts::PI * h.powi(8)) * diff * diff * diff
}

#[derive(Default)]
struct FluidScratch {
    predicted: Vec<(f64, f64)>,
    cell_keys: Vec<i64>,
    order: Vec<usize>,
    runs: Vec<(i64, usize, usize)>,
    pairs: Vec<(usize, usize)>,
    densities: Vec<f64>,
    supports: Vec<f64>,
    lambdas: Vec<f64>,
    denominators: Vec<f64>,
    deltas: Vec<(f64, f64)>,
    surface: Vec<f64>,
}

fn pack_fluid_cell(cx: i32, cy: i32) -> i64 {
    ((cx as i64) << 32) | ((cy as u32) as i64)
}

fn build_fluid_pairs(inv_cell: f64, skin: f64, scratch: &mut FluidScratch) {
    let predicted = &scratch.predicted;
    let count = predicted.len();
    scratch.cell_keys.clear();
    scratch.cell_keys.reserve(count);
    for &(x, y) in predicted {
        if x.is_finite() && y.is_finite() {
            let cx = (x * inv_cell).floor() as i32;
            let cy = (y * inv_cell).floor() as i32;
            scratch.cell_keys.push(pack_fluid_cell(cx, cy));
        } else {
            scratch.cell_keys.push(i64::MAX);
        }
    }

    scratch.order.clear();
    scratch.order.extend(0..count);
    scratch
        .order
        .sort_unstable_by_key(|&index| scratch.cell_keys[index]);

    scratch.runs.clear();
    let mut pos = 0;
    while pos < count {
        let key = scratch.cell_keys[scratch.order[pos]];
        if key == i64::MAX {
            pos += 1;
            continue;
        }
        let start = pos;
        pos += 1;
        while pos < count && scratch.cell_keys[scratch.order[pos]] == key {
            pos += 1;
        }
        scratch.runs.push((key, start, pos));
    }

    let skin2 = skin * skin;
    scratch.pairs.clear();
    for i in 0..count {
        let key = scratch.cell_keys[i];
        if key == i64::MAX {
            continue;
        }
        let cx = (key >> 32) as i32;
        let cy = (key as u32) as i32;
        let (px, py) = predicted[i];
        for ox in -1..=1 {
            for oy in -1..=1 {
                let search = pack_fluid_cell(cx + ox, cy + oy);
                let Ok(run) = scratch
                    .runs
                    .binary_search_by_key(&search, |&(cell, _, _)| cell)
                else {
                    continue;
                };
                let (start, end) = (scratch.runs[run].1, scratch.runs[run].2);
                for &j in &scratch.order[start..end] {
                    if j <= i {
                        continue;
                    }
                    let dx = predicted[j].0 - px;
                    let dy = predicted[j].1 - py;
                    if dx * dx + dy * dy < skin2 {
                        scratch.pairs.push((i, j));
                    }
                }
            }
        }
    }
}

fn fluid_rest_density(mass: f64, spacing: f64, h: f64) -> f64 {
    let row_step = spacing * 0.866_025_403_784_438_6;
    let range = (h / spacing).ceil() as i32 + 1;
    let mut sum = 0.0;
    for iy in -range..=range {
        let shift = if iy.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
        for ix in -range..=range {
            let dx = (ix as f64 + shift) * spacing;
            let dy = iy as f64 * row_step;
            sum += poly6_2d(dx * dx + dy * dy, h);
        }
    }
    (mass * sum).max(1e-9)
}

impl ParticleSystem {
    pub fn phase_color(&self, phase: ParticlePhase) -> [f64; 4] {
        match phase {
            ParticlePhase::Solid => self.solid_color,
            ParticlePhase::Liquid => self.liquid_color,
            ParticlePhase::Gas => self.gas_color,
        }
    }

    fn update_phases(&mut self) {
        let freeze = self.freeze;
        let boil = self.boil;
        for particle in &mut self.particles {
            particle.phase = match particle.phase {
                ParticlePhase::Solid => {
                    if boil.is_some_and(|point| particle.temperature > point + PHASE_HYSTERESIS) {
                        ParticlePhase::Gas
                    } else if freeze
                        .is_some_and(|point| particle.temperature > point + PHASE_HYSTERESIS)
                    {
                        ParticlePhase::Liquid
                    } else {
                        ParticlePhase::Solid
                    }
                }
                ParticlePhase::Liquid => {
                    if boil.is_some_and(|point| particle.temperature > point + PHASE_HYSTERESIS) {
                        ParticlePhase::Gas
                    } else if freeze
                        .is_some_and(|point| particle.temperature < point - PHASE_HYSTERESIS)
                    {
                        ParticlePhase::Solid
                    } else {
                        ParticlePhase::Liquid
                    }
                }
                ParticlePhase::Gas => {
                    if freeze.is_some_and(|point| particle.temperature < point - PHASE_HYSTERESIS) {
                        ParticlePhase::Solid
                    } else if boil
                        .is_some_and(|point| particle.temperature < point - PHASE_HYSTERESIS)
                    {
                        ParticlePhase::Liquid
                    } else {
                        ParticlePhase::Gas
                    }
                }
            };
        }
    }

    pub fn clear(&mut self) {
        self.particles.clear();
    }

    pub fn emit(&mut self, count: usize, x: f64, y: f64, vx: f64, vy: f64) {
        let remaining = self.max_particles.saturating_sub(self.particles.len());
        let count = count.min(remaining);
        if count == 0 {
            return;
        }
        let spacing = self.spacing.max(self.radius * 1.5);
        let columns = (count as f64).sqrt().ceil().max(1.0) as usize;
        let start_x = x - columns.saturating_sub(1) as f64 * spacing * 0.5;
        for index in 0..count {
            let column = index % columns;
            let row = index / columns;
            self.particles.push(Particle {
                x: start_x + column as f64 * spacing,
                y: y + row as f64 * spacing,
                vx,
                vy,
                mass: self.particle_mass,
                temperature: self.temperature,
                phase: ParticlePhase::for_kind(self.kind),
                wetness: 0.0,
                burning: false,
                fuel: 1.0,
            });
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsStats {
    pub bodies: usize,
    pub active_bodies: usize,
    pub sleeping_bodies: usize,
    pub colliders: usize,
    pub joints: usize,
    pub fields: usize,
    pub soft_bodies: usize,
    pub particles: usize,
    pub particle_systems: usize,
    pub contacts: usize,
    pub arcs: usize,
    pub effects: usize,
    pub em_pairs: usize,
    pub em_arcs: usize,
    pub step_ms: f64,
    pub em_ms: f64,
    pub sync_ms: f64,
    pub contacts_ms: f64,
    pub particles_ms: f64,
}

pub struct World {
    pub bodies: Vec<Body>,
    pub joints: Vec<Joint>,
    pub contacts: Vec<Contact>,
    pub arcs: Vec<Arc>,
    pub fields: Vec<Field>,
    pub custom_field_fns: Vec<Option<CustomFieldFn>>,
    pub models: Vec<PhysicsModel>,
    pub effects: Vec<Effect>,
    pub soft_body_entries: Vec<SoftBodyEntry>,
    pub particle_systems: Vec<ParticleSystem>,
    pub gravity: Vec2,
    pub sleep_enabled: bool,
    pub breakdown: f64,
    pub max_bodies: usize,
    pub max_particles: usize,
    pub max_effects: usize,
    pub bounds: Option<(f64, f64, f64, f64)>,
    pub auto_remove_out_of_bounds: bool,
    pub contact_events: Vec<ContactEvent>,
    pub paused: bool,
    pub time_scale: f64,
    pub substeps: usize,
    pub fixed_step: Option<f64>,
    pub accumulator: f64,
    pub layers: HashMap<String, u32>,
    rigid_bodies: RigidBodySet,
    colliders: ColliderSet,
    impulse_joints: ImpulseJointSet,
    multibody_joints: MultibodyJointSet,
    islands: IslandManager,
    broad_phase: BroadPhaseBvh,
    narrow_phase: NarrowPhase,
    soft_bodies: SoftBodySet,
    ccd_solver: CCDSolver,
    pipeline: PhysicsPipeline,
    integration_parameters: IntegrationParameters,
    body_handles: HashMap<usize, RigidBodyHandle>,
    collider_handles: HashMap<usize, Vec<ColliderHandle>>,
    joint_handles: HashMap<usize, ImpulseJointHandle>,
    removed_colliders: Vec<ColliderHandle>,
    queries_dirty: bool,
    prev_contacts: Vec<(usize, usize, bool)>,
    em_active: Vec<usize>,
    last_step_ms: f64,
    last_em_ms: f64,
    last_sync_ms: f64,
    last_contacts_ms: f64,
    last_em_pairs: usize,
    last_em_arcs: usize,
    last_particles_ms: f64,
}

impl Default for World {
    fn default() -> Self {
        let integration_parameters = IntegrationParameters {
            normalized_max_linear_velocity: 1_000_000.0,
            normalized_max_corrective_velocity: 300.0,
            num_solver_iterations: 8,
            ..IntegrationParameters::default()
        };
        Self {
            bodies: Vec::new(),
            joints: Vec::new(),
            contacts: Vec::new(),
            arcs: Vec::new(),
            fields: Vec::new(),
            custom_field_fns: Vec::new(),
            models: Vec::new(),
            effects: Vec::new(),
            soft_body_entries: Vec::new(),
            particle_systems: Vec::new(),
            gravity: Vec2::new(0.0, 0.0),
            sleep_enabled: false,
            breakdown: DEFAULT_BREAKDOWN,
            max_bodies: usize::MAX,
            max_particles: usize::MAX,
            max_effects: 256,
            bounds: None,
            auto_remove_out_of_bounds: false,
            contact_events: Vec::new(),
            paused: false,
            time_scale: 1.0,
            substeps: 1,
            fixed_step: None,
            accumulator: 0.0,
            layers: HashMap::new(),
            rigid_bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody_joints: MultibodyJointSet::new(),
            islands: IslandManager::new(),
            broad_phase: BroadPhaseBvh::new(),
            narrow_phase: NarrowPhase::new(),
            soft_bodies: SoftBodySet::new(),
            ccd_solver: CCDSolver::new(),
            pipeline: PhysicsPipeline::new(),
            integration_parameters,
            body_handles: HashMap::new(),
            collider_handles: HashMap::new(),
            joint_handles: HashMap::new(),
            removed_colliders: Vec::new(),
            queries_dirty: false,
            prev_contacts: Vec::new(),
            em_active: Vec::new(),
            last_step_ms: 0.0,
            last_em_ms: 0.0,
            last_sync_ms: 0.0,
            last_contacts_ms: 0.0,
            last_em_pairs: 0,
            last_em_arcs: 0,
            last_particles_ms: 0.0,
        }
    }
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn length(v: Vec2) -> f64 {
    dot(v, v).sqrt()
}

fn normalize(v: Vec2) -> Option<Vec2> {
    let len = length(v);
    if !len.is_finite() || len <= 1e-12 {
        return None;
    }
    Some(Vec2::new(v.x / len, v.y / len))
}

fn rotate(v: Vec2, c: f64, s: f64) -> Vec2 {
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

pub fn deg_to_rad(deg: f64) -> f64 {
    deg * 0.017453292519943295
}

pub fn rad_to_deg(rad: f64) -> f64 {
    rad * 57.29577951308232
}

pub fn round_half_away(v: f64) -> f64 {
    if v >= 0.0 {
        (v + 0.5).floor()
    } else {
        (v - 0.5).ceil()
    }
}

pub fn body_vertices(body: &Body) -> ([Vec2; 4], usize) {
    let c = body.angle.cos();
    let s = body.angle.sin();
    if body.shape == ShapeKind::Box {
        let local = [
            Vec2::new(-body.half_w, -body.half_h),
            Vec2::new(body.half_w, -body.half_h),
            Vec2::new(body.half_w, body.half_h),
            Vec2::new(-body.half_w, body.half_h),
        ];
        let mut out = [Vec2::new(0.0, 0.0); 4];
        for (index, point) in local.iter().enumerate() {
            let r = rotate(*point, c, s);
            out[index] = Vec2::new(body.x + r.x, body.y + r.y);
        }
        return (out, 4);
    }
    let mut out = [Vec2::new(0.0, 0.0); 4];
    for (index, point) in body.verts.iter().enumerate() {
        let r = rotate(*point, c, s);
        out[index] = Vec2::new(body.x + r.x, body.y + r.y);
    }
    (out, 3)
}

pub fn shape_area(body: &Body) -> f64 {
    if body.parts.is_empty() {
        return match body.shape {
            ShapeKind::Circle => std::f64::consts::PI * body.radius * body.radius,
            ShapeKind::Box => body.half_w * 2.0 * body.half_h * 2.0,
            ShapeKind::Triangle => polygon_area(&body.verts),
            ShapeKind::Capsule => {
                std::f64::consts::PI * body.radius * body.radius
                    + 4.0 * body.radius * body.capsule_half_height
            }
            ShapeKind::Polygon => polygon_area(&body.points),
            ShapeKind::Edge | ShapeKind::Polyline => 0.0,
        };
    }
    body.parts.iter().map(part_area).sum()
}

fn polygon_area(points: &[Vec2]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        area += a.x * b.y - a.y * b.x;
    }
    area.abs() * 0.5
}

fn part_area(part: &BodyPart) -> f64 {
    match part.shape {
        ShapeKind::Circle => std::f64::consts::PI * part.radius * part.radius,
        ShapeKind::Box => part.half_w * 2.0 * part.half_h * 2.0,
        ShapeKind::Triangle => polygon_area(&part.verts),
        ShapeKind::Capsule => {
            std::f64::consts::PI * part.radius * part.radius
                + 4.0 * part.radius * part.capsule_half_height
        }
        ShapeKind::Polygon => polygon_area(&part.points),
        ShapeKind::Edge | ShapeKind::Polyline => 0.0,
    }
}

fn part_radius(part: &BodyPart) -> f64 {
    match part.shape {
        ShapeKind::Circle => part.radius.max(0.0),
        ShapeKind::Box => (part.half_w * part.half_w + part.half_h * part.half_h).sqrt(),
        ShapeKind::Triangle => part
            .verts
            .iter()
            .map(|point| (point.x * point.x + point.y * point.y).sqrt())
            .fold(0.0, f64::max),
        ShapeKind::Capsule => part.radius.max(0.0) + part.capsule_half_height.max(0.0),
        ShapeKind::Polygon | ShapeKind::Edge | ShapeKind::Polyline => part
            .points
            .iter()
            .map(|point| (point.x * point.x + point.y * point.y).sqrt())
            .fold(0.0, f64::max),
    }
}

pub fn body_radius(body: &Body) -> f64 {
    if body.parts.is_empty() {
        return part_radius(&BodyPart::from_body(body));
    }
    body.parts
        .iter()
        .map(|part| (part.x * part.x + part.y * part.y).sqrt() + part_radius(part))
        .fold(0.0, f64::max)
}

fn part_reach(part: &BodyPart, direction: Vec2) -> f64 {
    let abs_x = direction.x.abs();
    let abs_y = direction.y.abs();
    match part.shape {
        ShapeKind::Circle => part.radius.max(0.0),
        ShapeKind::Box => {
            let tx = if abs_x > 1e-9 {
                part.half_w / abs_x
            } else {
                f64::INFINITY
            };
            let ty = if abs_y > 1e-9 {
                part.half_h / abs_y
            } else {
                f64::INFINITY
            };
            tx.min(ty).max(0.0)
        }
        ShapeKind::Triangle => part
            .verts
            .iter()
            .map(|point| dot(*point, direction))
            .fold(f64::NEG_INFINITY, f64::max)
            .max(0.0),
        ShapeKind::Capsule => {
            let along = if part.capsule_vertical { abs_y } else { abs_x };
            part.radius.max(0.0) + part.capsule_half_height.max(0.0) * along
        }
        ShapeKind::Polygon => part
            .points
            .iter()
            .map(|point| dot(*point, direction))
            .fold(f64::NEG_INFINITY, f64::max)
            .max(0.0),
        ShapeKind::Edge | ShapeKind::Polyline => part
            .points
            .iter()
            .map(|point| dot(*point, direction))
            .fold(f64::NEG_INFINITY, f64::max)
            .max(0.0),
    }
}

fn primary_reach(body: &Body, direction: Vec2) -> f64 {
    let abs_x = direction.x.abs();
    let abs_y = direction.y.abs();
    match body.shape {
        ShapeKind::Circle => body.radius.max(0.0),
        ShapeKind::Box => {
            let tx = if abs_x > 1e-9 {
                body.half_w / abs_x
            } else {
                f64::INFINITY
            };
            let ty = if abs_y > 1e-9 {
                body.half_h / abs_y
            } else {
                f64::INFINITY
            };
            tx.min(ty).max(0.0)
        }
        ShapeKind::Triangle => body
            .verts
            .iter()
            .map(|point| dot(*point, direction))
            .fold(f64::NEG_INFINITY, f64::max)
            .max(0.0),
        ShapeKind::Capsule => {
            let along = if body.capsule_vertical { abs_y } else { abs_x };
            body.radius.max(0.0) + body.capsule_half_height.max(0.0) * along
        }
        ShapeKind::Polygon => body
            .points
            .iter()
            .map(|point| dot(*point, direction))
            .fold(f64::NEG_INFINITY, f64::max)
            .max(0.0),
        ShapeKind::Edge | ShapeKind::Polyline => body
            .points
            .iter()
            .map(|point| dot(*point, direction))
            .fold(f64::NEG_INFINITY, f64::max)
            .max(0.0),
    }
}

fn body_reach(body: &Body, direction: Vec2) -> f64 {
    let Some(direction) = normalize(direction) else {
        return 0.0;
    };
    if body.parts.is_empty() {
        let c = body.angle.cos();
        let s = body.angle.sin();
        let local_direction = rotate(direction, c, -s);
        return primary_reach(body, local_direction);
    }
    let body_rotation = body.angle;
    body.parts
        .iter()
        .map(|part| {
            let offset = rotate(
                Vec2::new(part.x, part.y),
                body_rotation.cos(),
                body_rotation.sin(),
            );
            let local_direction = rotate(
                direction,
                (body_rotation + part.angle).cos(),
                -(body_rotation + part.angle).sin(),
            );
            dot(offset, direction) + part_reach(part, local_direction)
        })
        .fold(0.0, f64::max)
}

fn index_by_id(bodies: &[Body], id: usize) -> Option<usize> {
    if id == 0 || id > bodies.len() {
        return None;
    }
    let body = &bodies[id - 1];
    if body.used && body.id == id {
        Some(id - 1)
    } else {
        None
    }
}

fn field_index_by_id(fields: &[Field], id: usize) -> Option<usize> {
    if id == 0 || id > fields.len() {
        return None;
    }
    let field = &fields[id - 1];
    if field.used && field.id == id {
        Some(id - 1)
    } else {
        None
    }
}

pub fn wake_body(body: &mut Body) {
    body.sleeping = false;
    body.sleep_time = 0.0;
}

fn field_ratio(field: &Field, x: f64, y: f64) -> Option<f64> {
    let dx = x - field.x;
    let dy = y - field.y;
    match field.shape {
        ShapeKind::Circle => {
            let radius = field.radius.max(1e-9);
            let distance = (dx * dx + dy * dy).sqrt();
            (distance <= radius).then_some(distance / radius)
        }
        ShapeKind::Box => {
            let c = field.angle.cos();
            let s = field.angle.sin();
            let local_x = dx * c + dy * s;
            let local_y = -dx * s + dy * c;
            if local_x.abs() > field.half_w || local_y.abs() > field.half_h {
                return None;
            }
            let span = field.half_w.max(field.half_h).max(1e-9);
            Some((local_x * local_x + local_y * local_y).sqrt() / span)
        }
        ShapeKind::Triangle
        | ShapeKind::Capsule
        | ShapeKind::Polygon
        | ShapeKind::Edge
        | ShapeKind::Polyline => None,
    }
}

fn falloff_value(falloff: Falloff, ratio: f64) -> f64 {
    let ratio = ratio.clamp(0.0, 1.0);
    match falloff {
        Falloff::Constant => 1.0,
        Falloff::Linear => 1.0 - ratio,
        Falloff::Inverse => {
            let minimum = 0.15;
            minimum * minimum / (ratio * ratio).max(minimum * minimum)
        }
        Falloff::Gaussian => (-4.0 * ratio * ratio).exp(),
        Falloff::Smooth => {
            let t = 1.0 - ratio;
            t * t * (3.0 - 2.0 * t)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn field_force(
    field: &Field,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    charge: f64,
    pole: f64,
    gravity: Vec2,
) -> Option<Vec2> {
    let ratio = field_ratio(field, x, y)?;
    let scale = field.strength * falloff_value(field.falloff, ratio);
    if scale == 0.0 || !scale.is_finite() {
        return None;
    }
    let mut force = match field.kind {
        FieldKind::Magnet => {
            let dx = field.x - x;
            let dy = field.y - y;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 1e-9 {
                return None;
            }
            Vec2::new(dx / distance * scale, dy / distance * scale)
        }
        FieldKind::Vortex => {
            let dx = x - field.x;
            let dy = y - field.y;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 1e-9 {
                return None;
            }
            Vec2::new(-dy / distance * scale, dx / distance * scale)
        }
        FieldKind::Wind => Vec2::new(field.direction.cos() * scale, field.direction.sin() * scale),
        FieldKind::Drag => Vec2::new(-vx * scale, -vy * scale),
        FieldKind::Buoyancy => Vec2::new(-gravity.x * scale, -gravity.y * scale),
        FieldKind::Electric | FieldKind::Magnetic => {
            let dx = x - field.x;
            let dy = y - field.y;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 1e-9 {
                return None;
            }
            let charge = if field.kind == FieldKind::Electric {
                charge
            } else {
                pole
            };
            if charge == 0.0 {
                return None;
            }
            Vec2::new(
                dx / distance * scale * charge,
                dy / distance * scale * charge,
            )
        }
        FieldKind::Heat | FieldKind::Custom => return None,
    };
    if field.max_force > 0.0 {
        let magnitude = (force.x * force.x + force.y * force.y).sqrt();
        if magnitude > field.max_force && magnitude > 0.0 {
            let factor = field.max_force / magnitude;
            force.x *= factor;
            force.y *= factor;
        }
    }
    Some(force)
}

fn apply_field_forces(
    fields: &[Field],
    custom_field_fns: &[Option<CustomFieldFn>],
    bodies: &mut [Body],
    gravity: Vec2,
    dt: f64,
) {
    for field in fields.iter().filter(|field| field.used && field.enabled) {
        for body in bodies
            .iter_mut()
            .filter(|body| body.used && body.inv_mass > 0.0)
        {
            if (body.category & field.mask) == 0 || (field.category & body.mask) == 0 {
                continue;
            }
            let weight =
                field_ratio(field, body.x, body.y).map(|ratio| falloff_value(field.falloff, ratio));
            if field.kind == FieldKind::Heat {
                if let Some(weight) = weight {
                    let delta = field.strength * weight * body.thermal_conductivity * dt;
                    body.temperature = (body.temperature + delta)
                        .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                }
                continue;
            }
            if field.kind == FieldKind::Custom {
                if let (Some(weight), Some(Some(callback))) =
                    (weight, custom_field_fns.get(field.fn_id))
                {
                    let (fx, fy, dtemp) =
                        callback(body.x, body.y, body.vx, body.vy, body.temperature, weight);
                    let scale = field.strength * weight;
                    if fx.is_finite()
                        && fy.is_finite()
                        && fx * fx + fy * fy > 1e-18
                        && scale.is_finite()
                        && scale != 0.0
                    {
                        body.fx += fx * scale;
                        body.fy += fy * scale;
                        wake_body(body);
                    }
                    if dtemp.is_finite() && scale.is_finite() {
                        body.temperature = (body.temperature + dtemp * scale * dt)
                            .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                    }
                }
                continue;
            }
            let Some(force) = field_force(
                field,
                body.x,
                body.y,
                body.vx,
                body.vy,
                body.charge,
                body.pole,
                gravity,
            ) else {
                continue;
            };
            if force.x * force.x + force.y * force.y > 1e-18 {
                body.fx += force.x;
                body.fy += force.y;
                wake_body(body);
            }
        }
    }
}

fn apply_joint_motors(bodies: &mut [Body], joints: &[Joint], dt: f64) {
    for joint in joints
        .iter()
        .filter(|joint| joint.used && joint.kind == JointKind::Motor)
    {
        let (Some(ai), Some(bi)) = (index_by_id(bodies, joint.a), index_by_id(bodies, joint.b))
        else {
            continue;
        };
        if ai == bi || joint.max_torque <= 0.0 {
            continue;
        }
        let delta = joint.motor_speed - (bodies[bi].omega - bodies[ai].omega);
        if delta.abs() <= 1e-9 {
            continue;
        }
        let inv_inertia = bodies[ai].inv_inertia + bodies[bi].inv_inertia;
        if inv_inertia <= 0.0 {
            continue;
        }
        wake_body(&mut bodies[ai]);
        wake_body(&mut bodies[bi]);
        let torque = (delta / (inv_inertia * dt)).clamp(-joint.max_torque, joint.max_torque);
        bodies[ai].torque -= torque;
        bodies[bi].torque += torque;
    }
}

fn vector(v: Vec2) -> Vector {
    Vector::new(v.x as f32, v.y as f32)
}

fn body_pose(body: &Body) -> Pose {
    Pose::new(vector(Vec2::new(body.x, body.y)), body.angle as f32)
}

fn interaction_groups(category: u32, mask: u32) -> InteractionGroups {
    InteractionGroups::new(
        Group::from_bits_truncate(category),
        Group::from_bits_truncate(mask),
        InteractionTestMode::And,
    )
}

impl World {
    pub fn body(&self, id: usize) -> Option<&Body> {
        index_by_id(&self.bodies, id).map(|index| &self.bodies[index])
    }

    pub fn body_mut(&mut self, id: usize) -> Option<&mut Body> {
        index_by_id(&self.bodies, id).map(|index| &mut self.bodies[index])
    }

    pub fn clear(&mut self) {
        self.bodies.clear();
        self.joints.clear();
        self.contacts.clear();
        self.contact_events.clear();
        self.prev_contacts.clear();
        self.accumulator = 0.0;
        self.arcs.clear();
        self.fields.clear();
        self.custom_field_fns.clear();
        self.models.clear();
        self.effects.clear();
        self.soft_body_entries.clear();
        self.particle_systems.clear();
        self.rigid_bodies = RigidBodySet::new();
        self.colliders = ColliderSet::new();
        self.impulse_joints = ImpulseJointSet::new();
        self.multibody_joints = MultibodyJointSet::new();
        self.islands = IslandManager::new();
        self.broad_phase = BroadPhaseBvh::new();
        self.narrow_phase = NarrowPhase::new();
        self.soft_bodies = SoftBodySet::new();
        self.ccd_solver = CCDSolver::new();
        self.pipeline = PhysicsPipeline::new();
        self.body_handles.clear();
        self.collider_handles.clear();
        self.joint_handles.clear();
        self.removed_colliders.clear();
        self.queries_dirty = false;
        self.em_active.clear();
        self.last_step_ms = 0.0;
        self.last_em_ms = 0.0;
        self.last_sync_ms = 0.0;
        self.last_contacts_ms = 0.0;
        self.last_em_pairs = 0;
        self.last_em_arcs = 0;
        self.last_particles_ms = 0.0;
    }

    pub fn reset(&mut self) {
        self.clear();
        self.gravity = Vec2::new(0.0, 0.0);
        self.sleep_enabled = false;
        self.breakdown = DEFAULT_BREAKDOWN;
        self.bounds = None;
        self.auto_remove_out_of_bounds = false;
        self.paused = false;
        self.time_scale = 1.0;
        self.substeps = 1;
        self.fixed_step = None;
        self.accumulator = 0.0;
        self.layers.clear();
    }

    pub fn wake(&mut self, id: usize) {
        if let Some(body) = self.body_mut(id) {
            wake_body(body);
        }
        if let Some(handle) = self.body_handles.get(&id).copied()
            && let Some(body) = self.rigid_bodies.get_mut(handle)
        {
            body.wake_up(true);
        }
    }

    pub fn wake_all(&mut self) {
        for body in self.bodies.iter_mut().filter(|body| body.used) {
            wake_body(body);
        }
        for (_, body) in self.rigid_bodies.iter_mut() {
            body.wake_up(true);
        }
    }

    pub fn set_charge(&mut self, id: usize, charge: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.charge = charge;
        wake_body(body);
        true
    }

    pub fn set_resistance(&mut self, id: usize, resistance: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.resistance = resistance.max(0.0);
        wake_body(body);
        true
    }

    pub fn set_pole(&mut self, id: usize, pole: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.pole = pole;
        wake_body(body);
        true
    }

    pub fn set_sleep_enabled(&mut self, enabled: bool) {
        self.sleep_enabled = enabled;
        let ids = self
            .bodies
            .iter()
            .filter(|body| body.used)
            .map(|body| body.id)
            .collect::<Vec<_>>();
        for id in ids {
            let can_sleep = self.body(id).is_some_and(|body| body.can_sleep);
            self.apply_sleep_eligibility(id, can_sleep);
        }
        if !enabled {
            self.wake_all();
        }
    }

    fn apply_sleep_eligibility(&mut self, id: usize, can_sleep: bool) {
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return;
        };
        let Some(body) = self.rigid_bodies.get_mut(handle) else {
            return;
        };
        if self.sleep_enabled && can_sleep {
            let activation = body.activation_mut();
            *activation = RigidBodyActivation::active();
            activation.normalized_linear_threshold = 2.0;
            activation.angular_threshold = 0.05;
            activation.time_until_sleep = 0.5;
        } else {
            *body.activation_mut() = RigidBodyActivation::cannot_sleep();
            body.wake_up(true);
        }
    }

    pub fn add_body(&mut self, mut body: Body) -> Option<usize> {
        if self.body_count() >= self.max_bodies {
            return None;
        }
        let id = self.bodies.len() + 1;
        body.id = id;
        body.used = true;
        let rigid_body = self.build_rigid_body(&body);
        let rigid_handle = self.rigid_bodies.insert(rigid_body);
        let mut collider_handles = Vec::new();
        for collider in self.build_colliders(&body) {
            collider_handles.push(self.colliders.insert_with_parent(
                collider,
                rigid_handle,
                &mut self.rigid_bodies,
            ));
        }
        if collider_handles.is_empty() {
            self.rigid_bodies.remove(
                rigid_handle,
                &mut self.islands,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody_joints,
                &mut self.soft_bodies,
                true,
            );
            return None;
        }
        self.body_handles.insert(id, rigid_handle);
        self.collider_handles.insert(id, collider_handles);
        self.bodies.push(body);
        self.sync_body_mass(id, rigid_handle);
        self.apply_sleep_eligibility(id, self.body(id).is_some_and(|body| body.can_sleep));
        self.queries_dirty = true;
        Some(id)
    }

    fn sync_body_mass(&mut self, id: usize, handle: RigidBodyHandle) {
        let Some(rigid_body) = self.rigid_bodies.get(handle) else {
            return;
        };
        let props = rigid_body.mass_properties();
        let mass = props.local_mprops.mass() as f64;
        let inertia = props.local_mprops.principal_inertia() as f64;
        let inv_mass = props.effective_inv_mass.x as f64;
        let inv_inertia = props.effective_world_inv_inertia as f64;
        if let Some(body) = self.body_mut(id) {
            if mass.is_finite() && inv_mass.is_finite() {
                body.mass = mass;
                body.inv_mass = inv_mass;
            }
            if inertia.is_finite() && inv_inertia.is_finite() {
                body.inertia = inertia;
                body.inv_inertia = inv_inertia;
            }
        }
    }

    pub fn remove_body(&mut self, id: usize) -> bool {
        let Some(index) = index_by_id(&self.bodies, id) else {
            return false;
        };
        let joint_ids = self
            .joints
            .iter()
            .filter(|joint| joint.used && (joint.a == id || joint.b == id))
            .map(|joint| joint.id)
            .collect::<Vec<_>>();
        for joint_id in joint_ids {
            self.remove_joint(joint_id);
        }
        if let Some(collider_handles) = self.collider_handles.remove(&id) {
            self.removed_colliders.extend(collider_handles);
        }
        if let Some(handle) = self.body_handles.remove(&id) {
            self.rigid_bodies.remove(
                handle,
                &mut self.islands,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody_joints,
                &mut self.soft_bodies,
                true,
            );
        }
        self.bodies[index] = Body {
            id,
            ..Body::default()
        };
        self.queries_dirty = true;
        true
    }

    pub fn add_joint(&mut self, mut joint: Joint) -> Option<usize> {
        let id = self.joints.len() + 1;
        joint.id = id;
        joint.used = true;
        self.wake(joint.a);
        self.wake(joint.b);
        if let Some(handle) = self.build_impulse_joint(&joint) {
            self.joint_handles.insert(id, handle);
        }
        self.joints.push(joint);
        Some(id)
    }

    pub fn add_field(&mut self, mut field: Field) -> Option<usize> {
        if self.fields.len() >= MAX_FIELDS {
            return None;
        }
        let id = self.fields.len() + 1;
        field.id = id;
        field.used = true;
        self.fields.push(field);
        Some(id)
    }

    pub fn field(&self, id: usize) -> Option<&Field> {
        field_index_by_id(&self.fields, id).map(|index| &self.fields[index])
    }

    pub fn field_mut(&mut self, id: usize) -> Option<&mut Field> {
        field_index_by_id(&self.fields, id).map(|index| &mut self.fields[index])
    }

    pub fn remove_field(&mut self, id: usize) -> bool {
        let Some(index) = field_index_by_id(&self.fields, id) else {
            return false;
        };
        self.fields[index] = Field {
            id,
            ..Field::default()
        };
        true
    }

    pub fn add_custom_field_fn(&mut self, callback: CustomFieldFn) -> usize {
        let id = self.custom_field_fns.len();
        self.custom_field_fns.push(Some(callback));
        id
    }

    pub fn add_model(&mut self, mut model: PhysicsModel) -> usize {
        let id = self
            .models
            .iter()
            .filter(|entry| entry.used)
            .map(|entry| entry.id)
            .max()
            .unwrap_or(0)
            + 1;
        model.id = id;
        model.used = true;
        if let Some(slot) = self.models.iter_mut().find(|entry| !entry.used) {
            *slot = model;
        } else {
            self.models.push(model);
        }
        id
    }

    pub fn remove_model(&mut self, id: usize) -> bool {
        let Some(slot) = self
            .models
            .iter_mut()
            .find(|entry| entry.used && entry.id == id)
        else {
            return false;
        };
        *slot = PhysicsModel::default();
        true
    }

    pub fn set_limits(&mut self, max_bodies: usize, max_particles: usize, max_effects: usize) {
        self.max_bodies = max_bodies.max(1);
        self.max_particles = max_particles.max(1);
        self.max_effects = max_effects.max(1);
        self.enforce_limits();
    }

    pub fn limits(&self) -> (usize, usize, usize) {
        (self.max_bodies, self.max_particles, self.max_effects)
    }

    pub fn enforce_limits(&mut self) {
        let mut remaining = self.max_particles;
        for system in &mut self.particle_systems {
            if !system.used {
                continue;
            }
            system.max_particles = system.max_particles.min(self.max_particles);
            if system.particles.len() > remaining {
                system.particles.truncate(remaining);
                remaining = 0;
            } else {
                remaining -= system.particles.len();
            }
        }
        if self.effects.len() > self.max_effects {
            let drain = self.effects.len() - self.max_effects;
            self.effects.drain(0..drain);
        }
    }

    pub fn prune_particles(&mut self) -> usize {
        let mut removed = 0usize;
        for system in &mut self.particle_systems {
            if !system.used {
                continue;
            }
            let before = system.particles.len();
            system.particles.retain(|particle| {
                particle.x.is_finite()
                    && particle.y.is_finite()
                    && particle.vx.is_finite()
                    && particle.vy.is_finite()
                    && particle.temperature.is_finite()
                    && particle.mass.is_finite()
                    && particle.mass > 0.0
            });
            removed += before - system.particles.len();
        }
        removed
    }

    pub fn gc(&mut self) -> (usize, usize, usize) {
        let before_systems = self.particle_systems.iter().filter(|s| s.used).count();
        self.particle_systems
            .retain(|system| system.used && !system.particles.is_empty());
        let removed_systems =
            before_systems.saturating_sub(self.particle_systems.iter().filter(|s| s.used).count());
        let removed_particles = self.prune_particles();
        let before_effects = self.effects.len();
        self.effects
            .retain(|effect| effect.age < effect.duration && effect.radius.is_finite());
        let removed_effects = before_effects - self.effects.len();
        self.enforce_limits();
        (removed_systems, removed_particles, removed_effects)
    }

    pub fn explode(
        &mut self,
        x: f64,
        y: f64,
        radius: f64,
        power: f64,
        heat: f64,
        color: [f64; 4],
    ) -> usize {
        if !x.is_finite() || !y.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return 0;
        }
        let radius = radius.min(10_000.0);
        let mut affected = 0;
        for body in &mut self.bodies {
            if !body.used || body.inv_mass <= 0.0 {
                continue;
            }
            let dx = body.x - x;
            let dy = body.y - y;
            let distance = dx.hypot(dy);
            if distance > radius {
                continue;
            }
            let weight = 1.0 - distance / radius;
            let nx = if distance > 1e-9 { dx / distance } else { 0.0 };
            let ny = if distance > 1e-9 { dy / distance } else { -1.0 };
            body.fx += nx * power * weight;
            body.fy += ny * power * weight;
            body.temperature = (body.temperature + heat * weight)
                .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
            wake_body(body);
            affected += 1;
        }
        for system in &mut self.particle_systems {
            if !system.used {
                continue;
            }
            for particle in &mut system.particles {
                let dx = particle.x - x;
                let dy = particle.y - y;
                let distance = dx.hypot(dy);
                if distance > radius {
                    continue;
                }
                let weight = 1.0 - distance / radius;
                let nx = if distance > 1e-9 { dx / distance } else { 0.0 };
                let ny = if distance > 1e-9 { dy / distance } else { -1.0 };
                let impulse = power * weight / system.density.max(0.05);
                let inv_mass = if particle.mass > 0.0 {
                    1.0 / particle.mass
                } else {
                    0.0
                };
                particle.vx += nx * impulse * inv_mass * 0.25;
                particle.vy += ny * impulse * inv_mass * 0.25;
                particle.temperature = (particle.temperature + heat * weight)
                    .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                affected += 1;
            }
            system.update_phases();
        }
        if power.is_finite() && power.abs() > 0.0 {
            self.effects.push(Effect {
                x,
                y,
                radius,
                age: 0.0,
                duration: 0.45,
                color,
            });
            let max_effects = self.max_effects.max(1);
            if self.effects.len() > max_effects {
                let drain = self.effects.len() - max_effects;
                self.effects.drain(0..drain);
            }
        }
        affected
    }

    pub fn field_count(&self) -> usize {
        self.fields.iter().filter(|field| field.used).count()
    }

    pub fn clear_fields(&mut self) {
        self.fields.clear();
    }

    pub fn remove_joint(&mut self, id: usize) -> bool {
        let Some(index) = self
            .joints
            .iter()
            .position(|joint| joint.used && joint.id == id)
        else {
            return false;
        };
        let (a, b) = (self.joints[index].a, self.joints[index].b);
        if let Some(handle) = self.joint_handles.remove(&id) {
            self.impulse_joints.remove(handle, true);
        }
        self.wake(a);
        self.wake(b);
        self.joints[index] = Joint {
            id,
            ..Joint::default()
        };
        true
    }

    pub fn stats(&self) -> PhysicsStats {
        let bodies = self.bodies.iter().filter(|body| body.used).count();
        let sleeping_bodies = self
            .bodies
            .iter()
            .filter(|body| body.used && body.sleeping)
            .count();
        let active_bodies = bodies.saturating_sub(sleeping_bodies);
        let colliders = self.collider_handles.values().map(Vec::len).sum();
        PhysicsStats {
            bodies,
            active_bodies,
            sleeping_bodies,
            colliders,
            joints: self.joint_count(),
            fields: self.field_count(),
            soft_bodies: self.soft_bodies.len(),
            particles: self
                .particle_systems
                .iter()
                .filter(|system| system.used)
                .map(|system| system.particles.len())
                .sum(),
            particle_systems: self
                .particle_systems
                .iter()
                .filter(|system| system.used)
                .count(),
            contacts: self.contacts.len(),
            arcs: self.arcs.len(),
            effects: self.effects.len(),
            em_pairs: self.last_em_pairs,
            em_arcs: self.last_em_arcs,
            step_ms: self.last_step_ms,
            em_ms: self.last_em_ms,
            sync_ms: self.last_sync_ms,
            contacts_ms: self.last_contacts_ms,
            particles_ms: self.last_particles_ms,
        }
    }

    pub fn add_soft_body(
        &mut self,
        builder: SoftBodyBuilder,
        color: [f64; 4],
        line_width: f64,
        filled: bool,
    ) -> usize {
        let id = self.soft_body_entries.len() + 1;
        let builder = builder.user_data(id as u128);
        let handle = self
            .soft_bodies
            .insert(builder, &mut self.rigid_bodies, &mut self.colliders);
        self.soft_body_entries.push(SoftBodyEntry {
            id,
            handle: Some(handle),
            color,
            line_width,
            filled,
        });
        self.queries_dirty = true;
        id
    }

    pub fn remove_soft_body(&mut self, id: usize) -> bool {
        let Some(index) = self.soft_body_entries.iter().position(|e| e.id == id) else {
            return false;
        };
        let Some(handle) = self.soft_body_entries[index].handle.take() else {
            return false;
        };
        let before = self
            .colliders
            .iter()
            .map(|(handle, _)| handle)
            .collect::<Vec<_>>();
        self.soft_bodies.remove(
            handle,
            &mut self.islands,
            &mut self.rigid_bodies,
            &mut self.colliders,
            &mut self.impulse_joints,
            &mut self.multibody_joints,
        );
        self.removed_colliders.extend(
            before
                .into_iter()
                .filter(|handle| self.colliders.get(*handle).is_none()),
        );
        self.queries_dirty = true;
        true
    }

    pub fn soft_body_entry(&self, id: usize) -> Option<&SoftBodyEntry> {
        self.soft_body_entries.iter().find(|entry| entry.id == id)
    }

    pub fn soft_body(&self, id: usize) -> Option<&rapier2d::dynamics::SoftBody> {
        self.soft_body_entry(id)
            .and_then(|entry| entry.handle)
            .and_then(|handle| self.soft_bodies.get(handle))
    }

    pub fn soft_body_mut(
        &mut self,
        handle: SoftBodyHandle,
    ) -> Option<&mut rapier2d::dynamics::SoftBody> {
        self.soft_bodies.get_mut(handle)
    }

    pub fn soft_body_count(&self) -> usize {
        self.soft_body_entries
            .iter()
            .filter(|entry| entry.handle.is_some())
            .count()
    }

    pub fn add_particle_system(&mut self, mut system: ParticleSystem) -> usize {
        let remaining = self.max_particles.saturating_sub(self.particle_count());
        system.max_particles = system.max_particles.min(remaining);
        let id = self.particle_systems.len() + 1;
        system.id = id;
        system.used = true;
        self.particle_systems.push(system);
        self.enforce_limits();
        id
    }

    pub fn remove_particle_system(&mut self, id: usize) -> bool {
        let Some(system) = self
            .particle_systems
            .iter_mut()
            .find(|system| system.id == id && system.used)
        else {
            return false;
        };
        system.used = false;
        system.particles.clear();
        true
    }

    pub fn particle_system(&self, id: usize) -> Option<&ParticleSystem> {
        self.particle_systems
            .iter()
            .find(|system| system.id == id && system.used)
    }

    pub fn particle_system_mut(&mut self, id: usize) -> Option<&mut ParticleSystem> {
        self.particle_systems
            .iter_mut()
            .find(|system| system.id == id && system.used)
    }

    pub fn particle_system_count(&self) -> usize {
        self.particle_systems
            .iter()
            .filter(|system| system.used)
            .count()
    }

    pub fn particle_count(&self) -> usize {
        self.particle_systems
            .iter()
            .filter(|system| system.used)
            .map(|system| system.particles.len())
            .sum()
    }

    pub fn body_count(&self) -> usize {
        self.bodies.iter().filter(|body| body.used).count()
    }

    pub fn joint_count(&self) -> usize {
        self.joints.iter().filter(|joint| joint.used).count()
    }

    pub fn set_position(&mut self, id: usize, x: f64, y: f64, angle: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.x = x;
        body.y = y;
        body.angle = angle;
        wake_body(body);
        let pose = body_pose(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
            return false;
        };
        rigid_body.set_position(pose, true);
        self.rigid_bodies
            .propagate_modified_body_positions_to_colliders(&mut self.colliders);
        self.queries_dirty = true;
        true
    }

    pub fn set_velocity(&mut self, id: usize, vx: f64, vy: f64, omega: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.vx = vx;
        body.vy = vy;
        body.omega = omega;
        wake_body(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
            return false;
        };
        rigid_body.set_linvel(vector(Vec2::new(vx, vy)), true);
        rigid_body.set_angvel(omega as f32, true);
        true
    }

    pub fn apply_force(&mut self, id: usize, fx: f64, fy: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.fx += fx;
        body.fy += fy;
        wake_body(body);
        true
    }

    pub fn apply_force_at(&mut self, id: usize, fx: f64, fy: f64, px: f64, py: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.fx += fx;
        body.fy += fy;
        body.torque += (px - body.x) * fy - (py - body.y) * fx;
        wake_body(body);
        true
    }

    pub fn apply_impulse(&mut self, id: usize, ix: f64, iy: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        wake_body(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let (vx, vy, omega) = {
            let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
                return false;
            };
            rigid_body.apply_impulse(vector(Vec2::new(ix, iy)), true);
            (
                rigid_body.linvel().x as f64,
                rigid_body.linvel().y as f64,
                rigid_body.angvel() as f64,
            )
        };
        if let Some(body) = self.body_mut(id) {
            body.vx = vx;
            body.vy = vy;
            body.omega = omega;
        }
        true
    }

    pub fn apply_impulse_at(&mut self, id: usize, ix: f64, iy: f64, px: f64, py: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        wake_body(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let (vx, vy, omega) = {
            let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
                return false;
            };
            rigid_body.apply_impulse_at_point(
                vector(Vec2::new(ix, iy)),
                vector(Vec2::new(px, py)),
                true,
            );
            (
                rigid_body.linvel().x as f64,
                rigid_body.linvel().y as f64,
                rigid_body.angvel() as f64,
            )
        };
        if let Some(body) = self.body_mut(id) {
            body.vx = vx;
            body.vy = vy;
            body.omega = omega;
        }
        true
    }

    pub fn apply_torque(&mut self, id: usize, torque: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.torque += torque;
        wake_body(body);
        true
    }

    pub fn set_gravity_scale(&mut self, id: usize, scale: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.gravity_scale = scale;
        wake_body(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
            return false;
        };
        rigid_body.set_gravity_scale(scale as f32, true);
        true
    }

    pub fn apply_torque_impulse(&mut self, id: usize, impulse: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        wake_body(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
            return false;
        };
        rigid_body.apply_torque_impulse(impulse as f32, true);
        let omega = rigid_body.angvel() as f64;
        if let Some(body) = self.body_mut(id) {
            body.omega = omega;
        }
        true
    }

    pub fn set_linear_damping(&mut self, id: usize, damping: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.linear_damping = damping;
        wake_body(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
            return false;
        };
        rigid_body.set_linear_damping(damping as f32);
        true
    }

    pub fn set_angular_damping(&mut self, id: usize, damping: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.angular_damping = damping;
        wake_body(body);
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
            return false;
        };
        rigid_body.set_angular_damping(damping as f32);
        true
    }

    pub fn set_friction(&mut self, id: usize, friction: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.friction = friction;
        let Some(handles) = self.collider_handles.get(&id) else {
            return false;
        };
        let mut updated = false;
        for handle in handles {
            if let Some(collider) = self.colliders.get_mut(*handle) {
                collider.set_friction(friction as f32);
                updated = true;
            }
        }
        updated
    }

    pub fn set_restitution(&mut self, id: usize, restitution: f64) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.restitution = restitution;
        let Some(handles) = self.collider_handles.get(&id) else {
            return false;
        };
        let mut updated = false;
        for handle in handles {
            if let Some(collider) = self.colliders.get_mut(*handle) {
                collider.set_restitution(restitution as f32);
                updated = true;
            }
        }
        updated
    }

    pub fn set_sensor(&mut self, id: usize, enabled: bool) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.sensor = enabled;
        wake_body(body);
        let Some(handles) = self.collider_handles.get(&id) else {
            return false;
        };
        let mut updated = false;
        for handle in handles {
            if let Some(collider) = self.colliders.get_mut(*handle) {
                collider.set_sensor(enabled);
                updated = true;
            }
        }
        if updated {
            self.queries_dirty = true;
        }
        updated
    }

    pub fn set_filter(&mut self, id: usize, category: Option<u32>, mask: Option<u32>) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        if let Some(category) = category {
            body.category = category;
        }
        if let Some(mask) = mask {
            body.mask = mask;
        }
        let category = body.category;
        let mask = body.mask;
        wake_body(body);
        let Some(handles) = self.collider_handles.get(&id) else {
            return false;
        };
        let mut updated = false;
        for handle in handles {
            if let Some(collider) = self.colliders.get_mut(*handle) {
                collider.set_collision_groups(interaction_groups(category, mask));
                updated = true;
            }
        }
        if updated {
            self.queries_dirty = true;
        }
        updated
    }

    pub fn set_ccd(&mut self, id: usize, enabled: bool) -> bool {
        let Some(body) = self.body_mut(id) else {
            return false;
        };
        body.ccd = enabled;
        let Some(handle) = self.body_handles.get(&id).copied() else {
            return false;
        };
        let Some(rigid_body) = self.rigid_bodies.get_mut(handle) else {
            return false;
        };
        rigid_body.enable_ccd(enabled);
        true
    }

    fn build_rigid_body(&self, body: &Body) -> RigidBody {
        let builder = match body.kind {
            BodyType::Dynamic => RigidBodyBuilder::dynamic(),
            BodyType::Static => RigidBodyBuilder::fixed(),
            BodyType::Kinematic => RigidBodyBuilder::kinematic_velocity_based(),
        }
        .pose(body_pose(body))
        .linvel(vector(Vec2::new(body.vx, body.vy)))
        .angvel(body.omega as f32)
        .linear_damping(body.linear_damping as f32)
        .angular_damping(body.angular_damping as f32)
        .gravity_scale(body.gravity_scale as f32)
        .can_sleep(body.can_sleep)
        .sleeping(body.sleeping)
        .ccd_enabled(body.ccd)
        .user_data(body.id as u128);
        builder.build()
    }

    fn build_colliders(&self, body: &Body) -> Vec<Collider> {
        let parts = if body.parts.is_empty() {
            vec![BodyPart::from_body(body)]
        } else {
            body.parts.clone()
        };
        let total_area = parts.iter().map(part_area).sum::<f64>();
        let part_count = parts.len().max(1) as f64;
        let mut colliders = Vec::with_capacity(parts.len());
        for part in parts {
            let builder = match part.shape {
                ShapeKind::Circle => Some(ColliderBuilder::ball(part.radius as f32)),
                ShapeKind::Box => Some(ColliderBuilder::cuboid(
                    part.half_w as f32,
                    part.half_h as f32,
                )),
                ShapeKind::Triangle => Some(ColliderBuilder::triangle(
                    vector(part.verts[0]),
                    vector(part.verts[1]),
                    vector(part.verts[2]),
                )),
                ShapeKind::Capsule => Some(if part.capsule_vertical {
                    ColliderBuilder::capsule_y(part.capsule_half_height as f32, part.radius as f32)
                } else {
                    ColliderBuilder::capsule_x(part.capsule_half_height as f32, part.radius as f32)
                }),
                ShapeKind::Polygon => {
                    let points = part
                        .points
                        .iter()
                        .map(|point| vector(*point))
                        .collect::<Vec<_>>();
                    ColliderBuilder::convex_hull(&points)
                }
                ShapeKind::Edge => {
                    if part.points.len() < 2 {
                        None
                    } else {
                        Some(ColliderBuilder::segment(
                            vector(part.points[0]),
                            vector(part.points[1]),
                        ))
                    }
                }
                ShapeKind::Polyline => {
                    if part.points.len() < 2 {
                        None
                    } else {
                        Some(ColliderBuilder::polyline(
                            part.points.iter().map(|point| vector(*point)).collect(),
                            None,
                        ))
                    }
                }
            };
            let Some(builder) = builder else {
                continue;
            };
            let area = part_area(&part);
            let part_mass = if body.parts.is_empty() {
                body.mass
            } else if total_area > 1e-9 {
                body.mass * area / total_area
            } else {
                body.mass / part_count
            };
            let collider = builder
                .position(Pose::new(
                    vector(Vec2::new(part.x, part.y)),
                    part.angle as f32,
                ))
                .mass(part_mass as f32)
                .friction(body.friction as f32)
                .restitution(body.restitution as f32)
                .sensor(body.sensor)
                .active_collision_types(if body.sensor {
                    ActiveCollisionTypes::all()
                } else {
                    ActiveCollisionTypes::default()
                })
                .collision_groups(interaction_groups(body.category, body.mask))
                .user_data(body.id as u128)
                .build();
            colliders.push(collider);
        }
        colliders
    }

    fn build_impulse_joint(&mut self, joint: &Joint) -> Option<ImpulseJointHandle> {
        if joint.kind == JointKind::Motor {
            return None;
        }
        let body1 = self.body_handles.get(&joint.a).copied()?;
        let body2 = self.body_handles.get(&joint.b).copied()?;
        if body1 == body2 {
            return None;
        }
        let local_a = vector(joint.local_a);
        let local_b = vector(joint.local_b);
        let axis = vector(normalize(joint.axis).unwrap_or(Vec2::new(1.0, 0.0)));
        let data: GenericJoint = match joint.kind {
            JointKind::Spring => {
                let stiffness = joint.stiffness.max(0.0) as f32;
                let damping = joint.damping.max(0.0) as f32;
                SpringJointBuilder::new(joint.rest as f32, stiffness, damping)
                    .local_anchor1(local_a)
                    .local_anchor2(local_b)
                    .contacts_enabled(true)
                    .build()
                    .into()
            }
            JointKind::Distance => {
                let stiffness = (joint.stiffness.clamp(0.0, 1.0) * 2_000.0) as f32;
                let damping = (joint.damping.clamp(0.0, 1.0) * 20.0 + 20.0) as f32;
                SpringJointBuilder::new(joint.rest as f32, stiffness, damping)
                    .local_anchor1(local_a)
                    .local_anchor2(local_b)
                    .contacts_enabled(true)
                    .build()
                    .into()
            }
            JointKind::Rope => {
                if joint.stiffness < 1.0 {
                    return None;
                }
                RopeJointBuilder::new(joint.rest as f32)
                    .local_anchor1(local_a)
                    .local_anchor2(local_b)
                    .contacts_enabled(true)
                    .build()
                    .into()
            }
            JointKind::Pin => {
                let mut builder = RevoluteJointBuilder::new()
                    .local_anchor1(local_a)
                    .local_anchor2(local_b)
                    .contacts_enabled(true);
                if joint.limits_enabled {
                    builder = builder.limits([joint.limit_min as f32, joint.limit_max as f32]);
                }
                if joint.max_torque > 0.0 {
                    builder = builder
                        .motor_velocity(joint.motor_speed as f32, joint.damping as f32)
                        .motor_max_force(joint.max_torque as f32);
                }
                builder.build().into()
            }
            JointKind::Prismatic => {
                let mut builder = PrismaticJointBuilder::new(axis)
                    .local_anchor1(local_a)
                    .local_anchor2(local_b)
                    .contacts_enabled(true);
                if joint.limits_enabled {
                    builder = builder.limits([joint.limit_min as f32, joint.limit_max as f32]);
                }
                if joint.max_torque > 0.0 {
                    builder = builder
                        .motor_velocity(joint.motor_speed as f32, joint.damping as f32)
                        .motor_max_force(joint.max_torque as f32);
                }
                builder.build().into()
            }
            JointKind::PinSlot => {
                let mut builder = PinSlotJointBuilder::new(axis)
                    .local_anchor1(local_a)
                    .local_anchor2(local_b)
                    .contacts_enabled(true);
                if joint.limits_enabled {
                    builder = builder.limits([joint.limit_min as f32, joint.limit_max as f32]);
                }
                if joint.max_torque > 0.0 {
                    builder = builder
                        .motor_velocity(joint.motor_speed as f32, joint.damping as f32)
                        .motor_max_force(joint.max_torque as f32);
                }
                builder.build().into()
            }
            JointKind::Weld => FixedJointBuilder::new()
                .local_frame1(Pose::new(local_a, 0.0))
                .local_frame2(Pose::new(local_b, -(joint.rest_angle as f32)))
                .contacts_enabled(true)
                .build()
                .into(),
            JointKind::Motor => return None,
        };
        Some(self.impulse_joints.insert(body1, body2, data, true))
    }

    pub fn set_bounds(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64, remove: bool) {
        self.bounds = Some((
            min_x.min(max_x),
            min_y.min(max_y),
            min_x.max(max_x),
            min_y.max(max_y),
        ));
        self.auto_remove_out_of_bounds = remove;
    }

    pub fn clear_bounds(&mut self) {
        self.bounds = None;
        self.auto_remove_out_of_bounds = false;
    }

    pub fn step(&mut self, dt: f64) -> usize {
        self.contacts.clear();
        self.arcs.clear();
        self.contact_events.clear();
        if !dt.is_finite() || dt <= 0.0 || self.paused {
            self.prev_contacts.clear();
            return 0;
        }
        let scaled = (dt * self.time_scale.clamp(0.0, 100.0)).min(4.0);
        let mut all_contacts = Vec::new();
        let mut all_arcs = Vec::new();
        if let Some(fixed) = self.fixed_step.filter(|v| v.is_finite() && *v > 0.0) {
            self.accumulator = (self.accumulator + scaled).min(fixed * 16.0);
            let mut iterations = 0;
            while self.accumulator >= fixed && iterations < 16 {
                self.step_single(fixed);
                all_contacts.append(&mut self.contacts);
                all_arcs.append(&mut self.arcs);
                self.accumulator -= fixed;
                iterations += 1;
            }
        } else {
            let substeps = self.substeps.clamp(1, 16);
            let sub_dt = scaled / substeps as f64;
            for _ in 0..substeps {
                self.step_single(sub_dt);
                all_contacts.append(&mut self.contacts);
                all_arcs.append(&mut self.arcs);
            }
        }
        self.contacts = all_contacts;
        self.arcs = all_arcs;
        self.compute_contact_events();
        self.contacts.len()
    }

    fn compute_contact_events(&mut self) {
        let mut current: Vec<(usize, usize, bool, usize)> = self
            .contacts
            .iter()
            .enumerate()
            .map(|(i, c)| (c.a.min(c.b), c.a.max(c.b), c.sensor, i))
            .collect();
        current.sort_unstable_by_key(|&(a, b, sensor, _)| (a, b, sensor));
        let mut keys = Vec::with_capacity(current.len());
        for (a, b, sensor, index) in &current {
            let key = (*a, *b, *sensor);
            if keys.last().map(|last| *last == key).unwrap_or(false) {
                continue;
            }
            keys.push(key);
            let contact = self.contacts[*index];
            if !self.prev_contacts.contains(&key) {
                self.contact_events.push(ContactEvent {
                    kind: ContactEventKind::Started,
                    a: contact.a,
                    b: contact.b,
                    sensor: contact.sensor,
                    px: contact.px,
                    py: contact.py,
                    nx: contact.nx,
                    ny: contact.ny,
                });
            }
        }
        for &(a, b, sensor) in &self.prev_contacts {
            if !keys.contains(&(a, b, sensor)) {
                self.contact_events.push(ContactEvent {
                    kind: ContactEventKind::Ended,
                    a,
                    b,
                    sensor,
                    px: 0.0,
                    py: 0.0,
                    nx: 0.0,
                    ny: 0.0,
                });
            }
        }
        self.prev_contacts = keys;
    }

    fn step_single(&mut self, dt: f64) -> usize {
        self.contacts.clear();
        self.arcs.clear();
        if !dt.is_finite() || dt <= 0.0 {
            return 0;
        }
        let dt = dt.min(1.0 / 30.0);
        let started = Instant::now();
        for effect in &mut self.effects {
            effect.age += dt;
        }
        self.effects.retain(|effect| effect.age < effect.duration);
        let mut removed_bodies = Vec::new();
        for body in &mut self.bodies {
            if !body.used {
                continue;
            }
            if let Some(life) = body.lifetime {
                let next = life - dt;
                body.lifetime = Some(next);
                if next <= 0.0 {
                    removed_bodies.push(body.id);
                }
            }
        }
        for id in removed_bodies {
            self.remove_body(id);
        }
        if self.auto_remove_out_of_bounds
            && let Some((min_x, min_y, max_x, max_y)) = self.bounds
        {
            let margin = 256.0;
            let ids: Vec<usize> = self
                .bodies
                .iter()
                .filter(|b| b.used)
                .filter(|b| {
                    b.x < min_x - margin
                        || b.x > max_x + margin
                        || b.y < min_y - margin
                        || b.y > max_y + margin
                })
                .map(|b| b.id)
                .collect();
            for id in ids {
                self.remove_body(id);
            }
        }
        for index in 0..self.joints.len() {
            let joint = self.joints[index];
            if joint.used {
                self.wake(joint.a);
                self.wake(joint.b);
            }
        }
        apply_field_forces(
            &self.fields,
            &self.custom_field_fns,
            &mut self.bodies,
            self.gravity,
            dt,
        );
        self.apply_model_body_forces(dt);
        apply_joint_motors(&mut self.bodies, &self.joints, dt);
        let em_started = Instant::now();
        self.apply_electromagnetism();
        self.last_em_ms = em_started.elapsed().as_secs_f64() * 1000.0;
        self.flush_forces();
        self.enforce_rope_limits();
        let particles_started = Instant::now();
        self.step_particles(dt);
        self.apply_custom_models(dt);
        self.exchange_cross_system(dt);
        self.break_joints(dt);
        self.last_particles_ms = particles_started.elapsed().as_secs_f64() * 1000.0;
        self.integration_parameters.dt = dt as f32;
        self.pipeline.step(
            vector(self.gravity),
            &self.integration_parameters,
            &mut self.islands,
            &mut self.broad_phase,
            &mut self.narrow_phase,
            &mut self.rigid_bodies,
            &mut self.colliders,
            &mut self.impulse_joints,
            &mut self.multibody_joints,
            &mut self.soft_bodies,
            &mut self.ccd_solver,
            &(),
            &(),
        );
        self.removed_colliders.clear();
        self.queries_dirty = false;
        let sync_started = Instant::now();
        self.sync_bodies();
        self.last_sync_ms = sync_started.elapsed().as_secs_f64() * 1000.0;
        let contacts_started = Instant::now();
        self.collect_contacts();
        self.last_contacts_ms = contacts_started.elapsed().as_secs_f64() * 1000.0;
        self.last_step_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.contacts.len()
    }

    fn step_particles(&mut self, dt: f64) {
        let bounds = if self.auto_remove_out_of_bounds {
            self.bounds
        } else {
            None
        };
        let mut systems = std::mem::take(&mut self.particle_systems);
        for system in &mut systems {
            if system.used && !system.particles.is_empty() {
                self.step_particle_system(system, dt);
                if let Some((min_x, min_y, max_x, max_y)) = bounds {
                    let margin = 256.0;
                    system.particles.retain(|p| {
                        p.x >= min_x - margin
                            && p.x <= max_x + margin
                            && p.y >= min_y - margin
                            && p.y <= max_y + margin
                    });
                }
            }
        }
        self.particle_systems = systems;
        self.enforce_limits();
    }

    fn apply_model_body_forces(&mut self, dt: f64) {
        if self.models.is_empty() {
            return;
        }
        let models: Vec<PhysicsModel> = self
            .models
            .iter()
            .filter(|model| model.used && model.body_force.is_some())
            .cloned()
            .collect();
        if models.is_empty() {
            return;
        }
        for body in &mut self.bodies {
            if !body.used || body.inv_mass <= 0.0 {
                continue;
            }
            for model in &models {
                if (body.category & model.mask) == 0 || (model.category & body.mask) == 0 {
                    continue;
                }
                if let Some(callback) = &model.body_force {
                    let (fx, fy, dtemp) = callback(body, dt);
                    if fx.is_finite() && fy.is_finite() {
                        body.fx += fx;
                        body.fy += fy;
                        wake_body(body);
                    }
                    if dtemp.is_finite() {
                        body.temperature = (body.temperature + dtemp * dt)
                            .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                    }
                }
            }
        }
    }

    fn apply_custom_models(&mut self, dt: f64) {
        if self.models.is_empty() {
            return;
        }
        let models: Vec<PhysicsModel> = self
            .models
            .iter()
            .filter(|model| model.used)
            .cloned()
            .collect();
        if models.is_empty() {
            return;
        }
        for system in &mut self.particle_systems {
            if !system.used {
                continue;
            }
            for index in 0..system.particles.len() {
                let mut particle = system.particles[index];
                let mut events: Vec<(Option<PhaseEventFn>, ParticlePhase, ParticlePhase)> =
                    Vec::new();
                for model in &models {
                    if (system.category & model.mask) == 0 || (model.category & system.mask) == 0 {
                        continue;
                    }
                    if let Some(callback) = &model.force {
                        let (fx, fy, dtemp) = callback(&particle, dt);
                        let inv_mass = if particle.mass > 0.0 {
                            1.0 / particle.mass
                        } else {
                            0.0
                        };
                        if fx.is_finite() && fy.is_finite() {
                            particle.vx += fx * inv_mass * dt;
                            particle.vy += fy * inv_mass * dt;
                        }
                        if dtemp.is_finite() {
                            particle.temperature = (particle.temperature + dtemp * dt)
                                .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                        }
                    }
                    if let Some(callback) = &model.phase
                        && let Some(phase) = callback(&particle)
                        && phase != particle.phase
                    {
                        events.push((model.on_phase.clone(), particle.phase, phase));
                        particle.phase = phase;
                    }
                }
                system.particles[index] = particle;
                for (callback, from, to) in events {
                    if let Some(callback) = callback {
                        callback(&particle, from, to);
                    }
                }
            }
        }
    }

    fn exchange_cross_system(&mut self, dt: f64) {
        if self.particle_systems.len() < 2 {
            return;
        }
        let mut entries: Vec<(usize, usize)> = Vec::new();
        let mut h = 0.0_f64;
        for (si, system) in self.particle_systems.iter().enumerate() {
            if !system.used || system.particles.is_empty() {
                continue;
            }
            h = h.max(system.smoothing.max(system.radius * 2.0));
            for pi in 0..system.particles.len() {
                entries.push((si, pi));
            }
        }
        if entries.len() < 2 || !h.is_finite() || h <= 0.0 {
            return;
        }
        let h = h.min(64.0);
        let inv_h = 1.0 / h;
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (local, &(si, pi)) in entries.iter().enumerate() {
            let particle = &self.particle_systems[si].particles[pi];
            if !particle.x.is_finite() || !particle.y.is_finite() {
                continue;
            }
            let cell = (
                (particle.x * inv_h).floor() as i32,
                (particle.y * inv_h).floor() as i32,
            );
            grid.entry(cell).or_default().push(local);
        }
        let n = entries.len();
        let mut temp_deltas = vec![0.0_f64; n];
        let mut wet_deltas = vec![0.0_f64; n];
        let mut fuel_deltas = vec![0.0_f64; n];
        let mut pos_deltas = vec![(0.0_f64, 0.0_f64); n];
        let mut vel_deltas = vec![(0.0_f64, 0.0_f64); n];
        let gravity = self.gravity;
        for a_local in 0..n {
            let (sa, pa) = entries[a_local];
            let system_a = &self.particle_systems[sa];
            let a = system_a.particles[pa];
            if !a.x.is_finite() || !a.y.is_finite() {
                continue;
            }
            let cx = (a.x * inv_h).floor() as i32;
            let cy = (a.y * inv_h).floor() as i32;
            for ox in -1..=1 {
                for oy in -1..=1 {
                    let Some(neighbors) = grid.get(&(cx + ox, cy + oy)) else {
                        continue;
                    };
                    for &b_local in neighbors {
                        if b_local <= a_local {
                            continue;
                        }
                        let (sb, pb) = entries[b_local];
                        if sa == sb {
                            continue;
                        }
                        let system_b = &self.particle_systems[sb];
                        if (system_a.category & system_b.mask) == 0
                            || (system_b.category & system_a.mask) == 0
                        {
                            continue;
                        }
                        let b = system_b.particles[pb];
                        let dx = b.x - a.x;
                        let dy = b.y - a.y;
                        let distance = dx.hypot(dy);
                        if distance >= h || !distance.is_finite() {
                            continue;
                        }
                        let weight = 1.0 - distance / h;
                        let conduction = (system_a.conduction + system_b.conduction) * 0.5;
                        let transfer = (conduction * weight * dt * 0.5).clamp(0.0, 0.25);
                        let delta = (b.temperature - a.temperature) * transfer;
                        temp_deltas[a_local] += delta;
                        temp_deltas[b_local] -= delta;
                        if a.burning && a.fuel > 0.0 {
                            temp_deltas[b_local] += system_a.burn_heat * weight * dt * 0.35;
                        }
                        if b.burning && b.fuel > 0.0 {
                            temp_deltas[a_local] += system_b.burn_heat * weight * dt * 0.35;
                        }
                        if a.phase == ParticlePhase::Liquid {
                            wet_deltas[b_local] += weight * dt * 2.0;
                            if b.burning {
                                fuel_deltas[b_local] -= dt * 2.0 * weight;
                            }
                        }
                        if b.phase == ParticlePhase::Liquid {
                            wet_deltas[a_local] += weight * dt * 2.0;
                            if a.burning {
                                fuel_deltas[a_local] -= dt * 2.0 * weight;
                            }
                        }
                        let min_distance = system_a.radius + system_b.radius;
                        if distance > 1e-9 && distance < min_distance {
                            let nx = dx / distance;
                            let ny = dy / distance;
                            let density_a = system_a.density.max(0.05);
                            let density_b = system_b.density.max(0.05);
                            let wa = density_b / (density_a + density_b);
                            let wb = 1.0 - wa;
                            let overlap = (min_distance - distance) * 0.25;
                            pos_deltas[a_local].0 -= nx * overlap * wa;
                            pos_deltas[a_local].1 -= ny * overlap * wa;
                            pos_deltas[b_local].0 += nx * overlap * wb;
                            pos_deltas[b_local].1 += ny * overlap * wb;
                            let inv_ma = if a.mass > 0.0 { 1.0 / a.mass } else { 0.0 };
                            let inv_mb = if b.mass > 0.0 { 1.0 / b.mass } else { 0.0 };
                            let rvx = b.vx - a.vx;
                            let rvy = b.vy - a.vy;
                            let normal_speed = rvx * nx + rvy * ny;
                            let denominator = inv_ma + inv_mb;
                            if normal_speed < 0.0 && denominator > 1e-12 {
                                let restitution =
                                    (system_a.restitution + system_b.restitution) * 0.5;
                                let impulse = -(1.0 + restitution) * normal_speed / denominator;
                                vel_deltas[a_local].0 -= impulse * inv_ma * nx;
                                vel_deltas[a_local].1 -= impulse * inv_ma * ny;
                                vel_deltas[b_local].0 += impulse * inv_mb * nx;
                                vel_deltas[b_local].1 += impulse * inv_mb * ny;
                            }
                            let buoyancy = (density_a - density_b) * weight * dt * 0.6;
                            vel_deltas[a_local].0 += gravity.x * buoyancy;
                            vel_deltas[a_local].1 += gravity.y * buoyancy;
                            vel_deltas[b_local].0 -= gravity.x * buoyancy;
                            vel_deltas[b_local].1 -= gravity.y * buoyancy;
                        }
                    }
                }
            }
        }
        for (local, &(si, pi)) in entries.iter().enumerate() {
            let system = &mut self.particle_systems[si];
            let particle = &mut system.particles[pi];
            particle.temperature = (particle.temperature + temp_deltas[local])
                .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
            particle.wetness = (particle.wetness + wet_deltas[local]).clamp(0.0, 1.0);
            if fuel_deltas[local] < 0.0 {
                particle.fuel = (particle.fuel + fuel_deltas[local]).max(0.0);
                if particle.fuel <= 0.0 {
                    particle.burning = false;
                }
            }
            particle.x += pos_deltas[local].0;
            particle.y += pos_deltas[local].1;
            particle.vx += vel_deltas[local].0;
            particle.vy += vel_deltas[local].1;
        }
        for system in &mut self.particle_systems {
            if system.used {
                system.update_phases();
            }
        }
    }

    fn break_joints(&mut self, dt: f64) {
        let mut broken = Vec::new();
        for joint in &self.joints {
            if !joint.used || joint.break_force <= 0.0 {
                continue;
            }
            let (Some(ai), Some(bi)) = (
                index_by_id(&self.bodies, joint.a),
                index_by_id(&self.bodies, joint.b),
            ) else {
                continue;
            };
            let a = &self.bodies[ai];
            let b = &self.bodies[bi];
            let stretch = match joint.kind {
                JointKind::Distance | JointKind::Spring | JointKind::Rope => {
                    (b.x - a.x).hypot(b.y - a.y) - joint.rest
                }
                _ => 0.0,
            };
            let reduced_mass = 1.0 / (a.inv_mass + b.inv_mass + 1e-9);
            let relative_speed = (a.vx - b.vx).hypot(a.vy - b.vy);
            let force = relative_speed * reduced_mass / dt.max(1e-5)
                + stretch.abs() * joint.stiffness * 100.0;
            if force.is_finite() && force > joint.break_force {
                broken.push((joint.id, (a.x + b.x) * 0.5, (a.y + b.y) * 0.5));
            }
        }
        for (id, x, y) in broken {
            self.remove_joint(id);
            self.effects.push(Effect {
                x,
                y,
                radius: 4.0,
                age: 0.0,
                duration: 0.2,
                color: [1.0, 0.8, 0.35, 0.9],
            });
        }
        if self.effects.len() > self.max_effects {
            let drain = self.effects.len() - self.max_effects;
            self.effects.drain(0..drain);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_powder_pairs(
        system: &mut ParticleSystem,
        dt: f64,
        grid: &HashMap<(i32, i32), Vec<usize>>,
        h: f64,
        inv_h: f64,
        min_distance: f64,
        active: &[usize],
        gas: bool,
    ) {
        let fluidity = system.fluidity.clamp(0.0, 4.0);
        let flow_denominator = fluidity.max(0.05);
        let viscosity = if gas {
            system.viscosity.max(0.0) * 0.05
        } else {
            system.viscosity.max(0.0) * 0.25 / flow_denominator
        };
        let pressure_strength = if gas {
            0.0
        } else {
            system.pressure.max(0.0) * fluidity
        };
        let friction = if gas {
            0.0
        } else {
            (system.friction / flow_denominator).clamp(0.0, 1.0)
        };
        let cohesion = if gas {
            0.0
        } else {
            system.cohesion.max(0.0) / flow_denominator
        };
        let restitution = if gas {
            0.05
        } else {
            system.restitution.clamp(0.0, 1.0)
        };
        let count = active.len();
        let mut corrections = vec![(0.0_f64, 0.0_f64); count];

        for i in 0..count {
            let (cx, cy) = {
                let particle = &system.particles[active[i]];
                if !particle.x.is_finite() || !particle.y.is_finite() {
                    continue;
                }
                (
                    (particle.x * inv_h).floor() as i32,
                    (particle.y * inv_h).floor() as i32,
                )
            };
            for ox in -1..=1 {
                for oy in -1..=1 {
                    let Some(neighbors) = grid.get(&(cx + ox, cy + oy)) else {
                        continue;
                    };
                    for &j in neighbors {
                        if j <= i {
                            continue;
                        }
                        let ai = active[i];
                        let bj = active[j];
                        let a = system.particles[ai];
                        let b = system.particles[bj];
                        let dx = b.x - a.x;
                        let dy = b.y - a.y;
                        let distance_sq = dx * dx + dy * dy;
                        if distance_sq > h * h {
                            continue;
                        }
                        let (nx, ny, distance) = if distance_sq <= 1e-12 {
                            let angle = (i as f64 * 12.9898 + j as f64 * 78.233).sin() * 43758.5453;
                            let angle = angle.fract() * std::f64::consts::TAU;
                            (angle.cos(), angle.sin(), 0.0)
                        } else {
                            let distance = distance_sq.sqrt();
                            (dx / distance, dy / distance, distance)
                        };
                        let inv_mass_a = if a.mass > 0.0 { 1.0 / a.mass } else { 0.0 };
                        let inv_mass_b = if b.mass > 0.0 { 1.0 / b.mass } else { 0.0 };
                        let inv_sum = inv_mass_a + inv_mass_b;
                        if inv_sum <= 1e-12 {
                            continue;
                        }

                        if distance < min_distance {
                            let overlap = (min_distance - distance).min(system.radius * 2.0);
                            let share_a = overlap * inv_mass_a / inv_sum;
                            let share_b = overlap * inv_mass_b / inv_sum;
                            corrections[i].0 -= nx * share_a;
                            corrections[i].1 -= ny * share_a;
                            corrections[j].0 += nx * share_b;
                            corrections[j].1 += ny * share_b;

                            let rvx = system.particles[bj].vx - system.particles[ai].vx;
                            let rvy = system.particles[bj].vy - system.particles[ai].vy;
                            let normal_speed = rvx * nx + rvy * ny;
                            let mut normal_impulse = 0.0;
                            if normal_speed < 0.0 {
                                normal_impulse = -(1.0 + restitution) * normal_speed / inv_sum;
                                system.particles[ai].vx -= normal_impulse * inv_mass_a * nx;
                                system.particles[ai].vy -= normal_impulse * inv_mass_a * ny;
                                system.particles[bj].vx += normal_impulse * inv_mass_b * nx;
                                system.particles[bj].vy += normal_impulse * inv_mass_b * ny;
                            }

                            if friction > 0.0 {
                                let tx = -ny;
                                let ty = nx;
                                let rvx = system.particles[bj].vx - system.particles[ai].vx;
                                let rvy = system.particles[bj].vy - system.particles[ai].vy;
                                let tangent_speed = rvx * tx + rvy * ty;
                                let limit = friction * normal_impulse.abs();
                                let tangent_impulse =
                                    (-tangent_speed / inv_sum).clamp(-limit, limit);
                                system.particles[ai].vx -= tangent_impulse * inv_mass_a * tx;
                                system.particles[ai].vy -= tangent_impulse * inv_mass_a * ty;
                                system.particles[bj].vx += tangent_impulse * inv_mass_b * tx;
                                system.particles[bj].vy += tangent_impulse * inv_mass_b * ty;
                            }
                        }

                        if pressure_strength > 0.0 && distance > 1e-9 {
                            let falloff = 1.0 - distance / h;
                            let push = pressure_strength * falloff * falloff * dt;
                            system.particles[ai].vx -= nx * push;
                            system.particles[ai].vy -= ny * push;
                            system.particles[bj].vx += nx * push;
                            system.particles[bj].vy += ny * push;
                        }

                        if cohesion > 0.0 && distance > min_distance && distance > 1e-9 {
                            let falloff = 1.0 - distance / h;
                            let wet_bonus = 1.0 + (a.wetness + b.wetness);
                            let pull = cohesion * wet_bonus * falloff * dt;
                            system.particles[ai].vx += nx * pull;
                            system.particles[ai].vy += ny * pull;
                            system.particles[bj].vx -= nx * pull;
                            system.particles[bj].vy -= ny * pull;
                        }
                        if !gas
                            && (a.wetness != b.wetness
                                || a.phase == ParticlePhase::Liquid
                                || b.phase == ParticlePhase::Liquid)
                        {
                            let flow = (b.wetness - a.wetness) * 0.08 * dt;
                            system.particles[ai].wetness = (a.wetness
                                + flow
                                + if b.phase == ParticlePhase::Liquid {
                                    dt * 1.5
                                } else {
                                    0.0
                                })
                            .clamp(0.0, 1.0);
                            system.particles[bj].wetness = (b.wetness - flow
                                + if a.phase == ParticlePhase::Liquid {
                                    dt * 1.5
                                } else {
                                    0.0
                                })
                            .clamp(0.0, 1.0);
                        }

                        if viscosity > 0.0 && distance > 1e-9 {
                            let falloff = 1.0 - distance / h;
                            let transfer = (viscosity * falloff * dt).clamp(0.0, 0.5);
                            let dvx = system.particles[bj].vx - system.particles[ai].vx;
                            let dvy = system.particles[bj].vy - system.particles[ai].vy;
                            system.particles[ai].vx += dvx * transfer;
                            system.particles[ai].vy += dvy * transfer;
                            system.particles[bj].vx -= dvx * transfer;
                            system.particles[bj].vy -= dvy * transfer;
                        }
                    }
                }
            }
        }

        let max_correction = system.radius.max(0.1);
        for (&index, (cx, cy)) in active.iter().zip(corrections) {
            let particle = &mut system.particles[index];
            let len = (cx * cx + cy * cy).sqrt();
            let scale = if len > max_correction {
                max_correction / len
            } else {
                1.0
            };
            particle.x += cx * scale;
            particle.y += cy * scale;
        }
    }

    fn step_fluid_pairs(
        system: &mut ParticleSystem,
        sub_dt: f64,
        h: f64,
        scratch: &mut FluidScratch,
        active: &[usize],
    ) {
        let count = active.len();
        if count == 0 {
            return;
        }
        if scratch.densities.len() != count {
            scratch.densities.resize(count, 0.0);
            scratch.supports.resize(count, 0.0);
            scratch.lambdas.resize(count, 0.0);
            scratch.denominators.resize(count, 0.0);
            scratch.deltas.resize(count, (0.0, 0.0));
            scratch.surface.resize(count, 0.0);
        }
        let h2 = h * h;
        let fluidity = system.fluidity.clamp(0.0, 4.0).max(0.05);
        let mass = system.particle_mass.max(1e-9);
        let pressure = if system.kind == ParticleKind::Powder {
            system.pressure.max(18.0)
        } else {
            system.pressure
        };
        let rest_density = fluid_rest_density(mass, system.spacing.max(system.radius * 1.5), h);
        let pressure_scale = (pressure.max(0.0) * fluidity / 18.0).clamp(0.0, 1.0);
        let compliance = 4.0 / (pressure.max(0.01) * fluidity);
        let cohesion = system.cohesion.max(0.0);
        let viscosity = system.viscosity.max(0.0) / fluidity.max(0.25);
        let spiky = 30.0 / (std::f64::consts::PI * h.powi(5));
        let poly6_self = poly6_2d(0.0, h);
        let poly6_ref = poly6_2d(0.0625 * h2, h).max(1e-12);
        let cohesion_norm = (0.25 * h2) * (0.25 * h2);
        let impact_damping = viscosity * 60.0 + cohesion * 0.0004;
        let max_delta = h * 0.25;
        let iterations = if pressure > 60.0 { 3 } else { 2 };

        let spacing = system.spacing.max(system.radius * 1.5);
        let poly6_spacing = poly6_2d(spacing * spacing, h).max(1e-12);
        let full_support =
            (rest_density / (mass * poly6_spacing) - poly6_self / poly6_spacing).max(1.0);

        build_fluid_pairs(1.0 / (h * 1.5), h * 1.25, scratch);
        let predicted = &mut scratch.predicted;
        let pairs = &scratch.pairs;
        let densities = &mut scratch.densities;
        let supports = &mut scratch.supports;
        let lambdas = &mut scratch.lambdas;
        let denominators = &mut scratch.denominators;
        let deltas = &mut scratch.deltas;
        let surface = &mut scratch.surface;

        if pressure_scale > 0.0 {
            for _ in 0..iterations {
                densities.fill(mass * poly6_self);
                for &(i, j) in pairs {
                    let dx = predicted[j].0 - predicted[i].0;
                    let dy = predicted[j].1 - predicted[i].1;
                    let r2 = dx * dx + dy * dy;
                    if r2 < h2 {
                        let w = mass * poly6_2d(r2, h);
                        densities[i] += w;
                        densities[j] += w;
                    }
                }

                let max_compression = densities
                    .iter()
                    .take(count)
                    .map(|density| density / rest_density - 1.0)
                    .fold(0.0_f64, f64::max);
                if max_compression <= 0.01 {
                    break;
                }

                denominators.fill(0.0);
                deltas.fill((0.0, 0.0));
                for &(i, j) in pairs {
                    let dx = predicted[j].0 - predicted[i].0;
                    let dy = predicted[j].1 - predicted[i].1;
                    let r2 = dx * dx + dy * dy;
                    if r2 >= h2 || r2 <= 1e-12 {
                        continue;
                    }
                    let r = r2.sqrt();
                    let g = spiky * (h - r) * (h - r) * mass / rest_density;
                    let gx = -dx / r * g;
                    let gy = -dy / r * g;
                    let g2 = gx * gx + gy * gy;
                    denominators[i] += g2;
                    denominators[j] += g2;
                    deltas[i].0 -= gx;
                    deltas[i].1 -= gy;
                    deltas[j].0 += gx;
                    deltas[j].1 += gy;
                }

                for i in 0..count {
                    let c = (densities[i] / rest_density - 1.0).max(0.0);
                    if c <= 0.0 {
                        lambdas[i] = 0.0;
                        continue;
                    }
                    let grad = deltas[i].0 * deltas[i].0 + deltas[i].1 * deltas[i].1;
                    lambdas[i] = -c / (denominators[i] + grad + compliance);
                }

                deltas.fill((0.0, 0.0));
                for &(i, j) in pairs {
                    let dx = predicted[j].0 - predicted[i].0;
                    let dy = predicted[j].1 - predicted[i].1;
                    let r2 = dx * dx + dy * dy;
                    if r2 >= h2 || r2 <= 1e-12 {
                        continue;
                    }
                    let r = r2.sqrt();
                    let nx = dx / r;
                    let ny = dy / r;
                    let scorr = -2.0 * (poly6_2d(r2, h) / poly6_ref).powi(8);
                    let factor =
                        (lambdas[i] + lambdas[j] + scorr) * spiky * (h - r) * (h - r) * mass
                            / rest_density
                            * pressure_scale;
                    deltas[i].0 += nx * factor;
                    deltas[i].1 += ny * factor;
                    deltas[j].0 -= nx * factor;
                    deltas[j].1 -= ny * factor;
                }

                for (local, &index) in active.iter().enumerate() {
                    let particle = &mut system.particles[index];
                    let (dx, dy) = deltas[local];
                    let len = (dx * dx + dy * dy).sqrt();
                    let scale = if len > max_delta {
                        max_delta / len
                    } else {
                        1.0
                    };
                    let ddx = dx * scale;
                    let ddy = dy * scale;
                    let kick = h * 8.0;
                    particle.x += ddx;
                    particle.y += ddy;
                    particle.vx += (ddx / sub_dt).clamp(-kick, kick);
                    particle.vy += (ddy / sub_dt).clamp(-kick, kick);
                    predicted[local].0 += ddx;
                    predicted[local].1 += ddy;
                }
            }
        }

        densities.fill(mass * poly6_self);
        supports.fill(0.0);
        for &(i, j) in pairs {
            let dx = predicted[j].0 - predicted[i].0;
            let dy = predicted[j].1 - predicted[i].1;
            let r2 = dx * dx + dy * dy;
            if r2 < h2 {
                let w = poly6_2d(r2, h);
                densities[i] += mass * w;
                densities[j] += mass * w;
                let support = w / poly6_spacing;
                supports[i] += support;
                supports[j] += support;
            }
        }

        for i in 0..count {
            surface[i] = (1.0 - (supports[i] / full_support).min(1.0)).clamp(0.0, 1.0);
        }

        for &(i, j) in pairs {
            let dx = predicted[j].0 - predicted[i].0;
            let dy = predicted[j].1 - predicted[i].1;
            let r2 = dx * dx + dy * dy;
            if r2 >= h2 || r2 <= 1e-12 {
                continue;
            }
            let r = r2.sqrt();
            let nx = dx / r;
            let ny = dy / r;
            if cohesion > 0.0 || impact_damping > 0.0 {
                let kernel = (h - r) * (h - r) * r * r / cohesion_norm;
                let pull = cohesion * surface[i] * surface[j] * kernel * sub_dt * 0.25;
                let rvn = (system.particles[j].vx - system.particles[i].vx) * nx
                    + (system.particles[j].vy - system.particles[i].vy) * ny;
                let damp = rvn * impact_damping * kernel * sub_dt;
                system.particles[i].vx += nx * (pull + damp);
                system.particles[i].vy += ny * (pull + damp);
                system.particles[j].vx -= nx * (pull + damp);
                system.particles[j].vy -= ny * (pull + damp);
            }
            if viscosity > 0.0 {
                let blend = ((viscosity * 12.0 + 0.2) * (1.0 - r / h) * sub_dt).clamp(0.0, 0.15);
                let dvx = system.particles[j].vx - system.particles[i].vx;
                let dvy = system.particles[j].vy - system.particles[i].vy;
                system.particles[i].vx += dvx * blend;
                system.particles[i].vy += dvy * blend;
                system.particles[j].vx -= dvx * blend;
                system.particles[j].vy -= dvy * blend;
            }
        }
    }

    fn step_particle_system(&mut self, system: &mut ParticleSystem, dt: f64) {
        let gravity = Vec2::new(
            self.gravity.x * system.gravity_scale,
            self.gravity.y * system.gravity_scale,
        );
        let damping = (1.0 - system.damping * dt).clamp(0.0, 1.0);
        let gas_damping = (1.0 - system.damping.max(0.2) * dt).clamp(0.0, 1.0);
        for particle in &mut system.particles {
            let (lift, damp) = if particle.phase == ParticlePhase::Gas {
                (-0.45, gas_damping)
            } else {
                (1.0, damping)
            };
            particle.vx = (particle.vx + gravity.x * lift * dt) * damp;
            particle.vy = (particle.vy + gravity.y * lift * dt) * damp;
        }
        self.apply_particle_fields(system, dt);

        let h = system.smoothing.max(system.radius * 2.0).max(1e-3);
        Self::apply_particle_heat(system, dt, h);
        let mut solid_indices = Vec::new();
        let mut liquid_indices = Vec::new();
        let mut gas_indices = Vec::new();
        for (index, particle) in system.particles.iter().enumerate() {
            match particle.phase {
                ParticlePhase::Solid => solid_indices.push(index),
                ParticlePhase::Liquid => liquid_indices.push(index),
                ParticlePhase::Gas => gas_indices.push(index),
            }
        }
        let min_distance = system.radius * 2.0;
        let max_speed = system.max_velocity.max(0.0);
        let max_move = (h * 0.5).max(system.radius * 0.5);
        let speed_cap = if max_speed > 0.0 { max_speed } else { 4000.0 };
        let peak_speed = system
            .particles
            .iter()
            .map(|particle| particle.vx.hypot(particle.vy))
            .filter(|speed| speed.is_finite())
            .fold(0.0_f64, f64::max)
            .min(speed_cap);
        let mut substeps = ((peak_speed * dt) / max_move).ceil() as usize;
        substeps = substeps.clamp(1, 8);
        let sub_dt = dt / substeps as f64;
        if system.collision {
            self.refresh_queries();
        }
        let ball = Ball::new(system.radius as f32);
        let filter = QueryFilter {
            flags: QueryFilterFlags::EXCLUDE_SENSORS,
            groups: Some(interaction_groups(system.category, system.mask)),
            ..QueryFilter::default()
        };

        let mut fluid_scratch = if liquid_indices.is_empty() {
            None
        } else {
            Some(FluidScratch::default())
        };
        let mut sweep_impulses = Vec::new();
        let mut impulses = Vec::new();
        let mut body_temp_deltas = Vec::new();
        let mut pre_pair_positions = Vec::with_capacity(system.particles.len());

        for _ in 0..substeps {
            sweep_impulses.clear();
            if system.collision {
                let query = self.broad_phase.as_query_pipeline(
                    self.narrow_phase.query_dispatcher(),
                    &self.rigid_bodies,
                    &self.colliders,
                    filter,
                );
                for index in 0..system.particles.len() {
                    self.sweep_particle_body(
                        &query,
                        system,
                        index,
                        sub_dt,
                        &ball,
                        &mut sweep_impulses,
                    );
                }
            } else {
                for particle in &mut system.particles {
                    particle.x += particle.vx * sub_dt;
                    particle.y += particle.vy * sub_dt;
                    clamp_particle_speed(particle, system.max_velocity);
                }
            }

            pre_pair_positions.clear();
            for particle in &system.particles {
                pre_pair_positions.push((particle.x, particle.y));
            }

            let inv_h = 1.0 / h;
            if let Some(scratch) = fluid_scratch.as_mut() {
                scratch.predicted.clear();
                scratch.predicted.reserve(liquid_indices.len());
                for &index in &liquid_indices {
                    let particle = &system.particles[index];
                    scratch.predicted.push((particle.x, particle.y));
                }
                Self::step_fluid_pairs(system, sub_dt, h, scratch, &liquid_indices);
            }
            for (active, gas) in [(&solid_indices, false), (&gas_indices, true)] {
                if active.is_empty() {
                    continue;
                }
                let mut grid: HashMap<(i32, i32), Vec<usize>> =
                    HashMap::with_capacity(active.len() / 4 + 1);
                for (local, &index) in active.iter().enumerate() {
                    let particle = &system.particles[index];
                    let (x, y) = (particle.x, particle.y);
                    if !x.is_finite() || !y.is_finite() {
                        continue;
                    }
                    let cell = ((x * inv_h).floor() as i32, (y * inv_h).floor() as i32);
                    grid.entry(cell).or_default().push(local);
                }
                let separation = if gas {
                    min_distance * 0.75
                } else {
                    min_distance
                };
                Self::step_powder_pairs(system, dt, &grid, h, inv_h, separation, active, gas);
            }

            if system.collision {
                for &(id, ix, iy, px, py) in &sweep_impulses {
                    if ix != 0.0 || iy != 0.0 {
                        self.apply_impulse_at(id, ix, iy, px, py);
                    }
                }
                impulses.clear();
                for index in 0..system.particles.len() {
                    let (prev_x, prev_y) = pre_pair_positions
                        .get(index)
                        .copied()
                        .unwrap_or((f64::NAN, f64::NAN));
                    self.resolve_particle_body(
                        system,
                        index,
                        prev_x,
                        prev_y,
                        sub_dt,
                        &mut impulses,
                        &mut body_temp_deltas,
                    );
                }
                for &(id, ix, iy, px, py) in &impulses {
                    if ix != 0.0 || iy != 0.0 {
                        self.apply_impulse_at(id, ix, iy, px, py);
                    }
                }
                for &(id, delta) in &body_temp_deltas {
                    if let Some(body) = self.body_mut(id) {
                        body.temperature = (body.temperature + delta)
                            .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                    }
                }
                body_temp_deltas.clear();
            }
        }

        if system.max_velocity > 0.0 {
            for particle in &mut system.particles {
                clamp_particle_speed(particle, system.max_velocity);
            }
        }
    }

    fn apply_particle_fields(&self, system: &mut ParticleSystem, dt: f64) {
        for field in self
            .fields
            .iter()
            .filter(|field| field.used && field.enabled)
        {
            if (system.category & field.mask) == 0 || (field.category & system.mask) == 0 {
                continue;
            }
            for particle in &mut system.particles {
                if !particle.x.is_finite()
                    || !particle.y.is_finite()
                    || !particle.vx.is_finite()
                    || !particle.vy.is_finite()
                {
                    continue;
                }
                if field.kind == FieldKind::Heat {
                    if let Some(ratio) = field_ratio(field, particle.x, particle.y) {
                        let delta = field.strength * falloff_value(field.falloff, ratio) * dt;
                        particle.temperature = (particle.temperature + delta)
                            .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                    }
                    continue;
                }
                if field.kind == FieldKind::Custom {
                    if let (Some(ratio), Some(Some(callback))) = (
                        field_ratio(field, particle.x, particle.y),
                        self.custom_field_fns.get(field.fn_id),
                    ) {
                        let weight = falloff_value(field.falloff, ratio);
                        let (fx, fy, dtemp) = callback(
                            particle.x,
                            particle.y,
                            particle.vx,
                            particle.vy,
                            particle.temperature,
                            weight,
                        );
                        let scale = field.strength * weight;
                        let inv_mass = if particle.mass > 0.0 {
                            1.0 / particle.mass
                        } else {
                            0.0
                        };
                        if fx.is_finite() && fy.is_finite() && scale.is_finite() && scale != 0.0 {
                            particle.vx += fx * scale * inv_mass * dt;
                            particle.vy += fy * scale * inv_mass * dt;
                        }
                        if dtemp.is_finite() && scale.is_finite() {
                            particle.temperature = (particle.temperature + dtemp * scale * dt)
                                .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                        }
                    }
                    continue;
                }
                let inv_mass = if particle.mass > 0.0 {
                    1.0 / particle.mass
                } else {
                    0.0
                };
                if inv_mass <= 1e-12 {
                    continue;
                }
                let Some(force) = field_force(
                    field,
                    particle.x,
                    particle.y,
                    particle.vx,
                    particle.vy,
                    system.charge,
                    system.pole,
                    self.gravity,
                ) else {
                    continue;
                };
                particle.vx += force.x * inv_mass * dt;
                particle.vy += force.y * inv_mass * dt;
            }
        }
    }

    fn apply_particle_heat(system: &mut ParticleSystem, dt: f64, h: f64) {
        if system.cooling > 0.0 {
            let factor = 1.0 - (-system.cooling * dt).exp();
            for particle in &mut system.particles {
                particle.temperature += (system.ambient - particle.temperature) * factor;
            }
        }
        if let Some(ignition) = system.ignition {
            for particle in &mut system.particles {
                if particle.temperature > ignition && particle.fuel > 0.0 && particle.wetness < 0.6
                {
                    particle.burning = true;
                }
                if particle.wetness >= 0.6 {
                    particle.burning = false;
                }
                particle.wetness = (particle.wetness - dt * 0.08).max(0.0);
                if particle.burning {
                    particle.temperature += system.burn_heat * system.burn_rate * dt;
                    particle.fuel = (particle.fuel - system.burn_rate * dt).max(0.0);
                    if particle.fuel <= 0.0 {
                        particle.burning = false;
                    }
                }
            }
        } else {
            for particle in &mut system.particles {
                particle.wetness = (particle.wetness - dt * 0.08).max(0.0);
            }
        }
        if system.conduction > 0.0 && system.particles.len() > 1 {
            let inv_h = 1.0 / h;
            let mut grid: HashMap<(i32, i32), Vec<usize>> =
                HashMap::with_capacity(system.particles.len() / 4 + 1);
            for (index, particle) in system.particles.iter().enumerate() {
                if !particle.x.is_finite() || !particle.y.is_finite() {
                    continue;
                }
                let cell = (
                    (particle.x * inv_h).floor() as i32,
                    (particle.y * inv_h).floor() as i32,
                );
                grid.entry(cell).or_default().push(index);
            }
            let mut deltas = vec![0.0_f64; system.particles.len()];
            for i in 0..system.particles.len() {
                let (cx, cy, temp_i) = {
                    let particle = &system.particles[i];
                    if !particle.x.is_finite() || !particle.y.is_finite() {
                        continue;
                    }
                    (
                        (particle.x * inv_h).floor() as i32,
                        (particle.y * inv_h).floor() as i32,
                        particle.temperature,
                    )
                };
                for ox in -1..=1 {
                    for oy in -1..=1 {
                        let Some(neighbors) = grid.get(&(cx + ox, cy + oy)) else {
                            continue;
                        };
                        for &j in neighbors {
                            if j <= i {
                                continue;
                            }
                            let b = &system.particles[j];
                            let dx = b.x - system.particles[i].x;
                            let dy = b.y - system.particles[i].y;
                            let distance_sq = dx * dx + dy * dy;
                            if distance_sq >= h * h {
                                continue;
                            }
                            let weight = 1.0 - distance_sq.sqrt() / h;
                            let transfer = (system.conduction * weight * dt * 0.5).clamp(0.0, 0.25);
                            let delta = (b.temperature - temp_i) * transfer;
                            deltas[i] += delta;
                            deltas[j] -= delta;
                            if system.burn_heat > 0.0 {
                                let burn = system.burn_heat * system.burn_rate * weight * dt * 0.25;
                                if system.particles[i].burning && system.particles[i].fuel > 0.0 {
                                    deltas[j] += burn;
                                }
                                if system.particles[j].burning && system.particles[j].fuel > 0.0 {
                                    deltas[i] += burn;
                                }
                            }
                        }
                    }
                }
            }
            for (particle, delta) in system.particles.iter_mut().zip(deltas) {
                particle.temperature = (particle.temperature + delta)
                    .clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
            }
        }
        system.update_phases();
    }

    #[allow(clippy::too_many_arguments)]
    fn sweep_particle_body(
        &self,
        pipeline: &QueryPipeline<'_>,
        system: &mut ParticleSystem,
        index: usize,
        sub_dt: f64,
        ball: &Ball,
        impulses: &mut Vec<(usize, f64, f64, f64, f64)>,
    ) {
        let Some(mut particle) = system.particles.get(index).copied() else {
            return;
        };
        if !particle.x.is_finite()
            || !particle.y.is_finite()
            || !particle.vx.is_finite()
            || !particle.vy.is_finite()
        {
            return;
        }
        let dx = particle.vx * sub_dt;
        let dy = particle.vy * sub_dt;
        let sweep_threshold = system.radius * 0.5;
        if system.collision && dx * dx + dy * dy > sweep_threshold * sweep_threshold {
            let options = ShapeCastOptions {
                max_time_of_impact: 1.0,
                target_distance: 0.0,
                stop_at_penetration: true,
                compute_impact_geometry_on_penetration: true,
            };
            let pose = Pose::new(vector(Vec2::new(particle.x, particle.y)), 0.0);
            if let Some((handle, hit)) =
                pipeline.cast_shape(&pose, vector(Vec2::new(dx, dy)), ball, options)
                && let Some(id) = self.body_id_for_collider(handle)
                && let Some(body) = self.body(id)
                && !body.sensor
            {
                let mut nx = hit.normal1.x as f64;
                let mut ny = hit.normal1.y as f64;
                let len = (nx * nx + ny * ny).sqrt();
                if len > 1e-9 {
                    nx /= len;
                    ny /= len;
                    let toi = hit.time_of_impact.clamp(0.0, 1.0) as f64;
                    let contact_x = if hit.witness1.x.is_finite() {
                        hit.witness1.x as f64
                    } else {
                        particle.x + dx * toi
                    };
                    let contact_y = if hit.witness1.y.is_finite() {
                        hit.witness1.y as f64
                    } else {
                        particle.y + dy * toi
                    };
                    let dynamic = body.kind == BodyType::Dynamic;
                    let inv_body_mass = if dynamic { body.inv_mass } else { 0.0 };
                    let inv_body_inertia = if dynamic { body.inv_inertia } else { 0.0 };
                    let body_vx = body.vx - body.omega * (contact_y - body.y);
                    let body_vy = body.vy + body.omega * (contact_x - body.x);
                    let rvx = particle.vx - body_vx;
                    let rvy = particle.vy - body_vy;
                    let normal_speed = rvx * nx + rvy * ny;
                    let inv_mass = if particle.mass > 0.0 {
                        1.0 / particle.mass
                    } else {
                        0.0
                    };
                    if normal_speed < 0.0 && inv_mass > 1e-12 {
                        let rx = contact_x - body.x;
                        let ry = contact_y - body.y;
                        let rn = rx * ny - ry * nx;
                        let denominator = inv_mass + inv_body_mass + rn * rn * inv_body_inertia;
                        if denominator > 1e-12 {
                            let restitution = system.restitution.clamp(0.0, 1.0);
                            let normal_impulse = -(1.0 + restitution) * normal_speed / denominator;
                            particle.vx += normal_impulse * inv_mass * nx;
                            particle.vy += normal_impulse * inv_mass * ny;
                            let coupling = (system.coupling * system.density).clamp(0.0, 4.0);
                            if inv_body_mass > 0.0 && coupling > 0.0 {
                                impulses.push((
                                    id,
                                    -normal_impulse * nx * coupling,
                                    -normal_impulse * ny * coupling,
                                    contact_x,
                                    contact_y,
                                ));
                            }
                            if system.friction > 0.0 {
                                let tx = -ny;
                                let ty = nx;
                                let rvx = particle.vx - body_vx;
                                let rvy = particle.vy - body_vy;
                                let tangent_speed = rvx * tx + rvy * ty;
                                let rt = rx * ty - ry * tx;
                                let tangent_denominator =
                                    inv_mass + inv_body_mass + rt * rt * inv_body_inertia;
                                if tangent_denominator > 1e-12 {
                                    let limit = system.friction * normal_impulse.abs();
                                    let tangent_impulse =
                                        (-tangent_speed / tangent_denominator).clamp(-limit, limit);
                                    particle.vx += tangent_impulse * inv_mass * tx;
                                    particle.vy += tangent_impulse * inv_mass * ty;
                                    if inv_body_mass > 0.0 && coupling > 0.0 {
                                        impulses.push((
                                            id,
                                            -tangent_impulse * tx * coupling,
                                            -tangent_impulse * ty * coupling,
                                            contact_x,
                                            contact_y,
                                        ));
                                    }
                                }
                            }
                            let skin = (system.radius * 0.05).clamp(0.02, 0.5);
                            particle.x = particle.x + dx * toi + nx * skin;
                            particle.y = particle.y + dy * toi + ny * skin;
                            let remaining = sub_dt * (1.0 - toi);
                            particle.x += particle.vx * remaining;
                            particle.y += particle.vy * remaining;
                            clamp_particle_speed(&mut particle, system.max_velocity);
                            if let Some(target) = system.particles.get_mut(index) {
                                *target = particle;
                            }
                            return;
                        }
                    }
                }
            }
        }
        particle.x += dx;
        particle.y += dy;
        clamp_particle_speed(&mut particle, system.max_velocity);
        if let Some(target) = system.particles.get_mut(index) {
            *target = particle;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_particle_body(
        &mut self,
        system: &mut ParticleSystem,
        index: usize,
        prev_x: f64,
        prev_y: f64,
        dt: f64,
        impulses: &mut Vec<(usize, f64, f64, f64, f64)>,
        body_temp_deltas: &mut Vec<(usize, f64)>,
    ) {
        let Some(particle) = system.particles.get(index).copied() else {
            return;
        };
        if !particle.x.is_finite() || !particle.y.is_finite() {
            return;
        }
        let move_dist = if prev_x.is_finite() && prev_y.is_finite() {
            (particle.x - prev_x).hypot(particle.y - prev_y)
        } else {
            0.0
        };
        let query_radius = (move_dist + system.radius * 2.0 + 1.0).max(1.0);
        let ids = self.query_circle(
            Vec2::new(particle.x, particle.y),
            query_radius,
            system.category,
            system.mask,
        );
        let coupling = system.coupling.clamp(0.0, 4.0);
        let restitution = system.restitution.clamp(0.0, 1.0);
        let max_correct = move_dist + system.radius * 16.0 + 512.0;
        for id in ids {
            let Some(body) = self.body(id) else {
                continue;
            };
            if body.sensor {
                continue;
            }
            let body_x = body.x;
            let body_y = body.y;
            let dynamic = body.kind == BodyType::Dynamic;
            let inv_body_mass = if dynamic { body.inv_mass } else { 0.0 };
            let inv_body_inertia = if dynamic { body.inv_inertia } else { 0.0 };
            let body_base_vx = body.vx;
            let body_base_vy = body.vy;
            let body_omega = body.omega;
            let Some(handles) = self.collider_handles.get(&id) else {
                continue;
            };
            for handle in handles {
                let Some(collider) = self.colliders.get(*handle) else {
                    continue;
                };
                if collider.is_sensor() {
                    continue;
                }
                let Some(particle) = system.particles.get(index).copied() else {
                    return;
                };
                if !particle.x.is_finite() || !particle.y.is_finite() {
                    return;
                }
                let Some((nx, ny, penetration, contact_x, contact_y)) =
                    particle_collider_contact(collider, particle, prev_x, prev_y, system.radius)
                else {
                    continue;
                };
                if !penetration.is_finite() || penetration <= 0.0 {
                    continue;
                }
                let correct = (penetration + 0.02).min(max_correct);
                if let Some(target) = system.particles.get_mut(index) {
                    target.x += nx * correct;
                    target.y += ny * correct;
                }
                let body_temperature = body.temperature;
                let conduct = system.conduction.min(body.thermal_conductivity);
                if conduct > 0.0 {
                    let transfer = (conduct * dt * 0.25).clamp(0.0, 0.25);
                    let p_temp = system.particles[index].temperature;
                    let delta = (body_temperature - p_temp) * transfer;
                    system.particles[index].temperature =
                        (p_temp + delta).clamp(MIN_PARTICLE_TEMPERATURE, MAX_PARTICLE_TEMPERATURE);
                    let capacity = body.mass.max(0.01).sqrt();
                    body_temp_deltas.push((id, -delta / capacity * 0.25));
                }
                let particle = system.particles[index];
                let body_vx = body_base_vx - body_omega * (contact_y - body_y);
                let body_vy = body_base_vy + body_omega * (contact_x - body_x);
                let rvx = particle.vx - body_vx;
                let rvy = particle.vy - body_vy;
                let normal_speed = rvx * nx + rvy * ny;
                if normal_speed >= 0.0 {
                    continue;
                }
                let inv_mass = if particle.mass > 0.0 {
                    1.0 / particle.mass
                } else {
                    0.0
                };
                if inv_mass <= 1e-12 {
                    continue;
                }
                let rx = contact_x - body_x;
                let ry = contact_y - body_y;
                let rn = rx * ny - ry * nx;
                let denominator = inv_mass + inv_body_mass + rn * rn * inv_body_inertia;
                if denominator <= 1e-12 {
                    continue;
                }
                let normal_impulse = -(1.0 + restitution) * normal_speed / denominator;
                if let Some(particle) = system.particles.get_mut(index) {
                    particle.vx += normal_impulse * inv_mass * nx;
                    particle.vy += normal_impulse * inv_mass * ny;
                }
                if inv_body_mass > 0.0 && coupling > 0.0 {
                    impulses.push((
                        id,
                        -normal_impulse * nx * coupling,
                        -normal_impulse * ny * coupling,
                        contact_x,
                        contact_y,
                    ));
                }

                if system.friction > 0.0 {
                    let tx = -ny;
                    let ty = nx;
                    let rvx = system.particles[index].vx - body_vx;
                    let rvy = system.particles[index].vy - body_vy;
                    let tangent_speed = rvx * tx + rvy * ty;
                    let rt = rx * ty - ry * tx;
                    let tangent_denominator = inv_mass + inv_body_mass + rt * rt * inv_body_inertia;
                    if tangent_denominator > 1e-12 {
                        let limit = system.friction * normal_impulse.abs();
                        let tangent_impulse =
                            (-tangent_speed / tangent_denominator).clamp(-limit, limit);
                        if let Some(particle) = system.particles.get_mut(index) {
                            particle.vx += tangent_impulse * inv_mass * tx;
                            particle.vy += tangent_impulse * inv_mass * ty;
                        }
                        if inv_body_mass > 0.0 && coupling > 0.0 {
                            impulses.push((
                                id,
                                -tangent_impulse * tx * coupling,
                                -tangent_impulse * ty * coupling,
                                contact_x,
                                contact_y,
                            ));
                        }
                    }
                }
            }
        }
    }

    fn apply_electromagnetism(&mut self) {
        self.arcs.clear();
        let mut active = std::mem::take(&mut self.em_active);
        active.clear();
        active.extend(
            self.bodies
                .iter()
                .enumerate()
                .filter(|(_, body)| body.used && (body.charge != 0.0 || body.pole != 0.0))
                .map(|(index, _)| index),
        );
        self.last_em_pairs = 0;
        for &ai in &active {
            for bi in 0..self.bodies.len() {
                if ai == bi || !self.bodies[bi].used {
                    continue;
                }
                let target_active = self.bodies[bi].charge != 0.0 || self.bodies[bi].pole != 0.0;
                if target_active && bi < ai {
                    continue;
                }
                let (
                    a_id,
                    b_id,
                    ax,
                    ay,
                    bx,
                    by,
                    a_charge,
                    b_charge,
                    a_pole,
                    b_pole,
                    a_resistance,
                    b_resistance,
                    a_dynamic,
                    b_dynamic,
                ) = {
                    let a = &self.bodies[ai];
                    let b = &self.bodies[bi];
                    (
                        a.id,
                        b.id,
                        a.x,
                        a.y,
                        b.x,
                        b.y,
                        a.charge,
                        b.charge,
                        a.pole,
                        b.pole,
                        a.resistance,
                        b.resistance,
                        a.inv_mass > 0.0,
                        b.inv_mass > 0.0,
                    )
                };
                self.last_em_pairs += 1;
                let dx = bx - ax;
                let dy = by - ay;
                let distance_sq = dx * dx + dy * dy;
                if distance_sq <= 1e-18 {
                    continue;
                }
                let distance = distance_sq.sqrt();
                let dir_x = dx / distance;
                let dir_y = dy / distance;
                let a_reach = body_reach(&self.bodies[ai], Vec2::new(dir_x, dir_y));
                let b_reach = body_reach(&self.bodies[bi], Vec2::new(-dir_x, -dir_y));
                let mut fx = 0.0;
                let mut fy = 0.0;
                if a_charge != 0.0 && b_charge != 0.0 {
                    let magnitude = (ELECTRIC_K * a_charge * b_charge / distance_sq.max(1.0))
                        .clamp(-MAX_EM_FORCE, MAX_EM_FORCE);
                    fx -= dir_x * magnitude;
                    fy -= dir_y * magnitude;
                }
                if a_pole != 0.0 && b_pole != 0.0 {
                    let magnitude = (MAGNETIC_K * a_pole * b_pole / distance_sq.max(1.0))
                        .clamp(-MAX_EM_FORCE, MAX_EM_FORCE);
                    fx -= dir_x * magnitude;
                    fy -= dir_y * magnitude;
                }
                if fx != 0.0 || fy != 0.0 {
                    if a_dynamic {
                        let body = &mut self.bodies[ai];
                        body.fx += fx;
                        body.fy += fy;
                        wake_body(body);
                    }
                    if b_dynamic {
                        let body = &mut self.bodies[bi];
                        body.fx -= fx;
                        body.fy -= fy;
                        wake_body(body);
                    }
                }
                let charge_delta = (a_charge - b_charge).abs();
                let gap = (distance - a_reach - b_reach).max(0.0);
                if charge_delta <= 1e-9 || gap <= 1e-6 {
                    continue;
                }
                let field_strength = ARC_K * charge_delta / gap.max(1.0);
                if field_strength <= self.breakdown.max(0.0) {
                    continue;
                }
                let resistance = (a_resistance.max(0.0) + b_resistance.max(0.0)).max(0.0);
                let conductance = 1.0 / (1.0 + resistance);
                let transfer = (a_charge - b_charge) * 0.5 * conductance;
                self.bodies[ai].charge -= transfer;
                self.bodies[bi].charge += transfer;
                self.arcs.push(Arc {
                    a: a_id,
                    b: b_id,
                    x1: ax + dir_x * a_reach,
                    y1: ay + dir_y * a_reach,
                    x2: bx - dir_x * b_reach,
                    y2: by - dir_y * b_reach,
                    current: charge_delta * conductance,
                    voltage: charge_delta / gap.max(1.0),
                    resistance,
                });
            }
        }
        self.last_em_arcs = self.arcs.len();
        self.em_active = active;
        for index in 0..self.arcs.len() {
            let arc = self.arcs[index];
            let dx = arc.x2 - arc.x1;
            let dy = arc.y2 - arc.y1;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 1e-9 {
                continue;
            }
            let impulse = (arc.current.abs() * ARC_IMPULSE).min(100.0);
            let ix = dx / distance * impulse;
            let iy = dy / distance * impulse;
            if self.body(arc.a).is_some_and(|body| body.inv_mass > 0.0) {
                self.apply_impulse(arc.a, -ix, -iy);
            }
            if self.body(arc.b).is_some_and(|body| body.inv_mass > 0.0) {
                self.apply_impulse(arc.b, ix, iy);
            }
        }
    }

    fn enforce_rope_limits(&mut self) {
        if !self
            .joints
            .iter()
            .any(|joint| joint.used && joint.kind == JointKind::Rope)
        {
            return;
        }
        let specs = self
            .joints
            .iter()
            .filter(|joint| joint.used && joint.kind == JointKind::Rope)
            .filter_map(|joint| {
                Some((
                    self.body_handles.get(&joint.a).copied()?,
                    self.body_handles.get(&joint.b).copied()?,
                    joint.rest as f32,
                    joint.stiffness.clamp(0.0, 1.0) as f32,
                    joint.damping.clamp(0.0, 1.0) as f32,
                    vector(joint.local_a),
                    vector(joint.local_b),
                ))
            })
            .collect::<Vec<_>>();
        let mut corrected = false;
        for (handle1, handle2, rest, stiffness, damping, local1, local2) in specs {
            if handle1 == handle2 {
                continue;
            }
            let (anchor1, anchor2, translation1, translation2, inv1, inv2, velocity1, velocity2) = {
                let Some(body1) = self.rigid_bodies.get(handle1) else {
                    continue;
                };
                let Some(body2) = self.rigid_bodies.get(handle2) else {
                    continue;
                };
                let anchor1 = body1.position().transform_point(local1);
                let anchor2 = body2.position().transform_point(local2);
                let inv1 = if body1.is_dynamic() && body1.mass() > 0.0 {
                    1.0 / body1.mass()
                } else {
                    0.0
                };
                let inv2 = if body2.is_dynamic() && body2.mass() > 0.0 {
                    1.0 / body2.mass()
                } else {
                    0.0
                };
                (
                    anchor1,
                    anchor2,
                    body1.translation(),
                    body2.translation(),
                    inv1,
                    inv2,
                    body1.linvel(),
                    body2.linvel(),
                )
            };
            let delta = anchor2 - anchor1;
            let distance = delta.length();
            if distance <= rest || distance <= 1e-6 {
                continue;
            }
            let dir = delta / distance;
            let total = inv1 + inv2;
            if total <= 0.0 {
                continue;
            }
            let correction = (distance - rest).min(distance) * stiffness;
            let move1 = correction * inv1 / total;
            let move2 = correction * inv2 / total;
            let relative = (velocity2 - velocity1).dot(dir);
            let change = relative.max(0.0) / total * damping;
            if move1 <= 0.0 && move2 <= 0.0 && change <= 0.0 {
                continue;
            }
            let velocity1 = velocity1 + dir * change * inv1;
            let velocity2 = velocity2 - dir * change * inv2;
            if let Some(body1) = self.rigid_bodies.get_mut(handle1) {
                body1.set_translation(translation1 + dir * move1, false);
                body1.set_linvel(velocity1, false);
                body1.wake_up(true);
            }
            if let Some(body2) = self.rigid_bodies.get_mut(handle2) {
                body2.set_translation(translation2 - dir * move2, false);
                body2.set_linvel(velocity2, false);
                body2.wake_up(true);
            }
            corrected = true;
        }
        if corrected {
            self.rigid_bodies
                .propagate_modified_body_positions_to_colliders(&mut self.colliders);
            self.queries_dirty = true;
        }
    }

    fn flush_forces(&mut self) {
        for (_, body) in self.rigid_bodies.iter_mut() {
            body.reset_forces(false);
            body.reset_torques(false);
        }
        let ids = self
            .bodies
            .iter()
            .filter(|body| body.used && (body.fx != 0.0 || body.fy != 0.0 || body.torque != 0.0))
            .map(|body| body.id)
            .collect::<Vec<_>>();
        for id in ids {
            let Some((fx, fy, torque)) = self.body_mut(id).map(|body| {
                let values = (body.fx, body.fy, body.torque);
                body.fx = 0.0;
                body.fy = 0.0;
                body.torque = 0.0;
                values
            }) else {
                continue;
            };
            let Some(handle) = self.body_handles.get(&id).copied() else {
                continue;
            };
            let Some(body) = self.rigid_bodies.get_mut(handle) else {
                continue;
            };
            if fx != 0.0 || fy != 0.0 {
                body.add_force(vector(Vec2::new(fx, fy)), true);
            }
            if torque != 0.0 {
                body.add_torque(torque as f32, true);
            }
        }
    }

    fn sync_bodies(&mut self) {
        let ids = self
            .bodies
            .iter()
            .filter(|body| body.used)
            .map(|body| body.id)
            .collect::<Vec<_>>();
        for id in ids {
            let Some(handle) = self.body_handles.get(&id).copied() else {
                continue;
            };
            let Some((x, y, angle, vx, vy, omega, sleeping)) =
                self.rigid_bodies.get(handle).map(|rigid_body| {
                    (
                        rigid_body.translation().x as f64,
                        rigid_body.translation().y as f64,
                        rigid_body.rotation().angle() as f64,
                        rigid_body.linvel().x as f64,
                        rigid_body.linvel().y as f64,
                        rigid_body.angvel() as f64,
                        rigid_body.is_sleeping(),
                    )
                })
            else {
                continue;
            };
            self.sync_body_mass(id, handle);
            let Some(body) = self.body_mut(id) else {
                continue;
            };
            body.x = x;
            body.y = y;
            body.angle = angle;
            body.vx = vx;
            body.vy = vy;
            body.omega = omega;
            body.sleeping = sleeping;
            if body.sleeping {
                body.vx = 0.0;
                body.vy = 0.0;
                body.omega = 0.0;
            }
        }
    }

    fn collect_contacts(&mut self) {
        let mut contacts = std::mem::take(&mut self.contacts);
        contacts.clear();
        for pair in self.narrow_phase.contact_pairs() {
            if !pair.has_any_active_contact() {
                continue;
            }
            let Some((manifold, contact)) = pair.find_deepest_contact() else {
                continue;
            };
            let Some(id1) = self.body_id_for_collider(pair.collider1) else {
                continue;
            };
            let Some(id2) = self.body_id_for_collider(pair.collider2) else {
                continue;
            };
            let sensor = self.body(id1).is_some_and(|body| body.sensor)
                || self.body(id2).is_some_and(|body| body.sensor);
            if sensor {
                continue;
            }
            let Some(collider1) = self.colliders.get(pair.collider1) else {
                continue;
            };
            let Some(collider2) = self.colliders.get(pair.collider2) else {
                continue;
            };
            let point1 = collider1.position().transform_point(contact.local_p1);
            let point2 = collider2.position().transform_point(contact.local_p2);
            let mut nx = manifold.data.normal.x as f64;
            let mut ny = manifold.data.normal.y as f64;
            let (a, b) = if id1 <= id2 { (id1, id2) } else { (id2, id1) };
            if id1 > id2 {
                nx = -nx;
                ny = -ny;
            }
            contacts.push(Contact {
                a,
                b,
                nx,
                ny,
                px: (point1.x + point2.x) as f64 * 0.5,
                py: (point1.y + point2.y) as f64 * 0.5,
                sensor: false,
            });
        }
        for (collider1, collider2, intersecting) in self.narrow_phase.intersection_pairs() {
            if !intersecting {
                continue;
            }
            let Some(id1) = self.body_id_for_collider(collider1) else {
                continue;
            };
            let Some(id2) = self.body_id_for_collider(collider2) else {
                continue;
            };
            let sensor1 = self.body(id1).is_some_and(|body| body.sensor);
            let sensor2 = self.body(id2).is_some_and(|body| body.sensor);
            if !sensor1 && !sensor2 {
                continue;
            }
            let (Some(body1), Some(body2)) = (self.body(id1), self.body(id2)) else {
                continue;
            };
            let (a, b) = if id1 <= id2 { (id1, id2) } else { (id2, id1) };
            contacts.push(Contact {
                a,
                b,
                px: (body1.x + body2.x) * 0.5,
                py: (body1.y + body2.y) * 0.5,
                sensor: true,
                ..Contact::default()
            });
        }
        contacts.sort_by_key(|contact| {
            (
                contact.a.min(contact.b),
                contact.a.max(contact.b),
                contact.sensor,
            )
        });
        self.contacts = contacts;
    }

    fn body_id_for_collider(&self, handle: ColliderHandle) -> Option<usize> {
        self.colliders
            .get(handle)
            .and_then(|collider| usize::try_from(collider.user_data).ok())
            .filter(|id| *id > 0)
    }

    fn refresh_queries(&mut self) {
        if !self.queries_dirty {
            return;
        }
        let colliders = self
            .colliders
            .iter()
            .map(|(handle, _)| handle)
            .collect::<Vec<_>>();
        let mut events = Vec::new();
        self.broad_phase.update(
            &self.integration_parameters,
            &self.colliders,
            &self.rigid_bodies,
            &colliders,
            &self.removed_colliders,
            &mut events,
        );
        self.removed_colliders.clear();
        self.queries_dirty = false;
    }

    pub fn raycast(&mut self, origin: Vec2, end: Vec2, category: u32, mask: u32) -> Option<RayHit> {
        let delta = Vec2::new(end.x - origin.x, end.y - origin.y);
        let ray_length = length(delta);
        let dir = normalize(delta)?;
        self.refresh_queries();
        self.cast_ray_one(origin, dir, ray_length, category, mask, None)
            .map(|(hit, _)| hit)
    }

    pub fn raycast_all(
        &mut self,
        origin: Vec2,
        end: Vec2,
        category: u32,
        mask: u32,
    ) -> Vec<RayHit> {
        let delta = Vec2::new(end.x - origin.x, end.y - origin.y);
        let ray_length = length(delta);
        let Some(dir) = normalize(delta) else {
            return Vec::new();
        };
        self.refresh_queries();
        let filter = QueryFilter::new().groups(interaction_groups(category, mask));
        let dispatcher = self.narrow_phase.query_dispatcher();
        let pipeline = self.broad_phase.as_query_pipeline(
            dispatcher,
            &self.rigid_bodies,
            &self.colliders,
            filter,
        );
        let ray = Ray::new(vector(origin), vector(dir));
        let mut hits = pipeline
            .intersect_ray(ray, ray_length as f32, false)
            .filter_map(|(collider, _, hit)| {
                let id = self.body_id_for_collider(collider)?;
                let mut nx = hit.normal.x as f64;
                let mut ny = hit.normal.y as f64;
                if nx * dir.x + ny * dir.y > 0.0 {
                    nx = -nx;
                    ny = -ny;
                }
                Some(RayHit {
                    id,
                    x: origin.x + dir.x * hit.time_of_impact as f64,
                    y: origin.y + dir.y * hit.time_of_impact as f64,
                    nx,
                    ny,
                    t: if ray_length > 0.0 {
                        hit.time_of_impact as f64 / ray_length
                    } else {
                        0.0
                    },
                })
            })
            .collect::<Vec<_>>();
        hits.sort_by(|a, b| a.t.total_cmp(&b.t));
        hits.dedup_by_key(|hit| hit.id);
        hits
    }

    pub fn raycast_reflect(
        &mut self,
        origin: Vec2,
        direction: Vec2,
        max_length: f64,
        bounces: usize,
        category: u32,
        mask: u32,
    ) -> Vec<RayHit> {
        if !max_length.is_finite() || max_length <= 0.0 {
            return Vec::new();
        }
        let Some(mut dir) = normalize(direction) else {
            return Vec::new();
        };
        self.refresh_queries();
        let mut cursor = origin;
        let mut remaining = max_length;
        let mut exclude = None;
        let mut hits = Vec::new();
        for _ in 0..=bounces.min(64) {
            let Some((mut hit, collider)) =
                self.cast_ray_one(cursor, dir, remaining, category, mask, exclude)
            else {
                break;
            };
            let distance = hit.t * remaining;
            hit.t = (max_length - remaining + distance) / max_length;
            hits.push(hit);
            remaining -= distance;
            if remaining <= 1e-6 {
                break;
            }
            let dot = dir.x * hit.nx + dir.y * hit.ny;
            dir = Vec2::new(dir.x - 2.0 * dot * hit.nx, dir.y - 2.0 * dot * hit.ny);
            let Some(next_dir) = normalize(dir) else {
                break;
            };
            dir = next_dir;
            cursor = Vec2::new(hit.x + hit.nx * 0.01, hit.y + hit.ny * 0.01);
            exclude = Some(collider);
        }
        hits
    }

    fn cast_ray_one(
        &self,
        origin: Vec2,
        dir: Vec2,
        ray_length: f64,
        category: u32,
        mask: u32,
        exclude: Option<ColliderHandle>,
    ) -> Option<(RayHit, ColliderHandle)> {
        if !ray_length.is_finite() || ray_length <= 0.0 {
            return None;
        }
        let mut filter = QueryFilter::new().groups(interaction_groups(category, mask));
        if let Some(collider) = exclude {
            filter = filter.exclude_collider(collider);
        }
        let dispatcher = self.narrow_phase.query_dispatcher();
        let pipeline = self.broad_phase.as_query_pipeline(
            dispatcher,
            &self.rigid_bodies,
            &self.colliders,
            filter,
        );
        let ray = Ray::new(vector(origin), vector(dir));
        let (collider, hit) = pipeline.cast_ray_and_get_normal(&ray, ray_length as f32, false)?;
        let id = self.body_id_for_collider(collider)?;
        let mut nx = hit.normal.x as f64;
        let mut ny = hit.normal.y as f64;
        if nx * dir.x + ny * dir.y > 0.0 {
            nx = -nx;
            ny = -ny;
        }
        Some((
            RayHit {
                id,
                x: origin.x + dir.x * hit.time_of_impact as f64,
                y: origin.y + dir.y * hit.time_of_impact as f64,
                nx,
                ny,
                t: if ray_length > 0.0 {
                    hit.time_of_impact as f64 / ray_length
                } else {
                    0.0
                },
            },
            collider,
        ))
    }

    pub fn query_point(&mut self, point: Vec2, category: u32, mask: u32) -> Vec<usize> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return Vec::new();
        }
        self.refresh_queries();
        let filter = QueryFilter::new().groups(interaction_groups(category, mask));
        let dispatcher = self.narrow_phase.query_dispatcher();
        let pipeline = self.broad_phase.as_query_pipeline(
            dispatcher,
            &self.rigid_bodies,
            &self.colliders,
            filter,
        );
        let mut ids = pipeline
            .intersect_point(vector(point))
            .filter_map(|(handle, _)| self.body_id_for_collider(handle))
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn query_circle(
        &mut self,
        center: Vec2,
        radius: f64,
        category: u32,
        mask: u32,
    ) -> Vec<usize> {
        if !center.x.is_finite() || !center.y.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Vec::new();
        }
        self.refresh_queries();
        let shape = Ball::new(radius as f32);
        let filter = QueryFilter::new().groups(interaction_groups(category, mask));
        let dispatcher = self.narrow_phase.query_dispatcher();
        let pipeline = self.broad_phase.as_query_pipeline(
            dispatcher,
            &self.rigid_bodies,
            &self.colliders,
            filter,
        );
        let pose = Pose::new(vector(center), 0.0);
        let mut ids = pipeline
            .intersect_shape(pose, &shape)
            .filter_map(|(handle, _)| self.body_id_for_collider(handle))
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn query_box(
        &mut self,
        center: Vec2,
        width: f64,
        height: f64,
        angle: f64,
        category: u32,
        mask: u32,
    ) -> Vec<usize> {
        if !center.x.is_finite()
            || !center.y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || !angle.is_finite()
            || width <= 0.0
            || height <= 0.0
        {
            return Vec::new();
        }
        self.refresh_queries();
        let shape = Cuboid::new(Vector::new(width as f32 * 0.5, height as f32 * 0.5));
        let filter = QueryFilter::new().groups(interaction_groups(category, mask));
        let dispatcher = self.narrow_phase.query_dispatcher();
        let pipeline = self.broad_phase.as_query_pipeline(
            dispatcher,
            &self.rigid_bodies,
            &self.colliders,
            filter,
        );
        let pose = Pose::new(vector(center), angle as f32);
        let mut ids = pipeline
            .intersect_shape(pose, &shape)
            .filter_map(|(handle, _)| self.body_id_for_collider(handle))
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
    pub fn set_paused(&mut self, paused: bool) -> bool {
        self.paused = paused;
        if paused {
            self.contact_events.clear();
            self.prev_contacts.clear();
        }
        self.paused
    }

    pub fn set_time_scale(&mut self, scale: f64) -> Option<f64> {
        if !scale.is_finite() || !(0.0..=100.0).contains(&scale) {
            return None;
        }
        self.time_scale = scale;
        Some(self.time_scale)
    }

    pub fn set_substeps(&mut self, substeps: usize) -> usize {
        self.substeps = substeps.clamp(1, 16);
        self.substeps
    }

    pub fn set_fixed_step(&mut self, fixed: Option<f64>) -> Option<f64> {
        match fixed {
            None => {
                self.fixed_step = None;
                self.accumulator = 0.0;
                None
            }
            Some(dt) if dt.is_finite() && ((1.0 / 240.0)..=0.25).contains(&dt) => {
                self.fixed_step = Some(dt);
                Some(dt)
            }
            _ => None,
        }
    }

    pub fn snapshot(&self) -> WorldSnapshot {
        WorldSnapshot {
            gravity: self.gravity,
            sleep_enabled: self.sleep_enabled,
            breakdown: self.breakdown,
            max_bodies: self.max_bodies,
            max_particles: self.max_particles,
            max_effects: self.max_effects,
            bounds: self.bounds,
            auto_remove_out_of_bounds: self.auto_remove_out_of_bounds,
            paused: self.paused,
            time_scale: self.time_scale,
            substeps: self.substeps,
            fixed_step: self.fixed_step,
            bodies: self.bodies.clone(),
            joints: self.joints.clone(),
            fields: self.fields.clone(),
            particle_systems: self.particle_systems.clone(),
        }
    }

    pub fn restore(&mut self, snap: &WorldSnapshot) -> Result<(), String> {
        for (expected, body) in snap.bodies.iter().enumerate() {
            if body.id != expected + 1 {
                return Err("snapshot body ids must be sequential".into());
            }
        }
        for (expected, joint) in snap.joints.iter().enumerate() {
            if joint.id != expected + 1 {
                return Err("snapshot joint ids must be sequential".into());
            }
        }
        for (expected, field) in snap.fields.iter().enumerate() {
            if field.id != expected + 1 {
                return Err("snapshot field ids must be sequential".into());
            }
        }
        self.clear();
        self.gravity = snap.gravity;
        self.sleep_enabled = snap.sleep_enabled;
        self.breakdown = snap.breakdown;
        self.max_bodies = snap.max_bodies;
        self.max_particles = snap.max_particles;
        self.max_effects = snap.max_effects;
        self.bounds = snap.bounds;
        self.auto_remove_out_of_bounds = snap.auto_remove_out_of_bounds;
        self.paused = snap.paused;
        self.time_scale = snap.time_scale;
        self.substeps = snap.substeps;
        self.fixed_step = snap.fixed_step;
        self.accumulator = 0.0;
        for body in &snap.bodies {
            if body.used {
                if self.add_body(body.clone()).is_none() {
                    return Err("snapshot body could not be restored".into());
                }
            } else {
                self.bodies.push(Body {
                    id: body.id,
                    ..Body::default()
                });
            }
        }
        for joint in &snap.joints {
            if joint.used {
                if self.add_joint(*joint).is_none() {
                    return Err("snapshot joint could not be restored".into());
                }
            } else {
                self.joints.push(Joint {
                    id: joint.id,
                    ..Joint::default()
                });
            }
        }
        for field in &snap.fields {
            if field.used {
                if self.add_field(*field).is_none() {
                    return Err("snapshot field could not be restored".into());
                }
            } else {
                self.fields.push(Field {
                    id: field.id,
                    ..Field::default()
                });
            }
        }
        self.particle_systems = snap.particle_systems.clone();
        for (index, system) in self.particle_systems.iter_mut().enumerate() {
            system.id = index + 1;
            system.used = true;
        }
        self.queries_dirty = true;
        Ok(())
    }

    pub fn clone_body(&mut self, id: usize, offset: Vec2) -> Option<usize> {
        let mut body = self.body(id)?.clone();
        body.id = 0;
        body.used = false;
        body.x += offset.x;
        body.y += offset.y;
        self.add_body(body)
    }

    pub fn register_layer(&mut self, name: &str, slot: Option<u32>) -> Option<u32> {
        if let Some(&mask) = self.layers.get(name) {
            return Some(mask);
        }
        let slot = match slot {
            Some(slot) if (1..=32).contains(&slot) => slot,
            None => {
                let mut used = 0u32;
                for &mask in self.layers.values() {
                    used |= mask;
                }
                (0..32).find(|index| used & (1u32 << index) == 0)? + 1
            }
            _ => return None,
        };
        let mask = 1u32 << (slot - 1);
        if self.layers.values().any(|&existing| existing == mask) {
            return None;
        }
        self.layers.insert(name.to_string(), mask);
        Some(mask)
    }

    pub fn layer_mask(&self, expression: &str) -> Option<u32> {
        fn parse_and(input: &str, layers: &HashMap<String, u32>) -> Option<u32> {
            let mut value = u32::MAX;
            for part in input.split('&') {
                value &= parse_factor(part.trim(), layers)?;
            }
            Some(value)
        }
        fn parse_factor(input: &str, layers: &HashMap<String, u32>) -> Option<u32> {
            if let Some(rest) = input.strip_prefix('~').or_else(|| input.strip_prefix('!')) {
                return Some(!parse_factor(rest.trim(), layers)?);
            }
            if let Some(rest) = input
                .strip_prefix("0x")
                .or_else(|| input.strip_prefix("0X"))
            {
                return u32::from_str_radix(rest, 16).ok();
            }
            if let Ok(number) = input.parse::<u32>() {
                return Some(number);
            }
            layers.get(input).copied()
        }
        let mut value = 0u32;
        for term in expression.split('|') {
            value |= parse_and(term.trim(), &self.layers)?;
        }
        Some(value)
    }

    pub fn layer_names(&self) -> Vec<(String, u32)> {
        let mut result: Vec<_> = self
            .layers
            .iter()
            .map(|(name, &mask)| (name.clone(), mask))
            .collect();
        result.sort_by_key(|(_, mask)| *mask);
        result
    }

    pub fn shape_cast(
        &mut self,
        shape: QueryShape,
        origin: Vec2,
        end: Vec2,
        category: u32,
        mask: u32,
    ) -> Option<RayHit> {
        let delta = Vec2::new(end.x - origin.x, end.y - origin.y);
        let ray_length = length(delta);
        let dir = normalize(delta)?;
        self.refresh_queries();
        let filter = QueryFilter::new().groups(interaction_groups(category, mask));
        let dispatcher = self.narrow_phase.query_dispatcher();
        let pipeline = self.broad_phase.as_query_pipeline(
            dispatcher,
            &self.rigid_bodies,
            &self.colliders,
            filter,
        );
        let velocity = vector(Vec2::new(dir.x * ray_length, dir.y * ray_length));
        let options = ShapeCastOptions {
            max_time_of_impact: 1.0,
            target_distance: 0.0,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: false,
        };
        let (collider, hit, angle) = match shape {
            QueryShape::Point => return self.raycast(origin, end, category, mask),
            QueryShape::Circle { radius } => {
                if !radius.is_finite() || radius <= 0.0 {
                    return None;
                }
                let pose = Pose::new(vector(origin), 0.0);
                let ball = Ball::new(radius as f32);
                let (collider, hit) = pipeline.cast_shape(&pose, velocity, &ball, options)?;
                (collider, hit, 0.0)
            }
            QueryShape::Box {
                width,
                height,
                angle,
            } => {
                if !width.is_finite()
                    || !height.is_finite()
                    || !angle.is_finite()
                    || width <= 0.0
                    || height <= 0.0
                {
                    return None;
                }
                let pose = Pose::new(vector(origin), angle as f32);
                let cuboid = Cuboid::new(Vector::new(width as f32 * 0.5, height as f32 * 0.5));
                let (collider, hit) = pipeline.cast_shape(&pose, velocity, &cuboid, options)?;
                (collider, hit, angle)
            }
        };
        let id = self.body_id_for_collider(collider)?;
        let mut nx = hit.normal1.x as f64;
        let mut ny = hit.normal1.y as f64;
        if nx * dir.x + ny * dir.y > 0.0 {
            nx = -nx;
            ny = -ny;
        }
        let toi = hit.time_of_impact as f64;
        let (px, py) = if angle != 0.0 {
            let c = (-angle).cos();
            let s = (-angle).sin();
            let lx = hit.witness2.x as f64;
            let ly = hit.witness2.y as f64;
            (
                origin.x + dir.x * ray_length * toi + lx * c - ly * s,
                origin.y + dir.y * ray_length * toi + lx * s + ly * c,
            )
        } else {
            (
                origin.x + dir.x * ray_length * toi,
                origin.y + dir.y * ray_length * toi,
            )
        };
        Some(RayHit {
            id,
            x: px,
            y: py,
            nx,
            ny,
            t: toi,
        })
    }

    pub fn overlap_shape(
        &mut self,
        shape: QueryShape,
        center: Vec2,
        category: u32,
        mask: u32,
    ) -> Vec<usize> {
        match shape {
            QueryShape::Point => self.query_point(center, category, mask),
            QueryShape::Circle { radius } => self.query_circle(center, radius, category, mask),
            QueryShape::Box {
                width,
                height,
                angle,
            } => self.query_box(center, width, height, angle, category, mask),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_respect_limit() {
        let mut world = World::default();
        for _ in 0..MAX_FIELDS {
            assert!(world.add_field(Field::default()).is_some());
        }
        assert!(world.add_field(Field::default()).is_none());
    }

    #[test]
    fn particle_phases_follow_hysteresis_thresholds() {
        let mut system = ParticleSystem {
            kind: ParticleKind::Fluid,
            freeze: Some(0.0),
            boil: Some(100.0),
            ..Default::default()
        };
        system.emit(1, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(system.particles[0].phase, ParticlePhase::Liquid);
        assert_eq!(system.particles[0].temperature, 20.0);

        system.particles[0].temperature = 0.2;
        system.update_phases();
        assert_eq!(system.particles[0].phase, ParticlePhase::Liquid);
        system.particles[0].temperature = -0.6;
        system.update_phases();
        assert_eq!(system.particles[0].phase, ParticlePhase::Solid);
        system.particles[0].temperature = 0.4;
        system.update_phases();
        assert_eq!(system.particles[0].phase, ParticlePhase::Solid);
        system.particles[0].temperature = 0.6;
        system.update_phases();
        assert_eq!(system.particles[0].phase, ParticlePhase::Liquid);

        system.particles[0].temperature = 100.4;
        system.update_phases();
        assert_eq!(system.particles[0].phase, ParticlePhase::Liquid);
        system.particles[0].temperature = 100.6;
        system.update_phases();
        assert_eq!(system.particles[0].phase, ParticlePhase::Gas);
        system.particles[0].temperature = 99.4;
        system.update_phases();
        assert_eq!(system.particles[0].phase, ParticlePhase::Liquid);
        assert_eq!(system.phase_color(ParticlePhase::Gas), system.gas_color);
    }

    #[test]
    fn fuel_ignites_burns_and_wetness_extinguishes() {
        let mut system = ParticleSystem {
            kind: ParticleKind::Powder,
            ignition: Some(200.0),
            burn_heat: 600.0,
            burn_rate: 1.0,
            ..Default::default()
        };
        system.emit(1, 0.0, 0.0, 0.0, 0.0);
        system.particles[0].temperature = 250.0;
        World::apply_particle_heat(&mut system, 0.1, 8.0);
        assert!(system.particles[0].burning);
        assert!(system.particles[0].temperature > 250.0);
        assert!(system.particles[0].fuel < 1.0);
        system.particles[0].wetness = 0.8;
        World::apply_particle_heat(&mut system, 0.1, 8.0);
        assert!(!system.particles[0].burning);
    }

    #[test]
    fn cross_system_exchange_transfers_heat_and_wetness() {
        let mut world = World::default();
        let mut hot = ParticleSystem {
            kind: ParticleKind::Powder,
            cooling: 0.0,
            conduction: 4.0,
            ..Default::default()
        };
        hot.emit(1, 0.0, 0.0, 0.0, 0.0);
        hot.particles[0].temperature = 300.0;
        let mut cold = ParticleSystem {
            kind: ParticleKind::Fluid,
            cooling: 0.0,
            conduction: 4.0,
            ..Default::default()
        };
        cold.emit(1, 1.0, 0.0, 0.0, 0.0);
        cold.particles[0].temperature = 20.0;
        world.add_particle_system(hot);
        world.add_particle_system(cold);
        world.step(1.0 / 60.0);
        assert!(world.particle_systems[1].particles[0].temperature > 20.0);
        assert!(world.particle_systems[0].particles[0].wetness > 0.0);
    }

    #[test]
    fn contact_events_and_step_controls() {
        let mut world = World::default();
        let a = Body {
            used: true,
            radius: 10.0,
            x: 0.0,
            ..Default::default()
        };
        let b = Body {
            used: true,
            radius: 10.0,
            x: 5.0,
            ..Default::default()
        };
        let id_a = world.add_body(a).unwrap();
        let id_b = world.add_body(b).unwrap();

        world.step(1.0 / 60.0);
        assert_eq!(world.contact_events.len(), 1);
        assert_eq!(world.contact_events[0].kind, ContactEventKind::Started);
        assert_eq!(world.contact_events[0].a, id_a);
        assert_eq!(world.contact_events[0].b, id_b);
        world.step(1.0 / 60.0);
        assert!(world.contact_events.is_empty());

        assert!(world.set_position(id_b, 100.0, 0.0, 0.0));
        world.step(1.0 / 60.0);
        assert_eq!(world.contact_events.len(), 1);
        assert_eq!(world.contact_events[0].kind, ContactEventKind::Ended);

        assert!(world.set_paused(true));
        assert_eq!(world.step(1.0 / 60.0), 0);
        assert!(!world.set_paused(false));
        assert_eq!(world.set_time_scale(0.0), Some(0.0));
        world.step(1.0 / 60.0);
        assert!(world.prev_contacts.is_empty());
        assert_eq!(world.set_time_scale(2.0), Some(2.0));
        assert_eq!(world.set_substeps(3), 3);
        assert_eq!(world.set_fixed_step(Some(1.0 / 60.0)), Some(1.0 / 60.0));
        world.step(1.0 / 60.0);
        assert!(world.accumulator >= 0.0);
        assert_eq!(world.set_fixed_step(None), None);
        assert_eq!(world.set_fixed_step(Some(5.0)), None);
    }

    #[test]
    fn snapshot_restore_and_clone_body() {
        let mut world = World {
            gravity: Vec2::new(10.0, -20.0),
            ..Default::default()
        };
        world.set_paused(true);
        world.set_time_scale(1.5);
        world.set_substeps(2);
        world.set_fixed_step(Some(1.0 / 60.0));
        world.bounds = Some((-100.0, -100.0, 100.0, 100.0));
        world.auto_remove_out_of_bounds = true;
        world.set_limits(10, 20, 30);

        let a = Body {
            used: true,
            radius: 10.0,
            x: 15.0,
            temperature: 42.0,
            ..Default::default()
        };
        let id = world.add_body(a).unwrap();
        let snap = world.snapshot();
        let clone = world.clone_body(id, Vec2::new(50.0, -5.0)).unwrap();
        assert_eq!(world.body(clone).unwrap().x, 65.0);
        assert_eq!(world.body(clone).unwrap().y, -5.0);
        assert_eq!(world.body(clone).unwrap().temperature, 42.0);

        world.clear();
        world.gravity = Vec2::new(0.0, 0.0);
        assert_eq!(world.body_count(), 0);
        world.restore(&snap).unwrap();
        assert_eq!(world.body_count(), 1);
        assert_eq!(world.body(id).unwrap().x, 15.0);
        assert_eq!(world.gravity, Vec2::new(10.0, -20.0));
        assert!(world.paused);
        assert_eq!(world.time_scale, 1.5);
        assert_eq!(world.substeps, 2);
        assert_eq!(world.fixed_step, Some(1.0 / 60.0));
        assert_eq!(world.bounds, Some((-100.0, -100.0, 100.0, 100.0)));
        assert_eq!(world.max_bodies, 10);
        assert_eq!(world.max_particles, 20);
        assert_eq!(world.max_effects, 30);

        let mut bad = snap.clone();
        bad.bodies[0].id = 5;
        assert!(world.restore(&bad).is_err());
    }

    #[test]
    fn layer_expressions_and_shape_queries() {
        let mut world = World::default();
        assert_eq!(world.register_layer("player", None), Some(1));
        assert_eq!(world.register_layer("enemy", None), Some(2));
        assert_eq!(world.register_layer("pickup", Some(4)), Some(8));
        assert_eq!(world.register_layer("pickup", None), Some(8));
        assert_eq!(world.register_layer("bad", Some(0)), None);
        assert_eq!(world.layer_mask("player|enemy"), Some(3));
        assert_eq!(world.layer_mask("player&~enemy"), Some(1));
        assert_eq!(world.layer_mask("0x8"), Some(8));
        assert_eq!(world.layer_mask("unknown"), None);
        assert_eq!(world.layer_names().len(), 3);

        let target = Body {
            used: true,
            shape: ShapeKind::Box,
            half_w: 10.0,
            half_h: 10.0,
            x: 60.0,
            category: world.layer_mask("enemy").unwrap(),
            ..Default::default()
        };
        let id = world.add_body(target).unwrap();
        assert_eq!(
            world.overlap_shape(QueryShape::Point, Vec2::new(60.0, 0.0), u32::MAX, 2),
            vec![id]
        );
        assert!(
            world
                .overlap_shape(
                    QueryShape::Circle { radius: 6.0 },
                    Vec2::new(40.0, 0.0),
                    u32::MAX,
                    2
                )
                .is_empty()
        );
        let hit = world
            .shape_cast(
                QueryShape::Circle { radius: 5.0 },
                Vec2::new(0.0, 0.0),
                Vec2::new(100.0, 0.0),
                u32::MAX,
                2,
            )
            .unwrap();
        assert_eq!(hit.id, id);
        assert!(hit.x > 40.0 && hit.x < 60.0);
    }
}
