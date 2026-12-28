//! The sounds themselves: what each one layers, and when.
use crate::{
    bank::{Bank, Set},
    dsp::{lerp, Drift, Rng, BLOCK},
    maker::{Carriers, Flow, Maker, Opts, Weave, WEAVE},
};
use std::sync::Arc;

/// What rain falls on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RainOn {
    #[default]
    Ground,
    Roof,
    Puddles,
}

/// What a foot lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Surface {
    #[default]
    Gravel,
    Wood,
    Snow,
    DryLeaves,
    Pavement,
    Sand,
}

/// All values run 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rain {
    pub intensity: f32,
    /// Single drips close by.
    pub drips: f32,
    pub on: RainOn,
}
impl Default for Rain {
    fn default() -> Self {
        Rain { intensity: 0.5, drips: 0.0, on: RainOn::Ground }
    }
}

/// All values run 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    pub strength: f32,
    pub gusts: f32,
    pub whistle: f32,
    pub leaves: f32,
}
impl Default for Wind {
    fn default() -> Self {
        Wind { strength: 0.65, gusts: 0.6, whistle: 0.15, leaves: 0.15 }
    }
}

/// All values run 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub size: f32,
    pub crackle: f32,
}
impl Default for Fire {
    fn default() -> Self {
        Fire { size: 0.5, crackle: 0.6 }
    }
}

/// One footstep, or the way someone walks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub surface: Surface,
    /// Boots, or softer trainers.
    pub boots: bool,
    /// How heavy the walker is, 0..1.
    pub weight: f32,
    /// How hard the foot lands: about 0.2 sneaking, 0.6 walking, 1 stamping.
    pub force: f32,
    /// Steps per minute, 50..180. Above 125 it turns into a run.
    pub pace: f32,
    /// Rustling clothes and jingling gear, 0..1.
    pub cloth: f32,
    pub gear: f32,
}
impl Default for Step {
    fn default() -> Self {
        Step { surface: Surface::Gravel, boots: true, weight: 0.6, force: 0.6, pace: 104.0, cloth: 0.4, gear: 0.1 }
    }
}

/// A sound that can be placed in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Rain(Rain),
    Wind(Wind),
    Fire(Fire),
    /// Walks by itself at the given pace.
    Walker(Step),
    /// Silent until told that a foot has landed, with [`Control::step`](crate::Control::step).
    Feet,
}

impl Sound {
    /// Name of the pack this sound needs.
    pub fn pack(&self) -> &'static str {
        match self {
            Sound::Rain(_) => "rain",
            Sound::Wind(_) => "wind",
            Sound::Fire(_) => "fire",
            Sound::Walker(_) | Sound::Feet => "footsteps",
        }
    }
    /// Loudness that makes the sounds sit naturally together.
    pub(crate) fn trim(&self) -> f64 {
        match self {
            Sound::Rain(_) => 1.5,
            Sound::Wind(_) => 2.6,
            Sound::Fire(_) => 1.35,
            Sound::Walker(_) | Sound::Feet => 0.95,
        }
    }
    /// Keeps every number in range, so a bad value can never reach the sound.
    pub(crate) fn tidy(self) -> Self {
        let u = |x: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        match self {
            Sound::Rain(p) => Sound::Rain(Rain { intensity: u(p.intensity), drips: u(p.drips), ..p }),
            Sound::Wind(p) => Sound::Wind(Wind { strength: u(p.strength), gusts: u(p.gusts), whistle: u(p.whistle), leaves: u(p.leaves) }),
            Sound::Fire(p) => Sound::Fire(Fire { size: u(p.size), crackle: u(p.crackle) }),
            Sound::Walker(p) => Sound::Walker(p.tidy()),
            Sound::Feet => self,
        }
    }
}

impl Step {
    pub(crate) fn tidy(self) -> Self {
        let u = |x: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        let pace = if self.pace.is_finite() { self.pace.clamp(50.0, 180.0) } else { 104.0 };
        Step { weight: u(self.weight), force: u(self.force), cloth: u(self.cloth), gear: u(self.gear), pace, ..self }
    }
}

