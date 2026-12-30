//! Three more things for the whole sound: chorus, phaser, and a compressor that works on low, middle and high each by itself.
use crate::dsp::{Line, Svf, SvfSet, sine};
use crate::layer::{BLOCK, Block};
use std::f32::consts::PI;

#[derive(Default, Clone, Copy)]
struct Split {
    a: [Svf; 2],
    b: [Svf; 2],
}

impl Split {
    /// Low and high, which together are as loud as what came in.
    #[inline]
    fn run(&mut self, x: f32, set: &SvfSet) -> (f32, f32) {
        let low = self.a[0].run(x, set).0;
        let high = self.b[0].run(x, set).2;
        (self.a[1].run(low, set).0, self.b[1].run(high, set).2)
    }
}

pub struct Bus {
    rate: f32,
    chorus: [Line; 2],
    chorus_turn: f32,
    chorus_was: Option<[[f32; 3]; 2]>,
    chain: [[f32; 6]; 2],
    back: [f32; 2],
    phaser_turn: f32,
    phaser_was: Option<[f32; 2]>,
    first: [Split; 2],
    second: [Split; 2],
    /// Brings the low part to the same delay as the others.
    even: [Split; 2],
    ears: [f32; 3],
    gains: [f32; 3],
}

impl Bus {
    pub fn new(rate: f32) -> Self {
        let line = || Line::new((rate * 0.045) as usize);
        Self {
            rate,
            chorus: [line(), line()],
            chorus_turn: 0.0,
            chorus_was: None,
            chain: [[0.0; 6]; 2],
            back: [0.0; 2],
            phaser_turn: 0.0,
            phaser_was: None,
            first: Default::default(),
            second: Default::default(),
            even: Default::default(),
            ears: [0.0; 3],
            gains: [1.0; 3],
        }
    }

    pub fn clear(&mut self) {
        self.chorus.iter_mut().for_each(Line::clear);
        (self.chorus_turn, self.chorus_was, self.chain, self.back, self.phaser_turn, self.phaser_was) = (0.0, None, [[0.0; 6]; 2], [0.0; 2], 0.0, None);
        (self.first, self.second, self.even, self.ears, self.gains) = (Default::default(), Default::default(), Default::default(), [0.0; 3], [1.0; 3]);
    }

    /// Three late copies a side, each drifting in its own time.
    pub fn chorus(&mut self, mix: f32, speed: f32, depth: f32, x: &mut [Block; 2]) {
        let rate = self.rate;
        self.chorus_turn = (self.chorus_turn + speed * BLOCK as f32 / rate).fract();
        let turn = self.chorus_turn;
        let late: [[f32; 3]; 2] = std::array::from_fn(|s| std::array::from_fn(|n| (0.007 + 0.005 * n as f32 + 0.0045 * depth * (1.0 + sine(turn + n as f32 / 3.0 + 0.25 * s as f32))) * rate));
        let was = self.chorus_was.replace(late).unwrap_or(late);
        for i in 0..BLOCK {
            let t = i as f32 / BLOCK as f32;
            for s in 0..2 {
                self.chorus[s].push(x[s][i]);
                let wet: f32 = (0..3).map(|n| self.chorus[s].back(was[s][n] + (late[s][n] - was[s][n]) * t)).sum();
                x[s][i] = x[s][i] * (1.0 - 0.35 * mix) + wet * 0.5 * mix;
            }
        }
    }

    /// `k`: mix, rate, depth, feedback, and where it swims about.
    pub fn phaser(&mut self, [mix, speed, depth, feedback, middle]: [f32; 5], x: &mut [Block; 2]) {
        let rate = self.rate;
        self.phaser_turn = (self.phaser_turn + speed * BLOCK as f32 / rate).fract();
        let at: [f32; 2] = std::array::from_fn(|s| {
            let hz = middle * (2.2 * depth * sine(self.phaser_turn + 0.22 * s as f32)).exp2();
            let g = (PI * hz.clamp(20.0, rate * 0.42) / rate).tan();
            (g - 1.0) / (g + 1.0)
        });
        let was = self.phaser_was.replace(at).unwrap_or(at);
        for s in 0..2 {
            for i in 0..BLOCK {
                let a = was[s] + (at[s] - was[s]) * i as f32 / BLOCK as f32;
                let mut y = x[s][i] + self.back[s] * feedback;
                for one in &mut self.chain[s] {
                    let out = a * y + *one;
                    *one = y - a * out;
                    y = out;
                }
                self.back[s] = y.clamp(-6.0, 6.0);
                x[s][i] = (x[s][i] + y * mix) / (1.0 + 0.6 * mix);
            }
        }
    }

    /// Loud parts down and soft parts up, in three bands. `trim` in times, not decibels.
    pub fn bands(&mut self, much: f32, quick: f32, trim: [f32; 3], x: &mut [Block; 2]) {
        let rate = self.rate;
        let (low, high) = (SvfSet::new(130.0, 0.707, rate), SvfSet::new(2500.0, 0.707, rate));
        let mut parts = [[[0.0; BLOCK]; 2]; 3];
        let mut loud = [0f32; 3];
        for s in 0..2 {
            for i in 0..BLOCK {
                let (deep, rest) = self.first[s].run(x[s][i], &low);
                let (middle, top) = self.second[s].run(rest, &high);
                let (a, b) = self.even[s].run(deep, &high);
                for (n, v) in [a + b, middle, top].into_iter().enumerate() {
                    parts[n][s][i] = v;
                    loud[n] = loud[n].max(v.abs());
                }
            }
        }
        *x = [[0.0; BLOCK]; 2];
        for n in 0..3 {
            // High notes are let go sooner than low ones.
            let (up, down) = (0.002 * [4.0, 2.0, 1.0][n], (0.02 + 0.2 * (1.0 - quick)) * [2.0, 1.2, 0.8][n]);
            let time = if loud[n] > self.ears[n] { up } else { down };
            self.ears[n] += (loud[n] - self.ears[n]) * (1.0 - (-(BLOCK as f32) / (time * rate)).exp());
            let level = 20.0 * self.ears[n].max(1e-7).log10() + [0.0, 3.0, 9.0][n];
            // Nothing under -70 dB is brought up: that is only the end of the sound.
            let there = ((level + 70.0) / 15.0).clamp(0.0, 1.0);
            let turn = if level > -16.0 { (-16.0 - level) * 0.75 } else if level < -24.0 { ((-24.0 - level) * 0.6).min(20.0) * there } else { 0.0 };
            let was = self.gains[n];
            let want = 10f32.powf((turn + 8.0) * much / 20.0) * trim[n];
            self.gains[n] = want;
            for s in 0..2 {
                for i in 0..BLOCK {
                    x[s][i] += parts[n][s][i] * (was + (want - was) * i as f32 / BLOCK as f32);
                }
            }
        }
    }
}
