//! Puts every sound in its place and mixes them. [`Control`] lives in the game, [`Mixer`] on the audio
//! thread, and they only ever talk through lock-free queues.
use crate::rays::AIR;
use crate::route::{Hall, Paths, Route};
use crate::{
    bank::Bank,
    ears::{self, Ears, Tone, BANDS},
    dsp::{lerp, Drift, Lowpass, Pink, Rng, BLOCK, TAU},
    maker::Carriers,
    space::{Reverb, Space},
    voices::{CueKind, Event, Guest, Sound, Step, Voice, FIRST},
};
use rtrb::{Consumer, Producer, RingBuffer};
use std::{collections::VecDeque, fmt, sync::Arc};

/// Names a sound that is playing. Never reused, so an old one can do no harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SoundId(u64);

/// Where a sound comes from, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// None for sounds that are all around, such as rain and wind.
    pub at: Option<[f32; 3]>,
    /// 0..1. Half as much is a quarter of the power.
    pub volume: f32,
    /// How far the sound carries. At this distance it is clearly far away; at four times this it is silent.
    pub reach: f32,
    /// Size of the source. Inside it, the sound surrounds you.
    pub size: f32,
    /// How much stands between the source and the listener: 0 nothing, 1 a thick wall.
    pub blocked: f32,
    /// It goes past whatever the game does to all the rest, such as the water over a diver's ears, and has no echo:
    /// see [`Mixer::render_apart`].
    pub aside: bool,
}

impl Place {
    pub fn at(p: [f32; 3]) -> Self {
        Place { at: Some(p), volume: 0.8, reach: 25.0, size: 0.5, blocked: 0.0, aside: false }
    }
    pub fn everywhere() -> Self {
        Place { at: None, volume: 0.8, reach: 25.0, size: 0.0, blocked: 0.0, aside: false }
    }
    pub fn volume(self, volume: f32) -> Self {
        Place { volume, ..self }
    }
    pub fn reach(self, reach: f32) -> Self {
        Place { reach, ..self }
    }
    pub fn size(self, size: f32) -> Self {
        Place { size, ..self }
    }
    pub fn blocked(self, blocked: f32) -> Self {
        Place { blocked, ..self }
    }
    pub fn aside(self, aside: bool) -> Self {
        Place { aside, ..self }
    }
    fn tidy(self) -> Self {
        let u = |x: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        let ok = self.at.is_none_or(|p| p.iter().all(|x| x.is_finite()));
        Place {
            at: if ok { self.at } else { Some([0.0; 3]) },
            volume: if ok { u(self.volume) } else { 0.0 },
            reach: if self.reach.is_finite() { self.reach.max(0.1) } else { 25.0 },
            size: if self.size.is_finite() { self.size.max(0.0) } else { 0.0 },
            blocked: u(self.blocked),
            aside: self.aside,
        }
    }
}

/// The ears. `forward` and `up` need not be exact unit vectors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub at: [f32; 3],
    pub forward: [f32; 3],
    pub up: [f32; 3],
}
impl Default for Listener {
    /// At the origin, looking along -Z with +Y up, as in Bevy.
    fn default() -> Self {
        Listener { at: [0.0; 3], forward: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0] }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub sample_rate: u32,
    /// The same seed and the same calls give the same sound.
    pub seed: u32,
    /// Sounds worked on at once. The quietest beyond this wait silently for their turn.
    pub max_active: usize,
    /// So much work at once, counted by `Guest::costs`; the engine's own sounds count as 1 each. What is quiet and matters least waits first,
    /// and is faded, not cut.
    pub max_work: f32,
    /// Sounds that can exist at once.
    pub max_sounds: usize,
    pub space: Space,
    /// Quiet background air, 0..1, so that gaps are never dead silent.
    pub air: f32,
    pub hearing: Hearing,
}

/// What the player listens with. Worth a line in the settings menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hearing {
    /// Shapes each sound the way a head and ears do, so that ahead, behind, above and below differ.
    #[default]
    Headphones,
    /// Left and right only. With speakers, the player's own head does the rest.
    Speakers,
}
impl Default for Config {
    fn default() -> Self {
        Config { sample_rate: 48000, seed: 1, max_active: 24, max_work: f32::INFINITY, max_sounds: 256, space: Space::OpenAir, air: 0.35, hearing: Hearing::Headphones }
    }
}

/// Why a sound could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayError {
    /// The pack with this name has to be added first.
    NeedsPack(&'static str),
    /// `Config::max_sounds` are already playing.
    TooMany,
}
impl fmt::Display for PlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlayError::NeedsPack(p) => write!(f, "the sound pack \"{p}\" is not loaded"),
            PlayError::TooMany => write!(f, "too many sounds at once"),
        }
    }
}
impl std::error::Error for PlayError {}

/// Something a sound did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub id: SoundId,
    pub kind: CueKind,
    /// When it is heard, in seconds of sound since the start. Compare with [`Control::time`].
    pub at: f64,
}

struct Emitter {
    id: SoundId,
    sound: Sound,
    voice: Voice,
    place: Place,
    /// Removes itself when it has finished.
    once: bool,
    leaving: bool,
    fresh: bool,
    /// Silent, and nothing told of that is to come.
    idle: bool,
    awake: bool,
    now: Aim,
    aim: Aim,
    tone: [Lowpass; 2],
    ears: Ears,
    past: [[f32; EAR]; 2],
    /// The real ways it takes, once the game has said so.
    route: Option<Box<Route>>,
    /// How much of it goes aside, 0 to 1: it glides over.
    beside: f64,
}

