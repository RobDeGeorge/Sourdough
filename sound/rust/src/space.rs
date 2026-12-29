//! The place you are standing in: first reflections, distinct echoes, then a smooth tail.
use crate::dsp::{Rng, BLOCK, TAU};

/// What the surroundings do to every sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Space {
    #[default]
    OpenAir,
    Forest,
    Lakeshore,
    DeepSnow,
    WoodenPorch,
    Room,
    Canyon,
    Rainforest,
    Farmyard,
    Cave,
}

struct Shape {
    size: f64,
    decay: f64,
    damp: f64,
    wet: f64,
    tone: f64,
    /// How many, from s, to s, level.
    taps: (usize, f64, f64, f64),
    /// Seconds, level, brightness in Hz.
    slaps: &'static [(f64, f64, f64)],
    air: f64,
}

impl Space {
    pub const ALL: [Space; 10] = [
        Space::OpenAir, Space::Forest, Space::Lakeshore, Space::DeepSnow, Space::WoodenPorch,
        Space::Room, Space::Canyon, Space::Rainforest, Space::Farmyard, Space::Cave,
    ];

    #[rustfmt::skip]
    fn shape(self) -> Shape {
        let s = |size, decay, damp, wet, tone, taps, slaps, air| Shape { size, decay, damp, wet, tone, taps, slaps, air };
        match self {
            Space::OpenAir => s(0.7, 0.5, 0.6, 0.1, 5000.0, (6, 0.004, 0.03, 0.5), &[], 1000.0),
            Space::Forest => s(1.25, 1.3, 0.62, 0.3, 4200.0, (26, 0.012, 0.19, 0.8), &[], 1500.0),
            Space::Lakeshore => s(1.6, 1.7, 0.7, 0.24, 3200.0, (12, 0.01, 0.12, 0.5), &[(0.41, 0.34, 2200.0), (0.63, 0.2, 1500.0), (0.98, 0.1, 1000.0)], 1100.0),
            Space::DeepSnow => s(0.5, 0.22, 0.85, 0.06, 1600.0, (4, 0.003, 0.02, 0.35), &[], 600.0),
            Space::WoodenPorch => s(0.32, 0.34, 0.5, 0.34, 6000.0, (14, 0.003, 0.034, 1.1), &[], 500.0),
            Space::Room => s(0.4, 0.55, 0.38, 0.36, 7500.0, (16, 0.004, 0.045, 1.0), &[], 260.0),
            Space::Canyon => s(2.1, 3.2, 0.42, 0.42, 4500.0, (8, 0.03, 0.2, 0.4), &[(0.36, 0.6, 3600.0), (0.71, 0.42, 2400.0), (1.12, 0.28, 1700.0), (1.6, 0.16, 1100.0)], 700.0),
            Space::Rainforest => s(1.1, 1.05, 0.74, 0.34, 3300.0, (30, 0.009, 0.16, 0.85), &[(0.29, 0.16, 1500.0)], 1300.0),
            Space::Farmyard => s(0.95, 0.6, 0.66, 0.17, 3800.0, (10, 0.008, 0.07, 0.55), &[(0.17, 0.22, 2300.0), (0.46, 0.1, 1300.0)], 900.0),
            Space::Cave => s(1.7, 5.0, 0.3, 0.6, 5200.0, (22, 0.008, 0.11, 0.9), &[(0.23, 0.3, 3000.0)], 220.0),
        }
    }
}

struct Comb {
    b: Vec<f32>,
    n: usize,
    i: usize,
    z: f64,
    y: f64,
    g: f64,
    w: f64,
}
struct Pass {
    b: Vec<f32>,
    i: usize,
}
struct Slap {
    t: usize,
    u: usize,
    g: f64,
    k: f64,
    l: f64,
    l2: f64,
    r: f64,
    r2: f64,
    p: f64,
}

pub(crate) struct Reverb {
    sr: f64,
    damp: f64,
    tk: f64,
    /// How much of each sound is sent here.
    pub wet: f64,
    /// Brightness of the quiet background in this place.
    pub air: f64,
    /// Seconds until the echo has died away.
    pub tail: f64,
    phase: f64,
    combs: [Comb; 8],
    passes: [Pass; 4],
    lp: f64,
    h: Vec<f32>,
    hi: usize,
    start: usize,
    taps: Vec<(usize, f64, f64)>,
    slaps: Vec<Slap>,
}

