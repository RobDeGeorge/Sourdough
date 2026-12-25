//! Puts an area's Blender scene in the world and makes it solid.

use avian3d::prelude::*;
use bevy::ecs::relationship::Relationship;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::collision;
use crate::area::{AreaHandles, CurrentArea, InArea, SolidDef};
use crate::messages::ToUi;
use crate::state::AppState;

/// Physics ticks to wait before letting the player in, so the ground is there.
const SETTLE_TICKS: u8 = 4;

#[derive(Component)]
struct AreaRoot;

#[derive(Resource, Default)]
struct Settling(Option<u8>);

pub struct GeometryPlugin;

impl Plugin for GeometryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settling>()
            .add_systems(OnEnter(AppState::Building), spawn_scene)
            .add_systems(FixedLast, settle.run_if(in_state(AppState::Building)))
            .add_observer(make_solid);
    }
}

fn spawn_scene(mut commands: Commands, handles: Res<AreaHandles>) {
    commands.spawn((InArea, Name::new("Area"), AreaRoot, WorldAssetRoot(handles.scene.clone())));
}

fn make_solid(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    roots: Query<(), With<AreaRoot>>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    parts: Query<&Mesh3d>,
    meshes: Res<Assets<Mesh>>,
    area: Res<CurrentArea>,
    mut settling: ResMut<Settling>,
) {
    if !roots.contains(ready.entity) {
        return;
    }
    let mut solid = 0;
    let mut trunks = bevy::platform::collections::HashSet::new();
    for part in children.iter_descendants(ready.entity) {
        let Some(mesh) = parts.get(part).ok().and_then(|m| meshes.get(&m.0)) else {
            continue;
        };
        // Mesh parts hang under the object they belong to.
        let Ok(object) = parents.get(part).map(|p| p.get()) else { continue };
        let name = names.get(object).map_or("", |n| n.as_str());
        let shape = area.layout.solids.get(name).copied();
        // One trunk per object, however many materials it is split into.
        if matches!(shape, Some(SolidDef::Trunk { .. })) && !trunks.insert(object) {
            continue;
        }
        if let Some(collider) = collision::collider(shape, mesh) {
            commands.entity(part).insert((RigidBody::Static, collider));
            solid += 1;
        }
    }
    info!("area built: {solid} solid parts");
    settling.0 = Some(SETTLE_TICKS);
}

fn settle(
    area: Res<CurrentArea>,
    mut settling: ResMut<Settling>,
    mut next: ResMut<NextState<AppState>>,
    mut ui: MessageWriter<ToUi>,
) {
    match &mut settling.0 {
        Some(0) => {
            settling.0 = None;
            next.set(AppState::Playing);
            ui.write(ToUi::Ready { area: area.id.clone(), name: area.def.name.clone() });
        }
        Some(ticks) => *ticks -= 1,
        None => {}
    }
}
