//! How much of the sky each place of a face sees: less beside the nose, in the sockets, under the lip and the brim of a hat. Reckoned on the
//! finished head, whoever it was mixed from, and kept in the fourth number of its colours, which nothing else uses. `painted.wesl` takes
//! only what comes from all sides by it, never the sun or a lamp.

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

/// The switch `face_hollows`, at the start.
pub static ON: AtomicBool = AtomicBool::new(true);

/// From so many sides a head is looked at, one for far off from half as many; each side a picture of so many cells across, `HALF` metres
/// to each side of the middle.
pub const SIDES: usize = 64;
const CELLS: usize = 160;
const HALF: f32 = 0.17;
/// What lies less than this in front of a place is the place itself; so much further on it is wholly in the way.
const SKIN: f32 = 0.002;
const SOFT: f32 = 0.0025;
/// What skin and cloth throw back at each other even where no sky looks in: without it a neck in a scarf was black.
const LEAST: f32 = 0.20;

/// The corners of a mesh, three to a triangle.
fn corners(mesh: &Mesh) -> Option<Vec<[Vec3; 3]>> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let at = |i: usize| points.get(i).map(|p| Vec3::from(*p));
    let all: Vec<usize> = mesh.indices()?.iter().collect();
    all.as_chunks::<3>().0.iter().map(|t| Some([at(t[0])?, at(t[1])?, at(t[2])?])).collect()
}

/// Gives `skin` its share of the sky, with itself and all of `others` in the way.
pub fn shade<'a>(skin: &mut Mesh, others: impl Iterator<Item = &'a Mesh>, sides: usize) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let points: Option<Vec<Vec3>> = skin.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).map(|all| all.iter().map(|p| Vec3::from(*p)).collect());
    let normals: Option<Vec<Vec3>> = skin.attribute(Mesh::ATTRIBUTE_NORMAL).and_then(|p| p.as_float3()).map(|all| all.iter().map(|n| Vec3::from(*n).normalize_or(Vec3::Y)).collect());
    let (Some(points), Some(normals), Some(mut solid)) = (points, normals, corners(skin)) else { return };
    others.filter_map(corners).for_each(|more| solid.extend(more));
    // A body's skin may go down to the hands: only its head counts.
    let top = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let mid = points.iter().filter(|p| p.y > top - 2.0 * HALF).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(*p), high.max(*p)));
    let seen = sees(&points, &normals, &solid, (mid.0 + mid.1) * 0.5, sides);
    let n = points.len();
    let mut colors = match skin.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(all)) => all.clone(),
        Some(VertexAttributeValues::Float32x3(all)) => all.iter().map(|c| [c[0], c[1], c[2], 1.0]).collect(),
        Some(VertexAttributeValues::Unorm16x4(all)) => all.iter().map(|c| c.map(|v| v as f32 / 65535.0)).collect(),
        Some(VertexAttributeValues::Unorm8x4(all)) => all.iter().map(|c| c.map(|v| v as f32 / 255.0)).collect(),
        Some(_) => return,
        None => vec![[1.0; 4]; n],
    };
    colors.iter_mut().zip(seen).for_each(|(c, seen)| c[3] = seen);
    skin.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

