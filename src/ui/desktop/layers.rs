//! Cloth that lies under other cloth goes with it. Each piece came with weights of its own, so in a squat trousers and jersey went
//! different ways by some millimetres, and one came through the other. Whatever is covered takes the pull of what lies over it
//! instead. What one can see beside a hem goes with the hem, less and less over five centimetres, and beyond that keeps its own.
//! And what lies deeper under it than anybody ever sees is not drawn at all: it cannot come through then.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use bevy::prelude::*;

use crate::world::body::{BONES, HEAD};
use crate::world::gait::NECK;

/// A piece of clothing as it was made, before anybody wears it.
pub struct Layer {
    pub name: &'static str,
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    pub index: Vec<[u16; 4]>,
    pub weight: Vec<[f32; 4]>,
}

/// What lies under what, the outermost first: what is under two of them follows the one that has followed already.
const UNDER: [(&str, &[&str]); 7] = [
    ("Top_Shirt_Under", &["Top_Waistcoat"]),
    ("Bottom_Oilskin_Under", TOPS),
    ("Bottom_Work_Under", TOPS),
    ("Bottom_Work_Tucked", TOPS),
    ("Bottom_Work_Tucked", &["Feet_SeaBoot"]),
    ("Feet_SeaBoot_Under", &["Bottom_Oilskin_Under"]),
    ("Feet_Laced_Under", &["Bottom_Work_Under", "Bottom_Work_Cuffs", "Bottom_Oilskin_Under"]),
];
const TOPS: &[&str] = &["Top_Gansey", "Top_Oilskin", "Top_Shirt", "Top_Waistcoat", "Top_Shirt_Under"];

/// So far one looks for what lies over a point, and so far beside a hem, measured along the cloth, it is felt.
const FAR: f32 = 0.07;
const FADES: f32 = 0.05;
/// So far cloth lies under cloth at the least, and between here and there behind a hem it sinks to that.
const LIES: f32 = 0.005;
const SINKS: [f32; 2] = [0.002, 0.018];
const WAIST: [f32; 2] = [0.001, 0.008];
const VEST: [f32; 2] = [0.0, 0.005];
const BOX: f32 = 0.03;
/// Above every hem: what has a jersey on all four sides there is inside of it.
const LID: f32 = 0.93;
/// What is covered is left out from so far behind the hem on, measured along the cloth.
const GONE: f32 = 0.045;
/// So high the trousers reach under a shirt, as both are made.
const BAND: f32 = 0.98;
/// A place no larger than this that other cloth lies round on every side is covered too: there the inner one stands through it as made.
const ISLAND: f32 = 0.05;

/// Which piece, which triangle, and how near its corners.
type Hit = (usize, usize, Vec3);

/// Where a line meets the triangles of some pieces first.
struct Over<'a> {
    of: Vec<&'a Layer>,
    at: HashMap<IVec3, Vec<(u16, u32)>>,
}

impl<'a> Over<'a> {
    fn new(of: Vec<&'a Layer>) -> Self {
        let mut at: HashMap<IVec3, Vec<(u16, u32)>> = HashMap::new();
        for (l, layer) in of.iter().enumerate() {
            for (i, t) in layer.tris.iter().enumerate() {
                let [a, b, c] = t.map(|i| layer.points[i as usize]);
                let (low, high) = ((a.min(b).min(c) / BOX).floor().as_ivec3(), (a.max(b).max(c) / BOX).floor().as_ivec3());
                for x in low.x..=high.x {
                    for y in low.y..=high.y {
                        for z in low.z..=high.z {
                            at.entry(IVec3::new(x, y, z)).or_default().push((l as u16, i as u32));
                        }
                    }
                }
            }
        }
        Self { of, at }
    }

    fn hit(&self, from: Vec3, way: Vec3) -> Option<(Hit, f32)> {
        self.hit_within(from, way, FAR)
    }

    fn hit_within(&self, from: Vec3, way: Vec3, most: f32) -> Option<(Hit, f32)> {
        let to = from + way * most;
        let (low, high) = ((from.min(to) / BOX).floor().as_ivec3(), (from.max(to) / BOX).floor().as_ivec3());
        let mut best: Option<(f32, usize, usize, Vec3)> = None;
        for x in low.x..=high.x {
            for y in low.y..=high.y {
                for z in low.z..=high.z {
                    for (l, i) in self.at.get(&IVec3::new(x, y, z)).into_iter().flatten() {
                        let layer = self.of[*l as usize];
                        let [a, b, c] = layer.tris[*i as usize].map(|i| layer.points[i as usize]);
                        let (e, f) = (b - a, c - a);
                        let h = way.cross(f);
                        let det = e.dot(h);
                        if det.abs() < 1e-14 {
                            continue;
                        }
                        let s = from - a;
                        let q = s.cross(e);
                        let (u, v, far) = (s.dot(h) / det, way.dot(q) / det, f.dot(q) / det);
                        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0 && far < most && best.is_none_or(|b| far < b.0) {
                            best = Some((far, *l as usize, *i as usize, Vec3::new(1.0 - u - v, u, v)));
                        }
                    }
                }
            }
        }
        best.map(|(far, l, i, near)| ((l, i, near), far))
    }

