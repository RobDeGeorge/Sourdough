//! Plays one sound, several times at once if need be. `render` never asks for memory and never waits.
use crate::dsp::{Rng, db, sine};
use crate::effects::{Effects, ceiling};
use crate::knobs::{COUNT, INPUTS, LAYER_COUNT, LAYERS, L, SOURCES, W, find, knob, of};
use crate::layer::{BLOCK, Block, Layer, Told};
use crate::patch::{BANDS, DRAWN, FRAMES, Patch, Print, ROUTES, Route};
use crate::sample::Take;
use std::sync::Arc;

const LFOS: usize = 3;
/// Seconds after which nothing of a start is left; not more, or a sample is too little to add to it.
pub const SETTLED: f32 = 30.0;
const ENVS: usize = 2;
/// All that can move a knob, and then how far round each wobble is.
pub const MOVERS: usize = INPUTS + SOURCES.len() + LFOS;

struct Voice {
    layers: Vec<Layer>,
    on: bool,
    held: bool,
    /// Seconds since it began.
    age: f32,
    higher: f32,
    /// How many octaves off the note it slides in from.
    slide: f32,
    longer: f32,
    loud: f32,
    /// How hard it was struck, 0 to 1.
    touch: f32,
    chance: f32,
    turns: [f32; LFOS],
    /// Where a random wobble comes from and goes to.
    between: [[f32; 2]; LFOS],
    envs: [f32; ENVS],
    /// Whether each envelope has been all the way up.
    been: [bool; ENVS],
    movers: [f32; MOVERS],
    /// Its last sample, for when it is cut short.
    last: [f32; 2],
    k: [f32; COUNT],
}

/// A whole sound that lies on top of another.
struct Over {
    name: String,
    player: Player,
    on: bool,
    level: f32,
    /// The level on its way there, so that it makes no step.
    now: f32,
    pitch: f32,
    delay: f32,
    every: f32,
    loose: f32,
    roam: f32,
    /// Where it is heard, left to right, and where it was a moment ago.
    side: [f32; 2],
    /// Seconds until it begins, and how loud.
    waits: Option<(f32, f32, f32)>,
    /// What goes on by itself on a sound that does not is let go with it, in so many seconds.
    lasts: Option<f32>,
    /// The input whose switching on starts it, and whether that was off since.
    when: Option<usize>,
    ready: bool,
}

impl Over {
    /// Whether it begins with the sound it lies on.
    fn first(&self) -> bool {
        self.on && self.when.is_none()
    }

    /// Told as the sound begins: a switch that is on already sets off nothing, but what lasts as long as it is on is heard.
    fn readies(&mut self, told: &[f32; INPUTS]) {
        self.ready = self.when.is_some_and(|i| told[i] < 0.5) || self.player.goes_on();
    }
}

pub struct Player {
    over: Vec<Over>,
    /// How it was started last.
    struck: (f32, f32),
    /// It was started, goes on by itself, and has not been let go.
    going: bool,
    /// Whether it was started, and whether a knob was turned, since `stirred` was last asked.
    stir: (bool, bool),
    rate: f32,
    rng: Rng,
    voices: Vec<Voice>,
    want: [f32; COUNT],
    now: [f32; COUNT],
    names: Vec<String>,
    told: [f32; INPUTS],
    inputs: [f32; INPUTS],
    routes: [Route; ROUTES],
    prints: [Print; LAYERS],
    samples: [Arc<Vec<Take>>; LAYERS],
    /// How often it was struck: whose turn it is among several takes.
    strikes: usize,
    /// Beats a minute of the song it plays in; 0 if there is none.
    tempo: f32,
    effects: Effects,
    out: [Block; 2],
    at: usize,
    quiet: f32,
    curves: [[f32; DRAWN + 1]; LFOS],
    /// What is left of notes that were cut short, dying away in a moment instead of a click.
    cut_off: [f32; 2],
    /// Where every knob stands for the newest note, and what moves them.
    seen: [f32; COUNT],
    movers: [f32; MOVERS],
}

