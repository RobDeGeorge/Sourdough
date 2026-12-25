//! Noticing the nearest thing worth talking to or looking at.

use bevy::prelude::*;

use crate::area::{CurrentArea, InteractableDef};
use crate::messages::ToUi;
use crate::player::{PlayerCamera, PlayerIntent};
use crate::state::AppState;

/// The interactable in reach, if any.
#[derive(Resource, Default)]
pub struct Nearby(pub Option<InteractableDef>);

pub struct InteractionPlugin;

impl Plugin for InteractionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Nearby>().add_systems(
            Update,
            (find_nearby, interact).chain().run_if(in_state(AppState::Playing)),
        );
    }
}

fn find_nearby(
    area: Res<CurrentArea>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut nearby: ResMut<Nearby>,
) {
    let eye = camera.translation;
    nearby.0 = area
        .interactables
        .iter()
        .map(|i| (eye.distance(i.pos.into()), i))
        .filter(|(distance, i)| *distance <= i.radius)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i.clone());
}

fn interact(intent: Res<PlayerIntent>, nearby: Res<Nearby>, mut ui: MessageWriter<ToUi>) {
    if let (true, Some(target)) = (intent.interact, &nearby.0) {
        ui.write(ToUi::Interact { id: target.id.clone() });
    }
}
