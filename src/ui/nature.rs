//! Rain, wind, fire and footsteps from the owner's own sound engine (`vendor/nature-sound`), inside the sound we have:
//! its mixer is one node of `synth.rs`'s graph, so there is one stream to the card, and the volume, the hush and the limit
//! hold for it too. The fire and the waterfall are its as well, by way of `vendor/wild-sound`: each is a node that plays into
//! the place ours has. Every sound has a switch of its own, `nature_rain` and so on; without it, ours is heard as before.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::{Acquire, Relaxed, Release}};

use nature_sound::{Bank, Config, Control, Listener, Mixer, Motion, Place, Rain, RainOn, Sound, SoundId, Space, Step, Surface, Wind, engine, packs};
use web_audio_api::context::BaseAudioContext;
use web_audio_api::node::{AudioNode, GainNode};
use web_audio_api::worklet::{AudioParamValues, AudioWorkletGlobalScope, AudioWorkletNode, AudioWorkletNodeOptions, AudioWorkletProcessor};

use super::synth::Air;
use crate::switches::Switches;

/// How much louder than it gives them its sounds go into ours. Its volumes end at 1; so `sound.rain 2` has room above.
const LOUDER: f32 = 4.0;

/// Which sounds are the engine's; the others are ours.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Takes {
    pub rain: bool,
    pub roof: bool,
    pub wind: bool,
    pub fire: bool,
    pub steps: bool,
    pub fall: bool,
    pub brook: bool,
    pub sea: bool,
}

impl Takes {
    pub fn asked(switches: &Switches) -> Self {
        Self {
            rain: switches.on("nature_rain"),
            roof: switches.on("nature_roof"),
            wind: switches.on("nature_wind"),
            fire: switches.on("nature_fire"),
            steps: switches.on("nature_steps"),
            fall: switches.on("nature_fall"),
            brook: switches.on("nature_brook"),
            sea: switches.on("nature_sea"),
        }
    }

    /// Whether there is anything for its mixer; the fire and the fall do not need it.
    pub fn mixer(self) -> bool {
        self.rain || self.roof || self.wind || self.steps
    }
}

/// A foot that comes down: `ToUi::Foot`.
#[derive(Clone, Copy)]
pub struct Foot {
    pub what: &'static str,
    pub gain: f32,
    pub way: [f32; 3],
    /// Metres a second.
    pub speed: f32,
    pub landed: bool,
    pub wet: f32,
}

/// The engine's own side, on the sound card's thread. It never waits and never asks for memory.
struct Player {
    mixer: Mixer,
    wanted: Arc<AtomicBool>,
}

impl AudioWorkletProcessor for Player {
    type ProcessorOptions = (Mixer, Arc<AtomicBool>);

    fn constructor((mixer, wanted): Self::ProcessorOptions) -> Self {
        Self { mixer, wanted }
    }

    fn process<'a, 'b>(&mut self, _: &'b [&'a [&'a [f32]]], to: &'b mut [&'a mut [&'a mut [f32]]], _: AudioParamValues<'b>, _: &'b AudioWorkletGlobalScope) -> bool {
        if let [left, right] = &mut *to[0] {
            let mut both = [0.0f32; 256];
            for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
                let both = &mut both[..l.len() * 2];
                self.mixer.render(both);
                for (pair, (l, r)) in both.chunks_exact(2).zip(l.iter_mut().zip(r)) {
                    (*l, *r) = (pair[0], pair[1]);
                }
            }
        }
        self.wanted.load(Relaxed)
    }
}

const OVER: u8 = 0;
const SILENT: u8 = 1;
const HEARD: u8 = 2;

/// What a voice is told while it goes on. Numbers with a point travel as their bits.
#[derive(Default)]
struct Told {
    state: AtomicU8,
    rough: AtomicU32,
    /// Counts up when the two below hold another wave.
    waves: AtomicU32,
    due: AtomicU32,
    size: AtomicU32,
}

struct Going {
    voice: wild_sound::Voice,
    told: Arc<Told>,
    waves: u32,
}

impl AudioWorkletProcessor for Going {
    type ProcessorOptions = (wild_sound::Voice, Arc<Told>);