    /// What lies over each point of a piece, looked for from a little inside: here and there it was made lying outside of it. How far it is, too, less than nothing there.
    fn all(&self, layer: &Layer) -> Vec<Option<(Hit, f32)>> {
        layer.points.iter().zip(&layer.normals).map(|(p, n)| self.hit(*p - *n * 0.015, *n).map(|(hit, far)| (hit, far - 0.015))).collect()
    }

    /// Trousers are closed on top, and that lid looks up, where nothing is: what lies inside a jersey all around is covered too.
    fn inside(&self, layer: &Layer, i: usize) -> bool {
        layer.name.starts_with("Bottom")
            && layer.points[i].y > LID
            && [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().all(|way| self.hit_within(layer.points[i], *way, 0.45).is_some())
    }

    /// How the cloth is pulled there.
    fn pull(&self, (l, i, near): Hit) -> [f32; BONES.len()] {
        let (layer, mut pull) = (self.of[l], [0.0; BONES.len()]);
        for (corner, much) in layer.tris[i].iter().zip(near.to_array()) {
            for k in 0..4 {
                pull[layer.index[*corner as usize][k] as usize] += layer.weight[*corner as usize][k] * much;
            }
        }
        pull
    }
}

/// Points in one place are one, though their paint differs: the first of each.
pub fn welded(points: &[Vec3]) -> Vec<usize> {
    let mut first = HashMap::new();
    points.iter().enumerate().map(|(i, p)| *first.entry((*p * 20_000.0).round().as_ivec3()).or_insert(i)).collect()
}

/// How far each point is, along the cloth, from the nearest of some others, and which that is; further than `most` it is only known to be more.
fn along(layer: &Layer, one: &[usize], from: impl Fn(usize) -> bool, most: f32) -> (Vec<f32>, Vec<usize>) {
    let mut beside: HashMap<usize, Vec<usize>> = HashMap::new();
    for t in &layer.tris {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (one[a as usize], one[b as usize]);
            beside.entry(a).or_default().push(b);
            beside.entry(b).or_default().push(a);
        }
    }
    let (mut far, mut whose) = (vec![f32::MAX; one.len()], vec![usize::MAX; one.len()]);
    let mut next = BinaryHeap::new();
    for i in (0..one.len()).filter(|i| from(*i) && beside.contains_key(&one[*i])) {
        (far[one[i]], whose[one[i]]) = (0.0, one[i]);
        next.push((Reverse(0_u32), one[i]));
    }
    while let Some((Reverse(at), i)) = next.pop() {
        if at as f32 * 1e-6 > far[i] + 1e-5 || far[i] > most {
            continue;
        }
        for b in beside.get(&i).into_iter().flatten() {
            let to = far[i] + layer.points[i].distance(layer.points[*b]);
            if to < far[*b] - 1e-6 {
                (far[*b], whose[*b]) = (to, whose[i]);
                next.push((Reverse((to * 1e6) as u32), *b));
            }
        }
    }
    (one.iter().map(|i| far[*i]).collect(), one.iter().map(|i| whose[*i]).collect())
}

/// How far each point is from the nearest that is not covered.
pub fn from_hem(layer: &Layer, one: &[usize], covered: &[bool], most: f32) -> Vec<f32> {
    along(layer, one, |i| !covered[i], most).0
}

/// How far each point is from the nearest that is covered, and which that is.
fn from_cover(layer: &Layer, one: &[usize], covered: &[bool]) -> (Vec<f32>, Vec<usize>) {
    along(layer, one, |i| covered[i], FADES)
}

