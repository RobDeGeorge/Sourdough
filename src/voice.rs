//! A voice without words: cords, throat, mouth and nose, worked out and never recorded. What is uttered is a `Score`, made from a number;
//! whoever draws the face makes the same one from the same number, so the mouth moves with the sound.

use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
pub enum Says {
    /// A greeting: "hm" with the mouth shut, or "ah".
    Greets,
    /// A sharp breath in.
    Starts,
    /// A grumble through the nose.
    Grumbles,
    /// Quick breaths in and out.
    Fears,
}

/// Whose voice it is.
#[derive(Clone, Copy, Debug)]
pub struct Throat {
    /// Hz at rest.
    pub pitch: f32,
    /// 1: a throat of 17 cm; more is shorter, so all resonances lie higher.
    pub short: f32,
    /// How unevenly the cords open, and how much air slips through, 0 to 1.
    pub rough: f32,
    pub airy: f32,
}

pub const OLD_MAN: Throat = Throat { pitch: 86.0, short: 0.95, rough: 0.75, airy: 0.42 };
pub const SAILOR: Throat = Throat { pitch: 128.0, short: 1.03, rough: 0.22, airy: 0.22 };
pub const MARA: Throat = Throat { pitch: 208.0, short: 1.16, rough: 0.06, airy: 0.2 };

/// How throat and mouth are held: the first four resonances in Hz, how far it all goes through the nose, and what one sees of it.
#[derive(Clone, Copy, Debug)]
struct Held {
    f: [f32; 4],
    nose: f32,
    open: f32,
    round: f32,
}

const SHUT: Held = Held { f: [280.0, 1080.0, 2250.0, 3300.0], nose: 1.0, open: 0.0, round: 0.0 };
const AH: Held = Held { f: [720.0, 1150.0, 2480.0, 3450.0], nose: 0.0, open: 0.75, round: 0.0 };
const EH: Held = Held { f: [520.0, 1480.0, 2480.0, 3450.0], nose: 0.0, open: 0.38, round: 0.0 };
const GASPS: Held = Held { f: [640.0, 1620.0, 2700.0, 3700.0], nose: 0.0, open: 0.8, round: 0.15 };

/// One moment of it. `pitch` in semitones from rest, `rough` on top of whose voice it is.
#[derive(Clone, Copy, Debug)]
struct Beat {
    t: f32,
    held: Held,
    voice: f32,
    breath: f32,
    pitch: f32,
    rough: f32,
}

const REST: Beat = Beat { t: 0.0, held: SHUT, voice: 0.0, breath: 0.0, pitch: 0.0, rough: 0.0 };

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A row of chances, the same for the same number.
#[derive(Clone, Copy)]
struct Dice(u32);

impl Dice {
    fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995 | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    fn from(&mut self, a: f32, b: f32) -> f32 {
        mix(a, b, self.next())
    }
}

/// The longest has 26.
const MOST: usize = 28;

/// It asks for no memory: the sound card's thread makes one too.
#[derive(Clone, Copy, Debug)]
pub struct Score {
    beats: [Beat; MOST],
    many: usize,
}