    fn constructor((voice, told): Self::ProcessorOptions) -> Self {
        Self { voice, told, waves: 0 }
    }

    fn process<'a, 'b>(&mut self, _: &'b [&'a [&'a [f32]]], to: &'b mut [&'a mut [&'a mut [f32]]], _: AudioParamValues<'b>, _: &'b AudioWorkletGlobalScope) -> bool {
        let state = self.told.state.load(Relaxed);
        let waves = self.told.waves.load(Acquire);
        let number = |of: &AtomicU32| f32::from_bits(of.load(Relaxed)) as f64;
        self.voice.rough(number(&self.told.rough));
        if waves != self.waves {
            self.waves = waves;
            if state == HEARD {
                self.voice.wave(number(&self.told.due), number(&self.told.size));
            }
        }
        if let [left, right] = &mut *to[0] {
            if state == HEARD {
                self.voice.render(left, right);
            } else {
                left.fill(0.0);
                right.fill(0.0);
            }
        }
        state != OVER
    }
}

/// How soon one of its sounds comes and goes when it is switched, as `set_target_at_time` counts; ours do it in the same time.
pub const FADES: f64 = 0.2;
/// So much longer ours goes on when one of the engine's takes its place, for that has to begin first. Without it
/// there was a hole of ten decibels for nearly half a second.
pub const HOLDS: f64 = 0.3;
/// By then nothing is left to hear of one that fades.
pub const GONE: f64 = 2.0;

fn comes(into: &GainNode, loud: f32, now: f64) {
    into.gain().set_value(0.0).set_target_at_time(loud, now, FADES);
}

/// A steady voice of `vendor/wild-sound` that plays into one of our beds, which says where it is and how loud.
pub struct Steady {
    into: GainNode,
    told: Arc<Told>,
    /// When the last wave had its crest here, by the clock of the sound.
    crest: f64,
}

impl Steady {
    pub fn new(ctx: &impl BaseAudioContext, voices: &wild_sound::Voices, kind: wild_sound::Kind, seed: u32, loud: f32, to: &dyn AudioNode, now: f64) -> Option<Self> {
        // At once, and not only when the air is next told of.
        let told = Arc::new(Told { state: HEARD.into(), ..Default::default() });
        let options = AudioWorkletNodeOptions { number_of_inputs: 0, number_of_outputs: 1, output_channel_count: vec![2], parameter_data: Default::default(), processor_options: (voices.voice(kind, seed)?, told.clone()), audio_node_options: Default::default() };
        let node = AudioWorkletNode::new::<Going>(ctx, options);
        let into = ctx.create_gain();
        comes(&into, loud, now);
        node.connect(&into);
        into.connect(to);
        Some(Self { into, told, crest: f64::NEG_INFINITY })
    }

    /// It dies away. Dropped at once it would end in a click: `GONE` seconds later it may be.
    pub fn fades(&self, now: f64) {
        self.into.gain().set_target_at_time(0.0, now, FADES);
    }

    /// Nothing is worked out for what nobody hears.
    pub fn heard(&self, yes: bool) {
        self.told.state.store(if yes { HEARD } else { SILENT }, Relaxed);
    }

    /// The next wave, told again and again as it comes nearer: it is passed on once, when it is close enough to know it well.
    pub fn sea(&mut self, now: f64, due: f32, size: f32, gale: f32) {
        self.told.rough.store(gale.to_bits(), Relaxed);
        let crest = now + due as f64;
        // Whoever walks round a headland hears other waves; never two at once.
        if due > 3.0 || crest - self.crest < 4.0 {
            return;
        }
        self.crest = crest;
        self.told.due.store(due.to_bits(), Relaxed);
        self.told.size.store(size.to_bits(), Relaxed);
        self.told.waves.fetch_add(1, Release);
    }
}

#[cfg(test)]
impl Steady {
    /// Into a sound that is written to a file: a wave with its crest `due` seconds after it is told.
    fn tell(told: &Told, due: f32, size: f32) {
        told.due.store(due.to_bits(), Relaxed);
        told.size.store(size.to_bits(), Relaxed);
        told.waves.fetch_add(1, Release);
    }
}

impl Drop for Steady {
    fn drop(&mut self) {
        self.told.state.store(OVER, Relaxed);
        self.into.disconnect();
    }
}

