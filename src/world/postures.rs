//! How a body sits, rows, climbs a ladder, sits in the ship and swims: arithmetic only, with tests, as `gait.rs` has it for
//! whoever is on their feet. A [`Plan`] says where hands and feet are to be and how the back is held; `lay` works out the
//! bones. The eye leads here too: the body is hung under it and never moves it.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::gait::{ARMS, CHEST, HEAD, HIPS, LEGS, NECK, Places, Pose, SPINE, aim, facing, knee, side, smooth, wrap};

/// The hip joints are this far above what one sits on.
const ON_SEAT: f32 = 0.085;
/// From hip to ankle, ahead, as one sits on something of the usual height.
const SHINS: f32 = 0.40;

/// Where all of somebody is to be, in the world.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// The body unbent: ahead of it is -z, and up is up even in a boat that leans.
    pub turn: Quat,
    /// How far hips, spine and chest lean ahead, in radians.
    pub lean: [f32; 3],
    /// How hips, spine and chest turn and tip besides, and how far all of it is off from where the eye has it: only for who is seen
    /// from outside, where the head need not stay with the view.
    pub sways: [Quat; 3],
    pub shift: Vec3,
    /// How far chest and shoulders are turned to look aside, to the left, in radians; the back does half of it.
    pub glance: f32,
    /// How the head stands on it; the eye is where the view is all the same.
    pub head: Quat,
    /// So far behind the eyes the chest is held.
    pub back: f32,
    /// How much the hips come down for feet that would not reach the ground otherwise, 0 to 1.
    pub sinks: f32,
    pub ankles: [Vec3; 2],
    /// In the water: the ankles from the hips, in parts of the leg, so that long and short legs kick alike. It goes before the above.
    pub kicks: Option<[Vec3; 2]>,
    pub soles: [Quat; 2],
    /// Which way the knees look.
    pub knees: [Vec3; 2],
    /// The wrists. Without one the hand lies on the thigh.
    pub hands: [Option<Vec3>; 2],
    pub elbows: [Vec3; 2],
    /// Where the fingers point and the palm looks, and how much of that counts; else the hand goes on as the arm does.
    pub palms: [(Vec3, Vec3, f32); 2],
    /// What a hand is closed round, an oar or a rung: where, and which way along it the thumb lies. It goes before the two above.
    pub handles: [Option<(Vec3, Vec3)>; 2],
    /// Where it goes through the hand: `IN_FIST`, or as another hand has it.
    pub fist: Vec3,
}

/// Where a handle goes through a closed right hand, from its wrist as the arm hangs; the thumb is ahead. The wardrobe is made with
/// the arms spread, and everybody's are swung in by some twenty degrees: measured after that, bare and gloved (a test in whole.rs).
pub(crate) const IN_FIST: Vec3 = Vec3::new(-0.036, -0.062, -0.012);

/// The right hand that is closed round a ball, as the arm hangs: where the ball's middle is from the wrist, where the fingers point and
/// on which side the thumb is.
#[derive(Clone, Copy, Debug)]
pub struct Palm {
    pub ball: Vec3,
    pub fingers: Vec3,
    pub thumb: Vec3,
}

impl Palm {
    /// Where the wrist has to be and how the hand is turned for the ball to lie in it there, with fingers and thumb that way.
    pub fn round(&self, ball: Vec3, fingers: Vec3, thumb: Vec3) -> (Vec3, Quat) {
        let turned = |ahead: Vec3, up: Vec3| {
            let ahead = ahead.normalize_or(Vec3::NEG_Z);
            let across = ahead.cross(up).normalize_or(Vec3::X);
            Quat::from_mat3(&Mat3::from_cols(across, across.cross(ahead), -ahead))
        };
        let turn = (turned(fingers, thumb) * turned(self.fingers, self.thumb).inverse()).normalize();
        (ball - turn * self.ball, turn)
    }
}

impl Plan {
    pub(super) fn new(turn: Quat) -> Self {
        let out = |arm: usize| turn * Vec3::new(side(arm) * 0.55, -1.0, 0.45);
        let ahead = |leg: usize| turn * Vec3::new(side(leg) * 0.12, 0.45, -1.0);
        Self { turn, lean: [0.0; 3], sways: [Quat::IDENTITY; 3], shift: Vec3::ZERO, glance: 0.0, head: turn, back: 0.0, sinks: 0.0, ankles: [Vec3::ZERO; 2], kicks: None, soles: [turn; 2], knees: [ahead(0), ahead(1)], hands: [None; 2], elbows: [out(0), out(1)], palms: [(Vec3::NEG_Z, Vec3::NEG_Y, 0.0); 2], handles: [None; 2], fist: IN_FIST }
    }

    /// Hips, spine and chest, as they stand.
    fn trunk(&self) -> [Quat; 3] {
        std::array::from_fn(|i| self.turn * Quat::from_rotation_y(self.glance * 0.5 * i as f32) * self.sways[i] * Quat::from_rotation_x(-self.lean[i]))
    }

    /// Where the hips are under that eye.
    fn hips(&self, eye: Vec3, rest: &Places, eyes: Vec3) -> Vec3 {
        let part = |a: usize, b: usize| rest[b] - rest[a];
        let [hips, spine, chest] = self.trunk();
        let up = hips * part(HIPS, SPINE) + spine * part(SPINE, CHEST) + chest * part(CHEST, NECK) + self.head * (eyes - rest[NECK]);
        eye - up + self.turn * Vec3::Z * self.back + self.shift
    }

    /// Astride something wide, `much` from 0 to 1 already: the knees go out round it, and the soles lie flat on a board on either side.
    pub fn astride(mut self, much: f32) -> Self {
        // Well before one sits: with the knees still together the shins would go through what one sits on.
        let much = (much * 3.0).min(1.0);
        for leg in 0..2 {
            let s = side(leg);
            self.knees[leg] = self.knees[leg].lerp(self.turn * Vec3::new(s * 9.0, 0.0, -1.0), much);
            self.soles[leg] = self.soles[leg].slerp(self.turn * Quat::from_rotation_y(-s * 0.12), much);
        }
        self
    }

    /// At a bar that lies crosswise and is turned by `steer`, `much` from 0 to 1 already: the shoulders go round with it, for the arms are
    /// no longer than they are. `whole`, seen from outside, one leans over it from the seat and the head goes along; in one's own eyes the
    /// view stays, and the shoulders come as far ahead as they can beneath it.
    pub fn at_the_bar(mut self, steer: f32, much: f32, whole: bool, eye: Vec3, rest: &Places, eyes: Vec3) -> Self {
        let sat = self.hips(eye, rest, eyes);
        // With the neck kept under the view the far shoulder only comes ahead by turning, so there the chest turns twice as far.
        let (leans, turns) = if whole { ([0.26, 0.46, 0.54], [0.15, 0.55, 1.0]) } else { ([0.0, 0.17, 0.34], [0.3, 1.1, 2.0]) };
        for i in 0..3 {
            self.lean[i] += (leans[i] - self.lean[i]) * much;
            self.sways[i] = Quat::from_rotation_y(steer * turns[i] * much);
        }
        // And all of it a little, but never so far that one would look into one's own collar.
        self.shift += if whole { sat - self.hips(eye, rest, eyes) } else { self.turn * Vec3::NEG_Z * (0.02 + steer.abs() * 0.10) } * much;
        self
    }
}

/// Sitting down and getting up are one way there and back, `down` from 0 standing to 1 seated. Getting up the trunk leans ahead first,
/// and the hips leave the seat when a third of the time is gone; sitting down they are there before the trunk is upright again. The
/// lean of 38 degrees is from Table 2 of PMC5948784, the second and a half from PMC4122698.
fn hips_down(down: f32) -> f32 {
    smooth(0.0, 0.70, down)
}

fn leans(down: f32) -> f32 {
    smooth(0.0, 0.35, 1.0 - down) * smooth(0.0, 0.60, down)
}

/// How far hips, spine and chest lean ahead on that way, each from upright; and how they would without the leaning over.
fn trunk(down: f32) -> [[f32; 3]; 2] {
    let (over, down) = (leans(down), hips_down(down));
    let held = [-0.10 * down, -0.02 * down, 0.05 * down];
    [[held[0] + 0.30 * over, held[1] + 0.55 * over, held[2] + 0.66 * over], held]
}

/// From the hips up to the neck: somebody of usual height, as in the tests.
const TRUNK: [f32; 3] = [0.10, 0.15, 0.23];

/// Where the eyes go on that way, from where they are standing to where they are seated: over the hips, as the trunk leans.
pub fn eyes_go(stood: Vec3, seated: Vec3, out: Vec3, down: f32) -> Vec3 {
    let top = |lean: [f32; 3]| (0..3).map(|i| (out * lean[i].sin() + Vec3::Y * lean[i].cos()) * TRUNK[i]).sum::<Vec3>();
    let [leant, held] = trunk(down);
    stood.lerp(seated, hips_down(down)) + top(leant) - top(held)
}

/// As one sat down before there was the switch `sits_slowly`.
pub fn quickly(plan: Plan, down: f32) -> Plan {
    let over = (down * PI).sin();
    Plan { lean: [0.10 * over - 0.10 * down, 0.45 * over - 0.02 * down, 0.45 * over + 0.05 * down], back: 0.05 * down, ..plan }
}

/// On a bench, a log, a rock. `seat` is the middle of it, `down` how far one has come: 0 standing, 1 seated.
/// `ground` says how high it is where a foot would go, if there is any within reach.
pub fn sits(seat: Vec3, out: Vec3, down: f32, high: f32, ground: &dyn Fn(Vec3) -> Option<f32>) -> Plan {
    let yaw = (-out.x).atan2(-out.z);
    let mut plan = Plan::new(facing(yaw));
    plan.lean = trunk(down)[0];
    let down = hips_down(down);
    plan.back = 0.05 * down;
    let hip = seat + Vec3::Y * ON_SEAT;
    for leg in 0..2 {
        let at = |far: f32| hip + plan.turn * Vec3::new(side(leg) * 0.13, 0.0, -far - 0.05 * leg as f32);
        let ankle = match ground(at(SHINS)) {
            // On something low the legs go out ahead.
            Some(y) => {
                let drop = hip.y - y - high;
                let far = SHINS + (0.36 - drop).clamp(0.0, 0.36) * 0.85;
                at(far).with_y(ground(at(far)).unwrap_or(y) + high)
            }
            // Over the edge of a dock they hang.
            None => at(SHINS - 0.02) - Vec3::Y * 0.36,
        };
        plan.ankles[leg] = ankle;
        plan.soles[leg] = facing(yaw - side(leg) * 0.12);
    }
    plan
}

/// On the seat of a boat or ship. `frame` is hers, `feet` where the ankles are braced in her own space, `hands` the wrists in the world.
pub fn aboard(frame: Transform, feet: [Vec3; 2], hands: [Option<Vec3>; 2], shoulders: f32, eye: Vec3) -> Plan {
    let mut plan = Plan::new(frame.rotation);
    plan.ankles = feet.map(|f| frame.transform_point(f));
    plan.soles = [frame.rotation * Quat::from_rotation_x(0.35); 2];
    plan.hands = hands;
    // Who reaches far brings the chest along.
    let ahead = hands.iter().flatten().map(|h| (*h - eye).dot(frame.rotation * Vec3::NEG_Z)).fold(0.0, f32::max);
    let reach = smooth(0.25, 0.75, ahead) * shoulders;
    plan.back = 0.05 - 0.10 * reach;
    plan.lean = [-0.10 + 0.08 * reach, 0.16 * reach, 0.24 * reach];
    plan
}

/// A ladder in somebody's own space: straight up to `knee`, along the hull to `top`; one stands at -x of it and looks to +x.
#[derive(Clone, Copy, Debug)]
pub struct Ladder {
    pub foot: Vec3,
    pub knee: Vec3,
    pub top: Vec3,
    pub rung: f32,
}

impl Ladder {
    fn at(&self, y: f32) -> Vec3 {
        let y = y.clamp(self.foot.y, self.top.y);
        if y < self.knee.y { self.foot.lerp(self.knee, (y - self.foot.y) / (self.knee.y - self.foot.y)) } else { self.knee.lerp(self.top, (y - self.knee.y) / (self.top.y - self.knee.y)) }
    }

    /// Hand over hand and foot over foot: a limb holds on where it is and goes two rungs on at once.
    fn hold(&self, want: f32, limb: usize) -> f32 {
        let two = self.rung * 2.0;
        let k = (want - self.foot.y) / two + limb as f32 * 0.5;
        self.foot.y + (k.floor() + smooth(0.55, 1.0, k.fract()) - limb as f32 * 0.5) * two
    }
}

