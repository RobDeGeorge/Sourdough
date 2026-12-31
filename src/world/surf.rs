//! Waves that come in from the open sea. How long a wave takes to reach each
//! place is worked out once, when an area is built: water carries a wave slower
//! the shallower it is, so they bend round the headland and turn to face the
//! beach. In the shallows they stand up, break and run up the sand.
//!
//! `wave` here and in ocean.wesl are the same sum, so what floats rides what is
//! drawn. See reference/shore/04.jpg.

use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// Seconds between waves. It must go into 3600, where shader time starts again.
const PERIOD: f32 = 7.5;
/// Metres from the still sea to a crest, far out.
const SIZE: f32 = 0.32;
/// Deeper than this it all goes at one speed.
const DEEP: f32 = 8.0;
/// A wave stands no taller than this share of the depth before it falls over.
const BREAKS: f32 = 0.62;

/// What a wave meets at one place.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// Metres of water at the middle of the tide; below zero is land.
    pub deep: f32,
    /// Seconds a wave needs to get here.
    pub late: f32,
    /// How much of the open sea gets here, 0 to 1.
    pub open: f32,
    /// Which way the waves go here; longer where they are slow.
    pub toward: Vec2,
}

/// How much of the open sea gets to each place round land in tiles, from `calm`
/// in blender/bake_tiles.py: percent, in squares about the middle of the land.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct Calm {
    step: f32,
    open: Vec<u8>,
}

impl Calm {
    fn open(&self, p: Vec2) -> f32 {
        let side = (self.open.len() as f32).sqrt().round() as usize;
        if side < 2 {
            return 1.0;
        }
        // Its rows go the other way than z.
        let at = Vec2::new(p.x, -p.y) / self.step + (side - 1) as f32 * 0.5;
        if at.min_element() < 0.0 || at.max_element() >= (side - 1) as f32 {
            return 1.0;
        }
        let (low, f) = (at.floor(), at.fract());
        let v = |i: usize, j: usize| self.open[(low.y as usize + j) * side + low.x as usize + i] as f32 * 0.01;
        v(0, 0).lerp(v(1, 0), f.x).lerp(v(0, 1).lerp(v(1, 1), f.x), f.y)
    }
}

/// The sea near the shore, in squares.
#[derive(Resource, Default)]
pub struct Surf {
    step: f32,
    corner: Vec2,
    size: UVec2,
    spots: Vec<Option<Spot>>,
    pub calm: Calm,
}

fn speed(deep: f32) -> f32 {
    (9.8 * deep.clamp(0.06, DEEP)).sqrt()
}

/// Crests are never ruled with a ruler. `bent` in ocean.wesl is the same sum, with the way in added.
fn bent(p: Vec2) -> f32 {
    0.55 * (p.x * 0.11 + p.y * 0.07 + 1.0).sin() + 0.35 * (p.x * 0.23 - p.y * 0.05).sin()
}

/// Straight in from the west, over deep water.
fn afar(p: Vec2, deep: f32) -> Spot {
    let c = speed(DEEP);
    Spot { deep, late: (p.y + 60.0) / c + bent(p), open: 1.0, toward: Vec2::new(0.0, 1.0 / c) }
}

fn depth(color: f32) -> f32 {
    color * 9.0 - 1.0
}

/// Which water it is: what was surveyed, far from it, or land in tiles that begins where that ends.
#[derive(Clone, Copy, PartialEq)]
pub enum Water {
    Near,
    Far,
    Beside,
}

/// How far waves carry on as they were beyond the edge of what was surveyed.
const CARRY: f32 = 30.0;

impl Surf {
    /// As at the nearest place that was surveyed, and less so further off, or the
    /// sea would stand at two heights along the edge and you would see through.
    fn beside(&self, p: Vec2, deep: f32) -> Spot {
        let far = Spot { open: self.calm.open(p), ..afar(p, deep) };
        if self.spots.is_empty() {
            return far;
        }
        let last = (self.size - 1).as_vec2();
        let on = ((p - self.corner) / self.step).clamp(Vec2::ZERO, last).round();
        let q = self.corner + on * self.step;
        let Some(edge) = self.spots[(on.y * self.size.x as f32 + on.x) as usize] else { return far };
        let t = (1.0 - p.distance(q) / CARRY).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        Spot {
            deep,
            late: far.late + (edge.late - afar(q, edge.deep).late) * t,
            open: far.open.lerp(edge.open, t),
            toward: far.toward.lerp(edge.toward, t),
        }
    }

