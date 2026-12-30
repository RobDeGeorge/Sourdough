//! Builds new sound from a model: fresh random noise shaped by the learned bands, plus sine waves that
//! follow the learned tones. Speed, pitch and brightness change independently.
use crate::{
    bank::{Model, Set},
    dsp::{lerp, Rng, BLOCK, TAU},
};
use std::{array::from_fn, sync::Arc};

pub(crate) const NB: usize = 40;
const SUB: usize = 64;
/// The noise strips are kept as whole numbers, this many to 1.0. That halves the memory they need, and
/// waiting for memory is a good part of the work. The rounding is 85 dB below the sound.
const NOISE: f64 = 6000.0;
const CN: usize = 131072;
/// Most stretches of sound one emitter can layer at once. A bird has a whole song waiting, note by note.
pub(crate) const MAX_PLAYS: usize = 48;
const MAX_RINGS: usize = 256;

fn erb(f: f64) -> f64 {
    21.4 * (1.0 + 0.00437 * f).log10()
}
fn unerb(e: f64) -> f64 {
    (10f64.powf(e / 21.4) - 1.0) / 0.00437
}

/// One long strip of noise per band, evened out so the learned shape is all that sets its level.
/// Shared by every sound; it depends only on the sample rate.
pub(crate) struct Carriers {
    noise: Vec<Vec<i16>>,
    level: [f32; 256],
    freq: [f64; NB],
    e0: f64,
    es: f64,
    /// Bands above these follow fast ticks (water, fire, grit).
    group: [usize; 2],
    pub sr: f64,
}

impl Carriers {
    pub fn levels() -> [f32; 256] {
        from_fn(|i| if i > 0 { 10f64.powf((i as f64 - 91.0) / 20.0) as f32 } else { 0.0 })
    }

    pub fn new(sr: f64) -> Arc<Self> {
        let e0 = erb(45.0);
        let es = (erb(16500.0) - e0) / (NB as f64 - 1.0);
        let freq: [f64; NB] = from_fn(|b| unerb(e0 + b as f64 * es));
        let above = |f: f64| freq.iter().position(|&x| x > f).unwrap_or(NB);
        let group = [above(1200.0), above(4000.0)];
        let mut r = Rng::new(12345);
        let (mut x, mut y) = (vec![0.0; CN], vec![0.0; CN]);
        for i in 0..CN {
            let a = (-2.0 * (1.0 - r.next()).ln()).sqrt();
            let t = TAU * r.next();
            x[i] = a * t.cos();
            y[i] = a * t.sin();
        }
        let turn: Vec<(f64, f64)> = (0..CN / 2).map(|k| (TAU / CN as f64 * k as f64).sin_cos()).collect();
        let boxed = ((128.0 / 44100.0 * sr).round() as usize).max(1);
        let smooth = |p: &[f64]| {
            let mut q = vec![0.0; CN];
            let mut v: f64 = p[..boxed].iter().sum();
            for i in 0..CN {
                q[(i + (boxed >> 1)) % CN] = v / boxed as f64;
                v += p[(i + boxed) % CN] - p[i];
            }
            q
        };
        let band = |b: usize| {
            let (mut re, mut im) = (vec![0.0; CN], vec![0.0; CN]);
            let lo = unerb(e0 + (b as f64 - 1.0) * es);
            let hi = unerb(e0 + (b as f64 + 1.0) * es);
            let from = ((lo * CN as f64 / sr) as i64).max(1) as usize;
            let to = (hi * CN as f64 / sr + 1.0).min(CN as f64 / 2.0 - 1.0);
            for i in from..=to as usize {
                let u = (erb(i as f64 * sr / CN as f64) - e0) / es - b as f64;
                if u.abs() < 1.0 {
                    let w = (u * TAU / 4.0).cos();
                    re[i] = x[i] * w;
                    im[i] = y[i] * w;
                }
            }
            fft(&mut re, &mut im, &turn);
            let mut p: Vec<f64> = re.iter().zip(&im).map(|(a, b)| a * a + b * b).collect();
            let m = p.iter().sum::<f64>() / CN as f64;
            p = smooth(&smooth(&p));
            let mut c: Vec<i16> =
                re.iter().zip(&p).map(|(a, q)| if m > 0.0 { (a * std::f64::consts::SQRT_2 / (q + m * 0.002).sqrt() * NOISE).round() as i16 } else { 0 }).collect();
            c.extend_from_within(..SUB);
            c
        };
        // browsers have no threads to share this work
        #[cfg(target_family = "wasm")]
        let noise = (0..NB).map(band).collect();
        #[cfg(not(target_family = "wasm"))]
        let noise = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..4).map(|j| { let band = &band; s.spawn(move || (j..NB).step_by(4).map(band).collect::<Vec<_>>()) }).collect();
            let mut parts: Vec<_> = jobs.into_iter().map(|j| j.join().expect("noise maker").into_iter()).collect();
            (0..NB).filter_map(|b| parts[b % 4].next()).collect()
        });
        Arc::new(Carriers { noise, level: Self::levels(), freq, e0, es, group, sr })
    }
}

