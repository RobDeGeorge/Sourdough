//! The interface around the world: the web page in a browser, a small built-in
//! one on the desktop. Both speak only `ToGame` and `ToUi`.

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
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
        );
        #[cfg(target_arch = "wasm32")]
        app.add_plugins(web::WebUiPlugin);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(desktop::DesktopUiPlugin);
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
        grounded: motion.ground.is_some(),
        nearby_id: nearby.0.as_ref().map(|n| n.id.clone()),
        nearby_name: nearby.0.as_ref().map(|n| n.name.clone()),
    });
}
