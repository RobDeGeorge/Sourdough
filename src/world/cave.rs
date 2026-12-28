//! The cave in the hill (note 41). The land leaves a hole for it (`hole` in its plan), and this
//! sets the rock down behind it: walls, roof and floor, made by blender/cave.py, solid as they are.
//! It wears the ground's own paint, and its corners say how much daylight reaches them.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::air::Air;
use super::brook::{self, BrookMaterial, Ponds, Still};
use super::collision;
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::seats::Seat;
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
/// The black pool in the last room, written by blender/cave.py, seen from the mouth's sill too.
const POOL: &str = include_str!("../../assets/things/cave_pool.json");
/// What lies in it, from the same file: stones, round stones to step over, and the ashes of an old fire.
const STONES: &str = "Stones";
const COBBLES: &str = "Cobbles";
const ASHES: &str = "Ashes";
/// The flat stone by the fire, seen from the mouth's sill: `SOLID` in blender/cave.py. One looks out from it.
const SEAT: Vec3 = Vec3::new(-1.0, 0.45, -15.4);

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
    (assets, gltfs, shapes): (Res<AssetServer>, Res<Assets<Gltf>>, Res<Assets<GltfMesh>>),
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (area, mut painted): (Res<CurrentArea>, ResMut<Assets<Painted>>),
    (mut waters, mut sheets, mut ponds): (ResMut<Assets<BrookMaterial>>, ResMut<Assets<Mesh>>, ResMut<Ponds>),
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
    // Their corners say how much light gets there, where the ground's paint would put sand, turf and rock.
    let mut own = |extension| painted.add(Painted { base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, ..default() }, extension });
    let (stone, ash) = (own(PaintedLight::wet_stone(&area)), own(PaintedLight::new(&area, Kind::Plain)));
    commands.spawn((Seat { wide: 1.1, reach: super::seats::REACH }, Transform::from_translation(SEAT).with_rotation(Quat::from_rotation_y(PI)), ChildOf(whole)));
    // One swims in it as in the ponds outside, so those have to know where it is, in the axes of the land.
    match serde_json::from_str::<Still>(POOL) {
        Ok(pool) => {
            let sheet = (Mesh3d(sheets.add(brook::dark(&pool))), MeshMaterial3d(waters.add(BrookMaterial { air: Air::of(&area) })), NotShadowCaster);
            commands.spawn((sheet, Transform::from_translation(pool.middle), VisibilityRange::abrupt(0.0, INSIDE), ChildOf(whole)));
            ponds.set_dark(pool.moved(Vec3::new(at.x, sill.high, at.y)));
        }
        Err(e) => error!("cave_pool.json: {e}"),
    }
    let mut faces = 0;
    for (name, shape) in &gltf.named_meshes {
        for part in shapes.get(shape).into_iter().flat_map(|s| &s.primitives) {
            let Some(mesh) = sheets.get(&part.mesh) else { continue };
            let out = if **name == *MOUTH { SEEN } else { INSIDE };
            let paint = match &**name {
                STONES | COBBLES => &stone,
                ASHES => &ash,
                _ => &land.paint,
            };
            let mut piece = commands.spawn((Name::new(name.to_string()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), VisibilityRange::abrupt(0.0, out), ChildOf(whole)));
            if **name != *MOUTH {
                piece.insert(NotShadowCaster);
            }
            if ![COBBLES, ASHES].contains(&&**name)
                && let Some(shell) = collision::collider(None, mesh)
            {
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
    fn the_pool_lies_in_the_last_room() {
        let pool: Still = serde_json::from_str(POOL).unwrap();
        assert!(pool.middle.y < -2.0 && pool.middle.z < -35.0 && pool.middle.z > -46.0, "{:?}", pool.middle);
        let moved = pool.moved(Vec3::new(-16.0, 4.3, 190.0));
        assert!(moved.holds(moved.middle.xz(), 0.0) && !moved.holds(moved.middle.xz() + Vec2::Y * 9.0, 0.0));
    }

    #[test]
    fn the_mouth_is_at_the_front_of_the_hole() {
        assert_eq!(mouth([-17.5, 189.0, -14.5, 190.0]), Vec2::new(-16.0, 190.0));
    }
}