impl Player {
    /// Up to six at once. Takes a few megabytes; make it where that does no harm.
    pub fn new(rate: f32, seed: u32) -> Self {
        Self::with_voices(rate, seed, 6)
    }

    pub fn with_voices(rate: f32, seed: u32, voices: usize) -> Self {
        let rate = rate.clamp(8000.0, 192_000.0);
        let voice = || Voice {
            layers: (0..LAYERS).map(|_| Layer::new(rate)).collect(),
            on: false,
            held: false,
            age: 0.0,
            higher: 1.0,
            slide: 0.0,
            longer: 1.0,
            loud: 1.0,
            touch: 1.0,
            chance: 0.0,
            turns: [0.0; LFOS],
            between: [[0.0; 2]; LFOS],
            envs: [0.0; ENVS],
            been: [false; ENVS],
            movers: [0.0; MOVERS],
            last: [0.0; 2],
            k: [0.0; COUNT],
        };
        let all = std::array::from_fn(|i| knob(i).def);
        Self {
            over: Vec::new(),
            struck: (0.0, 1.0),
            going: false,
            stir: (false, false),
            rate,
            rng: Rng::new(seed),
            voices: (0..voices.clamp(1, 16)).map(|_| voice()).collect(),
            want: all,
            now: all,
            names: Vec::new(),
            told: [0.0; INPUTS],
            inputs: [0.0; INPUTS],
            routes: [Route::default(); ROUTES],
            prints: Default::default(),
            samples: Default::default(),
            strikes: 0,
            tempo: 0.0,
            effects: Effects::new(rate),
            out: [[0.0; BLOCK]; 2],
            at: BLOCK,
            quiet: 1e9,
            curves: [[0.0; DRAWN + 1]; LFOS],
            cut_off: [0.0; 2],
            seen: all,
            movers: [0.0; MOVERS],
        }
    }

    /// Another sound, or the same one changed. What is sounding goes on and becomes the new one. This one does ask for memory.
    pub fn load(&mut self, patch: &Patch) {
        self.want = patch.knobs;
        self.curves = patch.curves;
        if !self.sounds() {
            self.now = self.want;
        }
        self.routes = [Route::default(); ROUTES];
        self.routes[..patch.routes.len().min(ROUTES)].copy_from_slice(&patch.routes[..patch.routes.len().min(ROUTES)]);
        // An input that is still there stays where the game has put it.
        let kept: Vec<Option<f32>> = patch.inputs.iter().map(|i| self.names.iter().position(|n| *n == i.name).map(|at| self.told[at])).collect();
        self.names = patch.inputs.iter().map(|i| i.name.clone()).collect();
        self.told = [0.0; INPUTS];
        for (i, input) in patch.inputs.iter().enumerate() {
            self.told[i] = kept[i].unwrap_or(input.at);
        }
        if !self.sounds() {
            self.inputs = self.told;
        }
        for (mine, new) in self.prints.iter_mut().zip(&patch.prints) {
            mine.levels.reserve(BANDS * FRAMES);
            mine.levels.clone_from(&new.levels);
            mine.hop = new.hop;
        }
        self.samples.clone_from(&patch.samples);
        for v in &mut self.voices {
            for (n, layer) in v.layers.iter_mut().enumerate() {
                layer.needs(&patch.knobs[of(n, L::kind)..][..LAYER_COUNT], self.rate, patch.stretches(n));
            }
        }
        let going = self.now[W::loops as usize] > 0.5 && self.voices.iter().any(|v| v.on && v.held);
        let mut old = std::mem::take(&mut self.over);
        for s in &patch.stack {
            // What lay there already goes on sounding, wherever in the pile it lies now.
            let mut o = match old.iter().position(|o| o.name == s.sound.name) {
                Some(i) => old.remove(i),
                None => Over { name: s.sound.name.clone(), player: Self::with_voices(self.rate, self.rng.bits(), 3), on: false, level: 0.0, now: 0.0, pitch: 0.0, delay: 0.0, every: 0.0, loose: 0.0, roam: 0.0, side: [0.0; 2], waits: None, lasts: None, when: None, ready: false },
            };
            o.player.load(&s.sound);
            o.player.tempo(self.tempo);
            let came = s.on && (!o.on || s.when != o.when || (s.every > 0.0) != (o.every > 0.0));
            // Asked to come more often: not only after the long wait it had begun.
            if s.every > 0.0 && s.every < o.every && let Some((left, ..)) = &mut o.waits {
                *left = left.min(s.every);
            }
            (o.every, o.loose, o.roam, o.when) = (s.every, s.loose, s.roam, s.when);
            (o.on, o.level, o.pitch, o.delay) = (s.on, db(s.level), s.pitch, s.delay);
            if came {
                o.now = o.level;
                o.readies(&self.told);
                if o.when.is_some() {
                    (o.waits, o.lasts) = (None, None);
                    o.player.stop();
                } else if going && o.every > 0.0 {
                    o.waits = Some((0.2, self.struck.0 + o.pitch, self.struck.1));
                } else if going && o.player.goes_on() {
                    o.player.start(self.struck.0 + o.pitch, self.struck.1);
                }
            } else if !o.on {
                o.player.stop();
                o.waits = None;
            }
            for (name, v) in self.names.iter().zip(&self.told) {
                o.player.input(name, *v);
            }
            self.over.push(o);
        }
    }

