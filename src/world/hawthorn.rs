//! Hawthorn, small and pressed over by the sea wind, as in `reference/hawthorn`.
//!
//! The crown is a cloud of places that want a leaf, in the shape the wind has left it.
//! Wood grows towards the nearest of them, step by step, and each is taken when it is
//! reached; so branches fork low, crowd and turn back on themselves, and no two trees
//! are alike. Limbs are as stout as what they carry. Leaves are a skin over it: sprays of
//! three, and large dull ones beneath that close the crown and are its hollows.
//!
//! `scripts/look/hawthorn.py` is the same tree without the game: change both.

use std::f32::consts::{FRAC_PI_2, TAU};

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::edges::Shaped;
use super::grass::{packed, packed_but_uv};
use super::lights::SHADOW_ONLY;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::recipes::Recipe;
use crate::switches::Switches;

/// Length of one step of wood.
const STEP: f32 = 0.17;
/// Places in a crown that want a leaf.
const WANTS: usize = 1250;
/// However many places the recipe names.
const MOST: usize = 40;

/// `assets/recipes/hawthorn.json`. Lengths in metres, colours linear, 0 to 1.
/// Threes are for close by, some way off and far. Of two numbers together, the
/// first is the least and the second how much more it can be, unless it says otherwise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HawthornRecipe {
    /// Where they stand: x and z of each.
    pub places: Vec<[f32; 2]>,
    /// On the open slopes of the island, by twos and threes: `heath.rs` sets them down. Metres in the world.
    pub slopes: Vec<[f32; 2]>,
    pub tall: [f32; 2],
    /// Width of the crown, against a tree one and a half metres high.
    pub wide: [f32; 2],
    /// How far the crown is pushed to leeward, as a share of half its width.
    pub swept: f32,
    /// How high it forks, as a share of its height.
    pub bole: [f32; 2],
    pub stout: f32,
    /// How much a branch turns at each step.
    pub gnarled: f32,
    /// Shelves of branches one above another, and how empty it is between them.
    pub shelves: [f32; 2],
    /// 0 is a crown in lumps, 1 an even one.
    pub ragged: f32,
    pub sprays: [f32; 3],
    /// Length of a leaf in a spray.
    pub spray: [f32; 3],
    /// The dull ones beneath.
    pub under: [f32; 3],
    pub under_wide: [f32; 3],
    /// Wood thinner than this is left out.
    pub finest: [f32; 3],
    /// Wood thinner than this is flat.
    pub strips: [f32; 3],
    /// Wood some way off and far; close by it has the bark all trees have.
    pub bark_dark: [f32; 3],
    pub bark_light: [f32; 3],
    pub moss: [f32; 3],
    pub leaf_dark: [f32; 3],
    pub leaf_mid: [f32; 3],
    pub leaf_sunny: [f32; 3],
    /// Up to here, whoever stands under it sees single leaves on round twigs.
    pub under_it: f32,
    /// Length of one leaf, and how many are in a tuft.
    pub leaf: f32,
    pub tuft: f32,
    /// How far each of the three ways of drawing it is seen.
    pub seen: [f32; 3],
    pub shadow: bool,
    /// How many times the usual the wind moves it.
    pub wind: f32,
}

impl Default for HawthornRecipe {
    fn default() -> Self {
        Self {
            places: vec![],
            slopes: vec![],
            tall: [2.5, 1.1],
            wide: [1.35, 0.35],
            swept: 0.42,
            bole: [0.05, 0.06],
            stout: 0.098,
            gnarled: 0.34,
            shelves: [7.0, 0.55],
            ragged: 0.10,
            sprays: [3300.0, 760.0, 190.0],
            spray: [0.080, 0.165, 0.330],
            under: [2600.0, 430.0, 130.0],
            under_wide: [0.105, 0.32, 0.52],
            finest: [0.0085, 0.028, 0.060],
            strips: [0.029, 0.044, 0.070],
            bark_dark: [0.026, 0.023, 0.018],
            bark_light: [0.105, 0.094, 0.074],
            moss: [0.052, 0.066, 0.018],
            leaf_dark: [0.018, 0.031, 0.010],
            leaf_mid: [0.067, 0.091, 0.027],
            leaf_sunny: [0.168, 0.190, 0.068],
            under_it: 8.0,
            leaf: 0.050,
            tuft: 3.2,
            seen: [16.0, 42.0, 160.0],
            shadow: true,
            wind: 1.0,
        }
    }
}

