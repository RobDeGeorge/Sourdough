//! How real people walk, jog and run: their hips, back, shoulders, arms and feet over one stride, by speed. The numbers are
//! means over 71 strides of three people, `assets/things/people/strides.json`; whose they are and how they were made:
//! `docs/skeleton.md` 4b, `blender/people/bones/recorded.py`. `gait.rs` sets the feet, so nothing here can make one slide.

use std::sync::LazyLock;

use bevy::prelude::*;

use super::gait::smooth;

#[derive(serde::Deserialize)]
struct Pace {
    speed: f32,
    hips: Vec<[f32; 3]>,
    spine: Vec<[f32; 3]>,
    chest: Vec<[f32; 3]>,
    head: Vec<[f32; 3]>,
    #[serde(rename = "move")]
    shift: Vec<[f32; 3]>,
    arm: Vec<[f32; 4]>,
    foot: Vec<[f32; 3]>,
}

#[derive(serde::Deserialize)]
struct File {
    paces: Vec<Pace>,
}

static PACES: LazyLock<Vec<Pace>> = LazyLock::new(|| {
    let file: File = serde_json::from_str(include_str!("../../assets/things/people/strides.json")).expect("strides.json is made by recorded.py");
    file.paces
});

/// For each pace of the file: where in its round the foot is flat enough to bear, and where it leaves the ground. A runner's
/// foot is furthest ahead a moment before it lands.
const LANDS: [f32; 4] = [0.02, 0.03, 0.08, 0.08];
const LEAVES: [f32; 4] = [0.63, 0.62, 0.37, 0.35];
/// From one step to the next in metres, and the part of a round a foot bears, by speed. Up to 4.73 all is measured
/// on the recordings; nobody was recorded at a sprint, so 8.4 is AN ESTIMATE. Speed and step at 10.6 are the mean of 19 sprinters in
/// practice (Murphy et al. 2021, J Clin Transl Res, PMC8580521: 10.59 m/s, 2.25 m, 0.090 s on the ground). 13 is faster than anybody runs:
/// AN ESTIMATE. The parts at both are chosen so that the body goes no further over a foot, 0.85 m, than at 8.4, and no leg gets too long.
const STEPS: [(f32, f32, f32); 8] = [(0.35, 0.42, 0.68), (1.22, 0.71, 0.61), (1.59, 0.83, 0.58), (3.65, 1.34, 0.31), (4.73, 1.57, 0.28), (8.4, 2.02, 0.21), (10.6, 2.25, 0.19), (13.0, 2.55, 0.168)];
/// Up to here the steps were before anybody could go faster, in metres a second.
pub const SPRINT: f32 = 8.4;
/// How far behind the hips the middle of the way lies that a bearing foot goes under them, by pace, in metres.
const BEHIND: [f32; 4] = [0.05, 0.08, 0.10, 0.11];
/// Between these speeds a walk becomes a run: people change over at about 2 metres a second.
const RUNS: [f32; 2] = [1.9, 2.5];

/// A turn against the way one goes: yaw to the left, lean ahead, drop of the right side. Radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turned {
    pub yaw: f32,
    pub lean: f32,
    pub drop: f32,
}

impl Turned {
    /// Of a body that looks along -z when `yaw` is nought.
    pub fn quat(self, yaw: f32) -> Quat {
        Quat::from_rotation_y(yaw + self.yaw) * Quat::from_rotation_x(-self.lean) * Quat::from_rotation_z(-self.drop)
    }
}

/// Where an upper arm and a fore-arm point: x to the right, y up, ahead is -z.
#[derive(Clone, Copy, Debug, Default)]
pub struct Swing {
    pub upper: Vec3,
    pub fore: Vec3,
    /// How far the elbow is bent.
    pub bend: f32,
}

/// The body at one moment. Feet are not in it: `foot`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stride {
    pub hips: Turned,
    pub spine: Turned,
    pub chest: Turned,
    pub head: Turned,
    /// Where the hips are beside the even path: right, up, back, in parts of the leg.
    pub shift: Vec3,
    /// Left and right.
    pub arms: [Swing; 2],
}

fn steps(speed: f32) -> (f32, f32) {
    let (first, last) = (STEPS[0], STEPS[STEPS.len() - 1]);
    if speed <= first.0 {
        return (first.1, first.2);
    }
    for w in STEPS.windows(2) {
        if speed < w[1].0 {
            // Feet leave the ground earlier only once one runs, not little by little.
            let t = (speed - w[0].0) / (w[1].0 - w[0].0);
            let runs = if w[0].0 < RUNS[0] && w[1].0 > RUNS[1] { smooth(RUNS[0], RUNS[1], speed) } else { t };
            return (w[0].1.lerp(w[1].1, t), w[0].2.lerp(w[1].2, runs));
        }
    }
    (last.1, last.2)
}

