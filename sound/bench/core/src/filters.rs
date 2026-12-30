//! Filters with a character of their own, beside the clean one in `dsp`. They are written for this bench from the well-known
//! equations (one-pole sections solved without delay, all-pass chains), not taken from another synthesizer.
use crate::dsp::{Line, Svf, SvfSet};
use std::f32::consts::PI;

pub const LADDER: u32 = 5;
pub const COMB: u32 = 6;
pub const VOWEL: u32 = 7;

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
            LADDER => {
                let k = 4.15 * ring;
                for v in x {
                    at *= grow;
                    let g = (PI * at * 0.5 / rate).tan();
                    let part = g / (1.0 + g);
                    let mut out = 0.0;
                    // Twice a sample, for it bends the wave and must not fold it.
                    for _ in 0..2 {
                        let s = self.poles.iter().fold(0.0, |s, p| s * part + p / (1.0 + g));
                        let into = ((*v * (1.0 + 0.6 * k) - k * s) / (1.0 + k * part.powi(4)) * 0.4).tanh() * 2.5;
                        let mut y = into;
                        for p in &mut self.poles {
                            let d = (y - *p) * part;
                            y = *p + d;
                            *p = y + d;
                        }
                        out += y * 0.5;
                    }
                    *v = out;
                }
            }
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
