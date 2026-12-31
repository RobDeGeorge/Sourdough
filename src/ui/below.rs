//! With the ears under water (note 121). `Water` is the last stage over the whole mix: all that comes from above goes dull and quiet
//! there, so nothing can go past it by itself. What does go past it is said to: what sounds in the water, one's own ship, the menu,
//! and `Below`, which is what one hears of oneself down there: a low rumble, one's strokes, the breath let out in bubbles, a gulp as the
//! ears go in and the water that runs out of them.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::{Acquire, Relaxed, Release}};

use nature_sound::{Control, Guest, Place, SoundId};
use web_audio_api::worklet::{AudioParamValues, AudioWorkletGlobalScope, AudioWorkletProcessor};

/// Metres the ears are under water, 0 or less in the air; for the sound card's thread.
#[derive(Default)]
pub struct Deep(AtomicU32);

impl Deep {
    pub fn set(&self, deep: f32) {
        self.0.store(if deep.is_finite() { deep.clamp(0.0, 100.0) } else { 0.0 }.to_bits(), Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}

/// Above so many Hz little is left, and so much of the rest: just under the surface, and metres down.
fn takes(deep: f32) -> (f32, f32) {
    let far = 1.0 - (-deep.max(0.0) / 3.0).exp();
    (500.0 * 0.5f32.powf(far), 10f32.powf((LESS[0] + (LESS[1] - LESS[0]) * far) / 20.0))
}

/// Decibels, beside what the dullness takes.
const LESS: [f32; 2] = [-12.0, -16.5];
/// Seconds in which most of it is done, as the ears go in and come out.
const SHUTS: f32 = 0.022;

/// Four poles for one ear, that may glide as fast as they like.
#[derive(Clone, Copy, Default)]
struct Dull([[f32; 2]; 2]);

impl Dull {
    fn run(&mut self, mut x: f32, g: f32) -> f32 {
        for (s, k) in self.0.iter_mut().zip([1.848, 0.765]) {
            let a = 1.0 / (1.0 + g * (g + k));
            let v3 = x - s[1];
            let v1 = a * (s[0] + g * v3);
            let v2 = s[1] + g * v1;
            *s = [2.0 * v1 - s[0], 2.0 * v2 - s[1]];
            x = v2;
        }
        x
    }
}

pub struct Water {
    deep: Arc<Deep>,
    /// 0 in the air, 1 under water.
    over: f32,
    /// How deep it sounds.
    far: f32,
    ears: [Dull; 2],
}

impl Water {
    fn new(deep: Arc<Deep>) -> Self {
        Self { deep, over: 0.0, far: 0.0, ears: Default::default() }
    }

    fn run(&mut self, sides: [&mut [f32]; 2], rate: f32) {
        let deep = self.deep.get();
        let to = if deep > 0.0 { 1.0 } else { 0.0 };
        if to == 0.0 && self.over < 1e-4 {
            // As if it were not there.
            (self.over, self.ears) = (0.0, Default::default());
            return;
        }
        if self.over == 0.0 {
            self.far = deep;
        }
        let n = sides[0].len().max(1) as f32;
        if to > 0.0 {
            self.far += (deep - self.far) * (1.0 - (-n / rate / 0.2).exp());
        }
        let (cut, less) = takes(self.far);
        let (g, k) = ((PI * cut / rate).tan(), 1.0 - (-1.0 / rate / SHUTS).exp());
        let from = self.over;
        for (side, ear) in sides.into_iter().zip(&mut self.ears) {
            self.over = from;
            for x in side {
                self.over += (to - self.over) * k;
                let v = if x.is_finite() { *x } else { 0.0 };
                *x = v * (1.0 - self.over) + ear.run(v, g) * less * self.over;
            }
        }
        if to == 1.0 && self.over > 0.9999 {
            self.over = 1.0;
        }
    }
}

impl AudioWorkletProcessor for Water {
    type ProcessorOptions = Arc<Deep>;

    fn constructor(deep: Self::ProcessorOptions) -> Self {
        Self::new(deep)
    }

    fn process<'a, 'b>(&mut self, from: &'b [&'a [&'a [f32]]], to: &'b mut [&'a mut [&'a mut [f32]]], _: AudioParamValues<'b>, now: &'b AudioWorkletGlobalScope) -> bool {
        if let [left, right] = &mut *to[0] {
            let from = from.first().copied().unwrap_or(&[]);
            for (side, to) in [&mut *left, &mut *right].into_iter().enumerate() {
                match from.get(side).or(from.first()) {
                    Some(x) => to.copy_from_slice(x),
                    None => to.fill(0.0),
                }
            }
            self.run([left, right], now.sample_rate);
        }
        true
    }
}

/// What the game says of whoever is down there.
#[derive(Default)]
struct Told {
    deep: Deep,
    /// Goes up with every stroke of the arms, and how hard the last one was.
    pulls: AtomicU32,
    hard: AtomicU32,
    /// Whether one swims there oneself, and not in a ship.
    swims: AtomicU32,
}

/// A bubble that closes, or a drop: a tone that climbs a little and dies.
#[derive(Clone, Copy, Default)]
struct Blip {
    phase: f32,
    step: f32,
    climbs: f32,
    loud: f32,
    dies: f32,
    age: f32,
    side: f32,
}

const BLIPS: usize = 28;

/// Noise between two pitches, with one pole each.
#[derive(Clone, Copy, Default)]
struct Rush([f32; 3]);

impl Rush {
    fn next(&mut self, x: f32, low: f32, high: f32) -> f32 {
        self.0[0] += (x - self.0[0]) * high;
        self.0[1] += (self.0[0] - self.0[1]) * high;
        self.0[2] += (self.0[1] - self.0[2]) * low;
        self.0[1] - self.0[2]
    }
}

struct Below {
    rate: f32,
    told: Arc<Told>,
    dice: u32,
    /// How much of it is there: it follows the ears.
    over: f32,
    wet: bool,
    pulls: u32,
    /// Seconds since the last stroke, since the ears went in, since they came out; long ago is much.
    pulled: f32,
    hard: f32,
    dived: f32,
    risen: f32,
    /// Seconds until the next breath is let out, and how long it still goes on.
    breath: f32,
    lets: f32,
    drift: [f32; 2],
    deep: [Rush; 2],
    pull: [Rush; 2],
    drops: [Rush; 2],
    gulp: f32,
    blips: [Blip; BLIPS],
}

const LONG_AGO: f32 = 1e3;
const STROKE: f32 = 0.75;
const RUNS: f32 = 0.55;

impl Below {
    fn new(rate: f32, seed: u32, told: Arc<Told>) -> Self {
        Self { rate, told, dice: seed | 1, over: 0.0, wet: false, pulls: 0, pulled: LONG_AGO, hard: 0.0, dived: LONG_AGO, risen: LONG_AGO, breath: 1.6, lets: 0.0, drift: [0.5; 2], deep: Default::default(), pull: Default::default(), drops: Default::default(), gulp: 0.0, blips: Default::default() }
    }

    /// 0 to 1.
    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / 16_777_216.0
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a * (b / a).powf(self.roll())
    }

    fn blip(&mut self, pitch: f32, climbs: f32, dies: f32, loud: f32) {
        let side = self.roll() * 1.2 - 0.6;
        // The one that is nearly over makes room.
        let left = |b: &Blip| b.loud * (-b.age / b.dies.max(1e-4)).exp();
        if let Some(b) = self.blips.iter_mut().min_by(|a, b| left(a).total_cmp(&left(b))) {
            *b = Blip { phase: 0.0, step: TAU * pitch / self.rate, climbs, loud, dies, age: 0.0, side };
        }
    }

    fn bubble(&mut self, loud: f32) {
        let pitch = self.between(260.0, 1300.0);
        // Small ones are high and soon over.
        let (climbs, much) = (0.1 + 0.6 * self.roll(), 0.25 + 0.75 * self.roll());
        self.blip(pitch, climbs, 0.030 * (400.0 / pitch).sqrt(), loud * much);
    }

    fn listens(&mut self) {
        let wet = self.told.deep.get() > 0.0;
        if wet != self.wet {
            self.wet = wet;
            if wet {
                (self.dived, self.gulp, self.lets) = (0.0, 0.0, 0.0);
                self.breath = 1.2 + 1.2 * self.roll();
            } else {
                self.risen = 0.0;
            }
        }
        let pulls = self.told.pulls.load(Acquire);
        if pulls != self.pulls {
            self.pulls = pulls;
            if wet {
                (self.pulled, self.hard) = (0.0, f32::from_bits(self.told.hard.load(Relaxed)).clamp(0.0, 1.0));
            }
        }
    }

    /// What may begin within a 400th of a second.
    fn chances(&mut self, dt: f32) {
        let swims = self.told.swims.load(Relaxed) > 0;
        let mut bubbles = 0.0;
        let mut loud: f32 = 0.0;
        if self.dived < 0.6 {
            (bubbles, loud) = (70.0 * (1.0 - self.dived / 0.6), 0.10);
        }
        if self.pulled < STROKE && self.wet {
            bubbles += 9.0 * self.hard;
            loud = loud.max(0.05);
        }
        if self.wet && swims {
            self.breath -= dt;
            if self.breath < 0.0 {
                self.lets = 0.7 + 0.6 * self.roll();
                self.breath = self.lets + 2.4 + 2.2 * self.roll();
            }
            if self.lets > 0.0 {
                self.lets -= dt;
                bubbles += 34.0;
                loud = loud.max(0.11);
            }
        }
        if self.roll() < bubbles * dt {
            self.bubble(loud);
        }
        // Water runs from the ears: drops, fewer and fewer.
        if self.risen < RUNS && self.roll() < 95.0 * (1.0 - self.risen / RUNS) * dt {
            let (pitch, much) = (self.between(1100.0, 3600.0), 0.3 + 0.7 * self.roll());
            self.blip(pitch, 0.35, 0.006, 0.09 * much);
        }
        let to = [self.roll(), self.roll()];
        self.drift.iter_mut().zip(to).for_each(|(d, to)| *d += (to - *d) * dt * 1.4);
    }
}

impl Guest for Below {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.listens();
        let dt = 1.0 / self.rate;
        let pole = |hz: f32| 1.0 - (-TAU * hz / self.rate).exp();
        let (floor, rumble) = (pole(28.0), pole(105.0));
        let (over, dull) = (1.0 - (-dt / 0.03).exp(), pole(2600.0));
        for part in 0..left.len().div_ceil(120) {
            let run = part * 120..((part + 1) * 120).min(left.len());
            self.chances(run.len() as f32 * dt);
            // The stroke's rush climbs and falls again with the hand's pace.
            let at = (self.pulled / STROKE).min(1.0);
            let pace = (PI * at).sin().powi(2);
            let high = 1.0 - (-TAU * (190.0 + 420.0 * pace) / self.rate).exp();
            let low = 1.0 - (-TAU * 120.0 / self.rate).exp();
            for i in run {
                self.over += (self.wet as u8 as f32 - self.over) * over;
                let whoosh = pace * self.hard * self.over;
                let runs = if self.risen < RUNS { 0.05 * (1.0 - self.risen / RUNS).powi(2) } else { 0.0 };
                let mut both = [0.0f32; 2];
                for ear in 0..2 {
                    let x = self.roll() * 2.0 - 1.0;
                    both[ear] = self.deep[ear].next(x, floor, rumble) * (0.9 + 0.9 * self.drift[ear]) * self.over;
                    both[ear] += self.pull[ear].next(x, low, high) * 1.15 * whoosh;
                    both[ear] += (x - self.drops[ear].next(x, 0.0, dull)) * runs;
                }
                // A gulp: the hollow round one's ears fills, and its note falls.
                if self.dived < 0.35 {
                    let t = self.dived;
                    self.gulp += TAU * (85.0 + 260.0 * (-t / 0.05).exp()) * dt;
                    let v = self.gulp.sin() * 0.24 * (t / 0.006).min(1.0) * (-t / 0.075).exp();
                    both.iter_mut().for_each(|b| *b += v);
                }
                for b in self.blips.iter_mut().filter(|b| b.loud > 0.0) {
                    let fall = b.age / b.dies;
                    b.phase += b.step * (1.0 + b.climbs * fall.min(2.0));
                    b.age += dt;
                    let v = b.phase.sin() * b.loud * (b.age * 900.0).min(1.0) * (-fall).exp();
                    both[0] += v * (1.0 - b.side);
                    both[1] += v * (1.0 + b.side);
                    if fall > 8.0 {
                        b.loud = 0.0;
                    }
                }
                left[i] += both[0];
                right[i] += both[1];
                self.pulled += dt;
                self.dived += dt;
                self.risen += dt;
            }
        }
    }