fn fft(re: &mut [f64], im: &mut [f64], turn: &[(f64, f64)]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j ^= b;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let h = len / 2;
        for (re, im) in re.chunks_exact_mut(len).zip(im.chunks_exact_mut(len)) {
            let ((r0, r1), (i0, i1)) = (re.split_at_mut(h), im.split_at_mut(h));
            for k in 0..h {
                let (s, c) = turn[k * (n / len)];
                let (x, y) = (r1[k] * c - i1[k] * s, r1[k] * s + i1[k] * c);
                r1[k] = r0[k] - x;
                i1[k] = i0[k] - y;
                r0[k] += x;
                i0[k] += y;
            }
        }
        len *= 2;
    }
}

/// How to play a model. `rate` is speed and `pitch` is frequency.
#[derive(Clone, Copy)]
pub(crate) struct Opts {
    pub delay: f64,
    pub rate: f64,
    pub pitch: f64,
    pub gain: f64,
    pub pan: f64,
    pub fin: f64,
    pub fout: f64,
    /// How far each tone (a bubble, a drip) strays from its own pitch, as a share of it.
    pub scatter: f64,
    /// Cutoffs in Hz; 0 leaves the sound alone.
    pub lp: f64,
    pub hp: f64,
    pub damp: f64,
    pub body: f64,
    pub bus: Option<usize>,
    /// Other noise in each ear, for what is larger than a point: a wave along the whole shore.
    pub wide: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { delay: 0.0, rate: 1.0, pitch: 1.0, gain: 1.0, pan: 0.0, fin: 0.002, fout: 0.02, lp: 0.0, hp: 0.0, damp: 1.0, body: 1.0, scatter: 0.0, bus: None, wide: false }
    }
}

fn below(f: f64, lp: f64) -> f64 {
    if lp > 0.0 { 1.0 / (1.0 + (f / lp).powi(4)).sqrt() } else { 1.0 }
}
fn above(f: f64, hp: f64) -> f64 {
    if hp > 0.0 { 1.0 / (1.0 + (hp / f).powi(4)).sqrt() } else { 1.0 }
}

struct Ring {
    d: usize,
    n: i64,
    a: f64,
    c: f64,
    k2: f64,
    y1: f64,
    y2: f64,
    l: f64,
    r: f64,
}

/// A bubble of air under water: a tone that rises a little as it dies.
struct Bubble {
    d: usize,
    n: i64,
    w: f64,
    dw: f64,
    ph: f64,
    e: f64,
    k: f64,
    /// How far it has swelled, 0..1.
    on: f64,
    l: f64,
    r: f64,
}
const MAX_BUBBLES: usize = 48;

