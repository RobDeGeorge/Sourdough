//! Cuts one tree in two where it was struck (note 99): a stump that stays and a top that falls, with a splintered break of
//! fresh wood on either side, and a few tufts of its own leaves to fly about. Worked out beside the pictures.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::breaking::boards;
use super::pseudo_rand;

/// What lies this low belongs to the foot of the tree.
const FOOT: f32 = 0.3;
/// Leaves hang no further from the wood that carries them.
const HANGS: f32 = 0.35;
/// So many different tufts: single leaves from so far around, or a few of the pictures of twigs that pines and redwoods wear.
/// Those are as long as an arm, so what flies is made smaller, to no more than this from its middle.
const TUFTS: u32 = 4;
const TUFT: f32 = 0.09;
const FLIES: f32 = 0.18;

/// A corner of a new mesh: that far on the way from one old corner to another.
type Corner = (u32, u32, f32);

/// One level of a tree as it is drawn.
pub struct Whole {
    pub mesh: Mesh,
    pub bark: bool,
}

/// The same after the blow: for each mesh that came in, what stays and what falls.
#[derive(Default)]
pub struct Halves {
    pub parts: Vec<(Option<Mesh>, Option<Mesh>)>,
    /// The splinters: of the stump, and of the top.
    pub fresh: Option<(Mesh, Mesh)>,
    pub tufts: Vec<Mesh>,
    /// The middle of the trunk at the break, half its thickness there, and how high the leaves of the top begin.
    pub middle: Vec3,
    pub thick: f32,
    pub leaves: f32,
    /// The highest and the widest point of the top, from the break.
    pub tall: f32,
    pub wide: f32,
}

fn lerped<const N: usize>(all: &[[f32; N]], c: &Corner) -> Option<[f32; N]> {
    let (a, b) = (all.get(c.0 as usize)?, all.get(c.1 as usize)?);
    Some(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * c.2))
}

/// These corners of one attribute. None for a kind of number that no tree has.
fn taken(all: &VertexAttributeValues, corners: &[Corner]) -> Option<VertexAttributeValues> {
    use VertexAttributeValues as V;
    Some(match all {
        V::Float32x2(v) => V::Float32x2(corners.iter().map(|c| lerped(v, c)).collect::<Option<_>>()?),
        V::Float32x3(v) => V::Float32x3(corners.iter().map(|c| lerped(v, c)).collect::<Option<_>>()?),
        V::Float32x4(v) => V::Float32x4(corners.iter().map(|c| lerped(v, c)).collect::<Option<_>>()?),
        V::Unorm8x4(v) => {
            let v: Vec<[f32; 4]> = v.iter().map(|n| n.map(f32::from)).collect();
            V::Unorm8x4(corners.iter().map(|c| lerped(&v, c).map(|n| n.map(|x| x.round() as u8))).collect::<Option<_>>()?)
        }
        V::Unorm16x4(v) => {
            let v: Vec<[f32; 4]> = v.iter().map(|n| n.map(f32::from)).collect();
            V::Unorm16x4(corners.iter().map(|c| lerped(&v, c).map(|n| n.map(|x| x.round() as u16))).collect::<Option<_>>()?)
        }
        _ => return None,
    })
}

/// Every three of them a triangle, with all that the old mesh knew of its corners.
fn mesh_of(mesh: &Mesh, corners: &[Corner]) -> Option<Mesh> {
    if corners.is_empty() {
        return None;
    }
    let (mut known, mut own): (HashMap<(u32, u32, u32), u32>, Vec<Corner>) = default();
    let faces: Vec<u32> = corners
        .iter()
        .map(|c| {
            *known.entry((c.0, c.1, c.2.to_bits())).or_insert_with(|| {
                own.push(*c);
                own.len() as u32 - 1
            })
        })
        .collect();
    let mut new = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_indices(Indices::U32(faces));
    for (kind, all) in mesh.attributes() {
        new.insert_attribute(*kind, taken(all, &own)?);
    }
    Some(new)
}