/// How long the legs of the three were, hip to ankle: whoever has shorter ones takes shorter steps, and more of them.
pub const LEG: f32 = 0.88;

/// From one step to the next, in metres, for legs like theirs.
pub fn step_long(speed: f32) -> f32 {
    steps(speed).0
}

/// The pace at which others take steps this much shorter, `part` of theirs at `speed`: whoever takes short steps goes like
/// somebody slower, only more often. That is what age does to a walk.
pub fn like(speed: f32, part: f32) -> f32 {
    if part >= 1.0 {
        return speed;
    }
    let (goal, mut low, mut high) = (step_long(speed) * part, 0.0, speed);
    for _ in 0..14 {
        let mid = (low + high) * 0.5;
        if step_long(mid) < goal { low = mid } else { high = mid }
    }
    high
}

/// The part of its round a foot is on the ground.
pub fn bears_for(speed: f32) -> f32 {
    steps(speed).1
}

/// How far hips and chest lean ahead on the whole, by pace. The recordings of the slowest pace are of people whose markers sat
/// a little askew when they stood, so there these are set by hand: upright. The rest is as measured.
const HIPS_LEAN: [f32; 4] = [0.0, 0.01, 0.10, 0.09];
const CHEST_LEAN: [f32; 4] = [0.03, 0.075, 0.30, 0.31];

/// How much lower than in standing the hips are on the whole, in parts of the leg: measured, by pace.
const LOWER: [f32; 4] = [0.036, 0.052, 0.089, 0.105];

pub fn lower(speed: f32) -> f32 {
    let [by] = mixed(speed, |_, i| [LOWER[i]]);
    by
}

/// How far behind the hips a foot is half way through bearing.
pub fn behind(speed: f32) -> f32 {
    let [by] = mixed(speed, |_, i| [BEHIND[i]]);
    by * smooth(0.0, 1.2, speed)
}

/// The two paces of the file a speed lies between, and how much of the second. Never half a walk and half a run for long.
fn between(speed: f32) -> (usize, usize, f32) {
    let v = |i: usize| PACES[i].speed;
    if speed < v(1) {
        (0, 1, ((speed - v(0)) / (v(1) - v(0))).clamp(0.0, 1.0))
    } else if speed < v(2) {
        (1, 2, smooth(RUNS[0], RUNS[1], speed))
    } else {
        (2, 3, ((speed - v(2)) / (v(3) - v(2))).clamp(0.0, 1.0))
    }
}

/// A closed curve through evenly spaced points, without corners.
fn along<const N: usize>(all: &[[f32; N]], round: f32) -> [f32; N] {
    let n = all.len();
    let x = round.rem_euclid(1.0) * n as f32;
    let (i, t) = (x as usize % n, x.fract());
    let [a, b, c, d] = [all[(i + n - 1) % n], all[i], all[(i + 1) % n], all[(i + 2) % n]];
    std::array::from_fn(|k| b[k] + 0.5 * t * (c[k] - a[k] + t * (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k] + t * (3.0 * (b[k] - c[k]) + d[k] - a[k]))))
}

