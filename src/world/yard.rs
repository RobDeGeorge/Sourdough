//! The workshop yard: an open shed with its bench, timber and sawhorses. One file,
//! `assets/things/yard.glb` from blender/yard.py, set down whole on the level round that the
//! land's `tiles.json` calls `workshop`. Not part of the baked land, so it can change without it.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::collision;
use super::origin::Origin;
use super::painted::{Painted, dressed};
use super::slates;
use super::tiles::{Land, Plan};
use crate::area::{AreaHandles, CurrentArea, InArea, Lore, SolidDef};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/yard.glb";
const PLACE: &str = "workshop";
/// Metres from which tools and shavings cannot be made out.
const SMALL: f32 = 45.0;

pub struct YardPlugin;

impl Plugin for YardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Model>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_up.run_if(resource_exists::<Model>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

#[derive(Resource)]
struct Model(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("yard") {
        commands.insert_resource(Model(assets.load(MODEL)));
    }
}

/// What it is to walk into: `None` for what nobody should be stopped by.
fn solid(name: &str) -> Option<Option<SolidDef>> {
    match name {
        // The roof is solid as its boards are; the slates on it need not be.
        n if n.starts_with("Slates_") => None,
        "Shed_Hook" | "Shed_Ridge" | "Shed_Laths" | "Bench_Tools" => None,
        // The paving one walks over as one flat round, with no gaps to stumble in.
        "Bench_Frame" | "Bench_Vice" | "Timber_Stack" | "Grindstone_Frame" | "Grindstone_Stone" | "Paving_Round" => Some(Some(SolidDef::Hull)),
        _ => Some(None),
    }
}

fn set_up(
    mut commands: Commands,
    model: Res<Model>,
    assets: Res<AssetServer>,
    (land, plans, origin): (Res<Land>, Res<Assets<Plan>>, Res<Origin>),
    (handles, lore): (Res<AreaHandles>, Res<Assets<Lore>>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, looks): (ResMut<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if !assets.is_loaded_with_dependencies(&model.0) {
        return;
    }
    let (Some(gltf), Some(plan), Some(lore)) = (gltfs.get(&model.0), plans.get(&land.plan), lore.get(&handles.lore)) else { return };
    commands.remove_resource::<Model>();
    let (Some(at), Some(spot)) = (plan.place(PLACE), lore.places.get(PLACE)) else {
        warn!("no {PLACE} on this land, so no yard");
        return;
    };
    let middle = origin.here(IVec2::ZERO);
    // set_in.py has whoever goes there look at a point one metre above the middle.
    let place = Vec3::new(at.x + middle.x, spot.target[1] - 1.0, at.y + middle.y);

    let mut paints: HashMap<AssetId<GltfMaterial>, Handle<Painted>> = default();
    for (name, handle) in &gltf.named_materials {
        // The loader keeps what the engine paints with under a name of its own.
        let index = gltf.materials.iter().position(|m| m == handle);
        let look = index.and_then(|i| assets.get_handle::<StandardMaterial>(format!("{MODEL}#Material{i}/std")));
        let Some(base) = look.and_then(|h| looks.get(&h)).cloned() else {
            warn!("the yard's paint {name} is missing");
            continue;
        };
        paints.insert(handle.id(), painted.add(dressed(name, base, &area)));
    }
    let yard = commands.spawn((InArea, Name::new("Yard"), Switch::new("yard"), Transform::from_translation(place), Visibility::default())).id();
    let mut count = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        let object = commands.spawn((Name::new(node.name.clone()), node.transform, Visibility::default(), ChildOf(yard))).id();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            let shell = solid(name).and_then(|how| meshes.get(&part.mesh).and_then(|mesh| collision::collider(how, mesh)));
            let piece = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), ChildOf(object))).id();
            if let Some(shell) = shell {
                commands.entity(piece).insert((RigidBody::Static, shell));
                count += 1;
            }
            if name == "Bench_Tools" {
                commands.entity(piece).insert((VisibilityRange::abrupt(0.0, SMALL), NotShadowCaster));
            } else if name.starts_with("Slates_") {
                slates::lay(&mut commands, &mut meshes, piece, &part.mesh, paint);
            }
        }
    }
    info!("yard: stands at {place:.1}, {count} solid parts");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_can_walk_in_and_not_through_the_boards() {
        assert_eq!(solid("Shed_Boards"), Some(None), "as they look, or the open side would be shut");
        assert_eq!(solid("Shed_Frame"), Some(None));
        assert_eq!(solid("Slates_Shed"), None);
        assert!(solid("Timber_Stack").is_some());
    }
}
