//! What a body can do: how far joints go, how a back shares out a bend, how a shoulder rises with its arm, where an elbow
//! goes, and whether somebody would fall over. Arithmetic only, with tests; `docs/skeleton.md` says why. Nothing in the game
//! uses it yet, so it is built for the tests alone.
//!
//! Axes as in `gait.rs`: x to the right, y up, ahead is -z; arms and legs were made hanging. Side is -1 left, 1 right.

use bevy::prelude::*;

use super::gait::{ARMS, HEAD, HIPS, LEGS, NECK, Places, knee};

/// Measured on 674 healthy people, ages 20 to 44, the smaller of women and men: CDC, see the page. Degrees.
pub const KNEE: f32 = 138.0;
pub const ELBOW: f32 = 145.0;
const SHOULDER_UP: f32 = 169.0;
const HIP_AHEAD: f32 = 130.0;
const HIP_BACK: f32 = 17.0;
/// The US rules for rating injuries, "normal": how far a back bends, apart from the hips.
const BACK: f32 = 45.0;
/// Measured on 206 healthy adults about 23 years old, the smaller of women and men: Svenningsen and others 1989. Turned in, turned out.
const HIP_OUT: f32 = 40.0;
const HIP_IN: f32 = 29.0;
const HIP_TWIST: [f32; 2] = [38.0, 41.0];
/// ESTIMATES, not checked at a source: common textbook values.
const SHOULDER_BACK: f32 = 50.0;
const SHOULDER_IN: f32 = 40.0;
const SHOULDER_TWIST: [f32; 2] = [70.0, 90.0];
/// So much of an arm's way up is the shoulder blade's, once it is this far up. Measured with pins in
/// the bone of 12 people: one part to 2.3 of the shoulder joint's own (Braman and others 2009).
const BLADE: f32 = 0.3;
const BLADE_FROM: f32 = 30.0;
/// The collar bone does half of what the blade does; ahead and back it goes this far. Set by eye, against photographs.
const COLLAR: f32 = 0.55;
const COLLAR_AHEAD: f32 = 18.0;

/// Up to 85 parts in 100 a joint is free, then it gives way less and less, and never gets past its end.
pub fn soft(x: f32, end: f32) -> f32 {
    let (free, rest) = (end * 0.85, end * 0.15);
    if x <= free { x } else { free + rest * (1.0 - (-(x - free) / rest).exp()) }
}

/// A turn as one about `axis` first and then one that tips the axis: (tips, twist).
pub fn swing_twist(turn: Quat, axis: Vec3) -> (Quat, Quat) {
    let about = axis * turn.xyz().dot(axis);
    let long = (about.length_squared() + turn.w * turn.w).sqrt();
    // Tipped right over there is no telling: then it is not twisted.
    let twist = if long < 1e-4 { Quat::IDENTITY } else { Quat::from_xyzw(about.x / long, about.y / long, about.z / long, turn.w / long) };
    (turn * twist.inverse(), twist)
}

/// Half of a twist, for the bone in the middle of a fore-arm or a thigh: `far` is how the end is turned, `near` the beginning.
pub fn half_twist(near: Quat, far: Quat, axis: Vec3) -> Quat {
    let (_, twist) = swing_twist(near.inverse() * far, axis);
    near * Quat::IDENTITY.slerp(twist, 0.5)
}

/// A joint that goes all ways, as far as this. Radians.
#[derive(Clone, Copy, Debug)]
pub struct Ball {
    ahead: f32,
    back: f32,
    out: f32,
    inwards: f32,
    /// Turned inwards, outwards.
    twist: [f32; 2],
}

impl Ball {
    pub fn hip() -> Self {
        Self::degrees([HIP_AHEAD, HIP_BACK, HIP_OUT, HIP_IN], HIP_TWIST)
    }

    pub fn shoulder() -> Self {
        Self::degrees([SHOULDER_UP, SHOULDER_BACK, SHOULDER_UP, SHOULDER_IN], SHOULDER_TWIST)
    }

    fn degrees(ways: [f32; 4], twist: [f32; 2]) -> Self {
        let [ahead, back, out, inwards] = ways.map(f32::to_radians);
        Self { ahead, back, out, inwards, twist: twist.map(f32::to_radians) }
    }

