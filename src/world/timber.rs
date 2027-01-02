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
/// Half through: a bough so thick holds whoever steps on it. Eight centimetres in all.
const HOLDS: f32 = 0.04;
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
pub struct Timber(Arc<OnceLock<Vec<Vec4>>>, Arc<OnceLock<Vec<Vec4>>>, Arc<OnceLock<Collider>>);

impl Timber {
    pub fn of(bark: &Mesh) -> Self {
        Self::worked_out(bark, false)
    }

    /// The same, and what one can stand on up there: `crown`.
    pub fn with_crown(bark: &Mesh) -> Self {
        Self::worked_out(bark, true)
    }

    fn worked_out(bark: &Mesh, climbed: bool) -> Self {
        let it = Self::default();
        let Ok(faces) = bark.triangles() else {
            // Nothing will come of it: whoever waits for that need not wait for ever.
            drop(it.1.set(vec![]));
            drop(it.0.set(vec![]));
            return it;
        };
        let (faces, to) = (faces.map(|t| t.vertices).collect::<Vec<_>>(), (it.0.clone(), it.1.clone(), it.2.clone()));
        AsyncComputeTaskPool::get()
            .spawn(async move {
                let all = balls(&faces);
                drop(to.1.set(trunk(&all)));
                if climbed {
                    let since = std::time::Instant::now();
                    let holds = crown(&faces, &all);
                    debug!("a crown: {} of {} faces hold, {:.1} ms on another thread", holds.len(), faces.len(), since.elapsed().as_secs_f32() * 1e3);
                    if let Some(shape) = shell(&holds) {
                        drop(to.2.set(shape));
                    }
                }
                drop(to.0.set(all));
            })
            .detach();
        it
    }

    /// How high its wood goes over where it stands, before its size. None until that is worked out.
    pub fn top(&self) -> Option<f32> {
        self.0.get()?.iter().map(|b| b.y).max_by(f32::total_cmp)
    }

    /// Whether another thread is done with it. Ask this before the rest: some have no trunk and never say how thick it is.
    pub(super) fn known(&self) -> bool {
        self.0.get().is_some()
    }

    /// One without any wood, all worked out.
    #[cfg(test)]
    pub(super) fn bare() -> Self {
        let it = Self::default();
        drop(it.1.set(default()));
        drop(it.0.set(default()));
        it
    }

