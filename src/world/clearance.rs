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
/// Half as thick as a hand is, and how far beyond the wrist it is looked at.
const HAND: f32 = 0.024;
const PALM: [f32; 2] = [0.05, 0.11];
/// Where along the fore-arm it is looked at.
const FORE: [f32; 5] = [0.12, 0.35, 0.58, 0.80, 1.0];
/// Further than this no arm goes out for a body's sake, radians.
const MOST: f32 = 0.75;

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
}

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
    /// From all that is worn: its points as made, and the bones that pull them.
    pub fn of<'a>(cloth: impl Iterator<Item = (&'a [[f32; 3]], &'a [[u16; 4]], &'a [[f32; 4]])>, rest: &Places) -> Self {
        let mut on: Vec<Vec<Vec3>> = vec![vec![]; rest.len()];
        for (points, index, weight) in cloth {
            for ((p, i), w) in points.iter().zip(index).zip(weight) {
                let bone = mine(i, w);
                on[bone].push(Vec3::from(*p) - rest[bone]);
            }
        }
        let mut out = Self::default();
        for bone in [HIPS, SPINE, CHEST, LEGS[0][1], LEGS[1][1]] {
            // Thighs go with their half at the hip.
            let mut points = std::mem::take(&mut on[bone]);
            for leg in LEGS.iter().filter(|l| l[1] == bone) {
                points.extend(on[leg[0]].iter().map(|p| *p + rest[leg[0]] - rest[bone]));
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
        out
    }

    /// How deep a ball lies in the body, and the way out.
    fn deep(&self, pose: &Pose, at: Vec3, round: f32) -> Option<(f32, Vec3)> {
        let mut worst: Option<(f32, Vec3)> = None;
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
            if deep > 0.0 && worst.is_none_or(|w| deep > w.0) {
                let out = if r > 1e-4 { flat / r } else { Vec2::X };
                worst = Some((deep, pose.turn[part.bone] * Vec3::new(out.x, 0.0, out.y)));
            }
        }
        worst
    }

    /// The balls an arm is looked at by: where, and how thick.
    fn balls(&self, pose: &Pose, rest: &Places, arm: usize) -> [(Vec3, f32); FORE.len() + PALM.len()] {
        let [_, _, _, fore, hand] = ARMS[arm];
        let way = (rest[hand] - rest[fore]).normalize_or(Vec3::NEG_Y);
        std::array::from_fn(|k| match FORE.get(k) {
            Some(at) => (pose.at[fore].lerp(pose.at[hand], *at), self.sleeve[k]),
            None => (pose.at[hand] + pose.turn[hand] * way * PALM[k - FORE.len()], HAND),
        })
    }

    /// Turns the arms of a pose out of the body. `fixed` says which hands stay where they are.
    pub fn keep_off(&self, pose: &mut Pose, rest: &Places, fixed: [bool; 2]) {
        if self.parts.is_empty() {
            return;
        }
        for arm in 0..2 {
            let [half, upper, elbow_half, fore, hand] = ARMS[arm];
            let shoulder = pose.at[upper];
            let mut gone = 0.0;
            for _ in 0..14 {
                let worst = self
                    .balls(pose, rest, arm)
                    .into_iter()
                    .take(if fixed[arm] { 3 } else { usize::MAX })
                    .filter_map(|(at, round)| self.deep(pose, at, round).map(|(deep, out)| (deep, out, at)))
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((deep, out, at)) = worst.filter(|w| w.0 > 0.0005 && gone < MOST) else { break };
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
                for bone in [upper, fore, hand] {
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
                    let deepest = |p: &Pose| self.balls(p, rest, arm).into_iter().filter_map(|(at, round)| self.deep(p, at, round)).map(|d| d.0).fold(0.0, f32::max);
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
                pose.turn[half] = pose.turn[CHEST].slerp(pose.turn[upper], 0.5);
                pose.turn[elbow_half] = pose.turn[upper].slerp(pose.turn[fore], 0.5);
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
        Bulk::of([(&points[..], &index[..], &weight[..])].into_iter(), rest)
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
            walked(speed, false, |pose, rest, _| {
                let deepest = |p: &Pose| (0..2).flat_map(|a| bulk.balls(p, rest, a)).filter_map(|(at, r)| bulk.deep(p, at, r)).map(|d| d.0).fold(0.0, f32::max);
                let mut to = pose.clone();
                bulk.keep_off(&mut to, rest, [false; 2]);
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

    #[test]
    fn who_has_room_is_left_alone_and_nothing_jerks() {
        let (rest, _) = made();
        let slim = pillar(&rest, 0.10);
        walked(4.6, false, |pose, rest, _| {
            let mut to = pose.clone();
            slim.keep_off(&mut to, rest, [false; 2]);
            assert_eq!(to.at, pose.at);
        });
        let heavy = pillar(&rest, 0.27);
        let mut was: Option<[(Vec3, Vec3); 2]> = None;
        walked(4.6, false, |pose, rest, feet| {
            let mut to = pose.clone();
            heavy.keep_off(&mut to, rest, [false; 2]);
            let now = ARMS.map(|a| (to.at[a[4]] - feet, pose.at[a[4]] - feet));
            if let Some(was) = was {
                for (n, w) in now.iter().zip(was) {
                    let (goes, went) = (n.0.distance(w.0), n.1.distance(w.1));
                    assert!(goes < went + 0.02, "a hand jumps {goes} m in a picture, {went} without");
                }
            }
            was = Some(now);
        });
    }

    #[test]
    fn a_hand_that_holds_stays_where_it_is() {
        let (rest, _) = made();
        let bulk = pillar(&rest, 0.27);
        walked(0.0, false, |pose, rest, _| {
            let mut to = pose.clone();
            bulk.keep_off(&mut to, rest, [true; 2]);
            for a in ARMS {
                assert!(to.at[a[4]].distance(pose.at[a[4]]) < 1e-5);
                assert!((to.at[a[1]].distance(to.at[a[3]]) - pose.at[a[1]].distance(pose.at[a[3]])).abs() < 1e-4);
            }
        });
    }
}
