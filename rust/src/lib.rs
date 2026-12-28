#![forbid(unsafe_code)]
//! Nature sounds that are generated live, never played back.
//!
//! ```no_run
//! use nature_sound::*;
//! let mut bank = Bank::new();
//! bank.add(&std::fs::read("packs/fire.nspk")?)?;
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
#[cfg(test)]
mod golden;
mod maker;
mod mixer;
mod space;
mod voices;

pub use bank::{Bank, PackError};
pub use mixer::{engine, Config, Control, Cue, Listener, Mixer, Place, PlayError, SoundId};
pub use space::Space;
pub use voices::{CueKind, Fire, Rain, RainOn, Sound, Step, Surface, Wind};
