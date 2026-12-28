//! The cave in the hill (note 41). The land leaves a hole for it (`hole` in its plan), and this
//! sets the rock down behind it: walls, roof and floor, made by blender/cave.py, solid as they are.
//! It wears the ground's own paint, and its corners say how much daylight reaches them.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::collision;
use super::origin::Origin;
use super::tiles::{Land, Plan, Raw};
use crate::area::{CurrentArea, InArea};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const FILE: &str = "things/cave.glb";
/// The part with the mouth; the others are seen only from inside.
const MOUTH: &str = "Cave_0";
/// Metres from the mouth that cover the farthest corner of the cave, and some.
const INSIDE: f32 = 60.0;
const SEEN: f32 = 500.0;

pub struct CavePlugin;

impl Plugin for CavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("cave") {
        commands.insert_resource(Coming(assets.load(FILE)));
    }
}

/// The middle of the mouth, on its sill, seen from the hole in the ground: the hill is towards less z.
fn mouth([west, _, east, front]: [f32; 4]) -> Vec2 {
    Vec2::new((west + east) * 0.5, front)
}

fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    (assets, gltfs, shapes, meshes): (Res<AssetServer>, Res<Assets<Gltf>>, Res<Assets<GltfMesh>>, Res<Assets<Mesh>>),
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
) {
    let Some(plan) = plans.get(&land.plan) else { return };
    let Some(hole) = plan.hole else {
        commands.remove_resource::<Coming>();
        return;
    };
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let at = mouth(hole);
    // The landing is level: the height a little before the mouth is that of its sill.
    let (Some(gltf), Some(sill)) = (gltfs.get(&coming.0), land.spot(plan, &raws, at + Vec2::Y * 2.0)) else { return };
    let here = origin.here(IVec2::ZERO) + at;
    let whole = commands.spawn((InArea, Name::new("Cave"), Switch::new("cave"), Transform::from_xyz(here.x, sill.high, here.y), Visibility::default())).id();
    let mut faces = 0;
    for (name, shape) in &gltf.named_meshes {
        for part in shapes.get(shape).into_iter().flat_map(|s| &s.primitives) {
            let Some(mesh) = meshes.get(&part.mesh) else { continue };
            let out = if **name == *MOUTH { SEEN } else { INSIDE };
            let mut piece = commands.spawn((Name::new(name.to_string()), Mesh3d(part.mesh.clone()), MeshMaterial3d(land.paint.clone()), Transform::default(), VisibilityRange::abrupt(0.0, out), ChildOf(whole)));
            if **name != *MOUTH {
                piece.insert(NotShadowCaster);
            }
            if let Some(shell) = collision::collider(None, mesh) {
                piece.insert((RigidBody::Static, shell));
            }
            faces += mesh.indices().map_or(0, |i| i.len() / 3);
        }
    }
    info!("cave: its mouth is at {:.1} {:.1}, {:.1} m high, {faces} triangles", at.x, at.y, sill.high);
    commands.remove_resource::<Coming>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouth_is_at_the_front_of_the_hole() {
        assert_eq!(mouth([-17.5, 189.0, -14.5, 190.0]), Vec2::new(-16.0, 190.0));
    }
}
