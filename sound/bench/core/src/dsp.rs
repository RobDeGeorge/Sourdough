//! Small building blocks. Nothing here asks for memory after it is made.
use std::f32::consts::PI;

#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }
    pub fn bits(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0 to 1.
    pub fn roll(&mut self) -> f32 {
        (self.bits() >> 8) as f32 / 16_777_216.0
    }
    /// -1 to 1.
    pub fn bi(&mut self) -> f32 {
        self.roll() * 2.0 - 1.0
    }
}

/// The sine of `x` turns. Good to a thousandth of a decibel or so, and a good deal quicker than the library's.
#[inline]
pub fn sine(x: f32) -> f32 {
    let x = x - x.floor();
    let (x, sign) = if x >= 0.5 { (x - 0.5, -1.0) } else { (x, 1.0) };
    let x = if x > 0.25 { 0.5 - x } else { x } * (2.0 * PI);
    let y = x * x;
    sign * x * (1.0 - y * (1.0 / 6.0 - y * (1.0 / 120.0 - y * (1.0 / 5040.0 - y / 362_880.0))))
}

pub fn db(v: f32) -> f32 {
    if v <= -59.9 { 0.0 } else { 10f32.powf(v / 20.0) }
}

/// Rounds off the corner of a saw or a square where it jumps, or high notes whistle with false tones.
#[inline]
fn corner(t: f32, step: f32) -> f32 {
    if t < step {
        let t = t / step;
        t + t - t * t - 1.0
    } else if t > 1.0 - step {
        let t = (t - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// 0 sine, 1 triangle, 2 saw, 3 pulse, and everything between.
#[inline]
pub fn wave(at: f32, step: f32, shape: f32, width: f32) -> f32 {
    let one = |kind: u32| match kind {
        0 => sine(at),
        1 => 1.0 - 4.0 * ((at + 0.25).fract() - 0.5).abs(),
        2 => 1.0 - 2.0 * at + corner(at, step),
        _ => {
            let other = (at - width + 1.0).fract();
            // Without its mean: a narrow pulse would push everything to one side.
            (if at < width { 1.0 } else { -1.0 }) + corner(at, step) - corner(other, step) - (2.0 * width - 1.0)
        }
    };
    let low = (shape as u32).min(3);
    let part = shape - low as f32;
    if part < 0.001 { one(low) } else { one(low) * (1.0 - part) + one(low + 1) * part }
}

/// A filter whose corner may move as fast as it likes (Zavalishin's, as in sound/rust).
#[derive(Clone, Copy, Default)]
pub struct Svf {
    a: f32,
    b: f32,
}

#[derive(Clone, Copy, Default)]
pub struct SvfSet {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl SvfSet {
    pub fn new(at: f32, q: f32, rate: f32) -> Self {
        let g = (PI * at.clamp(8.0, rate * 0.46) / rate).tan();
        let k = 1.0 / q.max(0.05);
        let a1 = 1.0 / (1.0 + g * (g + k));
        Self { a1, a2: g * a1, a3: g * g * a1, k }
    }
}

impl Svf {
    /// Low, band (1 at its peak) and high.
    #[inline]
    pub fn run(&mut self, x: f32, s: &SvfSet) -> (f32, f32, f32) {
        let v3 = x - self.b;
        let v1 = s.a1 * self.a + s.a2 * v3;
        let v2 = self.b + s.a2 * self.a + s.a3 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, s.k * v1, x - s.k * v1 - v2)
    }
}

/// Noise from a rumble (0) over pink (0.5) to a hiss (1), about as loud at each.
#[derive(Clone, Copy, Default)]
pub struct Noise {
    a: f32,
    b: f32,
    c: f32,
    brown: f32,
}

impl Noise {
    #[inline]
    pub fn next(&mut self, w: f32, color: f32) -> f32 {
        if color >= 0.999 {
            return w;
        }
        self.a = 0.997_65 * self.a + w * 0.099_046;
        self.b = 0.963 * self.b + w * 0.296_516_4;
        self.c = 0.57 * self.c + w * 1.052_691_3;
        let pink = (self.a + self.b + self.c + w * 0.184_8) * 0.36;
        if color >= 0.5 {
            let t = color * 2.0 - 1.0;
            pink * (1.0 - t) + w * t
        } else {
            self.brown = self.brown * 0.995 + w * 0.1;
            let t = color * 2.0;
            self.brown * (1.0 - t) + pink * t
        }
    }
}

/// A line that remembers what went in.
#[derive(Clone)]
pub struct Line {
    kept: Vec<f32>,
    at: usize,
}

impl Line {
    pub fn new(long: usize) -> Self {
        Self { kept: vec![0.0; long.next_power_of_two()], at: 0 }
    }
    pub fn clear(&mut self) {
        self.kept.fill(0.0);
    }
    #[inline]
    pub fn push(&mut self, x: f32) {
        self.at = (self.at + 1) & (self.kept.len() - 1);
        self.kept[self.at] = x;
    }
    /// What went in so many samples ago; 0 is the last.
    #[inline]
    pub fn back(&self, by: f32) -> f32 {
        let by = by.clamp(0.0, self.kept.len() as f32 - 2.0);
        let (whole, part) = (by as usize, by.fract());
        let mask = self.kept.len() - 1;
        let one = |n: usize| self.kept[(self.at + self.kept.len() - n) & mask];
        one(whole) * (1.0 - part) + one(whole + 1) * part
    }
}

/// Pushes a sound against a soft ceiling; about as loud before as after.
#[inline]
pub fn push(x: f32, drive: f32) -> f32 {
    if drive <= 0.001 {
        return x;
    }
    let by = 1.0 + drive * drive * 40.0;
    (x * by).tanh() / by.powf(0.62)
}
