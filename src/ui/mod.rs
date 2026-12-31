//! The interface around the world: the web page in a browser, a small built-in
//! one on the desktop. Both speak only `ToGame` and `ToUi`.

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
pub use desktop::{NextStart, from_afar, loads, made_folder, send_run, unattended};
#[cfg(all(not(target_arch = "wasm32"), not(feature = "autotest")))]
pub mod sound;
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "autotest"))))]
#[cfg_attr(feature = "autotest", allow(dead_code))] // there only its tests use it
pub(crate) mod bench;
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "autotest"))))]
#[cfg_attr(feature = "autotest", allow(dead_code))] // there only its tests use it
mod nature;
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "autotest"))))]
#[cfg_attr(feature = "autotest", allow(dead_code))] // there only its tests use it
mod below;
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "autotest"))))]
#[cfg_attr(feature = "autotest", allow(dead_code))] // there only its tests use it
mod speaks;
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "autotest"))))]
#[cfg_attr(feature = "autotest", allow(dead_code))] // there only its tests use it
mod thunder;
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "autotest"))))]
#[cfg_attr(feature = "autotest", allow(dead_code))] // there only its tests use it
mod rings;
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
use crate::player::outside::{Outside, StepsOut};
use crate::player::{MoveMode, PlayerCamera};
use crate::state::AppState;
use crate::world::in_hand::Carried;
use crate::world::loose::Hands;
use crate::world::ship::Ship;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            report_hud
                .run_if(in_state(AppState::Playing))
                .run_if(on_timer(Duration::from_millis(100))),
        )
        .add_systems(PostUpdate, (report_facing, report_chart).before(StepsOut).run_if(in_state(AppState::Playing)));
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

/// Which way one looks: the eye may stand elsewhere, and the head is turned to what the dot lies on (`player/outside.rs`).
fn report_facing(camera: Single<&Transform, With<PlayerCamera>>, outside: Res<Outside>, mut told: Local<Option<f32>>, mut ui: MessageWriter<ToUi>) {
    let ahead = outside.looks(&camera) * Vec3::NEG_Z;
    let turn = ahead.z.atan2(ahead.x).to_degrees().rem_euclid(360.0);
    if told.is_none_or(|t| (t - turn).abs() > 0.02) {
        *told = Some(turn);
        ui.write(ToUi::Facing { turn });
    }
}

fn report_chart(camera: Single<&Transform, With<PlayerCamera>>, outside: Res<Outside>, ships: Query<&Transform, (With<Ship>, Without<PlayerCamera>)>, mut told: Local<Option<([f32; 2], f32, Option<[f32; 3]>)>>, mut ui: MessageWriter<ToUi>) {
    let turned = |t: &Transform| t.forward().z.atan2(t.forward().x);
    let now = ([camera.translation.x, camera.translation.z], turned(&Transform::from_rotation(outside.looks(&camera))), ships.iter().next().map(|s| [s.translation.x, s.translation.z, turned(s)]));
    if *told != Some(now) {
        *told = Some(now);
        ui.write(ToUi::Chart { at: now.0, turn: now.1, ship: now.2 });
    }
}

fn report_hud(
    camera: Single<&Transform, With<PlayerCamera>>,
    player: Single<(&MoveMode, &Motion)>,
    nearby: Res<Nearby>,
    hands: Res<Hands>,
    names: Query<&Name>,
    tools: Query<(&Carried, &Visibility)>,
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
        // Something picked up, or else the weapon that is drawn; put away in the ship's seat, it is not there.
        hand: hands.0.and_then(|e| names.get(e).ok()).map(|n| n.as_str().into()).or_else(|| {
            let drawn = tools.iter().filter(|(_, seen)| **seen != Visibility::Hidden);
            drawn.filter_map(|(tool, _)| tool.held()).next().map(Into::into)
        }),
    });
}