    /// Where every knob stands at this moment, moved by whatever moves it.
    pub fn seen(&self) -> &[f32; COUNT] {
        &self.seen
    }

    /// The inputs, then `SOURCES`, then how far round each wobble is.
    pub fn movers(&self) -> &[f32; MOVERS] {
        &self.movers
    }

    /// Beats a minute of the song it plays in: a recording that has a tempo of its own follows it. 0 is none.
    pub fn tempo(&mut self, bpm: f32) {
        if bpm == 0.0 || (20.0..=400.0).contains(&bpm) {
            self.tempo = bpm;
            self.over.iter_mut().for_each(|o| o.player.tempo(bpm));
        }
    }

    /// After `start`, and before anything of it was rendered: so many seconds of what it plays are over already. Only recordings heed it.
    pub fn skip(&mut self, seconds: f32) {
        if let Some(v) = self.voices.iter_mut().filter(|v| v.on && v.age == 0.0 && seconds >= 0.0).last() {
            v.layers.iter_mut().for_each(|l| l.skip(seconds));
        }
    }

    /// Whether it was started, goes on by itself, and has not been stopped.
    pub fn going(&self) -> bool {
        self.going
    }

    fn goes_on(&self) -> bool {
        self.want[W::loops as usize] > 0.5
    }

    /// Turns one knob, by its number (`find`), while it plays.
    pub fn turn(&mut self, knob_at: usize, value: f32) {
        if knob_at < COUNT && value.is_finite() {
            let k = knob(knob_at);
            let value = value.clamp(k.min, k.max);
            self.stir.1 |= value != self.want[knob_at];
            self.want[knob_at] = value;
        }
    }

    pub fn set(&mut self, id: &str, value: f32) -> bool {
        let at = find(id);
        at.into_iter().for_each(|i| self.turn(i, value));
        at.is_some()
    }

    /// Says where the throttle stands, 0 to 1. False if this sound has no such input.
    pub fn input(&mut self, name: &str, value: f32) -> bool {
        let at = self.names.iter().position(|n| n == name);
        at.into_iter().for_each(|i| self.input_at(i, value));
        at.is_some()
    }