fn whole(faces: &[u32]) -> Vec<Corner> {
    faces.iter().map(|i| (*i, *i, 0.0)).collect()
}

/// How far above or below the height of the blow the wood gives here: in long splinters, the same for both halves.
fn torn(p: Vec3, amp: f32, thick: f32, seed: f32) -> f32 {
    let k = 3.4 / thick.max(0.03);
    let one = (p.x * k + seed).sin() * (p.z * k * 0.9 + seed * 1.7).cos();
    let two = (p.x * k * 2.3 - seed * 3.1).cos() * (p.z * k * 2.1 + seed).sin();
    amp * (one * 0.65 + two * 0.45)
}

fn places(mesh: &Mesh) -> Option<Vec<Vec3>> {
    Some(mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter().map(|p| Vec3::from(*p)).collect())
}

fn faces(mesh: &Mesh) -> Option<Vec<u32>> {
    (mesh.primitive_topology() == PrimitiveTopology::TriangleList).then_some(())?;
    // Without a list of corners they simply follow each other.
    Some(mesh.indices().map_or_else(|| (0..mesh.count_vertices() as u32).collect(), |i| i.iter().map(|i| i as u32).collect()))
}

/// What a clean cut leaves: corners below, corners above, and the edge between them, piece by piece.
struct Cut {
    below: Vec<Corner>,
    above: Vec<Corner>,
    rim: Vec<(Corner, Corner)>,
}

fn cut(at: &[Vec3], faces: &[u32], high: impl Fn(Vec3) -> f32) -> Cut {
    let mut it = Cut { below: vec![], above: vec![], rim: vec![] };
    for t in faces.chunks_exact(3) {
        let over: [f32; 3] = std::array::from_fn(|k| at[t[k] as usize].y - high(at[t[k] as usize]));
        let up = over.iter().filter(|o| **o >= 0.0).count();
        if up == 0 || up == 3 {
            let to = if up == 3 { &mut it.above } else { &mut it.below };
            to.extend(whole(t));
            continue;
        }
        // The one that is alone on its side comes first; the way round stays the same.
        let alone = (0..3).find(|k| (over[*k] >= 0.0) == (up == 1)).unwrap_or(0);
        let [a, b, c] = [0, 1, 2].map(|k| (alone + k) % 3);
        let between = |to: usize| (t[a], t[to], over[a] / (over[a] - over[to]));
        let (ab, ac) = (between(b), between(c));
        let (b, c) = ((t[b], t[b], 0.0), (t[c], t[c], 0.0));
        let (one, two) = if up == 1 { (&mut it.above, &mut it.below) } else { (&mut it.below, &mut it.above) };
        one.extend([(t[a], t[a], 0.0), ab, ac]);
        two.extend([ab, b, c, ab, c, ac]);
        it.rim.push((ab, ac));
    }
    it
}

/// The edge, one ring for each trunk.
fn rings(at: &[Vec3], rim: &[(Corner, Corner)]) -> Vec<Vec<(Vec3, Vec3)>> {
    // Two triangles share an edge exactly, whatever their corners are called.
    let name = |c: &Corner| {
        let [a, b] = [c.0, c.1].map(|i| at[i as usize].to_array().map(f32::to_bits));
        if a < b { (a, b) } else { (b, a) }
    };
    let mut names = HashMap::new();
    let ends: Vec<[usize; 2]> = rim
        .iter()
        .map(|(a, b)| {
            [a, b].map(|c| {
                let next = names.len();
                *names.entry(name(c)).or_insert(next)
            })
        })
        .collect();
    let mut of: Vec<usize> = (0..names.len()).collect();
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    for [a, b] in &ends {
        let (a, b) = (root(&mut of, *a), root(&mut of, *b));
        of[a.max(b)] = a.min(b);
    }
    let mut all: HashMap<usize, Vec<(Vec3, Vec3)>> = default();
    let place = |c: &Corner| at[c.0 as usize].lerp(at[c.1 as usize], c.2);
    for ((a, b), [end, _]) in rim.iter().zip(&ends) {
        all.entry(root(&mut of, *end)).or_default().push((place(a), place(b)));
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|r| r.0);
    all.into_iter().map(|r| r.1).collect()
}

