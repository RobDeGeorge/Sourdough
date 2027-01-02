//! The many small pieces of a broken thing: staves, boards, shards. They are no bodies to the physics, which took 3 to 10 ms a picture
//! for them. Each falls by a sum of its own: throw, spin, one or two bounces, then it slides, tips over flat and lies, on the ground or
//! aslant over those that lie there already. One ray a picture, along its way, so that it is through nothing; and none once it lies.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::breaking::Stuff;
use super::water::Sea;

const G: f32 = 9.81;
/// Wood on sand and grass.
const RUBS: f32 = 0.55;
/// Steeper than this it does not stay: the share of up in the ground's normal.
const STAYS: f32 = 0.62;
/// It is put on the ground no faster than this, in metres a second: a stave that comes down upright would jump.
const LIFTS: f32 = 3.0;
/// Seconds between two looks at whether there is still something under what lies.
const LOOKS: f32 = 2.0;
/// One end on the ground and the rest over another piece: no steeper than so much a metre.
const LEANS: f32 = 0.45;
/// It leans anew if its face looks elsewhere by more than this, in radians.
const ASKEW: f32 = 0.03;
/// After so many choices it lies down flat: on a slope two that are alike would take turns for ever.
const CHOICES: u8 = 3;

/// The board that a piece is, whichever way it stood in the thing: x along it, y through it, z across.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slab {
    pub turn: Quat,
    pub half: Vec3,
    pub middle: Vec3,
}

impl Slab {
    pub fn round(points: &[Vec3]) -> Self {
        let span = |d: Vec3| points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(d)), hi.max(p.dot(d))));
        let wide = |d: Vec3| {
            let (lo, hi) = span(d);
            hi - lo
        };
        let furthest = |from: Vec3| points.iter().copied().max_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from))).unwrap_or(from);
        let one = furthest(points.first().copied().unwrap_or_default());
        let mut long = (furthest(one) - one).normalize_or(Vec3::X);
        // Which way across `about` it is thinnest: every three degrees, then finer round the best.
        let thinnest = |about: Vec3| {
            let (a, b) = about.any_orthonormal_pair();
            let way = |t: f32| a * t.cos() + b * t.sin();
            let best = |mid: f32, step: f32, many: i32| (-many..=many).map(|i| mid + i as f32 * step).min_by(|s, t| wide(way(*s)).total_cmp(&wide(way(*t)))).unwrap_or(mid);
            let rough = best(0.0, 3f32.to_radians(), 30);
            way(best(rough, 0.2f32.to_radians(), 15))
        };
        let mut thin = thinnest(long);
        // The furthest corners lie across a board, not along it.
        for _ in 0..3 {
            let across = thinnest(thin);
            long = across.cross(thin).normalize_or(long);
            thin = thinnest(long);
        }
        let across = long.cross(thin);
        let [x, y, z] = [long, thin, across].map(span);
        Self {
            turn: Quat::from_mat3(&Mat3::from_cols(long, thin, across)).normalize(),
            half: Vec3::new(x.1 - x.0, y.1 - y.0, z.1 - z.0) * 0.5,
            middle: (long * (x.0 + x.1) + thin * (y.0 + y.1) + across * (z.0 + z.1)) * 0.5,
        }
    }

    /// How far it reaches from its middle that way, standing like this.
    fn reach(&self, stands: Quat, way: Vec3) -> f32 {
        (stands.inverse() * way).abs().dot(self.half)
    }
}

/// Where one lies, or will.
#[derive(Debug, Clone, Copy)]
struct Bed {
    at: Vec3,
    stands: Quat,
    half: Vec3,
    /// It lies already, and not only will.
    rests: bool,
}