impl Recipe for HawthornRecipe {
    const NAME: &'static str = "hawthorn";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![
            (&mut self.swept, 0.0, 1.0),
            (&mut self.stout, 0.02, 0.3),
            (&mut self.gnarled, 0.0, 1.0),
            (&mut self.ragged, 0.0, 1.0),
            (&mut self.wind, 0.0, 4.0),
            (&mut self.under_it, 0.0, 12.0),
            (&mut self.leaf, 0.01, 0.15),
            (&mut self.tuft, 0.0, 8.0),
        ];
        all.extend(self.places.iter_mut().chain(&mut self.slopes).flatten().map(|v| (v, -5000.0, 5000.0)));
        let [low, more] = &mut self.tall;
        all.extend([(low, 1.5, 7.0), (more, 0.0, 4.0)]);
        let [low, more] = &mut self.wide;
        all.extend([(low, 0.5, 2.5), (more, 0.0, 1.5)]);
        let [many, empty] = &mut self.shelves;
        all.extend([(many, 0.0, 20.0), (empty, 0.0, 0.65)]);
        all.extend(self.bole.iter_mut().map(|v| (v, 0.0, 0.3)));
        for (v, most) in self.sprays.iter_mut().chain(&mut self.under).zip([6000.0, 2000.0, 600.0, 4000.0, 1200.0, 400.0]) {
            all.push((v, 0.0, most));
        }
        all.extend(self.spray.iter_mut().chain(&mut self.under_wide).map(|v| (v, 0.01, 1.5)));
        all.extend(self.finest.iter_mut().chain(&mut self.strips).map(|v| (v, 0.004, 0.2)));
        all.extend(self.seen.iter_mut().map(|v| (v, 0.0, 400.0)));
        for c in [&mut self.bark_dark, &mut self.bark_light, &mut self.moss, &mut self.leaf_dark, &mut self.leaf_mid, &mut self.leaf_sunny] {
            all.extend(c.iter_mut().map(|v| (v, 0.0, 1.0)));
        }
        all
    }
}

pub struct HawthornPlugin;

impl Plugin for HawthornPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(plant);
    }
}

/// Luck, one number after another.
pub(super) struct Luck(pub(super) u32);

impl Luck {
    pub(super) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        pseudo_rand(self.0)
    }

    pub(super) fn from(&mut self, least: f32, most: f32) -> f32 {
        least + (most - least) * self.next()
    }

    /// Mostly near 0, one in three further than 1.
    pub(super) fn stray(&mut self) -> f32 {
        (-2.0 * self.next().max(1e-6).ln()).sqrt() * (self.next() * TAU).cos()
    }

    pub(super) fn astray(&mut self) -> Vec3 {
        Vec3::new(self.stray(), self.stray(), self.stray())
    }
}

/// Grown, not yet drawn. The wind blows towards +x.
struct Tree {
    at: Vec<Vec3>,
    /// What each step of wood grew from; always one before it.
    from: Vec<usize>,
    thick: Vec<f32>,
    tall: f32,
    /// Where leaves are: the place, which way is out, how much the outside it is, and where the wood there came from.
    skin: Vec<(Vec3, Vec3, f32, Vec3)>,
    middle: Vec3,
    half: Vec3,
}

/// Places for leaves: a low dome, steep to the wind and drawn out behind it.
fn crown(luck: &mut Luck, tall: f32, wide: f32, recipe: &HawthornRecipe) -> Vec<Vec3> {
    let heart = Vec3::new(recipe.swept * wide, tall * 0.7, 0.0);
    let lumps: Vec<Vec3> = (0..9).map(|_| heart + luck.astray() * Vec3::new(wide * 0.36, tall * 0.10, wide * 0.24)).collect();
    let [shelves, empty] = recipe.shelves;
    let (tilt, start) = (Vec2::new(luck.stray() * 0.10 - 0.10, luck.stray() * 0.10), luck.next());
    let mut all = Vec::with_capacity(WANTS);
    // Whatever the recipe asks for, this ends.
    for _ in 0..WANTS * 60 {
        if all.len() == WANTS {
            break;
        }
        let (x, z) = (luck.from(-1.0, 1.0), luck.from(-1.0, 1.0));
        let r = x.hypot(z * 1.05);
        if r > 1.0 {
            continue;
        }
        // Highest a little to windward of the middle, longest to leeward.
        let top = tall * (0.44 + 0.56 * (1.0 - (x + 0.10).abs().powf(2.2)) * (1.0 - 0.55 * z * z)) - tall * 0.13 * x.max(0.0);
        let low = tall * (0.22 + 0.12 * (1.0 - r) - 0.03 * x.max(0.0).powi(2));
        // Most of them near the top, where the light is.
        let k = luck.next().powf(0.72);
        let q = Vec3::new((x + recipe.swept) * wide, low + (top - low) * k, z * wide * 0.80);
        // Branches lie in shelves one above another, dark and hollow between.
        let level = (q.y / tall + tilt.dot(Vec2::new(q.x, q.z) / wide)) * shelves + start + 0.35 * (q.x * 1.9 + start * 9.0).sin() + 0.3 * (q.z * 2.3 + start * 5.0).sin();
        if luck.next() < empty * (1.0 - level.rem_euclid(1.0)).powf(1.2) * 1.5 && k < 0.93 {
            continue;
        }
        let size = Vec3::new(wide * 0.34, tall * 0.13, wide * 0.30);
        let near = lumps.iter().map(|l| (-((q - *l) / size).length_squared()).exp()).fold(0.0, f32::max);
        if luck.next() < recipe.ragged + (1.0 - recipe.ragged) * near {
            all.push(q);
        }
    }
    all
}

/// Three from a hundred, and ninety-seven.
fn span(mut all: Vec<f32>) -> (f32, f32) {
    all.sort_by(f32::total_cmp);
    let at = |share: f32| all.get((all.len() as f32 * share) as usize).copied().unwrap_or(0.0);
    (at(0.03), at(0.97))
}

