//! The sounds themselves: what each one layers, and when.
use crate::{
    bank::{Bank, Set},
    dsp::{lerp, Drift, Rng, BLOCK},
    maker::{Carriers, Flow, Maker, Opts, Weave, MAX_PLAYS, WEAVE},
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
    Grass,
    Mud,
    /// Shallow water, up to the ankles.
    Water,
}

/// What the foot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Motion {
    /// Heel, roll, toe.
    #[default]
    Walk,
    /// Up a stair or a steep slope: the ball of the foot lands and pushes.
    Up,
    /// Down a stair or a steep slope: the ball lands, then the heel drops with the full weight.
    Down,
    /// Turning on the spot: the sole twists on the ground.
    Turn,
    /// The sole drags along the ground.
    Scuff,
    /// Pushing off for a jump.
    Jump,
    /// Coming down on both feet.
    Land,
    /// The parts of a [`Motion::Walk`] one by one, for whoever knows when each part of a drawn foot touches the ground.
    /// The heel lands and takes the weight: a new step begins.
    Heel,
    /// The ball of the foot comes down after its heel.
    Toe,
    /// The ball of the foot lands first and takes the weight, as in a run or on tiptoe: a new step begins.
    Ball,
    /// The heel settles after the ball.
    Settle,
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
    /// How far single snaps stand out over the rest: 1 as they were learned, 0 hardly at all. Close by, on
    /// headphones, a real log's snap is louder than most people want to hear in a game.
    pub snaps: f32,
}
impl Default for Fire {
    fn default() -> Self {
        Fire { size: 0.5, crackle: 0.6, snaps: 1.0 }
    }
}

/// The sea on a shore: a murmur, and waves that break and run up hissing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sea {
    /// How big the waves are, 0..1.
    pub size: f32,
    /// Seconds from one to the next, 3..14. At 0 a wave comes only when told, with
    /// [`Control::wave`](crate::Control::wave), so that it breaks when the one on the screen does.
    pub period: f32,
    pub foam: f32,
}
impl Default for Sea {
    fn default() -> Self {
        Sea { size: 0.7, period: 7.0, foam: 0.6 }
    }
}

/// Running water. All values run 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stream {
    pub flow: f32,
    pub depth: f32,
}
impl Default for Stream {
    fn default() -> Self {
        Stream { flow: 0.5, depth: 0.4 }
    }
}

/// A waterfall: the roar where it lands, the torn sheet above, and a deep thunder when it is high.
/// All values run 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falls {
    pub flow: f32,
    pub height: f32,
}
impl Default for Falls {
    fn default() -> Self {
        Falls { flow: 0.55, height: 0.6 }
    }
}

/// Which songbird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BirdKind {
    Robin,
    SongSparrow,
    Thrush,
    Wren,
    /// White-crowned sparrow.
    WhiteCrown,
    Chickadee,
    Grosbeak,
}

/// Songbirds. Every song is put together note by note, so no two come out the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Birds {
    /// 1..10. They listen to each other and seldom sing all at once.
    pub count: u8,
    /// How often they sing, 0..1.
    pub activity: f32,
    /// None is a mixed flock, near and far, for [`Place::everywhere`](crate::Place::everywhere).
    /// A kind makes birds of that kind close to the place of the sound: one bird in its tree.
    pub kind: Option<BirdKind>,
    /// How much something keeps them silent, 0..1: rain, or somebody close by.
    pub hush: f32,
}
impl Default for Birds {
    fn default() -> Self {
        Birds { count: 4, activity: 0.6, kind: None, hush: 0.0 }
    }
}

/// An owl by night.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Owl {
    /// Seconds between its calls, more or less: 1..40, and 3.5 on top.
    pub every: f32,
    /// A spotted owl instead of a great horned one.
    pub spotted: bool,
    /// As in [`Birds`].
    pub hush: f32,
}
impl Default for Owl {
    fn default() -> Self {
        Owl { every: 7.0, spotted: false, hush: 0.0 }
    }
}

/// A field of crickets: some close by, each with a beat of its own, and faint ones beyond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crickets {
    /// 1..24.
    pub count: u8,
    /// Degrees Celsius, 10..36. They go faster when it is warm.
    pub warmth: f32,
    /// As in [`Birds`].
    pub hush: f32,
}
impl Default for Crickets {
    fn default() -> Self {
        Crickets { count: 7, warmth: 24.0, hush: 0.0 }
    }
}

/// One gull: single cries, or the long call that quickens and dies away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gull {
    /// How often it calls by itself, 0..1. At 0 only when told, with [`Control::call`](crate::Control::call).
    pub activity: f32,
}
impl Default for Gull {
    fn default() -> Self {
        Gull { activity: 0.5 }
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
    /// How wet the ground is: 0 dry, 0.3 after rain, 1 in a puddle.
    /// Mud and water are always wet.
    pub wet: f32,
    pub motion: Motion,
}
impl Default for Step {
    fn default() -> Self {
        Step { surface: Surface::Gravel, boots: true, weight: 0.6, force: 0.6, pace: 104.0, cloth: 0.4, gear: 0.1, wet: 0.0, motion: Motion::Walk }
    }
}

/// Small water under and along something that floats: a hull, a jetty, a buoy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laps {
    /// How restless the water is, 0..1.
    pub chop: f32,
}
impl Default for Laps {
    fn default() -> Self {
        Laps { chop: 0.4 }
    }
}

/// What something is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter {
    Wood,
    Stone,
    Metal,
}

/// Something that happens once, with [`Control::happen`](crate::Control::happen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Something falls into water. `size` is about 0.05 for a pebble, 0.3 for a stone or a blade, 1 for a whole person.
    Splash { size: f32 },
    /// A drop falls into a pool. `size` is 0..1: large ones sound deeper.
    Drip { size: f32 },
    /// Something hard is struck. `size` is 0..1: a cup is about 0.1, a crate 0.5, a boat or a ship 1. `force` is 0..1.
    Knock { on: Matter, size: f32, force: f32 },
    /// A door falls shut, and its latch in.
    Door,
    /// Wood that is bent or turned: a hinge at `size` 0, the timbers of a ship at 1.
    Creak { size: f32 },
    /// A loose rope slaps against its mast, twice or three times.
    Rope,
    /// An oar works in its lock. `pull`: it takes hold of the water; if not, it is lifted out and drips.
    Oar { pull: bool },
}

/// From here on a guest goes before all that matters less: see [`Guest::matters`].
pub const FIRST: f32 = 8.0;

/// A sound that is made elsewhere, by a synthesizer of the game's own for instance, and heard in this world: with the same ears,
/// the same distance and the same echoes as all others. See [`Control::guest`](crate::Control::guest).
pub trait Guest: Send {
    /// Adds the next samples, for as long as both slices are. On the audio thread: no waiting, no asking for memory.
    fn render(&mut self, left: &mut [f32], right: &mut [f32]);
    /// Nothing is left to be heard, and `render` need not be called until something new begins.
    fn quiet(&self) -> bool;
    /// It is too far away to be heard, or too much else is louder: so much time goes by without `render`.
    fn skipped(&mut self, _samples: usize) {}
    /// How much work it is just now, in the unit of `Config::max_work`; one of the engine's own sounds counts as 1.
    fn costs(&self) -> f32 {
        1.0
    }
    /// How much it matters: when there is too much, it stays as if it were so many times as loud. From `FIRST` on it goes before
    /// everything that matters less, however far off it is.
    fn matters(&self) -> f32 {
        1.0
    }
}

/// A sound that can be placed in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Rain(Rain),
    Wind(Wind),
    Fire(Fire),
    Sea(Sea),
    Stream(Stream),
    Falls(Falls),
    Birds(Birds),
    Owl(Owl),
    Crickets(Crickets),
    Gull(Gull),
    Laps(Laps),
    /// Over by itself: start it with [`Control::happen`](crate::Control::happen).
    Event(Event),
    /// Walks by itself at the given pace.
    Walker(Step),
    /// Silent until told that a foot has landed, with [`Control::step`](crate::Control::step).
    Feet,
    /// Made elsewhere: begin it with [`Control::guest`](crate::Control::guest).
    Guest,
}