/// Longest delay between the ears, in samples (0.8 ms at 192 kHz), with room to read in between them.
const EAR: usize = 160;

/// Everything about how one sound reaches the ears, ready to glide from block to block.
#[derive(Clone, Copy, Default)]
struct Aim {
    gain: f64,
    left: f64,
    right: f64,
    cut: f64,
    narrow: f64,
    send: f64,
    enters: f64,
    volume: f64,
    /// Seconds; above zero the left ear hears it later.
    lag: f64,
    tones: [Tone; 2],
}

enum Command {
    Play(Box<Emitter>),
    Set(SoundId, Sound),
    Move(SoundId, Place),
    /// Its memory, the first time, and the ways it takes.
    Paths(SoundId, Option<Box<Route>>, Box<Paths>),
    Room(Option<crate::rays::Room>),
    Step(SoundId, Step, f64),
    Pop(SoundId, f64),
    Wave(SoundId, f64, f64),
    Call(SoundId),
    Stop(SoundId),
    Listen(Listener),
    Hearing(Hearing),
    Space(Box<Reverb>),
    Master(f64),
    Pause(bool),
}

enum Report {
    Cue(Cue),
    Gone(Box<Emitter>),
    /// Only carried back so that the game frees it.
    #[allow(dead_code)]
    OldSpace(Box<Reverb>),
    #[allow(dead_code)]
    Old(Option<Box<Route>>, Option<Box<Paths>>),
    Time(f64),
}

/// The game's side. Call [`update`](Control::update) once a frame.
pub struct Control {
    cfg: Config,
    pub bank: Bank,
    carriers: Arc<Carriers>,
    out: Producer<Command>,
    back: Consumer<Report>,
    waiting: VecDeque<Command>,
    live: Vec<SoundId>,
    moved: Vec<(SoundId, Place)>,
    routed: Vec<SoundId>,
    listener: Option<Listener>,
    cues: Vec<Cue>,
    next: u64,
    space: Space,
    time: f64,
}

/// Makes a connected pair. Takes a moment (about a tenth of a second), so do it while loading.
pub fn engine(cfg: Config, bank: Bank) -> (Control, Mixer) {
    let cfg = Config { sample_rate: cfg.sample_rate.clamp(22050, 192_000), max_sounds: cfg.max_sounds.clamp(1, 4096), max_active: cfg.max_active.max(1), max_work: if cfg.max_work.is_nan() { f32::INFINITY } else { cfg.max_work.max(0.0) }, air: if cfg.air.is_finite() { cfg.air.clamp(0.0, 1.0) } else { 0.0 }, ..cfg };
    let sr = cfg.sample_rate as f64;
    let (out, inbox) = RingBuffer::new(1024);
    let (report, back) = RingBuffer::new(1024);
    let mut ar = Rng::new(cfg.seed.wrapping_add(7));
    let breath = Drift::new(&mut ar, sr, 5.0);
    let mut spaces = Vec::with_capacity(4);
    spaces.push(Room { reverb: Box::new(Reverb::new(cfg.space, sr)), level: 1.0, left: f64::INFINITY });
    let mixer = Mixer {
        sr,
        cfg,
        inbox,
        report,
        emitters: Vec::with_capacity(cfg.max_sounds),
        order: Vec::with_capacity(cfg.max_sounds),
        listener: Listener::default(),
        spaces,
        hall: Hall::new(sr),
        master: 0.8,
        master_aim: 0.8,
        paused: false,
        limit: 1.0,
        power: 0.0,
        blocks: 0,
        air: [Pink::default(), Pink::default()],
        air_tone: [Lowpass::default(), Lowpass::default()],
        air_gain: 0.0,
        ar,
        breath,
        ready: [[0.0; BLOCK]; 2],
        apart: [[0.0; BLOCK]; 2],
        pos: BLOCK,
    };
    let control = Control {
        cfg,
        bank,
        carriers: Carriers::new(sr),
        out,
        back,
        waiting: VecDeque::new(),
        live: Vec::new(),
        moved: Vec::new(),
        routed: Vec::new(),
        listener: None,
        cues: Vec::new(),
        next: 1,
        space: cfg.space,
        time: 0.0,
    };
    (control, mixer)
}

impl Control {
    fn send(&mut self, c: Command) {
        if self.waiting.is_empty() {
            if let Err(rtrb::PushError::Full(c)) = self.out.push(c) {
                self.waiting.push_back(c);
            }
        } else {
            self.waiting.push_back(c);
        }
    }

    /// Takes in a sound that is made elsewhere. It goes on until it is stopped, and falls silent and begins anew by itself in
    /// between. Its memory is freed on the game's side.
    pub fn guest(&mut self, guest: Box<dyn Guest>, place: Place) -> Result<SoundId, PlayError> {
        self.begin(Sound::Guest, place, false, None, Some(guest))
    }

    fn start(&mut self, sound: Sound, place: Place, once: bool, first: Option<(Step, f64)>) -> Result<SoundId, PlayError> {
        self.begin(sound, place, once, first, None)
    }

