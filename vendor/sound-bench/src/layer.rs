//! One layer of a sound: something that makes a noise, its shape in time, and what is done to it.
use crate::dsp::{Down, Line, Noise, Push, Rng, Svf, SvfSet, db, sine, wave};
use crate::engines::Engines;
use crate::filters::{LADDER, Rich, ladder};
use crate::knobs::L;
use crate::patch::{BANDS, Print, bands};
use crate::sample::{self, Take};
use crate::stretch::{Ask, Cuts, Tones, Way};
use crate::tables;

/// Samples worked out at a time; the knobs move once for each.
pub const BLOCK: usize = 32;
pub type Block = [f32; BLOCK];

const VOICES: usize = 16;
const MODES: usize = 16;
const SPARKS: usize = 32;
/// Down to this share a sound counts as over: 100 dB.
const GONE: f32 = 1e-5;

/// The notes in things that are struck, against their lowest, and how much sooner the high ones die.
const MATERIALS: [([f32; MODES], f32); 4] = [
    ([1.0, 2.57, 3.01, 4.95, 5.64, 6.7, 8.1, 9.4, 10.8, 12.3, 13.9, 15.1, 16.7, 18.2, 19.9, 21.5], 1.35),
    ([1.0, 2.32, 2.36, 4.25, 4.31, 6.63, 6.7, 9.38, 9.5, 12.2, 12.5, 15.4, 15.9, 18.9, 19.4, 23.0], 0.8),
    ([1.0, 1.73, 2.41, 2.92, 3.87, 4.36, 5.9, 6.3, 7.2, 8.6, 9.7, 11.1, 12.6, 14.3, 16.2, 18.5], 0.62),
    ([0.5, 1.0, 1.183, 1.506, 2.0, 2.514, 2.662, 3.011, 4.166, 5.433, 6.796, 8.215, 9.9, 11.6, 13.5, 15.4], 0.75),
];

#[derive(Clone, Copy, Default)]
struct Mode {
    at: f32,
    loud: f32,
    ratio: f32,
    damp: f32,
}

#[derive(Clone, Copy, Default)]
struct Spark {
    at: f32,
    step: f32,
    loud: f32,
    left: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Waits,
    Up,
    Falls,
    LetGo,
    Over,
}

/// What the whole voice tells each of its layers.
pub struct Told<'a> {
    pub rate: f32,
    /// How many times higher it is played.
    pub higher: f32,
    /// How many times longer.
    pub longer: f32,
    pub held: bool,
    pub loops: bool,
    pub print: &'a Print,
    pub takes: &'a [Take],
    pub strike: usize,
    /// Beats a minute of the song it plays in; 0 if there is none.
    pub tempo: f32,
}

pub struct Layer {
    stage: Stage,
    env: f32,
    /// Seconds since this layer began.
    age: f32,
    waited: f32,
    phases: [f32; VOICES],
    /// Where each voice's own wandering is, -1 to 1 or so, and where it is drawn to.
    drifts: [[f32; 2]; VOICES],
    second: f32,
    last: f32,
    /// Which take, and how far into it.
    take: usize,
    place: f64,
    /// How many seconds of it are over already when it begins.
    skip: f32,
    /// Longer or shorter than it is: then `place` is where the time stands, and these know where they read.
    bends: bool,
    cuts: Cuts,
    /// Only where a sound uses them.
    tones: Option<Box<Tones>>,
    noise: [Noise; 2],
    filters: [Svf; 2],
    pipes: [Line; 2],
    dull: [f32; 2],
    robot: f32,
    modes: [Mode; MODES],
    sparks: [Spark; SPARKS],
    strips: [Svf; BANDS],
    gains: [f32; BANDS],
    down: [Down<2>; 2],
    push: [Push; 2],
    heat: [Push; 2],
    rich: [Rich; 2],
    /// Only where a sound uses them: they are big, and are made when it is loaded.
    engines: Option<Box<Engines>>,
    mix: [f32; 3],
    fresh: bool,
    quiet: u32,
    /// How loud it was at its loudest lately, for a meter.
    pub heard: f32,
}