/// Up a wall with nothing to hold on to: the feet as on a ladder, the palms flat on it over the head and taking turns. `at`: where it
/// is, `into`: which way.
pub fn scales(at: Vec3, into: Vec3, eye: Vec3, high: f32) -> Plan {
    /// So much one goes up between a hand's place and its next.
    const REACH: f32 = 0.80;
    let ladder = Ladder { foot: Vec3::ZERO, knee: Vec3::Y * 3.0, top: Vec3::Y * 6.0, rung: 0.46 };
    let frame = Transform::from_translation(at - Vec3::Y * 0.6).with_rotation(Quat::from_rotation_y((-into.z).atan2(into.x)));
    let mut plan = climbs(frame, &ladder, eye, high, 0.0, &|_| -1e3);
    let right = into.cross(Vec3::Y);
    let face = eye + into * (at - eye).dot(into);
    for limb in 0..2 {
        // The left hand goes with the right foot.
        let t = ((eye.y - at.y) / REACH + (1 - limb) as f32 * 0.5).rem_euclid(1.0);
        // It stays where it is while the body goes by, and then reaches up, a little off the wall.
        let up = 0.30 + REACH * (smooth(0.60, 1.0, t) - t);
        let off = smooth(0.58, 0.72, t) - smooth(0.85, 1.0, t);
        plan.hands[limb] = Some(face + right * side(limb) * 0.19 + Vec3::Y * up - into * (0.03 + 0.06 * off));
        plan.handles[limb] = None;
        plan.palms[limb] = (Vec3::Y + right * side(limb) * 0.1, into, 0.9);
        plan.elbows[limb] = right * side(limb) * 0.7 - Vec3::Y - into * 0.3;
    }
    plan
}

/// Half a step on the way to a ladder, in metres.
const PACE: f32 = 0.17;
/// And so far behind the eyes are the hips of whoever walks there, over which the steps go.
const UNDER_HIPS: f32 = 0.13;

/// How much somebody with their eyes there still stands on a floor of that height, and does not yet climb: 1 to 0.
pub fn stood(eye: f32, floor: f32) -> f32 {
    1.0 - smooth(0.06, 0.30, (eye - crate::player::EYE_HEIGHT - floor).abs())
}

/// Up or down a ladder, and the few steps to it, over a `ground` that is so high at a place in the world. `stood` says how much one
/// still stands on it: feet that went to the rungs of a ladder beside one went through the floor.
pub fn climbs(frame: Transform, ladder: &Ladder, eye: Vec3, high: f32, stood: f32, ground: &dyn Fn(Vec3) -> f32) -> Plan {
    let turn = frame.rotation * Quat::from_rotation_y(-PI * 0.5);
    let mut plan = Plan::new(turn);
    let own = frame.compute_affine().inverse().transform_point3(eye);
    plan.back = 0.02;
    plan.lean = [0.02, 0.08, 0.10];
    // Whoever is still on the way to it walks there: feet that reached for the rungs from afar left one sitting in the air.
    let off = (ladder.at(own.y - 1.42) - own).xz().length();
    let near = 1.0 - smooth(0.65, 1.0, off);
    let there = near * (1.0 - stood);
    plan.sinks = 1.0 - there;
    for limb in 0..2 {
        // The left hand goes with the right foot.
        let foot = ladder.at(ladder.hold(own.y - 1.42, limb));
        // No longer a step than the legs reach without the hips going down.
        let step = off / PACE + limb as f32 * PI;
        // So long a step that the foot on the ground stays where it is while the body goes on.
        let walks = frame.transform_point(Vec3::new(own.x - UNDER_HIPS + PACE * step.cos(), own.y, own.z + side(limb) * 0.10));
        let walks = walks.with_y(ground(walks) + high + 0.07 * step.sin().max(0.0));
        plan.ankles[limb] = walks.lerp(frame.transform_point(foot + Vec3::new(-0.09, high, side(limb) * 0.10)), there);
        plan.soles[limb] = turn;
        plan.knees[limb] = turn * Vec3::new(side(limb) * 0.5, 0.3, -1.0);
        let shoulder = eye + turn * Vec3::new(side(limb) * 0.17, -0.27, 0.06);
        let far = |y: f32| (frame.transform_point(ladder.at(y) + Vec3::new(-0.09, -0.03, side(limb) * 0.19)) - shoulder).length();
        // From where the ladder is nearest to the shoulder half of what the arm still has goes upward. Never by a threshold: the way
        // from rung to rung makes much of a little, and the hand would jump.
        let (mut nearest, mut wide) = (own.y - 0.35, 0.45);
        for _ in 0..3 {
            let (low, high) = ((nearest - wide).max(own.y - 0.80), (nearest + wide).min(own.y + 0.10));
            nearest = (0..=30).map(|i| low + (high - low) * i as f32 / 30.0).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(nearest);
            wide /= 15.0;
        }
        let want = (nearest + 0.5 * (0.54 - far(nearest)).max(0.0)).min(own.y + 0.10);
        let hand = ladder.at(ladder.hold(want, 1 - limb));
        let to = frame.transform_point(hand + Vec3::new(-0.09, -0.03, side(limb) * 0.19)) - shoulder;
        // Nothing within reach, at the top: then the hands come down instead of holding on to the air.
        let there = near * (1.0 - smooth(0.60, 0.78, to.length()));
        let hangs = turn * Vec3::new(side(limb) * 0.08, -0.52, -0.12);
        plan.hands[limb] = Some(shoulder + hangs.lerp(to.clamp_length_max(0.56), there));
        let rung = frame.transform_point(hand + Vec3::Z * side(limb) * 0.13) - shoulder;
        plan.handles[limb] = Some((shoulder + hangs.lerp(rung.clamp_length_max(0.62), there), frame.rotation * Vec3::NEG_Z * side(limb)));
    }
    plan
}

/// On a rope: hand over hand, and the feet on either side of it, one a little above the other. `frame` stands at its lower end with
/// +x from the body to the rope.
pub fn on_rope(frame: Transform, rope: &Ladder, eye: Vec3, high: f32) -> Plan {
    let turn = frame.rotation * Quat::from_rotation_y(-PI * 0.5);
    let own = frame.compute_affine().inverse().transform_point3(eye);
    let mut plan = Plan::new(turn);
    plan.back = 0.04;
    plan.lean = [0.10, 0.06, 0.06];
    for limb in 0..2 {
        let s = side(limb);
        // The left hand goes with the right foot, as on a ladder.
        let foot = rope.at(rope.hold(own.y - 1.12, limb));
        plan.ankles[limb] = frame.transform_point(foot + Vec3::new(-0.05, high * 0.5, s * 0.07));
        plan.soles[limb] = turn * Quat::from_rotation_x(-0.35);
        plan.knees[limb] = turn * Vec3::new(s * 0.55, 0.35, -1.0);
        let hand = rope.at(rope.hold(own.y + 0.18, 1 - limb));
        plan.hands[limb] = Some(frame.transform_point(hand + Vec3::new(-0.07, -0.02, s * 0.04)));
        plan.handles[limb] = Some((frame.transform_point(hand), frame.rotation * Vec3::Y));
        plan.elbows[limb] = turn * Vec3::new(s * 0.6, -1.0, 0.1);
    }
    plan
}

/// How long the leg is that the strokes were drawn for, hip to ankle.
const LEG: f32 = 0.79;

/// In the water. `stroke` runs on by one with every stroke, `along` is how much one lies along the way: 0 upright, 1 flat.
/// `water` is how high the surface lies at a place.
pub fn swims(yaw: f32, pitch: f32, along: f32, stroke: f32, eye: Vec3, water: &dyn Fn(Vec3) -> Option<f32>) -> Plan {
    let turn = facing(yaw) * Quat::from_rotation_x(pitch * along - 1.25 * along);
    let mut plan = Plan::new(turn);
    let upright = facing(yaw);
    plan.head = upright * Quat::from_rotation_x(pitch * 0.5);
    // Whoever looks ahead while lying flat has a hollow back.
    plan.lean = [0.05, -0.10 * along, -0.22 * along];
    plan.back = 0.04;
    let neck = eye + plan.head * Vec3::new(0.0, -0.17, 0.08);
    let t = stroke.fract();
    // The arms: ahead at the height of the water, before one's eyes; out and round, in under the chin, ahead again.
    let keys = [Vec3::new(0.10, -0.085, -0.46), Vec3::new(0.40, -0.13, -0.36), Vec3::new(0.27, -0.40, -0.20), Vec3::new(0.10, -0.33, -0.26)];
    let when = [0.0, 0.32, 0.55, 0.72, 1.0];
    let i = (0..4).find(|i| t < when[i + 1]).unwrap_or(3);
    let pull = keys[i].lerp(keys[(i + 1) % 4], smooth(when[i], when[i + 1], t));
    let sight = upright * Quat::from_rotation_x(pitch);
    // With one's eyes over the water the hands reach ahead over it too, wave by wave: under it nobody would see them.
    let over = smooth(0.80, 0.97, t) + 1.0 - smooth(0.22, 0.42, t);
    for limb in 0..2 {
        let s = side(limb);
        let beat = stroke * TAU + limb as f32 * PI;
        // Treading water the hands go to and fro before one, lying flat they pull.
        let treads = neck + upright * Vec3::new(s * (0.33 + 0.10 * (stroke * TAU).sin()), -0.33 + 0.03 * (stroke * TAU).cos(), -0.27);
        let mut pulls = eye + sight * (pull * Vec3::new(s, 1.0, 1.0));
        let mut dry = 0.0;
        // The wave may be higher at the tips of the fingers.
        let tips = pulls + upright * Vec3::NEG_Z * 0.17;
        if let Some(level) = water(pulls).map(|l| l.max(water(tips).unwrap_or(l))) {
            dry = over * smooth(-0.12, 0.0, eye.y - level);
            pulls.y += ((level + 0.05 - pulls.y).max(0.0) * dry).min(0.35);
        }
        // Reaching ahead the hands lie flat, a little turned out, and one sees their backs; then the palms push the water back.
        let lies = upright * Quat::from_rotation_x(pitch * (1.0 - dry));
        let flat = |ahead: Vec3, back: Vec3| lies * back.lerp(ahead, over.min(1.0));
        plan.palms[limb] = (flat(Vec3::new(s * 0.06, 0.55, -1.0), Vec3::new(s * 0.30, -0.35, -0.85)), flat(Vec3::new(s * 0.25, -1.0, -0.55), Vec3::new(s * 0.45, -0.50, 0.80)), along);
        plan.hands[limb] = Some(treads.lerp(pulls, along));
        // Reaching, the elbow stays under water, and the fore-arm comes up out of it.
        let elbow = (turn * Vec3::new(s, -0.3, 0.6)).lerp(upright * Vec3::new(s * 0.75, -0.8, 0.1), over.min(1.0));
        plan.elbows[limb] = (upright * Vec3::new(s * 0.9, -0.7, 0.3)).lerp(elbow, along);
        let hip = neck + turn * Vec3::new(s * 0.10, -0.52, 0.0);
        let slow = Vec3::new(s * 0.05, -0.66 + 0.05 * beat.cos(), 0.04 + 0.17 * beat.sin());
        let kick = Vec3::new(0.0, -0.77, 0.03 + 0.12 * (beat * 2.0).sin());
        plan.ankles[limb] = hip + turn * slow.lerp(kick, along);
        plan.kicks.get_or_insert_default()[limb] = turn * slow.lerp(kick, along) / LEG;
        // The toes hang.
        plan.soles[limb] = turn * Quat::from_rotation_x(-0.55 - 0.55 * along);
        plan.knees[limb] = turn * Vec3::new(s * 0.15, 0.0, -1.0);
    }
    plan
}

/// So far one gets along a wall with one step of each foot, and that share of it a foot stands on the stone.
pub const ON_WALL: f32 = 2.6;
const STANDS: f32 = 0.30;

/// Running along a wall that looks to `out`, `gap` from the eye; `stride` runs on by one with every `ON_WALL` metres. The feet step
/// on the wall and stand there while the body goes by, the body tips away from it, one hand feels along it and the other balances.
pub fn runs_along(way: Vec3, out: Vec3, gap: f32, stride: f32, eye: Vec3, high: f32) -> Plan {
    let upright = facing((-way.x).atan2(-way.z));
    // On which side of one the open air is: 1 to the right.
    let open = out.dot(upright * Vec3::X).signum();
    let mut plan = Plan::new(upright * Quat::from_rotation_z(-open * 0.30));
    plan.head = upright;
    plan.lean = [0.10, 0.16, 0.14];
    let wall = eye - out * gap;
    for limb in 0..2 {
        let s = side(limb);
        let t = (stride + limb as f32 * 0.5).rem_euclid(1.0);
        let half = ON_WALL * STANDS * 0.5;
        // Off the wall it comes round behind, up, and ahead again.
        let (ahead, off, up) = if t < STANDS {
            (half - ON_WALL * t, 0.0, 0.0)
        } else {
            let k = (t - STANDS) / (1.0 - STANDS);
            (-half * (k * PI).cos(), (k * PI).sin(), (k * PI).sin() * (1.0 - 0.3 * k))
        };
        // The foot on the far side steps a little higher: the hips are tipped.
        let far = if s == open { 0.06 } else { 0.0 };
        plan.ankles[limb] = wall + out * (high + 0.17 * off) + way * ahead + Vec3::Y * (-1.24 + far + 0.20 * up);
        plan.soles[limb] = aim(Vec3::Y, Vec3::NEG_Z, (out + Vec3::Y * 0.45 * off).normalize(), (way - Vec3::Y * 0.6 * off).normalize());
        plan.knees[limb] = way + Vec3::Y * 0.45 + out * 0.35;
        let swing = ((stride + limb as f32 * 0.5) * TAU).cos();
        if s == open {
            plan.hands[limb] = Some(eye + out * 0.52 + way * (0.05 - 0.16 * swing) - Vec3::Y * 0.42);
            plan.elbows[limb] = out * 0.4 - Vec3::Y - way * 0.5;
        } else {
            plan.hands[limb] = Some(wall + out * 0.045 + way * (0.30 + 0.05 * swing) - Vec3::Y * 0.30);
            plan.elbows[limb] = -Vec3::Y - way * 0.4;
            plan.palms[limb] = (Vec3::Y * 0.8 + way * 0.7, -out, 0.9);
        }
    }
    plan
}

