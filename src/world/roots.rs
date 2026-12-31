//! Roots that follow the land (note 144). A tree is one shape for all places, made for level ground: on a slope its roots
//! stood out into the air below it. How the ground lies round each tree travels with it as one number, and the
//! shader (`root_lift` in painted.wesl) lifts and lowers the lowest metres of the bark by it. Here the same is done for what
//! one walks into. Switch `roots_follow`.

use bevy::prelude::*;

/// So far from the trunk the ground is asked, on four sides.
pub(super) const OUT: f32 = 2.5;
const STEP: f32 = 0.015;
/// Up to here the bark goes with the ground in full, and from there on not at all.
const FULL: f32 = 0.4;
const NONE: f32 = 3.0;

/// How the ground lies at `OUT` towards +x, -x, +z, -z against where the tree stands, in one number; 0 is a tree that
/// does not follow it.
pub(super) fn pack(rises: [f32; 4]) -> u32 {
    rises.iter().rev().fold(0, |all, rise| all << 8 | ((rise / STEP).round().clamp(-127.0, 127.0) + 128.0) as u32)
}

/// How far a corner of the bark goes up, by where it is from the tree's foot, in metres of the world.
pub(super) fn lift(off: Vec3, tag: u32) -> f32 {
    if tag == 0 {
        return 0.0;
    }
    let rise = |k: u32| ((tag >> (8 * k) & 255) as f32 - 128.0) * STEP / OUT;
    let x = off.x.abs() * rise((off.x < 0.0) as u32);
    let z = off.z.abs() * rise(2 + (off.z < 0.0) as u32);
    let t = ((off.y - FULL) / (NONE - FULL)).clamp(0.0, 1.0);
    (x + z) * (1.0 - t * t * (3.0 - 2.0 * t))
}

/// Does the ground lie so unevenly that one would notice walking there?
pub(super) fn leans(tag: u32) -> bool {
    tag != 0 && (0..4).any(|k| (tag >> (8 * k) & 255).abs_diff(128) > 10)
}

/// The same corners, in the tree's own space, as they lie on this ground.
pub(super) fn bent(corners: &[Vec3], at: &Transform, tag: u32) -> Vec<Vec3> {
    corners.iter().map(|p| *p + Vec3::Y * (lift(at.rotation * (*p * at.scale), tag) / at.scale.y.max(0.01))).collect()
}

/// The ends of its roots: on each of sixteen sides the lowest wood furthest out. None for a tree without any.
pub(super) fn tips(at: &[Vec3]) -> Vec<Vec3> {
    let mut tips = [None::<Vec3>; 16];
    for p in at.iter().filter(|p| p.y < 0.3 && p.xz().length() > 1.0) {
        let side = ((p.z.atan2(p.x) / std::f32::consts::TAU + 0.5) * 16.0) as usize % 16;
        if tips[side].is_none_or(|t| t.xz().length() < p.xz().length()) {
            tips[side] = Some(*p);
        }
    }
    tips.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_lie_on_a_slope_and_the_crown_stays() {
        // Up towards +x by 0.4, down towards +z by 0.2.
        let tag = pack([0.4 * OUT, -0.4 * OUT, -0.2 * OUT, 0.2 * OUT]);
        for off in [Vec3::new(3.0, -0.5, 0.0), Vec3::new(-2.0, 0.0, 1.5), Vec3::new(0.3, 0.2, -2.8)] {
            assert!((lift(off, tag) - (0.4 * off.x - 0.2 * off.z)).abs() < 0.03, "{off}");
        }
        assert_eq!(lift(Vec3::new(3.0, 3.1, 1.0), tag), 0.0);
        assert_eq!(lift(Vec3::new(3.0, 0.0, 1.0), 0), 0.0);
        assert!(leans(tag) && !leans(pack([0.1, -0.1, 0.0, 0.05])) && pack([0.0; 4]) != 0);
        // Nothing of a trunk folds over itself, a wide one on a steep slope either.
        let steep = pack([0.7 * OUT, -0.7 * OUT, 0.0, 0.0]);
        let up: Vec<f32> = (0..40).map(|k| k as f32 * 0.1).map(|y| y + lift(Vec3::new(1.8, y, 0.0), steep)).collect();
        assert!(up.windows(2).all(|w| w[1] > w[0]), "{up:?}");
    }

    #[test]
    fn a_turned_and_larger_tree_lies_on_the_same_ground() {
        let tag = pack([1.0, -1.0, 0.0, 0.0]);
        let at = Transform::from_rotation(Quat::from_rotation_y(1.1)).with_scale(Vec3::splat(1.4));
        let p = Vec3::new(1.5, -0.2, 0.8);
        let (was, is) = (at.transform_point(p), at.transform_point(bent(&[p], &at, tag)[0]));
        assert!((is - was - Vec3::Y * lift(was, tag)).length() < 1e-4);
        assert_eq!(tips(&[Vec3::new(1.5, 0.0, 0.1), Vec3::new(2.5, -0.4, 0.1), Vec3::new(2.9, 2.0, 0.1), Vec3::X * 0.4]), [Vec3::new(2.5, -0.4, 0.1)]);
    }
}
