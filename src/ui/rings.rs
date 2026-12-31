//! Things that are struck, dragged and rolled: the voice to `crate::rings`. All three wake the same tones of a thing. A blow is a
//! short push; dragging plays the roughness under it like a needle in a groove, the faster the higher; rolling is the same but softer
//! and lower, with a bump for every stave.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::{Acquire, Relaxed, Release}};

use nature_sound::{Control, Guest, Place, SoundId};

use super::nature::loud;
use crate::rings::{Shard, Stuff, TONES, Touch, tones};

/// So many things at once; for one more, the one that was touched longest ago falls silent.
const MOST: usize = 6;
/// Seconds after the last touch until one is let go; and a bell, which still rings then.
const KEPT: f64 = 3.0;
const BELL_KEPT: f64 = 6.0;
/// Seconds without word after which nothing slips or rolls any more, whatever was last said.
const STALE: f64 = 0.3;
const LEVEL: f32 = 1.1;
/// The same for what falls down when something breaks: many at once add up. It counts in full, so half of it is 6 dB less.
const HEAP_LEVEL: f32 = 0.7;

/// What the game says and the sound card's thread reads.
#[derive(Default)]
struct Told {
    struck: AtomicU32,
    blow: AtomicU32,
    slips: AtomicU32,
    rolls: AtomicU32,
    turns: AtomicU32,
    press: AtomicU32,
    deaf: AtomicU32,
}

fn put(to: &AtomicU32, v: f32) {
    to.store(if v.is_finite() { v.max(0.0) } else { 0.0 }.to_bits(), Relaxed);
}

fn get(from: &AtomicU32) -> f32 {
    f32::from_bits(from.load(Relaxed))
}

#[derive(Clone, Copy, Default)]
struct Rung {
    /// Twice the cosine times how much is left after a sample; that squared; and what makes all tones equally loud.
    a: f32,
    b: f32,
    gain: f32,
    /// The same for what goes on and on: else iron, which forgets nothing, would grow without end under it.
    steady: f32,
    side: f32,
    y: [f32; 2],
}

struct Thing {
    rate: f32,
    told: Arc<Told>,
    struck: u32,
    stuff: Stuff,
    rungs: [Rung; TONES],
    /// Samples left of the blow, all of them, and how hard it is.
    push: (f32, f32, f32),
    /// Slipping and rolling as they glide, how loud and how high; and what the needle did last.
    rub: [f32; 2],
    needle: [f32; 4],
    turned: f32,
    left: f32,
    dice: u32,
}

impl Thing {
    fn new(rate: f32, touch: &Touch, told: Arc<Told>) -> Self {
        let mut rungs = [Rung::default(); TONES];
        for (n, (rung, tone)) in rungs.iter_mut().zip(tones(touch.stuff, touch.size, touch.id)).enumerate() {
            if tone.hz > rate * 0.4 {
                continue;
            }
            let (w, left) = (TAU * tone.hz / rate, 10f32.powf(-3.0 / (tone.dies * rate)));
            *rung = Rung { a: 2.0 * left * w.cos(), b: left * left, gain: w.sin() * tone.loud, steady: w.sin() * tone.loud * (2.0 * (1.0 - left * left)).sqrt(), side: if n % 2 == 0 { 0.12 } else { -0.12 }, y: [0.0; 2] };
        }
        Self { rate, struck: told.struck.load(Acquire), told, stuff: touch.stuff, rungs, push: (0.0, 1.0, 0.0), rub: [0.0; 2], needle: [0.0; 4], turned: 0.0, left: 0.0, dice: (touch.id as u32).wrapping_mul(747_796_405) | 1 }
    }

    fn noise(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / 8_388_608.0 - 1.0
    }