pub struct Nature {
    control: Control,
    into: GainNode,
    wanted: Arc<AtomicBool>,
    rain: Option<SoundId>,
    roof: Option<SoundId>,
    wind: Option<SoundId>,
    feet: Option<SoundId>,
    space: Space,
}

impl Drop for Nature {
    fn drop(&mut self) {
        self.wanted.store(false, Relaxed);
        self.into.disconnect();
    }
}

fn start(rate: u32, seed: u32) -> Result<(Control, Mixer), nature_sound::PackError> {
    let mut bank = Bank::new();
    for pack in [packs::RAIN, packs::WIND, packs::FOOTSTEPS] {
        bank.add(pack)?;
    }
    // Its own faint air is off: we have the sea and the wind.
    Ok(engine(Config { sample_rate: rate, seed, max_active: 12, max_sounds: 32, air: 0.0, ..Config::default() }, bank))
}

/// It squares its volumes; we count in loudness.
fn loud(level: f32) -> f32 {
    (level / LOUDER).clamp(0.0, 1.0).sqrt()
}

impl Nature {
    /// Takes a tenth of a second or so.
    pub fn new(ctx: &impl BaseAudioContext, to: &dyn AudioNode, seed: u32, now: f64) -> Result<Self, String> {
        let (control, mixer) = start(ctx.sample_rate() as u32, seed).map_err(|e| format!("{e:?}"))?;
        let wanted = Arc::new(AtomicBool::new(true));
        let options = AudioWorkletNodeOptions { number_of_inputs: 0, number_of_outputs: 1, output_channel_count: vec![2], parameter_data: Default::default(), processor_options: (mixer, wanted.clone()), audio_node_options: Default::default() };
        let node = AudioWorkletNode::new::<Player>(ctx, options);
        let into = ctx.create_gain();
        comes(&into, LOUDER, now);
        node.connect(&into);
        into.connect(to);
        Ok(Self { control, into, wanted, rain: None, roof: None, wind: None, feet: None, space: Space::OpenAir })
    }

    /// As `Steady::fades`.
    pub fn fades(&self, now: f64) {
        self.into.gain().set_target_at_time(0.0, now, FADES);
    }

    /// `hollow` is how much rock is round the listener; `times` how many times the usual a sound is wanted.
    pub fn air(&mut self, a: &Air, takes: Takes, hollow: f32, times: impl Fn(&str) -> f32) {
        let i = a.indoors.clamp(0.0, 1.0);
        // What is not its is silent there.
        let its = |yes: bool, much: f32| if yes { much } else { 0.0 };
        let a = &Air { rain: its(takes.rain, a.rain), roof: its(takes.roof, a.roof), wind: its(takes.wind, a.wind), ..*a };
        self.control.listener(Listener { forward: a.facing, ..Listener::default() });
        let space = if hollow > 0.4 { Space::Cave } else if i > 0.5 { Space::Room } else { Space::OpenAir };
        if space != self.space {
            self.space = space;
            self.control.space(space);
        }
        let everywhere = |level: f32, blocked: f32| Place::everywhere().volume(loud(level)).blocked(blocked);
        // It begins as single drops.
        let rain = Rain { intensity: a.rain, drips: 0.5 * (1.0 - a.rain), on: RainOn::Ground };
        go_on(&mut self.control, &mut self.rain, Sound::Rain(rain), everywhere(RAIN * (a.rain * 8.0).min(1.0) * times("rain"), 0.8 * i), a.rain);
        // In a room there are boards, slates and air between; under canvas nothing.
        let roof = Rain { intensity: a.roof, drips: 0.3, on: RainOn::Roof };
        go_on(&mut self.control, &mut self.roof, Sound::Rain(roof), everywhere(ROOF * (a.roof * 4.0).min(1.0) * times("roof"), 0.6 * i), a.roof);
        let blows = a.wind.clamp(0.0, 1.0);
        // How hard it blows makes it louder by itself, and more than ours.
        let wind = Wind { strength: blows, gusts: 0.6, whistle: 0.10 * blows, leaves: 0.35 * a.grass };
        go_on(&mut self.control, &mut self.wind, Sound::Wind(wind), everywhere(WIND * (2.1 - 1.2 * blows) * (blows * 8.0).min(1.0) * times("wind"), 0.8 * i), blows);
    }

