//! What lives in the sea and what it leaves on the beach: eelgrass, kelp,
//! bladderwrack and gutweed; barnacles, limpets, shells; the line of torn weed
//! at the high-water mark. Grown when an area is built, like the grass, on
//! whatever lies in reach of the tide. Built from the photographs in
//! `reference/eelgrass`, `seaweed`, `kelp` and `tideline`.
//!
//! A plant is made twice over: standing in the water, and lying where it falls
//! when the water leaves. Its points are where they stand; the tangent says how
//! far it is from there to where they lie, and how far the swell moves them.
//! `carried` in sea_life.wesl goes from one to the other as the tide does.
//!
//! Colour: how far along the plant (or out from a shell's beak), its own luck,
//! what it is (`What`), and how far across, -1 to 1. Uv: the height of its
//! foot, and how long it is.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::mesh::{AttributeQuantization, Indices, MeshAttributeCompressionError, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use bevy::world_serialization::WorldInstanceReady;

use super::herbs::patchy;
use super::merge::moves;
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use super::tiles::{Land, Plan, Raw};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, FIRST_SPAWN, InArea};
use crate::state::AppState;
use crate::switches::Switches;

/// Nothing grows further than this from where the player starts.
const REACH: f32 = 34.0;
/// The mark of an ordinary high tide with its waves, above the middle level.
const HIGH_WATER: f32 = 0.60;

/// The same numbers stand in sea_life.wesl.
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
enum What {
    Eelgrass = 1,
    /// More of it, drawn only close by.
    EelgrassNear = 2,
    Kelp = 3,
    KelpStalk = 4,
    Wrack = 5,
    Gutweed = 6,
    /// Torn off and thrown up on the beach.
    DeadGrass = 10,
    DeadWrack = 11,
    Cockle = 20,
    Mussel = 21,
    Scallop = 22,
    Razor = 23,
    Snail = 24,
    Chip = 25,
    Limpet = 26,
    Barnacle = 27,
    Starfish = 30,
    Urchin = 31,
}

/// Things drawn from equally far off are drawn together.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Layer {
    Meadow,
    MeadowNear,
    Kelp,
    OnRocks,
    Drift,
    Shells,
    Tiny,
}

impl Layer {
    /// How wide a patch is, and from how far it is drawn. By then the shader has
    /// sunk it out of sight: `gone` in sea_life.wesl.
    fn reach(self) -> (f32, f32) {
        match self {
            Layer::Meadow => (16.0, 27.0),
            Layer::MeadowNear => (10.0, 14.0),
            Layer::Kelp => (20.0, 37.0),
            Layer::OnRocks => (16.0, 27.0),
            Layer::Drift => (16.0, 27.0),
            Layer::Shells => (12.0, 16.0),
            Layer::Tiny => (9.0, 13.5),
        }
    }

    /// Plants under water are drawn after the sea, thinned by what lies over them.
    fn afloat(self) -> bool {
        matches!(self, Layer::Meadow | Layer::MeadowNear | Layer::Kelp | Layer::OnRocks)
    }
}

pub struct SeaLifePlugin;

impl Plugin for SeaLifePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(settle)
            .add_systems(OnEnter(AppState::Building), begin_lagoon)
            .add_systems(Update, grow_lagoon.run_if(in_state(AppState::Playing).and_then(resource_exists::<Lagoon>).and_then(resource_exists::<Land>)));
    }
}

/// The highest thing at every spot: sand, or the boulder on it.
struct Lie {
    corner: Vec2,
    wide: usize,
    top: Vec<f32>,
    rock: Vec<bool>,
}

const CELL: f32 = 0.06;

impl Lie {
    /// So far to each side of the middle.
    fn new(middle: Vec2, reach: f32) -> Self {
        let wide = (2.0 * reach / CELL) as usize + 2;
        Self { corner: middle - reach, wide, top: vec![f32::MIN; wide * wide], rock: vec![false; wide * wide] }
    }

    fn cover(&mut self, corners: [Vec3; 3], rock: bool) {
        let [a, b, c] = corners.map(|p| (p.xz() - self.corner) / CELL);
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-6 {
            return;
        }
        let last = self.wide as f32 - 1.0;
        let (lo, hi) = (a.min(b).min(c).ceil().max(Vec2::ZERO), a.max(b).max(c).floor().min(Vec2::splat(last)));
        for z in lo.y as i32..=hi.y as i32 {
            for x in lo.x as i32..=hi.x as i32 {
                let p = Vec2::new(x as f32, z as f32);
                let (v, w) = ((p - a).perp_dot(c - a) / area, (b - a).perp_dot(p - a) / area);
                if v < -0.001 || w < -0.001 || v + w > 1.001 {
                    continue;
                }
                let y = corners[0].y + (corners[1].y - corners[0].y) * v + (corners[2].y - corners[0].y) * w;
                let i = z as usize * self.wide + x as usize;
                if y > self.top[i] {
                    self.top[i] = y;
                    self.rock[i] = rock;
                }
            }
        }
    }

    fn at(&self, p: Vec2) -> f32 {
        let q = ((p - self.corner) / CELL).clamp(Vec2::ZERO, Vec2::splat(self.wide as f32 - 1.01));
        let (i, f) = (q.floor(), q.fract());
        let k = i.y as usize * self.wide + i.x as usize;
        let near = self.top[k].lerp(self.top[k + 1], f.x);
        near.lerp(self.top[k + self.wide].lerp(self.top[k + self.wide + 1], f.x), f.y)
    }

    fn stony(&self, p: Vec2) -> bool {
        let q = ((p - self.corner) / CELL).round().clamp(Vec2::ZERO, Vec2::splat(self.wide as f32 - 1.0));
        self.rock[q.y as usize * self.wide + q.x as usize]
    }

    fn up(&self, p: Vec2) -> Vec3 {
        let e = CELL;
        let dx = self.at(p + Vec2::X * e) - self.at(p - Vec2::X * e);
        let dz = self.at(p + Vec2::Y * e) - self.at(p - Vec2::Y * e);
        Vec3::new(-dx, 2.0 * e, -dz).normalize_or(Vec3::Y)
    }

    /// Where the next joint of something limp comes to lie, `step` along.
    fn fall(&self, from: Vec3, way: Vec2, step: f32) -> Vec3 {
        let mut ahead = step;
        for _ in 0..4 {
            let to = from.xz() + way * ahead;
            let y = self.at(to);
            // Still under an overhang: hang.
            if y > from.y + step * 0.6 {
                break;
            }
            let long = Vec2::new(ahead, from.y - y).length();
            if long <= step * 1.05 {
                return Vec3::new(to.x, y, to.y);
            }
            ahead *= step / long;
        }
        let to = from.xz() + way * step * 0.08;
        Vec3::new(to.x, from.y - step, to.y)
    }
}

/// Where a joint stands, and where it lies.
#[derive(Clone, Copy)]
struct Joint {
    stands: Vec3,
    lies: Vec3,
    up: Vec3,
}

#[derive(Default)]
struct Bunch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

/// What all points of one plant share.
#[derive(Clone, Copy)]
struct Plant {
    what: What,
    own: f32,
    foot: f32,
    long: f32,
    /// How far its tip moves with the swell, in metres.
    loose: f32,
}

impl Bunch {
    fn next(&self) -> u32 {
        self.positions.len() as u32
    }

    fn point(&mut self, joint: Joint, along: f32, across: f32, plant: Plant) {
        self.positions.push(joint.stands.to_array());
        self.normals.push(joint.up.to_array());
        let lies = joint.lies - joint.stands;
        self.tangents.push([lies.x, lies.y, lies.z, plant.loose * along * along.sqrt()]);
        self.colors.push([along, plant.own, plant.what as u8 as f32, across]);
        self.uvs.push([plant.foot, plant.long]);
    }

    /// A point of something that neither sways nor falls.
    fn still(&mut self, at: Vec3, up: Vec3, along: f32, across: f32, plant: Plant) {
        self.point(Joint { stands: at, lies: at, up }, along, across, plant);
    }

    /// Both edges of a strap at one joint.
    fn edges(&mut self, joint: Joint, stands_across: Vec3, lies_across: Vec3, along: f32, plant: Plant) -> u32 {
        let first = self.next();
        for side in [-1.0, 1.0] {
            let at = Joint { stands: joint.stands + stands_across * side, lies: joint.lies + lies_across * side, up: joint.up };
            self.point(at, along, side, plant);
        }
        first
    }