/// So far one gets on hands and knees until the same knee comes down again, and that share of it each of them stands.
pub const CRAWLS: f32 = 0.80;
const RESTS: f32 = 0.42;
/// How high the middle of a knee is over the ground it kneels on.
const KNEELS: f32 = 0.06;

/// On hands and knees over a ground so high: the left hand goes with the right knee. The eye stays where a crouching one is, and
/// the back leans until the knees reach the ground.
pub fn crawls(yaw: f32, stride: f32, eye: Vec3, ground: f32, high: f32, rest: &Places, eyes: Vec3) -> Plan {
    let mut plan = Plan::new(facing(yaw));
    let part = |a: usize, b: usize| rest[b] - rest[a];
    let hips = |lean: [f32; 3]| {
        let [hips, spine, chest] = lean.map(|by| plan.turn * Quat::from_rotation_x(-by));
        let up = hips * part(HIPS, SPINE) + spine * part(SPINE, CHEST) + chest * part(CHEST, NECK) + plan.head * (eyes - rest[NECK]);
        (eye - up, hips)
    };
    let like = |by: f32| [by, by * 0.95, by * 0.85];
    let thigh = part(LEGS[0][1], LEGS[0][3]).length();
    let shin = part(LEGS[0][3], LEGS[0][4]).length();
    // The further the back leans the higher the hips.
    let want = ground + KNEELS + thigh * 0.90;
    let (mut low, mut most) = (0.5, 1.7);
    for _ in 0..12 {
        let by = (low + most) * 0.5;
        let (at, turn) = hips(like(by));
        if (at + turn * part(HIPS, LEGS[0][1])).y < want { low = by } else { most = by }
    }
    plan.lean = like((low + most) * 0.5);
    let (at, turn) = hips(plan.lean);
    let (ahead, right) = (plan.turn * Vec3::NEG_Z, plan.turn * Vec3::X);
    // How far ahead of its joint, and how high over the ground.
    let goes = |t: f32| {
        let half = CRAWLS * RESTS * 0.5;
        if t < RESTS {
            (half - CRAWLS * t, 0.0)
        } else {
            let k = (t - RESTS) / (1.0 - RESTS);
            (-half * (k * PI).cos(), (k * PI).sin())
        }
    };
    for limb in 0..2 {
        let s = side(limb);
        let hip = at + turn * part(HIPS, LEGS[limb][1]);
        let (far, up) = goes((stride + limb as f32 * 0.5).rem_euclid(1.0));
        let down = hip.y - (ground + KNEELS + 0.07 * up);
        // A thigh is as long as it is: what is left over of it goes out to the side.
        let out = (thigh * thigh - down * down - far * far).max(0.0).sqrt();
        let knee = hip + ahead * far + right * s * out - Vec3::Y * down;
        // The toes are tucked under, and the ankle is over them.
        let heel = high + 0.065 - KNEELS;
        plan.ankles[limb] = knee - ahead * (shin * shin - heel * heel).max(0.0).sqrt() + Vec3::Y * heel;
        plan.knees[limb] = knee - (hip + plan.ankles[limb]) * 0.5;
        plan.soles[limb] = plan.turn * Quat::from_rotation_x(-1.25);
        let (far, up) = goes((stride + 0.5 + limb as f32 * 0.5).rem_euclid(1.0));
        let shoulder = eye + ahead * -0.02 + right * s * 0.19;
        plan.hands[limb] = Some((shoulder + ahead * (far + 0.06)).with_y(ground + 0.055 + 0.08 * up));
        plan.elbows[limb] = right * s * 0.5 - ahead;
        plan.palms[limb] = (ahead + right * s * 0.15, Vec3::NEG_Y, 1.0);
    }
    plan
}

/// Hanging by the hands from an edge. `into`: where the wall is; `along`: how far along the edge one is, to the right, and `goes`
/// how much one moves there, 0 to 1; `drifts`: how fast, to the right. `wall`: whether there is one for the feet.
#[allow(clippy::too_many_arguments)]
pub fn hangs(edge: Vec3, into: Vec3, along: f32, goes: f32, drifts: f32, wall: bool, eye: Vec3, high: f32) -> Plan {
    const REACH: f32 = 0.40;
    let turn = facing((-into.x).atan2(-into.z));
    let right = turn * Vec3::X;
    let mut plan = Plan::new(turn);
    plan.lean = [-0.04, 0.02, 0.10];
    // Each stays where it is while the body goes by, then takes the next hold: from the middle of its way, and how far lifted.
    let hold = |u: f32| {
        let t = u.rem_euclid(1.0);
        (REACH * (smooth(0.60, 1.0, t) - t + 0.3) * goes, (smooth(0.55, 0.75, t) - smooth(0.80, 1.0, t)) * goes)
    };
    for limb in 0..2 {
        let s = side(limb);
        let (off, up) = hold(along / REACH + limb as f32 * 0.5);
        plan.hands[limb] = Some(edge + right * (s * 0.21 + off) - into * 0.06 + Vec3::Y * (0.06 * up + 0.01));
        plan.elbows[limb] = right * s * 0.5 - Vec3::Y - into * 0.3;
        // The wrist is at the edge and the palm lies on it, a little uphill as roofs go; the finger ends bend down over it (`body.rs`).
        plan.palms[limb] = (into - Vec3::Y * 0.25, into * 0.25 - Vec3::Y, 1.0);
        if wall {
            // Toes against the wall, one a little higher; they go along as the hands do, the other way about.
            let (off, up) = hold(along / REACH + 0.25 + limb as f32 * 0.5);
            let at = eye + right * (s * 0.12 + off) - into * (0.17 + 0.05 * up);
            let face = at + into * (edge - eye).dot(into);
            plan.ankles[limb] = face.with_y(eye.y - 1.36 + 0.14 * limb as f32);
            plan.soles[limb] = turn * Quat::from_rotation_x(0.45);
            plan.knees[limb] = into * 0.6 + right * s * 0.8 + Vec3::Y * 0.2;
        } else {
            // They swing after the body.
            plan.ankles[limb] = eye + right * (s * 0.09 - drifts.clamp(-2.0, 2.0) * 0.10) - Vec3::Y * (1.62 - high - 0.03 - 0.05 * limb as f32) - into * (0.05 + 0.06 * limb as f32);
            plan.soles[limb] = turn * Quat::from_rotation_x(-0.6);
        }
    }
    plan
}

/// Out of the water at an edge: `edge` is the rim before one, `done` runs from 0 to 1.
pub fn pulls_out(yaw: f32, edge: Vec3, eye: Vec3, done: f32) -> Plan {
    let turn = facing(yaw);
    let mut plan = Plan::new(turn);
    let over = smooth(0.35, 0.75, done);
    plan.lean = [0.10 + 0.25 * over, 0.15 + 0.35 * over, 0.10 + 0.25 * over];
    plan.back = 0.06;
    for limb in 0..2 {
        let s = side(limb);
        plan.hands[limb] = Some(edge + turn * Vec3::new(s * 0.265, 0.05, -0.04));
        plan.elbows[limb] = turn * Vec3::new(s * 0.8, 0.1, 0.8);
        // One foot comes up on it first.
        let up = smooth(0.50 + 0.15 * limb as f32, 0.80 + 0.15 * limb as f32, done);
        let hangs = eye + turn * Vec3::new(s * 0.10, -1.46, 0.16 + 0.05 * s);
        plan.ankles[limb] = hangs.lerp(edge + turn * Vec3::new(s * 0.11, 0.09, -0.10), up);
        plan.soles[limb] = turn * Quat::from_rotation_x(-0.6 * (1.0 - up));
    }
    plan
}

/// So far below the cable it hangs.
pub const BAR: f32 = 0.12;
/// So far before the eyes it is.
pub fn bar_ahead(fast: f32) -> f32 {
    0.10 + 0.012 * fast.abs().min(14.0)
}

/// Where the wooden bar is that one holds under a cable from `a` to `b`, `fast` along it (less than 0: towards `a`): its middle, its own z
/// against the way one goes and its x along the bar. It hangs `BAR` below the cable, and the faster one goes the further it is before one.
pub fn bar(a: Vec3, b: Vec3, fast: f32, eye: Vec3) -> Transform {
    let along = (b - a).normalize_or(Vec3::X);
    let way = if fast < 0.0 { -along } else { along };
    let on = (along.dot(eye - a) + bar_ahead(fast) * fast.signum()).clamp(0.0, a.distance(b));
    Transform::from_translation(a + along * on - Vec3::Y * BAR).with_rotation(facing((-way.x).atan2(-way.z)))
}

/// Under a cable, both hands on that bar: the arms long, the body behind them the more the faster it goes, the legs together and a
/// little drawn up, swaying as one goes along. Worked out by hand, after no recording.
pub fn glides(bar: Transform, fast: f32, along: f32, eye: Vec3) -> Plan {
    let turn = bar.rotation;
    let much = (fast.abs() / 13.0).min(1.0);
    let sway = (along * 0.9).sin() * 0.03;
    let mut plan = Plan::new(turn);
    plan.lean = [0.10 + 0.22 * much, 0.06 + 0.10 * much, 0.02 + 0.06 * much];
    for limb in 0..2 {
        let s = side(limb);
        plan.handles[limb] = Some((bar.transform_point(Vec3::X * s * 0.15), turn * Vec3::NEG_X * s));
        plan.hands[limb] = Some(bar.transform_point(Vec3::new(s * 0.15, -0.08, 0.03)));
        plan.elbows[limb] = turn * Vec3::new(s * 1.0, -0.4, -0.2);
        plan.ankles[limb] = eye + turn * Vec3::new(s * 0.075 + sway, -1.36 + 0.05 * limb as f32, 0.20 + 0.34 * much + 0.05 * limb as f32);
        plan.knees[limb] = turn * Vec3::new(s * 0.12, 0.1, -1.0);
        plan.soles[limb] = turn * Quat::from_rotation_x(-0.55 - 0.35 * much);
    }
    plan
}

/// Down from the ship on the side that has no ladder: the front to her hull, the hands on the rim as long as they reach it, and the legs
/// hang till there is ground under them.
pub fn slides_down(frame: Transform, eye: Vec3, high: f32, ground: &dyn Fn(Vec3) -> f32) -> Plan {
    let turn = frame.rotation * Quat::from_rotation_y(PI * 0.5);
    let own = frame.compute_affine().inverse().transform_point3(eye);
    let mut plan = Plan::new(turn);
    plan.lean = [0.08, 0.12, 0.10];
    plan.back = 0.04;
    plan.sinks = 1.0;
    for limb in 0..2 {
        let s = side(limb);
        // Seen from the front of the hull her bow is to the right.
        let foot = frame.transform_point(Vec3::new(own.x.max(1.40), own.y, own.z - s * 0.10));
        // A little drawn up, and long again for the ground.
        let drawn = (0.05 + 0.05 * limb as f32) * smooth(0.70, 1.30, own.y);
        plan.ankles[limb] = foot.with_y((eye.y - 1.62 + high + drawn).max(ground(foot) + high));
        plan.soles[limb] = turn;
        plan.knees[limb] = turn * Vec3::new(s * 0.2, 0.2, -1.0);
        let shoulder = eye + turn * Vec3::new(s * 0.17, -0.27, 0.06);
        let rim = frame.transform_point(Vec3::new(0.70, 1.27, own.z - s * 0.22)) - shoulder;
        let there = 1.0 - smooth(0.60, 0.85, rim.length());
        let hangs = turn * Vec3::new(s * 0.14, -0.46, -0.20);
        plan.hands[limb] = Some(shoulder + hangs.lerp(rim.clamp_length_max(0.58), there));
        plan.elbows[limb] = turn * Vec3::new(s * 0.6, -0.4, 0.8);
        plan.palms[limb] = (turn * Vec3::NEG_Z, Vec3::NEG_Y, there);
    }
    plan
}

