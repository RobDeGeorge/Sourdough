//! Draws only those sides of the camp fire's shadow map whose light falls on something in view.
//!
//! The map has six, and for each of them what stands round the fire is drawn once more: whoever
//! turns their back on the fire paid for all six. The engine clears a side only when it starts to
//! draw it, so one that is left out keeps what it had. A side that comes into view is drawn in that same
//! picture, so no shadow that is seen changes by it.
//!
//! `still_fire` goes further: the light the shadows are drawn from stands still, only its brightness flickers. So a side keeps
//! what it has, and those in view take turns, one to a picture; where something moves by the fire it is drawn every time, and
//! so it is in the picture in which something comes, goes, or is hidden there.
//!
//! In `assets/switches.json`: `fire_view`, `still_fire`.

use bevy::camera::primitives::{Aabb, CUBE_MAP_FACES};
use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::core_pipeline::schedule::RootNonCameraView;
use bevy::ecs::entity::EntityHashMap;
use bevy::light::NotShadowCaster;
use bevy::math::Vec3A;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::pbr::{LightEntity, ViewShadowBindings};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::TextureId;
use bevy::render::view::ExtractedView;
use bevy::render::{Render, RenderApp, RenderSystems};

use super::lights::Flicker;
use crate::player::PlayerCamera;
use crate::switches::Switches;

/// Metres of room round a side: shadows are looked up a little beside the place they are for.
const ROOM: f32 = 0.5;

/// Whose sides are left out of this picture, and which.
#[derive(Resource, Clone, Copy, Default, PartialEq, Debug, ExtractResource)]
#[extract_app(RenderApp)]
struct Waits(Option<(Entity, [bool; 6])>, bool);

pub struct FireViewPlugin;

impl Plugin for FireViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Waits>()
            .add_plugins(ExtractResourcePlugin::<Waits>::default())
            .add_systems(PostUpdate, choose.after(TransformSystems::Propagate).after(VisibilitySystems::VisibilityPropagate));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            // The engine's lists of what throws a shadow are up to date by then, for they only hear of changes, and nothing has
            // yet been sorted or sent to the card for a side that waits.
            render.add_systems(Render, leave_out.in_set(RenderSystems::PhaseSort));
        }
    }
}

/// How a thing stood when its shadow was last drawn because of it.
struct Was {
    place: GlobalTransform,
    middle: Vec3,
    size: f32,
}