    fn begin(&mut self, sound: Sound, place: Place, once: bool, first: Option<(Step, f64)>, guest: Option<Box<dyn Guest>>) -> Result<SoundId, PlayError> {
        if self.live.len() >= self.cfg.max_sounds {
            return Err(PlayError::TooMany);
        }
        let sound = sound.tidy();
        let id = SoundId(self.next);
        let seed = self.cfg.seed.wrapping_mul(31).wrapping_add((self.next as u32).wrapping_mul(7919)).wrapping_add(1);
        let mut voice = Voice::new(&sound, &self.bank, &self.carriers, seed).ok_or(PlayError::NeedsPack(sound.pack()))?;
        if let Some((s, lead)) = first {
            voice.foot(s, lead, false);
        }
        if let Sound::Event(e) = sound {
            voice.happen(e);
        }
        if let Some(guest) = guest {
            voice.hosts(guest);
        }
        self.next += 1;
        self.live.push(id);
        let e = Emitter { id, sound, voice, place: place.tidy(), once, leaving: false, fresh: true, idle: false, awake: false, now: Aim::default(), aim: Aim::default(), tone: Default::default(), ears: Ears::default(), past: [[0.0; EAR]; 2], route: None, beside: 0.0 };
        self.send(Command::Play(Box::new(e)));
        Ok(id)
    }

    /// Starts a sound that goes on until it is stopped.
    pub fn play(&mut self, sound: Sound, place: Place) -> Result<SoundId, PlayError> {
        self.start(sound, place, matches!(sound, Sound::Event(_)), None)
    }

    /// Something happens there, once: a splash, a drip. It ends by itself.
    pub fn happen(&mut self, place: Place, event: Event) -> Result<SoundId, PlayError> {
        self.start(Sound::Event(event), place, true, None)
    }

    /// A single footstep that belongs to nobody in particular. For someone who keeps walking, start a
    /// [`Sound::Feet`] and use [`step`](Control::step): left and right then differ, and no step repeats.
    pub fn step_at(&mut self, place: Place, step: Step) -> Result<SoundId, PlayError> {
        self.start(Sound::Feet, place, true, Some((step.tidy(), LEAD)))
    }

    /// The foot of a [`Sound::Feet`] or [`Sound::Walker`] lands now.
    pub fn step(&mut self, id: SoundId, step: Step) {
        self.step_in(id, step, LEAD);
    }

    /// The foot lands `lead` seconds from now. Knowing 0.1 s ahead keeps all of the scrape before the heel.
    pub fn step_in(&mut self, id: SoundId, step: Step, lead: f64) {
        // a step that cannot be heard on time is better not heard at all
        if self.waiting.is_empty() && lead.is_finite() {
            let _ = self.out.push(Command::Step(id, step.tidy(), lead.clamp(0.0, 2.0)));
        }
    }

    /// A log pops in a [`Sound::Fire`]. `loudness` is 0..1.
    pub fn pop(&mut self, id: SoundId, loudness: f32) {
        if self.waiting.is_empty() && loudness.is_finite() {
            let _ = self.out.push(Command::Pop(id, loudness.clamp(0.0, 1.0) as f64));
        }
    }

    /// A wave of a [`Sound::Sea`] is loudest in `due` seconds. Three or four seconds of warning let it swell in full.
    /// `size` is 0..1. With `period` at 0 these are the only waves there are.
    pub fn wave(&mut self, id: SoundId, due: f64, size: f32) {
        if self.waiting.is_empty() && due.is_finite() && size.is_finite() {
            let _ = self.out.push(Command::Wave(id, due.clamp(0.0, 30.0), size.clamp(0.0, 1.0) as f64));
        }
    }

    /// A bird, an owl or a gull calls now.
    pub fn call(&mut self, id: SoundId) {
        if self.waiting.is_empty() {
            let _ = self.out.push(Command::Call(id));
        }
    }

    /// Changes how a sound behaves. It glides there. A different kind of sound is ignored.
    pub fn set(&mut self, id: SoundId, sound: Sound) {
        if self.is_playing(id) {
            self.send(Command::Set(id, sound.tidy()));
        }
    }

    /// Moves a sound or changes its volume. Only the last call in a frame counts.
    pub fn place(&mut self, id: SoundId, place: Place) {
        if !self.is_playing(id) {
            return;
        }
        match self.moved.iter_mut().find(|m| m.0 == id) {
            Some(m) => m.1 = place.tidy(),
            None => self.moved.push((id, place.tidy())),
        }
    }

    /// The ways this sound really takes to the ear, as a [`Tracer`](crate::rays::Tracer) found them: from then on it is as late,
    /// as dull and as full of echoes as they say, and its `blocked` counts no more. As often as you like.
    pub fn paths(&mut self, id: SoundId, paths: Paths) {
        if !self.live.contains(&id) {
            return;
        }
        self.routed.retain(|r| self.live.contains(r));
        let route = (!self.routed.contains(&id)).then(|| Box::new(Route::new(self.cfg.sample_rate as f64)));
        if route.is_some() {
            self.routed.push(id);
        }
        self.send(Command::Paths(id, route, Box::new(paths)));
    }