/// Slipping down steep rock (note 168). `way` is down along it, `speed` how fast, `since` how long, in which up to `seeks` the soles only look
/// for a hold: one after the other gives way a little and catches. One foot is lower than the other, the knees are bent and the
/// weight is up the slope; the arm on that side feels for the rock, the other is out. `whole`: seen from outside, where the hips come down too.
pub fn slips(yaw: f32, way: Vec3, speed: f32, (since, seeks): (f32, f32), whole: bool, feet: Vec3, eye: Vec3, high: f32, ground: &dyn Fn(Vec3) -> (f32, Vec3)) -> Plan {
    let turn = facing(yaw);
    let (right, down) = (turn * Vec3::X, way.with_y(0.0).normalize_or(turn * Vec3::NEG_Z));
    let mut plan = Plan::new(turn);
    // Which leg is lower; looking straight down it is the right one.
    let lower = smooth(-0.55, -0.05, right.dot(down)) * 2.0 - 1.0;
    let deep = smooth(0.0, seeks, since);
    let goes = smooth(0.0, 1.5, speed);
    // Slow, as somebody does who keeps their balance: nothing in it shakes.
    let sways = (since * 2.6).sin() * deep;
    // Once one really goes there is more of it: two swings that never come round together, for nobody balances by the clock.
    let lively = |later: f32| ((since * 3.1 - later).sin() * 0.6 + (since * 4.9 - later * 1.6).sin() * 0.4) * goes * deep;
    plan.lean = [0.10 * deep, 0.14 * deep, 0.06];
    plan.sinks = 1.0;
    if whole {
        let aside = down.cross(Vec3::Y).normalize_or(Vec3::X);
        // Up the slope with the hips, and the shoulders a little back over the feet.
        let tips = |much: f32| turn.inverse() * Quat::from_axis_angle(aside, much) * turn;
        plan.sways = [tips(0.10 * deep), tips(0.05 * deep), tips((-0.04 + 0.03 * sways) * deep - 0.07 * lively(0.5))];
        plan.shift = Vec3::NEG_Y * ((0.14 + 0.03 * goes) * deep + 0.015 * lively(0.2).max(0.0)) - down * 0.05 * deep;
    }
    // In one's own eyes the hips stay as high as they are: there both stand further up the rock, and whichever way one looks no foot is
    // further down it than a leg reaches. Seen from outside it goes out only as the hips come down.
    let (spread, back, reach) = if whole { (0.07, 0.0, 0.07 + 0.11 * deep) } else { (0.05, 0.09 * deep, 0.07) };
    for leg in 0..2 {
        let s = side(leg);
        // The lower one gives way first.
        let begins = if s * lower > 0.0 { 0.04 } else { 0.24 };
        // And as one goes each foot slips a little further and catches itself, in turn.
        let gives = 0.045 * smooth(begins, begins + 0.22, since) + 0.022 * lively(0.85 - 0.85 * s * lower);
        let at = feet + right * (s * (0.10 + 0.03 * deep)) + down * (s * lower * (0.05 + spread * deep) + gives - back);
        let at = at - down * ((at - feet).dot(down) - reach).max(0.0);
        let (floor, up) = ground(at);
        let up = if up.y > 0.1 { up } else { Vec3::Y };
        // An ankle bends only so far: on what is steeper one stands on the edge of the sole.
        let lies = Quat::from_rotation_arc(Vec3::Y, up);
        let (axis, angle) = lies.to_axis_angle();
        let bends = angle.min(0.48);
        let lies = if angle > 1e-3 { Quat::from_axis_angle(axis, bends) } else { Quat::IDENTITY };
        plan.soles[leg] = lies * turn;
        plan.ankles[leg] = at.with_y(floor) + lies * Vec3::Y * high + Vec3::Y * 0.09 * (angle - bends).tan();
        plan.knees[leg] = turn * Vec3::new(s * 0.18, 0.35, -1.0);
        // The arm on the upper side reaches for the rock, the other keeps the balance; which one does what goes over slowly as one turns.
        let shoulder = eye + plan.shift + turn * Vec3::new(s * 0.17, -0.27, 0.04);
        let upper = 0.5 - 0.5 * s * lower;
        let moves = lively(if s > 0.0 { 0.9 } else { 2.3 });
        let feels = right * (s * 0.20) - down * 0.20 + turn * Vec3::NEG_Z * 0.10 - Vec3::Y * (0.42 - 0.04 * moves);
        // Never stretched straight out like a tightrope walker's, and no two alike.
        let keeps = right * (s * (0.36 + 0.05 * moves)) + turn * Vec3::NEG_Z * (0.16 - 0.06 * moves) - Vec3::Y * (0.25 - 0.05 * s * sways - 0.11 * moves);
        let hangs = right * (s * 0.10) + turn * Vec3::NEG_Z * 0.06 - Vec3::Y * 0.50;
        let wrist = shoulder + hangs.lerp(keeps.lerp(feels, upper), deep);
        plan.hands[leg] = Some(wrist.with_y(wrist.y.max(ground(wrist).0 + 0.06)));
        plan.elbows[leg] = turn * Vec3::new(s * 0.7, -0.5, 0.6);
    }
    plan
}

/// Up on something by the hands, and on from there: `edge` is the rim before one, `into` the way one goes, `done` runs from 0 to 1 as in
/// `moves.rs`. The arms lift the body, then one foot is set on top, the hands let go, and the other leg goes past it into the next step.
/// Both legs are told from the hips, so that no boot is up at the chest while they still hang far below the edge.
/// `whole`: seen from outside. Then the body sinks into its arms first, the hip of the leg that goes up goes up with it, the chest
/// turns against that a moment later, and it gives as the weight comes on to that foot. Worked out by hand, after no recording.
#[allow(clippy::too_many_arguments)]
pub fn gets_up(edge: Vec3, into: Vec3, done: f32, left: bool, (whole, hung): (bool, bool), eye: Vec3, rest: &Places, eyes: Vec3) -> Plan {
    let turn = facing((-into.x).atan2(-into.z));
    let high = rest[LEGS[0][4]].y;
    let mut plan = Plan::new(turn);
    let bent = smooth(0.20, 0.65, done) * (1.0 - 0.6 * smooth(0.75, 1.0, done));
    plan.lean = [0.05 + 0.30 * bent, 0.10 + 0.28 * bent, 0.10 + 0.14 * bent];
    if whole {
        // Well over the edge, or the hips would be so low that both knees had to go out to the sides.
        let over = smooth(0.25, 0.62, done) * (1.0 - 0.45 * smooth(0.80, 1.0, done));
        plan.lean = [0.05 + 0.75 * over, 0.08 + 0.72 * over, 0.06 + 0.50 * over];
        let leads = if left { -1.0 } else { 1.0 };
        let (up, over) = (|t: f32| smooth(0.05, 0.45, t) * (1.0 - smooth(0.62, 0.86, t)), |t: f32| smooth(0.68, 0.95, t));
        let turns = |t: f32| leads * (0.38 * up(t) - 0.34 * over(t));
        let tips = |t: f32| leads * (0.22 * up(t) - 0.08 * over(t));
        let sway = |turns: f32, tips: f32| Quat::from_rotation_y(turns) * Quat::from_rotation_z(tips);
        plan.sways = [sway(turns(done), tips(done)), sway(0.2 * turns(done - 0.04), 0.3 * tips(done - 0.04)), sway(-0.55 * turns(done - 0.08), -0.5 * tips(done - 0.08))];
        let sinks = smooth(0.0, 0.07, done) * (1.0 - smooth(0.10, 0.28, done));
        let gives = smooth(0.70, 0.86, done) * (1.0 - 0.5 * smooth(0.90, 1.0, done));
        plan.shift = Vec3::NEG_Y * (0.05 * sinks + 0.08 * gives);
    }
    // Where `lay` will put the hips.
    let part = |a: usize, b: usize| rest[b] - rest[a];
    let low = plan.trunk()[0];
    let at = plan.hips(eye, rest, eyes);
    // As seen from the edge: to the right, up, and back from it.
    let seen = |p: Vec3| turn.inverse() * (p - edge);
    for limb in 0..2 {
        let s = side(limb);
        let hip = seen(at + low * part(HIPS, LEGS[limb][1]));
        let leads = (limb == 0) == left;
        // As far as the arm goes: the edge is out of reach for a moment before and after. Who has hung there has it in hand from the first,
        // with the arm as long as it was (`hangs`), or both hands would let go and come up through the eave.
        let reach = if hung { 0.84 - 0.24 * smooth(0.10, 0.45, done) } else { 0.60 };
        let shoulder = eye + plan.shift + turn * Vec3::new(s * 0.17, -0.26, 0.06);
        let off = smooth(0.62, 0.88, done);
        // The other leg goes ahead next, and the arm across from it.
        let free = eye + plan.shift + turn * Vec3::new(s * 0.26, -0.56, if leads == whole { -0.34 } else { 0.02 });
        let holds = edge + turn * Vec3::new(s * 0.22, 0.05, -0.05);
        plan.hands[limb] = Some(shoulder + (holds.lerp(free, off) - shoulder).clamp_length_max(reach));
        plan.elbows[limb] = turn * Vec3::new(s * 0.7, -0.3, 0.9);
        plan.palms[limb] = (into, Vec3::NEG_Y, 1.0 - off);
        let (y, z, knee, sole);
        if leads {
            let (up, over) = (smooth(0.05, 0.62, done), smooth(0.65, 0.81, done));
            let drawn = hip.y - 0.72 * (1.0 - up) - 0.22 * up;
            y = drawn + (high - drawn) * smooth(0.58, 0.75, done) + 0.05 * (std::f32::consts::PI * smooth(0.56, 0.80, done)).sin();
            let near = ((hip.z + 0.05) * (1.0 - up) + (hip.z - 0.22).max(0.12) * up).max(0.12);
            z = near + (-0.16 - near) * over;
            knee = Vec3::new(s * if whole { 0.45 } else { 0.55 + 0.5 * up }, 0.2 + 0.8 * up, -0.8);
            sole = -0.5 * (1.0 - up) + 0.15 * up * (1.0 - over);
        } else {
            let (up, over) = (smooth(0.30, 0.91, done), smooth(0.71, 1.0, done));
            let drawn = hip.y - 0.72 * (1.0 - up) - 0.16 * up;
            let clear = drawn + (drawn.max(high + 0.03) - drawn) * smooth(0.48, 0.81, done);
            y = clear + ((hip.y - 0.20).max(high + 0.03) - clear) * over;
            let behind = (hip.z + 0.10).max(0.13);
            z = behind + (seen(eye).z - 0.30 - behind) * over;
            let out = smooth(0.30, 0.86, done);
            knee = if whole { Vec3::new(s * (0.3 + 0.35 * out), 0.1 + 0.5 * out, -1.0) } else { Vec3::new(s * (0.4 + 1.52 * out), 0.1 + 0.1 * out, -1.0 + 0.6 * out) };
            sole = -0.7 * (1.0 - over);
        }
        plan.ankles[limb] = edge + turn * Vec3::new(s * 0.11, y, z);
        plan.knees[limb] = turn * knee;
        plan.soles[limb] = turn * Quat::from_rotation_x(sole);
    }
    plan
}