#[allow(clippy::type_complexity)]
fn choose(
    switches: Res<Switches>,
    mut waits: ResMut<Waits>,
    fires: Query<(Entity, &PointLight, &GlobalTransform, &Flicker)>,
    eyes: Query<(&GlobalTransform, &Projection), With<PlayerCamera>>,
    mut ages: Local<[Option<u32>; 6]>,
    moving: Query<(Entity, &GlobalTransform, Ref<GlobalTransform>, &Aabb, Ref<RenderLayers>, Ref<InheritedVisibility>, Has<SkinnedMesh>), (With<Mesh3d>, Without<NotShadowCaster>)>,
    mut gone: (RemovedComponents<Mesh3d>, RemovedComponents<RenderLayers>, Query<Entity, Added<NotShadowCaster>>),
    mut were: Local<EntityHashMap<Was>>,
) {
    // Read in every picture, or it would hear of long ago later on.
    let gone: Vec<Entity> = gone.0.read().chain(gone.1.read()).chain(gone.2.iter()).collect();
    let burning = fires.iter().find(|(_, light, _, f)| f.casts && light.shadow_maps_enabled);
    let (Some((fire, light, at, _)), Ok((eye, projection)), true) = (burning, eyes.single(), switches.on("fire_view")) else {
        waits.set_if_neq(Waits(None, false));
        *ages = default();
        were.clear();
        return;
    };
    let at = at.translation();
    let far = eye.translation().distance(at) + light.range;
    let view = projection.get_frustum_corners(-0.05, -far).map(|c| Vec3::from(eye.affine().transform_point3a(Vec3A::from(c))));
    // Where a side looks is the engine's to say: its last two are not in the order one expects.
    let seen = CUBE_MAP_FACES.map(|side| may_meet(side.target, at, light.range, &view));
    let still = switches.on("still_fire");
    if still {
        // One's own body is on a layer of its own, and the fire sees that only with `fire_folk`.
        let throws = if switches.on("fire_folk") { super::lights::FIRELIT.with(super::lights::OTHERS) } else { super::lights::FIRELIT };
        let stirs = |ages: &mut [Option<u32>; 6], off: Vec3, size: f32| {
            for (age, side) in ages.iter_mut().zip(CUBE_MAP_FACES) {
                if touches(side.target, off, size) {
                    *age = None;
                }
            }
        };
        // What is gone takes its shadow along at once.
        for thing in gone {
            if let Some(was) = were.remove(&thing) {
                stirs(&mut ages, was.middle - at, was.size);
            }
        }
        // What really moves near the fire has its shadow drawn anew in every picture, whichever sides it is on.
        for (thing, place, changed, bounds, layers, shown, bends) in &moving {
            let turned = layers.is_changed() || shown.is_changed();
            if !(bends || turned || changed.is_changed()) {
                continue;
            }
            if !layers.intersects(&throws) || !shown.get() {
                if let Some(was) = were.remove(&thing) {
                    stirs(&mut ages, was.middle - at, was.size);
                }
                continue;
            }
            let middle = place.transform_point(bounds.center.into());
            let off = middle - at;
            // A body reaches out of the box it was made in.
            let size = place.radius_vec3a(bounds.half_extents) * if bends { 1.3 } else { 1.0 };
            if off.length() - size > light.range {
                if let Some(was) = were.remove(&thing) {
                    stirs(&mut ages, was.middle - at, was.size);
                }
                continue;
            }
            // Many are told their place anew in every picture and have not moved.
            let was = were.insert(thing, Was { place: *place, middle, size });
            if let Some(was) = was {
                if !bends && same_place(&was.place, place, size) {
                    // Creeping counts from where its shadow was drawn.
                    were.insert(thing, was);
                    continue;
                }
                // Its shadow would stay behind.
                stirs(&mut ages, was.middle - at, was.size);
            }
            stirs(&mut ages, off, size);
        }
    }
    let drawn = if still { in_turn(&mut ages, seen) } else { seen };
    waits.set_if_neq(Waits(Some((fire, drawn.map(|d| !d))), still));
}

/// Whether nobody could see in its shadow that it has moved: by less than two millimetres at its rim.
fn same_place(was: &GlobalTransform, is: &GlobalTransform, size: f32) -> bool {
    let (a, b) = (was.affine(), is.affine());
    let turned = [a.matrix3.x_axis - b.matrix3.x_axis, a.matrix3.y_axis - b.matrix3.y_axis, a.matrix3.z_axis - b.matrix3.z_axis];
    let rim = size / is.radius_vec3a(Vec3A::ONE).max(1e-3) * 1.8;
    (a.translation - b.translation).length() + turned.iter().map(|t| t.length()).fold(0.0, f32::max) * rim < 0.002
}

/// Whether a ball `size` large, `off` from the light, throws a shadow through the side that looks along `way`.
fn touches(way: Vec3, off: Vec3, size: f32) -> bool {
    let (a, b) = (way.yzx(), way.zxy());
    [way + a, way - a, way + b, way - b].iter().all(|n| n.normalize().dot(off) > -size)
}

/// The sides in view take turns, one to a picture; what has just come into view does not wait. `ages`: how many pictures ago
/// each was drawn, nothing if it has been out of view since.
fn in_turn(ages: &mut [Option<u32>; 6], seen: [bool; 6]) -> [bool; 6] {
    let mut drawn = [false; 6];
    for i in 0..6 {
        drawn[i] = seen[i] && ages[i].is_none();
        ages[i] = seen[i].then(|| ages[i].map_or(0, |a| a + 1));
    }
    // Something that moves without end on one side does not keep the others waiting: a shadow of what is gone would stay there.
    let many = seen.iter().filter(|s| **s).count() as u32;
    if let Some(oldest) = (0..6).filter(|i| seen[*i]).max_by_key(|i| ages[*i])
        && (drawn == [false; 6] || ages[oldest] >= Some(many))
    {
        drawn[oldest] = true;
        ages[oldest] = Some(0);
    }
    drawn
}