fn mixed<const N: usize>(speed: f32, of: impl Fn(&'static Pace, usize) -> [f32; N]) -> [f32; N] {
    let (a, b, t) = between(speed);
    let (x, y) = (of(&PACES[a], a), of(&PACES[b], b));
    std::array::from_fn(|k| x[k].lerp(y[k], t))
}

/// `phase` is nought when the left foot is set down.
pub fn at(phase: f32, speed: f32) -> Stride {
    let turned = |of: fn(&'static Pace) -> &'static Vec<[f32; 3]>| {
        let [yaw, lean, drop] = mixed(speed, |p, i| along(of(p), phase + LANDS[i]));
        Turned { yaw, lean, drop }
    };
    let arm = |leg: f32| {
        let [ahead, out, bend, fore_out] = mixed(speed, |p, i| along(&p.arm, phase + leg + LANDS[i]));
        let side = if leg == 0.0 { -1.0 } else { 1.0 };
        let points = |ahead: f32, out: f32| Vec3::new(side * out.sin(), -out.cos() * ahead.cos(), -out.cos() * ahead.sin());
        // As much as the elbow bends that is not sideways, the fore-arm is further ahead than the upper arm.
        let across = (bend.cos() - out.sin() * fore_out.sin()) / (out.cos() * fore_out.cos()).max(0.1);
        Swing { upper: points(ahead, out), fore: points(ahead + across.clamp(-1.0, 1.0).acos(), fore_out), bend }
    };
    let leaning = |mut t: Turned, of: fn(&'static Pace) -> &'static Vec<[f32; 3]>, by: [f32; 4]| {
        let [off] = mixed(speed, |p, i| [by[i] - of(p).iter().map(|v| v[1]).sum::<f32>() / of(p).len() as f32]);
        t.lean += off;
        t
    };
    let [left, up, on] = mixed(speed, |p, i| {
        let mean = p.shift.iter().map(|s| s[1]).sum::<f32>() / p.shift.len() as f32;
        let [x, y, z] = along(&p.shift, phase + LANDS[i]);
        [x, y - mean, z]
    });
    Stride {
        hips: leaning(turned(|p| &p.hips), |p| &p.hips, HIPS_LEAN),
        spine: turned(|p| &p.spine),
        chest: leaning(turned(|p| &p.chest), |p| &p.chest, CHEST_LEAN),
        head: turned(|p| &p.head),
        shift: Vec3::new(-left, up, -on),
        arms: [arm(0.0), arm(0.5)],
    }
}

/// How far a foot is tipped, heel up, in radians; how high its ankle is above where it stands, and how far ahead of the hips, in
/// parts of the leg.
/// `round` is nought when it is set down; it bears for `share` of it.
pub fn foot(round: f32, share: f32, speed: f32) -> (f32, f32, f32) {
    let [heel, high, ahead] = mixed(speed, |p, i| {
        let (lands, leaves) = (LANDS[i], LEAVES[i]);
        let there = if round < share { lands + (leaves - lands) * round / share } else { leaves + (1.0 + lands - leaves) * (round - share) / (1.0 - share) };
        along(&p.foot, there)
    });
    (heel, high.max(0.0), ahead)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_left_half_is_the_mirror_of_the_right() {
        for speed in [1.0, 1.4, 2.2, 4.6, 8.4] {
            for i in 0..20 {
                let (a, b) = (at(i as f32 / 20.0, speed), at(i as f32 / 20.0 + 0.5, speed));
                assert!((a.hips.yaw + b.hips.yaw).abs() < 0.02 && (a.chest.drop + b.chest.drop).abs() < 0.02, "{speed} {i}");
                assert!((a.shift.x + b.shift.x).abs() < 0.01 && (a.arms[0].upper.z - b.arms[1].upper.z).abs() < 1e-3 && (a.arms[0].upper.x + b.arms[1].upper.x).abs() < 1e-3, "{speed} {i}");
            }
        }
    }

    #[test]
    fn shoulders_turn_against_the_hips_and_the_head_keeps_still() {
        let of = |f: fn(&Stride) -> f32| (0..40).map(|i| f(&at(i as f32 / 40.0, 4.6))).collect::<Vec<_>>();
        let (hips, chest, head) = (of(|s| s.hips.yaw), of(|s| s.chest.yaw), of(|s| s.head.yaw));
        assert!(hips.iter().zip(&chest).map(|(a, b)| a * b).sum::<f32>() < 0.0);
        let most = |v: &[f32]| v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(most(&head) < 0.05 && most(&chest) > 0.18 && most(&hips) > 0.12);
    }

    #[test]
    fn nothing_jumps_when_one_goes_faster() {
        for i in 0..840 {
            let v = i as f32 / 100.0;
            let (a, b) = (at(0.3, v), at(0.3, v + 0.01));
            assert!((a.chest.lean - b.chest.lean).abs() < 0.02 && a.arms[0].fore.distance(b.arms[0].fore) < 0.06, "{v}");
            assert!((step_long(v) - step_long(v + 0.01)).abs() < 0.01 && (bears_for(v) - bears_for(v + 0.01)).abs() < 0.02, "{v}");
        }
    }

    #[test]
    fn a_bearing_foot_lies_flat_and_a_lifted_one_clears_the_ground() {
        for speed in [1.3, 4.6] {
            let share = bears_for(speed);
            assert!(foot(share * 0.45, share, speed).0.abs() < 0.30, "{speed}");
            assert!(foot(share, share, speed).0 > 0.35 && foot(share + (1.0 - share) * 0.5, share, speed).1 > 0.08, "{speed}");
        }
    }
}
