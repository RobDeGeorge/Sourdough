use crate::{Footstep, NatureSound};
use bevy::prelude::*;
use nature_sound::Step;

/// Footsteps for anything that moves: a step sounds each time it has gone one stride. Faster means longer
/// strides, a quicker pace and harder landings. For steps that match an animation exactly, write
/// [`Footstep`] messages instead.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(NatureSound = NatureSound::feet(), Transform)]
pub struct WalkSteps {
    /// What the walker wears and steps on. Pace and force are adjusted to the speed.
    pub step: Step,
    /// Length of a step at a normal walk, in metres.
    pub stride: f32,
    /// Set this to false while in the air. Coming down is heard as a harder step.
    pub grounded: bool,
    gone: f32,
    speed: f32,
    last: Option<Vec3>,
    was_grounded: bool,
}

/// A normal walk, in metres per second.
const WALK: f32 = 1.4;
/// Anything moving faster than this was teleported.
const TELEPORT: f32 = 60.0;

impl Default for WalkSteps {
    fn default() -> Self {
        WalkSteps { step: Step::default(), stride: 0.75, grounded: true, gone: 0.0, speed: 0.0, last: None, was_grounded: true }
    }
}

impl WalkSteps {
    pub fn new(step: Step) -> Self {
        WalkSteps { step, ..Self::default() }
    }

    /// Smoothed speed over the ground, in metres per second.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Moves to `at` and returns the step that lands, if one does.
    fn advance(&mut self, at: Vec3, dt: f32) -> Option<Step> {
        let last = self.last.replace(at)?;
        if dt <= 0.0 || !at.is_finite() {
            return None;
        }
        let d = (at - last).with_y(0.0).length();
        let landed = self.grounded && !self.was_grounded;
        self.was_grounded = self.grounded;
        if d / dt > TELEPORT {
            self.gone = 0.0;
            return None;
        }
        self.speed += (d / dt - self.speed) * (1.0 - (-dt / 0.12).exp());
        let fast = self.speed / WALK;
        let stride = self.stride.max(0.05) * fast.max(0.0).powf(0.6).clamp(0.6, 2.5);
        let pace = 60.0 * self.speed / stride;
        if landed {
            self.gone = 0.0;
            return Some(Step { force: (self.step.force * 1.6).min(1.0), pace, ..self.step });
        }
        if !self.grounded {
            return None;
        }
        if self.speed < 0.08 {
            self.gone = stride * 0.6; // standing still: the first step comes soon after setting off
            return None;
        }
        self.gone += d;
        if self.gone < stride {
            return None;
        }
        self.gone = (self.gone - stride).min(stride * 0.5);
        Some(Step { pace, force: (self.step.force * fast.powf(0.3).clamp(0.6, 1.4)).min(1.0), ..self.step })
    }
}

pub(crate) fn walk(time: Res<Time>, mut walkers: Query<(Entity, &mut WalkSteps, &GlobalTransform)>, mut out: MessageWriter<Footstep>) {
    for (entity, mut w, t) in &mut walkers {
        if let Some(step) = w.bypass_change_detection().advance(t.translation(), time.delta_secs()) {
            out.write(Footstep { entity, step });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steps per minute and average force at a steady speed.
    fn at(speed: f32) -> (f32, f32) {
        let mut w = WalkSteps::default();
        let steps: Vec<_> = (0..3600).filter_map(|i| w.advance(Vec3::X * speed * i as f32 / 60.0, 1.0 / 60.0)).collect();
        (steps.len() as f32, steps.iter().map(|s| s.force).sum::<f32>() / steps.len().max(1) as f32)
    }

    #[test]
    fn pace_follows_speed_like_a_person() {
        let (slow, walk, run) = (at(0.7), at(1.4), at(4.0));
        assert!((75.0..95.0).contains(&slow.0) && (105.0..118.0).contains(&walk.0) && (160.0..180.0).contains(&run.0), "{slow:?} {walk:?} {run:?}");
        assert!(slow.1 < walk.1 && walk.1 < run.1);
        assert_eq!(at(0.0).0, 0.0);
    }

    #[test]
    fn teleports_are_silent_and_landings_are_not() {
        let mut w = WalkSteps::default();
        w.advance(Vec3::ZERO, 0.016);
        assert_eq!(w.advance(Vec3::X * 500.0, 0.016), None);
        w.grounded = false;
        assert_eq!(w.advance(Vec3::new(500.0, 3.0, 0.0), 0.016), None);
        w.grounded = true;
        assert!(w.advance(Vec3::new(500.0, 0.0, 0.0), 0.016).unwrap().force > 0.9);
    }
}
