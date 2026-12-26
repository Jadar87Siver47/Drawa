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
use std::time::Instant;

const ELECTRIC_K: f64 = 2_000.0;
const MAGNETIC_K: f64 = 2_000.0;
const MAX_EM_FORCE: f64 = 1_000_000.0;
const ARC_K: f64 = 1_000.0;
const ARC_IMPULSE: f64 = 0.25;
const DEFAULT_BREAKDOWN: f64 = 500.0;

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
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Falloff {
    Constant,
    #[default]
    Linear,
    Inverse,
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub used: bool,
    pub id: usize,
    pub kind: FieldKind,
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

#[derive(Clone, Debug)]
pub struct SoftBodyEntry {
    pub id: usize,
    pub handle: Option<SoftBodyHandle>,
    pub color: [f64; 4],
    pub line_width: f64,
    pub filled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParticleKind {
    Powder,
    Fluid,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub mass: f64,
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

fn poly6_2d(r2: f64, h: f64) -> f64 {
    let h2 = h * h;
    if r2 >= h2 {
        return 0.0;
    }
    let diff = h2 - r2;
    4.0 / (std::f64::consts::PI * h.powi(8)) * diff * diff * diff
}

fn fluid_rest_density(mass: f64, spacing: f64, h: f64) -> f64 {
    let range = (h / spacing).ceil() as i32;
    let mut sum = 0.0;
    for ix in -range..=range {
        for iy in -range..=range {
            let dx = ix as f64 * spacing;
            let dy = iy as f64 * spacing;
            sum += poly6_2d(dx * dx + dy * dy, h);
        }
    }
    (mass * sum).max(1e-9)
}

impl ParticleSystem {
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
    pub soft_body_entries: Vec<SoftBodyEntry>,
    pub particle_systems: Vec<ParticleSystem>,
    pub gravity: Vec2,
    pub sleep_enabled: bool,
    pub breakdown: f64,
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
            soft_body_entries: Vec::new(),
            particle_systems: Vec::new(),
            gravity: Vec2::new(0.0, 0.0),
            sleep_enabled: false,
            breakdown: DEFAULT_BREAKDOWN,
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

fn apply_field_forces(fields: &[Field], bodies: &mut [Body], gravity: Vec2) {
    for field in fields.iter().filter(|field| field.used && field.enabled) {
        for body in bodies
            .iter_mut()
            .filter(|body| body.used && body.inv_mass > 0.0)
        {
            if (body.category & field.mask) == 0 || (field.category & body.mask) == 0 {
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
        self.arcs.clear();
        self.fields.clear();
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
        let id = self.particle_systems.len() + 1;
        system.id = id;
        system.used = true;
        self.particle_systems.push(system);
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

    pub fn step(&mut self, dt: f64) -> usize {
        self.contacts.clear();
        self.arcs.clear();
        if !dt.is_finite() || dt <= 0.0 {
            return 0;
        }
        let dt = dt.min(1.0 / 30.0);
        let started = Instant::now();
        for index in 0..self.joints.len() {
            let joint = self.joints[index];
            if joint.used {
                self.wake(joint.a);
                self.wake(joint.b);
            }
        }
        apply_field_forces(&self.fields, &mut self.bodies, self.gravity);
        apply_joint_motors(&mut self.bodies, &self.joints, dt);
        let em_started = Instant::now();
        self.apply_electromagnetism();
        self.last_em_ms = em_started.elapsed().as_secs_f64() * 1000.0;
        self.flush_forces();
        self.enforce_rope_limits();
        let particles_started = Instant::now();
        self.step_particles(dt);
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
        let mut systems = std::mem::take(&mut self.particle_systems);
        for system in &mut systems {
            if system.used && !system.particles.is_empty() {
                self.step_particle_system(system, dt);
            }
        }
        self.particle_systems = systems;
    }

    #[allow(clippy::too_many_arguments)]
    fn step_powder_pairs(
        system: &mut ParticleSystem,
        dt: f64,
        grid: &HashMap<(i32, i32), Vec<usize>>,
        h: f64,
        inv_h: f64,
        min_distance: f64,
    ) {
        let fluidity = system.fluidity.clamp(0.0, 4.0);
        let flow_denominator = fluidity.max(0.05);
        let viscosity = system.viscosity.max(0.0) * 0.25 / flow_denominator;
        let pressure_strength = system.pressure.max(0.0) * fluidity;
        let friction = (system.friction / flow_denominator).clamp(0.0, 1.0);
        let cohesion = system.cohesion.max(0.0) / flow_denominator;
        let restitution = system.restitution.clamp(0.0, 1.0);
        let count = system.particles.len();
        let mut corrections = vec![(0.0_f64, 0.0_f64); count];

        for i in 0..count {
            let (cx, cy) = {
                let particle = &system.particles[i];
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
                        let a = system.particles[i];
                        let b = system.particles[j];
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

                            let rvx = system.particles[j].vx - system.particles[i].vx;
                            let rvy = system.particles[j].vy - system.particles[i].vy;
                            let normal_speed = rvx * nx + rvy * ny;
                            let mut normal_impulse = 0.0;
                            if normal_speed < 0.0 {
                                normal_impulse = -(1.0 + restitution) * normal_speed / inv_sum;
                                system.particles[i].vx -= normal_impulse * inv_mass_a * nx;
                                system.particles[i].vy -= normal_impulse * inv_mass_a * ny;
                                system.particles[j].vx += normal_impulse * inv_mass_b * nx;
                                system.particles[j].vy += normal_impulse * inv_mass_b * ny;
                            }

                            if friction > 0.0 {
                                let tx = -ny;
                                let ty = nx;
                                let rvx = system.particles[j].vx - system.particles[i].vx;
                                let rvy = system.particles[j].vy - system.particles[i].vy;
                                let tangent_speed = rvx * tx + rvy * ty;
                                let limit = friction * normal_impulse.abs();
                                let tangent_impulse =
                                    (-tangent_speed / inv_sum).clamp(-limit, limit);
                                system.particles[i].vx -= tangent_impulse * inv_mass_a * tx;
                                system.particles[i].vy -= tangent_impulse * inv_mass_a * ty;
                                system.particles[j].vx += tangent_impulse * inv_mass_b * tx;
                                system.particles[j].vy += tangent_impulse * inv_mass_b * ty;
                            }
                        }

                        if pressure_strength > 0.0 && distance > 1e-9 {
                            let falloff = 1.0 - distance / h;
                            let push = pressure_strength * falloff * falloff * dt;
                            system.particles[i].vx -= nx * push;
                            system.particles[i].vy -= ny * push;
                            system.particles[j].vx += nx * push;
                            system.particles[j].vy += ny * push;
                        }

                        if cohesion > 0.0 && distance > min_distance && distance > 1e-9 {
                            let falloff = 1.0 - distance / h;
                            let pull = cohesion * falloff * dt;
                            system.particles[i].vx += nx * pull;
                            system.particles[i].vy += ny * pull;
                            system.particles[j].vx -= nx * pull;
                            system.particles[j].vy -= ny * pull;
                        }

                        if viscosity > 0.0 && distance > 1e-9 {
                            let falloff = 1.0 - distance / h;
                            let transfer = (viscosity * falloff * dt).clamp(0.0, 0.5);
                            let dvx = system.particles[j].vx - system.particles[i].vx;
                            let dvy = system.particles[j].vy - system.particles[i].vy;
                            system.particles[i].vx += dvx * transfer;
                            system.particles[i].vy += dvy * transfer;
                            system.particles[j].vx -= dvx * transfer;
                            system.particles[j].vy -= dvy * transfer;
                        }
                    }
                }
            }
        }

        let max_correction = system.radius.max(0.1);
        for (particle, (cx, cy)) in system.particles.iter_mut().zip(corrections) {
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
        grid: &HashMap<(i32, i32), Vec<usize>>,
        h: f64,
        inv_h: f64,
    ) {
        let count = system.particles.len();
        if count == 0 {
            return;
        }
        let h2 = h * h;
        let fluidity = system.fluidity.clamp(0.0, 4.0).max(0.05);
        let rest_density = fluid_rest_density(
            system.particle_mass,
            system.spacing.max(system.radius * 1.5),
            h,
        );
        let stiffness = system.pressure.max(0.0) * fluidity * rest_density * 4_000.0;
        let xsph = (system.viscosity.max(0.0) / fluidity * 20.0).clamp(0.0, 200.0);
        let cohesion = system.cohesion.max(0.0);
        let spiky = 30.0 / (std::f64::consts::PI * h.powi(5));
        let mut densities = vec![system.particle_mass * poly6_2d(0.0, h); count];

        for i in 0..count {
            let (cx, cy) = {
                let particle = &system.particles[i];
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
                        if j == i {
                            continue;
                        }
                        let a = system.particles[i];
                        let b = system.particles[j];
                        let dx = b.x - a.x;
                        let dy = b.y - a.y;
                        let r2 = dx * dx + dy * dy;
                        if r2 < h2 {
                            densities[i] += system.particle_mass * poly6_2d(r2, h);
                        }
                    }
                }
            }
        }

        let mut pressures = vec![0.0; count];
        for i in 0..count {
            let ratio = (densities[i] / rest_density).clamp(0.6, 3.0);
            pressures[i] = stiffness * (ratio - 1.0);
        }

        for i in 0..count {
            let (cx, cy) = {
                let particle = &system.particles[i];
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
                        let a = system.particles[i];
                        let b = system.particles[j];
                        let dx = b.x - a.x;
                        let dy = b.y - a.y;
                        let r2 = dx * dx + dy * dy;
                        if r2 >= h2 || r2 <= 1e-12 {
                            continue;
                        }
                        let distance = r2.sqrt();
                        let nx = dx / distance;
                        let ny = dy / distance;
                        let rho_a = densities[i].max(rest_density * 0.1);
                        let rho_b = densities[j].max(rest_density * 0.1);
                        let grad = spiky * (h - distance) * (h - distance);
                        let impulse = (system.particle_mass * (pressures[i] + pressures[j])
                            / (2.0 * rho_a * rho_b)
                            * grad
                            * sub_dt)
                            .clamp(-5.0, 5.0);
                        let pax = -nx * impulse;
                        let pay = -ny * impulse;
                        system.particles[i].vx += pax;
                        system.particles[i].vy += pay;
                        system.particles[j].vx -= pax;
                        system.particles[j].vy -= pay;

                        if xsph > 0.0 {
                            let blend = (xsph * system.particle_mass / (rho_a + rho_b)
                                * poly6_2d(r2, h)
                                * sub_dt)
                                .clamp(0.0, 0.25);
                            let dvx = system.particles[j].vx - system.particles[i].vx;
                            let dvy = system.particles[j].vy - system.particles[i].vy;
                            system.particles[i].vx += dvx * blend;
                            system.particles[i].vy += dvy * blend;
                            system.particles[j].vx -= dvx * blend;
                            system.particles[j].vy -= dvy * blend;
                        }

                        if cohesion > 0.0
                            && densities[i] < rest_density
                            && densities[j] < rest_density
                        {
                            let pull = cohesion * (1.0 - distance / h) * sub_dt * 0.1;
                            system.particles[i].vx += nx * pull;
                            system.particles[i].vy += ny * pull;
                            system.particles[j].vx -= nx * pull;
                            system.particles[j].vy -= ny * pull;
                        }
                    }
                }
            }
        }
    }

    fn step_particle_system(&mut self, system: &mut ParticleSystem, dt: f64) {
        let gravity = Vec2::new(
            self.gravity.x * system.gravity_scale,
            self.gravity.y * system.gravity_scale,
        );
        let damping = (1.0 - system.damping * dt).clamp(0.0, 1.0);
        for particle in &mut system.particles {
            particle.vx = (particle.vx + gravity.x * dt) * damping;
            particle.vy = (particle.vy + gravity.y * dt) * damping;
        }
        self.apply_particle_fields(system, dt);

        let h = system.smoothing.max(system.radius * 2.0).max(1e-3);
        let min_distance = system.radius * 2.0;
        let max_speed = system.max_velocity.max(0.0);
        let max_move = (h * 0.5).max(system.radius * 0.5);
        let speed_cap = if max_speed > 0.0 { max_speed } else { 4000.0 };
        let mut substeps = ((speed_cap * dt) / max_move).ceil() as usize;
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

        for _ in 0..substeps {
            let mut sweep_impulses = Vec::new();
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

            if system.kind == ParticleKind::Fluid {
                Self::step_fluid_pairs(system, sub_dt, &grid, h, inv_h);
            } else {
                Self::step_powder_pairs(system, dt, &grid, h, inv_h, min_distance);
            }

            if system.collision {
                for (id, ix, iy, px, py) in sweep_impulses {
                    self.apply_impulse_at(id, ix, iy, px, py);
                }
                let mut impulses = Vec::new();
                for index in 0..system.particles.len() {
                    self.resolve_particle_body(system, index, &mut impulses);
                }
                for (id, ix, iy, px, py) in impulses {
                    self.apply_impulse_at(id, ix, iy, px, py);
                }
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
                            let coupling = system.coupling.clamp(0.0, 4.0);
                            if inv_body_mass > 0.0 {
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
                                    if inv_body_mass > 0.0 {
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

    fn resolve_particle_body(
        &mut self,
        system: &mut ParticleSystem,
        index: usize,
        impulses: &mut Vec<(usize, f64, f64, f64, f64)>,
    ) {
        let Some(particle) = system.particles.get(index).copied() else {
            return;
        };
        if !particle.x.is_finite() || !particle.y.is_finite() {
            return;
        }
        let query_radius = (system.radius * 2.0 + 1.0).max(1.0);
        let ids = self.query_circle(
            Vec2::new(particle.x, particle.y),
            query_radius,
            system.category,
            system.mask,
        );
        for id in ids {
            let Some((nx, ny, penetration, contact_x, contact_y)) =
                self.particle_body_contact(id, particle.x, particle.y, system.radius)
            else {
                continue;
            };
            let Some(body) = self.body(id) else {
                continue;
            };
            if body.sensor {
                continue;
            }
            let correct = penetration.min(system.radius * 2.0 + 0.5);
            if correct > 0.0
                && let Some(particle) = system.particles.get_mut(index)
            {
                particle.x += nx * correct;
                particle.y += ny * correct;
            }
            let dynamic = body.kind == BodyType::Dynamic;
            let inv_body_mass = if dynamic { body.inv_mass } else { 0.0 };
            let inv_body_inertia = if dynamic { body.inv_inertia } else { 0.0 };
            let body_vx = body.vx - body.omega * (contact_y - body.y);
            let body_vy = body.vy + body.omega * (contact_x - body.x);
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
            let rx = contact_x - body.x;
            let ry = contact_y - body.y;
            let rn = rx * ny - ry * nx;
            let denominator = inv_mass + inv_body_mass + rn * rn * inv_body_inertia;
            if denominator <= 1e-12 {
                continue;
            }
            let restitution = system.restitution.clamp(0.0, 1.0);
            let normal_impulse = -(1.0 + restitution) * normal_speed / denominator;
            if let Some(particle) = system.particles.get_mut(index) {
                particle.vx += normal_impulse * inv_mass * nx;
                particle.vy += normal_impulse * inv_mass * ny;
            }
            let coupling = system.coupling.clamp(0.0, 4.0);
            if inv_body_mass > 0.0 {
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
                    if inv_body_mass > 0.0 {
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

    fn particle_body_contact(
        &self,
        id: usize,
        x: f64,
        y: f64,
        radius: f64,
    ) -> Option<(f64, f64, f64, f64, f64)> {
        let handles = self.collider_handles.get(&id)?;
        let mut best: Option<(f64, f64, f64, f64, f64)> = None;
        for handle in handles {
            let Some(collider) = self.colliders.get(*handle) else {
                continue;
            };
            let point = Vec2::new(x, y);
            let projection =
                collider
                    .shape()
                    .project_point(collider.position(), vector(point), true);
            let px = projection.point.x as f64;
            let py = projection.point.y as f64;
            let dx = x - px;
            let dy = y - py;
            let distance = (dx * dx + dy * dy).sqrt();
            let (nx, ny, penetration) = if projection.is_inside {
                if distance > 1e-9 {
                    (-dx / distance, -dy / distance, radius + distance)
                } else {
                    let center = collider.position().translation;
                    let cx = x - center.x as f64;
                    let cy = y - center.y as f64;
                    let len = (cx * cx + cy * cy).sqrt();
                    if len <= 1e-9 {
                        (0.0, -1.0, radius)
                    } else {
                        (cx / len, cy / len, radius)
                    }
                }
            } else if distance <= radius && distance > 1e-9 {
                (dx / distance, dy / distance, radius - distance)
            } else {
                continue;
            };
            if penetration <= 0.0 {
                continue;
            }
            match best {
                Some((_, _, best_penetration, _, _)) if best_penetration >= penetration => {}
                _ => best = Some((nx, ny, penetration, px, py)),
            }
        }
        best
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
}