fn round(ring: &[(Vec3, Vec3)]) -> (Vec3, f32) {
    let middle = ring.iter().map(|e| e.0 + e.1).sum::<Vec3>() / (ring.len() * 2).max(1) as f32;
    (middle, ring.iter().map(|e| (e.0 - middle).xz().length()).sum::<f32>() / ring.len().max(1) as f32)
}

/// Fresh wood: triangles without shared corners, for splinters have hard edges.
#[derive(Default)]
struct Wood {
    at: Vec<Vec3>,
}

impl Wood {
    /// So that it is seen from the side `out` points to.
    fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, out: Vec3) {
        let turned = (b - a).cross(c - a).dot(out) < 0.0;
        self.at.extend(if turned { [a, c, b] } else { [a, b, c] });
    }

    /// The broken end inside one ring; `up` is 1 for the stump and -1 for the top.
    fn end(&mut self, ring: &[(Vec3, Vec3)], amp: f32, up: f32, seed: u32) {
        let (middle, thick) = round(ring);
        let rough = |p: Vec3| {
            let n = (p.x * 977.0 + p.z * 613.0).round() as i32 as u32;
            Vec3::Y * amp * 0.9 * (pseudo_rand(n ^ seed) - 0.5)
        };
        for (a, b) in ring {
            let half = |p: Vec3| {
                let p = middle.lerp(p, 0.55);
                p + rough(p)
            };
            let (c, d, out) = (half(*a), half(*b), Vec3::Y * up);
            self.face(*a, *b, c, out);
            self.face(*b, d, c, out);
            self.face(c, d, middle, out);
        }
        // Many thin ones of all lengths. They begin between the middle and the bark and hardly below the break: a trunk that leans
        // had them come out at its side.
        for i in 0..16 {
            let luck = |k: u32| pseudo_rand(seed.wrapping_add(i * 9 + k));
            let Some((edge, _)) = ring.get((luck(0) * ring.len() as f32) as usize) else { continue };
            let foot = middle.lerp(*edge, 0.15 + 0.6 * luck(1)) - Vec3::Y * up * amp * 0.45;
            let tip = foot + Vec3::new((luck(2) - 0.5) * thick * 0.5, up * amp * (0.7 + 1.5 * luck(3) * luck(3)), (luck(4) - 0.5) * thick * 0.5);
            let wide = thick * (0.05 + 0.07 * luck(5));
            let round: [Vec3; 3] = std::array::from_fn(|k| {
                let way = Vec2::from_angle(luck(6) * TAU + k as f32 * TAU / 3.0) * wide * if k == 0 { 2.0 } else { 1.0 };
                foot + Vec3::new(way.x, 0.0, way.y)
            });
            for k in 0..3 {
                let (a, b) = (round[k], round[(k + 1) % 3]);
                self.face(a, b, tip, (a + b) * 0.5 - foot);
            }
        }
    }

    fn mesh(self) -> Mesh {
        let up = self.at.chunks_exact(3).flat_map(|t| [(t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y); 3]).collect::<Vec<_>>();
        // Metres along the grain and across it, as sawn boards have them.
        let uv = self.at.iter().map(|p| [p.y, 0.5 + (p.x + p.z) * 0.6]).collect::<Vec<_>>();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    }
}

/// Which wood stays and which falls, so that leaves go with what they hang on.
#[derive(Default)]
struct Boughs(HashMap<IVec3, bool>);

impl Boughs {
    fn cell(p: Vec3) -> IVec3 {
        (p / HANGS).floor().as_ivec3()
    }

    fn note(&mut self, at: &[Vec3], corners: &[Corner], stays: bool) {
        for c in corners {
            // Where both are, the leaves fall: none may hang in the air.
            let one = self.0.entry(Self::cell(at[c.0 as usize])).or_insert(stays);
            *one &= stays;
        }
    }

