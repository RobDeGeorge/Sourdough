//! Mindtide: a world to walk around in.
//!
//! One plugin per concern. They meet only through `AppState`, the `ToGame` /
//! `ToUi` messages and `PlayerIntent`, so each can change on its own.

mod area;
#[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
mod autotest;
mod interaction;
#[cfg(not(target_arch = "wasm32"))]
mod journal;
#[cfg(not(target_arch = "wasm32"))]
mod leaving;
mod messages;
mod player;
mod recipes;
mod state;
mod switches;
mod ui;
mod world;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;

fn main() -> AppExit {
    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(AssetPlugin {
            meta_check: AssetMetaCheck::Never,
            // Files are watched for changes while building the game, not while playing it.
            watch_for_changes_override: Some(cfg!(all(debug_assertions, not(target_arch = "wasm32")))),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(window()),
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
        .add_plugins(world::physics())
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
    {
        app.add_plugins((journal::JournalPlugin, world::rounds::RoundsPlugin));
        if world::offscreen::asked() {
            app.add_plugins(world::offscreen::OffscreenPlugin);
        }
    }

    #[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
    app.add_plugins(autotest::AutotestPlugin);

    let exit = app.run();
    #[cfg(not(target_arch = "wasm32"))]
    let exit = leaving::wait_for_the_driver(exit);
    exit
}

#[cfg(target_arch = "wasm32")]
fn window() -> Window {
    Window {
        title: "Mindtide".into(),
        canvas: Some("#mindtide-canvas".into()),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: false,
        ..default()
    }
}

/// `--full` starts it over the whole screen; F11 goes there and back.
#[cfg(not(target_arch = "wasm32"))]
fn window() -> Window {
    use bevy::window::{MonitorSelection, PresentMode, WindowMode, WindowResolution};
    Window {
        title: "Mindtide".into(),
        name: Some("mindtide".into()),
        resolution: WindowResolution::new(1280, 720),
        mode: if std::env::args().any(|a| a == "--full") { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed },
        // Waits for the screen, so nothing tears. `AutoVsync` would tear when a frame is late.
        present_mode: if world::rounds::asked() { PresentMode::AutoNoVsync } else { PresentMode::Fifo },
        ..default()
    }
}
