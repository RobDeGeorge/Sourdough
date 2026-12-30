//! Heather in drifts round the thorn trees, as in `reference/heather` and at the foot of
//! the tree in `reference/hawthorn/02.jpg`.
//!
//! A bush sprawls, runs out flat at its foot and has no round outline of its own. Within is a
//! dark core; what one sees are sprigs in tufts, each one triangle: green at the foot, mauve above,
//! some stray, some dead wood. In a drift they run into each other, knee-high in the middle and
//! ankle-high at its torn edge, with gaps, and one in four flowers less.
//!
//! `scripts/look/heather.py` is the same bush without the game: change both.

use std::f32::consts::TAU;

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::edges::Shaped;
use super::hawthorn::{Luck, Shape};
use super::lights::SHADOW_ONLY;
use super::painted::{Kind, Painted, PaintedLight};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::recipes::Recipe;
use crate::switches::Switches;

/// However many drifts the recipe names, and however large they are.
const MOST_DRIFTS: usize = 40;
const MOST_TRIANGLES: usize = 1_500_000;
/// The golden angle: one after another, and none in line.
const APART: f32 = 2.39996;
/// Nothing grows this near a trunk.
const TRUNK: f32 = 0.45;
/// Half the width of the bush that has as many sprigs as the recipe says.
const USUAL: f32 = 0.42;
/// How far round a bush the turf is thin and short, in metres.
const RIM: f32 = 0.22;

/// `assets/recipes/heather.json`. Lengths in metres, colours linear, 0 to 1.
/// Threes are for close by, some way off and far. Of two numbers together, the
/// first is the least and the second how much more it can be.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeatherRecipe {
    /// Where the drifts are: x, z and how far each reaches.
    pub drifts: Vec<[f32; 3]>,
    /// How near two bushes come, as a share of what would just touch.
    pub crowded: f32,
    /// The smallest at the edge of a drift, against one in the middle.
    pub smallest: f32,
    pub tall: [f32; 2],
    pub wide: [f32; 2],
    /// Height of the dark core within, against the bush.
    pub core: f32,
    pub sides: [f32; 3],
    pub rings: [f32; 3],
    pub sprigs: [f32; 3],
    pub long: [f32; 3],
    pub thick: [f32; 3],
    /// How many sprigs stand together in a tuft.
    pub tuft: f32,
    /// Share of the sprigs that reach out over the others, and of dead wood, most of it at the foot.
    pub stray: f32,
    pub dead: f32,
    /// How much of the flowers' colour the core has.
    pub bloom: [f32; 3],
    /// Share of the sprigs that flower.
    pub flowering: f32,
    /// Share of the bushes that hardly do.
    pub barren: f32,
    /// Share of the flowers that are over.
    pub spent: f32,
    pub green_dark: [f32; 3],
    pub green: [f32; 3],
    pub flower_dark: [f32; 3],
    pub flower: [f32; 3],
    pub flower_pale: [f32; 3],
    pub brown: [f32; 3],
    /// How far each of the three ways of drawing it is seen.
    pub seen: [f32; 3],
    pub shadow: bool,
    /// How many times the usual the wind moves it.
    pub wind: f32,
}

impl Default for HeatherRecipe {
    fn default() -> Self {
        Self {
            drifts: vec![],
            crowded: 0.40,
            smallest: 0.36,
            tall: [0.26, 0.26],
            wide: [0.56, 0.56],
            core: 0.70,
            sides: [13.0, 10.0, 8.0],
            rings: [6.0, 5.0, 4.0],
            sprigs: [780.0, 300.0, 130.0],
            long: [0.150, 0.155, 0.160],
            thick: [0.0062, 0.0105, 0.0145],
            tuft: 6.0,
            stray: 0.10,
            dead: 0.10,
            bloom: [0.26, 0.50, 0.80],
            flowering: 0.80,
            barren: 0.25,
            spent: 0.26,
            green_dark: [0.020, 0.023, 0.010],
            green: [0.062, 0.074, 0.024],
            flower_dark: [0.130, 0.042, 0.080],
            flower: [0.300, 0.104, 0.195],
            flower_pale: [0.500, 0.290, 0.360],
            brown: [0.170, 0.088, 0.052],
            seen: [9.0, 26.0, 90.0],
            shadow: true,
            wind: 1.0,
        }
    }
}

