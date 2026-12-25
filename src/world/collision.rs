//! What each thing in an area feels like to walk into.
//!
//! Set per object in Blender with the `solid` property. Anything untagged is
//! solid exactly as it looks.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::area::SolidDef;

/// Build the collider, or `None` if there is nothing to walk into.
pub fn collider(solid: Option<SolidDef>, mesh: &Mesh) -> Option<Collider> {
    match solid {
        None | Some(SolidDef::Boat) => Collider::trimesh_from_mesh(mesh),
        Some(SolidDef::None) => None,
        Some(SolidDef::Hull | SolidDef::Loose { .. }) => {
            Collider::convex_hull_from_mesh(mesh).or_else(|| Collider::trimesh_from_mesh(mesh))
        }
        Some(SolidDef::Trunk { radius, height }) => Some(Collider::capsule_endpoints(
            radius,
            Vec3::Y * radius,
            Vec3::Y * (height - radius).max(radius),
        )),
    }
}