struct Play {
    set: usize,
    model: usize,
    u: f64,
    du: f64,
    d: i64,
    n: i64,
    q: i64,
    fi: f64,
    fo: f64,
    eq: [f32; NB],
    src: [f32; NB],
    off: [usize; NB],
    /// Where the right ear reads its noise, if it has its own.
    other: Option<[usize; NB]>,
    prev: [f32; NB],
    pitch: f64,
    l: f64,
    r: f64,
    bus: Option<usize>,
    tg: f64,
    lp: f64,
    tp: usize,
    eg: f64,
    uf: f64,
    df: f64,
    /// Fast level of the two upper groups, for each ear.
    st: [[f32; 2]; 2],
    hp: f64,
    scatter: f64,
    seed: f64,
    /// Phases of the tones sounding now.
    ph: Vec<(usize, f64)>,
}

pub(crate) struct Maker {
    pub sr: f64,
    c: Arc<Carriers>,
    pub sets: Vec<Set>,
    last: Vec<usize>,
    /// Live volume of each flowing layer.
    pub buses: Vec<f64>,
    plays: Vec<Play>,
    rings: Vec<Ring>,
    bubbles: Vec<Bubble>,
    /// Emptied phase lists, so that playing never asks the system for memory.
    spare: Vec<Vec<(usize, f64)>>,
}

const SEG: [usize; 2] = [32, 16];

impl Maker {
    pub fn new(c: Arc<Carriers>, sets: Vec<Set>, most: usize) -> Self {
        let phases = sets.iter().flat_map(|s| s.iter()).map(|m| m.tones.len()).max().unwrap_or(0);
        Maker {
            sr: c.sr,
            c,
            last: vec![usize::MAX; sets.len()],
            sets,
            buses: Vec::with_capacity(16),
            plays: Vec::with_capacity(most),
            rings: Vec::with_capacity(MAX_RINGS),
            bubbles: Vec::with_capacity(MAX_BUBBLES),
            spare: (0..most).map(|_| Vec::with_capacity(phases)).collect(),
        }
    }

    pub fn quiet(&self) -> bool {
        self.plays.is_empty() && self.rings.is_empty() && self.bubbles.is_empty()
    }

    pub fn silence(&mut self) {
        self.rings.clear();
        self.bubbles.clear();
        while let Some(mut p) = self.plays.pop() {
            p.ph.clear();
            self.spare.push(p.ph);
        }
    }

    pub fn model(&self, set: usize, i: usize) -> &Model {
        &self.sets[set][i]
    }

    /// Plays `dur` seconds of a model from `t0`.
    pub fn play(&mut self, r: &mut Rng, set: usize, model: usize, t0: f64, dur: f64, o: Opts) {
        let (m, k) = (&self.sets[set][model], &*self.c);
        let (rate, pitch, sr, s) = (o.rate, o.pitch, self.sr, m.s as f64);
        let len = dur.min(m.dur - t0) / rate;
        if len.is_nan() || len <= 0.004 {
            return;
        }
        let q = (len * sr / s).round();
        let g = o.gain * m.g;
        let src = from_fn(|b| ((erb(k.freq[b] / pitch) - k.e0) / k.es) as f32);
        let eq = from_fn(|b| (g * below(k.freq[b], o.lp) * above(k.freq[b], o.hp)) as f32);
        // both are always chosen, so that both engines make the same choices
        let [off, other]: [[usize; NB]; 2] = from_fn(|_| from_fn(|_| (r.next() * CN as f64) as usize));
        let (l, rr) = ((1.0 - o.pan).sqrt(), (1.0 + o.pan).sqrt());
        let delay = o.delay.max(0.0);
        // the thud of an impact: a few tones struck together that die away
        for md in &m.modes {
            let t = (md.at - t0) / rate;
            if t < -0.001 || t > len {
                continue;
            }
            let w = md.f * pitch;
            let d = md.d * o.damp;
            let a = md.a * o.gain * below(w, o.lp) * above(w, o.hp) * o.body;
            if a < 1e-5 || w > sr * 0.45 || self.rings.len() == MAX_RINGS {
                continue;
            }
            let (kk, ww) = ((-d / sr).exp(), TAU * w / sr);
            self.rings.push(Ring {
                d: ((delay + t.max(0.0)) * sr).round() as usize,
                n: (sr * 1.2).min(7.0 / d * sr) as i64,
                a: 0.0,
                c: 2.0 * kk * ww.cos(),
                k2: kk * kk,
                y1: a * (md.ph - ww).cos() / kk,
                y2: a * (md.ph - 2.0 * ww).cos() / (kk * kk),
                l,
                r: rr,
            });
        }
        let Some(ph) = self.spare.pop() else { return }; // every layer is busy
        self.plays.push(Play {
            set,
            model,
            u: t0 / m.hop,
            du: rate * s / (m.hop * sr),
            d: (delay * sr / s).round() as i64,
            n: 0,
            q: q as i64,
            fi: (o.fin * sr / s).max(1.0),
            fo: (q * 0.7).min(o.fout * sr / s).max(1.0),
            eq,
            src,
            off,
            other: o.wide.then_some(other),
            prev: [0.0; NB],
            pitch,
            l,
            r: rr,
            bus: o.bus,
            tg: o.gain,
            lp: o.lp,
            hp: o.hp,
            scatter: o.scatter,
            seed: if o.scatter > 0.0 { r.next() } else { 0.0 },
            tp: 0,
            eg: 0.0,
            uf: t0 * 44100.0 / 128.0,
            df: rate.clamp(0.88, 1.15) * s * 44100.0 / (128.0 * sr),
            st: [[1.0; 2]; 2],
            ph,
        });
    }