    /// How loud slipping and rolling are to be.
    fn wanted(&self) -> [f32; 2] {
        let (press, hard) = (get(&self.told.press).min(2.0).sqrt(), 1.0 - 0.75 * get(&self.told.deaf).min(1.0));
        let of = |v: f32, full: f32| (v / full).min(1.6).powf(0.8) * press * hard;
        [of(get(&self.told.slips), 2.0) * self.stuff.rough(), of(get(&self.told.rolls), 3.0)]
    }
}

impl Guest for Thing {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let struck = self.told.struck.load(Acquire);
        if struck != self.struck {
            self.struck = struck;
            let hard = get(&self.told.blow).min(1.0);
            // A hard blow is a short one: brighter, not only louder. Sand is soft.
            let long = (self.stuff.soft() * (1.6 - 0.9 * hard) * (1.0 + 5.0 * get(&self.told.deaf).min(1.0)) * self.rate).max(2.0);
            self.push = (long, long, 0.5 * (0.25 * hard + 0.75 * hard * hard) * self.stuff.strong());
        }
        let want = self.wanted();
        let (slips, rolls, deaf) = (get(&self.told.slips), get(&self.told.rolls), get(&self.told.deaf).min(1.0));
        let pole = |hz: f32| 1.0 - (-TAU * hz.min(self.rate * 0.35) / self.rate).exp();
        // The grain goes by the faster the quicker it slips; under a rolling thing it is only pressed flat.
        let high = pole((250.0 + 2600.0 * slips) * (1.0 - 0.7 * deaf));
        let low = pole((60.0 + 110.0 * rolls) * (1.0 - 0.5 * deaf));
        let turn = get(&self.told.turns).min(30.0) * self.stuff.bumps() / self.rate;
        let glide = 1.0 - (-1.0 / (0.025 * self.rate)).exp();
        let mut top = 0f32;
        for (l, r) in left.iter_mut().zip(right) {
            let mut x = 0.0;
            if self.push.0 > 0.0 {
                // All pushes of one strength give as much, however long.
                x += self.push.2 * (1.0 - (TAU * self.push.0 / self.push.1).cos()) / self.push.1;
                self.push.0 -= 1.0;
            }
            let (mut air, mut rubs) = (0.0, 0.0);
            if want[0] + want[1] + self.rub[0] + self.rub[1] > 1e-5 {
                for (now, to) in self.rub.iter_mut().zip(want) {
                    *now += (to - *now) * glide;
                }
                let (one, two) = (self.noise(), self.noise());
                let n = &mut self.needle;
                n[0] += (one - n[0]) * high;
                n[1] += (n[0] - n[1]) * high;
                let scrapes = (n[1] - n[2]) / high.sqrt();
                n[2] += (n[1] - n[2]) * 0.01;
                n[3] += (two - n[3]) * low;
                self.turned = (self.turned + turn).fract();
                // A stave comes down, and the next.
                let bump = (1.0 - self.turned).powi(6);
                let rumbles = n[3] / low.sqrt() * (0.35 + 1.3 * bump);
                rubs = 0.05 * scrapes * self.rub[0] + 0.035 * rumbles * self.rub[1];
                // Some of it is the ground's own.
                air = 0.03 * scrapes * self.rub[0] + 0.03 * rumbles * self.rub[1];
            }
            let (mut mid, mut side) = (air, 0.0);
            for g in &mut self.rungs {
                let y = g.a * g.y[0] - g.b * g.y[1] + g.gain * x + g.steady * rubs;
                g.y = [y, g.y[0]];
                mid += y;
                side += y * g.side;
            }
            top = top.max(mid.abs());
            *l += mid + side;
            *r += mid - side;
        }
        self.left = top;
        if top < 1e-6 {
            self.rungs.iter_mut().for_each(|g| g.y = [0.0; 2]);
        }
    }

    fn quiet(&self) -> bool {
        self.left < 1e-5 && self.push.0 <= 0.0 && self.told.struck.load(Relaxed) == self.struck && self.wanted().iter().chain(&self.rub).all(|v| *v < 1e-4)
    }

    fn skipped(&mut self, _: usize) {
        // What fell while nobody could hear it is not made up for.
        self.struck = self.told.struck.load(Acquire);
        (self.push.0, self.left, self.rub) = (0.0, 0.0, [0.0; 2]);
        self.rungs.iter_mut().for_each(|g| g.y = [0.0; 2]);
    }

    fn costs(&self) -> f32 {
        1.0
    }

    fn matters(&self) -> f32 {
        2.5
    }
}

