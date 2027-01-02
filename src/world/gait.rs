//! How a body stands, walks, runs, jumps and crouches: arithmetic only, with tests. `body.rs` tells it once a picture where the
//! eye is, how fast one goes and what the ground is like, and gets the place and turn of every bone.
//!
//! The eye leads, for it must not sway: hips and spine are hung under it. A foot that carries stays where it was set
//! down, to the millimetre, until it is lifted, so feet cannot slide; knees follow from where hip and ankle are.
//!
//! Axes as in the game: x to the right, y up, ahead is -z. The bones are those of blender/people/legs (Jr), `_l` at x < 0.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::strides::{self, Turned};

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
/// Whoever has stood still for a moment puts their feet right: then so much is too far already.
const OFF_AT_REST: f32 = 0.06;
const TWIST_AT_REST: f32 = 0.22;
const STEP_TAKES: f32 = 0.30;
/// A foot that was in the air when one stopped is home sooner: slower, a leg would stick out behind somebody who stands.
const SWING_TAKES: f32 = 0.22;
/// Tipped by less than this, in radians, a foot has both heel and toes on the ground.
const FLAT: f32 = 0.05;
/// How far through its round a foot is that is just about to be set down.
const ABOUT_TO: f32 = 0.985;
/// Whoever falls faster than this, metres a second, lands; slower it is a step. As in `hearing.rs`.
const LEAPT: f32 = 2.5;
/// How far head and chest turn before the feet follow.
const NECK_TURNS: f32 = 0.80;

/// How far the heel is up for whoever goes backwards, as in `Foot::heel`: the toes come down first, and the heel leaves last.
/// `t` is how much of the time on the ground is over, or of that in the air.
fn backing(on_ground: bool, t: f32) -> f32 {
    const LANDS: f32 = 0.32;
    const LEAVES: f32 = -0.20;
    if on_ground { LANDS * (1.0 - smooth(0.0, 0.30, t)) + LEAVES * smooth(0.70, 1.0, t) } else { LEAVES * (1.0 - smooth(0.0, 0.35, t)) + LANDS * smooth(0.50, 1.0, t) }
}

/// Where an ankle comes to, ahead and up, when its foot is tipped by so much: heel up about the ball, toes up about the heel.
fn tipped(heel: f32, rest: &Places) -> (f32, f32) {
    let (ankle, toe) = (rest[LEGS[0][4]], rest[LEGS[0][5]]);
    let ball = if heel > 0.0 { ankle.z - toe.z } else { -0.05 };
    (ball * (1.0 - heel.cos()) + ankle.y * heel.sin(), ball * heel.sin() - ankle.y * (1.0 - heel.cos()))
}

/// From the middle of the wrist to the palm, where a hand lies flat on something.
const PALM: f32 = 0.022;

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
    /// How far from where a real one would be it was lifted.
    off: Vec3,
    /// How far through its way in the air it was when it was lifted: 0, but for somebody who changes their pace just then.
    late: f32,
    /// By which rules this step goes, real people's or the backward ones: settled when the foot is lifted, for the whole of it. Whoever goes
    /// sideways and looks about would else change them in mid-air.
    real: bool,
    /// How nearly it has landed, 0 to 1: the hips begin to give before it stands.
    comes: f32,
    /// Whoever stops out of a run sets this foot down so far ahead, and brings it home when they stand.
    braces: Vec3,
    /// How far the heel was from where it should have been when something changed; it fades out.
    heel_off: f32,
    /// It was in the air when one stopped: it comes home at once, without a soft beginning, for it was under way already.
    swings: bool,
    /// It is set anew while one stands: how far that has come.
    step: Option<f32>,
    carries: bool,
    /// The heel is off the ground, the toes are not: radians. Below zero the toes are up.
    heel: f32,
}

/// How somebody goes, beside how fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    /// Their steps, in parts of what others take at that speed.
    pub steps: f32,
    /// How much their arms swing.
    pub arms: f32,
    /// How far the back is bent, in radians at the shoulders.
    pub bent: f32,
}

impl Manner {
    pub const USUAL: Self = Self { steps: 1.0, arms: 1.0, bent: 0.0 };
    /// Somebody of seventy or so, in good health.
    pub const OLD: Self = Self { steps: 0.73, arms: 0.45, bent: 0.39 };
}

pub struct Gait {
    pub manner: Manner,
    feet: [Foot; 2],
    phase: f32,
    /// Which way the hips look.
    pub yaw: f32,
    speed: f32,
    air: f32,
    low: f32,
    slide: f32,
    bow: f32,
    /// From the middle of the thigh to the top of the trousers on it, where a hand rests: `body.rs` measures it on whoever one is.
    pub lap: f32,
    /// In the air: how far the knees are drawn up, 0 to 1, and to which side the legs swing, -1 to 1.
    pub curl: f32,
    /// How far each leg in the air is drawn up under low hips.
    drawn: [f32; 2],
    pub aside: f32,
    /// How far the left shoulder is ahead of the right one (`aims`).
    aimed: f32,
    /// How far each arm is on its way to what it holds, and to the knee.
    holds: [f32; 2],
    knees: f32,
    was: Option<Vec3>,
    pub breath: f32,
    /// Told by `bearing.rs`, for whoever is looked at from outside: how full of air they are, and which way the chest looks. It goes
    /// before what is worked out here.
    pub air_in: Option<f32>,
    pub chest: Option<f32>,
    /// Goes as real people do, `strides.rs`; else as was worked out by eye.
    pub real: bool,
    /// Out of a leap at a run one comes down in the middle of a stride, on the foot that is ahead, and runs on.
    pub runs_on: bool,
    /// Which leg that is, while one is in the air.
    leads: Option<usize>,
    /// Faster than a sprint the steps stay as long as in one and only get quicker (switch `long_steps` off).
    pub short: bool,
    /// 1 while one goes the way one looks, 0 backwards.
    ahead: f32,
    /// How much further back than in standing the hips are, because one leans.
    sits_back: f32,
    /// The foot that touched the ground in this picture, and where.
    pub trod: Option<(usize, Vec3)>,
    /// Heel and toes of the left foot and of the right that touched the ground in this picture, and how hard, 0 to 1.
    pub touched: [[Option<f32>; 2]; 2],
    /// Which of them were on the ground, and feet that have come down from a leap and are only being set right.
    down: [[bool; 2]; 2],
    settles: [bool; 2],
    /// How fast one fell, while one falls.
    falls: Option<f32>,
    /// How hard a leap ended that no foot has told of yet, and whether what touches in this picture comes out of one.
    lands: Option<f32>,
    pub landed: bool,
    rests: Rests,
    /// Which way and how fast one went last.
    goes: Vec3,
    /// Whether one was walking in the picture before.
    went: bool,
    /// The pace as hips, back and arms have it: they come after the legs.
    easy: f32,
    /// How far the hips give because a leg is too short.
    sinks: f32,
    /// How long one has neither gone nor turned, in seconds, and which way one looked in the picture before.
    quiet: f32,
    looked: f32,
}

/// Nobody stands on both legs for long. Measured on somebody who waits: `docs/people-facts.md` 6.
#[derive(Clone, Copy, Debug, Default)]
struct Rests {
    /// How long one has stood still, and how long until the weight goes elsewhere.
    still: f32,
    hold: f32,
    /// Where the weight goes: -1 on the left leg, 1 on the right; on its way; and where it is.
    to: f32,
    goes: f32,
    on: f32,
    times: u32,
    /// 0 while one goes, 1 in standing.
    eased: f32,
}

impl Rests {
    fn step(&mut self, still: bool, dt: f32) {
        self.still = if still { self.still + dt } else { 0.0 };
        self.eased = towards(self.eased, if still { 1.0 } else { 0.0 }, 5.0, dt);
        // At first on both legs, also for somebody who has only just been put there.
        if self.still <= dt {
            (self.to, self.hold) = (0.0, 2.5);
        }
        self.hold -= dt;
        if self.hold < 0.0 {
            self.times += 1;
            let chance = |k: u32| ((self.times.wrapping_mul(2654435761) ^ k).wrapping_mul(1597334677) >> 16) as f32 / 65535.0;
            // From one leg to the other or back on both; from both to either.
            self.to = if self.to != 0.0 && chance(1) < 0.4 { 0.0 } else if self.to != 0.0 { -self.to } else if chance(2) < 0.5 { -1.0 } else { 1.0 };
            self.hold = if self.to == 0.0 { 2.0 + 4.0 * chance(3) } else { 5.0 + 9.0 * chance(3) };
        }
        // It takes them about a second, with a soft beginning and end; whoever starts off is there at once.
        let quick = if still { 4.5 } else { 11.0 };
        self.goes = towards(self.goes, self.to, quick, dt);
        self.on = towards(self.on, self.goes, quick, dt);
    }
}

impl Default for Gait {
    fn default() -> Self {
        Self { manner: Manner::USUAL, feet: [Foot::default(); 2], phase: 0.0, yaw: 0.0, speed: 0.0, air: 0.0, low: 0.0, slide: 0.0, bow: 0.0, aimed: 0.0, holds: [0.0; 2], lap: 0.08, curl: 0.0, drawn: [0.0; 2], aside: 0.0, knees: 0.0, was: None, breath: 0.0, air_in: None, chest: None, real: false, runs_on: false, leads: None, short: false, ahead: 1.0, sits_back: 0.0, trod: None, rests: Rests::default(), goes: Vec3::ZERO, went: false, easy: 0.0, sinks: 0.0, quiet: 0.0, looked: 0.0, touched: [[None; 2]; 2], down: [[true; 2]; 2], settles: [false; 2], falls: None, lands: None, landed: false }
    }
}

#[derive(Clone)]
pub struct Pose {
    pub at: Places,
    pub turn: [Quat; 27],
    /// How much longer a bone is than it was made: only of an arm that cannot quite get there.
    pub long: [f32; 27],
    /// How full of air the chest is, 0 to 1 and a little over.
    pub air: f32,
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

/// How far ahead of the hips a foot is set down to stop out of a jog, in metres.
const BRACES: f32 = 0.26;

/// From the ankle to the tips of the toes.
const TOES: f32 = 0.19;

/// A place for a foot near `at` where its toes do not stand in the next step: a little further back, if need be.
fn clear(at: Vec3, ahead: Vec3, ground: &dyn Fn(Vec3) -> (f32, Vec3)) -> (Vec3, Vec3) {
    let (mut best, mut up) = (at.with_y(ground(at).0), ground(at).1);
    for i in 0..6 {
        let here = at - ahead * 0.04 * i as f32;
        let (y, way) = ground(here);
        if ground(here + ahead * TOES).0 - y < 0.09 {
            (best, up) = (here.with_y(y), way);
            break;
        }
    }
    (best, up)
}

/// Left is -1, right 1.
pub fn side(leg: usize) -> f32 {
    if leg == 0 { -1.0 } else { 1.0 }
}

/// How far the chest tips back with a full breath.
pub const TILTS: f32 = 0.028;
/// So much of the way the shoulders go with the head.
const FOLLOWS: f32 = 0.80;

impl Gait {
    /// Whoever sits doesn't stay on both halves for long either: -1 on the left one, 1 on the right.
    pub fn sits(&mut self, dt: f32) -> f32 {
        self.rests.step(true, dt);
        self.rests.on
    }

    /// The left arm is not yet where it would be if it had something to hold (`reach`).
    pub fn reaches(&self) -> bool {
        self.holds[0] < 0.96
    }

    /// The left shoulder goes so far ahead of the right one, in radians, as with a gun at the shoulder.
    pub fn aims(&mut self, turned: f32, dt: f32) {
        self.aimed = towards(self.aimed, turned, 12.0, dt);
    }

    /// How far the chest of somebody with a gun at the shoulder tips who looks up or down so far: down is below zero.
    fn tips(pitch: f32) -> f32 {
        if pitch < 0.0 { (pitch * 0.65).max(-0.6) } else { (pitch * 0.2).min(0.15) }
    }