/// Whether the light that goes out through one side can fall on anything in view. Says yes when in doubt.
/// `view`: the corners of what is seen, the four near ones first, each four going round.
fn may_meet(way: Vec3, at: Vec3, range: f32, view: &[Vec3; 8]) -> bool {
    let (a, b) = (way.yzx(), way.zxy());
    // Nothing in view lies on the inner side of one of the four planes round the side, or it is out of reach.
    let outside = [way + a, way - a, way + b, way - b].iter().any(|n| view.iter().all(|c| n.normalize().dot(*c - at) < -ROOM))
        || view.iter().all(|c| way.dot(*c - at) > range + ROOM);
    if outside {
        return false;
    }
    // The other way round: the whole side lies beyond one of the planes round the view.
    let mut lit = [at; 5];
    for (corner, (i, j)) in lit[1..].iter_mut().zip([(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]) {
        *corner = at + (way + a * i + b * j) * range;
    }
    let middle = view.iter().sum::<Vec3>() / 8.0;
    let planes = [[4, 5, 6], [0, 1, 5], [1, 2, 6], [2, 3, 7], [3, 0, 4], [0, 1, 2]];
    !planes.iter().any(|&[p, q, r]| {
        let n = (view[q] - view[p]).cross(view[r] - view[p]).normalize_or_zero();
        // A plane that has no way of its own says nothing.
        let n = if n.dot(middle - view[p]) < 0.0 { -n } else { n };
        n != Vec3::ZERO && lit.iter().all(|c| n.dot(*c - view[p]) < -ROOM)
    })
}

/// A side is drawn because it counts as a view of its own. The engine says so anew for every picture.
fn leave_out(
    mut commands: Commands,
    waits: Option<Res<Waits>>,
    maps: Query<(Entity, &ViewShadowBindings)>,
    sides: Query<(Entity, &LightEntity, &ExtractedView), With<RootNonCameraView>>,
    mut last: Local<Vec<(Entity, TextureId)>>,
) {
    // Another texture, as after a change of size, has nothing in it yet.
    let now: Vec<_> = maps.iter().map(|(view, maps)| (view, maps.point_light_depth_texture.id())).collect();
    let same = *last == now;
    *last = now;
    let still = waits.as_ref().is_some_and(|w| w.1);
    let Some((fire, wait)) = waits.and_then(|w| w.0).filter(|_| same) else { return };
    for (side, light, view) in &sides {
        if let LightEntity::Point { face_index, .. } = light
            && view.retained_view_entity.main_entity.id() == fire
            && wait[*face_index]
        {
            commands.entity(side).remove::<RootNonCameraView>();
            if still {
                commands.entity(side).remove::<ExtractedView>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_side_that_always_moves_does_not_hold_up_the_others() {
        for seen in [[true, true, false, true, false, false], [true; 6]] {
            let many = seen.iter().filter(|s| **s).count();
            let (mut ages, mut last, mut most, mut drew) = ([None; 6], [0usize; 6], 0, 0);
            for picture in 1..=600 {
                ages[0] = None;
                for (i, drawn) in in_turn(&mut ages, seen).into_iter().enumerate().filter(|(i, _)| seen[*i]) {
                    if drawn {
                        (last[i], drew) = (picture, drew + 1);
                    }
                    most = most.max(picture - last[i]);
                }
            }
            assert!(most < 2 * many, "one waited for {most} pictures of {many} sides");
            assert!(drew <= 600 * 2, "never more than the moving one and one besides: {drew}");
        }
    }

    #[test]
    fn sides_take_turns_and_new_ones_do_not_wait() {
        let (mut ages, three) = (default(), [true, true, false, true, false, false]);
        assert_eq!(in_turn(&mut ages, three), three);
        let mut times = [0; 6];
        for _ in 0..30 {
            let drawn = in_turn(&mut ages, three);
            assert_eq!(drawn.iter().filter(|d| **d).count(), 1);
            (0..6).for_each(|i| times[i] += u32::from(drawn[i]));
        }
        assert_eq!(times, [10, 10, 0, 10, 0, 0]);
        assert!(in_turn(&mut ages, [true, true, true, true, false, false])[2]);
        // Out of view and back: what it has is old.
        in_turn(&mut ages, [false; 6]);
        assert_eq!(in_turn(&mut ages, three), three);
    }

    #[test]
    fn what_has_only_been_told_its_place_again_has_not_moved() {
        let at = |x: f32, turn: f32| GlobalTransform::from(Transform::from_xyz(x, 3.0, 7.0).with_rotation(Quat::from_rotation_y(turn)));
        assert!(same_place(&at(5.0, 0.3), &at(5.0, 0.3), 1.0));
        assert!(!same_place(&at(5.0, 0.3), &at(5.01, 0.3), 1.0));
        assert!(!same_place(&at(5.0, 0.3), &at(5.0, 0.32), 1.0));
        assert!(same_place(&at(5.0, 0.3), &at(5.0, 0.3001), 1.0));
    }

    #[test]
    fn what_moves_is_seen_by_every_side_it_touches() {
        let sides = |off, size| WAYS.map(|w| touches(w, off, size));
        assert_eq!(sides(Vec3::new(5.0, 0.5, 0.0), 0.5), [true, false, false, false, false, false]);
        assert_eq!(sides(Vec3::new(3.0, 0.0, 3.0), 0.5), [true, false, false, false, true, false]);
        assert_eq!(sides(Vec3::ZERO, 0.5), [true; 6]);
    }

    const WAYS: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];

    #[test]
    fn only_with_the_switch_and_a_fire_that_throws_shadows() {
        let waits = |on: &[&str], shaded: bool| {
            let mut app = App::new();
            app.init_resource::<Waits>().insert_resource(Switches::with(on)).add_systems(Update, choose);
            // North of the fire, looking north.
            let eye = Transform::from_xyz(4.0, 0.0, 0.0).looking_to(Vec3::X, Vec3::Y);
            app.world_mut().spawn((PlayerCamera::default(), Projection::default(), GlobalTransform::from(eye)));
            app.world_mut().spawn((PointLight { shadow_maps_enabled: shaded, range: 12.0, ..default() }, Flicker::for_tests()));
            app.update();
            app.world().resource::<Waits>().0.map(|w| w.1)
        };
        assert_eq!(waits(&[], true), None);
        assert_eq!(waits(&["fire_view"], false), None);
        let sides = waits(&["fire_view"], true).unwrap();
        assert!(!sides[0] && sides[1], "{sides:?}");
    }

    /// A shadow never stays behind: the side is drawn in the very picture in which something comes, goes or is hidden.
    #[test]
    fn what_goes_takes_its_shadow_along_at_once() {
        type Change = fn(&mut World, Entity);
        let changes: [(&str, Change); 6] = [
            ("gone", |w, e| _ = w.despawn(e)),
            ("hidden", |w, e| *w.get_mut::<InheritedVisibility>(e).unwrap() = InheritedVisibility::HIDDEN),
            ("casts none", |w, e| _ = w.entity_mut(e).insert(NotShadowCaster)),
            ("on another layer", |w, e| _ = w.entity_mut(e).insert(RenderLayers::layer(20))),
            ("carried away", |w, e| *w.get_mut::<GlobalTransform>(e).unwrap() = GlobalTransform::from_xyz(300.0, 0.0, 0.0)),
            ("come", |w, _| _ = post(w)),
        ];
        fn post(world: &mut World) -> Entity {
            let bounds = Aabb::from_min_max(Vec3::splat(-0.1), Vec3::splat(0.1));
            world.spawn((Mesh3d::default(), GlobalTransform::from_xyz(3.0, 0.0, 0.0), bounds, super::super::lights::FIRELIT, InheritedVisibility::VISIBLE)).id()
        }
        for (what, change) in changes {
            // Whatever turn it is just then.
            for wait in 8..14 {
                let mut app = App::new();
                app.init_resource::<Waits>().insert_resource(Switches::with(&["fire_view", "still_fire"])).add_systems(Update, choose);
                let eye = Transform::from_xyz(-6.0, 1.0, 0.0).looking_to(Vec3::X, Vec3::Y);
                app.world_mut().spawn((PlayerCamera::default(), Projection::default(), GlobalTransform::from(eye)));
                app.world_mut().spawn((PointLight { shadow_maps_enabled: true, range: 12.0, ..default() }, Flicker::for_tests()));
                let post = post(app.world_mut());
                let drawn = |app: &mut App| {
                    app.update();
                    app.world().resource::<Waits>().0.unwrap().1.map(|w| !w)
                };
                let before: Vec<_> = (0..wait).map(|_| drawn(&mut app)).collect();
                assert_eq!(before[wait - 1].iter().filter(|d| **d).count(), 1, "all is still, and one is drawn");
                change(app.world_mut(), post);
                assert!(drawn(&mut app)[0], "{what}: its side is drawn at once");
                assert_eq!(drawn(&mut app).iter().filter(|d| **d).count(), 1, "{what}: and then all is still again");
            }
        }
    }

    fn corners(eye: Vec3, looks: Quat, far: f32) -> [Vec3; 8] {
        let lens = Projection::Perspective(PerspectiveProjection { aspect_ratio: 2.0, fov: 1.05, ..default() });
        lens.get_frustum_corners(-0.05, -far).map(|c| eye + looks * Vec3::from(c))
    }

    /// The one thing that must never happen: a side waits although its light falls on a place in view.
    #[test]
    fn a_side_that_lights_something_in_view_is_drawn() {
        let mut met = 0;
        for n in 0..3000 {
            let part = |k: f32| ((n as f32 + 1.0) * k).sin();
            let eye = Vec3::new(part(1.3), part(2.1) * 0.3, part(3.7)) * 13.0;
            let looks = Quat::from_euler(EulerRot::YXZ, part(4.3) * std::f32::consts::PI, part(5.9) * 1.4, 0.0);
            let view = corners(eye, looks, eye.length() + 12.0);
            for m in 0..40 {
                let mix = |k: f32| (((n * 40 + m) as f32 + 1.0) * k).sin().abs();
                let across = |k: usize| view[k].lerp(view[k + 1], mix(1.7)).lerp(view[k + 3].lerp(view[k + 2], mix(1.7)), mix(2.9));
                let place = across(0).lerp(across(4), mix(3.3));
                if place.length() > 12.0 {
                    continue;
                }
                met += 1;
                let side = (0..6).max_by(|a, b| WAYS[*a].dot(place).total_cmp(&WAYS[*b].dot(place))).unwrap();
                assert!(may_meet(WAYS[side], Vec3::ZERO, 12.0, &view), "from {eye} the place {place} is seen, side {side}");
            }
        }
        assert!(met > 5000, "only {met} places tried");
    }

    #[test]
    fn whoever_turns_their_back_on_the_fire_pays_less() {
        // Four metres north of it, looking north.
        let view = corners(Vec3::X * 4.0, Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2), 16.0);
        let seen = WAYS.map(|way| may_meet(way, Vec3::ZERO, 12.0, &view));
        assert!(seen[0], "the north side lights what is seen");
        assert!(!seen[1], "the south side does not");
        // Looking at the fire from there, that side is needed too.
        let view = corners(Vec3::X * 4.0, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), 16.0);
        assert!(may_meet(WAYS[1], Vec3::ZERO, 12.0, &view));
    }
}