    /// A bubble of `f` Hz closes under water `delay` seconds from now. How fast it dies follows from its size, as in
    /// van den Doel, "Physically based models for liquid sounds" (2005): small ones are over at once, large ones hum.
    /// `rise` is about 0 deep down and 0.1 and more just under the surface, where it chirps.
    pub fn bubble(&mut self, delay: f64, f: f64, gain: f64, pan: f64, rise: f64) {
        if self.bubbles.len() == MAX_BUBBLES || f > self.sr * 0.2 || gain < 1e-5 {
            return;
        }
        let radius = 3.0 / f;
        let d = 0.13 / radius + 0.0072 * radius.powf(-1.5);
        let w = TAU * f / self.sr;
        self.bubbles.push(Bubble {
            d: (delay.max(0.0) * self.sr) as usize,
            n: (7.0 / d * self.sr) as i64,
            w,
            dw: w * rise * d / self.sr,
            ph: 0.0,
            e: gain,
            k: (-d / self.sr).exp(),
            on: 0.0,
            l: (1.0 - pan).sqrt(),
            r: (1.0 + pan).sqrt(),
        });
    }

    /// Something solid rings at `f` Hz and is down to a third after `long` seconds.
    pub fn ring(&mut self, delay: f64, f: f64, long: f64, gain: f64, pan: f64) {
        if self.rings.len() == MAX_RINGS || f > self.sr * 0.45 || gain < 1e-5 {
            return;
        }
        let (kk, w) = ((-1.0 / (long * self.sr)).exp(), TAU * f / self.sr);
        self.rings.push(Ring {
            d: (delay.max(0.0) * self.sr) as usize,
            n: (long * 7.0 * self.sr) as i64,
            a: 0.0,
            c: 2.0 * kk * w.cos(),
            k2: kk * kk,
            y1: -gain * w.sin() / kk,
            y2: -gain * (2.0 * w).sin() / (kk * kk),
            l: (1.0 - pan).sqrt(),
            r: (1.0 + pan).sqrt(),
        });
    }

    /// One of the first `n` models, but not the same one twice running.
    pub fn pick(&mut self, r: &mut Rng, set: usize, n: usize) -> usize {
        let mut i = r.below(n);
        for _ in 0..9 {
            if i != self.last[set] || n < 2 {
                break;
            }
            i = r.below(n);
        }
        self.last[set] = i;
        i
    }

    /// How loud a model is at one frame, squared, before its own gain.
    fn loud(&self, m: &Model, n: usize) -> f64 {
        let noise = m.env[n * NB..][..NB].iter().map(|&v| self.c.level[v as usize]).map(|v| v * v).sum::<f32>() as f64;
        let x = n as f64;
        let tones: f64 = m.tones.iter().take_while(|t| t.s <= x).filter(|t| t.e > x).map(|t| (t.a[n - t.s as usize] as f64).powi(2)).sum();
        noise + tones / (2.0 * m.g * m.g)
    }