impl Sound {
    /// Name of the pack this sound needs.
    pub fn pack(&self) -> &'static str {
        match self {
            Sound::Rain(_) => "rain",
            Sound::Wind(_) => "wind",
            Sound::Fire(_) => "fire",
            Sound::Sea(_) => "sea",
            Sound::Stream(_) => "stream",
            Sound::Falls(_) => "falls",
            Sound::Birds(_) => "birds",
            Sound::Owl(_) => "owl",
            Sound::Crickets(_) => "crickets",
            Sound::Gull(_) => "gull",
            Sound::Event(Event::Knock { .. } | Event::Door | Event::Creak { .. } | Event::Rope) => "things",
            Sound::Walker(_) | Sound::Feet | Sound::Laps(_) | Sound::Event(_) => "footsteps",
            Sound::Guest => "",
        }
    }
    /// Loudness that makes the sounds sit naturally together.
    pub(crate) fn trim(&self) -> f64 {
        match self {
            Sound::Rain(_) => 1.5,
            Sound::Wind(_) => 2.6,
            Sound::Fire(_) => 1.35,
            Sound::Sea(_) => 1.6,
            Sound::Stream(_) => 1.8,
            Sound::Falls(_) => 1.7,
            Sound::Birds(_) => 2.6,
            Sound::Owl(_) => 2.2,
            Sound::Crickets(_) => 4.0,
            Sound::Gull(_) => 1.5,
            Sound::Laps(_) => 1.6,
            Sound::Event(_) => 1.5,
            Sound::Walker(_) | Sound::Feet => 0.95,
            Sound::Guest => 1.0,
        }
    }
    /// Keeps every number in range, so a bad value can never reach the sound.
    pub(crate) fn tidy(self) -> Self {
        let u = |x: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        match self {
            Sound::Rain(p) => Sound::Rain(Rain { intensity: u(p.intensity), drips: u(p.drips), ..p }),
            Sound::Wind(p) => Sound::Wind(Wind { strength: u(p.strength), gusts: u(p.gusts), whistle: u(p.whistle), leaves: u(p.leaves) }),
            Sound::Fire(p) => Sound::Fire(Fire { size: u(p.size), crackle: u(p.crackle), snaps: if p.snaps.is_finite() { u(p.snaps) } else { 1.0 } }),
            Sound::Sea(p) => Sound::Sea(Sea { size: u(p.size), period: if p.period > 0.0 { p.period.clamp(3.0, 14.0) } else { 0.0 }, foam: u(p.foam) }),
            Sound::Stream(p) => Sound::Stream(Stream { flow: u(p.flow), depth: u(p.depth) }),
            Sound::Falls(p) => Sound::Falls(Falls { flow: u(p.flow), height: u(p.height) }),
            Sound::Birds(p) => Sound::Birds(Birds { count: p.count.clamp(1, 10), activity: u(p.activity), hush: u(p.hush), ..p }),
            Sound::Owl(p) => Sound::Owl(Owl { every: if p.every.is_finite() { p.every.clamp(1.0, 40.0) } else { 7.0 }, hush: u(p.hush), ..p }),
            Sound::Crickets(p) => Sound::Crickets(Crickets { count: p.count.clamp(1, 24), warmth: if p.warmth.is_finite() { p.warmth.clamp(10.0, 36.0) } else { 24.0 }, hush: u(p.hush) }),
            Sound::Gull(p) => Sound::Gull(Gull { activity: u(p.activity) }),
            Sound::Laps(p) => Sound::Laps(Laps { chop: u(p.chop) }),
            Sound::Event(Event::Splash { size }) => Sound::Event(Event::Splash { size: u(size) }),
            Sound::Event(Event::Drip { size }) => Sound::Event(Event::Drip { size: u(size) }),
            Sound::Event(Event::Knock { on, size, force }) => Sound::Event(Event::Knock { on, size: u(size), force: u(force) }),
            Sound::Event(Event::Creak { size }) => Sound::Event(Event::Creak { size: u(size) }),
            Sound::Event(_) => self,
            Sound::Walker(p) => Sound::Walker(p.tidy()),
            Sound::Feet | Sound::Guest => self,
        }
    }
}

impl Step {
    pub(crate) fn tidy(self) -> Self {
        let u = |x: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        let pace = if self.pace.is_finite() { self.pace.clamp(50.0, 180.0) } else { 104.0 };
        Step { weight: u(self.weight), force: u(self.force), cloth: u(self.cloth), gear: u(self.gear), wet: u(self.wet), pace, ..self }
    }
}

/// Something a sound just did, for animation and gameplay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CueKind {
    /// A foot of a [`Sound::Walker`] lands.
    Step { left: bool },
    /// A log pops in a fire, this loud (0..1).
    Pop { loudness: f32 },
    /// A wave of a [`Sound::Sea`] begins to break, this big (0..1).
    Wave { size: f32 },
    /// A bird, an owl or a gull begins to call, for so many seconds.
    Call { seconds: f32 },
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
    /// Chance for the details added to a step, so that they leave the step itself as it was.
    extra: Rng,
    /// Leaves those details out, to compare with the original engine.
    pub plain: bool,
    guest: Option<Box<dyn Guest>>,
}

enum Kind {
    Rain,
    Wind { gust: Drift, howl: Drift },
    /// The level of all but its snaps, in dB, and for how long it has been followed.
    Fire { bed: f64, heard: f64 },
    Sea { wait: f64 },
    Stream,
    Falls { drift: Drift },
    Birds { all: Vec<Bird>, busy: f64, told: bool },
    Owl { wait: f64 },
    Crickets { all: Vec<Cricket>, near: usize },
    Gull { told: bool },
    Laps { wait: f64 },
    Event,
    Feet { side: f64, mood: Drift, wait: f64, was: Option<(usize, usize)> },
    Guest,
}

const LONG: Weave = Weave { lo: 3.0, hi: 6.0, x: 2.0, sway: 0.06 };
const RUNNING: Weave = Weave { lo: 3.0, hi: 6.0, x: 0.5, ..WEAVE };
const PLUNGE: Weave = Weave { x: 1.2, ..RUNNING };
/// A wave announces itself this many seconds ahead, so that a picture can show it rolling in.
const WAVE_LEAD: f64 = 2.2;

