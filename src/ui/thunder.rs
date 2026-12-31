//! Thunder (note 133). All of a flash cracks at one and the same moment; what is heard is how far off each piece of it was. So nothing
//! here is a recording or a guess at one: every piece of `crate::bolt` is heard after its own way at the speed of sound, weaker and
//! duller the longer that was. Near by it is all there at once, a crack; from far off it comes piece after piece, and rolls.

use bevy::math::Vec3;
use nature_sound::{Control, Guest, Place, SoundId};

use super::nature::loud;
use crate::bolt::{Piece, SOUND, bolt, in_cloud};

/// Seconds in one step of how loud it is.
const STEP: f32 = 0.004;
/// Beyond so many metres it is only seen: the warm air near the ground bends it up and away.
const FAR: [f32; 2] = [9_000.0, 16_000.0];
/// Decibels the air takes in a kilometre, of the low, middle and high notes.
const AIR: [f32; 3] = [0.6, 5.0, 30.0];
/// Of all its strength, what is low, middle and high to begin with.
const HAS: [f32; 3] = [0.62, 0.42, 0.30];
/// Seconds in which hills and clouds give back what they have of it.
const ROLLS: [f32; 3] = [1.9, 1.2, 0.35];
const GIVE_BACK: f32 = 0.16;
/// More than this many at once are one noise.
const MOST: usize = 3;
const LEVEL: f32 = 3.2;

/// All that is heard of a flash whose ends are so far from the ear.
fn flash(seed: u32, top: Vec3, foot: Vec3) -> Vec<Piece> {
    let mut all = bolt(seed, top, foot);
    all.extend(in_cloud(seed, top));
    all
}

/// How loud it is heard when, in three pitches.
pub struct Roll {
    /// Seconds from the flash until the first of it.
    pub begins: f32,
    steps: Vec<[f32; 3]>,
}

impl Roll {
    /// The pieces as seen from the ear, which is at nought.
    pub fn of(pieces: &[Piece], seed: u32) -> Option<Self> {
        let near = pieces.iter().map(|p| p.from.length().min(p.to.length())).fold(f32::MAX, f32::min);
        if !near.is_finite() || near > FAR[1] {
            return None;
        }
        let far = pieces.iter().map(|p| p.from.length().max(p.to.length())).fold(0.0, f32::max).min(FAR[1] * 1.3);
        let whole = 1.0 - ((near - FAR[0]) / (FAR[1] - FAR[0])).clamp(0.0, 1.0);
        let begins = near / SOUND;
        // Real thunder is far louder than a loudspeaker: one from a kilometre off drowns the rain. So here it loses less on its way.
        let carries = (near / 100.0).max(1.0).powf(0.38);
        // The further it came, the more hills and layers of air it met on the way: more of it is echo, and that lasts longer.
        let rolls = ROLLS.map(|r| r * (1.0 + near / 2500.0).min(3.0));
        let give = GIVE_BACK * (1.0 + near / 1200.0).min(4.0);
        let count = (((far - near) / SOUND + rolls[0] * 3.0) / STEP) as usize + 2;
        let mut heard = vec![[0.0f32; 3]; count];
        let mut dice = seed | 1;
        let mut roll = move || {
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            (dice >> 8) as f32 / 16_777_216.0
        };
        for p in pieces {
            // Some stretches crack harder than others.
            let hard = p.strong * p.strong * (0.25 + 1.5 * roll() * roll());
            let long = p.from.distance(p.to);
            let parts = (long / 1.2).ceil().clamp(1.0, 64.0);
            for i in 0..parts as usize {
                let off = p.from.lerp(p.to, (i as f32 + 0.5) / parts).length().max(8.0);
                let Some(at) = heard.get_mut(((off - near).max(0.0) / SOUND / STEP) as usize) else { continue };
                let energy = hard * long / parts / (off * off);
                for band in 0..3 {
                    at[band] += energy * HAS[band] * HAS[band] * 10f32.powf(-AIR[band] * off / 10_000.0);
                }
            }
        }
        // What comes back is late, and comes in swells.
        let (mut back, mut swell, mut to, mut left) = ([0.0f32; 3], 1.0f32, 1.0f32, 0u32);
        let steps = heard
            .iter()
            .map(|new| {
                if left == 0 {
                    (to, left) = (0.3 + 1.5 * roll(), (0.12 / STEP + roll() * 0.4 / STEP) as u32);
                }
                left -= 1;
                swell += (to - swell) * STEP / 0.12;
                std::array::from_fn(|b| {
                    let loud = ((new[b] + back[b] * swell) / STEP).sqrt() * whole * carries;
                    back[b] = back[b] * (-STEP * 6.0 / rolls[b]).exp() + new[b] * give * STEP * 6.0 / rolls[b];
                    // Right beside it ears would hurt: louder than loud it only grows slowly.
                    loud / (1.0 + loud * 0.55)
                })
            })
            .collect();
        Some(Self { begins, steps })
    }

