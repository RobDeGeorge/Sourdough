//! What one wears hangs on the back as a whole and not on one bone of it (note 185): at a run the chest turns to and fro against the
//! hips by 20 degrees, and the far end of a rifle went 13 cm each way with it. Here chest and hips are made calm for what hangs on
//! them, and what the body pushes aside stays there for a while instead of being struck at every step. The body itself is not touched.

use bevy::prelude::*;

use super::holds::{Held, Near, Trunk};

/// The middle of the back, from the eye of whoever stands upright.
const BACK: Vec3 = Vec3::new(0.0, -0.45, 0.08);
/// Seconds after which a bend of the back counts as how one holds oneself, and no longer as part of a stride.
const HELD: f32 = 0.6;
/// The same for the thigh, which goes three times as far at every step; and its joint at the hip, from the eye.
const LEG_HELD: f32 = 0.8;
const JOINT: Vec3 = Vec3::new(0.10, -0.72, 0.03);
/// Further than this from where it belongs nothing stays behind, in metres and radians. It goes softly towards it: a hard end let
/// every jolt through.
const FAR: [f32; 2] = [0.04, 0.07];
/// Seconds after which what was pushed aside comes back; and it begins to only when nothing has pushed for longer than two strides, or
/// the leg strikes it anew at every step.
const BACK_AGAIN: f32 = 3.0;
const STAYS: f32 = 0.9;
/// It gives way softly, but is never further in than this, in metres.
const GIVES: f32 = 0.005;
/// A pouch: how quickly it swings, radians a second, how soon that dies down, and how far it goes, radians.
const SWINGS: (f32, f32, f32) = (9.0, 0.6, 0.20);
/// No push on it is harder than this, radians a second each second: a start sideways or a leap of the hips moves it and does not fling it
/// from one end to the other.
const PUSHED: f32 = 40.0;

/// How soon things follow, as 1 over seconds: from place to place, and round. And how much pouches swing. From feel.json.
#[derive(Clone, Copy, Debug)]
pub struct Follows {
    pub at: f32,
    pub turn: f32,
    pub swing: f32,
}

impl Default for Follows {
    fn default() -> Self {
        Self { at: 45.0, turn: 30.0, swing: 1.0 }
    }
}

/// Something that goes after something else, just as quickly at every picture rate; where that goes on evenly it does not stay behind.
#[derive(Clone, Copy, Debug)]
struct After {
    at: Vec3,
    pace: Vec3,
    turn: Quat,
    spin: Vec3,
    /// Where the other was.
    was: (Vec3, Quat),
}

fn round(from: Quat, to: Quat) -> Vec3 {
    let by = (to * from.inverse()).normalize();
    (if by.w < 0.0 { -by } else { by }).to_scaled_axis()
}

/// How far it is off and how quickly that changes, so much later.
fn settle(off: Vec3, pace: Vec3, quick: f32, dt: f32) -> (Vec3, Vec3) {
    let (k, j) = ((-quick * dt).exp(), pace + off * quick);
    ((off + j * dt) * k, (pace - j * quick * dt) * k)
}

/// From `was` towards where it is clear.
fn gives(was: Vec3, clear: Vec3, dt: f32) -> Vec3 {
    let (quick, far, _) = GOES.with(|g| g.get());
    clear + ((was - clear) * (-quick * dt).exp()).clamp_length_max(far)
}

fn soft(by: Vec3, far: f32) -> Vec3 {
    by / (1.0 + by.length_squared() / (far * far)).sqrt()
}

impl After {
    fn new((at, turn): (Vec3, Quat)) -> Self {
        Self { at, pace: Vec3::ZERO, turn, spin: Vec3::ZERO, was: (at, turn) }
    }

    fn step(&mut self, to: (Vec3, Quat), how: Follows, dt: f32) -> (Vec3, Quat) {
        let (goes, turns) = ((to.0 - self.was.0) / dt, round(self.was.1, to.1) / dt);
        let (off, pace) = settle(self.at - self.was.0, self.pace - goes, how.at, dt);
        let (aside, spin) = settle(round(self.was.1, self.turn), self.spin - turns, how.turn, dt);
        (self.at, self.pace, self.spin) = (to.0 + off, goes + pace, turns + spin);
        self.turn = (Quat::from_scaled_axis(aside) * to.1).normalize();
        self.was = to;
        (to.0 + soft(off, FAR[0]), (Quat::from_scaled_axis(soft(aside, FAR[1])) * to.1).normalize())
    }
}

