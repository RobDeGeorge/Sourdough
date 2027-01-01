//! The owner's own sound engine (`vendor/nature-sound`, the same as sound/rust in Sourdough) inside the sound we have: its mixer is one node of
//! `synth.rs`'s graph, so there is one stream to the card, and the volume, the hush and the limit hold for it too.
//! Every sound has a switch of its own, `nature_rain` and so on; without it, ours is heard as before.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::messages::{Click, Part, Perch, WayTo, Ways};
use crate::world::real_space;
use nature_sound::{Bank, BirdKind, Birds, Config, Control, Crickets, Event, Falls, Fire, Gull, Laps, Listener, Matter, Mixer, Motion, Owl, Place, Rain, RainOn, Sea, Sound, SoundId, Space, Step, Stream, Surface, Wind, engine, packs};
use web_audio_api::context::BaseAudioContext;
use web_audio_api::node::{AudioNode, GainNode};
use web_audio_api::worklet::{AudioParamValues, AudioWorkletGlobalScope, AudioWorkletNode, AudioWorkletNodeOptions, AudioWorkletProcessor};

use super::below::Diver;
use super::bench::Bench;
use super::speaks::Voices;
use super::rings::{Rings, Shards};
use super::thunder::Storm;
use super::synth::{Air, Engine};
use crate::switches::Switches;

/// How much louder than it gives them its sounds go into ours. Its volumes end at 1; so `sound.rain 2` has room above.
pub(super) const LOUDER: f32 = 4.0;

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
    pub crickets: bool,
    pub gull: bool,
    pub songs: bool,
    pub water: bool,
    pub things: bool,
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
            crickets: switches.on("nature_crickets"),
            gull: switches.on("nature_gull"),
            songs: switches.on("songbirds"),
            water: switches.on("nature_water"),
            things: switches.on("nature_things"),
        }
    }

    /// Whether there is anything for its mixer.
    pub fn any(self) -> bool {
        self != Self::default()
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
    pub part: Part,
}