    fn strip(&mut self, a: u32, b: u32) {
        self.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
    }

    /// Rows of `wide` points, each joined to the next.
    fn sheet(&mut self, first: u32, wide: u32, rows: u32, flip: bool) {
        for row in 0..rows - 1 {
            for k in 0..wide - 1 {
                let i = first + row * wide + k;
                let mut quad = [i, i + 1, i + wide, i + 1, i + wide + 1, i + wide];
                if flip {
                    quad.reverse();
                }
                self.indices.extend(quad);
            }
        }
    }

    /// Turn every point since `first` to face the way its triangles do, and
    /// away from `inside`.
    fn round_off(&mut self, first: u32, from: usize, hint: impl Fn(Vec3) -> Vec3) {
        for i in first as usize..self.positions.len() {
            self.normals[i] = [0.0; 3];
        }
        for tri in self.indices[from..].chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(self.positions[tri[k] as usize]));
            let n = (b - a).cross(c - a);
            let n = n * hint((a + b + c) / 3.0).dot(n).signum();
            for &i in tri {
                self.normals[i as usize] = (Vec3::from(self.normals[i as usize]) + n).to_array();
            }
        }
        for i in first as usize..self.positions.len() {
            self.normals[i] = Vec3::from(self.normals[i]).normalize_or(Vec3::Y).to_array();
        }
    }

    /// One ribbon. It stands along `way`, leaning over as it goes; it lies
    /// along `falls`.
    #[allow(clippy::too_many_arguments)]
    fn ribbon(&mut self, lie: &Lie, middle: Vec3, root: Vec3, way: Vec3, over: Vec3, falls: Vec2, wide: f32, lift: f32, joints: usize, plant: Plant, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(389).wrapping_add(i));
        let step = plant.long / (joints - 1) as f32;
        let (mut stands, mut lies) = (root, root);
        let mut turn = falls.to_angle();
        // Dead ones have curled as they dried.
        let wind = (r(0) - 0.5) * if plant.what == What::DeadGrass { 2.6 } else { 1.1 };
        let facing = Vec2::from_angle(r(1) * TAU);
        let mut last = 0;
        for joint in 0..joints {
            let t = joint as f32 / (joints - 1) as f32;
            if joint > 0 {
                let along = (way + over * t).normalize_or(Vec3::Y);
                stands += along * step;
                turn += wind * 0.5 + (r(2 + joint as u32) - 0.5) * 0.35;
                lies = lie.fall(lies, Vec2::from_angle(turn), step);
            }
            let up = lie.up(lies.xz());
            let on = lies + up * lift * (0.35 + (t * 7.0 + r(9) * 6.0).sin().abs());
            let taper = if joint + 1 == joints { 0.30 } else { 1.0 - 0.25 * t };
            let across = Vec3::new(facing.x, 0.0, facing.y) * wide * taper;
            let flat = Vec2::from_angle(turn).perp() * wide * taper;
            let at = Joint { stands: stands - middle, lies: on - middle, up };
            let now = self.edges(at, across, Vec3::new(flat.x, 0.0, flat.y), t, plant);
            if joint > 0 {
                self.strip(last, now);
            }
            last = now;
        }
    }

    /// Bladderwrack: flat straps that fork, and fork again, all from one
    /// button on the rock. reference/seaweed.
    fn wrack(&mut self, lie: &Lie, middle: Vec3, root: Vec3, out: Vec3, size: f32, what: What, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(241).wrapping_add(i));
        let fronds = if what == What::DeadWrack { 1 } else { 4 + (r(0) * 2.0) as u32 };
        let downhill = Vec2::new(out.x, out.z);
        let own = r(1);
        for frond in 0..fronds {
            let k = 10 + frond * 90;
            let turn = frond as f32 * 2.4 + r(k) * 0.9;
            let away = Vec2::from_angle(turn);
            let falls = (away * (1.0 - downhill.length() * 0.8).max(0.15) + downhill * 1.6).normalize_or(away);
            let step = size * (0.17 + 0.09 * r(k + 1));
            let long = step * 5.6;
            let way = (out * 0.45 + Vec3::Y * 0.9 + Vec3::new(away.x, 0.0, away.y) * 0.75).normalize_or(Vec3::Y);
            let plant = Plant { what, own: (own + 0.25 * r(k + 2)).fract(), foot: root.y, long, loose: long * 0.42 };
            let lift = 0.004 + 0.022 * r(k + 3);
            // Joints still to grow from: where, which way standing and lying, how old.
            let start = Joint { stands: root - middle, lies: root - middle + lie.up(root.xz()) * lift * 0.3, up: out };
            let wide = if what == What::DeadWrack { 0.0050 + 0.0090 * size } else { 0.0100 + 0.0140 * size };
            let side = way.cross(Vec3::new(-away.y, 0.0, away.x)).cross(way).normalize_or(Vec3::X);
            let first = self.edges(start, side * wide * 0.6, Vec3::new(-falls.y, 0.0, falls.x) * wide * 0.6, 0.0, plant);
            let mut tips = vec![(first, root, root, way, falls.to_angle(), 0u32, k + 10)];
            while let Some((from, stands, lies, way, turn, age, luck)) = tips.pop() {
                let forks = age > 0 && r(luck) < if age < 4 { 0.74 } else { 0.35 };
                let ways: &[f32] = if forks { &[-1.0, 1.0] } else { &[0.0] };
                for &fork in ways {
                    let own = luck.wrapping_mul(3).wrapping_add((fork + 2.0) as u32);
                    let bend = fork * (0.36 + 0.20 * r(own)) + (r(own + 40) - 0.5) * if what == What::DeadWrack { 1.3 } else { 0.35 };
                    let way = (way + side * bend + Vec3::Y * 0.10).normalize_or(Vec3::Y);
                    // Even limp, it heads downhill in the end.
                    let steer = Vec2::from_angle(turn + bend) + lie.up(lies.xz()).xz() * 1.7 + Vec2::from_angle(r(own + 160) * TAU) * 0.35;
                    let turn = steer.to_angle();
                    let step = step * (0.8 + 0.4 * r(own + 80));
                    let stands = stands + way * step;
                    let lies = lie.fall(lies, Vec2::from_angle(turn), step);
                    let up = lie.up(lies.xz());
                    let along = (age + 1) as f32 / 6.0;
                    let ends = age >= 4;
                    let w = wide * if ends { 0.45 } else { 1.0 };
                    let at = Joint { stands: stands - middle, lies: lies - middle + up * lift * (0.6 + 0.8 * r(own + 120)), up };
                    let now = self.edges(at, side * w, Vec3::new(-turn.sin(), 0.0, turn.cos()) * w, along, plant);
                    self.strip(from, now);
                    if !ends {
                        tips.push((now, stands, lies, way, turn, age + 1, own));
                    }
                }
            }
        }
    }

    /// Oarweed: a smooth round stalk, and a broad blade torn into long straps.
    /// reference/kelp.
    fn kelp(&mut self, lie: &Lie, middle: Vec3, root: Vec3, tall: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(673).wrapping_add(i));
        let own = r(0);
        let stalk = tall * (0.34 + 0.14 * r(1));
        let lean = Vec3::new(r(2) - 0.5, 0.0, r(3) - 0.5) * 0.5 + Vec3::new(0.05, 0.0, 0.16);
        let falls = r(4) * TAU;
        let plant = Plant { what: What::KelpStalk, own, foot: root.y, long: tall, loose: tall * 0.30 };
        const RINGS: u32 = 7;
        let (mut stands, mut lies) = (root - Vec3::Y * 0.03, root);
        let first = self.next();
        for ring in 0..RINGS {
            let t = ring as f32 / (RINGS - 1) as f32;
            if ring > 0 {
                stands += (Vec3::Y + lean * t).normalize_or(Vec3::Y) * stalk / (RINGS - 1) as f32;
                lies = lie.fall(lies, Vec2::from_angle(falls), stalk / (RINGS - 1) as f32);
            }
            // The holdfast is a fist of roots.
            let thick = if ring == 0 { 0.042 } else { 0.015 - 0.004 * t };
            for corner in 0..=4 {
                let a = corner as f32 * TAU / 4.0;
                let off = Vec3::new(a.cos(), 0.0, a.sin()) * thick;
                let at = Joint { stands: stands + off - middle, lies: lies + off + Vec3::Y * (thick + 0.01) - middle, up: off.normalize_or(Vec3::Y) };
                self.point(at, t * stalk / tall, 0.0, plant);
            }
        }
        self.sheet(first, 5, RINGS, false);
        let straps = 5 + (r(5) * 3.0) as u32;
        let blade = tall - stalk;
        let plant = Plant { what: What::Kelp, ..plant };
        let (hand, hand_lies) = (stands, lies);
        let faces = r(6) * TAU;
        let across = Vec3::new(faces.cos(), 0.0, faces.sin());
        let out = across.cross(Vec3::Y);
        // The palm: one broad sheet, in which the straps lie edge to edge, before it tears.
        let palm = 0.05 + blade * 0.13;
        let bows = 0.5 + 0.7 * r(7);
        let droops = 0.9 + 0.8 * r(8);
        for strap in 0..straps {
            let k = 20 + strap * 11;
            let part = (strap as f32 + 0.5) / straps as f32 * 2.0 - 1.0;
            let long = blade * (0.95 + 0.5 * r(k)) * (1.0 - 0.22 * part * part);
            // Not every tear goes equally deep.
            let torn = 0.26 + 0.20 * r(k + 10);
            let own_way = across * (part * 0.30 + (r(k + 2) - 0.5) * 0.45) + out * (r(k + 3) - 0.5) * 0.7;
            let droop = droops * (0.75 + 0.6 * r(k + 4));
            let stout = 0.95 + 0.45 * r(k + 1);
            let (mut stands, mut lies) = (hand, hand_lies);
            let mut turn = falls + part * 0.7;
            // The line it follows, coarsely; it is drawn through these as a curve.
            const JOINTS: usize = 8;
            let mut line = [(Vec3::ZERO, Vec3::ZERO); JOINTS];
            for (joint, at) in line.iter_mut().enumerate() {
                let t = joint as f32 / (JOINTS - 1) as f32;
                if joint > 0 {
                    let free = rise(torn, torn + 0.4, t);
                    // One sheet has one way and one length, up to where it is torn.
                    let droop = droops + (droop - droops) * free;
                    let long = blade * 1.1 + (long - blade * 1.1) * free;
                    let way = Vec3::Y * (1.0 - droop * t * t) + out * bows * (0.25 + t) + own_way * free * (0.7 + t) + lean * t;
                    stands += way.normalize_or(Vec3::Y) * long / (JOINTS - 1) as f32;
                    turn += (r(k + 5) - 0.5) * 0.45;
                    lies = lie.fall(lies, Vec2::from_angle(turn), long / (JOINTS - 1) as f32);
                }
                let fan = across * part * palm * rise(-0.04, 0.34, t);
                *at = (stands + fan, lies);
            }
            let curve = |t: f32| {
                let x = t * (JOINTS - 1) as f32;
                let i = (x as usize).min(JOINTS - 2);
                let f = x - i as f32;
                let [a, b, c, d] = [i.saturating_sub(1), i, i + 1, (i + 2).min(JOINTS - 1)].map(|j| line[j].0);
                let stands = 0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f);
                (stands, line[i].1.lerp(line[i + 1].1, f))
            };
            const ROWS: u32 = 13;
            let first = self.next();
            for row in 0..ROWS {
                let t = row as f32 / (ROWS - 1) as f32;
                let (stands, lies) = curve(t);
                let ahead = (curve((t + 0.04).min(1.0)).0 - curve((t - 0.04).max(0.0)).0).normalize_or(Vec3::Y);
                // Flat to its own way, or a strap that leans out sideways would be a thread.
                let free = rise(torn, torn + 0.25, t);
                let side = Quat::from_rotation_y((r(k + 6) - 0.5) * 1.8 * t * free) * across;
                let side = across.lerp((side - ahead * side.dot(ahead)).normalize_or(across), free).normalize_or(across);
                let face = side.cross(ahead).normalize_or(out);
                // In the palm as wide as leaves no gap; then its own width, and a tapering end.
                let shared = palm * rise(-0.04, 0.34, t) / straps as f32 * 1.10;
                let w = shared * (1.0 + (stout - 1.0) * free) * (1.0 - 0.86 * rise(0.6, 1.0, t).powf(1.6));
                let up = lie.up(lies.xz());
                let lies_across = Vec3::new(-turn.sin(), 0.0, turn.cos()) * w;
                for edge in [-1.0f32, 0.0, 1.0] {
                    // Hollow along the middle, and its thin edges ripple.
                    let ripple = (t * (11.0 + 7.0 * r(k + 8)) + edge * 1.3 + r(k + 9) * TAU).sin() * 0.34 * edge.abs() - 0.22 * (1.0 - edge.abs());
                    let at = Joint {
                        stands: stands + side * w * edge + face * w * ripple * free - middle,
                        lies: lies + lies_across * edge + up * (0.01 + 0.03 * r(k + 7)) - middle,
                        up,
                    };
                    self.point(at, (stalk + long * t).min(tall) / tall, edge, plant);
                }
            }
            self.sheet(first, 3, ROWS, false);
        }
    }

    /// Half of a cockle, mussel, scallop or razor. `cup` if it lies open side up.
    fn valve(&mut self, foot: Vec3, up: Vec3, what: What, size: f32, cup: bool, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(163).wrapping_add(i));
        let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(r(0) * TAU)
            * Quat::from_rotation_x((r(1) - 0.5) * 0.7) * Quat::from_rotation_z((r(2) - 0.5) * 0.7);
        let (dome, columns, rows) = match what {
            What::Mussel => (0.42, 10, 5),
            What::Scallop => (0.34, 12, 5),
            What::Razor => (0.13, 10, 3),
            _ => (0.62, 12, 5),
        };
        // Half the outline at an angle from the far rim round to the beak.
        let rim = |a: f32| -> Vec2 {
            let (s, c) = a.sin_cos();
            match what {
                // Pointed at the beak, one side straight.
                What::Mussel => Vec2::new(s * (0.50 + 0.16 * c) + 0.10 * (1.0 - c * c), c),
                What::Razor => Vec2::new(s.signum() * s.abs().powf(0.35) * 0.12, c.signum() * c.abs().powf(0.35) + 0.10 * s * s),
                What::Scallop => Vec2::new(s * (1.0 - 0.30 * (0.5 - 0.5 * c).powi(2)), c),
                _ => Vec2::new(s * 1.10 + 0.08 * (1.0 - c), c * 0.92),
            }
        };
        let beak = match what {
            What::Razor => Vec2::new(0.0, -0.6),
            _ => rim(PI) * 0.94,
        };
        let flat = if cup { -1.0 } else { 1.0 };
        // Some of it is under the sand.
        let sunk = if cup { size * dome * (0.80 + 0.20 * r(3)) } else { -size * dome * 0.45 * r(3) * r(4) - 0.001 };
        let plant = Plant { what, own: r(5), foot: foot.y, long: size, loose: 0.0 };
        let (first, from) = (self.next(), self.indices.len());
        for row in 0..rows {
            // Closer together towards the rim, where it curves most.
            let v = (row as f32 / (rows - 1) as f32).powf(0.8);
            for column in 0..=columns {
                let u = column as f32 / columns as f32 * 2.0 - 1.0;
                let edge = rim(u * PI * 0.985);
                let q = beak.lerp(edge, v);
                // Highest a little behind the middle.
                let lofty = if what == What::Razor { 1.0 - (q.x / 0.12).powi(2) } else { (1.0 - v.powi(3)) * (v * 3.2).min(1.0).powf(0.6) + 0.30 * (1.0 - v).powi(2) };
                let ribs = if matches!(what, What::Cockle | What::Scallop) { 1.0 + 0.022 * v * (column as f32 * PI).cos() } else { 1.0 };
                let at = Vec3::new(q.x * ribs, lofty.max(0.0) * dome * flat, -q.y * ribs) * size;
                self.still(foot + up * sunk + turn * at, up, v, u, Plant { own: plant.own, ..plant });
                if cup {
                    // Half a step on says this is the inside.
                    self.colors.last_mut().unwrap()[2] += 0.5;
                }
            }
        }
        self.sheet(first, columns + 1, rows, false);
        if what == What::Scallop {
            // The two ears either side of the beak.
            for side in [-1.0, 1.0] {
                let ear = self.next();
                for (x, z) in [(0.02, 0.98), (0.44, 0.98), (0.40, 0.66), (0.10, 0.70)] {
                    self.still(foot + up * sunk + turn * (Vec3::new(x * side, 0.10 * dome * flat, z) * size), up, 0.35, side * x, plant);
                }
                self.indices.extend([ear, ear + 1, ear + 2, ear, ear + 2, ear + 3]);
            }
        }
        self.round_off(first, from, |_| turn * Vec3::Y);
    }

    /// A periwinkle, or with a taller spire a whelk: a tube wound round itself.
    fn snail(&mut self, foot: Vec3, up: Vec3, size: f32, tall: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(179).wrapping_add(i));
        let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(r(0) * TAU) * Quat::from_rotation_z(0.9 + 0.8 * r(1));
        const RINGS: u32 = 23;
        const SIDES: u32 = 6;
        let plant = Plant { what: What::Snail, own: r(2), foot: foot.y, long: size, loose: 0.0 };
        let (first, from) = (self.next(), self.indices.len());
        let foot = foot + up * size * (0.62 - 0.35 * r(3));
        let axis = |y: f32| foot + turn * Vec3::Y * y;
        for ring in 0..RINGS {
            let a = ring as f32 / (RINGS - 1) as f32;
            // Each turn is so many times the one before, as they grow.
            let grown = 1.9f32.powf((a - 1.0) * 2.9);
            let around = a * 2.9 * TAU;
            let out = Vec3::new(around.cos(), 0.0, around.sin());
            for side in 0..=SIDES {
                let b = side as f32 / SIDES as f32 * TAU;
                let fat = 0.55 * grown;
                let at = out * (0.42 * grown + fat * b.cos()) + Vec3::Y * (tall * (0.75 - 0.9 * grown) + fat * b.sin() * (0.75 + 0.35 * tall));
                self.still(foot + turn * at * size, up, a, side as f32 / SIDES as f32 * 2.0 - 1.0, plant);
            }
        }
        self.sheet(first, SIDES + 1, RINGS, false);
        let down = turn * Vec3::Y;
        self.round_off(first, from, |p| {
            let along = (p - foot).dot(down);
            p - axis(along) + down * 0.2 * size
        });
    }

    /// A broken bit of shell, worn smooth.
    fn chip(&mut self, foot: Vec3, up: Vec3, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(83).wrapping_add(i));
        let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(r(0) * TAU) * Quat::from_rotation_x((r(1) - 0.5) * 0.6);
        let plant = Plant { what: What::Chip, own: r(2), foot: foot.y, long: size, loose: 0.0 };
        let (first, from) = (self.next(), self.indices.len());
        self.still(foot + up * size * 0.30, up, 0.0, 0.0, plant);
        for k in 0..=5 {
            let a = (k % 5) as f32 / 5.0 * TAU;
            let out = size * (0.55 + 0.55 * r(4 + k % 5));
            self.still(foot + turn * Vec3::new(a.cos() * out, 0.0, a.sin() * out * 0.75), up, 1.0, k as f32 / 2.5 - 1.0, plant);
            if k > 0 {
                self.indices.extend([first, first + k + 1, first + k]);
            }
        }
        self.round_off(first, from, |_| up);
    }

    /// Limpets and barnacles: cones on the rock. A barnacle is open on top.
    fn cone(&mut self, foot: Vec3, up: Vec3, what: What, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(59).wrapping_add(i));
        let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(r(0) * TAU);
        let plant = Plant { what, own: r(1), foot: foot.y, long: size, loose: 0.0 };
        let limpet = what == What::Limpet;
        let sides = if limpet { 9 } else { 5 };
        let rings: &[(f32, f32)] = if limpet { &[(1.0, -0.05), (0.60, 0.36), (0.0, 0.62)] } else { &[(1.0, -0.1), (0.52, 0.85), (0.0, 0.42)] };
        let first = self.next();
        for (row, &(wide, high)) in rings.iter().enumerate() {
            for side in 0..=sides {
                let a = side as f32 / sides as f32 * TAU;
                let rough = 0.88 + 0.24 * r(2 + side % sides);
                let out = Vec3::new(a.cos() * wide * rough, 0.0, a.sin() * wide * rough * if limpet { 0.82 } else { 1.0 });
                // The crown of a limpet sits off the middle.
                let off = if limpet { Vec3::X * 0.12 * row as f32 } else { Vec3::ZERO };
                let faces = turn * (out + Vec3::Y * if wide == 0.0 { 1.0 } else { 0.7 });
                self.still(foot + turn * (out + off + Vec3::Y * high) * size, faces.normalize_or(up), row as f32 / 2.0, side as f32 / sides as f32 * 2.0 - 1.0, plant);
            }
        }
        self.sheet(first, sides + 1, 3, true);
    }

    fn starfish(&mut self, lie: &Lie, middle: Vec3, at: Vec2, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(97).wrapping_add(i));
        let turn = r(0) * TAU;
        let plant = Plant { what: What::Starfish, own: r(1), foot: lie.at(at), long: size, loose: 0.0 };
        let (first, from) = (self.next(), self.indices.len());
        let on = |p: Vec2, high: f32| Vec3::new(p.x, lie.at(p) + high, p.y) - middle;
        for arm in 0..5 {
            let start = self.next();
            let mut a = turn + arm as f32 * TAU / 5.0 + (r(2 + arm) - 0.5) * 0.2;
            let curl = (r(8 + arm) - 0.5) * 0.9;
            let mut p = at;
            for joint in 0..6 {
                let t = joint as f32 / 5.0;
                if joint > 0 {
                    a += curl / 5.0;
                    p += Vec2::from_angle(a) * size / 5.0;
                }
                let wide = size * [0.30, 0.215, 0.155, 0.115, 0.075, 0.015][joint];
                let high = size * [0.17, 0.15, 0.12, 0.09, 0.065, 0.02][joint];
                let side = Vec2::from_angle(a).perp();
                for (across, h) in [(-1.0, 0.0), (-0.6, 0.72), (0.0, 1.0), (0.6, 0.72), (1.0, 0.0f32)] {
                    let s = if joint == 0 { across * 0.72 } else { across };
                    self.still(on(p + side * wide * s, high * h - 0.002), Vec3::Y, t, across, plant);
                }
            }
            self.sheet(start, 5, 6, false);
        }
        self.round_off(first, from, |_| Vec3::Y);
    }

    fn urchin(&mut self, foot: Vec3, up: Vec3, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(101).wrapping_add(i));
        let plant = Plant { what: What::Urchin, own: r(0), foot: foot.y, long: size, loose: 0.0 };
        let (first, from) = (self.next(), self.indices.len());
        let heart = foot + up * size * 0.45;
        for row in 0..5 {
            let b = row as f32 / 4.0 * 1.9;
            for k in 0..=10 {
                let a = k as f32 / 10.0 * TAU;
                let out = Vec3::new(b.sin() * a.cos(), b.cos() * 0.75, b.sin() * a.sin());
                self.still(heart + out * size, out, 0.0, 0.0, plant);
            }
        }
        self.sheet(first, 11, 5, false);
        self.round_off(first, from, |p| p - heart);
        for spine in 0..110 {
            // Evenly over a ball.
            let y = 1.0 - (spine as f32 + 0.5) / 110.0 * 1.35;
            let a = spine as f32 * 2.399_963;
            let flat = (1.0 - y * y).max(0.0).sqrt();
            let out = (Vec3::new(a.cos() * flat, y, a.sin() * flat) + (Vec3::new(r(spine * 3 + 5), r(spine * 3 + 6), r(spine * 3 + 7)) - 0.5) * 0.3).normalize_or(Vec3::Y);
            let across = out.cross(Vec3::new(0.3, 0.5, 0.8)).normalize_or(Vec3::X) * size * 0.035;
            let base = heart + out * Vec3::new(1.0, 0.75, 1.0) * size * 0.94;
            let i = self.next();
            self.still(base - across, out, 0.35, -1.0, plant);
            self.still(base + across, out, 0.35, 1.0, plant);
            self.still(base + out * size * (0.45 + 0.25 * r(spine * 3 + 8)), out, 1.0, 0.0, plant);
            self.indices.extend([i, i + 1, i + 2]);
        }
    }

    /// Packed small: there are more than a million points, and an ordinary
    /// computer has to keep them all.
    fn mesh(self, afloat: bool) -> Result<Mesh, MeshAttributeCompressionError> {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices));
        // Not the positions: Bevy 0.20 forgets how to unpack them (`packed` in
        // grass.rs), and a whole patch is drawn in one spot.
        mesh.compress_normals()?.quantize_colors(AttributeQuantization::Float16)?.compress_indices();
        mesh.quantize_float32_attribute(Mesh::ATTRIBUTE_UV_0, AttributeQuantization::Float16)?;
        if afloat {
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents);
            mesh.quantize_float32_attribute(Mesh::ATTRIBUTE_TANGENT, AttributeQuantization::Float16)?;
        }
        Ok(mesh)
    }
}

