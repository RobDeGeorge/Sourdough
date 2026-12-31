//! The laboratory under the hill beside the redwoods (note 68): `assets/things/lab.glb` from blender/lab.py. The land digs
//! its pit and heaps the flanks (docs/plans/lab_ground.py); hall, front, glass and the turf on the roof are the model's.
//! Its rooms take none of the area's lamps: what its glowing surfaces give is kept in the vertex colours.

use std::sync::atomic::{AtomicBool, Ordering};

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::collision;
use super::edges::Shaped;
use super::grass::{GrassPaint, Grown, grow_on};
use super::heather::Taken;
use super::origin::Origin;
use super::painted::Painted;
use super::yard;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/lab.glb";
/// The middle of the hall on its floor, and how the whole is turned: its +x runs out of the door. As in lab_ground.py.
const MIDDLE: Vec3 = Vec3::new(-128.5, 8.40, -2.5);
const TURN: f32 = 210.0;
/// What Blender's strength of a glowing surface is here; `LAB_LIGHT` in painted.wesl is the same for what it lights.
const GLOW: f32 = 0.35;

pub struct LabPlugin;

impl Plugin for LabPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), |mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>, switches: Res<Switches>| {
                if area.def.tiles && switches.on("lab") {
                    commands.insert_resource(Coming(assets.load(MODEL)));
                }
            })
            .add_systems(Update, set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, |switches: Res<Switches>| LIGHTS.store(switches.on("lab") && switches.on("lab_light"), Ordering::Relaxed))
            .add_systems(Update, spare_the_roof.run_if(in_state(AppState::Playing)));
    }
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

/// The hall inside its walls, from its middle: how far to the back and to the door, to the sides, and up to the ceiling. As in blender/lab.py.
pub(super) const INSIDE: (Vec3, Vec3) = (Vec3::new(-6.0, -0.5, -9.0), Vec3::new(5.8, 2.7, 9.0));

/// All of it, and the grass on its roof.
#[derive(Component)]
pub(super) struct Lab;
#[derive(Component)]
struct OnRoof;

/// `eye` as the laboratory sees it.
fn inside(eye: Vec3) -> bool {
    eye.cmpge(INSIDE.0).all() && eye.cmple(INSIDE.1).all()
}

/// Whether its light falls on what stands in it: the switches `lab_light` and `lab`.
static LIGHTS: AtomicBool = AtomicBool::new(false);
/// Whether the crystal stands in it: `crystal.rs` says so.
pub(super) static CRYSTAL: AtomicBool = AtomicBool::new(false);

/// For `Air`: the middle of the hall in the world, then 1 if it lights what is in it; half its size, and cos and sin of its turn.
pub(super) fn hall(tiles: bool) -> [Vec4; 2] {
    let mut hall = if tiles && LIGHTS.load(Ordering::Relaxed) { measured() } else { [Vec4::ZERO; 2] };
    // 2 with the crystal in it, that lights it too.
    hall[0].w *= if CRYSTAL.load(Ordering::Relaxed) { 2.0 } else { 1.0 };
    hall
}

fn measured() -> [Vec4; 2] {
    let (middle, half) = (whole() * ((INSIDE.0 + INSIDE.1) * 0.5), (INSIDE.1 - INSIDE.0) * 0.5);
    let (sin, cos) = TURN.to_radians().sin_cos();
    [middle.extend(1.0), Vec4::new(half.x, half.z, cos, sin)]
}

/// How far somebody is outside the hall that stands at `lab`; 0 in it.
pub(super) fn out(lab: &Transform, eye: Vec3) -> f32 {
    let eye = lab.to_matrix().inverse().transform_point3(eye);
    (INSIDE.0 - eye).max(eye - INSIDE.1).max(Vec3::ZERO).length()
}