impl Tree {
    fn grown(seed: u32, recipe: &HawthornRecipe) -> Self {
        let luck = &mut Luck(seed.wrapping_mul(0x9E37_79B1));
        let tall = recipe.tall[0] + recipe.tall[1] * luck.next();
        let wide = tall * (recipe.wide[0] + recipe.wide[1] * luck.next()) / 1.55;
        let mut left = crown(luck, tall, wide, recipe);

        // The bole: short, leaning with the wind, never straight.
        let fork = tall * (recipe.bole[0] + recipe.bole[1] * luck.next());
        let (mut at, mut from) = (vec![Vec3::new(0.0, -0.15, 0.0)], vec![0]);
        let mut way = Vec3::new(luck.from(-0.1, 0.45), 1.0, luck.from(-0.25, 0.25)).normalize();
        while at[at.len() - 1].y < fork && at.len() < 20 {
            way = (way + luck.astray() * 0.20 + Vec3::new(0.02, 0.10, 0.0)).normalize_or(Vec3::Y);
            from.push(at.len() - 1);
            at.push(at[at.len() - 1] + way * STEP);
        }
        // It forks low, two to four ways, the stoutest with the wind. Limbs leave it slanting up, as it goes itself.
        let bole = way;
        let (head, turn) = (at.len() - 1, luck.next() * TAU);
        for k in 0..2 + (luck.next() * 3.0) as usize {
            let (s, c) = (turn + k as f32 * 2.2).sin_cos();
            let (mut way, mut last) = ((Vec3::new(c + 0.35, luck.from(0.65, 1.15), s).normalize_or(Vec3::Y) + bole * 0.25).normalize_or(Vec3::Y), head);
            for _ in 0..2 + (luck.next() * 3.0) as usize {
                way = (way + luck.astray() * 0.22 + Vec3::new(0.03, 0.05, 0.0)).normalize_or(Vec3::Y);
                from.push(last);
                at.push(at[last] + way * STEP);
                last = at.len() - 1;
            }
        }

        // For each place still wanting, how far the nearest wood is, and which.
        // Nothing sprouts from the foot.
        let mut near = vec![(f32::MAX, head); left.len()];
        let mut fresh = head;
        for _ in 0..70 {
            for (place, near) in left.iter().zip(&mut near) {
                for (i, wood) in at.iter().enumerate().skip(fresh) {
                    let d = place.distance(*wood);
                    if d < near.0 {
                        *near = (d, i);
                    }
                }
            }
            fresh = at.len();
            let mut taken = near.iter().map(|n| n.0 <= STEP * 1.25);
            left.retain(|_| !taken.next().unwrap());
            near.retain(|n| n.0 > STEP * 1.25);
            if left.len() < 25 {
                break;
            }
            let mut pull = vec![Vec3::ZERO; at.len()];
            for (place, (d, i)) in left.iter().zip(&near) {
                if *d < 1.7 {
                    pull[*i] += (*place - at[*i]).normalize_or_zero();
                }
            }
            for (i, pull) in pull.into_iter().enumerate().filter(|(_, p)| *p != Vec3::ZERO) {
                let along = (at[i] - at[from[i]]).normalize_or(Vec3::Y);
                let way = (pull.normalize_or_zero() + along * 0.45 + luck.astray() * recipe.gnarled + Vec3::X * 0.10).normalize_or(along);
                let tip = at[i] + way * STEP;
                if at[..fresh].iter().all(|p| p.distance(tip) > STEP * 0.45) {
                    at.push(tip);
                    from.push(i);
                }
            }
            if at.len() == fresh {
                break;
            }
        }

        // How many tips each carries, and how many steps of wood.
        let (mut tips, mut steps) = (vec![0.0f32; at.len()], vec![1u32; at.len()]);
        for i in (1..at.len()).rev() {
            tips[i] = tips[i].max(1.0);
            tips[from[i]] += tips[i];
            steps[from[i]] += steps[i];
        }
        let mut thick: Vec<f32> = tips.iter().map(|t| 0.0052 * t.max(1.0).powf(0.46) * (tall / 3.4) * (recipe.stout / 0.040)).collect();
        for (t, k) in thick.iter_mut().zip([1.5, 1.22, 1.08]) {
            *t *= k;
        }

        // Old limbs have no corners: each stout step goes between the one it grew from and its stoutest child.
        let mut child = vec![0; at.len()];
        for i in 1..at.len() {
            if child[from[i]] == 0 || thick[i] > thick[child[from[i]]] {
                child[from[i]] = i;
            }
        }
        for _ in 0..3 {
            let was = at.clone();
            for i in (1..at.len()).filter(|i| child[*i] != 0) {
                let stout = ((thick[i] - 0.015) / 0.04).clamp(0.0, 1.0) * 0.6;
                at[i] = was[i].lerp((was[from[i]] + was[child[i]]) * 0.5, stout);
            }
        }

        // Leaves are where wood ends, and most where few neighbours stand further out.
        let (ends, before): (Vec<Vec3>, Vec<Vec3>) = (0..at.len()).filter(|i| steps[*i] <= 6).map(|i| (at[i], at[from[i]])).unzip();
        let [x, y, z] = [0, 1, 2].map(|k| span(ends.iter().map(|p| p[k]).collect()));
        let (low, high) = (Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1));
        let middle = (low + high) * 0.5 - Vec3::Y * (high.y - low.y) * 0.25;
        let half = (high - low) * 0.5 + 0.15;
        let skin = ends
            .iter()
            .zip(&before)
            .map(|(p, before)| {
                let (mut sum, mut all) = (Vec3::ZERO, 0.0);
                for q in &ends {
                    let w = (-p.distance_squared(*q) / (0.42 * 0.42)).exp();
                    sum += *q * w;
                    all += w;
                }
                let lean = *p - sum / all;
                (*p, (lean + ((*p - middle) / half).normalize_or(Vec3::Y) * 0.05).normalize_or(Vec3::Y), lean.length() + 0.02, *before)
            })
            .collect();
        Self { at, from, thick, tall, skin, middle, half }
    }

    /// The same for wood and leaf, so that they stay together.
    fn sway(&self, p: Vec3) -> f32 {
        0.16 * (p.y / self.tall).max(0.0).powi(2)
    }

    /// Some of the skin, more where it is further out.
    fn some(&self, many: f32, power: f32, luck: &mut Luck) -> Vec<(Vec3, Vec3, Vec3)> {
        let mut sum = 0.0;
        let up_to: Vec<f32> = self
            .skin
            .iter()
            .map(|s| {
                sum += s.2.powf(power);
                sum
            })
            .collect();
        if up_to.is_empty() {
            return vec![];
        }
        (0..many as usize)
            .map(|_| {
                let x = luck.next() * sum;
                let s = &self.skin[up_to.partition_point(|u| *u < x).min(up_to.len() - 1)];
                (s.0, s.1, s.3)
            })
            .collect()
    }

    fn light(&self, at: Vec3, out: Vec3) -> f32 {
        0.34 + 0.30 * out.y + 0.20 * (at.y - self.middle.y) / self.half.y
    }

    fn leaves(&self, simple: usize, recipe: &HawthornRecipe, shape: &mut Shape) {
        let luck = &mut Luck(self.at.len() as u32 * 7919 + simple as u32 * 104_729);
        let [dark, mid, sunny] = [recipe.leaf_dark, recipe.leaf_mid, recipe.leaf_sunny].map(Vec3::from);
        let wide = recipe.under_wide[simple];
        for (at, out, _) in self.some(recipe.under[simple], 0.6, luck) {
            let out = (out + luck.astray() * 0.25).normalize_or(Vec3::Y);
            let x = out.cross(luck.astray()).normalize_or(out.any_orthonormal_vector());
            let y = out.cross(x);
            let root = at - out * (0.05 + 0.28 * wide) + (x * luck.stray() + y * luck.stray()) * 0.10;
            // Close by one looks in among them, and light does get there.
            let lit = (self.light(root, out) * if simple == 0 { 0.88 } else { 0.42 } + luck.stray() * 0.06).clamp(0.0, 1.0);
            let turn = luck.next() * TAU;
            let corners = [0.0, 2.1, 4.2].map(|a| root + (x * (a + turn).cos() + y * (a + turn).sin()) * wide * luck.from(0.35, 0.72));
            shape.leaf(corners, out, dark.lerp(mid, lit), self.sway(root));
        }
        for (at, out, _) in self.some(recipe.sprays[simple], 1.1, luck) {
            let out = (out + luck.astray() * 0.30).normalize_or(Vec3::Y);
            let root = at + luck.astray() * 0.10 + out * luck.next() * 0.10;
            let lit = (self.light(root, out) + luck.stray() * 0.13).clamp(0.0, 1.0);
            let tone = dark.lerp(mid, (lit * 2.0).min(1.0)) + (sunny - mid) * (lit * 2.0 - 1.0).max(0.0);
            let way = (out.cross(luck.astray()) + Vec3::new(0.5, 0.05, 0.0) + out * 0.35).normalize_or(Vec3::X);
            let side = way.cross(out).normalize_or(way.any_orthonormal_vector());
            for turn in [-0.9f32, 0.0, 0.9] {
                let go = (way * turn.cos() + side * turn.sin() + luck.astray() * 0.22).normalize_or(way);
                let across = go.cross(out + luck.astray() * 0.35).normalize_or(side);
                let long = recipe.spray[simple] * luck.from(0.7, 1.25);
                let foot = root + go * long * 0.12;
                let face = across.cross(go);
                let up = (out + face * 0.4 * if face.dot(out) < 0.0 { -1.0 } else { 1.0 }).normalize_or(out);
                shape.leaf([foot, foot + go * long * 0.62 + across * long * 0.36, foot + go * long - across * long * 0.16], up, tone * luck.from(0.82, 1.16), self.sway(root) + 0.03);
            }
        }
    }

    /// For whoever stands under it: the same sprays, but each a tuft of single leaves, lobed as a
    /// thorn's are, and no big dull ones beneath.
    fn tufts(&self, recipe: &HawthornRecipe, shape: &mut Shape) {
        let luck = &mut Luck(self.at.len() as u32 * 7919);
        let [dark, mid, sunny] = [recipe.leaf_dark, recipe.leaf_mid, recipe.leaf_sunny].map(Vec3::from);
        for (many, power, deep) in [(recipe.under[0], 0.6, 0.16), (recipe.sprays[0], 1.1, -0.05)] {
            for (at, out, before) in self.some(many, power, luck) {
                // Anywhere along the last step of wood, or they would all stand out from one point like spokes.
                let at = at.lerp(before, luck.next());
                let out = (out + luck.astray() * 0.30).normalize_or(Vec3::Y);
                let root = at + luck.astray() * 0.09 - out * deep * luck.from(0.2, 1.3);
                let lit = (self.light(root, out) + 0.10 - deep.max(0.0) + luck.stray() * 0.08).clamp(0.08, 1.0);
                let tone = dark.lerp(mid, (lit * 2.0).min(1.0)) + (sunny - mid) * (lit * 2.0 - 1.0).max(0.0);
                // The twig they sit on. It begins at the wood, or it would hang in the air, and has a bend, for none is
                // straight; but it goes on more or less as it came, or it would be bent wire.
                let shoot = (out.cross(luck.astray()) * 0.6 + Vec3::new(0.3, 0.05, 0.0) + out * 0.45 + (root - at).normalize_or(out) * 1.3).normalize_or(Vec3::X);
                let start = luck.next() * TAU;
                let (bend, tip) = (root + luck.astray() * 0.012, root + (shoot + luck.astray() * 0.2) * recipe.leaf * 2.4);
                let thin = shoot.any_orthonormal_vector() * 0.0016;
                // It draws in with the leaves, or it would be a black bar right before the eye. Dark, or it would glow as they do.
                let (first, uv) = (shape.positions.len() as u32, Shape::fixed_at(bend));
                for p in [at - thin, at + thin, bend - thin * 0.8, bend + thin * 0.8, tip] {
                    shape.point(p, out, Vec3::from(recipe.bark_dark) * 1.2, self.sway(root) + 0.03, uv);
                }
                shape.indices.extend([0, 2, 1, 1, 2, 3, 2, 4, 3].map(|i| first + i));
                let leaves = (recipe.tuft * luck.from(0.7, 1.3)).round() as usize;
                for k in 0..leaves {
                    let share = (k as f32 + 0.5) / leaves as f32;
                    let beside = Quat::from_axis_angle(shoot, start + k as f32 * 2.4) * shoot.any_orthonormal_vector();
                    let go = (shoot * (0.35 + 0.8 * share) + beside + luck.astray() * 0.15).normalize_or(shoot);
                    // Leaves turn their faces to the light.
                    let face = (out * 0.7 + Vec3::Y * 0.7 + luck.astray() * 0.45).reject_from_normalized(go).normalize_or(go.any_orthonormal_vector());
                    // On the twig itself, the last at its tip.
                    let foot = bend.lerp(tip, (k as f32 + 0.3) / (leaves as f32 - 0.7).max(0.3));
                    shape.lobed(foot, go, face, recipe.leaf * luck.from(0.75, 1.4), tone * luck.from(0.78, 1.22), self.sway(root) + 0.03);
                }
            }
        }
    }

    /// Close by, colour is what the bark in painted.wesl asks for: how stout it is.
    fn wood(&self, simple: usize, recipe: &HawthornRecipe, shape: &mut Shape) {
        self.wood_down_to(simple, recipe.strips[simple], recipe, shape);
    }

    /// What is thinner than `flat` is a flat strip. With none flat it is for close by, and twigs run out thin.
    fn wood_down_to(&self, simple: usize, flat: f32, recipe: &HawthornRecipe, shape: &mut Shape) {
        let luck = &mut Luck(self.at.len() as u32 * 6151 + simple as u32);
        let [dark, light, moss] = [recipe.bark_dark, recipe.bark_light, recipe.moss].map(Vec3::from);
        let way = |i: usize| if i == 0 { self.at[1] - self.at[0] } else { self.at[i] - self.at[self.from[i]] }.normalize_or(Vec3::Y);
        let mut ends = vec![true; self.at.len()];
        for i in 1..self.at.len() {
            ends[self.from[i]] = false;
        }
        // From further off twigs are drawn stouter than they are, or they would not be seen.
        let slim = |r: f32| if flat > 0.0 { r } else { r * (0.40 + 0.60 * ((r - 0.012) / 0.024).clamp(0.0, 1.0)) };
        for i in 1..self.at.len() {
            let (r, j) = (self.thick[i], self.from[i]);
            if r < recipe.finest[simple] {
                continue;
            }
            let (from, to) = (self.at[j], self.at[i]);
            let tone = dark.lerp(light, (0.45 + luck.stray() * 0.22).clamp(0.0, 1.0));
            let paint = |r: f32| if simple == 0 { Vec3::new((r / 0.16).min(1.0), 0.0, 0.0) } else { tone };
            // Too thin to be round.
            if r < flat {
                let side = way(i).cross(luck.astray()).normalize_or(Vec3::X) * r * 1.3;
                shape.leaf([from - side, to + (to - from) * 0.12, from + side], Vec3::Y, paint(r), self.sway(to));
                continue;
            }
            let sides = (3 + (r * 45.0) as u32).min([8, 5, 3][simple]);
            let first = shape.positions.len() as u32;
            for (at, way, r, along) in [(from, way(j), slim(self.thick[j].min(r * 1.25)), 0.0), (to, way(i), if flat == 0.0 && ends[i] { 0.0012 } else { slim(r) }, STEP)] {
                let a = way.cross(Vec3::new(0.31, 0.2, 0.93)).normalize_or(way.any_orthonormal_vector());
                let b = way.cross(a);
                // One more than there are sides, or the bark would run back round the last.
                for k in 0..=sides {
                    let turn = (k % sides) as f32 * TAU / sides as f32;
                    let out = a * turn.cos() + b * turn.sin();
                    // A thorn's bole is fluted, not round.
                    let flute = if r > 0.05 && simple == 0 { 1.0 + 0.16 * (turn * 3.0 + 1.7 + at.y * 2.0).sin() } else { 1.0 };
                    let mut color = paint(r);
                    if simple > 0 {
                        // Moss on the side away from the sun, on what is stout.
                        let green = (out.dot(Vec3::new(0.45, 0.1, -0.85)) * 1.2).clamp(0.0, 1.0) * ((r - 0.03) / 0.05).clamp(0.0, 1.0) * 0.75;
                        color = color.lerp(moss, green);
                    }
                    shape.point(at + out * r * flute, out, color, self.sway(at), [k as f32 * TAU / sides as f32 * r.max(0.02), i as f32 * STEP + along]);
                }
            }
            for k in 0..sides {
                let (p, q) = (first + k, first + sides + 1 + k);
                shape.indices.extend([p, q, p + 1, p + 1, q, q + 1]);
            }
        }
    }

    /// The bole and the stout limbs, as far up as one can reach. Nobody is held up by leaves.
    fn solid(&self) -> Option<Collider> {
        let parts: Vec<_> = (1..self.at.len())
            .filter(|i| self.thick[*i] > 0.045 && self.at[self.from[*i]].y < 2.0)
            .map(|i| (Vec3::ZERO, Quat::IDENTITY, Collider::capsule_endpoints(self.thick[i], self.at[self.from[i]], self.at[i])))
            .collect();
        (!parts.is_empty()).then(|| Collider::compound(parts))
    }
}