impl Score {
    /// `much`: how strongly it is felt, 0 to 1. The same `seed` gives the same again, another one something a little different.
    pub fn new(says: Says, much: f32, seed: u32) -> Self {
        let much = if much.is_finite() { much.clamp(0.0, 1.0) } else { 0.5 };
        let mut d = Dice::new(seed);
        for _ in 0..5 {
            d.next();
        }
        let mut beats = [REST; MOST];
        let mut many = 0;
        let mut t = 0.0;
        let mut add = |after: f32, held: Held, voice: f32, breath: f32, pitch: f32, rough: f32| {
            t += after;
            if many < MOST {
                beats[many] = Beat { t, held, voice, breath, pitch, rough };
                many += 1;
            }
        };
        let slow = d.from(0.88, 1.16);
        let up = d.from(-0.8, 0.8);
        match says {
            // "Hm": breath through the nose, then up and down again; once in a while in two halves.
            Says::Greets if d.next() < 0.5 => {
                add(0.0, SHUT, 0.0, 0.0, up - 1.0, 0.0);
                add(0.05 * slow, SHUT, 0.0, 0.35, up - 1.0, 0.0);
                add(0.05 * slow, SHUT, 0.75, 0.12, up, 0.0);
                if d.next() < 0.4 {
                    add(0.10 * slow, SHUT, 0.65, 0.08, up - 1.0, 0.0);
                    add(0.05, SHUT, 0.12, 0.35, up - 0.5, 0.0);
                    add(0.06 * slow, SHUT, 0.9, 0.08, up + 3.2, 0.0);
                }
                add(0.11 * slow, SHUT, 1.0, 0.06, up + d.from(2.5, 4.5), 0.0);
                add(0.15 * slow, SHUT, 0.6, 0.06, up + 0.5, 0.0);
                add(0.10 * slow, SHUT, 0.0, 0.08, up - 1.5, 0.1);
                add(0.08, SHUT, 0.0, 0.0, up - 1.5, 0.0);
            }
            // "Ah": glad to see one. It opens as the voice sets in, and closes before it is quite over.
            Says::Greets => {
                add(0.0, EH, 0.0, 0.0, up, 0.0);
                add(0.06 * slow, EH, 0.0, 0.30, up + 0.5, 0.0);
                add(0.05 * slow, AH, 0.7, 0.15, up + 2.0, 0.0);
                add(0.09 * slow, AH, 1.0, 0.05, up + d.from(4.0, 5.5), 0.0);
                add(0.15 * slow, AH, 0.75, 0.05, up + 1.5, 0.0);
                add(0.13 * slow, EH, 0.35, 0.10, up - 1.5, 0.05);
                add(0.09 * slow, EH, 0.0, 0.10, up - 2.5, 0.1);
                add(0.10, SHUT, 0.0, 0.0, up - 2.5, 0.0);
            }
            // In through the open mouth, caught at once; what was held then goes out, with hardly any voice in it.
            Says::Starts => {
                let hard = 0.7 + 0.5 * much;
                add(0.0, EH, 0.0, 0.0, 4.0, 0.0);
                add(0.05, GASPS, 0.0, 0.8 * hard, 5.0, 0.0);
                add(d.from(0.13, 0.20) - 0.04 * much, GASPS, if d.next() < 0.4 { 0.16 * much } else { 0.0 }, hard, 7.0 + 3.0 * much, 0.2);
                add(0.045, GASPS, 0.0, 0.0, 7.0, 0.0);
                add(d.from(0.22, 0.38), EH, 0.0, 0.0, 1.0, 0.0);
                add(0.08, EH, 0.10 * (1.0 - much), 0.38, 0.0, 0.1);
                add(0.30 * slow, EH, 0.0, 0.14, -2.0, 0.1);
                add(0.16, SHUT, 0.0, 0.0, -2.0, 0.0);
            }
            // Low, uneven, with the mouth shut; then a puff through the nose.
            Says::Grumbles => {
                let low = up - d.from(1.0, 2.5);
                add(0.0, SHUT, 0.0, 0.0, low, 0.3);
                add(0.07, SHUT, 0.2, 0.25, low, 0.4);
                add(0.09 * slow, SHUT, 0.8 + 0.2 * much, 0.12, low + 1.6, 0.35);
                add(0.17 * slow, SHUT, 0.7, 0.10, low - 0.6, 0.5);
                add(0.13 * slow, SHUT, 0.9, 0.10, low + d.from(0.3, 1.6), 0.35);
                add(0.20 * slow, SHUT, 0.45, 0.10, low - 2.2, 0.6);
                add(0.10, SHUT, 0.0, 0.10, low - 3.5, 0.7);
                add(0.05, SHUT, 0.0, 0.55, low, 0.0);
                add(0.20, SHUT, 0.0, 0.0, low, 0.0);
            }
            // In and out, faster the greater the fear; some voice gets into what goes out.
            Says::Fears => {
                add(0.0, EH, 0.0, 0.0, 3.0, 0.0);
                for n in 0..4 {
                    let (long, dies) = (d.from(0.9, 1.12) * (1.15 - 0.3 * much), 1.0 - 0.13 * n as f32);
                    add(0.09 * long, GASPS, 0.0, 0.62 * dies, 4.0, 0.0);
                    add(0.17 * long, GASPS, 0.0, 0.70 * dies, 5.0, 0.0);
                    add(0.06 * long, EH, 0.0, 0.05, 3.0, 0.0);
                    let whimpers = if d.next() < 0.3 + 0.4 * much { d.from(0.10, 0.28) } else { 0.0 };
                    add(0.06 * long, EH, whimpers, 0.60 * dies, 5.0 + 2.0 * much, 0.2);
                    add(0.17 * long, EH, whimpers * 0.4, 0.34 * dies, 3.0, 0.2);
                    add(0.11 * long, EH, 0.0, 0.03, 2.0, 0.0);
                }
                add(0.15, SHUT, 0.0, 0.0, 2.0, 0.0);
            }
        }
        Self { beats, many }
    }

