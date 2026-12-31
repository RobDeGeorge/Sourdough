//! Nobody stays under the land (the owner's note 93: they fell through it by the smithy, and swam in the sea beneath).
//!
//! Land in tiles is a thin sheet with nothing under it. A body whose feet are up to half a metre below it is pushed back up;
//! from there to a metre it hangs in it, and deeper it falls out at the bottom: whoever comes down from flying low, with
//! only the head above the ground. So after each step: is the sheet between head and feet, or the first thing overhead? In a cave or the
//! well something else is overhead, or nothing. Where a place with its own ground is set into the land, only that ground counts:
//! the land's sheet runs on under it and through its cellar.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::motion::Motion;

/// Feet so far below the land are not just between two of its points.
const SUNK: f32 = 0.20;
/// Higher than any land above any sea.
const FAR: f32 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    No,
    /// In the ground, with the head out of it. The land is so high there.
    Sunk(f32),
    /// Wholly below. The land is so high there.
    Below(f32),
}

/// `land` says whether something solid is land.
pub fn under(space: &SpatialQuery, filter: &SpatialQueryFilter, land: &impl Fn(Entity) -> bool, m: &Motion) -> Under {
    let head = m.pos + Vec3::Y * m.half();
    if let Some(hit) = space.cast_ray_predicate(head, Dir3::NEG_Y, 2.0 * m.half() - SUNK, true, filter, &|e| land(e)) {
        return Under::Sunk(head.y - hit.distance);
    }
    match space.cast_ray(head, Dir3::Y, FAR, true, filter) {
        Some(hit) if land(hit.entity) => Under::Below(head.y + hit.distance),
        _ => Under::No,
    }
}

#[cfg(test)]
mod tests {
    use super::super::motion::tests::{TICK, block, world};
    use super::super::motion::{Solids, advance, body_collider};
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// The cove's own ground lies up to a metre over the land's sheet: who lies between the two has fallen through, and only
    /// asking for the upper one shows it.
    #[test]
    fn between_a_places_own_ground_and_the_land_below_one_is_under_the_ground() {
        let own = Mesh::from(Plane3d::new(Vec3::Y, Vec2::splat(16.0)));
        for (gap, feet) in [(1.1, 6.0), (0.6, 6.0), (3.0, 6.0)] {
            let mut app = world([land(), (Collider::trimesh_from_mesh(&own).unwrap(), Transform::from_xyz(0.0, 6.0 + gap, 0.0))]);
            let told = app
                .world_mut()
                .run_system_once(move |query: MoveAndSlide, all: Query<(Entity, &Collider)>| {
                    let field = |e: Entity| all.get(e).is_ok_and(|(_, c)| c.shape_scaled().as_heightfield().is_some());
                    let sheet = |e: Entity| all.get(e).is_ok_and(|(_, c)| c.shape_scaled().as_trimesh().is_some());
                    let filter = SpatialQueryFilter::default();
                    let m = Motion::standing_at(Vec3::new(0.0, feet + 0.05, 0.0));
                    let on = Motion::standing_at(Vec3::new(0.0, feet + gap + 0.05, 0.0));
                    let space = &query.spatial_query;
                    (under(space, &filter, &field, &m), under(space, &filter, &sheet, &m), under(space, &filter, &sheet, &on))
                })
                .unwrap();
            assert_eq!(told.0, Under::No, "the land's sheet alone holds them, so it says nothing");
            assert!(matches!(told.1, Under::Sunk(y) | Under::Below(y) if (y - feet - gap).abs() < 0.05), "{gap}: {told:?}");
            assert_eq!(told.2, Under::No, "and who stands on top is left alone");
        }
    }

    /// Land with a gentle slope, 6 m up in the middle, over the floor that every test has.
    fn land() -> (Collider, Transform) {
        let heights = (0..=32).map(|i| (0..=32).map(|_| 5.0 + i as f32 / 16.0).collect()).collect();
        (Collider::heightfield(heights, Vec3::new(32.0, 1.0, 32.0)), Transform::default())
    }

    fn told(feet: Vec3, more: Option<(Collider, Transform)>) -> (Under, f32) {
        let mut app = world(std::iter::once(land()).chain(more));
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide, all: Query<(Entity, &Collider)>| {
                let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let mut m = Motion::standing_at(feet);
                let is = |e: Entity| all.get(e).is_ok_and(|(_, c)| c.shape_scaled().as_heightfield().is_some());
                let first = under(&query.spatial_query, &filter, &is, &m);
                for _ in 0..64 {
                    advance(&mut m, &solids, Vec3::ZERO, false, TICK);
                }
                (first, m.feet().y)
            })
            .unwrap()
    }

    #[test]
    fn whoever_begins_deep_in_the_land_does_not_come_up_and_that_is_noticed() {
        for deep in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.8, 1.0, 1.5] {
            println!("{deep} m deep: {:?}", told(Vec3::new(0.0, 6.0 - deep, 0.0), None));
        }
        let (first, end) = told(Vec3::new(0.0, 6.05, 0.0), None);
        assert!(first == Under::No && (end - 6.0).abs() < 0.1, "{first:?} {end}");
        for deep in [0.3, 0.5, 0.8, 1.0, 1.5] {
            let (first, _) = told(Vec3::new(0.0, 6.0 - deep, 0.0), None);
            assert!(matches!(first, Under::Sunk(y) if (y - 6.0).abs() < 0.05), "{deep}: {first:?}");
        }
        let (first, _) = told(Vec3::new(0.0, 1.0, 0.0), None);
        assert!(matches!(first, Under::Below(y) if (y - 6.0).abs() < 0.05), "{first:?}");
    }

    #[test]
    fn in_a_cave_there_is_rock_overhead() {
        let roof = block(Vec3::new(8.0, 0.5, 8.0), Vec3::new(0.0, 4.0, 0.0));
        assert_eq!(told(Vec3::new(0.0, 1.0, 0.0), Some(roof)).0, Under::No);
    }
}
