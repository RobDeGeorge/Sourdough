//! How a body stands, walks, runs, jumps and crouches: arithmetic only, with tests. `body.rs` tells it once a picture where the
//! eye is, how fast one goes and what the ground is like, and gets the place and turn of every bone.
//!
//! The eye leads, for it must not sway: hips and spine are hung under it. A foot that carries stays where it was set
//! down, to the millimetre, until it is lifted, so feet cannot slide; knees follow from where hip and ankle are.
//!
//! Axes as in the game: x to the right, y up, ahead is -z. The bones are those of blender/people/legs (Jr), `_l` at x < 0.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

pub const BONES: [&str; 27] = [
    "hips", "spine", "chest", "neck", "head", "upper_half_l", "upper_half_r", "upper_l", "fore_half_l", "fore_l", "hand_l", "upper_r", "fore_half_r", "fore_r", "hand_r", "thigh_half_l",
    "thigh_half_r", "thigh_l", "shin_half_l", "shin_l", "foot_l", "toe_l", "thigh_r", "shin_half_r", "shin_r", "foot_r", "toe_r",
];
pub const HEAD: usize = 4;
pub const HANDS: [usize; 2] = [10, 14];
pub const HIPS: usize = 0;
pub const SPINE: usize = 1;
pub const CHEST: usize = 2;
pub const NECK: usize = 3;
/// Left, then right: half of the shoulder, upper arm, half of the elbow, fore-arm, hand.
pub const ARMS: [[usize; 5]; 2] = [[5, 7, 8, 9, 10], [6, 11, 12, 13, 14]];
/// Half of the hip, thigh, half of the knee, shin, foot, toes.
pub const LEGS: [[usize; 6]; 2] = [[15, 17, 18, 19, 20, 21], [16, 22, 23, 24, 25, 26]];

pub type Places = [Vec3; 27];

/// Slower than this one stands.
const STANDS: f32 = 0.35;
/// The body is this much further back than its eyes would have it: else one looks into one's own collar.
const BACK: f32 = 0.03;
/// Whoever looks down bends the neck, and the eyes go ahead of the chest. The view stays where it is, so the chest goes back.
const BOWS: f32 = 0.15;
/// From the eyes back to the ankles, as one stands: ear, shoulder, hip and ankle are above each other.
const UNDER_EYES: f32 = 0.085;
/// So far a standing foot may be from where it is at home, and be turned from it, before it is set anew.
const OFF: f32 = 0.17;
const TWIST: f32 = 0.70;
const STEP_TAKES: f32 = 0.30;
/// How far head and chest turn before the feet follow.
const NECK_TURNS: f32 = 0.80;

/// The world as one stands in it, this picture.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub eye: Vec3,
    /// The middle between the soles, as the body of the player has it.
    pub feet: Vec3,
    pub yaw: f32,
    /// Down is below zero.
    pub pitch: f32,
    /// Where the wrists are to go, left and right: to what one holds.
    pub holds: [Option<Vec3>; 2],
    pub vel: Vec3,
    pub ground: bool,
    pub low: bool,
    pub sliding: bool,
    pub dt: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Foot {
    /// Under the ankle, on the ground.
    at: Vec3,
    up: Vec3,
    yaw: f32,
    /// Where it was lifted.
    from: Vec3,
    from_yaw: f32,
    /// It is set anew while one stands: how far that has come.
    step: Option<f32>,
    carries: bool,
    /// The heel is off the ground, the toes are not: radians. Below zero the toes are up.
    heel: f32,
}

pub struct Gait {
    feet: [Foot; 2],
    phase: f32,
    /// Which way the hips look.
    pub yaw: f32,
    speed: f32,
    air: f32,
    low: f32,
    slide: f32,
    bow: f32,
    /// How far each arm is on its way to what it holds, and to the knee.
    holds: [f32; 2],
    knees: f32,
    was: Option<Vec3>,
    breath: f32,
}

impl Default for Gait {
    fn default() -> Self {
        Self { feet: [Foot::default(); 2], phase: 0.0, yaw: 0.0, speed: 0.0, air: 0.0, low: 0.0, slide: 0.0, bow: 0.0, holds: [0.0; 2], knees: 0.0, was: None, breath: 0.0 }
    }
}

