//! Arms are kept off the body they belong to: how thick somebody is, dressed, is measured once when they are made, and after a
//! pose is found each arm turns out at the shoulder just so far that sleeve and hand lie on the cloth and not in it. The fore-arm
//! then hangs back in as far as it can, or whoever is heavy would stand there like a gunslinger. A hand that holds something stays
//! where it is, and only its elbow gives way. Arithmetic only, with tests.

use bevy::prelude::*;

use super::gait::{ARMS, CHEST, HIPS, LEGS, Places, Pose, SPINE};

/// Round the axis of a bone, and along it.
const ROUND: usize = 16;
const ALONG: usize = 10;
/// Air between cloth and cloth.
const AIR: f32 = 0.004;
/// Half as thick as a hand is, and where it is looked at, from the wrist to the finger tips.
const HAND: f32 = 0.022;
const PALM: [f32; 3] = [0.25, 0.55, 0.85];
/// Where along the fore-arm it is looked at.
const FORE: [f32; 5] = [0.12, 0.35, 0.58, 0.80, 1.0];
/// And where along the upper arm, and how thick it is there: nearer to the shoulder it belongs to the trunk, and it may press into the cloth.
const UPPER: [(f32, f32); 2] = [(0.65, 0.036), (0.85, 0.036)];
/// All the balls an arm is looked at by.
const BALLS: usize = FORE.len() + PALM.len() + UPPER.len();
/// Further than this no arm goes out for a body's sake, radians.
const MOST: f32 = 1.1;

/// One part of the body as it was made: how far its cloth goes from its middle, by height and direction.
#[derive(Clone, Debug)]
struct Part {
    bone: usize,
    middle: Vec2,
    low: f32,
    high: f32,
    far: [[f32; ROUND]; ALONG],
}

/// How thick somebody is, dressed.
#[derive(Clone, Debug, Default)]
pub struct Bulk {
    parts: Vec<Part>,
    /// The sleeve, half as thick as it is, at each of the places in `FORE`.
    sleeve: [f32; FORE.len()],
    /// Where the middle of each hand is at the places in `PALM`, from its wrist, as it was made.
    hands: [[Vec3; PALM.len()]; 2],
    /// How much further off an empty hand keeps: the thighs under slim trousers are not as round as they are reckoned.
    pub room: f32,
}

/// How far each arm is turned out just now, at the shoulder and below the elbow, as the chest sees it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kept([[Quat; 2]; 2]);

/// The bone that pulls a point most.
fn mine(index: &[u16; 4], weight: &[f32; 4]) -> usize {
    index[(0..4).max_by(|a, b| weight[*a].total_cmp(&weight[*b])).unwrap()] as usize
}

/// Of some numbers the one that so much of them lie under.
fn share(mut of: Vec<f32>, much: f32) -> Option<f32> {
    of.sort_by(f32::total_cmp);
    (!of.is_empty()).then(|| of[((of.len() - 1) as f32 * much) as usize])
}

