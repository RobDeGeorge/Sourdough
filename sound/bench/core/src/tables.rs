//! Wavetables: rows of single waves that a layer can glide through. All are worked out here from formulas; none is a recording or
//! anybody else's table. Each is made the first time a sound that uses it is loaded, and then shared.
use crate::dsp::sine;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

pub const NAMES: &[&str] = &["basics", "pulse", "voices", "hollow", "metal", "glass", "growl", "choir", "jet", "laser", "fold", "broken"];
pub const WARPS: &[&str] = &["off", "sync", "bend", "squeeze", "mirror", "fm", "steps"];

const LONG: usize = 2048;
const FRAMES: usize = 16;
/// Each has half the overtones of the one before: 512 down to 2.
const SIZES: usize = 9;
const MOST: usize = 512;

pub struct Table(Vec<f32>);

static MADE: [OnceLock<Table>; NAMES.len()] = [const { OnceLock::new() }; NAMES.len()];

/// Asks for memory and takes a few milliseconds the first time.
pub fn make(n: usize) -> &'static Table {
    let n = n.min(NAMES.len() - 1);
    MADE[n].get_or_init(|| Table::new(n))
}

/// Only if it was made.
pub fn get(n: usize) -> Option<&'static Table> {
    MADE.get(n)?.get()
}

/// There, and back with `way` -1. Not scaled.
fn fft(re: &mut [f32], im: &mut [f32], way: f64) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        for k in 0..size / 2 {
            let a = -way * std::f64::consts::TAU * k as f64 / size as f64;
            let (c, s) = (a.cos() as f32, a.sin() as f32);
            for p in (k..n).step_by(size) {
                let q = p + size / 2;
                let (x, y) = (re[q] * c - im[q] * s, re[q] * s + im[q] * c);
                (re[q], im[q]) = (re[p] - x, im[p] - y);
                re[p] += x;
                im[p] += y;
            }
        }
        size *= 2;
    }
}

/// The same chance for the same numbers, 0 to 1.
fn chance(a: usize, b: usize) -> f32 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B9) ^ (b as u32).wrapping_mul(0x85EB_CA6B) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / 16_777_216.0
}

fn hump(x: f32, at: f32, wide: f32) -> f32 {
    (-((x - at) / wide).powi(2)).exp()
}

/// Between rows of numbers, `t` from 0 to 1.
fn along<const N: usize>(rows: &[[f32; N]], t: f32) -> [f32; N] {
    let at = t * (rows.len() - 1) as f32;
    let (i, part) = ((at as usize).min(rows.len() - 2), at - (at as usize).min(rows.len() - 2) as f32);
    std::array::from_fn(|n| rows[i][n] + (rows[i + 1][n] - rows[i][n]) * part)
}

/// How loud overtone `h` is in table `n` at `t`, and where it begins, in turns.
fn overtone(n: usize, h: usize, t: f32) -> (f32, f32) {
    let f = h as f32;
    let odd = (h % 2) as f32;
    match n {
        0 => {
            // Sine, triangle, saw, square.
            let one = if h == 1 { 1.0 } else { 0.0 };
            let tri = odd * 0.81 / (f * f) * if h % 4 == 3 { -1.0 } else { 1.0 };
            let [a] = along(&[[one], [tri], [0.64 / f], [odd * 1.27 / f]], t);
            (a, 0.0)
        }
        1 => ((PI * f * (0.5 - 0.47 * t)).sin() * 1.2 / f, 0.25),
        2 => {
            // Five vowels, sung at about 110 Hz.
            let [a, b, c] = along(&[[730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0], [570.0, 840.0, 2410.0], [300.0, 870.0, 2240.0]], t);
            let hz = f * 110.0;
            ((hump(hz, a, 130.0) + 0.6 * hump(hz, b, 170.0) + 0.35 * hump(hz, c, 260.0) + 0.05) / f.powf(0.35), 0.5 * chance(h, 1))
        }
        3 => (odd / f * (0.25 + 3.0 * hump(f.log2(), 1.0 + 5.0 * t, 0.7)), 0.0),
        4 => {
            // Overtones that crowd where the notes of a plate would lie.
            let near = [1.0, 2.76, 5.4, 8.93, 13.34, 18.64, 24.8, 31.9].iter().enumerate().map(|(i, r)| hump(f, r * (1.0 + 1.6 * t), 0.35 + 0.25 * i as f32) / (1.0 + i as f32 * (0.6 - 0.45 * t))).sum::<f32>();
            (near, chance(h, 2))
        }
        5 => {
            let there = if chance(h, 3) > 0.8 || h == 1 { 1.0 } else { 0.02 };
            (there * (0.15 / f + hump(f.log2(), 2.0 + 4.0 * t, 0.9) * f.powf(-0.3)), chance(h, 4))
        }
        6 => (1.0 / f.powf(0.8) * (0.08 + (PI * f * (0.06 + 0.24 * t)).cos().abs().powi(3)) * (1.0 + 2.0 * hump(f, 6.0 + 26.0 * t, 4.0)), 0.0),
        7 => {
            let at = t * 3.0;
            let i = (at as usize).min(2);
            let one = |s: usize| chance(h, 10 + s).powi(2);
            ((one(i) + (one(i + 1) - one(i)) * (at - i as f32)) / f.powf(0.75), chance(h, 5))
        }
        8 => ((0.2 + 0.8 * chance(h, 6)) * (f.powf(-0.9) * 0.6 + 0.5 * hump(f.log2(), 2.5 + 5.0 * t, 1.1) * f.powf(-0.4)), chance(h, 7)),
        _ => (0.0, 0.0),
    }
}

