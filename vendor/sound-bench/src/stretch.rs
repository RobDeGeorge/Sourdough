//! Longer or shorter without higher or lower: a recording follows the tempo of a song.
//!
//! Voices, drums and single notes are played as they are, and now and then a little is left out or said twice, where it fits best (`Cuts`).
//! Chords and whole mixes are taken apart into their tones, which go on for as long as they are to (`Tones`). Where something strikes,
//! both let it pass at its own speed and make up for it in between, or drums would go soft.
use crate::layer::{BLOCK, Block};
use crate::sample::Take;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    Voice,
    Drums,
    Music,
}

pub struct Ask {
    pub rate: f32,
    /// Frames of the take that sound in one sample: its pitch.
    pub step: f64,
    /// Frames of the take that go by in one sample: its time.
    pub fast: f64,
    pub way: Way,
}

impl Ask {
    /// Seconds that something that strikes is let be before it and after it.
    fn lets(&self) -> (f64, f64) {
        match self.way {
            Way::Voice => (0.008, 0.02),
            Way::Drums => (0.008, 0.045),
            Way::Music => (0.025, 0.025),
        }
    }

    /// Where to read when the time stands at `time`; and where the strikes before and after lie, with what is let be around them.
    fn aim(&self, t: &Take, time: f64) -> Aim {
        let hz = self.rate as f64 * self.step;
        let (before, after) = self.lets();
        let (a, b) = (before * hz, after * hz);
        let v = self.fast / self.step;
        let n = t.strikes.partition_point(|s| *s as f64 - a * v <= time);
        let end = t.frames() as f64;
        let next = t.strikes.get(n).map(|s| *s as f64);
        let (till, to) = next.map_or((end, end), |s| (s - a * v, s - a));
        let (since, from) = match n.checked_sub(1).map(|n| t.strikes[n] as f64) {
            None => (0.0, 0.0),
            Some(s) => {
                // So near each other that there is hardly room between them: less of it is let be.
                let room = ((till - s) / v).min(to - s) - 0.004 * hz;
                let b = b.min(room).max(0.0);
                if time < s + b * v {
                    return Aim { at: s + (time - s) / v, held: true, from: s, to };
                }
                (s + b * v, s + b)
            }
        };
        let at = if till - since < 1.0 { time } else { from + (to - from) * (time - since) / (till - since) };
        Aim { at, held: false, from, to }
    }
}

struct Aim {
    at: f64,
    held: bool,
    /// What may be read just now without a strike being heard twice, or too early.
    from: f64,
    to: f64,
}

/// Places in a take where something strikes, in frames.
pub fn strikes(t: &Take) -> Vec<u32> {
    let wide = 1 + t.wide as usize;
    let hop = (t.rate / 250.0) as usize;
    let x = |i: usize| t.data[i * wide] as f32 + t.data[(i + 1) * wide - 1] as f32;
    let many = t.frames() / hop;
    let mut loud = Vec::with_capacity(many);
    for n in 0..many {
        let (from, mut sum) = ((n * hop).max(1), 0.0f32);
        for i in from..(n + 1) * hop {
            let d = x(i) - 0.9 * x(i - 1);
            sum += d * d;
        }
        loud.push(sum / hop as f32);
    }
    let most = loud.iter().copied().fold(0.0, f32::max);
    let db: Vec<f32> = loud.iter().map(|e| 10.0 * (e + most * 1e-5 + 1e-3).log10()).collect();
    let rise = |n: usize| db[n] - db[n.saturating_sub(8)..n.saturating_sub(1).max(1)].iter().copied().fold(-200.0, f32::max);
    let mut all: Vec<(u32, f32)> = Vec::new();
    for n in 2..many {
        let r = rise(n);
        if r < 6.0 || (n + 1 < many && rise(n + 1) > r) {
            continue;
        }
        // From where the steepest of it begins.
        let (from, to) = ((n - 1) * hop, (n + 1) * hop);
        let steep = |i: usize| (x(i.max(1)) - x(i.max(1) - 1)).abs();
        let top = (from..to).map(steep).fold(0.0, f32::max);
        let at = (from..to).find(|i| steep(*i) > 0.35 * top).unwrap_or(from).saturating_sub(hop / 5) as u32;
        match all.last_mut() {
            Some(last) if at < last.0 + (0.055 * t.rate) as u32 => {
                if r > last.1 {
                    *last = (at, r);
                }
            }
            _ => all.push((at, r)),
        }
    }
    all.into_iter().map(|s| s.0).collect()
}

