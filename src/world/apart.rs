//! Nobody's hand goes through their own leg (note 120). What one holds hangs before the eye, so whoever squats and looks down between
//! their knees swung it, fist, fore-arm and all, into the lap. Nobody does that: the hands stay ahead of the knees, and only the eyes go down.
//! So what is held follows the look down only so far, less far in a squat; in a slide, where the knees are up before one, it is lifted over
//! them. It is only moved, never turned: a gun still points where one looks. And where it is depends on the look and the posture alone, so
//! nothing trembles beside a leg that moves.
//!
//! `gloves.rs` calls this before the hands are put on; gloves, sleeves and arms follow by themselves. Switch `hands_clear`.

use bevy::prelude::*;

use super::draw::manner;
use super::gait::smooth;
use super::in_hand::{Carried, Place};
use crate::player::motion::Motion;
use crate::player::moves::Moves;
use crate::player::{Player, PlayerCamera};
use crate::switches::Switches;

/// So far down, in radians, a thing follows the look: upright, and squatting. Measured on the poses of `gait.rs` with every thing in the
/// hand: upright all but the rifle are clear of the legs nearly to the end, squatting all are to -0.45, and none from -0.8 on.
const UPRIGHT: f32 = -1.25;
const RIFLE: f32 = -0.90;
const SQUAT: f32 = -0.45;
/// Sliding it stays level, and so much higher.
const LIFT: f32 = 0.15;
/// The rifle's barrel points down past the leg then: it is held out and ahead as well (right, up, behind), upright, squatting and sliding.
const LONG: [Vec3; 3] = [Vec3::new(0.12, 0.02, -0.08), Vec3::new(0.0, 0.05, -0.10), Vec3::new(0.10, 0.04, 0.0)];
/// How softly it comes to its end.
const SOFT: f32 = 0.10;
/// How quickly squat and slide are taken up, a second.
const RATE: f32 = 8.0;

/// How far one is in a squat, and in a slide.
#[derive(Resource, Default)]
pub struct Apart {
    squat: f32,
    slide: f32,
}

impl Apart {
    fn step(&mut self, low: bool, sliding: bool, dt: f32) {
        let k = 1.0 - (-RATE * dt).exp();
        self.squat += (if low && !sliding { 1.0 } else { 0.0 } - self.squat) * k;
        self.slide += (if sliding { 1.0 } else { 0.0 } - self.slide) * k;
    }

    /// Whoever has been sliding, or not, for a while.
    #[cfg(test)]
    pub fn settled(sliding: bool) -> Self {
        Self { squat: 0.0, slide: if sliding { 1.0 } else { 0.0 } }
    }

    /// The same for whoever has been in a squat for a while.
    #[cfg(test)]
    pub fn squatting() -> Self {
        Self { squat: 1.0, slide: 0.0 }
    }

    /// How far what is held there, as the eye sees it, is moved: as the eye sees it too.
    pub fn lifts(&self, name: &str, held: Vec3, look: Quat) -> Vec3 {
        let (yaw, pitch, _) = look.to_euler(EulerRot::YXZ);
        look.inverse() * self.moves(name, look * held, (yaw, pitch), 0.0)
    }

    /// How much of it a thing on its way round the body leaves out: that knows the legs, and leads to where it is held.
    pub fn leaves(home: f32) -> f32 {
        if home > 0.0 { 1.0 } else { 0.0 }
    }

    /// How far a thing held there (from the eye, in the world's directions) is moved. `free`: 1 in a blow or with the sights before
    /// the eye, which go where one looks.
    pub fn moves(&self, name: &str, held: Vec3, (yaw, pitch): (f32, f32), free: f32) -> Vec3 {
        let upright = if name == "Laser_Rifle" { RIFLE } else { UPRIGHT };
        let limit = upright.lerp(SQUAT, self.squat).lerp(0.0, self.slide);
        // Below the limit it stays there, above it nothing changes, and between the two there is no corner.
        let over = pitch - limit;
        let follows = limit + 0.5 * (over + (over * over + SOFT * SOFT).sqrt());
        // Far above the limit it is where it always was, to the hair.
        let back = (follows - pitch) * smooth(0.6, 0.2, over);
        let right = Quat::from_rotation_y(yaw) * Vec3::X;
        let mut by = Quat::from_axis_angle(right, back) * held - held + Vec3::Y * LIFT * self.slide;
        if name == "Laser_Rifle" {
            let aside = LONG[0].lerp(LONG[1], self.squat).lerp(LONG[2], self.slide);
            by += Quat::from_rotation_y(yaw) * aside * smooth(0.35, 0.95, -pitch).max(self.slide);
        }
        by * (1.0 - free)
    }
}