    /// The end of its way for a limb that points this way. Between two ways the end lies on an ellipse.
    fn end(&self, points: Vec3, side: f32) -> f32 {
        let (z, x) = (-points.z, points.x * side);
        let long = z.hypot(x).max(1e-5);
        let (z, x) = (z / long, x / long);
        1.0 / (z / if z > 0.0 { self.ahead } else { self.back }).hypot(x / if x > 0.0 { self.out } else { self.inwards })
    }

    /// The nearest turn a body can do. `turn` is as seen from the hips or the chest.
    pub fn hold(&self, turn: Quat, side: f32) -> Quat {
        let (_, twist) = swing_twist(turn, Vec3::Y);
        let points = turn * Vec3::NEG_Y;
        let far = Vec3::NEG_Y.angle_between(points);
        let about = Vec3::NEG_Y.cross(points).normalize_or(Vec3::X);
        let tips = Quat::from_axis_angle(about, soft(far, self.end(points, side)));
        // Of the right one, outwards is clockwise from above: below zero.
        let twist = if twist.w < 0.0 { -twist } else { twist };
        let by = 2.0 * twist.y.atan2(twist.w) * side;
        let by = if by > 0.0 { soft(by, self.twist[0]) } else { -soft(-by, self.twist[1]) };
        tips * Quat::from_rotation_y(by * side)
    }
}

/// How near an ankle can come to its hip, or a wrist to its shoulder, when the joint between bends so many degrees at most.
pub fn nearest(upper: f32, lower: f32, bends: f32) -> f32 {
    (upper * upper + lower * lower + 2.0 * upper * lower * bends.to_radians().cos()).max(0.0).sqrt()
}

/// Who bends down so far does part of it in the hips and part in the back: (hips, back), radians, together what was asked.
pub fn bow(by: f32) -> (f32, f32) {
    let back = by.signum() * soft(by.abs() * 0.5, BACK.to_radians());
    (by - back, back)
}

/// The turns of both spine bones and the chest: what lies between hips and chest is shared out, so that a back is round.
pub fn back(hips: Quat, chest: Quat) -> [Quat; 3] {
    [0.30, 0.65, 1.0].map(|part| hips.slerp(chest, part))
}

/// How collar bone and blade turn, seen from the chest, for an upper arm that points there (also from the chest).
pub fn girdle(points: Vec3, side: f32) -> (Quat, Quat) {
    let points = points.normalize_or(Vec3::NEG_Y);
    let up = Vec3::NEG_Y.angle_between(points);
    let over = up - BLADE_FROM.to_radians();
    // It begins softly: no jerk where the blade joins in.
    let blade = BLADE * 0.5 * (over + over.hypot(0.25));
    let ahead = -points.z * COLLAR_AHEAD.to_radians();
    let collar = Quat::from_rotation_z(side * blade * COLLAR) * Quat::from_rotation_y(side * ahead);
    (collar, Quat::from_rotation_z(side * blade) * Quat::from_rotation_y(side * ahead))
}

/// An arm as it was made, from where the collar bone begins at the breast bone.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub collar: Vec3,
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
    pub side: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub collar: Quat,
    pub blade: Quat,
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
}

impl Arm {
    /// Brings the wrist to a place, all of it as seen from the chest. The shoulder comes along, so it has to be asked where
    /// the arm points, and that again hangs on the shoulder: after a few rounds it stands still.
    pub fn reach(&self, wrist: Vec3, pole: Vec3) -> Reach {
        let (upper, lower) = (self.elbow.distance(self.shoulder), self.wrist.distance(self.elbow));
        let mut points = self.elbow - self.shoulder;
        let mut out = Reach { collar: Quat::IDENTITY, blade: Quat::IDENTITY, shoulder: self.shoulder, elbow: self.elbow, wrist: self.wrist };
        for _ in 0..6 {
            (out.collar, out.blade) = girdle(points, self.side);
            out.shoulder = self.collar + out.collar * (self.shoulder - self.collar);
            let to = wrist - out.shoulder;
            let near = nearest(upper, lower, ELBOW);
            let wrist = if to.length() < near { out.shoulder + to.normalize_or(Vec3::NEG_Z) * near } else { wrist };
            (out.elbow, out.wrist) = knee(out.shoulder, wrist, upper, lower, pole);
            points = out.elbow - out.shoulder;
        }
        out
    }
}