    fn lasts(&self) -> f32 {
        self.begins + self.steps.len() as f32 * STEP
    }
}

/// Noise with one pole at either end, twice.
#[derive(Clone, Copy, Default)]
struct Band([f32; 4]);

impl Band {
    fn next(&mut self, x: f32, low: f32, high: f32) -> f32 {
        let s = &mut self.0;
        s[0] += (x - s[0]) * high;
        s[1] += (s[0] - s[1]) * high;
        s[2] += (s[1] - s[2]) * low;
        s[3] += (s[1] - s[2] - s[3]) * low;
        s[1] - s[2] - s[3]
    }
}

/// From and to in Hz, and what brings the noise that is left to one and the same strength.
const BANDS: [(f32, f32); 3] = [(28.0, 110.0), (110.0, 650.0), (650.0, 6500.0)];

struct Thunder {
    rate: f32,
    roll: Roll,
    /// Samples since the flash.
    at: usize,
    dice: u32,
    sides: [[Band; 3]; 2],
    poles: [(f32, f32); 3],
    evens: [f32; 3],
}

impl Thunder {
    fn new(rate: f32, seed: u32, roll: Roll) -> Self {
        let pole = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / rate).exp();
        let poles = BANDS.map(|(low, high)| (pole(low), pole(high)));
        let mut it = Self { rate, roll, at: 0, dice: seed | 1, sides: Default::default(), poles, evens: [1.0; 3] };
        // Measured, not reckoned: how strong this noise is in each of them.
        for band in 0..3 {
            let mut trial = Band::default();
            let mut sum = 0.0;
            for n in 0..24_000 {
                let v = trial.next(it.noise(), poles[band].0, poles[band].1);
                sum += if n >= 8_000 { v * v } else { 0.0 };
            }
            it.evens[band] = 1.0 / (sum / 16_000.0).sqrt().max(1e-6);
        }
        it
    }

    fn noise(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / 8_388_608.0 - 1.0
    }
}

impl Guest for Thunder {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            let t = (self.at as f32 / self.rate - self.roll.begins) / STEP;
            self.at += 1;
            if t < 0.0 {
                continue;
            }
            let (n, part) = (t as usize, t.fract());
            let Some(now) = self.roll.steps.get(n).copied() else { continue };
            let next = self.roll.steps.get(n + 1).copied().unwrap_or_default();
            // Low notes are the same for both ears, high ones are not.
            let both = self.noise();
            for (side, out) in [l, r].into_iter().enumerate() {
                let own = self.noise();
                for band in 0..3 {
                    let x = if band == 0 { both } else { 0.6 * both + 0.8 * own };
                    let (low, high) = self.poles[band];
                    let v = self.sides[side][band].next(x, low, high) * self.evens[band];
                    *out += v * (now[band] + (next[band] - now[band]) * part);
                }
            }
        }
    }

    fn quiet(&self) -> bool {
        self.at as f32 / self.rate > self.roll.lasts()
    }

    fn skipped(&mut self, samples: usize) {
        self.at += samples;
    }

    fn costs(&self) -> f32 {
        if (self.at as f32) < self.roll.begins * self.rate { 0.1 } else { 1.0 }
    }

    /// Nothing else is as large.
    fn matters(&self) -> f32 {
        9.0
    }
}

/// All that still rolls, each with the time at which it is over.
#[derive(Default)]
pub struct Storm(Vec<(SoundId, f64)>);

impl Storm {
    /// `top` and `foot` in metres from the ear. `now` in seconds, `indoors` 0 to 1.
    pub fn strikes(&mut self, engine: &mut Control, rate: f32, seed: u32, top: Vec3, foot: Vec3, times: f32, indoors: f32, now: f64) {
        self.over(engine, now);
        if !(top.is_finite() && foot.is_finite() && times.is_finite()) {
            return;
        }
        let Some(roll) = Roll::of(&flash(seed, top, foot), seed) else { return };
        if self.0.len() >= MOST {
            engine.stop(self.0.remove(0).0);
        }
        let until = now + roll.lasts() as f64 + 0.5;
        // It is as loud as its own way makes it: the place says only from where, and wide.
        let from = top.lerp(foot, 0.6).normalize_or(Vec3::Y) * 10.0;
        let place = Place::at(from.to_array()).reach(1e4).size(6.0).volume(loud(LEVEL * times.max(0.0))).blocked(0.75 * indoors);
        if let Ok(id) = engine.guest(Box::new(Thunder::new(rate, seed, roll)), place) {
            self.0.push((id, until));
        }
    }