impl Layer {
    pub fn new(rate: f32) -> Self {
        let line = || Line::new((rate / 22.0) as usize + 4);
        Self {
            stage: Stage::Over,
            env: 0.0,
            age: 0.0,
            waited: 0.0,
            phases: [0.0; VOICES],
            drifts: [[0.0; 2]; VOICES],
            second: 0.0,
            last: 0.0,
            take: 0,
            place: 0.0,
            skip: 0.0,
            bends: false,
            cuts: Cuts::default(),
            tones: None,
            noise: Default::default(),
            filters: Default::default(),
            pipes: [line(), line()],
            dull: [0.0; 2],
            robot: 0.0,
            modes: Default::default(),
            sparks: [Spark::default(); SPARKS],
            strips: [Svf::default(); BANDS],
            gains: [0.0; BANDS],
            down: Default::default(),
            push: Default::default(),
            heat: Default::default(),
            rich: [Rich::new(rate), Rich::new(rate)],
            engines: None,
            mix: [0.0; 3],
            fresh: true,
            quiet: 0,
            heard: 0.0,
        }
    }

    /// Asks for memory, so not while it plays.
    pub fn needs(&mut self, k: &[f32], rate: f32, stretches: bool) {
        let kind = k[L::kind as usize] as u32;
        if kind == 8 {
            tables::make(k[L::table as usize] as usize);
        }
        if kind == 9 {
            sample::make();
            if stretches && k[L::way as usize] as u32 == 2 && self.tones.is_none() {
                self.tones = Some(Box::new(Tones::new(rate)));
            }
        }
        if kind == 7 && self.engines.is_none() {
            self.engines = Some(Engines::new(rate));
        }
    }

    /// Just started, but so many seconds of what was recorded are over already.
    pub fn skip(&mut self, seconds: f32) {
        self.skip = seconds;
    }

    /// Just started, but the sound is to seem as if it had been going: what only dies away is over, and nothing waits.
    pub fn join(&mut self, k: &[f32]) {
        if k[L::kind as usize] as u32 == 4 || k[L::sustain as usize] <= 0.0 {
            (self.stage, self.quiet) = (Stage::Over, 99);
        }
        (self.waited, self.age) = (f32::MAX, crate::player::SETTLED);
    }