    pub fn input_at(&mut self, i: usize, value: f32) {
        if i < INPUTS && value.is_finite() {
            self.told[i] = value.clamp(0.0, 1.0);
            if !self.sounds() {
                self.inputs[i] = self.told[i];
            }
            if let Some(name) = self.names.get(i) {
                self.over.iter_mut().for_each(|o| {
                    o.player.input(name, value);
                });
            }
        }
    }

    /// `semitones` up or down, at most 96; `loud` 0 to 2. What is no number starts nothing.
    pub fn start(&mut self, semitones: f32, loud: f32) {
        if !semitones.is_finite() || !loud.is_finite() {
            return;
        }
        let semitones = semitones.clamp(-96.0, 96.0);
        if self.voices.iter().all(|v| !v.on) {
            (self.now, self.inputs) = (self.want, self.told);
        }
        let glide = self.now[W::glide as usize];
        let before = if glide > 0.0 { self.voices.iter().filter(|v| v.on).min_by(|a, b| a.age.total_cmp(&b.age)).map(|v| v.note(glide)) } else { None };
        if self.now[W::loops as usize] > 0.5 {
            // An engine has one voice: starting it again lets the last one go.
            self.stop();
        }
        let at = self.voices.iter().position(|v| !v.on).unwrap_or_else(|| {
            let oldest = self.voices.iter().enumerate().max_by(|a, b| a.1.age.total_cmp(&b.1.age));
            oldest.map_or(0, |(i, _)| i)
        });
        self.stir.0 = true;
        self.strikes = self.strikes.wrapping_add(1);
        self.struck = (semitones, loud);
        self.going = self.goes_on();
        let rng = &mut self.rng;
        let lasts = if self.going { None } else { Some(self.now[W::hold as usize]) };
        for o in self.over.iter_mut().filter(|o| o.on) {
            if o.when.is_some() {
                (o.waits, o.lasts) = (None, None);
                o.readies(&self.told);
                continue;
            }
            // What comes again does not all come at once at the start.
            let first = if self.going && o.every > 0.0 { o.every * o.loose * rng.roll() } else { 0.0 };
            o.waits = Some((o.delay + first, semitones + o.pitch, loud));
            o.lasts = lasts.filter(|_| o.player.goes_on()).map(|s| s + o.delay);
        }
        let (rng, k, v) = (&mut self.rng, &self.now, &mut self.voices[at]);
        let g = |w: W| k[w as usize];
        if v.on {
            for (c, l) in self.cut_off.iter_mut().zip(v.last) {
                *c += l;
            }
        }
        (v.envs, v.been, v.last) = ([0.0; ENVS], [false; ENVS], [0.0; 2]);
        (v.on, v.held, v.age) = (true, true, 0.0);
        v.higher = ((semitones + rng.bi() * g(W::vary_pitch)) / 12.0).exp2();
        v.slide = before.map_or(0.0, |b| (b / v.higher).log2());
        v.touch = loud.clamp(0.0, 1.0);
        v.loud = loud.clamp(0.0, 2.0) * 10f32.powf(-rng.roll() * g(W::vary_level) / 20.0);
        v.longer = 1.0 + rng.bi() * g(W::vary_time);
        v.chance = rng.bi();
        v.turns = [0.0; LFOS];
        v.between = std::array::from_fn(|_| [rng.bi(), rng.bi()]);
        v.k = *k;
        for (n, layer) in v.layers.iter_mut().enumerate() {
            layer.start(&k[of(n, L::kind)..][..LAYER_COUNT], rng);
        }
        self.quiet = 0.0;
    }

    /// Lets go: it dies away as its releases say.
    pub fn stop(&mut self) {
        self.voices.iter_mut().for_each(|v| v.held = false);
        let going = std::mem::take(&mut self.going);
        for o in &mut self.over {
            o.player.stop();
            if going {
                o.waits = None;
            }
        }
    }