/// Whoever stands in the hall has a ceiling over them, and the meadow on it need not be drawn.
fn spare_the_roof(switches: Res<Switches>, eye: Single<&Transform, (With<PlayerCamera>, Without<Lab>)>, lab: Query<&Transform, With<Lab>>, mut grass: Query<&mut Visibility, With<OnRoof>>) {
    // Switched off, all of it is hidden already, and stays so.
    let (true, Ok(lab)) = (switches.on("lab"), lab.single()) else { return };
    let hidden = inside(lab.to_matrix().inverse().transform_point3(eye.translation));
    for mut seen in &mut grass {
        seen.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Metres from which a part is no longer drawn; none for what one sees from afar.
fn seen(name: &str) -> Option<f32> {
    match name {
        "Lab_Gear" => Some(60.0),
        "Lab_Ivy" => Some(35.0),
        // In stretches along the front, so that those behind one's back are not drawn.
        _ if name.starts_with("Lab_Ivy_Leaves") => Some(70.0),
        _ => None,
    }
}

/// Leaves and stems one walks through; all the rest is as solid as it looks.
fn solid(name: &str) -> bool {
    !name.starts_with("Lab_Ivy")
}

fn whole() -> Transform {
    Transform::from_translation(MIDDLE).with_rotation(Quat::from_rotation_y(TURN.to_radians()))
}

fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (area, origin, switches): (Res<CurrentArea>, Res<Origin>, Res<Switches>),
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    (mut meshes, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>),
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    for paint in paints.values() {
        if let Some(mut paint) = painted.get_mut(paint) {
            paint.base.emissive = paint.base.emissive * GLOW;
        }
    }
    let off = origin.here(IVec2::ZERO);
    let mut place = whole();
    place.translation += Vec3::new(off.x, 0.0, off.y);
    let lab = commands.spawn(((InArea, Layer::Buildings), Lab, Name::new("Lab"), super::rain::Shelter(INSIDE.0, INSIDE.1), Switch::new("lab"), place, Visibility::default())).id();
    let (mut count, mut grown) = (0, Grown::default());
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        let Some(shape) = node.mesh.as_ref().and_then(|m| shapes.get(m)) else {
            // A place kept for a robot, a weapon or a portal: -Z is where it looks.
            commands.spawn((Name::new(name.to_owned()), node.transform, Visibility::default(), ChildOf(lab)));
            continue;
        };
        for part in &shape.primitives {
            let Some((kind, paint)) = part.material.as_ref().and_then(|m| {
                let kind = gltf.named_materials.iter().find(|(_, its)| *its == m)?.0;
                Some((kind, paints.get(&m.id())?))
            }) else {
                continue;
            };
            // Whoever aims at a wall learns from this what it is: a portal holds on "Lab_Portal_Wall" only.
            let piece = commands.spawn((Name::new(name.to_owned()), GltfMaterialName(kind.to_string()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), node.transform, ChildOf(lab))).id();
            if solid(name) && let Some(shell) = meshes.get(&part.mesh).and_then(|mesh| collision::collider(None, mesh)) {
                commands.entity(piece).insert((RigidBody::Static, shell));
                count += 1;
            }
            if let Some(far) = seen(name) {
                commands.entity(piece).insert(VisibilityRange::abrupt(0.0, far));
            }
            if name == "Lab_Gear" || name.starts_with("Lab_Ivy") || kind.starts_with("Lab_Pane") || kind.starts_with("Lab_Glow") {
                commands.entity(piece).insert(NotShadowCaster);
            }
            if name == "Lab_Turf" && let Some(turf) = meshes.get(&part.mesh) {
                // The meadow goes on over the roof: the same grass, grown where the turf lies in the world.
                let here = turf.clone().transformed_by(place * node.transform);
                let shaped = Shaped { lips: Vec::new(), faces_from: usize::MAX, whole: Handle::default() };
                grow_on(&here, &shaped, 0, &area.recipes.grass, &area.recipes.herbs, &Taken::default(), &mut grown);
            }
        }
    }
    let green = GrassPaint::new(&area, &mut painted, &switches);
    let mut plots = 0;
    for (mesh, paint, at, seen, _) in grown.pieces(&green) {
        commands.spawn(((InArea, Layer::Grass), OnRoof, Name::new("Lab_Grass"), Switch::new("lab"), NotShadowCaster, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_translation(at), seen));
        plots += 1;
    }
    info!("lab: stands at {:.1}, {count} solid parts, {plots} plots of grass on its roof", place.translation);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_in_the_hall_or_so_far_outside_it() {
        assert_eq!(out(&whole(), MIDDLE + Vec3::Y * 1.7), 0.0);
        let before_the_door = whole() * Vec3::new(INSIDE.1.x + 4.0, 1.7, 0.0);
        assert!((out(&whole(), before_the_door) - 4.0).abs() < 0.01);
    }

    /// `in_hall` in air.wesl turns a place back into the hall like this.
    #[test]
    fn what_the_shader_is_told_of_the_hall_fits_it() {
        let [middle, size] = measured();
        assert_eq!(hall(false)[0].w, 0.0);
        let at = |there: Vec3| {
            let off = whole() * there - middle.truncate();
            Vec3::new(off.x * size.z - off.z * size.w, off.y, off.x * size.w + off.z * size.z)
        };
        let (robot, door, roof) = (at(Vec3::new(-5.4, 0.0, 6.7)), at(Vec3::new(INSIDE.1.x + 1.0, 1.0, 0.0)), at(Vec3::new(0.0, 3.2, 0.0)));
        assert!(robot.x.abs() < size.x && robot.z.abs() < size.y && robot.y.abs() < 1.7, "{robot}");
        assert!((robot.x + 5.3).abs() < 0.01 && (robot.z - 6.7).abs() < 0.01, "{robot}");
        assert!((door.x - size.x - 1.0).abs() < 0.01 && roof.y > 1.7, "{door} {roof}");
    }

    #[test]
    fn its_door_looks_to_the_head_of_the_cliff_steps() {
        let out = whole().rotation * Vec3::X;
        assert!((out - Vec3::new(-0.866, 0.0, 0.5)).length() < 0.001);
        let ahead = (Vec3::new(-147.0, MIDDLE.y, 8.5) - MIDDLE).normalize();
        assert!(out.dot(ahead) > 0.98, "{ahead}");
        // The first robot's place, as docs/plans/lab_places.txt has it.
        let robot = whole() * Vec3::new(-5.4, 0.0, 6.7);
        assert!((robot.xz() - Vec2::new(-127.17, -11.00)).length() < 0.02, "{robot}");
    }

    #[test]
    fn the_roof_is_spared_only_from_inside() {
        assert!(inside(Vec3::new(0.0, 1.7, 0.0)) && inside(Vec3::new(-4.0, 1.7, 6.0)));
        // Before the door, on the roof, and beside the hall.
        assert!(!inside(Vec3::new(7.5, 1.7, 0.0)) && !inside(Vec3::new(0.0, 5.4, 0.0)) && !inside(Vec3::new(0.0, 1.7, 11.0)));
        _ = IntoSystem::into_system(spare_the_roof).initialize(&mut World::new());
    }

    #[test]
    fn one_walks_through_its_ivy_only() {
        assert!(!solid("Lab_Ivy") && !solid("Lab_Ivy_Leaves_1"));
        assert_eq!((seen("Lab_Ivy"), seen("Lab_Ivy_Leaves_1"), seen("Lab_Hall")), (Some(35.0), Some(70.0), None));
        assert!(["Lab_Hall", "Lab_Front", "Lab_White_Room", "Lab_Eyes", "Lab_Gear", "Lab_Turf"].into_iter().all(solid));
    }
}