/// How many different trees there are for land in tiles: `heath.rs`.
pub(super) const KINDS: usize = 6;

/// A tree to be set down wherever one is wanted.
pub(super) struct Model {
    /// The wood of the nearest shape, which has a bark of its own.
    pub(super) wood: Mesh,
    /// Close by, some way off and far; the last two with their wood.
    pub(super) leaves: [Mesh; 3],
    pub(super) solid: Option<Collider>,
}

pub(super) fn model(kind: usize, recipe: &HawthornRecipe) -> Model {
    // The cove has the numbers from 3 on.
    let tree = Tree::grown(kind as u32 + 201, recipe);
    let mut wood = Shape::default();
    tree.wood(0, recipe, &mut wood);
    let leaves = [0, 1, 2].map(|simple| {
        let mut shape = Shape::default();
        tree.leaves(simple, recipe, &mut shape);
        if simple > 0 {
            tree.wood(simple, recipe, &mut shape);
        }
        shape.mesh(false, recipe.wind)
    });
    Model { wood: wood.mesh(true, recipe.wind), leaves, solid: tree.solid() }
}

#[derive(Default)]
pub(super) struct Shape {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) normals: Vec<[f32; 3]>,
    pub(super) colors: Vec<[f32; 4]>,
    pub(super) uvs: Vec<[f32; 2]>,
    pub(super) indices: Vec<u32>,
}