/// How far what is read may run from where it should be, and how long one piece goes over into the next, in seconds.
const LOOSE: f64 = 0.015;
const OVER: f64 = 0.010;
/// What is compared to find a place that fits.
const LIKE: f64 = 0.018;

#[derive(Default)]
pub struct Cuts {
    place: f64,
    /// What is on its way out: where, how far it has gone, how long it takes, how alike both are.
    old: f64,
    gone: usize,
    long: usize,
    alike: f32,
}

impl Cuts {
    pub fn start(&mut self, t: &Take, ask: &Ask, time: f64) {
        *self = Self { place: ask.aim(t, time).at, ..Self::default() };
    }

    /// Between two places, the one from which it goes on most like it would from here.
    fn fits(&self, t: &Take, from: f64, to: f64) -> (f64, f32) {
        let wide = 1 + t.wide as usize;
        let x = |i: isize| if i < 0 || i as usize >= t.frames() { 0.0 } else { (t.data[i as usize * wide] as i32 + t.data[(i as usize + 1) * wide - 1] as i32) as f32 };
        const POINTS: usize = 160;
        let apart = ((LIKE * t.rate as f64) as usize / POINTS).max(1) as isize;
        let here = self.place.round() as isize;
        let mut like = [0.0; POINTS];
        like.iter_mut().enumerate().for_each(|(i, v)| *v = x(here + i as isize * apart));
        let own = like.iter().map(|v| v * v).sum::<f32>() + 1.0;
        let try_ = |at: isize| {
            let (mut both, mut its) = (0.0, 1.0);
            for (i, v) in like.iter().enumerate() {
                let y = x(at + i as isize * apart);
                both += v * y;
                its += y * y;
            }
            both / (own * its).sqrt()
        };
        let (first, last) = (from.round() as isize, to.round() as isize);
        let mut best = (first, f32::MIN);
        let coarse = ((t.rate / 12000.0) as isize).max(1);
        let mut at = first;
        while at <= last {
            let v = try_(at);
            if v > best.1 {
                best = (at, v);
            }
            at += coarse;
        }
        let near = best.0;
        for at in (near - coarse + 1).max(first)..=(near + coarse - 1).min(last) {
            let v = try_(at);
            if v > best.1 {
                best = (at, v);
            }
        }
        // The part of a frame stays, or it would be a little off each time.
        ((best.0 - here) as f64 + self.place, best.1)
    }

    pub fn run(&mut self, t: &Take, ask: &Ask, time: f64, out: &mut [Block; 2]) {
        let hz = ask.rate as f64 * ask.step;
        if self.gone >= self.long {
            let aim = ask.aim(t, time);
            let off = self.place - aim.at;
            let loose = LOOSE * hz;
            if aim.held {
                if off.abs() > 0.0015 * hz {
                    self.jump(aim.at, 0.0, (0.004 * ask.rate) as usize);
                }
            } else if off.abs() > loose || self.place + OVER * hz > aim.to || self.place < aim.from {
                let (from, to) = ((aim.at - loose).max(aim.from), (aim.at + loose).min(aim.to - 2.0 * OVER * hz));
                let (to_, alike) = if from < to { self.fits(t, from, to) } else { (aim.at, 0.0) };
                if (to_ - self.place).abs() > 0.5 {
                    self.jump(to_, alike.max(0.0), (OVER * ask.rate as f64) as usize);
                }
            }
        }
        for i in 0..BLOCK {
            let mut x = t.at(self.place);
            self.place += ask.step;
            if self.gone < self.long {
                let y = t.at(self.old);
                self.old += ask.step;
                let a = (self.gone as f32 + 0.5) / self.long as f32;
                let b = 1.0 - a;
                // As loud on the way as before and after, however alike they are.
                let by = 1.0 / (a * a + b * b + 2.0 * a * b * self.alike).sqrt();
                x = std::array::from_fn(|s| (x[s] * a + y[s] * b) * by);
                self.gone += 1;
            }
            (out[0][i], out[1][i]) = (x[0], x[1]);
        }
    }

    fn jump(&mut self, to: f64, alike: f32, long: usize) {
        (self.old, self.place, self.gone, self.long, self.alike) = (self.place, to, 0, long.max(1), alike);
    }
}