#[derive(Clone)]
pub struct Pose {
    pub at: Places,
    pub turn: [Quat; 27],
    /// How much longer a bone is than it was made: only of an arm that cannot quite get there.
    pub long: [f32; 27],
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn towards(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}

pub fn facing(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

/// From one step to the next, in metres: people take longer ones the faster they go.
fn stride(speed: f32) -> f32 {
    (0.52 + 0.175 * speed).min(2.1)
}

/// The part of the time a foot is on the ground. A leg reaches only so far, so at a run both are in the air between.
fn carries_for(speed: f32) -> f32 {
    (0.80 / (2.0 * stride(speed))).clamp(0.20, 0.62)
}

/// How far a foot is off the ground under the ankle, for whoever is made like this.
fn ankle_high(rest: &Places) -> f32 {
    rest[LEGS[0][4]].y
}

/// The turn that brings `from`, with the bend looking to `from_pole`, to `to` with it looking to `pole`.
pub fn aim(from: Vec3, from_pole: Vec3, to: Vec3, pole: Vec3) -> Quat {
    let frame = |along: Vec3, pole: Vec3| {
        let y = along.normalize_or(Vec3::NEG_Y);
        let z = (pole - y * pole.dot(y)).normalize_or(y.any_orthonormal_vector());
        Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
    };
    frame(to, pole) * frame(from, from_pole).inverse()
}

/// Where the knee is between hip and ankle, and the ankle itself: no further off than the leg is long.
pub fn knee(hip: Vec3, ankle: Vec3, upper: f32, lower: f32, pole: Vec3) -> (Vec3, Vec3) {
    let to = ankle - hip;
    let far = to.length().clamp((upper - lower).abs() + 0.02, (upper + lower) * 0.998);
    let way = to.normalize_or(Vec3::NEG_Y);
    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let out = (upper * upper - along * along).max(0.0).sqrt();
    let side = (pole - way * pole.dot(way)).normalize_or(way.any_orthonormal_vector());
    (hip + way * along + side * out, hip + way * far)
}

/// Left is -1, right 1.
pub fn side(leg: usize) -> f32 {
    if leg == 0 { -1.0 } else { 1.0 }
}

impl Gait {

    /// How far one foot is through its round: 0 when it is set down.
    fn round(&self, leg: usize) -> f32 {
        (self.phase + leg as f32 * 0.5).fract()
    }

    /// Whether a foot is on the ground and must not move.
    #[cfg(test)]
    fn planted(&self, leg: usize) -> bool {
        self.feet[leg].carries && self.air < 0.01
    }

    /// `ground` says how high it is at a place and which way is up there.
    pub fn step(&mut self, m: &Moment, rest: &Places, eyes: Vec3, ground: &dyn Fn(Vec3) -> (f32, Vec3)) -> Pose {
        let dt = m.dt.clamp(0.0, 0.05);
        let flat = m.vel.with_y(0.0);
        let speed = flat.length();
        // Put down somewhere else, or the middle of the numbers has moved.
        let jumped = self.was.is_none_or(|w| w.distance(m.feet) > 1.5);
        self.was = Some(m.feet);
        if jumped {
            *self = Self { yaw: m.yaw, was: self.was, breath: self.breath, low: if m.low { 1.0 } else { 0.0 }, ..default() };
        }
        self.breath = (self.breath + dt * 0.25).fract();
        self.speed = if jumped { speed } else { towards(self.speed, speed, 14.0, dt) };
        self.low = towards(self.low, if m.low { 1.0 } else { 0.0 }, 11.0, dt);
        self.slide = towards(self.slide, if m.sliding { 1.0 } else { 0.0 }, 10.0, dt);
        self.knees = towards(self.knees, if m.low && m.ground && !m.sliding && speed < STANDS { 1.0 } else { 0.0 }, 9.0, dt);
        self.air = if jumped { 0.0 } else { towards(self.air, if m.ground { 0.0 } else { 1.0 }, if m.ground { 22.0 } else { 9.0 }, dt) };
        self.bow = towards(self.bow, smooth(-0.35, -1.25, m.pitch) * BOWS * (1.0 + 0.25 * self.low), 12.0, dt);
        for arm in 0..2 {
            self.holds[arm] = towards(self.holds[arm], if m.holds[arm].is_some() { 1.0 } else { 0.0 }, 14.0, dt);
        }
        let walks = m.ground && speed > STANDS && !m.sliding;

        // The hips look where one goes, as far as they can; backwards they look the other way.
        let off = if speed > STANDS {
            let way = wrap((-flat.x).atan2(-flat.z) - m.yaw);
            let way = if way.abs() > PI * 0.56 { wrap(way + PI) } else { way };
            way.clamp(-0.75, 0.75)
        } else {
            0.0
        };
        let turned = wrap(m.yaw + off - self.yaw);
        let still = !walks && m.ground && !m.sliding;
        if !still {
            self.yaw += turned * (1.0 - (-10.0 * dt).exp());
        } else if turned.abs() > NECK_TURNS || self.feet.iter().any(|f| f.step.is_some()) {
            self.yaw += turned * (1.0 - (-7.0 * dt).exp());
        }
        // Whoever spins round fast does not wring their neck.
        let left = wrap(m.yaw - self.yaw);
        self.yaw = wrap(self.yaw + left - left.clamp(-1.25, 1.25));

        let wide = rest[LEGS[1][4]].x * 0.92;
        let home = |yaw: f32, leg: usize| m.feet + facing(yaw) * Vec3::new(side(leg) * wide, 0.0, UNDER_EYES + BACK);
        let grounded = |p: Vec3| {
            let (y, up) = ground(p);
            (p.with_y(y), up)
        };
        if jumped {
            for leg in 0..2 {
                let (at, up) = grounded(home(m.yaw, leg));
                self.feet[leg] = Foot { at, up, yaw: m.yaw, from: at, from_yaw: m.yaw, carries: true, ..default() };
            }
        }

        if walks {
            let (long, share) = (2.0 * stride(self.speed.max(0.5)), carries_for(self.speed));
            self.phase = (self.phase + speed * dt / long).fract();
            for leg in 0..2 {
                let round = self.round(leg);
                let yaw = self.yaw - side(leg) * 0.10;
                let foot = &mut self.feet[leg];
                foot.step = None;
                if round < share {
                    if !foot.carries {
                        // From here it stays.
                        let (at, up) = grounded(home(self.yaw, leg) + flat.normalize_or_zero() * (share * 0.5 - round) * long);
                        // Where it was about to be, if the ground agrees: no jump at the last moment.
                        let near = foot.at.with_y(at.y).distance(at) < 0.25;
                        let (at, up) = if near { grounded(foot.at) } else { (at, up) };
                        (foot.at, foot.up, foot.carries) = (at, up, true);
                    }
                    let through = round / share;
                    let lands = -0.30 * (1.0 - smooth(0.0, 0.22, through)) * smooth(4.6, 2.0, self.speed);
                    foot.heel = lands + smooth(0.52, 1.0, through) * (0.45 + 0.05 * self.speed).min(0.85) * (1.0 - 0.6 * self.low);
                } else {
                    if foot.carries {
                        (foot.from, foot.from_yaw, foot.carries) = (foot.at, foot.yaw, false);
                    }
                    let t = (round - share) / (1.0 - share);
                    let left = (1.0 - round) * long / speed.max(STANDS);
                    let (to, up) = grounded(home(self.yaw, leg) + flat * left + flat.normalize_or_zero() * share * 0.5 * long);
                    let s = smooth(0.0, 1.0, t);
                    let lift = (0.05 + 0.035 * self.speed).min(0.30) * (1.0 - 0.5 * self.low);
                    let mut at = foot.from.lerp(to, s) + Vec3::Y * lift * (PI * t.powf(0.8)).sin().max(0.0);
                    // Never through what lies between.
                    let (under, _) = ground(at);
                    at.y = at.y.max(under);
                    (foot.at, foot.up) = (at, foot.up.lerp(up, s).normalize_or(Vec3::Y));
                    foot.yaw = foot.from_yaw + wrap(yaw - foot.from_yaw) * s;
                    // The toes hang behind, and come up before it is set down.
                    let off = (0.45 + 0.05 * self.speed).min(0.85) * (1.0 - 0.6 * self.low);
                    foot.heel = off * (1.0 - smooth(0.25, 0.75, t)) - 0.30 * smooth(0.65, 1.0, t) * smooth(4.6, 2.0, self.speed);
                }
            }
        } else if m.ground && !m.sliding {
            // One foot after the other goes home, and only if it is worth it.
            let busy = (0..2).find(|l| self.feet[*l].step.is_some());
            let far = |s: &Self, leg: usize| {
                let foot = &s.feet[leg];
                let (d, yaw) = (foot.at.with_y(0.0).distance(home(s.yaw, leg).with_y(0.0)), wrap(s.yaw - side(leg) * 0.14 - foot.yaw).abs());
                if foot.carries { (d / OFF).max(yaw / TWIST) } else { 9.0 }
            };
            let next = busy.or_else(|| {
                let leg = if far(self, 0) > far(self, 1) { 0 } else { 1 };
                (far(self, leg) > 1.0).then_some(leg)
            });
            for leg in 0..2 {
                let (to, up) = grounded(home(self.yaw, leg));
                let yaw = self.yaw - side(leg) * 0.14;
                let foot = &mut self.feet[leg];
                foot.heel = towards(foot.heel, 0.0, 16.0, dt);
                // In the air when one stopped: it goes on to the ground from there, whoever's turn it is.
                if next == Some(leg) || !foot.carries {
                    if foot.step.is_none() {
                        (foot.from, foot.from_yaw, foot.step, foot.carries) = (foot.at, foot.yaw, Some(0.0), false);
                    }
                    let t = (foot.step.unwrap_or(0.0) + dt / STEP_TAKES).min(1.0);
                    let s = smooth(0.0, 1.0, t);
                    foot.at = foot.from.lerp(to, s) + Vec3::Y * 0.055 * (PI * t).sin();
                    foot.up = foot.up.lerp(up, s).normalize_or(Vec3::Y);
                    foot.yaw = foot.from_yaw + wrap(yaw - foot.from_yaw) * s;
                    foot.step = (t < 1.0).then_some(t);
                    if t >= 1.0 {
                        (foot.at, foot.carries) = (to, true);
                    }
                }
            }
        } else {
            for (leg, foot) in self.feet.iter_mut().enumerate() {
                (foot.carries, foot.step) = (false, None);
                foot.yaw = self.yaw - side(leg) * 0.10;
                foot.up = foot.up.lerp(Vec3::Y, 1.0 - (-8.0 * dt).exp()).normalize_or(Vec3::Y);
                if m.sliding {
                    // Feet first, one before the other.
                    let (at, up) = grounded(m.feet + facing(self.yaw) * Vec3::new(side(leg) * 0.11, 0.0, -0.62 + 0.20 * leg as f32));
                    let k = 1.0 - (-14.0 * dt).exp();
                    foot.at = foot.at.lerp(at, k);
                    foot.up = foot.up.lerp(up, k).normalize_or(Vec3::Y);
                    foot.heel = towards(foot.heel, -0.45, 12.0, dt);
                }
            }
        }
        self.pose(m, rest, eyes)
    }

    fn pose(&mut self, m: &Moment, rest: &Places, eyes: Vec3) -> Pose {
        let mut out = Pose { at: *rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27] };
        let run = smooth(2.5, 8.0, self.speed) * (1.0 - self.low);
        let on_foot = 1.0 - self.air;
        let going = smooth(0.2, 1.6, self.speed) * on_foot * (1.0 - self.slide);
        let swing = (self.phase * TAU).cos() * going;
        // Forward is a turn about -x.
        let lean = |by: f32| Quat::from_rotation_x(-by);
        let left = wrap(m.yaw - self.yaw);
        let bent = self.low * (1.0 - self.slide);
        let tip = 0.03 * going + 0.13 * run + 0.10 * self.air * on_foot.max(0.4);
        let hips = facing(self.yaw + 0.10 * swing) * lean(tip * 0.6 + bent * 0.45 - self.slide * 0.55);
        let spine = facing(self.yaw + left * 0.40) * lean(tip + bent * 0.62 - self.slide * 0.45);
        let breath = (self.breath * TAU).sin() * 0.006;
        let chest = facing(self.yaw + left * 0.80 - 0.09 * swing) * lean(tip + bent * 0.55 - self.slide * 0.30 - breath);
        let head = facing(m.yaw) * lean(0.0);
        let part = |a: usize, b: usize| rest[b] - rest[a];
        let from_hips = hips * part(HIPS, SPINE) + spine * part(SPINE, CHEST) + chest * part(CHEST, NECK) + head * (eyes - rest[NECK]);
        let back = facing(m.yaw) * Vec3::Z;
        // Chest and shoulders go all the way back, the hips not so far.
        let chest_back = back * self.bow * 0.35;
        let mut at = m.eye - from_hips + back * (BACK + self.bow * 0.65);

        // Where the feet hang in the air: one a little before the other, knees up as one rises.
        let long = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        let high = ankle_high(rest);
        let mut ankles = [Vec3::ZERO; 2];
        for leg in 0..2 {
            let foot = &mut self.feet[leg];
            if self.air > 0.001 && !m.sliding {
                let tuck = smooth(-6.0, 4.0, m.vel.y);
                let hip = at + hips * part(HIPS, LEGS[leg][1]);
                let hangs = hip + facing(self.yaw) * Vec3::new(0.0, -long * (0.93 - 0.20 * tuck - 0.12 * leg as f32), if leg == 0 { 0.16 } else { -0.20 }) - Vec3::Y * high;
                if !m.ground {
                    // It goes along with the body, and from where it was to where it hangs.
                    foot.at = (foot.at + m.vel * m.dt.min(0.05)).lerp(hangs, 1.0 - (-9.0 * m.dt).exp());
                    foot.heel = towards(foot.heel, if leg == 0 { 0.65 } else { 0.25 }, 8.0, m.dt);
                }
            }
            // The heel comes up about the ball of the foot; the toes come up about the heel.
            let stands = aim(Vec3::Y, Vec3::NEG_Z, foot.up, facing(foot.yaw) * Vec3::NEG_Z);
            let (ankle, toe) = (rest[LEGS[leg][4]], rest[LEGS[leg][5]]);
            let ball = if foot.heel > 0.0 { Vec3::new(toe.x, 0.0, toe.z) } else { Vec3::new(ankle.x, 0.0, ankle.z + 0.05) } - Vec3::new(ankle.x, 0.0, ankle.z);
            let tilt = Quat::from_rotation_x(-foot.heel);
            let [_, _, _, _, f, t] = LEGS[leg];
            out.turn[f] = stands * tilt;
            out.turn[t] = stands * if foot.heel > 0.0 && m.ground { Quat::IDENTITY } else { tilt };
            ankles[leg] = foot.at + stands * (ball + tilt * (Vec3::Y * high - ball));
        }
        // A leg too short for where its foot stands: the hips give, not the foot.
        if m.ground {
            let need = (0..2).filter(|l| self.feet[*l].carries).map(|l| (at + hips * part(HIPS, LEGS[l][1])).distance(ankles[l]) - long * 0.995).fold(0.0, f32::max);
            at.y -= (need * 1.15).min(0.24);
        }
        out.at[HIPS] = at;
        out.turn[HIPS] = hips;
        out.at[SPINE] = at + hips * part(HIPS, SPINE);
        out.turn[SPINE] = spine;
        out.at[SPINE] += chest_back * 0.4;
        out.at[CHEST] = out.at[SPINE] + spine * part(SPINE, CHEST) + chest_back * 0.6;
        out.turn[CHEST] = chest;
        out.at[NECK] = out.at[CHEST] + chest * part(CHEST, NECK);
        out.turn[NECK] = chest.slerp(head, 0.5);
        out.at[HEAD] = out.at[NECK] + head * part(NECK, HEAD);
        out.turn[HEAD] = head * Quat::from_rotation_x((m.pitch * 0.8).clamp(-1.0, 0.7));

        for leg in 0..2 {
            let [half, thigh, knee_half, shin, foot, toe] = LEGS[leg];
            let hip = at + hips * part(HIPS, thigh);
            let look = (facing(self.feet[leg].yaw) * Vec3::NEG_Z + hips * Vec3::NEG_Z).normalize_or(Vec3::NEG_Z) + facing(self.yaw) * Vec3::X * side(leg) * (0.10 + 0.35 * bent) + Vec3::Y * bent * 0.4;
            let (upper, lower) = (part(thigh, shin), part(shin, foot));
            let (bend, ankle) = knee(hip, ankles[leg], upper.length(), lower.length(), look);
            // How the leg was made bends hardly at all: its knee looks ahead.
            out.turn[thigh] = aim(upper, Vec3::NEG_Z, bend - hip, look);
            out.turn[shin] = aim(lower, Vec3::NEG_Z, ankle - bend, look);
            out.turn[half] = hips.slerp(out.turn[thigh], 0.5);
            out.turn[knee_half] = out.turn[thigh].slerp(out.turn[shin], 0.5);
            (out.at[half], out.at[thigh], out.at[knee_half], out.at[shin], out.at[foot]) = (hip, hip, bend, bend, ankle);
            out.at[toe] = ankle + out.turn[foot] * part(foot, toe);
        }
        for arm in 0..2 {
            let [half, upper, elbow_half, fore, hand] = ARMS[arm];
            let s = side(arm);
            // Each swings with the other leg.
            let goes = swing * s * (0.30 + 0.28 * run);
            let ahead = goes - 0.02 - 0.03 * run + 0.45 * bent + 0.02 * self.air - 0.5 * self.slide;
            let flex = 0.10 + 0.22 * going + 1.00 * run + 0.45 * self.air + 0.7 * bent + goes.max(0.0) * 0.25;
            let out_by = 0.03 + 0.05 * going + 0.13 * self.air + 0.25 * self.slide;
            let shoulder = out.at[CHEST] + chest * part(CHEST, upper);
            let turn = chest * Quat::from_rotation_z(s * out_by) * Quat::from_rotation_x(ahead);
            // Hands come inwards a little as the elbow bends.
            let low = turn * Quat::from_rotation_y(s * 0.35 * smooth(0.2, 1.2, flex)) * Quat::from_rotation_x(flex);
            (out.at[half], out.at[upper]) = (shoulder, shoulder);
            out.turn[half] = chest.slerp(turn, 0.5);
            out.turn[upper] = turn;
            let elbow = shoulder + turn * part(upper, fore);
            (out.at[elbow_half], out.at[fore]) = (elbow, elbow);
            out.turn[elbow_half] = turn.slerp(low, 0.5);
            out.turn[fore] = low;
            out.at[hand] = elbow + low * part(fore, hand);
            // The back of the hand turns up a little as the elbow bends, as it does by itself.
            out.turn[hand] = low * Quat::from_rotation_y(s * 0.75 * smooth(0.2, 1.2, flex)) * Quat::from_rotation_x(0.10);
        }
        self.reach(m, rest, &mut out, chest, bent);
        out.turn = out.turn.map(|q| q.normalize());
        out
    }
}

impl Gait {
    /// Arms that have something to do: the wrist goes there, and the elbow hangs where it can.
    fn reach(&self, m: &Moment, rest: &Places, out: &mut Pose, chest: Quat, bent: f32) {
        for arm in 0..2 {
            let hand = ARMS[arm][4];
            let s = side(arm);
            let free = out.at[hand];
            let (much, wrist) = if let Some(wrist) = m.holds[arm] {
                (1.0, free.lerp(wrist, smooth(0.0, 0.9, self.holds[arm])))
            } else if self.knees > 0.01 {
                // The hand lies on the thigh just behind the knee.
                let [_, thigh, _, shin, _, _] = LEGS[arm];
                let up = (Vec3::Y + chest * Vec3::NEG_Z * 0.2).normalize();
                (self.knees * bent, out.at[shin].lerp(out.at[thigh], 0.30) + up * 0.085)
            } else {
                continue;
            };
            if much < 0.01 {
                continue;
            }
            let wrist = free.lerp(wrist, much);
            let low = out.arm_to(rest, arm, wrist, chest * Vec3::new(s * 0.55, -1.0, 0.45), chest);
            out.turn[hand] = out.turn[hand].slerp(low, much);
        }
    }
}

impl Pose {
    /// Brings a wrist somewhere, from where the shoulder is now; the elbow looks to `pole`. Hands back how the fore-arm is turned.
    pub fn arm_to(&mut self, rest: &Places, arm: usize, wrist: Vec3, pole: Vec3, chest: Quat) -> Quat {
        let [half, upper, elbow_half, fore, hand] = ARMS[arm];
        let (far_upper, far_fore) = (rest[fore] - rest[upper], rest[hand] - rest[fore]);
        // The shoulder comes along a little; what is still missing the arm is longer by, where nobody sees it.
        let whole = far_upper.length() + far_fore.length();
        let missing = (self.at[upper].distance(wrist) - whole * 0.97).max(0.0);
        let shoulder = self.at[upper] + (wrist - self.at[upper]).normalize_or_zero() * missing.min(0.07);
        let long = (shoulder.distance(wrist) / (whole * 0.985)).clamp(1.0, 1.35);
        let (elbow, end) = knee(shoulder, wrist, far_upper.length() * long, far_fore.length() * long, pole);
        // As the arm hangs, its elbow looks back.
        let turn = aim(far_upper, Vec3::Z, elbow - shoulder, pole);
        let low = aim(far_fore, Vec3::Z, end - elbow, pole);
        (self.at[half], self.at[upper], self.at[elbow_half], self.at[fore], self.at[hand]) = (shoulder, shoulder, elbow, elbow, end);
        (self.turn[half], self.turn[upper], self.turn[elbow_half], self.turn[fore]) = (chest.slerp(turn, 0.5), turn, turn.slerp(low, 0.5), low);
        for bone in [upper, elbow_half, fore] {
            self.long[bone] = long;
        }
        low
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// About as the wardrobe was made.
    pub fn made() -> (Places, Vec3) {
        let mut p = [Vec3::ZERO; 27];
        (p[HIPS], p[SPINE], p[CHEST], p[NECK], p[HEAD]) = (Vec3::new(0.0, 0.93, 0.005), Vec3::new(0.0, 1.03, 0.005), Vec3::new(0.0, 1.18, 0.01), Vec3::new(0.0, 1.41, 0.014), Vec3::new(0.0, 1.52, 0.005));
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            let [a, b, c, d, e] = ARMS[i];
            (p[a], p[b], p[c], p[d], p[e]) = (Vec3::new(side * 0.165, 1.345, 0.016), Vec3::new(side * 0.165, 1.345, 0.016), Vec3::new(side * 0.22, 1.07, 0.02), Vec3::new(side * 0.22, 1.07, 0.02), Vec3::new(side * 0.25, 0.82, 0.0));
            let [a, b, c, d, e, f] = LEGS[i];
            (p[a], p[b], p[c], p[d], p[e], p[f]) = (Vec3::new(side * 0.088, 0.885, 0.005), Vec3::new(side * 0.088, 0.885, 0.005), Vec3::new(side * 0.105, 0.50, -0.01), Vec3::new(side * 0.105, 0.50, -0.01), Vec3::new(side * 0.11, 0.09, 0.01), Vec3::new(side * 0.127, 0.022, -0.094));
        }
        (p, Vec3::new(0.0, 1.604, -0.0776))
    }

