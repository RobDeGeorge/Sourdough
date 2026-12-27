//! Mindtide: a world to walk around in.
//!
//! One plugin per concern. They meet only through `AppState`, the `ToGame` /
//! `ToUi` messages and `PlayerIntent`, so each can change on its own.

mod area;
#[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
mod autotest;
mod interaction;
mod messages;
mod player;
mod recipes;
mod state;
mod switches;
mod ui;
mod world;

use avian3d::prelude::PhysicsPlugins;
use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;

fn main() -> AppExit {
    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(AssetPlugin {
            meta_check: AssetMetaCheck::Never,
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: "Mindtide".into(),
                canvas: Some("#mindtide-canvas".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: false,
                // Measuring: as many frames as the machine can make.
                present_mode: if std::env::var("MINDTIDE_SURVEY").is_ok() { bevy::window::PresentMode::AutoNoVsync } else { default() },
                ..default()
            }),
            ..default()
        });
    #[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
    let plugins = if autotest::blind() { autotest::without_drawing(plugins) } else { plugins };
    #[cfg(not(target_arch = "wasm32"))]
    let plugins = if world::offscreen::asked() {
        plugins
            .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, ..default() })
            .disable::<bevy::winit::WinitPlugin>()
    } else {
        plugins
    };
    app.insert_resource(ClearColor(Color::srgb(0.06, 0.06, 0.12)))
        .add_plugins(plugins)
        .add_plugins(PhysicsPlugins::default())
        .add_plugins((
            state::StatePlugin,
            messages::MessagesPlugin,
            switches::SwitchPlugin,
            area::AreaPlugin,
            world::WorldPlugin,
            player::PlayerPlugin,
            interaction::InteractionPlugin,
            ui::UiPlugin,
        ));

    #[cfg(not(target_arch = "wasm32"))]
    if world::offscreen::asked() {
        app.add_plugins(world::offscreen::OffscreenPlugin);
    }

    #[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
    app.add_plugins(autotest::AutotestPlugin);

    app.run()
}
