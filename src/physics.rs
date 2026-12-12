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
    pub radius: f64,
    pub half_w: f64,
    pub half_h: f64,
    pub verts: [Vec2; 3],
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
            radius: 1.0,
            half_w: 1.0,
            half_h: 1.0,
            verts: [Vec2::new(0.0, 0.0); 3],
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
    pub penetration: f64,
    pub impulse: f64,
    pub tangent_impulse: f64,
    pub bias: f64,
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
            penetration: 0.0,
            impulse: 0.0,
            tangent_impulse: 0.0,
            bias: 0.0,
            sensor: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FieldKind {
    #[default]
    Magnet,
    Vortex,
    Wind,
    Drag,
    Buoyancy,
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

const ITERATIONS: usize = 6;
const SLOP: f64 = 0.01;
const CORRECTION: f64 = 0.8;
const SPEED_LIMIT: f64 = 1_000_000.0;
const ANGULAR_LIMIT: f64 = 12.566370614359173;
const REST_THRESHOLD: f64 = 1.0;

pub struct World {
    pub bodies: Vec<Body>,
    pub joints: Vec<Joint>,
    pub contacts: Vec<Contact>,
    pub fields: Vec<Field>,
    pub gravity: Vec2,
    pub sleep_enabled: bool,
}

impl Default for World {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            joints: Vec::new(),
            contacts: Vec::new(),
            fields: Vec::new(),
            gravity: Vec2::new(0.0, 0.0),
            sleep_enabled: false,
        }
    }
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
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

fn body_bounds(body: &Body) -> (f64, f64, f64, f64) {
    if body.shape == ShapeKind::Circle {
        return (
            body.x - body.radius,
            body.y - body.radius,
            body.x + body.radius,
            body.y + body.radius,
        );
    }
    let (verts, count) = body_vertices(body);
    let mut min_x = verts[0].x;
    let mut min_y = verts[0].y;
    let mut max_x = verts[0].x;
    let mut max_y = verts[0].y;
    for point in verts.iter().take(count).skip(1) {
        min_x = min_x.min(point.x);
        min_y = min_y.min(point.y);
        max_x = max_x.max(point.x);
        max_y = max_y.max(point.y);
    }
    (min_x, min_y, max_x, max_y)
}

pub fn shape_area(body: &Body) -> f64 {
    if body.shape == ShapeKind::Circle {
        return std::f64::consts::PI * body.radius * body.radius;
    }
    if body.shape == ShapeKind::Box {
        return body.half_w * 2.0 * body.half_h * 2.0;
    }
    cross(
        Vec2::new(
            body.verts[1].x - body.verts[0].x,
            body.verts[1].y - body.verts[0].y,
        ),
        Vec2::new(
            body.verts[2].x - body.verts[0].x,
            body.verts[2].y - body.verts[0].y,
        ),
    )
    .abs()
        * 0.5
}

fn closest_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = Vec2::new(b.x - a.x, b.y - a.y);
    let len2 = dot(ab, ab);
    if len2 <= 1e-12 {
        return a;
    }
    let mut t = dot(Vec2::new(p.x - a.x, p.y - a.y), ab) / len2;
    t = t.clamp(0.0, 1.0);
    Vec2::new(a.x + ab.x * t, a.y + ab.y * t)
}

