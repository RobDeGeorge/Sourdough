//! Nobody's hand goes through their own leg (note 120). What one holds hangs before the eye, so whoever squats and looks down between
//! their knees swung it, fist, fore-arm and all, into the lap. Nobody does that: the hands stay ahead of the knees, and only the eyes go down.
//! So what is held follows the look down only so far, less far in a squat; in a slide, where the knees are up before one, it is lifted over
//! them. It is only moved, never turned: a gun still points where one looks. And where it is depends on the look and the posture alone, so
//! nothing trembles beside a leg that moves.
//!
//! `gloves.rs` calls this before the hands are put on; gloves, sleeves and arms follow by themselves. Switch `hands_clear`.
//!
//! Nor does it go through a wall, a boat or a barrel (note 188). The body stops before them, but the hands are further ahead than that:
//! so whoever stands close draws in what they hold, upright before the shoulder, as far as it takes and no further. Switch `hands_draw_in`.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::draw::manner;
use super::gait::smooth;
use super::in_hand::{Carried, Place};
use super::portal::HALF;
use super::see_through::Portals;
use super::swing::Pose;
use crate::feel::Feel;
use crate::player::motion::{LOOSE, Motion};
use crate::player::moves::Moves;
use crate::player::{MoveMode, Player, PlayerCamera};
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

/// How quickly something is drawn in before a wall, all of the way so many times a second, and how softly it comes out again.
const IN: f32 = 10.0;
const OUT: f32 = 7.0;
/// Nearer than this to an open portal the wall it is in counts for nothing: one reaches through.
const BY_A_PORTAL: f32 = 1.2;

/// How far the open hand beside the book comes back, as the eye sees it, when that is drawn in all the way.
const PALM_IN: Vec3 = Vec3::new(-0.04, -0.12, 0.30);

/// Where a thing reaches to from its grip, in its own directions, and how thick it is there, half of it.
fn reaches(name: &str) -> (Vec3, f32) {
    match name {
        "Laser_Rifle" => (Vec3::NEG_Z * 0.80, 0.04),
        "Portal_Gun" => (Vec3::NEG_Z * 0.28, 0.06),
        "Hop_Glass" => (Vec3::Y * 0.08, 0.06),
        "Spell_Book" => (Vec3::ZERO, 0.13),
        "Axe" => (Vec3::Y * 0.56, 0.07),
        "Hammer" => (Vec3::Y * 0.68, 0.08),
        _ => (Vec3::Y * 0.75, 0.03),
    }
}

/// How it is held by whoever has no room at all, as one sees it who looks level: no part of it is further ahead than one is thick.
fn drawn_in(name: &str) -> Pose {
    let gun = |at: [f32; 3], up: f32| Pose { at: at.into(), turn: Quat::from_rotation_x(up) };
    match name {
        // So low that the fore-arm of the other hand does not lie across the view.
        "Laser_Rifle" => gun([0.17, -0.52, -0.06], 1.38),
        "Portal_Gun" => gun([0.18, -0.34, -0.10], 1.15),
        "Hop_Glass" => Pose { at: Vec3::new(0.18, -0.30, -0.15), turn: manner(name).rest.turn },
        "Spell_Book" => Pose { at: Vec3::new(-0.16, -0.32, -0.15), turn: manner(name).rest.turn },
        _ => Pose::of([0.22, -0.46, -0.13], [0.04, 1.0, 0.02], [0.10, 0.0, -1.0]),
    }
}

/// How far it has to be drawn in, 0 to 1, for `free` to say that there is room; `was`: how far that was a picture ago. In the open that is
/// asked once, and three times by whoever stands at a wall: what held then mostly holds now. Only on the way in or out it is looked for.
fn needs(was: f32, free: impl Fn(f32) -> bool) -> f32 {
    const STEPS: u32 = 6;
    const ABOUT: f32 = 0.05;
    if free(0.0) {
        return 0.0;
    }
    // Where there was no room at all there mostly is none now, and a search would come to the same.
    if was >= 1.0 && !free(1.0 - ABOUT) {
        return 1.0;
    }
    if was > 0.0 && free(was) && (was <= ABOUT || !free(was - ABOUT)) {
        return was;
    }
    let Some(first) = (1..=STEPS).map(|i| i as f32 / STEPS as f32).find(|k| free(*k)) else { return 1.0 };
    let (mut bad, mut good) = (first - 1.0 / STEPS as f32, first);
    for _ in 0..4 {
        let k = (bad + good) * 0.5;
        if free(k) { good = k } else { bad = k }
    }
    good
}