/// Everything growing, by layer and patch.
#[derive(Default)]
struct Grown(HashMap<(Layer, i32, i32), Bunch>);

impl Grown {
    /// The bunch this spot belongs to, and the middle of its patch.
    fn at(&mut self, layer: Layer, p: Vec3) -> (&mut Bunch, Vec3) {
        let (wide, _) = layer.reach();
        let (x, z) = ((p.x / wide).floor(), (p.z / wide).floor());
        let middle = Vec3::new(x + 0.5, 0.0, z + 0.5) * wide;
        (self.0.entry((layer, x as i32, z as i32)).or_default(), middle)
    }
}

/// A triangle of something fixed.
struct Face {
    corners: [Vec3; 3],
    up: Vec3,
    size: f32,
    seed: u32,
}

impl Face {
    fn new(corners: [Vec3; 3], seed: u32) -> Self {
        let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        Self { corners, up: n.normalize_or(Vec3::Y), size: n.length() * 0.5, seed }
    }

    fn heart(&self) -> Vec3 {
        (self.corners[0] + self.corners[1] + self.corners[2]) / 3.0
    }

    /// Up to so many to a square metre, where `likes`, 0 to 1, says they grow.
    /// Faces are half a metre wide, so every spot is asked about by itself.
    fn sow(&self, each: f32, salt: u32, likes: impl Fn(Vec3) -> f32, mut plant: impl FnMut(Vec3, u32)) {
        let salt = self.seed.wrapping_mul(1024).wrapping_add(salt.wrapping_mul(0x9E37_79B1));
        for k in 0..(self.size * each + pseudo_rand(salt)) as u32 {
            let s = salt.wrapping_add(k * 5 + 1);
            let (mut u, mut v) = (pseudo_rand(s), pseudo_rand(s.wrapping_add(1)));
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let [a, b, c] = self.corners;
            let spot = a + (b - a) * u + (c - a) * v;
            if pseudo_rand(s.wrapping_add(2)) < likes(spot) {
                plant(spot, s);
            }
        }
    }
}