impl Bed {
    /// How high its upper side is over the ground, straight along `up` from a place on that, if it is there at all.
    fn top(&self, place: Vec3, up: Vec3) -> Option<f32> {
        let mine = self.stands * Vec3::Y;
        let mine = if mine.dot(up) < 0.0 { -mine } else { mine };
        let steep = mine.dot(up);
        if steep < 0.5 {
            return None;
        }
        let high = (self.half.y - (place - self.at).dot(mine)) / steep;
        let there = self.stands.inverse() * (place + up * high - self.at);
        (there.x.abs() < self.half.x && there.z.abs() < self.half.z).then_some(high)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    Flies { knocks: u8 },
    /// `up` is where its face will look once it lies; `tips` how fast it falls over, in radians a second.
    /// `again`: how often it had to choose anew at the end.
    Settles { up: Vec3, tips: f32, again: u8 },
    Floats,
    Lies { looks: f32 },
}

/// A piece knocked against something, or fell over flat: for whoever lets it be heard (`hearing.rs`).
#[derive(Message, Debug, Clone, Copy)]
pub struct Landed {
    pub at: Vec3,
    pub stuff: Stuff,
    /// A hoop, whatever the thing was made of.
    pub iron: bool,
    /// Half of its slab: long, thick, wide.
    pub half: Vec3,
    /// How fast, in metres a second.
    pub into: f32,
}

/// Slower than this, a knock is not worth telling.
const TELLS: f32 = 0.4;

#[derive(Component, Debug, Clone, Copy)]
pub struct Splinter {
    slab: Slab,
    speed: Vec3,
    spin: Vec3,
    does: Does,
    bounces: f32,
    stuff: Stuff,
    iron: bool,
    /// How fast it knocked against something in this picture.
    knocked: f32,
    /// From its middle to that of the whole thing, until the first picture: that stood above the ground, its lowest board perhaps not.
    inward: Vec3,
}

/// What a ray met: how far off, and which way that faces, towards whoever asks.
type Met = Option<(f32, Vec3)>;

impl Splinter {
    pub fn new(slab: Slab, speed: Vec3, spin: Vec3, (stuff, iron): (Stuff, bool), inward: Vec3) -> Self {
        let wood = stuff == Stuff::Wood && !iron;
        Self { slab, speed, spin, does: Does::Flies { knocks: 0 }, bounces: if wood { 0.3 } else { 0.2 }, stuff, iron, knocked: 0.0, inward }
    }

    fn floats(&self) -> bool {
        self.stuff == Stuff::Wood && !self.iron
    }

    pub fn lies(&self) -> bool {
        matches!(self.does, Does::Lies { .. })
    }

    pub fn speed(&self) -> f32 {
        if self.lies() { 0.0 } else { self.speed.length() }
    }

    fn bed(&self, at: &Transform) -> Option<Bed> {
        let (place, stands) = (at.transform_point(self.slab.middle), at.rotation * self.slab.turn);
        match self.does {
            Does::Lies { .. } => Some(Bed { at: place, stands, half: self.slab.half, rests: true }),
            Does::Settles { up, .. } => {
                let over = flat(stands, up);
                Some(Bed { at: place + self.glides(), stands: over * stands, half: self.slab.half, rests: false })
            }
            _ => None,
        }
    }

    /// How far it will slide yet.
    fn glides(&self) -> Vec3 {
        self.speed * self.speed.length() / (2.0 * RUBS * G)
    }

    /// One picture. `ray` asks what fixed thing is that way within so far, `water` how high it stands there, and `beds` are the others.
    fn moves(&mut self, at: &mut Transform, dt: f32, ray: impl Fn(Vec3, Vec3, f32) -> Met, water: impl Fn(Vec3) -> Option<f32>, beds: impl Fn() -> Vec<Bed>) {
        // In its first picture it may have to come up out of the ground.
        let first = self.inward != Vec3::ZERO;
        let was = at.transform_point(self.slab.middle);
        self.goes(at, dt, &ray, water, beds);
        let now = at.transform_point(self.slab.middle);
        let far = now.distance(was);
        if first || far < 1e-6 {
            return;
        }
        // Whatever it did, its middle went through nothing: what slid into a steep bank was inside it, and fell out below (#464).
        let Some((met, face)) = ray(was, (now - was) / far, far).filter(|(met, _)| *met > 0.0) else { return };
        let mut stops = was + (now - was) * (met / far) + face * self.slab.half.y.clamp(0.004, 0.05);
        let back = stops.distance(was);
        if back > 1e-6 && ray(was, (stops - was) / back, back).is_some_and(|(met, _)| met > 0.0) {
            stops = was;
        }
        at.translation += stops - now;
        self.speed += face * (-self.speed.dot(face)).max(0.0);
        if matches!(self.does, Does::Settles { .. }) && face.y <= STAYS {
            self.does = Does::Flies { knocks: 1 };
        }
    }