    /// What the place around the listener does, as a [`Tracer`](crate::rays::Tracer) found it. It takes over from the
    /// ready-made [`Space`]; None gives that back. As often as you like.
    pub fn room(&mut self, room: Option<crate::rays::Room>) {
        let ok = room.is_none_or(|r| r.decay.iter().chain(&r.level).chain([&r.path, &r.open]).all(|x| x.is_finite()));
        if ok {
            self.send(Command::Room(room));
        }
    }

    /// Where the ears are, and which way they point. As often as you like.
    pub fn listener(&mut self, l: Listener) {
        if [l.at, l.forward, l.up].iter().flatten().all(|x| x.is_finite()) {
            self.listener = Some(l);
        }
    }

    /// Switches between headphones and speakers.
    pub fn hearing(&mut self, h: Hearing) {
        if h != self.cfg.hearing {
            self.cfg.hearing = h;
            self.send(Command::Hearing(h));
        }
    }

    /// Fades a sound out and forgets it.
    pub fn stop(&mut self, id: SoundId) {
        if self.is_playing(id) {
            self.send(Command::Stop(id));
        }
    }

    /// Changes the surroundings. The old echo rings out while the new one takes over.
    pub fn space(&mut self, space: Space) {
        if space != self.space {
            self.space = space;
            self.send(Command::Space(Box::new(Reverb::new(space, self.cfg.sample_rate as f64))));
        }
    }

    pub fn volume(&mut self, v: f32) {
        if v.is_finite() {
            self.send(Command::Master(v.clamp(0.0, 1.0) as f64));
        }
    }

    /// Fades out and freezes every sound, or carries on from the same moment.
    pub fn pause(&mut self, on: bool) {
        self.send(Command::Pause(on));
    }

    pub fn is_playing(&self, id: SoundId) -> bool {
        self.live.contains(&id)
    }

    /// Seconds of sound made so far.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Sends what changed to the audio thread and collects what the sounds did.
    pub fn update(&mut self) -> std::vec::Drain<'_, Cue> {
        while let Ok(r) = self.back.pop() {
            match r {
                Report::Cue(c) => {
                    if self.cues.len() < 4096 {
                        self.cues.push(c)
                    }
                }
                Report::Gone(e) => self.live.retain(|&id| id != e.id),
                Report::OldSpace(_) | Report::Old(..) => {}
                Report::Time(t) => self.time = t,
            }
        }
        while let Some(c) = self.waiting.pop_front() {
            if let Err(rtrb::PushError::Full(c)) = self.out.push(c) {
                self.waiting.push_front(c);
                break;
            }
        }
        if self.waiting.is_empty() {
            if let Some(l) = self.listener.take() {
                if self.out.push(Command::Listen(l)).is_err() {
                    self.listener = Some(l);
                }
            }
            while let Some(&(id, p)) = self.moved.last() {
                if self.live.contains(&id) && self.out.push(Command::Move(id, p)).is_err() {
                    break;
                }
                self.moved.pop();
            }
        }
        self.cues.drain(..)
    }
}

/// How long a footstep takes to land after it is asked for.
const LEAD: f64 = 0.012;

/// Average level above which everything is turned down, about as loud as a storm overhead.
const LOUD: f64 = 0.25;

struct Room {
    reverb: Box<Reverb>,
    /// Share of the sound that enters this space.
    level: f64,
    /// Seconds until it may be let go.
    left: f64,
}

/// The audio thread's side. After it is made it never locks, waits, or asks the system for memory.
pub struct Mixer {
    sr: f64,
    cfg: Config,
    inbox: Consumer<Command>,
    report: Producer<Report>,
    #[allow(clippy::vec_box)] // boxes are handed back to the game whole, without freeing anything here
    emitters: Vec<Box<Emitter>>,
    order: Vec<(f64, u32)>,
    listener: Listener,
    /// The last one is where we are now.
    spaces: Vec<Room>,
    hall: Hall,
    master: f64,
    master_aim: f64,
    paused: bool,
    limit: f64,
    /// Recent loudness, as power.
    power: f64,
    blocks: u64,
    air: [Pink; 2],
    air_tone: [Lowpass; 2],
    air_gain: f64,
    ar: Rng,
    breath: Drift,
    ready: [[f32; BLOCK]; 2],
    /// What goes past all that the game does to the rest.
    apart: [[f32; BLOCK]; 2],
    pos: usize,
}

