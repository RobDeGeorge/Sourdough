//! Hands that use things: whoever opens a door takes it by its handle, and goes with it as far as the arm reaches. Here is where a
//! hand is on its way and how long it takes; `body.rs` gives it to the arm. Only arithmetic, and nothing here moves the player.
//!
//! A hand sets out slowly, is fastest half way and arrives slowly, along the smoothest path there is: T. Flash and N. Hogan,
//! "The coordination of arm movements", Journal of Neuroscience 5, 1985. The fingers open on the way and close on arrival.

use bevy::prelude::*;

use super::gait::side;

/// Seconds until the hand is there. In life it is half a second and more; a door that waits so long for a key seems not to have heard.
pub const ARRIVES: f32 = 0.34;
/// Seconds to let go and be back.
const LEAVES: f32 = 0.42;
/// Nobody walks through the house with a door in the hand.
const LONGEST: f32 = 1.5;
/// From the shoulder to what is held in the fist, with the arm not quite straight; and so far one goes with it before letting go.
const REACHES: f32 = 0.70;
const FOLLOWS: f32 = 0.76;
/// From the shoulder to the wrist of an arm held out.
const STRETCHED: f32 = 0.56;
/// What is held goes through the fist so far beyond the wrist, and so far to the side of the palm: `IN_FIST` in postures.rs.
const BEYOND: f32 = 0.062;
const PALM: f32 = 0.036;

/// How far along the way somebody is after such a part of the time.
fn smoothest(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (10.0 - 15.0 * t + 6.0 * t * t)
}

/// About where the shoulder is.
fn shoulder(eye: Vec3, yaw: f32, arm: usize) -> Vec3 {
    eye + Quat::from_rotation_y(yaw) * Vec3::new(side(arm) * 0.18, -0.24, 0.04)
}

/// About where the wrist hangs.
fn hangs(eye: Vec3, yaw: f32, arm: usize) -> Vec3 {
    eye + Quat::from_rotation_y(yaw) * Vec3::new(side(arm) * 0.27, -0.80, -0.03)
}

/// What a hand is used for: each lets go only of its own.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum For {
    Door,
    Thing,
}

/// No longer ahead of one: nobody draws a door on past their own shoulder.
fn beside(eye: Vec3, yaw: f32, thing: Vec3) -> bool {
    (Quat::from_rotation_y(-yaw) * (thing - eye)).z > -0.05
}

#[derive(Clone, Copy, Debug)]
struct Hand {
    what: For,
    /// What it takes hold of, in the world, where that is now; for a thing where the wrist is to be.
    thing: Vec3,
    /// Whether the fingers close round it.
    grips: bool,
    since: f32,
    /// Seconds since it let go.
    left: Option<f32>,
}

/// The hands that are using something now, left and right.
#[derive(Resource, Default)]
pub struct Uses {
    hands: [Option<Hand>; 2],
}

impl Uses {
    /// Whether a free hand gets there from here.
    pub fn near(&self, thing: Vec3, eye: Vec3, yaw: f32, free: [bool; 2]) -> bool {
        (0..2).any(|arm| free[arm] && shoulder(eye, yaw, arm).distance(thing) < REACHES)
    }

    /// Take hold of this handle, if an arm is long enough and a hand is free. Says whether one does: then the door should wait for it.
    pub fn take(&mut self, thing: Vec3, eye: Vec3, yaw: f32, free: [bool; 2]) -> bool {
        // The hand on the side where it is; what is straight ahead is for the right one.
        let right = (Quat::from_rotation_y(-yaw) * (thing - eye)).x > -0.06;
        let near = |arm: &usize| free[*arm] && shoulder(eye, yaw, *arm).distance(thing) < REACHES;
        let arm = [right as usize, !right as usize].into_iter().find(near);
        if let Some(arm) = arm {
            self.hands = [None; 2];
            self.hands[arm] = Some(Hand { what: For::Door, thing, grips: true, since: 0.0, left: None });
        }
        arm.is_some()
    }

    /// Go for a thing: with one hand or both, as it is held afterwards. Further than an arm reaches they only go towards it.
    pub fn fetch(&mut self, wrists: [Option<Vec3>; 2]) {
        let one = wrists.iter().flatten().count() == 1;
        self.hands = wrists.map(|w| w.map(|thing| Hand { what: For::Thing, thing, grips: one, since: 0.0, left: None }));
    }

    /// It has moved: the hand goes with it.
    pub fn follow(&mut self, what: For, things: [Option<Vec3>; 2]) {
        for (hand, thing) in self.hands.iter_mut().zip(things) {
            if let (Some(hand), Some(thing)) = (hand.as_mut().filter(|h| h.left.is_none() && h.what == what), thing) {
                hand.thing = thing;
            }
        }
    }

    pub fn let_go(&mut self, what: For) {
        for hand in self.hands.iter_mut().flatten().filter(|h| h.what == what) {
            hand.left.get_or_insert(0.0);
        }
    }

    /// Whether a hand is on its way to something of this kind or has hold of it.
    pub fn holds(&self, what: For) -> bool {
        self.hands.iter().flatten().any(|h| h.what == what && h.left.is_none())
    }