    fn goes(&mut self, at: &mut Transform, dt: f32, ray: impl Fn(Vec3, Vec3, f32) -> Met, water: impl Fn(Vec3) -> Option<f32>, beds: impl Fn() -> Vec<Bed>) {
        self.knocked = 0.0;
        let slab = self.slab;
        let mut place = at.transform_point(slab.middle);
        let mut stands = at.rotation * slab.turn;
        let below = |place: Vec3, stands: Quat, spare: f32| {
            let from = place + Vec3::Y * 0.3;
            ray(from, Vec3::NEG_Y, 0.3 + slab.reach(stands, Vec3::Y) + spare).map(|(far, up)| (from - Vec3::Y * far, up))
        };
        let inward = std::mem::take(&mut self.inward);
        if let Some((met, face)) = Some(inward.length()).filter(|far| *far > 0.0).and_then(|far| ray(place + inward, -inward / far, far)) {
            place += inward * (1.0 - met / inward.length()) + face * slab.half.y.clamp(0.004, 0.05);
        }
        match self.does {
            Does::Lies { ref mut looks } => {
                *looks -= dt;
                if *looks > 0.0 {
                    return;
                }
                *looks = LOOKS;
                let ground = below(place, stands, 0.15);
                // What it leant on is gone, or was mended: down it goes, and never up, for what lies on it is no reason to rise.
                if let Some((ground, face)) = ground {
                    let mine = stands * Vec3::Y;
                    let mine = if mine.dot(face) < 0.0 { -mine } else { mine };
                    if mine.angle_between(face) > ASKEW {
                        let up = aslant(&slab, stands, place, ground, face, &resting(beds()));
                        if up.angle_between(face) + ASKEW < mine.angle_between(face) {
                            // One more choice, if it is needed.
                            self.does = Does::Settles { up, tips: 0.0, again: CHOICES - 1 };
                        }
                    }
                    return;
                }
                // What it lay on is gone: a door, the seat of a chair.
                if !(self.floats() && water(place).is_some_and(|w| w > place.y - 0.3)) {
                    (self.does, self.speed, self.spin) = (Does::Flies { knocks: 1 }, Vec3::ZERO, Vec3::ZERO);
                }
                return;
            }
            Does::Flies { knocks } => {
                self.speed.y -= G * dt;
                self.speed *= 1.0 - 0.15 * dt;
                if let Some(level) = water(place).filter(|w| place.y < *w) {
                    if self.floats() {
                        self.does = Does::Floats;
                    }
                    // Glass sinks, but slowly.
                    self.speed *= (-3.0 * dt).exp();
                    self.speed.y += G * dt * if level - place.y > 0.0 { 0.75 } else { 0.0 };
                    self.spin *= (-2.0 * dt).exp();
                }
                stands = (Quat::from_scaled_axis(self.spin * dt) * stands).normalize();
                let step = self.speed * dt;
                let (way, far) = (step.normalize_or(Vec3::NEG_Y), step.length());
                let next = place + step;
                match ray(place, way, far + slab.reach(stands, way)).filter(|(far, _)| *far > 0.0) {
                    None => place = next,
                    Some((met, face)) => {
                        let wall = place + way * met;
                        let (off, wants) = ((next - wall).dot(face), slab.reach(stands, face));
                        if off >= wants {
                            place = next;
                        } else {
                            // Its middle never goes through; its ends come out of the ground as fast as they may.
                            let to = wants.min(off.max(slab.half.y.clamp(0.004, 0.05)) + LIFTS * dt);
                            place = next + face * (to - off);
                            let into = -self.speed.dot(face);
                            if into > 0.0 {
                                self.knocked = into;
                                let along = self.speed + face * into;
                                let held = (RUBS * into * (1.0 + self.bounces)).min(along.length());
                                self.speed = along - along.normalize_or_zero() * held + face * into * self.bounces;
                                // It rolls the way it goes, and less than before.
                                self.spin = self.spin * 0.45 + face.cross(along) * 0.5 / slab.half.x.max(0.08);
                                self.spin = self.spin.clamp_length_max(14.0);
                                let knocks = knocks + u8::from(face.y > STAYS);
                                self.does = Does::Flies { knocks };
                                if face.y > STAYS && (knocks > 2 || into * self.bounces < 0.6) {
                                    self.speed -= face * self.speed.dot(face);
                                    let there = place + self.glides();
                                    self.does = Does::Settles { up: aslant(&slab, stands, there, wall, face, &beds()), tips: self.spin.length().min(3.0), again: 0 };
                                }
                            }
                        }
                    }
                }
            }
            Does::Settles { up, mut tips, again } => {
                place += self.speed * dt;
                self.speed -= self.speed.normalize_or_zero() * (RUBS * G * dt).min(self.speed.length());
                let Some((ground, face)) = below(place, stands, 0.25).filter(|(_, face)| face.y > STAYS) else {
                    // Over an edge.
                    (self.does, self.spin) = (Does::Flies { knocks: 1 }, Vec3::ZERO);
                    self.put(at, place, stands);
                    return;
                };
                let over = flat(stands, up);
                let (axis, left) = over.to_axis_angle();
                let high = slab.reach(stands, face).max(0.03);
                tips += dt * 1.5 * G / high * left.cos().max(0.25);
                let now = (tips * dt).min(left);
                if left > 1e-4 {
                    stands = (Quat::from_axis_angle(axis, now) * stands).normalize();
                    if left > 0.02 && left - now < 1e-3 {
                        // Flat: its far edge comes down the fastest.
                        self.knocked = tips * slab.half.x;
                    }
                }
                let wants = ground.y + slab.reach(stands, face) / face.y;
                // It may not sink with its middle, however fast the ground rises.
                place.y = wants.clamp(place.y - LIFTS * dt, (place.y + LIFTS * dt).max(ground.y + slab.half.y));
                self.does = Does::Settles { up, tips, again };
                if left - now < 1e-3 && self.speed.length() < 0.02 && (place.y - wants).abs() < 1e-3 {
                    // When it chose how to lean the others were still falling. Now only what lies there truly holds it up.
                    let true_up = aslant(&slab, stands, place, ground, face, &resting(beds()));
                    if again <= CHOICES && true_up.angle_between(up) > ASKEW {
                        self.does = Does::Settles { up: if again < CHOICES { true_up } else { face }, tips: 0.0, again: again + 1 };
                        self.put(at, place, stands);
                        return;
                    }
                    (self.does, self.speed, self.spin) = (Does::Lies { looks: LOOKS * (1.0 + place.x.fract().abs()) }, Vec3::ZERO, Vec3::ZERO);
                }
            }
            Does::Floats => {
                let Some(level) = water(place) else {
                    self.does = Does::Flies { knocks: 0 };
                    return;
                };
                self.speed = self.speed.with_y(0.0) * (-0.8 * dt).exp();
                let (axis, left) = flat(stands, Vec3::Y).to_axis_angle();
                stands = (Quat::from_axis_angle(axis, left * (1.0 - (-2.5 * dt).exp())) * stands).normalize();
                place.y += (level + slab.half.y * 0.2 - place.y) * (1.0 - (-4.0 * dt).exp());
                let step = self.speed * dt;
                if ray(place, step.normalize_or(Vec3::X), step.length() + 0.05).is_none() {
                    place += step;
                } else {
                    self.speed = Vec3::ZERO;
                }
                // The tide has gone from under it.
                if below(place, stands, 0.0).is_some_and(|(ground, _)| ground.y > level) {
                    self.does = Does::Flies { knocks: 1 };
                }
            }
        }
        self.put(at, place, stands);
    }