impl Recipe for HeatherRecipe {
    const NAME: &'static str = "heather";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![
            (&mut self.crowded, 0.25, 2.0),
            (&mut self.smallest, 0.2, 1.0),
            (&mut self.core, 0.3, 1.0),
            (&mut self.tuft, 1.0, 30.0),
            (&mut self.stray, 0.0, 1.0),
            (&mut self.dead, 0.0, 1.0),
            (&mut self.flowering, 0.0, 1.0),
            (&mut self.barren, 0.0, 1.0),
            (&mut self.spent, 0.0, 1.0),
            (&mut self.wind, 0.0, 4.0),
        ];
        for [x, z, reach] in &mut self.drifts {
            all.extend([(x, -5000.0, 5000.0), (z, -5000.0, 5000.0), (reach, 0.2, 6.0)]);
        }
        let [low, more] = &mut self.tall;
        all.extend([(low, 0.1, 1.0), (more, 0.0, 0.8)]);
        let [low, more] = &mut self.wide;
        all.extend([(low, 0.2, 1.5), (more, 0.0, 1.0)]);
        all.extend(self.sides.iter_mut().map(|v| (v, 3.0, 24.0)));
        all.extend(self.rings.iter_mut().map(|v| (v, 2.0, 12.0)));
        all.extend(self.sprigs.iter_mut().zip([4000.0, 1500.0, 500.0]).map(|(v, most)| (v, 0.0, most)));
        all.extend(self.long.iter_mut().map(|v| (v, 0.01, 0.4)));
        all.extend(self.thick.iter_mut().map(|v| (v, 0.001, 0.05)));
        all.extend(self.bloom.iter_mut().map(|v| (v, 0.0, 1.0)));
        all.extend(self.seen.iter_mut().map(|v| (v, 0.0, 400.0)));
        for c in [&mut self.green_dark, &mut self.green, &mut self.flower_dark, &mut self.flower, &mut self.flower_pale, &mut self.brown] {
            all.extend(c.iter_mut().map(|v| (v, 0.0, 1.0)));
        }
        all
    }
}

pub struct HeatherPlugin;

impl Plugin for HeatherPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(plant);
    }
}

/// The ground under one bush.
#[derive(Clone, Copy, Debug)]
struct Ground {
    high: f32,
    /// How much it rises for each metre along x and along z.
    slope: Vec2,
    turf: bool,
}

struct Bush {
    luck: u32,
    size: f32,
    tall: f32,
    /// Half its width.
    wide: f32,
    lobes: [f32; 7],
    /// How much of it flowers.
    full: f32,
}

impl Bush {
    fn new(seed: u32, size: f32, recipe: &HeatherRecipe) -> Self {
        let luck = &mut Luck(seed.wrapping_mul(7919));
        let grown = luck.next();
        // Some sprawl, some stand up; hardly two have the same build.
        let sprawls = luck.next();
        let tall = (recipe.tall[0] + recipe.tall[1] * grown) * size * (1.2 - 0.55 * sprawls);
        let wide = (recipe.wide[0] + recipe.wide[1] * (0.5 * grown + 0.5 * sprawls)) * 0.59 * size;
        let lobes = [(); 7].map(|()| luck.next() * TAU);
        let full = if luck.next() < recipe.barren { luck.from(0.25, 0.5) } else { luck.from(0.65, 1.0) };
        Self { luck: luck.0, size, tall, wide, lobes, full }
    }

    /// A place on it, round it by `a`, and by `low` from its top (0) to where it runs out flat on the ground (1).
    /// `share` is how large, across and in height.
    fn skin(&self, a: f32, low: f32, share: [f32; 2]) -> Vec3 {
        let (l, fine) = (&self.lobes, self.size.sqrt().max(0.1));
        let out = self.wide * (1.0 + 0.24 * (a * 2.0 + l[0]).sin() + 0.17 * (a * 3.0 + l[1]).sin() + 0.10 * (a * 5.0 + l[2]).sin());
        let (x, z) = (a.cos() * out * low * share[0], a.sin() * out * low * share[0]);
        let lump = 1.0 + 0.20 * (x * 13.0 / fine + l[3]).sin() * (z * 12.0 / fine + l[4]).sin() + 0.12 * (x * 27.0 + z * 9.0 + l[5]).sin() + 0.16 * low * (a + l[6]).sin();
        Vec3::new(x, self.tall * share[1] * (1.0 - low * low).max(0.0).powf(1.05) * lump, z)
    }

    fn outward(&self, a: f32, low: f32) -> Vec3 {
        let (e, low) = (0.02, low.max(0.05));
        let whole = |a: f32, low: f32| self.skin(a, low, [1.0; 2]);
        let n = (whole(a + e, low) - whole(a - e, low)).cross(whole(a, low + e) - whole(a, low - e)).normalize_or(Vec3::Y);
        if n.y < 0.0 { -n } else { n }
    }

