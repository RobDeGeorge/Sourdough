//! What the app as a whole is doing.

use bevy::prelude::*;

use crate::messages::ToGame;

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

/// Whoever must first put something on the screen holds the world back: building it stops
/// everything else for seconds.
#[derive(Resource, Default)]
pub struct NotYet(pub bool);

/// How much to leave out so that a slow machine keeps up. The page measures and
/// decides; whoever draws something dear looks here.
///
/// 1: only the moon casts shadows. 2: and only close by. 3: nothing does.
#[derive(Resource, Default)]
pub struct Ease(pub u8);

fn take_it_easy(mut asked: MessageReader<ToGame>, mut ease: ResMut<Ease>) {
    for ask in asked.read() {
        if let ToGame::Ease { level } = ask {
            ease.0 = (*level).min(3);
        }
    }
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>().init_resource::<PanelOpen>().init_resource::<NotYet>().init_resource::<Ease>().add_systems(PreUpdate, take_it_easy);
    }
}

/// How the hop glass feels: `world/hop.rs`.
#[derive(Resource, Debug, Clone, Copy)]
pub struct Hop {
    /// This share of one's speed one keeps on arriving.
    pub keeps: f32,
    /// It comes back to the hand by itself, instead of a new one on its stand.
    pub returns: bool,
}

impl Default for Hop {
    fn default() -> Self {
        Self { keeps: 1.0, returns: false }
    }
}

/// Whose eyes one sees with on foot: one's own, or somebody's behind one or before one. `player/outside.rs`.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Eye {
    #[default]
    Own,
    Behind,
    Front,
}

impl Eye {
    pub fn next(self) -> Self {
        match self {
            Self::Own => Self::Behind,
            Self::Behind => Self::Front,
            Self::Front => Self::Own,
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Self::Own => "first person",
            Self::Behind => "third person",
            Self::Front => "from the front",
        }
    }
}
