//! What the app as a whole is doing.

use bevy::prelude::*;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppState {
    /// Reading the area description.
    #[default]
    Loading,
    /// Spawning the area and its colliders.
    Building,
    /// The player is in the world.
    Playing,
}

/// True while a menu, dialogue or other panel has the player's attention.
/// The world keeps moving; the player does not.
#[derive(Resource, Default)]
pub struct PanelOpen(pub bool);

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>().init_resource::<PanelOpen>();
    }
}