/// One thing that hangs there: how far it has been pushed aside, as its bone sees it, and for how long nothing has pushed it.
type Pushed = (&'static str, Vec3, f32);

// TRIAL: how quickly it gives way, how far in it may be meanwhile, and how long it stays out.
thread_local! {
    pub static GOES: std::cell::Cell<(f32, f32, f32)> = const { std::cell::Cell::new((40.0, GIVES, STAYS)) };
}

// TRIAL: how much of the thigh's swing it goes along with, and how softly, in seconds.
thread_local! {
    pub static SHARE: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.02)) };
}

#[derive(Default, Debug)]
pub struct Calm {
    back: Option<After>,
    hips: Option<After>,
    /// How the chest stands on the hips, apart from the strides.
    bent: (Vec3, Quat),
    /// And the thigh.
    leg: Quat,
    /// TRIAL: the thigh itself, smoothed twice.
    stride: [Quat; 2],
    pushed: Vec<Pushed>,
    /// Where the lower end of a pouch is from straight down, and how quickly that changes.
    swing: (Vec3, Vec3),
}

impl Calm {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Chest and hips for what hangs on them. `trunk` as it is, from the eye, but not turned with it.
    pub fn step(&mut self, trunk: &Trunk, how: Follows, dt: f32) -> Trunk {
        let middle = |(at, turn): (Vec3, Quat)| (at + turn * BACK, turn);
        let (chest, hips) = (middle(trunk.chest), middle(trunk.hips));
        // After a leap to somewhere else nothing goes on as it was.
        if self.hips.is_some_and(|h| h.was.0.distance(hips.0) > 0.25) {
            self.forget();
        }
        if dt <= 1e-5 && self.back.is_some() {
            let (back, hips) = (self.back.unwrap(), self.hips.unwrap());
            return Self::made(trunk, (back.at, back.turn), (hips.at, hips.turn), self.leg);
        }
        let dt = dt.max(1e-4);
        let bend = (hips.1.inverse() * (chest.0 - hips.0), (hips.1.inverse() * chest.1).normalize());
        let leg = (hips.1.inverse() * trunk.thigh.1).normalize();
        if self.back.is_none() {
            (self.bent, self.leg) = (bend, leg);
            self.stride = [leg; 2];
        }
        self.leg = self.leg.slerp(leg, 1.0 - (-dt / LEG_HELD).exp());
        let (share, slow) = SHARE.with(|s| s.get());
        let quick = 1.0 - (-dt / slow.max(1e-4)).exp();
        self.stride[0] = self.stride[0].slerp(leg, quick);
        self.stride[1] = self.stride[1].slerp(self.stride[0], quick);
        let carried = self.leg.slerp(self.stride[1], share);
        let much = 1.0 - (-dt / HELD).exp();
        self.bent = (self.bent.0.lerp(bend.0, much), self.bent.1.slerp(bend.1, much));
        // Half by the chest, half by the hips with the chest as it stands on them on the whole: what the two turn against each other at
        // every step is gone, and whoever bends down takes it all along.
        let back = (chest.0.lerp(hips.0 + hips.1 * self.bent.0, 0.5), chest.1.slerp((hips.1 * self.bent.1).normalize(), 0.5));
        let old = self.hips.map_or(Vec3::ZERO, |h| h.pace);
        let back = self.back.get_or_insert_with(|| After::new(back)).step(back, how, dt);
        let after = self.hips.get_or_insert_with(|| After::new(hips));
        let hips = after.step(hips, how, dt);
        let push = soft((after.pace - old).with_y(0.0) / 0.12, PUSHED * dt.min(0.05)) * how.swing;
        self.swings(push, dt);
        Self::made(trunk, back, hips, carried)
    }

    /// What is strapped to the thigh hangs from the belt: it goes with the hips, and with the thigh only as that is held on the whole.
    fn made(trunk: &Trunk, back: (Vec3, Quat), hips: (Vec3, Quat), leg: Quat) -> Trunk {
        let put = |(at, turn): (Vec3, Quat)| (at - turn * BACK, turn);
        // Where the joint is as it is drawn, against the hips as they are drawn: so it is right in every posture.
        let joint = |(at, turn): (Vec3, Quat)| at + turn * JOINT;
        let off = trunk.hips.1.inverse() * (joint(trunk.thigh) - joint(trunk.hips));
        let (hips, turn) = (put(hips), (hips.1 * leg).normalize());
        let thigh = (joint(hips) + hips.1 * off - turn * JOINT, turn);
        Trunk { chest: put(back), hips, thigh }
    }