fn unit(v: [f32; 3]) -> Option<[f64; 3]> {
    let v = v.map(f64::from);
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (n > 1e-9).then(|| v.map(|x| x / n))
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// What so many times its reach leaves of a sound.
fn fades(d: f64) -> f64 {
    1.0 / (1.0 + 3.2 * d * d + d) * (4.0 - d).clamp(0.0, 1.0)
}

/// How an echo from there is shared between left and right. A single short echo needs no more than that.
fn sides(l: &Listener, from: [f32; 3]) -> [f64; 2] {
    let front = unit(l.forward).unwrap_or([0.0, 0.0, -1.0]);
    let right = unit(cross(front, l.up.map(f64::from)).map(|x| x as f32)).unwrap_or([1.0, 0.0, 0.0]);
    let x = dot(from.map(f64::from), right).clamp(-1.0, 1.0);
    let wide = (x * 0.8 + 1.0) * TAU / 8.0;
    [wide.cos() * 1.414, wide.sin() * 1.414]
}

impl Aim {
    fn new(p: &Place, trim: f64, l: &Listener, hearing: Hearing, route: Option<&Route>) -> Self {
        // known ways say themselves what stands in between
        let blocked = if route.is_some() { 0.0 } else { p.blocked as f64 };
        let volume = (p.volume as f64).powi(2) * trim * lerp(1.0, 0.3, blocked);
        let (mut d, mut pan, mut behind) = (0.2, 0.0, 0.0);
        let (mut lag, mut tones) = (0.0, [[0.0; BANDS]; 2]);
        if let Some(at) = p.at {
            let v = match route {
                // it seems to come from where it bent last
                Some(r) => r.paths.direct.from.map(|x| x * (r.paths.direct.delay * AIR).max(0.05)),
                None => std::array::from_fn(|i| at[i] - l.at[i]),
            };
            let m = v.iter().map(|&x| x as f64 * x as f64).sum::<f64>().sqrt();
            d = m / p.reach as f64;
            let front = unit(l.forward).unwrap_or([0.0, 0.0, -1.0]);
            let right = unit(cross(front, l.up.map(f64::from)).map(|x| x as f32)).unwrap_or([1.0, 0.0, 0.0]);
            if let Some(v) = unit(v) {
                // close to something big, the sound is all around
                let sharp = m * m / (m * m + (p.size as f64 + 0.15).powi(2));
                pan = dot(v, right) * sharp;
                if hearing == Hearing::Headphones {
                    let (x, y, z) = (dot(v, right), dot(v, front), dot(v, cross(right, front)));
                    lag = ears::lag(x) * sharp;
                    tones = [-x, x].map(|x| {
                        let mut t = ears::tone([x, y, z]);
                        // within arm's reach, the nearer ear gets far more of it
                        t[0] += x * 7.0 * (1.0 - m).max(0.0);
                        t.map(|g| (g * sharp).clamp(-30.0, 18.0))
                    });
                } else {
                    behind = (-dot(v, front)).max(0.0) * sharp;
                }
            }
        }
        let near = fades(d);
        let wide = (pan * 0.9 + 1.0) * TAU / 8.0;
        let [left, right] = match hearing {
            Hearing::Headphones => [0, 1].map(|e: usize| 10f64.powf(tones[e][0] / 20.0)),
            Hearing::Speakers => [wide.cos() * 1.414, wide.sin() * 1.414],
        };
        let far = d.min(1.4);
        let (keeps, dull) = route.map_or((1.0, f64::INFINITY), Route::keeps);
        Aim {
            gain: volume * near * keeps,
            volume,
            left,
            right,
            cut: (17000.0 * 0.11f64.powf(far) * (1.0 - 0.45 * behind) * 0.04f64.powf(blocked)).min(dull),
            narrow: (far * 0.7 + pan.abs() * 0.3).min(1.0),
            send: 0.35 + far * 1.5,
            // how much of it gets into the place where the ear is
            enters: if p.at.is_some() { volume * keeps } else { 0.0 },
            lag,
            tones,
        }
    }
    fn glide(&mut self, to: &Aim, k: f64) {
        let g = |a: &mut f64, b: f64| *a += (b - *a) * k;
        g(&mut self.gain, to.gain);
        g(&mut self.left, to.left);
        g(&mut self.right, to.right);
        g(&mut self.cut, to.cut);
        g(&mut self.narrow, to.narrow);
        g(&mut self.send, to.send);
        g(&mut self.enters, to.enters);
        g(&mut self.lag, to.lag);
        for (a, b) in self.tones.iter_mut().flatten().zip(to.tones.iter().flatten()) {
            g(a, *b);
        }
    }
}

impl Emitter {
    /// Silent, and the last of its echoes is out as well.
    fn done(&self, sr: f64) -> bool {
        self.voice.quiet() && self.route.as_ref().is_none_or(|r| r.still as f64 * BLOCK as f64 > (r.longest() + 0.1) * sr)
    }

    /// Renders one block into the mix. `quiet` fades it out.
    fn render(&mut self, sr: f64, k: f64, quiet: bool, mix: &mut [[f32; BLOCK]; 2], send: &mut [f32; BLOCK], hall: &mut [f32; BLOCK], ears: (&Listener, Hearing, f32), cue: &mut dyn FnMut(CueKind, f64)) {
        let mut wet = [[0f32; BLOCK]; 2];
        let [a, b] = &mut wet;
        // the tone filter takes away 12 dB per octave, so three octaves above it nothing much is left
        self.voice.render(&self.sound, self.now.cut.max(self.aim.cut) * 8.0, a, b, cue);
        if let Some(route) = &mut self.route {
            let (l, hearing, _) = ears;
            let (volume, reach) = (self.aim.volume, self.place.reach);
            let still = self.voice.quiet();
            route.still = if still { route.still.saturating_add(1) } else { 0 };
            for (h, (x, y)) in hall.iter_mut().zip(a.iter().zip(b.iter())) {
                *h += (x + y) * 0.5 * self.now.enters as f32;
            }
            let loud = |far: f32, from: [f32; 3]| {
                let sides = sides(l, from);
                let _ = hearing;
                let near = fades(far as f64 / reach as f64);
                sides.map(|s| s * volume * near)
            };
            route.run(sr, k, a, b, quiet, loud, mix);
        }
        // Nobody said how it gets here. Close by it is in the same room; from further off it is one more thing outside, and
        // what of that comes in does not ring as if it were made in here.
        let far = self.place.at.map(|at| (0..3).map(|i| (at[i] - ears.0.at[i]).powi(2)).sum::<f32>().sqrt());
        let plain = far.filter(|_| self.route.is_none()).map_or(0.0, |d| 1.0 / (1.0 + (d / (2.0 * ears.2.max(1.0))).powi(4)) as f64);
        let was = self.now;
        self.now.glide(&if quiet { Aim { gain: 0.0, ..self.aim } } else { self.aim }, k);
        let now = self.now;
        let mut line = [[0f32; EAR + BLOCK]; 2];
        for ear in 0..2 {
            self.tone[ear].set(now.cut, 0.6, sr);
            line[ear][..EAR].copy_from_slice(&self.past[ear]);
        }
        let ramp = |a: f64, b: f64, i: usize| a + (b - a) * i as f64 / BLOCK as f64;
        let mut both = [[0.0; 2]; BLOCK];
        for (i, x) in both.iter_mut().enumerate() {
            let (l, r) = (a[i] as f64, b[i] as f64);
            let (m, w, g) = ((l + r) * 0.5, now.narrow, ramp(was.gain, now.gain, i));
            *x = [self.tone[0].run(lerp(l, m, w)) * g, self.tone[1].run(lerp(r, m, w)) * g];
            // echoes come from all around, so they get the sound before the ears shape it
            send[i] += ((x[0] + x[1]) * 0.5 * now.send) as f32;
            hall[i] += ((x[0] + x[1]) * 0.5 * plain) as f32;
        }
        self.ears.run(&now.tones, sr, &mut both);
        for (i, x) in both.iter().enumerate() {
            line[0][EAR + i] = x[0] as f32;
            line[1][EAR + i] = x[1] as f32;
        }
        for (ear, sign, from, to) in [(0, 1.0, was.left, now.left), (1, -1.0, was.right, now.right)] {
            for i in 0..BLOCK {
                // a curve through four samples keeps the high tones when the delay falls between two of them
                let d = 1.0 + (ramp(was.lag, now.lag, i) * sign * sr).clamp(0.0, (EAR - 4) as f64);
                let (j, f) = (d as usize, d.fract());
                let [e, a, b, c] = std::array::from_fn(|n| line[ear][EAR + i + 1 - j - n] as f64);
                let v = a + 0.5 * f * (b - e + f * (2.0 * e - 5.0 * a + 4.0 * b - c + f * (3.0 * (a - b) + c - e)));
                mix[ear][i] += (v * ramp(from, to, i)) as f32;
            }
            self.past[ear].copy_from_slice(&line[ear][BLOCK..]);
        }
    }
}

impl Mixer {
    pub fn sample_rate(&self) -> u32 {
        self.cfg.sample_rate
    }

    fn find(&mut self, id: SoundId) -> Option<&mut Emitter> {
        self.emitters.iter_mut().find(|e| e.id == id).map(|e| &mut **e)
    }

    fn obey(&mut self) {
        // always leave room to hand something back, because freeing memory here could stall the sound
        while self.report.slots() > 1 {
            let Ok(c) = self.inbox.pop() else { break };
            match c {
                Command::Play(e) => {
                    if self.emitters.len() < self.cfg.max_sounds {
                        self.emitters.push(e);
                    } else {
                        let _ = self.report.push(Report::Gone(e));
                    }
                }
                Command::Set(id, s) => {
                    if let Some(e) = self.find(id) {
                        if std::mem::discriminant(&s) == std::mem::discriminant(&e.sound) {
                            e.sound = s;
                        }
                    }
                }
                Command::Move(id, p) => {
                    if let Some(e) = self.find(id) {
                        e.place = p;
                    }
                }
                Command::Paths(id, route, paths) => {
                    let mut spare = route;
                    if let Some(e) = self.find(id) {
                        if e.route.is_none() {
                            e.route = spare.take();
                        }
                        if let Some(r) = &mut e.route {
                            r.take(*paths);
                        }
                    }
                    let _ = self.report.push(Report::Old(spare, Some(paths)));
                }
                Command::Room(r) => {
                    self.hall.on_aim = r.is_some() as u8 as f64;
                    if let Some(r) = r {
                        self.hall.room = r;
                    }
                }
                Command::Step(id, s, lead) => {
                    if let Some(e) = self.find(id) {
                        e.voice.foot(s, lead, false);
                    }
                }
                Command::Pop(id, a) => {
                    if let Some(e) = self.find(id) {
                        if e.awake {
                            e.voice.pop(0.0, a);
                        }
                    }
                }
                Command::Call(id) => {
                    if let Some(e) = self.find(id) {
                        if e.awake || e.fresh {
                            e.voice.call();
                        }
                    }
                }
                Command::Wave(id, due, size) => {
                    if let Some(e) = self.find(id) {
                        // one that nobody hears must not save its waves up for later
                        if e.awake || e.fresh {
                            let Emitter { voice, sound, .. } = e;
                            voice.wave(sound, due, size);
                        }
                    }
                }
                Command::Stop(id) => {
                    if let Some(e) = self.find(id) {
                        e.leaving = true;
                    }
                }
                Command::Listen(l) => self.listener = l,
                Command::Hearing(h) => self.cfg.hearing = h,
                Command::Space(r) => {
                    if self.spaces.len() == self.spaces.capacity() {
                        let old = self.spaces.remove(0);
                        let _ = self.report.push(Report::OldSpace(old.reverb));
                    }
                    if let Some(s) = self.spaces.last_mut() {
                        s.left = s.reverb.tail;
                    }
                    self.spaces.push(Room { reverb: r, level: 0.0, left: f64::INFINITY });
                }
                Command::Master(v) => self.master_aim = v,
                Command::Pause(p) => self.paused = p,
            }
        }
    }

    fn block(&mut self) {
        self.obey();
        let dt = BLOCK as f64 / self.sr;
        let k = 1.0 - (-dt / 0.045).exp(); // changes glide over about a twentieth of a second
        self.ready = [[0.0; BLOCK]; 2];
        self.apart = [[0.0; BLOCK]; 2];
        self.pos = 0;
        let goal = if self.paused { 0.0 } else { self.master_aim };
        let m0 = self.master;
        self.master += (goal - m0) * k;
        if self.paused && self.master < 1e-4 {
            self.master = 0.0;
            return;
        }

        // the loudest sounds get the work, and first of all what matters most; one that is already heard keeps its place a little longer
        self.order.clear();
        for (i, e) in self.emitters.iter_mut().enumerate() {
            e.aim = Aim::new(&e.place, e.sound.trim(), &self.listener, self.cfg.hearing, e.route.as_deref());
            // asked once a block: a guest may be told of a blow at any moment, and one between two answers would be lost
            e.idle = e.done(self.sr) && matches!(e.sound, Sound::Feet | Sound::Guest);
            if e.aim.gain > 1e-5 && !e.leaving && !e.idle {
                let matters = e.voice.worth().1;
                let score = e.aim.gain * matters as f64 * if e.awake { 1.4 } else { 1.0 };
                self.order.push((score + if matters >= FIRST { 1e9 } else { 0.0 }, i as u32));
            }
        }
        let max = self.cfg.max_active;
        if self.order.len() > max {
            self.order.select_nth_unstable_by(max - 1, |a, b| b.0.total_cmp(&a.0));
            self.order.truncate(max);
        }
        if self.cfg.max_work.is_finite() {
            let emitters = &self.emitters;
            let work: f32 = self.order.iter().map(|&(_, i)| emitters[i as usize].voice.worth().0).sum();
            if work > self.cfg.max_work {
                self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
                // The first is always heard, however much it costs; a small one may still fit in where a large one did not.
                let (mut left, mut first) = (self.cfg.max_work, true);
                self.order.retain(|&(_, i)| {
                    let costs = emitters[i as usize].voice.worth().0;
                    let stays = std::mem::take(&mut first) || costs <= left;
                    left -= if stays { costs } else { 0.0 };
                    stays
                });
            }
        }
        let mut heard = std::mem::take(&mut self.order);
        for e in &mut self.emitters {
            e.aim.send = e.aim.send.min(3.0);
            e.awake = false;
        }
        for &(_, i) in &heard {
            self.emitters[i as usize].awake = true;
        }
        heard.clear();
        self.order = heard;

        let now = self.blocks as f64 * dt;
        let (mut send, mut hall) = ([0f32; BLOCK], [0f32; BLOCK]);
        for e in &mut self.emitters {
            let aside = (e.place.aside || e.route.as_ref().is_some_and(|r| r.paths.aside)) as u8 as f64;
            let was = if e.fresh || (aside - e.beside).abs() < 1e-3 { aside } else { e.beside };
            e.beside = was + (aside - was) * k;
            if e.fresh {
                e.now = e.aim; // a new sound starts where it is, not gliding in from somewhere else
                if !e.awake {
                    e.now.gain = 0.0;
                }
                e.fresh = false;
            }
            if e.idle {
                e.now.gain = 0.0;
                e.fresh = true; // so that the next step starts at full strength
                continue;
            }
            if !e.awake && e.now.gain < 1e-5 {
                if e.sound == Sound::Feet {
                    e.voice.silence(); // steps nobody could hear must not be heard later
                }
                e.voice.skipped();
                e.now = Aim { gain: 0.0, ..e.aim };
                continue;
            }
            let (id, report) = (e.id, &mut self.report);
            let mut cue = |kind, delay| {
                if report.slots() > 64 {
                    let _ = report.push(Report::Cue(Cue { id, kind, at: now + delay }));
                }
            };
            let ears = (&self.listener, self.cfg.hearing, self.hall.room.path);
            if was == 0.0 && e.beside == 0.0 {
                e.render(self.sr, k, !e.awake, &mut self.ready, &mut send, &mut hall, ears, &mut cue);
                continue;
            }
            let (mut both, mut echoes) = ([[0f32; BLOCK]; 2], [[0f32; BLOCK]; 2]);
            let [a, b] = &mut echoes;
            e.render(self.sr, k, !e.awake, &mut both, a, b, ears, &mut cue);
            for i in 0..BLOCK {
                let much = lerp(was, e.beside, i as f64 / BLOCK as f64) as f32;
                for ear in 0..2 {
                    self.ready[ear][i] += both[ear][i] * (1.0 - much);
                    self.apart[ear][i] += both[ear][i] * much;
                }
                send[i] += echoes[0][i] * (1.0 - much);
                hall[i] += echoes[1][i] * (1.0 - much);
            }
        }

        // where we are takes over from where we were
        let last = self.spaces.len() - 1;
        let ready_made = 1.0 - self.hall.on;
        {
            let [l, r] = &mut self.ready;
            self.hall.render(k, &hall, l, r);
        }
        for (i, s) in self.spaces.iter_mut().enumerate() {
            let aim = if i == last { s.reverb.wet } else { 0.0 };
            let from = s.level * if self.blocks == 0 { s.reverb.wet } else { 1.0 };
            s.level = if self.blocks == 0 { aim } else { from + (aim - from) * k };
            let input = std::array::from_fn(|j| send[j] * (lerp(from, s.level, j as f64 / BLOCK as f64) * ready_made) as f32);
            let [l, r] = &mut self.ready;
            s.reverb.render(&input, l, r);
            s.left -= dt;
        }

        // quiet air, so gaps are never dead silent
        let on = if self.emitters.is_empty() { 0.0 } else { (self.cfg.air as f64).powi(2) * 0.11 };
        self.air_gain += (on - self.air_gain) * 0.01;
        if self.air_gain > 1e-6 {
            let w = self.air_gain * (0.7 + 0.6 * self.breath.step(&mut self.ar, 1.0));
            let cut = self.spaces[last].reverb.air;
            for ear in 0..2 {
                self.air_tone[ear].set(cut * [1.0, 1.06][ear], 0.5, self.sr);
                for x in &mut self.ready[ear] {
                    *x += (self.air_tone[ear].run(self.air[ear].next(&mut self.ar)) * w) as f32;
                }
            }
        }

        // When it stays too loud, turn everything down together. Brief peaks, such as a log popping, are left
        // to the soft rounding below, because dipping the whole mix for each one would be heard.
        let power = self.ready.iter().flatten().zip(self.apart.iter().flatten()).map(|(&x, &y)| ((x + y) * (x + y)) as f64).sum::<f64>() / (2 * BLOCK) as f64 * self.master.max(m0).powi(2);
        self.power += (power.min(1e6) - self.power) * (1.0 - (-dt / 0.06).exp());
        let l0 = self.limit;
        let want = (LOUD / self.power.sqrt().max(1e-9)).min(1.0);
        self.limit = if want < l0 { want } else { l0 + (want - l0) * (1.0 - (-dt / 0.4).exp()) };
        if !self.power.is_finite() {
            self.power = 0.0;
        }
        for ear in self.ready.iter_mut().chain(&mut self.apart) {
            for (i, x) in ear.iter_mut().enumerate() {
                let u = i as f64 / BLOCK as f64;
                let y = *x as f64 * lerp(m0, self.master, u) * lerp(l0, self.limit, u);
                let a = y.abs();
                *x = if a.is_nan() { 0.0 } else if a < 0.6 { y } else { y.signum() * (0.6 + 0.39 * ((a - 0.6) / 0.39).tanh()) } as f32;
            }
        }
        self.blocks += 1;
        self.tidy();
        if self.blocks.is_multiple_of(4) && self.report.slots() > 64 {
            let _ = self.report.push(Report::Time(self.blocks as f64 * dt));
        }
    }

    /// Hands finished things back to the game, which frees them.
    fn tidy(&mut self) {
        for i in (0..self.emitters.len()).rev() {
            if self.report.slots() < 2 {
                return;
            }
            let e = &self.emitters[i];
            if (e.leaving && e.now.gain < 1e-5) || (e.once && (e.done(self.sr) || !e.awake && e.now.gain < 1e-5)) {
                let e = self.emitters.swap_remove(i);
                let _ = self.report.push(Report::Gone(e));
            }
        }
        if self.spaces.len() > 1 && self.spaces[0].left <= 0.0 && self.report.slots() > 1 {
            let old = self.spaces.remove(0);
            let _ = self.report.push(Report::OldSpace(old.reverb));
        }
    }

    /// Fills a buffer of left, right, left, right... of any length. Call it from the audio callback.
    pub fn render(&mut self, out: &mut [f32]) {
        for f in out.chunks_mut(2) {
            let [l, r, x, y] = self.next();
            f[0] = l + x;
            if let Some(right) = f.get_mut(1) {
                *right = r + y;
            }
        }
    }

    /// The same, but what is to go past the rest, by [`Place::aside`] or [`Paths::beneath`], in a buffer of its own. Both are as long.
    pub fn render_apart(&mut self, out: &mut [f32], aside: &mut [f32]) {
        for (f, g) in out.chunks_exact_mut(2).zip(aside.chunks_exact_mut(2)) {
            let [l, r, x, y] = self.next();
            f.copy_from_slice(&[l, r]);
            g.copy_from_slice(&[x, y]);
        }
    }

    fn next(&mut self) -> [f32; 4] {
        if self.pos >= BLOCK {
            self.block();
        }
        let i = self.pos;
        self.pos += 1;
        [self.ready[0][i], self.ready[1][i], self.apart[0][i], self.apart[1][i]]
    }

    /// Sounds being worked on, and sounds that exist.
    pub fn load(&self) -> (usize, usize) {
        (self.emitters.iter().filter(|e| e.awake).count(), self.emitters.len())
    }
}
