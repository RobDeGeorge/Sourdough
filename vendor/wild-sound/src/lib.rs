#![forbid(unsafe_code)]
//! Voices the sound engine has only in its JavaScript, on its own maker of sound. See MINDTIDE.md.

// The engine's files as they are. They look for each other from the root of a crate, and find each other here.
#[allow(dead_code)]
#[path = "../../nature-sound/src/bank.rs"]
mod bank;
#[allow(dead_code)]
#[path = "../../nature-sound/src/dsp.rs"]
mod dsp;
#[allow(dead_code)]
#[path = "../../nature-sound/src/maker.rs"]
mod maker;

use std::sync::Arc;

use bank::Bank;
use dsp::{BLOCK, Drift, Rng, lerp};
use maker::{Carriers, Flow, Maker, Opts, WEAVE, Weave};

const FALLS: &[u8] = include_bytes!("../packs/falls.nspk");

/// What every voice shares: it takes a tenth of a second to make.
pub struct Voices {
    bank: Bank,
    carriers: Arc<Carriers>,
}

/// A steady sound. All values run 0..1.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// White water: the roar of the plunge, the torn sheet above it, and a deep thunder when it is `height`.
    Falls { flow: f64, height: f64 },
    /// A fire. Its snaps are held `over` times its own bed at most.
    Fire { size: f64, crackle: f64, over: f64 },
}

pub struct Voice {
    kind: Kind,
    rng: Rng,
    maker: Maker,
    layers: Vec<[Flow; 2]>,
    drift: Drift,
    dt: f64,
    /// How loud the bed is, in decibels, and how long it has been listened to.
    bed: f64,
    heard: f64,
    ready: [[f32; BLOCK]; 2],
    pos: usize,
}

impl Voices {
    pub fn new(rate: u32) -> Result<Self, String> {
        let mut bank = Bank::new();
        for pack in [FALLS, nature_sound::packs::FIRE] {
            bank.add(pack).map_err(|e| format!("{e:?}"))?;
        }
        Ok(Self { bank, carriers: Carriers::new(rate as f64) })
    }

    pub fn voice(&self, kind: Kind, seed: u32) -> Option<Voice> {
        let long = Weave { lo: 3.0, hi: 6.0, x: 1.2, ..WEAVE };
        // As in the engine: which set a layer is made of, and how its stretches overlap.
        let (names, layers): (&[&str], &[(usize, Weave)]) = match kind {
            Kind::Falls { .. } => (&["falls", "downpour", "stream"], &[(0, long), (0, long), (1, long), (2, long)]),
            Kind::Fire { .. } => (&["hearth", "fire", "pop"], &[(0, Weave { lo: 3.0, hi: 6.0, ..WEAVE }), (1, Weave { lo: 1.5, hi: 3.8, x: 0.5, sway: 0.06 })]),
        };
        let sets = names.iter().map(|n| self.bank.get(n)).collect::<Option<Vec<_>>>()?;
        let sr = self.carriers.sr;
        let mut rng = Rng::new(seed);
        let mut maker = Maker::new(self.carriers.clone(), sets);
        let layers = layers.iter().map(|&(s, w)| [Flow::new(&mut maker, s, w), Flow::new(&mut maker, s, w)]).collect();
        let drift = Drift::new(&mut rng, sr, 2.5);
        Some(Voice { kind, rng, maker, layers, drift, dt: BLOCK as f64 / sr, bed: -60.0, heard: 0.0, ready: [[0.0; BLOCK]; 2], pos: BLOCK })
    }
}

impl Voice {
    fn flow(&mut self, layer: usize, gain: f64, q: Opts) {
        for (f, side) in self.layers[layer].iter_mut().zip([-0.93, 0.93]) {
            f.step(&mut self.maker, &mut self.rng, self.dt, gain * 0.8, q, side);
        }
    }

    fn block(&mut self) {
        let o = Opts::default();
        let trim = match self.kind {
            Kind::Falls { flow, height } => {
                let w = 0.86 + 0.28 * self.drift.step(&mut self.rng, 1.0);
                let f = 0.35 + flow * 0.8;
                self.flow(0, f * w, Opts { pitch: lerp(1.12, 0.86, height), ..o });
                self.flow(1, f * height * 0.85, Opts { pitch: 0.42, rate: 0.8, lp: 420.0, ..o });
                self.flow(2, f * (0.18 + 0.3 * height) * w, Opts { pitch: 0.92, hp: 1500.0, lp: 9500.0, ..o });
                self.flow(3, (1.0 - flow) * 0.35, Opts { pitch: 1.05, ..o });
                1.7
            }
            Kind::Fire { size, crackle, .. } => {
                self.flow(0, 0.15 + size * 0.75, Opts { rate: 0.9, pitch: 1.05 - size * 0.25, lp: 1400.0, ..o });
                self.flow(1, crackle * 1.1, o);
                let rate = (crackle * 0.7).max(1e-6);
                let mut t = self.rng.exp() / rate;
                while t < self.dt {
                    let r = &mut self.rng;
                    let a = r.next().powi(2) * 0.55 + 0.05;
                    let pop = Opts { delay: t, gain: a, pitch: r.range(0.7, 1.3), rate: r.range(0.85, 1.2), pan: r.bi() * 0.45, ..o };
                    self.maker.event(r, 2, pop);
                    t += self.rng.exp() / rate;
                }
                1.35
            }
        };
        self.ready = [[0.0; BLOCK]; 2];
        let [left, right] = &mut self.ready;
        self.maker.render(&mut self.rng, f64::INFINITY, left, right);
        self.ready.iter_mut().flatten().for_each(|v| *v *= trim);
        if let Kind::Fire { over, .. } = self.kind {
            self.hold(over);
        }
    }

    /// Bends down whatever stands far over the rest. A snap is over in a few thousandths of a second, so nobody hears the bend.
    fn hold(&mut self, over: f64) {
        let mean = self.ready.iter().flatten().map(|v| (*v as f64).powi(2)).sum::<f64>() / (2 * BLOCK) as f64;
        // It goes up and down at one pace, so it settles where half of the time is louder: a snap counts no more than a rustle.
        let pace = if self.heard < 2.0 { 60.0 } else { 8.0 } * self.dt;
        self.heard += self.dt;
        self.bed += (10.0 * (mean + 1e-12).log10() - self.bed).clamp(-pace, pace);
        let most = (10f64.powf(self.bed / 20.0) * over) as f32;
        self.ready.iter_mut().flatten().for_each(|v| *v = most * (*v / most).tanh());
    }

    /// Fills both ears, however long they are. It never waits and asks for no memory.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            if self.pos >= BLOCK {
                self.block();
                self.pos = 0;
            }
            (*l, *r) = (self.ready[0][self.pos], self.ready[1][self.pos]);
            self.pos += 1;
        }
    }
}
