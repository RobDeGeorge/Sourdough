//! Trees that stop the ship (the owner's note 34). For whoever walks, a tree is solid up to where
//! a head reaches; above that there was nothing, and the ship flew through. Here the wood of each
//! tree is a row of balls along its trunk and thick branches, and the ship is kept out of them.
//! Twigs, needles and leaves give way.
use std::sync::{Arc, OnceLock};

use avian3d::prelude::Collider;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::AsyncComputeTaskPool;

use super::flight::Craft;

/// Thinner wood than this, half through, gives way.
const THIN: f32 = 0.055;
/// How far apart the balls lie.
const APART: f32 = 0.3;
/// Nothing thicker than this is measured.
const WIDEST: f32 = 3.0;
/// So many faces of a tree are measured; more tell nothing new.
const MEASURED: usize = 4000;

/// The ship as she is to a tree, in her own axes: from, to, and how thick.
const HULL: [(Vec3, Vec3, f32); 5] = [
    (Vec3::new(0.0, 0.40, -2.2), Vec3::new(0.0, 0.45, 1.2), 1.0),
    (Vec3::new(0.0, 0.40, -3.7), Vec3::new(0.0, 0.95, 3.6), 0.5),
    (Vec3::new(-2.93, 1.44, 0.72), Vec3::new(2.93, 1.44, 0.72), 0.55),
    (Vec3::new(-2.93, 1.44, 0.1), Vec3::new(-2.93, 1.44, 1.3), 0.8),
    (Vec3::new(2.93, 1.44, 0.1), Vec3::new(2.93, 1.44, 1.3), 0.8),
];
/// No part of her is further from her middle.
pub const REACH: f32 = 5.0;

/// The thick wood of one tree as it was drawn: balls, middle and radius. Worked out beside the
/// pictures; until then it is empty.
#[derive(Component, Clone, Default)]
pub struct Timber(Arc<OnceLock<Vec<Vec4>>>, Arc<OnceLock<Vec<Vec4>>>);

impl Timber {
    pub fn of(bark: &Mesh) -> Self {
        let it = Self::default();
        let Ok(faces) = bark.triangles() else { return it };
        let (faces, to) = (faces.map(|t| t.vertices).collect::<Vec<_>>(), (it.0.clone(), it.1.clone()));
        AsyncComputeTaskPool::get()
            .spawn(async move {
                let all = balls(&faces);
                drop(to.1.set(trunk(&all)));
                drop(to.0.set(all));
            })
            .detach();
        it
    }

    /// How high its wood goes over where it stands, before its size. None until that is worked out.
    pub fn top(&self) -> Option<f32> {
        self.0.get()?.iter().map(|b| b.y).max_by(f32::total_cmp)
    }

    /// Half the thickness of the trunk where one would lay hands on it, before its size. None until that is worked out.
    pub fn foot(&self) -> Option<f32> {
        foot(self.1.get()?)
    }

    /// The balls near a place, in the world, of a tree that stands so.
    pub fn near(&self, tree: &Transform, place: Vec3, reach: f32) -> impl Iterator<Item = Vec4> + '_ {
        Self::those(&self.0, tree, place, reach)
    }

    /// The same of its trunk alone, or of its trunks: no boughs.
    pub fn near_trunk(&self, tree: &Transform, place: Vec3, reach: f32) -> impl Iterator<Item = Vec4> + '_ {
        Self::those(&self.1, tree, place, reach)
    }

    fn those<'a>(balls: &'a OnceLock<Vec<Vec4>>, tree: &Transform, place: Vec3, reach: f32) -> impl Iterator<Item = Vec4> + 'a {
        let (tree, size) = (*tree, tree.scale.max_element());
        balls.get().into_iter().flatten().filter_map(move |b| {
            let (at, wide) = (tree.transform_point(b.truncate()), b.w * size);
            (wide > THIN && at.distance_squared(place) < (reach + wide).powi(2)).then(|| at.extend(wide))
        })
    }
}

