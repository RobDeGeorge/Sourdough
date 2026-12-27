//! How shapes lie on the card. Bevy puts them together in blocks, and when one is full it makes a larger one and
//! copies everything over, all in one picture: walking over a large land, where new shapes come all the time, that
//! picture is late. Blocks that never grow need no copying. Things in different blocks cannot be drawn with one
//! command, though, and that costs more than it wins, unless the processor writes the draw lists: so both or neither.
//!
//! 27 December, the same minute on foot over the island: 7.8 ms and 1 to 3 pictures over 33 ms as Bevy does it,
//! 9.2 to 11.1 ms with small blocks alone, 6.8 to 7.0 ms and none late with both, four times out of four, and 500 MB less on the card. The lists alone: 7.0 ms,
//! none late in one walk, and 245 MB more than both.
//!
//! Switch `blocks`, read when the game starts. For measuring, MINDTIDE_ROOM=<megabytes> and MINDTIDE_DIRECT=2 set
//! either alone.

use bevy::prelude::*;
use bevy::render::{RenderApp, mesh::allocator::MeshAllocatorSettings};

use super::survey::asked;
use crate::switches::Switches;

/// Megabytes. With 32 pictures came late again.
const ROOM: f32 = 16.0;

pub struct BlocksPlugin;

impl Plugin for BlocksPlugin {
    fn build(&self, app: &mut App) {
        let on = app.world().get_resource::<Switches>().is_some_and(|s| s.on("blocks"));
        let Some(room) = asked("room").or(on.then_some(ROOM)) else { return };
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(settings(room));
        }
    }
}

fn settings(room: f32) -> MeshAllocatorSettings {
    let bytes = (room.clamp(1.0, 512.0) as u64) << 20;
    let mut settings = MeshAllocatorSettings::default();
    (settings.min_slab_size, settings.max_slab_size) = (bytes, bytes);
    settings
}

/// Does the processor write the draw lists? Asked whenever an area is built.
pub fn lists(switches: &Switches) -> bool {
    switches.on("blocks") || std::env::var("MINDTIDE_DIRECT").is_ok_and(|how| how == "2")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_never_grows() {
        let s = settings(ROOM);
        assert_eq!((s.min_slab_size, s.max_slab_size), (16 << 20, 16 << 20));
    }

    #[test]
    fn both_or_neither() {
        assert!(lists(&Switches::with(&["blocks"])) && !lists(&Switches::with(&["island"])));
    }
}