    /// Trunk and thick boughs above where a head reaches, before its size. None until that is worked out, and where there are none.
    pub(super) fn crown(&self) -> Option<&Collider> {
        self.2.get()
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

/// The faces of a tree that hold somebody: above where a head reaches, on wood that is thick enough. Which bough a face belongs to
/// the nearest ball says, by its surface. So they are as they look, and the twigs on them are open.
fn crown(faces: &[[Vec3; 3]], balls: &[Vec4]) -> Vec<[Vec3; 3]> {
    let cell = |p: Vec3| (p / APART).floor().as_ivec3();
    let mut cells: HashMap<IVec3, Vec<Vec4>> = default();
    for b in balls {
        // A thick one is asked for from all round it.
        let (least, most) = (cell(b.truncate() - b.w - APART), cell(b.truncate() + b.w + APART));
        for (x, y, z) in (least.x..=most.x).flat_map(|x| (least.y..=most.y).flat_map(move |y| (least.z..=most.z).map(move |z| (x, y, z)))) {
            cells.entry(IVec3::new(x, y, z)).or_default().push(*b);
        }
    }
    let off = |p: Vec3, b: &Vec4| (p.distance(b.truncate()) - b.w).abs();
    let holds = |f: &[Vec3; 3]| {
        let middle = (f[0] + f[1] + f[2]) / 3.0;
        let near = cells.get(&cell(middle)).and_then(|all| all.iter().min_by(|a, b| off(middle, a).total_cmp(&off(middle, b))));
        // Further from it the face belongs to a twig that grows there.
        near.is_some_and(|b| b.w >= HOLDS && off(middle, b) < 0.16 + 0.3 * b.w)
    };
    // What has a corner lower down is solid already: `lower_part` in collision.rs.
    faces.iter().filter(|f| f.iter().all(|p| p.y >= super::collision::TRUNK_TOP) && holds(f)).copied().collect()
}

/// The same shape with its size in it, for a place that has none. All of it is copied.
pub(super) fn sized(mut shape: Collider, large: Vec3) -> Collider {
    shape.set_scale(large, 10);
    Collider::from(shape.shape_scaled().clone())
}

fn shell(faces: &[[Vec3; 3]]) -> Option<Collider> {
    let corners = (0..faces.len() as u32).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
    (!faces.is_empty()).then(|| Collider::trimesh(faces.iter().flatten().copied().collect(), corners))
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

/// Whether any of her is in it.
pub fn in_it(craft: &Craft, wood: &[Vec4]) -> bool {
    deepest(craft.pos, craft.attitude(), wood).is_some()
}

/// Whether this place is on a tree, whatever it is that is solid there.
pub fn is_wood(at: Vec3, wood: &[Vec4]) -> bool {
    wood.iter().any(|b| b.truncate().distance(at) < b.w + 0.35)
}

/// Among trees she must always come free again: a wing through a bough is better than a pilot who is stuck.
#[derive(Default, Clone, Copy, Debug)]
pub struct Wedged {
    /// Where she was, and the seconds the pilot has asked for something since without getting away from there. She does not lie still
    /// against a bough, she springs off it and comes back.
    from: Vec3,
    stuck: f32,
    /// Whether wood was in her way there.
    hit: bool,
    /// Seconds that wood still gives way, and for how long it has.
    slips: f32,
    gave: f32,
}

/// So many seconds nothing comes of it, so long after the last touch the wood stays soft, and never longer than that at one go.
const PATIENCE: f32 = 1.0;
/// Further than this she has got away.
const AWAY: f32 = 0.9;
const CLEAR: f32 = 0.4;
const LONGEST: f32 = 5.0;
/// Half through, wood up to this is a bough; what is thicker is a trunk and never gives way.
const BOUGH: f32 = 0.14;
/// No faster than this through the wood, in metres a second.
const SLOWLY: f32 = 4.0;
/// So near the ground wood takes no height from her.
const LOW: f32 = 2.5;

impl Wedged {
    /// Whether the wood gives way in this tick. `asks` is the pilot's thrust, with the power to follow it; `at` where she is.
    pub fn gives(&mut self, asks: bool, at: Vec3, touches: bool, dt: f32) -> bool {
        if self.slips > 0.0 {
            self.gave += dt;
            self.slips = if self.gave > LONGEST { 0.0 } else if touches { CLEAR } else { self.slips - dt };
            if self.slips <= 0.0 {
                *self = default();
            }
            return self.slips > 0.0;
        }
        if !asks || at.distance(self.from) > AWAY {
            *self = Self { from: at, ..default() };
        }
        self.stuck += dt;
        self.hit |= touches;
        if self.stuck > PATIENCE && self.hit {
            *self = Self { slips: CLEAR, ..default() };
        }
        self.slips > 0.0
    }
}

/// Slowly through the boughs that give way.
pub fn slip(craft: &mut Craft) {
    craft.vel = craft.vel.clamp_length_max(SLOWLY);
}

/// The top of a stump, or what lies there broken, this far over her middle at most: she gets over it.
const OVER: f32 = 2.0;
/// So fast it lifts her, and so much it takes from her speed, in metres a second and a second.
const LIFTS: f32 = 2.5;
const DRAGS: f32 = 12.0;

/// Whether she gets over what stands broken there and ends so high. What is higher stops her like a trunk.
pub fn is_low(craft: &Craft, top: f32) -> bool {
    top - craft.pos.y <= OVER
}

/// She breaks trees at the height of her own wings. Coming back, the stumps stood just there and held her like a wall, although
/// she had broken them herself. Over those she goes, slower: one tick of it.
pub fn gets_over(craft: &mut Craft, dt: f32) {
    let level = craft.vel.with_y(0.0);
    let fast = level.length();
    if fast > SLOWLY {
        craft.vel -= level / fast * (DRAGS * dt).min(fast - SLOWLY);
    }
    // Never faster upwards than she rises anyway.
    craft.vel.y = craft.vel.y.max((craft.vel.y + 2.0 * DRAGS * dt).min(LIFTS));
}

/// What gives way is boughs and no trunk that still grows, only what she has broken: she comes out where it is free, and not through a tree.
pub fn only_trunks(wood: &mut Vec<Vec4>) {
    wood.retain(|b| b.w > BOUGH);
}

/// Pressed between a bough and the ground she landed at every tick and never left: so close to the ground wood pushes her to the side only.
pub fn keep_height(craft: &mut Craft, high: f32, before: (f32, f32)) {
    if high < LOW {
        craft.pos.y = craft.pos.y.max(before.0);
        craft.vel.y = craft.vel.y.max(before.1);
    }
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

    /// A trunk of six metres with a thick bough and a thin one: one stands on the first and goes through the second.
    #[test]
    fn thick_boughs_hold_and_twigs_give_way() {
        let rod = |from: Vec3, to: Vec3, wide: f32| {
            let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
            let ring = |at: Vec3, i: usize| at + turn * (Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 8.0) * Vec3::X * wide);
            let many = ((to - from).length() / 0.25).ceil() as usize;
            // Closed at both ends, as they grow.
            let ends = [from, to].into_iter().flat_map(|end| (0..8).map(move |i| (end, i))).map(|(end, i)| [end, ring(end, i), ring(end, i + 1)]);
            (0..many).flat_map(|k| (0..8).map(move |i| (k, i))).flat_map(|(k, i)| {
                let (a, b) = (from.lerp(to, k as f32 / many as f32), from.lerp(to, (k + 1) as f32 / many as f32));
                [[ring(a, i), ring(b, i), ring(a, i + 1)], [ring(a, i + 1), ring(b, i), ring(b, i + 1)]]
            }).chain(ends).collect::<Vec<_>>()
        };
        let faces = [rod(Vec3::ZERO, Vec3::Y * 6.0, 0.15), rod(Vec3::Y * 4.0, Vec3::new(2.5, 4.0, 0.0), 0.06), rod(Vec3::Y * 5.0, Vec3::new(-2.5, 5.0, 0.0), 0.025)].concat();
        let shape = shell(&crown(&faces, &balls(&faces))).expect("something holds");
        let meets = |x: f32| shape.cast_ray(Vec3::ZERO, Quat::IDENTITY, Vec3::new(x, 8.0, 0.01), Vec3::NEG_Y, 8.0, true).map(|(far, _)| 8.0 - far);
        assert!((1..=9).map(|i| meets(i as f32 * 0.25 + 0.1)).all(|up| up.is_some_and(|up| (up - 4.06).abs() < 0.03)), "the thick one");
        assert!((2..=9).all(|i| meets(i as f32 * -0.25 - 0.1).is_none()), "the thin one");
        let twice = sized(shape.clone(), Vec3::splat(2.0));
        assert!(twice.scale() == Vec3::ONE && twice.cast_ray(Vec3::ZERO, Quat::IDENTITY, Vec3::new(2.2, 16.0, 0.02), Vec3::NEG_Y, 16.0, true).is_some_and(|(far, _)| (far - 7.88).abs() < 0.06), "and twice as large");
        let across = |y: f32| shape.cast_ray(Vec3::ZERO, Quat::IDENTITY, Vec3::new(0.01, y, 3.0), Vec3::NEG_Z, 6.0, true).is_some();
        assert!(across(3.2) && across(5.6) && !across(1.0), "the trunk, where no other shape is");
    }

    #[test]
    fn whoever_is_wedged_comes_free_and_nobody_else_flies_through_trees() {
        let mut w = Wedged::default();
        // She lies against a trunk, nobody asks anything; or she slides along it.
        assert!((0..600).all(|_| !w.gives(false, Vec3::ZERO, true, DT)) && (0..600).all(|i| !w.gives(true, Vec3::X * i as f32 * 0.03, true, DT)));
        // Something else holds her, a rock.
        assert!((0..600).all(|_| !w.gives(true, Vec3::ZERO, false, DT)));
        // Springing off and coming back.
        let mut w = Wedged::default();
        let waits = (0..600).take_while(|i| !w.gives(true, Vec3::X * 0.2 * (*i as f32 * 0.4).sin(), i % 5 == 0, DT)).count() as f32 * DT;
        assert!((PATIENCE - 0.1..PATIENCE + 0.1).contains(&waits), "{waits}");
        // While she is in it, and a moment longer.
        assert!((0..60).all(|_| w.gives(true, Vec3::ZERO, true, DT)));
        let after = (0..600).take_while(|_| w.gives(true, Vec3::ZERO, false, DT)).count() as f32 * DT;
        assert!(after < CLEAR + 0.05, "{after}");
        assert!(!w.gives(true, Vec3::ZERO, true, DT), "solid again");
        // Not for ever through a wood.
        let mut w = Wedged { slips: CLEAR, ..default() };
        assert!(((0..6000).take_while(|_| w.gives(true, Vec3::ZERO, true, DT)).count() as f32 * DT) < LONGEST + 0.1);
    }

    /// Full ahead for ten seconds against a trunk, with boughs in the way, as `fly` does it. Where she ends, whether wood ever gave way,
    /// and how deep she was in the trunk at the worst.
    fn pushes_against(trunk: f32) -> (Vec3, bool, f32) {
        let pole = |wide: f32, z: f32| (0..60).map(move |k| Vec4::new(0.0, k as f32 * 0.2, z, wide));
        // Boughs across, before the trunk.
        let boughs = (0..60).map(|k| Vec4::new(k as f32 * 0.2 - 6.0, 6.0, -7.0, 0.08));
        let all: Vec<Vec4> = pole(trunk, -12.0).chain(boughs).collect();
        let mut craft = Craft::resting(Vec3::new(0.0, 5.0, 0.0), 0.0);
        craft.footing = Footing::Air;
        craft.power = 0.6;
        let (mut wedged, mut gives, mut ever, mut worst) = (Wedged::default(), false, false, 0.0f32);
        for _ in 0..600 {
            let came = craft.pos;
            craft.step(&Helm { manned: true, ahead: 1.0, ..default() }, None, None, DT);
            craft.pos.y = 5.0;
            let mut wood = all.clone();
            let touching = in_it(&craft, &wood);
            if gives {
                slip(&mut craft);
                only_trunks(&mut wood);
            }
            stop(&mut craft, came, &wood);
            gives = wedged.gives(true, craft.pos, touching, DT);
            ever |= gives;
            only_trunks(&mut wood);
            worst = worst.max(deepest(craft.pos, craft.attitude(), &wood).map_or(0.0, |d| d.1));
        }
        (craft.pos, ever, worst)
    }

    #[test]
    fn boughs_give_way_and_no_trunk_does() {
        for trunk in [0.2, 1.4] {
            let (at, gave, worst) = pushes_against(trunk);
            println!("trunk {trunk}: she comes to {at}, gave {gave}, {worst} m into it");
            // Through the boughs she came; her bow is 4 m before her middle.
            assert!(gave && at.z < -4.0, "{trunk}: she still hangs in the boughs at {at}");
            // Round it she may slide, not through it.
            assert!(worst < 0.15, "{trunk}: {worst} m into the trunk");
        }
    }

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

    #[test]
    fn over_the_stump_she_left_she_comes_back() {
        let dt = 1.0 / 64.0;
        for fast in [2.0, 4.8, 30.0] {
            let mut craft = Craft::resting(Vec3::Y * 8.0, 0.0);
            craft.vel = Vec3::NEG_Z * fast;
            for _ in 0..32 {
                let was = craft.vel;
                assert!(is_low(&craft, 9.2), "a stump at her wings held her");
                gets_over(&mut craft, dt);
                assert!(craft.vel.distance(was) < 0.5, "a jerk: {was} to {}", craft.vel);
                craft.pos += craft.vel * dt;
            }
            assert!(craft.vel.z <= -fast.min(SLOWLY) + 0.01, "{fast} m/s, then {}", craft.vel);
            assert!(craft.pos.y > 8.8 && craft.vel.y <= LIFTS, "not lifted: {}", craft.pos);
        }
        assert!(!is_low(&Craft::resting(Vec3::Y * 8.0, 0.0), 10.5), "through what stands over her");
    }
}
