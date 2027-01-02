//! What holds the things on the body (the owner's note 171): belt, back strap and the rifle's sling. Each is pulled tight round
//! whatever cloth is outermost: the cloth is cut along the strap, and the strap is the shortest way round that cut. So it lies on everybody,
//! whatever they wear, and as it has the cloth's own weights it bends with it. Worked out beside the game, when somebody is dressed.

use bevy::prelude::*;

use super::gait::{ARMS, CHEST, HIPS, Places};

/// A piece of clothing as it is worn.
pub struct Cloth<'a> {
    pub points: &'a [[f32; 3]],
    pub corners: &'a [u32],
    pub index: &'a [[u16; 4]],
    pub weight: &'a [[f32; 4]],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Belt,
    /// From the right shoulder to the left hip: sword, axe and hammer hang on it.
    Back,
    /// From the left shoulder to the right hip, the rifle's own.
    Sling,
}

pub const KINDS: [Kind; 3] = [Kind::Belt, Kind::Back, Kind::Sling];

/// How wide, how thick, and how far over the cloth, in metres. The belt goes over the two others.
fn made(kind: Kind) -> [f32; 3] {
    match kind {
        Kind::Belt => [0.038, 0.004, 0.006],
        Kind::Back => [0.034, 0.0035, 0.002],
        Kind::Sling => [0.024, 0.003, 0.002],
    }
}

/// The plane it lies in: a point of it, its normal, and which way along its width is up or to the left.
fn lies(kind: Kind, rest: &Places) -> (Vec3, Vec3) {
    let [left, right] = [0, 1].map(|side| rest[ARMS[side][1]]);
    let hip = rest[HIPS];
    let slant = |shoulder: Vec3| {
        // Beside the neck, over the middle of the shoulder; and down where the belt is, at the other side.
        let high = Vec3::new(shoulder.x * 0.62, shoulder.y + 0.07, rest[CHEST].z);
        let low = Vec3::new(-shoulder.x * 0.92, hip.y + 0.07, rest[CHEST].z);
        (high, (high - low).cross(Vec3::Z).normalize())
    };
    match kind {
        Kind::Belt => (hip + Vec3::Y * 0.055, Vec3::Y),
        Kind::Back => slant(right),
        Kind::Sling => slant(left),
    }
}

#[derive(Clone, Copy, Debug)]
struct Cut {
    at: Vec3,
    index: [u16; 4],
    weight: [f32; 4],
}

/// Where the plane goes through the cloth. Sleeves do not count: no strap goes round an arm.
fn cut(cloths: &[Cloth], at: Vec3, normal: Vec3) -> Vec<Cut> {
    let mut all = vec![];
    for cloth in cloths {
        let off = |i: u32| (Vec3::from(cloth.points[i as usize]) - at).dot(normal);
        let sleeve = |i: u32| {
            let (bones, much) = (cloth.index[i as usize], cloth.weight[i as usize]);
            (0..4).filter(|k| ARMS.iter().any(|arm| arm[1..].contains(&(bones[*k] as usize)))).map(|k| much[k]).sum::<f32>() > 0.5
        };
        for t in cloth.corners.as_chunks::<3>().0 {
            if t.iter().all(|i| off(*i) > 0.0) || t.iter().all(|i| off(*i) <= 0.0) || t.iter().any(|i| sleeve(*i)) {
                continue;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (da, db) = (off(a), off(b));
                if (da > 0.0) == (db > 0.0) {
                    continue;
                }
                let k = da / (da - db);
                let near = if k < 0.5 { a } else { b } as usize;
                all.push(Cut { at: Vec3::from(cloth.points[a as usize]).lerp(Vec3::from(cloth.points[b as usize]), k), index: cloth.index[near], weight: cloth.weight[near] });
            }
        }
    }
    all
}