/// How much louder than the toes of a walk the ball of the foot is that lands first, measured until a step is as loud either way.
fn ball(on: Surface) -> f64 {
    match on {
        Surface::Pavement => 1.85,
        Surface::Gravel => 1.4,
        Surface::Sand => 1.5,
        Surface::Wood => 1.4,
        _ => 1.0,
    }
}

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
            Sound::Sea(_) => (&["sea", "stream", "wave"], &[(0, Weave { lo: 3.0, hi: 5.0, x: 1.8, ..WEAVE }), (1, WEAVE)]),
            Sound::Stream(_) => (&["stream", "downpour"], &[(0, RUNNING), (0, RUNNING), (1, RUNNING)]),
            Sound::Falls(_) => (&["falls", "downpour", "stream"], &[(0, PLUNGE), (0, PLUNGE), (1, PLUNGE), (2, PLUNGE)]),
            Sound::Birds(_) => (&["robin", "robin2", "song", "song2", "thrush", "wren", "white", "chick", "gros"], &[]),
            Sound::Owl(_) => (&["owl"], &[]),
            Sound::Crickets(_) => (&["cricket", "cricket6"], &[]),
            Sound::Gull(_) => (&["gull"], &[]),
            Sound::Guest => (&[], &[]),
            Sound::Event(Event::Knock { .. } | Event::Door | Event::Creak { .. } | Event::Rope) => (&things::SETS, &[]),
            Sound::Walker(_) | Sound::Feet | Sound::Laps(_) | Sound::Event(_) => (&["shoe", "plank", "creak", "sconc", "stone", "gravel", "snow", "leaves", "sand", "cloth", "gear", "splash", "wade", "mud", "suck", "stomp"], &[]),
        };
        let sets = names.iter().map(|n| bank.get(n)).collect::<Option<Vec<Set>>>()?;
        if names.len() == 16 && sets[5..9].iter().any(|s| s.iter().any(|m| m.cut.len() < 2)) {
            return None;
        }
        let sr = c.sr;
        let mut r = Rng::new(seed);
        let most = match sound {
            Sound::Birds(p) => 80 * (p.count as usize + 1),
            Sound::Crickets(_) => 96,
            Sound::Guest => 1,
            _ => MAX_PLAYS,
        };
        let mut k = Maker::new(c.clone(), sets, most);
        let kind = match sound {
            Sound::Rain(_) => Kind::Rain,
            Sound::Wind(_) => Kind::Wind { gust: Drift::new(&mut r, sr, 3.0), howl: Drift::new(&mut r, sr, 4.0) },
            Sound::Fire(_) => Kind::Fire { bed: -60.0, heard: 0.0 },
            Sound::Sea(_) => Kind::Sea { wait: 0.1 },
            Sound::Stream(_) => Kind::Stream,
            Sound::Falls(_) => Kind::Falls { drift: Drift::new(&mut r, sr, 2.5) },
            Sound::Birds(_) => Kind::Birds { all: Vec::with_capacity(10), busy: 0.0, told: false },
            Sound::Owl(_) => Kind::Owl { wait: 0.1 },
            Sound::Crickets(_) => Kind::Crickets { all: Vec::with_capacity(24), near: 0 },
            Sound::Gull(_) => Kind::Gull { told: false },
            Sound::Laps(_) => Kind::Laps { wait: 0.1 },
            Sound::Event(_) => Kind::Event,
            Sound::Guest => Kind::Guest,
            Sound::Walker(_) | Sound::Feet => Kind::Feet { side: 1.0, mood: Drift::new(&mut r, sr, 4.0), wait: 0.1, was: None },
        };
        let flows = layers.iter().map(|&(s, w)| [Flow::new(&mut k, s, w), Flow::new(&mut k, s, w)]).collect();
        Some(Voice { r, k, extra: Rng::new(seed ^ 0x5eed), plain: false, guest: None, flows, dt: BLOCK as f64 / sr, kind })
    }

    pub fn hosts(&mut self, guest: Box<dyn Guest>) {
        self.guest = Some(guest);
    }

    pub fn quiet(&self) -> bool {
        self.guest.as_ref().map_or_else(|| self.k.quiet(), |g| g.quiet())
    }

    /// What it costs, and how much it matters.
    pub fn worth(&self) -> (f32, f32) {
        let tidy = |v: f32| if v.is_finite() { v.max(0.0) } else { 1.0 };
        self.guest.as_ref().map_or((1.0, 1.0), |g| (tidy(g.costs()), tidy(g.matters())))
    }

    /// Nobody hears this block of it.
    pub fn skipped(&mut self) {
        if let Some(guest) = &mut self.guest {
            guest.skipped(BLOCK);
        }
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
        if !matches!(self.kind, Kind::Fire { .. }) {
            return;
        }
        let r = &mut self.r;
        let o = Opts { delay, gain: a, pitch: r.range(0.7, 1.3), rate: r.range(0.85, 1.2), pan: r.bi() * 0.45, ..Opts::default() };
        self.k.event(r, 2, o);
    }

    /// Adds one block of sound. Nothing above `limit` Hz is needed.
    pub fn render(&mut self, p: &Sound, limit: f64, left: &mut [f32; BLOCK], right: &mut [f32; BLOCK], cue: Cues) {
        if let Some(guest) = &mut self.guest {
            return guest.render(left, right);
        }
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
            Sound::Sea(p) => {
                let (s, foam) = (p.size as f64, p.foam as f64);
                self.flow(0, 0.16 + 0.26 * s, Opts { rate: 0.8, pitch: 1.15 - s * 0.25, ..o });
                self.flow(1, foam * 0.12, Opts { hp: 2500.0, ..o });
                let Kind::Sea { wait } = &mut self.kind else { return };
                *wait -= self.dt;
                if p.period > 0.0 && *wait <= 0.0 {
                    let rate = self.breaks(s, foam, None);
                    cue(CueKind::Wave { size: p.size }, WAVE_LEAD + 1.1 / rate);
                    let Kind::Sea { wait } = &mut self.kind else { return };
                    *wait = p.period as f64 * self.r.range(0.7, 1.3);
                }
            }
            Sound::Stream(p) => {
                let (flow, d) = (p.flow as f64, lerp(1.18, 0.72, p.depth as f64));
                self.flow(0, 0.95 - flow * 0.1, Opts { pitch: d, ..o });
                self.flow(1, (flow - 0.3).max(0.0) * 0.9, Opts { pitch: d * 0.72, rate: 1.1, ..o });
                self.flow(2, flow * flow * 0.3, Opts { pitch: d * 0.8, lp: 5000.0, ..o });
            }
            Sound::Falls(p) => {
                let Kind::Falls { drift } = &mut self.kind else { return };
                let w = 0.86 + 0.28 * drift.step(&mut self.r, 1.0);
                let (f, h) = (0.35 + p.flow as f64 * 0.8, p.height as f64);
                self.flow(0, f * w, Opts { pitch: lerp(1.12, 0.86, h), ..o });
                self.flow(1, f * h * 0.85, Opts { pitch: 0.42, rate: 0.8, lp: 420.0, ..o });
                self.flow(2, f * (0.18 + 0.3 * h) * w, Opts { pitch: 0.92, hp: 1500.0, lp: 9500.0, ..o });
                self.flow(3, (1.0 - p.flow as f64) * 0.35, Opts { pitch: 1.05, ..o });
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
            Sound::Birds(p) => self.birds(p, cue),
            Sound::Owl(p) => self.owl(p, cue),
            Sound::Crickets(p) => self.crickets(p),
            Sound::Gull(p) => self.gull(p, cue),
            Sound::Laps(p) => self.laps(p),
            Sound::Event(_) => {}
            Sound::Feet | Sound::Guest => {}
        }
        self.k.render(&mut self.r, limit, left, right);
        if let Sound::Fire(Fire { snaps, .. }) = *p {
            if snaps < 1.0 {
                self.hold(snaps as f64, left, right);
            }
        }
    }

    /// A wave: the breaker, a second one beside it, and the foam that runs up and hisses away. Loudest in `due`
    /// seconds, or by itself after its usual lead. Returns how fast it goes.
    fn breaks(&mut self, s: f64, foam: f64, due: Option<f64>) -> f64 {
        const WAVE: usize = 2;
        let (r, k) = (&mut self.r, &mut self.k);
        let o = Opts { wide: true, ..Opts::default() };
        let n = k.sets[WAVE].len();
        let (rate, pan) = (lerp(1.0, 0.55, s) * r.range(0.85, 1.15), r.bi() * 0.4);
        let v = Opts { rate, pitch: lerp(1.2, 0.82, s) * r.range(0.93, 1.07), gain: (0.25 + s * 0.85) * r.range(0.75, 1.1), pan, fin: 0.3, fout: 0.8, ..o };
        let i = k.pick(r, WAVE, n);
        // told when to break, it starts so much earlier; told too late, part of the way in
        let at = due.map_or(WAVE_LEAD, |due| due - k.peak(WAVE, i, 0.0, k.model(WAVE, i).dur).0 / rate);
        let skip = (-at * rate).clamp(0.0, k.model(WAVE, i).dur * 0.8);
        let at = at.max(0.0);
        k.play(r, WAVE, i, skip, 99.0, Opts { delay: at, ..v });
        // the first two were recorded closest, and are crisp enough for what comes on top
        let v = Opts { delay: at + r.range(0.3, 1.3), rate: rate * 0.9, pitch: r.range(0.85, 1.1), gain: (0.25 + s * 0.6) * r.range(0.6, 1.0), pan: -pan, fin: 0.3, fout: 0.8, ..o };
        let i = k.pick(r, WAVE, n.min(2));
        k.play(r, WAVE, i, 0.0, 99.0, v);
        let i = k.pick(r, WAVE, n.min(2));
        k.play(r, WAVE, i, 0.0, 99.0, Opts { delay: at + 1.2 / rate, rate: rate * 0.6, pitch: 1.3, hp: 1500.0, gain: foam * (0.25 + s * 0.4), fin: 0.5, fout: 1.3, ..o });
        rate
    }

    /// A wave that is loudest in `due` seconds.
    pub fn wave(&mut self, p: &Sound, due: f64, size: f64) {
        if let (Sound::Sea(p), Kind::Sea { .. }) = (p, &self.kind) {
            self.breaks(size, p.foam as f64, Some(due));
        }
    }

    /// A bird, an owl or a gull calls now.
    pub fn call(&mut self) {
        match &mut self.kind {
            Kind::Birds { told, .. } => *told = true,
            Kind::Owl { wait } => *wait = CALLED,
            Kind::Gull { told } => *told = true,
            _ => {}
        }
    }

    fn birds(&mut self, p: Birds, cue: Cues) {
        let (dt, r, k) = (self.dt, &mut self.r, &mut self.k);
        let Kind::Birds { all, busy, told } = &mut self.kind else { return };
        while all.len() < p.count as usize {
            let i = all.len();
            let near = if i.is_multiple_of(3) { r.range(0.6, 1.0) } else { r.next() * 0.55 };
            let habit = p.kind.map_or(i % 7, |kind| kind as usize);
            let sets = HABITS[habit].sets;
            let set = sets[r.below(sets.len())];
            let n = k.sets[set].len();
            let last = r.below(n);
            let own = std::array::from_fn(|_| r.below(n));
            let (pitch, rate) = (r.range(0.95, 1.06), r.range(0.95, 1.06));
            let (pan, wait) = (r.bi() * (0.4 + near * 0.5), i as f64 * 1.3 + r.next());
            let mut b = Bird { habit, set, last, own, pitch, rate, a: 0.06 + near * near * 0.5, lp: 3200.0 + near * 14000.0, pan, wait };
            if p.kind.is_some() {
                // how far off it is, and where, its place says; and those of one wood do not all begin together
                (b.a, b.lp, b.pan) = (0.5, 0.0, 0.0);
                b.wait = r.next() * HABITS[habit].rest * 2.0;
            }
            all.push(b);
        }
        all.truncate(p.count as usize);
        if std::mem::take(told) {
            let i = r.below(all.len());
            all[i].wait = CALLED;
        }
        *busy -= dt;
        for b in all {
            b.wait -= dt;
            if b.wait > 0.0 {
                continue;
            }
            // one that was told to does not ask
            if b.wait > CALLED + 1.0 {
                if r.next() < p.hush as f64 {
                    b.wait = r.range(1.2, 4.0);
                    continue;
                }
                if *busy > 0.3 && r.next() < 0.6 {
                    b.wait = r.range(0.4, 1.6);
                    continue;
                }
            }
            let t = b.sing(r, k);
            cue(CueKind::Call { seconds: t as f32 }, 0.0);
            *busy = t;
            b.wait = t + HABITS[b.habit].rest * lerp(2.6, 0.45, p.activity as f64) * r.range(0.6, 1.5);
        }
    }

    /// Hoots one by one, in the rhythm of its kind.
    fn owl(&mut self, p: Owl, cue: Cues) {
        // start, length, how strong, which hoot
        const GREAT: &[(f64, f64, f64, usize)] = &[(0.0, 0.42, 0.75, 3), (0.62, 0.17, 0.6, 0), (0.86, 0.44, 1.0, 3), (1.72, 0.42, 0.95, 2), (2.42, 0.46, 0.85, 3)];
        const SPOTTED: &[(f64, f64, f64, usize)] = &[(0.0, 0.36, 0.7, 0), (1.42, 0.3, 0.8, 1), (1.75, 0.46, 0.9, 2), (3.3, 0.58, 1.0, 3)];
        let (r, k) = (&mut self.r, &mut self.k);
        let Kind::Owl { wait } = &mut self.kind else { return };
        *wait -= self.dt;
        if *wait > 0.0 {
            return;
        }
        if *wait > CALLED + 1.0 && r.next() < p.hush as f64 {
            *wait = r.range(2.0, 5.0);
            return;
        }
        let hoots = if p.spotted { SPOTTED } else { GREAT };
        let up = if p.spotted { 1.0 } else { [0.52, 0.52, 0.6][r.below(3)] } * r.range(0.98, 1.02);
        let (slow, g, pan) = (r.range(0.94, 1.08), r.range(0.8, 1.1), r.bi() * 0.12);
        for &(t, d, a, i) in hoots {
            let rate = k.model(0, i).dur / (d * 1.12);
            let pitch = up * r.range(0.994, 1.006);
            let gain = g * a * r.range(0.92, 1.06);
            k.play(r, 0, i, 0.0, 99.0, Opts { delay: t * slow, rate, pitch, gain, pan, lp: if p.spotted { 0.0 } else { 900.0 }, fin: 0.02, fout: 0.07, ..Opts::default() });
        }
        let last = hoots[hoots.len() - 1];
        cue(CueKind::Call { seconds: (last.0 * slow + last.1) as f32 }, 0.0);
        *wait = 3.5 + p.every as f64 * r.range(0.6, 1.4);
    }

    /// Each keeps its own steady beat, and now and then stops to listen.
    fn crickets(&mut self, p: Crickets) {
        let (dt, r, k) = (self.dt, &mut self.r, &mut self.k);
        let Kind::Crickets { all, near: was } = &mut self.kind else { return };
        let (count, warmth, hush) = (p.count as usize, p.warmth as f64, p.hush as f64);
        let (w, f) = (lerp(0.6, 1.3, (warmth - 10.0) / 26.0), 1.0 + (warmth - 23.0) * 0.007);
        let near = count.div_ceil(2).min(9);
        let most = near + (3 + count / 2).min(12);
        while all.len() < most {
            let i = all.len();
            let (far, a, low) = (i >= near, r.next(), i % 3 == 1);
            let pitch = if low { r.range(1.45, 1.72) } else { r.range(0.9, 1.06) };
            all.push(Cricket {
                set: low as usize,
                a: if far { 0.02 + a * 0.035 } else { 0.06 + a * a * 0.3 },
                pitch,
                rate: r.range(1.0, 1.18),
                pan: r.bi() * 0.95,
                lp: if far { 5200.0 } else { 7000.0 + a * 9000.0 },
                wait: r.next(),
                beat: r.range(0.5, 0.78),
                left: (8.0 + r.next() * 30.0) as i32,
                song: r.below(7),
            });
        }
        if *was != near || all.len() > most {
            all.clear();
            *was = near;
            return;
        }
        for c in all {
            c.wait -= dt;
            if c.wait > 0.0 {
                continue;
            }
            if r.next() < hush * hush * 0.8 {
                c.wait = r.range(1.0, 4.0);
                continue;
            }
            if r.next() < 0.2 {
                c.song = r.below(7);
            }
            let song = c.song.min(k.sets[c.set].len() - 1);
            let gain = c.a * r.range(0.85, 1.05);
            k.play(r, c.set, song, 0.0, 99.0, Opts { rate: w * c.rate, pitch: f * c.pitch, gain, pan: c.pan, lp: c.lp, fin: 0.003, fout: 0.015, ..Opts::default() });
            c.wait += c.beat / w * r.range(0.985, 1.015);
            c.left -= 1;
            if c.left < 0 {
                c.left = (8.0 + r.next() * 40.0) as i32;
                c.wait += r.range(0.8, 5.0);
            }
        }
    }

    /// A few single cries, or the long laughing call that starts high and slow, then quickens and dies away.
    fn gull(&mut self, p: Gull, cue: Cues) {
        let (r, k) = (&mut self.r, &mut self.k);
        let Kind::Gull { told } = &mut self.kind else { return };
        if !std::mem::take(told) && r.next() >= p.activity as f64 * 0.16 * self.dt {
            return;
        }
        let (up, long) = (r.range(0.86, 1.04), r.next() < 0.45);
        let n = if long { 6 + r.below(6) } else { 1 + r.below(3) };
        let mut t = 0.0;
        for i in 0..n {
            let x = i as f64 / (n - 1).max(1) as f64;
            let rate = if !long { r.range(0.62, 0.9) } else if i < 2 { 0.6 } else { 0.85 + x * 0.2 };
            let gain = 0.4 * if long { 1.0 - x * x * 0.6 } else { 1.0 } * r.range(0.85, 1.05);
            let pitch = up * if long { 1.05 - x * 0.1 } else { r.range(0.96, 1.05) };
            let cry = k.pick(r, 0, k.sets[0].len());
            k.play(r, 0, cry, 0.0, 99.0, Opts { delay: t, gain, pitch, rate, fin: 0.006, fout: 0.04, ..Opts::default() });
            t += k.model(0, cry).dur / rate + if long { 0.03 + 0.05 * (1.0 - x) } else { r.range(0.25, 0.9) };
        }
        cue(CueKind::Call { seconds: t as f32 }, 0.0);
    }

    /// What happens once. It has begun as soon as this is called.
    pub fn happen(&mut self, e: Event) {
        match e {
            Event::Splash { size } => self.splash(size as f64),
            Event::Drip { size } => self.drip(0.0, size as f64, 0.5),
            Event::Oar { pull } => self.oar(pull),
            Event::Knock { on, size, force } => self.knock(on, size as f64, force as f64),
            Event::Door => self.door(),
            Event::Creak { size } => self.creak(size as f64),
            Event::Rope => {
                let mut t = 0.0;
                for i in 0..2 + self.r.below(2) {
                    let (r, k) = (&mut self.r, &mut self.k);
                    let v = Opts { delay: t, gain: 0.8 / (1.0 + i as f64 * 0.6), pitch: r.range(0.8, 0.95), rate: 1.1, lp: 2600.0, ..Opts::default() };
                    k.event(r, things::KNOCK, v);
                    k.ring(t, r.range(500.0, 620.0), 0.05, 0.05, 0.0);
                    t += r.range(0.16, 0.34);
                }
            }
        }
    }

    /// The water is struck, closes over what fell in, and what flew up rains back.
    fn splash(&mut self, s: f64) {
        let (r, k) = (&mut self.r, &mut self.k);
        let o = Opts::default();
        let g = (0.1 + 0.9 * s.powf(0.8)) * r.range(0.88, 1.1);
        // small things make a high, short splash
        let (pitch, rate) = (lerp(1.45, 0.82, s.sqrt()), lerp(1.7, 0.72, s.sqrt()));
        let v = Opts { gain: 1.5 * g, pitch: pitch * r.range(0.94, 1.06), rate: rate * r.range(0.93, 1.07), pan: r.bi() * 0.1, scatter: 0.06, fout: 0.12, ..o };
        k.burst(r, SPLASH, 0.004, v);
        if s > 0.35 {
            let x = (s - 0.35) / 0.65;
            let v = Opts { gain: 2.2 * x * r.range(0.9, 1.1), pitch: lerp(1.0, 0.74, x), rate: lerp(1.0, 0.7, x), scatter: 0.06, fout: 0.25, ..o };
            k.burst(r, STOMP, 0.006, v);
            for i in 0..3 {
                let v = Opts { delay: 0.16 + 0.17 * i as f64 * r.range(0.8, 1.3), gain: 0.5 * x * 0.62f64.powi(i), pitch: r.range(1.1, 1.4), rate: r.range(0.75, 1.0), hp: 900.0, pan: r.bi() * 0.4, fin: 0.04, fout: 0.2, ..o };
                k.event(r, SPLASH, v);
            }
        }
        // the hole it left closes over air: the "plop", then what was torn off comes up
        let deep = lerp(950.0, 130.0, s.powf(0.45)) * r.range(0.85, 1.2);
        let t = 0.02 + 0.11 * s * r.range(0.8, 1.2);
        k.bubble(t, deep, 0.16 * g, 0.0, 0.12);
        for _ in 0..2 + (s * 16.0) as usize {
            let (up, t) = (r.log(1.3, 5.0), t + r.log(0.01, 0.12 + 0.6 * s));
            k.bubble(t, deep * up, 0.07 * g / up.sqrt() * r.range(0.3, 1.0), r.bi() * 0.3, r.range(0.0, 0.14));
        }
    }

    /// Large things sound deep and long. Struck softly they are dull as well.
    fn knock(&mut self, on: Matter, size: f64, force: f64) {
        let (r, k) = (&mut self.r, &mut self.k);
        let g = (0.12 + 0.88 * force) * r.range(0.88, 1.1);
        let o = Opts { lp: 1600.0 + 12000.0 * force, ..Opts::default() };
        match on {
            Matter::Wood => {
                let v = Opts { gain: 1.1 * g, pitch: lerp(1.45, 0.62, size) * r.range(0.93, 1.07), rate: lerp(1.3, 0.75, size) * r.range(0.95, 1.05), lp: o.lp * lerp(1.0, 0.45, size), ..o };
                k.burst(r, things::KNOCK, 0.003, v);
                let v = Opts { gain: (0.5 + size) * g, pitch: lerp(1.4, 0.7, size) * r.range(0.9, 1.1), damp: lerp(1.4, 0.7, size), lp: 2500.0, ..o };
                k.burst(r, things::PLANK, 0.004, v);
                if size > 0.6 {
                    // the hollow of a hull answers
                    let (f, x) = (r.range(98.0, 128.0) / (0.4 + size * 0.6), (size - 0.6) / 0.4);
                    for (by, a, long) in [(1.0, 0.16, 0.13), (2.32, 0.06, 0.08), (4.1, 0.025, 0.035)] {
                        k.ring(0.003, f * by * r.range(0.97, 1.03), long, a * x * g, 0.0);
                    }
                }
            }
            Matter::Stone => {
                let v = Opts { gain: 1.4 * g, pitch: lerp(1.5, 0.7, size) * r.range(0.92, 1.08), rate: lerp(1.6, 0.9, size), fout: 0.06, ..o };
                k.burst(r, things::STONE, 0.003, v);
                let v = Opts { gain: (1.0 + 2.0 * size) * g, pitch: lerp(1.5, 0.7, size), ..o };
                k.event(r, things::SCONC, v);
            }
            Matter::Metal => {
                let v = Opts { gain: 0.9 * g, pitch: lerp(1.35, 0.55, size) * r.range(0.93, 1.07), rate: lerp(1.5, 0.75, size), fout: 0.25, ..o };
                k.burst(r, things::POT, 0.003, v);
                let v = Opts { gain: (0.6 + 1.2 * size) * g, pitch: 0.8, lp: 900.0, ..o };
                k.event(r, things::SCONC, v);
                // a plate has no harmonies: every blow finds other tones in it
                let f = lerp(720.0, 165.0, size) * r.range(0.92, 1.08);
                for (i, by) in [1.0, 1.73, 2.41, 3.3, 3.87, 5.1, 5.9].into_iter().enumerate() {
                    let long = lerp(0.07, 0.42, size) / (1.0 + i as f64 * 0.45);
                    k.ring(0.001, f * by * r.range(0.985, 1.015), long, 0.09 * g * r.range(0.25, 1.0) / (1.0 + i as f64 * (1.5 - force)), 0.0);
                }
            }
        }
    }

    fn door(&mut self) {
        let (r, k) = (&mut self.r, &mut self.k);
        let o = Opts::default();
        let pitch = r.range(0.8, 0.92);
        k.burst(r, things::DOOR, 0.01, Opts { gain: 1.3, pitch, rate: 0.95, body: 0.8, fout: 0.1, ..o });
        k.event(r, things::PLANK, Opts { gain: 0.9, pitch: 0.62, damp: 0.8, lp: 700.0, ..o });
        // the latch
        k.event(r, things::GEAR, Opts { delay: 0.055, gain: 0.12, pitch: 0.8, rate: 1.6, hp: 700.0, fout: 0.04, ..o });
    }

    fn creak(&mut self, size: f64) {
        let (r, k) = (&mut self.r, &mut self.k);
        let slow = lerp(1.15, 0.5, size) * r.range(0.88, 1.12);
        let o = Opts { pitch: lerp(0.95, 0.3, size) * r.range(0.9, 1.1), rate: slow, lp: lerp(7000.0, 1300.0, size), fin: 0.05, fout: 0.2, ..Opts::default() };
        k.burst(r, things::HINGE, 0.05, Opts { gain: lerp(0.9, 1.3, size), ..o });
        let delay = r.range(0.1, 0.5);
        k.burst(r, things::CREAK, 0.05, Opts { delay, gain: lerp(0.25, 0.9, size), pitch: o.pitch * 1.1, rate: slow * 0.9, ..o });
    }

    /// The drop itself is hardly heard. What rings is the bubble it leaves behind it.
    fn drip(&mut self, at: f64, size: f64, g: f64) {
        let (r, k) = (&mut self.r, &mut self.k);
        let f = r.log(700.0, 1500.0) * lerp(1.35, 0.55, size);
        let g = g * r.range(0.8, 1.1) * (0.35 + 0.65 * size);
        let v = Opts { delay: at, gain: 0.16 * g, pitch: 1.6, rate: 2.6, hp: 1500.0, fout: 0.03, ..Opts::default() };
        k.burst(r, SPLASH, 0.002, v);
        let t = at + r.range(0.012, 0.03);
        k.bubble(t, f, 0.5 * g, 0.0, r.range(0.05, 0.12));
        if r.next() < 0.45 {
            k.bubble(t + r.range(0.03, 0.09), f * r.range(1.25, 2.1), 0.2 * g, 0.0, 0.1);
        }
    }

    fn oar(&mut self, pull: bool) {
        let o = Opts::default();
        let (r, k) = (&mut self.r, &mut self.k);
        // the shaft knocks over in its lock, wood on wood
        let v = Opts { gain: if pull { 0.55 } else { 0.3 } * r.range(0.8, 1.15), pitch: r.range(1.35, 1.6), rate: 1.3, damp: 1.5, lp: 2600.0, ..o };
        k.event(r, PLANK, v);
        let v = Opts { delay: r.range(0.03, 0.09), gain: r.range(0.06, 0.12), pitch: r.range(0.62, 0.8), rate: r.range(0.6, 0.8), lp: 2400.0, fin: 0.05, fout: 0.15, ..o };
        k.event(r, CREAK, v);
        if pull {
            // water drawn along behind the blade
            let v = Opts { delay: 0.1, gain: 0.5 * r.range(0.85, 1.1), pitch: r.range(0.75, 0.9), rate: r.range(0.45, 0.55), lp: 3500.0, scatter: 0.06, fin: 0.18, fout: 0.35, ..o };
            k.event(r, WADE, v);
            for _ in 0..5 {
                let (t, f) = (r.range(0.15, 0.8), r.log(240.0, 800.0));
                k.bubble(t, f, 0.05 * r.range(0.3, 1.0), r.bi() * 0.2, 0.05);
            }
        } else {
            let v = Opts { gain: 0.3 * r.range(0.85, 1.1), pitch: 1.15, rate: 0.9, fin: 0.05, fout: 0.2, scatter: 0.06, ..o };
            k.event(r, WADE, v);
            // it drips as it swings forward, quickly at first
            let mut t = 0.12;
            for i in 0..7 {
                t += self.r.range(0.03, 0.08) * (1.0 + i as f64 * 0.7);
                let size = self.r.next() * 0.5;
                self.drip(t, size, 0.16 * 0.86f64.powi(i));
            }
        }
    }

    /// Now a slap, now a gurgle, and never on the beat.
    fn laps(&mut self, p: Laps) {
        let Kind::Laps { wait } = &mut self.kind else { return };
        *wait -= self.dt;
        if *wait > 0.0 {
            return;
        }
        let chop = p.chop as f64;
        let (r, k) = (&mut self.r, &mut self.k);
        *wait = r.log(0.35, 2.2) * lerp(1.4, 0.6, chop);
        let a = (0.25 + 0.75 * r.next().powi(2)) * (0.5 + 0.6 * chop);
        let o = Opts { scatter: 0.06, pan: r.bi() * 0.5, ..Opts::default() };
        let v = Opts { gain: 0.9 * a, pitch: r.range(0.55, 0.8), rate: r.range(0.42, 0.7), lp: r.log(900.0, 2200.0), fin: 0.09, fout: 0.3, ..o };
        k.event(r, WADE, v);
        // the planks answer when it strikes flat
        if a > 0.45 && r.next() < 0.6 {
            let v = Opts { delay: 0.05, gain: 0.35 * a, pitch: r.range(0.6, 0.75), rate: 0.8, lp: 420.0, ..o };
            k.event(r, PLANK, v);
        }
        for _ in 0..r.below(5) {
            let (t, f) = (r.range(0.08, 0.7), r.log(170.0, 620.0));
            k.bubble(t, f, 0.09 * a * r.range(0.3, 1.0), o.pan, r.range(0.0, 0.08));
        }
    }

    /// Bends down whatever stands far over the rest of a fire. A snap is over in a few thousandths of a second,
    /// so nobody hears the bend.
    fn hold(&mut self, snaps: f64, left: &mut [f32; BLOCK], right: &mut [f32; BLOCK]) {
        let Kind::Fire { bed, heard } = &mut self.kind else { return };
        let mean = left.iter().chain(right.iter()).map(|v| (*v as f64).powi(2)).sum::<f64>() / (2 * BLOCK) as f64;
        // it goes up and down at one pace, so it settles where half of the time is louder: a snap counts no more than a rustle
        let pace = if *heard < 2.0 { 60.0 } else { 8.0 } * self.dt;
        *heard += self.dt;
        *bed += (10.0 * (mean + 1e-12).log10() - *bed).clamp(-pace, pace);
        let most = (10f64.powf(*bed / 20.0) * lerp(4.0, 40.0, snaps * snaps)) as f32;
        for v in left.iter_mut().chain(right.iter_mut()) {
            *v = most * (*v / most).tanh();
        }
    }

    /// One whole real step (its own heel, roll and toe), then the ground's body and grit around it.
    /// The heel lands `lead` seconds from now. A `full` step keeps the whole scrape before the heel, even if
    /// that makes it land later; otherwise the scrape is shortened so that the heel is on time.
    /// Returns the side of the foot: -1 left, 1 right.
    pub fn foot(&mut self, p: Step, lead: f64, full: bool) -> f64 {
        if p.motion != Motion::Walk || matches!(p.surface, Surface::Grass | Surface::Mud | Surface::Water) {
            return self.other_foot(p, lead);
        }
        let Kind::Feet { side, was, .. } = &mut self.kind else { return 0.0 };
        *side = -*side;
        let (side, mut last) = (*side, *was);
        let (r, k) = (&mut self.r, &mut self.k);
        let (pace, w, cloth, gear) = (p.pace as f64, p.weight as f64, p.cloth as f64, p.gear as f64);
        // landing harder than usual is louder, landing softer is also duller
        let force = p.force as f64 / 0.6;
        let wet = p.wet as f64;
        let duller = |lp: f64| if force >= 0.999 && wet == 0.0 { lp } else { (if lp > 0.0 { lp } else { 16000.0 }).min((2000.0 + 14000.0 * force) * (1.0 - wet * 0.55)) };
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
        if !self.plain {
            let s = Sole { p, a, pitch, walk, pan };
            let (at, x) = (h + toe, self.extra.next());
            if p.surface == Surface::Wood {
                // on hard floors the toe slaps down as bright as the heel
                self.touch(&s, STONE, Part::Toe, at, 0.42, Opts { hp: 1400.0, lp: 9000.0, fout: 0.04, ..Opts::default() });
            }
            // now and then the sole drags a little on pushing off
            if x < 0.09 {
                self.slide(&s, at + 0.13 / walk, 0.12, 0.25);
            }
            self.wetness(&s, h, toe);
        }
        side
    }

    /// Every step that is not plain walking on one of the first six grounds.
    fn other_foot(&mut self, p: Step, h: f64) -> f64 {
        let Kind::Feet { side, .. } = &mut self.kind else { return 0.0 };
        // the second part is the same foot's
        let again = matches!(p.motion, Motion::Toe | Motion::Settle);
        if !again {
            *side = -*side;
        }
        let side = *side;
        let r = &mut self.extra;
        let (pace, w) = (p.pace as f64, p.weight as f64);
        let run = ((pace - 125.0) / 45.0).clamp(0.0, 1.0);
        let walk = (pace / 104.0).clamp(0.8, 1.45);
        let s = Sole {
            p,
            a: (0.5 + w * 0.5) * (1.0 + run * 0.25) * r.range(0.86, 1.1) * (p.force as f64 / 0.6).powf(1.2),
            pitch: lerp(1.08, 0.92, w) * (1.0 + side * 0.012),
            walk,
            pan: side * 0.08,
        };
        let toe = lerp(0.125, 0.05, run) / walk * r.range(0.9, 1.1);
        // how much cloth and gear move
        let mut stir = 1.0;
        match p.motion {
            Motion::Walk => {
                self.ground(&s, Part::Heel, h, 1.0);
                self.ground(&s, Part::Toe, h + toe, 0.85);
                self.body(&s, h, 1.0);
            }
            Motion::Up => {
                stir = 1.3;
                self.ground(&s, Part::Toe, h, 0.95);
                self.body(&s, h, 0.6);
                if self.extra.next() < 0.6 {
                    self.ground(&s, Part::Heel, h + 0.09 / walk, 0.22);
                }
                let push = self.extra.range(0.1, 0.3);
                self.slide(&s, h + 0.24 / walk, 0.12, push);
            }
            Motion::Down => {
                self.ground(&s, Part::Toe, h, 0.65);
                let drop = h + self.extra.range(0.06, 0.09) / walk;
                self.ground(&s, Part::Heel, drop, 1.1);
                self.body(&s, drop, 1.5);
            }
            Motion::Turn => {
                stir = 1.6;
                self.ground(&s, Part::Toe, h, 0.3);
                let t = self.extra.range(0.2, 0.32);
                self.slide(&s, h + 0.02, t, 0.7);
            }
            Motion::Scuff => {
                let t = self.extra.range(0.14, 0.26);
                self.slide(&s, h, t, 1.0);
                self.ground(&s, Part::Toe, h + t * 0.8, 0.35);
            }
            Motion::Jump => {
                stir = 2.0;
                self.slide(&s, h, 0.1, 0.55);
                self.ground(&s, Part::Toe, h + 0.03, 0.8);
                self.body(&s, h, 0.5);
            }
            Motion::Land => {
                stir = 2.5;
                let gap = self.extra.range(0.012, 0.045);
                for (t, pan, g) in [(h, s.pan * 1.6, 1.1), (h + gap, -s.pan * 1.6, 0.95)] {
                    let one = Sole { pan, ..s };
                    self.ground(&one, Part::Heel, t, g);
                    self.ground(&one, Part::Toe, t + 0.045, g * 0.8);
                }
                self.body(&s, h, 2.2);
            }
            // As loud as within a plain step.
            Motion::Heel => {
                self.ground(&Sole { p: Step { motion: Motion::Walk, ..p }, ..s }, Part::Heel, h, 1.0);
                self.body(&s, h, 1.0);
            }
            Motion::Toe => self.ground(&Sole { p: Step { motion: Motion::Walk, ..p }, ..s }, Part::Toe, h, 0.85),
            // The ball alone does what heel and toe do together, so on hard and loose ground it has to be more than a toe.
            Motion::Ball => {
                self.ground(&s, Part::Toe, h, 0.95 * ball(p.surface));
                self.body(&s, h, 0.8);
            }
            Motion::Settle => {
                if !matches!(p.surface, Surface::Mud | Surface::Water) {
                    self.ground(&s, Part::Heel, h, 0.3 * ball(p.surface));
                }
            }
        }
        if again {
            return side;
        }
        self.wetness(&s, h, toe);
        let r = &mut self.extra;
        let (cloth, gear) = (p.cloth as f64, p.gear as f64);
        if cloth > 0.01 {
            let delay = if stir > 1.4 { h } else { 60.0 / pace * r.range(0.3, 0.42) };
            let v = Opts { delay, gain: cloth * r.range(0.05, 0.13) * stir, rate: r.range(0.8, 1.1), pitch: r.range(0.85, 1.05), pan: -s.pan, lp: 5000.0, fin: 0.05, fout: 0.1, ..Opts::default() };
            self.k.event(r, CLOTH, v);
        }
        if r.next() < gear * 0.8 * stir {
            let v = Opts { delay: h + 0.02 + r.next() * 0.07, gain: gear * r.range(0.1, 0.3) * stir.min(2.0), rate: r.range(0.9, 1.15), pitch: r.range(0.9, 1.15), pan: r.bi() * 0.12, ..Opts::default() };
            self.k.event(r, GEAR, v);
        }
        side
    }

    /// One part of the foot meets the ground, loudest at `at`.
    fn ground(&mut self, s: &Sole, part: Part, at: f64, g: f64) {
        // going up or jumping, the ball of the foot carries the weight
        let heel = part == Part::Heel || matches!(s.p.motion, Motion::Up | Motion::Jump);
        let (o, boots) = (Opts::default(), s.p.boots);
        let soft = if boots { 0.0 } else { 7500.0 };
        match s.p.surface {
            Surface::Gravel => self.touch(s, GRAVEL, part, at, 1.1 * g, Opts { lp: soft, ..o }),
            Surface::Snow => self.touch(s, SNOW, part, at, 1.15 * g, Opts { lp: soft, ..o }),
            Surface::DryLeaves => self.touch(s, LEAVES, part, at, 1.1 * g, Opts { lp: soft, ..o }),
            Surface::Sand => self.touch(s, SAND, part, at, 1.1 * g, Opts { lp: soft, ..o }),
            Surface::Wood => {
                let r = &mut self.extra;
                let w = s.p.weight as f64;
                let v = s.vary(Opts { delay: at - 0.02, rate: s.walk, lp: if boots { 9000.0 } else { 3200.0 }, body: 0.8, fout: 0.05, ..o }, g * if boots { 1.15 } else { 0.7 } * if heel { 1.0 } else { 0.5 }, r);
                self.k.event(r, SHOE, v);
                let pitch = s.pitch * r.range(0.85, 1.15) * if heel { 1.0 } else { 1.1 };
                let v = s.vary(Opts { delay: at - 0.01, pitch, damp: r.range(0.8, 1.2), ..o }, g * (0.6 + w * 0.8), r);
                self.k.event(r, PLANK, v);
                if !heel {
                    self.touch(s, STONE, part, at, 0.42 * g, Opts { hp: 1400.0, lp: 9000.0, fout: 0.04, ..o });
                }
                let climbing = matches!(s.p.motion, Motion::Up | Motion::Down | Motion::Land);
                let r = &mut self.extra;
                if r.next() < if climbing { 0.22 } else { 0.1 } {
                    let v = Opts { delay: at + 0.05, gain: s.a * r.range(0.05, 0.13), rate: r.range(0.7, 1.1), pitch: r.range(0.8, 1.1), lp: 3500.0, ..o };
                    self.k.event(r, CREAK, v);
                }
            }
            Surface::Pavement => {
                let r = &mut self.extra;
                let v = s.vary(Opts { delay: at - 0.02, rate: s.walk, lp: if boots { 9000.0 } else { 3200.0 }, body: 0.8, fout: 0.05, ..o }, g * if boots { 1.15 } else { 0.7 } * if heel { 1.0 } else { 0.55 }, r);
                self.k.event(r, SHOE, v);
                self.touch(s, STONE, part, at, g * if boots { 0.5 } else { 0.34 }, Opts { lp: 8000.0, hp: 400.0, ..o });
            }
            Surface::Grass => {
                self.touch(s, SAND, part, at, 1.15 * g, Opts { lp: 5200.0, pitch: s.pitch * 0.94, ..o });
                // blades brushing past the shoe
                self.brush(s, LEAVES, at - 0.03, 0.16, 0.45 * g, Opts { hp: 1800.0, lp: 8500.0, ..o });
            }
            Surface::Mud => {
                let walking = s.p.motion == Motion::Walk;
                let r = &mut self.extra;
                if heel || !walking {
                    // the whole step comes as one: the boot lands, then the mud gives way
                    let part: f64 = if heel { 1.0 } else { 0.6 };
                    let v = s.vary(Opts { delay: at - 0.03, rate: s.walk * r.range(0.93, 1.08) / part.max(0.8), scatter: 0.05, fin: 0.01, fout: 0.06, ..o }, 2.4 * g * part, r);
                    self.k.burst(r, MUD, 0.02, v);
                }
            }
            Surface::Water => {
                let r = &mut self.extra;
                if s.p.motion == Motion::Land {
                    if heel {
                        let v = s.vary(Opts { delay: at - 0.01, rate: r.range(0.95, 1.1), scatter: 0.06, fin: 0.006, fout: 0.2, ..o }, 2.35 * g, r);
                        self.k.burst(r, STOMP, 0.01, v);
                    }
                } else if heel || s.p.motion != Motion::Walk {
                    let v = s.vary(Opts { delay: at - 0.03, rate: s.walk * r.range(0.93, 1.08) * if heel { 1.0 } else { 1.25 }, scatter: 0.06, fin: 0.015, fout: 0.1, ..o }, g * if heel { 2.0 } else { 1.5 }, r);
                    self.k.burst(r, WADE, 0.03, v);
                }
            }
        }
    }

    /// The weight of the body, felt more than heard.
    fn body(&mut self, s: &Sole, at: f64, g: f64) {
        let hard = matches!(s.p.surface, Surface::Wood | Surface::Pavement);
        let v = s.vary(Opts {
            delay: at,
            lp: if hard { 1100.0 } else { 260.0 },
            pitch: s.pitch * if hard { 0.9 } else { 0.75 },
            ..Opts::default()
        }, g * (0.05 + s.p.weight as f64 * 0.2) * if hard { 1.6 } else { 1.0 }, &mut self.extra);
        self.k.event(&mut self.extra, SCONC, v);
    }

    /// Plays the heel or the toe of a real step so that it is loudest at `at`.
    fn touch(&mut self, s: &Sole, set: usize, part: Part, at: f64, g: f64, o: Opts) {
        let r = &mut self.extra;
        // the first sand steps were taken on grassy ground
        let n = if s.p.surface == Surface::Grass { 6 } else { usize::MAX }.min(self.k.sets[set].len());
        let i = self.k.pick(r, set, n);
        let rate = s.walk * r.range(0.95, 1.08);
        let m = self.k.model(set, i);
        let c = m.cut[if part == Part::Heel { 0 } else { 1 }];
        let (peak, loud, _) = self.k.peak(set, i, c[0], c[1]);
        // a toe that lands first carries the weight a heel would, so it is brought up towards its heel
        let g = if part == Part::Toe && s.p.motion != Motion::Walk {
            let heel = self.k.peak(set, i, 0.0, c[0]).1;
            g * (heel * 0.75 / loud.max(1e-9)).powf(0.85).clamp(0.4, 12.0)
        } else {
            g
        };
        // the swell before it is kept as far as there is time
        let from = (peak - at * rate).max(peak - 0.06).max(c[0]);
        let v = s.vary(Opts { delay: at - (peak - from) / rate, rate, fin: if from > c[0] { 0.004 } else { 0.012 }, fout: o.fout.max(0.03), ..o }, g, r);
        self.k.play(r, set, i, from, c[1] - from + 0.03, v);
    }

    /// Something brushes along for `t` seconds, without any impact.
    fn brush(&mut self, s: &Sole, set: usize, at: f64, t: f64, g: f64, o: Opts) {
        let r = &mut self.extra;
        let n = self.k.sets[set].len();
        let i = self.k.pick(r, set, n);
        let rate = r.range(0.6, 0.8);
        // the roll from heel to toe is the part with no impact in it
        let (mid, dur) = (self.k.model(set, i).cut[0][1], self.k.model(set, i).dur);
        let d = (t * rate).min(dur * 0.8);
        let from = (mid - d * 0.45).clamp(0.0, dur - d);
        // an even level, whichever step it is taken from
        let (heel, drag) = (self.k.peak(set, i, 0.0, mid).1, self.k.peak(set, i, from, from + d).2);
        let g = g * (heel * 0.22 / drag.max(1e-9)).powf(0.95).clamp(0.2, 25.0);
        let v = s.vary(Opts { delay: at.max(0.0), rate, fin: t * 0.4, fout: t * 0.5, ..o }, g, r);
        self.k.play(r, set, i, from, d, v);
    }

    /// The sole drags or twists on the ground.
    fn slide(&mut self, s: &Sole, at: f64, t: f64, g: f64) {
        let o = Opts::default();
        match s.p.surface {
            Surface::Gravel => self.brush(s, GRAVEL, at, t, 1.5 * g, o),
            Surface::Snow => self.brush(s, SNOW, at, t, 1.4 * g, Opts { lp: 7000.0, ..o }),
            Surface::DryLeaves => self.brush(s, LEAVES, at, t, 1.5 * g, o),
            Surface::Sand => self.brush(s, SAND, at, t, 1.4 * g, o),
            Surface::Grass => {
                self.brush(s, SAND, at, t, 0.8 * g, Opts { lp: 4500.0, ..o });
                self.brush(s, LEAVES, at, t, 0.45 * g, Opts { hp: 1800.0, lp: 8500.0, ..o });
            }
            // grit between the sole and a hard floor
            Surface::Wood => self.brush(s, SAND, at, t, 1.3 * g, Opts { hp: 700.0, lp: 5500.0, ..o }),
            Surface::Pavement => self.brush(s, GRAVEL, at, t, 1.9 * g, Opts { hp: 1100.0, lp: 9000.0, ..o }),
            Surface::Mud | Surface::Water => {
                let (set, r) = (if s.p.surface == Surface::Mud { MUD } else { WADE }, &mut self.extra);
                let v = s.vary(Opts { delay: at, rate: 0.75, pitch: s.pitch * r.range(0.9, 1.1), lp: 6000.0, fin: t * 0.4, fout: 0.12, hp: 140.0, ..o }, 0.5 * g, r);
                self.k.burst(r, set, t * 0.25, v);
            }
        }
    }

    /// What wet ground adds: a film of water spat out under the sole, up to the splash of a puddle.
    fn wetness(&mut self, s: &Sole, h: f64, toe: f64) {
        let wet = s.p.wet as f64;
        if wet < 0.01 || matches!(s.p.surface, Surface::Mud | Surface::Water) {
            return;
        }
        let o = Opts::default();
        let quick = if matches!(s.p.motion, Motion::Up | Motion::Turn | Motion::Scuff) { 0.5 } else { 1.0 };
        let puddle = ((wet - 0.45) / 0.55).max(0.0);
        let (hard, r) = (matches!(s.p.surface, Surface::Wood | Surface::Pavement | Surface::Snow), &mut self.extra);
        // a thin film only spits; a puddle is heard in full
        let v = s.vary(Opts { delay: h - 0.02, rate: s.walk * r.range(0.95, 1.12), scatter: 0.06, hp: if hard { 1500.0 * (1.0 - puddle) } else { 0.0 }, fin: 0.01, fout: 0.08, ..o }, quick * if hard { 2.5 * wet.sqrt() } else { 1.2 * puddle }, r);
        self.k.burst(r, SPLASH, 0.02, v);
        if hard {
            // the sole peels off the wet floor
            let v = s.vary(Opts { delay: h + toe + r.range(0.16, 0.24) / s.walk, rate: 1.5, pitch: s.pitch * r.range(1.1, 1.4), scatter: 0.08, hp: 1800.0, fin: 0.01, ..o }, 0.1 * wet.sqrt() * quick, r);
            self.k.event(r, SUCK, v);
        } else {
            let v = s.vary(Opts { delay: h - 0.02, rate: s.walk * r.range(0.95, 1.12), scatter: 0.05, lp: 7500.0, fin: 0.01, fout: 0.08, ..o }, 0.8 * wet * quick, r);
            self.k.burst(r, MUD, 0.02, v);
            let v = s.vary(Opts { delay: h + r.range(0.0, 0.08), rate: 1.0, pitch: s.pitch * r.range(0.8, 1.05), scatter: 0.08, lp: 6500.0, fin: 0.01, ..o }, r.range(0.3, 0.7) * wet * quick, r);
            self.k.burst(r, SUCK, 0.02, v);
        }
    }
}

