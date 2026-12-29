#![forbid(unsafe_code)]
//! Live generated nature sounds for Bevy.
//!
//! A sound is a component. With a [`Transform`] it comes from that spot; without one it is all around.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_nature_sound::*;
//!
//! App::new()
//!     .add_plugins((DefaultPlugins, NatureSoundPlugin::default()))
//!     .add_systems(Startup, |mut commands: Commands| {
//!         commands.spawn((Camera3d::default(), NatureListener));
//!         commands.spawn((NatureSound::fire(), Transform::from_xyz(4.0, 0.0, -2.0)));
//!         commands.spawn(NatureSound::rain());
//!     })
//!     .run();
//! ```
mod device;
mod walk;

use bevy::{platform::collections::HashMap, prelude::*, time::Real, transform::TransformSystems};
use device::Device;
pub use nature_sound::{self as core, packs, CueKind, Fire, Hearing, Motion, Rain, RainOn, Sound, Space, Step, Surface, Wind};
use nature_sound::{Bank, Config, Control, Cue, Listener, Mixer, Place, PlayError, SoundId};
use std::sync::{Arc, Mutex, PoisonError};
pub use walk::WalkSteps;

/// Adds nature sounds to an app.
#[derive(Clone, Debug)]
pub struct NatureSoundPlugin {
    /// The packs this game uses. All of them unless you say otherwise.
    pub packs: Vec<&'static [u8]>,
    /// The same seed and the same game give the same sound.
    pub seed: u32,
    /// Sounds worked on at once. The quietest beyond this wait silently.
    pub max_active: usize,
    /// Quiet background air, 0..1, so that gaps are never dead silent.
    pub air: f32,
    pub output: SoundOutput,
}

impl Default for NatureSoundPlugin {
    fn default() -> Self {
        let c = Config::default();
        NatureSoundPlugin { packs: vec![packs::RAIN, packs::WIND, packs::FIRE, packs::FOOTSTEPS], seed: c.seed, max_active: c.max_active, air: c.air, output: SoundOutput::default() }
    }
}

/// Where the sound goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SoundOutput {
    /// The computer's current sound device. If it is unplugged, the next one takes over.
    #[default]
    Device,
    /// Into [`CapturedSound`] and not to the speakers, for recordings and tests.
    Capture,
}

/// The sound made so far with [`SoundOutput::Capture`]: left, right, left, right... at 48 kHz.
#[derive(Resource, Default, Debug)]
pub struct CapturedSound(pub Vec<f32>);

/// A nature sound. Change it at any time and the sound glides there.
#[derive(Component, Clone, Copy, Debug, PartialEq, Deref, DerefMut)]
#[require(SoundSettings)]
pub struct NatureSound(pub Sound);

impl NatureSound {
    pub fn rain() -> Self {
        Self(Sound::Rain(Rain::default()))
    }
    pub fn wind() -> Self {
        Self(Sound::Wind(Wind::default()))
    }
    pub fn fire() -> Self {
        Self(Sound::Fire(Fire::default()))
    }
    /// Someone's feet. Silent until a [`Footstep`] says that one has landed, or add [`WalkSteps`] to have
    /// that done for you.
    pub fn feet() -> Self {
        Self(Sound::Feet)
    }
    /// Footsteps that go on by themselves at a steady pace, wherever this is.
    pub fn walker(step: Step) -> Self {
        Self(Sound::Walker(step))
    }
}

/// How a [`NatureSound`] is heard.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SoundSettings {
    /// 0..1.
    pub volume: f32,
    /// How far it carries, in metres. It is clearly far away there, and silent at four times this.
    pub reach: f32,
    /// Size of the source in metres. Inside it, the sound surrounds you.
    pub size: f32,
    /// How much is between it and the listener: 0 nothing, 1 a thick wall. Your game decides, for example
    /// with a ray cast.
    pub blocked: f32,
}
impl Default for SoundSettings {
    fn default() -> Self {
        SoundSettings { volume: 0.8, reach: 25.0, size: 0.5, blocked: 0.0 }
    }
}

/// The ears. Put it on the camera, or on the player.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(Transform)]
pub struct NatureListener;