    /// Where a model is loudest between two times, in seconds, then how loud it is there and on average.
    pub fn peak(&self, set: usize, i: usize, from: f64, to: f64) -> (f64, f64, f64) {
        let m = &self.sets[set][i];
        let end = m.env.len() / NB;
        let (a, b) = ((from / m.hop) as usize, ((to / m.hop) as usize).min(end));
        let (mut at, mut top, mut sum, mut count) = (a, 0.0, 0.0, 0.0);
        for n in (a..b).step_by(4) {
            let e = self.loud(m, n);
            sum += e;
            count += 1.0;
            if e > top {
                (at, top) = (n, e);
            }
        }
        (at as f64 * m.hop, top.sqrt() * m.g, (sum / f64::max(count, 1.0)).sqrt() * m.g)
    }

    /// Like `event`, but starting `lead` seconds before it gets loud, so that it is heard at once.
    pub fn burst(&mut self, r: &mut Rng, set: usize, lead: f64, o: Opts) {
        let i = self.pick(r, set, self.sets[set].len());
        let m = &self.sets[set][i];
        let end = m.env.len() / NB;
        let top = (0..end).step_by(4).map(|n| self.loud(m, n)).fold(0.0, f64::max);
        let on = (0..end).step_by(4).find(|&n| self.loud(m, n) > top * 0.05).unwrap_or(0) as f64 * m.hop;
        self.play(r, set, i, (on - lead).max(0.0), 99.0, o);
    }

    /// Plays a whole model chosen at random, but not the same one twice running.
    pub fn event(&mut self, r: &mut Rng, set: usize, o: Opts) {
        let n = self.sets[set].len();
        let mut i = r.below(n);
        for _ in 0..9 {
            if i != self.last[set] || n < 2 {
                break;
            }
            i = r.below(n);
        }
        self.last[set] = i;
        self.play(r, set, i, 0.0, 99.0, o);
    }

    /// Adds one block of sound. Nothing above `limit` Hz is needed.
    pub fn render(&mut self, r: &mut Rng, limit: f64, left: &mut [f32; BLOCK], right: &mut [f32; BLOCK]) {
        for j in (0..self.rings.len()).rev() {
            let q = &mut self.rings[j];
            if q.d >= BLOCK {
                q.d -= BLOCK;
                continue;
            }
            for i in q.d..BLOCK {
                let y = q.c * q.y1 - q.k2 * q.y2;
                q.y2 = q.y1;
                q.y1 = y;
                let v = if q.a < 22.0 { let v = y * q.a / 22.0; q.a += 1.0; v } else { y };
                left[i] = (left[i] as f64 + v * q.l) as f32;
                right[i] = (right[i] as f64 + v * q.r) as f32;
            }
            q.d = 0;
            q.n -= BLOCK as i64;
            if q.n < 0 {
                self.rings.swap_remove(j);
            }
        }
        for j in (0..self.bubbles.len()).rev() {
            let b = &mut self.bubbles[j];
            if b.d >= BLOCK {
                b.d -= BLOCK;
                continue;
            }
            // it closes within about one swing
            let swell = b.w / TAU;
            for i in b.d..BLOCK {
                b.on = (b.on + swell).min(1.0);
                let v = b.ph.sin() * b.e * b.on;
                b.ph += b.w;
                b.w += b.dw;
                b.e *= b.k;
                left[i] = (left[i] as f64 + v * b.l) as f32;
                right[i] = (right[i] as f64 + v * b.r) as f32;
            }
            b.d = 0;
            b.n -= BLOCK as i64;
            if b.n < 0 {
                self.bubbles.swap_remove(j);
            }
        }
        for j in (0..self.plays.len()).rev() {
            let p = &mut self.plays[j];
            let m = &self.sets[p.set][p.model];
            let bus = p.bus.map_or(1.0, |b| self.buses[b]);
            let mut done = false;
            for (l, rr) in left.chunks_exact_mut(m.s).zip(right.chunks_exact_mut(m.s)) {
                if p.d > 0 {
                    p.d -= 1;
                    continue;
                }
                done = p.step(m, &self.c, r, (bus, limit), l, rr);
                if done {
                    break;
                }
            }
            if done {
                let mut p = self.plays.swap_remove(j);
                p.ph.clear();
                self.spare.push(p.ph);
            }
        }
    }
}

