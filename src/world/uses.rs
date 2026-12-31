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

#[derive(Clone, Copy, Debug)]
struct Hand {
    arm: usize,
    /// What it takes hold of, in the world, where that is now.
    thing: Vec3,
    since: f32,
    /// Seconds since it let go.
    left: Option<f32>,
}

/// The hand that is using something now.
#[derive(Resource, Default)]
pub struct Uses {
    hand: Option<Hand>,
}

impl Uses {
    /// Take hold of this, if an arm is long enough and a hand is free. Says whether one does: then what is taken hold of should wait for it.
    pub fn take(&mut self, thing: Vec3, eye: Vec3, yaw: f32, free: [bool; 2]) -> bool {
        // The hand on the side where it is; what is straight ahead is for the right one.
        let right = (Quat::from_rotation_y(-yaw) * (thing - eye)).x > -0.06;
        let near = |arm: &usize| free[*arm] && shoulder(eye, yaw, *arm).distance(thing) < REACHES;
        let arm = [right as usize, !right as usize].into_iter().find(near);
        if let Some(arm) = arm {
            self.hand = Some(Hand { arm, thing, since: 0.0, left: None });
        }
        arm.is_some()
    }

    /// It has moved: the hand goes with it.
    pub fn follow(&mut self, thing: Vec3) {
        if let Some(hand) = self.hand.as_mut().filter(|h| h.left.is_none()) {
            hand.thing = thing;
        }
    }

    pub fn let_go(&mut self) {
        if let Some(hand) = &mut self.hand {
            hand.left.get_or_insert(0.0);
        }
    }

    /// Whether a hand is on its way to something or has hold of it.
    pub fn holds(&self) -> bool {
        self.hand.is_some_and(|h| h.left.is_none())
    }

    pub fn step(&mut self, eye: Vec3, yaw: f32, dt: f32) {
        let Some(hand) = &mut self.hand else { return };
        hand.since += dt;
        if let Some(left) = &mut hand.left {
            *left += dt;
            if *left > LEAVES {
                self.hand = None;
            }
        } else if hand.since > LONGEST || shoulder(eye, yaw, hand.arm).distance(hand.thing) > FOLLOWS {
            hand.left = Some(0.0);
        }
    }

    /// Where each wrist is to be, and how far that hand is closed.
    pub fn wrists(&self, eye: Vec3, yaw: f32) -> [Option<(Vec3, f32)>; 2] {
        let mut out = [None; 2];
        if let Some(h) = &self.hand {
            let from = shoulder(eye, yaw, h.arm);
            let to = (h.thing - from).normalize_or(Vec3::NEG_Z);
            let on = h.thing - to * BEYOND + Quat::from_rotation_y(yaw) * Vec3::X * side(h.arm) * PALM;
            let much = match h.left {
                None => smoothest(h.since / ARRIVES),
                Some(left) => smoothest(h.since / ARRIVES) * (1.0 - smoothest(left / LEAVES)),
            };
            let closed = if h.left.is_none() { ((h.since - ARRIVES * 0.75) / (ARRIVES * 0.25)).clamp(0.0, 1.0) } else { 0.0 };
            out[h.arm] = Some((hangs(eye, yaw, h.arm).lerp(on, much), closed));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(0.0, 1.62, 0.0);

    #[test]
    fn the_nearer_free_hand_takes_the_handle_and_none_what_is_out_of_reach() {
        let mut uses = Uses::default();
        assert!(uses.take(Vec3::new(0.2, 1.02, -0.45), EYE, 0.0, [true; 2]));
        assert_eq!(uses.hand.unwrap().arm, 1);
        assert!(uses.take(Vec3::new(-0.3, 1.02, -0.45), EYE, 0.0, [true; 2]));
        assert_eq!(uses.hand.unwrap().arm, 0);
        assert!(uses.take(Vec3::new(0.2, 1.02, -0.35), EYE, 0.0, [true, false]), "the left one is free");
        assert_eq!(uses.hand.unwrap().arm, 0);
        let mut uses = Uses::default();
        assert!(!uses.take(Vec3::new(0.2, 1.02, -1.3), EYE, 0.0, [true; 2]) && !uses.holds());
        assert!(!uses.take(Vec3::new(0.2, 1.02, -0.45), EYE, 0.0, [false; 2]));
    }

    /// Never faster than a hand is, there in time, and with a door only as far as the arm goes.
    #[test]
    fn a_hand_goes_there_with_it_and_back_without_a_jump() {
        let (mut uses, dt) = (Uses::default(), 1.0 / 60.0);
        let hinge = Vec3::new(-0.60, 1.02, -0.50);
        let handle = |open: f32| hinge + Quat::from_rotation_y(open) * Vec3::X * 0.87;
        assert!(uses.take(handle(0.0), EYE, 0.0, [true; 2]));
        let (mut last, mut open, mut held): (Option<Vec3>, f32, u32) = (None, 0.0, 0);
        for i in 0..240 {
            uses.step(EYE, 0.0, dt);
            if i as f32 * dt > ARRIVES {
                open = (open + 1.4 * dt).min(1.6);
            }
            uses.follow(handle(open));
            let now = uses.wrists(EYE, 0.0)[1];
            if let (Some((at, closed)), Some(was)) = (now, last) {
                assert!(at.distance(was) / dt < 4.0, "{} m/s in picture {i}", at.distance(was) / dt);
                if closed > 0.99 {
                    held += 1;
                    assert!(at.distance(handle(open)) < 0.09, "{at} is not at the handle in picture {i}");
                }
            }
            last = now.map(|n| n.0);
        }
        assert!(held > 10, "held it for {held} pictures only");
        assert!(last.is_none(), "it never came back");
    }
}
