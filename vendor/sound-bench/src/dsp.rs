//! Small building blocks. Nothing here asks for memory after it is made.
use crate::layer::{BLOCK, Block};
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

/// `tanh`, off by 0.0001 at most, and several at once where the processor can.
#[inline]
pub fn soft(x: f32) -> f32 {
    let x = x.clamp(-4.97, 4.97);
    let q = x * x;
    x * (135_135.0 + q * (17_325.0 + q * (378.0 + q))) / (135_135.0 + q * (62_370.0 + q * (3_150.0 + q * 28.0)))
}

const TAPS: usize = 12;

/// A low pass between one rate and `BY` times that rate: what lies over what can be heard goes, and does not fold back as false tones.
fn between<const BY: usize>() -> [[f32; TAPS]; BY] {
    let many = (TAPS * BY) as f32;
    let mut all = [[0.0; TAPS]; BY];
    for (p, taps) in all.iter_mut().enumerate() {
        for (n, tap) in taps.iter_mut().enumerate() {
            let t = (n * BY + p) as f32 - (many - 1.0) * 0.5;
            let x = PI * t / BY as f32 * 0.9;
            let w = 2.0 * PI * ((n * BY + p) as f32 + 0.5) / many;
            *tap = if x.abs() < 1e-6 { 1.0 } else { x.sin() / x } * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos());
        }
    }
    let sum: f32 = all.iter().flatten().sum();
    all.iter_mut().flatten().for_each(|t| *t /= sum);
    all
}

/// `TAPS - 1` samples of before, and then a block.
type Row = [f32; TAPS - 1 + BLOCK];

/// Adds the row, weighed by the taps, to each sample of a block. Tap by tap over the whole block, so that the processor takes many samples at a time.
#[inline]
fn weigh(taps: &[f32; TAPS], row: &Row, out: &mut Block) {
    for (n, tap) in taps.iter().enumerate() {
        for (o, x) in out.iter_mut().zip(&row[TAPS - 1 - n..][..BLOCK]) {
            *o += tap * x;
        }
    }
}

/// Takes what was worked out at `BY` times the rate back to the rate.
#[derive(Clone)]
pub struct Down<const BY: usize> {
    taps: [[f32; TAPS]; BY],
    rows: [Row; BY],
}

impl<const BY: usize> Default for Down<BY> {
    fn default() -> Self {
        Self { taps: between::<BY>(), rows: [[0.0; TAPS - 1 + BLOCK]; BY] }
    }
}

impl<const BY: usize> Down<BY> {
    pub fn clear(&mut self) {
        self.rows = [[0.0; TAPS - 1 + BLOCK]; BY];
    }
    /// `x[p][i]`: of sample `i`, the part `p`.
    #[inline]
    pub fn block(&mut self, x: &[Block; BY]) -> Block {
        let mut out = [0.0; BLOCK];
        for (p, row) in self.rows.iter_mut().enumerate() {
            row.copy_within(BLOCK.., 0);
            row[TAPS - 1..].copy_from_slice(&x[p]);
            // The newest of the samples meets the first of the taps.
            weigh(&self.taps[BY - 1 - p], row, &mut out);
        }
        out
    }
}

/// Pushes a sound against a soft ceiling, about as loud before as after, worked out at four times the rate: grit that belongs to the note,
/// without the false tones beside it.
#[derive(Clone)]
pub struct Push {
    taps: [[f32; TAPS]; 4],
    row: Row,
    down: Down<4>,
}

impl Default for Push {
    fn default() -> Self {
        Self { taps: between::<4>(), row: [0.0; TAPS - 1 + BLOCK], down: Down::default() }
    }
}

impl Push {
    pub fn clear(&mut self) {
        self.row = [0.0; TAPS - 1 + BLOCK];
        self.down.clear();
    }
    pub fn block(&mut self, x: &mut Block, drive: f32) {
        let by = 1.0 + drive * drive * 40.0;
        let back = 1.0 / by.powf(0.62);
        self.row.copy_within(BLOCK.., 0);
        self.row[TAPS - 1..].copy_from_slice(x);
        let mut four = [[0.0; BLOCK]; 4];
        for (part, taps) in four.iter_mut().zip(&self.taps) {
            weigh(taps, &self.row, part);
            part.iter_mut().for_each(|x| *x = soft(*x * 4.0 * by) * back);
        }
        *x = self.down.block(&four);
    }
}

/// Smears a click into many, all as loud together as the one was.
pub struct Smear {
    line: Line,
    late: f32,
    by: f32,
}

impl Smear {
    pub fn new(seconds: f32, by: f32, rate: f32) -> Self {
        let late = (seconds * rate).round().max(1.0);
        Self { line: Line::new(late as usize + 4), late, by }
    }
    pub fn clear(&mut self) {
        self.line.clear();
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let back = self.line.back(self.late - 1.0);
        let into = x - back * self.by;
        self.line.push(into);
        back + into * self.by
    }
}