/// For each place the share of what it faces that is open, `LEAST` to 1. Whatever is further than `HALF` from `mid` is in nobody's way and sees everything.
fn sees(points: &[Vec3], normals: &[Vec3], solid: &[[Vec3; 3]], mid: Vec3, sides: usize) -> Vec<f32> {
    let near = |p: Vec3| (p - mid).abs().max_element() < HALF;
    let solid: Vec<[Vec3; 3]> = solid.iter().filter(|t| t.iter().any(|p| near(*p))).copied().collect();
    // The skin of a whole body goes down to the hands: that is not asked about at all.
    let asked: Vec<(usize, Vec3, Vec3)> = points.iter().zip(normals).enumerate().filter(|(_, (p, _))| near(**p)).map(|(i, (p, n))| (i, *p + *n * SKIN, *n)).collect();
    let mut all = vec![(0.0_f32, 0.0_f32); asked.len()];
    let mut front = vec![f32::MIN; CELLS * CELLS];
    for side in 0..sides {
        // Evenly round, by the golden angle.
        let (y, turn) = (1.0 - (2.0 * side as f32 + 1.0) / sides as f32, side as f32 * 2.399_963);
        // The ground gives back a little, the sky overhead gives most.
        let gives = if y > -0.3 { 0.35 + 0.65 * y } else { 0.15 };
        let flat = (1.0 - y * y).sqrt();
        let d = Vec3::new(flat * turn.cos(), y, flat * turn.sin());
        let (a, b) = d.any_orthonormal_pair();
        let cell = |p: Vec3| Vec3::new(((p - mid).dot(a) + HALF) / (2.0 * HALF) * CELLS as f32, ((p - mid).dot(b) + HALF) / (2.0 * HALF) * CELLS as f32, (p - mid).dot(d));
        front.fill(f32::MIN);
        for t in &solid {
            draw(&mut front, t.map(cell));
        }
        for ((_, p, n), (open, whole)) in asked.iter().zip(&mut all) {
            let faces = n.dot(d) * gives;
            if faces <= 0.0 {
                continue;
            }
            *whole += faces;
            let at = cell(*p);
            let over = match place(at) {
                Some(i) => front[i] - at.z - SKIN,
                None => f32::MIN,
            };
            *open += faces * (1.0 - over / SOFT).clamp(0.0, 1.0);
        }
    }
    let mut shares = vec![1.0; points.len()];
    for ((i, ..), (open, whole)) in asked.iter().zip(all) {
        if whole > 1e-5 {
            // Hardly more where much is open, and never less than `LEAST` where nothing is.
            shares[*i] = ((open / whole).hypot(LEAST) / 1.0_f32.hypot(LEAST)).clamp(LEAST * 0.9, 1.0);
        }
    }
    shares
}

fn place(at: Vec3) -> Option<usize> {
    let most = CELLS as f32;
    ((0.0..most).contains(&at.x) && (0.0..most).contains(&at.y)).then(|| at.y as usize * CELLS + at.x as usize)
}

/// One triangle into the picture of what lies in front: every cell whose middle it covers, and those of its corners, for most are smaller than a cell.
fn draw(front: &mut [f32], t: [Vec3; 3]) {
    for p in t {
        if let Some(i) = place(p) {
            front[i] = front[i].max(p.z);
        }
    }
    let [a, b, c] = t;
    let whole = (b - a).truncate().perp_dot((c - a).truncate());
    if whole.abs() < 1e-6 {
        return;
    }
    let most = (CELLS - 1) as f32;
    let (low, high) = (a.min(b).min(c), a.max(b).max(c));
    let (from, to) = ((low - 0.5).ceil().max(Vec3::ZERO), (high - 0.5).floor().min(Vec3::splat(most)));
    for y in from.y as i32..=to.y as i32 {
        for x in from.x as i32..=to.x as i32 {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let v = (p - a.truncate()).perp_dot((c - a).truncate()) / whole;
            let w = (b - a).truncate().perp_dot(p - a.truncate()) / whole;
            if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                let i = y as usize * CELLS + x as usize;
                front[i] = front[i].max(a.z + (b.z - a.z) * v + (c.z - a.z) * w);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball alone sees everything; under a wide board its top sees next to nothing, and its foot as much as before.
    #[test]
    fn what_lies_over_it_takes_the_sky() {
        let share = |others: &[Mesh]| {
            let mut ball = Mesh::from(Sphere::new(0.08));
            shade(&mut ball, others.iter(), SIDES);
            let points: Vec<[f32; 3]> = ball.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
            let Some(VertexAttributeValues::Float32x4(colors)) = ball.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!("no colours") };
            let at = |y: f32| points.iter().zip(colors).min_by(|a, b| (a.0[1] - y).abs().total_cmp(&(b.0[1] - y).abs())).unwrap().1[3];
            assert!(colors.iter().all(|c| c[..3] == [1.0; 3] && (LEAST * 0.9..=1.0).contains(&c[3])));
            [at(0.08), at(-0.08)]
        };
        let alone = share(&[]);
        assert!(alone.iter().all(|s| *s > 0.93), "{alone:?}");
        let under = share(&[Mesh::from(Cuboid::new(0.33, 0.01, 0.33)).translated_by(Vec3::Y * 0.10)]);
        assert!(under[0] < 0.32 && under[1] > 0.93, "{under:?}");
    }

    /// Without corners or places nothing happens, and nothing stops.
    #[test]
    fn an_empty_mesh_stays_empty() {
        let mut none = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default());
        shade(&mut none, std::iter::empty(), SIDES);
        assert!(none.attribute(Mesh::ATTRIBUTE_COLOR).is_none());
    }
}