fn rise(from: f32, to: f32, x: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// Weed keeps to a few grounds of its own, and leaves the rest of the shore bare:
/// how much this is one of them, 0 to 1. `wide` is their size in metres, `share`
/// roughly how much of the shore they take.
fn ground_for(p: Vec3, wide: f32, share: f32, seed: u32) -> f32 {
    // Half of `patchy` lies above 0.5, and nearly all between 0.15 and 0.85.
    let from = 0.5 + (0.5 - share) * 0.62;
    let edge = (patchy(p.x / 1.3, p.z / 1.3, seed + 1) - 0.5) * 0.10;
    rise(from - 0.03, from + 0.05, patchy(p.x / wide, p.z / wide, seed) + edge)
}

/// Eelgrass likes sand that is always under water, out past where the waves
/// break, which would tear it up; oarweed
/// stands in companies further out.
/// In calm water, `sheltered`, it comes further up, grows in wider beds, and there is no oarweed.
fn on_the_bed(grown: &mut Grown, lie: &Lie, face: &Face, sea: f32, sheltered: bool) {
    if !(-4.5..-0.2).contains(&(face.heart().y - sea)) {
        return;
    }
    let meadow = |p: Vec3| {
        if lie.stony(p.xz()) {
            return 0.0;
        }
        let high = p.y - sea;
        let company = patchy(p.x / 4.6 + 3.0, p.z / 3.6, 61) * 0.72 + patchy(p.x / 1.1, p.z / 1.1, 67) * 0.28;
        rise(0.44, 0.54, company) * if sheltered { rise(-0.55, -0.9, high) * ground_for(p, 13.0, 0.42, 151) } else { rise(-0.72, -1.10, high) * rise(-2.5, -1.9, high) * ground_for(p, 11.0, 0.15, 151) }
    };
    let falls = Vec2::new(0.35, -1.0).normalize();
    for (layer, what, each) in [(Layer::Meadow, What::Eelgrass, 27.0), (Layer::MeadowNear, What::EelgrassNear, 32.0)] {
        face.sow(each, what as u32, meadow, |root, s| {
            let r = |i: u32| pseudo_rand(s.wrapping_mul(311).wrapping_add(i));
            let root = Vec3::new(root.x, lie.at(root.xz()) - 0.01, root.z);
            let (bunch, middle) = grown.at(layer, root);
            // Taller where it is deeper, and in the thick of it.
            let tall = (0.26 + 0.34 * rise(-0.3, -1.6, root.y - sea)) * (0.55 + 0.45 * meadow(root)) * (0.75 + 0.5 * r(0));
            let lean = Vec3::new(r(1) - 0.5, 0.0, r(2) - 0.5) * 0.5;
            for blade in 0..3 + (r(3) * 2.0) as u32 {
                let k = 10 + blade * 8;
                let fan = Vec2::from_angle(blade as f32 * 2.6 + r(k) * 2.0);
                let long = tall * (0.65 + 0.7 * r(k + 1));
                let plant = Plant { what, own: r(k + 2), foot: root.y, long, loose: long * 0.55 };
                let way = Vec3::Y + lean + Vec3::new(fan.x, 0.0, fan.y) * 0.16;
                let over = Vec3::new(fan.x, 0.0, fan.y) * 0.55 * r(k + 3) + Vec3::new(0.10, 0.0, 0.42);
                let falls = Vec2::from_angle((r(k + 4) - 0.5) * 0.8 + (patchy(root.x / 1.4, root.z / 1.4, 137) - 0.5) * 1.6).rotate(falls);
                bunch.ribbon(lie, middle, root, way, over, falls, 0.0056 + 0.0034 * r(k + 5), 0.003 + 0.018 * r(k + 6), 5, plant, s.wrapping_add(blade));
            }
        });
    }
    if sheltered {
        return;
    }
    let forest = |p: Vec3| {
        let high = p.y - sea;
        ground_for(p, 9.0, 0.09, 157) * rise(0.44, 0.58, patchy(p.x / 3.4 + 20.0, p.z / 3.4, 71)) * rise(-1.7, -2.2, high) * rise(-4.2, -3.4, high)
    };
    face.sow(3.2, 7, forest, |root, s| {
        let (bunch, middle) = grown.at(Layer::Kelp, root);
        let tall = ((sea - root.y - 0.45) * (0.62 + 0.42 * pseudo_rand(s ^ 77))).clamp(0.6, 2.5);
        bunch.kelp(lie, middle, root, tall, s);
    });
}

/// Boulders and posts, by how high above the sea bed's middle level they reach.
fn on_hard_things(grown: &mut Grown, lie: &Lie, face: &Face, sea: f32, post: bool) {
    let heart = face.heart();
    if face.up.y < -0.25 || !(-3.2..0.9).contains(&(heart.y - sea)) {
        return;
    }
    // Buried, or under another stone.
    let buried = |p: Vec3| !post && (lie.at(p.xz()) > p.y + if face.up.y > 0.3 { 0.12 } else { 0.8 });
    // Fewer where nobody can look at them closely.
    let nearer = 1.0 - 0.65 * rise(17.0, 24.0, (heart.xz() - lie.corner - REACH).length());
    let wrack = |p: Vec3| {
        let high = p.y - sea;
        if buried(p) { 0.0 } else { rise(0.26, 0.02, high) * rise(-1.5, -0.8, high) * rise(0.36, 0.54, patchy(p.x / 0.75 + p.y, p.z / 0.75, 73)) * ground_for(p, 5.5, 0.34, 163) }
    };
    face.sow(if post { 24.0 } else { 21.0 } * nearer, 11, wrack, |root, s| {
        let (bunch, middle) = grown.at(Layer::OnRocks, root);
        let size = (0.16 + 0.24 * pseudo_rand(s ^ 5)) * (0.55 + 0.45 * rise(0.35, -0.3, root.y - sea));
        bunch.wrack(lie, middle, root, face.up, size, What::Wrack, s);
    });
    // Gutweed above the wrack and in its gaps, bright green.
    let green = |p: Vec3| {
        let high = p.y - sea;
        if buried(p) { 0.0 } else { rise(0.44, 0.15, high) * rise(-0.9, -0.3, high) * rise(0.55, 0.70, patchy(p.x / 0.55 + 9.0, p.z / 0.55 + p.y, 79)) * ground_for(p, 4.5, 0.36, 167) }
    };
    face.sow(if post { 90.0 } else { 75.0 } * nearer, 13, green, |root, s| {
        let r = |i: u32| pseudo_rand(s.wrapping_mul(47).wrapping_add(i));
        let (bunch, middle) = grown.at(Layer::OnRocks, root);
        for thread in 0..12 {
            let k = 5 + thread * 7;
            let away = Vec2::from_angle(thread as f32 * 2.4 + r(k));
            let long = 0.04 + 0.11 * r(k + 1);
            let plant = Plant { what: What::Gutweed, own: r(k + 2), foot: root.y, long, loose: long * 0.6 };
            let way = face.up * 0.6 + Vec3::Y * 0.7 + Vec3::new(away.x, 0.0, away.y) * 0.6;
            let falls = (away * 0.35 + face.up.xz() * 1.5).normalize_or(away);
            let flat = Vec3::new(away.x, 0.0, away.y);
            let spot = root + (flat - face.up * flat.dot(face.up)) * (0.004 + 0.045 * r(k + 5));
            bunch.ribbon(lie, middle, spot, way, Vec3::new(away.x, 0.3, away.y) * 0.5, falls, 0.0022 + 0.0030 * r(k + 3), 0.001 + 0.004 * r(k + 4), 4, plant, s.wrapping_add(thread));
        }
    });
    // Barnacles crowd in blotches, thickest in the middle; limpets sit alone.
    let crowd = |p: Vec3| {
        let high = p.y - sea;
        let blotch = patchy(p.x / 0.17 + p.y * 3.0, p.z / 0.17 + p.y * 2.0, 83) * 0.55 + patchy(p.x / 0.8 + p.y, p.z / 0.8, 89) * 0.45;
        if buried(p) { 0.0 } else { rise(0.55, 0.40, high) * rise(-0.75, -0.45, high) * rise(0.58, 0.76, blotch).powi(2) }
    };
    face.sow(1700.0 * nearer * nearer, 17, crowd, |root, s| {
        let (bunch, middle) = grown.at(Layer::Tiny, root);
        let size = 0.0030 + 0.0048 * pseudo_rand(s ^ 3) * pseudo_rand(s ^ 9);
        bunch.cone(root - middle, face.up, What::Barnacle, size, s);
    });
    let alone = |p: Vec3| if buried(p) { 0.0 } else { rise(0.45, 0.30, p.y - sea) * rise(-0.8, -0.5, p.y - sea) };
    face.sow(9.0, 19, alone, |root, s| {
        let (bunch, middle) = grown.at(Layer::Tiny, root);
        bunch.cone(root - middle, face.up, What::Limpet, 0.010 + 0.012 * pseudo_rand(s ^ 3), s);
    });
    // Oarweed holds on to stone where it can.
    if face.up.y > 0.4 {
        face.sow(3.0, 23, |p| rise(-1.15, -1.5, p.y - sea) * ground_for(p, 6.0, 0.18, 173), |root, s| {
            let (bunch, middle) = grown.at(Layer::Kelp, root);
            bunch.kelp(lie, middle, root, ((sea - root.y - 0.35) * (0.7 + 0.35 * pseudo_rand(s ^ 77))).clamp(0.5, 2.3), s);
        });
    }
}

/// How much torn weed lies at a spot, 0 to 1. Most of it is in one wandering
/// line, at the mark of the last high tide; an older, thinner one lies above.
fn cast_up(p: Vec3, sea: f32) -> f32 {
    let high = p.y - sea - wander(p);
    if !(HIGH_WATER - 0.2..HIGH_WATER + 0.4).contains(&high) {
        return 0.0;
    }
    // The line is thick here and gone there, and all of it is tangles.
    let heaped = rise(0.34, 0.60, patchy(p.x / 1.9 + 7.0, p.z / 1.9, 103));
    let tangle = 0.10 + 0.90 * rise(0.38, 0.58, patchy(p.x / 0.26, p.z / 0.26, 127) * 0.65 + patchy(p.x / 0.7, p.z / 0.7, 131) * 0.35);
    let old = rise(0.50, 0.68, patchy(p.x / 1.5 + 30.0, p.z / 1.5, 107)) * 0.22;
    (line(high, HIGH_WATER, 0.055) * heaped + line(high, HIGH_WATER + 0.21, 0.035) * old) * tangle * ground_for(p, 6.5, 0.36, 179)
}

fn line(high: f32, at: f32, wide: f32) -> f32 {
    (-((high - at) / wide).powi(2)).exp()
}

fn wander(p: Vec3) -> f32 {
    (patchy(p.x / 3.1, p.z / 3.1, 97) - 0.5) * 0.16 + (patchy(p.x / 0.7, p.z / 0.7, 101) - 0.5) * 0.08
}

fn along_the_tide(grown: &mut Grown, lie: &Lie, face: &Face, sea: f32) {
    let heart = face.heart();
    if face.up.y < 0.75 || !(-2.1..1.3).contains(&(heart.y - sea)) {
        return;
    }
    let open = |p: Vec3| if lie.stony(p.xz()) { 0.0 } else { 1.0 };
    let laid = |p: Vec3| Vec3::new(p.x, lie.at(p.xz()), p.z);
    if heart.y - sea > 0.2 {
        let weed = |p: Vec3| cast_up(p, sea) * open(p);
        face.sow(2900.0, 29, weed, |root, s| {
            let r = |i: u32| pseudo_rand(s.wrapping_mul(53).wrapping_add(i));
            let (bunch, middle) = grown.at(Layer::Drift, root);
            let long = 0.05 + 0.30 * r(0) * r(1);
            let plant = Plant { what: What::DeadGrass, own: r(2), foot: root.y, long, loose: 0.0 };
            // It lies along the shore, where the edge of the wave let go of it.
            let along = Vec2::new(-face.up.z, face.up.x).normalize_or(Vec2::X) * if r(3) < 0.5 { 1.0 } else { -1.0 };
            let falls = Vec2::from_angle((r(4) - 0.5) * 2.6).rotate(along);
            let lift = 0.002 + 0.055 * r(5) * r(6) * weed(root);
            bunch.dead_ribbon(lie, middle, root, falls, 0.0020 + 0.0034 * r(7), lift, plant, s);
        });
        face.sow(60.0, 31, weed, |root, s| {
            let (bunch, middle) = grown.at(Layer::Drift, root);
            let from = bunch.positions.len();
            bunch.wrack(lie, middle, laid(root), Vec3::Y, 0.10 + 0.14 * pseudo_rand(s ^ 5), What::DeadWrack, s);
            bunch.lay_down(from);
        });
    }
    // Shells, in drifts: thickest in the line, a scatter below it, pockets on
    // the bed.
    let shells = |p: Vec3| {
        let high = p.y - sea - wander(p);
        let drift = rise(0.48, 0.75, patchy(p.x / 1.1 + 3.0, p.z / 1.1, 109));
        let clump = rise(0.50, 0.85, patchy(p.x / 0.30, p.z / 0.30, 113));
        let strand = line(high, HIGH_WATER - 0.12, 0.07) * (0.12 + 0.88 * drift) * (0.25 + 0.75 * clump);
        let slope = rise(-0.75, -0.2, high) * rise(HIGH_WATER + 0.1, 0.35, high) * (0.02 + 0.55 * drift * clump);
        let bed = rise(-0.5, -0.8, high) * rise(-2.0, -1.4, high) * drift * clump * 0.4;
        (strand + slope + bed) * open(p)
    };
    face.sow(260.0, 37, shells, |root, s| {
        let (bunch, middle) = grown.at(Layer::Tiny, root);
        bunch.chip(laid(root) - middle, face.up, 0.004 + 0.008 * pseudo_rand(s ^ 21), s);
    });
    face.sow(85.0, 41, shells, |root, s| {
        let r = |i: u32| pseudo_rand(s.wrapping_mul(43).wrapping_add(i));
        let (bunch, middle) = grown.at(Layer::Shells, root);
        let spot = laid(root) - middle;
        let cup = r(0) < 0.27;
        let size = 0.75 + 0.65 * r(1);
        match r(2) {
            x if x < 0.50 => bunch.valve(spot, face.up, What::Cockle, 0.019 * size, cup, s),
            x if x < 0.72 => bunch.valve(spot, face.up, What::Mussel, 0.027 * size, cup, s),
            x if x < 0.79 => bunch.valve(spot, face.up, What::Razor, 0.060 * size, cup, s),
            x if x < 0.86 => bunch.valve(spot, face.up, What::Scallop, 0.036 * size, cup, s),
            x if x < 0.96 => bunch.snail(spot, face.up, 0.0105 * size, 1.0, s),
            _ => bunch.snail(spot, face.up, 0.020 * size, 2.1, s),
        }
    });
    let shallow = |p: Vec3| if (-1.7..-0.35).contains(&(p.y - sea)) { open(p) } else { 0.0 };
    face.sow(0.055, 43, shallow, |root, s| {
        let (bunch, middle) = grown.at(Layer::Shells, root);
        bunch.starfish(lie, middle, root.xz(), 0.065 + 0.05 * pseudo_rand(s ^ 3), s);
    });
    face.sow(0.03, 47, shallow, |root, s| {
        let (bunch, middle) = grown.at(Layer::Shells, root);
        bunch.urchin(laid(root) - middle, face.up, 0.034 + 0.015 * pseudo_rand(s ^ 3), s);
    });
}

impl Bunch {
    #[allow(clippy::too_many_arguments)]
    fn dead_ribbon(&mut self, lie: &Lie, middle: Vec3, root: Vec3, falls: Vec2, wide: f32, lift: f32, plant: Plant, seed: u32) {
        let from = self.positions.len();
        let on = Vec3::new(root.x, lie.at(root.xz()), root.z);
        self.ribbon(lie, middle, on, Vec3::Y, Vec3::ZERO, falls, wide, lift, 5, plant, seed);
        self.lay_down(from);
        // What lies deep in the heap is dark: the shader asks how high this is.
        for uv in &mut self.uvs[from..] {
            uv[1] = lift;
        }
    }

    /// Dead things lie for good.
    fn lay_down(&mut self, from: usize) {
        for i in from..self.positions.len() {
            let [x, y, z, _] = self.tangents[i];
            self.positions[i] = (Vec3::from(self.positions[i]) + Vec3::new(x, y, z)).to_array();
            self.tangents[i] = [0.0; 4];
        }
    }
}

fn settle(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    placed: Query<&Transform>,
    parts: Query<(&Mesh3d, &GltfMaterialName)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
) {
    let Some(sea) = area.def.water_level_y else { return };
    let begin = bevy::platform::time::Instant::now();
    let middle = area.layout.spawns.get(FIRST_SPAWN).map_or(Vec2::ZERO, |s| Vec3::from(s.pos).xz());
    let near = |p: Vec3| (p.xz() - middle).abs().max_element() < REACH - 1.0;
    let (mut sand, mut stone, mut posts) = (vec![], vec![], vec![]);
    let mut lie = Lie::new(middle, REACH);
    for part in children.iter_descendants(ready.entity) {
        let Ok((mesh, material)) = parts.get(part) else { continue };
        let Ok(parent) = parents.get(part) else { continue };
        let name = names.get(parent.parent()).map_or("", |n| n.as_str());
        let to = match material.0.as_str() {
            "Land" if name == "Ground" => &mut sand,
            "Rock" => &mut stone,
            // The posts of the dock, not the boat tied to it.
            "PBR_DarkTimber" if name.contains("Dock") => &mut posts,
            _ => continue,
        };
        if moves(&area, name) {
            continue;
        }
        let Some(mesh) = meshes.get(&mesh.0) else { continue };
        let (Some(points), Some(indices)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()), mesh.indices()) else { continue };
        // Nothing has told the parts where they are yet, so ask up the tree.
        let mut at = placed.get(part).map_or(Mat4::IDENTITY, |t| t.to_matrix());
        let mut above = part;
        while above != ready.entity {
            let Ok(up) = parents.get(above) else { break };
            above = up.parent();
            at = placed.get(above).map_or(Mat4::IDENTITY, |t| t.to_matrix()) * at;
        }
        if name != "Ground" && !near(at.w_axis.truncate()) && material.0 == "Rock" {
            continue;
        }
        let corners: Vec<usize> = indices.iter().collect();
        for tri in corners.chunks_exact(3) {
            let corners = [0, 1, 2].map(|k| at.transform_point3(Vec3::from(points[tri[k]])));
            let low = corners[0].y.min(corners[1].y).min(corners[2].y) - sea;
            let high = corners[0].y.max(corners[1].y).max(corners[2].y) - sea;
            if corners.into_iter().all(near) && low < 1.6 && high > -5.0 {
                to.push(Face::new(corners, to.len() as u32));
            }
        }
    }
    for (faces, rock) in [(&sand, false), (&stone, true)] {
        for face in faces.iter() {
            lie.cover(face.corners, rock);
        }
    }
    let mut grown = Grown::default();
    for face in &sand {
        on_the_bed(&mut grown, &lie, face, sea, false);
        along_the_tide(&mut grown, &lie, face, sea);
    }
    for (faces, post) in [(&stone, false), (&posts, true)] {
        for face in faces.iter().flat_map(small_enough) {
            on_hard_things(&mut grown, &lie, &face, sea, post);
        }
    }

    let paints = paints(&mut painted, &area);
    for patch in pack(grown) {
        show(&mut commands, &mut meshes, &paints, patch, Vec3::ZERO);
    }
    info!("sea life took {:?}", begin.elapsed());
}