    /// From a mesh whose corners lie on a square grid and know their depth.
    pub fn survey(mesh: &Mesh) -> Option<Self> {
        let (points, colors) = sea_of(mesh)?;
        let step = 2.0 * points.iter().take(400).zip(points.iter().skip(1)).map(|(a, b)| (*a - *b).length()).filter(|d| *d > 0.01).fold(f32::MAX, f32::min).min(4.0);
        let step = (step * 2.0).round() / 4.0;
        let low = points.iter().fold(Vec2::MAX, |a, p| a.min(*p));
        let high = points.iter().fold(Vec2::MIN, |a, p| a.max(*p));
        let size = ((high - low) / step).round().as_uvec2() + 1;
        if size.x < 3 || size.y < 3 || size.x * size.y > 400_000 {
            return None;
        }
        let mut deep = vec![None; (size.x * size.y) as usize];
        for (p, c) in points.iter().zip(&colors) {
            let at = ((*p - low) / step).round().as_uvec2();
            deep[(at.y * size.x + at.x) as usize] = Some(depth(*c));
        }
        let mut surf = Self { step, corner: low, size, ..default() };
        surf.spots = surf.travel(&deep);
        Some(surf)
    }

    fn place(&self, i: usize) -> Vec2 {
        self.corner + Vec2::new((i as u32 % self.size.x) as f32, (i as u32 / self.size.x) as f32) * self.step
    }

