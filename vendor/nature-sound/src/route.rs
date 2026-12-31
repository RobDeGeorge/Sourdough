//! What [`rays`](crate::rays) found, made audible: the time a sound takes, the dullness round a corner, single echoes from
//! where they bounce, and the tail of the place. Everything glides; memory is only asked for on the game's side.
use crate::dsp::{lerp, BLOCK, TAU};
use crate::rays::{Heard, Room, AIR, ECHOES, WATER};

/// One way to the ear, as the mixer needs it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Leg {
    /// Seconds.
    pub delay: f32,
    pub from: [f32; 3],
    /// What corner or wall leave of it, without what distance takes: low, middle, high.
    pub keeps: [f32; 3],
}

/// All the ways of one sound. Made by [`Paths::from`] from what a [`Tracer`](crate::rays::Tracer) says of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paths {
    pub(crate) direct: Leg,
    pub(crate) echoes: [Leg; ECHOES],
    pub(crate) count: usize,
    /// Past whatever is done to the rest: `Place::aside`.
    pub(crate) aside: bool,
}

impl Paths {
    /// As a diver hears it: four times as soon, dull, and from nowhere in particular, for sound under water comes to
    /// both ears at once. `source` says whether what sounds is under water as well; hardly anything gets through the surface.
    pub fn under_water(mut self, source: bool) -> Self {
        let through = if source { [0.9, 0.35, 0.08] } else { [0.22, 0.07, 0.008] };
        for l in std::iter::once(&mut self.direct).chain(&mut self.echoes) {
            l.delay *= AIR / WATER;
            l.from = [0.0, 1.0, 0.0];
            l.keeps = std::array::from_fn(|b| l.keeps[b] * through[b]);
        }
        self
    }

    /// What sounds in the water a diver's ears are in: at once, near, clear and from no side, and past all that the game does to what
    /// comes from above.
    pub fn beneath(self) -> Self {
        let mut p = self.under_water(true);
        p.direct.keeps = [1.0, 0.9, 0.6];
        // Its echoes come so soon that they are one with it.
        Paths { count: 0, aside: true, ..p }
    }
}

impl From<&Heard> for Paths {
    fn from(h: &Heard) -> Self {
        let leg = |a: &crate::rays::Arrival| {
            let far = (a.delay * AIR).max(1.0);
            let ok = a.delay.is_finite() && a.gain.iter().chain(&a.from).all(|x| x.is_finite());
            if ok { Leg { delay: a.delay.clamp(0.0, LONGEST), from: a.from, keeps: a.gain.map(|g| (g * far).clamp(0.0, 1.0)) } } else { Leg::default() }
        };
        let mut p = Paths { direct: leg(&h.direct), count: h.echoes.len().min(ECHOES), ..Default::default() };
        for (to, (from, _)) in p.echoes.iter_mut().zip(&h.echoes) {
            *to = leg(from);
        }
        p
    }
}

/// Further than so many seconds nothing is late: 400 metres.
pub(crate) const LONGEST: f32 = 1.2;
const TAPS: usize = 10;
/// A source that nears or leaves changes in pitch, by this much at most: 30 metres a second.
const SHIFT: f64 = 0.09;

#[derive(Clone, Copy, Default)]
struct Tap {
    leg: Leg,
    wanted: bool,
    delay: f64,
    /// Left and right, now and next.
    now: [f64; 2],
    aim: [f64; 2],
    cut: f64,
    z: f64,
}

/// One sound's memory of itself, and what is read from it.
pub(crate) struct Route {
    line: Vec<[f32; 2]>,
    at: usize,
    pub paths: Paths,
    /// Of the sound itself: seconds, and how much is let through while its delay jumps.
    delay: f64,
    open: f64,
    fresh: bool,
    taps: [Tap; TAPS],
    /// Blocks since its voice fell silent.
    pub still: u32,
}

/// The one pole that leaves `high` of 4000 Hz where `middle` is left of 1000, in Hz.
fn cut_of(keeps: [f32; 3]) -> f64 {
    let (m, h) = (keeps[1].max(1e-6) as f64, keeps[2].max(1e-7) as f64);
    let ratio = (h / m).clamp(0.02, 0.995);
    (4000.0 * ratio / (1.0 - ratio * ratio).sqrt()).clamp(120.0, 20000.0)
}