/// Has everything that is covered go with what covers it, and what one sees beside a hem go with that hem, less and less. Hands
/// back how much deeper each point of a covered piece should lie: where it was made touching what is over it, or outside of it. And
/// how much of that the arms heed: a shirt that gives way at the edge of its waistcoat makes nobody thinner for them. The third is how
/// well it is covered there, 0 to 1, and for trousers up to 3 where the cloth over them reaches far beyond: on whoever wears their clothes close they may lie deeper still, and nobody sees it.
pub fn follow(all: &mut [Layer]) -> HashMap<&'static str, Vec<[f32; 3]>> {
    let mut deeper: HashMap<&'static str, Vec<[f32; 3]>> = HashMap::new();
    for (inner, outer) in UNDER {
        let Some(at) = all.iter().position(|l| l.name == inner) else { continue };
        let (index, weight) = {
            let over = Over::new(all.iter().filter(|l| outer.contains(&l.name)).collect());
            if over.of.is_empty() {
                continue;
            }
            let layer = &all[at];
            let one = welded(&layer.points);
            let hits = over.all(layer);
            let covered: Vec<bool> = one.iter().map(|i| hits[*i].is_some()).collect();
            let under: Vec<bool> = one.iter().map(|i| covered[*i] || over.inside(layer, *i)).collect();
            let hidden = from_hem(layer, &one, &under, 0.045);
            let (seen, beside) = from_cover(layer, &one, &covered);
            let deep = deeper.entry(inner).or_insert_with(|| vec![[0.0; 3]; one.len()]);
            let (mut index, mut weight) = (layer.index.clone(), layer.weight.clone());
            // Trousers were made wider than the hem that hangs over them, and stood out through it even on whoever only stands; a shirt
            // stood out at the edges of its waistcoat. They give way further, and nearer to the edge.
            let (sinks, most_deep) = match inner {
                "Top_Shirt_Under" => (VEST, 0.020),
                _ if inner.starts_with("Bottom") && outer == TOPS => (WAIST, 0.020),
                _ => (SINKS, 0.012),
            };
            for i in 0..one.len() {
                // Whose pull it takes, and how much of it.
                let (from, t) = if covered[i] { (one[i], 1.0) } else { (beside[i], 1.0 - smooth(0.0, if collar(layer, i) { 0.004 } else { FADES }, seen[i])) };
                let Some((hit, gap)) = hits.get(from).copied().flatten().filter(|_| t > 0.0) else { continue };
                if covered[i] {
                    let by = |sinks: [f32; 2], most: f32| (LIES - gap).clamp(0.0, most) * smooth(sinks[0], sinks[1], hidden[i]);
                    let gives = by(sinks, most_deep);
                    let heeded = if inner == "Top_Shirt_Under" { by(SINKS, 0.012) } else { gives };
                    let covers = smooth(sinks[0], match sinks { WAIST => 0.040, VEST => 0.015, _ => sinks[1] }, hidden[i])
                        * match sinks {
                            WAIST => 2.2,
                            VEST if !collar(layer, i) => 1.2,
                            _ => 0.0,
                        };
                    deep[i] = [deep[i][0].max(gives), deep[i][1].max(heeded), deep[i][2].max(covers + if sinks == WAIST { 0.8 } else { 0.0 })];
                } else if sinks == WAIST {
                    // Just below the hem they are slimmer already, or they bulge out over it as soon as one bends.
                    deep[i][2] = deep[i][2].max(0.8 * (1.0 - smooth(0.0, 0.045, seen[i])));
                }
                let mut pull = over.pull(hit).map(|w| w * t);
                for k in 0..4 {
                    pull[layer.index[i][k] as usize] += layer.weight[i][k] * (1.0 - t);
                }
                let mut most: Vec<(usize, f32)> = pull.into_iter().enumerate().collect();
                most.sort_by(|a, b| b.1.total_cmp(&a.1));
                let sum: f32 = most[..4].iter().map(|m| m.1).sum();
                for k in 0..4 {
                    (index[i][k], weight[i][k]) = (most[k].0 as u16, most[k].1 / sum.max(1e-6));
                }
            }
            (index, weight)
        };
        (all[at].index, all[at].weight) = (index, weight);
    }
    deeper
}