/// The shortest way round points in a plane, against the clock.
fn round(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let half = |points: &mut dyn Iterator<Item = &Vec2>| {
        let mut out: Vec<Vec2> = vec![];
        for p in points {
            while out.len() > 1 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(*p - out[out.len() - 1]) <= 0.0 {
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
        out
    };
    let mut all = half(&mut points.iter());
    all.extend(half(&mut points.iter().rev()));
    all
}

/// Where a line from `from` along `way` leaves the loop.
fn leaves(hull: &[Vec2], from: Vec2, way: Vec2) -> Option<Vec2> {
    (0..hull.len()).find_map(|i| {
        let (a, b) = (hull[i] - from, hull[(i + 1) % hull.len()] - from);
        let along = b - a;
        let turned = way.perp_dot(along);
        if turned.abs() < 1e-9 {
            return None;
        }
        let (far, share) = (a.perp_dot(along) / turned, a.perp_dot(way) / turned);
        (far > 0.0 && (-1e-4..=1.0 + 1e-4).contains(&share)).then(|| from + way * far)
    })
}

/// So many places round the loop, each as far from the last one.
fn even(hull: &[Vec2], many: usize) -> Vec<Vec2> {
    let side = |i: usize| (hull[i], hull[(i + 1) % hull.len()]);
    let whole: f32 = (0..hull.len()).map(|i| side(i).0.distance(side(i).1)).sum();
    let (mut i, mut gone) = (0, 0.0);
    (0..many)
        .map(|n| {
            let to = whole * n as f32 / many as f32;
            while i + 1 < hull.len() && gone + side(i).0.distance(side(i).1) < to {
                gone += side(i).0.distance(side(i).1);
                i += 1;
            }
            let (a, b) = side(i);
            a.lerp(b, ((to - gone) / a.distance(b).max(1e-9)).clamp(0.0, 1.0))
        })
        .collect()
}

/// So many pieces a strap has on its way round.
pub const PIECES: usize = 72;
/// Across its width it lies on the cloth at so many lines.
const LINES: usize = 3;

/// The strap as a mesh of its own.
#[derive(Default, Clone)]
pub struct Made {
    pub points: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Metres along it and across it.
    pub places: Vec<[f32; 2]>,
    pub index: Vec<[u16; 4]>,
    pub weight: Vec<[f32; 4]>,
    pub corners: Vec<u32>,
}

/// None: there is no cloth it could lie on.
pub fn strap(kind: Kind, cloths: &[Cloth], rest: &Places) -> Option<Made> {
    let [wide, thick, over] = made(kind);
    let (at, normal) = lies(kind, rest);
    let (u, v) = (normal.cross(Vec3::Z).normalize(), normal.cross(normal.cross(Vec3::Z)).normalize());
    let flat = |p: Vec3| Vec2::new((p - at).dot(u), (p - at).dot(v));
    let lines: Vec<(f32, Vec<Cut>, Vec<Vec2>)> = (0..LINES)
        .map(|l| {
            let aside = wide * (l as f32 / (LINES - 1) as f32 - 0.5);
            let cuts = cut(cloths, at + normal * aside, normal);
            let hull = round(cuts.iter().map(|c| flat(c.at)).collect());
            (aside, cuts, hull)
        })
        .collect();
    if lines.iter().any(|l| l.2.len() < 3) {
        return None;
    }
    // All lines are asked from one middle, so that what lies side by side belongs together.
    let hull = &lines[LINES / 2].2;
    let middle = hull.iter().sum::<Vec2>() / hull.len() as f32;
    let mut out = Made::default();
    // Each place: out of the cloth at the edges, over it between them. Edges are there twice, for their two sides' light.
    let mut long = 0.0;
    let mut before: Option<Vec3> = None;
    let ways = even(hull, PIECES);
    for i in 0..=PIECES {
        let way = (ways[i % PIECES] - middle).normalize_or(Vec2::X);
        let mut row = vec![];
        for (aside, cuts, hull) in &lines {
            let on = leaves(hull, middle, way)?;
            let place = at + u * on.x + v * on.y + normal * *aside;
            let by = cuts.iter().min_by(|a, b| a.at.distance_squared(place).total_cmp(&b.at.distance_squared(place)))?;
            row.push((place, *by));
        }
        let ahead = leaves(hull, middle, Vec2::from_angle(0.06).rotate(way))? - leaves(hull, middle, Vec2::from_angle(-0.06).rotate(way))?;
        let away = -ahead.perp().normalize_or(-way);
        let away = (u * away.x + v * away.y).normalize();
        long += before.map_or(0.0, |b| b.distance(row[LINES / 2].0));
        before = Some(row[LINES / 2].0);
        let (first, last) = (row[0], row[LINES - 1]);
        let mut put = |(p, by): (Vec3, Cut), high: f32, normal: Vec3, across: f32| {
            out.points.push((p + away * high).to_array());
            out.normals.push(normal.to_array());
            out.places.push([long, across]);
            out.index.push(by.index);
            out.weight.push(by.weight);
        };
        put(first, 0.0, -normal, -thick);
        put(first, over + thick, -normal, 0.0);
        for (l, on) in row.iter().enumerate() {
            put(*on, over + thick, away, wide * l as f32 / (LINES - 1) as f32);
        }
        put(last, over + thick, normal, wide);
        put(last, 0.0, normal, wide + thick);
    }
    let many = (LINES + 4) as u32;
    for i in 0..PIECES as u32 {
        for k in (0..many - 1).filter(|k| *k != 1 && *k != many - 3) {
            let (a, b) = (i * many + k, (i + 1) * many + k);
            out.corners.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    // Which way round they are is seen from the normals.
    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(out.points[out.corners[6 + k] as usize]));
    if (b - a).cross(c - a).dot(Vec3::from(out.normals[out.corners[6] as usize])) < 0.0 {
        out.corners.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trunk like a barrel, waisted, as far as the shoulders.
    fn barrel(wide: f32) -> (Vec<[f32; 3]>, Vec<u32>) {
        let (round, high) = (48, 40);
        let mut points = vec![];
        for h in 0..=high {
            let y = 0.55 + 0.92 * h as f32 / high as f32;
            let top = ((1.47 - y) / 0.12).clamp(0.0, 1.0).sqrt();
            let waist = 1.0 - 0.18 * (-((y - 1.1) / 0.08).powi(2)).exp();
            for i in 0..round {
                let (s, c) = (std::f32::consts::TAU * i as f32 / round as f32).sin_cos();
                points.push([c * wide * waist * top, y, s * 0.12 * waist * top]);
            }
        }
        let mut corners = vec![];
        for h in 0..high {
            for i in 0..round {
                let (a, b) = (h * round + i, h * round + (i + 1) % round);
                corners.extend([a, a + round, b, b, a + round, b + round].map(|i| i as u32));
            }
        }
        (points, corners)
    }

    #[test]
    fn a_strap_lies_tight_on_any_trunk() {
        let (rest, _) = crate::world::gait::tests::made();
        for wide in [0.16f32, 0.20, 0.25] {
            let (points, corners) = barrel(wide);
            let (index, weight) = (vec![[CHEST as u16, 0, 0, 0]; points.len()], vec![[1.0, 0.0, 0.0, 0.0]; points.len()]);
            let cloth = [Cloth { points: &points, corners: &corners, index: &index, weight: &weight }];
            for kind in KINDS {
                let made = strap(kind, &cloth, &rest).unwrap_or_else(|| panic!("{kind:?} on {wide}"));
                assert_eq!(made.points.len(), (PIECES + 1) * (LINES + 4));
                assert!(made.points.iter().flatten().chain(made.normals.iter().flatten()).all(|n| n.is_finite()));
                // It is closed, and nowhere torn.
                let many = LINES + 4;
                let at = |i: usize, k: usize| Vec3::from(made.points[i * many + k]);
                assert!(at(0, 3).distance(at(PIECES, 3)) < 1e-5);
                assert!((0..PIECES).all(|i| at(i, 3).distance(at(i + 1, 3)) < 0.06), "{kind:?} on {wide}");
                // All of it that is seen looks out, and none of it lies in the trunk.
                let middle = made.points.iter().map(|p| Vec3::from(*p)).sum::<Vec3>() / made.points.len() as f32;
                for t in made.corners.as_chunks::<3>().0 {
                    let [a, b, c] = t.map(|i| Vec3::from(made.points[i as usize]));
                    let n = (b - a).cross(c - a);
                    assert!(n.length() < 1e-9 || n.dot(Vec3::from(made.normals[t[0] as usize])) > 0.0, "{kind:?} on {wide}: a face looks the wrong way");
                }
                for i in 0..PIECES {
                    assert!((at(i, 3) - middle).dot(Vec3::from(made.normals[i * many + 3])) > 0.0);
                    let p = at(i, 3);
                    let y = p.y;
                    let top = ((1.47 - y) / 0.12).clamp(0.0, 1.0).sqrt();
                    let waist = 1.0 - 0.18 * (-((y - 1.1) / 0.08).powi(2)).exp();
                    let inside = (p.x / (wide * waist * top)).powi(2) + (p.z / (0.12 * waist * top)).powi(2);
                    assert!(y > 1.46 || inside > 0.99, "{kind:?} on {wide}: {p} is in the trunk");
                }
            }
        }
    }

    #[test]
    fn the_shortest_way_round_leaves_out_what_is_within() {
        let hull = round(vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y, Vec2::splat(0.5), Vec2::new(0.5, 0.0)]);
        assert_eq!(hull.len(), 4, "{hull:?}");
        let out = leaves(&hull, Vec2::splat(0.5), Vec2::X).unwrap();
        assert!(out.distance(Vec2::new(1.0, 0.5)) < 1e-6);
    }
}