    pub fn lasts(&self) -> f32 {
        self.beats[self.many - 1].t
    }

    fn at(&self, t: f32) -> Beat {
        let beats = &self.beats[..self.many];
        let after = beats.partition_point(|b| b.t <= t);
        if after == 0 {
            return beats[0];
        }
        let a = beats[after - 1];
        let Some(b) = beats.get(after) else { return a };
        let s = (t - a.t) / (b.t - a.t).max(1e-4);
        let s = s * s * (3.0 - 2.0 * s);
        let held = Held { f: std::array::from_fn(|i| mix(a.held.f[i], b.held.f[i], s)), nose: mix(a.held.nose, b.held.nose, s), open: mix(a.held.open, b.held.open, s), round: mix(a.held.round, b.held.round, s) };
        Beat { t, held, voice: mix(a.voice, b.voice, s), breath: mix(a.breath, b.breath, s), pitch: mix(a.pitch, b.pitch, s), rough: mix(a.rough, b.rough, s) }
    }

    /// How far the mouth is open, and how round, 0 to 1.
    pub fn mouth(&self, t: f32) -> [f32; 2] {
        let b = self.at(t);
        [b.held.open, b.held.round]
    }
}

/// One resonance, or with `turned` the gap it leaves.
#[derive(Clone, Copy, Default)]
struct Rings {
    a: f32,
    b: f32,
    c: f32,
    y: [f32; 2],
}

impl Rings {
    fn tune(&mut self, hz: f32, wide: f32, rate: f32) {
        let r = (-PI * wide / rate).exp();
        self.c = -r * r;
        self.b = 2.0 * r * (TAU * hz.min(rate * 0.45) / rate).cos();
        self.a = 1.0 - self.b - self.c;
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.y[0] + self.c * self.y[1];
        self.y = [y, self.y[0]];
        y
    }

    fn turned(&mut self, x: f32) -> f32 {
        let y = (x - self.b * self.y[0] - self.c * self.y[1]) / self.a;
        self.y = [x, self.y[0]];
        y
    }
}

/// Every so many samples throat and mouth are set anew.
const STEP: u32 = 32;

pub struct Voice {
    rate: f32,
    throat: Throat,
    score: Option<Score>,
    at: u32,
    now: Beat,
    dice: Dice,
    /// Where the cords are in their swing, and what this one swing is like.
    phase: f32,
    pace: f32,
    strong: f32,
    odd: bool,
    /// The slow unsteadiness that every voice has.
    drift: f32,
    tilt: f32,
    air: f32,
    lips: f32,
    low: f32,
    hiss: [f32; 2],
    rings: [Rings; 5],
    nose: [Rings; 2],
}

impl Voice {
    pub fn new(rate: f32, throat: Throat, seed: u32) -> Self {
        Self { rate, throat, score: None, at: 0, now: REST, dice: Dice::new(seed), phase: 0.0, pace: 1.0, strong: 1.0, odd: false, drift: 0.0, tilt: 0.0, air: 0.0, lips: 0.0, low: 0.0, hiss: [0.0; 2], rings: Default::default(), nose: Default::default() }
    }

    /// Whatever it was saying is over: nobody says two things at once.
    pub fn say(&mut self, score: Score) {
        self.at = 0;
        self.score = Some(score);
    }

    pub fn sounds(&self) -> bool {
        self.score.is_some()
    }