    /// When the wave that is far out now gets to each square: sweep over them
    /// from every corner until nothing arrives any sooner.
    fn travel(&self, deep: &[Option<f32>]) -> Vec<Option<Spot>> {
        let (w, h) = (self.size.x as usize, self.size.y as usize);
        let mut late = vec![f32::INFINITY; w * h];
        for i in 0..w * h {
            let (x, y) = (i % w, i / w);
            if (x == 0 || y == 0 || x == w - 1) && deep[i].is_some_and(|d| d > 3.0) {
                late[i] = (self.place(i).y + 60.0) / speed(DEEP);
            }
        }
        let set: Vec<bool> = late.iter().map(|v| v.is_finite()).collect();
        for _ in 0..16 {
            let mut sooner = false;
            for corner in 0..4 {
                for a in 0..h {
                    let y = if corner & 1 == 0 { a } else { h - 1 - a };
                    for b in 0..w {
                        let x = if corner & 2 == 0 { b } else { w - 1 - b };
                        let i = y * w + x;
                        let Some(d) = deep[i].filter(|_| !set[i]) else { continue };
                        let near = |ok: bool, j: usize| if ok { late[j] } else { f32::INFINITY };
                        let u = near(x > 0, i.wrapping_sub(1)).min(near(x + 1 < w, (i + 1).min(w * h - 1)));
                        let v = near(y > 0, i.wrapping_sub(w).min(w * h - 1)).min(near(y + 1 < h, (i + w).min(w * h - 1)));
                        let takes = self.step / speed(d);
                        let when = if (u - v).abs() >= takes || !u.is_finite() || !v.is_finite() {
                            u.min(v) + takes
                        } else {
                            (u + v + (2.0 * takes * takes - (u - v) * (u - v)).sqrt()) * 0.5
                        };
                        if when < late[i] - 1e-4 {
                            late[i] = when;
                            sooner = true;
                        }
                    }
                }
            }
            if !sooner {
                break;
            }
        }
        // Waves from two sides meet in a crease: smooth it out.
        for _ in 0..3 {
            let was = late.clone();
            for i in 0..w * h {
                let (x, y) = (i % w, i / w);
                if !was[i].is_finite() || x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                    continue;
                }
                let round = [i - 1, i + 1, i - w, i + w].map(|j| if was[j].is_finite() { was[j] } else { was[i] });
                late[i] = was[i] * 0.4 + round.iter().sum::<f32>() * 0.15;
            }
        }
        for i in 0..w * h {
            late[i] += bent(self.place(i));
        }
        (0..w * h)
            .map(|i| {
                let deep = deep[i]?;
                if !late[i].is_finite() {
                    return Some(Spot { open: 0.0, ..afar(self.place(i), deep) });
                }
                let (x, y) = (i % w, i / w);
                let slope = |back: Option<usize>, on: Option<usize>| {
                    let at = |j: Option<usize>| j.filter(|j| late[*j].is_finite()).unwrap_or(i);
                    let (a, b) = (at(back), at(on));
                    let far = (a != i) as u8 + (b != i) as u8;
                    if far == 0 { 0.0 } else { (late[b] - late[a]) / (self.step * far as f32) }
                };
                let toward = Vec2::new(
                    slope((x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1)),
                    slope((y > 0).then(|| i.wrapping_sub(w)), (y + 1 < h).then_some(i + w)),
                );
                let k = ((toward.normalize_or_zero().y + 0.3) / 0.9).clamp(0.0, 1.0);
                Some(Spot { deep, late: late[i], open: 0.25 + 0.75 * k * k * (3.0 - 2.0 * k), toward })
            })
            .collect()
    }

    /// `None` over dry land and beyond the edge.
    pub fn spot(&self, p: Vec2) -> Option<Spot> {
        if self.spots.is_empty() {
            return None;
        }
        let at = (p - self.corner) / self.step;
        let low = at.floor();
        if low.min_element() < 0.0 || low.x as u32 + 1 >= self.size.x || low.y as u32 + 1 >= self.size.y {
            return None;
        }
        let f = at - low;
        let i = (low.y as u32 * self.size.x + low.x as u32) as usize;
        let w = self.size.x as usize;
        let (a, b, c, d) = (self.spots[i]?, self.spots[i + 1]?, self.spots[i + w]?, self.spots[i + w + 1]?);
        let mix = |v: fn(&Spot) -> f32| v(&a).lerp(v(&b), f.x).lerp(v(&c).lerp(v(&d), f.x), f.y);
        Some(Spot { deep: mix(|s| s.deep), late: mix(|s| s.late), open: mix(|s| s.open), toward: a.toward })
    }

    /// How far the waves lift the water above its own level.
    pub fn lift(&self, p: Vec2, tide: f32, t: f32) -> f32 {
        // Beyond the edge it is the open sea. Over land there is no water at all.
        let inside = !self.spots.is_empty() && p.cmpge(self.corner).all() && p.cmplt(self.corner + self.size.as_vec2() * self.step).all();
        match self.spot(p) {
            Some(s) => wave(p, s.deep + tide, s.late, s.open, t),
            None if inside => 0.0,
            None => {
                let s = afar(p, DEEP);
                wave(p, s.deep, s.late, self.calm.open(p), t)
            }
        }
    }

    /// The next crest at a place on the shore: in how many seconds, and how big it is, 1 on an open shore.
    pub fn next(&self, p: Vec2, t: f32) -> (f32, f32) {
        let s = self.spot(p).filter(|s| s.late.is_finite()).unwrap_or(Spot { open: self.calm.open(p), ..afar(p, DEEP) });
        let beat = (t - s.late) / PERIOD;
        let n = beat.floor() + 1.0;
        ((n - beat) * PERIOD, size(p, n) * s.open)
    }

    /// Give a piece of sea what the shader needs, and near the shore, where
    /// waves are steep, four faces for one.
    pub fn teach(&self, mesh: &mut Mesh, which: Water, middle: Vec2) {
        let near = which == Water::Near;
        let Some((mut points, colors)) = sea_of(mesh) else { return };
        // Where in the world, or the waves would begin anew in every piece of sea.
        points.iter_mut().for_each(|p| *p += middle);
        let mut all: Vec<[f32; 5]> = points
            .iter()
            .zip(&colors)
            .map(|(p, c)| {
                let on_grid = ((*p - self.corner) / self.step.max(0.01)).round();
                let known = near.then(|| self.spots.get((on_grid.y * self.size.x as f32 + on_grid.x) as usize).copied().flatten()).flatten();
                let s = known.unwrap_or_else(|| if which == Water::Beside { self.beside(*p, depth(*c)) } else { afar(*p, depth(*c)) });
                [s.late, s.open, s.toward.x, s.toward.y, depth(*c)]
            })
            .collect();
        if near {
            split(mesh, &mut all);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, all.iter().map(|a| [a[0], a[1]]).collect::<Vec<_>>());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, all.iter().map(|a| [a[2], a[3]]).collect::<Vec<_>>());
    }
}

