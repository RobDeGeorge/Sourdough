//! In which order solid things are drawn. Bevy goes by numbers handed out in the program, never by
//! distance, and whatever is painted far first and near afterwards is paid for twice: in the browser
//! every pixel of a wall or of the ground is dear. So here what is near and small enough to stand in
//! front goes first, land and sky last; within a step the order stays Bevy's, which changes programs least.
//!
//! In the browser only: elsewhere Bevy draws many things with one command.

use bevy::camera::primitives::Aabb;
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d};
use bevy::prelude::*;
use bevy::render::batching::sort_binned_render_phase;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases};
use bevy::render::sync_world::{MainEntity, MainEntityHashMap};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

use super::tune::Tuned;
use crate::player::PlayerCamera;

/// Pictures between two looks at how far everything is.
const EVERY: u32 = 12;
/// How much of its half size a thing counts as further away than its nearest side.
const LARGE: f32 = 0.35;

/// Steps of distance, by thing. Whatever is not in it, such as the sky, has no size and goes last.
#[derive(Resource, Default, Clone)]
struct Steps {
    /// 0 is Bevy's order, 1 near first, 2 far first, 3 near first in fine steps.
    way: u8,
    of: MainEntityHashMap<u16>,
}

pub struct OrderPlugin;

impl Plugin for OrderPlugin {
    fn build(&self, app: &mut App) {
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

fn step(metres: f32, way: u8) -> u16 {
    let step = (1.0 + metres.max(0.0)).ln() * if way == 3 { 64.0 } else { 4.0 };
    if way == 2 { 1000 - step as u16 } else { step as u16 }
}

fn look(
    tuned: Res<Tuned>,
    camera: Query<&GlobalTransform, With<PlayerCamera>>,
    things: Query<(Entity, &GlobalTransform, &Aabb), With<Mesh3d>>,
    mut steps: ResMut<Steps>,
    mut wait: Local<u32>,
) {
    let way = tuned.tune.order as u8;
    *wait = wait.saturating_sub(1);
    if *wait > 0 && way == steps.way {
        return;
    }
    let Ok(eye) = camera.single() else { return };
    *wait = EVERY;
    steps.way = way;
    steps.of.clear();
    if way == 0 {
        return;
    }
    let eye = eye.translation();
    for (thing, at, bounds) in &things {
        let at = at.affine();
        let middle = at.transform_point3(Vec3::from(bounds.center));
        let m = at.matrix3;
        let half = Vec3::from(m.x_axis.abs() * bounds.half_extents.x + m.y_axis.abs() * bounds.half_extents.y + m.z_axis.abs() * bounds.half_extents.z);
        let away = ((eye - middle).abs() - half).max(Vec3::ZERO).length();
        steps.of.insert(MainEntity::from(thing), step(away + half.length() * LARGE, way));
    }
}

fn hand_over(from: Extract<Res<Steps>>, mut to: ResMut<Steps>) {
    if from.is_changed() {
        *to = (**from).clone();
    }
}

fn put_in_order<T: BinnedPhaseItem>(steps: Res<Steps>, mut phases: ResMut<ViewBinnedRenderPhases<T>>) {
    if steps.way == 0 {
        return;
    }
    let last = if steps.way == 2 { 0 } else { u16::MAX };
    for phase in phases.values_mut() {
        // Stable, so Bevy's order stays within a step.
        phase.batchable_meshes.sort_by_cached_key(|_, bin| {
            bin.entities().keys().filter_map(|thing| steps.of.get(thing)).min().copied().unwrap_or(last)
        });
    }
}
