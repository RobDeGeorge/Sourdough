//! Draws only those sides of the camp fire's shadow map whose light falls on something in view.
//!
//! The map has six, and for each of them what stands round the fire is drawn once more: whoever
//! turns their back on the fire paid for all six. The engine clears a side only when it starts to
//! draw it, so one that is left out keeps what it had. A side that comes into view is drawn in that same
//! picture, so no shadow that is seen changes by it.
//!
//! In `assets/switches.json`: `fire_view`.

use bevy::camera::primitives::CUBE_MAP_FACES;
use bevy::core_pipeline::schedule::RootNonCameraView;
use bevy::math::Vec3A;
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
struct Waits(Option<(Entity, [bool; 6])>);

pub struct FireViewPlugin;

impl Plugin for FireViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Waits>()
            .add_plugins(ExtractResourcePlugin::<Waits>::default())
            .add_systems(PostUpdate, choose.after(TransformSystems::Propagate));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, leave_out.in_set(RenderSystems::PrepareBindGroups));
        }
    }
}

fn choose(
    switches: Res<Switches>,
    mut waits: ResMut<Waits>,
    fires: Query<(Entity, &PointLight, &GlobalTransform, &Flicker)>,
    eyes: Query<(&GlobalTransform, &Projection), With<PlayerCamera>>,
) {
    let burning = fires.iter().find(|(_, light, _, f)| f.casts && light.shadow_maps_enabled);
    let (Some((fire, light, at, _)), Ok((eye, projection)), true) = (burning, eyes.single(), switches.on("fire_view")) else {
        waits.set_if_neq(Waits(None));
        return;
    };
    let at = at.translation();
    let far = eye.translation().distance(at) + light.range;
    let view = projection.get_frustum_corners(-0.05, -far).map(|c| Vec3::from(eye.affine().transform_point3a(Vec3A::from(c))));
    // Where a side looks is the engine's to say: its last two are not in the order one expects.
    waits.set_if_neq(Waits(Some((fire, CUBE_MAP_FACES.map(|side| !may_meet(side.target, at, light.range, &view))))));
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
    let Some((fire, wait)) = waits.and_then(|w| w.0).filter(|_| same) else { return };
    for (side, light, view) in &sides {
        if let LightEntity::Point { face_index, .. } = light
            && view.retained_view_entity.main_entity.id() == fire
            && wait[*face_index]
        {
            commands.entity(side).remove::<RootNonCameraView>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