/// What it is painted with: what floats in the water, and what lies on the shore.
struct Paints {
    water: Handle<Painted>,
    shore: Handle<Painted>,
}

fn paints(painted: &mut Assets<Painted>, area: &CurrentArea) -> Paints {
    let mut paint = |afloat: bool| {
        let base = StandardMaterial {
            fog_enabled: false,
            cull_mode: None,
            double_sided: false,
            alpha_mode: if afloat { AlphaMode::Blend } else { AlphaMode::Opaque },
            ..default()
        };
        painted.add(Painted { base, extension: PaintedLight::new(area, if afloat { Kind::SeaPlant } else { Kind::Shore }) })
    };
    Paints { water: paint(true), shore: paint(false) }
}

/// One patch, ready to be drawn.
struct Patch {
    layer: Layer,
    /// In the world, not where it is drawn now.
    middle: Vec3,
    points: usize,
    mesh: Mesh,
}

fn pack(grown: Grown) -> Vec<Patch> {
    let mut count: HashMap<Layer, (usize, usize)> = default();
    let mut patches = vec![];
    for ((layer, x, z), bunch) in grown.0 {
        let points = bunch.positions.len();
        let sum = count.entry(layer).or_default();
        *sum = (sum.0 + 1, sum.1 + points);
        match bunch.mesh(layer.afloat()) {
            Ok(mesh) => patches.push(Patch { layer, middle: Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * layer.reach().0, points, mesh }),
            Err(why) => error!("a patch of sea life would not pack: {why}"),
        }
    }
    for (layer, what) in [
        (Layer::Meadow, "eelgrass"), (Layer::MeadowNear, "eelgrass close by"), (Layer::Kelp, "kelp"), (Layer::OnRocks, "weed on rocks"),
        (Layer::Drift, "wrack line"), (Layer::Shells, "shells"), (Layer::Tiny, "chips and barnacles"),
    ] {
        let Some((patches, points)) = count.get(&layer) else { continue };
        info!("{what}: {points} points in {patches} patches");
    }
    patches
}