struct One {
    id: u64,
    sound: SoundId,
    told: Arc<Told>,
    touched: f64,
    kept: f64,
}

#[derive(Default)]
pub struct Rings(Vec<One>);

impl Rings {
    /// Gives the sound that a blow has begun, so that it can be led on its real ways.
    pub fn touch(&mut self, engine: &mut Control, rate: f32, t: &Touch, times: f32, indoors: f32, now: f64) -> Option<SoundId> {
        if !(t.off.iter().all(|v| v.is_finite()) && t.size.is_finite() && times.is_finite()) {
            return None;
        }
        let place = Place::at(t.off).reach(if t.stuff == Stuff::Bell { 70.0 } else { 9.0 + 16.0 * t.size.clamp(0.0, 1.0).sqrt() }).size(0.1 + t.size.clamp(0.0, 1.0)).volume(loud(LEVEL * times.max(0.0))).blocked(0.7 * indoors);
        let at = match self.0.iter().position(|o| o.id == t.id) {
            Some(at) => at,
            // Nothing to be heard yet, so nothing is begun.
            None if t.blow <= 0.0 && t.slips <= 0.0 && t.rolls <= 0.0 => return None,
            None => {
                if self.0.len() >= MOST {
                    let oldest = (0..self.0.len()).min_by(|a, b| self.0[*a].touched.total_cmp(&self.0[*b].touched))?;
                    engine.stop(self.0.swap_remove(oldest).sound);
                }
                let told = Arc::new(Told::default());
                let sound = engine.guest(Box::new(Thing::new(rate, t, told.clone())), place).ok()?;
                self.0.push(One { id: t.id, sound, told, touched: now, kept: if t.stuff == Stuff::Bell { BELL_KEPT } else { KEPT } });
                self.0.len() - 1
            }
        };
        let one = &mut self.0[at];
        one.touched = now;
        engine.place(one.sound, place);
        for (to, v) in [(&one.told.slips, t.slips), (&one.told.rolls, t.rolls), (&one.told.turns, t.turns), (&one.told.press, t.press), (&one.told.deaf, t.deaf)] {
            put(to, v);
        }
        if t.blow <= 0.0 {
            return None;
        }
        put(&one.told.blow, t.blow);
        // It has to be there before it sounds.
        engine.update();
        one.told.struck.fetch_add(1, Release);
        Some(one.sound)
    }

    pub fn over(&mut self, engine: &mut Control, now: f64) {
        self.0.retain(|o| {
            let since = now - o.touched;
            if since > STALE {
                [&o.told.slips, &o.told.rolls].into_iter().for_each(|v| put(v, 0.0));
            }
            if since > o.kept {
                engine.stop(o.sound);
            }
            since <= o.kept
        });
    }
}

/// The pieces of one broken thing, all heard from one place. So many ring at once; one more takes the place of the faintest.
const RINGING: usize = 14;
const LOW: usize = 5;
/// So many may land within one block of the sound card.
const SLOTS: usize = 32;
/// So many broken things at once; and pieces within so many metres of the first belong to the same.
const HEAPS: usize = 3;
const ROUND: f32 = 3.0;

#[derive(Default)]
struct Landings {
    count: AtomicU32,
    /// Stuff, size, blow, who.
    slots: [[AtomicU32; 4]; SLOTS],
}

#[derive(Clone, Copy, Default)]
struct Ping {
    rungs: [Rung; LOW],
    push: (f32, f32, f32),
    pan: f32,
    left: f32,
}