/// Something a sound just did, for animation and gameplay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CueKind {
    /// A foot of a [`Sound::Walker`] lands.
    Step { left: bool },
    /// A log pops in a fire, this loud (0..1).
    Pop { loudness: f32 },
}

/// Where voices report cues: kind and delay in seconds.
pub(crate) type Cues<'a> = &'a mut dyn FnMut(CueKind, f64);

pub(crate) struct Voice {
    r: Rng,
    k: Maker,
    flows: Vec<[Flow; 2]>,
    /// Seconds per block.
    dt: f64,
    kind: Kind,
}

enum Kind {
    Rain,
    Wind { gust: Drift, howl: Drift },
    Fire,
    Feet { side: f64, mood: Drift, wait: f64, was: Option<(usize, usize)> },
}

const LONG: Weave = Weave { lo: 3.0, hi: 6.0, x: 2.0, sway: 0.06 };

impl Voice {
    /// None when the sound's pack is not in the bank.
    pub fn new(sound: &Sound, bank: &Bank, c: &Arc<Carriers>, seed: u32) -> Option<Self> {
        // each layer: which set it uses, and how it overlaps
        let (names, layers): (&[&str], &[(usize, Weave)]) = match sound {
            Sound::Rain(_) => (&["rain", "downpour", "roof", "puddle"], &[(0, WEAVE), (1, WEAVE), (2, WEAVE), (3, WEAVE), (3, WEAVE)]),
            Sound::Wind(_) => (&["wind", "howl", "rain"], &[(0, LONG), (1, LONG), (2, LONG)]),
            Sound::Fire(_) => (
                &["hearth", "fire", "pop"],
                &[(0, Weave { lo: 3.0, hi: 6.0, ..WEAVE }), (1, Weave { lo: 1.5, hi: 3.8, x: 0.5, sway: 0.06 }), (1, Weave { x: 0.5, sway: 0.08, ..WEAVE })],
            ),
            Sound::Walker(_) | Sound::Feet => (&["shoe", "plank", "creak", "sconc", "stone", "gravel", "snow", "leaves", "sand", "cloth", "gear"], &[]),
        };
        let sets = names.iter().map(|n| bank.get(n)).collect::<Option<Vec<Set>>>()?;
        if names.len() == 11 && sets[5..9].iter().any(|s| s.iter().any(|m| m.cut.len() < 2)) {
            return None;
        }
        let sr = c.sr;
        let mut r = Rng::new(seed);
        let mut k = Maker::new(c.clone(), sets);
        let kind = match sound {
            Sound::Rain(_) => Kind::Rain,
            Sound::Wind(_) => Kind::Wind { gust: Drift::new(&mut r, sr, 3.0), howl: Drift::new(&mut r, sr, 4.0) },
            Sound::Fire(_) => Kind::Fire,
            Sound::Walker(_) | Sound::Feet => Kind::Feet { side: 1.0, mood: Drift::new(&mut r, sr, 4.0), wait: 0.1, was: None },
        };
        let flows = layers.iter().map(|&(s, w)| [Flow::new(&mut k, s, w), Flow::new(&mut k, s, w)]).collect();
        Some(Voice { r, k, flows, dt: BLOCK as f64 / sr, kind })
    }

    pub fn quiet(&self) -> bool {
        self.k.quiet()
    }

    pub fn silence(&mut self) {
        self.k.silence();
    }

    fn flow(&mut self, layer: usize, gain: f64, q: Opts) {
        for (f, side) in self.flows[layer].iter_mut().zip([-0.93, 0.93]) {
            f.step(&mut self.k, &mut self.r, self.dt, gain * 0.8, q, side);
        }
    }