/// `wait` of one that was told to call: far below what waiting alone comes to.
const CALLED: f64 = -10.0;

struct Bird {
    habit: usize,
    set: usize,
    last: usize,
    /// The phrases it likes best.
    own: [usize; 4],
    pitch: f64,
    rate: f64,
    a: f64,
    lp: f64,
    pan: f64,
    wait: f64,
}

struct Cricket {
    set: usize,
    a: f64,
    pitch: f64,
    rate: f64,
    pan: f64,
    lp: f64,
    wait: f64,
    beat: f64,
    /// Chirps until it stops to listen.
    left: i32,
    song: usize,
}

/// How a kind of bird sings: which voices it can have, phrases in a row and the pause between them (or one whole song),
/// and the usual seconds between songs. In the order of [`BirdKind`].
struct Habit {
    sets: &'static [usize],
    few: Option<([f64; 2], [f64; 2])>,
    rest: f64,
}
const HABITS: [Habit; 7] = [
    Habit { sets: &[0, 1], few: Some(([5.0, 10.0], [0.22, 0.5])), rest: 5.0 },
    Habit { sets: &[2, 3], few: None, rest: 8.0 },
    Habit { sets: &[4], few: None, rest: 4.0 },
    Habit { sets: &[5], few: None, rest: 7.0 },
    Habit { sets: &[6], few: None, rest: 9.0 },
    Habit { sets: &[7], few: None, rest: 5.0 },
    Habit { sets: &[8], few: None, rest: 8.0 },
];