    pub fn start(&mut self, k: &[f32], rng: &mut Rng) {
        self.stage = Stage::Waits;
        self.skip = 0.0;
        (self.env, self.age, self.waited, self.second, self.last, self.robot, self.fresh, self.quiet) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, true, 0);
        // One tone always starts at the same place, so that a thump is the same thump; several begin anywhere.
        for (i, p) in self.phases.iter_mut().enumerate() {
            *p = if i == 0 { 0.0 } else { rng.roll() };
        }
        if k[L::drift as usize] > 0.0 {
            // Never quite in tune to begin with either.
            for d in &mut self.drifts {
                *d = [rng.bi() * 0.7; 2];
            }
        }
        self.filters = Default::default();
        self.strips = [Svf::default(); BANDS];
        self.gains = [0.0; BANDS];
        self.dull = [0.0; 2];
        self.down.iter_mut().for_each(Down::clear);
        self.push.iter_mut().chain(&mut self.heat).for_each(Push::clear);
        self.rich.iter_mut().for_each(Rich::clear);
        if k[L::kind as usize] as u32 == 7
            && let Some(e) = &mut self.engines
        {
            e.start(k);
        }
        self.pipes.iter_mut().for_each(Line::clear);
        self.sparks = [Spark::default(); SPARKS];
        let m = k[L::material as usize].clamp(0.0, 3.0);
        let (low, part) = ((m as usize).min(2), m - (m as usize).min(2) as f32);
        let ((a, da), (b, db)) = (&MATERIALS[low], &MATERIALS[low + 1]);
        let soft = 2.4 * (1.0 - k[L::bright as usize]);
        let mut sum = 0.0;
        for (i, mode) in self.modes.iter_mut().enumerate() {
            let ratio = a[i] * (b[i] / a[i]).powf(part);
            let loud = ratio.max(0.7).powf(-soft) * (0.75 + 0.5 * rng.roll());
            sum += loud * loud;
            *mode = Mode { at: 0.0, loud, ratio, damp: ratio.max(1.0).powf(da + (db - da) * part) };
        }
        self.modes.iter_mut().for_each(|m| m.loud /= sum.sqrt());
    }

    pub fn over(&self) -> bool {
        self.stage == Stage::Over && self.quiet > 8
    }

    /// Adds this layer to what is heard and to what the room gets.
    pub fn run(&mut self, k: &[f32], told: &Told, rng: &mut Rng, out: &mut [Block; 2], room: &mut [Block; 2]) {
        let g = |l: L| k[l as usize];
        let kind = g(L::kind) as u32;
        if kind == 0 {
            (self.stage, self.quiet) = (Stage::Over, 99);
            return;
        }
        if self.stage == Stage::Over && self.quiet > 8 {
            return;
        }
        let rate = told.rate;
        let block = BLOCK as f32 / rate;
        if self.stage == Stage::Waits {
            // A layer that has not begun when the trigger is let go still comes, but not in what goes on until stopped.
            if told.loops && !told.held {
                (self.stage, self.quiet) = (Stage::Over, 99);
                return;
            }
            if self.waited + 0.5 * block < g(L::delay) * told.longer {
                self.waited += block;
                return;
            }
            self.stage = Stage::Up;
            if kind == 9 {
                (self.take, self.bends) = (sample::choose(told.takes, 12.0 * told.higher.log2(), told.strike), false);
                self.place = told.takes.get(self.take).map_or(0.0, |t| (t.rate * (g(L::from) + self.skip * pace(t, told.tempo) / g(L::stretch))) as f64);
            }
        }
        let own_end = kind == 4 || (kind == 6 && !told.loops);
        let slid = |time: f32| 1.0 - (-3.0 * self.age / (time * told.longer)).exp();
        let higher = if g(L::tracks) > 0.5 { told.higher } else { 1.0 };
        let bent = (g(L::bend) / 12.0 * slid(g(L::bend_time))).exp2();
        let note = (g(L::pitch) * higher * bent).clamp(4.0, rate * 0.45);

        let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
        let spread = g(L::spread);
        let drift = g(L::drift);
        if drift > 0.0 && (kind == 1 || kind == 8) {
            // A walk that is drawn home, and smoothed, for a circuit warms and cools and does not jump.
            let (home, soft) = ((-1.6 * block).exp(), 1.0 - (-9.0 * block).exp());
            let push = 0.9 * (1.0 - home * home).sqrt();
            for d in self.drifts.iter_mut().take((g(L::voices) as usize).clamp(1, VOICES)) {
                d[1] = d[1] * home + rng.bi() * push;
                d[0] += (d[1] - d[0]) * soft;
            }
        }
        // In octaves.
        let wander = |v: usize, drifts: &[[f32; 2]; VOICES]| if drift > 0.0 { drifts[v][0] * drift / 1200.0 } else { 0.0 };
        match kind {
            1 => {
                let many = (g(L::voices) as usize).clamp(1, VOICES);
                let (shape, width) = (g(L::shape), g(L::width));
                // At twice the rate, or high notes fold back.
                let mut twice = [[[0.0; BLOCK]; 2]; 2];
                for v in 0..many {
                    let off = if many == 1 { 0.0 } else { v as f32 / (many - 1) as f32 * 2.0 - 1.0 };
                    let step = (note * (off * g(L::detune) / 1200.0 + wander(v, &self.drifts)).exp2() / rate).min(0.45);
                    let loud = 0.6 / (many as f32).sqrt();
                    let (l, r) = (loud * (1.0 - (off * spread).max(0.0)), loud * (1.0 + (off * spread).min(0.0)));
                    let mut at = self.phases[v];
                    for i in 0..BLOCK {
                        for half in 0..2 {
                            let x = wave(at, step * 0.5, shape, width);
                            twice[0][half][i] += x * l;
                            twice[1][half][i] += x * r;
                            at += step * 0.5;
                            at -= at.floor();
                        }
                    }
                    self.phases[v] = at;
                }
                (left, right) = (self.down[0].block(&twice[0]), self.down[1].block(&twice[1]));
            }
            2 => {
                let color = g(L::color);
                for i in 0..BLOCK {
                    let (a, b) = (rng.bi(), rng.bi());
                    let x = self.noise[0].next(a, color);
                    let y = self.noise[1].next(b, color);
                    left[i] = x * 0.8;
                    right[i] = (x + (y - x) * spread) * 0.8;
                }
            }
            3 => {
                let rest = g(L::index_rest);
                let depth = g(L::index) * (rest + (1.0 - rest) * (-3.0 * self.age / (g(L::index_fall) * told.longer)).exp()) / std::f32::consts::TAU;
                let (step, other) = (note / rate, (note * g(L::ratio) / rate).min(0.49));
                let own = g(L::feedback) * 0.28;
                for i in 0..BLOCK {
                    self.last = 0.5 * (self.last + sine(self.second + self.last * own));
                    let x = sine(self.phases[0] + depth * self.last) * 0.6;
                    self.phases[0] = (self.phases[0] + step).fract();
                    self.second = (self.second + other).fract();
                    (left[i], right[i]) = (x, x);
                }
            }
            4 => {
                let ring = g(L::ring) * told.longer;
                let mut loudest: f32 = 0.0;
                for m in &mut self.modes {
                    let step = note * m.ratio / rate;
                    if step > 0.45 || m.loud < GONE {
                        continue;
                    }
                    let fall = (-6.9078 * m.damp / (ring * rate)).exp();
                    for x in &mut left {
                        *x += sine(m.at) * m.loud * 0.8;
                        m.at += step;
                        m.at -= m.at.floor();
                        m.loud *= fall;
                    }
                    loudest = loudest.max(m.loud);
                }
                // What strikes makes a noise too, for a moment.
                let hard = g(L::bright);
                if self.age < 0.03 {
                    for (i, x) in left.iter_mut().enumerate() {
                        let t = self.age + i as f32 / rate;
                        *x += self.noise[0].next(rng.bi(), 0.4 + 0.6 * hard) * (0.15 + 0.5 * hard) * (-t * (300.0 + 900.0 * hard)).exp();
                    }
                }
                right = left;
                if loudest < GONE {
                    self.stage = Stage::Over;
                }
            }
            5 => {
                let (often, length, color) = (g(L::rate) / rate, g(L::spark), g(L::color));
                let fall = (-6.9078 / (length * rate)).exp();
                // Many at once would be louder than few.
                let loud = 1.1 / (1.0 + g(L::rate) * length * 0.3).sqrt();
                for i in 0..BLOCK {
                    if rng.roll() < often
                        && let Some(s) = self.sparks.iter_mut().find(|s| s.loud < 1e-4)
                    {
                        let step = (note * (rng.bi() * g(L::scatter) / 12.0).exp2() / rate).min(0.45);
                        let hit = rng.roll();
                        *s = Spark { at: 0.0, step, loud: loud * (0.12 + 0.88 * hit * hit), left: 0.5 - 0.5 * rng.bi() * spread };
                    }
                    let hiss = rng.bi() * color * 1.4;
                    for s in &mut self.sparks {
                        if s.loud >= 1e-4 {
                            let x = (sine(s.at) * (1.0 - color) + hiss) * s.loud;
                            left[i] += x * s.left * 2.0;
                            right[i] += x * (1.0 - s.left) * 2.0;
                            s.at = (s.at + s.step).fract();
                            s.loud *= fall;
                        }
                    }
                }
            }
            7 => {
                if let Some(e) = &mut self.engines {
                    e.run(k, note, told.held || self.age < 0.02, spread, &mut left, &mut right);
                }
            }
            8 => {
                if let Some(table) = tables::get(g(L::table) as usize) {
                    let many = (g(L::voices) as usize).clamp(1, VOICES);
                    let (place, fan, warp, by) = (g(L::place), g(L::fan), g(L::warp) as u32, g(L::warp_by));
                    let haste = tables::haste(warp, by);
                    let loud = 0.6 / (many as f32).sqrt();
                    let mut twice = [[[0.0; BLOCK]; 2]; 2];
                    for v in 0..many {
                        // Not evenly apart, or they would all beat together. Next to one another in pitch is left and right.
                        let even = if many == 1 { 0.0 } else { v as f32 / (many - 1) as f32 * 2.0 - 1.0 };
                        let off = even * (0.8 + 0.2 * even.abs()) + if many > 2 { 0.09 * sine(v as f32 * 0.381_97) } else { 0.0 };
                        let side = if v % 2 == 0 { -1.0 } else { 1.0 } * if many == 1 { 0.0 } else { 0.35 + 0.65 * even.abs() } * spread;
                        let step = (note * (off * g(L::detune) / 1200.0 + wander(v, &self.drifts)).exp2() / rate).min(0.45) * 0.5;
                        let (l, r) = (loud * (1.0 - side.max(0.0)), loud * (1.0 + side.min(0.0)));
                        let (size, here) = (tables::Table::size(step * 2.0 * haste), place + even * fan * 0.5);
                        let waves = table.between(size, here);
                        let mut at = self.phases[v];
                        for i in 0..BLOCK {
                            for half in 0..2 {
                                let (x, by) = tables::warped(warp, by, haste, at);
                                let y = waves.at(x) * by;
                                twice[0][half][i] += y * l;
                                twice[1][half][i] += y * r;
                                at += step;
                                at -= at.floor();
                            }
                        }
                        self.phases[v] = at;
                    }
                    (left, right) = (self.down[0].block(&twice[0]), self.down[1].block(&twice[1]));
                }
            }
            9 => {
                if let Some(t) = told.takes.get(self.take).filter(|t| !t.over(self.place)) {
                    let own = if g(L::tracks) > 0.5 { t.note } else { 0.0 };
                    let step = (t.rate / rate * higher * bent * ((g(L::shift) - own) / 12.0).exp2()) as f64;
                    // One that has a tempo is as long whatever its note; another is shorter the higher it is, as on a tape.
                    let fast = if t.bpm.is_some() { (t.rate / rate * pace(t, told.tempo)) as f64 } else { step } / g(L::stretch) as f64;
                    if !self.bends && t.round.is_none() && (fast / step - 1.0).abs() > 1e-6 {
                        self.bends = true;
                        let ask = Ask { rate, step, fast, way: way(g(L::way)) };
                        self.cuts.start(t, &ask, self.place);
                        if let Some(tones) = self.tones.as_mut().filter(|_| ask.way == Way::Music) {
                            tones.start(t, &ask, self.place);
                        }
                    }
                    if self.bends {
                        let (ask, mut out) = (Ask { rate, step, fast, way: way(g(L::way)) }, [[0.0; BLOCK]; 2]);
                        match &mut self.tones {
                            Some(tones) if ask.way == Way::Music => tones.run(t, &ask, self.place, &mut out),
                            _ => self.cuts.run(t, &ask, self.place, &mut out),
                        }
                        [left, right] = out;
                        self.place += fast * BLOCK as f64;
                    } else {
                        for i in 0..BLOCK {
                            [left[i], right[i]] = t.at(self.place);
                            self.place = t.onward(self.place, step);
                        }
                    }
                } else {
                    self.stage = Stage::Over;
                }
            }
            _ => {
                let frames = told.print.levels.len() / BANDS;
                let at = self.age / (told.print.hop * g(L::stretch) * told.longer).max(1e-4);
                let last = frames.saturating_sub(1) as f32;
                if frames == 0 || (!told.loops && at > last + 1.0) {
                    self.stage = Stage::Over;
                } else {
                    // On and on: there and back over all but its beginning.
                    let from = (last * 0.2).floor();
                    let at = if at > last && last > from {
                        let on = (at - last) % (2.0 * (last - from));
                        if on < last - from { last - on } else { from + on - (last - from) }
                    } else {
                        at
                    };
                    let (row, part) = ((at as usize).min(frames - 1), at.fract());
                    let next = (row + 1).min(frames - 1);
                    let moved = (g(L::shift) / 12.0).exp2() * higher;
                    let hiss: Block = std::array::from_fn(|_| rng.bi());
                    for (b, middle) in bands().into_iter().enumerate() {
                        let (one, two) = (told.print.levels[row * BANDS + b], told.print.levels[next * BANDS + b]);
                        let f = middle * moved;
                        let want = if f > rate * 0.42 || at > last { 0.0 } else { (one + (two - one) * part) * (rate / f).sqrt() * STRIP };
                        let have = self.gains[b];
                        self.gains[b] = want;
                        if want < 1e-6 && have < 1e-6 {
                            continue;
                        }
                        let set = SvfSet::new(f, STRIP_Q, rate);
                        for i in 0..BLOCK {
                            let loud = have + (want - have) * (i as f32 / BLOCK as f32);
                            left[i] += self.strips[b].run(hiss[i], &set).1 * loud;
                        }
                    }
                }
                right = left;
            }
        }

        // Its shape in time.
        if own_end {
            let up = g(L::attack).min(0.0006) * rate;
            for i in 0..BLOCK {
                self.env = (self.env + 1.0 / up).min(1.0);
                left[i] *= self.env;
                right[i] *= self.env;
            }
            self.age += block;
        } else {
            let slow = rate * told.longer;
            let (up, sustain) = (1.0 / (g(L::attack) * slow), g(L::sustain));
            let (fall, go) = ((-6.9078 / (g(L::decay) * slow)).exp(), (-6.9078 / (g(L::release) * slow)).exp());
            let stays = (g(L::attack) + g(L::stay)) * told.longer;
            for i in 0..BLOCK {
                match self.stage {
                    Stage::Up => {
                        self.env = (self.env + up).min(1.0);
                        if !told.held && told.loops {
                            self.stage = Stage::LetGo;
                        } else if self.env >= 1.0 && self.age >= stays {
                            self.stage = Stage::Falls;
                        }
                    }
                    Stage::Falls => {
                        self.env = sustain + (self.env - sustain) * fall;
                        // What dies away by itself runs its course, held or not.
                        if !told.held && sustain > 0.0 {
                            self.stage = Stage::LetGo;
                        } else if sustain <= 0.0 && self.env < GONE {
                            self.stage = Stage::Over;
                        }
                    }
                    Stage::LetGo => {
                        self.env *= go;
                        if self.env < GONE {
                            self.stage = Stage::Over;
                        }
                    }
                    _ => self.env = 0.0,
                }
                self.age += 1.0 / rate;
                left[i] *= self.env;
                right[i] *= self.env;
            }
        }

        // What is done to it.
        let robot = g(L::robot);
        if robot > 0.001 {
            let step = g(L::robot_at) / rate;
            for i in 0..BLOCK {
                let by = 1.0 - robot + robot * sine(self.robot) * 1.4;
                left[i] *= by;
                right[i] *= by;
                self.robot = (self.robot + step).fract();
            }
        }
        let drive = g(L::drive);
        if drive > 0.001 {
            for (side, p) in [&mut left, &mut right].into_iter().zip(&mut self.push) {
                p.block(side, drive);
            }
        }
        let filter = g(L::filter) as u32;
        let heat = g(L::heat);
        if filter > 0 && heat > 0.001 {
            for (side, p) in [&mut left, &mut right].into_iter().zip(&mut self.heat) {
                p.block(side, heat);
            }
        }
        if filter >= LADDER {
            let at = g(L::cutoff) * (g(L::cutoff_bend) * slid_at(self.age, g(L::cutoff_time) * told.longer)).exp2();
            let ring = (g(L::q) / 0.3).ln() / (40.0f32 / 0.3).ln();
            let ring = ring.clamp(0.0, 1.0);
            if filter == LADDER {
                ladder(&mut self.rich, at, ring, rate, [&mut left, &mut right]);
            } else {
                for (side, f) in [&mut left, &mut right].into_iter().zip(&mut self.rich) {
                    f.run(filter, at, ring, rate, side);
                }
            }
        } else if filter > 0 {
            let at = g(L::cutoff) * (g(L::cutoff_bend) * slid_at(self.age, g(L::cutoff_time) * told.longer)).exp2();
            let set = SvfSet::new(at, g(L::q), rate);
            for (side, f) in [&mut left, &mut right].into_iter().zip(&mut self.filters) {
                for x in side {
                    let (low, band, high) = f.run(*x, &set);
                    *x = match filter {
                        1 => low,
                        2 => high,
                        3 => band,
                        _ => low + high,
                    };
                }
            }
        }
        let pipe = g(L::pipe);
        if pipe > 0.001 {
            let back = rate / g(L::pipe_at) - 1.0;
            let keep = (1.0 - pipe * pipe).sqrt().max(0.2);
            for ((side, line), dull) in [&mut left, &mut right].into_iter().zip(&mut self.pipes).zip(&mut self.dull) {
                for x in side {
                    *dull += (line.back(back) - *dull) * 0.7;
                    let y = *x + *dull * pipe;
                    line.push(y);
                    *x = y * keep;
                }
            }
        }

        let level = db(g(L::level));
        let pan = g(L::pan);
        let want = [level * (1.0 - pan.max(0.0)), level * (1.0 + pan.min(0.0)), g(L::room)];
        let have = if self.fresh { want } else { self.mix };
        (self.mix, self.fresh) = (want, false);
        let mut peak: f32 = 0.0;
        for i in 0..BLOCK {
            let t = i as f32 / BLOCK as f32;
            let [a, b, c] = std::array::from_fn(|n| have[n] + (want[n] - have[n]) * t);
            let (l, r) = (left[i] * a, right[i] * b);
            peak = peak.max(l.abs()).max(r.abs());
            out[0][i] += l;
            out[1][i] += r;
            room[0][i] += l * c;
            room[1][i] += r * c;
        }
        self.heard = self.heard.max(peak);
        self.quiet = if self.stage == Stage::Over && peak < GONE * 4.0 { self.quiet + 1 } else { 0 };
    }
}

/// How much faster than it was recorded it goes to keep up with a song.
fn pace(t: &Take, tempo: f32) -> f32 {
    t.bpm.filter(|_| tempo > 0.0).map_or(1.0, |b| tempo / b)
}

fn way(knob: f32) -> Way {
    [Way::Voice, Way::Drums, Way::Music][(knob as usize).min(2)]
}

/// How narrow a strip of a print is, and what makes noise through it as loud as was measured: tests/bench.test.mjs checks it.
const STRIP_Q: f32 = 4.2;
const STRIP: f32 = 1.55;

fn slid_at(age: f32, time: f32) -> f32 {
    1.0 - (-3.0 * age / time).exp()
}