struct Heap {
    rate: f32,
    told: Arc<Landings>,
    count: u32,
    pings: [Ping; RINGING],
}

impl Heap {
    fn new(rate: f32, told: Arc<Landings>) -> Self {
        Self { rate, told, count: 0, pings: [Ping::default(); RINGING] }
    }

    fn lands(&mut self, slot: usize) {
        let [stuff, size, blow, who] = &self.told.slots[slot];
        let stuff = Stuff::ALL[(stuff.load(Relaxed) as usize).min(Stuff::ALL.len() - 1)];
        let (size, blow, who) = (get(size), get(blow).min(1.0), who.load(Relaxed));
        let Some(ping) = self.pings.iter_mut().min_by(|a, b| a.left.total_cmp(&b.left)) else { return };
        let long = (stuff.soft() * (1.6 - 0.9 * blow) * self.rate).max(2.0);
        *ping = Ping { push: (long, long, (0.25 * blow + 0.75 * blow * blow) * stuff.strong()), pan: (who % 201) as f32 / 201.0 - 0.5, left: 1.0, ..Default::default() };
        for (rung, tone) in ping.rungs.iter_mut().zip(tones(stuff, size, who as u64)) {
            if tone.hz < self.rate * 0.4 {
                // It lies on the ground a moment later, and that damps it.
                let (w, left) = (TAU * tone.hz / self.rate, 10f32.powf(-3.0 / (tone.dies * 0.6 * self.rate)));
                *rung = Rung { a: 2.0 * left * w.cos(), b: left * left, gain: w.sin() * tone.loud, steady: 0.0, side: 0.0, y: [0.0; 2] };
            }
        }
    }
}

impl Heap {
    /// 128 samples at most.
    fn block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let count = self.told.count.load(Acquire);
        let new = count.wrapping_sub(self.count).min(SLOTS as u32);
        for n in 0..new {
            self.lands(count.wrapping_sub(new - n) as usize % SLOTS);
        }
        self.count = count;
        let mut all = [[0.0f32; 128]; 2];
        for p in self.pings.iter_mut().filter(|p| p.left > 0.0) {
            let mut top = 0f32;
            let [left, right] = &mut all;
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let mut x = 0.0;
                if p.push.0 > 0.0 {
                    x = p.push.2 * (1.0 - (TAU * p.push.0 / p.push.1).cos()) / p.push.1;
                    p.push.0 -= 1.0;
                }
                let mut sum = 0.0;
                for g in &mut p.rungs {
                    let y = g.a * g.y[0] - g.b * g.y[1] + g.gain * x;
                    g.y = [y, g.y[0]];
                    sum += y;
                }
                top = top.max(sum.abs());
                *l += sum * (1.0 - p.pan);
                *r += sum * (1.0 + p.pan);
            }
            p.left = if top < 1e-5 && p.push.0 <= 0.0 { 0.0 } else { top };
        }
        // Many at once grow only slowly louder than a few.
        let soft = |v: f32| v / (1.0 + (v / 1.5).powi(2)).sqrt();
        for (out, all) in [left, right].into_iter().zip(all) {
            out.iter_mut().zip(all).for_each(|(o, v)| *o += soft(v));
        }
    }
}

impl Guest for Heap {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
            self.block(l, r);
        }
    }

    fn quiet(&self) -> bool {
        self.told.count.load(Relaxed) == self.count && self.pings.iter().all(|p| p.left <= 0.0)
    }

    fn skipped(&mut self, _: usize) {
        self.count = self.told.count.load(Acquire);
        self.pings.iter_mut().for_each(|p| p.left = 0.0);
    }

    fn costs(&self) -> f32 {
        0.3 + self.pings.iter().filter(|p| p.left > 0.0).count() as f32 * 0.1
    }

    fn matters(&self) -> f32 {
        3.0
    }
}