// These three loops do most of the work. They are written so that the compiler can handle several samples
// at a time.

/// Adds noise at a level that starts at `g` and changes by `d` per sample.
#[inline]
fn shape(out: &mut [f32], noise: &[f32], g: f32, d: f32) {
    let mut level: [f32; 8] = from_fn(|i| g + d * i as f32);
    for (o, n) in out.as_chunks_mut::<8>().0.iter_mut().zip(noise.as_chunks::<8>().0) {
        *o = from_fn(|i| o[i] + n[i] * level[i]);
        level = level.map(|x| x + d * 8.0);
    }
}

/// The same for noise from the shared strips.
#[inline]
fn shape_strip(out: &mut [f32], strip: &[i16], g: f32, d: f32) {
    let (g, d) = (g / NOISE as f32, d / NOISE as f32);
    let mut level: [f32; 8] = from_fn(|i| g + d * i as f32);
    for (o, n) in out.as_chunks_mut::<8>().0.iter_mut().zip(strip.as_chunks::<8>().0) {
        *o = from_fn(|i| o[i] + n[i] as f32 * level[i]);
        level = level.map(|x| x + d * 8.0);
    }
}

#[inline]
fn add(out: &mut [f32], x: &[f32; SUB], g: f32) {
    for (o, x) in out.iter_mut().zip(x) {
        *o += x * g;
    }
}

/// Steers a group's fast level to follow the learned ticks.
#[allow(clippy::too_many_arguments)]
fn tick(t: &[f32], out: &mut [f32], v0: f64, v1: f64, f: &[f32], u: f64, du: f64, seg: usize, st: &mut f32) {
    let (per, n) = (128.0 / seg as f64, (t.len() / seg) as f64);
    let mut g0 = *st;
    for (s, (t, out)) in t.chunks_exact(seg).zip(out.chunks_exact_mut(seg)).enumerate() {
        let mut e = [0f32; 8];
        for t in t.as_chunks::<8>().0 {
            e = from_fn(|i| e[i] + t[i] * t[i]);
        }
        let e = (e.iter().sum::<f32>() as f64 / seg as f64).sqrt();
        let v = v0 + (v1 - v0) * (s as f64 + 0.5) / n;
        let x = ((u + du * (s as f64 + 0.5) / n) * per) as usize % f.len();
        let g1 = (f[x] as f64 * v / e.max(v * 0.3 + 1e-9)) as f32;
        shape(out, t, g0, (g1 - g0) / seg as f32);
        g0 = g1;
    }
    *st = g0;
}