impl Bulk {
    /// From all that is worn: its points as made, and the bones that pull them; and the points of both open hands.
    pub fn of<'a>(cloth: impl Iterator<Item = (&'a [[f32; 3]], &'a [[u16; 4]], &'a [[f32; 4]])>, hands: [&[[f32; 3]]; 2], rest: &Places) -> Self {
        let mut on: Vec<Vec<Vec3>> = vec![vec![]; rest.len()];
        for (points, index, weight) in cloth {
            for ((p, i), w) in points.iter().zip(index).zip(weight) {
                let bone = mine(i, w);
                on[bone].push(Vec3::from(*p) - rest[bone]);
            }
        }
        let mut out = Self::default();
        for bone in [HIPS, SPINE, CHEST, LEGS[0][1], LEGS[1][1], LEGS[0][3], LEGS[1][3]] {
            // Thighs go with their half at the hip, shins with the knee: whoever squats has the hands beside those.
            let mut points = std::mem::take(&mut on[bone]);
            for leg in LEGS.iter().filter(|l| l[1] == bone) {
                points.extend(on[leg[0]].iter().map(|p| *p + rest[leg[0]] - rest[bone]));
            }
            for leg in LEGS.iter().filter(|l| l[3] == bone) {
                points.extend(on[leg[2]].iter().map(|p| *p + rest[leg[2]] - rest[bone]));
            }
            if points.len() < 40 {
                continue;
            }
            let of = |f: fn(&Vec3) -> f32, much| share(points.iter().map(f).collect(), much).unwrap();
            let (low, high) = (of(|p| p.y, 0.0), of(|p| p.y, 1.0));
            let middle = Vec2::new(of(|p| p.x, 0.02) + of(|p| p.x, 0.98), of(|p| p.z, 0.02) + of(|p| p.z, 0.98)) * 0.5;
            let mut far = [[0.0_f32; ROUND]; ALONG];
            for p in &points {
                let (at, turn) = place(Vec3::new(p.x - middle.x, p.y, p.z - middle.y), low, high);
                let r = Vec2::new(p.x - middle.x, p.z - middle.y).length();
                let cell = &mut far[(at.round() as usize).min(ALONG - 1)][turn.round() as usize % ROUND];
                *cell = cell.max(r);
            }
            // Where no point lies its neighbours say.
            for _ in 0..ROUND {
                let was = far;
                for (a, row) in far.iter_mut().enumerate() {
                    for (t, cell) in row.iter_mut().enumerate().filter(|(_, c)| **c == 0.0) {
                        let next = [was[a][(t + 1) % ROUND], was[a][(t + ROUND - 1) % ROUND], was[(a + 1).min(ALONG - 1)][t], was[a.saturating_sub(1)][t]];
                        let known: Vec<f32> = next.into_iter().filter(|n| *n > 0.0).collect();
                        if !known.is_empty() {
                            *cell = known.iter().sum::<f32>() / known.len() as f32;
                        }
                    }
                }
            }
            out.parts.push(Part { bone, middle, low, high, far });
        }
        for (k, at) in FORE.iter().enumerate() {
            let mut thick = vec![];
            for [_, _, _, fore, hand] in ARMS {
                let along = rest[hand] - rest[fore];
                let length = along.length().max(1e-3);
                let way = along / length;
                thick.extend(on[fore].iter().filter(|p| (p.dot(way) / length - at).abs() < 0.12).map(|p| (*p - way * p.dot(way)).length()));
            }
            out.sleeve[k] = share(thick, 0.80).unwrap_or(0.04);
        }
        for (arm, points) in hands.into_iter().enumerate() {
            let [_, _, _, fore, hand] = ARMS[arm];
            let points: Vec<Vec3> = points.iter().map(|p| Vec3::from(*p) - rest[hand]).collect();
            // A hand hangs a little forward and inward, not on in the line of its arm.
            let way = points.iter().sum::<Vec3>().try_normalize().unwrap_or((rest[hand] - rest[fore]).normalize_or(Vec3::NEG_Y));
            let long = share(points.iter().map(|p| p.dot(way)).collect(), 0.98).unwrap_or(0.17);
            for (middle, at) in out.hands[arm].iter_mut().zip(PALM) {
                let near: Vec<&Vec3> = points.iter().filter(|p| (p.dot(way) / long - at).abs() < 0.15).collect();
                *middle = if near.is_empty() { way * long * at } else { near.iter().copied().sum::<Vec3>() / near.len() as f32 };
            }
        }
        out
    }

    /// How deep a ball lies in the body, and the way out.
    pub fn inside(&self, pose: &Pose, at: Vec3, round: f32) -> Option<(f32, Vec3)> {
        self.deep(pose, at, round).map(|(deep, out, _)| (deep, out))
    }

    /// How deep a ball lies in the body, the way out, and how much two parts push it against each other, as belly and thigh do in a squat.
    fn deep(&self, pose: &Pose, at: Vec3, round: f32) -> Option<(f32, Vec3, f32)> {
        let mut most = 0.0_f32;
        let (mut sum, mut all) = (Vec3::ZERO, 0.0);
        for part in &self.parts {
            let p = pose.turn[part.bone].inverse() * (at - pose.at[part.bone]) - Vec3::new(part.middle.x, 0.0, part.middle.y);
            // Beyond its ends a part fades, so that nothing snaps as an arm passes there.
            let past = (part.low - p.y).max(p.y - part.high).max(0.0);
            if past > 0.03 {
                continue;
            }
            let flat = Vec2::new(p.x, p.z);
            let r = flat.length();
            let (a, t) = place(p, part.low, part.high);
            let (a0, t0) = ((a as usize).min(ALONG - 2), t as usize % ROUND);
            let (fa, ft) = ((a - a0 as f32).clamp(0.0, 1.0), t.fract());
            let row = |a: usize| part.far[a][t0].lerp(part.far[a][(t0 + 1) % ROUND], ft);
            let deep = row(a0).lerp(row(a0 + 1), fa) + round + AIR - r - past;
            if deep > 0.0 {
                let out = if r > 1e-4 { flat / r } else { Vec2::X };
                most = most.max(deep);
                sum += pose.turn[part.bone] * Vec3::new(out.x, 0.0, out.y) * deep;
                all += deep;
            }
        }
        if most <= 0.0 {
            return None;
        }
        Some((most, sum.normalize_or_zero(), 1.0 - (sum.length() / all).min(1.0)))
    }

    /// The balls an arm is looked at by: where, and how thick.
    fn balls(&self, pose: &Pose, arm: usize) -> [(Vec3, f32); BALLS] {
        let [_, upper, _, fore, hand] = ARMS[arm];
        std::array::from_fn(|k| match (FORE.get(k), k.checked_sub(FORE.len())) {
            (Some(at), _) => (pose.at[fore].lerp(pose.at[hand], *at), self.sleeve[k]),
            (None, Some(k)) if k < PALM.len() => (pose.at[hand] + pose.turn[hand] * self.hands[arm][k], HAND + self.room),
            (None, k) => {
                let (at, thick) = UPPER[k.unwrap_or(0) - PALM.len()];
                (pose.at[upper].lerp(pose.at[fore], at), thick)
            }
        })
    }

    /// How deep a ball of an arm that hangs free is in what is worn on hip and back, and the way out.
    fn in_gear(gear: &[(Vec3, f32)], at: Vec3, round: f32, aside: Vec3) -> Option<(f32, Vec3, f32)> {
        gear.iter()
            .filter_map(|(ball, thick)| {
                let off = at - *ball;
                let deep = round + thick + AIR - off.length();
                // Out at the side rather than before or behind it, or the arm would go round it to and fro as it swings.
                (deep > 0.0).then(|| (deep, (off.normalize_or(aside) + aside).normalize_or(aside), 0.0))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The same from picture to picture: an arm goes out at once and comes back slowly. So whoever is heavy carries the arms a little
    /// wider all the while, instead of having them thrown out at every swing.
    /// `gear`: what hangs on hip and back, as balls.
    pub fn keep_off_softly(&self, pose: &mut Pose, fixed: [bool; 2], gear: &[(Vec3, f32)], kept: &mut Kept, dt: f32) {
        let mut to = pose.clone();
        self.keep_off_all(&mut to, fixed, gear);
        let chest = pose.turn[CHEST];
        for arm in 0..2 {
            let [half, upper, elbow_half, fore, hand] = ARMS[arm];
            // As the chest sees it: turning round changes nothing.
            let by = [upper, fore].map(|bone| (chest.inverse() * to.turn[bone] * pose.turn[bone].inverse() * chest).normalize());
            let fast = if by[0].to_axis_angle().1.abs() > kept.0[arm][0].to_axis_angle().1.abs() { 30.0 } else { 1.2 };
            let share = 1.0 - (-fast * dt).exp();
            for (is, to) in kept.0[arm].iter_mut().zip(by) {
                *is = is.slerp(to, share).normalize();
            }
            if fixed[arm] {
                // The hand has its place, so there the elbow goes at once.
                for bone in ARMS[arm] {
                    (pose.at[bone], pose.turn[bone]) = (to.at[bone], to.turn[bone]);
                }
                continue;
            }
            if kept.0[arm].iter().all(|q| q.to_axis_angle().1.abs() < 1e-3) {
                continue;
            }
            let [up, low] = kept.0[arm].map(|q| chest * q * chest.inverse());
            let along = pose.at[hand] - pose.at[fore];
            pose.at[fore] = pose.at[upper] + up * (pose.at[fore] - pose.at[upper]);
            pose.at[hand] = pose.at[fore] + low * along;
            pose.at[elbow_half] = pose.at[fore];
            pose.turn[upper] = (up * pose.turn[upper]).normalize();
            pose.turn[fore] = (low * pose.turn[fore]).normalize();
            pose.turn[hand] = (low * pose.turn[hand]).normalize();
            pose.turn[half] = chest.slerp(pose.turn[upper], 0.5);
            pose.turn[elbow_half] = pose.turn[upper].slerp(pose.turn[fore], 0.5);
        }
    }

    /// As `inside`, but without the air between cloth and cloth, and which bone's part it is: for tests.
    #[cfg(test)]
    pub fn truly_inside(&self, pose: &Pose, at: Vec3, round: f32) -> (f32, usize) {
        let one = |part: &Part| Self { parts: vec![part.clone()], ..default() }.deep(pose, at, round).map_or((0.0, part.bone), |d| ((d.0 - AIR).max(0.0), part.bone));
        self.parts.iter().map(one).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
    }

    /// What each part says of a place, for whoever looks for a fault.
    #[cfg(test)]
    pub fn tell(&self, pose: &Pose, at: Vec3) -> String {
        let of = |part: &Part| {
            let p = pose.turn[part.bone].inverse() * (at - pose.at[part.bone]) - Vec3::new(part.middle.x, 0.0, part.middle.y);
            let (a, t) = place(p, part.low, part.high);
            format!("bone {}: high {:.3} of {:.3}..{:.3}, out {:.3} of {:.3}", part.bone, p.y, part.low, part.high, Vec2::new(p.x, p.z).length(), part.far[(a.round() as usize).min(ALONG - 1)][t.round() as usize % ROUND])
        };
        self.parts.iter().map(of).collect::<Vec<_>>().join("; ")
    }

    /// As below, but only the right arm, whose hand has its place.
    pub fn keep_right_off(&self, pose: &mut Pose) {
        let mut to = pose.clone();
        self.keep_off(&mut to, [true; 2]);
        for bone in ARMS[1] {
            (pose.at[bone], pose.turn[bone]) = (to.at[bone], to.turn[bone]);
        }
    }

    /// Turns the arms of a pose out of the body. `fixed` says which hands stay where they are.
    pub fn keep_off(&self, pose: &mut Pose, fixed: [bool; 2]) {
        self.keep_off_all(pose, fixed, &[]);
    }

    /// And an arm that hangs free out of what is worn on hip and back, too.
    pub fn keep_off_all(&self, pose: &mut Pose, fixed: [bool; 2], gear: &[(Vec3, f32)]) {
        let was = pose.clone();
        // With both thighs up, on a seat or in a squat, a hand that is free lies on them: an upper arm that makes room at the chest would
        // press the sleeve into the thigh.
        let seated = LEGS.iter().all(|[_, thigh, _, shin, _, _]| pose.at[*shin].y > pose.at[*thigh].y - 0.25);
        let tries = super::gait::TRY.get();
        if seated && tries[3] > 0.5 && !fixed.contains(&true) {
            return;
        }
        self.turn_out(pose, fixed, gear, fixed.map(|f| f || !seated || tries[2] > 0.5));
        if !fixed.contains(&true) || self.parts.is_empty() {
            return;
        }
        // With the hand in its place an elbow that makes room at the chest may press the sleeve into a thigh: then rather as before.
        let mut other = was;
        self.turn_out(&mut other, fixed, gear, [false; 2]);
        for arm in (0..2).filter(|arm| fixed[*arm]) {
            let sleeve = |p: &Pose| self.balls(p, arm).into_iter().take(FORE.len()).filter_map(|(at, round)| self.deep(p, at, round)).map(|d| d.0).fold(0.0, f32::max);
            if sleeve(&other) + 0.0005 < sleeve(pose) {
                for bone in ARMS[arm] {
                    (pose.at[bone], pose.turn[bone]) = (other.at[bone], other.turn[bone]);
                }
            }
        }
    }

    fn turn_out(&self, pose: &mut Pose, fixed: [bool; 2], gear: &[(Vec3, f32)], upper: [bool; 2]) {
        if self.parts.is_empty() {
            return;
        }
        for arm in 0..2 {
            let [half, arm_bone, elbow_half, fore, hand] = ARMS[arm];
            let shoulder = pose.at[arm_bone];
            let aside = pose.turn[CHEST] * Vec3::X * super::gait::side(arm);
            // Once held between two parts it goes out at the side and keeps to that, or it would go to and fro between them for ever.
            let (mut gone, mut held) = (0.0, 0.0_f32);
            for _ in 0..24 {
                let worst = self
                    .balls(pose, arm)
                    .into_iter()
                    .enumerate()
                    // With the hand in its place only the elbow gives way, and what is next to it.
                    .filter(|(k, _)| !fixed[arm] || *k < 3 || upper[arm] && *k >= FORE.len() + PALM.len())
                    .filter_map(|(_, (at, round))| {
                        let body = self.deep(pose, at, round);
                        let worn = if fixed[arm] { None } else { Self::in_gear(gear, at, round, aside) };
                        let (deep, out, against) = body.into_iter().chain(worn).max_by(|a, b| a.0.total_cmp(&b.0))?;
                        Some((deep, out, at, against))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((deep, out, at, against)) = worst.filter(|w| w.0 > 0.0005 && gone < MOST) else { break };
                held = held.max((against * 2.5).min(1.0));
                let straight = out;
                let out = (out + aside * held * 1.5).normalize_or(aside);
                let deep = deep / out.dot(straight).clamp(0.35, 1.0);
                let from = at - shoulder;
                let (axis, lever) = if fixed[arm] {
                    // About the line from shoulder to wrist: the hand does not notice.
                    let line = (pose.at[hand] - shoulder).normalize_or(Vec3::NEG_Y);
                    let round = line.cross(from);
                    (if round.dot(out) < 0.0 { -line } else { line }, round.length())
                } else {
                    let round = from.cross(out);
                    (round.normalize_or(Vec3::Z), round.length())
                };
                if lever < 0.01 {
                    break;
                }
                let by = (deep / lever).min(0.12).min(MOST - gone);
                gone += by;
                let turn = Quat::from_axis_angle(axis, by);
                let hand_was = (pose.at[hand], pose.turn[hand]);
                pose.at[fore] = shoulder + turn * (pose.at[fore] - shoulder);
                pose.at[hand] = shoulder + turn * (pose.at[hand] - shoulder);
                for bone in [arm_bone, fore, hand] {
                    pose.turn[bone] = (turn * pose.turn[bone]).normalize();
                }
                if fixed[arm] {
                    (pose.at[hand], pose.turn[hand]) = hand_was;
                }
            }
            if gone > 0.0 && !fixed[arm] {
                // The fore-arm hangs back in, half as far as the arm went out if there is room.
                let elbow = pose.at[fore];
                let along = pose.at[hand] - elbow;
                let hangs = (along.normalize_or(Vec3::NEG_Y) + Vec3::NEG_Y * 0.9).normalize_or(Vec3::NEG_Y);
                let axis = along.cross(hangs).normalize_or_zero();
                let far = along.normalize_or(Vec3::NEG_Y).angle_between(hangs).min(gone * 0.6);
                let hung = |pose: &Pose, much: f32| {
                    let mut to = pose.clone();
                    let turn = Quat::from_axis_angle(axis, far * much);
                    to.at[hand] = elbow + turn * along;
                    to.turn[fore] = (turn * to.turn[fore]).normalize();
                    to.turn[hand] = (turn * to.turn[hand]).normalize();
                    to
                };
                if axis != Vec3::ZERO {
                    let deepest = |p: &Pose| {
                        let one = |(at, round): (Vec3, f32)| self.deep(p, at, round).into_iter().chain(Self::in_gear(gear, at, round, aside)).map(|d| d.0).fold(0.0, f32::max);
                        self.balls(p, arm).into_iter().map(one).fold(0.0, f32::max)
                    };
                    let room = deepest(pose) + 0.001;
                    let (mut yes, mut no) = (0.0, 1.0);
                    if deepest(&hung(pose, 1.0)) <= room {
                        yes = 1.0;
                    } else {
                        for _ in 0..6 {
                            let mid = (yes + no) * 0.5;
                            if deepest(&hung(pose, mid)) <= room { yes = mid } else { no = mid }
                        }
                    }
                    *pose = hung(pose, yes);
                }
            }
            if gone > 0.0 {
                pose.at[elbow_half] = pose.at[fore];
                pose.turn[half] = pose.turn[CHEST].slerp(pose.turn[arm_bone], 0.5);
                pose.turn[elbow_half] = pose.turn[arm_bone].slerp(pose.turn[fore], 0.5);
            }
        }
    }
}

/// Which height and which direction a point of a part has, in cells.
fn place(p: Vec3, low: f32, high: f32) -> (f32, f32) {
    let along = ((p.y - low) / (high - low).max(1e-3)).clamp(0.0, 1.0) * (ALONG - 1) as f32;
    let turn = (p.z.atan2(p.x) / std::f32::consts::TAU).rem_euclid(1.0) * ROUND as f32;
    (along, turn)
}

#[cfg(test)]
mod tests {
    use super::super::gait::{Gait, Moment, tests::made};
    use super::*;

    /// Somebody made of round pillars: as wide as said, a third less deep.
    fn pillar(rest: &Places, wide: f32) -> Bulk {
        let (mut points, mut index, mut weight) = (vec![], vec![], vec![]);
        let mut round = |bone: usize, r: Vec2, low: f32, high: f32| {
            for y in 0..=20 {
                for t in 0..48 {
                    let (s, c) = (t as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
                    points.push([rest[bone].x + c * r.x, low + (high - low) * y as f32 / 20.0, rest[bone].z + s * r.y]);
                    index.push([bone as u16, 0, 0, 0]);
                    weight.push([1.0, 0.0, 0.0, 0.0]);
                }
            }
        };
        let trunk = Vec2::new(wide, wide * 0.7);
        round(HIPS, trunk, 0.80, 1.03);
        round(SPINE, trunk, 1.03, 1.18);
        round(CHEST, trunk * 0.9, 1.18, 1.30);
        LEGS.iter().for_each(|l| round(l[1], Vec2::splat(wide * 0.5), 0.52, 0.88));
        ARMS.iter().for_each(|a| round(a[3], Vec2::splat(0.045), 0.84, 1.06));
        Bulk::of([(&points[..], &index[..], &weight[..])].into_iter(), [&[]; 2], rest)
    }

    fn walked(speed: f32, low: bool, mut each: impl FnMut(&Pose, &Places, Vec3)) {
        let (rest, eyes) = made();
        let (mut gait, mut feet) = (Gait::real(), Vec3::ZERO);
        for i in 0..240 {
            let dt = 1.0 / 60.0;
            feet.z -= speed * dt;
            let eye = feet + Vec3::Y * if low { 0.92 } else { 1.62 };
            let m = Moment { eye, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel: Vec3::NEG_Z * speed, ground: true, low, sliding: false, dt };
            let pose = gait.step(&m, &rest, eyes, &|_| (0.0, Vec3::Y));
            if i > 60 {
                each(&pose, &rest, feet);
            }
        }
    }

    #[test]
    fn no_arm_lies_in_a_heavy_body() {
        let (rest, _) = made();
        let bulk = pillar(&rest, 0.27);
        for speed in [0.0, 1.4, 4.6, 8.4] {
            let (mut before, mut after) = (0.0_f32, 0.0_f32);
            walked(speed, false, |pose, _, _| {
                let deepest = |p: &Pose| (0..2).flat_map(|a| bulk.balls(p, a)).filter_map(|(at, r)| bulk.deep(p, at, r)).map(|d| d.0).fold(0.0, f32::max);
                let mut to = pose.clone();
                bulk.keep_off(&mut to, [false; 2]);
                (before, after) = (before.max(deepest(pose)), after.max(deepest(&to)));
                // Arms keep their length.
                for [_, upper, _, fore, hand] in ARMS {
                    for (a, b) in [(upper, fore), (fore, hand)] {
                        assert!((to.at[a].distance(to.at[b]) - pose.at[a].distance(pose.at[b])).abs() < 1e-4);
                    }
                }
            });
            assert!(before > 0.02 && after < 0.004, "at {speed}: {before} deep before, {after} after");
        }
    }

    /// Note 178: a gun at the belt, and the hand went through it with every step.
    #[test]
    fn a_free_arm_swings_past_a_gun_at_the_belt() {
        let (rest, _) = made();
        let slim = pillar(&rest, 0.12);
        for speed in [0.0, 1.4, 4.6, 8.4] {
            let (mut before, mut after) = (0.0_f32, 0.0_f32);
            walked(speed, false, |pose, _, _| {
                let gun = [-0.06, 0.0, 0.06].map(|z| (pose.at[HIPS] + pose.turn[HIPS] * Vec3::new(0.19, -0.06, z), 0.045));
                let deepest = |p: &Pose| slim.balls(p, 1).into_iter().filter_map(|(at, r)| Bulk::in_gear(&gun, at, r, Vec3::X)).map(|d| d.0).fold(0.0, f32::max);
                let (mut to, mut bare) = (pose.clone(), pose.clone());
                slim.keep_off_all(&mut to, [false; 2], &gun);
                slim.keep_off(&mut bare, [false; 2]);
                (before, after) = (before.max(deepest(pose)), after.max(deepest(&to)));
                // The other arm has nothing beside it.
                assert_eq!(to.at[ARMS[0][4]], bare.at[ARMS[0][4]]);
            });
            assert!(before > 0.02 && after < 0.006, "at {speed}: {before} deep before, {after} after");
        }
    }

    #[test]
    fn past_a_gun_at_the_belt_no_hand_jerks() {
        let (rest, _) = made();
        let slim = pillar(&rest, 0.12);
        for speed in [1.4, 4.6, 8.4] {
            let mut was: Option<(Vec3, Vec3)> = None;
            let (mut kept, mut deep, mut most, mut seen) = (Kept::default(), 0.0_f32, 0.0_f32, 0);
            walked(speed, false, |pose, _, feet| {
                let gun = [-0.06, 0.0, 0.06].map(|z| (pose.at[HIPS] + pose.turn[HIPS] * Vec3::new(0.19, -0.06, z), 0.045));
                let mut to = pose.clone();
                slim.keep_off_softly(&mut to, [false; 2], &gun, &mut kept, 1.0 / 60.0);
                let now = (to.at[ARMS[1][4]] - feet, pose.at[ARMS[1][4]] - feet);
                seen += 1;
                if let Some(was) = was.filter(|_| seen > 60) {
                    most = most.max(now.0.distance(was.0) - now.1.distance(was.1));
                    deep = slim.balls(&to, 1).into_iter().filter_map(|(at, r)| Bulk::in_gear(&gun, at, r, Vec3::X)).map(|d| d.0).fold(deep, f32::max);
                }
                was = Some(now);
            });
            assert!(most < 0.02 && deep < 0.02, "at {speed}: a hand goes {most} m further in a picture than without, and is {deep} deep");
        }
    }

    #[test]
    fn who_has_room_is_left_alone_and_nothing_jerks() {
        let (rest, _) = made();
        let slim = pillar(&rest, 0.10);
        walked(4.6, false, |pose, _, _| {
            let mut to = pose.clone();
            slim.keep_off(&mut to, [false; 2]);
            assert_eq!(to.at, pose.at);
        });
        let heavy = pillar(&rest, 0.27);
        let mut was: Option<[(Vec3, Vec3); 2]> = None;
        let (mut kept, mut deep, mut seen) = (Kept::default(), 0.0_f32, 0);
        walked(4.6, false, |pose, _, feet| {
            let mut to = pose.clone();
            heavy.keep_off_softly(&mut to, [false; 2], &[], &mut kept, 1.0 / 60.0);
            seen += 1;
            if seen > 60 {
                let into = (0..2).flat_map(|a| heavy.balls(&to, a)).filter_map(|(at, r)| heavy.deep(&to, at, r)).map(|d| d.0).fold(0.0, f32::max);
                deep = deep.max(into);
            }
            let now = ARMS.map(|a| (to.at[a[4]] - feet, pose.at[a[4]] - feet));
            if let Some(was) = was {
                for (n, w) in now.iter().zip(was) {
                    let (goes, went) = (n.0.distance(w.0), n.1.distance(w.1));
                    assert!(goes < went + 0.02, "a hand jumps {goes} m in a picture, {went} without");
                }
            }
            was = Some(now);
        });
        assert!(deep < 0.015, "softly it is {deep} m deep");
    }

    #[test]
    fn a_hand_that_holds_stays_where_it_is() {
        let (rest, _) = made();
        let bulk = pillar(&rest, 0.27);
        walked(0.0, false, |pose, _, _| {
            let mut to = pose.clone();
            bulk.keep_off(&mut to, [true; 2]);
            for a in ARMS {
                assert!(to.at[a[4]].distance(pose.at[a[4]]) < 1e-5);
                assert!((to.at[a[1]].distance(to.at[a[3]]) - pose.at[a[1]].distance(pose.at[a[3]])).abs() < 1e-4);
            }
        });
    }
}