    /// Where its inputs were put, and how far they have come.
    pub(crate) fn told(&self) -> (&[f32; INPUTS], &[f32; INPUTS]) {
        (&self.told, &self.inputs)
    }

    /// Starts what goes on by itself as if it had been going for a while: without what sounds only at the start, such as an engine's ignition.
    /// For one that takes the place of another, a ship heard from inside after outside.
    pub fn join(&mut self, semitones: f32, loud: f32) {
        self.start(semitones, loud);
        if !self.going || !semitones.is_finite() || !loud.is_finite() {
            return;
        }
        for o in self.over.iter_mut().filter(|o| o.first() && o.every <= 0.0) {
            if o.player.goes_on() {
                o.waits = None;
                o.player.join(semitones.clamp(-96.0, 96.0) + o.pitch, loud);
            } else {
                (o.waits, o.lasts) = (None, None);
            }
        }
        if let Some(v) = self.voices.iter_mut().filter(|v| v.on).min_by(|a, b| a.age.total_cmp(&b.age)) {
            // All that moves it only at the start has arrived: slides, sweep, envelopes, wobbles that go once.
            v.age = SETTLED;
            for n in 0..ENVS {
                (v.envs[n], v.been[n]) = (self.now[W::env1_sustain as usize + 4 * n], true);
            }
            for n in 0..LFOS {
                if self.now[W::lfo1_once as usize + n] > 0.5 {
                    v.turns[n] = 1.0;
                }
            }
            for (n, layer) in v.layers.iter_mut().enumerate() {
                layer.join(&self.now[of(n, L::kind)..][..LAYER_COUNT]);
            }
        }
    }

    /// Whether it was started, and whether a knob was turned, since this was last asked.
    pub(crate) fn stirred(&mut self) -> (bool, bool) {
        std::mem::take(&mut self.stir)
    }

    /// Goes at once to where knobs and inputs were put: for what nobody hears just now.
    pub(crate) fn arrive(&mut self) {
        (self.now, self.inputs) = (self.want, self.told);
        self.over.iter_mut().for_each(|o| o.player.arrive());
    }

    /// Seconds after its start until all of it has come up: what is quiet before that may still be loud.
    pub(crate) fn settles(&self) -> f32 {
        let k = |i: usize| self.want[i];
        let layers = (0..LAYERS).filter(|n| k(of(*n, L::kind)) > 0.5).map(|n| k(of(n, L::delay)) + k(of(n, L::attack)));
        let movers = [(3, W::sweep_rise), (5, W::env1_attack), (6, W::env2_attack)];
        let moved = movers.into_iter().filter(|(n, _)| self.routes.iter().any(|r| r.by != 0.0 && r.from == INPUTS + n)).map(|(_, w)| k(w as usize));
        let over = self.over.iter().filter(|o| o.first() && o.every <= 0.0).map(|o| o.delay + o.player.settles());
        layers.chain(moved).chain(over).fold(0.0, f32::max)
    }

    /// Seconds in which a slow wobble takes it once from its quietest to its loudest and back, if one does so by much; else 0.
    pub(crate) fn swells(&self) -> f32 {
        let slow = |n: usize| {
            let much = |r: &&Route| r.from == INPUTS + n && r.by.abs() >= 0.12 && (0..LAYERS).any(|l| r.to == of(l, L::level));
            if self.routes.iter().any(|r| much(&r)) { (1.0 / self.want[W::lfo1_rate as usize + 2 * n]).min(30.0) } else { 0.0 }
        };
        (0..LFOS).map(slow).chain(self.over.iter().filter(|o| o.first() && o.every <= 0.0).map(|o| o.player.swells())).fold(0.0, f32::max)
    }

    /// Whether something in it comes again by chance, so that it may be quiet now and loud in a moment.
    pub(crate) fn by_chance(&self) -> bool {
        self.going && self.over.iter().any(|o| o.on && o.every > 0.0)
    }

