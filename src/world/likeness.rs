//! How like the recording the body moves that one sees: whatever lies between a take and the picture (feet set to the ground,
//! blending, shoulders, hands that hold something) may stiffen it again, a little each, and nobody would know where it went.
//! Arithmetic only, with tests. It looks at where the joints are, so it does not matter how they got there.

use bevy::prelude::*;

use super::gait::{ARMS, HIPS, LEGS, NECK, Places, facing};

pub const PARTS: [&str; 6] = ["knees", "hips", "elbows", "shoulders", "trunk", "twist"];

/// What the joints do, in degrees, left and right after each other where there are two.
struct Bent {
    knees: [f32; 2],
    elbows: [f32; 2],
    /// Which way thighs, upper arms and trunk point, seen by whoever it is.
    thighs: [Vec3; 2],
    arms: [Vec3; 2],
    trunk: Vec3,
    /// How far the shoulders are turned against the hips, to the left.
    twist: f32,
}

fn bent(at: &Places, yaw: f32) -> Bent {
    let back = facing(yaw).inverse();
    let way = |from: usize, to: usize| (back * (at[to] - at[from])).normalize_or(Vec3::NEG_Y);
    let bend = |a: usize, b: usize, c: usize| way(a, b).angle_between(way(b, c)).to_degrees();
    let across = |l: usize, r: usize| {
        let v = way(l, r);
        f32::atan2(-v.z, v.x)
    };
    Bent {
        knees: LEGS.map(|[_, thigh, _, shin, foot, _]| bend(thigh, shin, foot)),
        elbows: ARMS.map(|[_, upper, _, fore, hand]| bend(upper, fore, hand)),
        thighs: LEGS.map(|[_, thigh, _, shin, ..]| way(thigh, shin)),
        arms: ARMS.map(|[_, upper, _, fore, _]| way(upper, fore)),
        trunk: way(HIPS, NECK),
        twist: super::gait::wrap(across(ARMS[0][1], ARMS[1][1]) - across(LEGS[0][1], LEGS[1][1])).to_degrees(),
    }
}

/// How far ahead something points, in degrees: what swings when one walks.
fn ahead(v: Vec3) -> f32 {
    f32::atan2(-v.z, v.y.abs()).to_degrees()
}

/// One joint over many pictures: how far it is off, and how much it moves beside how much it should.
#[derive(Clone, Debug, Default)]
struct Part {
    off: Vec<f32>,
    /// Sum and sum of squares of the angle, of what is seen and of the take; one pair for each side.
    seen: [[f64; 2]; 2],
    take: [[f64; 2]; 2],
    times: f64,
}

impl Part {
    fn add(&mut self, off: [f32; 2], seen: [f32; 2], take: [f32; 2]) {
        self.times += 1.0;
        self.off.extend(off);
        for (sums, of) in [(&mut self.seen, seen), (&mut self.take, take)] {
            for (sum, v) in sums.iter_mut().zip(of) {
                *sum = [sum[0] + v as f64, sum[1] + (v as f64).powi(2)];
            }
        }
    }

    /// The mean of how much both sides move: how far they usually are from their own middle.
    fn moves(&self, sums: &[[f64; 2]; 2]) -> f32 {
        let n = self.times.max(1.0);
        sums.iter().map(|[a, b]| (b / n - (a / n).powi(2)).max(0.0).sqrt()).sum::<f64>() as f32 / 2.0
    }
}

/// What came out for one joint, in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Off {
    pub what: &'static str,
    pub mean: f32,
    /// Nineteen of twenty pictures are nearer than this.
    pub most: f32,
    /// How much it moves, as a part of what it does in the take; nothing if it hardly moves there.
    pub lively: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct Likeness {
    parts: [Part; 6],
}

impl Likeness {
    /// Once a picture: what is drawn (`Frame::joints`) and which way the body looks, and the same of the take that is played just then.
    pub fn add(&mut self, seen: &Places, yaw: f32, take: &Places, its_yaw: f32) {
        let (a, b) = (bent(seen, yaw), bent(take, its_yaw));
        let ways = |a: [Vec3; 2], b: [Vec3; 2]| [0, 1].map(|i| a[i].angle_between(b[i]).to_degrees());
        let bends = |a: [f32; 2], b: [f32; 2]| [0, 1].map(|i| (a[i] - b[i]).abs());
        let [knees, hips, elbows, shoulders, trunk, twist] = &mut self.parts;
        knees.add(bends(a.knees, b.knees), a.knees, b.knees);
        hips.add(ways(a.thighs, b.thighs), a.thighs.map(ahead), b.thighs.map(ahead));
        elbows.add(bends(a.elbows, b.elbows), a.elbows, b.elbows);
        shoulders.add(ways(a.arms, b.arms), a.arms.map(ahead), b.arms.map(ahead));
        trunk.add([a.trunk.angle_between(b.trunk).to_degrees(); 2], [ahead(a.trunk); 2], [ahead(b.trunk); 2]);
        twist.add([(a.twist - b.twist).abs(); 2], [a.twist; 2], [b.twist; 2]);
    }

    pub fn pictures(&self) -> usize {
        self.parts[0].times as usize
    }