/// `moved` is from the world to where it is drawn now.
fn show(commands: &mut Commands, meshes: &mut Assets<Mesh>, paints: &Paints, patch: Patch, moved: Vec3) {
    commands.spawn((
        (InArea, Layer::Plants),
        NotShadowCaster,
        Mesh3d(meshes.add(patch.mesh)),
        MeshMaterial3d(if patch.layer.afloat() { paints.water.clone() } else { paints.shore.clone() }),
        Transform::from_translation(patch.middle + moved),
        VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, patch.layer.reach().1) },
    ));
}

/// The lagoon of the island: its bed is in tiles, so it cannot be grown before they have come. The middle, x and z, and how far to each side.
const LAGOON: (Vec2, f32) = (Vec2::new(166.0, 147.0), 52.0);

/// Points of it handed to the graphics card in one picture. All four and a half million at once held one up for a quarter of a second.
const HANDED: usize = 160_000;

/// Eelgrass there: waiting for the bed, then on its way on another thread, then put down a few patches at a time.
#[derive(Resource)]
enum Lagoon {
    Waiting,
    Growing(Task<Vec<Patch>>),
    Coming(Vec<Patch>, Paints),
}

fn begin_lagoon(mut commands: Commands, area: Res<CurrentArea>) {
    commands.remove_resource::<Lagoon>();
    if area.id == "island_cove" {
        commands.insert_resource(Lagoon::Waiting);
    }
}

