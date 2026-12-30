//! What grows under the ground brush goes up and down with the ground while one works; when the hand lets go it grows anew.
//! It wears a paint of its own then, with a picture of how far the ground has moved. What grows anew wears the usual one,
//! so nothing is lifted twice, and no other plant pays for it.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::{Land, SMALLEST, Square};
use crate::world::layers::Layer;
use crate::area::InArea;
use crate::world::painted::Painted;

/// Points to a side, two to a metre: more than twice as far as grass is seen, so no two places in sight share one.
const SIDE: i32 = 320;
/// The copies that make the graphics card ready lie so deep, for so many seconds.
const DEEP: f32 = 8.0;
/// So much higher and lower a piece may be drawn than it grew. Drawing all of them, also behind the eye, took 2 ms.
const MOST: f32 = 12.0;
const READY: f32 = 6.0;

#[derive(Resource, Default)]
pub(super) struct Lifted {
    by: Vec<f32>,
    picture: Handle<Image>,
    /// The usual paint, and the one that is lifted.
    paints: Vec<(Handle<Painted>, Handle<Painted>)>,
    /// Squares whose plants wear it in this stroke.
    worn: HashSet<Square>,
}

fn place(p: IVec2) -> usize {
    let p = p.rem_euclid(IVec2::splat(SIDE));
    (p.y * SIDE + p.x) as usize
}

fn picture(by: &[f32]) -> Image {
    let bytes = by.iter().flat_map(|v| v.to_le_bytes()).collect();
    Image::new(Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 }, TextureDimension::D2, bytes, TextureFormat::R32Float, RenderAssetUsages::RENDER_WORLD)
}

impl Lifted {
    /// The plants of a square put it on, once in a stroke. `stands`: older ones there still wear it.
    pub(super) fn wear(&mut self, s: Square, parts: &[Entity], stands: bool, looks: &Query<&MeshMaterial3d<Painted>>, commands: &mut Commands) {
        if self.paints.is_empty() || stands || !self.worn.insert(s) {
            return;
        }
        let least = IVec2::new(s.x, s.y) * SMALLEST * 2;
        for k in 0..(SMALLEST * 2).pow(2) {
            self.by[place(least + IVec2::new(k % (SMALLEST * 2), k / (SMALLEST * 2)))] = 0.0;
        }
        for part in parts {
            if let Ok(look) = looks.get(*part)
                && let Some((_, lifted)) = self.paints.iter().find(|(usual, _)| *usual == look.0)
            {
                commands.entity(*part).insert((MeshMaterial3d(lifted.clone()), NoAutoAabb)).entry::<Aabb>().and_modify(|mut size| size.half_extents.y += MOST);
            }
        }
    }

    pub(super) fn add(&mut self, p: IVec2, by: f32) {
        if let Some(v) = self.by.get_mut(place(p)) {
            *v += by;
        }
    }

    /// To the graphics card. A picture as large as before takes the place of the old one there: the paints need not be
    /// touched, which had all that wears them sorted anew in every picture.
    pub(super) fn show(&self, images: &mut Assets<Image>) {
        if !self.paints.is_empty() {
            _ = images.insert(self.picture.id(), picture(&self.by));
        }
    }

    pub(super) fn let_go(&mut self) {
        self.worn.clear();
    }
}

/// Once Build Mode is open: the paints, and a copy of what grows near by under the ground, or the
/// first stroke would find the shaders missing and the grass would be gone for a moment.
#[allow(clippy::type_complexity)]
pub(super) fn get_ready(
    mut commands: Commands,
    (brush, land, time): (Res<super::brush::Brush>, Res<Land>, Res<Time<Real>>),
    (mut lifted, mut images, mut painted): (ResMut<Lifted>, ResMut<Assets<Image>>, ResMut<Assets<Painted>>),
    parts: Query<(&Mesh3d, &MeshMaterial3d<Painted>, &GlobalTransform)>,
    mut until: Local<Option<(f32, Vec<Entity>)>>,
) {
    if let Some((end, copies)) = &mut *until
        && time.elapsed_secs() > *end
    {
        // The area may have taken them along.
        copies.drain(..).for_each(|e| commands.entity(e).try_despawn());
        *until = None;
    }
    let usual: Vec<_> = land.grass_paint.all().cloned().collect();
    if !brush.on || lifted.paints.iter().map(|(a, _)| a).eq(usual.iter()) {
        return;
    }
    let Some(meadow) = land.grass.values().filter(|m| !m.parts.is_empty()).max_by_key(|m| m.parts.len()) else { return };
    lifted.by = vec![0.0; (SIDE * SIDE) as usize];
    lifted.worn.clear();
    lifted.picture = images.add(picture(&lifted.by));
    let mut paints = vec![];
    for paint in usual {
        let Some(mut new) = painted.get(&paint).cloned() else { return };
        new.extension.lifted = Some(lifted.picture.clone());
        paints.push((paint, painted.add(new)));
    }
    lifted.paints = paints;
    let mut copies = vec![];
    for (mesh, look, at) in meadow.parts.iter().filter_map(|part| parts.get(*part).ok()) {
        if let Some((_, new)) = lifted.paints.iter().find(|(a, _)| *a == look.0) {
            let at = at.translation() - Vec3::Y * DEEP;
            copies.push(commands.spawn(((InArea, Layer::Grass), NotShadowCaster, NoFrustumCulling, Mesh3d(mesh.0.clone()), MeshMaterial3d(new.clone()), Transform::from_translation(at), VisibilityRange::abrupt(0.0, 1000.0))).id());
        }
    }
    info!("ground brush: plants can be lifted, {} pieces made ready", copies.len());
    *until = Some((time.elapsed_secs() + READY, copies));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_places_in_sight_share_a_point() {
        assert_eq!(place(IVec2::new(-1, 0)), (SIDE - 1) as usize);
        assert!(SIDE as f32 / 2.0 > 2.0 * super::super::GRASS);
    }
}