    fn draw(&self, simple: usize, recipe: &HeatherRecipe, foot: Vec3, slope: Vec2, shape: &mut Shape) {
        let luck = &mut Luck(self.luck.wrapping_add(simple as u32 * 100_003));
        let [green_dark, green, flower_dark, flower, pale, brown] =
            [recipe.green_dark, recipe.green, recipe.flower_dark, recipe.flower, recipe.flower_pale, recipe.brown].map(Vec3::from);
        // It follows the ground, and stands a little in it.
        let place = |p: Vec3| foot + p + Vec3::Y * (slope.dot(p.xz()) - 0.03);
        // Stiff: only its upper part gives.
        let sway = |p: Vec3| 0.10 * (p.y / self.tall).clamp(0.0, 1.5).powi(2) * self.size;
        let light_at = |y: f32| 0.25 + 0.75 * y / self.tall;

        let (sides, rings) = (recipe.sides[simple].round() as usize, recipe.rings[simple].round() as usize);
        let mut corner = |a: f32, low: f32, shape: &mut Shape| {
            let mut at = self.skin(a, low, [0.9 * luck.from(0.95, 1.05), recipe.core * luck.from(0.94, 1.06)]);
            if low > 0.99 {
                at.y = -0.03;
            }
            let light = light_at(at.y).clamp(0.0, 1.0);
            let bloom = (recipe.bloom[simple] * luck.from(0.2, 1.2) * self.full * light).min(1.0);
            // What the sprigs come to together at this height, but uneven, or it would be a stone.
            let color = green_dark.lerp(green, light).lerp(flower_dark.lerp(flower, light), bloom) * luck.from(0.35, 0.75);
            shape.point(place(at), self.outward(a, low), color, sway(at), [0.0; 2]);
        };
        let first = shape.positions.len() as u32;
        corner(0.0, 0.0, shape);
        for ring in 1..=rings {
            for k in 0..sides {
                // Every other ring is turned by half a side, so that no edge runs straight down.
                corner((k as f32 + 0.5 * ((ring + 1) % 2) as f32) * TAU / sides as f32, ring as f32 / rings as f32, shape);
            }
        }
        let at = |ring: usize, k: usize| first + (1 + (ring - 1) * sides + k % sides) as u32;
        for k in 0..sides {
            shape.indices.extend([at(1, k), first, at(1, k + 1)]);
            for ring in 1..rings {
                let (a, b, c, d) = (at(ring, k), at(ring, k + 1), at(ring + 1, k), at(ring + 1, k + 1));
                shape.indices.extend(if ring % 2 == 0 { [a, c, d, a, d, b] } else { [a, c, b, b, c, d] });
            }
        }

        // A small one has fewer, and they are not much shorter.
        let many = (recipe.sprigs[simple] * (self.wide / USUAL).powf(1.5).min(1.5)) as usize;
        let reach = recipe.long[simple] * self.size.sqrt();
        let together = recipe.tuft.round().max(1.0) as usize;
        let tufts = many.div_ceil(together);
        for i in 0..many {
            // What a tuft has in common: where it stands, where it leans, how long and how far in flower.
            let tuft = i / together;
            let its = &mut Luck(self.luck.wrapping_add(700_001 + (tuft * 16) as u32));
            // A few more of them along the rim, over the foot of the core.
            let middle = ((tuft as f32 + its.next()) / tufts as f32 * 1.22).sqrt().min(1.0);
            let round = tuft as f32 * APART + its.stray() * 0.25;
            let (lean, length) = (its.astray() * 0.26, its.from(0.72, 1.22));
            let (kind, open) = (its.next(), its.next());

            let low = (middle + luck.stray() * 0.055).clamp(0.0, 1.0);
            let a = round + luck.stray() * 0.10 / low.max(0.2);
            let n = self.outward(a, low);
            let (stray, dead) = (luck.next() < recipe.stray, luck.next() < recipe.dead * (0.35 + 1.6 * low.powi(3)));
            // Up in the middle, out and over at the rim.
            let out = Vec3::new(a.cos(), 0.0, a.sin()) * (0.10 + 0.95 * low.powf(1.6));
            let way = (out + Vec3::Y * (1.05 - 0.62 * low * low) + lean + luck.astray() * 0.13).normalize_or(Vec3::Y);
            let long = reach * length * luck.from(0.6, 1.2) * (1.0 - 0.25 * low.powi(3)) * if stray { 1.55 } else { 1.0 };
            let root = self.skin(a, low, [0.93, recipe.core * 0.93]);
            let mut tip = root + way * long;
            tip.y = tip.y.max(0.012);
            let side = way.cross(n + luck.astray() * 0.7).normalize_or(Vec3::X);
            let w = recipe.thick[simple] * luck.from(0.75, 1.25) * if dead { 0.55 } else if stray { 0.8 } else { 1.0 };
            let light = (light_at(tip.y) + luck.stray() * 0.13).clamp(0.0, 1.15);
            let up = (n + luck.astray() * 0.25).normalize_or(Vec3::Y);
            let leaf = green_dark.lerp(green, light) * luck.from(0.8, 1.2);
            let flowers = open * 0.45 + luck.next() * 0.55 < recipe.flowering * self.full * (0.5 + 0.7 * tip.y / self.tall).clamp(0.0, 1.0);
            let kind = kind * 0.6 + luck.next() * 0.4;
            let fresh = flower_dark.lerp(flower, light);
            let petal = if kind < recipe.spent {
                fresh.lerp(brown, 0.65)
            } else if kind > 0.72 {
                fresh.lerp(pale, 0.5 * light)
            } else {
                fresh
            };
            let belly = root.lerp(tip, luck.from(0.35, 0.62)) + side * w * 2.0;
            let colors = if dead {
                let wood = brown * luck.from(0.28, 0.66);
                [wood * 0.6, wood, wood * 1.2]
            } else if flowers {
                [leaf * 0.7, petal * luck.from(0.8, 1.05), petal * luck.from(0.95, 1.2)]
            } else {
                [leaf * 0.6, leaf, leaf * 1.25]
            };
            let first = shape.positions.len() as u32;
            for (at, color) in [root, belly, tip].into_iter().zip(colors) {
                shape.point(place(at), up, color, sway(at), [0.0; 2]);
            }
            shape.indices.extend([first, first + 1, first + 2]);
        }
    }
}

