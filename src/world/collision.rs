//! What each thing in an area feels like to walk into.
//!
//! Set per object in Blender with the `solid` property. Anything untagged is
//! solid exactly as it looks.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use avian3d::collision::collider::collider_transform::ColliderTransformPlugin;
use avian3d::parry::shape::{ConvexPolyhedron, SharedShape};
use avian3d::physics_transform::PhysicsTransformSystems;
use avian3d::prelude::*;
use bevy::app::PluginGroupBuilder;
use bevy::camera::primitives::MeshAabb;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

use crate::area::SolidDef;
use crate::switches::Switches;

/// Where each solid sits in the body it belongs to is worked out here. The physics would
/// do it in every step, and for that walk through every rock and wall of the area.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct FitSolids;

/// The physics, with that done only when a solid is new or has moved in its body.
pub fn physics() -> PluginGroupBuilder {
    PhysicsPlugins::default().build().set(ColliderTransformPlugin::new(FitSolids)).add(FitPlugin)
}

struct FitPlugin;

impl Plugin for FitPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (|switches: Res<Switches>| FIRM.store(switches.on("firm_tops"), Relaxed)).run_if(resource_exists_and_changed::<Switches>));
        app.init_schedule(FitSolids).add_systems(
            FixedPostUpdate,
            (refit, (|world: &mut World| world.run_schedule(FitSolids)).run_if(shifted)).chain().in_set(PhysicsTransformSystems::Propagate),
        );
    }
}

/// A solid that is not a body itself, but part of one.
type Part = (With<ColliderTransform>, Without<RigidBody>);

/// Whenever a body changes kind (a stick laid in the boat), avian puts its solids in their place
/// anew and forgets how big the body is. It only mends what has moved, so say that they have.
fn refit(mut parts: Query<&mut Transform, (Changed<ColliderOf>, Without<RigidBody>)>) {
    for mut at in &mut parts {
        at.set_changed();
    }
}

type Fresh = (With<Collider>, Or<(Added<Collider>, Changed<ChildOf>, Changed<RigidBody>)>);

/// A part that is new, hangs elsewhere now or has moved.
type PartNews = (With<ColliderTransform>, Or<(Added<ColliderTransform>, Changed<ChildOf>, Changed<Transform>)>);
/// The same of what other things hang on.
type HolderNews = (With<Children>, Or<(Changed<ChildOf>, Changed<Transform>)>);

/// `holders` is all that some part hangs on, near or far. Hundreds of bones move in every picture and no solid hangs on them:
/// to go through what hangs on each was dearer than most of what this spares.
#[allow(clippy::type_complexity)]
fn shifted(
    fresh: Query<(), Fresh>,
    parts: Query<(), Part>,
    part_news: Query<(Entity, Ref<Transform>, Has<RigidBody>), PartNews>,
    // A leg of the ship moves, and the solid hangs under it.
    moved: Query<(Entity, Ref<Transform>, Ref<ChildOf>, Has<RigidBody>), HolderNews>,
    children: Query<&Children>,
    above: Query<&ChildOf>,
    mut holders: Local<bevy::ecs::entity::EntityHashSet>,
) -> bool {
    let mut any = !fresh.is_empty();
    for (part, at, body) in &part_news {
        holders.extend(above.iter_ancestors(part));
        any |= !body && at.is_changed();
    }
    for (thing, _, on, _) in &moved {
        if on.is_changed() && holders.contains(&thing) {
            holders.extend(above.iter_ancestors(thing));
        }
    }
    any || moved.iter().any(|(thing, at, _, body)| !body && at.is_changed() && holders.contains(&thing) && children.iter_descendants(thing).any(|c| parts.contains(c)))
}

/// The mesh as it looks, up to `top` above where it stands. Higher than that
/// nobody walks into it.
/// Nobody reaches a trunk above this.
pub(super) const TRUNK_TOP: f32 = 2.4;

