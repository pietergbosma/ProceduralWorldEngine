use engine_types::{EntityId, TICKS_PER_SECOND, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_BODIES: usize = 512;
pub const MAX_PAIRS: usize = 8192;
const GRAVITY: f64 = 9.81;
const DT: f64 = 1.0 / TICKS_PER_SECOND as f64;
const MAX_SPEED: f64 = 1000.0;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Collider {
    Sphere {
        radius: f64,
    },
    Box {
        half_extents: Vec3,
    },
    /// Vertical segment of half_height, swept by a sphere of radius.
    Capsule {
        radius: f64,
        half_height: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyKind {
    Static,
    Dynamic,
    Character,
    Vehicle,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodySpec {
    pub kind: BodyKind,
    pub collider: Collider,
    pub mass: f64,
    pub trigger: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct VehicleInput {
    pub throttle: f64,
    pub steering: f64,
    pub brake: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Body {
    pub id: EntityId,
    pub spec: BodySpec,
    pub position: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub yaw: f64,
    pub movement: Vec3,
    pub vehicle_input: VehicleInput,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactKind {
    Collision,
    Trigger,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ContactEvent {
    pub a: EntityId,
    pub b: EntityId,
    pub kind: ContactKind,
    pub started: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RayHit {
    pub entity: EntityId,
    pub distance: f64,
    pub point: Vec3,
    pub normal: Vec3,
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    v(a.x + b.x, a.y + b.y, a.z + b.z)
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    v(a.x - b.x, a.y - b.y, a.z - b.z)
}
fn mul(a: Vec3, k: f64) -> Vec3 {
    v(a.x * k, a.y * k, a.z * k)
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}
fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: Vec3) -> Vec3 {
    let n = norm(a);
    if n > 1e-12 {
        mul(a, 1.0 / n)
    } else {
        v(1.0, 0.0, 0.0)
    }
}
fn positive(n: f64) -> bool {
    n.is_finite() && (0.001..=1000.0).contains(&n)
}
fn valid_position(p: Vec3) -> bool {
    p.is_finite()
        && p.x.abs() <= 32_000_032.0
        && p.y.abs() <= 1_000_000.0
        && p.z.abs() <= 32_000_032.0
}
impl Collider {
    pub fn validate(self) -> Result<(), String> {
        let valid = match self {
            Self::Sphere { radius } => positive(radius),
            Self::Box { half_extents: h } => positive(h.x) && positive(h.y) && positive(h.z),
            Self::Capsule {
                radius,
                half_height,
            } => positive(radius) && positive(half_height),
        };
        if valid {
            Ok(())
        } else {
            Err("Invalid collider dimensions".into())
        }
    }
    fn extent(self) -> Vec3 {
        match self {
            Self::Sphere { radius: r } => v(r, r, r),
            Self::Box { half_extents } => half_extents,
            Self::Capsule {
                radius: r,
                half_height: h,
            } => v(r, r + h, r),
        }
    }
}
impl BodySpec {
    pub fn validate(self) -> Result<(), String> {
        self.collider.validate()?;
        if !self.mass.is_finite()
            || !(0.001..=1_000_000.0).contains(&self.mass)
            || (self.kind == BodyKind::Character
                && !matches!(self.collider, Collider::Capsule { .. }))
            || (self.kind == BodyKind::Vehicle && !matches!(self.collider, Collider::Box { .. }))
            || (self.trigger && self.kind != BodyKind::Static)
        {
            return Err("Invalid body mass, kind or collider".into());
        }
        Ok(())
    }
}
impl Body {
    fn inverse_mass(&self) -> f64 {
        if self.spec.kind == BodyKind::Static {
            0.0
        } else {
            1.0 / self.spec.mass
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PhysicsWorld {
    bodies: BTreeMap<EntityId, Body>,
    contacts: BTreeSet<(EntityId, EntityId)>,
    pub terrain: bool,
}

impl PhysicsWorld {
    pub fn attach(
        &mut self,
        id: EntityId,
        spec: BodySpec,
        position: Vec3,
        velocity: Vec3,
    ) -> Result<(), String> {
        spec.validate()?;
        if !valid_position(position) || !velocity.is_finite() || norm(velocity) > MAX_SPEED {
            return Err("Invalid body position or velocity".into());
        }
        if !self.bodies.contains_key(&id) && self.bodies.len() >= MAX_BODIES {
            return Err("Body limit exceeded".into());
        }
        self.remove(id);
        self.bodies.insert(
            id,
            Body {
                id,
                spec,
                position,
                velocity,
                grounded: false,
                yaw: 0.0,
                movement: Vec3::default(),
                vehicle_input: VehicleInput::default(),
            },
        );
        Ok(())
    }
    pub fn remove(&mut self, id: EntityId) -> bool {
        self.contacts.retain(|(a, b)| *a != id && *b != id);
        self.bodies.remove(&id).is_some()
    }
    pub fn contains(&self, id: EntityId) -> bool {
        self.bodies.contains_key(&id)
    }
    pub fn is_trigger(&self, id: EntityId) -> bool {
        self.bodies.get(&id).is_some_and(|b| b.spec.trigger)
    }
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.bodies.values()
    }
    pub fn sync(&mut self, id: EntityId, position: Vec3, velocity: Vec3) -> Result<(), String> {
        if !valid_position(position) || !velocity.is_finite() || norm(velocity) > MAX_SPEED {
            return Err("Invalid body position or velocity".into());
        }
        let body = self.bodies.get_mut(&id).ok_or("Unknown body")?;
        body.position = position;
        body.velocity = if body.spec.kind == BodyKind::Static {
            Vec3::default()
        } else {
            velocity
        };
        Ok(())
    }
    pub fn impulse(&mut self, id: EntityId, impulse: Vec3) -> Result<Vec3, String> {
        if !impulse.is_finite() {
            return Err("Invalid impulse".into());
        }
        let body = self.bodies.get_mut(&id).ok_or("Unknown body")?;
        if body.spec.kind != BodyKind::Dynamic {
            return Err("Impulse requires dynamic body".into());
        }
        let velocity = add(body.velocity, mul(impulse, body.inverse_mass()));
        if !velocity.is_finite() || norm(velocity) > MAX_SPEED {
            return Err("Velocity limit exceeded".into());
        }
        body.velocity = velocity;
        Ok(velocity)
    }
    pub fn character_input(&mut self, id: EntityId, movement: Vec3) -> Result<(), String> {
        if !movement.is_finite() || movement.y != 0.0 || norm(movement) > 1.000001 {
            return Err("Invalid character input".into());
        }
        let b = self.bodies.get_mut(&id).ok_or("Unknown body")?;
        if b.spec.kind != BodyKind::Character {
            return Err("Not a character".into());
        }
        b.movement = movement;
        Ok(())
    }
    pub fn vehicle_input(&mut self, id: EntityId, input: VehicleInput) -> Result<(), String> {
        if !input.throttle.is_finite()
            || !input.steering.is_finite()
            || !input.brake.is_finite()
            || input.throttle.abs() > 1.0
            || input.steering.abs() > 1.0
            || !(0.0..=1.0).contains(&input.brake)
        {
            return Err("Invalid vehicle input".into());
        }
        let b = self.bodies.get_mut(&id).ok_or("Unknown body")?;
        if b.spec.kind != BodyKind::Vehicle {
            return Err("Not a vehicle".into());
        }
        b.vehicle_input = input;
        Ok(())
    }

    /// Stage the entire fixed step so a budget or terrain failure leaves state intact.
    pub fn step(
        &mut self,
        height: impl Fn(f64, f64) -> Result<f64, String>,
    ) -> Result<Vec<ContactEvent>, String> {
        let mut next = self.clone();
        let events = next.step_inner(height)?;
        *self = next;
        Ok(events)
    }
    fn step_inner(
        &mut self,
        height: impl Fn(f64, f64) -> Result<f64, String>,
    ) -> Result<Vec<ContactEvent>, String> {
        for b in self.bodies.values_mut() {
            if b.spec.kind == BodyKind::Static {
                continue;
            }
            match b.spec.kind {
                BodyKind::Character => {
                    b.velocity.x = b.movement.x * 5.0;
                    b.velocity.z = b.movement.z * 5.0;
                }
                BodyKind::Vehicle => {
                    let speed = (b.velocity.x * b.velocity.x + b.velocity.z * b.velocity.z).sqrt();
                    b.yaw += b.vehicle_input.steering * speed.min(20.0) * 0.08 * DT;
                    let signed = b.velocity.x * b.yaw.sin() + b.velocity.z * b.yaw.cos();
                    let speed = (signed + b.vehicle_input.throttle * 8.0 * DT).clamp(-25.0, 25.0)
                        * (1.0 - b.vehicle_input.brake * 8.0 * DT).max(0.0);
                    b.velocity.x = b.yaw.sin() * speed;
                    b.velocity.z = b.yaw.cos() * speed;
                }
                _ => {}
            }
            b.velocity.y -= GRAVITY * DT;
            b.position = add(b.position, mul(b.velocity, DT));
            b.grounded = false;
            if !valid_position(b.position) || norm(b.velocity) > MAX_SPEED {
                return Err("Physics bounds exceeded".into());
            }
            if self.terrain && !b.spec.trigger {
                let ground = height(b.position.x, b.position.z)?;
                if !ground.is_finite() {
                    return Err("Invalid terrain height".into());
                }
                let bottom = b.position.y - b.spec.collider.extent().y;
                if bottom <= ground {
                    b.position.y += ground - bottom;
                    b.velocity.y = b.velocity.y.max(0.0);
                    b.grounded = true;
                    if b.spec.kind == BodyKind::Dynamic {
                        b.velocity.x *= 0.9;
                        b.velocity.z *= 0.9;
                        if b.velocity.x.abs() < 0.001 {
                            b.velocity.x = 0.0;
                        }
                        if b.velocity.z.abs() < 0.001 {
                            b.velocity.z = 0.0;
                        }
                    }
                }
            }
        }
        let mut sweep: Vec<_> = self
            .bodies
            .values()
            .map(|b| {
                let e = b.spec.collider.extent();
                (b.id, sub(b.position, e), add(b.position, e))
            })
            .collect();
        sweep.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.0.cmp(&b.0)));
        let mut pairs = Vec::new();
        let mut examined = 0;
        for i in 0..sweep.len() {
            for j in i + 1..sweep.len() {
                if sweep[j].1.x > sweep[i].2.x {
                    break;
                }
                examined += 1;
                if examined > MAX_PAIRS {
                    return Err("Broadphase pair budget exceeded".into());
                }
                let (_, a0, a1) = sweep[i];
                let (_, b0, b1) = sweep[j];
                if a0.y <= b1.y && a1.y >= b0.y && a0.z <= b1.z && a1.z >= b0.z {
                    let (a, b) = (sweep[i].0, sweep[j].0);
                    if self.bodies[&a].inverse_mass() + self.bodies[&b].inverse_mass() > 0.0 {
                        pairs.push(if a < b { (a, b) } else { (b, a) });
                    }
                }
            }
        }
        pairs.sort();
        let mut contacts = BTreeSet::new();
        let mut kinds = BTreeMap::new();
        for (a, b) in pairs {
            let (mut aa, mut bb) = (self.bodies[&a].clone(), self.bodies[&b].clone());
            if let Some((normal, depth)) =
                contact(aa.spec.collider, aa.position, bb.spec.collider, bb.position)
            {
                contacts.insert((a, b));
                let trigger = aa.spec.trigger || bb.spec.trigger;
                kinds.insert(
                    (a, b),
                    if trigger {
                        ContactKind::Trigger
                    } else {
                        ContactKind::Collision
                    },
                );
                if !trigger {
                    let (ia, ib) = (aa.inverse_mass(), bb.inverse_mass());
                    let total = ia + ib;
                    let correction = mul(normal, depth / total);
                    aa.position = sub(aa.position, mul(correction, ia));
                    bb.position = add(bb.position, mul(correction, ib));
                    let relative = dot(sub(bb.velocity, aa.velocity), normal);
                    if relative < 0.0 {
                        let impulse = mul(normal, -relative / total);
                        aa.velocity = sub(aa.velocity, mul(impulse, ia));
                        bb.velocity = add(bb.velocity, mul(impulse, ib));
                    }
                    self.bodies.insert(a, aa);
                    self.bodies.insert(b, bb);
                }
            }
        }
        let mut events = Vec::new();
        for &(a, b) in contacts.difference(&self.contacts) {
            events.push(ContactEvent {
                a,
                b,
                kind: kinds[&(a, b)],
                started: true,
            });
        }
        for &(a, b) in self.contacts.difference(&contacts) {
            let trigger = self.bodies.get(&a).is_some_and(|b| b.spec.trigger)
                || self.bodies.get(&b).is_some_and(|b| b.spec.trigger);
            events.push(ContactEvent {
                a,
                b,
                kind: if trigger {
                    ContactKind::Trigger
                } else {
                    ContactKind::Collision
                },
                started: false,
            });
        }
        self.contacts = contacts;
        if self.bodies.values().any(|b| {
            !valid_position(b.position) || !b.velocity.is_finite() || norm(b.velocity) > MAX_SPEED
        }) {
            return Err("Physics bounds exceeded".into());
        }
        Ok(events)
    }

    pub fn overlap(&self, collider: Collider, position: Vec3) -> Result<Vec<EntityId>, String> {
        collider.validate()?;
        if !valid_position(position) {
            return Err("Invalid query position".into());
        }
        Ok(self
            .bodies
            .values()
            .filter(|b| contact(collider, position, b.spec.collider, b.position).is_some())
            .map(|b| b.id)
            .collect())
    }
    pub fn raycast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f64,
    ) -> Result<Option<RayHit>, String> {
        if !valid_position(origin)
            || !direction.is_finite()
            || !norm(direction).is_finite()
            || norm(direction) < 1e-9
            || !max_distance.is_finite()
            || !(0.0..=100_000.0).contains(&max_distance)
        {
            return Err("Invalid ray".into());
        }
        let direction = unit(direction);
        let mut best: Option<RayHit> = None;
        for b in self.bodies.values() {
            if let Some((distance, normal)) = ray(b.spec.collider, b.position, origin, direction)
                && distance <= max_distance
                && best.is_none_or(|hit| distance < hit.distance)
            {
                best = Some(RayHit {
                    entity: b.id,
                    distance,
                    point: add(origin, mul(direction, distance)),
                    normal,
                });
            }
        }
        Ok(best)
    }
}

fn capsule(c: Collider) -> Option<(f64, f64)> {
    match c {
        Collider::Sphere { radius } => Some((radius, 0.0)),
        Collider::Capsule {
            radius,
            half_height,
        } => Some((radius, half_height)),
        Collider::Box { .. } => None,
    }
}

fn contact(a: Collider, pa: Vec3, b: Collider, pb: Vec3) -> Option<(Vec3, f64)> {
    match (capsule(a), capsule(b)) {
        (Some((ra, ha)), Some((rb, hb))) => {
            let (ay, by) = if pa.y + ha < pb.y - hb {
                (pa.y + ha, pb.y - hb)
            } else if pb.y + hb < pa.y - ha {
                (pa.y - ha, pb.y + hb)
            } else {
                let y =
                    pa.y.clamp((pa.y - ha).max(pb.y - hb), (pa.y + ha).min(pb.y + hb));
                (y, y)
            };
            let delta = v(pb.x - pa.x, by - ay, pb.z - pa.z);
            let distance = norm(delta);
            let depth = ra + rb - distance;
            (depth >= 0.0).then(|| (unit(delta), depth))
        }
        (Some((r, h)), None) => capsule_box(pa, r, h, pb, b.extent()),
        (None, Some((r, h))) => {
            capsule_box(pb, r, h, pa, a.extent()).map(|(n, d)| (mul(n, -1.0), d))
        }
        (None, None) => {
            let (ea, eb) = (a.extent(), b.extent());
            let d = sub(pb, pa);
            let depths = [
                ea.x + eb.x - d.x.abs(),
                ea.y + eb.y - d.y.abs(),
                ea.z + eb.z - d.z.abs(),
            ];
            if depths.iter().any(|d| *d < 0.0) {
                return None;
            }
            let (axis, depth) = depths
                .iter()
                .copied()
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let normal = match axis {
                0 => v(if d.x < 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0),
                1 => v(0.0, if d.y < 0.0 { -1.0 } else { 1.0 }, 0.0),
                _ => v(0.0, 0.0, if d.z < 0.0 { -1.0 } else { 1.0 }),
            };
            Some((normal, depth))
        }
    }
}

fn capsule_box(p: Vec3, r: f64, h: f64, center: Vec3, e: Vec3) -> Option<(Vec3, f64)> {
    let lo = sub(center, e);
    let hi = add(center, e);
    let sy = if p.y + h < lo.y {
        p.y + h
    } else if p.y - h > hi.y {
        p.y - h
    } else {
        p.y.clamp(lo.y.max(p.y - h), hi.y.min(p.y + h))
    };
    let segment = v(p.x, sy, p.z);
    let closest = v(
        p.x.clamp(lo.x, hi.x),
        sy.clamp(lo.y, hi.y),
        p.z.clamp(lo.z, hi.z),
    );
    let delta = sub(closest, segment);
    let distance = norm(delta);
    if distance > r {
        return None;
    }
    if distance > 1e-12 {
        return Some((mul(delta, 1.0 / distance), r - distance));
    }
    // Inside the box, choose the nearest face and push the capsule outward.
    let faces = [
        (segment.x - lo.x, v(1.0, 0.0, 0.0)),
        (hi.x - segment.x, v(-1.0, 0.0, 0.0)),
        (segment.y - lo.y, v(0.0, 1.0, 0.0)),
        (hi.y - segment.y, v(0.0, -1.0, 0.0)),
        (segment.z - lo.z, v(0.0, 0.0, 1.0)),
        (hi.z - segment.z, v(0.0, 0.0, -1.0)),
    ];
    let (depth, normal) = faces
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    Some((normal, r + depth))
}

fn sphere_ray(center: Vec3, r: f64, o: Vec3, d: Vec3) -> Option<f64> {
    let oc = sub(o, center);
    let c = dot(oc, oc) - r * r;
    if c <= 0.0 {
        return Some(0.0);
    }
    let b = dot(oc, d);
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    (t >= 0.0).then_some(t)
}

fn ray(shape: Collider, p: Vec3, o: Vec3, d: Vec3) -> Option<(f64, Vec3)> {
    match shape {
        Collider::Sphere { radius } => {
            let t = sphere_ray(p, radius, o, d)?;
            Some((t, unit(sub(add(o, mul(d, t)), p))))
        }
        Collider::Box { half_extents: e } => {
            let lo = sub(p, e);
            let hi = add(p, e);
            let mut near = 0.0f64;
            let mut far = f64::INFINITY;
            let mut normal = mul(d, -1.0);
            for (origin, dir, min, max, axis) in [
                (o.x, d.x, lo.x, hi.x, v(1.0, 0.0, 0.0)),
                (o.y, d.y, lo.y, hi.y, v(0.0, 1.0, 0.0)),
                (o.z, d.z, lo.z, hi.z, v(0.0, 0.0, 1.0)),
            ] {
                if dir.abs() < 1e-12 {
                    if origin < min || origin > max {
                        return None;
                    }
                } else {
                    let t1 = (min - origin) / dir;
                    let t2 = (max - origin) / dir;
                    let entry = t1.min(t2);
                    let exit = t1.max(t2);
                    if entry > near {
                        near = entry;
                        normal = mul(axis, if dir > 0.0 { -1.0 } else { 1.0 });
                    }
                    far = far.min(exit);
                    if near > far {
                        return None;
                    }
                }
            }
            Some((near, normal))
        }
        Collider::Capsule {
            radius: r,
            half_height: h,
        } => {
            let closest = v(p.x, o.y.clamp(p.y - h, p.y + h), p.z);
            if norm(sub(o, closest)) <= r {
                return Some((0.0, unit(sub(o, closest))));
            }
            let mut candidates = Vec::new();
            for y in [p.y - h, p.y + h] {
                if let Some(t) = sphere_ray(v(p.x, y, p.z), r, o, d) {
                    candidates.push(t);
                }
            }
            let q = sub(o, p);
            let a = d.x * d.x + d.z * d.z;
            let b = q.x * d.x + q.z * d.z;
            let c = q.x * q.x + q.z * q.z - r * r;
            let disc = b * b - a * c;
            if a > 1e-12 && disc >= 0.0 {
                for t in [(-b - disc.sqrt()) / a, (-b + disc.sqrt()) / a] {
                    let y = o.y + d.y * t;
                    if t >= 0.0 && y >= p.y - h && y <= p.y + h {
                        candidates.push(t);
                    }
                }
            }
            let t = candidates.into_iter().min_by(f64::total_cmp)?;
            let hit = add(o, mul(d, t));
            let axis = v(p.x, hit.y.clamp(p.y - h, p.y + h), p.z);
            Some((t, unit(sub(hit, axis))))
        }
    }
}
