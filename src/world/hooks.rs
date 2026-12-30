//! What hangs by the way to the bedrooms (task 326): a board of hooks with an oilskin coat, a sou'wester, a gansey, a
//! scarf and a cap, a bench of driftwood under it and a pair of sea boots. Files from the modeler, a near and a far shape
//! of each, in `assets/things/hooks/`. They hang as they were made to: `HANGS` is the modeler's own list.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::lights::{FIRELIT, SHADOW_ONLY};
use super::origin::Origin;
use super::painted::Painted;
use super::yard;
use crate::area::{CurrentArea, HouseDef, InArea};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const SWITCH: &str = "hooks";
/// The free piece of wall in the big room, between the way to the bedrooms and the dresser: from the middle of the
/// house, before it is turned. 1.21 m are free, and the board is 1.10 m wide.
const WALL: Vec2 = Vec2::new(0.500, 1.268);
/// The middle one of the lower hooks, over the floor.
const HIGH: f32 = 1.80;
/// From here on the far shapes do, and from there on nothing of it is seen, not through a window either.
const SEEN: [f32; 2] = [4.0, 24.0];
/// The bench, to bump into: half its width, height and depth.
const BENCH: Vec3 = Vec3::new(0.55, 0.23, 0.20);

/// What hangs or stands where: +x is on the left for whoever stands before it, -z comes out of the wall. On the board
/// it is from its middle hook, else from the floor under that.
const HANGS: [(&str, Vec3); 11] = [
    ("hook-board", Vec3::new(0.0, HIGH, 0.0)),
    ("oilskin-coat", Vec3::new(-0.365, HIGH, -0.046)),
    ("wool-scarf", Vec3::new(0.0, HIGH, -0.046)),
    ("iron-hook", Vec3::new(0.0, HIGH, -0.046)),
    ("gansey", Vec3::new(0.365, HIGH, -0.046)),
    ("iron-hook", Vec3::new(0.365, HIGH, -0.046)),
    ("knitted-cap", Vec3::new(-0.185, HIGH + 0.225, -0.046)),
    ("iron-hook", Vec3::new(-0.185, HIGH + 0.225, -0.046)),
    ("souwester", Vec3::new(0.185, HIGH + 0.225, -0.046)),
    ("iron-hook", Vec3::new(0.185, HIGH + 0.225, -0.046)),
    ("driftwood-bench", Vec3::ZERO),
];
/// The boots stood beside the bench in the modeler's picture. Here that is the way through, so they stand before it.
const BOOTS: (&str, Vec3, f32) = ("sea-boots", Vec3::new(0.34, 0.0, -0.61), 0.22);

pub struct HooksPlugin;

impl Plugin for HooksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, hang.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)));
    }
}

/// Each thing once, with its near and its far shape.
#[derive(Resource)]
struct Coming(Vec<(&'static str, [(String, Handle<Gltf>); 2])>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.house.is_none() || !switches.on(SWITCH) {
        return;
    }
    let mut names: Vec<&str> = HANGS.iter().map(|h| h.0).chain([BOOTS.0]).collect();
    names.sort();
    names.dedup();
    let load = |file: String| (file.clone(), assets.load(file));
    commands.insert_resource(Coming(names.into_iter().map(|n| (n, [load(file(n, false)), load(file(n, true))])).collect()));
}

fn file(name: &str, far: bool) -> String {
    format!("things/hooks/{name}{}.glb", if far { "-far" } else { "" })
}

/// The floor at the foot of the wall under the middle of the board, looking into the room.
fn place(house: &HouseDef) -> Transform {
    let turn = Quat::from_rotation_y(house.turn.to_radians());
    let middle = Vec3::new(house.middle[0], house.floor, house.middle[1]);
    // West along x is the big room: a quarter turn more brings the front, -z, to look there.
    Transform::from_translation(middle + turn * Vec3::new(WALL.x, 0.0, WALL.y)).with_rotation(turn * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
}

fn hang(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    looks: Res<Assets<StandardMaterial>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    if !coming.0.iter().flat_map(|(_, both)| both).all(|(_, file)| assets.is_loaded_with_dependencies(file)) {
        return;
    }
    commands.remove_resource::<Coming>();
    let Some(house) = &area.def.house else { return };
    let mut at = place(house);
    let off = origin.here(IVec2::ZERO);
    at.translation += Vec3::new(off.x, 0.0, off.y);
    let wall = commands.spawn((InArea, Name::new("Hooks"), Switch::new(SWITCH), at, Visibility::default())).id();
    commands.spawn((Name::new("Hooks_Bench"), RigidBody::Static, Collider::cuboid(BENCH.x * 2.0, BENCH.y * 2.0, BENCH.z * 2.0), Transform::from_xyz(0.0, BENCH.y, -BENCH.z), ChildOf(wall)));
    let stands = HANGS.map(|(name, at)| (name, Transform::from_translation(at)));
    let boots = (BOOTS.0, Transform::from_translation(BOOTS.1).with_rotation(Quat::from_rotation_y(BOOTS.2)));
    for (name, both) in &coming.0 {
        for (far, (file, gltf)) in both.iter().enumerate() {
            let Some(gltf) = gltfs.get(gltf) else { continue };
            let paints = yard::paints(file, gltf, &assets, &looks, &mut painted, &area);
            // The shade baked into these files is black over most of the cloth and the wood: with it the gansey was black
            // and the coat spotted like a leopard. The house's own shade does without it.
            for paint in paints.values() {
                if let Some(mut paint) = painted.get_mut(paint) {
                    paint.base.occlusion_texture = None;
                }
            }
            for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
                for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
                    let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
                    for (_, at) in stands.iter().chain([&boots]).filter(|(its, _)| its == name) {
                        let shape = (Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), *at * node.transform, ChildOf(wall));
                        let range = if far == 1 { VisibilityRange::abrupt(SEEN[0], SEEN[1]) } else { VisibilityRange::abrupt(0.0, SEEN[0]) };
                        commands.spawn((Name::new(*name), shape.clone(), range, NotShadowCaster, FIRELIT.with(0)));
                        if far == 1 {
                            // The far shape throws the shadow of both.
                            commands.spawn((Name::new(*name), shape, VisibilityRange::abrupt(0.0, SEEN[1]), SHADOW_ONLY));
                        }
                    }
                }
            }
        }
    }
    info!("hooks: hang at {:.2}", at.translation);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn house() -> HouseDef {
        let area: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("assets/areas/twinmoon_cove/area.json").unwrap()).unwrap();
        serde_json::from_value(area["house"].clone()).unwrap()
    }

    #[test]
    fn the_board_hangs_on_the_free_wall_and_looks_into_the_big_room() {
        let at = place(&house());
        // Measured in the scene itself.
        assert!(at.translation.distance(Vec3::new(19.23, 6.8, 34.81)) < 0.02, "{}", at.translation);
        assert!(at.forward().dot(Vec3::new(-0.9945, 0.0, 0.1045)) > 0.999, "{:?}", at.forward());
        // +x is on the left for whoever faces the wall: towards the way to the bedrooms, west along z.
        assert!((at.rotation * Vec3::X).z < -0.99);
    }

    #[test]
    fn every_thing_has_its_two_files() {
        for name in HANGS.iter().map(|h| h.0).chain([BOOTS.0]) {
            for far in [false, true] {
                assert!(std::path::Path::new("assets").join(file(name, far)).exists(), "{name}");
            }
        }
    }
}
