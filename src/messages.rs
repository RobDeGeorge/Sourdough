//! Everything the game and its interface say to each other.
//!
//! The browser page and the desktop UI both speak these two types, so neither
//! needs to know how the game works inside. `web/index.html` holds the other
//! end of the JSON form: change both together.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Interface -> game.
#[derive(Message, Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToGame {
    /// A panel opened or closed.
    Panel { open: bool },
    Teleport { pos: [f32; 3], target: [f32; 3] },
    ReturnToSpawn,
    ToggleMode,
    Bookmark,
    Settings {
        sensitivity: Option<f32>,
        fov_deg: Option<f32>,
    },
}

/// Game -> interface.
#[derive(Message, Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToUi {
    /// The world is ready to walk in.
    Ready,
    /// Loading cannot continue.
    Failed { message: String },
    /// Sent about ten times a second.
    Hud {
        mode: &'static str,
        pos: [f32; 3],
        target: [f32; 3],
        grounded: bool,
        nearby_id: Option<String>,
        nearby_name: Option<String>,
    },
    Interact { id: String },
    Bookmark { pos: [f32; 3], target: [f32; 3] },
}

pub struct MessagesPlugin;

impl Plugin for MessagesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ToGame>().add_message::<ToUi>();
    }
}