impl Play {
    /// Renders the next few samples. True when the sound has ended.
    fn step(&mut self, m: &Model, c: &Carriers, r: &mut Rng, (bus, limit): (f64, f64), left: &mut [f32], right: &mut [f32]) -> bool {
        let s = m.s;
        let u1 = self.u + self.du;
        let i1 = (u1 as usize).min(m.n - 1);
        let i2 = (i1 + 1).min(m.n - 1);
        let x = (u1 - i1 as f64).min(1.0);
        let left_over = (self.q - self.n) as f64;
        let mut e = bus;
        if (self.n as f64) < self.fi {
            e *= ((self.n + 1) as f64 / (self.fi + 1.0) * TAU / 4.0).sin();
        }
        if left_over <= self.fo {
            e *= ((left_over - 1.0) / self.fo * TAU / 4.0).sin();
        }
        if !m.env.is_empty() {
            let (ea, eb) = (&m.env[i1 * NB..][..NB], &m.env[i2 * NB..][..NB]);
            let lv = |v: u8| c.level[v as usize] as f64;
            let mut out = [[0f32; SUB]; 2];
            let ears = if self.other.is_some() { 2 } else { 1 };
            let mut from = 0;
            // bands far above what gets through to the listener are not worth making
            let top = c.freq.partition_point(|&f| f < limit);
            for (grp, to) in [c.group[0], c.group[1], NB].into_iter().enumerate() {
                let mut mix = [[0f32; SUB]; 2];
                let (mut v0, mut v1) = (0.0, 0.0);
                for b in from..to {
                    let sb = self.src[b] as f64;
                    let mut g = 0.0;
                    if b < top && sb >= 0.0 && sb < NB as f64 {
                        let k = sb as usize;
                        let w = sb - k as f64;
                        let k1 = (k + 1).min(NB - 1);
                        g = if w < 0.01 {
                            lerp(lv(ea[k]), lv(eb[k]), x)
                        } else {
                            lerp(lerp(lv(ea[k]), lv(ea[k1]), w), lerp(lv(eb[k]), lv(eb[k1]), w), x)
                        };
                    }
                    g *= e * self.eq[b] as f64;
                    let g0 = self.prev[b] as f64;
                    self.prev[b] = g as f32;
                    let o = self.off[b];
                    self.off[b] = (o + s) % CN;
                    let o2 = self.other.as_mut().map(|other| {
                        let o = other[b];
                        other[b] = (o + s) % CN;
                        o
                    });
                    if g < 2e-6 && g0 < 2e-6 {
                        continue;
                    }
                    if grp > 0 {
                        v0 += g0 * g0;
                        v1 += g * g;
                    }
                    let d = ((g - g0) / s as f64) as f32;
                    shape_strip(&mut mix[0][..s], &c.noise[b][o..o + s], g0 as f32, d);
                    if let Some(o) = o2 {
                        shape_strip(&mut mix[1][..s], &c.noise[b][o..o + s], g0 as f32, d);
                    }
                }
                if grp == 0 {
                    out = mix;
                } else if v0 + v1 >= 1e-12 {
                    for ear in 0..ears {
                        tick(&mix[ear][..s], &mut out[ear][..s], v0.sqrt(), v1.sqrt(), &m.fine[grp - 1], self.uf, self.df, SEG[grp - 1], &mut self.st[ear][grp - 1]);
                    }
                }
                from = to;
            }
            add(left, &out[0], self.l as f32);
            add(right, &out[ears - 1], self.r as f32);
            self.uf += self.df;
        }
        if !m.tones.is_empty() {
            while self.tp < m.tones.len() && m.tones[self.tp].e < self.u - 2000.0 {
                self.tp += 1;
            }
            let eg = e * self.tg;
            for (k, t) in m.tones.iter().enumerate().skip(self.tp) {
                if t.s >= u1 {
                    break;
                }
                if t.e <= self.u {
                    continue;
                }
                // the golden ratio spreads the tones evenly, and the seed differs from step to step
                let own = self.pitch * (1.0 + self.scatter * (((self.seed + k as f64 * 0.618_034) % 1.0) * 2.0 - 1.0));
                let w = TAU / c.sr * own;
                let top = t.e - t.s - 0.001;
                let (y0, y1) = ((self.u - t.s).clamp(0.0, top), (u1 - t.s).clamp(0.0, top));
                let (p, q) = (y0 as usize, y1 as usize);
                let at = |v: &[f32], i: usize, y: f64| lerp(v[i] as f64, v[i + 1] as f64, y - i as f64);
                let (f0, f1) = (at(&t.f, p, y0) * w, at(&t.f, q, y1) * w);
                let cut = below(t.f[p] as f64 * own, self.lp) * above(t.f[p] as f64 * own, self.hp);
                let (a0, a1) = (at(&t.a, p, y0) * self.eg * cut, at(&t.a, q, y1) * eg * cut);
                let slot = self.ph.iter().position(|v| v.0 == k);
                let mut h = match slot {
                    Some(i) => self.ph[i].1,
                    None if t.ph >= 0.0 => t.ph + if y0 > 0.5 { TAU * t.f[0] as f64 * y0 * m.hop } else { 0.0 },
                    None => r.next() * TAU,
                };
                if f1 < TAU / 2.0 * 0.95 {
                    if self.scatter > 0.0 {
                        // bubbles come in hundreds, so these turn a pointer instead of asking for each sine
                        let (mut y, mut x) = h.sin_cos();
                        let (mut dy, mut dx) = f0.sin_cos();
                        let (ey, ex) = ((f1 - f0) / s as f64).sin_cos();
                        let da = (a1 - a0) / s as f64;
                        let mut a = a0;
                        for (l, r) in left[..s].iter_mut().zip(&mut right[..s]) {
                            *l += (y * a * self.l) as f32;
                            *r += (y * a * self.r) as f32;
                            a += da;
                            (x, y) = (x * dx - y * dy, x * dy + y * dx);
                            (dx, dy) = (dx * ex - dy * ey, dx * ey + dy * ex);
                        }
                        h += s as f64 * f0 + (f1 - f0) * (s as f64 - 1.0) / 2.0;
                    } else {
                      for i in 0..s {
                        let v = i as f64 / s as f64;
                        let y = h.sin() * (a0 + (a1 - a0) * v);
                        h += f0 + (f1 - f0) * v;
                        left[i] = (left[i] as f64 + y * self.l) as f32;
                        right[i] = (right[i] as f64 + y * self.r) as f32;
                      }
                    }
                }
                h %= TAU;
                match slot {
                    // over for good: keep the list short
                    Some(i) if u1 >= t.e => drop(self.ph.swap_remove(i)),
                    None if u1 >= t.e => {}
                    Some(i) => self.ph[i].1 = h,
                    None => self.ph.push((k, h)),
                }
            }
            self.eg = eg;
        }
        self.u = u1;
        self.n += 1;
        self.n >= self.q
    }
}

