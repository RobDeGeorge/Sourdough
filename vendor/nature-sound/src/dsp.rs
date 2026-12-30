//! Small building blocks: random numbers, filters, noise and slow drift.
use std::f64::consts::PI;

pub(crate) const TAU: f64 = PI * 2.0;
/// Samples rendered at a time.
pub(crate) const BLOCK: usize = 128;

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Small, fast, seedable random numbers. Not for anything secret.
#[derive(Clone, Debug)]
pub(crate) struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 1 } else { seed })
    }
    /// 0 up to, but not including, 1.
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(1 | t);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
    pub fn bi(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
    /// Between two numbers, as often in each octave.
    pub fn log(&mut self, a: f64, b: f64) -> f64 {
        a * (b / a).powf(self.next())
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
    pub fn exp(&mut self) -> f64 {
        -(1.0 - self.next()).ln()
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

/// Low-pass that stays stable while its cutoff moves.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lowpass {
    a: f64,
    b: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl Lowpass {
    pub fn set(&mut self, f: f64, q: f64, sr: f64) {
        let g = (PI * f.clamp(10.0, sr * 0.45) / sr).tan();
        self.a1 = 1.0 / (1.0 + g * (g + 1.0 / q));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    pub fn run(&mut self, x: f64) -> f64 {
        let v3 = x - self.b;
        let v1 = self.a1 * self.a + self.a2 * v3;
        let v2 = self.b + self.a2 * self.a + self.a3 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        v2
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Pink {
    a: f64,
    b: f64,
    c: f64,
}

impl Pink {
    pub fn next(&mut self, r: &mut Rng) -> f64 {
        let w = r.bi();
        self.a = 0.99765 * self.a + w * 0.0990460;
        self.b = 0.96300 * self.b + w * 0.2965164;
        self.c = 0.57 * self.c + w * 1.0526913;
        (self.a + self.b + self.c + w * 0.1848) * 0.28
    }
}

/// A slowly wandering value in 0..1, for gusts and other natural drift.
#[derive(Clone, Debug)]
pub(crate) struct Drift {
    n: f64,
    from: f64,
    to: f64,
    t: f64,
    len: f64,
}

impl Drift {
    pub fn new(r: &mut Rng, sr: f64, seconds: f64) -> Self {
        let n = seconds * sr / BLOCK as f64;
        Drift { n, from: r.next(), to: r.next(), t: 0.0, len: n }
    }
    pub fn step(&mut self, r: &mut Rng, rate: f64) -> f64 {
        self.t += rate;
        if self.t >= self.len {
            self.t = 0.0;
            self.from = self.to;
            self.to = r.next();
            self.len = self.n * r.range(0.5, 1.6);
        }
        let u = self.t / self.len;
        lerp(self.from, self.to, u * u * (3.0 - 2.0 * u))
    }
}