impl Bush {
    /// From far off: a cushion without sprigs, in the colour they come to together. Fifteen triangles.
    fn lump(&self, recipe: &HeatherRecipe, foot: Vec3, shape: &mut Shape) {
        const SIDES: usize = 5;
        let luck = &mut Luck(self.luck.wrapping_add(300_009));
        let [green, flower_dark, flower] = [recipe.green, recipe.flower_dark, recipe.flower].map(Vec3::from);
        let mut corner = |a: f32, low: f32, shape: &mut Shape| {
            // As wide as with its sprigs.
            let at = self.skin(a, low, [1.06; 2]);
            let light = (0.25 + 0.75 * at.y / self.tall).clamp(0.0, 1.0);
            let color = (green * (0.4 + 0.6 * light)).lerp(flower_dark.lerp(flower, light), 0.75 * recipe.flowering * self.full) * luck.from(0.75, 1.1);
            shape.point(foot + at - Vec3::Y * 0.03, self.outward(a, low), color, 0.0, [0.0; 2]);
        };
        let first = shape.positions.len() as u32;
        corner(0.0, 0.0, shape);
        for (low, half) in [(0.5, 0.0), (1.0, 0.5)] {
            for k in 0..SIDES {
                corner((k as f32 + half) * TAU / SIDES as f32, low, shape);
            }
        }
        for k in 0..SIDES as u32 {
            let next = (k + 1) % SIDES as u32;
            let (a, b, c, d) = (first + 1 + k, first + 1 + next, first + 6 + k, first + 6 + next);
            shape.indices.extend([a, first, b, a, b, c, b, d, c]);
        }
    }
}

/// Where the bushes of a drift want to be and how large: crowded, larger in the middle, in no order, its edge torn and a gap here and there.
fn drift(seed: u32, middle: Vec2, reach: f32, recipe: &HeatherRecipe) -> Vec<(Vec2, f32)> {
    let luck = &mut Luck(seed.wrapping_mul(104_729).wrapping_add(17));
    let along = Vec2::from_angle(luck.next() * TAU);
    let l = [(); 4].map(|()| luck.next() * TAU);
    let usual = (recipe.wide[0] + recipe.wide[1] * 0.5) * 0.5;
    // Many are asked for, and most find no room.
    let asked = ((reach / usual).powi(2) * 9.0).ceil() as usize;
    let mut found: Vec<(Vec2, f32)> = vec![];
    for i in 0..asked {
        let share = ((i as f32 + luck.next()) / asked as f32).sqrt();
        let a = i as f32 * APART + luck.stray() * 0.3;
        let edge = 0.80 + 0.14 * (a * 2.0 + l[0]).sin() + 0.16 * (a * 3.0 + l[1]).sin() + 0.10 * (a * 5.0 + l[2]).sin();
        // Longer than it is wide.
        let from = along.rotate(Vec2::from_angle(a) * Vec2::new(1.0, 0.68)) * share * edge.min(1.0) * reach;
        let spot = middle + from;
        let size = ((1.12 - 0.62 * share) * luck.from(0.62, 1.25)).clamp(recipe.smallest * 0.8, 1.35);
        let gap = (from.x * 2.3 + l[3]).sin() * (from.y * 2.0 + l[1]).sin() > 0.62;
        // Towards the edge it grows thin.
        if gap || luck.next() < (share - 0.6) * 1.2 {
            continue;
        }
        // Here they have grown into each other, there one stands by itself.
        let near = luck.from(0.45, 1.25);
        if found.iter().all(|(p, s)| p.distance(spot) > ((s + size) * usual * recipe.crowded * 1.6 * near).max(0.11)) {
            found.push((spot, size));
        }
    }
    found
}