fn point_in_poly(p: Vec2, verts: &[Vec2], count: usize) -> bool {
    let mut inside = false;
    for i in 0..count {
        let a = verts[i];
        let b = verts[(i + 1) % count];
        if ((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) {
            inside = !inside;
        }
    }
    inside
}

fn poly_support(verts: &[Vec2], count: usize, dir: Vec2) -> Vec2 {
    let mut best = verts[0];
    let mut best_dot = dot(best, dir);
    for point in verts.iter().take(count).skip(1) {
        let value = dot(*point, dir);
        if value > best_dot {
            best_dot = value;
            best = *point;
        }
    }
    best
}

fn collide_circles(a: &Body, b: &Body, out: &mut Contact) -> bool {
    let delta = Vec2::new(b.x - a.x, b.y - a.y);
    let dist = length(delta);
    let radius = a.radius + b.radius;
    if dist >= radius {
        return false;
    }
    let normal = normalize(delta).unwrap_or(Vec2::new(1.0, 0.0));
    let penetration = radius - dist;
    out.nx = normal.x;
    out.ny = normal.y;
    out.px = a.x + normal.x * (a.radius - penetration * 0.5);
    out.py = a.y + normal.y * (a.radius - penetration * 0.5);
    out.penetration = penetration;
    true
}

fn collide_polys(a: &Body, b: &Body, out: &mut Contact) -> bool {
    let (av, an) = body_vertices(a);
    let (bv, bn) = body_vertices(b);
    let mut best = f64::INFINITY;
    let mut best_axis = Vec2::new(0.0, 0.0);
    for i in 0..an + bn {
        let (verts, count, j) = if i < an {
            (&av, an, i)
        } else {
            (&bv, bn, i - an)
        };
        let edge = Vec2::new(
            verts[(j + 1) % count].x - verts[j].x,
            verts[(j + 1) % count].y - verts[j].y,
        );
        let axis = match normalize(Vec2::new(-edge.y, edge.x)) {
            Some(axis) => axis,
            None => continue,
        };
        let mut min_a = dot(av[0], axis);
        let mut max_a = min_a;
        let mut min_b = dot(bv[0], axis);
        let mut max_b = min_b;
        for point in av.iter().take(an).skip(1) {
            let value = dot(*point, axis);
            min_a = min_a.min(value);
            max_a = max_a.max(value);
        }
        for point in bv.iter().take(bn).skip(1) {
            let value = dot(*point, axis);
            min_b = min_b.min(value);
            max_b = max_b.max(value);
        }
        let overlap = max_a.min(max_b) - min_a.max(min_b);
        if overlap <= 0.0 {
            return false;
        }
        if overlap < best {
            best = overlap;
            let centers = Vec2::new(b.x - a.x, b.y - a.y);
            best_axis = if dot(centers, axis) < 0.0 {
                Vec2::new(-axis.x, -axis.y)
            } else {
                axis
            };
        }
    }
    let best = match normalize(best_axis) {
        Some(axis) if best.is_finite() => axis,
        _ => return false,
    };
    let tangent = Vec2::new(-best.y, best.x);
    let ca = Vec2::new(a.x, a.y);
    let cb = Vec2::new(b.x, b.y);
    let pa = poly_support(&av, an, best);
    let pb = poly_support(&bv, bn, Vec2::new(-best.x, -best.y));
    let npos = (dot(pa, best) + dot(pb, best)) * 0.5;
    let mut tpos = (dot(ca, tangent) + dot(cb, tangent)) * 0.5;
    let mut amin = dot(av[0], tangent);
    let mut amax = amin;
    let mut bmin = dot(bv[0], tangent);
    let mut bmax = bmin;
    for point in av.iter().take(an).skip(1) {
        let value = dot(*point, tangent);
        amin = amin.min(value);
        amax = amax.max(value);
    }
    for point in bv.iter().take(bn).skip(1) {
        let value = dot(*point, tangent);
        bmin = bmin.min(value);
        bmax = bmax.max(value);
    }
    let lo = amin.max(bmin);
    let hi = amax.min(bmax);
    if tpos < lo {
        tpos = lo;
    }
    if tpos > hi {
        tpos = hi;
    }
    out.nx = best.x;
    out.ny = best.y;
    out.px = best.x * npos + tangent.x * tpos;
    out.py = best.y * npos + tangent.y * tpos;
    out.penetration = overlap_value(&av, an, &bv, bn);
    true
}

fn overlap_value(av: &[Vec2], an: usize, bv: &[Vec2], bn: usize) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..an + bn {
        let (verts, count, j) = if i < an {
            (av, an, i)
        } else {
            (bv, bn, i - an)
        };
        let edge = Vec2::new(
            verts[(j + 1) % count].x - verts[j].x,
            verts[(j + 1) % count].y - verts[j].y,
        );
        let axis = match normalize(Vec2::new(-edge.y, edge.x)) {
            Some(axis) => axis,
            None => continue,
        };
        let mut min_a = dot(av[0], axis);
        let mut max_a = min_a;
        let mut min_b = dot(bv[0], axis);
        let mut max_b = min_b;
        for point in av.iter().take(an).skip(1) {
            let value = dot(*point, axis);
            min_a = min_a.min(value);
            max_a = max_a.max(value);
        }
        for point in bv.iter().take(bn).skip(1) {
            let value = dot(*point, axis);
            min_b = min_b.min(value);
            max_b = max_b.max(value);
        }
        best = best.min(max_a.min(max_b) - min_a.max(min_b));
    }
    best
}