    fn swings(&mut self, push: Vec3, dt: f32) {
        let (quick, dies, _) = SWINGS;
        let many = (dt * 240.0).ceil().clamp(1.0, 24.0);
        let dt = (dt / many).min(0.01);
        for _ in 0..many as usize {
            let (at, pace) = &mut self.swing;
            *pace += -push / many - (*at * quick * quick + *pace * 2.0 * dies * quick) * dt;
            *at += *pace * dt;
        }
    }

    /// How a pouch is turned from hanging straight.
    pub fn swung(&self) -> Quat {
        Quat::from_scaled_axis(soft(self.swing.0, SWINGS.2).cross(Vec3::Y))
    }

    pub fn aside(&self, name: &str) -> Vec3 {
        self.pushed.iter().find(|p| p.0 == name).map_or(Vec3::ZERO, |p| p.1)
    }

    /// The body as it is now, and what hangs on it at `home`, both as `near` sees them; `turn` is how its bone is turned there. It goes
    /// aside as far as it has to, and comes back slowly.
    pub fn push(&mut self, name: &'static str, it: &Held, home: super::swing::Pose, turn: Quat, near: Near, dt: f32) {
        let was = turn * self.aside(name);
        let free = self.pushed.iter().find(|p| p.0 == name).map_or(0.0, |p| p.2);
        let less = if free > GOES.with(|g| g.get()).2 { was * (-dt / BACK_AGAIN).exp() } else { was };
        let to = |by| it.pushed_on(by, home, near);
        let more = to(was);
        let (now, free) = if more != was {
            (gives(was, more, dt), 0.0)
        } else if less == was || to(less) == less {
            (less, free + dt)
        } else {
            (was, free)
        };
        let now = turn.inverse() * now;
        match self.pushed.iter_mut().find(|p| p.0 == name) {
            Some(p) => (p.1, p.2) = (now, free),
            None => self.pushed.push((name, now, free)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trunk(chest: f32, hips: f32, up: f32) -> Trunk {
        let bone = |yaw: f32| (Vec3::Y * up, Quat::from_rotation_y(yaw));
        Trunk { chest: bone(chest), hips: bone(hips), thigh: bone(hips) }
    }

    /// Chest and hips turn against each other three times in two seconds, by ten degrees each way. The same at every picture rate.
    #[test]
    fn a_stride_does_not_turn_the_back_and_a_bend_does() {
        let mut ends = vec![];
        for rate in [60.0, 144.0, 240.0] {
            let (mut calm, mut most, mut end) = (Calm::default(), 0.0f32, Vec3::ZERO);
            for i in 0..(rate * 3.0) as usize {
                let a = (i as f32 / rate * std::f32::consts::TAU * 1.5).sin() * 0.17;
                let got = calm.step(&trunk(a, -a, 0.0), Follows::default(), 1.0 / rate);
                end = got.chest.1 * Vec3::X;
                if i as f32 > rate {
                    most = most.max(got.chest.1.angle_between(Quat::IDENTITY));
                }
            }
            assert!(most < 0.06, "{rate}: turns {most}");
            ends.push(end);
            for _ in 0..(rate * 2.0) as usize {
                end = calm.step(&trunk(0.6, 0.0, 0.0), Follows::default(), 1.0 / rate).chest.1 * Vec3::X;
            }
            assert!(end.distance(Quat::from_rotation_y(0.6) * Vec3::X) < 0.01, "{rate}: a bend is not followed");
        }
        assert!(ends.iter().all(|e| e.distance(ends[0]) < 0.01), "{ends:?}");
    }

    #[test]
    fn it_gives_way_softly_but_never_lies_deep() {
        for rate in [60.0, 144.0, 240.0] {
            let (mut at, mut body) = (0.0f32, 0.0f32);
            for _ in 0..(rate * 0.05) as usize {
                body += 1.5 / rate;
                at = gives(Vec3::X * at, Vec3::X * body, 1.0 / rate).x;
                assert!((0.0..=GIVES + 1e-5).contains(&(body - at)), "{rate}: {} in", body - at);
            }
            let end = (0..rate as usize).fold(at, |at, _| gives(Vec3::X * at, Vec3::X * body, 1.0 / rate).x);
            assert!((end - body).abs() < 1e-4);
        }
    }

    /// A thigh swings 45 degrees each way at a run, and comes up for good in a slide.
    #[test]
    fn what_is_on_the_thigh_hangs_from_the_belt() {
        for rate in [60.0, 240.0] {
            let (mut calm, mut most) = (Calm::default(), 0.0f32);
            let mut goes = |calm: &mut Calm, leg: f32| {
                let by = Quat::from_rotation_x(leg);
                let all = Trunk { thigh: (JOINT - by * JOINT, by), ..trunk(0.0, 0.0, 0.0) };
                let got = calm.step(&all, Follows::default(), 1.0 / rate).thigh;
                assert!((got.0 + got.1 * JOINT).distance(JOINT) < 0.001, "it leaves the hip");
                got.1.angle_between(Quat::IDENTITY)
            };
            for i in 0..(rate * 4.0) as usize {
                let turned = goes(&mut calm, (i as f32 / rate * std::f32::consts::TAU * 1.4).sin() * 0.78);
                most = most.max(if i as f32 > rate * 2.0 { turned } else { 0.0 });
            }
            assert!(most < 0.15, "{rate}: swings {most}");
            let held = (0..(rate * 4.0) as usize).map(|_| goes(&mut calm, 1.2)).last().unwrap();
            assert!((held - 1.2).abs() < 0.02, "{rate}: does not follow, {held}");
        }
    }

    #[test]
    fn going_on_evenly_it_does_not_stay_behind() {
        let mut calm = Calm::default();
        let mut last = (0.0, 0.0);
        for i in 0..240 {
            let at = i as f32 / 120.0 * 0.5;
            last = (at, calm.step(&trunk(0.0, 0.0, at), Follows::default(), 1.0 / 120.0).chest.0.y);
        }
        assert!((last.0 - last.1).abs() < 0.001, "{last:?}");
    }

    /// The hips leap 24 cm within one picture, which is just not forgotten, and later start sideways at 1.5 m/s.
    #[test]
    fn nothing_flings_a_pouch_to_and_fro() {
        for rate in [60.0, 240.0] {
            let (mut calm, mut at, mut most, mut ends) = (Calm::default(), 0.0f32, 0.0f32, vec![]);
            for i in 0..(rate * 4.0) as usize {
                let t = i as f32 / rate;
                at += if i == rate as usize { 0.24 } else if (2.0..3.0).contains(&t) { 1.5 / rate } else { 0.0 };
                let moved = |(p, turn): (Vec3, Quat)| (p + Vec3::X * at, turn);
                let plain = trunk(0.0, 0.0, 0.0);
                let all = Trunk { chest: moved(plain.chest), hips: moved(plain.hips), thigh: moved(plain.thigh) };
                calm.step(&all, Follows::default(), 1.0 / rate);
                most = most.max(calm.swing.0.length());
                ends.push(calm.swing.0.x);
            }
            assert!((0.02..0.45).contains(&most), "{rate}: {most}");
            // To one side, back past the middle and at rest: it does not clap.
            let turns = ends[rate as usize..(rate * 2.0) as usize].windows(2).filter(|w| w[0] * w[1] < 0.0 && w[0].abs().max(w[1].abs()) > 0.002).count();
            assert!(turns <= 2, "{rate}: through the middle {turns} times");
        }
    }

    #[test]
    fn a_pouch_comes_to_rest_at_every_picture_rate() {
        for rate in [30.0, 60.0, 240.0] {
            let mut calm = Calm::default();
            calm.swings(Vec3::X * 2.0, 1.0 / rate);
            let mut most = 0.0f32;
            for i in 0..(rate * 3.0) as usize {
                calm.swings(Vec3::ZERO, 1.0 / rate);
                most = most.max(calm.swing.0.length());
                assert!((i as f32) < rate * 2.0 || calm.swing.0.length() < 0.003, "{rate}: still swings");
            }
            assert!((0.06..0.20).contains(&most), "{rate}: {most}");
        }
    }
}