#[allow(clippy::too_many_arguments)]
fn grow_lagoon(
    mut commands: Commands,
    mut lagoon: ResMut<Lagoon>,
    (land, plans, raws): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>),
    (origin, switches): (Res<Origin>, Res<Switches>),
    area: Res<CurrentArea>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let Some(sea) = area.def.water_level_y else { return };
    match &mut *lagoon {
        Lagoon::Growing(task) => {
            if let Some(patches) = check_ready(task) {
                *lagoon = Lagoon::Coming(patches, paints(&mut painted, &area));
            }
            return;
        }
        Lagoon::Coming(patches, paints) => {
            let to = origin.here(IVec2::ZERO);
            let mut handed = 0;
            while handed < HANDED {
                let Some(patch) = patches.pop() else {
                    commands.remove_resource::<Lagoon>();
                    return;
                };
                handed += patch.points;
                show(&mut commands, &mut meshes, paints, patch, Vec3::new(to.x, 0.0, to.y));
            }
            return;
        }
        Lagoon::Waiting => {}
    }
    let Some(plan) = plans.get(&land.plan) else { return };
    let (middle, half) = LAGOON;
    // Its rim says whether all has come; only then is every step of it asked for.
    if (0..16).any(|i| land.spot(plan, &raws, middle + Vec2::new((i % 4) as f32 / 1.5 - 1.0, (i / 4) as f32 / 1.5 - 1.0) * half).is_none()) {
        return;
    }
    const STEP: f32 = 0.5;
    let shells = switches.on("lagoon_shells");
    let many = (half * 2.0 / STEP) as usize + 1;
    let place = move |i: usize, j: usize| middle - half + Vec2::new(i as f32, j as f32) * STEP;
    let Some(high) = (0..many * many).map(|k| Some(land.spot(plan, &raws, place(k % many, k / many))?.high)).collect::<Option<Vec<f32>>>() else { return };
    *lagoon = Lagoon::Growing(AsyncComputeTaskPool::get().spawn(async move {
        let mut lie = Lie::new(middle, half);
        let mut faces = vec![];
        for j in 0..many - 1 {
            for i in 0..many - 1 {
                let p = |i: usize, j: usize| { let at = place(i, j); Vec3::new(at.x, high[j * many + i], at.y) };
                let [a, b, c, d] = [p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)];
                for (k, corners) in [[a, b, c], [a, c, d]].into_iter().enumerate() {
                    if corners.iter().any(|p| p.y < sea + if shells { 1.3 } else { 0.0 }) {
                        lie.cover(corners, false);
                        faces.push(Face::new(corners, ((j * many + i) * 2 + k) as u32 ^ 0x1A60_0000));
                    }
                }
            }
        }
        let mut grown = Grown::default();
        for f in &faces {
            if f.corners.iter().any(|p| p.y < sea) {
                on_the_bed(&mut grown, &lie, f, sea, true);
            }
            // What the tide leaves on its sand: shells, and a thin line of weed.
            if shells {
                along_the_tide(&mut grown, &lie, f, sea);
            }
        }
        pack(grown)
    }));
}