/// What hangs on the neck keeps to it: a shirt's collar stands out of a waistcoat and goes another way.
fn collar(layer: &Layer, i: usize) -> bool {
    (0..4).filter(|k| [NECK, HEAD].contains(&(layer.index[i][*k] as usize))).map(|k| layer.weight[i][k]).sum::<f32>() > 0.1
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Small uncovered places in the middle of what is covered count as covered.
fn close_islands(layer: &Layer, one: &[usize], covered: &mut [bool]) {
    let mut beside: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
    for t in &layer.tris {
        let [a, b, c] = t.map(|i| one[i as usize]);
        for (a, b) in [(a, b), (b, c), (c, a)] {
            beside.entry(a).or_default().push(b);
            beside.entry(b).or_default().push(a);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    // Where the cloth itself ends is no island.
    let ends: std::collections::HashSet<usize> = edges.iter().filter(|(_, n)| **n == 1).flat_map(|((a, b), _)| [*a, *b]).collect();
    let mut seen = vec![false; one.len()];
    for start in one.iter().copied() {
        if covered[start] || seen[start] {
            continue;
        }
        let (mut all, mut next) = (vec![start], 0);
        seen[start] = true;
        while let Some(i) = all.get(next).copied() {
            next += 1;
            for b in beside.get(&i).into_iter().flatten() {
                if !covered[*b] && !seen[*b] {
                    seen[*b] = true;
                    all.push(*b);
                }
            }
        }
        let (low, high) = all.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(l, h), i| (l.min(layer.points[*i]), h.max(layer.points[*i])));
        if low.distance(high) < ISLAND && !all.iter().any(|i| ends.contains(i)) {
            all.iter().for_each(|i| covered[*i] = true);
        }
    }
    // Every point is asked, not only the first of those in one place.
    for i in 0..one.len() {
        covered[i] = covered[one[i]];
    }
}

/// Which triangles of each piece nobody ever sees, by the name of the piece: well under other cloth on every side.
pub fn hidden(all: &[Layer]) -> HashMap<&'static str, Vec<bool>> {
    let mut out: HashMap<&'static str, Vec<bool>> = HashMap::new();
    for (inner, outer) in UNDER {
        let Some(layer) = all.iter().find(|l| l.name == inner) else { continue };
        let over = Over::new(all.iter().filter(|l| outer.contains(&l.name)).collect());
        if over.of.is_empty() {
            continue;
        }
        let one = welded(&layer.points);
        let hits = over.all(layer);
        let mut covered: Vec<bool> = one.iter().map(|i| hits[*i].is_some() || over.inside(layer, *i)).collect();
        if inner == "Top_Shirt_Under" {
            close_islands(layer, &one, &mut covered);
        }
        // A light shirt shows through its dark waistcoat as white specks wherever a belly or a shoulder presses: it ends sooner. Not at
        // the waistband, where it keeps the trousers from showing.
        let most = |i: usize| if inner == "Top_Shirt_Under" && layer.points[i].y > BAND { 0.014 } else { GONE };
        let far = from_hem(layer, &one, &covered, GONE);
        let gone = out.entry(inner).or_insert_with(|| vec![false; layer.tris.len()]);
        for (gone, t) in gone.iter_mut().zip(&layer.tris) {
            *gone |= t.iter().all(|i| covered[*i as usize] && far[*i as usize] > most(*i as usize));
        }
    }
    out
}

/// Takes out of a piece what another that lies over it hides, by the same rule as for whoever walks about: the page shows the pieces as
/// they are in the file, and there a shirt came through its waistcoat as white dots.
pub fn leave_out(inner: (&'static str, &mut Mesh), outer: (&'static str, &Mesh)) {
    let layer = |name, mesh: &Mesh| -> Option<Layer> {
        let threes = |which| mesh.attribute(which)?.as_float3().map(|all| all.iter().map(|v| Vec3::from(*v)).collect::<Vec<_>>());
        let flat: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
        let (points, normals) = (threes(Mesh::ATTRIBUTE_POSITION)?, threes(Mesh::ATTRIBUTE_NORMAL)?);
        flat.iter().all(|i| (*i as usize) < points.len()).then(|| Layer { name, points, normals, tris: flat.as_chunks::<3>().0.to_vec(), index: vec![], weight: vec![] })
    };
    let (Some(under), Some(over)) = (layer(inner.0, inner.1), layer(outer.0, outer.1)) else { return };
    let tris = under.tris.clone();
    let Some(gone) = hidden(&[under, over]).remove(inner.0) else { return };
    let seen = tris.iter().zip(gone).filter(|(_, gone)| !gone).flat_map(|(t, _)| *t).collect();
    inner.1.insert_indices(bevy::mesh::Indices::U32(seen));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of cloth along x, a square centimetre each, on bone `bone(x)`.
    fn strip(name: &'static str, from: i32, to: i32, high: f32, bone: impl Fn(f32) -> u16) -> Layer {
        let points: Vec<Vec3> = (from..=to).flat_map(|x| (0..=4).map(move |z| Vec3::new(x as f32 * 0.01, high, z as f32 * 0.01))).collect();
        let at = |x: i32, z: i32| ((x - from) * 5 + z) as u32;
        let tris = (from..to).flat_map(|x| (0..4).flat_map(move |z| [[at(x, z), at(x, z + 1), at(x + 1, z)], [at(x + 1, z), at(x, z + 1), at(x + 1, z + 1)]])).collect();
        let n = points.len();
        Layer { name, index: points.iter().map(|p| [bone(p.x), 0, 0, 0]).collect(), weight: vec![[1.0, 0.0, 0.0, 0.0]; n], normals: vec![Vec3::Y; n], points, tris }
    }

    #[test]
    fn a_small_place_that_stands_through_is_covered_and_a_hem_is_not() {
        let cloth = strip("Top_Shirt_Under", 0, 30, 0.0, |_| 2);
        let one = welded(&cloth.points);
        let at = |x: usize, z: usize| x * 5 + z;
        let mut covered = vec![true; cloth.points.len()];
        // Two points in the middle, and all from 20 on.
        [at(10, 2), at(11, 2)].iter().for_each(|i| covered[*i] = false);
        (20..=30).for_each(|x| (0..5).for_each(|z| covered[at(x, z)] = false));
        close_islands(&cloth, &one, &mut covered);
        assert!(covered[at(10, 2)] && covered[at(11, 2)] && !covered[at(20, 2)] && !covered[at(30, 4)]);
    }

    #[test]
    fn only_what_lies_deep_under_other_cloth_is_left_out() {
        let all = [strip("Bottom_Work_Under", -20, 30, 0.0, |_| 2), strip("Top_Gansey", 0, 30, 0.006, |_| 2)];
        let hidden = hidden(&all);
        assert_eq!(hidden.len(), 1);
        let from = all[0].tris.iter().zip(&hidden["Bottom_Work_Under"]).filter(|t| *t.1).map(|(t, _)| t.iter().map(|i| all[0].points[*i as usize].x).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min);
        assert!((0.03..0.06).contains(&from), "left out from {from} m behind the hem on");
        assert!(hidden["Bottom_Work_Under"].iter().filter(|g| **g).count() > 150);
    }

    #[test]
    fn what_is_covered_goes_with_what_is_over_it_and_the_rest_stays() {
        // Trousers under a jersey that ends at 0: they bend at 12 cm, the jersey at 16.
        let mut all = [strip("Bottom_Work_Under", -20, 30, 0.0, |x| if x < 0.12 { 2 } else { 7 }), strip("Top_Gansey", 0, 30, 0.006, |x| if x < 0.16 { 2 } else { 7 })];
        let was = all[0].index.clone();
        let deeper = follow(&mut all);
        let pull = |x: i32, bone: u16| { let i = ((x + 20) * 5 + 2) as usize; (0..4).filter(|k| all[0].index[i][*k] == bone).map(|k| all[0].weight[i][k]).sum::<f32>() };
        assert_eq!((pull(14, 2), pull(20, 7)), (1.0, 1.0), "it goes with the jersey");
        assert!((0..70).all(|i| all[0].index[i] == was[i] && all[0].weight[i][0] == 1.0), "what one sees is as it was");
        // It lies 6 mm under the jersey already.
        assert!(deeper["Bottom_Work_Under"].iter().all(|d| d[..2] == [0.0; 2]));
        assert!(all[0].weight.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-4));
    }

    #[test]
    fn trousers_that_stood_out_through_a_hem_lie_under_it() {
        // Trousers 8 mm outside of the jersey that ends at 0.
        let mut all = [strip("Bottom_Work_Under", -20, 30, 0.0, |_| 2), strip("Top_Gansey", 0, 30, -0.008, |_| 2)];
        let deeper = follow(&mut all);
        let deep = |x: i32| deeper["Bottom_Work_Under"][((x + 20) * 5 + 2) as usize][0];
        assert!((2..30).all(|x| (deep(x) - 0.013).abs() < 1e-4), "{:?}", (0..8).map(deep).collect::<Vec<_>>());
        assert!((-20..-1).all(|x| deep(x) == 0.0), "what one sees is as it was");
    }

    #[test]
    fn a_shirt_gives_way_to_its_waistcoat_and_the_arms_do_not_heed_it() {
        // A shirt 12 mm outside of the waistcoat that ends at 0.
        let mut all = [strip("Top_Shirt_Under", -20, 30, 0.0, |_| 2), strip("Top_Waistcoat", 0, 30, -0.012, |_| 2)];
        let deeper = follow(&mut all);
        let [gives, heeded] = [0, 1].map(|k| (2..30).map(|x: i32| deeper["Top_Shirt_Under"][((x + 20) * 5 + 2) as usize][k]).collect::<Vec<_>>());
        assert!(gives.iter().all(|d| (d - 0.017).abs() < 1e-4), "{gives:?}");
        assert!(heeded.iter().all(|d| *d <= 0.0121) && heeded[5] > 0.011, "{heeded:?}");
    }
}