fn lower_part(mesh: &Mesh, top: f32) -> Option<Collider> {
    let corners: Vec<Vec3> = mesh.triangles().ok()?.filter(|t| t.vertices.iter().any(|p| p.y < top)).flat_map(|t| t.vertices).collect();
    let faces = (0..corners.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect::<Vec<_>>();
    (!faces.is_empty()).then(|| Collider::trimesh(corners, faces))
}

/// For something quite flat, such as a sheet of paper, whose hull would have no body: its box, a
/// centimetre thick. None for anything else.
fn slab(mesh: &Mesh) -> Option<Collider> {
    const THIN: f32 = 0.005;
    let around = mesh.get_aabb()?;
    let (middle, half) = (Vec3::from(around.center), Vec3::from(around.half_extents));
    if half.min_element() >= THIN * 0.1 {
        return None;
    }
    let half = half.max(Vec3::splat(THIN));
    let corners: Vec<Vec3> = (0..8).map(|n| middle + half * Vec3::new([-1.0, 1.0][n & 1], [-1.0, 1.0][n >> 1 & 1], [-1.0, 1.0][n >> 2])).collect();
    Collider::convex_hull(&corners)
}

/// Switch `firm_tops`: known here too, for whoever makes solids has no switches at hand.
static FIRM: AtomicBool = AtomicBool::new(true);

/// A hull on which things lie still, and which lies still itself. Of a face the engine looks at the first four corners only (parry,
/// `local_support_feature`). Mara's nightstand has six, and the first four make a strip of 3 mm at its rear edge: the book on it had
/// one point to lie on and turned about it for ever. So each level face gets four corners, as far apart as there are; the others go a
/// few millimetres back, more the further out they lie, for a hull smooths away what slopes less than a degree and a half. A face whose
/// first four carry well enough stays as it is, and so does a shape that would lose more than a centimetre: feet would sink into the
/// round paving in the yard, six metres wide, by five. The centimetre is one of the model's own: put up larger, it is more.
fn firm(hull: ConvexPolyhedron, ways: &[Vec3]) -> ConvexPolyhedron {
    const MOST: f32 = 0.01;
    let firmer = four_cornered(hull.clone(), ways);
    let inside = |p: &Vec3| firmer.faces().iter().all(|f| f.normal.dot(*p - firmer.points()[firmer.vertices_adj_to_face()[f.first_vertex_or_edge as usize] as usize]) <= MOST);
    if hull.points().iter().all(inside) { firmer } else { hull }
}

fn four_cornered(mut hull: ConvexPolyhedron, ways: &[Vec3]) -> ConvexPolyhedron {
    /// Of what four corners could carry, as much is enough.
    const ENOUGH: f32 = 0.3;
    const SLOPES: f32 = 0.045;
    const LEAST: f32 = 0.002;
    // Mostly once is enough; where the ground plan is uneven another face comes up.
    for _ in 0..8 {
        let (size, was) = (hull.local_aabb().extents(), hull.points());
        let least = (size.min_element() * 0.1).min(LEAST);
        let mut points = was.to_vec();
        let mut done = true;
        for way in ways {
            let Some(face) = hull.faces().iter().max_by(|a, b| a.normal.dot(*way).total_cmp(&b.normal.dot(*way))) else { continue };
            let (from, many, out) = (face.first_vertex_or_edge as usize, face.num_vertices_or_edges as usize, face.normal);
            if many <= 4 || out.dot(*way) < 0.95 {
                continue;
            }
            let on: Vec<usize> = hull.vertices_adj_to_face()[from..from + many].iter().map(|v| *v as usize).collect();
            // The two that are furthest from each other, and on either side the one furthest from the line between them.
            let far = |(a, b): (usize, usize)| was[a].distance_squared(was[b]);
            let Some((a, b)) = on.iter().flat_map(|a| on.iter().map(move |b| (*a, *b))).max_by(|x, y| far(*x).total_cmp(&far(*y))) else { continue };
            let beside = (was[b] - was[a]).cross(out);
            let off = |i: &usize| beside.dot(was[*i] - was[a]);
            let Some(c) = on.iter().copied().max_by(|x, y| off(x).total_cmp(&off(y))) else { continue };
            let Some(d) = on.iter().copied().min_by(|x, y| off(x).total_cmp(&off(y))) else { continue };
            let ring = [a, c, b, d];
            let carries = |four: &[usize]| (was[four[2]] - was[four[0]]).cross(was[four[3]] - was[four[1]]).length();
            if carries(&on) >= ENOUGH * carries(&ring) {
                continue;
            }
            for i in on.into_iter().filter(|i| !ring.contains(i)) {
                let past = |k: usize| (was[ring[(k + 1) % 4]] - was[ring[k]]).cross(out).normalize_or_zero().dot(was[i] - was[ring[k]]);
                points[i] -= out * ((0..4).map(past).fold(0.0, f32::max) * SLOPES).max(least);
                done = false;
            }
        }
        if done {
            break;
        }
        let Some(next) = ConvexPolyhedron::from_convex_hull(&points) else { break };
        hull = next;
    }
    hull
}

fn hull(mesh: &Mesh, ways: &[Vec3], firmly: bool) -> Option<Collider> {
    let plain = Collider::convex_hull_from_mesh(mesh)?;
    match plain.shape().as_convex_polyhedron() {
        Some(shape) if firmly => Some(SharedShape::new(firm(shape.clone(), ways)).into()),
        _ => Some(plain),
    }
}

/// Whether solids are made firm just now, for whoever keeps them from one area to the next.
pub fn firmly() -> bool {
    FIRM.load(Relaxed)
}

/// What stands fast is lain on from above; what is loose comes to lie on any of its sides.
const FROM_ABOVE: [Vec3; 1] = [Vec3::Y];
const ALL_WAYS: [Vec3; 6] = [Vec3::Y, Vec3::NEG_Y, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];

/// Build the collider, or `None` if there is nothing to walk into.
pub fn collider(solid: Option<SolidDef>, mesh: &Mesh) -> Option<Collider> {
    collider_as(solid, mesh, firmly())
}

pub(super) fn collider_as(solid: Option<SolidDef>, mesh: &Mesh, firmly: bool) -> Option<Collider> {
    match solid {
        None | Some(SolidDef::Boat) => Collider::trimesh_from_mesh(mesh),
        Some(SolidDef::None) => None,
        // What moves has to be a body: `let_go` puts it inside another shape, which a shell cannot be.
        Some(SolidDef::Loose { .. }) => slab(mesh).or_else(|| hull(mesh, &ALL_WAYS, firmly)),
        Some(SolidDef::Hull) => {
            hull(mesh, &FROM_ABOVE, firmly).or_else(|| Collider::trimesh_from_mesh(mesh))
        }
        // Trees lean and bend, so theirs is cut from the tree itself. People are
        // shorter than this, and an upright post will do for them.
        Some(SolidDef::Trunk { height, .. }) if height > 2.5 => lower_part(mesh, TRUNK_TOP),
        Some(SolidDef::Trunk { radius, height }) => Some(Collider::capsule_endpoints(
            radius,
            Vec3::Y * radius,
            Vec3::Y * (height - radius).max(radius),
        )),
    }
}

/// The cove as it comes out of Blender: what is solid there, and every model with its place and its meshes.
#[cfg(test)]
pub fn cove() -> (crate::area::Layout, Vec<(String, Transform, Vec<Mesh>)>) {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/areas/twinmoon_cove/");
    let raw = std::fs::read(format!("{folder}scene.glb")).unwrap();
    let long = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
    let scene: serde_json::Value = serde_json::from_slice(&raw[20..20 + long]).unwrap();
    let layout: crate::area::Layout = serde_json::from_str(&std::fs::read_to_string(format!("{folder}layout.json")).unwrap()).unwrap();
    let bytes = &raw[28 + long..];
    let number = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
    // Where an accessor's numbers begin, how far apart they are, and how many.
    let numbers = |of: &serde_json::Value, size: usize| {
        let a = &scene["accessors"][number(of)];
        let view = &scene["bufferViews"][number(&a["bufferView"])];
        (number(&view["byteOffset"]) + number(&a["byteOffset"]), number(&view["byteStride"]).max(size), number(&a["count"]), number(&a["componentType"]))
    };
    let mesh_of = |part: &serde_json::Value| {
        let (from, step, many, _) = numbers(&part["attributes"]["POSITION"], 12);
        let points: Vec<[f32; 3]> = (0..many).map(|i| [0, 4, 8].map(|k| f32::from_le_bytes(bytes[from + i * step + k..][..4].try_into().unwrap()))).collect();
        let wide = if numbers(&part["indices"], 0).3 == 5125 { 4 } else { 2 };
        let (from, step, many, _) = numbers(&part["indices"], wide);
        let faces = (0..many).map(|i| bytes[from + i * step..][..wide].iter().rev().fold(0, |n, b| n << 8 | *b as u32)).collect();
        Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_indices(bevy::mesh::Indices::U32(faces))
    };
    let of = |v: &serde_json::Value, k: usize, or: f32| v[k].as_f64().map_or(or, |x| x as f32);
    let nodes = scene["nodes"].as_array().unwrap().iter().filter_map(|node| {
        let parts = scene["meshes"][number(node.get("mesh")?)]["primitives"].as_array()?;
        let (p, r, s) = (&node["translation"], &node["rotation"], &node["scale"]);
        let at = Transform {
            translation: Vec3::from_array([0, 1, 2].map(|k| of(p, k, 0.0))),
            rotation: Quat::from_array([0, 1, 2, 3].map(|k| of(r, k, if k == 3 { 1.0 } else { 0.0 }))),
            scale: Vec3::from_array([0, 1, 2].map(|k| of(s, k, 1.0))),
        };
        Some((node["name"].as_str().unwrap_or_default().to_string(), at, parts.iter().map(&mesh_of).collect()))
    });
    let all = nodes.collect();
    (layout, all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn of_points(points: Vec<Vec3>) -> Mesh {
        let faces = (0..points.len() as u32 / 3 * 3).collect();
        Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_indices(bevy::mesh::Indices::U32(faces))
    }

    /// Mara's nightstand out of the scene, with her book on it, and a round table: what lies flat there has more than one point to lie on.
    #[test]
    fn a_top_of_many_corners_carries_what_lies_on_it() {
        let (_, scene) = cove();
        let named = |name: &str| scene.iter().find(|(n, ..)| n == name).map(|(_, at, meshes)| (meshes[0].clone(), *at)).unwrap();
        let (stand, stands) = named("House_mara_nightstand");
        let (book, lies) = named("House_book_mara");
        let round = (0..24).map(|i| Vec2::from_angle(i as f32 / 24.0 * std::f32::consts::TAU) * 0.3);
        let round = of_points(round.flat_map(|p| [Vec3::new(p.x, 0.0, p.y), Vec3::new(p.x, 0.5, p.y)]).collect());
        let flat = Transform::from_xyz(0.01, 0.514, 0.0).with_rotation(Quat::from_rotation_y(0.26));
        let cases = [("the nightstand", stand, stands, collider(Some(SolidDef::Loose { density: 1.0 }), &book).unwrap(), lies), ("the round table", round, Transform::IDENTITY, Collider::cuboid(0.24, 0.03, 0.18), flat)];
        for (name, mesh, at, thing, lies) in cases {
            let points = |firmly: bool| {
                let top = hull(&mesh, &FROM_ABOVE, firmly).unwrap();
                let mut found = vec![];
                avian3d::collision::collider::contact_query::contact_manifolds(&top, at.translation, at.rotation, &thing, lies.translation, lies.rotation, 0.01, &mut found);
                found.iter().map(|m| m.points.len()).sum::<usize>()
            };
            assert!(points(true) >= 4, "{name}: {} points", points(true));
            // When the engine has learnt it, all this can go.
            assert!(points(false) < 3, "{name}: as it comes it carries too, with {} points", points(false));
        }
    }

    /// Mending the round paving in the yard would lower its rim by five centimetres, and feet with it.
    #[test]
    fn a_wide_stone_keeps_its_height() {
        let round = (0..24).map(|i| Vec2::from_angle(i as f32 / 24.0 * std::f32::consts::TAU) * 3.0);
        let mesh = of_points(round.flat_map(|p| [Vec3::new(p.x, 0.0, p.y), Vec3::new(p.x, 0.15, p.y)]).collect());
        let [plain, firmer] = [false, true].map(|firmly| hull(&mesh, &FROM_ABOVE, firmly).unwrap());
        assert_eq!(plain.shape().as_convex_polyhedron().unwrap().points(), firmer.shape().as_convex_polyhedron().unwrap().points());
    }

    #[test]
    fn a_worn_thing_is_solid_as_its_plain_shape() {
        use avian3d::prelude::SimpleCollider;
        let text = r#"{"bounds":{"min_x":0,"max_x":1,"min_z":0,"max_z":1,"water_level_y":0},"spawns":{},"lights":[],"beacons":[],"interactables":[],"solids":{},
            "solid_as":{"Barrel":"Plain"},"shells":{"Plain":[{"points":[[0,0,0],[1,0,0],[0,2,0],[0,0,1]],"faces":[[0,1,2],[0,2,3],[0,3,1],[1,3,2]]}]}}"#;
        let layout: crate::area::Layout = serde_json::from_str(text).unwrap();
        assert!(layout.shell_of("Rock").is_none());
        let mesh = layout.shell_of("Barrel").unwrap()[0].mesh();
        for solid in [None, Some(SolidDef::Loose { density: 210.0 })] {
            let size = collider(solid, &mesh).unwrap().aabb(Vec3::ZERO, Quat::IDENTITY, 0.0).size();
            assert!((size - Vec3::new(1.0, 2.0, 1.0)).length() < 0.1, "{size}");
        }
    }

    #[derive(Resource, Default)]
    struct Fits(usize);

    #[test]
    fn a_flat_loose_thing_can_be_put_inside_another_shape() {
        let sheet = Mesh::from(Plane3d::new(Vec3::Y, Vec2::new(0.2, 0.1)));
        let loose = SolidDef::Loose { density: 100.0 };
        let shape = collider(Some(loose), &sheet).unwrap();
        // This is what `let_go` does; a shell of triangles stops the game here.
        let inside = Collider::compound(vec![(Vec3::ZERO, Quat::IDENTITY, shape)]);
        assert!(inside.contains_point(Vec3::ZERO, Quat::IDENTITY, Vec3::new(0.19, 0.004, 0.09)));
        assert!(!inside.contains_point(Vec3::ZERO, Quat::IDENTITY, Vec3::new(0.0, 0.02, 0.0)));
    }

    #[test]
    fn a_solid_follows_the_leg_it_hangs_on_and_rocks_cost_nothing() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, physics()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
            .init_resource::<Fits>()
            .add_systems(FitSolids, |mut n: ResMut<Fits>| n.0 += 1);
        app.finish();
        let area = app.world_mut().spawn(Transform::default()).id();
        app.world_mut().spawn((Transform::from_xyz(9.0, 0.0, 0.0), RigidBody::Static, Collider::sphere(1.0), ChildOf(area)));
        let ship = app.world_mut().spawn((Transform::from_xyz(0.0, 5.0, 0.0), RigidBody::Kinematic, ChildOf(area))).id();
        let leg = app.world_mut().spawn((Transform::from_xyz(1.0, 0.0, 0.0), ChildOf(ship))).id();
        let foot = app.world_mut().spawn((Transform::from_xyz(0.0, -1.0, 0.0), Collider::sphere(0.2), ChildOf(leg))).id();
        for _ in 0..10 {
            app.update();
        }
        let sits = |app: &App| app.world().get::<ColliderTransform>(foot).unwrap().translation;
        assert!(sits(&app).distance(Vec3::new(1.0, -1.0, 0.0)) < 1e-4, "{}", sits(&app));
        let so_far = app.world().resource::<Fits>().0;
        // The ship flies on: nothing has moved in her.
        for i in 0..10 {
            app.world_mut().get_mut::<Transform>(ship).unwrap().translation.x = i as f32 * 0.1;
            app.update();
        }
        assert_eq!(app.world().resource::<Fits>().0, so_far);
        app.world_mut().get_mut::<Transform>(leg).unwrap().translation.y = 0.5;
        for _ in 0..3 {
            app.update();
        }
        assert!(sits(&app).distance(Vec3::new(1.0, -0.5, 0.0)) < 1e-4, "{}", sits(&app));
        assert!(app.world().get::<Position>(foot).unwrap().0.y > 4.4);
    }

    /// Here only whether we ask anew. The physics does not follow the solid there by itself: it marks what a solid hangs on when
    /// that one is hung up, and not when something between them goes over to another.
    #[test]
    fn it_asks_anew_for_whatever_a_solid_is_hung_on_later() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, physics()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
            .init_resource::<Fits>()
            .add_systems(FitSolids, |mut n: ResMut<Fits>| n.0 += 1);
        app.finish();
        let ship = app.world_mut().spawn((Transform::default(), RigidBody::Kinematic)).id();
        let [arm, bone] = [1.0, 2.0].map(|x| app.world_mut().spawn((Transform::from_xyz(x, 0.0, 0.0), ChildOf(ship))).id());
        let hand = app.world_mut().spawn((Transform::default(), ChildOf(bone))).id();
        app.world_mut().spawn((Transform::default(), Collider::sphere(0.2), ChildOf(hand)));
        let update = |app: &mut App| (0..4).for_each(|_| app.update());
        update(&mut app);
        let so_far = app.world().resource::<Fits>().0;
        app.world_mut().get_mut::<Transform>(arm).unwrap().translation.x = 3.0;
        update(&mut app);
        assert_eq!(app.world().resource::<Fits>().0, so_far, "nothing hangs on the arm yet");
        // Not the solid itself but what it hangs on goes over to the other, and then that one moves.
        app.world_mut().entity_mut(hand).insert(ChildOf(arm));
        update(&mut app);
        let so_far = app.world().resource::<Fits>().0;
        app.world_mut().get_mut::<Transform>(arm).unwrap().translation.x = 5.0;
        update(&mut app);
        assert!(app.world().resource::<Fits>().0 > so_far);
        // Nothing hangs on the bone any more.
        let so_far = app.world().resource::<Fits>().0;
        app.world_mut().get_mut::<Transform>(bone).unwrap().translation.x = 9.0;
        update(&mut app);
        assert_eq!(app.world().resource::<Fits>().0, so_far);
    }

    /// A stick laid in the boat turns from a body that falls into one that is carried.
    #[test]
    fn a_stick_keeps_its_size_when_its_body_changes_kind() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, physics()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
            .init_resource::<Fits>()
            .add_systems(FitSolids, |mut n: ResMut<Fits>| n.0 += 1);
        app.finish();
        let area = app.world_mut().spawn(Transform::default()).id();
        let stick = app.world_mut().spawn((Transform::from_scale(Vec3::splat(1.4)), RigidBody::Dynamic, ChildOf(area))).id();
        let solid = app.world_mut().spawn((Transform::from_xyz(0.0, 0.5, 0.0), Collider::sphere(0.2), ChildOf(stick))).id();
        for kind in [RigidBody::Dynamic, RigidBody::Kinematic, RigidBody::Dynamic] {
            app.world_mut().entity_mut(stick).insert(kind);
            for i in 0..10 {
                app.world_mut().get_mut::<Transform>(stick).unwrap().translation.x = i as f32 * 0.1;
                app.update();
            }
            let sits = app.world().get::<ColliderTransform>(solid).unwrap();
            assert!(sits.scale.distance(Vec3::splat(1.4)) < 1e-4 && (sits.translation.y - 0.7).abs() < 1e-4, "{kind:?}: {sits:?}");
        }
        // Once that is seen to, it is quiet again.
        let so_far = app.world().resource::<Fits>().0;
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(app.world().resource::<Fits>().0, so_far);
    }
}
