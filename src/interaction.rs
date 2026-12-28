//! Noticing the nearest thing that E does something with. What only had words to show (pages to read,
//! things to look at, Mara's talk) is left alone: the owner wants none of it (note 71). The words are still in `lore.json`.

use bevy::prelude::*;

use crate::area::{CurrentArea, InteractableDef};
use crate::messages::{ToGame, ToUi};
use crate::player::{PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::world::TOWER;

/// Somebody one can talk to: put on their body by `people.rs`.
#[derive(Component)]
pub struct Somebody;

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

/// How far beside the middle of the view something may be and still be what one looks at.
const LOOKING: f32 = 0.3;

/// What is in reach of the eye: how far, whether one looks straight at it, and what it is.
pub fn in_reach<'a>(area: &'a CurrentArea, camera: &Transform) -> impl Iterator<Item = (f32, bool, &'a InteractableDef)> {
    let (eye, ahead) = (camera.translation, *camera.forward());
    let room = area.room_at(eye);
    area.layout
        .interactables
        .iter()
        .filter(|i| i.to.is_some())
        .map(move |i| {
            let way = Vec3::from(i.pos) - eye;
            (way.length(), looks_at(ahead, way), i)
        })
        .filter(|(distance, _, i)| *distance <= i.radius)
        // Not through a wall. What hangs on one may count as inside it.
        // The lighthouse has nothing on its walls, and Mara stands just outside.
        .filter(move |(_, _, i)| room != Some(TOWER) || area.room_at(i.pos.into()) == room)
        .filter(move |(_, _, i)| room.is_none() || area.room_at(i.pos.into()).is_none_or(|its| Some(its) == room))
}

/// Whether one stands before somebody and looks at them.
pub fn faces_somebody(area: &CurrentArea, camera: &Transform, people: &Query<&GlobalTransform, With<Somebody>>) -> bool {
    in_reach(area, camera).any(|(_, looking, i)| {
        let at = Vec3::from(i.pos).with_y(0.0);
        looking && people.iter().any(|p| p.translation().with_y(0.0).distance(at) < 1.0)
    })
}

fn looks_at(ahead: Vec3, way: Vec3) -> bool {
    way.length_squared() > 1e-4 && ahead.angle_between(way) < LOOKING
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
    // What one looks at, or else the nearest.
    nearby.0 = in_reach(&area, &camera).min_by(|a, b| b.1.cmp(&a.1).then(a.0.total_cmp(&b.0))).map(|(_, _, i)| i.clone());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_looks_at_what_is_in_the_middle() {
        assert!(looks_at(Vec3::X, Vec3::new(2.0, 0.3, 0.2)));
        assert!(!looks_at(Vec3::X, Vec3::new(2.0, 0.0, 1.2)));
        assert!(!looks_at(Vec3::X, -Vec3::X));
        assert!(!looks_at(Vec3::X, Vec3::ZERO));
    }
}