impl Bird {
    /// Sings, and says for how long.
    fn sing(&mut self, r: &mut Rng, k: &mut Maker) -> f64 {
        let g = self.a * r.range(0.8, 1.08);
        let n = k.sets[self.set].len();
        let Some((few, gap)) = HABITS[self.habit].few else {
            if r.next() < 0.45 {
                self.last = r.below(n);
            }
            return self.song(r, k, self.last, 0.0, g);
        };
        let mut t = 0.0;
        for _ in 0..r.range(few[0], few[1]) as usize {
            // never the same phrase twice running
            for _ in 0..50 {
                let p = if r.next() < 0.75 { self.own[r.below(4)] } else { r.below(n) };
                if p != self.last || n < 2 {
                    self.last = p;
                    break;
                }
            }
            let g = g * r.range(0.75, 1.05);
            t += self.song(r, k, self.last, t, g);
            t += r.range(gap[0], gap[1]);
        }
        t
    }

    /// One song, note by note: every note gets its own small change of pitch, speed and strength, and one that is
    /// repeated in a row may be sung one time more or fewer.
    fn song(&self, r: &mut Rng, k: &mut Maker, i: usize, from: f64, g: f64) -> f64 {
        const MOST: usize = 64;
        let up = self.pitch * r.range(0.992, 1.008);
        let note = |r: &mut Rng, delay: f64, rate: f64, k: f64| Opts { delay, rate, pitch: up * r.range(0.997, 1.003), gain: g * k, pan: self.pan, lp: self.lp, fin: 0.003, fout: 0.006, ..Opts::default() };
        let cuts = k.model(self.set, i).cut.len().min(MOST);
        if cuts == 0 {
            let rate = self.rate * r.range(0.97, 1.03);
            let o = note(r, from, rate, 1.0);
            k.play(r, self.set, i, 0.0, 99.0, o);
            return k.model(self.set, i).dur / rate;
        }
        // for each run of one note: where it begins, how many there are, and how many are sung this time
        let mut runs = [(0, 0, 0); MOST];
        let (mut found, mut a) = (0, 0);
        while a < cuts {
            let cut = &k.model(self.set, i).cut;
            let there = cut[a..cuts].iter().take_while(|c| c[2] == cut[a][2]).count();
            let sung = if there > 2 { (there + r.below(3) - 1).max(2) } else { there };
            runs[found] = (a, there, sung);
            found += 1;
            a += there;
        }
        let mut t = from;
        for &(a, there, sung) in &runs[..found] {
            for n in 0..sung {
                let [begins, ends, _] = k.model(self.set, i).cut[a + n.min(there - 1)];
                let rate = self.rate * r.range(0.975, 1.025);
                let loud = r.range(0.84, 1.06);
                let o = note(r, t, rate, loud);
                k.play(r, self.set, i, begins, ends - begins, o);
                t += (ends - begins) / rate;
            }
        }
        t - from
    }
}

