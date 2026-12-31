//! Roots that follow the land (note 144). A tree is one shape for all places, made for level ground: on a slope its roots
//! stood out into the air below it. How the ground lies round each tree travels with it as one number, and the
//! shader (`root_lift` in painted.wesl) lifts and lowers the lowest metres of the bark by it. Here the same is done for what
//! one walks into. Switch `roots_follow`.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// So far from the trunk the ground is asked, on sixteen sides each time.
const RINGS: [f32; 2] = [1.6, 3.4];
const SIDES: usize = 16;
/// Steps of the two slopes, and of the three ways in which the ground is bent.
const SLOPE: f32 = 0.03;
const BEND: f32 = 0.006;
/// Up to here the bark goes with the ground in full, and from there on not at all.
const FULL: f32 = 0.4;
const NONE: f32 = 3.0;

/// How the ground lies round a tree, in one number: the slope towards x and z, how far it is a bowl, a saddle, and a saddle
/// turned by an eighth, six bits each; 0 is a tree that does not follow the ground. `rise` says how high the ground is so far from the
/// tree against where it stands. Four sides alone were not enough: a root between two of them hung in the air (31 December).
/// The two highest bits stay free: with them the number would be the middle of a shape, `middle_of` in painted.wesl.
pub(super) fn pack(rise: impl Fn(Vec2) -> f32) -> u32 {
    let (mut sums, mut two, mut four) = ([0.0f32; 5], 0.0, 0.0);
    for far in RINGS {
        two += far * far;
        four += far.powi(4);
        for k in 0..SIDES {
            let p = Vec2::from_angle(k as f32 / SIDES as f32 * std::f32::consts::TAU) * far;
            let up = rise(p);
            for (sum, by) in sums.iter_mut().zip([p.x, p.y, p.length_squared(), p.x * p.x - p.y * p.y, 2.0 * p.x * p.y]) {
                *sum += up * by;
            }
        }
    }
    // All round a ring these five have nothing to do with each other, so each is found by itself.
    let half = SIDES as f32 * 0.5;
    let found = [sums[0] / (half * two), sums[1] / (half * two), sums[2] / (2.0 * half * four), sums[3] / (half * four), sums[4] / (half * four)];
    (0..5).fold(0, |all, k| all | (((found[k] / step(k)).round().clamp(-31.0, 31.0) + 32.0) as u32) << (6 * k))
}

fn step(k: usize) -> f32 {
    if k < 2 { SLOPE } else { BEND }
}

