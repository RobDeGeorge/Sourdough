//! Low plants under and between the grass, from the owner's photographs in
//! `reference/mine/frosty-yard`: mallow lying flat on its stalks, mats of
//! chickweed, and dead straw. Grown like the grass, so nothing to download.
//!
//! Every point says what it is in its colour. Red: how high it stands in the
//! plant. Green: this leaf's own shade. Blue: 0 mallow, 0.08 a mallow leaf
//! gone yellow, 0.25 stalk, 0.5 chickweed, 0.7 long toothed leaves, 1 straw. Alpha: how far wind moves it. Its uv is how far out from
//! the nearest vein, and how far out along the leaf.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{AttributeQuantization, Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::prelude::*;
use half::f16;
use serde::{Deserialize, Serialize};

use super::grass::{make_room, packed};
use super::pseudo_rand;
use crate::recipes::Recipe;

/// Low plants and last year's straw: `assets/recipes/herbs.json`. Of each, how
/// many to a square metre where it grows thickest, and what its colour is multiplied by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HerbRecipe {
    pub mallows: f32,
    /// Sprigs.
    pub chickweeds: f32,
    /// Rosettes of long toothed leaves.
    pub toothed: f32,
    /// Dead blades on the ground, and thick ones still standing, snapped.
    pub straws: f32,
    pub stubs: f32,
    mallow_tint: [f32; 3],
    chickweed_tint: [f32; 3],
    toothed_tint: [f32; 3],
    straw_tint: [f32; 3],
}

impl Default for HerbRecipe {
    fn default() -> Self {
        Self {
            mallows: 7.0,
            chickweeds: 430.0,
            toothed: 5.0,
            straws: 190.0,
            stubs: 26.0,
            mallow_tint: [1.0; 3],
            chickweed_tint: [1.0; 3],
            toothed_tint: [1.0; 3],
            straw_tint: [1.0; 3],
        }
    }
}

impl HerbRecipe {
    /// In the order of `PaintedLight::tinted`.
    pub fn colours(&self) -> [[f32; 3]; 4] {
        [self.mallow_tint, self.chickweed_tint, self.toothed_tint, self.straw_tint]
    }
}

impl Recipe for HerbRecipe {
    const NAME: &'static str = "herbs";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![
            (&mut self.mallows, 0.0, 14.0),
            (&mut self.chickweeds, 0.0, 860.0),
            (&mut self.toothed, 0.0, 15.0),
            (&mut self.straws, 0.0, 380.0),
            (&mut self.stubs, 0.0, 80.0),
        ];
        let tints = [&mut self.mallow_tint, &mut self.chickweed_tint, &mut self.toothed_tint, &mut self.straw_tint];
        all.extend(tints.into_iter().flatten().map(|v| (v, 0.0, 3.0)));
        all
    }
}

const YELLOW: f32 = 0.08;
const STALK: f32 = 0.25;
const CHICKWEED: f32 = 0.5;
const TOOTHED: f32 = 0.7;
const STRAW: f32 = 1.0;
/// Taken off the last number for small ones that sink early: `vertex` in painted.wesl.
const EARLY: f32 = 0.05;

/// Veins in a mallow leaf, and steps round the rim from one to the next, close
/// by and further off, where first the teeth and then the pleats are too small to see.
const VEINS: usize = 7;
const STEPS: [usize; 3] = [6, 2, 1];

/// Smooth noise from 0 to 1, the same every time.
pub fn patchy(x: f32, z: f32, seed: u32) -> f32 {
    let (fx, fz) = (x.floor(), z.floor());
    let at = |i: f32, j: f32| {
        pseudo_rand((i as i32 as u32).wrapping_mul(73_856_093) ^ (j as i32 as u32).wrapping_mul(19_349_663) ^ seed)
    };
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x - fx), ease(z - fz));
    let near = at(fx, fz).lerp(at(fx + 1.0, fz), u);
    let far = at(fx, fz + 1.0).lerp(at(fx + 1.0, fz + 1.0), u);
    near.lerp(far, v)
}