/// Parts of the weight, by textbook (Winter, after Dempster): ESTIMATES, not checked at a source.
/// Trunk 49.7, head and neck 8.1, and of each: upper arm 2.8, fore-arm 1.6, hand 0.6, thigh 10, shin 4.65, foot 1.45.
pub fn middle_of_weight(at: &Places) -> Vec3 {
    let mut sum = at[HIPS].lerp(at[NECK], 0.5) * 49.7 + at[HEAD] * 8.1;
    for arm in ARMS {
        let [_, upper, _, fore, hand] = arm;
        sum += at[upper].lerp(at[fore], 0.44) * 2.8 + at[fore].lerp(at[hand], 0.43) * 1.6 + at[hand] * 0.6;
    }
    for leg in LEGS {
        let [_, thigh, _, shin, foot, toe] = leg;
        sum += at[thigh].lerp(at[shin], 0.43) * 10.0 + at[shin].lerp(at[foot], 0.43) * 4.65 + at[foot].lerp(at[toe], 0.5) * 1.45;
    }
    sum / 100.0
}

/// Whoever stands does not fall while the middle of the weight is over the feet. How far the hips have to go for that,
/// level, when the feet stay: trunk, head and arms go along whole, thighs by about half and shins by a fifth.
pub fn to_balance(at: &Places) -> Vec3 {
    let feet = LEGS.iter().map(|l| at[l[4]].lerp(at[l[5]], 0.45)).sum::<Vec3>() * 0.5;
    const ALONG: f32 = (49.7 + 8.1 + 2.0 * (2.8 + 1.6 + 0.6) + 2.0 * (10.0 * 0.78 + 4.65 * 0.28)) / 100.0;
    (feet - middle_of_weight(at)).with_y(0.0) / ALONG
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::gait::CHEST;
    use std::f32::consts::PI;

    const RIGHT: Arm = Arm { collar: Vec3::new(0.02, 0.20, -0.03), shoulder: Vec3::new(0.18, 0.18, 0.0), elbow: Vec3::new(0.21, -0.11, 0.01), wrist: Vec3::new(0.24, -0.36, -0.03), side: 1.0 };

    fn mirrored(a: &Arm) -> Arm {
        let m = |v: Vec3| v * Vec3::new(-1.0, 1.0, 1.0);
        Arm { collar: m(a.collar), shoulder: m(a.shoulder), elbow: m(a.elbow), wrist: m(a.wrist), side: -a.side }
    }

    #[test]
    fn a_joint_is_free_then_gives_way_and_never_passes_its_end() {
        assert_eq!(soft(0.5, 1.0), 0.5);
        let mut was = 0.0;
        for i in 1..400 {
            let now = soft(i as f32 * 0.01, 1.0);
            assert!(now >= was && now <= 1.0 && now - was < 0.0101, "{i}");
            was = now;
        }
    }

    #[test]
    fn a_turn_comes_apart_and_together_again() {
        for i in 0..200 {
            let f = i as f32;
            let turn = Quat::from_euler(EulerRot::YXZ, f * 0.7, f * 0.31, f * 0.13);
            let (tips, twist) = swing_twist(turn, Vec3::Y);
            assert!((tips * twist).angle_between(turn) < 2e-3);
            assert!((twist * Vec3::Y).distance(Vec3::Y) < 1e-3);
        }
        let half = half_twist(Quat::IDENTITY, Quat::from_rotation_y(1.2), Vec3::Y);
        assert!(half.angle_between(Quat::from_rotation_y(0.6)) < 1e-3);
    }

    #[test]
    fn what_a_hip_can_do_is_left_alone_and_the_rest_held() {
        for side in [-1.0, 1.0] {
            let hip = Ball::hip();
            // Ahead is a turn about +x: what hangs down goes to -z.
            let sits = Quat::from_rotation_x(90f32.to_radians());
            assert!((sits * Vec3::NEG_Y).z < -0.99);
            assert!(hip.hold(sits, side).angle_between(sits) < 2e-3);
            for (turn, end) in [
                (Quat::from_rotation_x(3.0), HIP_AHEAD),
                (Quat::from_rotation_x(-1.5), HIP_BACK),
                (Quat::from_rotation_z(side * 1.5), HIP_OUT),
                (Quat::from_rotation_z(-side * 1.5), HIP_IN),
            ] {
                let far = Vec3::NEG_Y.angle_between(hip.hold(turn, side) * Vec3::NEG_Y).to_degrees();
                assert!(far <= end + 0.1 && far > end * 0.9, "{far} of {end}");
            }
        }
    }

    #[test]
    fn left_and_right_are_alike() {
        let mirror = |q: Quat| Quat::from_xyzw(q.x, -q.y, -q.z, q.w);
        for i in 0..200 {
            let f = i as f32;
            let turn = Quat::from_euler(EulerRot::XYZ, (f * 0.7).sin() * 1.5, (f * 0.31).sin(), (f * 0.13).sin() * 1.2);
            let (right, left) = (Ball::shoulder().hold(turn, 1.0), Ball::shoulder().hold(mirror(turn), -1.0));
            assert!(mirror(right).angle_between(left) < 3e-3, "{i}");
        }
        let pole = Vec3::new(0.3, -1.0, 0.4);
        let (r, l) = (RIGHT.reach(Vec3::new(0.3, 0.6, -0.2), pole), mirrored(&RIGHT).reach(Vec3::new(-0.3, 0.6, -0.2), pole * Vec3::new(-1.0, 1.0, 1.0)));
        assert!((r.elbow * Vec3::new(-1.0, 1.0, 1.0)).distance(l.elbow) < 1e-4);
    }

    #[test]
    fn the_shoulder_rises_with_the_arm_and_rests_when_it_hangs() {
        let pole = Vec3::new(0.3, 0.0, -1.0);
        let hangs = RIGHT.reach(RIGHT.wrist, Vec3::Z);
        assert!(hangs.shoulder.distance(RIGHT.shoulder) < 0.01, "{}", hangs.shoulder.distance(RIGHT.shoulder));
        let up = RIGHT.reach(Vec3::new(0.22, 0.85, 0.0), pole);
        let rise = up.shoulder.y - RIGHT.shoulder.y;
        assert!((0.05..0.10).contains(&rise), "{rise}");
        let blade = 2.0 * up.blade.w.abs().min(1.0).acos();
        assert!((40.0..60.0).contains(&blade.to_degrees()), "{}", blade.to_degrees());
    }

    #[test]
    fn an_arm_that_goes_up_has_no_jerk_and_keeps_its_length() {
        let (upper, lower) = (RIGHT.elbow.distance(RIGHT.shoulder), RIGHT.wrist.distance(RIGHT.elbow));
        let mut was: Option<Reach> = None;
        for i in 0..=300 {
            let a = i as f32 / 300.0 * PI * 0.95;
            let r = RIGHT.reach(RIGHT.shoulder + Vec3::new(0.05, -a.cos(), -a.sin()) * 0.50, Vec3::new(1.0, -0.4, 0.3));
            assert!((r.elbow.distance(r.shoulder) - upper).abs() < 1e-3 && (r.wrist.distance(r.elbow) - lower).abs() < 2e-3, "{i}");
            if let Some(was) = was {
                assert!(r.shoulder.distance(was.shoulder) < 0.002 && r.elbow.distance(was.elbow) < 0.02, "{i}: {} {}", r.shoulder.distance(was.shoulder), r.elbow.distance(was.elbow));
            }
            was = Some(r);
        }
    }

    #[test]
    fn with_the_pole_along_the_cuff_the_elbow_lies_behind_the_glove() {
        // The sword right up: the hand over the head, its cuff looking down, back and out.
        let (wrist, cuff) = (Vec3::new(0.20, 0.62, -0.25), Vec3::new(0.35, -0.8, 0.45).normalize());
        let off = |pole: Vec3| {
            let r = RIGHT.reach(wrist, pole);
            (r.elbow - r.wrist).normalize().angle_between(cuff)
        };
        let best = off(cuff);
        for i in 0..36 {
            let a = i as f32 / 36.0 * PI * 2.0;
            let (x, y) = cuff.any_orthonormal_pair();
            assert!(best <= off(x * a.cos() + y * a.sin()) + 0.03, "{i}");
        }
    }

    #[test]
    fn no_elbow_and_no_knee_folds_flat() {
        let r = RIGHT.reach(RIGHT.shoulder + Vec3::new(0.0, 0.0, -0.03), Vec3::NEG_Y);
        let bent = (r.elbow - r.shoulder).angle_between(r.wrist - r.elbow).to_degrees();
        assert!(bent <= ELBOW + 0.5, "{bent}");
        assert!(nearest(0.42, 0.42, KNEE) > 0.29);
    }

    #[test]
    fn a_back_is_round_and_the_hips_do_the_rest() {
        for by in [0.2f32, 0.8, 1.5, 2.0] {
            let (hips, spine) = bow(by);
            assert!((hips + spine - by).abs() < 1e-5 && spine.to_degrees() <= BACK);
        }
        let (hips, chest) = (Quat::from_rotation_x(-0.4), Quat::from_rotation_x(-1.1));
        let bones = back(hips, chest);
        let mut was = hips;
        for bone in bones {
            let kink = was.angle_between(bone).to_degrees();
            assert!(kink > 8.0 && kink < 16.0, "{kink}");
            was = bone;
        }
        assert!(was.angle_between(chest) < 1e-3);
    }

    /// Somebody of 1.72 m, standing: enough to weigh.
    fn stands() -> Places {
        let mut at = [Vec3::ZERO; 27];
        (at[HIPS], at[1], at[CHEST], at[NECK], at[HEAD]) = (Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.0, 1.05, 0.0), Vec3::new(0.0, 1.20, 0.0), Vec3::new(0.0, 1.45, 0.0), Vec3::new(0.0, 1.58, -0.02));
        for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let p = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
            let ([a, b, c, d, e], [f, g, h, k, l, m]) = (ARMS[i], LEGS[i]);
            (at[a], at[b], at[c], at[d], at[e]) = (p(0.18, 1.38, 0.0), p(0.18, 1.38, 0.0), p(0.21, 1.09, 0.0), p(0.21, 1.09, 0.0), p(0.24, 0.84, -0.03));
            (at[f], at[g], at[h], at[k], at[l], at[m]) = (p(0.09, 0.90, 0.0), p(0.09, 0.90, 0.0), p(0.10, 0.49, 0.0), p(0.10, 0.49, 0.0), p(0.10, 0.08, 0.03), p(0.11, 0.02, -0.12));
        }
        at
    }

    /// Hips there, the trunk leaning ahead by so much, arms ahead; the feet stay.
    fn bent(hips: Vec3, lean: f32) -> Places {
        let made = stands();
        let mut at = made;
        let turn = Quat::from_rotation_x(-lean);
        for bone in [HIPS, 1, CHEST, NECK, HEAD].into_iter().chain(ARMS.into_iter().flatten()) {
            at[bone] = hips + turn * (made[bone] - made[HIPS]);
        }
        for [half, thigh, knee_half, shin, foot, _] in LEGS {
            at[thigh] = hips + made[thigh] - made[HIPS];
            let (bend, _) = knee(at[thigh], at[foot], 0.41, 0.41, Vec3::NEG_Z);
            (at[half], at[shin], at[knee_half]) = (at[thigh], bend, bend);
        }
        at
    }

    #[test]
    fn whoever_stands_stands_and_whoever_bends_puts_the_hips_back() {
        assert!(to_balance(&stands()).length() < 0.06, "{}", to_balance(&stands()));
        let shift = to_balance(&bent(Vec3::new(0.0, 0.93, 0.0), 1.2));
        assert!(shift.z > 0.08, "bent down the hips go back: {shift}");
        for (height, lean) in [(0.93, 1.2), (0.60, 0.7), (0.35, 0.5)] {
            let mut hips = Vec3::new(0.0, height, 0.10);
            for _ in 0..3 {
                hips += to_balance(&bent(hips, lean));
            }
            let left = to_balance(&bent(hips, lean)).length();
            assert!(left < 0.01, "at {height}: {left}");
        }
    }
}
