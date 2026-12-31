//! How somebody bears themselves who only stands or sits there: they breathe so that one sees it, they look with the eyes first,
//! then with the head and last with the chest, and none of it begins or ends with a jerk. Arithmetic only; `islanders.rs` asks.
//! The soft following is the critically damped spring of D. Holden, "Spring-It-On: The Game Developer's Spring-Roll-Call", 2021.

use bevy::prelude::*;
use std::f32::consts::PI;

use super::gait::{smooth, wrap};
use super::pseudo_rand;

/// So far to the side, and up or down, the eyes go alone before the head comes along.
const EYES_ALONE: Vec2 = Vec2::new(0.10, 0.07);
/// How quickly the chest comes after the head, and how far behind it may be: a neck turns only so far.
const CHEST: f32 = 4.0;
const BEHIND: f32 = 0.50;
/// Parts of a breath: in, and out. The rest is a pause.
const IN: f32 = 0.38;
const OUT: f32 = 0.44;

/// One step of a soft following: `way` is what is still missing. Right however long the step is, and never too far.
fn follow(at: &mut f32, speed: &mut f32, way: f32, quick: f32, dt: f32) {
    let push = *speed - way * quick;
    let left = (-quick * dt).exp();
    *at += (push * dt - way) * left + way;
    *speed = (*speed - push * quick * dt) * left;
}

pub struct Bearing {
    /// How fast the head turns, left and up.
    turns: Vec2,
    /// Which way the chest looks, and how fast it turns.
    chest: Option<f32>,
    chest_turns: f32,
    /// How far through this breath, which one it is, and whose.
    breath: f32,
    breaths: u32,
    whose: u32,
    /// Seconds that one takes on average: sixteen and more a minute for the old, fourteen for others.
    takes: f32,
}

impl Bearing {
    pub fn of(whose: usize, old: bool) -> Self {
        let whose = whose as u32;
        Self { turns: Vec2::ZERO, chest: None, chest_turns: 0.0, breath: pseudo_rand(whose * 71 + 5), breaths: 0, whose, takes: if old { 3.6 } else { 4.3 } }
    }

    /// The head on its way: `way` is what is missing to where they want to look. The eyes make good what it leaves.
    pub fn looks(&mut self, look: &mut Vec2, way: Vec2, quick: f32, dt: f32) {
        let way = way - way.clamp(-EYES_ALONE, EYES_ALONE);
        follow(&mut look.x, &mut self.turns.x, way.x, quick, dt);
        follow(&mut look.y, &mut self.turns.y, way.y, quick, dt);
    }

    /// Which way the chest looks of somebody whose head looks to `yaw`.
    pub fn chest(&mut self, yaw: f32, dt: f32) -> f32 {
        let mut chest = self.chest.unwrap_or(yaw);
        let rest = wrap(yaw - chest);
        follow(&mut chest, &mut self.chest_turns, rest, CHEST, dt);
        chest = yaw - wrap(yaw - chest).clamp(-BEHIND, BEHIND);
        self.chest = Some(chest);
        chest
    }

    /// How full of air they are: 0 after breathing out, about 1 after breathing in. No two breaths are quite alike, and now and then
    /// one is a deep one.
    pub fn breathes(&mut self, dt: f32) -> f32 {
        let chance = |k: u32| pseudo_rand(self.breaths.wrapping_mul(17).wrapping_add(self.whose * 1009 + k));
        let sighs = chance(2) < 0.06;
        // A deep breath takes its time.
        let (long, deep) = (self.takes * (0.86 + 0.28 * chance(1)) * if sighs { 1.4 } else { 1.0 }, if sighs { 1.5 } else { 0.8 + 0.35 * chance(3) });
        self.breath += dt / long;
        if self.breath >= 1.0 {
            (self.breath, self.breaths) = (self.breath.fract(), self.breaths.wrapping_add(1));
            // At the turn all of them are empty, so another depth is no jump.
            return 0.0;
        }
        let t = self.breath;
        deep * if t < IN { 0.5 - 0.5 * (t / IN * PI).cos() } else { 1.0 - smooth(0.0, 1.0, (t - IN) / OUT) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_and_chest_set_off_softly_and_come_to_rest_without_going_too_far() {
        for rate in [30.0, 60.0, 144.0] {
            let (mut b, mut look, dt) = (Bearing::of(0, false), Vec2::ZERO, 1.0 / rate);
            b.chest(0.0, dt);
            let (want, mut fastest, mut begun, mut half) = (Vec2::new(1.2, -0.3), 0.0f32, 0.0, [None, None]);
            for i in 0..(4.0 * rate) as usize {
                let was = look.x;
                let rest = want - look;
                b.looks(&mut look, rest, 6.5, dt);
                let chest = b.chest(look.x, dt);
                let speed = (look.x - was) / dt;
                if i == 0 {
                    begun = speed;
                }
                fastest = fastest.max(speed);
                assert!(speed > -0.01 && look.x <= want.x && chest <= look.x + 1e-3 && look.x - chest <= BEHIND + 1e-4, "at {i}: head {look}, chest {chest}");
                for (half, at) in half.iter_mut().zip([look.x, chest]) {
                    if at > 0.6 && half.is_none() {
                        *half = Some(i as f32 * dt);
                    }
                }
            }
            assert!(begun < fastest * 0.6, "it starts with {begun} of {fastest}");
            // The eyes make good the last six degrees.
            assert!((want.x - look.x - EYES_ALONE.x).abs() < 0.01 && (look.y - want.y - EYES_ALONE.y).abs() < 0.01, "{look}");
            let [head, chest] = half.map(|h| h.unwrap());
            assert!((0.15..0.6).contains(&(chest - head)) && head < 0.45, "head after {head}, chest after {chest}");
        }
    }

    #[test]
    fn a_small_glance_is_for_the_eyes_alone() {
        let (mut b, mut look) = (Bearing::of(1, false), Vec2::ZERO);
        (0..120).for_each(|_| {
            let rest = Vec2::new(0.08, -0.05) - look;
            b.looks(&mut look, rest, 6.5, 1.0 / 60.0);
        });
        assert_eq!(look, Vec2::ZERO);
    }

    #[test]
    fn whoever_turns_right_round_does_not_unwind() {
        let mut b = Bearing::of(1, false);
        b.chest(3.0, 0.01);
        // The head goes on over the back of the circle.
        let chest = (0..300).map(|_| b.chest(-3.0, 1.0 / 60.0)).fold(0.0f32, |far, c| far.max(wrap(c - PI).abs()));
        assert!(chest < 0.2, "the chest went the long way round: {chest}");
    }

    #[test]
    fn breath_comes_and_goes_softly_and_as_often_as_it_should() {
        for (old, few, many) in [(false, 12, 16), (true, 15, 19)] {
            let mut b = Bearing::of(2, old);
            let (mut was, mut most) = (b.breathes(0.0), 0.0f32);
            for _ in 0..60 * 60 * 5 {
                let now = b.breathes(1.0 / 60.0);
                assert!((0.0..=1.5).contains(&now) && (now - was).abs() < 0.03, "from {was} to {now}");
                (was, most) = (now, most.max(now));
            }
            assert!((few * 5..=many * 5).contains(&b.breaths) && most > 1.0, "{} in five minutes, {most}", b.breaths);
        }
    }
}