impl Shape {
    pub(super) fn point(&mut self, at: Vec3, up: Vec3, color: Vec3, sway: f32, uv: [f32; 2]) {
        self.positions.push(at.to_array());
        self.normals.push(up.to_array());
        self.colors.push(color.extend(sway).to_array());
        self.uvs.push(uv);
    }

    fn leaf(&mut self, corners: [Vec3; 3], up: Vec3, color: Vec3, sway: f32) {
        let first = self.positions.len() as u32;
        for at in corners {
            self.point(at, up, color, sway, [0.0; 2]);
        }
        self.indices.extend([first, first + 1, first + 2]);
    }

    /// Where a leaf is fixed, for `leaf_foot` in painted.wesl.
    fn fixed_at(foot: Vec3) -> [f32; 2] {
        let whole = |v: f32| ((v + 8.0) * 256.0).round().clamp(0.0, 4095.0);
        [whole(foot.x) * 4096.0 + whole(foot.z), foot.y / 8.0]
    }

    /// A thorn's leaf: a wedge that runs out into its stalk, and three deep lobes, the outer two folded up.
    /// Six corners, four triangles. It draws in to its foot when the eye comes too near.
    fn lobed(&mut self, foot: Vec3, go: Vec3, face: Vec3, long: f32, color: Vec3, sway: f32) {
        let (side, first, uv) = (go.cross(face), self.positions.len() as u32, Self::fixed_at(foot));
        for (x, y, up) in [(0.0f32, 0.0, 0.0), (-0.40, 0.76, 0.17), (-0.14, 0.60, 0.02), (0.0, 1.0, -0.08), (0.14, 0.60, 0.02), (0.40, 0.76, 0.17)] {
            let normal = (face - side * x * 0.55).normalize_or(face);
            // Paler towards the stalk, along the veins.
            self.point(foot + (side * x + go * y + face * up) * long, normal, color * (1.12 - 0.22 * y), sway, uv);
        }
        self.indices.extend([0, 2, 1, 0, 4, 2, 2, 4, 3, 0, 5, 4].map(|i| first + i));
    }

