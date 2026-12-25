//! Where things touch. A thing standing on the ground keeps the light of the
//! sky from what is just under and beside it; without that it seems to float.
//! Built things carry this baked (blender/lib/shade.py); loose ones move, so
//! the nearest few are told to the shader as round lumps.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::boat::Boat;
use super::loose::Loose;
use super::painted::{NEAR, Painted};
use crate::player::PlayerCamera;
use crate::state::AppState;

const REACH: f32 = 16.0;

pub struct ContactPlugin;

impl Plugin for ContactPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, touch.run_if(in_state(AppState::Playing)));
    }
}

fn touch(
    eye: Single<&Transform, With<PlayerCamera>>,
    things: Query<(&Transform, &Loose), (With<RigidBody>, Without<Boat>)>,
    mut painted: ResMut<Assets<Painted>>,
    mut told: Local<[Vec4; NEAR]>,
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
    if *known == count && now.iter().zip(told.iter()).all(|(a, b)| a.distance_squared(*b) < 0.0004) {
        return;
    }
    (*told, *known) = (now, count);
    painted.iter_mut().for_each(|(_, m)| m.extension.surface.near = now);
}