impl Reverb {
    pub fn new(space: Space, sr: f64) -> Self {
        let s = space.shape();
        let mut r = Rng::new(77);
        let at = |t: f64| ((t * sr).round() as usize).max(1);
        let (n, a, z, g) = s.taps;
        let taps = (0..n)
            .map(|i| {
                let u = (i as f64 + r.next()) / n as f64;
                let t = a + (z - a) * u.powf(1.3);
                let sign = if r.next() < 0.5 { -1.0 } else { 1.0 };
                let v = g / (n as f64).sqrt() * 0.18f64.powf(u) * sign * r.range(0.7, 1.3);
                let p = r.next();
                (at(t), v * p.sqrt() * 1.4, v * (1.0 - p).sqrt() * 1.4)
            })
            .collect();
        let mut j = 0.0;
        let combs = [1129.0, 1367.0, 1559.0, 1787.0, 1949.0, 2203.0, 2411.0, 2647.0].map(|x: f64| {
            let n = (x * s.size * sr / 44100.0).round() as usize;
            let c = Comb { b: vec![0.0; n + 32], n, i: 0, z: 0.0, y: 0.0, g: 10f64.powf(-3.0 * n as f64 / sr / s.decay), w: 0.11 + j * 0.037 };
            j += 1.0;
            c
        });
        let passes = [113.0, 173.0, 277.0, 389.0]
            .map(|x: f64| Pass { b: vec![0.0; (x * (0.6 + s.size * 0.4) * sr / 44100.0).round() as usize], i: 0 });
        let slaps = s.slaps.iter().enumerate()
            .map(|(i, &(t, g, f))| Slap { t: at(t), u: at(t + 0.013), g, k: 1.0 - (-TAU * f / sr).exp(), l: 0.0, l2: 0.0, r: 0.0, r2: 0.0, p: if i & 1 == 1 { 0.35 } else { -0.35 } })
            .collect();
        Reverb {
            sr,
            damp: s.damp,
            tk: 1.0 - (-TAU * s.tone / sr).exp(),
            wet: s.wet,
            air: s.air,
            tail: s.decay + 2.0,
            phase: 0.0,
            combs,
            passes,
            lp: 0.0,
            h: vec![0.0; ((sr * 2.0) as usize).next_power_of_two() + BLOCK],
            hi: 0,
            start: at(a + 0.3 * (z - a)),
            taps,
            slaps,
        }
    }

    pub fn render(&mut self, input: &[f32; BLOCK], left: &mut [f32; BLOCK], right: &mut [f32; BLOCK]) {
        self.phase += BLOCK as f64 / self.sr;
        let phase = self.phase;
        // slow drift keeps the tail from ringing like metal
        let sway = std::array::from_fn::<f64, 8, _>(|j| 8.0 + 7.0 * (TAU * phase * self.combs[j].w * 2.7).sin());
        // the whole block goes into the history first, so that each echo can be read in one go
        let (q, size) = (self.hi, self.h.len() - BLOCK);
        let mask = size - 1;
        for (h, x) in self.h[q..q + BLOCK].iter_mut().zip(input) {
            self.lp += (*x as f64 - self.lp) * self.tk;
            *h = (self.lp + 1e-15) as f32;
        }
        if q == 0 {
            self.h.copy_within(..BLOCK, size); // a copy past the end saves wrapping around while reading
        }
        self.hi = (q + BLOCK) & mask;
        let h = &self.h;
        let back = |d: usize| &h[q.wrapping_sub(d) & mask..][..BLOCK];
        for &(t, gl, gr) in &self.taps {
            let (gl, gr) = (gl as f32, gr as f32);
            for ((l, r), v) in left.iter_mut().zip(right.iter_mut()).zip(back(t)) {
                *l += v * gl;
                *r += v * gr;
            }
        }
        for o in &mut self.slaps {
            let (a, b) = (back(o.t), back(o.u));
            let (gl, gr) = (o.g * (1.0 - o.p) * 2.4, o.g * (1.0 + o.p) * 2.4);
            for i in 0..BLOCK {
                o.l += (a[i] as f64 - o.l) * o.k;
                o.r += (b[i] as f64 - o.r) * o.k;
                o.l2 += (o.l - o.l2) * o.k;
                o.r2 += (o.r - o.r2) * o.k;
                left[i] += (o.l2 * gl) as f32;
                right[i] += (o.r2 * gr) as f32;
            }
        }
        let start = back(self.start);
        for i in 0..BLOCK {
            let mut x = start[i] as f64;
            for o in &mut self.passes {
                let v = o.b[o.i] as f64;
                let y = v - x * 0.62;
                o.b[o.i] = (x + y * 0.62) as f32;
                x = y;
                o.i = if o.i + 1 == o.b.len() { 0 } else { o.i + 1 };
            }
            let (mut sum, mut l, mut r) = (0.0, 0.0, 0.0);
            for (j, o) in self.combs.iter_mut().enumerate() {
                let mut p = (o.i as f64 - o.n as f64 + sway[j]) as i64;
                if p < 0 {
                    p += o.b.len() as i64;
                }
                let v = o.b[p as usize] as f64;
                o.z += (v - o.z) * (1.0 - self.damp);
                o.y = o.z * o.g;
                sum += o.y;
                let v = if j & 2 == 2 { -v } else { v };
                if j & 1 == 1 { r += v } else { l += v }
            }
            sum *= 0.25;
            for (j, o) in self.combs.iter_mut().enumerate() {
                o.b[o.i] = (o.y - sum + if j & 2 == 2 { -x } else { x } + 1e-20) as f32;
                o.i = if o.i + 1 == o.b.len() { 0 } else { o.i + 1 };
            }
            left[i] += (l * 0.32) as f32;
            right[i] += (r * 0.32) as f32;
        }
    }
}