/// A Fourier transform of a fixed size, a power of two.
struct Fourier {
    turns: Vec<[f32; 2]>,
    swaps: Vec<u32>,
    window: Vec<f32>,
}

impl Fourier {
    fn new(n: usize) -> Self {
        let at = |i: usize| std::f64::consts::TAU * i as f64 / n as f64;
        Self {
            turns: (0..n / 2).map(|i| [at(i).cos() as f32, -at(i).sin() as f32]).collect(),
            swaps: (0..n as u32).map(|i| i.reverse_bits() >> (32 - n.trailing_zeros())).collect(),
            window: (0..n).map(|i| (0.5 - 0.5 * at(i).cos()) as f32).collect(),
        }
    }

    /// Forwards. Backwards is the same with both parts changed about.
    fn run(&self, x: &mut [[f32; 2]]) {
        let n = x.len();
        for (i, j) in self.swaps.iter().enumerate() {
            if (*j as usize) > i {
                x.swap(i, *j as usize);
            }
        }
        let mut half = 1;
        while half < n {
            let every = n / 2 / half;
            for part in x.chunks_exact_mut(2 * half) {
                let (a, b) = part.split_at_mut(half);
                for (i, (a, b)) in a.iter_mut().zip(b).enumerate() {
                    let w = self.turns[i * every];
                    let t = [b[0] * w[0] - b[1] * w[1], b[0] * w[1] + b[1] * w[0]];
                    *b = [a[0] - t[0], a[1] - t[1]];
                    *a = [a[0] + t[0], a[1] + t[1]];
                }
            }
            half *= 2;
        }
    }
}

/// 85 ms at 48 kHz.
fn size(rate: f32) -> usize {
    ((rate * 0.085) as usize).next_power_of_two().clamp(1024, 16384)
}

fn fourier(n: usize) -> &'static Fourier {
    static ALL: [OnceLock<Fourier>; 5] = [const { OnceLock::new() }; 5];
    ALL[n.trailing_zeros() as usize - 10].get_or_init(|| Fourier::new(n))
}

pub struct Tones {
    n: usize,
    sum: [Vec<f32>; 2],
    /// Left and right in one, as the two parts of one number.
    now: Vec<[f32; 2]>,
    was: Vec<[f32; 2]>,
    /// What was given out last, both sides, half of it: the other half says the same.
    last: [Vec<[f32; 2]>; 2],
    loud: Vec<f32>,
    at: usize,
    /// Where the last one was read.
    place: f64,
    fresh: bool,
}

/// The two sides out of what holds both.
fn sides(x: &[[f32; 2]], k: usize) -> [[f32; 2]; 2] {
    let (a, b) = (x[k], x[(x.len() - k) & (x.len() - 1)]);
    [[0.5 * (a[0] + b[0]), 0.5 * (a[1] - b[1])], [0.5 * (a[1] + b[1]), 0.5 * (b[0] - a[0])]]
}

impl Tones {
    /// Asks for memory, so not while it plays.
    pub fn new(rate: f32) -> Self {
        let n = size(rate);
        fourier(n);
        let half = || vec![[0.0; 2]; n / 2 + 1];
        Self { n, sum: [vec![0.0; n], vec![0.0; n]], now: vec![[0.0; 2]; n], was: vec![[0.0; 2]; n], last: [half(), half()], loud: vec![0.0; n / 2 + 1], at: 0, place: 0.0, fresh: true }
    }

    /// From a place on. What the pieces before would have left behind is put there, so that it begins with its first sample.
    pub fn start(&mut self, t: &Take, ask: &Ask, time: f64) {
        let (n, hop) = (self.n, self.n / 4);
        let w = &fourier(n).window;
        let from = ask.aim(t, time).at;
        for i in 0..n - hop {
            // The window falls to nothing at its ends, twice over: three pieces, each a hop further on.
            let had: f32 = (1..4).filter(|p| i + p * hop < n).map(|p| w[i + p * hop] * w[i + p * hop]).sum();
            let x = t.at(from + i as f64 * ask.step);
            (self.sum[0][i], self.sum[1][i]) = (x[0] * had / 1.5, x[1] * had / 1.5);
        }
        self.sum.iter_mut().for_each(|s| s[n - hop..].fill(0.0));
        (self.fresh, self.at, self.place) = (true, 0, from + (n / 2 - hop) as f64 * ask.step);
        self.piece(t, ask, time);
    }