fn rise(from: f32, to: f32, x: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// What grows low at a place, 0 to 1 each.
#[derive(Clone, Copy, Default)]
pub struct Bed {
    pub mallow: f32,
    pub chickweed: f32,
}

impl Bed {
    /// `chickweed_at` in painted.wesl is the same sum, to darken the ground there.
    /// `beside` is how much path or rock there is: mallow likes trodden edges.
    pub fn at(x: f32, z: f32, beside: f32) -> Self {
        let edge = rise(0.02, 0.2, beside) * 0.16;
        Self {
            mallow: rise(0.69, 0.82, patchy(x / 2.9, z / 2.9, 11) + edge),
            chickweed: rise(0.68, 0.92, Self::straggling(x, z) + edge * 0.6) * (1.0 - 0.75 * rise(0.05, 0.55, Self::gaps(x, z))),
        }
    }

    /// Where grass comes up through the mat, or it lay there like a carpet: -1 to 1.
    fn gaps(x: f32, z: f32) -> f32 {
        (x * 2.1 + 1.7 * (z * 1.3).sin()).sin() * (z * 2.3 + 1.5 * (x * 1.1 + 0.8).sin()).sin()
    }

    /// `patchy` alone lies along its grid: two high corners side by side were a straight strip like a carpet.
    /// So the grid is bent, and the rim frays. `scripts/look/weed.py` draws both as maps.
    fn straggling(x: f32, z: f32) -> f32 {
        let bent = Vec2::new(x + 0.55 * (z * 1.15 + 1.3 * (x * 0.31).sin()).sin(), z + 0.55 * (x * 1.27 + 1.3 * (z * 0.37).sin() + 2.0).sin());
        let broad = 0.06 * (x * 0.83 + z * 0.41 + 1.0).sin() * (z * 0.77 - x * 0.36).sin();
        let fine = 0.035 * (bent.x * 3.1 + bent.y * 1.7 + 2.6 * (z * 1.9 + x * 0.6).sin()).sin();
        patchy(bent.x / 2.2 + 40.0, bent.y / 2.2, 23) + broad + fine
    }

    /// How much of the grass still finds room.
    pub fn room(self) -> f32 {
        1.0 - 0.85 * self.mallow.max(self.chickweed)
    }
}

/// The ground under a plant: lay things on it, not on a level plane.
#[derive(Clone, Copy)]
pub struct Footing {
    pub at: Vec3,
    pub up: Vec3,
}

impl Footing {
    fn on(&self, x: f32, z: f32, above: f32) -> Vec3 {
        self.at + Vec3::new(x, above - (x * self.up.x + z * self.up.z) / self.up.y.max(0.3), z)
    }
}

#[derive(Default)]
pub struct Herbs {
    /// 0 to be looked at closely, 1 for some way off, 2 for further.
    simple: u8,
    /// Small plants that go before the others do.
    early: bool,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// These two as the graphics card gets them: while a square grows there are millions.
    colors: Vec<[u8; 4]>,
    uvs: Vec<[f16; 2]>,
    indices: Vec<u32>,
}

impl Herbs {
    pub fn drawn(simple: u8, early: bool) -> Self {
        Self { simple, early, ..default() }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Lowest and highest.
    pub fn span(&self) -> Vec2 {
        self.positions.iter().fold(Vec2::new(f32::MAX, f32::MIN), |s, p| Vec2::new(s.x.min(p[1]), s.y.max(p[1])))
    }

    fn point(&mut self, at: Vec3, mut color: [f32; 4], uv: [f32; 2]) {
        if self.early {
            color[2] -= EARLY;
        }
        make_room(&mut self.positions, 1);
        make_room(&mut self.normals, 1);
        make_room(&mut self.colors, 1);
        make_room(&mut self.uvs, 1);
        self.positions.push(at.to_array());
        self.normals.push([0.0; 3]);
        self.colors.push(color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
        self.uvs.push(uv.map(f16::from_f32));
    }

    fn face(&mut self, corners: [u32; 3]) {
        let [a, b, c] = corners.map(|i| Vec3::from(self.positions[i as usize]));
        let mut n = (b - a).cross(c - a);
        let mut corners = corners;
        if n.y < 0.0 {
            n = -n;
            corners.swap(1, 2);
        }
        for i in corners {
            let sum = &mut self.normals[i as usize];
            *sum = (Vec3::from(*sum) + n).to_array();
        }
        make_room(&mut self.indices, 3);
        self.indices.extend(corners);
    }

    /// Stalks run out flat from one middle, each holding up a round leaf
    /// pleated like a fan, and every leaf is tipped its own way.
    pub fn mallow(&mut self, foot: Footing, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(131).wrapping_add(i));
        let leaves = 7 + (r(0) * 7.0) as u32;
        let size = 0.75 + 0.5 * r(1);
        for leaf in 0..leaves {
            let k = 10 + leaf * 8;
            let out = leaf as f32 / leaves as f32;
            // Young ones stand up in the middle, old ones lie furthest out.
            let turn = leaf as f32 * 2.4 + r(k) * 0.8;
            let reach = size * (0.04 + 0.23 * out.sqrt() * (0.75 + 0.5 * r(k + 1)));
            let wide = size * (0.040 + 0.052 * out * (0.6 + 0.8 * r(k + 2)));
            let above = size * (0.085 - 0.045 * out + 0.03 * r(k + 3));
            let way = Vec3::new(turn.cos(), 0.0, turn.sin());
            let middle = foot.on(way.x * reach, way.z * reach, above);
            let tip = Vec3::new(r(k + 4) - 0.5, 0.0, r(k + 5) - 0.5) * 0.75 + way * 0.2;
            let up = (foot.up.lerp(Vec3::Y, 0.3) + tip).normalize_or(Vec3::Y);
            if self.simple < 2 {
                self.stalk(foot.on(0.0, 0.0, 0.012), middle, r(k + 6));
            }
            // The oldest, furthest out, are the ones that turn.
            let kind = if out > 0.55 && r(k + 7) < 0.07 { YELLOW } else { 0.0 };
            self.fan(middle, up, way, wide, [0.35 + 0.65 * above / 0.115, r(k + 6), kind]);
        }
    }

    fn stalk(&mut self, from: Vec3, to: Vec3, shade: f32) {
        let across = (to - from).cross(Vec3::Y).normalize_or(Vec3::X) * 0.0024;
        let bend = (from + to) * 0.5 - Vec3::Y * (to.y - from.y) * 0.22;
        let first = self.positions.len() as u32;
        for (at, t) in [(from, 0.0), (bend, 0.5), (to, 1.0)] {
            for side in [-1.0, 1.0] {
                self.point(at + across * side, [t, shade, STALK, 0.0], [side.abs(), t]);
            }
        }
        for i in [0, 2] {
            self.face([first + i, first + i + 1, first + i + 2]);
            self.face([first + i + 1, first + i + 3, first + i + 2]);
        }
    }

    fn fan(&mut self, middle: Vec3, up: Vec3, way: Vec3, wide: f32, [high, shade, kind]: [f32; 3]) {
        let ahead = (way - up * way.dot(up)).normalize_or(Vec3::X);
        let across = up.cross(ahead);
        let first = self.positions.len() as u32;
        let wind = 0.012;
        self.point(middle, [high, shade, kind, 0.0], [0.0, 0.0]);
        let each = STEPS[self.simple as usize];
        let steps = VEINS * each;
        for i in 0..=steps {
            // The notch where the stalk comes in stays open.
            let angle = (i as f32 / steps as f32 - 0.5) * (TAU - 0.5);
            let beat = (i % each) as f32 / each as f32;
            // 1 on a vein, 0 in the fold between two; far off, neither.
            let vein = if each == 1 { 0.5 } else { (beat * 2.0 - 1.0).abs() };
            let tooth = if self.simple > 0 { 0.965 } else if i % 2 == 1 { 0.93 } else { 1.0 };
            let long = wide * tooth * (0.90 + 0.10 * (1.0 - (1.0 - vein).powi(2)));
            // Between the veins the leaf stands up, and the rim turns down.
            let lift = wide * (0.17 * (1.0 - vein) - 0.05 + 0.09 * (angle * 1.5 + shade * 9.0).sin());
            let at = middle + (ahead * angle.cos() + across * angle.sin()) * long + up * lift;
            self.point(at, [high, shade, kind, wind], [1.0 - vein, 1.0]);
            if i > 0 {
                self.face([first, first + i as u32, first + i as u32 + 1]);
            }
        }
    }

    /// One sprig: three pairs of broad pointed leaves up a stem, each pair
    /// across the last. The low ones are wide and lie in shade, the top ones
    /// are young and still half shut.
    pub fn chickweed(&mut self, foot: Footing, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(97).wrapping_add(i));
        let high = 0.030 + 0.045 * r(0);
        let turn = r(1) * TAU;
        let lean = Vec2::new(r(2) - 0.5, r(3) - 0.5) * 0.03;
        for (pair, (level, size, open)) in [(0.40, 1.0, 0.10), (0.80, 0.86, 0.30), (1.0, 0.45, 0.95)].into_iter().enumerate() {
            let stem = foot.on(lean.x * level, lean.y * level, high * level);
            for side in 0..2 {
                let k = 4 + (pair as u32 * 2 + side) * 4;
                let angle = turn + pair as f32 * TAU / 4.0 + side as f32 * TAU / 2.0 + (r(k) - 0.5) * 0.7;
                let flat = Vec3::new(angle.cos(), 0.0, angle.sin());
                let climb = open + (r(k + 1) - 0.5) * 0.6;
                let way = (flat + Vec3::Y * climb).normalize_or(flat);
                let long = (0.033 + 0.017 * r(k + 2)) * size;
                let tone = [0.12 + 0.88 * (high * level / 0.075), r(k + 3), CHICKWEED, 0.006];
                self.ovate(stem, way, long, tone, pair == 1);
            }
        }
    }

    /// A small leaf, broad below and pointed, folded a little along its rib.
    /// `round` costs twice as much: for the ones that are looked at.
    fn ovate(&mut self, from: Vec3, way: Vec3, long: f32, tone: [f32; 4], round: bool) {
        let across = way.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = across.cross(way);
        let first = self.positions.len() as u32;
        self.point(from, tone, [0.0, 0.0]);
        self.point(from + way * long - up * long * 0.12, tone, [0.0, 1.0]);
        for side in [-1.0, 1.0] {
            let rim: &[(f32, f32)] = if round { &[(0.28, 0.36), (0.62, 0.32)] } else { &[(0.42, 0.40)] };
            let from_here = self.positions.len() as u32;
            for &(t, w) in rim {
                let at = from + way * long * t + across * side * long * w + up * long * 0.13;
                self.point(at, tone, [1.0, t]);
            }
            if round {
                self.face([first, from_here, from_here + 1]);
            }
            self.face([first, self.positions.len() as u32 - 1, first + 1]);
        }
    }

    /// A flat rosette of long leaves, cut along both sides into teeth that
    /// point back at the root, on a pale purple rib.
    pub fn toothed(&mut self, foot: Footing, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(113).wrapping_add(i));
        let leaves = 4 + (r(0) * 4.0) as u32;
        let size = 0.85 + 0.55 * r(1);
        // Its teeth are lost a few steps away, its outline is not.
        let stations = [13, 7, 5][self.simple as usize];
        for leaf in 0..leaves {
            let k = 10 + leaf * 40;
            let turn = leaf as f32 * 2.4 + r(k) * 0.9;
            let long = size * (0.13 + 0.09 * r(k + 1));
            let arch = 0.20 + 0.45 * r(k + 2);
            let curl = (r(k + 3) - 0.5) * 0.9;
            let first = self.positions.len() as u32;
            // Where the rib is, `t` of the way out, and which way it runs.
            let rib = |t: f32| {
                let way = Vec2::from_angle(turn + curl * t);
                // Up through whatever grows round it, then over and down.
                (way * long * t, way, 0.020 + 0.055 * (t * 5.0).min(1.0) + long * arch * (t * 1.7 - t * t * 1.75))
            };
            for i in 0..stations {
                let t = i as f32 / (stations - 1) as f32;
                let (at, _, above) = rib(t);
                let tone = [0.35 + 0.65 * (t * 2.0).min(1.0), r(k + 4), TOOTHED, 0.02 * t];
                self.point(foot.on(at.x, at.y, above), tone, [0.0, t]);
                for side in 0..2 {
                    let own = r(k + 6 + i * 2 + side);
                    // A bare stalk, then broad, then a blunt end.
                    let body = 0.022 + 0.17 * rise(0.12, 0.55, t) * (1.0 - rise(0.72, 1.0, t).powi(2) * 0.96);
                    let tip = i % 2 == side && self.simple == 0;
                    let wide = long * body * if self.simple > 0 { 0.8 } else if tip { 0.95 + 0.35 * own } else { 0.36 + 0.22 * own };
                    let (at, way, above) = rib(if tip { (t - 0.055).max(0.0) } else { t });
                    let edge = at + way.perp() * wide * if side == 0 { 1.0 } else { -1.0 };
                    let lift = above + wide * (0.30 + 0.5 * (own - 0.5));
                    // By true width, or the rib would swell with every tooth.
                    self.point(foot.on(edge.x, edge.y, lift.max(0.012)), tone, [(wide / (long * 0.19)).min(1.0), t]);
                }
                if i > 0 {
                    let (a, b) = (first + (i - 1) * 3, first + i * 3);
                    for side in 1..=2 {
                        self.face([a, a + side, b]);
                        self.face([a + side, b + side, b]);
                    }
                }
            }
        }
    }

    /// What is left standing of a thick straw that snapped, its top hanging on.
    pub fn stub(&mut self, foot: Footing, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(71).wrapping_add(i));
        let high = 0.045 + 0.075 * r(0) * r(1);
        let wide = 0.0034 + 0.0022 * r(2);
        let lean = Vec2::new(r(3) - 0.5, r(4) - 0.5) * 0.9 * high;
        let turn = r(5) * TAU;
        let first = self.positions.len() as u32;
        for t in [0.0, 1.0] {
            for corner in 0..3 {
                let out = Vec2::from_angle(turn + corner as f32 * TAU / 3.0) * wide + lean * t;
                // Broken off ragged, not cut level.
                let above = if t > 0.0 { high * (0.86 + 0.28 * r(6 + corner)) } else { -0.01 };
                self.point(foot.on(out.x, out.y, above), [0.35 + 0.65 * t, 0.45 + 0.55 * r(9), STRAW, 0.0], [1.0, t]);
            }
        }
        for i in 0..3 {
            let next = (i + 1) % 3;
            self.face([first + i, first + next, first + 3 + i]);
            self.face([first + next, first + 3 + next, first + 3 + i]);
        }
        // Upright sides have no up to turn to, so say which way they face.
        for i in 0..6 {
            let out = Vec2::from_angle(turn + (i % 3) as f32 * TAU / 3.0);
            self.normals[first as usize + i] = [out.x, 0.8, out.y];
        }
        if r(10) < 0.55 {
            let way = Vec2::from_angle(turn + 1.0);
            let long = 0.02 + 0.05 * r(11);
            let hangs = self.positions.len() as u32;
            for (t, w) in [(0.0, 1.0), (1.0, 0.5)] {
                for side in [-1.0, 1.0] {
                    let at = lean + way * long * t * 0.8 + way.perp() * wide * w * side;
                    let above = (high * 0.9 - long * t * (0.2 + 0.7 * r(12))).max(0.006);
                    self.point(foot.on(at.x, at.y, above), [0.9 - 0.3 * t, 0.45 + 0.55 * r(9), STRAW, 0.0], [1.0, t]);
                }
            }
            self.face([hangs, hangs + 1, hangs + 2]);
            self.face([hangs + 1, hangs + 3, hangs + 2]);
        }
    }

    /// A dead blade lying on the ground, any way it fell.
    pub fn straw(&mut self, foot: Footing, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(61).wrapping_add(i));
        let turn = r(0) * TAU;
        let long = 0.10 + 0.20 * r(1);
        let curl = (r(2) - 0.5) * 2.4;
        let first = self.positions.len() as u32;
        let mut at = Vec2::ZERO;
        for joint in 0..4 {
            let t = joint as f32 / 3.0;
            let angle = turn + curl * t;
            let way = Vec2::from_angle(angle);
            if joint > 0 {
                at += way * long / 3.0;
            }
            let above = 0.006 + 0.045 * r(3) * (t * 3.0 + r(4) * 6.0).sin().abs();
            let wide = (0.0017 + 0.0019 * r(5)) * if joint == 3 { 0.3 } else { 1.0 };
            for side in [-1.0, 1.0] {
                let edge = at + way.perp() * wide * side;
                self.point(foot.on(edge.x, edge.y, above), [0.3 + 0.7 * r(3), r(6), STRAW, 0.0], [1.0, t]);
            }
            if joint > 0 {
                let i = first + (joint - 1) * 2;
                self.face([i, i + 1, i + 2]);
                self.face([i + 1, i + 3, i + 2]);
            }
        }
    }

    /// With its middle this high.
    pub fn mesh(mut self, high: f32) -> Mesh {
        for p in &mut self.positions {
            p[1] -= high;
        }
        let normals: Vec<[f32; 3]> =
            self.normals.iter().map(|n| Vec3::from(*n).normalize_or(Vec3::Y).to_array()).collect();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(MeshVertexAttribute { format: VertexFormat::Unorm8x4, ..Mesh::ATTRIBUTE_COLOR }, VertexAttributeValues::Unorm8x4(self.colors))
            .with_inserted_attribute(MeshVertexAttribute { format: VertexFormat::Float16x2, ..Mesh::ATTRIBUTE_UV_0 }, VertexAttributeValues::Float16x2(self.uvs))
            .with_inserted_indices(Indices::U32(self.indices));
        packed(mesh, AttributeQuantization::Unorm8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_are_whole_and_lie_low() {
        for seed in 0..90 {
            let foot = Footing { at: Vec3::new(1.0, 2.0, 3.0), up: Vec3::new(0.3, 0.9, 0.1).normalize() };
            let mut herbs = Herbs::drawn((seed % 3) as u8, seed % 2 == 1);
            herbs.mallow(foot, seed);
            herbs.chickweed(foot, seed);
            herbs.straw(foot, seed);
            herbs.toothed(foot, seed);
            herbs.stub(foot, seed);
            let points = herbs.positions.len();
            assert!(herbs.indices.iter().all(|i| (*i as usize) < points));
            for (p, n) in herbs.positions.iter().zip(&herbs.normals) {
                let from = Vec3::from(*p) - foot.at;
                assert!(from.is_finite() && Vec3::from(*n).is_finite());
                assert!(from.dot(foot.up) < 0.35 && from.length() < 0.7, "{from}");
            }
        }
    }

    #[test]
    fn chickweed_does_not_lie_along_a_grid() {
        // Which way the rims of its patches face: with no grid, 20 degrees of 90 hold 0.22 of them.
        let at = |x: f32, z: f32| Bed::at(x, z, 0.0).chickweed;
        let (mut along, mut all) = (0.0, 0.0);
        for k in 0..160_000 {
            let (x, z) = ((k % 400) as f32 * 0.25 - 50.0, (k / 400) as f32 * 0.25);
            let slope = Vec2::new(at(x + 0.05, z) - at(x - 0.05, z), at(x, z + 0.05) - at(x, z - 0.05));
            let turn = slope.y.atan2(slope.x).to_degrees().rem_euclid(90.0);
            all += slope.length();
            along += if (10.0..80.0).contains(&turn) { 0.0 } else { slope.length() };
        }
        assert!(all > 0.0 && along / all < 0.26, "{} of the rims lie along the grid", along / all);
    }

    #[test]
    fn beds_leave_most_ground_to_the_grass() {
        let spots = (0..10_000).map(|i| Bed::at((i % 100) as f32 * 0.7, (i / 100) as f32 * 0.7, 0.0));
        let taken = spots.filter(|b| b.mallow.max(b.chickweed) > 0.3).count();
        assert!((400..3500).contains(&taken), "{taken} of 10000");
    }
}