    pub fn pop(&mut self, delay: f64, a: f64) {
        if !matches!(self.kind, Kind::Fire) {
            return;
        }
        let r = &mut self.r;
        let o = Opts { delay, gain: a, pitch: r.range(0.7, 1.3), rate: r.range(0.85, 1.2), pan: r.bi() * 0.45, ..Opts::default() };
        self.k.event(r, 2, o);
    }

    /// Adds one block of sound. Nothing above `limit` Hz is needed.
    pub fn render(&mut self, p: &Sound, limit: f64, left: &mut [f32; BLOCK], right: &mut [f32; BLOCK], cue: Cues) {
        let o = Opts::default();
        match *p {
            Sound::Rain(p) => {
                let (i, drips) = (p.intensity as f64, p.drips as f64);
                let q = Opts { pitch: 1.06 - i * 0.12, lp: 7000.0 + 14000.0 * i, ..o };
                let open = p.on == RainOn::Ground;
                self.flow(0, if open { 0.35 + 0.9 * i * (1.15 - i * 0.5) } else { 0.05 + i * 0.1 }, q);
                self.flow(1, if open { 1.3 } else { 0.4 } * ((i - 0.45).max(0.0) / 0.55).powf(1.3), q);
                // a layer that is not wanted fades away, so the ground can change while it rains
                self.flow(2, if p.on == RainOn::Roof { 0.4 + i * 0.8 } else { 0.0 }, q);
                self.flow(3, if p.on == RainOn::Puddles { 0.4 + i * 0.8 } else { 0.0 }, q);
                self.flow(4, if drips > 0.01 { drips * 0.5 } else { 0.0 }, Opts { hp: 900.0, ..o });
            }
            Sound::Wind(p) => {
                let (strength, whistle, leaves) = (p.strength as f64, p.whistle as f64, p.leaves as f64);
                let Kind::Wind { gust, .. } = &mut self.kind else { return };
                let g = lerp(0.6, gust.step(&mut self.r, 1.0), p.gusts as f64);
                let s = strength * (0.5 + 0.8 * g);
                self.flow(0, 0.12 + 1.2 * s * s, Opts { rate: 0.9, pitch: 0.85 + strength * 0.35, lp: 700.0 + 9000.0 * s, ..o });
                let Kind::Wind { howl, .. } = &mut self.kind else { return };
                let h = howl.step(&mut self.r, 1.0);
                self.flow(1, whistle * (0.15 + s * h * 1.4), Opts { rate: 0.8, pitch: 0.8 + strength * 0.4, ..o });
                self.flow(2, leaves * s * s * 0.4, Opts { hp: 1800.0, rate: 0.7, pitch: 0.8, ..o });
            }
            Sound::Fire(p) => {
                let (size, crackle) = (p.size as f64, p.crackle as f64);
                self.flow(0, 0.15 + size * 0.75, Opts { rate: 0.9, pitch: 1.05 - size * 0.25, lp: 1400.0, ..o });
                self.flow(1, crackle * 1.1, o);
                self.flow(2, (crackle - 0.45).max(0.0), Opts { pitch: 0.85, ..o });
                let rate = (crackle * 0.7).max(1e-6);
                let mut t = self.r.exp() / rate;
                while t < self.dt {
                    let a = self.r.next().powi(2) * 0.55 + 0.05;
                    cue(CueKind::Pop { loudness: a as f32 }, t);
                    self.pop(t, a);
                    t += self.r.exp() / rate;
                }
            }
            Sound::Walker(p) => {
                let Kind::Feet { side, wait, .. } = &mut self.kind else { return };
                *wait -= self.dt;
                if *wait <= 0.0 {
                    let left = *side > 0.0;
                    cue(CueKind::Step { left }, 0.05);
                    let side = self.foot(p, 0.05, true);
                    let Kind::Feet { mood, wait, .. } = &mut self.kind else { return };
                    let t = 60.0 / p.pace as f64 * (1.0 + side * 0.012) * lerp(0.965, 1.035, mood.step(&mut self.r, 40.0));
                    *wait = t * self.r.range(0.98, 1.02);
                }
            }
            Sound::Feet => {}
        }
        self.k.render(&mut self.r, limit, left, right);
    }

