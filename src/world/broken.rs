//! What breaking things sound like (note 110). `breaking.rs` tells what broke and how hard it was struck, the sounds are the bench's
//! (`src/ui/bench.rs`): a crack, then what falls down piece by piece.

use bevy::prelude::*;

use super::breaking::Broke;
use super::hearing::{HearingSystems, happens};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

pub struct BrokenPlugin;

impl Plugin for BrokenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, crash.in_set(HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

/// Whether the bench is there for it; else it is a heavy knock, as before.
pub(super) fn bench(switches: &Switches) -> bool {
    switches.on("sound_bench") && switches.on("sound_guns")
}

fn crash(switches: Res<Switches>, ear: Single<&Transform, With<PlayerCamera>>, mut broke: MessageReader<Broke>, mut ui: MessageWriter<ToUi>) {
    for one in broke.read().filter(|_| bench(&switches)) {
        ui.write(happens(&ear, one.sound, one.at, one.force, 14.0));
    }
}