/// The ground under each of these spots, in one go over all of it.
fn grounds(mesh: &Mesh, faces: usize, spots: &[Vec2]) -> Vec<Option<Ground>> {
    let mut found = vec![None::<Ground>; spots.len()];
    let (Some(VertexAttributeValues::Float32x3(at)), Some(color), Some(indices), Some(VertexAttributeValues::Float32x2(joins))) =
        (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_COLOR), mesh.indices(), mesh.attribute(Mesh::ATTRIBUTE_UV_0))
    else {
        return found;
    };
    let grass = |i: usize| match color {
        VertexAttributeValues::Float32x4(c) => c[i][1],
        VertexAttributeValues::Unorm8x4(c) => c[i][1] as f32 / 255.0,
        VertexAttributeValues::Unorm16x4(c) => c[i][1] as f32 / 65535.0,
        _ => 0.0,
    };
    let (low, high) = spots.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let corners: Vec<usize> = indices.iter().collect();
    for tri in corners.chunks_exact(3).take(faces) {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let (least, most) = (a.min(b).min(c).xz(), a.max(b).max(c).xz());
        if most.cmplt(low).any() || least.cmpgt(high).any() {
            continue;
        }
        let across = (b - a).cross(c - a);
        if across.y.abs() < 1e-9 {
            continue;
        }
        for (spot, found) in spots.iter().zip(&mut found) {
            if most.cmplt(*spot).any() || least.cmpgt(*spot).any() {
                continue;
            }
            let (ab, ac, p) = ((b - a).xz(), (c - a).xz(), *spot - a.xz());
            let whole = ab.perp_dot(ac);
            let (u, v) = (p.perp_dot(ac) / whole, ab.perp_dot(p) / whole);
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            let high = a.y + (b.y - a.y) * u + (c.y - a.y) * v;
            if found.is_none_or(|f| high > f.high) {
                // Well inside the turf, off the path and the sand.
                let turf = tri.iter().all(|&i| joins[i][0] >= 0.5 && grass(i) >= 0.9);
                *found = Some(Ground { high, slope: -across.xz() / across.y, turf });
            }
        }
    }
    found
}

/// How far the drifts go that are set down on land in tiles, one shape each: `heath.rs`.
pub(super) const REACHES: [f32; 6] = [2.4, 1.4, 2.0, 1.6, 2.5, 1.2];

/// From so many metres on, on open land where many are in view at once, a drift is no more than cushions.
pub(super) const PATCH: f32 = 42.0;

/// A drift on level ground round its own middle, to be set down wherever one is wanted.
pub(super) struct Pattern {
    /// Close by, some way off, far, and as a patch of colour: `PATCH`.
    pub(super) meshes: [Mesh; 4],
    /// Where its bushes are and half their width, for the grass to make way.
    pub(super) bushes: Vec<(Vec2, f32)>,
}

/// The shape number `kind` of `REACHES`.
pub(super) fn pattern(kind: usize, recipe: &HeatherRecipe) -> Pattern {
    // Seeds that no drift of the cove has.
    let bushes: Vec<(Vec2, Bush)> = drift(kind as u32 + 101, Vec2::ZERO, REACHES[kind], recipe)
        .into_iter()
        .enumerate()
        .map(|(i, (at, size))| (at, Bush::new((kind * 100 + i) as u32 + 5000, size, recipe)))
        .collect();
    let meshes = [0, 1, 2, 3].map(|simple| {
        let mut shape = Shape::default();
        for (at, bush) in &bushes {
            let foot = Vec3::new(at.x, 0.0, at.y);
            if simple == 3 { bush.lump(recipe, foot, &mut shape) } else { bush.draw(simple, recipe, foot, Vec2::ZERO, &mut shape) }
        }
        shape.mesh(false, recipe.wind)
    });
    Pattern { meshes, bushes: bushes.iter().map(|(at, bush)| (*at, bush.wide)).collect() }
}

type Standing = (Vec3, Vec2, Bush);