    /// How far round to the left the shoulders are of somebody whose hands are full and who looks to `yaw`.
    pub fn shoulders(&self, yaw: f32) -> f32 {
        self.yaw + wrap(self.chest.unwrap_or(yaw) - self.yaw) * FOLLOWS
    }


    /// How far one foot is through its round: 0 when it is set down.
    fn round(&self, leg: usize) -> f32 {
        (self.phase + leg as f32 * 0.5).fract()
    }

    /// Whether a foot is on the ground and must not move.
    #[cfg(test)]
    fn planted(&self, leg: usize) -> bool {
        self.feet[leg].carries && self.air < 0.01
    }

    /// Somebody who goes as real people were measured to.
    #[cfg(test)]
    pub fn real() -> Self {
        Self::of(Manner::USUAL)
    }

    /// The same, in somebody's own manner.
    pub fn of(manner: Manner) -> Self {
        Self { real: true, manner, ..default() }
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
            *self = Self { yaw: m.yaw, was: self.was, breath: self.breath, air_in: self.air_in, chest: self.chest, real: self.real, runs_on: self.runs_on, short: self.short, manner: self.manner, lap: self.lap, curl: self.curl, aside: self.aside, low: if m.low { 1.0 } else { 0.0 }, ..default() };
        }
        self.breath = (self.breath + dt * 0.25).fract();
        self.speed = if jumped { speed } else { towards(self.speed, speed, 14.0, dt) };
        // Arms that walk become arms that run between 1.9 and 2.5 metres a second: whoever shoots through there would jerk them up.
        let slow = if self.easy > 1.7 && self.easy < 2.7 { 0.3 } else { 1.0 };
        self.easy = if jumped || !self.real { self.speed } else { self.easy + (towards(self.easy, self.speed, 7.0, dt) - self.easy).clamp(-14.0 * dt * slow, 11.0 * dt * slow) };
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
        let turns = wrap(m.yaw - self.looked).abs() > 0.4 * dt;
        self.quiet = if still && speed < 0.05 && !turns && !jumped { self.quiet + dt } else { 0.0 };
        self.looked = m.yaw;
        let settled = smooth(0.25, 0.60, self.quiet);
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

        if speed > STANDS {
            let ahead = smooth(-0.3, 0.3, flat.normalize_or_zero().dot(facing(m.yaw) * Vec3::NEG_Z));
            self.ahead = if jumped { ahead } else { towards(self.ahead, ahead, 8.0, dt) };
        }
        let real = self.real && self.ahead > 0.5;
        // Only for whoever really goes backwards: sideways, where `ahead` is a half, the heel comes down first as before.
        let backwards = smooth(0.2, 0.0, self.ahead);
        let leg_long = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);

