//! Roots that follow the land (note 144). A tree is one shape for all places, made for level ground: on a slope its roots
//! stood out into the air below it. How the ground lies round each tree travels with it as one number, and the
//! shader (`root_lift` in painted.wesl) lifts and lowers the lowest metres of the bark by it. Here the same is done for what
//! one walks into. Switch `roots_follow`.

use bevy::prelude::*;

/// So far from the trunk the ground is asked, on four sides.
pub(super) const OUT: f32 = 2.5;
const STEP: f32 = 0.06;
/// Up to here the bark goes with the ground in full, and from there on not at all.
const FULL: f32 = 0.4;
const NONE: f32 = 3.0;

/// Eighths, up to 15 of them, of how far roots are raised: `raised`.
const EIGHTHS: f32 = 8.0;

/// How the ground lies at `OUT` towards +x, -x, +z, -z against where the tree stands, six bits each, and how much its roots
/// are raised, in one number; 0 is a tree that does not follow the ground. The two highest bits stay free: with them the number would
/// be the middle of a shape, `middle_of` in painted.wesl.
pub(super) fn pack(rises: [f32; 4], raise: f32) -> u32 {
    let ground = rises.iter().rev().fold(0, |all, rise| all << 6 | ((rise / STEP).round().clamp(-31.0, 31.0) + 32.0) as u32);
    ground | ((raise * EIGHTHS).round().clamp(0.0, 15.0) as u32) << 24
}

fn rise(tag: u32, side: u32) -> f32 {
    ((tag >> (6 * side) & 63) as f32 - 32.0) * STEP
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The pines were made with all of their roots under level ground, deeper the further out, and showed them only where a slope laid
/// them bare. This brings them up until they lie half in it, `far` metres from the trunk.
fn raised(far: f32) -> f32 {
    0.15 * smooth(0.3, 0.7, far) + 0.2 * far
}

/// The upper side of its roots, on each of sixteen sides and in rings half a metre wide, as far out as they should be seen.
pub(super) fn tops(at: &[Vec3]) -> Vec<Vec3> {
    let mut tops = [None::<Vec3>; 48];
    for p in at.iter().filter(|p| p.y < 0.6 && (0.7..2.2).contains(&p.xz().length())) {
        let side = ((p.z.atan2(p.x) / std::f32::consts::TAU + 0.5) * 16.0) as usize % 16;
        let top = &mut tops[side * 3 + ((p.xz().length() - 0.7) / 0.5) as usize % 3];
        if top.is_none_or(|t| t.y < p.y) {
            *top = Some(*p);
        }
    }
    tops.into_iter().flatten().collect()
}

/// How much of `raised` this kind of tree needs for the middle one of its `tops` to lie just out of the ground.
pub(super) fn raise(tops: &[Vec3]) -> f32 {
    let mut need: Vec<f32> = tops.iter().map(|p| (0.07 - p.y) / raised(p.xz().length())).collect();
    need.sort_by(f32::total_cmp);
    need.get(need.len() / 2).map_or(0.0, |k| k.clamp(0.0, 1.5))
}

/// How far a corner of the bark goes up, by where it is from the tree's foot, in metres of the world.
pub(super) fn lift(off: Vec3, tag: u32) -> f32 {
    if tag == 0 {
        return 0.0;
    }
    let x = off.x.abs() * rise(tag, (off.x < 0.0) as u32) / OUT;
    let z = off.z.abs() * rise(tag, 2 + (off.z < 0.0) as u32) / OUT;
    let up = (tag >> 24 & 15) as f32 / EIGHTHS * raised(off.xz().length());
    (x + z) * (1.0 - smooth(FULL, NONE, off.y)) + up * (1.0 - smooth(0.0, 1.2, off.y))
}

/// Does the ground lie so unevenly that one would notice walking there?
pub(super) fn leans(tag: u32) -> bool {
    tag != 0 && (0..4).any(|k| rise(tag, k).abs() > 0.15)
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
        let tag = pack([0.4 * OUT, -0.4 * OUT, -0.2 * OUT, 0.2 * OUT], 0.0);
        for off in [Vec3::new(3.0, -0.5, 0.0), Vec3::new(-2.0, 0.0, 1.5), Vec3::new(0.3, 0.2, -2.8)] {
            assert!((lift(off, tag) - (0.4 * off.x - 0.2 * off.z)).abs() < 0.08, "{off}");
        }
        assert_eq!(lift(Vec3::new(3.0, 3.1, 1.0), tag), 0.0);
        assert_eq!(lift(Vec3::new(3.0, 0.0, 1.0), 0), 0.0);
        assert!(leans(tag) && !leans(pack([0.1, -0.1, 0.0, 0.05], 1.0)) && pack([0.0; 4], 0.0) != 0);
        assert_eq!(pack([9.0; 4], 9.0) >> 30, 0);
        // Nothing of a trunk folds over itself, a wide one on a steep slope either.
        let steep = pack([0.7 * OUT, -0.7 * OUT, 0.0, 0.0], 1.0);
        let up: Vec<f32> = (0..40).map(|k| k as f32 * 0.1).map(|y| y + lift(Vec3::new(1.8, y, 0.0), steep)).collect();
        assert!(up.windows(2).all(|w| w[1] > w[0]), "{up:?}");
    }

    #[test]
    fn a_turned_and_larger_tree_lies_on_the_same_ground() {
        let tag = pack([1.0, -1.0, 0.0, 0.0], 1.0);
        let at = Transform::from_rotation(Quat::from_rotation_y(1.1)).with_scale(Vec3::splat(1.4));
        let p = Vec3::new(1.5, -0.2, 0.8);
        let (was, is) = (at.transform_point(p), at.transform_point(bent(&[p], &at, tag)[0]));
        assert!((is - was - Vec3::Y * lift(was, tag)).length() < 1e-4);
        assert_eq!(tips(&[Vec3::new(1.5, 0.0, 0.1), Vec3::new(2.5, -0.4, 0.1), Vec3::new(2.9, 2.0, 0.1), Vec3::X * 0.4]), [Vec3::new(2.5, -0.4, 0.1)]);
    }

    /// As the pines are made: 20 cm under at 0.75 m, 60 cm at 2.25 m. An oak's are above already.
    #[test]
    fn buried_roots_come_up_to_lie_half_in_the_ground() {
        let ring = |height: fn(f32) -> f32| -> Vec<Vec3> {
            (0..48).map(|k| (k as f32 * 0.3927, 0.75 + (k / 16) as f32 * 0.5)).map(|(a, r)| Vec3::new(a.cos() * r, height(r), a.sin() * r)).collect()
        };
        let pine = ring(|r| 0.02 - 0.27 * r);
        let tag = pack([0.5 * OUT, -0.5 * OUT, 0.0, 0.0], raise(&tops(&pine)));
        for p in &pine {
            let over = p.y + lift(*p, tag) - 0.5 * p.x;
            assert!((-0.05..0.2).contains(&over), "{p}: {over}");
        }
        assert_eq!(raise(&tops(&ring(|_| 0.5))), 0.0);
        assert_eq!(raise(&[]), 0.0);
    }
}