/// Posts are modelled in long faces; cut them up so that each piece knows how
/// deep it is.
fn small_enough(face: &Face) -> Vec<Face> {
    let mut whole = vec![face.corners];
    let mut done = vec![];
    while let Some([a, b, c]) = whole.pop() {
        let sides = [(a, b, c), (b, c, a), (c, a, b)];
        let (p, q, far) = sides.into_iter().max_by(|x, y| x.0.distance_squared(x.1).total_cmp(&y.0.distance_squared(y.1))).unwrap();
        if p.distance_squared(q) > 0.09 && done.len() + whole.len() < 400 {
            let half = (p + q) * 0.5;
            whole.extend([[p, half, far], [half, q, far]]);
        } else {
            done.push(Face::new([p, q, far], face.seed.wrapping_mul(401).wrapping_add(done.len() as u32)));
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_of_the_shore_is_bare() {
        for (wide, share, seed) in [(11.0, 0.15, 151), (9.0, 0.09, 157), (5.5, 0.34, 163), (4.5, 0.36, 167), (6.0, 0.18, 173), (6.5, 0.36, 179)] {
            let spots = (0..200).flat_map(|x| (0..200).map(move |z| Vec3::new(x as f32 * 2.0 - 200.0, 0.0, z as f32 * 2.0 - 200.0)));
            let grown = spots.map(|p| ground_for(p, wide, share, seed)).sum::<f32>() / 40000.0;
            println!("asked {share}, got {grown:.3}");
            assert!((grown - share).abs() < 0.09, "{grown} of the shore is weed, not {share}");
        }
    }


    fn beach() -> Lie {
        let mut lie = Lie::new(Vec2::ZERO, REACH);
        let at = |x: f32, z: f32| Vec3::new(x, z * 0.2, z);
        lie.cover([at(-9.0, -9.0), at(9.0, -9.0), at(-9.0, 9.0)], false);
        lie.cover([at(9.0, -9.0), at(9.0, 9.0), at(-9.0, 9.0)], false);
        lie
    }

    #[test]
    fn limp_things_lie_on_the_ground() {
        let lie = beach();
        assert!((lie.at(Vec2::new(1.0, 2.0)) - 0.4).abs() < 0.01);
        let mut bunch = Bunch::default();
        for seed in 0..40 {
            let root = Vec3::new(1.0, -0.2, -1.0);
            bunch.wrack(&lie, Vec3::ZERO, root, Vec3::Y, 0.3, What::Wrack, seed);
            bunch.kelp(&lie, Vec3::ZERO, root, 1.5, seed);
        }
        for (p, t) in bunch.positions.iter().zip(&bunch.tangents) {
            let lies = Vec3::from(*p) + Vec3::new(t[0], t[1], t[2]);
            let above = lies.y - lie.at(lies.xz());
            assert!((-0.03..0.10).contains(&above), "{above}");
        }
    }

    #[test]
    fn shells_are_whole_and_small() {
        let lie = beach();
        for seed in 0..60 {
            let mut bunch = Bunch::default();
            for what in [What::Cockle, What::Mussel, What::Scallop, What::Razor] {
                bunch.valve(Vec3::ZERO, Vec3::Y, what, 0.03, seed % 2 == 0, seed);
            }
            bunch.snail(Vec3::ZERO, Vec3::Y, 0.02, 2.0, seed);
            bunch.chip(Vec3::ZERO, Vec3::Y, 0.01, seed);
            bunch.cone(Vec3::ZERO, Vec3::Y, What::Barnacle, 0.01, seed);
            bunch.starfish(&lie, Vec3::ZERO, Vec2::ZERO, 0.03, seed);
            bunch.urchin(Vec3::ZERO, Vec3::Y, 0.02, seed);
            assert!(bunch.indices.iter().all(|&i| i < bunch.next()));
            for (p, n) in bunch.positions.iter().zip(&bunch.normals) {
                assert!(Vec3::from(*p).length() < 0.12, "{p:?}");
                assert!((Vec3::from(*n).length() - 1.0).abs() < 0.01, "{n:?}");
            }
        }
    }
}
