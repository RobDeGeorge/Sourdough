//! From fine to plain without a jump. Whoever draws a thing in steps says, with
//! `VisibilityRange::abrupt`, where one shape takes over from the next. Here, in one
//! place for all of them, that line becomes a stretch in which both are drawn, each
//! with the points the other leaves out (`visibility_range_dither` in painted.wesl).
//!
//! `MINDTIDE_STEPS=hard` leaves the lines as they are, and `MINDTIDE_STEPS=1.03`
//! sets them all so many times as far as well: two pictures from one place, with
//! and without, show just what jumps while one flies that much nearer.
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoFrustumCulling, VisibilityRange, VisibilitySystems};
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

/// How much of the way to the line lies on either side of it.
const WIDTH: f32 = 0.10;
/// Beyond this nothing ends: it only says "from here on".
const NO_END: f32 = 5000.0;

/// How the lines are drawn in this run.
#[derive(Resource, Clone, Copy)]
struct Steps {
    width: f32,
    times: f32,
}

impl Steps {
    fn asked(by: Option<&str>) -> Self {
        match by {
            None => Self { width: WIDTH, times: 1.0 },
            Some(by) => Self { width: 0.0, times: by.parse().unwrap_or(1.0) },
        }
    }

    /// Two shapes that meet at a line must both get the same stretch from it.
    fn line(self, at: f32) -> std::ops::Range<f32> {
        let at = if at < NO_END { at * self.times } else { at };
        let wide = if at < NO_END { at * self.width } else { 0.0 };
        at - wide..at + wide
    }

    fn over(self, was: &VisibilityRange) -> VisibilityRange {
        let (start, end) = (self.line(was.start_margin.start), self.line(was.end_margin.end));
        // Too short to come and go in: where the two would cross, they meet.
        let start_end = start.end.min(end.start.max(start.start));
        VisibilityRange { start_margin: start.start..start_end, end_margin: end.start.max(start_end)..end.end, use_aabb: was.use_aabb }
    }
}

/// Where the middle of a shape is from its own origin, for the shader: a quarter
/// of a metre to a step, ten bits each way. `middle_of` in painted.wesl.
fn tag(middle: Vec3) -> Option<u32> {
    let steps = (middle * 4.0).round();
    if steps.abs().max_element() > 511.0 {
        return None;
    }
    let [x, y, z] = steps.to_array().map(|v| (v as i32 + 512) as u32);
    Some(1 << 30 | x << 20 | y << 10 | z)
}

pub struct SoftPlugin;

impl Plugin for SoftPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Steps::asked(std::env::var("MINDTIDE_STEPS").ok().as_deref()))
            .add_systems(PostUpdate, soften.after(VisibilitySystems::CalculateBounds).before(VisibilitySystems::CheckVisibility));
    }
}

/// Not yet looked at. Bounds are worked out only once the mesh is there.
type New = (Without<Softened>, With<Mesh3d>);

#[derive(Component)]
struct Softened;

fn soften(steps: Res<Steps>, mut commands: Commands, mut new: Query<(Entity, &mut VisibilityRange, Option<&Aabb>, Has<NotShadowCaster>, Has<NoFrustumCulling>), New>) {
    for (entity, mut range, bounds, no_shadow, unbounded) in &mut new {
        if !range.use_aabb {
            *range = steps.over(&range);
            commands.entity(entity).insert(Softened);
            continue;
        }
        if unbounded {
            commands.entity(entity).insert(Softened);
            continue;
        }
        let Some(bounds) = bounds else { continue };
        // The engine's own shader for shadows would ask from the wrong place.
        let middle = tag(bounds.center.into()).filter(|_| no_shadow);
        let how = if middle.is_some() { *steps } else { Steps { width: 0.0, ..*steps } };
        *range = how.over(&range);
        commands.entity(entity).insert(Softened);
        if let Some(middle) = middle {
            commands.entity(entity).insert(MeshTag { value: middle, ..default() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_shapes_share_the_stretch_where_they_meet() {
        let s = Steps::asked(None);
        let (fine, plain, last) = (s.over(&VisibilityRange::abrupt(0.0, 16.0)), s.over(&VisibilityRange::abrupt(16.0, 42.0)), s.over(&VisibilityRange::abrupt(42.0, 10_000.0)));
        assert_eq!(fine.end_margin, plain.start_margin);
        assert_eq!(plain.end_margin, last.start_margin);
        assert_eq!(fine.start_margin, 0.0..0.0);
        assert_eq!(last.end_margin, 10_000.0..10_000.0);
        assert!(!fine.is_abrupt() && !last.is_abrupt());
    }

    #[test]
    fn a_short_step_still_goes_forward() {
        let r = Steps::asked(None).over(&VisibilityRange::abrupt(10.0, 11.0));
        assert!(r.start_margin.start <= r.start_margin.end && r.start_margin.end <= r.end_margin.start && r.end_margin.start <= r.end_margin.end);
        assert!(Steps::asked(Some("hard")).over(&VisibilityRange::abrupt(10.0, 11.0)).is_abrupt());
        assert_eq!(Steps::asked(Some("1.5")).over(&VisibilityRange::abrupt(10.0, 12.0)).end_margin, 18.0..18.0);
    }

    #[test]
    fn the_middle_fits_in_a_tag() {
        let t = tag(Vec3::new(1.5, -2.0, 100.25)).unwrap();
        let back = |by: u32| ((t >> by & 1023) as f32 - 512.0) / 4.0;
        assert_eq!([back(20), back(10), back(0)], [1.5, -2.0, 100.25]);
        assert_eq!(t >> 30, 1);
        assert!(tag(Vec3::X * 200.0).is_none());
    }
}