/// Endless texture: overlapping stretches from random places, each at its own speed and pitch.
pub(crate) struct Flow {
    set: usize,
    bus: usize,
    o: Weave,
    wait: f64,
    first: bool,
    last: Option<(usize, f64)>,
}

/// How a [`Flow`] overlaps: shortest and longest stretch, crossfade (seconds) and variation.
#[derive(Clone, Copy)]
pub(crate) struct Weave {
    pub lo: f64,
    pub hi: f64,
    pub x: f64,
    pub sway: f64,
}
pub(crate) const WEAVE: Weave = Weave { lo: 2.2, hi: 4.5, x: 0.45, sway: 0.03 };

impl Flow {
    pub fn new(k: &mut Maker, set: usize, o: Weave) -> Self {
        k.buses.push(0.0);
        Flow { set, bus: k.buses.len() - 1, o, wait: 0.0, first: true, last: None }
    }

    pub fn step(&mut self, k: &mut Maker, r: &mut Rng, dt: f64, gain: f64, q: Opts, side: f64) {
        let now = &mut k.buses[self.bus];
        *now += (gain - *now) * if self.first { 1.0 } else { 0.04 };
        if gain < 1e-3 && *now < 1e-3 {
            return;
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return;
        }
        let o = self.o;
        let rate = q.rate * r.range(1.0 - o.sway * 2.0, 1.0 + o.sway * 2.0);
        let (mut m, mut t, mut d);
        let mut tries = 0;
        loop {
            m = r.below(k.sets[self.set].len());
            let dur = k.model(self.set, m).dur;
            d = r.range(o.lo, o.hi).min(dur * 0.8 / rate);
            t = r.next() * (dur - d * rate);
            match self.last {
                Some((lm, lt)) if lm == m && (lt - t).abs() < d * 0.5 && tries < 10 => tries += 1,
                _ => break,
            }
        }
        self.last = Some((m, t));
        let x = o.x.min(d * 0.4);
        let pitch = q.pitch * r.range(1.0 - o.sway, 1.0 + o.sway);
        let fin = if self.first { 0.3 } else { x };
        let pan = (side + q.pan * 0.5).clamp(-0.96, 0.96);
        k.play(r, self.set, m, t, d * rate, Opts { rate, pitch, fin, fout: x, bus: Some(self.bus), pan, ..q });
        self.wait = d - x;
        self.first = false;
    }
}