fn collide_circle_poly(circle: &Body, poly: &Body, out: &mut Contact) -> bool {
    let (verts, count) = body_vertices(poly);
    let center = Vec2::new(circle.x, circle.y);
    let mut closest = closest_on_segment(center, verts[0], verts[1]);
    let mut best = f64::INFINITY;
    for i in 0..count {
        let point = closest_on_segment(center, verts[i], verts[(i + 1) % count]);
        let d = Vec2::new(point.x - center.x, point.y - center.y);
        let value = dot(d, d);
        if value < best {
            best = value;
            closest = point;
        }
    }
    let dist = best.sqrt();
    let inside = point_in_poly(center, &verts, count);
    let delta = if !inside {
        if dist >= circle.radius {
            return false;
        }
        out.penetration = circle.radius - dist;
        Vec2::new(closest.x - center.x, closest.y - center.y)
    } else {
        out.penetration = circle.radius + dist;
        Vec2::new(center.x - closest.x, center.y - closest.y)
    };
    let normal = normalize(delta).unwrap_or(Vec2::new(1.0, 0.0));
    out.nx = normal.x;
    out.ny = normal.y;
    out.px = closest.x;
    out.py = closest.y;
    true
}

fn collide_pair(a: &Body, b: &Body) -> Option<Contact> {
    let mut out = Contact {
        a: a.id,
        b: b.id,
        sensor: a.sensor || b.sensor,
        ..Contact::default()
    };
    let result = match (a.shape, b.shape) {
        (ShapeKind::Circle, ShapeKind::Circle) => collide_circles(a, b, &mut out),
        (ShapeKind::Circle, ShapeKind::Box | ShapeKind::Triangle) => {
            collide_circle_poly(a, b, &mut out)
        }
        (ShapeKind::Box | ShapeKind::Triangle, ShapeKind::Circle) => {
            let result = collide_circle_poly(b, a, &mut out);
            out.nx = -out.nx;
            out.ny = -out.ny;
            result
        }
        _ => collide_polys(a, b, &mut out),
    };
    if result { Some(out) } else { None }
}