    /// As if it had not been started. Only for what has not been rendered since: nothing of it is in the echoes yet.
    pub(crate) fn never(&mut self) {
        self.voices.iter_mut().for_each(|v| v.on = false);
        (self.going, self.quiet) = (false, 1e9);
        for o in &mut self.over {
            (o.waits, o.lasts) = (None, None);
            o.player.never();
        }
    }

    /// Silence at once.
    pub fn cut(&mut self) {
        self.voices.iter_mut().for_each(|v| v.on = false);
        self.effects.clear();
        self.going = false;
        (self.quiet, self.at, self.cut_off) = (1e9, BLOCK, [0.0; 2]);
        for o in &mut self.over {
            (o.waits, o.lasts) = (None, None);
            o.player.cut();
        }
    }

    /// How many times over it is sounding just now.
    pub fn sounding(&self) -> usize {
        self.voices.iter().filter(|v| v.on).count()
    }

    /// Whether anything is still to be heard, echoes too. If not, `render` costs next to nothing.
    pub fn sounds(&self) -> bool {
        self.alone() || self.over.iter().any(|o| o.waits.is_some() || o.player.sounds())
    }

    /// The same, without what lies on top.
    fn alone(&self) -> bool {
        self.voices.iter().any(|v| v.on) || self.quiet < 0.15 + 2.0 * self.now[W::echo_time as usize] * (self.now[W::echo_mix as usize] > 0.001) as u8 as f32
    }