impl Route {
    pub fn new(sr: f64) -> Self {
        let long = ((LONGEST as f64 + 0.05) * sr) as usize + 2 * BLOCK;
        Route { line: vec![[0.0; 2]; long.next_power_of_two()], at: 0, paths: Paths::default(), delay: 0.0, open: 1.0, fresh: true, taps: [Tap::default(); TAPS], still: 0 }
    }

    /// Every echo goes on as the same one where it can, so that none jumps.
    pub fn take(&mut self, paths: Paths) {
        self.paths = paths;
        self.taps.iter_mut().for_each(|t| t.wanted = false);
        for e in &paths.echoes[..paths.count] {
            let near = |t: &Tap| (t.leg.delay - e.delay).abs() < 0.006 && t.leg.from.iter().zip(e.from).map(|(a, b)| a * b).sum::<f32>() > 0.8;
            let same = self.taps.iter().position(|t| !t.wanted && t.now[0] + t.now[1] > 1e-5 && near(t));
            let free = || self.taps.iter().position(|t| !t.wanted && t.now[0] + t.now[1] <= 1e-5);
            let fresh = same.is_none();
            let Some(i) = same.or_else(free) else { continue };
            let t = &mut self.taps[i];
            if fresh {
                *t = Tap { delay: e.delay as f64, cut: cut_of(e.keeps), ..Tap::default() };
            }
            (t.leg, t.wanted) = (*e, true);
        }
    }

    /// How long until the last of it is out, in seconds.
    pub fn longest(&self) -> f64 {
        self.taps.iter().filter(|t| t.wanted).map(|t| t.delay).fold(self.delay, f64::max)
    }

    /// Writes a block down and gives it back as late as it is heard. What each echo adds goes into `mix`.
    /// `loud` says for so many metres and that direction how loud left and right would be.
    pub fn run(&mut self, sr: f64, k: f64, a: &mut [f32; BLOCK], b: &mut [f32; BLOCK], quiet: bool, loud: impl Fn(f32, [f32; 3]) -> [f64; 2], mix: &mut [[f32; BLOCK]; 2]) {
        let mask = self.line.len() - 1;
        for i in 0..BLOCK {
            self.line[(self.at + i) & mask] = [a[i], b[i]];
        }
        let (line, at) = (&self.line, self.at);
        let read = |i: usize, late: f64| {
            let (n, f) = (late as usize, late.fract() as f32);
            let (x, y) = (line[(at + i).wrapping_sub(n) & mask], line[(at + i).wrapping_sub(n + 1) & mask]);
            [x[0] + (y[0] - x[0]) * f, x[1] + (y[1] - x[1]) * f]
        };
        let most = SHIFT * BLOCK as f64 / sr;

        let want = self.paths.direct.delay as f64;
        let was = (self.delay, self.open);
        if std::mem::take(&mut self.fresh) {
            (self.delay, self.open) = (want, 1.0);
        } else if (want - self.delay).abs() > 0.03 {
            // somewhere else all of a sudden: out, over, and in again
            self.open += (0.0 - self.open) * (k * 2.0).min(1.0);
            if self.open < 0.02 {
                self.delay = want;
            }
        } else {
            self.delay += ((want - self.delay) * k).clamp(-most, most);
            self.open += (1.0 - self.open) * k;
        }
        let from = if was.0 == 0.0 || (was.0 - self.delay).abs() > 0.03 { self.delay } else { was.0 };
        for i in 0..BLOCK {
            let u = i as f64 / BLOCK as f64;
            let [x, y] = read(i, lerp(from, self.delay, u) * sr);
            let g = lerp(was.1, self.open, u) as f32;
            (a[i], b[i]) = (x * g, y * g);
        }

        for t in &mut self.taps {
            let keeps = t.leg.keeps[1] as f64;
            let next = if t.wanted && !quiet { loud(t.leg.delay * AIR, t.leg.from).map(|g| g * keeps) } else { [0.0; 2] };
            t.aim = next;
            if t.now == [0.0; 2] && next == [0.0; 2] {
                continue;
            }
            let (was, late) = (t.now, t.delay);
            for (n, a) in t.now.iter_mut().zip(t.aim) {
                *n += (a - *n) * k;
                if *n < 1e-7 && a == 0.0 {
                    *n = 0.0;
                }
            }
            t.delay += ((t.leg.delay as f64 - t.delay) * k).clamp(-most, most);
            t.cut += (cut_of(t.leg.keeps) - t.cut) * k;
            let c = 1.0 - (-TAU * t.cut.min(sr * 0.45) / sr).exp();
            for i in 0..BLOCK {
                let u = i as f64 / BLOCK as f64;
                let [x, y] = read(i, lerp(late, t.delay, u) * sr);
                t.z += ((x + y) as f64 * 0.5 - t.z) * c;
                mix[0][i] += (t.z * lerp(was[0], t.now[0], u)) as f32;
                mix[1][i] += (t.z * lerp(was[1], t.now[1], u)) as f32;
            }
            t.z += 1e-20;
        }
        self.at = (self.at + BLOCK) & mask;
    }