    /// Whether it knows this step. Slides are still ours.
    pub fn step(&mut self, foot: Foot, times: f32) -> bool {
        self.step_in(foot, times, 0.012)
    }

    /// `lead` seconds from now: the engine needs a hundredth to begin.
    pub(super) fn step_in(&mut self, foot: Foot, times: f32, lead: f64) -> bool {
        let wet = foot.wet.clamp(0.0, 1.0);
        // The last is how much louder than it makes them: as loud as ours are on each ground.
        let (surface, wet, louder) = match foot.what {
            "step_sand" => (Surface::Sand, wet * 0.4, 1.1),
            "step_grass" => (Surface::Grass, wet * 0.4, 1.1),
            "step_dirt" if wet > 0.6 => (Surface::Mud, 0.1, 1.4),
            "step_dirt" => (Surface::Gravel, wet * 0.3, 1.15),
            "step_stone" => (Surface::Pavement, wet * 0.4, 1.2),
            "step_wood" => (Surface::Wood, wet * 0.3, 1.8),
            "step_water" => (Surface::Water, 1.0, 1.35),
            _ => return false,
        };
        let place = Place::at(foot.way.map(|v| v * 1.6)).reach(200.0).volume(loud(STEPS * louder / (1.0 + 0.09 * (foot.speed.min(9.0) - 2.0).max(0.0)) * times));
        if self.feet.is_none() {
            self.feet = self.control.play(Sound::Feet, place).ok();
        }
        let Some(feet) = self.feet else { return false };
        self.control.place(feet, place);
        // Before the step: both wait for `update`, and the step itself does not.
        let _ = self.control.update();
        let step = Step {
            surface,
            wet,
            force: if foot.landed { 1.0 } else { (0.40 + foot.speed * 0.025).min(0.7) },
            pace: (88.0 + foot.speed * 12.0).clamp(50.0, 175.0),
            motion: if foot.landed { Motion::Land } else { Motion::Walk },
            cloth: 0.25,
            gear: 0.0,
            ..Step::default()
        };
        self.control.step_in(feet, step, lead);
        true
    }

    /// Sends what was asked. Some ten times a second or more.
    pub fn tick(&mut self) {
        let _ = self.control.update();
    }
}

/// How loud each is, set beside ours (`side_by_side` below).
const RAIN: f32 = 0.21;
const ROOF: f32 = 0.30;
const WIND: f32 = 0.13;
const STEPS: f32 = 0.16;