    /// How loud a layer has been since this was last asked.
    pub fn heard(&mut self, layer: usize) -> f32 {
        self.voices.iter_mut().filter_map(|v| v.layers.get_mut(layer)).map(|l| std::mem::take(&mut l.heard)).fold(0.0, f32::max)
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            if self.at >= BLOCK {
                self.block();
                if !self.over.is_empty() {
                    self.pile();
                }
                self.at = 0;
            }
            (*l, *r) = (self.out[0][self.at], self.out[1][self.at]);
            self.at += 1;
        }
    }

    /// Adds what lies on top.
    fn pile(&mut self) {
        let long = BLOCK as f32 / self.rate;
        let mut any = false;
        let held = self.voices.iter().any(|v| v.on && v.held);
        for o in &mut self.over {
            if let Some(i) = o.when.filter(|_| o.on && held) {
                // Off only well under a half, so that a trembling hand sets it off once.
                if o.ready && self.told[i] >= 0.5 {
                    (o.ready, o.waits) = (false, Some((o.delay, self.struck.0 + o.pitch, self.struck.1)));
                } else if !o.ready && self.told[i] < 0.25 {
                    o.ready = true;
                    if o.player.goes_on() {
                        o.waits = None;
                        o.player.stop();
                    }
                }
            }
            if let Some((left, semitones, loud)) = &mut o.waits {
                *left -= long;
                if *left <= 0.0 {
                    let by = 1.0 - 0.65 * o.loose * if o.every > 0.0 { self.rng.roll() } else { 0.0 };
                    o.player.start(*semitones, *loud * by);
                    o.side[0] = o.roam * self.rng.bi();
                    if !o.player.sounds() {
                        o.side[1] = o.side[0];
                    }
                    if self.going && o.every > 0.0 {
                        if o.player.goes_on() {
                            o.lasts = Some(o.player.want[W::hold as usize]);
                        }
                        *left = (o.every * (1.0 + 0.9 * o.loose * self.rng.bi())).max(0.03);
                    } else {
                        o.waits = None;
                    }
                }
            }
            if let Some(left) = &mut o.lasts {
                *left -= long;
                if *left <= 0.0 {
                    o.player.stop();
                    o.lasts = None;
                }
            }
            if !o.player.sounds() {
                o.now = o.level;
                continue;
            }
            any = true;
            let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
            o.player.render(&mut l, &mut r);
            let was = o.now;
            o.now += (o.level - o.now) * 0.12;
            let side = o.side[1];
            o.side[1] += (o.side[0] - side) * 0.05;
            for i in 0..BLOCK {
                let by = was + (o.now - was) * i as f32 / BLOCK as f32;
                let side = side + (o.side[1] - side) * i as f32 / BLOCK as f32;
                // To one side: that ear keeps it, and gets some of the other's.
                let (a, b) = (l[i] * by, r[i] * by);
                self.out[0][i] += a * (1.0 - side.max(0.0)) + b * (-side).max(0.0) * 0.5;
                self.out[1][i] += b * (1.0 + side.min(0.0)) + a * side.max(0.0) * 0.5;
            }
        }
        if any {
            self.out.iter_mut().flatten().for_each(|x| *x = ceiling(*x));
        }
    }

    fn block(&mut self) {
        self.out = [[0.0; BLOCK]; 2];
        if !self.alone() {
            return;
        }
        let long = BLOCK as f32 / self.rate;
        for (i, (now, want)) in self.now.iter_mut().zip(&self.want).enumerate() {
            if *now != *want {
                // A twist of the hand, without a step in it.
                let next = *now + (*want - *now) * 0.12;
                *now = if knob(i).steps() || knob(i).id == "from" || (next - *want).abs() < 1e-4 * want.abs().max(1e-3) { *want } else { next };
            }
        }
        let ease = 1.0 - (-3.0 * long / self.now[W::ease as usize]).exp();
        for (now, told) in self.inputs.iter_mut().zip(&self.told) {
            *now += (*told - *now) * ease;
        }
        let mut whole = self.now;
        let mut room = [[0.0; BLOCK]; 2];
        let mut newest = f32::MAX;
        for v in self.voices.iter_mut().filter(|v| v.on) {
            v.moves(&self.now, &self.inputs, &self.routes, &self.curves, &mut self.rng, long);
            if v.age < newest {
                // What is done to the whole follows the last that was started.
                newest = v.age;
                whole[..].copy_from_slice(&v.k);
                self.movers = v.movers;
            }
            let loops = v.k[W::loops as usize] > 0.5;
            if !loops && v.age >= v.k[W::hold as usize] * v.longer {
                v.held = false;
            }
            let (mut dry, mut wet) = ([[0.0; BLOCK]; 2], [[0.0; BLOCK]; 2]);
            let higher = v.note(v.k[W::glide as usize]);
            for (n, layer) in v.layers.iter_mut().enumerate() {
                let told = Told { rate: self.rate, higher, longer: v.longer, held: v.held, loops, print: &self.prints[n], takes: &self.samples[n], strike: self.strikes, tempo: self.tempo };
                layer.run(&v.k[of(n, L::kind)..][..LAYER_COUNT], &told, &mut self.rng, &mut dry, &mut wet);
            }
            for s in 0..2 {
                for i in 0..BLOCK {
                    self.out[s][i] += dry[s][i] * v.loud;
                    room[s][i] += wet[s][i] * v.loud;
                }
            }
            v.last = [0, 1].map(|s| dry[s][BLOCK - 1] * v.loud);
            v.age += long;
            v.on = !v.layers.iter().all(Layer::over);
        }
        self.seen = whole;
        if self.cut_off != [0.0; 2] {
            let fall = (-1.0 / (0.0015 * self.rate)).exp();
            for (side, c) in self.out.iter_mut().zip(&mut self.cut_off) {
                for x in side {
                    *x += *c;
                    *c *= fall;
                }
                if c.abs() < 1e-6 {
                    *c = 0.0;
                }
            }
        }
        self.effects.run(&whole, &mut self.out, &room);
        let peak = self.out.iter().flatten().fold(0f32, |a, x| if x.is_finite() { a.max(x.abs()) } else { f32::INFINITY });
        if !peak.is_finite() {
            // Never let one bad number into the player's ears.
            self.cut();
            self.out = [[0.0; BLOCK]; 2];
            return;
        }
        self.quiet = if peak > 2e-5 { 0.0 } else { self.quiet + long };
        if self.quiet > 0.0 && !self.alone() {
            self.effects.clear();
        }
    }
}