    /// What is left of the sound itself: how loud, and the pole that makes it dull, in Hz.
    pub fn keeps(&self) -> (f64, f64) {
        let k = self.paths.direct.keeps;
        // a pole at `cut` takes some of the middle as well; that has been counted once already
        (lerp(k[0] as f64, k[1] as f64, 0.5), cut_of(k))
    }
}

const LINES: usize = 12;

/// Twelve ways round a place that feed one another. How long they are is how large it sounds, however soon it dies away.
struct Rounds {
    lines: [Vec<f32>; LINES],
    at: [usize; LINES],
    low: [f64; LINES],
    high: [f64; LINES],
    /// How much of the tail is from these, 0..1.
    share: f64,
}

impl Rounds {
    fn new(sr: f64, ms: [f64; LINES], share: f64) -> Self {
        Rounds { lines: ms.map(|m| vec![0.0; (m * 0.001 * sr) as usize | 1]), at: [0; LINES], low: [0.0; LINES], high: [0.0; LINES], share }
    }

    /// Glides to its new share.
    fn share(&mut self, to: f64, k: f64) -> (f64, f64) {
        let was = self.share;
        self.share += (to - was) * k;
        if (to - self.share).abs() < 1e-3 {
            self.share = to;
        }
        (was, self.share)
    }

    /// What is no longer heard is forgotten, or it would come back with the next visit.
    fn forget(&mut self) {
        self.lines.iter_mut().for_each(|l| l.fill(0.0));
        (self.low, self.high) = ([0.0; LINES], [0.0; LINES]);
    }

    fn run(&mut self, sr: f64, decay: [f64; 3], input: &[f64; BLOCK], level: (f64, f64), left: &mut [f32; BLOCK], right: &mut [f32; BLOCK]) {
        let c1 = 1.0 - (-TAU * 500.0 / sr).exp();
        let c2 = 1.0 - (-TAU * 2500.0 / sr).exp();
        let g: [[f64; 3]; LINES] = std::array::from_fn(|j| decay.map(|d| 10f64.powf(-3.0 * self.lines[j].len() as f64 / sr / d)));
        // so that one full click of energy comes back as one, whatever its length: the lines lose (1 - g^2) at each pass
        let lost = (g.iter().map(|g| 1.0 - g[1] * g[1]).sum::<f64>() / LINES as f64).max(1e-4);
        let out = (lost / LINES as f64).sqrt() * std::f64::consts::SQRT_2;
        for (i, x) in input.iter().enumerate() {
            let (mut v, mut sum) = ([0.0; LINES], 0.0);
            let (mut l, mut r) = (0.0, 0.0);
            for j in 0..LINES {
                let s = self.lines[j][self.at[j]] as f64;
                // three pitches, each with its own loss
                self.low[j] += (s - self.low[j]) * c1;
                self.high[j] += (s - self.high[j]) * c2;
                let y = self.low[j] * g[j][0] + (self.high[j] - self.low[j]) * g[j][1] + (s - self.high[j]) * g[j][2];
                v[j] = y;
                sum += y;
                let y = if j & 2 == 2 { -s } else { s };
                if j & 1 == 1 { r += y } else { l += y }
            }
            sum *= 2.0 / LINES as f64;
            for j in 0..LINES {
                self.lines[j][self.at[j]] = (v[j] - sum + if j % 3 == 1 { -x } else { *x }) as f32;
                self.at[j] = if self.at[j] + 1 == self.lines[j].len() { 0 } else { self.at[j] + 1 };
            }
            let e = out * lerp(level.0, level.1, i as f64 / BLOCK as f64);
            left[i] += (l * e) as f32;
            right[i] += (r * e) as f32;
        }
    }
}