    pub fn step(&mut self, eye: Vec3, yaw: f32, dt: f32) {
        for (arm, slot) in self.hands.iter_mut().enumerate() {
            let Some(hand) = slot else { continue };
            hand.since += dt;
            if let Some(left) = &mut hand.left {
                *left += dt;
                if *left > LEAVES {
                    *slot = None;
                }
            } else if hand.since > LONGEST || hand.what == For::Door && (shoulder(eye, yaw, arm).distance(hand.thing) > FOLLOWS || beside(eye, yaw, hand.thing)) {
                hand.left = Some(0.0);
            }
        }
    }

    /// Where each wrist is to be, and how far that hand is closed.
    pub fn wrists(&self, eye: Vec3, yaw: f32) -> [Option<(Vec3, f32)>; 2] {
        std::array::from_fn(|arm| {
            let h = self.hands[arm]?;
            let from = shoulder(eye, yaw, arm);
            let on = match h.what {
                For::Door => h.thing - (h.thing - from).normalize_or(Vec3::NEG_Z) * BEYOND + Quat::from_rotation_y(yaw) * Vec3::X * side(arm) * PALM,
                For::Thing => from + (h.thing - from).clamp_length_max(STRETCHED),
            };
            let much = smoothest(h.since / ARRIVES) * (1.0 - h.left.map_or(0.0, |left| smoothest(left / LEAVES)));
            let closed = if h.left.is_none() && h.grips { ((h.since - ARRIVES * 0.75) / (ARRIVES * 0.25)).clamp(0.0, 1.0) } else { 0.0 };
            Some((hangs(eye, yaw, arm).lerp(on, much), closed))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(0.0, 1.62, 0.0);

    fn which(uses: &Uses) -> usize {
        uses.hands.iter().position(|h| h.is_some()).unwrap()
    }

    /// A crate takes both hands, and no arm is longer than an arm.
    #[test]
    fn both_hands_go_for_a_crate_and_stay_arms() {
        let mut uses = Uses::default();
        uses.fetch([Some(Vec3::new(-0.3, 0.4, -1.4)), Some(Vec3::new(0.3, 0.4, -1.4))]);
        (0..30).for_each(|_| uses.step(EYE, 0.0, 1.0 / 60.0));
        for (arm, hand) in uses.wrists(EYE, 0.0).into_iter().enumerate() {
            let (at, closed) = hand.expect("both hands");
            assert!(at.distance(shoulder(EYE, 0.0, arm)) < STRETCHED + 0.01 && at.z < -0.3 && closed == 0.0, "{at}");
        }
        uses.let_go(For::Door);
        assert!(uses.holds(For::Thing), "a door does not take the crate out of one's hands");
        uses.let_go(For::Thing);
        (0..30).for_each(|_| uses.step(EYE, 0.0, 1.0 / 60.0));
        assert!(uses.wrists(EYE, 0.0).iter().all(Option::is_none));
    }

    #[test]
    fn the_nearer_free_hand_takes_the_handle_and_none_what_is_out_of_reach() {
        let mut uses = Uses::default();
        assert!(uses.take(Vec3::new(0.2, 1.02, -0.45), EYE, 0.0, [true; 2]));
        assert_eq!(which(&uses), 1);
        assert!(uses.take(Vec3::new(-0.3, 1.02, -0.45), EYE, 0.0, [true; 2]));
        assert_eq!(which(&uses), 0);
        assert!(uses.take(Vec3::new(0.2, 1.02, -0.35), EYE, 0.0, [true, false]), "the left one is free");
        assert_eq!(which(&uses), 0);
        let mut uses = Uses::default();
        assert!(!uses.take(Vec3::new(0.2, 1.02, -1.3), EYE, 0.0, [true; 2]) && !uses.holds(For::Door));
        assert!(!uses.take(Vec3::new(0.2, 1.02, -0.45), EYE, 0.0, [false; 2]));
    }

    /// Never faster than a hand is, there in time, and with a door only as far as the arm goes: whoever pushes gives it a shove, whoever
    /// pulls brings it along until it is beside them. It moves as `doors.rs` has it, slowly at first.
    #[test]
    fn a_hand_goes_there_with_it_and_back_without_a_jump() {
        let dt = 1.0 / 60.0;
        let hinge = Vec3::new(-0.60, 1.02, -0.50);
        let handle = |open: f32| hinge + Quat::from_rotation_y(open) * Vec3::X * 0.87;
        for (opens, at_least) in [(1.66, 8), (-1.66, 18)] {
            let mut uses = Uses::default();
            assert!(uses.take(handle(0.0), EYE, 0.0, [true; 2]));
            let (mut last, mut now, mut held): (Option<Vec3>, f32, u32) = (None, 0.0, 0);
            for i in 0..240 {
                uses.step(EYE, 0.0, dt);
                if i as f32 * dt > ARRIVES {
                    now = (now + dt / 1.1).min(1.0);
                }
                let at_it = handle(opens * now * now * (3.0 - 2.0 * now));
                uses.follow(For::Door, [Some(at_it); 2]);
                let hand = uses.wrists(EYE, 0.0)[1];
                if let (Some((at, closed)), Some(was)) = (hand, last) {
                    assert!(at.distance(was) / dt < 4.0, "{} m/s in picture {i}", at.distance(was) / dt);
                    if closed > 0.99 {
                        held += 1;
                        assert!(at.distance(at_it) < 0.10, "{at} is not at the handle in picture {i}");
                    }
                }
                last = hand.map(|n| n.0);
            }
            assert!(held >= at_least, "held it for {held} pictures only, opening by {opens}");
            assert!(last.is_none(), "it never came back");
        }
    }
}