/// Those that are easier to draw than to add up; `x` from 0 to 1.
fn drawn(n: usize, x: f32, t: f32) -> f32 {
    match n {
        9 => sine(x + (0.02 + 1.1 * t * t) * sine(x * 3.0) + 0.25 * t * sine(x * 7.0)),
        10 => sine(sine(x) * (0.25 + 2.6 * t)),
        _ => {
            // A saw whose steps are shuffled more and more.
            let steps = 32.0;
            let i = (x * steps) as usize;
            let own = 1.0 - 2.0 * i as f32 / steps;
            own + (chance(i, 8) * 2.0 - 1.0 - own) * t
        }
    }
}

impl Table {
    fn new(n: usize) -> Self {
        let mut all = vec![0.0; LONG * FRAMES * SIZES];
        for frame in 0..FRAMES {
            let t = frame as f32 / (FRAMES - 1) as f32;
            let (mut re, mut im) = (vec![0.0f32; LONG], vec![0.0f32; LONG]);
            if n >= 9 {
                re.iter_mut().enumerate().for_each(|(i, v)| *v = drawn(n, i as f32 / LONG as f32, t));
                fft(&mut re, &mut im, 1.0);
            } else {
                for h in 1..=MOST {
                    let (loud, at) = overtone(n, h, t);
                    // As a sine that begins at `at`.
                    (re[h], im[h]) = (loud * (TAU * at).sin(), -loud * (TAU * at).cos());
                }
            }
            // All equally loud, whatever they are made of.
            let sum: f32 = (1..=MOST).map(|h| re[h] * re[h] + im[h] * im[h]).sum();
            let by = 0.5 * std::f32::consts::SQRT_2 / sum.sqrt().max(1e-9);
            for size in 0..SIZES {
                let (mut a, mut b) = (vec![0.0f32; LONG], vec![0.0f32; LONG]);
                let most = MOST >> size;
                for h in 1..=most {
                    // The last ones fade, or the edge rings.
                    let fade = ((most + 1 - h) as f32 / (most as f32 * 0.25)).min(1.0);
                    (a[h], b[h]) = (re[h] * by * fade, im[h] * by * fade);
                }
                fft(&mut a, &mut b, -1.0);
                all[(size * FRAMES + frame) * LONG..][..LONG].copy_from_slice(&a);
            }
        }
        Self(all)
    }

    /// The one that holds as many overtones as can be heard of a wave that goes round `fast` times a sample.
    pub fn size(fast: f32) -> usize {
        let most = 0.55 / fast.max(1e-6);
        (0..SIZES).find(|s| (MOST >> s) as f32 <= most).unwrap_or(SIZES - 1)
    }

    /// The two waves between which `place`, 0 to 1 along the table, lies.
    #[inline]
    pub fn between(&self, size: usize, place: f32) -> Between<'_> {
        let place = place.clamp(0.0, 1.0) * (FRAMES - 1) as f32;
        let row = (place as usize).min(FRAMES - 2);
        let wave = |row: usize| self.0[(size * FRAMES + row) * LONG..].first_chunk().unwrap_or(&[0.0; LONG]);
        Between { one: wave(row), two: wave(row + 1), down: place - row as f32 }
    }
}

pub struct Between<'a> {
    one: &'a [f32; LONG],
    two: &'a [f32; LONG],
    down: f32,
}

impl Between<'_> {
    #[inline]
    pub fn at(&self, x: f32) -> f32 {
        let at = x * LONG as f32;
        let i = at as usize & (LONG - 1);
        let (j, part) = ((i + 1) & (LONG - 1), at - (at as usize) as f32);
        let a = self.one[i] + (self.one[j] - self.one[i]) * part;
        let b = self.two[i] + (self.two[j] - self.two[i]) * part;
        a + (b - a) * self.down
    }
}

/// How much faster than its note a warped wave goes round at its quickest.
pub fn haste(warp: u32, by: f32) -> f32 {
    match warp {
        1 | 3 => 1.0 + 7.0 * by * by,
        2 => (3.0 * by).exp2(),
        4 => 1.0 + by,
        5 => 1.0 + 6.0 * by * by,
        _ => 1.0,
    }
}

/// Where in the wave to read at `x`, and how loud.
#[inline]
pub fn warped(warp: u32, by: f32, haste: f32, x: f32) -> (f32, f32) {
    match warp {
        // Begins anew each time the note does; the seam is closed softly.
        1 => ((x * haste).fract(), ((1.0 - x) * 14.0).min(1.0 - (1.0 - by * 8.0).max(0.0)).max((1.0 - by * 8.0).max(0.0)).min(1.0)),
        2 => (x.powf(haste), 1.0),
        3 => (((x - 0.5) * haste + 0.5).clamp(0.0, 0.999_9), 1.0),
        4 => (x + (1.0 - (2.0 * x - 1.0).abs() - x) * by, 1.0),
        5 => {
            let x = x + 0.48 * by * by * sine(x * 2.0);
            (x - x.floor(), 1.0)
        }
        6 => {
            let n = 96.0 * (0.03f32).powf(by);
            ((x * n).floor() / n, 1.0)
        }
        _ => (x, 1.0),
    }
}