/// The bushes of each drift that found turf to stand on. None if there is no heather here today.
fn drifts(mesh: &Mesh, shaped: &Shaped, area: &CurrentArea, switches: &Switches) -> Vec<Vec<Standing>> {
    let recipe = &area.recipes.heather;
    // The recipe's drifts are in the cove.
    if !switches.on("heather") || !area.def.has(&area.id, "twinmoon_cove") || recipe.drifts.is_empty() {
        return vec![];
    }
    // Whether or not the trees are there today.
    let trunks: Vec<Vec2> = area.recipes.hawthorn.places.iter().map(|p| Vec2::from(*p)).collect();
    let mut wanted = vec![];
    for (n, [x, z, reach]) in recipe.drifts.iter().take(MOST_DRIFTS).enumerate() {
        let bushes = drift(n as u32 + 1, Vec2::new(*x, *z), *reach, recipe);
        wanted.extend(bushes.into_iter().filter(|(p, _)| trunks.iter().all(|t| t.distance(*p) > TRUNK)).map(|(p, size)| (n, p, size)));
    }
    let under = grounds(mesh, shaped.faces_from, &wanted.iter().map(|w| w.1).collect::<Vec<_>>());
    let mut drifts: Vec<Vec<Standing>> = vec![];
    drifts.resize_with(recipe.drifts.len().min(MOST_DRIFTS), Vec::new);
    for (i, ((n, spot, size), ground)) in wanted.iter().zip(under).enumerate() {
        // Not off a brink either.
        if let Some(Ground { high, slope, turf: true }) = ground
            && slope.length() < 0.6
        {
            drifts[*n].push((Vec3::new(spot.x, high, spot.y), slope, Bush::new(i as u32 + 40, *size, recipe)));
        }
    }
    drifts
}

/// Where grass has to make way for the bushes.
#[derive(Clone, Default)]
pub(super) struct Taken(HashMap<IVec2, Vec<(Vec2, f32)>>);

impl Taken {
    pub(super) fn by_heather(mesh: &Mesh, shaped: &Shaped, area: &CurrentArea, switches: &Switches) -> Self {
        Self::by(drifts(mesh, shaped, area, switches).iter().flatten().map(|(foot, _, bush)| (foot.xz(), bush.wide)))
    }

    /// And by these as well.
    pub(super) fn and(mut self, others: impl Iterator<Item = (Vec2, f32)>) -> Self {
        for (square, more) in Self::by(others).0 {
            self.0.entry(square).or_default().extend(more);
        }
        self
    }

    /// By metre squares: each blade asks.
    pub(super) fn by(bushes: impl Iterator<Item = (Vec2, f32)>) -> Self {
        let mut squares: HashMap<IVec2, Vec<(Vec2, f32)>> = HashMap::default();
        for (at, wide) in bushes {
            let (low, high) = ((at - wide - RIM).floor().as_ivec2(), (at + wide + RIM).floor().as_ivec2());
            for x in low.x..=high.x {
                for z in low.y..=high.y {
                    squares.entry(IVec2::new(x, z)).or_default().push((at, wide));
                }
            }
        }
        Self(squares)
    }

    /// 0 under a bush, 1 clear of all of them.
    pub(super) fn room(&self, spot: Vec3) -> f32 {
        if self.0.is_empty() {
            return 1.0;
        }
        let spot = spot.xz();
        let Some(near) = self.0.get(&spot.floor().as_ivec2()) else { return 1.0 };
        near.iter().map(|(at, wide)| ((at.distance(spot) - wide * 0.9) / (wide * 0.1 + RIM)).clamp(0.0, 1.0)).fold(1.0, f32::min)
    }
}

/// The same drawing as the leaves of trees: each corner has a colour of its own, which that of the grass has no room for.
pub(super) fn paint(area: &CurrentArea, painted: &mut Assets<Painted>) -> Handle<Painted> {
    painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: 0.85, reflectance: 0.15, ..default() },
        extension: PaintedLight::new(area, Kind::Leaf),
    })
}