    fn level(_: Vec3) -> (f32, Vec3) {
        (0.0, Vec3::Y)
    }

    /// Goes at one speed for some seconds and hands over every picture.
    fn goes(speed: f32, low: bool, ground: &dyn Fn(Vec3) -> (f32, Vec3), mut each: impl FnMut(&Gait, &Pose, &Moment)) {
        let (rest, eyes) = made();
        let mut gait = Gait::default();
        let mut feet = Vec3::ZERO;
        for i in 0..400 {
            let dt = 1.0 / 60.0;
            let vel = Vec3::NEG_Z * speed;
            feet += vel * dt;
            feet.y = ground(feet).0;
            let m = Moment { eye: feet + Vec3::Y * if low { 0.92 } else { 1.62 }, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low, sliding: false, dt };
            let pose = gait.step(&m, &rest, eyes, ground);
            if i > 60 {
                each(&gait, &pose, &m);
            }
        }
    }

    #[test]
    fn a_foot_that_carries_does_not_move() {
        for (speed, low) in [(0.0, false), (1.5, false), (2.0, true), (4.6, false), (8.4, false)] {
            let mut was: [Option<Vec3>; 2] = [None; 2];
            let mut steps = 0;
            goes(speed, low, &level, |gait, _, _| {
                for leg in 0..2 {
                    let now = gait.planted(leg).then_some(gait.feet[leg].at);
                    if let (Some(a), Some(b)) = (was[leg], now) {
                        assert!(a.distance(b) < 1e-4, "slides {} at {speed}", a.distance(b));
                    }
                    steps += usize::from(was[leg].is_none() && now.is_some());
                    was[leg] = now;
                }
            });
            assert!(speed == 0.0 || steps > 8, "{steps} steps at {speed}");
        }
    }

