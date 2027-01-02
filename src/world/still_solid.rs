//! A few things stand in the way that were drawn together with much that does not, such as cloth, plates and lamps, and so were not solid
//! at all: one walked into the washbasin (note 188). Which corner of which mesh is meant is said here, in metres of that mesh.

use avian3d::prelude::*;
use bevy::prelude::*;

/// The object, and the lower and the upper corner of what is meant: what of a mesh lies wholly in there is solid, as its hull.
const PARTS: [(&str, Vec3, Vec3); 2] = [
    ("House_bath_things", Vec3::new(-1.08, -0.42, -0.27), Vec3::new(-0.62, -0.13, 0.30)),
    // The pipe over the range, for whoever stands on that. The tiles behind it are in the wall.
    ("House_kitchen_things", Vec3::new(-3.33, -0.47, -0.93), Vec3::new(-3.07, 1.28, -0.68)),
];

/// The windows of the tower, solid as they look: one came out through the panes.
const AS_IT_LOOKS: &str = "Station_Tower_Sashes";

/// What of this mesh is solid, though the object it belongs to is not.
pub fn of(name: &str, mesh: &Mesh) -> Option<Collider> {
    if name == AS_IT_LOOKS {
        return Collider::trimesh_from_mesh(mesh);
    }
    let (_, low, high) = PARTS.iter().find(|p| p.0 == name)?;
    let inside = |p: &Vec3| p.cmpge(*low).all() && p.cmple(*high).all();
    let points: Vec<Vec3> = mesh.triangles().ok()?.filter(|t| t.vertices.iter().all(inside)).flat_map(|t| t.vertices).collect();
    // A few corners of something else that reaches in there are nothing to stop at.
    let (least, most) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    if points.len() < 12 || (most - least).min_element() < 0.10 {
        return None;
    }
    Collider::convex_hull(&points)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_meant_is_solid() {
        let basin = Mesh::from(Cuboid::new(0.44, 0.18, 0.54)).translated_by(Vec3::new(-0.85, -0.32, 0.01));
        let mirror = Mesh::from(Cuboid::new(0.02, 0.5, 0.4)).translated_by(Vec3::new(-1.06, 0.4, 0.0));
        let mut both = basin.clone();
        both.merge(&mirror).unwrap();
        let size = |c: Collider| c.aabb(Vec3::ZERO, Quat::IDENTITY, 0.0).size();
        assert!((size(of("House_bath_things", &both).unwrap()) - Vec3::new(0.44, 0.18, 0.54)).abs().max_element() < 0.01);
        assert!(of("House_bath_things", &mirror).is_none() && of("House_great_things", &basin).is_none());
        assert!(of("Station_Tower_Sashes", &mirror).is_some());
    }

    /// The rooms were drawn in Blender and may be drawn again: what is named here has to be there still, and as large.
    #[test]
    fn the_basin_and_the_pipe_are_where_they_are_looked_for() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/areas/island_cove/layout.json");
        // The large island is not in git; without it there is nothing to compare.
        let Ok(layout) = std::fs::read_to_string(root) else { return };
        for name in PARTS.iter().map(|p| p.0).chain([AS_IT_LOOKS]) {
            assert!(layout.contains(&format!("\"{name}\"")), "{name} is not on the island any more");
        }
    }
}