    fn quiet(&self) -> bool {
        let wet = self.told.deep.get() > 0.0;
        !wet && !self.wet && self.over < 1e-4 && self.risen > RUNS && self.blips.iter().all(|b| b.loud <= 0.0)
    }

    fn costs(&self) -> f32 {
        1.0
    }

    /// One's own ears.
    fn matters(&self) -> f32 {
        9.0
    }
}

/// The game's side of it.
pub struct Diver(SoundId, Arc<Told>);

impl Diver {
    pub fn new(engine: &mut Control, rate: f32, seed: u32) -> Option<Self> {
        let told = Arc::new(Told::default());
        let id = engine.guest(Box::new(Below::new(rate, seed, told.clone())), Place::everywhere().aside(true).volume(0.0)).ok()?;
        Some(Self(id, told))
    }

    /// `pull`: how hard the arms just began to pull, or nothing.
    pub fn dives(&self, engine: &mut Control, deep: f32, pull: Option<f32>, swims: bool, volume: f32) {
        engine.place(self.0, Place::everywhere().aside(true).volume(volume));
        self.1.deep.set(deep);
        self.1.swims.store(swims as u32, Relaxed);
        if let Some(hard) = pull.filter(|p| p.is_finite()) {
            self.1.hard.store(hard.to_bits(), Relaxed);
            self.1.pulls.fetch_add(1, Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::nature::{Takes, loud};
    use super::super::synth::{Air, Synth};
    use super::*;
    use web_audio_api::context::OfflineAudioContext;

    const RATE: usize = 48000;

    fn level(d: &[f32]) -> f32 {
        10.0 * (d.iter().map(|v| v * v).sum::<f32>() / d.len().max(1) as f32).max(1e-14).log10()
    }

    /// Only what lies above 1000 Hz, steeply.
    fn bright(d: &[f32]) -> Vec<f32> {
        let g = (PI * 1000.0 / RATE as f32).tan();
        let mut low = [Dull::default(); 2];
        // What two such filters leave out, taken twice.
        let once = |d: &[f32], f: &mut Dull| -> Vec<f32> {
            d.iter()
                .map(|x| {
                    let mut x = *x;
                    for (s, k) in f.0.iter_mut().zip([1.848, 0.765]) {
                        let a = 1.0 / (1.0 + g * (g + k));
                        let v3 = x - s[1];
                        let v1 = a * (s[0] + g * v3);
                        let v2 = s[1] + g * v1;
                        *s = [2.0 * v1 - s[0], 2.0 * v2 - s[1]];
                        x -= k * v1 + v2;
                    }
                    x
                })
                .collect()
        };
        let first = once(d, &mut low[0]);
        once(&first, &mut low[1])
    }

    fn through(sound: &[Vec<f32>; 2], deep: impl Fn(f32) -> f32) -> [Vec<f32>; 2] {
        let told = Arc::new(Deep::default());
        let mut water = Water::new(told.clone());
        let mut out = sound.clone();
        let [l, r] = &mut out;
        for (n, (l, r)) in l.chunks_mut(128).zip(r.chunks_mut(128)).enumerate() {
            told.set(deep(n as f32 * 128.0 / RATE as f32));
            water.run([l, r], RATE as f32);
        }
        out
    }

    /// The surf, rain, fire and wind of a stormy evening, as the game plays them.
    fn evening(seconds: usize) -> [Vec<f32>; 2] {
        let mut s = Synth::new(OfflineAudioContext::new(2, RATE * seconds, RATE as f32), 11);
        s.nature(Takes { rain: true, wind: true, fire: true, sea: true, brook: true, crickets: true, ..Default::default() });
        s.at(0.0);
        s.air(Air { facing: [0.0, 0.0, -1.0], sea: 0.5, sea_way: [0.8, 0.0, -0.6], sea_wide: 0.4, wind: 0.5, rain: 0.35, fire: 0.5, fire_way: [-0.7, -0.2, -0.7], wave_due: f32::INFINITY, ..Default::default() });
        s.up_at_once();
        let all = s.ctx.start_rendering_sync();
        [0, 1].map(|c| all.get_channel_data(c).to_vec())
    }

    #[test]
    fn above_the_water_nothing_is_touched_and_below_it_all_is_dull_at_once() {
        let mut dice = Below::new(48000.0, 5, Default::default());
        let noise: [Vec<f32>; 2] = std::array::from_fn(|_| (0..RATE * 2).map(|_| dice.roll() - 0.5).collect());
        assert!(through(&noise, |_| 0.0) == noise);
        for deep in [0.02, 1.0, 4.0, 40.0] {
            let out = through(&noise, |t| if t < 0.5 { 0.0 } else if t < 1.5 { deep } else { 0.0 });
            assert!(out[0][..RATE / 2] == noise[0][..RATE / 2]);
            let (was, now) = (bright(&noise[0]), bright(&out[0]));
            let lost = |from: usize, to: usize| level(&was[from..to]) - level(&now[from..to]);
            assert!(lost(RATE * 7 / 10, RATE * 14 / 10) > 25.0, "{deep} m: {} dB less", lost(RATE * 7 / 10, RATE * 14 / 10));
            // Shut 80 ms after the ears went in, open as soon after they came out.
            let ms = RATE / 1000;
            assert!(lost(580 * ms, 620 * ms) > 25.0, "{deep} m, 80 ms after: {}", lost(580 * ms, 620 * ms));
            assert!(lost(1580 * ms, 1620 * ms) < 1.0, "{deep} m, up for 80 ms: {}", lost(1580 * ms, 1620 * ms));
            // Without a step.
            let jump = |d: &[f32]| d.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!(jump(&out[0]) <= jump(&noise[0]) * 1.01);
        }
        assert!(through(&noise, |_| f32::NAN) == noise);
    }

    #[test]
    fn an_evening_from_below_is_twelve_to_twenty_decibels_softer() {
        let evening = evening(4);
        let whole = |d: &[Vec<f32>; 2]| level(&d[0][RATE * 2..]);
        let lost: Vec<f32> = [0.3, 2.0, 8.0].map(|deep| whole(&evening) - whole(&through(&evening, |_| deep))).to_vec();
        println!("softer by {lost:.1?} dB at 0.3, 2 and 8 m");
        assert!(lost.iter().all(|l| (12.0..21.0).contains(l)) && lost[0] < lost[2], "{lost:?}");
    }

    /// Twelve seconds: on the beach, a dive with four strokes, up again.
    fn a_dive() -> ([Vec<f32>; 2], [Vec<f32>; 2]) {
        let deep = |t: f32| if (4.0..9.0).contains(&t) { ((t - 4.0) * 1.2).min(2.2).min((9.0 - t) * 1.6).max(0.03) } else { 0.0 };
        let above = through(&evening(12), deep);
        let (mut engine, mut mixer) = nature_sound::engine(nature_sound::Config { sample_rate: RATE as u32, seed: 5, air: 0.0, ..Default::default() }, nature_sound::Bank::new());
        let diver = Diver::new(&mut engine, RATE as f32, 77).unwrap();
        let mut own = [vec![], vec![]];
        for n in 0..RATE * 12 / 480 {
            let t = n as f32 / 100.0;
            let stroke = |t: f32| ((t - 4.9) / 1.15).floor();
            let pull = ((4.9..8.6).contains(&t) && stroke(t) > stroke(t - 0.01)).then_some(0.65);
            diver.dives(&mut engine, deep(t), pull, true, loud(1.0));
            engine.update();
            let (mut out, mut past) = ([0.0; 960], [0.0; 960]);
            mixer.render_apart(&mut out, &mut past);
            assert!(out.iter().all(|v| v.abs() < 1e-9), "past the water, all of it");
            for f in past.chunks(2) {
                // The volume as it is at first: 0.7, squared.
                own[0].push(f[0] * super::super::nature::LOUDER * 0.49);
                own[1].push(f[1] * super::super::nature::LOUDER * 0.49);
            }
        }
        (above, own)
    }

    #[test]
    fn one_hears_oneself_down_there_and_nothing_of_it_above() {
        let (above, own) = a_dive();
        let part = |d: &[f32], from: f32, to: f32| level(&d[(from * RATE as f32) as usize..(to * RATE as f32) as usize]);
        let said = [(0.0, 3.9), (4.0, 4.3), (4.4, 4.8), (4.9, 8.6), (9.0, 9.3), (9.9, 12.0)].map(|(a, b)| (a, part(&own[0], a, b), part(&above[0], a, b)));
        println!("from, own, the world: {said:.1?}");
        assert!(own.iter().flatten().all(|v| v.is_finite() && v.abs() < 0.9));
        assert!(said[0].1 < -100.0 && said[5].1 < -80.0, "silent in the air: {said:?}");
        // The gulp and the strokes stand out of what is left of the world.
        assert!(said[1].1 > said[1].2 && said[3].1 > said[3].2, "{said:?}");
    }

    /// `SIDE_BY_SIDE=<folder> cargo test a_dive_for_ears -- --ignored`: `dive.f32`, raw stereo at 48000.
    #[test]
    #[ignore = "for ears"]
    fn a_dive_for_ears() {
        let (above, own) = a_dive();
        let folder = std::env::var("SIDE_BY_SIDE").unwrap();
        for (name, much) in [("dive", 1.0), ("dive-world-alone", 0.0)] {
            let bytes: Vec<u8> = (0..above[0].len()).flat_map(|i| [0, 1].map(|c| above[c][i] + own[c][i] * much)).flat_map(f32::to_le_bytes).collect();
            std::fs::write(format!("{folder}/{name}.f32"), bytes).unwrap();
        }
    }
}
