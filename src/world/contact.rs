//! Where things touch. A thing standing on the ground keeps the light of the
//! sky from what is just under and beside it; without that it seems to float.
//! Built things carry this baked (blender/lib/shade.py); loose ones move, so
//! the nearest few are told to the shader as round lumps, and crabs with them.
//!
//! All paint reads them from one small picture, and only the renderer writes into that. When each surface
//! carried them itself, one thing that rolled or trembled had hundreds of surfaces made ready anew, in one picture 15 ms long.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::TexelCopyBufferLayout;
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};

use super::boat::Boat;
use super::crabs::Whereabouts;
use super::loose::Loose;
use super::painted::{NEAR, NEARBY};
use crate::player::PlayerCamera;

const REACH: f32 = 16.0;
/// The same for crabs.
const FEET: f32 = 3.5;

/// What lies close by: middle, and how big it is; the nearest come first.
#[derive(Resource, Clone, Copy, Default, ExtractResource)]
#[extract_app(RenderApp)]
struct Lumps([Vec4; NEAR]);

/// Where shoes press on the ground, each place with how large it is. Told anew in every picture by `body.rs`.
#[derive(Resource, Default)]
pub struct Soles(pub Vec<Vec4>);

/// The same for the iron feet of a robot that is out of its bay: `robots/walk.rs`.
#[derive(Resource, Default)]
pub struct Treads(pub Vec<Vec4>);

/// Rods that lie on the ground or just above it, as the Skimmer's skids do: `skimmer_model.rs`.
#[derive(Resource, Default)]
pub struct Rods(pub Vec<[Vec4; 2]>);

/// A rod from here to there, so thick. It takes two places; the shader knows it by the hundred on top (`beside_things`).
pub fn rod(from: Vec3, to: Vec3, round: f32) -> [Vec4; 2] {
    [from.extend(100.0 + round), to.extend(round)]
}

pub struct ContactPlugin;

impl Plugin for ContactPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lumps>().init_resource::<Soles>().init_resource::<Treads>().init_resource::<Rods>().add_plugins(ExtractResourcePlugin::<Lumps>::default()).add_systems(Update, touch.in_set(crate::state::Playing));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, write.in_set(RenderSystems::PrepareResources).run_if(resource_exists::<Lumps>));
        }
    }
}

fn touch(
    eye: Single<&Transform, With<PlayerCamera>>,
    things: Query<(&Transform, &Loose), (With<RigidBody>, Without<Boat>)>,
    (crabs, soles, treads, rods): (Res<Whereabouts>, Res<Soles>, Res<Treads>, Res<Rods>),
    mut lumps: ResMut<Lumps>,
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
    let near = crabs.0.iter().filter(|c| c.truncate().distance(eye.translation) < FEET).map(|crab| {
        // The belly, a finger's breadth over the sand; it fades in as one comes near.
        let much = ((FEET - crab.truncate().distance(eye.translation)) * 1.5).min(1.0);
        (crab.truncate() + Vec3::Y * 0.022 * crab.w).extend(0.034 * crab.w * much)
    });
    // Feet first, a robot's and one's own: where much lies about, nothing would be left for them. And nothing without a size, for there the
    // shader stops looking.
    // Rods come first of all, or one might lose its other end.
    let all = rods.0.iter().flatten().copied().chain(treads.0.iter().copied()).chain(soles.0.iter().copied()).chain(found.into_iter().map(|f| f.1)).chain(near).filter(|l| l.w > 0.0);
    let mut now = [Vec4::ZERO; NEAR];
    for (slot, lump) in now.iter_mut().zip(all) {
        *slot = lump;
    }
    // Half a centimetre is not to be seen.
    if !now.iter().zip(&lumps.0).all(|(a, b)| a.distance_squared(*b) < 0.00003) {
        lumps.0 = now;
    }
}

/// Straight into the picture on the card. Changed as an asset, it would have all paint made ready anew.
fn write(lumps: Res<Lumps>, pictures: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>, mut owed: Local<bool>) {
    *owed |= lumps.is_changed();
    let Some(picture) = pictures.get(NEARBY.id()).filter(|_| *owed) else { return };
    *owed = false;
    let numbers: Vec<u8> = lumps.0.iter().flat_map(|l| l.to_array()).flat_map(f32::to_le_bytes).collect();
    queue.write_texture(picture.texture.as_image_copy(), &numbers, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16 * NEAR as u32), rows_per_image: None }, picture.texture_descriptor.size);
}