fn sea_of(mesh: &Mesh) -> Option<(Vec<Vec2>, Vec<f32>)> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter().map(|p| Vec2::new(p[0], p[2])).collect();
    let red = match mesh.attribute(Mesh::ATTRIBUTE_COLOR)? {
        VertexAttributeValues::Float32x4(c) => c.iter().map(|c| c[0]).collect(),
        VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| c[0] as f32 / 255.0).collect(),
        VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| c[0] as f32 / 65535.0).collect(),
        _ => return None,
    };
    Some((points, red))
}

/// Halve every edge that lies in the surf. Faces with one or two halved edges
/// are cut to fit, so no gap opens where fine water meets coarse.
fn split(mesh: &mut Mesh, all: &mut Vec<[f32; 5]>) {
    let Some(old) = mesh.indices().map(|i| i.iter().map(|k| k as u32).collect::<Vec<_>>()) else { return };
    let surf = |a: &[f32; 5]| a[4] > -0.6 && a[4] < 2.4;
    let mut halves: HashMap<(u32, u32), u32> = default();
    let mut pairs = vec![];
    let count = all.len() as u32;
    let mut faces = Vec::with_capacity(old.len() * 3);
    for f in old.chunks_exact(3) {
        let mut half = |a: u32, b: u32| {
            (surf(&all[a as usize]) && surf(&all[b as usize])).then(|| {
                *halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    pairs.push((a as usize, b as usize));
                    count + pairs.len() as u32 - 1
                })
            })
        };
        let (a, b, c) = (f[0], f[1], f[2]);
        match (half(a, b), half(b, c), half(c, a)) {
            (Some(x), Some(y), Some(z)) => faces.extend([a, x, z, x, b, y, z, y, c, x, y, z]),
            (Some(x), Some(y), None) => faces.extend([x, b, y, a, x, y, a, y, c]),
            (None, Some(y), Some(z)) => faces.extend([y, c, z, b, y, z, a, b, z]),
            (Some(x), None, Some(z)) => faces.extend([a, x, z, x, b, z, b, c, z]),
            (Some(x), None, None) => faces.extend([a, x, c, x, b, c]),
            (None, Some(y), None) => faces.extend([b, y, a, y, c, a]),
            (None, None, Some(z)) => faces.extend([c, z, b, z, a, b]),
            (None, None, None) => faces.extend([a, b, c]),
        }
    }
    for (_, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x3(v) => v.extend(pairs.iter().map(|(a, b)| Vec3::from(v[*a]).lerp(v[*b].into(), 0.5).to_array()).collect::<Vec<_>>()),
            VertexAttributeValues::Float32x4(v) => v.extend(pairs.iter().map(|(a, b)| Vec4::from(v[*a]).lerp(v[*b].into(), 0.5).to_array()).collect::<Vec<_>>()),
            VertexAttributeValues::Unorm8x4(v) => v.extend(pairs.iter().map(|(a, b)| std::array::from_fn(|k| ((v[*a][k] as u16 + v[*b][k] as u16) / 2) as u8)).collect::<Vec<_>>()),
            VertexAttributeValues::Unorm16x4(v) => v.extend(pairs.iter().map(|(a, b)| std::array::from_fn(|k| ((v[*a][k] as u32 + v[*b][k] as u32) / 2) as u16)).collect::<Vec<_>>()),
            other => warn!("the sea has a kind of number nobody expected: {} of them", other.len()),
        }
    }
    all.extend(pairs.iter().map(|(a, b)| std::array::from_fn(|k| (all[*a][k] + all[*b][k]) * 0.5)).collect::<Vec<_>>());
    mesh.insert_indices(Indices::U32(faces));
}

/// How big the wave of that number is at a place.
fn size(p: Vec2, n: f32) -> f32 {
    (0.80 + 0.14 * (n * 1.7).sin() + 0.12 * (n * 4.1 + 1.0).sin()) * (0.86 + 0.14 * (p.x * 0.23 + n * 2.1).sin() * (p.y * 0.19 - n * 1.3).sin())
}