    #[test]
    fn soles_neither_sink_nor_hang() {
        let slope = |p: Vec3| (p.z * -0.35, Vec3::new(0.0, 1.0, 0.35).normalize());
        let (rest, _) = made();
        for ground in [&level as &dyn Fn(Vec3) -> (f32, Vec3), &slope] {
            for (speed, low) in [(0.0, false), (1.5, false), (2.0, true), (4.6, false)] {
                goes(speed, low, ground, |gait, pose, _| {
                    for leg in 0..2 {
                        let foot = LEGS[leg][4];
                        // Under the middle of the foot, where neither heel nor toes lift it much.
                        let ankle = pose.at[foot];
                        assert!(ankle.y - ground(ankle).0 > 0.03, "sinks at {speed}");
                        if gait.planted(leg) && gait.feet[leg].heel.abs() < 0.02 {
                            let sole = ankle - pose.turn[foot] * Vec3::Y * rest[foot].y;
                            assert!((sole.y - ground(sole).0).abs() < 0.03, "{} off the ground at {speed}", sole.y - ground(sole).0);
                        }
                    }
                });
            }
        }
    }

    #[test]
    fn the_eyes_are_where_the_view_is_and_bones_stay_as_long() {
        let (rest, eyes) = made();
        for (speed, low) in [(0.0, false), (4.6, false), (8.4, false), (2.0, true)] {
            goes(speed, low, &level, |_, pose, m| {
                let sees = pose.at[HEAD] + pose.turn[HEAD] * (eyes - rest[HEAD]);
                assert!(sees.with_y(0.0).distance(m.eye.with_y(0.0)) < BACK + 0.01 && (m.eye.y - sees.y).abs() < 0.25, "{sees} for {}", m.eye);
                for [_, thigh, _, shin, foot, _] in LEGS {
                    assert!((pose.at[thigh].distance(pose.at[shin]) - rest[thigh].distance(rest[shin])).abs() < 1e-3);
                    assert!((pose.at[shin].distance(pose.at[foot]) - rest[shin].distance(rest[foot])).abs() < 1e-3);
                    // A knee never bends the wrong way.
                    let mid = pose.at[thigh].lerp(pose.at[foot], 0.5);
                    assert!((pose.at[shin] - mid).dot(Vec3::NEG_Z) > -0.02);
                }
                for (i, name) in BONES.iter().enumerate() {
                    assert!(pose.at[i].is_finite() && pose.turn[i].is_finite(), "{name} at {speed}");
                }
            });
        }
    }