/// Which half of a foot.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Heel,
    Toe,
}

/// What all parts of one step share.
#[derive(Clone, Copy)]
struct Sole {
    p: Step,
    /// Overall loudness.
    a: f64,
    pitch: f64,
    /// Speed compared with a normal walk.
    walk: f64,
    pan: f64,
}

impl Sole {
    /// Level and pitch wander a little from sound to sound. Soft or wet steps are duller.
    fn vary(&self, o: Opts, g: f64, r: &mut Rng) -> Opts {
        let force = self.p.force as f64 / 0.6;
        let wet = if o.hp > 0.0 || self.p.surface == Surface::Mud { 0.0 } else { self.p.wet as f64 };
        let top = (2000.0 + 14000.0 * force.min(1.0)) * (1.0 - wet * 0.45);
        let lp = if force >= 0.999 && wet == 0.0 { o.lp } else if o.lp > 0.0 { o.lp.min(top) } else { top };
        let pitch = if o.pitch == 1.0 { self.pitch * r.range(0.97, 1.03) } else { o.pitch };
        Opts { gain: self.a * g * r.range(0.88, 1.1), pitch, pan: self.pan, lp, ..o }
    }
}

/// The sets of the pack of the same name.
mod things {
    pub const SETS: [&str; 9] = ["knock", "plank", "sconc", "stone", "pot", "gear", "door", "hinge", "creak"];
    pub const KNOCK: usize = 0;
    pub const PLANK: usize = 1;
    pub const SCONC: usize = 2;
    pub const STONE: usize = 3;
    pub const POT: usize = 4;
    pub const GEAR: usize = 5;
    pub const DOOR: usize = 6;
    pub const HINGE: usize = 7;
    pub const CREAK: usize = 8;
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
const SPLASH: usize = 11;
const WADE: usize = 12;
const MUD: usize = 13;
const SUCK: usize = 14;
const STOMP: usize = 15;