fn plant(
    ready: On<Add<Shaped>>,
    mut commands: Commands,
    parts: Query<&Shaped>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
    switches: Res<Switches>,
) {
    let recipe = &area.recipes.heather;
    let Ok(shaped) = parts.get(ready.entity) else { return };
    let Some(mesh) = meshes.get(&shaped.whole) else { return };
    let drifts = drifts(mesh, shaped, &area, &switches);
    if drifts.iter().all(|b| b.is_empty()) {
        return;
    }
    let leaf = paint(&area, &mut painted);
    let [near, middling, far] = recipe.seen;
    // In order, whatever the file says.
    let seen = [0.0, near, middling.max(near), far.max(middling).max(near)];
    let mut drawn = [0; 3];
    let mut stands = 0;
    for bushes in drifts.iter().filter(|b| !b.is_empty()) {
        if drawn.iter().sum::<usize>() > MOST_TRIANGLES {
            warn!("heather: the recipe asks for more than {MOST_TRIANGLES} triangles; the rest is left out");
            break;
        }
        stands += bushes.len();
        let middle = bushes.iter().map(|b| b.0).sum::<Vec3>() / bushes.len() as f32;
        for simple in 0..3 {
            let mut shape = Shape::default();
            for (foot, slope, bush) in bushes {
                // One drift alone could be too much.
                if drawn.iter().sum::<usize>() + shape.indices.len() / 3 > MOST_TRIANGLES {
                    break;
                }
                bush.draw(simple, recipe, *foot - middle, *slope, &mut shape);
            }
            drawn[simple] += shape.indices.len() / 3;
            let mesh = meshes.add(shape.mesh(false, recipe.wind));
            let at = Transform::from_translation(middle);
            // The simplest throws the shadow for the two nearer ones: what throws one is drawn twice.
            if simple == 2 && recipe.shadow {
                commands.spawn(((InArea, Layer::Plants), Mesh3d(mesh.clone()), MeshMaterial3d(leaf.clone()), at, VisibilityRange::abrupt(0.0, seen[2]), SHADOW_ONLY));
            }
            commands.spawn(((InArea, Layer::Plants), Mesh3d(mesh), MeshMaterial3d(leaf.clone()), at, VisibilityRange::abrupt(seen[simple], seen[simple + 1]), NotShadowCaster));
        }
    }
    info!("heather: {stands} bushes in {} drifts; {drawn:?} triangles", drifts.len());
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};

    use super::*;

    #[test]
    fn grass_makes_way_for_a_bush() {
        let taken = Taken::by([(Vec2::new(-3.9, 2.0), 0.4)].into_iter());
        let room = |x: f32| taken.room(Vec3::new(x, 5.0, 2.0));
        assert_eq!((room(-3.9), room(-4.2), room(-3.0), room(-5.5)), (0.0, 0.0, 1.0, 1.0));
        assert!(room(-3.35) > 0.0 && room(-3.35) < 1.0);
        assert_eq!(Taken::default().room(Vec3::ZERO), 1.0);
    }

    fn drawn(seed: u32, size: f32, simple: usize, recipe: &HeatherRecipe) -> (Bush, Shape) {
        let (bush, mut shape) = (Bush::new(seed, size, recipe), Shape::default());
        bush.draw(simple, recipe, Vec3::ZERO, Vec2::ZERO, &mut shape);
        (bush, shape)
    }

    #[test]
    fn a_bush_is_whole_low_and_closed() {
        let recipe = crate::recipes::from_file::<HeatherRecipe>();
        for seed in 1..30 {
            let count = [0, 1, 2].map(|simple| {
                let (bush, s) = drawn(seed, 1.0, simple, &recipe);
                assert!(s.positions.iter().chain(&s.normals).flatten().chain(s.colors.iter().flatten()).all(|v| v.is_finite()));
                assert!(s.normals.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 0.01));
                assert!(s.indices.iter().all(|i| (*i as usize) < s.positions.len()));
                assert!(s.positions.iter().all(|p| p[1] > -0.2 && p[1] < bush.tall * 1.5 + 0.5 && p[0].hypot(p[2]) < bush.wide * 1.6 + 0.5), "seed {seed}");
                // The cushion goes down to the ground all round.
                let (sides, rings) = (recipe.sides[simple] as usize, recipe.rings[simple] as usize);
                assert!(s.positions[1 + (rings - 1) * sides..1 + rings * sides].iter().all(|p| p[1] < 0.06), "seed {seed}");
                s.indices.len() / 3
            });
            assert!(count[0] < 1_700 && count[1] < 650 && count[2] < 270, "seed {seed}: {count:?}");
        }
        // A small one costs less.
        assert!(drawn(3, 0.5, 0, &recipe).1.indices.len() * 3 < drawn(3, 1.0, 0, &recipe).1.indices.len() * 2);
    }

    #[test]
    fn the_far_cushion_is_whole_and_as_large_as_the_bush() {
        let recipe = crate::recipes::from_file::<HeatherRecipe>();
        for seed in 1..30 {
            let bush = Bush::new(seed, 1.0, &recipe);
            let mut s = Shape::default();
            bush.lump(&recipe, Vec3::ZERO, &mut s);
            assert!(s.positions.iter().chain(&s.normals).flatten().chain(s.colors.iter().flatten()).all(|v| v.is_finite()));
            assert!(s.indices.iter().all(|i| (*i as usize) < s.positions.len()));
            let wide = |s: &Shape| s.positions.iter().map(|p| p[0].hypot(p[2])).fold(0.0, f32::max);
            let near = drawn(seed, 1.0, 2, &recipe).1;
            assert!((0.55..1.4).contains(&(wide(&s) / wide(&near))), "seed {seed}: {} against {}", wide(&s), wide(&near));
            // All the way round, and no face twice: each edge but those at the ground belongs to two.
            let mut edges = std::collections::HashMap::<(u32, u32), i32>::new();
            for t in s.indices.chunks(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                }
            }
            assert_eq!(edges.values().filter(|n| **n != 0).count(), 5, "seed {seed}: only its rim is open");
        }
    }

    #[test]
    fn a_pattern_stays_within_its_reach() {
        let recipe = crate::recipes::from_file::<HeatherRecipe>();
        for (kind, reach) in REACHES.iter().enumerate() {
            let p = pattern(kind, &recipe);
            assert!((4..90).contains(&p.bushes.len()), "pattern {kind} has {} bushes", p.bushes.len());
            assert!(p.bushes.iter().all(|(at, _)| at.length() <= *reach));
            let many = p.meshes.each_ref().map(|m| m.indices().unwrap().len() / 3);
            println!("pattern {kind}: {} bushes, {many:?} triangles", p.bushes.len());
            assert!(many[0] > many[1] && many[1] > many[2] && many[0] < 60_000);
            assert_eq!(many[3], p.bushes.len() * 15);
        }
    }

    #[test]
    fn a_drift_is_crowded_and_lower_at_its_edge() {
        let recipe = crate::recipes::from_file::<HeatherRecipe>();
        let (mut inner, mut outer) = (vec![], vec![]);
        for (n, [x, z, reach]) in recipe.drifts.iter().enumerate() {
            let middle = Vec2::new(*x, *z);
            let bushes = drift(n as u32 + 1, middle, *reach, &recipe);
            println!("drift {n}: {} bushes within {reach} m", bushes.len());
            assert!((4..90).contains(&bushes.len()), "drift {n} has {}", bushes.len());
            for (i, (p, size)) in bushes.iter().enumerate() {
                assert!(p.distance(middle) <= reach * 1.001);
                let side = if p.distance(middle) < reach * 0.4 { &mut inner } else { &mut outer };
                side.push(*size);
                assert!(bushes[..i].iter().all(|(q, _)| q.distance(*p) > 0.1));
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        assert!(mean(&inner) > mean(&outer) + 0.1, "{} and {}", mean(&inner), mean(&outer));
    }

    #[test]
    fn it_knows_the_ground_and_what_is_turf() {
        let floor = |turf: f32| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 1.0, 0.0], [4.0, 3.0, 0.0], [0.0, 1.0, 4.0]])
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0, turf, 0.0, 1.0]; 3])
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0, 1.0]; 3])
                .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
        };
        let spots = [Vec2::new(1.0, 1.0), Vec2::new(3.0, 3.0)];
        let found = grounds(&floor(1.0), 9, &spots);
        let one = found[0].unwrap();
        assert!((one.high - 1.5).abs() < 1e-5 && one.slope.distance(Vec2::new(0.5, 0.0)) < 1e-5 && one.turf);
        assert!(found[1].is_none());
        assert!(!grounds(&floor(0.3), 9, &spots)[0].unwrap().turf);
    }

    #[test]
    fn the_file_is_the_usual_recipe_and_drifts() {
        let mut file = crate::recipes::from_file::<HeatherRecipe>();
        assert_eq!(file.drifts.len(), 9);
        file.drifts.clear();
        assert_eq!(file, HeatherRecipe::default());
    }

    #[test]
    fn any_recipe_within_bounds_can_be_grown() {
        for most in [false, true] {
            let mut recipe = HeatherRecipe::default();
            for (v, low, high) in recipe.bounds() {
                *v = if most { high } else { low };
            }
            for simple in 0..3 {
                assert!(drawn(5, 1.0, simple, &recipe).1.positions.iter().flatten().all(|v| v.is_finite()));
            }
            assert!(drift(1, Vec2::ZERO, 6.0, &recipe).iter().all(|(p, s)| p.is_finite() && s.is_finite()));
        }
    }

    /// For `scripts/look/heather.py out.jpg --game`, which draws the first drift beside the photograph:
    /// `cargo test --features autotest heather -- --ignored`
    #[test]
    #[ignore]
    fn drawn_to_a_file() {
        let recipe = crate::recipes::from_file::<HeatherRecipe>();
        let [x, z, reach] = recipe.drifts[0];
        let middle = Vec2::new(x, z);
        let all = [0, 1, 2].map(|simple| {
            let mut shape = Shape::default();
            for (i, (p, size)) in drift(1, middle, reach, &recipe).into_iter().enumerate() {
                let foot = p - middle;
                Bush::new(i as u32 + 40, size, &recipe).draw(simple, &recipe, Vec3::new(foot.x, 0.0, foot.y), Vec2::ZERO, &mut shape);
            }
            (shape.positions, shape.normals, shape.colors, shape.indices)
        });
        std::fs::create_dir_all("target").unwrap();
        std::fs::write("target/heather.json", serde_json::to_string(&all).unwrap()).unwrap();
    }
}
