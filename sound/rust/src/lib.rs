#![forbid(unsafe_code)]
//! Nature sounds that are generated live, never played back.
//!
//! ```no_run
//! use nature_sound::*;
//! let mut bank = Bank::new();
//! bank.add(packs::FIRE)?;
//! let (mut control, mut mixer) = engine(Config::default(), bank);
//! let fire = control.play(Sound::Fire(Fire::default()), Place::at([4.0, 0.0, -2.0]))?;
//! // every frame, in the game:
//! control.listener(Listener::default());
//! for cue in control.update() { println!("{cue:?}"); }
//! // in the audio callback:
//! let mut buffer = [0.0; 512];
//! mixer.render(&mut buffer);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
mod bank;
mod dsp;
mod ears;
#[cfg(test)]
mod golden;
mod maker;
mod mixer;
pub mod rays;
mod route;
pub use route::Paths;
mod space;
mod voices;

/// The sound packs, ready to hand to [`Bank::add`]. Only the ones you mention end up in your program.
pub mod packs {
    pub const RAIN: &[u8] = include_bytes!("../packs/rain.nspk");
    pub const WIND: &[u8] = include_bytes!("../packs/wind.nspk");
    pub const FIRE: &[u8] = include_bytes!("../packs/fire.nspk");
    pub const SEA: &[u8] = include_bytes!("../packs/sea.nspk");
    pub const STREAM: &[u8] = include_bytes!("../packs/stream.nspk");
    pub const FALLS: &[u8] = include_bytes!("../packs/falls.nspk");
    pub const BIRDS: &[u8] = include_bytes!("../packs/birds.nspk");
    pub const OWL: &[u8] = include_bytes!("../packs/owl.nspk");
    pub const CRICKETS: &[u8] = include_bytes!("../packs/crickets.nspk");
    pub const GULL: &[u8] = include_bytes!("../packs/gull.nspk");
    pub const THINGS: &[u8] = include_bytes!("../packs/things.nspk");
    pub const FOOTSTEPS: &[u8] = include_bytes!("../packs/footsteps.nspk");
}

pub use bank::{Bank, PackError};
pub use mixer::{engine, Config, Control, Cue, Hearing, Listener, Mixer, Place, PlayError, SoundId};
pub use space::Space;
pub use voices::{BirdKind, Birds, Crickets, CueKind, Event, Falls, Fire, Guest, FIRST, Gull, Laps, Matter, Motion, Owl, Rain, RainOn, Sea, Sound, Step, Stream, Surface, Wind};
