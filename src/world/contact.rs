//! Where things touch. A thing standing on the ground keeps the light of the
//! sky from what is just under and beside it; without that it seems to float.
//! Built things carry this baked (blender/lib/shade.py); loose ones move, so
//! the nearest few are told to the shader as round lumps. Crabs walk all the time, and telling every
//! surface is dear: only the ground hears of those, and only of the ones at one's feet.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::boat::Boat;
use super::crabs::Whereabouts;
use super::loose::Loose;
use super::painted::{LandPaint, NEAR, Painted};
use crate::player::PlayerCamera;
use crate::state::AppState;

const REACH: f32 = 16.0;
/// The same for crabs.
const FEET: f32 = 3.5;

pub struct ContactPlugin;

impl Plugin for ContactPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, touch.run_if(in_state(AppState::Playing)));
    }
}

fn touch(
    eye: Single<&Transform, With<PlayerCamera>>,
    things: Query<(&Transform, &Loose), (With<RigidBody>, Without<Boat>)>,
    crabs: Res<Whereabouts>,
    land: Option<Res<LandPaint>>,
    mut painted: ResMut<Assets<Painted>>,
    mut told: Local<[Vec4; NEAR]>,
    mut walked: Local<[Vec4; NEAR]>,
    mut known: Local<usize>,
) {
    let mut found: Vec<(f32, Vec4)> = things
        .iter()
        // What floats touches nothing, and never keeps still.
        .filter(|(_, thing)| !thing.wet())
        .filter_map(|(at, thing)| {
            let half = thing.half();
            let round = (half.x * half.y * half.z).cbrt() * 1.12;
            let middle = at.transform_point(thing.middle());
            let far = middle.distance(eye.translation);
            (round > 0.07 && far < REACH).then_some((far, middle.extend(round * (1.0 - far / REACH).mul_add(3.0, 0.0).min(1.0))))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut now = [Vec4::ZERO; NEAR];
    for (slot, (_, lump)) in now.iter_mut().zip(&found) {
        *slot = *lump;
    }
    let count = painted.len();
    let same = |a: &[Vec4; NEAR], b: &[Vec4; NEAR], slack: f32| a.iter().zip(b).all(|(a, b)| a.distance_squared(*b) < slack);
    let all = *known != count || !same(&now, &told, 0.0004);
    if all {
        (*told, *known) = (now, count);
        painted.iter_mut().for_each(|(_, m)| m.extension.surface.near = now);
    }
    let mut feet = *told;
    let near = crabs.0.iter().filter(|c| c.truncate().distance(eye.translation) < FEET);
    for (slot, crab) in feet.iter_mut().filter(|s| s.w <= 0.0).zip(near) {
        // The belly, a finger's breadth over the sand; it fades in as one comes near.
        let much = ((FEET - crab.truncate().distance(eye.translation)) * 1.5).min(1.0);
        *slot = (crab.truncate() + Vec3::Y * 0.022 * crab.w).extend(0.034 * crab.w * much);
    }
    if (all || !same(&feet, &walked, 0.00003))
        && let Some(land) = land
    {
        *walked = feet;
        for paint in &land.0 {
            if let Some(mut ground) = painted.get_mut(paint) {
                ground.extension.surface.near = feet;
            }
        }
    }
}
