//! Sounds made on the sound bench, played live. A sound is a small file of numbers
//! (`sound/bench/sounds/*.json`), and this turns it into samples. Only a layer of the kind `sample` plays recorded takes, which lie in that file.
//!
//! ```no_run
//! use sound_bench::{Patch, Player};
//! let patch = Patch::read(&std::fs::read_to_string("thruster.json").unwrap()).unwrap();
//! let mut player = Player::new(48000.0, 1);
//! player.load(&patch);
//! player.input("power", 0.8);          // whenever the game likes
//! player.start(0.0, 1.0);              // semitones up or down, loudness
//! let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
//! player.render(&mut left, &mut right); // in the audio callback: never asks for memory
//! player.stop();
//! ```
//! `load` makes ready what the sound's layers need. Turning a `kind` to `wave` or `plaits` while it plays is silent, unless that layer was
//! of that kind when it was loaded: load it anew, away from the audio thread.
//!
//! Many at once: `Pool` holds them all and works out no more than so many, the loudest where the player stands.
//!
//! `Band` plays a whole `Song` (`songs/*.json`) with these sounds; `Band::ahead` for the game.
//!
//! The bench's page and its MCP server run this same code as WebAssembly (`wasm.rs`), so what is heard there is what the game plays.
#![deny(unsafe_code)]
mod ahead;
mod bus;
mod dsp;
mod effects;
mod engines;
mod filters;
mod knobs;
mod layer;
mod patch;
mod player;
mod pool;
mod sample;
mod song;
mod stretch;
mod tables;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use knobs::{COUNT, INPUTS, Knob, LAYERS, SOURCES, find, knob, schema};
pub use patch::{Input, Patch, Print, Route, STACK, Stacked};
pub use player::{MOVERS, Player};
pub use pool::{Key, Pool};
pub use ahead::{Ahead, Copied};
pub use sample::Take;
pub use song::{Band, Song};