    /// Lets go of what is over.
    pub fn over(&mut self, engine: &mut Control, now: f64) {
        self.0.retain(|(id, until)| {
            let goes_on = *until > now;
            if !goes_on {
                engine.stop(*id);
            }
            goes_on
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// A flash whose foot is so far off, from a cloud 900 m up: what is heard of it, and when it began.
    fn heard(off: f32, seed: u32) -> (f32, Vec<f32>) {
        let roll = Roll::of(&flash(seed, Vec3::new(off + 80.0, 900.0, 60.0), Vec3::new(off, -2.0, 0.0)), seed).unwrap();
        let (begins, lasts) = (roll.begins, roll.lasts());
        let mut it = Thunder::new(RATE, seed, roll);
        let mut all = vec![0.0; (lasts * RATE) as usize];
        let mut other = [0.0; 480];
        for part in all.chunks_mut(480) {
            it.render(part, &mut other[..480]);
        }
        (begins, all)
    }

    fn level(d: &[f32]) -> f32 {
        10.0 * (d.iter().map(|v| v * v).sum::<f32>() / d.len().max(1) as f32).max(1e-12).log10()
    }

    /// What is over 1000 Hz of it. Three times over: once lets a rumble at 100 Hz through at -20 dB, which far off is more than all the rest.
    fn bright(d: &[f32]) -> f32 {
        let (k, mut slow) = (1.0 - (-std::f32::consts::TAU * 1000.0 / RATE).exp(), [0.0; 3]);
        let over = |v: &f32| slow.iter_mut().fold(*v, |v, s| {
            *s += (v - *s) * k;
            v - *s
        });
        level(&d.iter().map(over).collect::<Vec<_>>())
    }

    #[test]
    fn it_comes_as_late_as_it_is_far() {
        for off in [100.0, 343.0, 1000.0, 3000.0] {
            let (begins, all) = heard(off, 7);
            assert!((begins - off / SOUND).abs() < 0.3 + 0.1 * off / SOUND, "{off} m: after {begins} s");
            assert!(all[..(begins * RATE) as usize].iter().all(|v| *v == 0.0), "nothing before");
        }
    }

    #[test]
    fn near_by_it_cracks_and_far_off_it_rolls() {
        let shape = |off: f32| {
            let mut found = [0.0f32; 4];
            for seed in 1..9 {
                let (begins, all) = heard(off, seed * 31);
                let it = &all[(begins * RATE) as usize..];
                let mut parts: Vec<f32> = it.chunks(RATE as usize / 20).map(level).collect();
                let top = parts.iter().copied().fold(f32::MIN, f32::max);
                let rolls = parts.iter().filter(|p| **p > top - 20.0).count() as f32 / 20.0;
                parts.sort_by(f32::total_cmp);
                let peak = it.iter().fold(0f32, |a, v| a.max(v.abs()));
                for (f, v) in found.iter_mut().zip([top, rolls, bright(it) - level(it), peak]) {
                    *f += v / 8.0;
                }
            }
            println!("{off:6} m: loudest {:.1} dB, within 20 dB of it for {:.1} s, over 1 kHz {:.1} dB of the whole, peak {:.2}", found[0], found[1], found[2], found[3]);
            found
        };
        let [near, mid, far] = [60.0, 1000.0, 5000.0].map(shape);
        assert!(near[0] > mid[0] + 8.0 && mid[0] > far[0] + 6.0, "the further, the softer");
        assert!(mid[1] > near[1] && mid[1] > 2.0, "a long roll from a kilometre off");
        assert!(near[2] > mid[2] + 3.0 && mid[2] > far[2] + 6.0, "the further, the duller");
    }

    #[test]
    fn from_too_far_it_is_only_seen() {
        assert!(Roll::of(&bolt(3, Vec3::new(20_000.0, 900.0, 0.0), Vec3::new(20_000.0, 0.0, 0.0)), 3).is_none());
    }
}