/// From each face straight inwards to the other side: that is how thick the wood is there, and halfway its middle.
fn balls(faces: &[[Vec3; 3]]) -> Vec<Vec4> {
    if faces.is_empty() {
        return vec![];
    }
    let corners = (0..faces.len() as u32).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
    let shell = Collider::trimesh(faces.iter().flatten().copied().collect(), corners);
    let mut cells: HashMap<IVec3, (Vec4, f32)> = default();
    let far = |from: Vec3, way: Vec3| shell.cast_ray(Vec3::ZERO, Quat::IDENTITY, from, way, WIDEST, false).map(|(far, _)| far);
    for f in faces.iter().step_by(faces.len().div_ceil(MEASURED)) {
        let Some(inward) = (f[1] - f[0]).cross(f[2] - f[0]).try_normalize().map(|n| -n) else { continue };
        // Slender trunks are drawn with long faces: more than one place on those.
        let long = (0..3).any(|k| f[k].distance(f[(k + 1) % 3]) > APART);
        for on in [[1.0 / 3.0; 3], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8]].into_iter().take(if long { 4 } else { 1 }) {
            let from = f[0] * on[0] + f[1] * on[1] + f[2] * on[2];
            // The birches' faces look inwards: nothing was found behind them, a birch had no trunk, and stopped the ship dead.
            let Some((way, through)) = [inward, -inward].into_iter().find_map(|way| Some((way, far(from + way * 0.004, way)?))) else { continue };
            let half = (through + 0.004) * 0.5;
            if half <= THIN * 0.5 {
                continue;
            }
            // Through a gap in the bark a ray goes on to the next bough: then the middle lies in the air, with no wood beside it.
            let middle = from + way * (0.004 + half);
            let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
            let Some(wide) = far(middle, side).zip(far(middle, -side)).map(|(a, b)| (a + b) * 0.5).filter(|w| *w > half * 0.35) else { continue };
            let (sum, many) = cells.entry((middle / APART).floor().as_ivec3()).or_default();
            *sum += middle.extend(half.min(wide));
            *many += 1.0;
        }
    }
    cells.into_values().map(|(sum, many)| sum / many).collect()
}

/// Of the balls at each height, the thickest and what comes close to it: several trunks may stand on one foot.
fn trunk(all: &[Vec4]) -> Vec<Vec4> {
    let step = |b: &Vec4| (b.y * 2.0).floor() as i32;
    let mut most: HashMap<i32, f32> = default();
    for b in all {
        let one = most.entry(step(b)).or_default();
        *one = one.max(b.w);
    }
    all.iter().filter(|b| b.w >= most[&step(b)] * 0.6).copied().collect()
}

/// Slender trunks are drawn with long faces, and none of their middles may lie at that height: then the lowest wood there is says it.
fn foot(trunk: &[Vec4]) -> Option<f32> {
    let there = trunk.iter().filter(|b| (0.2..1.6).contains(&b.y)).map(|b| b.w).max_by(f32::total_cmp);
    there.or_else(|| trunk.iter().filter(|b| b.y >= 0.2).min_by(|a, b| a.y.total_cmp(&b.y)).map(|b| b.w))
}

/// How deep she is in one ball, and which way out.
pub fn touches(pos: Vec3, turn: Quat, ball: Vec4) -> Option<(Vec3, f32)> {
    deepest(pos, turn, &[ball]).map(|(out, deep, _)| (out, deep))
}

/// Moves her out of the wood she has flown into on the way from `was`, and says how hard it was.
/// Looked at in small steps, or at full speed a wing would be beyond a trunk before it is noticed.
pub fn stop(craft: &mut Craft, was: Vec3, wood: &[Vec4]) -> f32 {
    stopped_by(craft, was, wood).0
}

/// The same, and which ball it was that she went against hardest.
pub fn stopped_by(craft: &mut Craft, was: Vec3, wood: &[Vec4]) -> (f32, Option<Vec4>) {
    let mut against = None;
    if wood.is_empty() {
        return (0.0, against);
    }
    let (goal, turn) = (craft.pos, craft.attitude());
    let steps = (goal.distance(was) / 0.3).ceil().clamp(1.0, 12.0);
    let mut hard = 0.0f32;
    for k in 1..=steps as usize {
        craft.pos = was.lerp(goal, k as f32 / steps);
        let mut hit = false;
        for _ in 0..4 {
            // The deepest first; when it is out, others may be too.
            let Some((out, deep, ball)) = deepest(craft.pos, turn, wood) else { break };
            let into = craft.bump(out, deep + 0.002);
            if into > hard {
                (hard, against) = (into, Some(ball));
            }
            hit = true;
        }
        if hit {
            break;
        }
    }
    (hard, against)
}

