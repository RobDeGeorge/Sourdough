//! What each thing in an area feels like to walk into.
//!
//! Set per object in Blender with the `solid` property. Anything untagged is
//! solid exactly as it looks.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::area::SolidDef;

/// The mesh as it looks, up to `top` above where it stands. Higher than that
/// nobody walks into it.
fn lower_part(mesh: &Mesh, top: f32) -> Option<Collider> {
    let corners: Vec<Vec3> = mesh.triangles().ok()?.filter(|t| t.vertices.iter().any(|p| p.y < top)).flat_map(|t| t.vertices).collect();
    let faces = (0..corners.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect::<Vec<_>>();
    (!faces.is_empty()).then(|| Collider::trimesh(corners, faces))
}

/// Build the collider, or `None` if there is nothing to walk into.
pub fn collider(solid: Option<SolidDef>, mesh: &Mesh) -> Option<Collider> {
    match solid {
        None | Some(SolidDef::Boat) => Collider::trimesh_from_mesh(mesh),
        Some(SolidDef::None) => None,
        Some(SolidDef::Hull | SolidDef::Loose { .. }) => {
            Collider::convex_hull_from_mesh(mesh).or_else(|| Collider::trimesh_from_mesh(mesh))
        }
        // Trees lean and bend, so theirs is cut from the tree itself. People are
        // shorter than this, and an upright post will do for them.
        Some(SolidDef::Trunk { height, .. }) if height > 2.5 => lower_part(mesh, 2.4),
        Some(SolidDef::Trunk { radius, height }) => Some(Collider::capsule_endpoints(
            radius,
            Vec3::Y * radius,
            Vec3::Y * (height - radius).max(radius),
        )),
    }
}