/// The tail of a real place. Its length in three pitches, its loudness and its beginning glide while it sounds.
pub(crate) struct Hall {
    sr: f64,
    /// Of a hall or a cave, and of a room one lives in: there the walls are near and answer at once, and close together.
    wide: Rounds,
    small: Rounds,
    early: Vec<f32>,
    start: usize,
    /// How much it is there at all, 0..1.
    pub on: f64,
    pub on_aim: f64,
    level: f64,
    decay: [f64; 3],
    wait: f64,
    pub room: Room,
}

/// 1 for a small room that is soon silent, 0 for all others. Short rounds that ring for long would whistle.
fn small(r: &Room) -> f64 {
    let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    (ease((4.5 - r.path) / 1.5) * ease((1.2 - r.decay[1]) / 0.4)) as f64
}

impl Hall {
    pub fn new(sr: f64) -> Self {
        Hall {
            sr,
            // lengths that share no factor, in ms
            wide: Rounds::new(sr, [17.3, 20.9, 24.7, 28.1, 32.3, 36.7, 41.9, 46.3, 51.7, 57.9, 64.1, 71.3], 1.0),
            small: Rounds::new(sr, [3.1, 4.7, 6.1, 7.9, 9.7, 11.3, 13.1, 14.9, 16.7, 18.7, 20.9, 23.3], 0.0),
            early: vec![0.0; ((0.2 * sr) as usize).next_power_of_two()],
            start: 0,
            on: 0.0,
            on_aim: 0.0,
            level: 0.0,
            decay: [0.3; 3],
            wait: 0.01,
            room: Room::default(),
        }
    }