    fn stays(&self, p: Vec3) -> bool {
        let here = Self::cell(p);
        if let Some(stays) = self.0.get(&here) {
            return *stays;
        }
        let mut near = (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| IVec3::new(x, y, z)))).filter_map(|by| self.0.get(&(here + by))).peekable();
        near.peek().is_some() && near.all(|stays| *stays)
    }
}

/// The bark: the trunk is cut, and each bough goes with the half that it grows from.
fn bark(at: &[Vec3], all: &[u32], high: f32, amp: f32, thick: f32, seed: f32) -> Cut {
    let mut it = Cut { below: vec![], above: vec![], rim: vec![] };
    let lots = boards(at, all);
    let foot = |lot: &[u32]| lot.iter().map(|i| at[*i as usize].y).fold(f32::MAX, f32::min) < FOOT;
    // Where the trunk's middle is, half metre by half metre.
    let mut middles: HashMap<i32, (Vec2, f32)> = default();
    for p in lots.iter().filter(|l| foot(l)).flatten().map(|i| at[*i as usize]) {
        let one = middles.entry((p.y * 2.0).floor() as i32).or_default();
        *one = (one.0 + p.xz(), one.1 + 1.0);
    }
    let off = |p: Vec3| {
        let step = (p.y * 2.0).floor() as i32;
        let middle = (0..12).find_map(|k| middles.get(&(step - k))).map_or(Vec2::ZERO, |m| m.0 / m.1);
        p.xz().distance_squared(middle)
    };
    for lot in &lots {
        if foot(lot) {
            let one = cut(at, lot, |p| high + torn(p, amp, thick, seed));
            it.below.extend(one.below);
            it.above.extend(one.above);
            it.rim.extend(one.rim);
        } else {
            let root = lot.iter().map(|i| at[*i as usize]).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or_default();
            let to = if root.y < high { &mut it.below } else { &mut it.above };
            to.extend(whole(lot));
        }
    }
    it
}

/// What of the lower half hangs on nothing that stands: a bough that grows into the trunk above the break and droops below it.
fn hanging(at: &[Vec3], below: Vec<Corner>) -> (Vec<Corner>, Vec<Corner>) {
    let spots: Vec<Vec3> = below.iter().map(|c| at[c.0 as usize].lerp(at[c.1 as usize], c.2)).collect();
    let lots = boards(&spots, &(0..spots.len() as u32).collect::<Vec<_>>());
    // Boughs of their own were sorted already; of the trunk only what is cut can hang.
    let cut: Vec<bool> = lots.iter().map(|lot| lot.iter().any(|i| below[*i as usize].2 > 0.0)).collect();
    let (mut stays, mut falls) = (vec![], vec![]);
    for (lot, cut) in lots.iter().zip(cut) {
        let stands = !cut || lot.iter().any(|i| spots[*i as usize].y < FOOT);
        let to = if stands { &mut stays } else { &mut falls };
        to.extend(lot.iter().map(|i| below[*i as usize]));
    }
    (stays, falls)
}