    pub(super) fn mesh(self, uvs: bool, wind: f32) -> Mesh {
        let colors: Vec<[f32; 4]> = self.colors.into_iter().map(|[r, g, b, a]| [r, g, b, (a * wind).min(1.0)]).collect();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(self.indices));
        // Leaves that have some, above 1.9, would be taken for lantana.
        // Those that say where a leaf is fixed are numbers of 24 bits.
        let exact = uvs && self.uvs.iter().any(|uv| uv[0] > 2048.0);
        if uvs {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        }
        if exact { packed_but_uv(mesh, AttributeQuantization::Unorm8) } else { packed(mesh, AttributeQuantization::Unorm8) }
    }
}

/// How high the ground is there, if there is any.
fn ground(mesh: &Mesh, corners: &[usize], faces: usize, spot: Vec2) -> Option<f32> {
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let heights = corners.chunks_exact(3).take(faces).filter_map(|tri| {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let (ab, ac, p) = ((b - a).xz(), (c - a).xz(), spot - a.xz());
        let whole = ab.perp_dot(ac);
        if whole.abs() < 1e-9 {
            return None;
        }
        let (u, v) = (p.perp_dot(ac) / whole, ab.perp_dot(p) / whole);
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| a.y + (b.y - a.y) * u + (c.y - a.y) * v)
    });
    heights.reduce(f32::max)
}

