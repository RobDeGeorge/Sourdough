use crate::{Footstep, NatureSound};
use bevy::prelude::*;
use nature_sound::{Motion, Step};

/// Footsteps for anything that moves: a step sounds each time it has gone one stride. Faster means longer
/// strides, a quicker pace and harder landings. Stairs, turning on the spot, jumping, landing and stopping
/// short are noticed too and sound different. For steps that match an animation exactly, write
/// [`Footstep`] messages instead.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(NatureSound = NatureSound::feet(), Transform)]
pub struct WalkSteps {
    /// What the walker wears and steps on. Pace and force are adjusted to the speed.
    pub step: Step,
    /// Length of a step at a normal walk, in metres.
    pub stride: f32,
    /// Set this to false while in the air. Taking off is heard, and coming down is louder after a longer fall.
    pub grounded: bool,
    /// Notice stairs, turns, jumps and sudden stops. Without it there are only plain steps and landings.
    pub moves: bool,
    now: Now,
}

/// What the walker is doing.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Now {
    last: Option<(Vec3, Vec3)>,
    speed: f32,
    /// Smoothed velocity over the ground.
    flow: Vec3,
    /// Since the last step: distance over the ground, height gained and seconds.
    gone: f32,
    climb: f32,
    since: f32,
    /// How far the body has turned over standing feet, in radians.
    twist: f32,
    /// Seconds until the next scuff may be heard.
    rest: f32,
    standing: bool,
    air: Option<Air>,
}

/// A jump or fall.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Air {
    time: f32,
    from: f32,
    top: f32,
    pushed: bool,
}

/// A normal walk, in metres per second.
const WALK: f32 = 1.4;
/// Anything moving faster than this was teleported.
const TELEPORT: f32 = 60.0;
/// Height of a stair, a little less than most.
const STAIR: f32 = 0.15;

impl Default for WalkSteps {
    fn default() -> Self {
        WalkSteps { step: Step::default(), stride: 0.75, grounded: true, moves: true, now: Now { standing: true, ..Now::default() } }
    }
}

impl WalkSteps {
    pub fn new(step: Step) -> Self {
        WalkSteps { step, ..Self::default() }
    }

    /// Smoothed speed over the ground, in metres per second.
    pub fn speed(&self) -> f32 {
        self.now.speed
    }