    fn read(to: &mut [[f32; 2]], t: &Take, step: f64, middle: f64) {
        let f = fourier(to.len());
        let from = middle - (to.len() / 2) as f64 * step;
        for (i, (x, w)) in to.iter_mut().zip(&f.window).enumerate() {
            *x = t.at(from + i as f64 * step).map(|v| v * w);
        }
        f.run(to);
    }

    /// Adds one, a quarter of a window after the last.
    fn piece(&mut self, t: &Take, ask: &Ask, time: f64) {
        let (n, hop) = (self.n, self.n / 4);
        let middle = ask.aim(t, time + ask.fast * (n / 2) as f64).at;
        let on = hop as f64 * ask.step;
        if self.fresh {
            Self::read(&mut self.was, t, ask.step, self.place);
            for k in 0..=n / 2 {
                let s = sides(&self.was, k);
                (self.last[0][k], self.last[1][k]) = (s[0], s[1]);
            }
        }
        Self::read(&mut self.now, t, ask.step, middle);
        // Something strikes in it, and did not in the one before (but for its very end): its tones begin anew, all together.
        let struck = |p: f64| t.strikes.partition_point(|s| (*s as f64) < p + on);
        let anew = !self.fresh && struck(middle) > struck(self.place) && (middle - self.place - on).abs() > 0.5;
        // What it would have been, had it gone on from the last at its own speed: the difference is how far each tone must be turned.
        Self::read(&mut self.was, t, ask.step, middle - on);
        (self.fresh, self.place) = (false, middle);
        for k in 0..=n / 2 {
            let [l, r] = sides(&self.now, k);
            self.loud[k] = l[0] * l[0] + l[1] * l[1] + r[0] * r[0] + r[1] * r[1];
        }
        let low = (200.0 * n as f32 / ask.rate) as usize;
        let mut k = 0;
        while k <= n / 2 {
            // From here over the next top to the hollow behind it: one tone, and all of it turns alike.
            let mut top = k;
            while top < n / 2 && self.loud[top + 1] >= self.loud[top] {
                top += 1;
            }
            let mut end = top;
            while end < n / 2 && self.loud[end + 1] < self.loud[end] {
                end += 1;
            }
            let end = if end >= n / 2 { n / 2 + 1 } else { end.max(k + 1) };
            let mut by = [0.0f32; 2];
            for j in top.saturating_sub(1)..=(top + 1).min(n / 2) {
                let x = sides(&self.was, j);
                for s in 0..2 {
                    let (y, x) = (self.last[s][j], x[s]);
                    by[0] += y[0] * x[0] + y[1] * x[1];
                    by[1] += y[1] * x[0] - y[0] * x[1];
                }
            }
            let much = (by[0] * by[0] + by[1] * by[1]).sqrt();
            let by = if much < 1e-20 || (anew && top > low) { [1.0, 0.0] } else { [by[0] / much, by[1] / much] };
            for j in k..end {
                let x = sides(&self.now, j);
                for s in 0..2 {
                    self.last[s][j] = [x[s][0] * by[0] - x[s][1] * by[1], x[s][0] * by[1] + x[s][1] * by[0]];
                }
            }
            k = end;
        }
        // Back: left + i right, both parts changed about.
        for k in 0..=n / 2 {
            let (l, r) = (self.last[0][k], self.last[1][k]);
            self.now[k] = [l[1] + r[0], l[0] - r[1]];
            if k > 0 && k < n / 2 {
                self.now[n - k] = [r[0] - l[1], l[0] + r[1]];
            }
        }
        let f = fourier(n);
        f.run(&mut self.now);
        let by = 1.0 / (1.5 * n as f32);
        for (i, w) in f.window.iter().enumerate() {
            self.sum[0][i] += self.now[i][1] * w * by;
            self.sum[1][i] += self.now[i][0] * w * by;
        }
    }

    pub fn run(&mut self, t: &Take, ask: &Ask, time: f64, out: &mut [Block; 2]) {
        for i in 0..BLOCK {
            if self.at == self.n / 4 {
                for s in &mut self.sum {
                    s.copy_within(self.at.., 0);
                    s[self.n - self.at..].fill(0.0);
                }
                self.at = 0;
                self.piece(t, ask, time + i as f64 * ask.fast);
            }
            (out[0][i], out[1][i]) = (self.sum[0][self.at], self.sum[1][self.at]);
            self.at += 1;
        }
    }
}