/// After whatever is held has got its place, before the hands are put on it.
pub(super) fn keep(
    (time, switches): (Res<Time>, Res<Switches>),
    mut apart: ResMut<Apart>,
    player: Single<(&Motion, &Moves), With<Player>>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Carried>)>,
    mut things: Query<(&Carried, &mut Transform)>,
    on: Res<super::holster::OnBody>,
) {
    let (motion, moves) = *player;
    apart.step(motion.low, moves.sliding(), time.delta_secs());
    let clear = switches.on("hands_clear");
    let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
    for (thing, mut at) in &mut things {
        if thing.place != Place::Hand {
            continue;
        }
        let leaves = Apart::leaves(thing.draw.home());
        let free = if clear { smooth(0.12, 0.30, thing.pose.at.distance(manner(thing.name).rest.at)).max(leaves) } else { 1.0 };
        let by = apart.moves(thing.name, at.translation - camera.translation, (yaw, pitch), free) + on.off_chest(thing.name, camera.rotation) * (1.0 - free) + on.sunk * (1.0 - leaves);
        if by.length_squared() > 1e-8 {
            at.translation += by;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::gait::{ARMS, CHEST, Gait, HIPS, LEGS, Moment, Pose, tests::made};
    use super::*;

    /// From here to there, so thick.
    #[derive(Clone, Copy, Debug)]
    struct Rod(Vec3, Vec3, f32);

    const THIGH: f32 = 0.085;
    const SHIN: f32 = 0.055;
    const TRUNK: f32 = 0.115;
    const FIST: f32 = 0.045;
    const FOREARM: f32 = 0.038;
    const THING: f32 = 0.012;

    const ALL: [&str; 7] = ["Sword", "Axe", "Hammer", "Portal_Gun", "Hop_Glass", "Laser_Rifle", "Spell_Book"];
    /// What one does: how fast, squatting, sliding, how high the eye is.
    const DOES: [(&str, f32, bool, bool, f32); 7] = [
        ("stands", 0.0, false, false, 1.62),
        ("strolls", 1.4, false, false, 1.62),
        ("goes", 4.6, false, false, 1.62),
        ("runs", 8.4, false, false, 1.62),
        ("squats", 0.0, true, false, 0.92),
        ("goes squatting", 2.0, true, false, 0.92),
        ("slides", 6.0, true, true, 0.80),
    ];

    /// The shortest way from one rod's middle line to the other's: where on the first, where on the second (0 to 1), and the way.
    fn between(a: &Rod, b: &Rod) -> (f32, f32, Vec3) {
        let (u, v, w) = (a.1 - a.0, b.1 - b.0, a.0 - b.0);
        let (uu, uv, vv, uw, vw) = (u.length_squared(), u.dot(v), v.length_squared(), u.dot(w), v.dot(w));
        let across = uu * vv - uv * uv;
        let mut s = if across > 1e-8 { ((uv * vw - vv * uw) / across).clamp(0.0, 1.0) } else { 0.0 };
        let t = if vv > 1e-8 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
        if uu > 1e-8 {
            s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
        }
        (s, t, (b.0 + v * t) - (a.0 + u * s))
    }

    /// How deep the second is in the first.
    fn depth(limb: &Rod, mine: &Rod) -> f32 {
        limb.2 + mine.2 - between(limb, mine).2.length()
    }

    /// Where a thing reaches to from its grip, in its own directions.
    fn reaches(name: &str) -> Vec3 {
        match name {
            "Laser_Rifle" => Vec3::NEG_Z * 0.80,
            "Portal_Gun" => Vec3::NEG_Z * 0.28,
            "Hop_Glass" => Vec3::Y * 0.08,
            "Spell_Book" => Vec3::ZERO,
            "Axe" => Vec3::Y * 0.56,
            _ => Vec3::Y * 0.75,
        }
    }

    /// Thighs, shins and trunk, from the eye.
    fn limbs(pose: &Pose, eye: Vec3) -> Vec<Rod> {
        let at = |bone: usize| pose.at[bone] - eye;
        // The first hand's breadth below the hip belongs to the trunk.
        let legs = LEGS.iter().flat_map(|[_, thigh, _, shin, foot, _]| [Rod(at(*thigh).lerp(at(*shin), 0.15), at(*shin), THIGH), Rod(at(*shin), at(*foot), SHIN)]);
        legs.chain([Rod(at(HIPS), at(CHEST), TRUNK)]).collect()
    }

    /// Ten seconds of something, with any look (yaw, pitch): how deep fist, fore-arm or thing goes into a limb at worst, and by how much
    /// the thing was moved in each picture, as one looks.
    fn plays(name: &str, does: (&str, f32, bool, bool, f32), real: bool, clear: bool, look: impl Fn(u32) -> (f32, f32)) -> ([f32; 4], Vec<Vec3>) {
        let (rest, eyes) = made();
        let mut gait = if real { Gait::real() } else { Gait::default() };
        let (mut apart, mut feet, mut deep, mut all) = (Apart::default(), Vec3::ZERO, [-1.0f32; 4], vec![]);
        let dt = 1.0 / 60.0;
        let left = name == "Spell_Book";
        for i in 0..600u32 {
            let vel = Vec3::NEG_Z * does.1;
            feet += vel * dt;
            let (yaw, pitch) = look(i);
            let turned = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
            let eye = feet + Vec3::Y * does.4;
            let pose = manner(name).rest;
            let mut now = Transform { translation: turned * pose.at, rotation: turned * pose.turn, scale: Vec3::ONE };
            apart.step(does.2, does.3, dt);
            let by = if clear { apart.moves(name, now.translation, (yaw, pitch), 0.0) } else { Vec3::ZERO };
            now.translation += by;
            // The wrist is a hand's length behind the grip.
            let to = now.translation + turned * Vec3::new(if left { -0.02 } else { 0.02 }, -0.05, 0.07);
            let holds = if left { [Some(to + eye), None] } else { [None, Some(to + eye)] };
            let m = Moment { eye, feet, yaw, pitch, holds, vel, ground: true, low: does.2, sliding: does.3, dt };
            let pose = gait.step(&m, &rest, eyes, &|_: Vec3| (0.0, Vec3::Y));
            if i > 90 {
                let [_, shoulder, _, elbow, _] = ARMS[!left as usize].map(|b| pose.at[b] - eye);
                let mine = [Rod(now.translation, now.translation, FIST), Rod(now.translation, now.transform_point(reaches(name)), THING), Rod(elbow, to, FOREARM), Rod(shoulder.lerp(elbow, 0.5), elbow, FOREARM)];
                for (deep, mine) in deep.iter_mut().zip(mine) {
                    // The upper arm hangs beside the trunk, as arms do.
                    *deep = limbs(&pose, eye)[..4].iter().map(|l| depth(l, &mine)).fold(*deep, f32::max);
                }
            }
            all.push(Quat::from_rotation_y(-yaw) * by);
        }
        (deep, all)
    }

    /// Note 120: whatever one holds and whatever one does, from level to straight down and up again: hand, fore-arm and thing are a
    /// centimetre at most in one's own legs and trunk, and the thing never leaps.
    #[test]
    fn no_hand_goes_through_a_leg() {
        let (mut said, mut wrong) = (String::new(), false);
        let nods = |i: u32| (0.0, -1.45 * smooth(0.0, 1.0, 1.0 - ((i as f32 - 330.0) / 230.0).abs()));
        for real in [false, true] {
            for does in DOES {
                for name in ALL {
                    let (before, _) = plays(name, does, real, false, nods);
                    let (deep, by) = plays(name, does, real, true, nods);
                    let twitch = by[90..].windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f32::max);
                    let bad = deep.iter().any(|d| *d > 0.010) || twitch > 0.015;
                    wrong |= bad;
                    said += &format!("{} real {real} {:14} {name:12} fist, thing, fore-arm, elbow deep {:.1?} cm, were {:.1?}; twitch {:.1} cm a picture\n", if bad { "BAD" } else { "ok " }, does.0, deep.map(|d| d * 100.0), before.map(|d| d * 100.0), twitch * 100.0);
                }
            }
        }
        println!("{said}");
        assert!(!wrong, "\n{said}");
    }

    /// Looking down and walking along what one holds lies still, whatever the legs do; and whoever turns right round takes it along
    /// where it is in the picture (claude-6 saw that an older try left it behind).
    #[test]
    fn it_neither_trembles_nor_stays_behind() {
        for does in DOES {
            for name in ALL {
                for pitch in [-0.5, -0.9, -1.4] {
                    let turns = |i: u32| (std::f32::consts::PI * ((i as f32 - 400.0) / 30.0).clamp(0.0, 1.0), pitch);
                    let (_, by) = plays(name, does, true, true, turns);
                    let off = by[240..].iter().map(|b| b.distance(by[240])).fold(0.0, f32::max);
                    assert!(off < 0.001, "{} {name} looking {pitch}: {off}", does.0);
                }
            }
        }
    }

    /// Upright and looking anywhere one usually looks nothing is other than it was.
    #[test]
    fn looking_ahead_nothing_changes() {
        for name in ALL {
            for pitch in [-0.25, 0.0, 0.7, 1.4] {
                let by = Apart::default().moves(name, Quat::from_rotation_x(pitch) * manner(name).rest.at, (0.0, pitch), 0.0);
                assert!(by.length() < 0.001, "{name} at {pitch}: {by}");
            }
        }
    }

    #[test]
    fn rods_know_how_far_apart_they_are() {
        let (a, b) = (Rod(Vec3::ZERO, Vec3::X, 0.1), Rod(Vec3::new(0.5, 0.3, -1.0), Vec3::new(0.5, 0.3, 1.0), 0.1));
        let (s, t, way) = between(&a, &b);
        assert!((s - 0.5).abs() < 1e-4 && (t - 0.5).abs() < 1e-4 && way.distance(Vec3::Y * 0.3) < 1e-4, "{s} {t} {way}");
        // A point, and two in one line.
        assert!((between(&a, &Rod(Vec3::new(2.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), 0.0)).2.length() - 1.0).abs() < 1e-4);
        assert!((between(&a, &Rod(Vec3::new(3.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), 0.0)).2.length() - 1.0).abs() < 1e-4);
    }
}