    fn put(&self, at: &mut Transform, place: Vec3, stands: Quat) {
        at.rotation = (stands * self.slab.turn.inverse()).normalize();
        at.translation = place - at.rotation * self.slab.middle;
    }
}

/// The turn that lays its nearer face towards `up`.
fn flat(stands: Quat, up: Vec3) -> Quat {
    let face = stands * Vec3::Y;
    Quat::from_rotation_arc(if face.dot(up) < 0.0 { -face } else { face }, up)
}

fn resting(mut beds: Vec<Bed>) -> Vec<Bed> {
    beds.retain(|b| b.rests);
    beds
}

/// Which way its face will look when it lies there: that of the ground, or tilted, one end on that and the rest over another.
fn aslant(slab: &Slab, stands: Quat, at: Vec3, ground: Vec3, up: Vec3, beds: &[Bed]) -> Vec3 {
    let lying = flat(stands, up) * stands;
    let (along, across) = (lying * Vec3::X, lying * Vec3::Z);
    let at = at - up * (at - ground).dot(up);
    let long = slab.half.x.max(0.01);
    let near = |b: &&Bed| b.at.distance(at) < long + slab.half.z + b.half.x + b.half.z;
    // How steep it would have to be, with the one end on the ground and with the other.
    let (mut left, mut right) = (0.0f32, 0.0f32);
    for bed in beds.iter().filter(near) {
        for i in -6..=6 {
            let s = i as f32 / 6.0 * long * 0.98;
            for k in [-0.9, 0.0, 0.9] {
                let Some(high) = bed.top(at + along * s + across * k * slab.half.z, up).filter(|h| *h > 0.0) else { continue };
                // Held up under its lower half it would tip over to the other side.
                if s > -0.2 * long {
                    left = left.max(high / (s + long));
                }
                if s < 0.2 * long {
                    right = right.max(high / (long - s));
                }
            }
        }
    }
    let steep = if left >= right { left } else { -right };
    // Round `across`, so that the end which goes up is the one over the other piece.
    let tilt = steep.clamp(-LEANS, LEANS).atan();
    (up * tilt.cos() - along * tilt.sin()).normalize()
}

pub fn fall(time: Res<Time>, space: SpatialQuery, fixed: Query<&RigidBody>, owners: Query<&ColliderOf>, sea: Option<Sea>, mut all: Query<(Entity, &mut Splinter, &mut Transform)>, mut landed: MessageWriter<Landed>) {
    let _watch = super::survey::watch("broken pieces");
    if all.is_empty() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    // Only on what stays: what lies on a boat would stay in the air when that goes.
    let still = |e: Entity| fixed.get(owners.get(e).map_or(e, |o| o.body)).is_ok_and(|b| b.is_static());
    let ray = |from: Vec3, way: Vec3, far: f32| {
        let hit = space.cast_ray_predicate(from, Dir3::new(way).ok()?, far, true, &solid, &still)?;
        Some((hit.distance, if hit.normal.dot(way) > 0.0 { -hit.normal } else { hit.normal }))
    };
    let water = |p: Vec3| sea.as_ref().and_then(|s| s.surface(p));
    let mut beds: Vec<(Entity, Bed)> = vec![];
    if all.iter().any(|(_, s, _)| !matches!(s.does, Does::Lies { looks } if looks > dt)) {
        beds = all.iter().filter_map(|(e, s, at)| Some((e, s.bed(at)?))).collect();
    }
    for (me, mut one, mut at) in &mut all {
        // Only what moves is told to have changed.
        let (mut next, mut to) = (*one, *at);
        next.moves(&mut to, dt, ray, water, || beds.iter().filter(|b| b.0 != me).map(|b| b.1).collect());
        if next.knocked > TELLS {
            landed.write(Landed { at: to.transform_point(next.slab.middle), stuff: next.stuff, iron: next.iron, half: next.slab.half, into: next.knocked });
        }
        let moved = !(one.lies() && next.lies());
        if to != *at {
            *at = to;
        }
        *one.bypass_change_detection() = next;
        // Who comes down in the same picture lies on this one already.
        if moved {
            beds.retain(|b| b.0 != me);
            beds.extend(next.bed(&to).map(|bed| (me, bed)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(half: Vec3, turned: Quat, off: Vec3) -> Vec<Vec3> {
        (0..8).map(|i| turned * (half * Vec3::new([-1.0, 1.0][i & 1], [-1.0, 1.0][i >> 1 & 1], [-1.0, 1.0][i >> 2])) + off).collect()
    }

    const STAVE: Vec3 = Vec3::new(0.4, 0.01, 0.06);

    #[test]
    fn a_stave_is_found_however_it_stood_in_the_barrel() {
        for i in 0..40 {
            let k = i as f32;
            let turned = Quat::from_euler(EulerRot::XYZ, k * 0.7, k * 1.3, k * 0.4);
            let slab = Slab::round(&board(STAVE, turned, Vec3::new(0.1, 0.0, -0.05)));
            assert!((slab.half - STAVE).abs().max_element() < 0.003, "{i}: {:?}", slab.half);
            assert!((slab.middle - Vec3::new(0.1, 0.0, -0.05)).length() < 0.002, "{i}: {:?}", slab.middle);
            assert!((slab.turn * Vec3::Y).dot(turned * Vec3::Y).abs() > 0.9999, "{i}");
        }
    }

    /// Ground that rises towards x by so much a metre, a wall at x = 3, and nothing else.
    fn hill(rises: f32) -> impl Fn(Vec3, Vec3, f32) -> Met {
        move |from, way, far| {
            let up = Vec3::new(-rises, 1.0, 0.0).normalize();
            let ground = (way.dot(up) < 0.0).then(|| (-from.dot(up) / way.dot(up), up));
            let wall = (way.x > 0.0).then(|| ((3.0 - from.x) / way.x, Vec3::NEG_X));
            ground.into_iter().chain(wall).filter(|(d, _)| *d >= 0.0 && *d <= far).min_by(|a, b| a.0.total_cmp(&b.0))
        }
    }

    /// Throws so many staves, one after the other, a tenth of a second apart; gives where they lie and how long the last one took.
    fn thrown(many: u32, rises: f32, dt: f32) -> (Vec<(Splinter, Transform)>, f32) {
        let ray = hill(rises);
        let mut all: Vec<(Splinter, Transform)> = vec![];
        let mut last = 0.0;
        for i in 0..many {
            let c = |k: u32| super::super::pseudo_rand(i * 11 + k) - 0.5;
            let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
            let one = Splinter::new(slab, Vec3::new(c(0) * 3.0, c(1) * 2.0, c(2) * 3.0), Vec3::new(c(3), c(4), c(5)) * 8.0, (Stuff::Wood, false), Vec3::ZERO);
            let at = Transform::from_xyz(c(6) * 0.5, 1.2, c(7) * 0.5).with_rotation(Quat::from_euler(EulerRot::XYZ, c(8) * 6.0, c(9) * 6.0, c(10) * 6.0));
            all.push((one, at));
            let mut t = 0.0;
            while !all[i as usize].0.lies() && t < 20.0 {
                t += dt;
                let beds: Vec<Bed> = all[..i as usize].iter().filter_map(|(s, at)| s.bed(at)).collect();
                let (s, at) = &mut all[i as usize];
                s.moves(at, dt, &ray, |_| None, || beds.clone());
            }
            last = f32::max(last, t);
        }
        (all, last)
    }

    #[test]
    fn everything_comes_to_lie_on_the_ground_within_a_few_seconds() {
        for rises in [0.0, 0.25, -0.4] {
            for dt in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 25.0] {
                let (all, last) = thrown(60, rises, dt);
                let up = Vec3::new(-rises, 1.0, 0.0).normalize();
                assert!(last < 6.0, "{last} s at {rises}, {dt}");
                for (i, (s, at)) in all.iter().enumerate() {
                    let (place, stands) = (at.transform_point(s.slab.middle), at.rotation * s.slab.turn);
                    let gap = place.dot(up) - s.slab.reach(stands, up);
                    assert!(s.lies() && gap.abs() < 0.006, "{i} at {rises}, {dt}: {gap} m over the ground, {:?}", s.does);
                    assert!(place.x < 3.0, "{i} went through the wall: {place}");
                }
            }
        }
    }

    #[test]
    fn the_first_lies_flat_and_the_next_across_it_and_not_in_it() {
        let ray = hill(0.0);
        let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
        let lies = |turned: f32, x: f32, beds: Vec<Bed>| {
            let mut at = Transform::from_xyz(x, 0.5, 0.0).with_rotation(Quat::from_rotation_y(turned));
            let mut one = Splinter::new(slab, Vec3::ZERO, Vec3::ZERO, (Stuff::Wood, false), Vec3::ZERO);
            (0..600).for_each(|_| one.moves(&mut at, 1.0 / 60.0, &ray, |_| None, || beds.clone()));
            assert!(one.lies());
            (one.bed(&at).unwrap(), at)
        };
        let (first, at) = lies(0.0, 0.0, vec![]);
        assert!((at.translation.y - STAVE.y).abs() < 0.002 && (at.rotation * Vec3::Y).y > 0.9999, "{at:?}");
        let (second, at) = lies(std::f32::consts::FRAC_PI_2, 0.1, vec![first]);
        let steep = (at.rotation * Vec3::Y).y.min(1.0).acos().to_degrees();
        assert!((1.0..8.0).contains(&steep), "{steep} degrees");
        // Wherever the one lies over the other it is above it.
        for i in -20..=20 {
            let p = Vec3::new(0.1, 0.0, i as f32 * 0.02);
            if let (Some(lower), Some(upper)) = (first.top(p, Vec3::Y), second.top(p, Vec3::Y)) {
                assert!(upper - 2.0 * STAVE.y > lower - 0.004, "{upper} over {lower} at {p}");
            }
        }
    }

    /// A barrel that stood, all its staves falling at once: nothing stands or hangs there afterwards with nothing beneath.
    #[test]
    fn a_standing_barrel_falls_into_a_heap_that_holds_itself_up() {
        let ray = hill(0.0);
        let slab = Slab { turn: Quat::IDENTITY, half: Vec3::new(0.45, 0.03, 0.06), middle: Vec3::ZERO };
        for barrel in 0..200u32 {
            let mut all: Vec<(Splinter, Transform)> = (0..18u32)
                .map(|i| {
                    let c = |k: u32| super::super::pseudo_rand(barrel * 1009 + i * 11 + k);
                    let round = Quat::from_rotation_y(i as f32 / 18.0 * std::f32::consts::TAU);
                    let out = round * Vec3::X;
                    let spin = (Vec3::new(c(0), c(1), c(2)) - 0.5) * 7.0 + super::super::breaking::opens(Vec3::Y, out);
                    let go = out * (0.5 + 1.3 * c(3)) + Vec3::Y * 0.7 * c(4);
                    let at = Transform::from_translation(out * 0.3 + Vec3::Y * 0.46).with_rotation(round * Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(std::f32::consts::PI));
                    (Splinter::new(slab, go, spin, (Stuff::Wood, false), Vec3::ZERO), at)
                })
                .collect();
            for _ in 0..600 {
                for i in 0..all.len() {
                    let (mut s, mut at) = all[i];
                    let beds = || all.iter().enumerate().filter(|(k, _)| *k != i).filter_map(|(_, (s, at))| s.bed(at)).collect();
                    s.moves(&mut at, 1.0 / 60.0, &ray, |_| None, beds);
                    all[i] = (s, at);
                }
            }
            let beds: Vec<Bed> = all.iter().map(|(s, at)| s.bed(at).unwrap()).collect();
            for (i, b) in beds.iter().enumerate() {
                assert!(b.rests, "{barrel}, {i} still moves");
                let steep = (b.stands * Vec3::Y).y.abs().min(1.0).acos();
                assert!(steep < 0.46, "{barrel}, {i} stands up, {} degrees", steep.to_degrees());
                if steep < 2.0 * ASKEW {
                    continue;
                }
                let gap = (-20..=20)
                    .flat_map(|k| [-0.9, 0.0, 0.9].map(|z| (b.at + b.stands * Vec3::new(k as f32 / 20.0 * 0.44, 0.0, z * 0.06)).with_y(0.0)))
                    .flat_map(|p| {
                        let under = b.top(p, Vec3::Y).map(|t| t - 0.06 / steep.cos());
                        beds.iter().enumerate().filter(move |(k, _)| *k != i).filter_map(move |(_, o)| Some(under? - o.top(p, Vec3::Y)?))
                    })
                    .fold(f32::MAX, f32::min);
                assert!(gap < 0.03, "{barrel}, {i} leans {} degrees on nothing: {gap} m", steep.to_degrees());
            }
        }
    }

    /// A beach with a steep bank at x = 1, and a metre below it other ground, as under the cove's own (#464).
    #[test]
    fn what_slides_into_a_steep_bank_stays_above_the_ground() {
        for steep in [1.0f32, 2.5, 8.0] {
            let bank = Vec3::new(-steep, 1.0, 0.0).normalize();
            let ray = |from: Vec3, way: Vec3, far: f32| -> Met {
                // Shells: met from below as well, and then they face down.
                let plane = |up: Vec3, through: Vec3, there: &dyn Fn(Vec3) -> bool| {
                    let d = (through - from).dot(up) / way.dot(up);
                    (d.is_finite() && d >= 0.0 && d <= far && there(from + way * d)).then_some((d, if way.dot(up) < 0.0 { up } else { -up }))
                };
                let all = [plane(Vec3::Y, Vec3::ZERO, &|p| p.x <= 1.0), plane(bank, Vec3::X, &|p| p.x >= 1.0), plane(Vec3::Y, Vec3::NEG_Y, &|_| true)];
                all.into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0))
            };
            for dt in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 25.0] {
                for quick in 1..=12 {
                    let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
                    let mut one = Splinter::new(slab, Vec3::X * quick as f32, Vec3::ZERO, (Stuff::Wood, false), Vec3::ZERO);
                    one.does = Does::Settles { up: Vec3::Y, tips: 0.0, again: 0 };
                    let mut at = Transform::from_xyz(0.6, STAVE.y, 0.0);
                    for _ in 0..(8.0 / dt) as u32 {
                        one.moves(&mut at, dt, &ray, |_| None, Vec::new);
                        let p = at.translation;
                        assert!(p.y > (p.x - 1.0).max(0.0) * steep, "{steep}, {dt}, {quick} m/s: below the ground at {p}");
                    }
                    assert!(one.lies(), "{steep}, {dt}, {quick} m/s: {:?} at {}", one.does, at.translation);
                }
            }
        }
    }

    /// A look at #464 from outside: under a plank that lies low over the ground, before the mend (`goes`) and with it (`moves`); in a narrow
    /// cleft; and under a pier as the tide comes up.
    #[test]
    fn a_look_at_low_planks_and_clefts() {
        let mut said = vec![];
        for under in [0.08f32, 0.15, 0.25, 0.40] {
            let ray = |from: Vec3, way: Vec3, far: f32| -> Met {
                let plane = |up: Vec3, through: Vec3, there: &dyn Fn(Vec3) -> bool| {
                    let d = (through - from).dot(up) / way.dot(up);
                    (d.is_finite() && d >= 0.0 && d <= far && there(from + way * d)).then_some((d, if way.dot(up) < 0.0 { up } else { -up }))
                };
                let plank = |p: Vec3| p.x > 0.0 && p.x < 3.0;
                let all = [plane(Vec3::Y, Vec3::ZERO, &|_| true), plane(Vec3::Y, Vec3::Y * under, &plank), plane(Vec3::Y, Vec3::Y * (under + 0.03), &plank)];
                all.into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0))
            };
            for quick in [2.0f32, 4.0] {
                for mended in [false, true] {
                    let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
                    let mut one = Splinter::new(slab, Vec3::X * quick, Vec3::ZERO, (Stuff::Wood, false), Vec3::ZERO);
                    one.does = Does::Settles { up: Vec3::Y, tips: 0.0, again: 0 };
                    let mut at = Transform::from_xyz(-0.1, STAVE.y, 0.0);
                    let (mut low, mut high, mut knocks) = (f32::MAX, f32::MIN, 0);
                    for i in 0..1200 {
                        if mended { one.moves(&mut at, 1.0 / 60.0, &ray, |_| None, Vec::new) } else { one.goes(&mut at, 1.0 / 60.0, &ray, |_| None, Vec::new) }
                        if i >= 900 {
                            (low, high) = (low.min(at.translation.y), high.max(at.translation.y));
                            knocks += u32::from(one.knocked > TELLS);
                        }
                    }
                    said.push(format!("plank {under} at {quick} m/s {}: {} x {:.2} y {low:.3}..{high:.3} heard {knocks}", if mended { "mended" } else { "before" }, if one.lies() { "lies" } else { "NEVER LIES" }, at.translation.x));
                }
            }
        }
        for steep in [1.5f32, 4.0] {
            let ray = |from: Vec3, way: Vec3, far: f32| -> Met {
                [Vec3::new(-steep, 1.0, 0.0).normalize(), Vec3::new(steep, 1.0, 0.0).normalize()].into_iter().filter_map(|up| {
                    let d = -from.dot(up) / way.dot(up);
                    (d.is_finite() && d >= 0.0 && d <= far && (from + way * d).y >= -1e-4).then_some((d, if way.dot(up) < 0.0 { up } else { -up }))
                }).min_by(|a, b| a.0.total_cmp(&b.0))
            };
            let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
            let mut one = Splinter::new(slab, Vec3::X, Vec3::ZERO, (Stuff::Wood, false), Vec3::ZERO);
            let mut at = Transform::from_xyz(0.05, 1.0, 0.0);
            (0..1200).for_each(|_| one.moves(&mut at, 1.0 / 60.0, &ray, |_| None, Vec::new));
            said.push(format!("cleft {steep}: {:?} at {:.2} speed {:.1}", one.does, at.translation, one.speed.length()));
        }
        panic!("LOOK {}", said.join(" | "));
    }

    #[test]
    fn what_leant_on_another_lies_down_when_that_is_gone() {
        let ray = hill(0.0);
        let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
        let under = Bed { at: Vec3::new(0.2, 0.05, 0.0), stands: Quat::IDENTITY, half: Vec3::new(0.05, 0.05, 0.4), rests: true };
        let mut at = Transform::from_xyz(0.0, 0.5, 0.0);
        let mut one = Splinter::new(slab, Vec3::ZERO, Vec3::ZERO, (Stuff::Wood, false), Vec3::ZERO);
        let steep = |at: &Transform| (at.rotation * Vec3::Y).y.min(1.0).acos().to_degrees();
        (0..400).for_each(|_| one.moves(&mut at, 1.0 / 60.0, &ray, |_| None, || vec![under]));
        assert!(one.lies() && steep(&at) > 5.0, "{}", steep(&at));
        (0..400).for_each(|_| one.moves(&mut at, 1.0 / 60.0, &ray, |_| None, Vec::new));
        assert!(one.lies() && steep(&at) < 0.5, "{}", steep(&at));
    }

    #[test]
    fn what_lies_does_not_stir_until_the_floor_is_gone() {
        let (all, _) = thrown(5, 0.0, 1.0 / 60.0);
        for (i, &(mut s, was)) in all.iter().enumerate() {
            let mut at = was;
            let others = || all.iter().enumerate().filter(|(k, _)| *k != i).filter_map(|(_, (s, at))| s.bed(at)).collect();
            (0..400).for_each(|_| s.moves(&mut at, 1.0 / 60.0, hill(0.0), |_| None, others));
            assert_eq!(at, was);
            (0..400).for_each(|_| s.moves(&mut at, 1.0 / 60.0, |_, _, _| None, |_| None, Vec::new));
            assert!(at.translation.y < was.translation.y - 1.0);
        }
    }

    #[test]
    fn what_was_in_the_ground_as_it_broke_comes_out_on_top() {
        let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
        let mut at = Transform::from_xyz(0.0, -0.1, 0.0);
        let mut one = Splinter::new(slab, Vec3::X, Vec3::Z, (Stuff::Wood, false), Vec3::Y * 0.4);
        (0..300).for_each(|_| one.moves(&mut at, 1.0 / 60.0, hill(0.0), |_| None, Vec::new));
        assert!((at.translation.y - STAVE.y).abs() < 0.002, "{at:?}");
    }

    #[test]
    fn a_board_is_heard_when_it_comes_down_and_not_once_it_lies() {
        let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
        let mut at = Transform::from_xyz(0.0, 1.5, 0.0).with_rotation(Quat::from_rotation_z(1.2));
        let mut one = Splinter::new(slab, Vec3::ZERO, Vec3::ZERO, (Stuff::Wood, false), Vec3::ZERO);
        let mut knocks = vec![];
        for _ in 0..600 {
            one.moves(&mut at, 1.0 / 60.0, hill(0.0), |_| None, Vec::new);
            if one.knocked > TELLS {
                knocks.push(one.knocked);
            }
        }
        assert!((1..=6).contains(&knocks.len()) && knocks[0] > 3.0, "{knocks:?}");
        assert!(one.lies() && one.knocked == 0.0);
    }

    #[test]
    fn wood_floats_and_glass_goes_to_the_bottom() {
        for (wood, high) in [(true, 2.0), (false, 0.0)] {
            let slab = Slab { turn: Quat::IDENTITY, half: STAVE, middle: Vec3::ZERO };
            let mut at = Transform::from_xyz(0.0, 3.0, 0.0);
            let mut one = Splinter::new(slab, Vec3::X, Vec3::Z, (if wood { Stuff::Wood } else { Stuff::Glass }, false), Vec3::ZERO);
            (0..1200).for_each(|_| one.moves(&mut at, 1.0 / 60.0, hill(0.0), |_| Some(2.0), Vec::new));
            assert!((at.translation.y - high).abs() < 0.05, "wood {wood}: {}", at.translation.y);
        }
    }
}