    pub fn off(&self) -> [Off; 6] {
        std::array::from_fn(|i| {
            let part = &self.parts[i];
            let mut off = part.off.clone();
            off.sort_by(f32::total_cmp);
            let take = part.moves(&part.take);
            Off {
                what: PARTS[i],
                mean: off.iter().sum::<f32>() / off.len().max(1) as f32,
                most: off.get(off.len() * 19 / 20).copied().unwrap_or(0.0),
                lively: (take > 1.5).then(|| part.moves(&part.seen) / take),
            }
        })
    }

    /// Joints that have gone stiff on the way, or do something else than the take.
    pub fn amiss(&self) -> Vec<Off> {
        /// So much of what it does in the take has to be left.
        const LIVES: f32 = 0.85;
        /// Further off than this on the mean, in degrees, it is another movement.
        const ELSEWHERE: f32 = 10.0;
        self.off().into_iter().filter(|o| o.mean > ELSEWHERE || o.lively.is_some_and(|l| l < LIVES)).collect()
    }
}

impl std::fmt::Display for Likeness {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "likeness over {} pictures:", self.pictures())?;
        for o in self.off() {
            write!(f, " {} {:.0} (at most {:.0})", o.what, o.mean, o.most)?;
            if let Some(lively) = o.lively {
                write!(f, " moves {:.0} %", lively * 100.0)?;
            }
            write!(f, ";")?;
        }
        let amiss: Vec<&str> = self.amiss().iter().map(|o| o.what).collect();
        write!(f, " {}", if amiss.is_empty() { "like the take".into() } else { format!("NOT like the take: {}", amiss.join(", ")) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody who walks on the spot: thighs and arms swing by `much` radians, knees and elbows bend.
    fn walks(t: f32, much: f32, leans: f32, yaw: f32) -> Places {
        let mut at = [Vec3::ZERO; 27];
        let hips = Vec3::Y * 0.9;
        at[HIPS] = hips;
        let trunk = Quat::from_rotation_x(-leans);
        at[NECK] = hips + trunk * Vec3::Y * 0.55;
        for i in 0..2 {
            let side = [-1.0, 1.0][i];
            let swing = (t + i as f32 * std::f32::consts::PI).sin() * much;
            let [_, thigh, _, shin, foot, _] = LEGS[i];
            at[thigh] = hips + Vec3::X * 0.1 * side;
            at[shin] = at[thigh] + Quat::from_rotation_x(swing) * Vec3::NEG_Y * 0.4;
            at[foot] = at[shin] + Quat::from_rotation_x(swing - 0.3 - swing.abs()) * Vec3::NEG_Y * 0.4;
            let [_, upper, _, fore, hand] = ARMS[i];
            at[upper] = at[NECK] + Vec3::X * 0.17 * side;
            at[fore] = at[upper] + Quat::from_rotation_x(-swing) * Vec3::NEG_Y * 0.27;
            at[hand] = at[fore] + Quat::from_rotation_x(0.5 - swing + swing.abs()) * Vec3::NEG_Y * 0.24;
        }
        at.map(|p| facing(yaw) * p + Vec3::new(3.0, 1.0, -7.0) * yaw)
    }

    fn over(seen: impl Fn(f32) -> (Places, f32)) -> Likeness {
        let mut all = Likeness::default();
        for k in 0..120 {
            let t = k as f32 * 0.21;
            let (at, yaw) = seen(t);
            all.add(&at, yaw, &walks(t, 0.5, 0.1, 0.0), 0.0);
        }
        all
    }

    #[test]
    fn what_is_played_as_it_was_recorded_is_like_it_wherever_one_goes() {
        let same = over(|t| (walks(t, 0.5, 0.1, 1.9), 1.9));
        assert!(same.amiss().is_empty(), "{same}");
        for o in same.off() {
            assert!(o.most < 0.2 && o.lively.is_none_or(|l| (l - 1.0).abs() < 0.01), "{o:?}");
        }
        assert_eq!(same.pictures(), 120);
    }

    /// The fault one does not see in a mean: every picture is near enough, and still all life is gone.
    #[test]
    fn half_the_swing_is_stiff() {
        let stiff = over(|t| (walks(t, 0.3, 0.1, 0.0), 0.0));
        let amiss = stiff.amiss();
        assert!(amiss.iter().all(|o| o.mean < 10.0), "{stiff}");
        for what in ["knees", "hips", "elbows", "shoulders"] {
            assert!(amiss.iter().any(|o| o.what == what && o.lively.is_some_and(|l| l < 0.7)), "{what}: {stiff}");
        }
        assert!(stiff.to_string().contains("NOT like the take: knees"), "{stiff}");
    }

    #[test]
    fn a_trunk_held_upright_shows() {
        let upright = over(|t| (walks(t, 0.5, -0.12, 0.0), 0.0));
        assert!(upright.amiss().iter().any(|o| o.what == "trunk" && (o.mean - 12.6).abs() < 0.5), "{upright}");
    }

    #[test]
    fn nothing_seen_is_nothing_amiss() {
        assert!(Likeness::default().amiss().is_empty());
    }
}