    #[test]
    fn who_only_looks_about_keeps_their_feet_until_the_neck_is_at_its_end() {
        let (rest, eyes) = made();
        let mut gait = Gait::default();
        let turn = |yaw: f32, gait: &mut Gait| {
            for _ in 0..90 {
                gait.step(&Moment { eye: Vec3::Y * 1.62, feet: Vec3::ZERO, yaw, pitch: 0.0, holds: [None; 2], vel: Vec3::ZERO, ground: true, low: false, sliding: false, dt: 1.0 / 60.0 }, &rest, eyes, &level);
            }
            gait.feet.map(|f| f.at)
        };
        let was = turn(0.0, &mut gait);
        assert_eq!(turn(0.6, &mut gait), was);
        assert_ne!(turn(1.6, &mut gait), was);
        assert!(wrap(gait.yaw - 1.6).abs() < 0.4 && gait.feet.iter().all(|f| f.carries));
    }

    #[test]
    fn a_hand_gets_to_what_it_holds() {
        let (rest, eyes) = made();
        let mut gait = Gait::default();
        for wrist in [Vec3::new(0.25, 1.30, -0.30), Vec3::new(0.18, 1.45, -0.55), Vec3::new(-0.02, 1.40, -0.48)] {
            let mut last = None;
            for _ in 0..60 {
                last = Some(gait.step(&Moment { eye: Vec3::Y * 1.62, feet: Vec3::ZERO, yaw: 0.0, pitch: -0.3, holds: [None, Some(wrist)], vel: Vec3::ZERO, ground: true, low: false, sliding: false, dt: 1.0 / 60.0 }, &rest, eyes, &level));
            }
            let pose = last.unwrap();
            let [_, upper, _, fore, hand] = ARMS[1];
            assert!(pose.at[hand].distance(wrist) < 0.01, "{} for {wrist}", pose.at[hand]);
            assert!(pose.long[fore] < 1.3 && pose.at[fore].y < pose.at[upper].y.max(wrist.y), "{}", pose.long[fore]);
            // And the bone, as it is turned and drawn out, ends there.
            let end = pose.at[fore] + pose.turn[fore] * ((rest[hand] - rest[fore]) * pose.long[fore]);
            assert!(end.distance(wrist) < 0.02, "{end} for {wrist}");
        }
    }

    #[test]
    fn legs_hang_in_a_jump_and_stand_again_after_it() {
        let (rest, eyes) = made();
        let mut gait = Gait::default();
        let (mut y, mut up) = (0.0_f32, 5.4_f32);
        let mut in_the_air = 0;
        for i in 0..150 {
            let dt = 1.0 / 60.0;
            if i > 20 {
                y = (y + up * dt).max(0.0);
                up -= 14.5 * dt;
            }
            let ground = i <= 20 || y <= 0.0;
            let feet = Vec3::Y * y;
            let pose = gait.step(&Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel: if ground { Vec3::ZERO } else { Vec3::Y * up }, ground, low: false, sliding: false, dt }, &rest, eyes, &level);
            let lowest = pose.at.iter().map(|p| p.y).fold(9.0, f32::min);
            assert!(lowest > -0.03, "{lowest} after {i}");
            in_the_air += usize::from(lowest > 0.2);
        }
        assert!(in_the_air > 10 && gait.feet.iter().all(|f| f.carries && f.at.y.abs() < 1e-3));
    }
}