/// Begun the first time that there is any of it; after that it only falls silent, and costs nothing then.
fn go_on(control: &mut Control, id: &mut Option<SoundId>, sound: Sound, place: Place, much: f32) {
    match *id {
        Some(id) => {
            control.set(id, sound);
            control.place(id, place);
        }
        None if much > 0.004 => *id = control.play(sound, place).ok(),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::synth::Synth;
    use super::*;
    use std::time::Instant;
    use web_audio_api::context::OfflineAudioContext;

    const RATE: usize = 48000;
    const ALL: Takes = Takes { rain: true, roof: true, wind: true, fire: true, steps: true, fall: true, brook: true, sea: true };

    fn storm() -> Air {
        Air { facing: [0.0, 0.0, -1.0], sea_way: [1.0, 0.0, 0.0], sea: 0.3, wind: 0.8, grass: 0.8, rain: 1.0, roof: 0.6, fire: 0.8, fire_way: [0.6, -0.4, -0.7], ..Default::default() }
    }

    /// How soon each is there when it is asked for, in tenths of a second, against what it is later on.
    #[test]
    #[ignore = "a listing"]
    fn how_soon() {
        let (quiet, all) = (Air { facing: [0.0, 0.0, -1.0], sea_way: [1.0, 0.0, 0.0], fire_way: [0.3, -0.4, -0.86], wave_due: f32::INFINITY, ..Default::default() }, ALL);
        for (name, air) in [("rain", Air { rain: 1.0, ..quiet }), ("roof", Air { roof: 1.0, ..quiet }), ("wind", Air { wind: 0.9, ..quiet }), ("fire", Air { fire: 0.8, ..quiet }), ("brook", Air { brook: 0.8, ..quiet }), ("fall", Air { fall: 0.5, ..quiet })] {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 6, RATE as f32), 11);
            s.nature(all);
            s.air(air);
            println!("{name}: {:?}", tenths(s)[..15].iter().map(|d| d.round()).collect::<Vec<_>>());
        }
    }

    /// Decibels in each tenth of a second, against the last three seconds.
    fn tenths(s: Synth<OfflineAudioContext>) -> Vec<f32> {
        let mut ctx = s.ctx;
        let all = ctx.start_rendering_sync();
        let level = |d: &[f32]| 10.0 * (d.iter().map(|v| v * v).sum::<f32>() / d.len() as f32).max(1e-12).log10();
        let l = all.get_channel_data(0);
        let later = level(&l[l.len() - RATE * 3..]);
        l.chunks(RATE / 10).map(|d| level(d) - later).collect()
    }

    #[test]
    fn ours_goes_on_until_the_new_rain_is_there() {
        let storm = Air { rain: 1.0, wave_due: f32::INFINITY, ..storm() };
        let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 9, RATE as f32), 11);
        s.air(storm);
        for (at, takes) in [(3.0, ALL), (4.5, Takes::default())] {
            s.at(at);
            s.nature(takes);
            // As the game does, again and again.
            for n in 0..30 {
                s.at(at + n as f64 * 0.05);
                s.air(storm);
            }
        }
        let heard = tenths(s);
        assert!(heard[25..60].iter().all(|d| (-6.0..6.0).contains(d)), "a hole or a bang: {:?}", &heard[25..60]);
    }

    fn feet(what: &'static str) -> Foot {
        Foot { what, gain: 0.55, way: [0.1, -1.0, 0.0], speed: 3.2, landed: false, wet: 0.0 }
    }

    /// The whole graph with everything at once, in our own node: is it heard, and is it always in time?
    #[test]
    fn it_sounds_through_our_graph() {
        let ctx = OfflineAudioContext::new(2, RATE * 4, RATE as f32);
        let mut s = Synth::new(ctx, 7);
        s.nature(ALL);
        s.at(0.0);
        s.air(Air { sea: 0.0, crickets: 0.0, ..storm() });
        s.tick(0.0);
        let all = s.ctx.start_rendering_sync();
        for side in 0..2 {
            let d = &all.get_channel_data(side)[RATE * 2..];
            let mean = (d.iter().map(|v| v * v).sum::<f32>() / d.len() as f32).sqrt();
            assert!(d.iter().all(|v| v.is_finite()) && mean > 0.005, "ear {side}: {mean}");
        }
    }

    /// Looking straight down, no wind, numbers that are none: never a broken sound.
    #[test]
    fn odd_numbers_do_not_break_it() {
        let ctx = OfflineAudioContext::new(2, RATE, RATE as f32);
        let mut s = Synth::new(ctx, 7);
        s.nature(ALL);
        s.at(0.0);
        s.air(Air { facing: [0.0, -1.0, 0.0], wind: f32::NAN, rain: 3.0, fire: 1.0, ..Default::default() });
        s.step(Foot { wet: f32::NAN, speed: 1e9, ..feet("step_dirt") });
        s.tick(0.0);
        assert!(s.ctx.start_rendering_sync().get_channel_data(0).iter().all(|v| v.is_finite()));
    }

    /// The owner's note 82, asked of the sound itself and not only of the number `brook.rs` gives it.
    #[test]
    fn their_waterfall_is_faint_at_forty_metres_and_silent_at_eighty() {
        // As `brook.rs` says it: at its foot, 10, 40 and 80 metres off.
        // The last one is what is heard with no fall anywhere: air that stands still is not silence either.
        let [foot, near, far, gone, still] = [(0.80, true), (0.29, true), (0.033, true), (0.0, true), (0.0, false)].map(|(fall, theirs)| {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 5, RATE as f32), 11);
            s.nature(Takes { fall: theirs, ..Default::default() });
            s.at(0.0);
            s.air(Air { facing: [0.0, 0.0, -1.0], sea_way: [1.0, 0.0, 0.0], fall, fall_way: [0.5, 0.0, -0.86], wave_due: f32::INFINITY, ..Default::default() });
            for n in 0..120 {
                s.tick(n as f64 * 0.04);
            }
            let all = s.ctx.start_rendering_sync();
            // The last two seconds: before, it fades in.
            let sum: f32 = [0, 1].iter().flat_map(|c| all.get_channel_data(*c)[RATE * 3..].iter()).map(|v| v * v).sum();
            10.0 * (sum / (4 * RATE) as f32).max(1e-12).log10()
        });
        println!("dB at the foot {foot:.1}, at 10 m {near:.1}, at 40 m {far:.1}, at 80 m {gone:.1}, no fall {still:.1}");
        assert!(foot > -50.0, "or there is nothing to hear at all: {foot}");
        assert!((-40.0..-18.0).contains(&(far - foot)), "faint at 40 m, not gone and not loud: {}", far - foot);
        assert!((gone - still).abs() < 0.1, "nothing of it at 80 m: {gone} against {still}");
    }

    /// Both, one after the other, for ears and for setting the loudness: `SIDE_BY_SIDE=<folder> cargo test side_by_side -- --ignored`.
    /// Raw stereo f32 at 48000: `<scene>-ours.f32`, `<scene>-engine.f32`.
    #[test]
    #[ignore]
    fn side_by_side() {
        let folder = std::env::var("SIDE_BY_SIDE").unwrap();
        let quiet = Air { facing: [0.0, 0.0, -1.0], sea_way: [1.0, 0.0, 0.0], fire_way: [0.3, -0.4, -0.86], ..Default::default() };
        let beds = [
            ("rain-open", Air { rain: 1.0, ..quiet }),
            ("rain-light", Air { rain: 0.3, ..quiet }),
            ("rain-tent", Air { rain: 0.5, roof: 1.0, ..quiet }),
            ("rain-house", Air { rain: 0.4, roof: 0.6, indoors: 1.0, ..quiet }),
            ("wind-calm", Air { wind: 0.25, grass: 0.8, ..quiet }),
            ("wind-strong", Air { wind: 0.9, grass: 0.8, ..quiet }),
            ("fire", Air { fire: 0.8, ..quiet }),
            ("brook-near", Air { brook: 0.8, brook_way: [0.5, -0.5, -0.7], brook_wide: 0.3, ..quiet }),
            ("brook-far", Air { brook: 0.15, brook_way: [0.5, -0.5, -0.7], brook_wide: 0.3, ..quiet }),
            ("sea-near", Air { sea: 0.9, sea_wide: 0.6, ..quiet }),
            ("sea-far", Air { sea: 0.15, sea_wide: 0.3, ..quiet }),
            ("sea-gale", Air { sea: 0.9, sea_wide: 0.6, gale: 1.0, ..quiet }),
            // As `brook.rs` says it: at its foot, and 10, 20, 40 and 80 metres off.
            ("fall-0", Air { fall: 0.80, fall_way: [0.5, 0.0, -0.86], ..quiet }),
            ("fall-10", Air { fall: 0.29, fall_way: [0.5, 0.0, -0.86], ..quiet }),
            ("fall-20", Air { fall: 0.13, fall_way: [0.5, 0.0, -0.86], ..quiet }),
            ("fall-40", Air { fall: 0.033, fall_way: [0.5, 0.0, -0.86], ..quiet }),
            ("fall-80", Air { fall: 0.0, fall_way: [0.5, 0.0, -0.86], ..quiet }),
        ];
        let write = |name: &str, s: Synth<OfflineAudioContext>| {
            let mut ctx = s.ctx;
            let all = ctx.start_rendering_sync();
            let (l, r) = (all.get_channel_data(0), all.get_channel_data(1));
            // The first second is only fading in.
            let bytes: Vec<u8> = l.iter().zip(r).skip(RATE).flat_map(|(l, r)| [*l, *r]).flat_map(f32::to_le_bytes).collect();
            std::fs::write(format!("{folder}/{name}.f32"), bytes).unwrap();
        };
        for engine in [false, true] {
            let whose = if engine { "engine" } else { "ours" };
            let new = |long: f64| {
                let mut s = Synth::new(OfflineAudioContext::new(2, (RATE as f64 * long) as usize, RATE as f32), 11);
                s.nature(if engine { ALL } else { Takes::default() });
                s.at(0.0);
                s
            };
            for (name, air) in beds {
                let long = if name.starts_with("sea") { 32.0 } else { 9.0 };
                let mut s = new(long);
                s.air(Air { wave_due: f32::INFINITY, ..air });
                // Our fire's cracks and our surf are thrown one by one.
                for n in 0..(long / 0.04) as usize - 5 {
                    s.tick(n as f64 * 0.04);
                }
                if name.starts_with("sea")
                    && let Some(sea) = s.its.get("sea")
                {
                    for (n, size) in [0.9f32, 0.75, 1.05, 0.8].into_iter().enumerate() {
                        let told = sea.told.clone();
                        s.ctx.suspend_sync(0.5 + n as f64 * 7.5, move |_| Steady::tell(&told, 2.9, size));
                    }
                }
                write(&format!("{name}-{whose}"), s);
            }
            for (name, what, speed, wet) in [
                ("sand", "step_sand", 1.6, 0.0), ("grass", "step_grass", 1.6, 0.0), ("grass-wet", "step_grass", 1.6, 1.0), ("dirt", "step_dirt", 1.6, 0.0), ("dirt-wet", "step_dirt", 1.6, 1.0),
                ("stone", "step_stone", 1.6, 0.0), ("stone-wet", "step_stone", 1.6, 1.0), ("wood", "step_wood", 1.6, 0.0), ("water", "step_water", 1.6, 1.0), ("grass-run", "step_grass", 6.0, 0.0),
            ] {
                let mut s = new(3.6);
                s.air(quiet);
                let apart = if speed > 5.0 { 0.33 } else { 0.55 };
                for n in 0..(1.9 / apart) as usize {
                    let when = 1.05 + n as f64 * apart;
                    let foot = Foot { what, gain: 0.35 + speed * 0.06, way: [if n % 2 == 0 { 0.15 } else { -0.15 }, -1.0, 0.0], speed, landed: false, wet };
                    s.step_at(foot, when);
                }
                s.at(0.0);
                s.tick(0.0);
                write(&format!("step-{name}-{whose}"), s);
            }
        }
    }

    /// `cargo test --release its_price -- --ignored --nocapture`: what a block of 128 costs, of the 2.67 ms there are.
    #[test]
    #[ignore]
    fn its_price() {
        let began = Instant::now();
        let (control, mut mixer) = start(RATE as u32, 1).unwrap();
        println!("made in {:.0} ms", began.elapsed().as_secs_f64() * 1e3);
        let ctx = OfflineAudioContext::new(2, 128, RATE as f32);
        let mut n = Nature { control, into: ctx.create_gain(), wanted: Default::default(), rain: None, roof: None, wind: None, feet: None, space: Space::OpenAir };
        let voices = wild_sound::Voices::new(RATE as u32).unwrap();
        let mut steady = [super::super::synth::FALL, super::super::synth::LOGS].map(|kind| voices.voice(kind, 3).unwrap());
        let (mut left, mut right) = ([0.0f32; 128], [0.0f32; 128]);
        let mut took = Vec::new();
        let mut out = [0.0f32; 256];
        for block in 0..RATE * 20 / 128 {
            if block % 19 == 0 {
                n.air(&storm(), ALL, if block > 3000 { 1.0 } else { 0.0 }, |_| 1.0);
                n.tick();
            }
            if block % 130 == 0 {
                n.step(Foot { wet: 1.0, ..feet("step_dirt") }, 1.0);
            }
            let from = Instant::now();
            mixer.render(&mut out);
            for v in &mut steady {
                v.render(&mut left, &mut right);
            }
            took.push(from.elapsed().as_secs_f64() * 1e3);
        }
        took.sort_by(f64::total_cmp);
        let at = |k: f64| took[((took.len() - 1) as f64 * k) as usize];
        println!("a block of 2.67 ms: mean {:.3}, half {:.3}, 99 of 100 {:.3}, 999 of 1000 {:.3}, worst {:.3} ms", took.iter().sum::<f64>() / took.len() as f64, at(0.5), at(0.99), at(0.999), at(1.0));
    }
}
