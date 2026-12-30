//! Filters with a character of their own, beside the clean one in `dsp`. They are written for this bench from the well-known
//! equations (one-pole sections solved without delay, all-pass chains), not taken from another synthesizer.
use crate::dsp::{Line, Svf, SvfSet, soft};
use std::f32::consts::PI;

pub const LADDER: u32 = 5;
pub const COMB: u32 = 6;
pub const VOWEL: u32 = 7;

/// The ladder, both ears at once: each step waits for the one before, so two side by side cost little more than one. `ring` 0 to 1.
pub fn ladder(ears: &mut [Rich; 2], want: f32, ring: f32, rate: f32, x: [&mut [f32]; 2]) {
    let want = want.clamp(20.0, rate * 0.42);
    let from = if ears[0].at == 0.0 { want } else { ears[0].at };
    ears.iter_mut().for_each(|e| e.at = want);
    let k = 4.15 * ring;
    let tan = |at: f32| (PI * at * 0.5 / rate).tan();
    // Moves within the block by equal ratios, right at both ends: a tangent for every sample costs as much as all else here.
    let (mut g, grow) = (tan(from), (tan(want) / tan(from)).powf(1.0 / x[0].len() as f32));
    let mut poles: [[f32; 2]; 4] = std::array::from_fn(|n| [ears[0].poles[n], ears[1].poles[n]]);
    let [left, right] = x;
    for (l, r) in left.iter_mut().zip(right) {
        g *= grow;
        let keep = 1.0 / (1.0 + g);
        let part = g * keep;
        let (ahead, loud) = (0.4 / (1.0 + k * part * part * part * part), 1.0 + 0.6 * k);
        let (v, mut out) = ([*l * loud, *r * loud], [0.0; 2]);
        // Twice a sample, for it bends the wave and must not fold it.
        for _ in 0..2 {
            let mut y: [f32; 2] = std::array::from_fn(|e| {
                let s = poles.iter().fold(0.0, |s, p| s * part + p[e] * keep);
                soft((v[e] - k * s) * ahead) * 2.5
            });
            for p in &mut poles {
                for e in 0..2 {
                    let d = (y[e] - p[e]) * part;
                    y[e] = p[e] + d;
                    p[e] = y[e] + d;
                }
            }
            (0..2).for_each(|e| out[e] += y[e] * 0.5);
        }
        [*l, *r] = out;
    }
    for (n, p) in poles.iter().enumerate() {
        (ears[0].poles[n], ears[1].poles[n]) = (p[0], p[1]);
    }
}

/// Of a, e, i, o, u: where a throat rings.
const VOWELS: [[f32; 3]; 5] = [[730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0], [570.0, 840.0, 2410.0], [300.0, 870.0, 2240.0]];

pub struct Rich {
    poles: [f32; 4],
    chain: [f32; 6],
    last: f32,
    throat: [Svf; 3],
    line: Line,
    /// Hertz, on its way.
    at: f32,
}

impl Rich {
    pub fn new(rate: f32) -> Self {
        Self { poles: [0.0; 4], chain: [0.0; 6], last: 0.0, throat: Default::default(), line: Line::new((rate / 19.0) as usize + 4), at: 0.0 }
    }

    pub fn clear(&mut self) {
        (self.poles, self.chain, self.last, self.throat, self.at) = ([0.0; 4], [0.0; 6], 0.0, Default::default(), 0.0);
        self.line.clear();
    }

    /// `ring` 0 to 1.
    pub fn run(&mut self, kind: u32, want: f32, ring: f32, rate: f32, x: &mut [f32]) {
        let want = want.clamp(20.0, rate * 0.42);
        let from = if self.at == 0.0 { want } else { self.at };
        // Moves within the block too, by equal ratios: no steps in a fast slide.
        let grow = (want / from).powf(1.0 / x.len() as f32);
        let mut at = from;
        self.at = want;
        match kind {
            COMB => {
                let back = 0.3 + 0.68 * ring;
                let keep = (1.0 - back * back).sqrt().max(0.25);
                for v in x {
                    at *= grow;
                    self.last += (self.line.back(rate / at - 1.0) - self.last) * 0.75;
                    let y = *v + self.last * back;
                    self.line.push(y.clamp(-8.0, 8.0));
                    *v = y * keep;
                }
            }
            VOWEL => {
                // Along the knob lie the vowels, not notes.
                let t = ((want / 20.0).log2() / 10.0).clamp(0.0, 1.0) * 4.0;
                let (i, part) = ((t as usize).min(3), t - (t as usize).min(3) as f32);
                let q = 3.0 + 14.0 * ring;
                let set: [SvfSet; 3] = std::array::from_fn(|n| SvfSet::new(VOWELS[i][n] * (VOWELS[i + 1][n] / VOWELS[i][n]).powf(part), q, rate));
                for v in x {
                    let y: f32 = self.throat.iter_mut().zip(&set).zip([1.0, 0.7, 0.45]).map(|((f, s), loud)| f.run(*v, s).1 * loud).sum();
                    *v = *v * 0.15 + y * (3.6 + 2.5 * ring);
                }
            }
            // PHASER
            _ => {
                let back = 0.88 * ring;
                for v in x {
                    at *= grow;
                    let g = (PI * at / rate).tan();
                    let a = (g - 1.0) / (g + 1.0);
                    let mut y = *v + self.last * back;
                    for s in &mut self.chain {
                        let out = a * y + *s;
                        *s = y - a * out;
                        y = out;
                    }
                    self.last = y.clamp(-8.0, 8.0);
                    *v = (*v + y) * 0.6;
                }
            }
        }
    }
}