    /// Nobody listened for so long.
    pub fn passes(&mut self, samples: u32) {
        self.at = self.at.saturating_add(samples).next_multiple_of(STEP);
        if self.score.is_some_and(|s| self.at as f32 / self.rate > s.lasts()) {
            self.score = None;
        }
    }

    pub fn next(&mut self) -> f32 {
        let Some(score) = &self.score else { return 0.0 };
        let (rate, who) = (self.rate, self.throat);
        if self.at % STEP == 0 {
            let t = self.at as f32 / rate;
            if t > score.lasts() + 0.05 {
                self.score = None;
                return 0.0;
            }
            let to = score.at(t);
            // From one thing said to the next nothing jumps.
            let k = 1.0 - (-(STEP as f32) / (0.004 * rate)).exp();
            let was = self.now;
            self.now = Beat { held: Held { f: std::array::from_fn(|i| mix(was.held.f[i], to.held.f[i], k)), nose: mix(was.held.nose, to.held.nose, k), ..to.held }, voice: mix(was.voice, to.voice, k), breath: mix(was.breath, to.breath, k), pitch: mix(was.pitch, to.pitch, k), ..to };
            let b = self.now;
            self.drift += (self.dice.from(-1.0, 1.0) * 3.0 - self.drift) * 0.012;
            // Breath opens the cords, and what lies below them takes some of the ringing away.
            let loose = 1.0 + 0.9 * b.breath;
            for (i, ring) in self.rings.iter_mut().enumerate() {
                let hz = if i < 4 { b.held.f[i] } else { 4300.0 } * who.short;
                let wide = [75.0, 95.0, 140.0, 220.0, 320.0][i];
                let shut = 1.0 + b.held.nose * if i == 0 { 0.2 } else { 1.0 };
                ring.tune(hz, wide * loose * shut * who.short, rate);
            }
            // With the lips shut the mouth is a blind pocket: it swallows what lies round 900 Hz.
            self.nose[0].tune(mix(270.0, 600.0, b.held.nose) * who.short, 100.0 + 160.0 * b.held.nose, rate);
            self.nose[1].tune(mix(270.0, 880.0, b.held.nose) * who.short, 100.0 + 60.0 * b.held.nose, rate);
        }
        self.at += 1;
        let b = self.now;
        let rough = (who.rough + b.rough).min(1.0);
        let hz = who.pitch * ((b.pitch + self.drift * (0.6 + 0.8 * who.rough)) / 12.0).exp2();
        self.phase += hz * self.pace / rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.odd = !self.odd;
            // Every second swing of rough cords is late and weak.
            let limps = if self.odd { 1.0 } else { -1.0 } * rough * rough;
            self.pace = 1.0 + self.dice.from(-1.0, 1.0) * (0.006 + 0.035 * rough) + limps * 0.05;
            self.strong = 1.0 + self.dice.from(-1.0, 1.0) * (0.03 + 0.22 * rough) - limps.max(0.0) * 0.38;
        }
        let opens = 0.5 + 0.2 * who.airy + 0.1 * (1.0 - b.voice);
        let x = self.phase / opens;
        let (swing, gap) = if x < 1.0 { (x * (2.0 - 3.0 * x), x * x * (1.0 - x) * 6.75) } else { (0.0, 0.0) };
        // A soft voice is a dull one.
        self.tilt += (swing * self.strong - self.tilt) * (1.0 - (-TAU * (1300.0 + 4200.0 * b.voice * (1.0 - 0.45 * who.airy)) / rate).exp());
        let white = self.dice.from(-1.0, 1.0);
        self.air += (white - self.air) * (1.0 - (-TAU * 5200.0 / rate).exp());
        let puffs = mix(1.0, 0.25 + 1.5 * gap, (b.voice * 2.0).min(1.0));
        let breath = b.breath + who.airy * 0.16 * b.voice;
        let source = self.tilt * b.voice + self.air * breath * puffs * 0.8;
        let through = self.nose[0].step(source);
        let mut y = self.nose[1].turned(through);
        for ring in &mut self.rings {
            y = ring.step(y);
        }
        // Lips and nostrils let the high through more easily than the low.
        self.low += (y - self.low) * (1.0 - (-TAU * mix(2000.0, 650.0, b.held.nose) / rate).exp());
        y += (y - self.low) * mix(1.5, 8.0, b.held.nose);
        y *= mix(1.0, 0.5, b.held.nose);
        // Through the nose it loses the brightest of it.
        let k = mix(1.0, 1.0 - (-TAU * 3800.0 / rate).exp(), b.held.nose);
        self.lips += (y - self.lips) * k;
        // The hiss at teeth and palate, above all resonances.
        let k = 1.0 - (-TAU * 2600.0 / rate).exp();
        self.hiss[0] += (self.air - self.hiss[0]) * k;
        self.hiss[1] += (self.air - self.hiss[0] - self.hiss[1]) * (1.0 - (-TAU * 9000.0 / rate).exp());
        self.lips * 0.28 + self.hiss[1] * b.breath * mix(0.09, 0.03, b.held.nose)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48000.0;
    const ALL: [Says; 4] = [Says::Greets, Says::Starts, Says::Grumbles, Says::Fears];