        self.trod = None;
        // Their legs go as other people's do at these paces.
        let most = if self.short { strides::SPRINT } else { f32::MAX };
        let (pace, easy_pace) = (strides::like(self.speed, self.manner.steps).min(most), strides::like(self.easy, self.manner.steps).min(most));
        // Setting off begins with a foot that lifts: one that is in the air already, or the one behind, or the one that bears less.
        // Not so whoever comes down at a run: the stride is at the right moment already.
        let sets_off = self.real && walks && !self.went && !jumped && self.leads.is_none();
        if self.real && self.went && still && !m.low {
            // The foot in the air brakes, or the one behind if both are down.
            let way = self.goes.normalize_or_zero();
            let behind = |leg: usize| -(self.feet[leg].at - m.feet).dot(way) + if self.feet[leg].carries { 0.0 } else { 9.0 };
            let leg = usize::from(behind(1) > behind(0));
            self.feet[leg].braces = way * BRACES * smooth(1.6, 4.6, self.goes.length());
        }
        if walks {
            self.goes = self.goes.lerp(flat, 1.0 - (-12.0 * dt).exp());
        }
        for foot in &mut self.feet {
            foot.braces = if walks { Vec3::ZERO } else { foot.braces * (-(1.6 + 6.0 * settled) * dt).exp() };
        }
        self.went = walks;
        if self.real && still && self.easy > STANDS {
            // Hips and arms finish the stride they were in; stopped in the middle of it one would sit there with both knees bent.
            self.phase = (self.phase + self.easy * dt / (2.0 * strides::step_long(easy_pace) * leg_long / strides::LEG)).fract();
        }
        if sets_off {
            let way = flat.normalize_or_zero();
            let behind = |leg: usize| -(self.feet[leg].at - m.feet).dot(way) + if self.feet[leg].carries { 0.0 } else { 9.0 } - self.rests.on * side(leg) * 0.1;
            let leg = usize::from(behind(1) > behind(0));
            self.phase = (strides::bears_for(pace) + 0.001 - leg as f32 * 0.5).rem_euclid(1.0);
        }
        self.rests.step(self.real && m.ground && !m.sliding && !m.low && speed < STANDS && self.feet.iter().all(|f| f.carries && f.step.is_none()), dt);
        if walks {
            let (long, share, trails) = if self.real { (2.0 * strides::step_long(pace) * leg_long / strides::LEG, strides::bears_for(pace), self.ahead * (strides::behind(pace) * leg_long / strides::LEG + self.sits_back)) } else { (2.0 * stride(self.speed.max(0.5)), carries_for(self.speed), 0.0) };
            self.phase = (self.phase + speed * dt / long).fract();
            // Down out of a leap: a foot that was as good as there stands at once, where it is.
            if let Some(leg) = self.leads.filter(|leg| self.round(*leg) > 0.85) {
                self.phase = (0.001 - leg as f32 * 0.5).rem_euclid(1.0);
            }
            if jumped || sets_off {
                self.feet.iter_mut().for_each(|f| f.real = real);
            }
            for leg in 0..2 {
                let round = self.round(leg);
                let yaw = self.yaw - side(leg) * 0.10;
                let foot = &mut self.feet[leg];
                let was_heel = foot.heel;
                foot.step = None;
                let other = round >= share && foot.carries && foot.real != real;
                if other {
                    foot.real = real;
                }
                let real = foot.real;
                if round < share {
                    if !foot.carries {
                        // From here it stays.
                        let (at, up) = grounded(home(self.yaw, leg) + flat.normalize_or_zero() * ((share * 0.5 - round) * long - trails));
                        // Where it was about to be, if the ground agrees: no jump at the last moment.
                        let near = foot.at.with_y(at.y).distance(at) < 0.25;
                        let (at, up) = if near { grounded(foot.at) } else { (at, up) };
                        let (at, up) = if real { clear(at, facing(self.yaw) * Vec3::NEG_Z, ground) } else { (at, up) };
                        (foot.at, foot.up, foot.carries) = (at, up, true);
                        self.trod = Some((leg, at));
                    }
                    let through = round / share;
                    let lands = -0.30 * (1.0 - smooth(0.0, 0.22, through)) * smooth(4.6, 2.0, self.speed);
                    let plain = lands + smooth(0.52, 1.0, through) * (0.45 + 0.05 * self.speed).min(0.85) * (1.0 - 0.6 * self.low);
                    foot.heel = plain + (backing(true, through) - plain) * backwards;
                    if real {
                        let heel = strides::foot(round, share, pace).0 * (1.0 - 0.6 * self.low);
                        if sets_off {
                            foot.heel_off = was_heel - heel;
                        }
                        foot.heel = heel;
                    }
                    foot.heel_off = towards(foot.heel_off, 0.0, 12.0, dt);
                    foot.heel += foot.heel_off;
                } else {
                    let lifted = foot.carries || sets_off;
                    if lifted {
                        (foot.from, foot.from_yaw, foot.carries) = (foot.at, foot.yaw, false);
                    }
                    let t = (round - share) / (1.0 - share);
                    let left = (1.0 - round) * long / speed.max(STANDS);
                    let to = home(self.yaw, leg) + flat * left + flat.normalize_or_zero() * (share * 0.5 * long - trails);
                    let (to, up) = if real { clear(to, facing(self.yaw) * Vec3::NEG_Z, ground) } else { grounded(to) };
                    if lifted {
                        foot.late = if (real || self.runs_on) && sets_off { t.min(0.9) } else { 0.0 };
                    }
                    let s = smooth(0.0, 1.0, (t - foot.late) / (1.0 - foot.late));
                    let lift = (0.05 + 0.035 * self.speed).min(0.30) * (1.0 - 0.5 * self.low);
                    let (heel, high, ahead) = strides::foot(round, share, pace);
                    // The toes hang behind, and come up before it is set down.
                    let off = (0.45 + 0.05 * self.speed).min(0.85) * (1.0 - 0.6 * self.low);
                    let plain = off * (1.0 - smooth(0.25, 0.75, t)) - 0.30 * smooth(0.65, 1.0, t) * smooth(4.6, 2.0, self.speed);
                    let plain = plain + (backing(false, t) - plain) * backwards;
                    let heel = if real { heel * (1.0 - 0.6 * self.low) } else { plain };
                    if lifted {
                        // From one way of going to the other the heel has another height: what is between them fades.
                        foot.heel_off = if other || sets_off { was_heel - heel } else { 0.0 };
                    }
                    foot.heel_off = towards(foot.heel_off, 0.0, 12.0, dt);
                    let heel = heel + foot.heel_off;
                    // Its way as it was measured, under the hips; where it was lifted and where it will land pull it there.
                    let way = flat.normalize_or_zero();
                    let under = home(self.yaw, leg) - way * self.sits_back;
                    let (on, up_by) = tipped(heel, rest);
                    let goes = under + way * (ahead * leg_long - on);
                    // On the ground at both ends; what the measured height is off there fades out on the way.
                    let above = |round: f32| {
                        let (heel, high, _) = strides::foot(round, share, pace);
                        high * leg_long - tipped(heel, rest).1
                    };
                    let rises = |t: f32| (high * leg_long - up_by - above(share) * smooth(0.45, 0.0, t) - above(1.0) * smooth(0.55, 1.0, t)).max(0.0);
                    let lands = under + way * (strides::foot(0.0, share, pace).2 * leg_long - tipped(strides::foot(0.0, share, pace).0, rest).0);
                    if lifted {
                        foot.off = (foot.from - goes).with_y(0.0);
                    }
                    let real_at = (goes + foot.off * (1.0 - s) + (to - flat * left - lands) * s).with_y(foot.from.y.lerp(to.y, s) + rises(t) * (1.0 - 0.5 * self.low) * if foot.late > 0.02 { smooth(0.0, 0.25, t - foot.late) } else { 1.0 });
                    let fades = if foot.late > 0.02 { smooth(0.0, 0.25, t - foot.late) } else { 1.0 };
                    let mut at = if real { real_at } else { foot.from.lerp(to, s) + Vec3::Y * lift * fades * (PI * t.powf(0.8)).sin().max(0.0) };
                    // Never through what lies between.
                    let (mut under, _) = ground(at);
                    if real {
                        // The toes as well: a step begins where they are first.
                        let ahead = facing(foot.yaw) * Vec3::NEG_Z;
                        for i in 1..=7 {
                            let far = 0.06 * i as f32;
                            under = under.max(ground(at + ahead * far).0 - 0.02 - (far - TOES).max(0.0) * 1.1);
                        }
                    }
                    at.y = at.y.max(under);
                    foot.comes = smooth(0.35, 1.0, t);
                    (foot.at, foot.up) = (at, foot.up.lerp(up, s).normalize_or(Vec3::Y));
                    foot.yaw = foot.from_yaw + wrap(yaw - foot.from_yaw) * s;
                    foot.heel = heel;
                }
            }
        } else if m.ground && !m.sliding {
            // One foot after the other goes home, and only if it is worth it.
            let busy = (0..2).find(|l| self.feet[*l].step.is_some());
            let far = |s: &Self, leg: usize| {
                let foot = &s.feet[leg];
                let (d, yaw) = (foot.at.with_y(0.0).distance((home(s.yaw, leg) + foot.braces).with_y(0.0)), wrap(s.yaw - side(leg) * 0.14 - foot.yaw).abs());
                if foot.carries { (d / (OFF + (OFF_AT_REST - OFF) * settled)).max(yaw / (TWIST + (TWIST_AT_REST - TWIST) * settled)) } else { 9.0 }
            };
            let next = busy.or_else(|| {
                let leg = if far(self, 0) > far(self, 1) { 0 } else { 1 };
                (far(self, leg) > 1.0).then_some(leg)
            });
            for leg in 0..2 {
                let (to, up) = grounded(home(self.yaw, leg) + self.feet[leg].braces);
                let yaw = self.yaw - side(leg) * 0.14;
                let foot = &mut self.feet[leg];
                // The heel of a foot that was left behind comes up; else the hips would have to go down for it.
                let behind = if foot.carries { (to - foot.at).with_y(0.0).dot(facing(self.yaw) * Vec3::NEG_Z) } else { 0.0 };
                foot.heel = towards(foot.heel, ((behind - 0.08) * 2.2).clamp(0.0, 0.7), 16.0, dt);
                // In the air when one stopped: it goes on to the ground from there, whoever's turn it is.
                if next == Some(leg) || !foot.carries {
                    if foot.step.is_none() {
                        foot.swings = !foot.carries;
                        (foot.from, foot.from_yaw, foot.step, foot.carries) = (foot.at, foot.yaw, Some(0.0), false);
                    }
                    let t = (foot.step.unwrap_or(0.0) + dt / if foot.swings { SWING_TAKES } else { STEP_TAKES }).min(1.0);
                    let s = if foot.swings { 1.0 - (1.0 - t) * (1.0 - t) } else { smooth(0.0, 1.0, t) };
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
                    // It goes along with the body; else at 8 m a second it would lie 60 cm behind its place, under one instead of ahead.
                    foot.at = (foot.at + m.vel * dt).lerp(at, k);
                    foot.up = foot.up.lerp(up, k).normalize_or(Vec3::Y);
                    foot.heel = towards(foot.heel, -0.45, 12.0, dt);
                }
            }
        }
        self.comes_down(m, dt);
        self.touch(m, walks, speed);
        self.pose(m, rest, eyes, ground)
    }

    /// How much one in the air is about to run on: not on the way up, nor while the legs are drawn up over something.
    fn comes(&self, m: &Moment) -> f32 {
        if !self.runs_on || !self.real || m.ground || m.sliding || self.ahead <= 0.5 { return 0.0 }
        smooth(0.5, -2.5, m.vel.y) * smooth(3.2, 4.8, m.vel.xz().length()) * (1.0 - self.curl)
    }

    /// In the air the stride goes on as far as the moment before the next foot is set down, and waits there for the ground.
    fn comes_down(&mut self, m: &Moment, dt: f32) {
        if m.ground || m.sliding {
            self.leads = None;
            return;
        }
        let comes = self.comes(m);
        if comes <= 0.0 {
            return;
        }
        let leg = *self.leads.get_or_insert(usize::from(self.round(1) > self.round(0)));
        let left = (ABOUT_TO - self.round(leg)).max(0.0);
        self.phase = (self.phase + left * (1.0 - (-18.0 * comes * dt).exp())).fract();
        // The step that follows begins here, and not where one leapt off.
        for foot in &mut self.feet {
            (foot.from, foot.from_yaw, foot.late, foot.heel_off, foot.real) = (m.feet, foot.yaw, 0.0, 0.0, true);
        }
    }

    /// Where a foot is at this moment of a stride, over ground at the height of the feet, and how far its heel is up.
    fn strides(&self, m: &Moment, leg: usize, rest: &Places, leg_long: f32) -> (Vec3, f32) {
        let pace = strides::like(self.speed, self.manner.steps).min(if self.short { strides::SPRINT } else { f32::MAX });
        let (heel, high, ahead) = strides::foot(self.round(leg), strides::bears_for(pace), pace);
        let (on, up_by) = tipped(heel, rest);
        let way = m.vel.with_y(0.0).normalize_or_zero();
        let under = m.feet + facing(self.yaw) * Vec3::new(side(leg) * rest[LEGS[1][4]].x * 0.92, 0.0, UNDER_EYES + BACK);
        (under + way * (ahead * leg_long - on - self.sits_back) + Vec3::Y * (high * leg_long - up_by).max(0.0), heel)
    }

    /// Where a foot is on the ground, under its ankle.
    pub fn under(&self, leg: usize) -> Vec3 {
        self.feet[leg].at
    }

    /// What comes down in this picture: for the ear, and for whatever is to happen under a foot.
    fn touch(&mut self, m: &Moment, walks: bool, speed: f32) {
        (self.touched, self.landed) = ([[None; 2]; 2], false);
        let fell = if m.ground { self.falls.take() } else { self.falls.insert(-m.vel.y); None };
        if !m.ground || m.sliding {
            (self.down, self.settles) = ([[false; 2]; 2], [false; 2]);
            self.lands = None;
            return;
        }
        // Out of a leap one lands on both feet at once; `step` only brings them home afterwards. At a run it goes on with the next step.
        if let Some(fell) = fell.filter(|_| !walks) {
            let hard = (fell / 8.0).clamp(0.1, 1.0);
            self.touched = [[Some(hard * 0.8), Some(hard)]; 2];
            (self.down, self.settles) = ([[true; 2]; 2], [true; 2]);
            self.landed = fell > LEAPT;
            return;
        }
        if let Some(fell) = fell.filter(|f| *f > LEAPT) {
            self.lands = Some((fell / 8.0).clamp(0.1, 1.0));
        }
        let hard = (0.22 + 0.075 * speed).min(0.9) * (1.0 - 0.5 * self.low);
        for (leg, foot) in self.feet.iter().enumerate() {
            if self.settles[leg] && !walks {
                self.settles[leg] = !foot.carries;
                continue;
            }
            self.settles[leg] = false;
            let now = [foot.carries && foot.heel < FLAT, foot.carries && foot.heel > -FLAT];
            for part in 0..2 {
                if now[part] && !self.down[leg][part] {
                    // What comes second has less to carry.
                    let second = self.down[leg][1 - part];
                    self.touched[leg][part] = Some(hard * if second { 0.55 } else { 1.0 });
                }
            }
            self.down[leg] = now;
        }
        // Who runs on out of a leap lands with the first foot that touches.
        if self.touched.iter().flatten().any(Option::is_some)
            && let Some(hard) = self.lands.take()
        {
            self.landed = true;
            self.touched.iter_mut().flatten().flatten().for_each(|h| *h = h.max(hard));
        }
    }

    fn pose(&mut self, m: &Moment, rest: &Places, eyes: Vec3, ground: &dyn Fn(Vec3) -> (f32, Vec3)) -> Pose {
        let mut out = Pose { at: *rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: self.air_in.unwrap_or(0.0) };
        let run = smooth(2.5, 8.0, self.easy) * (1.0 - self.low);
        let on_foot = 1.0 - self.air;
        let going = smooth(0.2, 1.6, self.easy) * on_foot * (1.0 - self.slide);
        let swing = (self.phase * TAU).cos() * going;
        // Forward is a turn about -x.
        let lean = |by: f32| Quat::from_rotation_x(-by);
        let left = wrap(self.chest.unwrap_or(m.yaw) - self.yaw);
        let bent = self.low * (1.0 - self.slide);
        let tip = 0.03 * going + 0.13 * run + 0.10 * self.air * on_foot.max(0.4);
        let hips = facing(self.yaw + 0.10 * swing) * lean(tip * 0.6 + bent * 0.45 - self.slide * 0.55);
        // The head turns alone at first, up to about sixty degrees, and the shoulders come after it. Whoever holds something turns as a whole.
        let alone = if self.real { self.rests.eased * (1.0 - self.holds[0].max(self.holds[1])) * (1.0 - smooth(0.1, 0.4, self.bow)) } else { 0.0 };
        let (follows, half) = (FOLLOWS - 0.55 * alone * smooth(1.3, 0.9, left.abs()), 0.40 - 0.28 * alone * smooth(1.3, 0.9, left.abs()));
        let spine = facing(self.yaw + left * half) * lean(tip + bent * 0.62 - self.slide * 0.45);
        let breath = self.air_in.map_or((self.breath * TAU).sin() * 0.006, |air| TILTS * (air - 0.4));
        let chest = facing(self.yaw + left * follows - 0.09 * swing) * lean(tip + bent * 0.55 - self.slide * 0.30 - breath);
        let head = facing(m.yaw) * lean(0.0);
        let part = |a: usize, b: usize| rest[b] - rest[a];
        // Real people: hips and shoulders turn against each other, a hip drops, the back gives, the head keeps still.
        let long = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        let stride = strides::at(self.phase, strides::like(self.easy, self.manner.steps));
        let much = if self.real { going * (0.35 + 0.65 * self.ahead) * (1.0 - 0.5 * bent) } else { 0.0 };
        let hips = hips.slerp(stride.hips.quat(self.yaw) * lean(bent * 0.45), much);
        let spine = spine.slerp(stride.spine.quat(self.yaw + left * half) * lean(bent * 0.62), much);
        let chest = chest.slerp(stride.chest.quat(self.yaw + left * follows) * lean(bent * 0.55 - breath), much);
        let head = head.slerp(Turned { lean: 0.0, ..stride.head }.quat(m.yaw), much);
        // With a gun at the shoulder nobody stands square: the trunk turns away under the head.
        let aimed = self.aimed * (1.0 - self.slide) * (1.0 - 0.5 * bent);
        let (hips, spine, chest) = (facing(-0.25 * aimed) * hips, facing(-0.6 * aimed) * spine, facing(-aimed) * chest);
        // On one leg: that hip stands out and up, the other hangs, the shoulders tip against it. Less for whoever looks down at oneself.
        let on = self.rests.on * (1.0 - if self.air_in.is_some() { 0.25 } else { 0.6 } * self.holds[0].max(self.holds[1])) * (1.0 - smooth(0.1, 0.4, self.bow));
        let rolls = |by: f32| Quat::from_rotation_z(by * on);
        let (hips, spine, chest) = (hips * Quat::from_rotation_y(-0.08 * on) * rolls(0.14), spine * rolls(0.10), chest * rolls(-0.09));
        // A back that is bent for good: most of it at the shoulders. Hips stay where they are, and the head comes lower and ahead.
        let stoop = self.manner.bent * (1.0 - bent);
        let straight = hips * part(HIPS, SPINE) + spine * part(SPINE, CHEST) + chest * part(CHEST, NECK);
        let (spine, chest) = (spine * lean(stoop * 0.45), chest * lean(stoop));
        let stoops = hips * part(HIPS, SPINE) + spine * part(SPINE, CHEST) + chest * part(CHEST, NECK) - straight;
        // And it bends the way the gun points, far more down than back. The hips stay where they are.
        let tip = Self::tips(m.pitch) * (aimed / 0.5).clamp(0.0, 1.0);
        let over = |by: f32| facing(m.yaw) * Quat::from_rotation_x(tip * by) * facing(-m.yaw);
        let before = spine * part(SPINE, CHEST) + chest * part(CHEST, NECK);
        let (spine, chest) = (over(0.5) * spine, over(1.0) * chest);
        let tipped = spine * part(SPINE, CHEST) + chest * part(CHEST, NECK) - before;
        let from_hips = hips * part(HIPS, SPINE) + spine * part(SPINE, CHEST) + chest * part(CHEST, NECK) + head * (eyes - rest[NECK]);
        self.sits_back = (from_hips - tipped - facing(self.yaw) * (eyes - rest[HIPS])).dot(facing(self.yaw) * Vec3::NEG_Z).clamp(0.0, 0.35) * much;
        let back = facing(m.yaw) * Vec3::Z;
        // Chest and shoulders go all the way back, the hips not so far.
        let chest_back = back * self.bow * 0.35;
        let mut at = m.eye - from_hips + back * (BACK + self.bow * 0.65) + facing(self.yaw) * stride.shift * long * much;

        at += tipped;
        at += stoops.with_y(0.0) * (1.0 - much) + Vec3::Y * (stoops.y - stoop * (0.05 + 0.06 * much));

        // Real hips are lower the faster one goes, however far the back leans; the view above them stays as calm as it was.
        let hangs = m.eye.y - (eyes.y - rest[HIPS].y) + (stride.shift.y - strides::lower(strides::like(self.easy.min(self.speed + 1.4), self.manner.steps))) * long - stoop * 0.08;
        at.y = at.y.lerp(hangs, much * (1.0 - bent));

        // Never quite still: a centimetre this way and that.
        let sways = self.rests.eased * if self.real { ((self.rests.still * 0.55).sin() + (self.rests.still * 0.31).sin()) * 0.005 } else { 0.0 };
        at += facing(self.yaw) * Vec3::X * (0.055 * on + sways) - Vec3::Y * 0.022 * on.abs();

        // Where the feet hang in the air: one a little before the other, knees up as one rises.
        let high = ankle_high(rest);
        let mut ankles = [Vec3::ZERO; 2];
        let comes = self.comes(m);
        for leg in 0..2 {
            if self.air > 0.001 && !m.sliding {
                let tuck = smooth(-6.0, 4.0, m.vel.y);
                let hip = at + hips * part(HIPS, LEGS[leg][1]);
                // Out of a run it is a leap: the legs open wide at its height, and come together for the ground.
                let leaps = 0.9 * smooth(3.0, 8.0, m.vel.xz().length()) * (1.0 - self.curl);
                let opens = 0.6 + (0.4 + leaps) * smooth(0.0, 0.6, tuck);
                let hangs = hip + facing(self.yaw) * Vec3::new(0.34 * self.aside * self.curl, -long * (0.93 - 0.20 * tuck * (1.0 - self.curl) - 0.12 * leg as f32 - 0.36 * self.curl), opens * if leg == 0 { 0.16 } else { -0.20 }) - Vec3::Y * high;
                if !m.ground {
                    let ((strides, heel), plain) = (self.strides(m, leg, rest, long), if leg == 0 { 0.65 } else { 0.25 });
                    let (hangs, heel, quick) = (hangs.lerp(strides, comes), plain + (heel - plain) * comes, 9.0 + 9.0 * self.curl.max(comes) + 8.0 * comes);
                    // It goes along with the body, and from where it was to where it hangs.
                    let foot = &mut self.feet[leg];
                    foot.at = (foot.at + m.vel * m.dt.min(0.05)).lerp(hangs, 1.0 - (-quick * m.dt).exp());
                    foot.heel = towards(foot.heel, heel, 8.0 + 8.0 * comes, m.dt);
                    if comes > 0.0 {
                        // What is still missing is made up for in the step that follows.
                        foot.off = (foot.at - strides).with_y(0.0);
                    }
                }
            }
            let foot = &self.feet[leg];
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
            let short = |l: usize| (at + hips * part(HIPS, LEGS[l][1])).distance(ankles[l]) - long * 0.995;
            let bears = |l: usize| if self.feet[l].carries { 1.0 } else if self.real && self.went { self.feet[l].comes } else { 0.0 };
            let need = (0..2).map(|l| short(l) * bears(l)).fold(0.0, f32::max);
            let need = (need * 1.15).min(0.24);
            // Down at once, or the foot is torn off the ground; up again without haste.
            self.sinks = if self.real { need.max(towards(self.sinks, need, 9.0, m.dt)) } else { need };
            at.y -= self.sinks;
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
            // With the hips low, landing or crouched, the leg in the air is drawn up under one and not dragged behind.
            let lifted = m.ground && !m.sliding && !self.feet[leg].carries;
            self.drawn[leg] = towards(self.drawn[leg], if lifted { 1.0 } else { 0.0 }, 18.0, m.dt);
            let deep = smooth(1.00, 0.65, (hip.y - self.feet[leg].at.y.min(m.feet.y)) / long) * self.drawn[leg];
            if deep > 0.0 {
                let ahead = facing(self.yaw) * Vec3::NEG_Z;
                let too_far = ((hip - ankles[leg]).dot(ahead) - long * (1.0 - 0.6 * deep)).max(0.0);
                // Over the ground it keeps the height it has, wherever it goes.
                let over = (ankles[leg].y - ground(ankles[leg]).0).min(high);
                ankles[leg] += ahead * too_far;
                ankles[leg].y = ankles[leg].y.min(hip.y - long * 0.35 * deep).max(ground(ankles[leg]).0 + over);
            }
            // Behind one a leg in the air is stretched only as far down as it points when it pushes off; the higher it is, the more its knee is bent.
            let ahead = facing(self.yaw) * Vec3::NEG_Z;
            let (to, over) = (ankles[leg] - hip, (ankles[leg].y - ground(ankles[leg]).0).min(high));
            let points = f32::atan2(-to.y, (-to.dot(ahead)).max(0.0));
            let most = long * (1.0 + (0.60 + 0.40 * smooth(0.25, 0.95, points) - 1.0) * self.drawn[leg]);
            if to.dot(ahead) < 0.0 && to.length() > most {
                ankles[leg] = hip + to * (most / to.length());
                ankles[leg].y = ankles[leg].y.max(ground(ankles[leg]).0 + over);
            }
            let (bend, ankle) = knee(hip, ankles[leg], upper.length(), lower.length(), look);
            // How the leg was made bends hardly at all: its knee looks ahead.
            // A knee is a hinge that lies across: said so, a thigh may come up level without turning over.
            let across = look.cross(Vec3::Y).normalize_or(facing(self.yaw) * Vec3::X);
            let front = |along: Vec3| if self.real { across.cross(along) } else { look };
            out.turn[thigh] = aim(upper, Vec3::NEG_Z, bend - hip, front(bend - hip));
            out.turn[shin] = aim(lower, Vec3::NEG_Z, ankle - bend, front(ankle - bend));
            if self.real {
                // A shin that swings up behind points where the knee looks: it is turned on from the thigh instead.
                let with = out.turn[thigh] * lower.normalize_or(Vec3::NEG_Y);
                let hinge = Quat::from_rotation_arc(with, (ankle - bend).normalize_or(Vec3::NEG_Y)) * out.turn[thigh];
                out.turn[shin] = out.turn[shin].slerp(hinge, smooth(0.0, 0.4, self.easy));
            }
            out.turn[half] = hips.slerp(out.turn[thigh], 0.5);
            out.turn[knee_half] = out.turn[thigh].slerp(out.turn[shin], 0.5);
            (out.at[half], out.at[thigh], out.at[knee_half], out.at[shin], out.at[foot]) = (hip, hip, bend, bend, ankle);
            out.at[toe] = ankle + out.turn[foot] * part(foot, toe);
        }
        for arm in 0..2 {
            let [half, upper, elbow_half, fore, hand] = ARMS[arm];
            let s = side(arm);
            // Each swings with the other leg.
            let goes = swing * s * (0.30 + 0.28 * run) * self.manner.arms;
            // Whoever is bent has the hands hanging a little ahead.
            let hang = self.manner.bent * (1.0 - bent);
            let ahead = goes + 0.35 * hang - 0.02 - 0.03 * run + 0.45 * bent + 0.02 * self.air - 0.5 * self.slide;
            let flex = 0.10 + 0.45 * hang + 0.22 * going + 1.00 * run + 0.45 * self.air + 0.7 * bent + goes.max(0.0) * 0.25;
            let out_by = 0.03 + 0.05 * going + 0.13 * self.air + 0.25 * self.slide;
            let shoulder = out.at[CHEST] + chest * part(CHEST, upper);
            let turn = chest * Quat::from_rotation_z(s * out_by) * Quat::from_rotation_x(ahead);
            // Hands come inwards a little as the elbow bends.
            let low = turn * Quat::from_rotation_y(s * 0.35 * smooth(0.2, 1.2, flex)) * Quat::from_rotation_x(flex);
            // Real arms point where they were seen to, whichever way the chest turns.
            let (turn, low, flex) = if much > 0.0 {
                let mut seen = stride.arms[arm];
                if self.manner.arms < 1.0 {
                    // The other arm, seen in a mirror, is half a round further on: between the two lies the middle of the swing.
                    let other = stride.arms[1 - arm];
                    let calm = |a: Vec3, b: Vec3| ((a + b * Vec3::new(-1.0, 1.0, 1.0)) * 0.5).lerp(a, self.manner.arms).normalize_or(a);
                    (seen.upper, seen.fore) = (calm(seen.upper, other.upper), calm(seen.fore, other.fore));
                }
                (seen.upper, seen.fore) = (Quat::from_rotation_x(0.35 * hang) * seen.upper, Quat::from_rotation_x(0.70 * hang) * seen.fore);
                let sagittal = |v: Vec3| Vec3::new(0.0, -v.z, v.y).normalize_or(Vec3::NEG_Z);
                let way = facing(self.yaw + left * 0.80);
                let up = way * aim(part(upper, fore), Vec3::NEG_Z, seen.upper, seen.fore + sagittal(seen.upper) * 0.6);
                let on = way * aim(part(fore, hand), Vec3::NEG_Z, seen.fore, sagittal(seen.fore));
                (turn.slerp(up, much), low.slerp(on, much), flex.lerp(seen.bend + 0.35 * hang, much))
            } else {
                (turn, low, flex)
            };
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
    /// How far the hips have given, and the head with them, because a foot stands lower than the leg is long.
    pub fn sunk(&self) -> f32 {
        self.sinks
    }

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
                // As thick as the thigh is, straight out from it: it slopes, and measured upward the hand sank into it.
                let along = (out.at[shin] - out.at[thigh]).normalize_or(Vec3::NEG_Z);
                let up = (Vec3::Y - along * along.y + chest * Vec3::NEG_Z * 0.1).normalize_or(Vec3::Y);
                (self.knees * bent, out.at[shin].lerp(out.at[thigh], 0.30) + up * (self.lap + PALM))
            } else {
                continue;
            };
            if much < 0.01 {
                continue;
            }
            let wrist = free.lerp(wrist, much);
            // Squatting or sliding with something in the hand the thighs are where an elbow would hang: it goes out to the side.
            // And on the knees the elbows look outward: straight down the fore-arm would go through the thigh, or between it and the belly.
            let aside = if m.holds[arm].is_some() { self.low.max(self.slide) } else { 0.75 };
            let pole = Vec3::new(s * 0.55, -1.0, 0.45).lerp(Vec3::new(s * 1.2, -0.05, 0.25), aside);
            let low = out.arm_to(rest, arm, wrist, chest * pole, chest);
            let lies = if m.holds[arm].is_some() {
                low
            } else {
                // Flat along the thigh, the palm on it: going on as the fore-arm does the fingers would be in it.
                let [_, thigh, _, shin, _, _] = LEGS[arm];
                let along = (out.at[shin] - out.at[thigh]).normalize_or(Vec3::NEG_Z);
                let made = Vec3::new(s * 0.23, -0.97, -0.05).normalize();
                let over = Vec3::Y - along * along.y;
                aim(made, Vec3::X * -s, (low * made).lerp(along + Vec3::NEG_Y * 0.15, 0.8), -over)
            };
            out.turn[hand] = out.turn[hand].slerp(lies, much);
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
        // As the arm hangs, its elbow looks back. Folded tight, `pole` may lie on the wrong side of the upper arm, which was then
        // wrung half round, sleeve and all: the back of an elbow is where the other half of the arm is not.
        let (up, down) = ((elbow - shoulder).normalize_or(Vec3::NEG_Y), (end - elbow).normalize_or(Vec3::NEG_Y));
        let back = |along: Vec3, away: Vec3| if (away - along * away.dot(along)).length() > 0.05 && (pole - along * pole.dot(along)).dot(away) < 0.0 { away } else { pole };
        let turn = aim(far_upper, Vec3::Z, up, back(up, -down));
        let low = aim(far_fore, Vec3::Z, down, back(down, up));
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
        for real in [false, true] {
            goes_so(real, speed, low, ground, &mut each);
        }
    }

    fn goes_so(real: bool, speed: f32, low: bool, ground: &dyn Fn(Vec3) -> (f32, Vec3), each: &mut impl FnMut(&Gait, &Pose, &Moment)) {
        let (rest, eyes) = made();
        let mut gait = Gait { real, ..default() };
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

    /// A shoulder turns the arm about its own length by a quarter at most, or the sleeve closes up like a sweet's wrapper.
    #[test]
    fn no_arm_is_wrung_in_a_crouch() {
        let (rest, eyes) = made();
        for real in [false, true] {
            for high in [0.92, 1.05, 1.2] {
                let mut gait = Gait { real, ..default() };
                for i in 0..240 {
                    let low = i > 60;
                    let m = Moment { eye: Vec3::Y * if low { high } else { 1.62 }, feet: Vec3::ZERO, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel: Vec3::ZERO, ground: true, low, sliding: false, dt: 1.0 / 60.0 };
                    let pose = gait.step(&m, &rest, eyes, &level);
                    for [_, upper, _, fore, _] in ARMS {
                        let axis = (rest[fore] - rest[upper]).normalize();
                        let (_, twist) = crate::world::anatomy::swing_twist(pose.turn[CHEST].inverse() * pose.turn[upper], axis);
                        let by = twist.angle_between(Quat::IDENTITY).to_degrees();
                        assert!(by < 90.0, "{by:.0} degrees, eye {high}, picture {i}");
                    }
                }
            }
        }
    }

    /// Every bone of somebody who crouches down and stays there, for `blender/people/legs/layers`: `POSES=file cargo test bones_in_a_crouch -- --ignored`.
    #[test]
    #[ignore]
    fn bones_in_a_crouch() {
        let (rest, eyes) = made();
        let mut all = vec![];
        for (real, pitch) in [(false, 0.0), (true, 0.0), (true, -0.8), (true, 0.6)] {
            for high in [0.92, 1.05, 1.2] {
                let mut gait = Gait { real, ..default() };
                for i in 0..240 {
                    let low = i > 60;
                    let m = Moment { eye: Vec3::Y * if low { high } else { 1.62 }, feet: Vec3::ZERO, yaw: 0.0, pitch, holds: [None; 2], vel: Vec3::ZERO, ground: true, low, sliding: false, dt: 1.0 / 60.0 };
                    let pose = gait.step(&m, &rest, eyes, &level);
                    if [60, 70, 80, 100, 239].contains(&i) {
                        all.push(serde_json::json!({"real": real, "pitch": pitch, "eye": high, "frame": i, "at": pose.at.map(|v| v.to_array()), "turn": pose.turn.map(|q| q.to_array()), "long": pose.long}));
                    }
                }
            }
        }
        std::fs::write(std::env::var("POSES").expect("POSES says where to"), serde_json::json!({"rest": rest.map(|v| v.to_array()), "poses": all}).to_string()).unwrap();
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
                        // From one walk to the other it is far.
                        assert!(a.distance(b) < 1e-4 || a.distance(b) > 5.0, "slides {} at {speed}", a.distance(b));
                    }
                    steps += usize::from(was[leg].is_none() && now.is_some());
                    was[leg] = now;
                }
            });
            assert!(speed == 0.0 || steps > 8, "{steps} steps at {speed}");
        }
    }

    #[test]
    fn heel_and_toe_come_down_once_a_step_the_heel_first_when_walking() {
        for (speed, heel_first) in [(1.3, true), (4.6, false), (0.0, false)] {
            let (mut came, mut steps) = ([vec![], vec![]], 0);
            let mut n = 0;
            goes_so(true, speed, false, &level, &mut |gait, _, _| {
                n += 1;
                steps += usize::from(gait.trod.is_some());
                for leg in 0..2 {
                    for part in 0..2 {
                        if let Some(hard) = gait.touched[leg][part] {
                            assert!((0.05..=1.0).contains(&hard));
                            came[leg].push((n, part));
                        }
                    }
                }
            });
            for one in &came {
                for part in 0..2 {
                    let of = one.iter().filter(|c| c.1 == part).count();
                    assert!((of as i32 - steps as i32 / 2).abs() <= 1, "part {part}: {of} times in {steps} steps at {speed}: {one:?}");
                }
                assert!(!heel_first || one.iter().skip(2).collect::<Vec<_>>().windows(2).all(|w| w[0].1 != w[1].1 && w[0].0 < w[1].0), "{one:?}");
            }
        }
    }

    /// Uphill, downhill, on a stair and in sand each foot is heard once a step, and in the picture in which it stands there.
    #[test]
    fn a_step_is_heard_when_the_foot_is_down_on_any_ground() {
        let grounds: [(&str, fn(Vec3) -> (f32, Vec3)); 5] = [
            ("up", |p| (-p.z * 0.35, Vec3::new(0.0, 1.0, 0.35).normalize())),
            ("down", |p| (p.z * 0.35, Vec3::new(0.0, 1.0, -0.35).normalize())),
            ("stair up", |p| (((-p.z).max(0.0) / 0.28).floor() * 0.17, Vec3::Y)),
            ("stair down", |p| (-((-p.z).max(0.0) / 0.28).floor() * 0.17, Vec3::Y)),
            ("sand", |p| ((p.z * 5.0).sin() * 0.03 + (p.x * 7.0).cos() * 0.01, Vec3::Y)),
        ];
        let rest = made().0;
        for ((what, ground), speed) in grounds.into_iter().flat_map(|g| [1.3, 2.6, 4.6].map(|v| (g, v))) {
            let (mut steps, mut heard, mut high) = (0i32, [[0i32; 2]; 2], 0.0f32);
            goes_so(true, speed, false, &ground, &mut |gait, pose, _| {
                steps += i32::from(gait.trod.is_some());
                for leg in 0..2 {
                    for part in 0..2 {
                        heard[leg][part] += i32::from(gait.touched[leg][part].is_some());
                    }
                    if gait.touched[leg].iter().any(Option::is_some) {
                        let ankle = LEGS[leg][4];
                        high = high.max(pose.at[ankle].y - rest[ankle].y - ground(gait.under(leg)).0);
                    }
                }
            });
            assert!(steps > 6 && heard.iter().flatten().all(|h| (h - steps / 2).abs() <= 1), "{what} at {speed}: {steps} steps, heard {heard:?}");
            assert!(high < 0.06, "{what} at {speed}: heard with the ankle {high:.3} too high");
        }
    }

    #[test]
    fn whoever_goes_backwards_comes_down_on_the_toes() {
        let (mut came, mut n) = ([vec![], vec![]], 0);
        goes_so(true, -1.6, false, &level, &mut |gait, _, _| {
            n += 1;
            for leg in 0..2 {
                came[leg].extend((0..2).filter(|part| gait.touched[leg][*part].is_some()).map(|part| (n, part)));
            }
        });
        for one in &came {
            // Heel and toe by turns, and from toe to heel it is a moment, from heel to the next toe a whole step.
            let toes: Vec<_> = one.windows(2).filter(|w| w[0].1 == 1).map(|w| (w[1].1, w[1].0 - w[0].0)).collect();
            assert!(toes.len() > 4 && toes.iter().all(|(part, later)| *part == 0 && *later < 15), "{one:?}");
        }
    }

    #[test]
    fn sliding_the_feet_lie_ahead_and_nobody_stops_with_a_leg_out_behind() {
        let (rest, eyes) = made();
        // Whether one slides before one stops, and the pace.
        for (slides, speed) in [(true, 8.0), (true, 4.0), (false, 8.0), (false, 4.6)] {
            for until in 60..75 {
                let mut gait = Gait::real();
                let mut feet = Vec3::ZERO;
                for i in 0..until + 30 {
                    let (goes, sliding) = (i < until, slides && (30..until).contains(&i));
                    let vel = if goes { Vec3::NEG_Z * speed } else { Vec3::ZERO };
                    feet += vel / 60.0;
                    let m = Moment { eye: feet + Vec3::Y * if sliding { 0.85 } else { 1.6 }, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low: sliding, sliding, dt: 1.0 / 60.0 };
                    let pose = gait.step(&m, &rest, eyes, &level);
                    // Above nought the ankle is behind the hips.
                    let behind = [LEGS[0][4], LEGS[1][4]].map(|a| pose.at[a].z - pose.at[HIPS].z);
                    if sliding && i > 50 {
                        assert!(behind.iter().all(|b| *b < -0.2), "sliding at {speed} the ankles are {behind:?} behind");
                    }
                    // A foot on the ground may still wait for its turn; one in the air may not stick out.
                    let out = [0, 1].map(|leg| if pose.at[LEGS[leg][4]].y > 0.22 { behind[leg] } else { 0.0 });
                    if i >= until + 7 {
                        assert!(out.iter().all(|b| *b < 0.35), "{} pictures after stopping from {speed}, slid {slides}, stopped at {until}: {out:?}", i - until);
                    }
                }
            }
        }
    }

    #[test]
    fn who_stops_after_a_leap_has_both_legs_down_soon() {
        let (rest, eyes) = made();
        let mut worst = 0;
        for speed in [4.6, 8.0] {
            for runs_on in 0..20 {
                let mut gait = Gait::real();
                let mut feet = Vec3::ZERO;
                let until = 90 + runs_on;
                for i in 0..until + 40 {
                    let ground = !(60..90).contains(&i);
                    // The body brakes at 45 m a second in a second: `Limbs::grips` in `motion.rs`.
                    let vel = Vec3::new(0.0, if ground { 0.0 } else { (75.0 - i as f32) * 0.25 }, -(speed - 0.75 * (i - until + 1).max(0) as f32).max(0.0));
                    feet += vel / 60.0;
                    let m = Moment { eye: feet + Vec3::Y * 1.6, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground, low: false, sliding: false, dt: 1.0 / 60.0 };
                    let pose = gait.step(&m, &rest, eyes, &|_| (0.0, Vec3::Y));
                    let out = [0, 1].iter().any(|leg| pose.at[LEGS[*leg][4]].y > 0.22 && pose.at[LEGS[*leg][4]].z - pose.at[HIPS].z > 0.35);
                    if i >= until && out {
                        worst = worst.max(i - until);
                    }
                }
            }
        }
        // From 8 m a second one stands after 11.
        assert!(worst < 12, "a leg sticks out behind for {worst} pictures after stopping");
    }

    #[test]
    fn out_of_a_leap_both_feet_come_down_once_and_harder_from_higher() {
        let (rest, eyes) = made();
        let mut hard = vec![];
        for fell in [3.0, 9.0] {
            let mut gait = Gait::real();
            let mut came = vec![];
            for i in 0..120 {
                let ground = !(20..40).contains(&i);
                let m = Moment { eye: Vec3::Y * 1.6, feet: Vec3::ZERO, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel: if ground { Vec3::ZERO } else { Vec3::NEG_Y * fell }, ground, low: false, sliding: false, dt: 1.0 / 60.0 };
                gait.step(&m, &rest, eyes, &level);
                assert!(gait.landed == (i == 40));
                came.extend(gait.touched.iter().flatten().flatten().map(|h| (i, *h)));
            }
            assert!(came.len() == 4 && came.iter().all(|c| c.0 == 40), "{came:?}");
            hard.push(came[1].1);
        }
        assert!(hard[1] > hard[0] + 0.3);
    }

    /// Out of slides and off walls one goes faster than anybody runs: then the steps get longer, and don't whirr.
    /// Her legs are shorter than those of the people measured, so she takes more steps: 5.7 a second at 13, and it was over 7.
    #[test]
    fn whoever_goes_faster_than_a_sprint_takes_longer_steps() {
        let (rest, _) = made();
        let whole = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        let mut said = String::new();
        for speed in [8.4f32, 9.4, 10.6, 13.0] {
            let (mut steps, mut pictures, mut long, mut slid, mut was) = (0, 0, 0.0f32, 0.0f32, [None::<Vec3>; 2]);
            goes_so(true, speed, false, &level, &mut |gait, pose, _| {
                pictures += 1;
                for (leg, bones) in LEGS.iter().enumerate() {
                    long = long.max(pose.at[bones[1]].distance(pose.at[bones[4]]) / whole);
                    let foot = &gait.feet[leg];
                    if foot.carries {
                        match was[leg] {
                            Some(at) => slid = slid.max(at.distance(foot.at)),
                            None => steps += 1,
                        }
                    }
                    was[leg] = foot.carries.then_some(foot.at);
                }
            });
            let often = steps as f32 * 60.0 / pictures as f32;
            said += &format!("{speed} m/s: {often:.2} steps a second, leg {long:.3}, slid {slid:.3}\n");
            assert!((3.9..5.9).contains(&often) && long < 1.03 && slid < 1e-3, "{said}");
        }
        println!("{said}");
    }

    /// Out of a leap at a run, from any moment of the stride: one leg ahead and the other behind when the ground comes, the one ahead
    /// touches first and at once, and no foot jumps then.
    #[test]
    fn who_comes_down_at_a_run_runs_on() {
        let (rest, eyes) = made();
        let whole = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        let mut good = true;
        for (runs_on, speed, falls, aside) in [false, true].into_iter().flat_map(|r| [4.6f32, 6.0, 8.4, 9.4].into_iter().flat_map(move |s| [0.0f32, 0.9].map(|f| (r, s, f, 0.0f32))))
            .chain([false, true].into_iter().flat_map(|r| [0.4f32, 0.8, 1.2, PI / 2.0].map(|a| (r, 4.6, 0.9, a)))) {
            let (mut apart, mut waits, mut jumps, mut first, mut long) = (9.0f32, 0, 0.0f32, 0, 0.0f32);
            for begins in 0..16 {
                let (mut gait, mut feet, mut vel, dt) = (Gait { runs_on, ..Gait::real() }, Vec3::Y * falls, facing(aside) * Vec3::NEG_Z * speed, 1.0 / 60.0);
                let way = vel / speed;
                // Up off the ground with a leap, or only down from something.
                let from = 60 + begins * 3;
                let (mut landed, mut was, mut wide, mut ahead, mut touched, mut fell) = (None, [Vec3::ZERO; 2], 0.0, 0, false, 0.0);
                for i in 0..from + 120 {
                    let edge = if i < from { falls } else { 0.0 };
                    if i == from {
                        vel.y = if falls > 0.0 { -2.5 } else { 4.6 };
                    }
                    if i >= from && landed.is_none() {
                        vel.y -= 14.5 * dt;
                    }
                    feet += vel * dt;
                    let ground = i < from || landed.is_some() || feet.y <= edge;
                    fell = if i >= from && landed.is_none() { vel.y } else { fell };
                    if ground {
                        (feet.y, vel.y) = (edge, 0.0);
                    }
                    let m = Moment { eye: feet + Vec3::Y * 1.6, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground, low: false, sliding: false, dt };
                    let pose = gait.step(&m, &rest, eyes, &|_| (edge, Vec3::Y));
                    let now = [0, 1].map(|l| pose.at[LEGS[l][4]] - feet);
                    if i >= from && ground && landed.is_none() {
                        landed = Some(i);
                    }
                    match landed {
                        None => (wide, ahead) = ((now[0] - now[1]).dot(way).abs(), usize::from((now[1] - now[0]).dot(way) > 0.0)),
                        Some(l) if i < l + 30 => {
                            for leg in 0..2 {
                                // What the body itself does in this picture is no jump, nor is a foot that stays where it stands.
                                if i < l + 3 {
                                    jumps = jumps.max((now[leg] - was[leg]).length() - speed.hypot(fell) * dt);
                                }
                                long = long.max(pose.at[LEGS[leg][4]].distance(pose.at[LEGS[leg][1]]) / whole);
                            }
                            if let Some(leg) = (0..2).find(|l| gait.touched[*l].iter().any(Option::is_some)).filter(|_| !touched) {
                                touched = true;
                                waits = waits.max(i - l);
                                first += usize::from(leg == ahead);
                            }
                        }
                        _ => {}
                    }
                    was = now;
                }
                apart = apart.min(wide);
            }
            println!("runs_on {runs_on} {speed} m/s, {aside:.1} aside, {}: feet at least {apart:.2} m apart, touches after at most {waits} pictures, the one ahead first {first} of 16, jumps {jumps:.3} m, longest leg {long:.3}", if falls > 0.0 { "down 0.9 m" } else { "leap" });
            good &= !runs_on || (aside > 1.5 && jumps < 0.15) || (apart > 0.5 && waits <= 1 && first == 16 && jumps < 0.07);
        }
        assert!(good);
    }

    #[test]
    fn who_runs_on_out_of_a_leap_lands_once() {
        let (rest, eyes) = made();
        let (mut gait, mut landed, mut steps) = (Gait::real(), 0, 0);
        let mut feet = Vec3::ZERO;
        for i in 0..180 {
            let ground = !(60..90).contains(&i);
            let vel = Vec3::new(0.0, if ground { 0.0 } else { -5.0 }, -4.6);
            feet.z += vel.z / 60.0;
            let m = Moment { eye: feet + Vec3::Y * 1.6, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground, low: false, sliding: false, dt: 1.0 / 60.0 };
            gait.step(&m, &rest, eyes, &level);
            landed += usize::from(gait.landed);
            steps += usize::from(i >= 90 && gait.touched.iter().flatten().any(Option::is_some));
        }
        assert!(landed == 1 && steps > 3, "{landed} landings, {steps} steps after");
    }

    /// Over a trunk at a sprint, down behind it, and on, or stopped dead so many pictures later: no leg stays stretched out behind.
    /// As `moves.rs` and `camera.rs` have it: low while one goes over, and the eye still coming up as one lands.
    #[test]
    fn no_leg_trails_behind_whoever_lands_from_a_vault() {
        let (rest, eyes) = made();
        let whole = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        let (mut said, mut table, mut most) = (String::new(), String::new(), 0);
        for (fps, stops) in [60.0f32, 30.0].into_iter().flat_map(|f| [None, Some(0), Some(1), Some(3), Some(8)].map(|s| (f, s))) {
            // Where one is in one's stride when it begins makes the difference.
            for (begins, real) in (0..8).flat_map(|b| [(b, false), (b, true)]) {
                let (mut gait, mut feet, mut vel, mut down, mut dip) = (Gait { real, ..default() }, Vec3::ZERO, Vec3::NEG_Z * 8.4, 0.0f32, 0.0f32);
                let dt = 1.0 / fps;
                let (from, over) = (fps as i32 + begins * (fps / 30.0) as i32, (0.18 * fps) as i32);
                let (mut landed, mut held, mut worst) = (None, [0; 2], 0);
                for i in 0..(fps * 2.2) as i32 {
                    let done = (i - from) as f32 / over as f32;
                    let low = (0.0..1.0).contains(&done);
                    if low {
                        vel = Vec3::new(0.0, -2.5, -8.4);
                        feet = Vec3::new(0.0, (done + 1.0 / over as f32).min(1.0) * 0.92, feet.z - 7.6 * dt);
                        gait.curl = (done * PI).sin().max(0.0);
                    } else {
                        gait.curl = 0.0;
                        if feet.y > 0.0 {
                            vel.y -= 14.5 * dt;
                        }
                        if landed.is_some_and(|l| stops.is_some_and(|s| i >= l + s)) {
                            vel.z = (vel.z + 45.0 * dt).min(0.0);
                        }
                        feet += vel * dt;
                        if feet.y <= 0.0 {
                            if vel.y < 0.0 && landed.is_none() && i > from {
                                (landed, dip) = (Some(i), 0.12);
                            }
                            (feet.y, vel.y) = (0.0, 0.0);
                        }
                    }
                    down += (if low { 0.70 } else { 0.0 } - down) * (1.0 - (-11.0 * dt).exp());
                    dip *= (-7.0 * dt).exp();
                    let ground = !low && feet.y <= 0.0;
                    let m = Moment { eye: feet + Vec3::Y * (1.62 - down - dip), feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground, low, sliding: false, dt };
                    let pose = gait.step(&m, &rest, eyes, &level);
                    let Some(since) = landed.map(|l| i - l).filter(|s| *s < (fps * 0.5) as i32) else { continue };
                    for leg in 0..2 {
                        let to = pose.at[LEGS[leg][4]] - pose.at[LEGS[leg][1]];
                        // Long, and nearer to level than to upright.
                        let trails = to.length() > whole * 0.88 && to.z > 0.0 && to.y > -0.6 * to.z;
                        held[leg] = if trails { held[leg] + 1 } else { 0 };
                        worst = worst.max((held[leg] as f32 * dt * 1000.0) as i32);
                        if fps == 30.0 && stops == Some(1) && begins % 3 == 0 {
                            let f = &gait.feet[leg];
                            said += &format!("b{begins} +{since} leg {leg} v {:.1} hip {:.2} back {:.2} down {:.2} long {:.2} foot y {:.2} from {:.2} phase {:.2} carries {} {}\n", -vel.z, pose.at[LEGS[leg][1]].y, to.z, -to.y, to.length() / whole, f.at.y, f.from.y, gait.phase, f.carries, if trails { "TRAILS" } else { "" });
                        }
                    }
                }
                most = most.max(worst);
                if worst >= 70 {
                    table += &format!("{fps} stops {stops:?} begins {begins} real {real}: {worst} ms\n");
                }
            }
        }
        assert!(most < 70, "a leg trails for {most} ms\n{table}{said}");
    }

    /// Seen from outside on 31 December: running downhill and stopping, the back leg was up level with the hips and came in only after
    /// 0.6 s; and then one stood there with bent knees, one foot behind the other.
    #[test]
    fn whoever_stops_on_a_slope_stands_straight_soon() {
        let (rest, eyes) = made();
        let whole = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        let (mut table, mut most, mut bent, mut apart) = (String::new(), 0, 1.0f32, 0.0f32);
        for (speed, falls) in [1.4, 4.6, 8.4].into_iter().flat_map(|v| [0.0, -0.15, -0.35, 0.25].map(|f| (v, f))) {
            for (fps, brakes, real) in [false, true].into_iter().flat_map(|r| [(60.0f32, 45.0f32, r), (30.0, 45.0, r), (60.0, 14.0, r)]) {
                let (mut held, mut worst, mut stands, mut wide, mut table_at) = (0, 0, 1.0f32, 0.0f32, 0);
                for begins in 0..8 {
                    let ground = |p: Vec3| slope(p, falls);
                    let (mut gait, mut feet, mut vel, dt) = (Gait { real, ..default() }, Vec3::ZERO, Vec3::ZERO, 1.0 / fps);
                    let until = (fps * 1.5) as i32 + begins * (fps / 30.0) as i32;
                    for i in 0..until + (fps * 1.6) as i32 {
                        vel = vel.move_towards(Vec3::NEG_Z * if i < until { speed } else { 0.0 }, brakes * dt);
                        feet += vel * dt;
                        feet.y = ground(feet).0;
                        let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel: vel.with_y(-vel.z * falls), ground: true, low: false, sliding: false, dt };
                        let pose = gait.step(&m, &rest, eyes, &ground);
                        let legs = [0, 1].map(|l| pose.at[LEGS[l][4]] - pose.at[LEGS[l][1]]);
                        let trails = i > fps as i32 && legs.iter().any(|to| to.length() > whole * 0.88 && to.z > 0.0 && to.y > -0.6 * to.z);
                        held = if trails { held + 1 } else { 0 };
                        let ms = (held as f32 * dt * 1000.0) as i32;
                        if ms > worst {
                            (worst, table_at) = (ms, i - until);
                        }
                        if i > until + (fps * 1.3) as i32 {
                            stands = stands.min(legs[0].length().max(legs[1].length()) / whole);
                            wide = wide.max((legs[0].z - legs[1].z).abs());
                        }
                    }
                }
                (most, bent, apart) = (most.max(worst), bent.min(stands), apart.max(wide));
                if worst < 70 && stands > 0.965 && wide < 0.14 {
                    continue;
                }
                table += &format!("{speed} m/s falls {falls} {fps} fps brakes {brakes} real {real}: trails {worst} ms at {table_at}, stands {stands:.3} apart {wide:.2}\n");
            }
        }
        println!("{table}");
        assert!(most < 70 && bent > 0.965 && apart < 0.14, "a leg trails {most} ms, stands {bent:.3} of its length, feet {apart:.2} m apart\n{table}");
    }

    /// Also from 31 December: turning on the spot ended in the same stance as stopping did.
    #[test]
    fn whoever_turns_on_the_spot_stands_straight_soon() {
        let (rest, eyes) = made();
        let whole = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        for (by, takes) in [(0.6f32, 0.2f32), (1.2, 0.3), (-2.0, 0.5), (3.1, 0.6), (-3.1, 2.0), (6.0, 1.5)] {
            for (fps, real) in [(30.0f32, false), (60.0, false), (30.0, true), (60.0, true)] {
                let (mut gait, dt) = (Gait { real, ..default() }, 1.0 / fps);
                for i in 0..((1.0 + takes + 2.2) * fps) as i32 {
                    let yaw = by * ((i as f32 * dt - 1.0) / takes).clamp(0.0, 1.0);
                    let m = Moment { eye: Vec3::Y * 1.62, feet: Vec3::ZERO, yaw, pitch: 0.0, holds: [None; 2], vel: Vec3::ZERO, ground: true, low: false, sliding: false, dt };
                    let pose = gait.step(&m, &rest, eyes, &level);
                    if i as f32 * dt > 1.0 + takes + 1.6 {
                        let legs = [0, 1].map(|l| facing(gait.yaw).inverse() * (pose.at[LEGS[l][4]] - pose.at[LEGS[l][1]]));
                        let (stands, apart) = (legs[0].length().max(legs[1].length()) / whole, (legs[0].z - legs[1].z).abs());
                        assert!(stands > 0.965 && apart < 0.14, "by {by} in {takes} s at {fps}, real {real}: stands {stands:.3}, feet {apart:.2} m apart");
                    }
                }
            }
        }
    }

    #[test]
    fn real_people_take_as_many_steps_as_were_counted() {
        // Steps a minute, measured: 104 at 1.22 m/s, 181 at 4.73. This one's legs are shorter.
        let (rest, _) = made();
        let leg = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        for (speed, wanted) in [(1.22, 104.0), (1.6, 116.0), (4.73, 181.0)] {
            let (mut steps, mut was, mut pictures) = (0, [true; 2], 0);
            goes_so(true, speed, false, &level, &mut |gait, _, _| {
                pictures += 1;
                for leg in 0..2 {
                    let now = gait.feet[leg].carries;
                    steps += i32::from(now && !was[leg]);
                    was[leg] = now;
                }
            });
            let minute = steps as f32 * 3600.0 / pictures as f32;
            let wanted = wanted * strides::LEG / leg;
            assert!((minute - wanted).abs() < 13.0, "{minute} for {wanted} at {speed}");
        }
    }

    #[test]
    #[ignore = "prints one stride, to look at"]
    fn shows_a_stride() {
        for real in [false, true] {
            for speed in [1.3, 4.6, 8.4] {
                let (mut n, mut was) = (0, None::<Pose>);
                goes_so(real, speed, false, &level, &mut |gait, pose, _| {
                    n += 1;
                    if n < 80 {
                        let lean = |q: Quat| (q * Vec3::NEG_Y).z.atan2(-(q * Vec3::NEG_Y).y).to_degrees();
                        let [_, thigh, _, shin, foot, _] = LEGS[0];
                        let by = was.as_ref().map_or(0.0, |w| pose.turn[shin].angle_between(w.turn[shin]).to_degrees());
                        println!("{real} {speed} {:.3} bears {} heel {:4.0} thigh {:4.0} shin {:4.0} ({by:4.1}) foot up {:.3} hips up {:.3} yaw {:.1}", gait.round(0), u8::from(gait.feet[0].carries), gait.feet[0].heel.to_degrees(), lean(pose.turn[thigh]), lean(pose.turn[shin]), pose.at[foot].y, pose.at[HIPS].y, pose.turn[HIPS].to_euler(EulerRot::YXZ).0.to_degrees());
                    }
                    was = Some(pose.clone());
                });
            }
        }
    }

    #[test]
    fn nothing_of_a_real_walk_jumps_from_one_picture_to_the_next() {
        for speed in [1.3, 4.6, 8.4] {
            let mut was: Option<Pose> = None;
            goes_so(true, speed, false, &level, &mut |_, pose, m| {
                if let Some(was) = &was {
                    for (i, name) in BONES.iter().enumerate() {
                        let gone = (pose.at[i] - was.at[i] - m.vel * m.dt).length();
                        assert!(gone < 0.05 + speed * 0.035, "{name} goes {gone} at {speed}");
                        let turned = pose.turn[i].angle_between(was.turn[i]);
                        assert!(turned < 0.14 + 0.05 * speed, "{name} turns {turned} at {speed}");
                    }
                }
                was = Some(pose.clone());
            });
        }
    }

    /// What people do between standing, walking and running: speed, where to and where they look, second by second.
    /// `(name, how the ground lies, what is wanted at a time)`: speed and direction in radians.
    type Scene = (&'static str, fn(Vec3) -> (f32, Vec3), fn(f32) -> (f32, f32));

    fn slope(p: Vec3, by: f32) -> (f32, Vec3) {
        (-p.z * by, Vec3::new(0.0, 1.0, by).normalize())
    }

    const SCENES: [Scene; 14] = [
        ("steady 1.4", level, |_| (1.4, 0.0)),
        ("steady 4.6", level, |_| (4.6, 0.0)),
        ("steady 8.4", level, |_| (8.4, 0.0)),
        ("start 1.4", level, |t| (if t < 1.0 { 0.0 } else { 1.4 }, 0.0)),
        ("start 4.6", level, |t| (if t < 1.0 { 0.0 } else { 4.6 }, 0.0)),
        ("stop 1.4", level, |t| (if t < 2.33 { 1.4 } else { 0.0 }, 0.0)),
        ("stop 4.6", level, |t| (if t < 2.33 { 4.6 } else { 0.0 }, 0.0)),
        ("stop 8.4", level, |t| (if t < 2.33 { 8.4 } else { 0.0 }, 0.0)),
        ("walk, run, sprint, walk", level, |t| (if t < 2.0 { 1.4 } else if t < 3.5 { 4.6 } else if t < 5.0 { 8.4 } else { 1.4 }, 0.0)),
        ("quarter turn at 4.6", level, |t| (4.6, if t < 2.4 { 0.0 } else { ((t - 2.4) * 5.0).min(PI * 0.5) })),
        ("about turn at 1.4", level, |t| (1.4, if t < 2.4 { 0.0 } else { ((t - 2.4) * 5.0).min(PI) })),
        ("up a slope", |p| slope(p, 0.27), |_| (4.6, 0.0)),
        ("down a slope", |p| slope(p, -0.27), |_| (4.6, 0.0)),
        ("up stairs", |p| (((-p.z).max(0.0) / 0.28).floor() * 0.17, Vec3::Y), |_| (1.6, 0.0)),
    ];

    /// The worst of a scene, each with the second it happened: how far a standing foot slides, how suddenly hips and feet
    /// change their speed (metres a second from one picture to the next), how far a joint turns in one picture, a leg pulled longer
    /// than it is, a sole under the ground.
    fn plays(real: bool, (_, ground, wants): &Scene) -> ([(f32, f32); 6], &'static str) {
        let (rest, eyes) = made();
        let mut gait = Gait { real, ..default() };
        let (mut feet, mut vel, mut view) = (Vec3::ZERO, Vec3::ZERO, 0.0f32);
        let mut worst = [(0.0f32, 0.0f32); 6];
        let mut which_joint = "";
        let mut was: Vec<(Pose, [Option<Vec3>; 2], Vec3)> = vec![];
        let long = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
        for i in 0..400 {
            let (dt, t) = (1.0 / 60.0, i as f32 / 60.0);
            let (speed, yaw) = wants(t);
            vel = vel.move_towards(facing(yaw) * Vec3::NEG_Z * speed, 42.0 * dt);
            feet += vel * dt;
            // The view rides over stairs, as the player's does.
            let high = ground(feet).0;
            view = if i == 0 { high } else { towards(view, high, 14.0, dt) };
            feet.y = view;
            let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw, pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
            let pose = gait.step(&m, &rest, eyes, ground);
            let stands = [0, 1].map(|leg| gait.planted(leg).then_some(gait.feet[leg].at));
            if i > 40 {
                let mut note = |which: usize, much: f32| {
                    if much > worst[which].0 {
                        worst[which] = (much, t);
                    }
                };
                let [.., (b, _, _), (a, foot, _)] = was.as_slice() else { unreachable!() };
                for leg in 0..2 {
                    if let (Some(p), Some(q)) = (foot[leg], stands[leg]) {
                        note(0, p.distance(q));
                    }
                    let [_, thigh, _, _, ankle, _] = LEGS[leg];
                    note(2, (pose.at[ankle] - a.at[ankle] * 2.0 + b.at[ankle]).length() / dt);
                    note(4, pose.at[thigh].distance(pose.at[ankle]) / long - 1.0);
                    let sole = pose.at[ankle] - pose.turn[ankle] * Vec3::Y * rest[ankle].y;
                    note(5, ground(sole).0 - sole.y);
                }
                note(1, (pose.at[HIPS] - a.at[HIPS] * 2.0 + b.at[HIPS]).length() / dt);
                for bone in 0..27 {
                    let turned = pose.turn[bone].angle_between(a.turn[bone]).to_degrees();
                    if turned > worst[3].0 {
                        (worst[3], which_joint) = ((turned, t), BONES[bone]);
                    }
                }
            }
            was.push((pose, stands, feet));
        }
        (worst, which_joint)
    }

    #[test]
    #[ignore = "prints the worst of every scene, to look at"]
    fn shows_what_happens_between() {
        println!("{:26}{:>16}{:>16}{:>16}{:>16}{:>16}{:>16}", "", "slides cm", "hips m/s", "feet m/s", "joint deg", "leg too long %", "sole under cm");
        for scene in &SCENES {
            for real in [false, true] {
                let by = [100.0, 1.0, 1.0, 1.0, 100.0, 100.0];
                let (worst, joint) = plays(real, scene);
                let said: String = worst.iter().zip(by).map(|((much, when), by)| format!("{:>9.2} @{when:<5.2}", much * by)).collect();
                println!("{:22}{:4}{said} {joint}", scene.0, if real { "new" } else { "old" });
            }
        }
    }

    /// How low the hips come in the second after a stop, against the lowest in the run before it.
    #[test]
    fn whoever_stops_does_not_sit_down_first() {
        let (rest, eyes) = made();
        // From a sprint to nothing in a fifth of a second: there the knees give, as anybody's would.
        for (speed, more) in [(1.4, 0.01), (4.6, 0.035), (8.4, 0.08)] {
            // Wherever in the stride it happens.
            for stop in (120..140).step_by(3) {
                let mut gait = Gait { real: true, ..default() };
                let (mut feet, mut vel, mut runs, mut stops) = (Vec3::ZERO, Vec3::ZERO, f32::MAX, (f32::MAX, 0));
                for i in 0..stop + 60 {
                    let dt = 1.0 / 60.0;
                    vel = vel.move_towards(Vec3::NEG_Z * if i < stop { speed } else { 0.0 }, 42.0 * dt);
                    feet += vel * dt;
                    let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                    let hips = gait.step(&m, &rest, eyes, &level).at[HIPS].y;
                    if (60..stop).contains(&i) {
                        runs = runs.min(hips);
                    } else if i >= stop && hips < stops.0 {
                        stops = (hips, i - stop);
                    }
                }
                assert!(stops.0 > runs - more, "out of {speed}, stopped at {stop}: hips at {:.3}, {} pictures after, {runs:.3} before", stops.0, stops.1);
            }
        }
    }

    /// Somebody old: shorter steps and more of them, less arm, head lower and further ahead; and feet stand as firmly.
    #[test]
    fn the_old_go_like_the_old() {
        let (rest, eyes) = made();
        for speed in [0.0, 0.7, 1.2, 1.6] {
            let mut seen = [[0.0_f32; 6]; 2];
            for (who, manner) in [Manner::USUAL, Manner::OLD].into_iter().enumerate() {
                let mut gait = Gait::of(manner);
                let (mut feet, mut trod, mut hands, mut knees) = (Vec3::ZERO, vec![], [f32::MAX, f32::MIN], f32::MAX);
                let mut stood: [Option<Vec3>; 2] = [None; 2];
                for i in 0..900 {
                    let dt = 1.0 / 60.0;
                    let vel = Vec3::NEG_Z * speed;
                    feet += vel * dt;
                    let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                    let pose = gait.step(&m, &rest, eyes, &level);
                    if i < 120 {
                        continue;
                    }
                    if let Some((_, at)) = gait.trod {
                        trod.push(at.z);
                    }
                    for leg in 0..2 {
                        let at = gait.feet[leg].carries.then_some(gait.feet[leg].at);
                        if let (Some(at), Some(was)) = (at, stood[leg]) {
                            assert!(at.distance(was) < 1e-3, "a foot slides at {speed}");
                        }
                        stood[leg] = at;
                        assert!(pose.at[LEGS[leg][4]].y > 0.06, "a foot sinks at {speed}: {}", pose.at[LEGS[leg][4]].y);
                        knees = knees.min((pose.at[LEGS[leg][3]] - pose.at[LEGS[leg][1]]).angle_between(pose.at[LEGS[leg][4]] - pose.at[LEGS[leg][3]]).to_degrees());
                    }
                    let hand = pose.at[ARMS[1][4]].z - pose.at[CHEST].z;
                    hands = [hands[0].min(hand), hands[1].max(hand)];
                    let row = &mut seen[who];
                    row[2] += pose.at[HEAD].y / 780.0;
                    row[3] += (pose.at[HIPS].z - pose.at[HEAD].z) / 780.0;
                    row[5] += pose.at[HIPS].y / 780.0;
                }
                let steps: Vec<f32> = trod.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
                (seen[who][0], seen[who][1], seen[who][4]) = (steps.iter().sum::<f32>() / steps.len().max(1) as f32, hands[1] - hands[0], knees);
            }
            let [usual, old] = seen;
            println!("{speed}: step, hand's way, head high, head ahead of hips, straightest knee, hips high\n   {usual:.3?}\n   {old:.3?}");
            assert!(old[3] > usual[3] + 0.05 && old[2] < usual[2] - 0.005 && old[2] > usual[2] - 0.11, "the back");
            if speed > 0.6 {
                assert!((old[0] / usual[0] - Manner::OLD.steps).abs() < 0.07 && old[1] < usual[1] * 0.65, "steps and arms");
            }
        }
    }

    /// A minute and a half of waiting: now on one leg, now on the other, the free knee gives, nothing jerks, no sole moves.
    #[test]
    fn whoever_waits_shifts_their_weight() {
        let (rest, eyes) = made();
        let mut gait = Gait { real: true, ..default() };
        let (mut was, mut stood, mut began): (Option<Pose>, _, _) = (None, None, None);
        let (mut far, mut knees, mut changes, mut on) = ([0.0_f32; 2], 0.0_f32, 0, 0.0);
        for i in 0..90 * 60 {
            let m = Moment { eye: Vec3::Y * 1.62, feet: Vec3::ZERO, yaw: 0.0, pitch: 0.0, holds: [None; 2], vel: Vec3::ZERO, ground: true, low: false, sliding: false, dt: 1.0 / 60.0 };
            let pose = gait.step(&m, &rest, eyes, &level);
            if i < 60 {
                continue;
            }
            let feet = [LEGS[0][4], LEGS[1][4]].map(|f| pose.at[f]);
            let first = *stood.get_or_insert(feet);
            assert!(feet[0].distance(first[0]) < 1e-3 && feet[1].distance(first[1]) < 1e-3, "a foot moves");
            let head = *began.get_or_insert(pose.at[HEAD]);
            // The hips go nine centimetres, the head six or seven, as in the recording, and it keeps its height.
            assert!(pose.at[HEAD].distance(head) < 0.08, "the head goes {:?}", pose.at[HEAD] - head);
            let x = pose.at[HIPS].x;
            far = [far[0].min(x), far[1].max(x)];
            let bend = |leg: [usize; 6]| (pose.at[leg[3]] - pose.at[leg[1]]).angle_between(pose.at[leg[4]] - pose.at[leg[3]]).to_degrees();
            if gait.rests.on.abs() > 0.95 {
                let (stands, free) = if gait.rests.on < 0.0 { (0, 1) } else { (1, 0) };
                knees = knees.max(bend(LEGS[free]) - bend(LEGS[stands]));
                changes += usize::from(on != gait.rests.on.signum());
                on = gait.rests.on.signum();
            }
            if let Some(was) = &was {
                for (i, name) in BONES.iter().enumerate() {
                    assert!((pose.at[i] - was.at[i]).length() < 0.006, "{name} goes {:?}", pose.at[i] - was.at[i]);
                    assert!(pose.turn[i].angle_between(was.turn[i]) < 0.03, "{name} turns");
                }
            }
            was = Some(pose);
        }
        println!("hips {far:?}, the free knee {knees:.0} degrees more, {changes} changes");
        assert!(far[0] < -0.05 && far[1] > 0.05, "{far:?}");
        assert!((8.0..40.0).contains(&knees), "{knees}");
        assert!((4..20).contains(&changes), "{changes}");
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
            goes(speed, low, &level, |gait, pose, m| {
                // Real hips sway and go to and fro under a view that does not.
                let sways = if gait.real { 0.05 } else { 0.0 };
                let sees = pose.at[HEAD] + pose.turn[HEAD] * (eyes - rest[HEAD]);
                assert!(sees.with_y(0.0).distance(m.eye.with_y(0.0)) < BACK + 0.01 + sways && (m.eye.y - sees.y).abs() < 0.25, "{sees} for {}", m.eye);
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

    /// A reviewer's trial: ways of going that no scene has. For each the worst jump of an ankle beyond the body's own way, in cm.
    #[test]
    #[ignore = "prints"]
    fn review_shows_the_untried() {
        let stairs: fn(Vec3) -> (f32, Vec3) = |p| (-((-p.z).max(0.0) / 0.28).floor() * 0.17, Vec3::Y);
        type Way = fn(f32) -> f32;
        // Which way one goes, against the way one looks.
        let ways: [(&str, Way); 5] = [("ahead", |_| 0.0), ("sideways", |_| PI * 0.5), ("sideways, view wobbles", |t| PI * 0.5 + 0.12 * (t * 9.0).sin()), ("slanting ahead", |_| PI * 0.25), ("back", |_| PI)];
        for (what, way) in ways {
            for speed in [1.4f32, 4.6, 8.4, 10.6, 13.0] {
                for fps in [60.0f32, 25.0, 12.0] {
                    for (land, ground) in [("level", level as fn(Vec3) -> (f32, Vec3)), ("down stairs", stairs)] {
                        if land != "level" && (what != "ahead" || speed > 2.0) { continue; }
                        for real in [false, true] {
                            let (rest, eyes) = made();
                            let mut gait = Gait { real, ..default() };
                            let (mut feet, mut view, mut was) = (Vec3::ZERO, 0.0f32, None::<(Pose, Vec3)>);
                            let (mut jump, mut turn, mut flips, mut side_was, mut trods, mut torn) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32), 0, None, 0, 0.0f32);
                            let long = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
                            for i in 0..(fps * 7.0) as usize {
                                let (dt, t) = (1.0 / fps, i as f32 / fps);
                                // One goes along -z; the view is turned away from that.
                                let vel = Vec3::NEG_Z * speed;
                                feet += vel * dt;
                                let high = ground(feet).0;
                                view = if i == 0 { high } else { towards(view, high, 14.0, dt) };
                                feet.y = view;
                                let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: way(t), pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                                let pose = gait.step(&m, &rest, eyes, ground_of(&ground));
                                trods += usize::from(gait.trod.is_some());
                                if t > 1.0 {
                                    let now = gait.ahead > 0.5;
                                    if side_was.is_some_and(|w| w != now) { flips += 1; }
                                    side_was = Some(now);
                                    if let Some((a, at)) = &was {
                                        for leg in LEGS {
                                            // Against the body: a foot goes back at most as fast as the body goes on, and ahead some three times that.
                                            let by = (pose.at[leg[4]] - feet).distance(a.at[leg[4]] - *at) / (speed * dt);
                                            if by > jump.0 { jump = (by, t); }
                                            let turned = pose.turn[leg[4]].angle_between(a.turn[leg[4]]).to_degrees() / dt / 60.0;
                                            if turned > turn.0 { turn = (turned, t); }
                                            torn = torn.max(pose.at[leg[1]].distance(pose.at[leg[4]]) / long - 1.0);
                                        }
                                    }
                                }
                                was = Some((pose, feet));
                            }
                            println!("TRY {what:23} {land:11} {speed} m/s {fps:>3} fps {:4} foot at most {:>5.1} x the pace @{:<5.2} turns {:>5.1} deg @{:<5.2} rule changes {flips:>3} steps {trods:>3} leg too long {:>4.1} %", if real { "new" } else { "old" }, jump.0, jump.1, turn.0, turn.1, torn * 100.0);
                        }
                    }
                }
            }
        }
    }

    fn ground_of(f: &fn(Vec3) -> (f32, Vec3)) -> &dyn Fn(Vec3) -> (f32, Vec3) {
        f
    }

    /// Sideways while the view wanders: the rules a foot goes by change only when it is lifted.
    #[test]
    fn whoever_looks_about_sideways_does_not_twist_a_foot() {
        let (rest, eyes) = made();
        for (speed, most) in [(1.4, 8.0), (4.6, 18.0)] {
            let (mut gait, mut feet, mut was) = (Gait::real(), Vec3::ZERO, None::<Pose>);
            for i in 0..600 {
                let (dt, t) = (1.0 / 60.0, i as f32 / 60.0);
                let vel = Vec3::NEG_Z * speed;
                feet += vel * dt;
                let m = Moment { eye: feet + Vec3::Y * 1.62, feet, yaw: PI * 0.5 + 0.12 * (t * 9.0).sin(), pitch: 0.0, holds: [None; 2], vel, ground: true, low: false, sliding: false, dt };
                let pose = gait.step(&m, &rest, eyes, &level);
                for leg in LEGS.iter().filter(|_| i > 60) {
                    let turned = was.as_ref().map_or(0.0, |w| pose.turn[leg[4]].angle_between(w.turn[leg[4]]).to_degrees());
                    assert!(turned < most, "at {speed} a foot turns {turned:.0} degrees in one picture, after {t:.2} s");
                }
                was = Some(pose);
            }
        }
    }
}
