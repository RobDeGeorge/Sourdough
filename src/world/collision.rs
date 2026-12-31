//! What each thing in an area feels like to walk into.
//!
//! Set per object in Blender with the `solid` property. Anything untagged is
//! solid exactly as it looks.

use avian3d::collision::collider::collider_transform::ColliderTransformPlugin;
use avian3d::physics_transform::PhysicsTransformSystems;
use avian3d::prelude::*;
use bevy::app::PluginGroupBuilder;
use bevy::camera::primitives::MeshAabb;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

use crate::area::SolidDef;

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

/// Build the collider, or `None` if there is nothing to walk into.
pub fn collider(solid: Option<SolidDef>, mesh: &Mesh) -> Option<Collider> {
    match solid {
        None | Some(SolidDef::Boat) => Collider::trimesh_from_mesh(mesh),
        Some(SolidDef::None) => None,
        // What moves has to be a body: `let_go` puts it inside another shape, which a shell cannot be.
        Some(SolidDef::Loose { .. }) => slab(mesh).or_else(|| Collider::convex_hull_from_mesh(mesh)),
        Some(SolidDef::Hull) => {
            Collider::convex_hull_from_mesh(mesh).or_else(|| Collider::trimesh_from_mesh(mesh))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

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
    /// that one is hung up, and not when something between them goes over to another. Nothing in the game
    /// does that (looked through on 31 December): the fisherman is hung on his boat with his solid, and her hull has marked her.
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