fn can_collide(a: &Body, b: &Body) -> bool {
    if !a.sensor && !b.sensor && a.inv_mass == 0.0 && b.inv_mass == 0.0 {
        return false;
    }
    (a.category & b.mask) != 0 && (b.category & a.mask) != 0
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

fn apply_impulse(body: &mut Body, impulse: Vec2, r: Vec2) {
    body.vx += impulse.x * body.inv_mass;
    body.vy += impulse.y * body.inv_mass;
    body.omega += cross(r, impulse) * body.inv_inertia;
}

fn relative_velocity(a: &Body, b: &Body, ra: Vec2, rb: Vec2) -> Vec2 {
    Vec2::new(
        b.vx - b.omega * rb.y - a.vx + a.omega * ra.y,
        b.vy + b.omega * rb.x - a.vy - a.omega * ra.x,
    )
}

fn prepare_contact(bodies: &[Body], contact: &mut Contact) {
    contact.impulse = 0.0;
    contact.tangent_impulse = 0.0;
    contact.bias = 0.0;
    let (Some(ai), Some(bi)) = (
        index_by_id(bodies, contact.a),
        index_by_id(bodies, contact.b),
    ) else {
        return;
    };
    if contact.sensor {
        return;
    }
    let a = &bodies[ai];
    let b = &bodies[bi];
    let n = Vec2::new(contact.nx, contact.ny);
    let ra = Vec2::new(contact.px - a.x, contact.py - a.y);
    let rb = Vec2::new(contact.px - b.x, contact.py - b.y);
    let rv = relative_velocity(a, b, ra, rb);
    let vel = dot(rv, n);
    let restitution = a.restitution.max(b.restitution);
    if vel < -REST_THRESHOLD {
        contact.bias = -restitution * vel;
    }
}

fn solve_contact(bodies: &mut [Body], contact: &mut Contact) {
    let (Some(ai), Some(bi)) = (
        index_by_id(bodies, contact.a),
        index_by_id(bodies, contact.b),
    ) else {
        return;
    };
    if contact.sensor || ai == bi {
        return;
    }
    let inv_mass = bodies[ai].inv_mass + bodies[bi].inv_mass;
    if inv_mass <= 0.0 {
        return;
    }
    let (a, b) = if ai < bi {
        (&bodies[ai], &bodies[bi])
    } else {
        (&bodies[bi], &bodies[ai])
    };
    let n = Vec2::new(contact.nx, contact.ny);
    let ra = Vec2::new(contact.px - a.x, contact.py - a.y);
    let rb = Vec2::new(contact.px - b.x, contact.py - b.y);
    let mut rv = relative_velocity(a, b, ra, rb);
    let mut ra_cross_n = cross(ra, n);
    let mut rb_cross_n = cross(rb, n);
    let mut denom = inv_mass
        + ra_cross_n * ra_cross_n * a.inv_inertia
        + rb_cross_n * rb_cross_n * b.inv_inertia;
    if denom <= 0.0 {
        return;
    }
    let vel = dot(rv, n);
    let mut impulse = contact.impulse + (-vel + contact.bias) / denom;
    impulse = impulse.max(0.0);
    let delta_impulse = impulse - contact.impulse;
    contact.impulse = impulse;
    apply_impulse(
        &mut bodies[ai],
        Vec2::new(-n.x * delta_impulse, -n.y * delta_impulse),
        if ai < bi { ra } else { rb },
    );
    apply_impulse(
        &mut bodies[bi],
        Vec2::new(n.x * delta_impulse, n.y * delta_impulse),
        if ai < bi { rb } else { ra },
    );

    let (a, b) = if ai < bi {
        (&bodies[ai], &bodies[bi])
    } else {
        (&bodies[bi], &bodies[ai])
    };
    rv = relative_velocity(a, b, ra, rb);
    let tangent = match normalize(Vec2::new(rv.x - n.x * dot(rv, n), rv.y - n.y * dot(rv, n))) {
        Some(tangent) => tangent,
        None => return,
    };
    ra_cross_n = cross(ra, tangent);
    rb_cross_n = cross(rb, tangent);
    denom = inv_mass
        + ra_cross_n * ra_cross_n * a.inv_inertia
        + rb_cross_n * rb_cross_n * b.inv_inertia;
    if denom <= 0.0 {
        return;
    }
    let mut tangent_impulse = contact.tangent_impulse - dot(rv, tangent) / denom;
    let mu = (a.friction * b.friction).sqrt();
    let limit = mu * contact.impulse;
    tangent_impulse = tangent_impulse.clamp(-limit, limit);
    let delta_tangent = tangent_impulse - contact.tangent_impulse;
    contact.tangent_impulse = tangent_impulse;
    apply_impulse(
        &mut bodies[ai],
        Vec2::new(-tangent.x * delta_tangent, -tangent.y * delta_tangent),
        if ai < bi { ra } else { rb },
    );
    apply_impulse(
        &mut bodies[bi],
        Vec2::new(tangent.x * delta_tangent, tangent.y * delta_tangent),
        if ai < bi { rb } else { ra },
    );
}

fn correct_contacts(bodies: &mut [Body], contacts: &[Contact], start: usize) {
    for contact in contacts.iter().skip(start) {
        let (Some(ai), Some(bi)) = (
            index_by_id(bodies, contact.a),
            index_by_id(bodies, contact.b),
        ) else {
            continue;
        };
        if contact.sensor || ai == bi {
            continue;
        }
        let inv_mass = bodies[ai].inv_mass + bodies[bi].inv_mass;
        if inv_mass <= 0.0 {
            continue;
        }
        let separation = contact.penetration - SLOP;
        if separation <= 0.0 {
            continue;
        }
        let correction = separation * CORRECTION / inv_mass;
        let n = Vec2::new(contact.nx, contact.ny);
        bodies[ai].x -= n.x * correction * bodies[ai].inv_mass;
        bodies[ai].y -= n.y * correction * bodies[ai].inv_mass;
        bodies[bi].x += n.x * correction * bodies[bi].inv_mass;
        bodies[bi].y += n.y * correction * bodies[bi].inv_mass;
    }
}

fn local_to_world(body: &Body, local: Vec2) -> Vec2 {
    let c = body.angle.cos();
    let s = body.angle.sin();
    let r = rotate(local, c, s);
    Vec2::new(body.x + r.x, body.y + r.y)
}

pub fn wake_body(body: &mut Body) {
    body.sleeping = false;
    body.sleep_time = 0.0;
}

fn solve_joint(bodies: &mut [Body], joint: &Joint) {
    let (Some(ai), Some(bi)) = (index_by_id(bodies, joint.a), index_by_id(bodies, joint.b)) else {
        return;
    };
    if ai == bi || joint.kind == JointKind::Motor {
        return;
    }
    if matches!(joint.kind, JointKind::Pin | JointKind::Weld) {
        let wa = local_to_world(&bodies[ai], joint.local_a);
        let wb = local_to_world(&bodies[bi], joint.local_b);
        let correction = Vec2::new(
            (wb.x - wa.x) * joint.stiffness,
            (wb.y - wa.y) * joint.stiffness,
        );
        let inv_mass = bodies[ai].inv_mass + bodies[bi].inv_mass;
        if inv_mass <= 0.0 {
            return;
        }
        bodies[ai].x += correction.x * bodies[ai].inv_mass / inv_mass;
        bodies[ai].y += correction.y * bodies[ai].inv_mass / inv_mass;
        bodies[bi].x -= correction.x * bodies[bi].inv_mass / inv_mass;
        bodies[bi].y -= correction.y * bodies[bi].inv_mass / inv_mass;
        let inv_inertia = bodies[ai].inv_inertia + bodies[bi].inv_inertia;
        if inv_inertia > 0.0 {
            let la = cross(joint.local_a, correction);
            let lb = cross(joint.local_b, correction);
            bodies[ai].angle += la * bodies[ai].inv_inertia / inv_inertia;
            bodies[bi].angle -= lb * bodies[bi].inv_inertia / inv_inertia;
        }
        let damping = joint.damping.clamp(0.0, 1.0);
        if damping > 0.0 {
            let (a, b) = if ai < bi {
                (&bodies[ai], &bodies[bi])
            } else {
                (&bodies[bi], &bodies[ai])
            };
            let rel = Vec2::new(
                b.vx - b.omega * (wb.y - b.y) - a.vx + a.omega * (wa.y - a.y),
                b.vy + b.omega * (wb.x - b.x) - a.vy - a.omega * (wa.x - a.x),
            );
            let inv_a = bodies[ai].inv_mass;
            let inv_b = bodies[bi].inv_mass;
            bodies[ai].vx += rel.x * damping * inv_a / inv_mass;
            bodies[ai].vy += rel.y * damping * inv_a / inv_mass;
            bodies[bi].vx -= rel.x * damping * inv_b / inv_mass;
            bodies[bi].vy -= rel.y * damping * inv_b / inv_mass;
        }
        if joint.kind == JointKind::Weld {
            let inv_inertia = bodies[ai].inv_inertia + bodies[bi].inv_inertia;
            if inv_inertia > 0.0 {
                let diff = (bodies[bi].angle - bodies[ai].angle) - joint.rest_angle;
                let correction = diff * joint.stiffness;
                bodies[ai].angle += correction * bodies[ai].inv_inertia / inv_inertia;
                bodies[bi].angle -= correction * bodies[bi].inv_inertia / inv_inertia;
                let damping = joint.damping.clamp(0.0, 1.0);
                let rel = (bodies[bi].omega - bodies[ai].omega) * damping;
                bodies[ai].omega += rel * bodies[ai].inv_inertia / inv_inertia;
                bodies[bi].omega -= rel * bodies[bi].inv_inertia / inv_inertia;
            }
        }
        return;
    }

    let pa = Vec2::new(bodies[ai].x, bodies[ai].y);
    let pb = Vec2::new(bodies[bi].x, bodies[bi].y);
    let delta = Vec2::new(pb.x - pa.x, pb.y - pa.y);
    let dist = length(delta);
    let normal = normalize(delta).unwrap_or(Vec2::new(1.0, 0.0));
    let diff = dist - joint.rest;
    if joint.kind == JointKind::Rope && diff <= 0.0 {
        return;
    }
    let rel = Vec2::new(bodies[bi].vx - bodies[ai].vx, bodies[bi].vy - bodies[ai].vy);
    if joint.kind == JointKind::Spring {
        let force = joint.stiffness * diff + joint.damping * dot(rel, normal);
        bodies[ai].fx += force * normal.x;
        bodies[ai].fy += force * normal.y;
        bodies[bi].fx -= force * normal.x;
        bodies[bi].fy -= force * normal.y;
        return;
    }
    let inv_mass = bodies[ai].inv_mass + bodies[bi].inv_mass;
    if inv_mass <= 0.0 {
        return;
    }
    let correction = diff * joint.stiffness / inv_mass;
    bodies[ai].x += normal.x * correction * bodies[ai].inv_mass;
    bodies[ai].y += normal.y * correction * bodies[ai].inv_mass;
    bodies[bi].x -= normal.x * correction * bodies[bi].inv_mass;
    bodies[bi].y -= normal.y * correction * bodies[bi].inv_mass;
    let force = dot(rel, normal) * joint.damping / inv_mass;
    bodies[ai].vx += normal.x * force * bodies[ai].inv_mass;
    bodies[ai].vy += normal.y * force * bodies[ai].inv_mass;
    bodies[bi].vx -= normal.x * force * bodies[bi].inv_mass;
    bodies[bi].vy -= normal.y * force * bodies[bi].inv_mass;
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

fn wake_joint_pairs(bodies: &mut [Body], joints: &[Joint]) {
    for joint in joints.iter().filter(|joint| joint.used) {
        let (Some(ai), Some(bi)) = (index_by_id(bodies, joint.a), index_by_id(bodies, joint.b))
        else {
            continue;
        };
        let a_awake = bodies[ai].inv_mass > 0.0 && !bodies[ai].sleeping;
        let b_awake = bodies[bi].inv_mass > 0.0 && !bodies[bi].sleeping;
        if a_awake && bodies[bi].sleeping {
            wake_body(&mut bodies[bi]);
        }
        if b_awake && bodies[ai].sleeping {
            wake_body(&mut bodies[ai]);
        }
    }
}

fn field_ratio(field: &Field, body: &Body) -> Option<f64> {
    let dx = body.x - field.x;
    let dy = body.y - field.y;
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
        ShapeKind::Triangle => None,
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

fn apply_field_forces(fields: &[Field], bodies: &mut [Body], gravity: Vec2) {
    for field in fields.iter().filter(|field| field.used && field.enabled) {
        for body in bodies
            .iter_mut()
            .filter(|body| body.used && body.inv_mass > 0.0)
        {
            if (body.category & field.mask) == 0 || (field.category & body.mask) == 0 {
                continue;
            }
            let Some(ratio) = field_ratio(field, body) else {
                continue;
            };
            let scale = field.strength * falloff_value(field.falloff, ratio);
            if scale == 0.0 || !scale.is_finite() {
                continue;
            }
            let mut force = match field.kind {
                FieldKind::Magnet => {
                    let dx = field.x - body.x;
                    let dy = field.y - body.y;
                    let distance = (dx * dx + dy * dy).sqrt();
                    if distance <= 1e-9 {
                        continue;
                    }
                    Vec2::new(dx / distance * scale, dy / distance * scale)
                }
                FieldKind::Vortex => {
                    let dx = body.x - field.x;
                    let dy = body.y - field.y;
                    let distance = (dx * dx + dy * dy).sqrt();
                    if distance <= 1e-9 {
                        continue;
                    }
                    Vec2::new(-dy / distance * scale, dx / distance * scale)
                }
                FieldKind::Wind => {
                    Vec2::new(field.direction.cos() * scale, field.direction.sin() * scale)
                }
                FieldKind::Drag => Vec2::new(-body.vx * scale, -body.vy * scale),
                FieldKind::Buoyancy => Vec2::new(-gravity.x * scale, -gravity.y * scale),
            };
            if field.max_force > 0.0 {
                let magnitude = (force.x * force.x + force.y * force.y).sqrt();
                if magnitude > field.max_force && magnitude > 0.0 {
                    let factor = field.max_force / magnitude;
                    force.x *= factor;
                    force.y *= factor;
                }
            }
            if force.x * force.x + force.y * force.y > 1e-18 {
                body.fx += force.x;
                body.fy += force.y;
                wake_body(body);
            }
        }
    }
}

fn update_sleep(bodies: &mut [Body], dt: f64, enabled: bool) {
    for body in bodies
        .iter_mut()
        .filter(|body| body.used && body.inv_mass > 0.0)
    {
        if !enabled || !body.can_sleep {
            body.sleeping = false;
            body.sleep_time = 0.0;
            continue;
        }
        if body.sleeping {
            continue;
        }
        let linear = body.vx * body.vx + body.vy * body.vy;
        let angular = body.omega * body.omega;
        if linear <= 4.0 && angular <= 0.0025 {
            body.sleep_time += dt;
            if body.sleep_time >= 0.5 {
                body.sleeping = true;
                body.vx = 0.0;
                body.vy = 0.0;
                body.omega = 0.0;
            }
        } else {
            body.sleep_time = 0.0;
        }
    }
}

fn clamp_body(body: &mut Body) {
    if !body.x.is_finite() || !body.y.is_finite() {
        body.x = 0.0;
        body.y = 0.0;
        body.vx = 0.0;
        body.vy = 0.0;
        body.omega = 0.0;
    }
    if !body.vx.is_finite() {
        body.vx = 0.0;
    }
    if !body.vy.is_finite() {
        body.vy = 0.0;
    }
    if !body.omega.is_finite() {
        body.omega = 0.0;
    }
    if !body.angle.is_finite() {
        body.angle = 0.0;
    }
    body.vx = body.vx.clamp(-SPEED_LIMIT, SPEED_LIMIT);
    body.vy = body.vy.clamp(-SPEED_LIMIT, SPEED_LIMIT);
    body.omega = body.omega.clamp(-ANGULAR_LIMIT, ANGULAR_LIMIT);
}

fn integrate(bodies: &mut [Body], gravity: Vec2, dt: f64) {
    for body in bodies
        .iter_mut()
        .filter(|body| body.used && body.inv_mass > 0.0 && !body.sleeping)
    {
        body.vx += (gravity.x * body.gravity_scale + body.fx * body.inv_mass) * dt;
        body.vy += (gravity.y * body.gravity_scale + body.fy * body.inv_mass) * dt;
        body.omega += body.torque * body.inv_inertia * dt;
        let linear_scale = 1.0 / (1.0 + body.linear_damping * dt);
        let angular_scale = 1.0 / (1.0 + body.angular_damping * dt);
        body.vx *= linear_scale;
        body.vy *= linear_scale;
        body.omega *= angular_scale;
        clamp_body(body);
        body.x += body.vx * dt;
        body.y += body.vy * dt;
        body.angle += body.omega * dt;
        body.fx = 0.0;
        body.fy = 0.0;
        body.torque = 0.0;
    }
}

fn ray_segment(origin: Vec2, dir: Vec2, a: Vec2, b: Vec2) -> Option<(f64, Vec2)> {
    let edge = Vec2::new(b.x - a.x, b.y - a.y);
    let q = Vec2::new(a.x - origin.x, a.y - origin.y);
    let denom = cross(dir, edge);
    if denom.abs() < 1e-12 {
        return None;
    }
    let value = cross(q, edge) / denom;
    let u = cross(q, dir) / denom;
    if value < 0.0 || u < 0.0 || u > 1.0 {
        return None;
    }
    let mut normal = normalize(Vec2::new(-edge.y, edge.x))?;
    if dot(normal, dir) > 0.0 {
        normal = Vec2::new(-normal.x, -normal.y);
    }
    Some((value, normal))
}

#[allow(clippy::too_many_arguments)]
fn raycast_body(
    body: &Body,
    origin: Vec2,
    dir: Vec2,
    ray_length: f64,
    category: u32,
    mask: u32,
    best: &mut f64,
    best_normal: &mut Vec2,
) -> bool {
    if (body.category & mask) == 0 || (category & body.mask) == 0 {
        return false;
    }
    let mut t = f64::INFINITY;
    let mut normal = Vec2::new(0.0, 0.0);
    let mut found = false;
    if body.shape == ShapeKind::Circle {
        let to_center = Vec2::new(origin.x - body.x, origin.y - body.y);
        let b = 2.0 * dot(to_center, dir);
        let c = dot(to_center, to_center) - body.radius * body.radius;
        let disc = b * b - 4.0 * c;
        if disc < 0.0 {
            return false;
        }
        let root = disc.sqrt();
        t = (-b - root) * 0.5;
        if t < 0.0 {
            t = (-b + root) * 0.5;
        }
        if t < 0.0 || t > ray_length {
            return false;
        }
        normal = normalize(Vec2::new(
            origin.x + dir.x * t - body.x,
            origin.y + dir.y * t - body.y,
        ))
        .unwrap_or(Vec2::new(-dir.x, -dir.y));
        found = true;
    } else {
        let (verts, count) = body_vertices(body);
        for i in 0..count {
            if let Some((value, candidate)) =
                ray_segment(origin, dir, verts[i], verts[(i + 1) % count])
                && (0.0..=ray_length).contains(&value)
                && value < t
            {
                t = value;
                normal = candidate;
                found = true;
            }
        }
    }
    if !found || t >= *best {
        return false;
    }
    *best = t;
    *best_normal = normal;
    true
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
        self.fields.clear();
        self.gravity = Vec2::new(0.0, 0.0);
    }

    pub fn wake(&mut self, id: usize) {
        if let Some(body) = self.body_mut(id) {
            wake_body(body);
        }
    }

    pub fn wake_all(&mut self) {
        for body in self.bodies.iter_mut().filter(|body| body.used) {
            wake_body(body);
        }
    }

    pub fn add_body(&mut self, mut body: Body) -> Option<usize> {
        let id = self.bodies.len() + 1;
        body.id = id;
        body.used = true;
        self.bodies.push(body);
        Some(id)
    }

    pub fn remove_body(&mut self, id: usize) -> bool {
        let Some(index) = index_by_id(&self.bodies, id) else {
            return false;
        };
        self.bodies[index] = Body {
            id,
            ..Body::default()
        };
        for joint in self.joints.iter_mut().filter(|joint| joint.used) {
            if joint.a == id || joint.b == id {
                *joint = Joint::default();
            }
        }
        true
    }

    pub fn add_joint(&mut self, mut joint: Joint) -> Option<usize> {
        let id = self.joints.len() + 1;
        joint.id = id;
        joint.used = true;
        self.wake(joint.a);
        self.wake(joint.b);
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
        self.joints[index] = Joint {
            id,
            ..Joint::default()
        };
        true
    }

    pub fn body_count(&self) -> usize {
        self.bodies.iter().filter(|body| body.used).count()
    }

    pub fn joint_count(&self) -> usize {
        self.joints.iter().filter(|joint| joint.used).count()
    }

    pub fn step(&mut self, dt: f64) -> usize {
        if !dt.is_finite() || dt <= 0.0 {
            self.contacts.clear();
            return 0;
        }
        let dt = dt.min(1.0 / 30.0);
        self.contacts.clear();
        if !self.sleep_enabled {
            for body in self.bodies.iter_mut().filter(|body| body.used) {
                body.sleeping = false;
                body.sleep_time = 0.0;
            }
        }
        for _ in 0..2 {
            let h = dt * 0.5;
            wake_joint_pairs(&mut self.bodies, &self.joints);
            apply_joint_motors(&mut self.bodies, &self.joints, h);
            apply_field_forces(&self.fields, &mut self.bodies, self.gravity);
            integrate(&mut self.bodies, self.gravity, h);
            let mut detected = Vec::new();
            let mut wake_ids = Vec::new();
            for i in 0..self.bodies.len() {
                let a = &self.bodies[i];
                if !a.used {
                    continue;
                }
                let (ax0, ay0, ax1, ay1) = body_bounds(a);
                for b in self.bodies.iter().skip(i + 1).filter(|b| b.used) {
                    if a.sleeping && b.sleeping {
                        continue;
                    }
                    if !can_collide(a, b) {
                        continue;
                    }
                    let (bx0, by0, bx1, by1) = body_bounds(b);
                    if ax1 < bx0 || bx1 < ax0 || ay1 < by0 || by1 < ay0 {
                        continue;
                    }
                    if let Some(contact) = collide_pair(a, b) {
                        if a.sleeping {
                            wake_ids.push(a.id);
                        }
                        if b.sleeping {
                            wake_ids.push(b.id);
                        }
                        detected.push(contact);
                    }
                }
            }
            for id in wake_ids {
                self.wake(id);
            }
            let base = self.contacts.len();
            self.contacts.extend(detected);
            for contact in self.contacts.iter_mut().skip(base) {
                prepare_contact(&self.bodies, contact);
            }
            for _ in 0..ITERATIONS {
                for joint in self.joints.iter().filter(|joint| joint.used) {
                    let joint = *joint;
                    solve_joint(&mut self.bodies, &joint);
                }
                for index in base..self.contacts.len() {
                    let mut contact = self.contacts[index];
                    solve_contact(&mut self.bodies, &mut contact);
                    self.contacts[index] = contact;
                }
            }
            correct_contacts(&mut self.bodies, &self.contacts, base);
            for body in self.bodies.iter_mut().filter(|body| body.used) {
                clamp_body(body);
            }
        }
        update_sleep(&mut self.bodies, dt, self.sleep_enabled);
        self.contacts.len()
    }

    pub fn raycast(&self, origin: Vec2, end: Vec2, category: u32, mask: u32) -> Option<RayHit> {
        let delta = Vec2::new(end.x - origin.x, end.y - origin.y);
        let ray_length = length(delta);
        let dir = normalize(delta)?;
        let mut best_t = f64::INFINITY;
        let mut best_normal = Vec2::new(0.0, 0.0);
        let mut hit = None;
        for body in self.bodies.iter().filter(|body| body.used) {
            if raycast_body(
                body,
                origin,
                dir,
                ray_length,
                category,
                mask,
                &mut best_t,
                &mut best_normal,
            ) {
                hit = Some(body.id);
            }
        }
        hit.map(|id| RayHit {
            id,
            x: origin.x + dir.x * best_t,
            y: origin.y + dir.y * best_t,
            nx: best_normal.x,
            ny: best_normal.y,
            t: if ray_length > 0.0 {
                best_t / ray_length
            } else {
                0.0
            },
        })
    }

    pub fn query_circle(&self, center: Vec2, radius: f64, category: u32, mask: u32) -> Vec<usize> {
        if !center.x.is_finite() || !center.y.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Vec::new();
        }
        let query = Body {
            used: true,
            shape: ShapeKind::Circle,
            x: center.x,
            y: center.y,
            radius,
            ..Body::default()
        };
        self.bodies
            .iter()
            .filter(|body| {
                body.used
                    && (body.category & mask) != 0
                    && (category & body.mask) != 0
                    && collide_pair(&query, body).is_some()
            })
            .map(|body| body.id)
            .collect()
    }

    pub fn query_box(
        &self,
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
        let query = Body {
            used: true,
            shape: ShapeKind::Box,
            x: center.x,
            y: center.y,
            angle,
            half_w: width * 0.5,
            half_h: height * 0.5,
            ..Body::default()
        };
        self.bodies
            .iter()
            .filter(|body| {
                body.used
                    && (body.category & mask) != 0
                    && (category & body.mask) != 0
                    && collide_pair(&query, body).is_some()
            })
            .map(|body| body.id)
            .collect()
    }
}
