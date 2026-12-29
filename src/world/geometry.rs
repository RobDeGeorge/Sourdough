//! Puts an area's Blender scene in the world and makes it solid.

use avian3d::prelude::*;
use bevy::ecs::relationship::Relationship;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::timber::Timber;
use super::boat;
use super::loose::{self, Aabb3};
use super::collision;
use super::tiles::{Behind, Underfoot};
use crate::area::{AreaHandles, CurrentArea, InArea, SolidDef};
use crate::messages::ToUi;
use crate::state::AppState;

/// Physics ticks to wait before letting the player in, so the ground is there.
const SETTLE_TICKS: u8 = 4;
/// And for what is still growing, at most: some ten seconds. A file that never comes must not keep anybody out.
const LONGEST_GROWING: u32 = 640;

#[derive(Component)]
pub struct AreaRoot;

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
    places: Query<&Transform>,
    parts: Query<&Mesh3d>,
    meshes: Res<Assets<Mesh>>,
    area: Res<CurrentArea>,
    mut settling: ResMut<Settling>,
) {
    if !roots.contains(ready.entity) {
        return;
    }
    let mut solid = 0;
    let mut loose: HashMap<Entity, Vec<(Entity, Collider, Aabb3)>> = default();
    let mut trunks: HashMap<Entity, (Entity, f32)> = default();
    let mut pieces: HashMap<Entity, usize> = default();
    for part in children.iter_descendants(ready.entity) {
        let Some(mesh) = parts.get(part).ok().and_then(|m| meshes.get(&m.0)) else {
            continue;
        };
        // Mesh parts hang under the object they belong to.
        let Ok(object) = parents.get(part).map(|p| p.get()) else { continue };
        let name = names.get(object).map_or("", |n| n.as_str());
        let shape = area.layout.solids.get(name).copied();
        // Something worn may be solid as a plainer shape: its pieces go to its parts in turn.
        let plain = match area.layout.shell_of(name) {
            Some(shell) => {
                let next = pieces.entry(object).or_default();
                *next += 1;
                let Some(piece) = shell.get(*next - 1) else { continue };
                Some(piece.mesh())
            }
            None => None,
        };
        let mesh = plain.as_ref().unwrap_or(mesh);
        // A tree is split into bark and needles: the trunk is whichever stands on the ground.
        if matches!(shape, Some(SolidDef::Trunk { .. })) {
            let foot = Aabb3::of(mesh).min.y;
            if trunks.get(&object).is_none_or(|(_, lowest)| foot < *lowest) {
                trunks.insert(object, (part, foot));
            }
            continue;
        }
        if let Some(collider) = collision::collider(shape, mesh) {
            if matches!(shape, Some(SolidDef::Loose { .. } | SolidDef::Boat)) {
                loose.entry(object).or_default().push((part, collider, Aabb3::of(mesh)));
                continue;
            }
            commands.entity(part).insert((RigidBody::Static, collider));
            solid += 1;
        }
    }
    for (object, (part, _)) in trunks {
        let shape = names.get(object).ok().and_then(|n| area.layout.solids.get(n.as_str())).copied();
        let Some(mesh) = parts.get(part).ok().and_then(|m| meshes.get(&m.0)) else { continue };
        if let Some(collider) = collision::collider(shape, mesh) {
            commands.entity(part).insert((RigidBody::Static, collider));
            // People are in this list too; what is taller is a tree.
            if Aabb3::of(mesh).max.y - Aabb3::of(mesh).min.y > 2.5 {
                commands.entity(part).insert(Timber::of(mesh));
            }
            solid += 1;
        }
    }
    for (object, shells) in loose {
        let at = places.get(object).copied().unwrap_or_default();
        let name = names.get(object).map_or("", |n| n.as_str());
        match area.layout.solids.get(name) {
            Some(SolidDef::Loose { density }) => loose::let_go(&mut commands, object, at, shells, *density),
            _ => {
                let whole = shells.iter().fold(shells[0].2, |a, s| Aabb3 { min: a.min.min(s.2.min), max: a.max.max(s.2.max) });
                for (part, shape, _) in shells {
                    commands.entity(part).insert((shape, CollisionLayers::new(boat::BOAT, LayerMask::ALL)));
                }
                boat::moor(&mut commands, object, at, whole);
            }
        }
    }
    info!("area built: {solid} solid parts");
    settling.0 = Some(SETTLE_TICKS);
}

fn settle(
    area: Res<CurrentArea>,
    ground: Res<Underfoot>,
    behind: Res<Behind>,
    mut waited: Local<u32>,
    mut settling: ResMut<Settling>,
    mut next: ResMut<NextState<AppState>>,
    mut ui: MessageWriter<ToUi>,
) {
    if !ground.0 {
        return;
    }
    match &mut settling.0 {
        // Trees that are still growing would pop up before the eyes of whoever arrives.
        Some(0) if behind.0 && *waited < LONGEST_GROWING => *waited += 1,
        Some(0) => {
            if behind.0 {
                warn!("begins although not everything has grown, after {} ticks", *waited);
            }
            *waited = 0;
            settling.0 = None;
            next.set(AppState::Playing);
            ui.write(ToUi::Ready { area: area.id.clone(), name: area.def.name.clone() });
        }
        Some(ticks) => *ticks -= 1,
        None => {}
    }
}