/// The surroundings, and the volume of everything.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Soundscape {
    pub space: Space,
    /// 0..1.
    pub volume: f32,
    /// Fades out and freezes every sound, and later carries on from the same moment.
    pub paused: bool,
    /// What the player listens with. Headphones let them hear ahead, behind, above and below.
    pub hearing: Hearing,
}
impl Default for Soundscape {
    fn default() -> Self {
        Soundscape { space: Space::OpenAir, volume: 0.8, paused: false, hearing: Hearing::Headphones }
    }
}

/// Tells an entity with [`NatureSound::feet`] that a foot has landed. [`WalkSteps`] writes these too, so
/// anything can listen for them, such as dust or an enemy's hearing.
#[derive(Message, Clone, Copy, Debug)]
pub struct Footstep {
    pub entity: Entity,
    pub step: Step,
}

/// A single step that belongs to nobody in particular.
#[derive(Message, Clone, Copy, Debug)]
pub struct FootstepAt {
    pub at: Vec3,
    pub step: Step,
}

/// Pops a log in a fire, 0..1 loud.
#[derive(Message, Clone, Copy, Debug)]
pub struct PopLog {
    pub entity: Entity,
    pub loudness: f32,
}

/// Something is heard right now: a step of a [`NatureSound::walker`] or a log popping in a fire.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct SoundCue {
    pub entity: Entity,
    pub kind: CueKind,
}

/// The systems of this plugin, in [`PostUpdate`] after transforms have settled.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NatureSoundSystems;

struct Playing {
    id: SoundId,
    sound: Sound,
    place: Place,
}

/// Adds packs while the game runs, and shows how busy the engine is.
#[derive(Resource)]
pub struct NatureAudio {
    config: Config,
    bank: Bank,
    engine: Mutex<Control>,
    mixer: Arc<Mutex<Mixer>>,
    playing: HashMap<Entity, Playing>,
    /// Cues that have been made but not heard yet.
    ahead: Vec<Cue>,
    missing: Vec<&'static str>,
    /// The surroundings the engine knows about, so that only changes are sent.
    scape: Option<Soundscape>,
}

impl NatureAudio {
    fn new(config: Config, bank: Bank) -> Self {
        let (control, mixer) = nature_sound::engine(config, bank.clone());
        NatureAudio { config, bank, engine: Mutex::new(control), mixer: Arc::new(Mutex::new(mixer)), playing: HashMap::default(), ahead: vec![], missing: vec![], scape: None }
    }