fn part(tag: u32, k: usize) -> f32 {
    ((tag >> (6 * k) & 63) as f32 - 32.0) * step(k)
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How high the ground is there against the tree's foot, as the number has it.
fn ground(off: Vec2, tag: u32) -> f32 {
    let Vec2 { x, y: z } = off;
    part(tag, 0) * x + part(tag, 1) * z + part(tag, 2) * (x * x + z * z) + part(tag, 3) * (x * x - z * z) + part(tag, 4) * 2.0 * x * z
}

/// How far a corner of the bark goes up, by where it is from the tree's foot, in metres of the world.
pub(super) fn lift(off: Vec3, tag: u32) -> f32 {
    if tag == 0 { 0.0 } else { ground(off.xz(), tag) * (1.0 - smooth(FULL, NONE, off.y)) }
}

/// The pines were made with all of their roots under level ground, deeper the further out, and showed them only where a slope laid
/// them bare. Each root is a piece of its own, and each is brought up by itself, so far that its upper side leaves the trunk a hand
/// high, falls all the way, goes under at `UNDER` of its length and ends well below: note 148. Until then they lay half out of the
/// ground to their tips, and half of them went under beside the trunk and came up again, a loose branch to look at.
/// None if there is nothing to bring up.
pub(super) fn dug_out(mesh: &Mesh) -> Option<Mesh> {
    let mut at: Vec<Vec3> = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter().map(|p| Vec3::from(*p)).collect();
    let corners: Vec<usize> = mesh.indices()?.iter().collect();
    // Which corners hang together: by place, for at a seam there are two in one.
    let mut firsts = HashMap::new();
    let mut of: Vec<usize> = at.iter().enumerate().map(|(i, p)| *firsts.entry((*p * 1e4).round().as_ivec3()).or_insert(i)).collect();
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    for t in corners.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| root(&mut of, i));
        of[b] = a;
        let c = root(&mut of, c);
        of[c] = a;
    }
    let mut pieces: HashMap<usize, Vec<usize>> = default();
    for i in 0..at.len() {
        pieces.entry(root(&mut of, i)).or_default().push(i);
    }
    let mut edges: HashMap<usize, Vec<(usize, usize)>> = default();
    for t in corners.chunks_exact(3) {
        edges.entry(root(&mut of, t[0])).or_default().extend([(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]);
    }
    let mut dug = false;
    for (name, piece) in &pieces {
        let far = |i: &usize| at[*i].xz().length();
        let (low, high) = piece.iter().fold((f32::MAX, f32::MIN), |(l, h), i| (l.min(at[*i].y), h.max(at[*i].y)));
        let end = piece.iter().map(far).fold(0.0, f32::max);
        if high > 0.6 || low > -0.2 || end < 0.9 {
            continue;
        }
        // How high its upper side lies, every so far out: asked along its edges, for its corners are few. Past the foot it only
        // falls, whatever its bark does.
        let mut highest = vec![f32::MIN; (end / RING) as usize + 1];
        for (a, b) in edges.get(name).into_iter().flatten() {
            for k in 0..=10 {
                let p = at[*a].lerp(at[*b], k as f32 * 0.1);
                let ring = ((p.xz().length() / RING) as usize).min(highest.len() - 1);
                highest[ring] = highest[ring].max(p.y);
            }
        }
        let mut line: Vec<Vec2> = highest.iter().enumerate().filter(|(_, y)| **y > f32::MIN).map(|(k, y)| Vec2::new((k as f32 + 0.5) * RING, *y)).collect();
        for k in 1..line.len() {
            if line[k - 1].x >= FOOT {
                line[k].y = line[k].y.min(line[k - 1].y);
            }
        }
        let ups: Vec<f32> = piece.iter().map(|i| (upper(far(i) / end) - along(&line, far(i))).max(0.0) * smooth(0.1, FOOT, far(i))).collect();
        for (i, up) in piece.iter().zip(ups) {
            at[*i].y += up;
            dug |= up > 0.02;
        }
    }
    dug.then(|| mesh.clone().with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at))
}

const RING: f32 = 0.1;
/// Within this the trunk's foot is left as it was made.
const FOOT: f32 = 0.35;
/// How high a root's upper side is where it leaves the trunk, and at which part of its length it is under the ground.
const HIGH: f32 = 0.14;
const UNDER: f32 = 0.6;

/// The upper side of a root over level ground, `t` of its length out: flat at first, then ever steeper, 25 cm under at its tip.
fn upper(t: f32) -> f32 {
    HIGH * (1.0 - (t / UNDER).powi(2))
}

/// How high a line of points runs at `x`; before its first and past its last as high as there.
fn along(line: &[Vec2], x: f32) -> f32 {
    let next = line.partition_point(|p| p.x < x);
    if next == 0 || next == line.len() {
        return line[next.min(line.len() - 1)].y;
    }
    let (a, b) = (line[next - 1], line[next]);
    a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)
}

/// The upper side of its roots, on each of sixteen sides and in rings a quarter of a metre wide, as far out as they should be seen.
pub(super) fn tops(at: &[Vec3]) -> Vec<Vec3> {
    let mut tops = [None::<Vec3>; 48];
    for p in at.iter().filter(|p| p.y < 0.6 && (0.4..1.15).contains(&p.xz().length())) {
        let side = ((p.z.atan2(p.x) / std::f32::consts::TAU + 0.5) * 16.0) as usize % 16;
        let top = &mut tops[side * 3 + ((p.xz().length() - 0.4) / 0.25) as usize % 3];
        if top.is_none_or(|t| t.y < p.y) {
            *top = Some(*p);
        }
    }
    tops.into_iter().flatten().collect()
}