/// Of the leaves, and of the wood close by.
pub(super) fn paints(area: &CurrentArea, painted: &mut Assets<Painted>) -> [Handle<Painted>; 2] {
    let recipe = &area.recipes.hawthorn;
    [(Kind::Leaf, 0.75), (Kind::Bark, 0.95)].map(|(kind, rough)| {
        painted.add(Painted {
            base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: rough, reflectance: 0.2, ..default() },
            extension: if kind == Kind::Bark { PaintedLight::thorn(area, [recipe.bark_dark, recipe.bark_light, recipe.moss]) } else { PaintedLight::new(area, kind) },
        })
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
    let recipe = &area.recipes.hawthorn;
    // The recipe's places are in the cove.
    if !switches.on("hawthorn") || !area.def.has(&area.id, "twinmoon_cove") {
        return;
    }
    let Ok(shaped) = parts.get(ready.entity) else { return };
    let Some(mesh) = meshes.get(&shaped.whole) else { return };
    let corners: Vec<usize> = mesh.indices().map(|i| i.iter().collect()).unwrap_or_default();
    let spots: Vec<(u32, Vec3)> = recipe
        .places
        .iter()
        .take(MOST)
        .enumerate()
        .filter_map(|(n, [x, z])| Some((n as u32 + 3, Vec3::new(*x, ground(mesh, &corners, shaped.faces_from, Vec2::new(*x, *z))?, *z))))
        .collect();
    if spots.is_empty() {
        return;
    }
    let [leaf, bark] = paints(&area, &mut painted);
    let [near, middling, far] = recipe.seen;
    // In order, whatever the file says.
    let seen = [recipe.under_it.min(near), near, middling.max(near), far.max(middling).max(near)];
    // Thin enough for the sun behind them.
    let tuft = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: 0.6, reflectance: 0.2, ..default() },
        extension: PaintedLight::thin_leaf(&area),
    });
    let mut drawn = [0; 3];
    let mut close = 0;
    for (seed, at) in &spots {
        let tree = Tree::grown(*seed, recipe);
        // Away from the sea, which is at -z, give or take.
        let stands = Transform::from_translation(*at).with_rotation(Quat::from_rotation_y((pseudo_rand(seed * 31) - 0.5) * 0.6 - FRAC_PI_2));
        if let Some(solid) = tree.solid() {
            commands.spawn(((InArea, Layer::Trees), RigidBody::Static, solid, stands));
        }
        if seen[0] > 0.0 {
            let (mut leaves, mut wood) = (Shape::default(), Shape::default());
            tree.tufts(recipe, &mut leaves);
            tree.wood_down_to(0, 0.0, recipe, &mut wood);
            close += (leaves.indices.len() + wood.indices.len()) / 3;
            for (mesh, paint) in [(wood.mesh(true, recipe.wind), &bark), (leaves.mesh(true, recipe.wind), &tuft)] {
                commands.spawn(((InArea, Layer::Trees), Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()), stands, VisibilityRange::abrupt(0.0, seen[0]), NotShadowCaster));
            }
        }
        for simple in 0..3 {
            let (mut leaves, mut wood) = (Shape::default(), Shape::default());
            tree.leaves(simple, recipe, &mut leaves);
            // Further off all of it is one thing to draw.
            tree.wood(simple, recipe, if simple == 0 { &mut wood } else { &mut leaves });
            drawn[simple] += (leaves.indices.len() + wood.indices.len()) / 3;
            let range = VisibilityRange::abrupt(seen[simple], seen[simple + 1]);
            if simple == 0 {
                commands.spawn(((InArea, Layer::Trees), Mesh3d(meshes.add(wood.mesh(true, recipe.wind))), MeshMaterial3d(bark.clone()), stands, range.clone(), NotShadowCaster));
            }
            let mut mesh = leaves.mesh(false, recipe.wind);
            // This one keeps its triangles: the gulls find their way by them.
            if simple == 2 {
                mesh.asset_usage = RenderAssetUsages::default();
            }
            let mesh = meshes.add(mesh);
            // The middling one throws the shadow for both: what throws one is drawn twice.
            if simple == 1 && recipe.shadow {
                commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(leaf.clone()), stands, VisibilityRange::abrupt(0.0, seen[2]), SHADOW_ONLY));
            }
            // Up to where the wood goes in with them, the sun shines through these as well.
            let paint = if simple == 0 { &tuft } else { &leaf };
            commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh), MeshMaterial3d(paint.clone()), stands, range, NotShadowCaster));
        }
    }
    info!("hawthorn: {} trees; {drawn:?} triangles, {close} for who stands under them", spots.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shapes(tree: &Tree, simple: usize, recipe: &HawthornRecipe) -> [Shape; 2] {
        let mut both = [Shape::default(), Shape::default()];
        tree.leaves(simple, recipe, &mut both[0]);
        tree.wood(simple, recipe, &mut both[1]);
        both
    }

    #[test]
    fn a_tree_is_whole_and_leans_from_the_wind() {
        let recipe = crate::recipes::from_file::<HawthornRecipe>();
        for seed in 3..11 {
            let tree = Tree::grown(seed, &recipe);
            assert!(tree.from.iter().enumerate().skip(1).all(|(i, j)| *j < i));
            assert!(tree.at.len() > 300, "seed {seed}: {} steps of wood", tree.at.len());
            let mean = tree.skin.iter().map(|s| s.0.x).sum::<f32>() / tree.skin.len() as f32;
            assert!(mean > 0.3, "seed {seed}: its crown is {mean} m to leeward");
            assert!(tree.solid().is_some());
            let count = [0, 1, 2].map(|simple| {
                let both = shapes(&tree, simple, &recipe);
                for s in &both {
                    assert!(s.positions.iter().chain(&s.normals).flatten().all(|v| v.is_finite()));
                    assert!(s.normals.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 0.01));
                    assert!(s.indices.iter().all(|i| (*i as usize) < s.positions.len()));
                    assert!(s.positions.iter().all(|p| p[1] > -0.6 && p[1] < tree.tall + 0.8));
                }
                both.iter().map(|s| s.indices.len() / 3).sum::<usize>()
            });
            let mut close = Shape::default();
            tree.tufts(&recipe, &mut close);
            assert!(close.uvs.iter().all(|uv| uv[0] == uv[0].round() && uv[0] < 16_777_216.0 && uv[1].abs() < 1.0));
            assert!(close.positions.iter().chain(&close.normals).flatten().all(|v| v.is_finite()));
            assert!(close.normals.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 0.01));
            assert!(close.indices.len() / 3 < 100_000, "seed {seed}: {} triangles of leaves close by", close.indices.len() / 3);
            // As the card gets them: shortened, they were endless once and every leaf was gone.
            let uvs = close.uvs.clone();
            let Some(VertexAttributeValues::Float32x2(packed)) = close.mesh(true, 1.0).attribute(Mesh::ATTRIBUTE_UV_0).cloned() else { panic!("the feet of the leaves are not whole numbers any more") };
            assert_eq!(packed, uvs);
            println!("seed {seed}: {:.1} m, {count:?} triangles", tree.tall);
            assert!(count[0] < 17_000 && count[1] < 6_000 && count[2] < 1_500, "seed {seed}: {count:?}");
        }
    }

    #[test]
    fn every_tree_for_the_tiles_is_whole() {
        let recipe = crate::recipes::from_file::<HawthornRecipe>();
        for kind in 0..KINDS {
            let m = model(kind, &recipe);
            assert!(m.solid.is_some());
            let many = [&m.wood, &m.leaves[0], &m.leaves[1], &m.leaves[2]].map(|m| m.indices().unwrap().len() / 3);
            assert!(many[0] + many[1] < 17_000 && many[2] < 6_000 && many[3] < 1_500, "tree {kind}: {many:?}");
        }
    }

    #[test]
    fn the_file_is_the_usual_recipe_and_places() {
        let mut file = crate::recipes::from_file::<HawthornRecipe>();
        assert_eq!(file.places.len(), 6);
        file.places.clear();
        assert!((30..=40).contains(&file.slopes.len()));
        file.slopes.clear();
        assert_eq!(file, HawthornRecipe::default());
    }

    #[test]
    fn any_recipe_within_bounds_can_be_grown() {
        for most in [false, true] {
            let mut recipe = HawthornRecipe::default();
            for (v, low, high) in recipe.bounds() {
                *v = if most { high } else { low };
            }
            let tree = Tree::grown(5, &recipe);
            for simple in 0..3 {
                assert!(shapes(&tree, simple, &recipe).iter().all(|s| s.positions.iter().flatten().all(|v| v.is_finite())));
            }
        }
    }

    #[test]
    fn it_stands_on_the_ground_under_it() {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 1.0, 0.0], [4.0, 3.0, 0.0], [0.0, 1.0, 4.0]])
            .with_inserted_indices(Indices::U32(vec![0, 1, 2]));
        assert!((ground(&mesh, &[0, 1, 2], 9, Vec2::new(1.0, 1.0)).unwrap() - 1.5).abs() < 1e-5);
        assert_eq!(ground(&mesh, &[0, 1, 2], 9, Vec2::new(3.0, 3.0)), None);
    }

    /// For `scripts/look/hawthorn.py --game`, which lays them beside the photograph:
    /// `cargo test --features autotest hawthorn -- --ignored`
    #[test]
    #[ignore]
    fn drawn_to_a_file() {
        let recipe = crate::recipes::from_file::<HawthornRecipe>();
        let all: Vec<_> = (3..9)
            .map(|seed| {
                let tree = Tree::grown(seed, &recipe);
                let mut close = [Shape::default(), Shape::default()];
                let [leaves, _] = &mut close;
                tree.tufts(&recipe, leaves);
                tree.wood_down_to(0, 0.0, &recipe, &mut close[1]);
                [close, shapes(&tree, 0, &recipe), shapes(&tree, 1, &recipe), shapes(&tree, 2, &recipe)].map(|both| both.map(|s| (s.positions, s.normals, s.colors, s.indices)))
            })
            .collect();
        std::fs::create_dir_all("target").unwrap();
        std::fs::write("target/hawthorn.json", serde_json::to_string(&all).unwrap()).unwrap();
    }
}