fn deepest(pos: Vec3, turn: Quat, wood: &[Vec4]) -> Option<(Vec3, f32, Vec4)> {
    let mut worst: Option<(Vec3, f32, Vec4)> = None;
    for (a, b, wide) in HULL {
        let (a, b) = (pos + turn * a, pos + turn * b);
        for ball in wood {
            let at = ball.truncate();
            let t = ((at - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            let away = a.lerp(b, t) - at;
            let deep = wide + ball.w - away.length();
            if deep > worst.map_or(0.0, |w| w.1) {
                // Right in the middle there is no way out but up.
                worst = Some((away.try_normalize().unwrap_or(Vec3::Y), deep, *ball));
            }
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::flight::{FASTEST, Footing, Helm, SURGE};

    const DT: f32 = 1.0 / 60.0;

    /// A trunk 9 m high with a thick bough, and a twig.
    fn tree() -> Vec<[Vec3; 3]> {
        let mut faces = vec![];
        let mut pole = |a: Vec3, b: Vec3, wide: f32| {
            let along = (b - a).normalize();
            let (u, many) = (along.any_orthonormal_vector(), 24);
            let v = along.cross(u);
            let ring = |k: usize, n: usize| a.lerp(b, k as f32 / many as f32) + (u * (n as f32 * 0.7854).cos() + v * (n as f32 * 0.7854).sin()) * wide;
            for k in 0..many {
                for n in 0..8 {
                    let (p, q, r, s) = (ring(k, n), ring(k, n + 1), ring(k + 1, n), ring(k + 1, n + 1));
                    faces.extend([[p, q, r], [q, s, r]]);
                }
            }
        };
        pole(Vec3::ZERO, Vec3::Y * 9.0, 0.2);
        pole(Vec3::Y * 6.0, Vec3::new(4.0, 7.0, 0.0), 0.12);
        pole(Vec3::Y * 8.0, Vec3::new(-3.0, 8.0, 0.0), 0.02);
        faces
    }

    fn holds(wood: &[Vec4], p: Vec3) -> bool {
        wood.iter().any(|b| b.truncate().distance(p) < b.w + 0.2)
    }

    #[test]
    fn a_birch_whose_faces_look_inwards_has_a_trunk_too() {
        let mut faces = tree();
        let right = trunk(&balls(&faces));
        faces.iter_mut().for_each(|f| f.swap(0, 1));
        let turned = trunk(&balls(&faces));
        let (a, b) = (foot(&right).unwrap(), foot(&turned).unwrap());
        assert!((a - b).abs() < 0.05 && a > 0.05, "{a} {b}");
    }

    #[test]
    fn a_trunk_without_wood_at_hand_height_is_as_thick_as_its_lowest() {
        let ball = |y: f32, w: f32| Vec4::new(0.0, y, 0.0, w);
        assert_eq!(foot(&[ball(0.5, 0.3), ball(1.0, 0.25), ball(3.0, 0.4)]), Some(0.3));
        assert_eq!(foot(&[ball(-0.2, 0.5), ball(4.0, 0.06), ball(2.1, 0.08)]), Some(0.08));
        assert_eq!(foot(&[]), None);
    }

    #[test]
    fn trunk_and_bough_are_wood_and_twigs_are_not() {
        let wood = balls(&tree());
        for k in 1..18 {
            assert!(holds(&wood, Vec3::Y * k as f32 * 0.5), "a gap at {}", k as f32 * 0.5);
        }
        assert!(holds(&wood, Vec3::new(3.0, 6.75, 0.0)));
        assert!(!holds(&wood, Vec3::new(-2.0, 8.0, 0.0)));
        assert!(wood.iter().all(|b| b.w < 0.3), "nothing is thicker than it is");
    }

    fn flown(aside: f32, speed: f32, wood: &[Vec4]) -> (Craft, f32) {
        let mut c = Craft::resting(Vec3::new(aside, 5.0, 20.0), 0.0);
        c.footing = Footing::Air;
        c.vel = c.fore() * speed;
        assert!(c.fore().z < -0.9, "she flies towards the tree");
        let helm = Helm { manned: true, ahead: (speed / FASTEST).clamp(0.1, 1.0), hurry: speed > 20.0, swift: speed > FASTEST, ..default() };
        let mut hard = 0.0f32;
        for _ in 0..(40.0 / speed / DT) as usize {
            let was = c.pos;
            c.step(&helm, None, None, DT);
            hard = hard.max(stop(&mut c, was, wood));
            assert!(c.pos.is_finite() && c.vel.is_finite());
            assert!(deepest(c.pos, c.attitude(), wood).is_none_or(|d| d.1 < 0.12), "stuck in the wood at {}", c.pos);
        }
        (c, hard)
    }

    #[test]
    fn a_trunk_stops_her_slow_and_fast_wherever_it_meets_her() {
        let wood = balls(&tree());
        for speed in [1.5, 12.0, FASTEST, SURGE] {
            // The nose, the wing between hull and pod, the pod.
            for aside in [0.05, 1.9, -1.9, 2.9] {
                let (c, hard) = flown(aside, speed, &wood);
                // Where the bough meets the wing from above it is only a graze.
                assert!(hard > speed * 0.2, "{speed} m/s, {aside} m aside: she felt {hard}");
                // Past it, if at all, only beside or above.
                let clear = c.pos.x.abs() > 3.0 || c.pos.y > 7.5;
                assert!(c.pos.z > -1.0 || clear, "{speed} m/s, {aside} m aside: through it, to {}", c.pos);
            }
            assert_eq!(flown(9.0, speed, &wood).1, 0.0, "beside it there is nothing");
        }
    }

    #[test]
    fn she_comes_free_of_a_tree_she_stands_in() {
        let wood = balls(&tree());
        let mut c = Craft::resting(Vec3::new(0.3, 1.0, 0.2), 0.0);
        c.footing = Footing::Air;
        let helm = Helm { manned: true, ahead: -1.0, rise: 0.4, ..default() };
        for _ in 0..360 {
            let was = c.pos;
            c.step(&helm, None, None, DT);
            stop(&mut c, was, &wood);
        }
        assert!(c.pos.xz().length() > 5.0 || c.pos.y > 9.0, "still at {}", c.pos);
    }
}