/// Does the ground lie so unevenly that one would notice walking there?
pub(super) fn leans(tag: u32) -> bool {
    tag != 0 && (0..8).any(|k| ground(Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * 2.5, tag).abs() > 0.15)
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
        // Up towards +x by 0.4, down towards +z by 0.2, and hollow.
        let land = |p: Vec2| 0.4 * p.x - 0.2 * p.y + 0.05 * p.x * p.x - 0.03 * p.x * p.y;
        let tag = pack(land);
        for off in [Vec3::new(3.0, -0.5, 0.0), Vec3::new(-2.0, 0.0, 1.5), Vec3::new(0.3, 0.2, -2.8), Vec3::new(2.1, 0.0, 2.1)] {
            assert!((lift(off, tag) - land(off.xz())).abs() < 0.1, "{off}");
        }
        assert_eq!(lift(Vec3::new(3.0, 3.1, 1.0), tag), 0.0);
        assert_eq!(lift(Vec3::new(3.0, 0.0, 1.0), 0), 0.0);
        assert!(leans(tag) && !leans(pack(|p| 0.03 * p.x)) && pack(|_| 0.0) != 0);
        assert_eq!(pack(|_| 90.0) >> 30, 0);
        // Nothing of a trunk folds over itself, a wide one on a steep slope either.
        let steep = pack(|p| 0.7 * p.x);
        let up: Vec<f32> = (0..40).map(|k| k as f32 * 0.1).map(|y| y + lift(Vec3::new(1.8, y, 0.0), steep)).collect();
        assert!(up.windows(2).all(|w| w[1] > w[0]), "{up:?}");
    }

    #[test]
    fn a_turned_and_larger_tree_lies_on_the_same_ground() {
        let tag = pack(|p| 0.4 * p.x);
        let at = Transform::from_rotation(Quat::from_rotation_y(1.1)).with_scale(Vec3::splat(1.4));
        let p = Vec3::new(1.5, -0.2, 0.8);
        let (was, is) = (at.transform_point(p), at.transform_point(bent(&[p], &at, tag)[0]));
        assert!((is - was - Vec3::Y * lift(was, tag)).length() < 1e-4);
        assert_eq!(tips(&[Vec3::new(1.5, 0.0, 0.1), Vec3::new(2.5, -0.4, 0.1), Vec3::new(2.9, 2.0, 0.1), Vec3::X * 0.4]), [Vec3::new(2.5, -0.4, 0.1)]);
    }

    /// Two roots as the pines have them, one 60 cm under at its tip and one only 35: each comes out of the trunk, goes under once
    /// and stays there.
    #[test]
    fn each_root_goes_into_the_ground_and_does_not_come_up_again() {
        let mut at = vec![];
        let mut faces = vec![];
        let mut root = |way: Vec2, falls: f32, high: f32| {
            for k in 0..13 {
                let r = 0.1 + k as f32 * 0.2;
                let thick = 0.12 * (1.0 - r / 3.0);
                let first = at.len() as u32;
                for y in [thick, -thick] {
                    at.push(Vec3::new(way.x * r, high - falls * r + y, way.y * r));
                }
                if k > 0 {
                    faces.extend([first - 2, first - 1, first, first, first - 1, first + 1]);
                }
            }
        };
        root(Vec2::X, 0.25, 0.0);
        root(Vec2::Y, 0.14, 0.0);
        // A low branch is no root.
        root(Vec2::NEG_X, -0.3, 0.7);
        let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at.clone())
            .with_inserted_indices(bevy::mesh::Indices::U32(faces));
        let dug = dug_out(&mesh).unwrap();
        let now: Vec<Vec3> = dug.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect();
        for root in now[..52].chunks_exact(26) {
            let tops: Vec<Vec3> = root.chunks_exact(2).map(|p| p[0]).filter(|p| p.xz().length() > 0.4).collect();
            assert!(tops[0].y > 0.08, "it is seen beside the trunk: {}", tops[0]);
            assert!(tops.windows(2).all(|t| t[1].y < t[0].y + 0.005), "it falls all the way: {tops:?}");
            assert!(tops.iter().filter(|p| p.xz().length() > 1.75).all(|p| p.y < 0.0), "its last third is under: {tops:?}");
            assert!(tops.last().unwrap().y < -0.15 && tops.last().unwrap().y > -0.4);
        }
        assert_eq!(now[52..], at[52..]);
        // Raised again, they stay where they are, but for the two centimetres that asking in rings costs beside the trunk.
        if let Some(again) = dug_out(&dug) {
            let then = again.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            assert!(then.iter().zip(&now).all(|(a, b)| Vec3::from(*a).distance(*b) < 0.03), "once is enough");
        }
        assert_eq!(tops(&now).len(), 6);
    }
}
