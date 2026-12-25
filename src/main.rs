mod meta;
mod player;
mod sky;
mod water;
mod world;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;

fn main() {
    let biome_meta = meta::load_meta_from_bridge();

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.06, 0.06, 0.12)))
        .insert_resource(biome_meta)
        .init_resource::<player::InteractionState>()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Mindtide — Twinmoon Cove".into(),
                        canvas: Some("#mindtide-canvas".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: false,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(MaterialPlugin::<water::OceanMaterial>::default())
        .add_systems(
            Startup,
            (
                sky::setup_sky_and_ocean,
                world::setup_world,
                player::setup_player,
            ),
        )
        .add_systems(
            Update,
            (
                sky::sync_sky_to_camera,
                sky::animate_stardust_ring,
                sky::animate_floating_embers,
                sky::animate_ocean,
                world::animate_world_lights,
                player::player_controls,
            ),
        )
        .run();
}