/// The tree cut at a height, in its own space. The first mesh of bark says what the break looks like.
pub fn snap(parts: &[Whole], high: f32, thick: f32, seed: u32) -> Option<Halves> {
    let amp = (thick * 1.5).clamp(0.05, 0.3);
    let own = pseudo_rand(seed) * 40.0;
    let mut it = Halves { middle: Vec3::Y * high, thick, leaves: f32::MAX, ..default() };
    // Wood first: leaves ask it.
    let mut boughs = Boughs::default();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|k| !parts[*k].bark);
    it.parts.resize_with(parts.len(), default);
    for k in order {
        let Whole { mesh, bark: is_bark } = &parts[k];
        let (at, all) = (places(mesh)?, faces(mesh)?);
        let (below, above) = if *is_bark {
            let mut one = bark(&at, &all, high, amp, thick, own);
            let (stays, falls) = hanging(&at, one.below);
            one.above.extend(falls);
            boughs.note(&at, &stays, true);
            boughs.note(&at, &one.above, false);
            if it.fresh.is_none() {
                let rings: Vec<_> = rings(&at, &one.rim).into_iter().filter(|r| round(r).1 > 0.015).collect();
                if let Some((middle, wide)) = rings.iter().map(|r| round(r)).max_by(|a, b| a.1.total_cmp(&b.1)) {
                    (it.middle, it.thick) = (middle, wide);
                    let (mut stump, mut top) = (Wood::default(), Wood::default());
                    for (n, ring) in rings.iter().enumerate() {
                        let seed = seed.wrapping_add(n as u32 * 101);
                        stump.end(ring, amp, 1.0, seed);
                        top.end(ring, amp, -1.0, seed);
                    }
                    it.fresh = Some((stump.mesh(), top.mesh()));
                }
            }
            (stays, one.above)
        } else {
            let (mut below, mut above) = (vec![], vec![]);
            for t in all.chunks_exact(3) {
                let middle = t.iter().map(|i| at[*i as usize]).sum::<Vec3>() / 3.0;
                let to = if boughs.stays(middle) { &mut below } else { &mut above };
                to.extend(whole(t));
            }
            it.leaves = above.iter().map(|c| at[c.0 as usize].y).fold(it.leaves, f32::min);
            if it.tufts.is_empty() {
                it.tufts = tufts(mesh, &at, &all, seed);
            }
            (below, above)
        };
        for p in above.iter().map(|c| at[c.0 as usize]) {
            it.tall = it.tall.max(p.y - it.middle.y);
            it.wide = it.wide.max((p - it.middle).xz().length());
        }
        it.parts[k] = (mesh_of(mesh, &below), mesh_of(mesh, &above));
    }
    // Without a trunk to break there is nothing to fall.
    it.fresh.is_some().then_some(it)
}