/// Over something low without slowing down, seen from outside: one hand on it, the hips swing out to the other side of it, both legs go
/// by there one after the other, the free arm is thrown out against them, and the first foot reaches down for the ground behind. `left`:
/// by the left hand. The rest as above.
pub fn vaults(edge: Vec3, into: Vec3, done: f32, left: bool, eye: Vec3, rest: &Places, eyes: Vec3) -> Plan {
    let turn = facing((-into.x).atan2(-into.z));
    let high = rest[LEGS[0][4]].y;
    let holds = if left { 0 } else { 1 };
    let s = side(holds);
    let mut plan = Plan::new(turn);
    let swung = |t: f32| smooth(0.0, 0.42, t) * (1.0 - smooth(0.60, 1.0, t));
    let (hips, chest) = (swung(done), swung(done - 0.08));
    plan.lean = [0.12 + 0.16 * hips, 0.16 + 0.20 * hips, 0.16 + 0.16 * chest];
    plan.sways = [(0.40, 0.62, hips), (0.22, 0.42, hips), (-0.10, 0.22, chest)].map(|(turns, tips, much)| Quat::from_rotation_y(-s * turns * much) * Quat::from_rotation_z(-s * tips * much));
    let at = plan.hips(eye, rest, eyes);
    let low = plan.trunk()[0];
    let seen = |p: Vec3| turn.inverse() * (p - edge);
    for limb in 0..2 {
        let own = side(limb);
        let shoulder = eye + turn * Vec3::new(own * 0.17, -0.26, 0.06);
        if limb == holds {
            let off = smooth(0.66, 0.95, done);
            let on = edge + turn * Vec3::new(s * 0.26, 0.05, -0.04);
            let free = eye + turn * Vec3::new(s * 0.34, -0.50, 0.16);
            plan.hands[limb] = Some(shoulder + (on.lerp(free, off) - shoulder).clamp_length_max(0.60));
            plan.palms[limb] = (into, Vec3::NEG_Y, 1.0 - off);
            plan.elbows[limb] = turn * Vec3::new(s * 0.8, -0.2, 0.7);
        } else {
            let out = shoulder + turn * Vec3::new(own * 0.44, -0.10 + 0.16 * chest, -0.20);
            let free = eye + turn * Vec3::new(own * 0.28, -0.56, -0.26);
            plan.hands[limb] = Some(free.lerp(out, chest));
            plan.elbows[limb] = turn * Vec3::new(own * 0.5, -0.9, 0.5);
        }
        // The leg on the far side goes first.
        let first = limb != holds;
        let late = if first { 0.0 } else { 0.10 };
        let (up, down) = (smooth(late - 0.06, 0.44 + late, done), smooth(0.52 + late, 1.0 + 0.3 * late, done));
        let hip = at + low * (rest[LEGS[limb][1]] - rest[HIPS]);
        let (runs, by, lands) = if first {
            (Vec3::new(0.0, -0.66, -0.16), Vec3::new(-s * 0.34, -0.14, -0.50), Vec3::new(0.0, -0.70, -0.24))
        } else {
            (Vec3::new(0.0, -0.66, 0.30), Vec3::new(-s * 0.40, -0.16, -0.16), Vec3::new(0.0, -0.52, 0.10))
        };
        let mut ankle = seen(hip) + runs.lerp(by, up).lerp(lands, down);
        // Whatever is above it stays above it.
        let over = smooth(0.42, 0.20, ankle.z) * smooth(-0.62, -0.36, ankle.z);
        ankle.y += (high + 0.05 - ankle.y).max(0.0) * over;
        plan.ankles[limb] = edge + turn * ankle;
        plan.knees[limb] = turn * Vec3::new(own * 0.15 - s * 0.35 * up * (1.0 - down), 0.45 + 0.55 * up * (1.0 - down), -1.0);
        plan.soles[limb] = turn * Quat::from_rotation_z(-s * 0.35 * up * (1.0 - down)) * Quat::from_rotation_x(-0.5 * (1.0 - up) + 0.25 * up * (1.0 - down) + 0.10 * down);
    }
    plan
}

