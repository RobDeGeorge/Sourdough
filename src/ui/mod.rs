//! The interface around the world: the web page in a browser, a small built-in
//! one on the desktop. Both speak only `ToGame` and `ToUi`.

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(all(not(target_arch = "wasm32"), not(feature = "autotest")))]
pub mod sound;
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "autotest"))))]
#[cfg_attr(feature = "autotest", allow(dead_code))] // there only its tests use it
mod synth;
#[cfg(target_arch = "wasm32")]
mod web;

use bevy::prelude::*;
use bevy::time::common_conditions::on_timer;
use std::time::Duration;

use crate::interaction::Nearby;
use crate::messages::ToUi;
use crate::player::motion::Motion;
use crate::player::{MoveMode, PlayerCamera};
use crate::state::AppState;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            report_hud
                .run_if(in_state(AppState::Playing))
                .run_if(on_timer(Duration::from_millis(100))),
        )
        .add_systems(PostUpdate, report_facing.run_if(in_state(AppState::Playing)));
        #[cfg(target_arch = "wasm32")]
        app.add_plugins(web::WebUiPlugin);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(desktop::DesktopUiPlugin);
        // Tests make no noise, and nor do pictures and measurements.
        #[cfg(all(not(target_arch = "wasm32"), not(feature = "autotest")))]
        if !crate::world::offscreen::asked() && !crate::world::rounds::asked() && std::env::var_os("MINDTIDE_SURVEY").is_none() {
            app.add_plugins(sound::SoundPlugin);
        }
    }
}

fn report_facing(camera: Single<&Transform, With<PlayerCamera>>, mut told: Local<Option<f32>>, mut ui: MessageWriter<ToUi>) {
    let ahead = camera.forward();
    let turn = ahead.z.atan2(ahead.x).to_degrees().rem_euclid(360.0);
    if told.is_none_or(|t| (t - turn).abs() > 0.02) {
        *told = Some(turn);
        ui.write(ToUi::Facing { turn });
    }
}

fn report_hud(
    camera: Single<&Transform, With<PlayerCamera>>,
    player: Single<(&MoveMode, &Motion)>,
    nearby: Res<Nearby>,
    mut ui: MessageWriter<ToUi>,
) {
    let (mode, motion) = *player;
    ui.write(ToUi::Hud {
        mode: mode.label(),
        pos: camera.translation.into(),
        target: (camera.translation + camera.forward() * 12.0).into(),
        feet: motion.feet().y,
        grounded: motion.ground.is_some(),
        nearby_id: nearby.0.as_ref().map(|n| n.id.clone()),
    });
}