struct Pieces {
    sound: SoundId,
    told: Arc<Landings>,
    off: [f32; 3],
    last: f64,
}

#[derive(Default)]
pub struct Shards(Vec<Pieces>);

impl Shards {
    /// Gives the sound if it is a new one, so that it can be led on its real ways.
    pub fn lands(&mut self, engine: &mut Control, rate: f32, s: &Shard, times: f32, indoors: f32, now: f64) -> Option<SoundId> {
        if !(s.off.iter().all(|v| v.is_finite()) && times.is_finite()) {
            return None;
        }
        let far = |p: &Pieces| (0..3).map(|i| (p.off[i] - s.off[i]).powi(2)).sum::<f32>().sqrt();
        let known = self.0.iter().position(|p| far(p) < ROUND);
        let at = match known {
            Some(at) => at,
            None => {
                if self.0.len() >= HEAPS {
                    let oldest = (0..self.0.len()).min_by(|a, b| self.0[*a].last.total_cmp(&self.0[*b].last))?;
                    engine.stop(self.0.swap_remove(oldest).sound);
                }
                let place = Place::at(s.off).reach(14.0).size(1.0).volume(loud(HEAP_LEVEL * times.max(0.0))).blocked(0.7 * indoors);
                let told = Arc::new(Landings::default());
                let sound = engine.guest(Box::new(Heap::new(rate, told.clone())), place).ok()?;
                self.0.push(Pieces { sound, told, off: s.off, last: now });
                self.0.len() - 1
            }
        };
        let p = &mut self.0[at];
        p.last = now;
        let slot = &p.told.slots[p.told.count.load(Relaxed) as usize % SLOTS];
        slot[0].store(Stuff::ALL.iter().position(|o| *o == s.stuff).unwrap_or(0) as u32, Relaxed);
        put(&slot[1], s.size);
        put(&slot[2], s.blow);
        slot[3].store(s.who, Relaxed);
        p.told.count.fetch_add(1, Release);
        known.is_none().then_some(p.sound)
    }