    /// Moves to `at`, facing `ahead`, and returns the step that is heard, if one is.
    fn advance(&mut self, at: Vec3, ahead: Vec3, dt: f32) -> Option<Step> {
        if dt <= 0.0 || !at.is_finite() || !ahead.is_finite() {
            return None;
        }
        let ahead = ahead.with_y(0.0).normalize_or_zero();
        let now = &mut self.now;
        let (last, faced) = now.last.replace((at, ahead))?;
        let (step, force) = (self.step, self.step.force);
        let v = (at - last) / dt;
        let flat = v.with_y(0.0);
        if v.length() > TELEPORT {
            *now = Now { last: now.last, standing: true, air: now.air.map(|a| Air { from: at.y, top: at.y, ..a }), ..Now::default() };
            return None;
        }
        let ease = 1.0 - (-dt / 0.12).exp();
        now.speed += (flat.length() - now.speed) * ease;
        now.since += dt;
        now.rest -= dt;
        let fast = now.speed / WALK;
        let stride = self.stride.max(0.05) * fast.powf(0.6).clamp(0.6, 2.5);
        let pace = 60.0 * now.speed / stride;

        if !self.grounded {
            let air = now.air.get_or_insert(Air { time: 0.0, from: last.y, top: last.y, pushed: false });
            air.time += dt;
            air.top = air.top.max(at.y);
            now.flow = flat;
            // going up means a jump, not a step off an edge
            if self.moves && !air.pushed && air.time - dt < 0.1 && v.y > 1.0 {
                air.pushed = true;
                return Some(Step { motion: Motion::Jump, pace, ..step });
            }
            return None;
        }
        if let Some(air) = now.air.take() {
            let fall = (air.top.max(air.from) - at.y).max(0.0);
            // many games lose the ground for a moment on bumps and slopes
            if air.time > 0.12 || fall > 0.15 {
                (now.gone, now.climb, now.since, now.twist) = (0.0, 0.0, 0.0, 0.0);
                now.standing = false;
                return Some(Step { motion: Motion::Land, force: (force * (0.9 + 0.65 * fall.sqrt())).min(1.0), pace, ..step });
            }
        }

        // stopping short or turning round while running: the soles skid
        let was = now.flow;
        now.flow += (flat - now.flow) * ease;
        if self.moves && was.length() > 2.5 && now.rest <= 0.0 && flat.dot(was.normalize_or_zero()) < was.length() * 0.3 {
            (now.rest, now.gone, now.since) = (0.7, 0.0, 0.0);
            return Some(Step { motion: Motion::Scuff, force: (force * 1.2).min(1.0), pace, ..step });
        }

        now.climb += at.y - last.y;
        if now.speed < 0.08 {
            // the other foot comes to rest beside the first
            let close = self.moves && !now.standing && now.gone > stride * 0.35;
            now.standing = true;
            (now.gone, now.climb) = (stride * 0.6, 0.0); // the first step comes soon after setting off
            now.twist += if faced == Vec3::ZERO || ahead == Vec3::ZERO { 0.0 } else { faced.cross(ahead).y.atan2(faced.dot(ahead)) };
            if close {
                now.since = 0.0;
                return Some(Step { force: force * 0.55, pace: 80.0, ..step });
            }
            // the feet follow once the body has turned far enough
            if self.moves && now.twist.abs() > 1.0 && now.since > 0.28 {
                (now.twist, now.since) = (0.0, 0.0);
                return Some(Step { motion: Motion::Turn, force: force * 0.8, pace: 100.0, ..step });
            }
            return None;
        }
        now.gone += flat.length() * dt;
        now.twist = 0.0;
        let brisk = if fast > 1.8 { 0.2 } else { 0.3 };
        let stair = self.moves && now.climb.abs() > STAIR && now.climb.abs() > now.gone * 0.3 && now.since > brisk;
        if !stair && now.gone < stride {
            return None;
        }
        let steep = stair || (self.moves && now.climb.abs() > now.gone * 0.3);
        let motion = if !steep { step.motion } else if now.climb > 0.0 { Motion::Up } else { Motion::Down };
        now.gone = if stair { 0.0 } else { (now.gone - stride).min(stride * 0.5) };
        let pace = if stair { (60.0 / now.since).clamp(80.0, 180.0) } else { pace };
        (now.climb, now.since, now.standing) = (0.0, 0.0, false);
        Some(Step { motion, pace, force: (force * fast.powf(0.3).clamp(0.6, 1.4)).min(1.0), ..step })
    }
}