/// The thing as it is from the eye, in the world's directions, drawn in so far.
fn closer(name: &str, held: Pose, yaw: f32, k: f32) -> Pose {
    let (turn, close) = (Quat::from_rotation_y(yaw), drawn_in(name));
    held.towards(Pose { at: turn * close.at, turn: turn * close.turn }, k)
}

/// Whether nothing is between the eye and the grip, nor along the thing. `meets`: whether a ball so thick meets something on its way
/// from here to there, from the eye.
fn has_room(name: &str, pose: Pose, spare: f32, meets: &impl Fn(Vec3, Vec3, f32) -> bool) -> bool {
    let (far, thick) = reaches(name);
    let tip = pose.at + pose.turn * far;
    !meets(Vec3::ZERO, pose.at, 0.05 + spare) && !(far != Vec3::ZERO && meets(pose.at, tip, thick + spare)) && !(thick > 0.10 && meets(Vec3::ZERO, pose.at, thick + spare))
}

/// How far one is in a squat, and in a slide.
#[derive(Resource, Default)]
pub struct Apart {
    squat: f32,
    slide: f32,
    /// How far what one holds is drawn in before a wall, 0 to 1.
    near: f32,
    /// And how far in the picture before, as `spells.rs` saw it, which is asked first.
    near_before: f32,
    /// How far it had to be.
    needed: f32,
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
        Self { slide: if sliding { 1.0 } else { 0.0 }, ..default() }
    }

    fn draws_in(&mut self, needs: f32, dt: f32) -> f32 {
        self.near_before = self.near;
        let off = needs - self.near;
        self.near += if off > 0.0 { off.min(IN * dt) } else { off * (1.0 - (-OUT * dt).exp()) };
        if self.near < 1e-3 {
            self.near = 0.0;
        }
        self.near
    }

    /// The open hand beside the book comes back with it, as the eye sees it.
    pub fn palm(&self) -> Vec3 {
        PALM_IN * self.near
    }

    pub fn near(&self) -> f32 {
        self.near
    }

    /// How far the left hand lets go of a gun that is drawn in, 0 to 1, for whoever looks down so steeply (`ahead`: how much of the way ahead
    /// is up): its arm would lie right across what one looks at, as beside the boat of note 188. Looking ahead both hands stay on it.
    pub fn lets_go(&self, ahead: f32) -> f32 {
        let k = ((-ahead - 0.20) / 0.30).clamp(0.0, 1.0);
        self.near * k * k * (3.0 - 2.0 * k)
    }

    /// The same for what comes after `keep` in a picture: the flame was laid before it, and the hand stays under its flame.
    pub fn palm_before(&self) -> Vec3 {
        PALM_IN * self.near_before
    }

    /// The same for whoever has been in a squat for a while.
    #[cfg(test)]
    pub fn squatting() -> Self {
        Self { squat: 1.0, ..default() }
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
#[allow(clippy::type_complexity)]
pub(super) fn keep(
    (time, switches, feel): (Res<Time>, Res<Switches>, Option<Res<Feel>>),
    mut apart: ResMut<Apart>,
    player: Single<(Entity, &Motion, &Moves, &MoveMode), With<Player>>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Carried>)>,
    mut things: Query<(&Carried, &mut Transform)>,
    on: Res<super::holster::OnBody>,
    (space, portals): (SpatialQuery, Option<Res<Portals>>),
) {
    let (me, motion, moves, mode) = *player;
    apart.step(motion.low, moves.sliding(), time.delta_secs());
    let clear = switches.on("hands_clear");
    let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
    for (thing, mut at) in &mut things {
        if thing.place != Place::Hand {
            continue;
        }
        let leaves = Apart::leaves(thing.draw.home());
        let strikes = smooth(0.12, 0.30, thing.pose.at.distance(manner(thing.name).rest.at));
        let free = if clear { strikes.max(leaves) } else { 1.0 };
        let by = apart.moves(thing.name, at.translation - camera.translation, (yaw, pitch), free) + on.off_chest(thing.name, camera.rotation) * (1.0 - free) + on.sunk * (1.0 - leaves);
        if by.length_squared() > 1e-8 {
            at.translation += by;
        }
        // On its way round the body it has a way of its own, and a blow is meant to meet something.
        let much = (1.0 - leaves) * if matches!(thing.name, "Sword" | "Axe" | "Hammer") { 1.0 - strikes } else { 1.0 };
        let reaches_through = portals.as_ref().is_some_and(|p| matches!(p.0, [Some(_), Some(_)]) && p.0.iter().flatten().any(|p| p.at.distance(camera.translation) < BY_A_PORTAL + HALF.y));
        // Whoever sits, rows, rides or flies has the seat and the hull all round them, and goes up to no wall.
        if !switches.on("hands_draw_in") || *mode != MoveMode::Walk || much <= 0.0 || reaches_through {
            continue;
        }
        let filter = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([me]);
        let meets = |from: Vec3, to: Vec3, thick: f32| {
            let Ok((way, far)) = Dir3::new_and_length(to - from) else { return false };
            space.cast_shape(&Collider::sphere(thick), camera.translation + from, Quat::IDENTITY, way, &ShapeCastConfig::from_max_distance(far), &filter).is_some()
        };
        let spare = feel.as_ref().map_or(0.03, |f| f.get("hands.off_walls", 0.03));
        let held = Pose { at: at.translation - camera.translation, turn: at.rotation };
        let need = needs(apart.needed, |k| has_room(thing.name, closer(thing.name, held, yaw, k), spare, &meets));
        apart.needed = need;
        let k = apart.draws_in(need, time.delta_secs()) * much;
        if k > 0.0 {
            let pose = closer(thing.name, held, yaw, k);
            (at.translation, at.rotation) = (camera.translation + pose.at, pose.turn);
        }
        return;
    }
    apart.draws_in(0.0, time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::super::gait::{ARMS, CHEST, Gait, HIPS, LEGS, Moment, Pose, tests::made};
    use super::super::swing::Pose as Hold;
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
                let mine = [Rod(now.translation, now.translation, FIST), Rod(now.translation, now.transform_point(reaches(name).0), THING), Rod(elbow, to, FOREARM), Rod(shoulder.lerp(elbow, 0.5), elbow, FOREARM)];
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

    /// How deep a thing is in a wall that stands so far ahead of the eye: fist and thing, each as thick as it is.
    fn in_the_wall(name: &str, pose: Hold, ahead: f32) -> f32 {
        let (far, thick) = reaches(name);
        let tip = pose.at + pose.turn * far;
        (-pose.at.z + FIST).max(-tip.z + thick) - ahead
    }

    /// Note 188: as near as the body gets to a wall, whatever one holds and wherever one looks, nothing of it is in the wall; further off
    /// it is as it was.
    #[test]
    fn nothing_one_holds_goes_through_a_wall() {
        let mut said = String::new();
        for name in ALL {
            for pitch in [-1.3, -0.7, -0.3, 0.0, 0.5, 1.2] {
                let look = Quat::from_rotation_x(pitch);
                let rest = manner(name).rest;
                let held = Hold { at: look * rest.at, turn: look * rest.turn };
                for ahead in [0.31, 0.40, 0.55, 0.75, 1.0, 2.0] {
                    let meets = |from: Vec3, to: Vec3, thick: f32| -from.z.min(to.z) + thick > ahead;
                    let k = needs(0.0, |k| has_room(name, closer(name, held, 0.0, k), 0.0, &meets));
                    let deep = in_the_wall(name, closer(name, held, 0.0, k), ahead);
                    if deep > 0.011 || ahead == 2.0 && k > 0.0 {
                        said += &format!("{name}, looking {pitch}, wall {ahead}: {k:.2} drawn in, {:.1} cm deep\n", deep * 100.0);
                    }
                }
            }
        }
        assert!(said.is_empty(), "\n{said}");
    }

    /// Ahead at a wall the gun stays in both hands; down at the boat (note 188, 33 degrees) the left one is gone, and nothing leaps between.
    #[test]
    fn the_left_arm_goes_out_of_the_way_only_below() {
        let apart = |near: f32| Apart { near, ..default() };
        assert!(apart(1.0).lets_go(0.0) == 0.0 && apart(1.0).lets_go(-0.54) == 1.0 && apart(0.0).lets_go(-1.0) == 0.0);
        assert!((0..100).all(|i| (apart(1.0).lets_go(-0.01 * (i + 1) as f32) - apart(1.0).lets_go(-0.01 * i as f32)).abs() < 0.06));
    }

    /// At a wall one stands at it is asked three times and no more, in the open once, and what comes out is what a search finds.
    #[test]
    fn whoever_stands_still_is_asked_little() {
        let asked = std::cell::Cell::new(0);
        let free = |from: f32| { let asked = &asked; move |k: f32| { asked.set(asked.get() + 1); k >= from } };
        for from in [0.02, 0.13, 0.4, 0.77, 0.99] {
            let found = needs(0.0, free(from));
            assert!(found >= from && found < from + 0.02);
            asked.set(0);
            assert_eq!(needs(found, free(from)), found);
            assert!(asked.get() <= 3, "{from}: {}", asked.get());
            // The wall comes nearer, or goes.
            assert!(needs(found, free(1.0)) == 1.0 && needs(found, free(from * 0.5)) < from.max(0.06));
        }
        asked.set(0);
        assert!(needs(0.5, free(0.0)) == 0.0 && asked.get() == 1);
    }

    /// Whoever walks up to a wall and away again: in at once, out softly, and never with a leap.
    #[test]
    fn it_is_drawn_in_without_a_leap() {
        for name in ALL {
            let (mut apart, rest, mut before, mut most, mut needed) = (Apart::default(), manner(name).rest, None::<Hold>, 0.0f32, 0.0f32);
            for i in 0..240 {
                let t = i as f32 / 60.0;
                let ahead = (1.6 - 1.4 * t).max(0.32).max((t - 2.0) * 1.4);
                let meets = |from: Vec3, to: Vec3, thick: f32| -from.z.min(to.z) + thick > ahead;
                let need = needs(needed, |k| has_room(name, closer(name, rest, 0.0, k), 0.03, &meets));
                needed = need;
                let now = closer(name, rest, 0.0, apart.draws_in(need, 1.0 / 60.0));
                // What the wall gains on it in a picture is within what it keeps off.
                assert!(in_the_wall(name, now, ahead) < 0.03, "{name} at {t:.2} s: {} m in the wall", in_the_wall(name, now, ahead));
                most = most.max(before.map_or(0.0, |b| b.at.distance(now.at)));
                before = Some(now);
            }
            assert!(most < 0.08, "{name}: {most} m in one picture");
            assert!(apart.near < 0.01, "{name} stays drawn in: {}", apart.near);
        }
    }

    /// The boat is a shell and no body: a hand wholly inside of her touches nothing, so it is the way from the eye that tells.
    #[test]
    fn a_hand_inside_a_shell_is_found() {
        use crate::player::motion::tests::world;
        use bevy::ecs::system::RunSystemOnce;
        let shell = Collider::trimesh_from_mesh(&Mesh::from(Cuboid::new(1.4, 0.7, 4.0))).unwrap();
        let mut app = world([(shell, Transform::from_xyz(0.0, 0.35, -2.5))]);
        let found = app
            .world_mut()
            .run_system_once(|space: SpatialQuery| {
                [Vec3::new(0.0, 0.35, -1.5), Vec3::new(0.0, 1.2, -1.0)].map(|to| {
                    let eye = Vec3::new(0.0, 1.0, 0.0);
                    let (way, far) = Dir3::new_and_length(to - eye).unwrap();
                    space.cast_shape(&Collider::sphere(0.05), eye, Quat::IDENTITY, way, &ShapeCastConfig::from_max_distance(far), &SpatialQueryFilter::from_mask(!LOOSE)).is_some()
                })
            })
            .unwrap();
        assert_eq!(found, [true, false]);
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