/// The twin of `wave` in ocean.wesl. It leaves out the thin sheet on the sand,
/// which floats nothing.
fn wave(p: Vec2, deep: f32, late: f32, open: f32, t: f32) -> f32 {
    let beat = (t - late) / PERIOD;
    let n = (beat + 0.5).floor();
    let u = (beat - n) * PERIOD;
    let size = size(p, n) * open;
    let want = SIZE * size * (DEEP / deep.clamp(0.4, DEEP)).powf(0.25);
    let strain = want / (BREAKS * deep.max(0.0)).max(0.001);
    let tall = want / (1.0 + strain.powi(4)).powf(0.25);
    let k = ((strain - 0.45) / 0.55).clamp(0.0, 1.0);
    let steep = k * k * (3.0 - 2.0 * k);
    let q = if u < 0.0 { -u / 1.5f32.lerp(0.30, steep) } else { u / 1.5f32.lerp(1.15, steep) };
    let hump = 1.0 / q.cosh().powi(2);
    tall * (hump - 0.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A beach a metre deep every five metres out, the sea to the west.
    fn beach() -> Surf {
        let size = UVec2::new(41, 121);
        let mut surf = Surf { step: 0.5, corner: Vec2::new(-10.0, -60.0), size, ..default() };
        let deep: Vec<_> = (0..size.x * size.y).map(|i| Some((-surf.place(i as usize).y / 5.0).clamp(-1.0, 8.0))).collect();
        surf.spots = surf.travel(&deep);
        surf
    }

    #[test]
    fn waves_slow_down_and_come_in() {
        let surf = beach();
        let late = |z: f32| surf.spot(Vec2::new(0.1, z)).unwrap().late;
        assert!(late(-30.0) < late(-10.0) && late(-10.0) < late(-2.0));
        assert!(late(-2.0) - late(-4.0) > late(-28.0) - late(-30.0));
    }

    #[test]
    fn they_stand_up_and_then_fall_over() {
        let surf = beach();
        let top = |z: f32| (0..750).map(|i| surf.lift(Vec2::new(0.1, z), 0.0, 100.0 + i as f32 * 0.1)).fold(0.0, f32::max);
        let (out, breaking, edge) = (top(-38.0), top(-4.5), top(-0.6));
        assert!(breaking > out * 1.25, "{out} {breaking}");
        assert!(edge < breaking * 0.4, "{breaking} {edge}");
    }

    /// What is heard breaks when what is seen does.
    #[test]
    fn the_next_crest_is_where_the_water_stands_highest() {
        let surf = beach();
        let (p, t) = (Vec2::new(0.1, -4.0), 100.0);
        let (due, size) = surf.next(p, t);
        let highest = (0..750).map(|i| i as f32 * 0.01).max_by(|a, b| surf.lift(p, 0.0, t + a).total_cmp(&surf.lift(p, 0.0, t + b))).unwrap();
        assert!((due - highest).abs() < 0.05 && (0.4..1.2).contains(&size), "{due} {highest} {size}");
    }

    #[test]
    fn a_lagoon_lies_still() {
        let calm = Calm { step: 8.0, open: vec![100, 100, 100, 100, 0, 100, 50, 50, 50] };
        assert_eq!(calm.open(Vec2::ZERO), 0.0);
        assert!((calm.open(Vec2::new(0.0, -7.99)) - 0.5).abs() < 0.01, "west is the last row");
        assert!((calm.open(Vec2::new(0.0, 7.99)) - 1.0).abs() < 0.01);
        assert_eq!(calm.open(Vec2::new(500.0, 0.0)), 1.0);
        assert_eq!(Calm::default().open(Vec2::ZERO), 1.0);
    }

    #[test]
    fn the_sea_beside_goes_on_where_the_surveyed_one_ends() {
        let surf = beach();
        // Along the edge both say the same; well beyond it the open sea is as anywhere.
        for z in [-40.0, -12.0, -3.0] {
            let q = Vec2::new(10.0, z);
            let (edge, there) = (surf.spots[surf.size.x as usize * ((z + 60.0) * 2.0) as usize + 40].unwrap(), surf.beside(q, -z / 5.0));
            assert!((edge.late - there.late).abs() < 0.01 && (edge.open - there.open).abs() < 0.01 && edge.toward.distance(there.toward) < 0.01);
            let (far, open) = (surf.beside(q + Vec2::X * 31.0, 5.0), afar(q + Vec2::X * 31.0, 5.0));
            assert_eq!((far.late, far.open), (open.late, open.open));
        }
    }
}