pub(crate) fn walk(time: Res<Time>, mut walkers: Query<(Entity, &mut WalkSteps, &GlobalTransform)>, mut out: MessageWriter<Footstep>) {
    for (entity, mut w, t) in &mut walkers {
        if let Some(step) = w.bypass_change_detection().advance(t.translation(), *t.forward(), time.delta_secs()) {
            out.write(Footstep { entity, step });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    /// All steps on a path, given as place and direction faced at each time.
    fn go(w: &mut WalkSteps, sec: f32, path: impl Fn(f32) -> (Vec3, Vec3)) -> Vec<Step> {
        (0..(sec * 60.0) as usize).filter_map(|i| { let (at, ahead) = path(i as f32 * DT); w.advance(at, ahead, DT) }).collect()
    }
    /// Steps per minute and average force at a steady speed.
    fn at(speed: f32) -> (f32, f32) {
        let steps = go(&mut WalkSteps::default(), 60.0, |t| (Vec3::X * speed * t, Vec3::X));
        assert!(steps.iter().all(|s| s.motion == Motion::Walk));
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
    fn stairs_take_one_step_each() {
        // ten stairs 17 cm high and 28 cm deep, climbed at once each, or as a smooth ramp
        for smooth in [false, true] {
            for (sign, motion) in [(1.0, Motion::Up), (-1.0, Motion::Down)] {
                let steps = go(&mut WalkSteps::default(), 5.0, |t| {
                    let n = t * 0.6 / 0.28;
                    (Vec3::new(t * 0.6, sign * 0.17 * if smooth { n } else { n.floor() }, 0.0), Vec3::X)
                });
                let on = steps.iter().filter(|s| s.motion == motion).count();
                assert!((9..=12).contains(&on) && steps.len() - on <= 1, "{smooth} {motion:?}: {on} of {}", steps.len());
            }
        }
        // a slight slope is walked as usual
        assert!(go(&mut WalkSteps::default(), 10.0, |t| (Vec3::new(t * 1.4, t * 0.15, 0.0), Vec3::X)).iter().all(|s| s.motion == Motion::Walk));
    }

    #[test]
    fn turning_on_the_spot_moves_the_feet() {
        let turn = |rate: f32, sec| go(&mut WalkSteps::default(), sec, move |t| (Vec3::ZERO, Quat::from_rotation_y(t * rate) * Vec3::X));
        let round = turn(std::f32::consts::TAU / 4.0, 4.0);
        assert!((4..=7).contains(&round.len()) && round.iter().all(|s| s.motion == Motion::Turn), "{}", round.len());
        // glancing left and right does not
        assert!(go(&mut WalkSteps::default(), 5.0, |t| (Vec3::ZERO, Quat::from_rotation_y((t * 3.0).sin() * 0.6) * Vec3::X)).is_empty());
    }

    #[test]
    fn stopping_is_heard_once() {
        let stop = |speed: f32| go(&mut WalkSteps::default(), 4.0, move |t| (Vec3::X * speed * t.min(2.13), Vec3::X)).into_iter().rev().take(2).map(|s| s.motion).collect::<Vec<_>>();
        assert_eq!(stop(1.4), [Motion::Walk, Motion::Walk]);
        assert!(stop(4.5).contains(&Motion::Scuff));
        let back = go(&mut WalkSteps::default(), 4.0, |t| (Vec3::X * 4.5 * (2.0 - (t - 2.0).abs()), Vec3::X));
        assert_eq!(back.iter().filter(|s| s.motion == Motion::Scuff).count(), 1);
    }

    #[test]
    fn jumps_and_falls() {
        // up at 3.6 m/s from the ground at 0, landing `down` metres lower
        let jump = |up: f32, down: f32, dt: f32| {
            let mut w = WalkSteps::default();
            let mut heard = vec![];
            for i in 0..(3.0 / dt) as usize {
                let t = i as f32 * dt - 0.5;
                let y = if t < 0.0 { 0.0 } else { (up * t - 4.9 * t * t).max(-down) };
                w.grounded = t < 0.0 || y <= -down;
                heard.extend(w.advance(Vec3::Y * y, Vec3::X, dt));
            }
            heard
        };
        let (hop, fall, drop) = (jump(3.6, 0.0, DT), jump(0.0, 2.0, DT), jump(0.0, 0.5, DT));
        assert_eq!(hop.iter().map(|s| s.motion).collect::<Vec<_>>(), [Motion::Jump, Motion::Land]);
        assert_eq!(jump(3.6, 0.0, 0.125).len(), 2); // even at 8 frames a second
        assert_eq!(fall.iter().map(|s| s.motion).collect::<Vec<_>>(), [Motion::Land]);
        assert!(fall[0].force > drop[0].force);
        // losing the ground for one frame is not a jump
        let mut w = WalkSteps::default();
        for i in 0..60 {
            w.grounded = i % 7 != 0;
            assert_eq!(w.advance(Vec3::ZERO, Vec3::X, DT), None);
        }
    }

    #[test]
    fn teleports_are_silent() {
        let mut w = WalkSteps::default();
        w.advance(Vec3::ZERO, Vec3::X, DT);
        assert_eq!(w.advance(Vec3::X * 500.0, Vec3::X, DT), None);
        assert_eq!(w.advance(Vec3::new(500.0, 90.0, 0.0), Vec3::X, DT), None);
        assert_eq!(w.advance(Vec3::new(500.0, 90.0, 0.0), Vec3::X, DT), None);
    }

    #[test]
    fn plain_steps_only_when_asked() {
        let mut w = WalkSteps { moves: false, ..default() };
        let steps = go(&mut w, 6.0, |t| (Vec3::new(t.min(4.0) * 3.0, t.min(4.0) * 2.0, 0.0), Quat::from_rotation_y(t * 2.0) * Vec3::X));
        assert!(steps.len() > 8 && steps.iter().all(|s| s.motion == Motion::Walk));
    }
}