    fn control(&mut self) -> &mut Control {
        self.engine.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts over at another sample rate, because the new sound device cannot do the old one.
    fn restart(&mut self, sample_rate: u32) {
        *self = NatureAudio::new(Config { sample_rate, ..self.config }, std::mem::take(&mut self.bank));
    }

    /// Adds a pack, for example one that only this level needs. Sounds waiting for it start by themselves.
    pub fn add_pack(&mut self, pack: &[u8]) -> Result<(), core::PackError> {
        self.bank.add(pack)?;
        let bank = self.bank.clone();
        self.control().bank = bank;
        self.missing.clear();
        Ok(())
    }

    /// Sounds that are playing now.
    pub fn len(&self) -> usize {
        self.playing.len()
    }

    pub fn is_empty(&self) -> bool {
        self.playing.is_empty()
    }

    fn start(&mut self, sound: Sound, place: Place) -> Option<SoundId> {
        match self.control().play(sound, place) {
            Ok(id) => Some(id),
            Err(PlayError::NeedsPack(p)) => {
                if !self.missing.contains(&p) {
                    self.missing.push(p);
                    error!("a sound needs the pack \"{p}\"; add it to NatureSoundPlugin::packs or with NatureAudio::add_pack");
                }
                None
            }
            Err(PlayError::TooMany) => None, // tried again next frame
        }
    }
}

impl Plugin for NatureSoundPlugin {
    fn build(&self, app: &mut App) {
        let mut bank = Bank::new();
        for p in &self.packs {
            if let Err(e) = bank.add(p) {
                error!("{e}");
            }
        }
        let mut config = Config { seed: self.seed, max_active: self.max_active, air: self.air, ..Config::default() };
        let device = match self.output {
            SoundOutput::Device => Some(Device::default()),
            SoundOutput::Capture => None,
        };
        if let Some(rate) = device.as_ref().and_then(|_| device::usual_rate()) {
            config.sample_rate = rate;
        }
        match device {
            Some(d) => app.insert_non_send(d),
            None => app.init_resource::<CapturedSound>(),
        };
        app.insert_resource(NatureAudio::new(config, bank))
            .init_resource::<Soundscape>()
            .add_message::<Footstep>()
            .add_message::<FootstepAt>()
            .add_message::<PopLog>()
            .add_message::<SoundCue>()
            .add_systems(PostUpdate, (walk::walk, device::keep_open, listen, sync, hits, cues, device::without_device).chain().in_set(NatureSoundSystems).after(TransformSystems::Propagate));
    }
}

fn listen(mut audio: ResMut<NatureAudio>, scape: Res<Soundscape>, ears: Query<&GlobalTransform, With<NatureListener>>, mut warned: Local<bool>) {
    if let Some(t) = ears.iter().next() {
        audio.control().listener(Listener { at: t.translation().into(), forward: (*t.forward()).into(), up: (*t.up()).into() });
    } else if !*warned && audio.playing.values().any(|p| p.place.at.is_some()) {
        *warned = true;
        warn!("nobody is listening: put NatureListener on the camera, or sounds are heard from the origin");
    }
    if audio.scape != Some(*scape) {
        audio.scape = Some(*scape);
        let c = audio.control();
        c.space(scape.space);
        c.volume(scape.volume);
        c.pause(scape.paused);
        c.hearing(scape.hearing);
    }
}

fn sync(mut audio: ResMut<NatureAudio>, sounds: Query<(Entity, &NatureSound, &SoundSettings, Option<&GlobalTransform>)>) {
    let audio = &mut *audio;
    let control = audio.engine.get_mut().unwrap_or_else(PoisonError::into_inner);
    audio.playing.retain(|&e, p| {
        let there = sounds.contains(e);
        if !there {
            control.stop(p.id);
        }
        there && control.is_playing(p.id)
    });
    for (e, &NatureSound(sound), s, at) in &sounds {
        let place = Place { at: at.map(|t| t.translation().into()), volume: s.volume, reach: s.reach, size: s.size, blocked: s.blocked };
        if let Some(p) = audio.playing.get_mut(&e) {
            let control = audio.engine.get_mut().unwrap_or_else(PoisonError::into_inner);
            if std::mem::discriminant(&p.sound) == std::mem::discriminant(&sound) {
                if p.sound != sound {
                    p.sound = sound;
                    control.set(p.id, sound);
                }
                if p.place != place {
                    p.place = place;
                    control.place(p.id, place);
                }
                continue;
            }
            // another kind of sound altogether: the old one fades out while the new one starts
            control.stop(p.id);
            audio.playing.remove(&e);
        }
        if let Some(id) = audio.start(sound, place) {
            audio.playing.insert(e, Playing { id, sound, place });
        }
    }
}

fn hits(mut audio: ResMut<NatureAudio>, mut steps: MessageReader<Footstep>, mut single: MessageReader<FootstepAt>, mut pops: MessageReader<PopLog>) {
    for s in steps.read() {
        if let Some(id) = audio.playing.get(&s.entity).map(|p| p.id) {
            audio.control().step(id, s.step);
        }
    }
    for s in single.read() {
        if s.at.is_finite() {
            let _ = audio.control().step_at(Place::at(s.at.into()), s.step);
        }
    }
    for p in pops.read() {
        if let Some(id) = audio.playing.get(&p.entity).map(|p| p.id) {
            audio.control().pop(id, p.loudness);
        }
    }
}

fn cues(mut audio: ResMut<NatureAudio>, mut out: MessageWriter<SoundCue>) {
    let audio = &mut *audio;
    let control = audio.engine.get_mut().unwrap_or_else(PoisonError::into_inner);
    audio.ahead.extend(control.update());
    let now = control.time();
    audio.ahead.retain(|c| {
        if c.at > now {
            return true;
        }
        if let Some((&entity, _)) = audio.playing.iter().find(|(_, p)| p.id == c.id) {
            out.write(SoundCue { entity, kind: c.kind });
        }
        false
    });
}

fn real_seconds(time: Option<&Time<Real>>) -> f32 {
    time.map_or(0.0, |t| t.delta_secs().min(0.25))
}
