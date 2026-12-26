//! Finding somewhere to stand, for whoever asks to go to a spot on the map
//! and does not say how high.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::motion::{BODY_HEIGHT, BODY_RADIUS, HALF_HEIGHT, LOOSE};

/// Higher than anything stands.
const TOP: f32 = 80.0;
const BOTTOM: f32 = -20.0;
/// Steeper than this you would slide off.
const FLAT: f32 = 0.70;
/// Nothing sealed is wider than this, in metres.
const ROOM: f32 = 7.0;
/// How far aside to look when the spot itself is a wall or a rock, in metres.
const RINGS: [f32; 5] = [0.0, 0.6, 1.2, 2.0, 3.0];

/// Every surface straight down through a spot, from the top, with its slope.
/// The land is the last: rocks and walls reach down into it, and in there is
/// room to stand that nobody could get out of.
fn floors(space: &SpatialQuery, land: &impl Fn(Entity) -> bool, filter: &SpatialQueryFilter, x: f32, z: f32) -> Vec<(f32, f32)> {
    let mut found = Vec::new();
    let mut y = TOP;
    // Going on from inside a thing finds its other side.
    while found.len() < 24 && y > BOTTOM {
        let Some(hit) = space.cast_ray(Vec3::new(x, y, z), Dir3::NEG_Y, y - BOTTOM, false, filter) else { break };
        y -= hit.distance;
        found.push((y, hit.normal.y.abs()));
        if land(hit.entity) {
            break;
        }
        y -= 0.02;
    }
    found
}

/// Is there a way out? Walls all round mean the inside of something hollow,
/// such as the tower.
fn open(space: &SpatialQuery, filter: &SpatialQueryFilter, feet: Vec3) -> bool {
    (0..24).any(|i| {
        let (z, x) = (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
        let way = Dir3::new(Vec3::new(x, 0.0, z)).expect("it has a length");
        space.cast_ray(feet + Vec3::Y * 1.2, way, ROOM, true, filter).is_none()
    })
}

/// Where feet can be put down at `x`, `z` or close by: on the ground rather
/// than on a roof, with room for a body, and no deeper than `lowest`.
pub fn stand(space: &SpatialQuery, land: &impl Fn(Entity) -> bool, me: Entity, x: f32, z: f32, lowest: f32) -> Option<Vec3> {
    let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(!LOOSE);
    let body = Collider::capsule(BODY_RADIUS, BODY_HEIGHT - 2.0 * BODY_RADIUS);
    for ring in RINGS {
        let spots = if ring == 0.0 { 1 } else { 10 };
        let best = (0..spots)
            .filter_map(|i| {
                let turn = i as f32 / spots as f32 * std::f32::consts::TAU;
                let (x, z) = (x + ring * turn.cos(), z + ring * turn.sin());
                let floors = floors(space, land, &filter, x, z);
                // Open air lies under an even number of surfaces; an odd one
                // means the inside of a rock. The lowest is the ground.
                floors.iter().enumerate().rev().find_map(|(above, (y, flat))| {
                    let feet = Vec3::new(x, *y, z);
                    let clear = || space.shape_intersections(&body, feet + Vec3::Y * (HALF_HEIGHT + 0.12), Quat::IDENTITY, &filter).is_empty();
                    (above % 2 == 0 && *flat > FLAT && *y >= lowest && clear() && open(space, &filter, feet)).then_some(feet)
                })
            })
            .min_by(|a, b| a.y.total_cmp(&b.y));
        if best.is_some() {
            return best;
        }
    }
    None
}