    fn said(who: Throat, says: Says, seed: u32) -> Vec<f32> {
        let mut voice = Voice::new(RATE, who, seed);
        voice.say(Score::new(says, 0.7, seed));
        std::iter::from_fn(|| voice.sounds().then(|| voice.next())).collect()
    }

    #[test]
    fn everybody_can_say_everything_and_it_ends() {
        for who in [OLD_MAN, SAILOR, MARA] {
            for says in ALL {
                for seed in 0..40 {
                    let l = said(who, says, seed);
                    let peak = l.iter().fold(0f32, |a, v| a.max(v.abs()));
                    let seconds = l.len() as f32 / RATE;
                    assert!(l.iter().all(|v| v.is_finite()) && (0.03..1.3).contains(&peak), "{says:?} {seed}: {peak}");
                    assert!((0.4..4.0).contains(&seconds), "{says:?} {seed}: {seconds} s");
                    assert!(l[l.len() - 48..].iter().all(|v| v.abs() < 0.02), "{says:?} {seed} breaks off");
                }
            }
        }
    }

    /// How often the cords swing, by what is most like itself so much later.
    fn pitch(l: &[f32]) -> f32 {
        let from = (0..l.len() - 4800).step_by(480).max_by(|a, b| { let p = |i: usize| l[i..i + 4800].iter().map(|v| v * v).sum::<f32>(); p(*a).total_cmp(&p(*b)) }).unwrap();
        let l = &l[from..from + 4800];
        let like = |k: usize| l[..3600].iter().zip(&l[k..]).map(|(a, b)| a * b).sum::<f32>();
        RATE / (130..900).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap() as f32
    }

    #[test]
    fn the_old_man_is_deep_and_mara_clear() {
        let of = |who| {
            let mut all: Vec<f32> = (0..15).map(|n| pitch(&said(who, Says::Greets, n))).collect();
            all.sort_by(f32::total_cmp);
            all[7]
        };
        let (old, sailor, mara) = (of(OLD_MAN), of(SAILOR), of(MARA));
        println!("old man {old:.0}, sailor {sailor:.0}, Mara {mara:.0} Hz");
        assert!((75.0..135.0).contains(&old) && sailor > old * 1.2 && mara > sailor * 1.3);
    }

    #[test]
    fn the_mouth_opens_for_a_breath_and_stays_shut_for_a_grumble() {
        for seed in 0..40 {
            let widest = |says| {
                let score = Score::new(says, 0.7, seed);
                (0..100).map(|n| score.mouth(score.lasts() * n as f32 / 100.0)[0]).fold(0.0, f32::max)
            };
            assert!(widest(Says::Starts) > 0.7 && widest(Says::Fears) > 0.7 && widest(Says::Grumbles) == 0.0);
            assert!(Score::new(Says::Fears, 1.0, seed).many < MOST);
        }
    }

    #[test]
    fn what_nobody_listened_to_is_over_when_they_do() {
        let mut voice = Voice::new(RATE, MARA, 3);
        voice.say(Score::new(Says::Starts, 0.7, 3));
        voice.passes(RATE as u32 * 5);
        assert!(!voice.sounds());
    }
}