    /// One whole real step (its own heel, roll and toe), then the ground's body and grit around it.
    /// The heel lands `lead` seconds from now. A `full` step keeps the whole scrape before the heel, even if
    /// that makes it land later; otherwise the scrape is shortened so that the heel is on time.
    /// Returns the side of the foot: -1 left, 1 right.
    pub fn foot(&mut self, p: Step, lead: f64, full: bool) -> f64 {
        let Kind::Feet { side, was, .. } = &mut self.kind else { return 0.0 };
        *side = -*side;
        let (side, mut last) = (*side, *was);
        let (r, k) = (&mut self.r, &mut self.k);
        let (pace, w, cloth, gear) = (p.pace as f64, p.weight as f64, p.cloth as f64, p.gear as f64);
        // landing harder than usual is louder, landing softer is also duller
        let force = p.force as f64 / 0.6;
        let duller = |lp: f64| if force >= 0.999 { lp } else { (if lp > 0.0 { lp } else { 16000.0 }).min(2000.0 + 14000.0 * force) };
        let run = ((pace - 125.0) / 45.0).clamp(0.0, 1.0);
        let (boots, pan) = (p.boots, side * 0.08);
        let a = (0.5 + w * 0.5) * (1.0 + run * 0.25) * r.range(0.86, 1.1) * if (force - 1.0).abs() < 1e-3 { 1.0 } else { force.powf(1.2) };
        let pitch = lerp(1.08, 0.92, w) * (1.0 + side * 0.012);
        let walk = (pace / 104.0).clamp(0.8, 1.45);
        let toe = lerp(0.125, 0.05, run) / walk * r.range(0.9, 1.1);
        // level and pitch wander a little from sound to sound
        let vary = |r: &mut Rng, g: f64, o: Opts| {
            let gain = a * g * r.range(0.88, 1.1);
            let wander = pitch * r.range(0.97, 1.03);
            Opts { gain, pitch: if o.pitch == 1.0 { wander } else { o.pitch }, pan: if o.pan == 0.0 { pan } else { o.pan }, lp: duller(o.lp), ..o }
        };
        let (h, o) = (lead, Opts::default());
        if matches!(p.surface, Surface::Wood | Surface::Pavement) {
            let rate = walk * r.range(0.95, 1.05);
            let v = vary(r, if boots { 1.25 } else { 0.75 }, Opts { delay: h - 0.02, rate, lp: if boots { 9000.0 } else { 3200.0 }, body: 0.8, fout: 0.05, ..o });
            k.event(r, SHOE, v);
            if p.surface == Surface::Wood {
                let b = r.range(0.85, 1.15);
                let damp = r.range(0.8, 1.2);
                let v = vary(r, 0.7 + w * 0.9, Opts { delay: h - 0.01, pitch: pitch * b, damp, ..o });
                k.event(r, PLANK, v);
                let v = vary(r, 0.25 + w * 0.3, Opts { delay: h + toe, pitch: pitch * b * 1.12, lp: 3500.0, ..o });
                k.event(r, PLANK, v);
                if r.next() < 0.12 {
                    let v = Opts { delay: h + 0.08, gain: r.range(0.04, 0.11), rate: r.range(0.7, 1.1), pitch: r.range(0.8, 1.1), lp: 3500.0, ..o };
                    k.event(r, CREAK, v);
                }
            } else {
                let v = vary(r, 0.2 + w * 0.36, Opts { delay: h - 0.01, lp: 1100.0, damp: 1.3, ..o });
                k.event(r, SCONC, v);
                let v = vary(r, if boots { 0.42 } else { 0.28 }, Opts { delay: h, rate: walk * 1.05, lp: 7000.0, hp: 500.0, fout: 0.1, ..o });
                k.event(r, STONE, v);
            }
        } else {
            // one real step's heel, then another's toe, joined in the lull between them
            let (set, g) = match p.surface {
                Surface::Snow => (SNOW, 1.15),
                Surface::DryLeaves => (LEAVES, 1.1),
                Surface::Sand => (SAND, 1.1),
                _ => (GRAVEL, 1.1),
            };
            let n = k.sets[set].len();
            let pick = |r: &mut Rng, not: usize| {
                let mut m = r.below(n);
                for _ in 0..6 {
                    if last != Some((set, m)) && m != not {
                        break;
                    }
                    m = r.below(n);
                }
                m
            };
            let i = pick(r, usize::MAX);
            let j = if r.next() < 0.65 { pick(r, i) } else { i };
            last = Some((set, i));
            let q1 = walk * r.range(0.95, 1.07);
            let q2 = walk * r.range(0.95, 1.1);
            let (soft, x) = (if boots { 0.0 } else { 7500.0 }, 0.03);
            let m = k.model(set, i);
            let heel = m.cut[0][1];
            let on = (m.split * m.hop / q1).min(if full { 0.12 } else { heel / q1 });
            let from = k.model(set, j).cut[1][0];
            // where in the step to start, so that the heel comes on time
            let skip = if full { 0.0 } else { ((on - h).max(0.0) * q1).min(heel * 0.9) };
            let t0 = (h - on).max(0.0);
            let v = vary(r, g, Opts { delay: t0, rate: q1, lp: soft, fin: 0.002, fout: x, ..o });
            k.play(r, set, i, skip, heel - skip + x, v);
            let g2 = g * r.range(0.8, 1.05) * if run > 0.3 { 1.12 } else { 1.0 };
            let v = vary(r, g2, Opts { delay: t0 + (heel - skip) / q1 - x, rate: q2, lp: soft, fin: x, fout: 0.06, pan: pan * 0.7, ..o });
            k.play(r, set, j, (from - x).max(0.0), 99.0, v);
            if p.surface == Surface::Gravel {
                let s = r.below(k.sets[STONE].len());
                let (rate, pitch) = (walk * r.range(0.75, 0.95), r.range(0.8, 1.05));
                let v = vary(r, 0.3, Opts { delay: h - 0.02, rate, pitch, lp: 9000.0, fin: 0.004, fout: 0.12, ..o });
                k.play(r, STONE, s, 0.0, 99.0, v);
            }
            // the weight of the body, felt more than heard
            let v = vary(r, 0.05 + w * 0.2, Opts { delay: h, lp: 260.0, pitch: pitch * 0.75, ..o });
            k.event(r, SCONC, v);
        }
        if cloth > 0.01 {
            let v = Opts {
                delay: 60.0 / pace * r.range(0.3, 0.42),
                gain: cloth * r.range(0.05, 0.13) * (1.0 + run),
                rate: r.range(0.8, 1.1) * (1.0 + run * 0.4),
                pitch: r.range(0.85, 1.05),
                pan: -pan,
                lp: 5000.0,
                fin: 0.05,
                fout: 0.1,
                ..o
            };
            k.event(r, CLOTH, v);
        }
        if r.next() < gear * 0.8 {
            let v = Opts { delay: 0.03 + r.next() * 0.08, gain: gear * r.range(0.1, 0.3), rate: r.range(0.9, 1.15), pitch: r.range(0.9, 1.15), pan: r.bi() * 0.12, ..o };
            k.event(r, GEAR, v);
        }
        if let Kind::Feet { was, .. } = &mut self.kind {
            *was = last;
        }
        side
    }
}

const SHOE: usize = 0;
const PLANK: usize = 1;
const CREAK: usize = 2;
const SCONC: usize = 3;
const STONE: usize = 4;
const GRAVEL: usize = 5;
const SNOW: usize = 6;
const LEAVES: usize = 7;
const SAND: usize = 8;
const CLOTH: usize = 9;
const GEAR: usize = 10;