/// A few of its own leaves, round their own middle.
fn tufts(mesh: &Mesh, at: &[Vec3], all: &[u32], seed: u32) -> Vec<Mesh> {
    let many = all.len() / 3;
    (0..TUFTS)
        .filter_map(|i| {
            let first = (pseudo_rand(seed.wrapping_add(i * 31 + 5)) * many as f32) as usize;
            let [a, b, c] = [0, 1, 2].map(|k| all.get(first * 3 + k).map(|i| at[*i as usize]));
            let (a, b, c) = (a?, b?, c?);
            let long = a.distance(b).max(a.distance(c)) * 1.02;
            let (reach, most) = if long < TUFT { (TUFT, 40) } else { (long, 6) };
            // What follows each other in the list grew together.
            let mut near: Vec<usize> = (0..many).filter(|t| all[t * 3..t * 3 + 3].iter().all(|i| at[*i as usize].distance(a) <= reach)).collect();
            near.sort_by_key(|t| t.abs_diff(first));
            near.truncate(most);
            let near: Vec<u32> = near.into_iter().flat_map(|t| all[t * 3..t * 3 + 3].iter().copied()).collect();
            let middle = near.iter().map(|i| at[*i as usize]).sum::<Vec3>() / near.len().max(1) as f32;
            let wide = near.iter().map(|i| at[*i as usize].distance(middle)).fold(0.0, f32::max);
            let size = (FLIES / wide.max(1e-3)).min(1.0);
            let mut tuft = mesh_of(mesh, &whole(&near))?;
            if let Some(VertexAttributeValues::Float32x3(own)) = tuft.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
                own.iter_mut().for_each(|p| *p = ((Vec3::from(*p) - middle) * size).to_array());
            }
            Some(tuft)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pole(from: Vec3, to: Vec3, wide: f32) -> Mesh {
        let mesh = Mesh::from(Cylinder::new(wide, from.distance(to)));
        mesh.transformed_by(Transform { translation: (from + to) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, (to - from).normalize()), scale: Vec3::ONE })
    }

    /// A trunk of 8 m, a bough low down and one from 4 m that hangs to 1 m, and leaves on both.
    fn tree() -> Vec<Whole> {
        let mut bark = pole(Vec3::NEG_Y, Vec3::Y * 8.0, 0.2);
        bark.merge(&pole(Vec3::Y * 1.0, Vec3::new(2.0, 1.4, 0.0), 0.05)).unwrap();
        bark.merge(&pole(Vec3::Y * 4.0, Vec3::new(0.0, 1.0, 2.5), 0.05)).unwrap();
        let leaf = |at: Vec3| Mesh::from(Cuboid::from_length(0.1)).translated_by(at);
        let mut leaves = leaf(Vec3::new(2.0, 1.4, 0.0));
        leaves.merge(&leaf(Vec3::new(0.0, 1.0, 2.5))).unwrap();
        leaves.merge(&leaf(Vec3::Y * 8.0)).unwrap();
        vec![Whole { mesh: leaves, bark: false }, Whole { mesh: bark, bark: true }]
    }

    fn ends(mesh: &Mesh) -> (Vec3, Vec3) {
        places(mesh).unwrap().iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)))
    }

    fn area(mesh: &Mesh) -> f32 {
        let at = places(mesh).unwrap();
        faces(mesh).unwrap().chunks_exact(3).map(|t| (at[t[1] as usize] - at[t[0] as usize]).cross(at[t[2] as usize] - at[t[0] as usize]).length() * 0.5).sum()
    }

    #[test]
    fn the_stump_stays_and_the_top_takes_its_boughs_along() {
        let whole = tree();
        let it = snap(&whole, 2.5, 0.2, 7).unwrap();
        let (stump, top) = (it.parts[1].0.as_ref().unwrap(), it.parts[1].1.as_ref().unwrap());
        // Splinters reach up and down, but no bough is left in the air.
        assert!((2.4..3.2).contains(&ends(stump).1.y) && ends(stump).0.y < -0.9, "{:?}", ends(stump));
        assert!(ends(stump).1.x > 1.9 && ends(stump).1.z < 0.3, "the low bough stays, the hanging one does not");
        assert!(ends(top).1.z > 2.4 && ends(top).1.x < 0.3 && ends(top).0.y < 1.1);
        assert!((it.middle - Vec3::Y * 2.5).length() < 0.3 && (it.thick - 0.2).abs() < 0.03, "{} {}", it.middle, it.thick);
        // None of the bark is lost or there twice.
        assert!((area(stump) + area(top) - area(&whole[1].mesh)).abs() < 0.01);
        // And the leaves are with their boughs.
        let (low, high) = (it.parts[0].0.as_ref().unwrap(), it.parts[0].1.as_ref().unwrap());
        assert!(ends(low).0.x > 1.9 && ends(high).0.x < 0.0 && ends(high).0.y < 1.1);
        assert!(it.tall > 5.0 && it.leaves < 1.1, "{} {}", it.tall, it.leaves);
    }

    #[test]
    fn leaves_fly_from_small_ones_and_from_long_twigs() {
        for size in [0.02, 0.1, 0.9] {
            let mut leaves = Mesh::from(Cuboid::from_length(size));
            leaves.merge(&Mesh::from(Cuboid::from_length(size)).translated_by(Vec3::Y * 5.0)).unwrap();
            let all = tufts(&leaves, &places(&leaves).unwrap(), &faces(&leaves).unwrap(), 7);
            assert_eq!(all.len(), TUFTS as usize, "{size}");
            for (low, high) in all.iter().map(ends) {
                assert!(low.abs().max(high.abs()).max_element() <= FLIES + 1e-3 && low.distance(high) > size.min(FLIES), "{size}: {low} {high}");
            }
        }
    }

    #[test]
    fn the_break_is_closed_and_looks_the_right_way() {
        let it = snap(&tree(), 2.5, 0.2, 7).unwrap();
        let (stump, top) = it.fresh.unwrap();
        let up = |mesh: &Mesh| mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap().iter().map(|n| n[1]).sum::<f32>();
        assert!(up(&stump) > 0.0 && up(&top) < 0.0);
        // It fills the trunk.
        assert!(area(&stump) > 0.8 * std::f32::consts::PI * 0.04);
    }

    #[test]
    fn above_its_top_there_is_nothing_to_break() {
        assert!(snap(&tree(), 9.5, 0.2, 7).is_none());
    }
}