    pub fn over(&mut self, engine: &mut Control, now: f64) {
        self.0.retain(|p| {
            let stays = now - p.last < KEPT;
            if !stays {
                engine.stop(p.sound);
            }
            stays
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn touch(stuff: Stuff, size: f32) -> Touch {
        Touch { id: 7, stuff, size, off: [0.0, 0.0, -1.0], blow: 0.0, slips: 0.0, rolls: 0.0, turns: 0.0, press: 1.0, deaf: 0.0 }
    }

    /// So many seconds of it from the moment it is touched so.
    fn heard(t: Touch, seconds: f32) -> Vec<f32> {
        let told = Arc::new(Told::default());
        let mut it = Thing::new(RATE, &t, told.clone());
        for (to, v) in [(&told.blow, t.blow), (&told.slips, t.slips), (&told.rolls, t.rolls), (&told.turns, t.turns), (&told.press, t.press), (&told.deaf, t.deaf)] {
            put(to, v);
        }
        told.struck.fetch_add((t.blow > 0.0) as u32, Release);
        let mut all = vec![0.0; (seconds * RATE) as usize];
        let mut other = [0.0; 128];
        for part in all.chunks_mut(128) {
            it.render(part, &mut other[..part.len()]);
        }
        assert!(all.iter().all(|v| v.is_finite()));
        all
    }

    fn level(d: &[f32]) -> f32 {
        10.0 * (d.iter().map(|v| v * v).sum::<f32>() / d.len().max(1) as f32).max(1e-14).log10()
    }

    /// The middle of all its pitches, in Hz, from how fast it changes against how large it is.
    fn height(d: &[f32]) -> f32 {
        let (sum, steps) = (d.iter().map(|v| v * v).sum::<f32>(), d.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>());
        (steps / sum.max(1e-20)).sqrt() * RATE / TAU
    }

    #[test]
    fn a_bell_rings_out_and_beats() {
        let of = |blow: f32| heard(Touch::bell(7, [0.0, 0.0, -2.0], blow), 5.0);
        let (hard, soft) = (of(1.0), of(0.35));
        let at = |d: &[f32], from: f32| level(&d[(from * RATE) as usize..((from + 0.1) * RATE) as usize]);
        println!("bell: {:?} dB at 0, 0.5, 1, 2, 3, 4 s; softly {:.1}; about {:.0} Hz, after a second {:.0}; peak {:.2}", [0.0, 0.5, 1.0, 2.0, 3.0, 4.0].map(|t| at(&hard, t).round()), at(&soft, 0.0), height(&hard[..4800]), height(&hard[48_000..52_800]), hard.iter().fold(0f32, |a, v| a.max(v.abs())));
        assert!(at(&hard, 0.0) > at(&soft, 0.0) + 6.0, "harder is louder");
        assert!(at(&hard, 1.0) > at(&hard, 0.0) - 32.0 && at(&hard, 4.0) < at(&hard, 0.0) - 50.0, "two or three seconds");
        assert!(height(&hard[..4800]) > 1.4 * height(&hard[48_000..52_800]), "bright at first");
        // Its lowest pair swells and sinks.
        let slow: Vec<f32> = hard[24_000..144_000].chunks(2400).map(level).collect();
        let steady = |n: usize| slow[n] - (slow[n - 1] + slow[n + 1]) / 2.0;
        assert!((1..slow.len() - 1).any(|n| steady(n) > 0.05) && (1..slow.len() - 1).any(|n| steady(n) < -0.05), "{slow:?}");
    }

    #[test]
    fn a_blow_rings_and_dies() {
        for (stuff, size) in [(Stuff::Cask, 0.45), (Stuff::Wood, 0.3), (Stuff::Glass, 0.12), (Stuff::Ware, 0.06), (Stuff::Iron, 0.3), (Stuff::Tin, 0.15), (Stuff::Paper, 0.12)] {
            let of = |blow: f32| heard(Touch { blow, ..touch(stuff, size) }, 4.0);
            let (hard, soft) = (of(1.0), of(0.3));
            let first = &hard[..4800];
            println!("{stuff:?} {size} m: {:.1} dB, softly {:.1}, about {:.0} Hz, after half a second {:.1}, peak {:.2}", level(first), level(&soft[..4800]), height(first), level(&hard[24_000..28_800]), first.iter().fold(0f32, |a, v| a.max(v.abs())));
            assert!((-45.0..-6.0).contains(&level(first)), "{stuff:?}");
            assert!(level(first) > level(&soft[..4800]) + 6.0, "{stuff:?}: harder is louder");
            assert!(level(&hard[190_000..]) < level(first) - 30.0, "{stuff:?} dies");
        }
        let of = |stuff, size| height(&heard(Touch { blow: 0.8, ..touch(stuff, size) }, 0.1));
        assert!(of(Stuff::Glass, 0.12) > 2.0 * of(Stuff::Cask, 0.45), "a bottle is higher than a barrel");
        assert!(of(Stuff::Glass, 0.03) > 1.3 * of(Stuff::Glass, 0.12), "a shard is higher than a bottle");
    }

    #[test]
    fn dragging_and_rolling_go_on_as_long_as_it_moves() {
        let barrel = touch(Stuff::Cask, 0.45);
        let (slow, fast) = (heard(Touch { slips: 0.5, ..barrel }, 2.0), heard(Touch { slips: 2.0, ..barrel }, 2.0));
        let (rolls, sand) = (Touch { rolls: 2.0, turns: 1.0, ..barrel }, Touch { rolls: 2.0, turns: 1.0, deaf: 1.0, ..barrel });
        let (rolls, sand) = (heard(rolls, 2.0), heard(sand, 2.0));
        for (name, d) in [("dragged slowly", &slow), ("dragged fast", &fast), ("rolls", &rolls), ("rolls on sand", &sand)] {
            println!("{name}: {:.1} dB, about {:.0} Hz, at the end {:.1}", level(&d[9600..48_000]), height(&d[9600..48_000]), level(&d[86_000..]));
            assert!((-60.0..-8.0).contains(&level(&d[9600..48_000])), "{name}");
            assert!((level(&d[86_000..]) - level(&d[9600..48_000])).abs() < 6.0, "{name} goes on");
        }
        assert!(level(&fast) > level(&slow) + 4.0 && height(&fast) > height(&slow), "faster is louder and higher");
        assert!(height(&rolls) < height(&fast), "rolling is duller than dragging");
        assert!(level(&sand) < level(&rolls) - 5.0, "sand swallows it");
        assert!(heard(barrel, 1.0).iter().all(|v| *v == 0.0), "what lies still is silent");
    }

    #[test]
    fn it_falls_quiet_and_is_not_made_up_for() {
        let t = Touch { blow: 1.0, slips: 1.0, ..touch(Stuff::Ware, 0.06) };
        let told = Arc::new(Told::default());
        let mut it = Thing::new(RATE, &t, told.clone());
        assert!(it.quiet());
        put(&told.slips, 1.0);
        put(&told.press, 1.0);
        put(&told.blow, 1.0);
        told.struck.fetch_add(1, Release);
        assert!(!it.quiet());
        it.skipped(9000);
        put(&told.slips, 0.0);
        assert!(it.quiet());
        put(&told.blow, 1.0);
        told.struck.fetch_add(1, Release);
        let mut both = [[0.0; 128]; 2];
        for _ in 0..(3.0 * RATE) as usize / 128 {
            let [l, r] = &mut both;
            it.render(l, r);
        }
        assert!(it.quiet(), "{}", it.left);
    }

    #[test]
    fn shards_land_one_by_one() {
        let told = Arc::new(Landings::default());
        let mut heap = Heap::new(RATE, told.clone());
        let land = |stuff: Stuff, size: f32, blow: f32, who: u32| {
            let slot = &told.slots[told.count.load(Relaxed) as usize % SLOTS];
            slot[0].store(Stuff::ALL.iter().position(|o| *o == stuff).unwrap() as u32, Relaxed);
            put(&slot[1], size);
            put(&slot[2], blow);
            slot[3].store(who, Relaxed);
            told.count.fetch_add(1, Release);
        };
        let run = |heap: &mut Heap, seconds: f32| {
            let mut all = vec![0.0; (seconds * RATE) as usize / 128 * 128];
            let mut other = [0.0; 128];
            all.chunks_mut(128).for_each(|c| heap.render(c, &mut other));
            all
        };
        assert!(heap.quiet());
        land(Stuff::Wood, 0.35, 0.6, 1);
        let stave = run(&mut heap, 1.0);
        land(Stuff::Glass, 0.03, 0.6, 2);
        let shard = run(&mut heap, 1.0);
        println!("stave {:.1} dB about {:.0} Hz, shard {:.1} dB about {:.0} Hz", level(&stave[..4800]), height(&stave[..4800]), level(&shard[..4800]), height(&shard[..4800]));
        assert!(height(&shard[..4800]) > 3.0 * height(&stave[..4800]));
        assert!([&stave, &shard].iter().all(|d| (-50.0..-6.0).contains(&level(&d[..4800]))));
        // More than there is room for: nothing breaks, and it ends.
        (0..200).for_each(|n| land(Stuff::Glass, 0.04, 1.0, n));
        let many = run(&mut heap, 4.0);
        let top = many.iter().fold(0f32, |a, v| a.max(v.abs()));
        println!("two hundred at once: at most {top:.2}");
        assert!(many.iter().all(|v| v.is_finite()) && top < 4.0 && heap.quiet());
    }
}