impl Voice {
    /// How many times higher it sounds at this moment, on its way from the note before.
    fn note(&self, glide: f32) -> f32 {
        if self.slide == 0.0 || glide <= 0.0 { self.higher } else { self.higher * (self.slide * (-3.0 * self.age / glide).exp()).exp2() }
    }

    /// Where every knob stands for this voice at this moment.
    fn moves(&mut self, base: &[f32; COUNT], inputs: &[f32; INPUTS], routes: &[Route; ROUTES], curves: &[[f32; DRAWN + 1]; LFOS], rng: &mut Rng, long: f32) {
        self.k = *base;
        let mut from = [0.0; MOVERS];
        from[..INPUTS].copy_from_slice(inputs);
        for n in 0..LFOS {
            let (rate, shape) = (base[W::lfo1_rate as usize + 2 * n], base[W::lfo1_shape as usize + 2 * n] as u32);
            let t = self.turns[n];
            let [a, b] = self.between[n];
            from[INPUTS + n] = match shape {
                0 => sine(t),
                1 => 1.0 - 4.0 * ((t + 0.25).fract() - 0.5).abs(),
                2 => 1.0 - 2.0 * t,
                3 => 1.0 - 2.0 * (t >= 0.5) as u8 as f32,
                4 => a,
                5 => a + (b - a) * t * t * (3.0 - 2.0 * t),
                _ => {
                    let x = t.clamp(0.0, 1.0) * DRAWN as f32;
                    let i = (x as usize).min(DRAWN - 1);
                    curves[n][i] + (curves[n][i + 1] - curves[n][i]) * (x - i as f32)
                }
            };
            from[INPUTS + SOURCES.len() + n] = t;
            self.turns[n] += rate * long;
            if base[W::lfo1_once as usize + n] > 0.5 {
                self.turns[n] = self.turns[n].min(1.0);
            } else if self.turns[n] >= 1.0 {
                self.turns[n] = self.turns[n].fract();
                self.between[n] = [b, rng.bi()];
            }
        }
        let (rise, fall) = (base[W::sweep_rise as usize] * self.longer, base[W::sweep_fall as usize] * self.longer);
        from[INPUTS + 3] = if self.age < rise {
            self.age / rise
        } else if fall >= 9.99 {
            1.0
        } else {
            (-3.0 * (self.age - rise) / fall).exp()
        };
        from[INPUTS + 4] = self.chance;
        from[INPUTS + 7] = self.touch;
        for n in 0..ENVS {
            let g = |i: usize| base[W::env1_attack as usize + 4 * n + i];
            let (attack, decay, sustain, release) = (g(0), g(1), g(2), g(3));
            from[INPUTS + 5 + n] = self.envs[n];
            let e = &mut self.envs[n];
            if !self.held && (sustain > 0.0 || !self.been[n]) {
                *e *= (-6.9078 * long / release).exp();
            } else if self.been[n] {
                *e = sustain + (*e - sustain) * (-6.9078 * long / decay).exp();
            } else {
                *e = (*e + long / attack).min(1.0);
                self.been[n] = *e >= 1.0;
            }
        }
        self.movers = from;
        for (n, r) in routes.iter().enumerate().filter(|(_, r)| r.by != 0.0) {
            // All that move one knob are added up on its scale, once.
            if routes[..n].iter().any(|o| o.to == r.to && o.by != 0.0) {
                continue;
            }
            let k = knob(r.to);
            let by: f32 = routes.iter().filter(|o| o.to == r.to).map(|o| o.by * from[o.from]).sum();
            self.k[r.to] = k.value(k.turn(base[r.to]) + by);
        }
    }
}
