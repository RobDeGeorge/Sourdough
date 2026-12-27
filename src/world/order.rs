//! In which order solid things are drawn. Bevy goes by numbers handed out in the program, never by
//! distance: any new kind of thing can shuffle them, and what is painted far first and near afterwards
//! is paid for twice. In the browser every pixel of a wall or of the ground is dear. So what is near and
//! small enough to stand in front goes first, land and sky last; within a step the order stays Bevy's,
//! which changes programs least. Finer steps won nothing more.
//!
//! 27 December, the same build with either order: in the house 12.4 ms became 11.3, at its door 17.7
//! became 16.1, by the fire 19.3 became 17.6, outside 0.2 less. Far first: 15.6, 20.6, 22.9.
//!
//! In the browser only: elsewhere Bevy draws many things with one command, and keeps them in another list.

use bevy::camera::primitives::Aabb;
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d};
use bevy::prelude::*;
use bevy::render::batching::sort_binned_render_phase;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases};
use bevy::render::sync_world::{MainEntity, MainEntityHashMap};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

use crate::player::PlayerCamera;

/// Pictures between two looks at how far everything is.
const EVERY: u32 = 12;
/// How much of its half size a thing counts as further away than its nearest side.
const LARGE: f32 = 0.35;

/// Steps of distance, by thing. Whatever is not in it, such as the sky, has no size and goes last.
#[derive(Resource, Default, Clone)]
struct Steps(MainEntityHashMap<u8>);

pub struct OrderPlugin;

impl Plugin for OrderPlugin {
    fn build(&self, app: &mut App) {
        if !cfg!(target_arch = "wasm32") {
            return;
        }
        app.init_resource::<Steps>().add_systems(Last, look);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Steps>()
                .add_systems(ExtractSchedule, hand_over)
                .add_systems(
                    Render,
                    (
                        put_in_order::<Opaque3d>.after(sort_binned_render_phase::<Opaque3d>),
                        put_in_order::<AlphaMask3d>.after(sort_binned_render_phase::<AlphaMask3d>),
                    )
                        .in_set(RenderSystems::PhaseSort),
                );
        }
    }
}

/// Which step a thing belongs to, seen from `eye`: each is a quarter again as far as the one before.
fn step(eye: Vec3, at: &GlobalTransform, bounds: &Aabb) -> u8 {
    let at = at.affine();
    let (middle, m, h) = (at.transform_point3(bounds.center.into()), at.matrix3, bounds.half_extents);
    let half = Vec3::from(m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z);
    let away = ((eye - middle).abs() - half).max(Vec3::ZERO).length() + half.length() * LARGE;
    ((1.0 + away).ln() * 4.0) as u8
}

fn look(
    camera: Query<&GlobalTransform, With<PlayerCamera>>,
    things: Query<(Entity, &GlobalTransform, &Aabb), With<Mesh3d>>,
    mut steps: ResMut<Steps>,
    mut wait: Local<u32>,
) {
    if *wait > 0 {
        *wait -= 1;
        return;
    }
    let Ok(eye) = camera.single() else { return };
    *wait = EVERY - 1;
    let eye = eye.translation();
    steps.0.clear();
    steps.0.extend(things.iter().map(|(thing, at, bounds)| (MainEntity::from(thing), step(eye, at, bounds))));
}

fn hand_over(from: Extract<Res<Steps>>, mut to: ResMut<Steps>) {
    if from.is_changed() {
        *to = (**from).clone();
    }
}

fn put_in_order<T: BinnedPhaseItem>(steps: Res<Steps>, mut phases: ResMut<ViewBinnedRenderPhases<T>>) {
    for phase in phases.values_mut() {
        // Stable, so Bevy's order stays within a step. Things drawn together go with the nearest of them.
        phase.batchable_meshes.sort_by_cached_key(|_, bin| {
            bin.entities().keys().filter_map(|thing| steps.0.get(thing)).min().copied().unwrap_or(u8::MAX)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(at: Vec3, half: Vec3) -> u8 {
        step(Vec3::Y * 1.6, &GlobalTransform::from_translation(at), &Aabb { center: Vec3::ZERO.into(), half_extents: half.into() })
    }

    #[test]
    fn what_stands_in_front_goes_first() {
        let chair = seen(Vec3::new(2.0, 0.5, 0.0), Vec3::splat(0.4));
        let house_round_one = seen(Vec3::new(1.0, 1.5, 0.0), Vec3::new(5.0, 2.0, 4.0));
        let tree = seen(Vec3::new(25.0, 3.0, 0.0), Vec3::new(2.0, 3.0, 2.0));
        let ground = seen(Vec3::ZERO, Vec3::new(60.0, 10.0, 60.0));
        assert!(chair <= house_round_one && house_round_one < tree && tree <= ground, "{chair} {house_round_one} {tree} {ground}");
        // The largest and furthest still come before the sky, which has no step.
        assert!(seen(Vec3::X * 1.0e6, Vec3::splat(1.0e6)) < u8::MAX);
    }
}