    pub fn render(&mut self, k: f64, input: &[f32; BLOCK], left: &mut [f32; BLOCK], right: &mut [f32; BLOCK]) {
        // the place itself changes more slowly than what moves in it
        let slow = k * 0.25;
        self.on += (self.on_aim - self.on) * k;
        let r = &self.room;
        for (d, to) in self.decay.iter_mut().zip(r.decay) {
            *d += ((to as f64).clamp(0.08, 20.0) - *d) * slow;
        }
        let was = self.level;
        self.level += ((r.level[1] as f64).clamp(0.0, 3.0) - self.level) * slow;
        self.wait += ((r.path as f64 / AIR as f64).clamp(0.002, 0.15) - self.wait) * slow;
        let near = small(r);
        if self.on < 1e-4 && self.on_aim == 0.0 {
            return;
        }
        let mask = self.early.len() - 1;
        let wait = (self.wait * self.sr) as usize;
        let mut x = [0.0; BLOCK];
        for (x, new) in x.iter_mut().zip(input) {
            self.early[self.start] = new + 1e-20;
            *x = self.early[self.start.wrapping_sub(wait) & mask] as f64;
            self.start = (self.start + 1) & mask;
        }
        for (rounds, share) in [(&mut self.wide, 1.0 - near), (&mut self.small, near)] {
            let (before, now) = rounds.share(share, slow);
            if before.max(now) > 0.0 {
                rounds.run(self.sr, self.decay, &x, (was * self.on * before.sqrt(), self.level * self.on * now.sqrt()), left, right);
                // After its last block, which still wrote into it.
                if now == 0.0 {
                    rounds.forget();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The energy of a click's tail, and how long it takes to fall by 60 dB.
    fn click(decay: f32, level: f32) -> (f64, f64) {
        let (energy, long, _) = click_in(decay, level, 3.0);
        (energy, long)
    }

    /// The same in a place whose walls are so far apart, and how much of it is there within 30 ms.
    fn click_in(decay: f32, level: f32, path: f32) -> (f64, f64, f64) {
        let mut h = Hall::new(48000.0);
        h.room = Room { decay: [decay; 3], level: [level; 3], path, open: 0.0 };
        h.on_aim = 1.0;
        let (mut a, mut b) = ([0.0; BLOCK], [0.0; BLOCK]);
        (0..3000).for_each(|_| h.render(0.06, &[0.0; BLOCK], &mut a, &mut b));
        let mut all = Vec::new();
        for n in 0..(decay * 1.2 * 375.0) as usize {
            let mut x = [0.0; BLOCK];
            x[0] = (n == 0) as u8 as f32;
            (a, b) = ([0.0; BLOCK], [0.0; BLOCK]);
            h.render(0.06, &x, &mut a, &mut b);
            all.push(a.iter().chain(&b).map(|v| (v * v) as f64).sum::<f64>());
        }
        let whole = all.iter().sum::<f64>();
        // what is still to come, from 5 to 35 dB down
        let when = |db: f64| {
            let mut left = whole;
            all.iter().position(|e| { left -= e; left < whole * 10f64.powf(-db / 10.0) }).unwrap() as f64 * BLOCK as f64 / 48000.0
        };
        let soon = all[..(0.03 * 375.0) as usize].iter().sum::<f64>() / whole;
        (whole / 2.0, (when(35.0) - when(5.0)) * 2.0, soon)
    }

    #[test]
    fn the_tail_is_as_long_and_as_loud_as_the_place() {
        for (decay, level) in [(0.4, 0.5), (1.5, 1.0), (5.0, 0.3)] {
            let (energy, long) = click(decay, level);
            assert!((long / decay as f64 - 1.0).abs() < 0.1, "{decay} s became {long}");
            let db = 10.0 * (energy / (level * level) as f64).log10();
            assert!(db.abs() < 1.5, "{decay} s: {db} dB from as loud as it should be");
        }
    }

    #[test]
    fn a_small_room_answers_at_once() {
        let (energy, long, soon) = click_in(0.45, 1.0, 2.2);
        assert!((long / 0.45 - 1.0).abs() < 0.12, "0.45 s became {long}");
        assert!((10.0 * energy.log10()).abs() < 1.5, "energy {energy}");
        let (_, _, hall) = click_in(0.45, 1.0, 9.0);
        println!("within 30 ms: {soon:.2} of it in a room, {hall:.2} in a hall");
        assert!(soon > 0.4 && soon > 3.0 * hall, "within 30 ms {soon} of it, in a hall {hall}");
    }

    #[test]
    fn from_the_room_into_the_hall_nothing_jumps() {
        let mut h = Hall::new(48000.0);
        (h.on_aim, h.room) = (1.0, Room { decay: [0.45; 3], level: [1.0; 3], path: 2.2, open: 0.0 });
        let mut loudest: f64 = 0.0;
        for n in 0..6000 {
            if n == 2000 { h.room = Room { decay: [2.0; 3], level: [1.0; 3], path: 6.0, open: 0.0 } }
            if n == 4000 { h.room = Room { decay: [0.45; 3], level: [1.0; 3], path: 2.2, open: 0.0 } }
            let x = std::array::from_fn(|i| ((n * BLOCK + i) as f32 * 0.03).sin() * 0.1);
            let (mut a, mut b) = ([0.0; BLOCK], [0.0; BLOCK]);
            h.render(0.06, &x, &mut a, &mut b);
            loudest = a.iter().chain(&b).fold(loudest, |m, v| m.max(v.abs() as f64));
        }
        assert!(loudest.is_finite() && loudest < 1.5, "{loudest}");
        assert_eq!(h.wide.share, 0.0);
        assert!(h.wide.lines.iter().flatten().all(|v| *v == 0.0), "what is no longer heard is forgotten");
    }
}