/// The bones of somebody who does as planned.
pub fn lay(plan: &Plan, eye: Vec3, look: (f32, f32), rest: &Places, eyes: Vec3) -> Pose {
    let mut out = Pose { at: *rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
    let part = |a: usize, b: usize| rest[b] - rest[a];
    let [hips, spine, chest] = plan.trunk();
    let mut at = plan.hips(eye, rest, eyes);
    if plan.sinks > 0.0 {
        let over = |leg: usize| {
            let [_, thigh, _, shin, foot, _] = LEGS[leg];
            let long = (part(thigh, shin).length() + part(shin, foot).length()) * 0.995;
            let to = at + hips * part(HIPS, thigh) - plan.ankles[leg];
            to.y - (long * long - to.xz().length_squared()).max(0.0).sqrt()
        };
        let short = over(0).max(over(1)).clamp(0.0, 0.12);
        at.y -= short * plan.sinks;
    }
    (out.at[HIPS], out.turn[HIPS]) = (at, hips);
    (out.at[SPINE], out.turn[SPINE]) = (at + hips * part(HIPS, SPINE), spine);
    (out.at[CHEST], out.turn[CHEST]) = (out.at[SPINE] + spine * part(SPINE, CHEST), chest);
    // A neck turns only so far from the chest.
    let ahead = plan.turn * Vec3::NEG_Z;
    let own = (-ahead.x).atan2(-ahead.z) + plan.glance;
    let head = facing(own + wrap(look.0 - own).clamp(-1.3, 1.3)) * Quat::from_rotation_x((look.1 * 0.8).clamp(-1.0, 0.7));
    (out.at[NECK], out.turn[NECK]) = (out.at[CHEST] + chest * part(CHEST, NECK), chest.slerp(head, 0.5));
    (out.at[HEAD], out.turn[HEAD]) = (out.at[NECK] + plan.head * part(NECK, HEAD), head);
    for leg in 0..2 {
        let [half, thigh, knee_half, shin, foot, toe] = LEGS[leg];
        let hip = at + hips * part(HIPS, thigh);
        let (upper, lower) = (part(thigh, shin), part(shin, foot));
        let goes = plan.kicks.map_or(plan.ankles[leg], |k| hip + k[leg] * (upper.length() + lower.length()));
        let (bend, ankle) = knee(hip, goes, upper.length(), lower.length(), plan.knees[leg]);
        out.turn[thigh] = aim(upper, Vec3::NEG_Z, bend - hip, plan.knees[leg]);
        out.turn[shin] = aim(lower, Vec3::NEG_Z, ankle - bend, plan.knees[leg]);
        out.turn[half] = hips.slerp(out.turn[thigh], 0.5);
        out.turn[knee_half] = out.turn[thigh].slerp(out.turn[shin], 0.5);
        (out.at[half], out.at[thigh], out.at[knee_half], out.at[shin], out.at[foot]) = (hip, hip, bend, bend, ankle);
        (out.turn[foot], out.turn[toe]) = (plan.soles[leg], plan.soles[leg]);
        out.at[toe] = ankle + plan.soles[leg] * part(foot, toe);
    }
    for arm in 0..2 {
        let [half, upper, _, _, hand] = ARMS[arm];
        let [_, thigh, _, shin, _, _] = LEGS[arm];
        let shoulder = out.at[CHEST] + chest * part(CHEST, upper);
        (out.at[half], out.at[upper]) = (shoulder, shoulder);
        let wrist = plan.hands[arm].unwrap_or_else(|| {
            let along = (out.at[shin] - out.at[thigh]).normalize_or_zero();
            let over = plan.turn * Vec3::new(-side(arm) * 0.02, 1.0, 0.0);
            // Far enough ahead and high enough that the sleeve behind it stays out of a stout one's thigh, too.
            let on = out.at[thigh] + along * 0.29 + (over - along * over.dot(along)).normalize_or(Vec3::Y) * 0.122;
            // Whoever gets up takes the hand along before the arm is stretched.
            let [_, _, _, fore, _] = ARMS[arm];
            shoulder + (on - shoulder).clamp_length_max(part(upper, fore).length() + part(fore, hand).length())
        });
        let low = out.arm_to(rest, arm, wrist, plan.elbows[arm], chest);
        // Flat on the thigh, or round what it holds.
        out.turn[hand] = low;
        if let Some((at, thumb)) = plan.handles[arm] {
            // The hand turns with the handle and goes on as the fore-arm does; how that lies hangs on where the wrist is.
            let made = Vec3::new(side(arm) * 0.23, -0.97, 0.0).normalize();
            let mut low = low;
            for _ in 0..3 {
                let turn = aim(Vec3::NEG_Z, made, thumb, low * made);
                (out.at[half], out.at[upper]) = (shoulder, shoulder);
                low = out.arm_to(rest, arm, at - turn * (plan.fist * Vec3::new(side(arm), 1.0, 1.0)), plan.elbows[arm], chest);
                out.turn[hand] = turn;
            }
            continue;
        }
        let (fingers, palm, much) = plan.palms[arm];
        if much > 0.0 {
            // As the arm hangs the fingers point down and a little out, and the palm looks at the thigh.
            let made = Vec3::new(side(arm) * 0.23, -0.97, -0.05).normalize();
            // No wrist is bent like a paw: the hand goes on nearly as the fore-arm does.
            let fingers = (low * made).lerp(fingers.normalize_or(Vec3::NEG_Z), 0.6);
            let lies = aim(made, Vec3::X * -side(arm), fingers, palm);
            out.turn[hand] = low.slerp(lies, much);
            // Out of the cuff, that one sees a wrist.
            out.at[hand] += fingers.normalize_or_zero() * 0.03 * much;
        }
    }
    out.turn = out.turn.map(|q| q.normalize());
    out
}

/// From one way of being to the next without a jump: only the new one is worked out, and what was between the two at that moment,
/// in place and in speed, is added and fades. So an arm that swings swings on instead of stopping in a picture of itself.
/// After D. Bollo, "Inertialization", GDC 2018; with springs instead of a polynomial after D. Holden, "Spring-It-On", 2021.
#[derive(Default)]
pub struct Blend {
    manner: u8,
    gone: f32,
    /// What begins now is over so soon that it can't wait for the pose before it to fade: for the next manner.
    pub quick: bool,
    hurries: bool,
    /// As it was in the last two pictures, from the eye, and the time between them.
    last: Option<Pose>,
    before: Option<(Pose, f32)>,
    /// What is still between them, and how fast that changes: place, turn (its axis times its angle) and length of every bone.
    off: Option<Box<[Left; 27]>>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Left {
    at: (Vec3, Vec3),
    turn: (Vec3, Vec3),
    long: (Vec3, Vec3),
}

/// Half of it is gone after so many seconds, and after the second of these nothing is left to be seen.
const HALF: f32 = 0.09;
const FADES: f32 = 1.2;
/// The same for whoever goes up over an edge at a run: all of that takes 0.35 s.
const HALF_QUICK: f32 = 0.035;
/// Faster than this nothing goes on by itself, metres and radians a second: a picture that came late would else throw an arm.
const QUICKEST: f32 = 3.0;

/// A critically damped spring towards nothing, right for any length of a picture.
fn fades((x, v): (Vec3, Vec3), half: f32, dt: f32) -> (Vec3, Vec3) {
    let y = 2.0 * std::f32::consts::LN_2 / half;
    let j = v + x * y;
    let e = (-y * dt).exp();
    (e * (x + j * dt), e * (v - j * y * dt))
}

/// The turn that is left, the short way round.
fn between(from: Quat, to: Quat) -> Vec3 {
    let q = from * to.inverse();
    (if q.w < 0.0 { -q } else { q }).to_scaled_axis()
}

/// How far the joint of a limb is from where the bone above it ends.
fn apart(pose: &Pose, rest: &Places, [upper, lower]: [usize; 2]) -> f32 {
    (pose.at[upper] + pose.turn[upper] * (rest[lower] - rest[upper]) * pose.long[upper]).distance(pose.at[lower])
}

/// That for one limb: `ahead` is where its joint bends to, `gap` what there is to be between it and its end. And how far that had to come along.
fn joined(pose: &mut Pose, rest: &Places, [root, upper, mid, lower, end]: [usize; 5], ahead: Vec3, gap: Vec3, own: f32) -> Vec3 {
    let (one, two) = (rest[lower] - rest[upper], rest[end] - rest[lower]);
    let (long, short) = (one.length() * pose.long[upper], two.length() * pose.long[lower]);
    let (from, to) = (pose.at[upper], pose.at[end] - gap);
    // What is as whole as in the pose one goes to is left as it is.
    let much = smooth(0.001, 0.008, apart(pose, rest, [upper, lower]) + (pose.at[lower] + pose.turn[lower] * two * pose.long[lower]).distance(to) - own);
    if much == 0.0 {
        return Vec3::ZERO;
    }
    let bent = pose.at[lower] - from.lerp(to, 0.5);
    let bent = bent - (to - from).normalize_or_zero() * bent.dot((to - from).normalize_or_zero());
    let pole = if bent.length() > 0.01 { bent } else { pose.turn[upper] * ahead };
    let (joint, reached) = knee(from, to, long, short, pole);
    for (bone, along, goes) in [(upper, one, joint - from), (lower, two, reached - joint)] {
        let was = (pose.turn[bone] * along).normalize_or(Vec3::NEG_Y);
        pose.turn[bone] = pose.turn[bone].slerp((Quat::from_rotation_arc(was, goes.normalize_or(was)) * pose.turn[bone]).normalize(), much);
    }
    pose.turn[mid] = pose.turn[mid].slerp(pose.turn[upper].slerp(pose.turn[lower], 0.5), much);
    for (bone, at) in [(root, from), (mid, joint), (lower, joint), (end, reached + gap)] {
        pose.at[bone] = pose.at[bone].lerp(at, much);
    }
    (reached - to) * much
}

/// Each bone fades over by itself: where a limb moves fast its parts would come apart, a boot away from its leg. So the ends stay where
/// they are, as far as the limb reaches, and what is between them goes from one to the other, bent the way it was.
fn joins(pose: &mut Pose, rest: &Places, own: &Pose) {
    let gap = |lower: usize, end: usize| own.at[end] - own.at[lower] - own.turn[lower] * (rest[end] - rest[lower]) * own.long[lower];
    for [half, thigh, knee_half, shin, foot, toe] in LEGS {
        let moved = joined(pose, rest, [half, thigh, knee_half, shin, foot], Vec3::NEG_Z, gap(shin, foot), apart(own, rest, [thigh, shin]));
        // The toes come along, and stay as far from the ankle as they are.
        let ahead = pose.at[toe] + moved - pose.at[foot];
        pose.at[toe] = pose.at[foot] + ahead.normalize_or(pose.turn[foot] * Vec3::NEG_Z) * own.at[foot].distance(own.at[toe]);
    }
    for arm in ARMS {
        // A hand may be a little out of its cuff.
        joined(pose, rest, arm, Vec3::Z, gap(arm[3], arm[4]), apart(own, rest, [arm[1], arm[3]]));
    }
}

impl Blend {
    pub fn step(&mut self, manner: u8, mut pose: Pose, rest: &Places, eye: Vec3, dt: f32) -> Pose {
        pose.at.iter_mut().for_each(|p| *p -= eye);
        if self.manner != manner {
            (self.manner, self.gone, self.hurries) = (manner, 0.0, self.quick);
            self.off = self.last.as_ref().map(|last| {
                Box::new(std::array::from_fn(|i| {
                    let speed = |now: Vec3, then: Vec3, took: f32| ((now - then) / took).clamp_length_max(QUICKEST);
                    let (goes, spins) = self.before.as_ref().filter(|(_, took)| *took > 1e-4).map_or((Vec3::ZERO, Vec3::ZERO), |(b, took)| (speed(last.at[i], b.at[i], *took), speed(between(last.turn[i], b.turn[i]), Vec3::ZERO, *took)));
                    Left { at: (last.at[i] - pose.at[i], goes), turn: (between(last.turn[i], pose.turn[i]), spins), long: (Vec3::X * (last.long[i] - pose.long[i]), Vec3::ZERO) }
                }))
            });
        }
        self.gone += dt;
        if self.gone > FADES {
            self.off = None;
        }
        let half = if self.hurries { HALF_QUICK } else { HALF };
        if let Some(off) = &mut self.off {
            let own = pose.clone();
            for (i, left) in off.iter_mut().enumerate() {
                (left.at, left.turn) = (fades(left.at, half, dt), fades(left.turn, half, dt));
                left.long = fades(left.long, half, dt);
                pose.at[i] += left.at.0;
                pose.turn[i] = (Quat::from_scaled_axis(left.turn.0) * pose.turn[i]).normalize();
                pose.long[i] += left.long.0.x;
            }
            joins(&mut pose, rest, &own);
        }
        self.before = self.last.replace(pose.clone()).map(|p| (p, dt));
        pose.at.iter_mut().for_each(|p| *p += eye);
        pose
    }
}

#[cfg(test)]
mod tests {
    use super::super::gait::tests::made;
    use super::*;

    fn whole(pose: &Pose, rest: &Places) {
        assert!(pose.at.iter().all(|p| p.is_finite()) && pose.turn.iter().all(|q| q.is_finite()));
        for leg in LEGS {
            for (a, b) in [(leg[1], leg[3]), (leg[3], leg[4])] {
                let (far, was) = (pose.at[a].distance(pose.at[b]), rest[a].distance(rest[b]));
                assert!((far - was).abs() < 0.005, "a bone of {was} is {far}");
            }
        }
        for arm in ARMS {
            assert!(pose.long[arm[3]] < 1.25, "an arm is {} times as long", pose.long[arm[3]]);
        }
    }

    /// Slipping down a slope of 42 degrees, whichever way one looks: whole, the soles on the rock, the knees no straighter than the man's and
    /// bent ahead, and nothing moves faster than an arm does, also while the head turns.
    #[test]
    fn who_slips_stands_on_the_rock_and_shakes_nowhere() {
        let (rest, eyes) = made();
        let steep = 42f32.to_radians();
        let way = Vec3::new(0.0, -steep.sin(), -steep.cos());
        let rock = |at: Vec3| (at.z * steep.tan(), Vec3::new(0.0, steep.cos(), -steep.sin()));
        for whole in [false, true] {
            for look in 0..8 {
                let (dt, mut last) = (1.0 / 240.0, None::<Pose>);
                for i in 0..600 {
                    let since = i as f32 * dt;
                    let speed = ((since - 0.5).max(0.0) * 1.5).min(2.5);
                    let yaw = look as f32 * PI * 0.25 + 0.5 * (since * 1.5).sin();
                    let (feet, eye) = (Vec3::ZERO, Vec3::new(0.0, 1.62, 0.0));
                    let plan = slips(yaw, way, speed, (since, 0.5), whole, feet, eye, 0.09, &rock);
                    let pose = lay(&plan, eye, (yaw, -0.2), &rest, eyes);
                    super::tests::whole(&pose, &rest);
                    for leg in LEGS {
                        let (sole, off) = (pose.at[leg[4]], pose.at[leg[4]].distance(plan.ankles[if leg[4] == LEGS[0][4] { 0 } else { 1 }]));
                        let over = (sole.y - rock(sole).0) * steep.cos();
                        assert!(off < 0.03 && (0.05..0.16).contains(&over), "whole {whole} look {look} at {since}: {off} off, {over} over the rock");
                        let bend = (pose.at[leg[3]] - pose.at[leg[1]]).angle_between(pose.at[leg[4]] - pose.at[leg[3]]).to_degrees();
                        // A knee bends to some 135 degrees; seen on film, 110 is somebody who stands on a steep slope.
                        assert!(bend < 125.0 && (!whole || since < 0.6 || bend > 8.0), "whole {whole} look {look} at {since}: a knee bends {bend}");
                    }
                    if let Some(last) = &last {
                        let fast = (0..27).map(|b| pose.at[b].distance(last.at[b]) / dt).fold(0.0, f32::max);
                        assert!(fast < 3.5, "look {look} at {since}: {fast} m/s, bone {:?}", (0..27).max_by(|a, b| pose.at[*a].distance(last.at[*a]).total_cmp(&pose.at[*b].distance(last.at[*b]))));
                    }
                    last = Some(pose);
                }
            }
        }
    }

    /// Getting up the hips stay on the seat till the trunk has leant ahead, nothing jumps, and at the end one stands over one's feet.
    #[test]
    fn one_leans_ahead_before_the_hips_leave_the_seat() {
        let (rest, eyes) = made();
        let seat = Vec3::Y * 0.45;
        let (stood, seated) = (Vec3::new(0.48, 1.62, 0.0), seat + Vec3::Y * 0.74);
        let pose = |down: f32| lay(&sits(seat, Vec3::X, down, 0.09, &|_| Some(0.0)), eyes_go(stood, seated, Vec3::X, down), (-PI * 0.5, 0.0), &rest, eyes);
        let on = pose(1.0).at[HIPS];
        let mut last = pose(1.0);
        for i in 0..=90 {
            let down = 1.0 - i as f32 / 90.0;
            let now = pose(down);
            whole(&now, &rest);
            assert!((0..27).all(|b| last.at[b].distance(now.at[b]) < 0.05), "a limb jumps at {down}");
            if down > 0.72 {
                assert!(now.at[HIPS].distance(on) < 0.03, "at {down} the hips are {} from the seat", now.at[HIPS] - on);
            }
            last = now;
        }
        let ahead = pose(0.68);
        assert!(ahead.at[CHEST].x - ahead.at[HIPS].x > pose(1.0).at[CHEST].x - on.x + 0.08, "no lean");
        assert!(last.at[HIPS].x > on.x + 0.25, "at the end one stands before the seat: {}", last.at[HIPS]);
    }

    #[test]
    fn feet_stand_before_a_bench_and_hands_lie_on_the_thighs() {
        let (rest, eyes) = made();
        for (high, floor) in [(0.45, Some(0.0)), (0.25, Some(0.0)), (0.45, None)] {
            let seat = Vec3::new(3.0, high, -2.0);
            let plan = sits(seat, Vec3::X, 1.0, 0.09, &|_| floor);
            let pose = lay(&plan, seat + Vec3::Y * 0.74, (0.0, 0.0), &rest, eyes);
            whole(&pose, &rest);
            assert!((pose.at[HIPS].y - high - 0.12).abs() < 0.08, "hips {} over a seat of {high}", pose.at[HIPS].y);
            for i in 0..2 {
                let (ankle, knee) = (pose.at[LEGS[i][4]], pose.at[LEGS[i][3]]);
                assert!(floor.is_none_or(|f| (ankle.y - f - 0.09).abs() < 0.03), "{ankle} at {high}");
                assert!(ankle.x > seat.x + 0.2 && knee.x > seat.x + 0.2, "{knee} {ankle}");
                let hand = pose.at[ARMS[i][4]];
                assert!(hand.y > high && hand.y < high + 0.40, "{hand}");
            }
        }
    }

    #[test]
    fn hands_and_feet_stay_on_the_ladder() {
        let (rest, eyes) = made();
        let ladder = Ladder { foot: Vec3::new(-1.51, -1.03, 0.0), knee: Vec3::new(-1.21, 0.80, 0.0), top: Vec3::new(-0.70, 1.17, 0.0), rung: 0.262 };
        let mut last: Option<Pose> = None;
        for i in 0..200 {
            let k = i as f32 / 200.0;
            let eye = Vec3::new(-2.05 + 0.5 * k, 0.60 + 1.5 * k, 0.0);
            let pose = lay(&climbs(Transform::IDENTITY, &ladder, eye, 0.09, 0.0, &|_| -1.05), eye, (-PI * 0.5, 0.0), &rest, eyes);
            whole(&pose, &rest);
            if let Some(was) = last {
                assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.08), "a limb jumps at {k}");
            }
            last = Some(pose);
        }
    }

    /// The same ladder four metres lower, as in the cellar, is climbed the same: heights below nothing once sent the hands behind one.
    #[test]
    fn a_ladder_below_the_floor_is_climbed_like_one_above() {
        let made = |down: f32| {
            let down = Vec3::Y * down;
            let ladder = Ladder { foot: Vec3::new(0.0, 0.28, 0.0) - down, knee: Vec3::new(0.0, 3.05, 0.0) - down, top: Vec3::new(0.0, 3.47, 0.0) - down, rung: 0.28 };
            (0..60).map(move |i| {
                let eye = Vec3::new(-0.45, 1.9 + i as f32 * 0.025, 0.0) - down;
                let plan = climbs(Transform::IDENTITY, &ladder, eye, 0.09, 0.0, &|_| -down.y);
                [0, 1].map(|l| plan.hands[l].unwrap() - eye)
            }).collect::<Vec<_>>()
        };
        for (i, (high, low)) in made(0.0).into_iter().zip(made(4.0)).enumerate() {
            for (a, b) in high.into_iter().zip(low) {
                assert!(a.distance(b) < 0.002 && b.x > 0.05, "{i}: above {a:.2}, below {b:.2}");
            }
        }
    }

    #[test]
    fn both_hands_stay_on_the_bar_under_the_cable() {
        let (rest, eyes) = made();
        let (a, b) = (Vec3::new(0.0, 5.0, 0.0), Vec3::new(30.0, 3.0, 4.0));
        for fast in [-13.0, -5.0, 5.0, 9.0, 13.0] {
            let mut last: Option<Pose> = None;
            for i in 0..100 {
                let along = 10.0 + 0.1 * i as f32;
                // The feet are 2.0 m below the cable.
                let eye = a + (b - a).normalize() * along - Vec3::Y * 0.38;
                let bar = bar(a, b, fast, eye);
                let pose = lay(&glides(bar, fast, along, eye), eye, (0.0, 0.0), &rest, eyes);
                whole(&pose, &rest);
                let way = (b - a).with_y(0.0).normalize() * fast.signum();
                for limb in 0..2 {
                    let (hand, arm) = (pose.at[ARMS[limb][4]], pose.long[ARMS[limb][3]]);
                    assert!(hand.distance(bar.translation + bar.rotation * Vec3::X * side(limb) * 0.15) < 0.13 && arm < 1.08, "{fast}: a hand at {hand}, the arm {arm:.2} long");
                    assert!((pose.at[LEGS[limb][4]] - bar.translation).dot(way) < -0.2, "{fast}: the feet are not behind");
                }
                let knees = pose.at[LEGS[0][3]].distance(pose.at[LEGS[1][3]]);
                assert!((0.10..0.34).contains(&knees), "{fast}: knees {knees:.2} apart");
                if let Some(was) = last {
                    assert!((0..27).all(|b| (was.at[b].distance(pose.at[b]) - 0.1).abs() < 0.03), "{fast}: a limb jumps at {i}");
                }
                last = Some(pose);
            }
        }
    }

    #[test]
    fn hands_and_feet_stay_on_the_rope() {
        let (rest, eyes) = made();
        let rope = Ladder { foot: Vec3::ZERO, knee: Vec3::Y * 3.0, top: Vec3::Y * 6.0, rung: 0.18 };
        let mut last: Option<Pose> = None;
        for i in 0..300 {
            let eye = Vec3::new(-0.30, 1.8 + 0.01 * i as f32, 0.0);
            let pose = lay(&on_rope(Transform::IDENTITY, &rope, eye, 0.09), eye, (-PI * 0.5, 0.0), &rest, eyes);
            whole(&pose, &rest);
            for limb in 0..2 {
                let (hand, foot) = (pose.at[ARMS[limb][4]], pose.at[LEGS[limb][4]]);
                assert!(hand.xz().length() < 0.16 && foot.xz().length() < 0.16, "{i}: hand {hand}, foot {foot}");
            }
            if let Some(was) = last {
                assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.08), "a limb jumps at {i}");
            }
            last = Some(pose);
        }
    }

    /// Seen from outside on 31 December: E pressed two metres off, and one sat in the air with the legs stretched out ahead.
    #[test]
    fn whoever_goes_to_the_ladder_walks_there() {
        let (rest, eyes) = made();
        let ladder = Ladder { foot: Vec3::new(-1.51, -1.03, 0.0), knee: Vec3::new(-1.21, 0.80, 0.0), top: Vec3::new(-0.70, 1.17, 0.0), rung: 0.262 };
        let mut last: Option<Pose> = None;
        // The sand may lie lower or higher than the ship thinks.
        for (floor, i) in [-1.05, -1.25, -0.90].into_iter().flat_map(|f| (0..150).map(move |i| (f, i))) {
            let eye = Vec3::new(-3.3 + 1.5 * i as f32 / 150.0, floor + 1.60, 0.0);
            let pose = lay(&climbs(Transform::IDENTITY, &ladder, eye, 0.09, stood(eye.y, floor), &|_| floor), eye, (-PI * 0.5, 0.0), &rest, eyes);
            whole(&pose, &rest);
            if let Some(was) = last.filter(|_| i > 0) {
                assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.08), "a limb jumps at {eye}");
            }
            if eye.x < -2.55 {
                for leg in LEGS {
                    let (hip, ankle) = (pose.at[leg[1]], pose.at[leg[4]]);
                    assert!((ankle.x - hip.x).abs() < 0.40 && ankle.y > floor + 0.07, "{ankle} under {hip}, eye {eye}");
                }
                let lowest = LEGS.iter().map(|l| pose.at[l[4]].y).fold(f32::MAX, f32::min);
                assert!(lowest < floor + 0.10, "nobody walks {} over the sand", lowest - floor - 0.09);
            }
            last = Some(pose);
        }
    }

    #[test]
    fn feet_stand_on_the_wall_one_runs_along() {
        let (rest, eyes) = made();
        for (out, gap) in [(Vec3::X, 0.32), (Vec3::NEG_X, 0.32), (Vec3::X, 0.48)] {
            let mut last: Option<Pose> = None;
            for i in 0..400 {
                let gone = i as f32 * 0.02;
                let eye = Vec3::new(0.0, 3.0, -gone);
                let stride = gone / ON_WALL;
                let pose = lay(&runs_along(Vec3::NEG_Z, out, gap, stride, eye, 0.09), eye, (0.0, 0.0), &rest, eyes);
                whole(&pose, &rest);
                let off = |p: Vec3| (p - eye).dot(out) + gap;
                assert!(off(pose.at[HIPS]) > 0.12 && off(pose.at[CHEST]) > 0.12, "hips {} chest {} from the wall", off(pose.at[HIPS]), off(pose.at[CHEST]));
                for leg in 0..2 {
                    let (ankle, knee) = (pose.at[LEGS[leg][4]], pose.at[LEGS[leg][3]]);
                    assert!(off(ankle) > 0.06 && off(knee) > 0.05, "ankle {} knee {}", off(ankle), off(knee));
                    let t = (stride + leg as f32 * 0.5).rem_euclid(1.0);
                    if let Some(was) = &last && t < STANDS && t > 0.02 {
                        assert!(was.at[LEGS[leg][4]].distance(ankle) < 0.004, "it slips along the wall: {}", was.at[LEGS[leg][4]].distance(ankle));
                    }
                }
                if let Some(was) = &last {
                    assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.10), "a limb jumps at {gone}");
                }
                last = Some(pose);
            }
        }
    }

    #[test]
    fn knees_and_hands_carry_whoever_crawls() {
        let (rest, eyes) = made();
        let mut last: Option<Pose> = None;
        for i in 0..300 {
            let gone = i as f32 * 0.01;
            let eye = Vec3::new(0.0, 0.92, -gone);
            let stride = gone / CRAWLS;
            let pose = lay(&crawls(0.0, stride, eye, 0.0, 0.09, &rest, eyes), eye, (0.0, 0.0), &rest, eyes);
            whole(&pose, &rest);
            // Room for them: the trunk is 1.2 m high inside, and nothing goes into its floor.
            assert!(pose.at.iter().all(|p| p.y > 0.02 && p.y < 1.0), "{:?}", pose.at.iter().map(|p| p.y).collect::<Vec<_>>());
            for leg in 0..2 {
                let knee = pose.at[LEGS[leg][3]];
                let t = (stride + leg as f32 * 0.5).rem_euclid(1.0);
                if let Some(was) = &last && t < RESTS && t > 0.02 {
                    let was = was.at[LEGS[leg][3]];
                    assert!((knee.y - KNEELS).abs() < 0.03, "the knee is {} high", knee.y);
                    assert!((knee.z - was.z).abs() < 0.004, "it slips: {}", knee.z - was.z);
                }
            }
            if let Some(was) = &last {
                assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.10), "a limb jumps at {gone}");
            }
            last = Some(pose);
        }
    }

    /// Note 172: nothing to hold on to, so the palms lie on the wall, and one of them is always over the eyes.
    #[test]
    fn hands_take_turns_up_a_wall() {
        let (rest, eyes) = made();
        let mut last: Option<Pose> = None;
        for i in 0..200 {
            let eye = Vec3::new(0.0, 1.6 + i as f32 * 0.01, 0.0);
            let pose = lay(&scales(Vec3::new(0.0, 0.0, -0.36), Vec3::NEG_Z, eye, 0.09), eye, (0.0, 0.0), &rest, eyes);
            whole(&pose, &rest);
            let hands = ARMS.map(|a| pose.at[a[4]]);
            assert!(hands.iter().any(|h| h.y > eye.y + 0.02) && hands.iter().all(|h| h.z > -0.37 && h.z < -0.15), "{hands:?} at {eye}");
            assert!(hands[0].x * hands[1].x < 0.0, "crossed: {hands:?}");
            if let Some(was) = &last {
                assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.10), "a limb jumps at {eye}");
                assert!((0..2).any(|a| was.at[ARMS[a][4]].distance(hands[a]) < 0.004), "no hand holds at {eye}");
            }
            last = Some(pose);
        }
    }

    #[test]
    fn hands_take_turns_along_an_edge() {
        let (rest, eyes) = made();
        for wall in [true, false] {
            let mut last: Option<Pose> = None;
            for i in 0..300 {
                let along = i as f32 * 0.01;
                let edge = Vec3::new(along, 2.05, -0.34);
                // As `hung` in moves.rs has it, and a little up out of the shoulders.
                let eye = Vec3::new(along, 1.77, 0.0);
                let pose = lay(&hangs(edge, Vec3::NEG_Z, along, 1.0, 1.0, wall, eye, 0.09), eye, (0.0, 0.0), &rest, eyes);
                whole(&pose, &rest);
                let mut still = 0;
                for arm in 0..2 {
                    let hand = pose.at[ARMS[arm][4]];
                    assert!((hand.y - edge.y).abs() < 0.14, "a hand is {} off the edge", hand.y - edge.y);
                    // The palm lies on it: it looks down, and the fingers go in over the edge, hardly uphill.
                    let fingers = pose.turn[ARMS[arm][4]] * Vec3::new(side(arm) * 0.23, -0.97, -0.05).normalize();
                    let palm = pose.turn[ARMS[arm][4]] * (Vec3::X * -side(arm));
                    assert!(-fingers.z > 0.85 && fingers.y.abs() < 0.45 && palm.y < -0.8, "fingers {fingers}, palm {palm}");
                    still += last.as_ref().is_some_and(|was| was.at[ARMS[arm][4]].distance(hand) < 0.003) as u32;
                }
                assert!(last.is_none() || still >= 1, "no hand holds at {along}");
                for leg in 0..2 {
                    assert!(pose.at[LEGS[leg][4]].z > edge.z + 0.05, "a foot is in the wall");
                }
                if let Some(was) = &last {
                    assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.10), "a limb jumps at {along}");
                }
                last = Some(pose);
            }
        }
    }

    #[test]
    fn whoever_swims_does_not_jump_and_the_eye_stays() {
        let (rest, eyes) = made();
        for along in [0.0, 0.5, 1.0] {
            let mut last: Option<Pose> = None;
            for i in 0..300 {
                let plan = swims(0.4, -0.2, along, i as f32 / 120.0, Vec3::ZERO, &|_| Some(3.0));
                let pose = lay(&plan, Vec3::ZERO, (0.4, -0.2), &rest, eyes);
                whole(&pose, &rest);
                if let Some(was) = last {
                    assert!((0..27).all(|b| was.at[b].distance(pose.at[b]) < 0.09), "a limb jumps, {along}");
                }
                last = Some(pose);
            }
            // Lying flat nobody's knees are drawn up.
            if along > 0.9 {
                let pose = last.as_ref().unwrap();
                let leg = rest[LEGS[0][1]].distance(rest[LEGS[0][3]]) + rest[LEGS[0][3]].distance(rest[LEGS[0][4]]);
                assert!(pose.at[LEGS[0][1]].distance(pose.at[LEGS[0][4]]) > 0.94 * leg, "{leg}");
                println!("LEG {leg}");
            }
            // Flat, the feet are behind; upright, below.
            let feet = last.unwrap().at[LEGS[0][4]];
            assert!(if along > 0.9 { feet.y > -1.0 } else if along < 0.1 { feet.y < -1.1 } else { true }, "{feet}");
        }
    }

    /// From the last of the way up over an edge into a stand, and out of a slide: the boots stay on the legs, whatever goes on between.
    #[test]
    fn no_boot_comes_off_its_leg_between_two_poses() {
        let (rest, eyes) = made();
        let (edge, into) = (Vec3::new(0.0, 3.0, 0.0), Vec3::NEG_Z);
        let after = [
            lay(&stands_still(), Vec3::Y * 1.62, (0.0, 0.0), &rest, eyes),
            lay(&swims(1.5, 0.0, 1.0, 0.3, Vec3::Y * 1.62, &|_| None), Vec3::Y * 1.62, (0.0, 0.0), &rest, eyes),
        ];
        for next in after {
            for from in [0.0, 0.5, 0.8] {
                let mut blend = Blend { quick: true, ..default() };
                for i in 0..8 {
                    let done = from + 0.025 * i as f32;
                    let eye = Vec3::new(0.0, 2.6 + 1.3 * done, 0.4 - 0.8 * done);
                    blend.step(14, lay(&gets_up(edge, into, done, true, (false, false), eye, &rest, eyes), eye, (0.0, 0.0), &rest, eyes), &rest, eye, 1.0 / 90.0);
                }
                blend.quick = false;
                for i in 0..90 {
                    let pose = blend.step(1, next.clone(), &rest, Vec3::Y * 1.62, 1.0 / 90.0);
                    for [_, thigh, _, shin, foot, _] in LEGS {
                        for (a, b) in [(thigh, shin), (shin, foot)] {
                            let ends = pose.at[a] + pose.turn[a] * (rest[b] - rest[a]);
                            assert!(ends.distance(pose.at[b]) < 0.01, "picture {i}: {:.2} m between a leg and what is to be at its end", ends.distance(pose.at[b]));
                        }
                    }
                }
            }
        }
    }

    /// From hanging still into pulling up: both hands stay on the edge, and go neither under it nor into what it is the edge of.
    #[test]
    fn who_has_hung_keeps_the_edge_in_hand() {
        let (rest, eyes) = made();
        let (edge, into) = (Vec3::new(0.0, 3.0, 0.0), Vec3::NEG_Z);
        let (from, by, to) = (Vec3::new(0.0, 1.0, 0.34), Vec3::new(0.0, 3.04, 0.34), Vec3::new(0.0, 3.04, -0.40));
        for whole in [false, true] {
            for rate in [30.0, 60.0, 144.0] {
                let mut blend = Blend::default();
                let eye = from + Vec3::Y * 1.62;
                for _ in 0..rate as usize {
                    let raised = eye + Vec3::Y * 0.10;
                    blend.step(11, lay(&hangs(edge, into, 0.0, 0.0, 0.0, false, raised, 0.09), raised, (0.0, 0.0), &rest, eyes), &rest, eye, 1.0 / rate);
                }
                for i in 0..(0.35 * rate) as usize {
                    let done = i as f32 / rate / 0.6;
                    let feet = from.lerp(by, done).lerp(by.lerp(to, done), done);
                    let eye = feet + Vec3::Y * 1.62f32.lerp(0.92, smooth(0.0, 0.8, done));
                    let pose = blend.step(14, lay(&gets_up(edge, into, done, true, (whole, true), eye, &rest, eyes), eye, (0.0, 0.0), &rest, eyes), &rest, eye, 1.0 / rate);
                    for arm in ARMS {
                        let hand = pose.at[arm[4]];
                        assert!((2.98..3.12).contains(&hand.y) && hand.z.abs() < 0.14, "{rate} a second, {done:.2}: a hand at {hand:.3}");
                    }
                }
            }
        }
    }

    /// Upright, both feet on the ground.
    fn stands_still() -> Plan {
        let mut plan = Plan::new(Quat::IDENTITY);
        plan.ankles = [-1.0, 1.0].map(|s: f32| Vec3::new(s * 0.1, 0.09, 0.05));
        plan
    }

    #[test]
    fn the_blend_begins_where_one_was() {
        let (rest, eyes) = made();
        let seat = Vec3::Y * 0.45;
        let a = lay(&sits(seat, Vec3::X, 1.0, 0.09, &|_| Some(0.0)), Vec3::Y * 1.2, (0.0, 0.0), &rest, eyes);
        let b = lay(&swims(0.0, 0.0, 1.0, 0.0, Vec3::Y * 1.2, &|_| None), Vec3::Y * 1.2, (0.0, 0.0), &rest, eyes);
        let mut blend = Blend::default();
        blend.step(1, a.clone(), &rest, Vec3::Y * 1.2, 0.016);
        let first = blend.step(2, b.clone(), &rest, Vec3::Y * 1.2, 0.016);
        assert!((0..27).all(|i| first.at[i].distance(a.at[i]) < 0.05));
        let end = (0..60).map(|_| blend.step(2, b.clone(), &rest, Vec3::Y * 1.2, 0.016)).last().unwrap();
        assert!((0..27).all(|i| end.at[i].distance(b.at[i]) < 1e-4));
    }

    #[test]
    fn what_moves_when_the_manner_changes_moves_on() {
        let (rest, eyes) = made();
        let eye = Vec3::Y * 1.2;
        let sits = lay(&sits(Vec3::Y * 0.45, Vec3::X, 1.0, 0.09, &|_| Some(0.0)), eye, (0.0, 0.0), &rest, eyes);
        let swims = lay(&swims(0.0, 0.0, 1.0, 0.0, eye, &|_| None), eye, (0.0, 0.0), &rest, eyes);
        for dt in [1.0 / 30.0, 1.0 / 144.0] {
            let mut blend = Blend::default();
            let hand = ARMS[0][4];
            // A hand that goes up at 1 m a second.
            let mut at = 0.0;
            for i in 0..10 {
                let mut pose = sits.clone();
                pose.at[hand].y += i as f32 * dt;
                at = blend.step(1, pose, &rest, eye, dt).at[hand].y;
            }
            let next = blend.step(2, swims.clone(), &rest, eye, dt).at[hand].y;
            let speed = (next - at) / dt;
            // Its speed changes only by what the spring pulls it to its new place in half a picture, and brakes it: nothing breaks off.
            let y = 2.0 * std::f32::consts::LN_2 / HALF;
            let pull = (y * y * (at - swims.at[hand].y).abs() + 2.0 * y) * dt / 2.0;
            assert!((speed - 1.0).abs() < pull && (next - at).abs() < 0.12, "at {dt} it goes on with {speed}, {} from its place, may change by {pull}", at - swims.at[hand].y);
            let mut last = next;
            for _ in 0..(1.3 / dt) as usize {
                let now = blend.step(2, swims.clone(), &rest, eye, dt);
                assert!(now.turn.iter().all(|q| q.is_normalized()) && (now.at[hand].y - last).abs() < 7.0 * dt, "a jerk");
                last = now.at[hand].y;
            }
            assert!((last - swims.at[hand].y).abs() < 1e-4);
        }
    }

    /// Over a wall a hand thick at a run: the way of `moves.rs`. Nothing goes through it, the hand stays on it, no foot is thrown.
    #[test]
    fn whoever_vaults_goes_over_it_and_not_through() {
        let (rest, eyes) = made();
        let mut out = String::new();
        let mut wrong = Vec::new();
        for (top, left) in [(0.6, false), (1.0, false), (1.0, true), (1.2, true)] {
            let (edge, into) = (Vec3::new(0.0, top, 0.0), Vec3::NEG_Z);
            let (from, by, to) = (Vec3::new(0.0, 0.0, 0.9), Vec3::new(0.0, top + 0.04, 0.38), Vec3::new(0.0, top + 0.04, -0.55));
            let takes = (from.distance(by) + by.distance(to)) / 8.4 / 1.1;
            let mut last = None::<Pose>;
            for i in 0..=40 {
                let done = i as f32 / 40.0;
                let feet = from.lerp(by, done).lerp(by.lerp(to, done), done);
                let eye = feet + Vec3::Y * 0.92f32.lerp(1.62, (-11.0 * done * takes).exp());
                let pose = lay(&vaults(edge, into, done, left, eye, &rest, eyes), eye, (0.0, 0.0), &rest, eyes);
                whole(&pose, &rest);
                for bones in LEGS {
                    for b in [bones[3], bones[4], bones[5]] {
                        let p = pose.at[b];
                        if (-0.15..0.0).contains(&p.z) && p.y < top {
                            wrong.push(format!("{top} m, {done:.2}: bone {b} in the wall at {p:.2}"));
                        }
                    }
                    if let Some(last) = &last {
                        let fast = pose.at[bones[4]].distance(last.at[bones[4]]) * 40.0 / takes;
                        // The body itself goes ten, and up besides.
                        if fast > if top > 1.1 { 32.0 } else { 28.0 } {
                            wrong.push(format!("{top} m, {done:.2}: a foot goes {fast:.0} m/s"));
                        }
                    }
                }
                if (0.35..0.65).contains(&done) && top > 0.9 {
                    let hand = pose.at[ARMS[usize::from(!left)][4]];
                    if (hand.y - top).abs() > 0.16 || hand.z.abs() > 0.22 {
                        wrong.push(format!("{top} m, {done:.2}: the hand is at {hand:.2}"));
                    }
                }
                let all = pose.at.iter().map(|p| format!("[{:.3},{:.3},{:.3}]", p.x, p.y, p.z)).collect::<Vec<_>>().join(",");
                out += &format!("{{\"run\":\"vault {top} {left}\",\"t\":{done:.3},\"edge\":[0,{top},0],\"at\":[{all}]}}\n");
                last = Some(pose);
            }
        }
        for (below, whole) in [(2.0, false), (2.0, true), (1.2, true)] {
            let (edge, into) = (Vec3::new(0.0, below, 0.0), Vec3::NEG_Z);
            let (from, by, to) = (Vec3::new(0.0, 0.0, 0.45), Vec3::new(0.0, below + 0.04, 0.34), Vec3::new(0.0, below + 0.04, -0.40));
            for i in 0..=40 {
                let done = i as f32 / 40.0;
                let feet = from.lerp(by, done).lerp(by.lerp(to, done), done);
                let eye = feet + Vec3::Y * 0.92f32.lerp(1.62, (-11.0 * done * 0.45).exp());
                let pose = lay(&gets_up(edge, into, done, true, (whole, false), eye, &rest, eyes), eye, (0.0, 0.0), &rest, eyes);
                let all = pose.at.iter().map(|p| format!("[{:.3},{:.3},{:.3}]", p.x, p.y, p.z)).collect::<Vec<_>>().join(",");
                out += &format!("{{\"run\":\"up {below} {whole}\",\"t\":{done:.3},\"edge\":[0,{below},0],\"at\":[{all}]}}\n");
            }
        }
        if let Ok(to) = std::env::var("TAKES_OUT") {
            std::fs::write(to + ".over", out).unwrap();
        }
        assert!(wrong.is_empty(), "{} {:?}", wrong.len(), wrong.iter().step_by(1 + wrong.len() / 12).collect::<Vec<_>>());
    }

    /// Over an edge above one's head, at a run and slowly, and up on a low wall: the way of `moves.rs`, and the eye as `camera.rs` has it.
    #[test]
    fn one_gets_up_over_an_edge_foot_first() {
        let (rest, eyes) = made();
        let high = rest[LEGS[0][4]].y;
        let (edge, into) = (Vec3::new(0.0, 3.0, 0.0), Vec3::NEG_Z);
        for (below, takes) in [(2.0, 0.45), (2.0, 0.6), (1.5, 0.35), (1.0, 0.35)] {
            for (left, seen_whole) in [(false, false), (true, false), (false, true), (true, true)] {
                let from = Vec3::new(0.0, 3.0 - below, 0.45);
                let (by, to) = (Vec3::new(0.0, 3.04, 0.34), Vec3::new(0.0, 3.04, -0.40));
                let (mut last, mut seen) = (None::<Pose>, 0);
                for i in 0..=60 {
                    let done = i as f32 / 60.0;
                    let feet = from.lerp(by, done).lerp(by.lerp(to, done), done);
                    let eye = feet + Vec3::Y * 0.92f32.lerp(1.62, (-11.0 * done * takes).exp());
                    let pose = lay(&gets_up(edge, into, done, left, (seen_whole, false), eye, &rest, eyes), eye, (0.0, 0.0), &rest, eyes);
                    whole(&pose, &rest);
                    for (leg, bones) in LEGS.iter().enumerate() {
                        let ankle = pose.at[bones[4]];
                        assert!(ankle.z > 0.0 || ankle.y > 3.0 + high - 0.03, "{below} m, {done:.2}: foot {leg} in the wall at {ankle}");
                        let (hip, knee) = (pose.at[bones[1]], pose.at[bones[3]]);
                        assert!(knee.z > 0.0 || knee.y > 3.04, "{below} m, {done:.2}: knee {leg} in the wall at {knee}");
                        assert!(ankle.y < hip.y + 0.04, "{below} m, {done:.2}: foot {leg} up at the chest");
                        if let Some(last) = &last {
                            let fast = ankle.distance(last.at[bones[4]]) * 60.0 / takes;
                            // At a sprint a foot goes ahead at three times the pace.
                            assert!(fast < if seen_whole { 17.0 } else { 16.0 }, "{below} m, {done:.2}: foot {leg} goes {fast:.1} m/s");
                        }
                    }
                    if (0.20..0.6).contains(&done) && below > 1.2 {
                        for arm in ARMS {
                            let off = pose.at[arm[4]].distance(edge.with_x(pose.at[arm[4]].x));
                            assert!(off < 0.16, "{below} m, {done:.2}: a hand {off:.2} m off the edge");
                            seen += 1;
                        }
                    }
                    if (0.80..0.95).contains(&done) {
                        let lead = pose.at[LEGS[usize::from(!left)][4]];
                        assert!(lead.y < 3.0 + high + 0.05 && lead.z < -0.1, "{below} m, {done:.2}: no foot on top, {lead}");
                    }
                    last = Some(pose);
                }
                assert!(below < 1.2 || seen > 40);
            }
        }
    }

    #[test]
    fn without_a_ladder_one_slides_down_along_the_hull() {
        let (rest, eyes) = made();
        let high = rest[LEGS[0][4]].y;
        let ground = -1.03;
        let (top, by, last) = (Vec3::new(1.134, 2.069, -1.45), Vec3::new(1.50, 1.25, -1.45), Vec3::new(2.15, ground + 1.62, -1.45));
        for i in 0..=40 {
            let k = i as f32 / 40.0;
            let eye = top.lerp(by, k).lerp(by.lerp(last, k), k);
            let plan = slides_down(Transform::IDENTITY, eye, high, &|_| ground);
            let pose = lay(&plan, eye, (1.6, -0.2), &rest, eyes);
            whole(&pose, &rest);
            // The chest to the hull, as it is on the way over the rim.
            assert!((pose.turn[CHEST] * Vec3::NEG_Z).x < -0.85, "{k:.2}: the front not to her hull");
            for leg in LEGS {
                let foot = pose.at[leg[4]];
                assert!(foot.y > ground + high - 0.02 && foot.x > 1.3, "{k:.2}: a foot at {foot}");
            }
            if k == 1.0 {
                assert!(LEGS.iter().all(|leg| pose.at[leg[4]].y < ground + high + 0.02), "one doesn't stand at the end");
            }
        }
    }

    #[test]
    fn swimming_the_hands_come_out_of_the_water_ahead_and_pull_under_it() {
        let hands = |stroke, eye: f32| swims(0.0, -0.2, 1.0, stroke, Vec3::Y * eye, &|_| Some(0.0)).hands.map(|h| h.unwrap());
        assert!(hands(0.05, 0.14).iter().all(|h| h.y > 0.0 && h.z < -0.35), "{:?}", hands(0.05, 0.14));
        assert!(hands(0.55, 0.14).iter().all(|h| h.y < -0.1), "{:?}", hands(0.55, 0.14));
        assert!(hands(0.05, -0.5).iter().all(|h| h.y < -0.5), "dived they stay before one");
    }

    #[test]
    fn reaching_ahead_the_hands_lie_flat_with_their_backs_up() {
        let (rest, eyes) = made();
        let eye = Vec3::Y * 0.14;
        let pose = lay(&swims(0.0, -0.1, 1.0, 0.05, eye, &|_| Some(0.0)), eye, (0.0, -0.1), &rest, eyes);
        for arm in 0..2 {
            let turn = pose.turn[ARMS[arm][4]];
            let (fingers, palm) = (turn * Vec3::new(side(arm) * 0.23, -0.97, -0.05).normalize(), turn * Vec3::X * -side(arm));
            assert!(fingers.z < -0.85 && fingers.y > 0.1 && palm.y < -0.75, "{fingers} {palm}");
        }
    }
}
