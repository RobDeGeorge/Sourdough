//! Lamps whose shadows move, such as the camp fire and the lantern in the hand, are the engine's, and the lines that
//! light by them are dear for the ground even where none burns: 0.4 to 0.9 ms. So the ground in tiles has them in its shader
//! only while the light of such a lamp may be in sight. With no lamp in sight both shaders say the same, so nothing jumps.

use bevy::camera::primitives::{Frustum, Sphere};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::painted::Painted;
use super::tiles::Land;
use crate::world::layers::Layer;
use crate::area::InArea;
use crate::player::PlayerCamera;
use crate::switches::Switches;

/// Metres that a lamp's light is taken to reach further than it does: the shader is there before the light is.
const EARLY: f32 = 6.0;
/// Seconds the lines stay after the last lamp left sight. To change them has all ground sorted anew.
const STAYS: f32 = 3.0;
/// The copy that makes the graphics card ready lies so deep, for so many seconds.
const DEEP: f32 = 30.0;
const READY: f32 = 8.0;

/// A piece of ground under the ground which wears the shader with lamps from the start on, or all ground
/// would be gone for a moment when the first lamp is lit.
#[derive(Component)]
struct Ready(f32);

pub struct LamplitPlugin;

impl Plugin for LamplitPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (choose.after(bevy::camera::visibility::VisibilitySystems::UpdateFrusta), get_ready).run_if(resource_exists::<Land>));
    }
}

/// Whether light that reaches `range` from `at` may fall on something that one of these eyes sees.
fn in_sight(views: &[&Frustum], at: Vec3, range: f32) -> bool {
    let light = Sphere { center: at.into(), radius: range + EARLY };
    views.iter().any(|view| view.intersects_sphere(&light, false))
}

#[allow(clippy::type_complexity)]
fn choose(
    (land, switches, time): (Res<Land>, Res<Switches>, Res<Time<Real>>),
    mut painted: ResMut<Assets<Painted>>,
    eyes: Query<(&Frustum, &Camera, Has<PlayerCamera>), With<Camera3d>>,
    points: Query<(&PointLight, &GlobalTransform, &InheritedVisibility, Option<&RenderLayers>)>,
    spots: Query<(&SpotLight, &GlobalTransform, &InheritedVisibility, Option<&RenderLayers>)>,
    mut last: Local<f32>,
) {
    // While one's own eye is shut, as behind the page of the character, the ground stays as it was left: it has to be right in the
    // very picture in which the eye opens.
    if eyes.iter().any(|(_, camera, own)| own && !camera.is_active) {
        return;
    }
    // Through a portal or in a mirror one sees with other eyes than one's own.
    let views: Vec<&Frustum> = eyes.iter().filter(|(_, camera, _)| camera.is_active).map(|(view, ..)| view).collect();
    if views.is_empty() {
        return;
    }
    let ours = |layers: Option<&RenderLayers>| layers.is_none_or(|l| l.intersects(&RenderLayers::layer(0)) || l.intersects(&super::lights::FIRELIT));
    let lit = points.iter().any(|(l, at, seen, on)| l.intensity > 0.0 && seen.get() && ours(on) && in_sight(&views, at.translation(), l.range))
        || spots.iter().any(|(l, at, seen, on)| l.intensity > 0.0 && seen.get() && ours(on) && in_sight(&views, at.translation(), l.range));
    let now = time.elapsed_secs();
    if lit || !switches.on("lamplit_ground") {
        *last = now;
    }
    let wanted = *last > 0.0 && now - *last < STAYS;
    if painted.get(&land.paint).is_some_and(|p| p.extension.lamps != wanted)
        && let Some(mut paint) = painted.get_mut(&land.paint)
    {
        paint.extension.lamps = wanted;
        debug!("the ground is painted {} lamps", if wanted { "with" } else { "without" });
    }
}

#[allow(clippy::type_complexity)]
fn get_ready(
    mut commands: Commands,
    (land, time): (Res<Land>, Res<Time<Real>>),
    mut painted: ResMut<Assets<Painted>>,
    tiles: Query<(&Mesh3d, &MeshMaterial3d<Painted>, &Transform), Without<Ready>>,
    copies: Query<(Entity, &Ready)>,
    mut done: Local<Option<AssetId<Painted>>>,
) {
    let now = time.elapsed_secs();
    for (copy, until) in &copies {
        if now > until.0 {
            commands.entity(copy).try_despawn();
        }
    }
    if *done == Some(land.paint.id()) {
        return;
    }
    let Some((mesh, _, at)) = tiles.iter().find(|(_, paint, _)| paint.0 == land.paint) else { return };
    let Some(mut paint) = painted.get(&land.paint).cloned() else { return };
    paint.extension.lamps = !paint.extension.lamps;
    let at = Transform::from_translation(at.translation - Vec3::Y * DEEP);
    commands.spawn(((InArea, Layer::Ground), Ready(now + READY), NotShadowCaster, NoFrustumCulling, Mesh3d(mesh.0.clone()), MeshMaterial3d(painted.add(paint)), at));
    *done = Some(land.paint.id());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lamp_counts_before_its_light_is_in_sight() {
        let lens = Projection::Perspective(PerspectiveProjection { fov: 1.0, aspect_ratio: 1.0, near: 0.1, far: 2000.0, ..default() });
        let view = lens.compute_frustum(&GlobalTransform::IDENTITY);
        assert!(in_sight(&[&view], Vec3::new(0.0, 0.0, -300.0), 12.0), "far ahead");
        assert!(in_sight(&[&view], Vec3::new(0.0, 0.0, 14.0), 12.0), "behind, its light still ends behind");
        assert!(!in_sight(&[&view], Vec3::new(0.0, 0.0, 30.0), 12.0), "well behind");
        assert!(!in_sight(&[&view], Vec3::new(200.0, 0.0, -20.0), 12.0), "far to the side");
        let behind = lens.compute_frustum(&GlobalTransform::from(Transform::from_xyz(200.0, 0.0, 20.0)));
        assert!(in_sight(&[&view, &behind], Vec3::new(200.0, 0.0, -20.0), 12.0), "seen through a portal");
    }
}
