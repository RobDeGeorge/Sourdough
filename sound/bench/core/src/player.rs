//! Plays one sound, several times at once if need be. `render` never asks for memory and never waits.
use crate::dsp::{Rng, sine};
use crate::effects::Effects;
use crate::knobs::{COUNT, INPUTS, LAYER_COUNT, LAYERS, L, W, find, knob, of};
use crate::layer::{BLOCK, Block, Layer, Told};
use crate::patch::{BANDS, FRAMES, Patch, Print, ROUTES, Route};

const LFOS: usize = 3;

struct Voice {
    layers: Vec<Layer>,
    on: bool,
    held: bool,
    /// Seconds since it began.
    age: f32,
    higher: f32,
    longer: f32,
    loud: f32,
    chance: f32,
    turns: [f32; LFOS],
    /// Where a random wobble comes from and goes to.
    between: [[f32; 2]; LFOS],
    k: [f32; COUNT],
}

pub struct Player {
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
    effects: Effects,
    out: [Block; 2],
    at: usize,
    quiet: f32,
}

impl Player {
    /// Up to four at once. Takes a few megabytes; make it where that does no harm.
    pub fn new(rate: f32, seed: u32) -> Self {
        Self::with_voices(rate, seed, 4)
    }

    pub fn with_voices(rate: f32, seed: u32, voices: usize) -> Self {
        let rate = rate.clamp(8000.0, 192_000.0);
        let voice = || Voice {
            layers: (0..LAYERS).map(|_| Layer::new(rate)).collect(),
            on: false,
            held: false,
            age: 0.0,
            higher: 1.0,
            longer: 1.0,
            loud: 1.0,
            chance: 0.0,
            turns: [0.0; LFOS],
            between: [[0.0; 2]; LFOS],
            k: [0.0; COUNT],
        };
        let all = std::array::from_fn(|i| knob(i).def);
        Self {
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
            effects: Effects::new(rate),
            out: [[0.0; BLOCK]; 2],
            at: BLOCK,
            quiet: 1e9,
        }
    }

    /// Another sound, or the same one changed. What is sounding goes on and becomes the new one. This one does ask for memory.
    pub fn load(&mut self, patch: &Patch) {
        self.want = patch.knobs;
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
    }

    /// Turns one knob, by its number (`find`), while it plays.
    pub fn turn(&mut self, knob_at: usize, value: f32) {
        if knob_at < COUNT && value.is_finite() {
            let k = knob(knob_at);
            self.want[knob_at] = value.clamp(k.min, k.max);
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
        }
    }

    pub fn start(&mut self, semitones: f32, loud: f32) {
        if self.voices.iter().all(|v| !v.on) {
            (self.now, self.inputs) = (self.want, self.told);
        }
        if self.now[W::loops as usize] > 0.5 {
            // An engine has one voice: starting it again lets the last one go.
            self.stop();
        }
        let at = self.voices.iter().position(|v| !v.on).unwrap_or_else(|| {
            let oldest = self.voices.iter().enumerate().max_by(|a, b| a.1.age.total_cmp(&b.1.age));
            oldest.map_or(0, |(i, _)| i)
        });
        let (rng, k, v) = (&mut self.rng, &self.now, &mut self.voices[at]);
        let g = |w: W| k[w as usize];
        (v.on, v.held, v.age) = (true, true, 0.0);
        v.higher = ((semitones + rng.bi() * g(W::vary_pitch)) / 12.0).exp2();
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
    }

    /// Silence at once.
    pub fn cut(&mut self) {
        self.voices.iter_mut().for_each(|v| v.on = false);
        self.effects.clear();
        (self.quiet, self.at) = (1e9, BLOCK);
    }

    /// Whether anything is still to be heard, echoes too. If not, `render` costs next to nothing.
    pub fn sounds(&self) -> bool {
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
                self.at = 0;
            }
            (*l, *r) = (self.out[0][self.at], self.out[1][self.at]);
            self.at += 1;
        }
    }

    fn block(&mut self) {
        self.out = [[0.0; BLOCK]; 2];
        if !self.sounds() {
            return;
        }
        let long = BLOCK as f32 / self.rate;
        for (i, (now, want)) in self.now.iter_mut().zip(&self.want).enumerate() {
            if *now != *want {
                // A twist of the hand, without a step in it.
                let next = *now + (*want - *now) * 0.12;
                *now = if knob(i).steps() || (next - *want).abs() < 1e-4 * want.abs().max(1e-3) { *want } else { next };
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
            v.moves(&self.now, &self.inputs, &self.routes, &mut self.rng, long);
            if v.age < newest {
                // What is done to the whole follows the last that was started.
                newest = v.age;
                whole[..].copy_from_slice(&v.k);
            }
            let loops = v.k[W::loops as usize] > 0.5;
            if !loops && v.age >= v.k[W::hold as usize] * v.longer {
                v.held = false;
            }
            let (mut dry, mut wet) = ([[0.0; BLOCK]; 2], [[0.0; BLOCK]; 2]);
            for (n, layer) in v.layers.iter_mut().enumerate() {
                let told = Told { rate: self.rate, higher: v.higher, longer: v.longer, held: v.held, loops, print: &self.prints[n] };
                layer.run(&v.k[of(n, L::kind)..][..LAYER_COUNT], &told, &mut self.rng, &mut dry, &mut wet);
            }
            for s in 0..2 {
                for i in 0..BLOCK {
                    self.out[s][i] += dry[s][i] * v.loud;
                    room[s][i] += wet[s][i] * v.loud;
                }
            }
            v.age += long;
            v.on = !v.layers.iter().all(Layer::over);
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
        if self.quiet > 0.0 && !self.sounds() {
            self.effects.clear();
        }
    }
}

impl Voice {
    /// Where every knob stands for this voice at this moment.
    fn moves(&mut self, base: &[f32; COUNT], inputs: &[f32; INPUTS], routes: &[Route; ROUTES], rng: &mut Rng, long: f32) {
        self.k = *base;
        let mut from = [0.0; INPUTS + 5];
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
                _ => a + (b - a) * t * t * (3.0 - 2.0 * t),
            };
            self.turns[n] += rate * long;
            if self.turns[n] >= 1.0 {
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
