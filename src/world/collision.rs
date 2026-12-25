//! What each thing in an area feels like to walk into.
//!
//! Chosen by object name for now; anything not listed is solid exactly as it
//! looks. Once objects are tagged in Blender, the tag replaces this table.

use avian3d::prelude::*;
use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Walk straight through it.
    None,
    /// Solid exactly as drawn.
    Mesh,
    /// A smooth shell around it: cheaper, and nothing to snag on.
    Hull,
    /// Only the trunk is solid, so branches do not push you about.
    Trunk { radius: f32, height: f32 },
}

/// First match wins.
const RULES: &[(&str, Shape)] = &[
    ("CoastalGrass", Shape::None),
    ("CoastalFern", Shape::None),
    ("CoastalPine", Shape::Trunk { radius: 0.22, height: 4.0 }),
    ("CoastalBoulder", Shape::Hull),
    ("Dock_Barrel", Shape::Hull),
    ("Porch_Barrel", Shape::Hull),
    ("Hearth_WoodenBench", Shape::Hull),
    ("Mara_Keeper", Shape::Trunk { radius: 0.3, height: 1.7 }),
    ("Porch_VisitorLogbook", Shape::None),
    ("Pinnace_MooringRope", Shape::None),
];

/// Lanterns hang overhead or stand on plinths that are solid already.
const PASS_THROUGH: &[&str] = &["Lantern_", "WallLantern", "HangingLantern", "Pinnace_Lantern"];

pub fn shape_for(object: &str) -> Shape {
    if let Some((_, shape)) = RULES.iter().find(|(prefix, _)| object.starts_with(prefix)) {
        return *shape;
    }
    if PASS_THROUGH.iter().any(|part| object.contains(part)) {
        return Shape::None;
    }
    Shape::Mesh
}

/// Build the collider, or `None` if there is nothing to walk into.
pub fn collider(shape: Shape, mesh: &Mesh) -> Option<Collider> {
    match shape {
        Shape::None => None,
        Shape::Mesh => Collider::trimesh_from_mesh(mesh),
        Shape::Hull => {
            Collider::convex_hull_from_mesh(mesh).or_else(|| Collider::trimesh_from_mesh(mesh))
        }
        Shape::Trunk { radius, height } => {
            Some(Collider::capsule_endpoints(radius, Vec3::Y * radius, Vec3::Y * (height - radius)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_objects_are_solid() {
        assert_eq!(shape_for("Some_New_Tower"), Shape::Mesh);
        assert_eq!(shape_for("LanternDock_Planks"), Shape::Mesh);
        assert_eq!(shape_for("CliffPath_LanternPlinths"), Shape::Mesh);
    }

    #[test]
    fn plants_and_lanterns_do_not_block() {
        for name in ["CoastalGrass_12", "CoastalFern_1", "Dock_Lantern_2", "Path_Lantern_4_Bulb"] {
            assert_eq!(shape_for(name), Shape::None, "{name}");
        }
    }
}
