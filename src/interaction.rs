//! Noticing the nearest thing worth talking to or looking at.

use bevy::prelude::*;

use crate::area::{CurrentArea, InteractableDef};
use crate::messages::{ToGame, ToUi};
use crate::player::{PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::world::TOWER;

/// The interactable in reach, if any.
#[derive(Resource, Default)]
pub struct Nearby(pub Option<InteractableDef>);

/// Something closer to hand, like a seat, wants the E key.
#[derive(Resource, Default)]
pub struct Claimed(pub bool);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Noticing;

pub struct InteractionPlugin;

impl Plugin for InteractionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Nearby>()
            .init_resource::<Claimed>()
            .add_systems(OnExit(AppState::Playing), |mut near: ResMut<Nearby>| near.0 = None)
            .add_systems(
            Update,
            (find_nearby, interact).chain().in_set(Noticing).run_if(in_state(AppState::Playing)),
        );
    }
}

fn find_nearby(
    area: Res<CurrentArea>,
    camera: Single<&Transform, With<PlayerCamera>>,
    claimed: Res<Claimed>,
    mut nearby: ResMut<Nearby>,
) {
    if claimed.0 {
        nearby.0 = None;
        return;
    }
    let eye = camera.translation;
    let room = area.room_at(eye);
    nearby.0 = area
        .layout
        .interactables
        .iter()
        .map(|i| (eye.distance(i.pos.into()), i))
        .filter(|(distance, i)| *distance <= i.radius)
        // Not through a wall. What hangs on one may count as inside it.
        // The lighthouse has nothing on its walls, and Mara stands just outside.
        .filter(|(_, i)| room != Some(TOWER) || area.room_at(i.pos.into()) == room)
        .filter(|(_, i)| room.is_none() || area.room_at(i.pos.into()).is_none_or(|its| Some(its) == room))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i.clone());
}

fn interact(
    intent: Res<PlayerIntent>,
    nearby: Res<Nearby>,
    mut ui: MessageWriter<ToUi>,
    mut requests: MessageWriter<ToGame>,
) {
    let (true, Some(target)) = (intent.interact, &nearby.0) else { return };
    match &target.to {
        Some(area) => {
            requests.write(ToGame::Travel { area: area.clone(), spawn: target.at.clone() });
        }
        None => {
            ui.write(ToUi::Interact { id: target.id.clone() });
        }
    }
}
