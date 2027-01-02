//! Mindtide: a world to walk around in.
//!
//! One plugin per concern. They meet only through `AppState`, the `ToGame` /
//! `ToUi` messages and `PlayerIntent`, so each can change on its own.

#[cfg(not(target_arch = "wasm32"))]
mod again;
mod area;
mod bag;
mod bolt;
#[cfg(not(target_arch = "wasm32"))]
mod cores;
mod dev;
mod feel;
mod health;
#[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
mod autotest;
#[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
mod sieve;
mod graphics;
#[cfg(not(target_arch = "wasm32"))]
mod hands;
mod interaction;
#[cfg(not(target_arch = "wasm32"))]
mod journal;
#[cfg(not(target_arch = "wasm32"))]
mod leaving;
mod memory;
#[cfg(feature = "measure")]
mod measure;
mod messages;
mod player;
mod ready;
mod recipes;
mod rings;
#[cfg(test)]
mod shaders;
mod state;
mod switches;
#[cfg(not(target_arch = "wasm32"))]
mod telemetry;
mod tries;
mod ui;
mod voice;
mod world;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;

fn main() -> AppExit {
    // Trial only: the machines that draw pictures ask for one; a blind walk has none to give.
    if std::env::var("MINDTIDE_BLIND").is_ok() {
        // Trial only: the highest memory so far, and what is held now.
        std::thread::spawn(|| {
            let at = |said: &str, what: &str| said.lines().find(|l| l.starts_with(what)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) / 1024;
            let mut told = 0;
            for n in 1.. {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let most = at(&std::fs::read_to_string("/proc/self/status").unwrap_or_default(), "VmHWM");
                if most > told + if told > 4000 { 60 } else { 900 } {
                    told = most;
                    println!("FAIL mem {}s: most {most} now 0", n / 2);
                }
            }
        });
        // Nothing else runs yet.
        unsafe {
            std::env::remove_var("MINDTIDE_OFFSCREEN");
            std::env::remove_var("MINDTIDE_SHOTS");
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    again::if_there_is_no_card();
    // Films and photos look for a broken shader in the log by the words of our own check, so it stays in them (vendor/wesl/MINDTIDE.md).
    #[cfg(all(feature = "autotest", not(target_arch = "wasm32")))]
    wesl::keep_the_check();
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
    // Only where there is a loader to work behind.
    #[cfg(not(target_arch = "wasm32"))]
    let plugins = if ui::unattended() { plugins } else { plugins.set(hands::pools()) };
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

    // Models that were handed out while the game ran: `ui/desktop/build.rs`.
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(made) = ui::made_folder() {
        app.register_asset_source("made", bevy::asset::io::AssetSourceBuilder::platform_default(&made.to_string_lossy(), None));
    }

    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(world::over_time::Maker::default());

    app.insert_resource(ClearColor(Color::srgb(0.06, 0.06, 0.12)))
        .add_plugins(plugins)
        .add_plugins(world::physics())
        .add_plugins((
            state::StatePlugin,
            messages::MessagesPlugin,
            switches::SwitchPlugin,
            feel::FeelPlugin,
            health::HealthPlugin,
            area::AreaPlugin,
            world::WorldPlugin,
            player::PlayerPlugin,
            interaction::InteractionPlugin,
            ui::UiPlugin,
        ));
    #[cfg(feature = "measure")]
    app.add_plugins(measure::MeasurePlugin);

    #[cfg(not(target_arch = "wasm32"))]
    {
        app.add_plugins((memory::MemoryPlugin, cores::CoresPlugin, ready::ReadyPlugin, journal::JournalPlugin, telemetry::TelemetryPlugin, world::rounds::RoundsPlugin));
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
        title: "Sourdough".into(),
        canvas: Some("#mindtide-canvas".into()),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: false,
        ..default()
    }
}

/// Always a window at first. `--full`, or having left it over the whole screen, takes it there
/// once something has been drawn (`window_size` in `ui/desktop/mod.rs`); F11 goes there and back.
#[cfg(not(target_arch = "wasm32"))]
fn window() -> Window {
    use bevy::window::{PresentMode, WindowResolution};
    Window {
        title: "Sourdough".into(),
        name: Some("mindtide".into()),
        resolution: WindowResolution::new(1280, 720),
        // Waits for the screen, so nothing tears. `AutoVsync` would tear when a frame is late.
        present_mode: if world::rounds::asked() || std::env::var("MINDTIDE_SURVEY").is_ok() { PresentMode::AutoNoVsync } else { PresentMode::Fifo },
        ..default()
    }
}