/// Something struck something: `ToUi::Knock`.
#[derive(Clone, Copy)]
pub struct Knock {
    pub stone: bool,
    /// Kilograms.
    pub mass: f32,
    pub force: f32,
    pub off: [f32; 3],
    pub old: (&'static str, f32, [f32; 3]),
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
        // The second is what goes past the water over one's ears.
        if let [main, aside] = to
            && let ([left, right], [beside_left, beside_right]) = (&mut **main, &mut **aside)
        {
            let (mut both, mut past) = ([0.0f32; 256], [0.0f32; 256]);
            for ((l, r), (x, y)) in left.chunks_mut(128).zip(right.chunks_mut(128)).zip(beside_left.chunks_mut(128).zip(beside_right.chunks_mut(128))) {
                let n = l.len() * 2;
                self.mixer.render_apart(&mut both[..n], &mut past[..n]);
                for (pair, (l, r)) in both[..n].chunks_exact(2).zip(l.iter_mut().zip(r)).chain(past[..n].chunks_exact(2).zip(x.iter_mut().zip(y))) {
                    (*l, *r) = (pair[0], pair[1]);
                }
            }
        }
        self.wanted.load(Relaxed)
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

pub struct Nature {
    control: Control,
    into: GainNode,
    /// The same for what goes past the water over one's ears.
    clear: GainNode,
    wanted: Arc<AtomicBool>,
    rain: Option<SoundId>,
    roof: Option<SoundId>,
    wind: Option<SoundId>,
    feet: Option<SoundId>,
    fire: Option<SoundId>,
    forge: Option<SoundId>,
    coals: Option<SoundId>,
    fall: Option<SoundId>,
    brook: Option<SoundId>,
    sea: Option<SoundId>,
    /// When the last wave had its crest here, by the clock of the sound.
    crest: f64,
    crickets: Option<SoundId>,
    gull: Option<SoundId>,
    hull: Option<SoundId>,
    /// How many things have happened once: no two are quite as large.
    count: u32,
    windy: f32,
    /// The ways the sounds here really take, while `real_space` is on, and what sounded once and may still echo.
    ways: Option<Vec<WayTo>>,
    once: Vec<(SoundId, u64)>,
    /// By the number of their trees.
    birds: Vec<(u32, SoundId)>,
    /// For how long nobody has taken a step, in seconds.
    pub still: f64,
    indoors: f32,
    space: Space,
    /// The sounds of the owner's bench are guests of the same engine, and where they are heard so are theirs.
    bench: Option<Bench>,
    /// The islanders' voices, from the first time that one of them says something.
    voices: Option<Voices>,
    storm: Storm,
    rings: Rings,
    shards: Shards,
    /// What one hears of oneself under water, from the first time that one is.
    diver: Option<Diver>,
    rate: f32,
    seed: u32,
}

impl Drop for Nature {
    fn drop(&mut self) {
        self.wanted.store(false, Relaxed);
        self.into.disconnect();
        self.clear.disconnect();
    }
}

/// The one limit to what all sounds together may take of the sound card's thread, in hundredths of a core of kora: what each takes stands
/// beside it in `ALL` in bench.rs, one of the engine's own is counted as 1. The rest is for echoes, our own nodes and bad moments.
pub(super) const MOST_WORK: f32 = 60.0;

fn start(rate: u32, seed: u32) -> Result<(Control, Mixer), nature_sound::PackError> {
    let mut bank = Bank::new();
    for pack in [packs::RAIN, packs::WIND, packs::FIRE, packs::SEA, packs::STREAM, packs::FALLS, packs::BIRDS, packs::OWL, packs::CRICKETS, packs::GULL, packs::THINGS, packs::FOOTSTEPS] {
        bank.add(pack)?;
    }
    // Its own faint air is off: we have the sea and the wind. Some eighty places are the bench's, in one row in bench.rs, for as long as it is on; nine are for things that ring and for shards.
    Ok(engine(Config { sample_rate: rate, seed, max_active: 24, max_work: MOST_WORK, max_sounds: 110, air: 0.0, ..Config::default() }, bank))
}

/// It squares its volumes; we count in loudness.
pub(super) fn loud(level: f32) -> f32 {
    (level / LOUDER).clamp(0.0, 1.0).sqrt()
}

impl Nature {
    /// Takes a tenth of a second or so.
    pub fn new(ctx: &impl BaseAudioContext, [to, past]: [&dyn AudioNode; 2], seed: u32, now: f64) -> Result<Self, String> {
        let (control, mixer) = start(ctx.sample_rate() as u32, seed).map_err(|e| format!("{e:?}"))?;
        let wanted = Arc::new(AtomicBool::new(true));
        let options = AudioWorkletNodeOptions { number_of_inputs: 0, number_of_outputs: 2, output_channel_count: vec![2, 2], parameter_data: Default::default(), processor_options: (mixer, wanted.clone()), audio_node_options: Default::default() };
        let node = AudioWorkletNode::new::<Player>(ctx, options);
        let [into, clear] = [(0, to), (1, past)].map(|(n, to)| {
            let into = ctx.create_gain();
            comes(&into, LOUDER, now);
            node.connect_from_output_to_input(&into, n, 0);
            into.connect(to);
            into
        });
        Ok(Self { control, into, clear, diver: None, wanted, rain: None, roof: None, wind: None, feet: None, fire: None, forge: None, coals: None, fall: None, brook: None, sea: None, crest: f64::NEG_INFINITY, crickets: None, gull: None, hull: None, count: 0, windy: 0.0, ways: None, once: Vec::new(), birds: Vec::new(), still: 100.0, indoors: 0.0, space: Space::OpenAir, bench: None, voices: None, storm: Storm::default(), rings: Rings::default(), shards: Shards::default(), rate: ctx.sample_rate(), seed })
    }

    #[cfg(test)]
    pub fn up_at_once(&self) {
        [&self.into, &self.clear].iter().for_each(|i| _ = i.gain().cancel_scheduled_values(0.0).set_value_at_time(LOUDER, 0.0));
    }

    /// It dies away. Dropped at once it would end in a click: `GONE` seconds later it may be.
    pub fn fades(&self, now: f64) {
        [&self.into, &self.clear].iter().for_each(|i| _ = i.gain().set_target_at_time(0.0, now, FADES));
    }

    /// `hollow` is how much rock is round the listener; `times` how many times the usual a sound is wanted.
    pub fn air(&mut self, a: &Air, takes: Takes, hollow: f32, now: f64, times: impl Fn(&str) -> f32) {
        let i = a.indoors.clamp(0.0, 1.0);
        // What is not its is silent there.
        let its = |yes: bool, much: f32| if yes { much } else { 0.0 };
        let a = &Air { rain: its(takes.rain, a.rain), roof: its(takes.roof, a.roof), wind: its(takes.wind, a.wind), crickets: its(takes.crickets, a.crickets), fire: its(takes.fire, a.fire), fall: its(takes.fall, a.fall), brook: its(takes.brook, a.brook), ..*a };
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
        self.indoors = i;
        self.windy = a.wind;
        // Those close by fall quiet for whoever walks among them.
        let crickets = Crickets { count: 8, warmth: 21.0, hush: if self.still < 2.5 { 0.9 } else { 0.0 } };
        go_on(&mut self.control, &mut self.crickets, Sound::Crickets(crickets), everywhere(CRICKETS * a.crickets * times("crickets"), 0.8 * i), a.crickets);
        if !takes.songs && !self.birds.is_empty() {
            self.songs(&[], 0.0);
        }
        // In the same room as whoever hears it: no walls between.
        let fire = Fire { size: 0.8, crackle: 0.4, snaps: 0.05 };
        let at = match self.way(real_space::FIRE) {
            // As far as it really is: half as loud three metres off, as ours.
            Some(way) => Place::at(way.off).reach(6.0).size(0.5).volume(loud(its(takes.fire, FIRE * times("fire")))),
            None => somewhere(a.fire_way, 0.1, FIRE * a.fire * times("fire"), 900.0 + 14000.0 * a.fire),
        };
        go_on(&mut self.control, &mut self.fire, Sound::Fire(fire), at, a.fire);
        self.lead(self.fire, real_space::FIRE);
        let fall = somewhere(a.fall_way, 0.12 + 0.6 * a.fall, FALL * a.fall * times("fall"), 1100.0 + 15000.0 * a.fall.max(0.0).sqrt());
        go_on(&mut self.control, &mut self.fall, Sound::Falls(Falls { flow: 0.55, height: 0.6 }), fall.blocked(0.8 * i), a.fall);
        let brook = somewhere(a.brook_way, 0.15 + 1.1 * a.brook_wide, BROOK * a.brook * times("brook"), 1100.0 + 15000.0 * a.brook.max(0.0).sqrt());
        go_on(&mut self.control, &mut self.brook, Sound::Stream(Stream { flow: 0.4, depth: 0.3 }), brook.blocked(0.8 * i), a.brook);
        self.storm.over(&mut self.control, now);
        self.rings.over(&mut self.control, now);
        self.shards.over(&mut self.control, now);
        // The sea is a murmur everywhere, and its waves break when the ones that are seen do.
        let gale = if a.gale.is_finite() { a.gale.clamp(0.0, 1.0) } else { 0.0 };
        // On a quiet night they only lap at the sand (note 135): each came down 13 dB over a step, as in a storm.
        let rolls = 0.04 + 0.57 * gale;
        let sea = somewhere(a.sea_way, 0.25 + 1.1 * a.sea_wide, its(takes.sea, SEA * (0.064 + a.sea * calmer(gale)) * times("sea")), 700.0 + 13000.0 * a.sea);
        go_on(&mut self.control, &mut self.sea, Sound::Sea(Sea { size: rolls, period: 0.0, foam: 0.6 }), sea.blocked(0.7 * i), its(takes.sea, 1.0));
        // The next wave is told of again and again as it comes nearer: it is passed on once, when it is close enough to know
        // it well. Whoever walks round a headland hears other waves; never two at once.
        let crest = now + a.wave_due as f64;
        if let Some(sea) = self.sea
            && takes.sea
            && a.wave_due <= 3.0
            && crest - self.crest > 4.0
        {
            self.crest = crest;
            self.control.wave(sea, a.wave_due as f64, a.wave * rolls);
        }
    }

    pub fn shard(&mut self, shard: &crate::rings::Shard, times: f32, now: f64) {
        if let Some(id) = self.shards.lands(&mut self.control, self.rate, shard, times, self.indoors, now) {
            self.leads_from(id, shard.off);
        }
    }

    pub fn touch(&mut self, touch: &crate::rings::Touch, times: f32, now: f64) {
        if let Some(id) = self.rings.touch(&mut self.control, self.rate, touch, times, self.indoors, now) {
            self.once.retain(|o| o.0 != id);
            self.leads_from(id, touch.off);
        }
    }

    pub fn thunder(&mut self, seed: u32, top: [f32; 3], foot: [f32; 3], times: f32, now: f64) {
        self.storm.strikes(&mut self.control, self.rate, seed, top.into(), foot.into(), times, self.indoors, now);
    }

    /// Every bird sings from its own tree; one that is no longer named stops.
    pub fn songs(&mut self, birds: &[Option<Perch>], times: f32) {
        const KINDS: [BirdKind; 7] = [BirdKind::Robin, BirdKind::SongSparrow, BirdKind::Thrush, BirdKind::Wren, BirdKind::WhiteCrown, BirdKind::Chickadee, BirdKind::Grosbeak];
        let control = &mut self.control;
        self.birds.retain(|(key, id)| {
            let stays = birds.iter().flatten().any(|b| b.key == *key);
            if !stays {
                control.stop(*id);
            }
            stays
        });
        for b in birds.iter().flatten() {
            let (sound, level) = match KINDS.get(b.kind as usize) {
                Some(kind) => (Sound::Birds(Birds { count: 1, activity: b.eager, kind: Some(*kind), hush: b.hush }), BIRD),
                None => (Sound::Owl(Owl { every: 22.0, spotted: false, hush: b.hush }), OWL),
            };
            let place = Place::at(b.off).reach(REACH).size(0.3).volume(loud(level * times)).blocked(0.75 * self.indoors);
            match self.birds.iter().find(|(key, _)| *key == b.key) {
                Some((_, id)) => {
                    control.set(*id, sound);
                    control.place(*id, place);
                }
                None => {
                    if let Ok(id) = control.play(sound, place) {
                        self.birds.push((b.key, id));
                    }
                }
            }
        }
    }

    /// Something falls into water, so far off. What only wets a pool is heard as its drip.
    pub fn splash(&mut self, strength: f32, off: [f32; 3], times: f32) {
        if strength < 0.08 {
            return;
        }
        let size = (strength / 2.0).clamp(0.0, 1.0);
        let place = Place::at(off).reach(14.0 + 22.0 * size).size(0.3 + size).volume(loud(SPLASH * times)).blocked(0.7 * self.indoors);
        self.once(place, off, Event::Splash { size });
    }

    /// Wood on wood, stone on stone.
    pub fn knock(&mut self, k: Knock, times: f32) {
        // A cup is a tenth, a crate a half, a boat nearly one.
        let size = (0.18 * (1.0 + k.mass.max(0.0)).ln()).clamp(0.05, 0.95);
        let place = Place::at(k.off).reach(16.0 + 14.0 * size).size(0.2 + 0.6 * size).volume(loud(KNOCK * times)).blocked(0.7 * self.indoors);
        self.once(place, k.off, Event::Knock { on: if k.stone { Matter::Stone } else { Matter::Wood }, size, force: k.force.clamp(0.05, 1.0) });
    }

    /// Doors, timbers, a slack rope, iron, a drop in the cave.
    pub fn happens(&mut self, what: &str, gain: f32, off: [f32; 3], times: f32) {
        self.count = self.count.wrapping_add(1);
        let (event, level, reach) = match what {
            "drip" => (Event::Drip { size: (self.count as f32 * 0.618).fract() }, 0.8 * DRIP, 24.0),
            "door_shut" => (Event::Door, DOOR, 24.0),
            "creak" => (Event::Creak { size: 0.0 }, CREAK, 14.0),
            "timber" => (Event::Creak { size: 0.9 }, TIMBER, 18.0),
            "rig" => (Event::Rope, ROPE, 18.0),
            "anvil" => (Event::Knock { on: Matter::Metal, size: 0.45, force: 0.9 }, IRON, 45.0),
            _ => (Event::Knock { on: Matter::Metal, size: 0.7, force: gain.clamp(0.2, 1.0) }, IRON, 40.0),
        };
        let place = Place::at(off).reach(reach).size(0.3).volume(loud(level * gain * times)).blocked(0.7 * self.indoors);
        self.once(place, off, event);
    }

    /// It sounds once, on its real ways if they are known. One too many is not missed.
    fn once(&mut self, place: Place, off: [f32; 3], event: Event) {
        if let Ok(id) = self.control.happen(place, event) {
            self.leads_from(id, off);
        }
    }

    /// Something sounds from now on `off` metres from here: on the ways found for that place.
    fn leads_from(&mut self, id: SoundId, off: [f32; 3]) {
        let far = |w: &WayTo| (0..3).map(|i| (w.off[i] - off[i]).powi(2)).sum::<f32>();
        let way = self.ways.iter().flatten().filter(|w| w.id >= real_space::ONCES && far(w) < 0.3).min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(way) = way {
            self.control.paths(id, way.paths);
            self.once.push((id, way.id));
        }
    }

    fn way(&self, id: u64) -> Option<WayTo> {
        self.ways.iter().flatten().find(|w| w.id == id).copied()
    }

    /// Tells one that goes on which ways it takes.
    fn lead(&mut self, sound: Option<SoundId>, id: u64) {
        if let (Some(sound), Some(way)) = (sound, self.way(id)) {
            self.control.paths(sound, way.paths);
        }
    }

    /// What is known of all ways now, or that they count no more.
    pub fn ways(&mut self, ways: Option<Ways>) {
        let Some(Ways { ways, room }) = ways else {
            if self.ways.take().is_some() {
                // Who has once had real ways cannot do without them: begun anew.
                self.control.room(None);
                self.once.clear();
                let birds = std::mem::take(&mut self.birds).into_iter().map(|b| b.1);
                birds.chain(self.fire.take()).chain(self.feet.take()).for_each(|id| self.control.stop(id));
                if self.bench.is_some() {
                    self.benched(false);
                    self.benched(true);
                }
            }
            return;
        };
        self.control.room(Some(room));
        self.ways = Some(ways);
        self.lead(self.fire, real_space::FIRE);
        self.lead(self.feet, real_space::FEET);
        self.lead(self.bench.as_ref().map(Bench::forge_id), real_space::FORGE);
        self.lead(self.bench.as_ref().map(Bench::gate_id), real_space::GATE);
        self.lead(self.bench.as_ref().map(Bench::skimmer_id), real_space::SKIMMER);
        for i in 0..self.birds.len() {
            let (key, id) = self.birds[i];
            self.lead(Some(id), real_space::BIRDS + key as u64);
        }
        self.once.retain(|(id, _)| self.control.is_playing(*id));
        for i in 0..self.once.len() {
            let (id, way) = self.once[i];
            self.lead(Some(id), way);
        }
    }

    /// A drop in the cave, or an oar in its lock.
    pub fn wet(&mut self, what: &str, gain: f32, way: [f32; 3], times: f32) {
        self.count = self.count.wrapping_add(1);
        let (event, level) = match what {
            "drip" => (Event::Drip { size: (self.count as f32 * 0.618).fract() }, DRIP),
            // The game tells the pull louder than the lift.
            _ => (Event::Oar { pull: gain > 0.4 }, OAR),
        };
        let _ = self.control.happen(somewhere(way, 0.05, level * gain * times, 9000.0), event);
    }

    /// The water under the boat.
    pub fn hull(&mut self, gain: f32, way: [f32; 3]) {
        let laps = Sound::Laps(Laps { chop: (0.3 + 0.6 * self.windy).clamp(0.0, 1.0) });
        go_on(&mut self.control, &mut self.hull, laps, somewhere(way, 0.5, HULL * gain, 900.0 + 9000.0 * gain), gain);
    }

    /// Coals under a draught: the smith's, or the small ones behind a robot's grate. It roars and hardly crackles.
    pub fn coals(&mut self, smithy: bool, gain: f32, way: [f32; 3]) {
        let (fire, level) = if smithy { (Fire { size: 1.0, crackle: 0.10, snaps: 0.0 }, FORGE) } else { (Fire { size: 0.35, crackle: 0.05, snaps: 0.0 }, COALS) };
        let its = if smithy { &mut self.forge } else { &mut self.coals };
        go_on(&mut self.control, its, Sound::Fire(fire), somewhere(way, 0.15, level * gain, 700.0 + 13000.0 * gain.clamp(0.0, 1.0).sqrt()), gain);
        // What is silent costs as much as what is heard.
        if gain < 0.004 && let Some(id) = its.take() {
            self.control.stop(id);
        }
    }

    /// A gull cries over there.
    pub fn gull(&mut self, gain: f32, way: [f32; 3], times: f32) -> bool {
        let place = somewhere(way, 0.05, GULL * gain * times, 3500.0 + 12000.0 * gain).blocked(0.7 * self.indoors);
        match self.gull {
            Some(id) => self.control.place(id, place),
            None => self.gull = self.control.play(Sound::Gull(Gull { activity: 0.0 }), place).ok(),
        }
        let Some(id) = self.gull else { return false };
        // Where it is first, then the cry.
        let _ = self.control.update();
        self.control.call(id);
        true
    }

    /// Whether it knows this step, or this piece of a slide.
    pub fn step(&mut self, foot: Foot, times: f32) -> bool {
        self.step_in(foot, times, 0.012)
    }

    /// `lead` seconds from now: the engine needs a hundredth to begin.
    pub(super) fn step_in(&mut self, foot: Foot, times: f32, lead: f64) -> bool {
        let wet = foot.wet.clamp(0.0, 1.0);
        // The last is how much louder than it makes them: as loud as ours are on each ground.
        let slides = foot.what.starts_with("slide_");
        let (surface, wet, louder) = match foot.what {
            "slide_sand" => (Surface::Sand, wet * 0.4, SLIDE),
            "slide_grass" => (Surface::Grass, wet * 0.4, 1.4 * SLIDE),
            "slide_dirt" => (Surface::Gravel, wet * 0.3, SLIDE),
            "slide_stone" => (Surface::Pavement, wet * 0.4, SLIDE),
            "slide_wood" => (Surface::Wood, wet * 0.3, SLIDE),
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
        self.lead(self.feet, real_space::FEET);
        // Before the step: both wait for `update`, and the step itself does not.
        let _ = self.control.update();
        let step = Step {
            surface,
            wet,
            force: if foot.landed { 1.0 } else { (0.40 + foot.speed * 0.025).min(0.7) },
            pace: (88.0 + foot.speed * 12.0).clamp(50.0, 175.0),
            motion: match foot.part {
                _ if slides => Motion::Scuff,
                _ if foot.landed => Motion::Land,
                Part::Whole => Motion::Walk,
                Part::Heel => Motion::Heel,
                Part::Toe => Motion::Toe,
                Part::Ball => Motion::Ball,
                Part::Settle => Motion::Settle,
            },
            cloth: 0.25,
            gear: 0.0,
            ..Step::default()
        };
        self.control.step_in(feet, step, lead);
        if slides {
            // One scrape of the sole is over before the next is asked for: another in between, and it never lets go.
            self.control.step_in(feet, Step { force: step.force * 0.8, ..step }, lead + 0.07);
        }
        true
    }

    /// Sends what was asked. Some ten times a second or more.
    pub fn tick(&mut self, now: f64) {
        if let Some(bench) = &mut self.bench {
            bench.tick(&mut self.control, now);
        }
        let _ = self.control.update();
    }

    pub fn benched(&mut self, on: bool) {
        if on == self.bench.is_some() {
            return;
        }
        match self.bench.take() {
            Some(old) => old.leaves(&mut self.control),
            None => self.bench = Bench::new(&mut self.control, self.rate, self.seed).inspect_err(|e| bevy::log::error!("the sound bench: {e}; it stays as it was")).ok(),
        }
    }

    pub fn has_bench(&self) -> bool {
        self.bench.is_some()
    }

    /// Whether the bench has it.
    pub fn bench_forge(&mut self, much: f32, way: [f32; 3], times: f32) -> bool {
        let known = self.way(real_space::FORGE).map(|w| (w, times));
        self.bench.as_mut().map(|b| b.forge(&mut self.control, much * times, way, known)).is_some()
    }

    pub fn bench_gate(&mut self, much: f32, way: [f32; 3], times: f32) -> bool {
        let known = self.way(real_space::GATE).map(|w| (w, times));
        self.bench.as_mut().map(|b| b.gate(&mut self.control, much * times, way, known)).is_some()
    }

    pub fn bench_happens(&mut self, what: &str, hard: f32, off: [f32; 3], now: f64) -> bool {
        let Some(its) = self.bench.as_mut().and_then(|b| b.happens(&mut self.control, what, hard, off, self.indoors, now)) else { return false };
        if let Some(id) = its {
            // The blow before was perhaps struck elsewhere.
            self.once.retain(|o| o.0 != id);
            self.leads_from(id, off);
        }
        true
    }

    /// The ears are so deep in the water, or in the air again.
    pub fn under(&mut self, deep: f32, pull: Option<f32>, swims: bool, times: f32) {
        if self.diver.is_none() && deep > 0.0 {
            self.diver = Diver::new(&mut self.control, self.rate, self.seed);
        }
        if let Some(diver) = &self.diver {
            diver.dives(&mut self.control, deep, pull, swims, loud(times));
        }
        if let Some(bench) = &mut self.bench {
            bench.wets(&mut self.control, deep > 0.0);
        }
    }

    pub fn utters(&mut self, who: usize, says: crate::voice::Says, much: f32, seed: u32, off: [f32; 3], times: f32) {
        if self.voices.is_none() {
            self.voices = Voices::new(&mut self.control, self.rate);
        }
        if let Some(voices) = &self.voices {
            voices.say(&mut self.control, who, says, much, seed, off, times, self.indoors);
        }
    }

    /// A tree cracks, falls or lands: how hard, how large it is, how long it falls, each 0 to 1.
    pub fn bench_tree(&mut self, what: &str, [hard, large, long]: [f32; 3], off: [f32; 3], times: f32, now: f64) -> bool {
        if let Some(bench) = &self.bench {
            bench.tells(what, [large, long]);
            // `long` of one that lands: whether it was the last that fell.
            if what == "tree_lands" && long > 0.5 {
                bench.ends("tree_falls");
            }
        }
        self.bench_happens(what, hard * times, off, now)
    }

    pub fn bench_swing(&mut self, fast: f32, weight: f32, times: f32) {
        if let Some(bench) = &mut self.bench {
            bench.swing(&mut self.control, fast, weight, times);
        }
    }

    pub fn bench_struck(&mut self, what: &str, turn: f32, times: f32) -> bool {
        self.bench.as_mut().is_some_and(|b| b.strikes(&mut self.control, what, turn, times))
    }

    pub fn bench_click(&mut self, kind: Click, times: f32, now: f64) {
        if let Some(bench) = &mut self.bench {
            bench.click(&mut self.control, kind, times, now);
        }
    }

    pub fn bench_skims(&mut self, skims: &crate::messages::Skims, times: f32) {
        let known = self.way(real_space::SKIMMER);
        if let Some(bench) = &mut self.bench {
            bench.skims(&mut self.control, skims, times, known);
        }
    }

    pub fn bench_ship(&mut self, e: &Engine, times: f32) {
        if let Some(bench) = &mut self.bench {
            bench.ship(&mut self.control, e, times);
        }
    }
}

/// How much of the surf is left when it blows so hard, 0 to 1.
pub(super) fn calmer(gale: f32) -> f32 {
    0.26 + 0.74 * gale
}

/// How loud each is, set beside ours (`side_by_side` below).
const RAIN: f32 = 0.21;
const ROOF: f32 = 0.30;
const WIND: f32 = 0.13;
const STEPS: f32 = 0.16;
/// Beside a step on the same ground.
const SLIDE: f32 = 1.55;
const FIRE: f32 = 1.70;
const FORGE: f32 = 1.9;
const COALS: f32 = 0.95;
const FALL: f32 = 1.27;
const BROOK: f32 = 0.46;
const SEA: f32 = 0.86;
const CRICKETS: f32 = 0.09;
const GULL: f32 = 0.42;
const SPLASH: f32 = 0.5;
const DRIP: f32 = 0.4;
const OAR: f32 = 0.5;
const DOOR: f32 = 0.14;
const CREAK: f32 = 0.32;
const TIMBER: f32 = 0.24;
const ROPE: f32 = 0.38;
const IRON: f32 = 0.42;
const KNOCK: f32 = 0.6;
const HULL: f32 = 0.85;
const BIRD: f32 = 0.22;
const OWL: f32 = 0.2;
/// How far a song carries: at this many metres it is a fifth as loud.
const REACH: f32 = 45.0;

/// A sound in some direction, `wide` radians to each side. How loud it is we know already, and how dull: above `clear` Hz
/// little of it arrives. The engine makes both of how far off a thing is, so it is told the distance that dulls it so,
/// and is made louder by what that distance took.
pub(super) fn somewhere(way: [f32; 3], wide: f32, level: f32, clear: f32) -> Place {
    const OFF: f32 = 4.0;
    // Its filter is steeper than ours was.
    let far = (((clear * 1.7).clamp(400.0, 16000.0) / 17000.0).ln() / 0.11f32.ln()).clamp(0.02, 1.4);
    let near = 1.0 / (1.0 + 3.2 * far * far + far);
    let sharp = (1.0 - wide / 1.6).clamp(0.05, 0.98);
    let long = way.iter().map(|v| v * v).sum::<f32>().sqrt();
    // Without a direction it is right ahead.
    let at = if long > 1e-3 && long.is_finite() { way.map(|v| v / long * OFF) } else { [0.0, 0.0, -OFF] };
    Place::at(at).reach(OFF / far).size(OFF * (1.0 / sharp - 1.0).sqrt() - 0.15).volume(loud(level / near))
}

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
    const ALL: Takes = Takes { rain: true, roof: true, wind: true, fire: true, steps: true, fall: true, brook: true, sea: true, crickets: true, gull: true, songs: true, water: true, things: true };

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
        Foot { what, gain: 0.55, way: [0.1, -1.0, 0.0], speed: 3.2, landed: false, wet: 0.0, part: Default::default() }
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
        // The last is what is heard with the engine there and no fall anywhere: air that stands still is not silence either.
        // It has to be the engine too, for its beginning throws our dice, and the same air then rustles differently.
        let no_fall = Takes { brook: true, ..Default::default() };
        let theirs = Takes { fall: true, ..Default::default() };
        let [foot, near, far, gone, still] = [(0.80, theirs), (0.29, theirs), (0.033, theirs), (0.0, theirs), (0.0, no_fall)].map(|(fall, takes)| {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 5, RATE as f32), 11);
            s.nature(takes);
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
        let folder = std::env::var("SIDE_BY_SIDE");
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
            // `ONLY=slide` for some of them.
            if std::env::var("ONLY").is_ok_and(|w| !name.contains(&w)) {
                return;
            }
            let mut ctx = s.ctx;
            let all = ctx.start_rendering_sync();
            let (l, r) = (all.get_channel_data(0), all.get_channel_data(1));
            // The first second is only fading in, but for what calls at once.
            let at_once = name.starts_with("gull") || name.starts_with("bird") || ["splash", "drip", "oar", "thing"].iter().any(|w| name.starts_with(w));
            let bytes: Vec<u8> = l.iter().zip(r).skip(if at_once { 0 } else { RATE }).flat_map(|(l, r)| [*l, *r]).flat_map(f32::to_le_bytes).collect();
            let level = |d: &[f32]| 10.0 * (d[if at_once { 0 } else { RATE }..].iter().map(|v| v * v).sum::<f32>() / (d.len() - RATE) as f32).max(1e-12).log10();
            println!("{name:22} {:6.1} {:6.1} dB", level(l), level(r));
            if let Ok(folder) = &folder {
                std::fs::write(format!("{folder}/{name}.f32"), bytes).unwrap();
            }
        };
        for engine in [false, true] {
            let whose = if engine { "engine" } else { "ours" };
            let new = |long: f64| {
                let mut s = Synth::new(OfflineAudioContext::new(2, (RATE as f64 * long) as usize, RATE as f32), 11);
                s.nature(if engine { ALL } else { Takes::default() });
                s.at(0.0);
                // What happens once happens at once, and would be lost in the fading in.
                if engine {
                    s.up_at_once();
                }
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
                    && let Some(n) = &mut s.nature
                    && let Some(sea) = n.sea
                {
                    for (i, size) in [0.9f32, 0.75, 1.05, 0.8].into_iter().enumerate() {
                        n.control.wave(sea, 3.4 + i as f64 * 7.5, size * (0.5 + 0.11 * air.gale));
                    }
                }
                write(&format!("{name}-{whose}"), s);
            }
            // One of each kind, 10 and 30 metres off, and the owl.
            for (name, kind, far) in (0..8).flat_map(|k| [(format!("bird{k}-10"), k, 10.0f32), (format!("bird{k}-30"), k, 30.0)]) {
                if !engine {
                    continue;
                }
                let mut s = new(9.0);
                s.air(Air { wave_due: f32::INFINITY, ..quiet });
                s.songs(&[Some(Perch { key: 1, kind, off: [far * 0.5, 6.0, -far * 0.86], eager: 1.0, hush: 1.0 })]);
                if let Some(n) = &mut s.nature {
                    let _ = n.control.update();
                    let id = n.birds[0].1;
                    n.control.call(id);
                }
                s.tick(0.0);
                write(&format!("{name}-{whose}"), s);
            }
            // A wood in the morning and one at night, for ears.
            for (name, dark) in [("wood-morning", 0.0), ("wood-night", 1.0)] {
                if !engine {
                    continue;
                }
                let mut s = new(41.0);
                s.air(Air { wave_due: f32::INFINITY, wind: 0.25, grass: 0.3, crickets: 0.7 * dark, ..quiet });
                let bird = |key: u32, kind: u8, turn: f32, far: f32| Some(Perch { key, kind, off: [turn.sin() * far, 7.0, -turn.cos() * far], eager: 0.9, hush: 0.0 });
                if dark > 0.0 {
                    s.songs(&[bird(1, 7, 0.9, 32.0)]);
                } else {
                    s.songs(&[bird(1, 0, 0.8, 14.0), bird(2, 3, -1.1, 22.0), bird(3, 5, 2.6, 12.0), bird(4, 2, -0.2, 34.0), bird(5, 4, 1.7, 40.0), bird(6, 6, -2.2, 27.0)]);
                }
                s.tick(0.0);
                write(&format!("{name}-{whose}"), s);
            }
            for (name, strength, off) in [("splash-oar", 0.22, [1.5, -1.0, -1.0]), ("splash-stone", 0.5, [2.0, -1.5, -4.0]), ("splash-jump", 2.0, [0.3, -1.4, -0.5]), ("splash-dolphin", 1.5, [15.0, -2.0, -30.0])] {
                let mut s = new(4.0);
                s.air(Air { wave_due: f32::INFINITY, ..quiet });
                // Ours need the first second to come up; the engine's are told now or never.
                if !engine {
                    s.at(1.05);
                }
                s.splash(strength, off);
                s.tick(0.0);
                write(&format!("{name}-{whose}"), s);
            }
            // Close by, as loud as the game says it; the doors at arm's length, the boat and the iron some steps off.
            for (name, what, loud, off, reach) in [
                ("thing-door", "door_shut", 0.5, [0.5, -0.3, -1.6], 7.0f32), ("thing-door-far", "door_shut", 0.5, [4.0, -0.3, -9.0], 7.0), ("thing-creak", "creak", 0.3, [0.5, -0.3, -1.3], 7.0),
                ("thing-timber", "timber", 0.4, [1.0, -1.5, -4.0], 4.0), ("thing-rig", "rig", 0.2, [0.5, 3.0, -4.0], 5.0), ("thing-clang", "clang", 0.6, [0.4, -0.2, -1.4], 9.0),
                ("thing-anvil", "anvil", 0.6, [0.4, -0.7, -1.2], 9.0), ("thing-drip", "drip", 0.7, [2.0, -1.5, -5.0], 14.0),
            ] {
                let mut s = new(4.0);
                s.air(Air { wave_due: f32::INFINITY, ..quiet });
                if !engine {
                    s.at(1.05);
                }
                let far = off.iter().map(|v| v * v).sum::<f32>().sqrt();
                s.happens(what, loud, off, (loud / (1.0 + (far / reach).powi(2)), off.map(|v| v / far)));
                s.tick(0.0);
                write(&format!("{name}-{whose}"), s);
            }
            for (name, what, gain) in [("drip", "drip", 0.6), ("oar-pull", "oar", 0.5), ("oar-lift", "oar", 0.32)] {
                let mut s = new(3.0);
                s.air(Air { wave_due: f32::INFINITY, ..quiet });
                // Ours need the first second to come up; the engine's are told now or never.
                if !engine {
                    s.at(1.05);
                }
                s.play(what, gain, [0.4, -0.6, -0.5]);
                s.tick(0.0);
                write(&format!("{name}-{whose}"), s);
            }
            {
                let mut s = new(20.0);
                s.air(Air { wave_due: f32::INFINITY, wind: 0.3, ..quiet });
                s.hum("hull", 0.5, [0.0, -1.0, -0.2]);
                s.tick(0.0);
                write(&format!("hull-{whose}"), s);
            }
            for (name, what) in [("hum-forge", "forge"), ("hum-coals", "coals")] {
                let mut s = new(12.0);
                s.air(Air { wave_due: f32::INFINITY, ..quiet });
                s.hum(what, 0.8, [0.3, -0.3, -0.9]);
                for n in 0..290 {
                    s.tick(n as f64 * 0.04);
                }
                write(&format!("{name}-{whose}"), s);
            }
            for what in ["slide_sand", "slide_grass", "slide_dirt", "slide_stone", "slide_wood"] {
                let mut s = new(4.0);
                s.air(Air { wave_due: f32::INFINITY, ..quiet });
                for n in 0..14 {
                    s.step_at(Foot { speed: 6.0, ..feet(what) }, 1.05 + n as f64 * 0.14);
                }
                write(&format!("{what}-{whose}"), s);
            }
            for (name, gain) in [("gull-near", 0.7), ("gull-far", 0.15)] {
                let mut s = new(6.0);
                s.air(Air { wave_due: f32::INFINITY, ..quiet });
                // Ours need the first second to come up; the engine's are told now or never.
                if !engine {
                    s.at(1.05);
                }
                s.play("gull", gain, [0.5, 0.5, -0.7]);
                s.tick(0.0);
                write(&format!("{name}-{whose}"), s);
            }
            {
                let mut s = new(9.0);
                s.air(Air { wave_due: f32::INFINITY, crickets: 0.8, ..quiet });
                for n in 0..220 {
                    s.tick(n as f64 * 0.04);
                }
                write(&format!("crickets-{whose}"), s);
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
                    let foot = Foot { what, gain: 0.35 + speed * 0.06, way: [if n % 2 == 0 { 0.15 } else { -0.15 }, -1.0, 0.0], speed, landed: false, wet, part: Default::default() };
                    s.step_at(foot, when);
                }
                s.at(0.0);
                s.tick(0.0);
                write(&format!("step-{name}-{whose}"), s);
            }
        }
    }

    /// As loud as the ear has it, an eighth of a second at a time: what is usual, and the loudest.
    fn heard(s: Synth<OfflineAudioContext>) -> (f32, f32) {
        let mut ctx = s.ctx;
        let all = ctx.start_rendering_sync();
        let both: Vec<f32> = all.get_channel_data(0).iter().zip(all.get_channel_data(1)).map(|(l, r)| ((l * l + r * r) / 2.0).sqrt().copysign(l + r)).collect();
        let mut parts: Vec<f32> = both[RATE * 2..].chunks(RATE / 8).map(super::super::bench::tests::by_ear).collect();
        parts.sort_by(f32::total_cmp);
        (parts[parts.len() / 2], parts[parts.len() - 1])
    }

    /// The sea so near, with waves as big as they break there by themselves on a quiet night, or without.
    fn sea_at(near: f32, waves: bool, gale: f32) -> (f32, f32) {
        let long = 34.0;
        let mut s = Synth::new(OfflineAudioContext::new(2, (RATE as f64 * long) as usize, RATE as f32), 11);
        s.nature(ALL);
        s.at(0.0);
        s.up_at_once();
        s.air(Air { sea: near, sea_way: [0.0, -0.2, -1.0], sea_wide: 0.6, wave_due: f32::INFINITY, gale, ..Air::default() });
        s.tick(0.0);
        if waves && let Some(n) = &mut s.nature && let Some(sea) = n.sea {
            for (i, size) in [0.9f32, 0.75, 1.0, 0.8].into_iter().enumerate() {
                n.control.wave(sea, 3.4 + i as f64 * 7.5, size * (0.04 + 0.57 * gale));
            }
        }
        heard(s)
    }

    fn walked(what: &'static str, speed: f32) -> (f32, f32) {
        let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 8, RATE as f32), 11);
        s.nature(ALL);
        s.at(0.0);
        s.up_at_once();
        s.air(Air { wave_due: f32::INFINITY, ..Air::default() });
        for n in 0..10 {
            s.step_at(Foot { what, gain: 0.35 + speed * 0.06, way: [if n % 2 == 0 { 0.15 } else { -0.15 }, -1.0, 0.0], speed, landed: false, wet: 0.0, part: Default::default() }, 2.1 + n as f64 * 0.55);
        }
        s.at(0.0);
        s.tick(0.0);
        heard(s)
    }

    /// Note 135: a quiet sea lies under one's own steps on the sand; a wave that breaks at one's feet is about as loud as one.
    #[test]
    fn a_quiet_sea_lies_under_a_step() {
        for near in [0.0, 0.1, 0.3, 0.6, 0.97] {
            let ((flat, _), (with, top), (_, gale)) = (sea_at(near, false, 0.0), sea_at(near, true, 0.0), sea_at(near, true, 1.0));
            println!("sea {near:4}: without waves {flat:.1}, with them {with:.1}, a wave breaks {top:.1}, in a gale {gale:.1}");
        }
        let (step, (usual, breaks), (_, storm)) = (walked("step_sand", 1.6).1, sea_at(0.97, true, 0.0), sea_at(0.97, true, 1.0));
        assert!(usual < step - 6.0 && breaks < step + 4.0, "a step {step}, the sea {usual}, a wave {breaks}");
        assert!(storm > breaks + 9.0, "in a storm {storm}, on a quiet night {breaks}");
        for (what, speed) in [("step_sand", 1.6), ("step_sand", 4.0), ("step_grass", 1.6), ("step_wood", 1.6)] {
            println!("{what} {speed}: {:.1}", walked(what, speed).1);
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
        let mut n = Nature { control, into: ctx.create_gain(), clear: ctx.create_gain(), diver: None, wanted: Default::default(), rain: None, roof: None, wind: None, feet: None, fire: None, forge: None, coals: None, fall: None, brook: None, sea: None, crest: f64::NEG_INFINITY, crickets: None, gull: None, hull: None, count: 0, windy: 0.0, ways: None, once: Vec::new(), birds: Vec::new(), still: 100.0, indoors: 0.0, space: Space::OpenAir, bench: None, voices: None, storm: Storm::default(), rings: Rings::default(), shards: Shards::default(), rate: RATE as f32, seed: 5 };
        let mut took = Vec::new();
        let mut out = [0.0f32; 256];
        for block in 0..RATE * 20 / 128 {
            if block % 19 == 0 {
                n.air(&Air { fall: 0.5, brook: 0.5, wave: 1.0, wave_due: 2.0, ..storm() }, ALL, if block > 3000 { 1.0 } else { 0.0 }, block as f64 * 128.0 / RATE as f64, |_| 1.0);
                n.tick(0.0);
            }
            if block % 130 == 0 {
                n.step(Foot { wet: 1.0, ..feet("step_dirt") }, 1.0);
            }
            let from = Instant::now();
            mixer.render(&mut out);
            took.push(from.elapsed().as_secs_f64() * 1e3);
        }
        took.sort_by(f64::total_cmp);
        let at = |k: f64| took[((took.len() - 1) as f64 * k) as usize];
        println!("a block of 2.67 ms: mean {:.3}, half {:.3}, 99 of 100 {:.3}, 999 of 1000 {:.3}, worst {:.3} ms", took.iter().sum::<f64>() / took.len() as f64, at(0.5), at(0.99), at(0.999), at(1.0));
    }
}
