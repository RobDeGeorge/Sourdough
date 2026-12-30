//! Bracken, the fern of pine woods, as in `reference/bracken`. It has no
//! middle: single fronds come up from roots that run underground, each a bare
//! stalk that leans over at the top into a flat, three-cornered blade, widest
//! at its foot. Blades lie side by side at one height like a low roof.
//!
//! Grown under the pines when an area is built, and drawn three ways: each
//! small leaf by itself, then by the handful, then only the side branches.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::edges::Shaped;
use super::grass::packed;
use super::herbs::patchy;
use super::lights::SHADOW_ONLY;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::recipes::Recipe;
use crate::switches::Switches;

/// Drawn in squares this wide, each in three ways.
const STAND: f32 = 6.0;
/// However it is asked for, never more triangles than this all told, near and far.
const MOST: usize = 3_000_000;

/// `assets/recipes/bracken.json`. Lengths in metres, for a frond of size 1; most are 0.6 to 1.2.
/// Colours are linear, 0 to 1. Threes are for close by, some way off and far.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrackenRecipe {
    /// Plants to a square metre where they stand thickest; each is one to four fronds.
    pub plants: f32,
    /// How many times the usual number of fronds a plant has.
    pub fronds: f32,
    /// How many times the usual size everything is.
    pub size: f32,
    /// How far from a trunk they still grow.
    pub reach: f32,
    /// 0 is fern everywhere under the trees, 1 none: how much is left open between thickets.
    pub open: f32,
    /// How wide thickets and openings are.
    pub thickets: f32,
    /// The bare stalk: the shortest, and how much longer the longest is.
    pub stalk: [f32; 2],
    pub stalk_thick: f32,
    /// The blade: the shortest, and how much longer the longest is.
    pub blade: [f32; 2],
    /// Pairs of side branches.
    pub branches: [f32; 3],
    /// Close by: how long a leaflet is, and the most of them to a side branch.
    pub leaflet: f32,
    pub leaflets: f32,
    /// How wide side branches are, as a share of the room between them.
    pub fullness: f32,
    /// Last year's fronds on the ground, to a plant.
    pub litter: [f32; 3],
    /// How far each of the three ways of drawing it is seen.
    pub seen: [f32; 3],
    /// Whether what is close by throws a shadow.
    pub shadow: bool,
    /// How many times the usual the wind moves it.
    pub wind: f32,
    /// Shares of the fronds that are brown, and that are brown or yellowing.
    pub brown_share: f32,
    pub yellow_share: f32,
    /// Fronds are any colour between the two of their kind.
    pub green_dark: [f32; 3],
    pub green_light: [f32; 3],
    pub yellow: [f32; 3],
    pub brown_dark: [f32; 3],
    pub brown_light: [f32; 3],
    pub litter_dark: [f32; 3],
    pub litter_light: [f32; 3],
}

impl Default for BrackenRecipe {
    fn default() -> Self {
        Self {
            plants: 2.6,
            fronds: 1.0,
            size: 1.0,
            reach: 5.5,
            open: 0.47,
            thickets: 3.4,
            stalk: [0.46, 0.62],
            stalk_thick: 0.0052,
            blade: [0.62, 0.30],
            branches: [11.0, 8.0, 6.0],
            leaflet: 0.026,
            leaflets: 11.0,
            fullness: 0.74,
            litter: [30.0, 12.0, 4.0],
            seen: [6.5, 16.0, 55.0],
            shadow: true,
            wind: 1.0,
            brown_share: 0.045,
            yellow_share: 0.13,
            green_dark: [0.050, 0.092, 0.018],
            green_light: [0.112, 0.150, 0.030],
            yellow: [0.205, 0.165, 0.035],
            brown_dark: [0.150, 0.074, 0.026],
            brown_light: [0.235, 0.130, 0.048],
            litter_dark: [0.018, 0.012, 0.007],
            litter_light: [0.072, 0.040, 0.019],
        }
    }
}

impl Recipe for BrackenRecipe {
    const NAME: &'static str = "bracken";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![
            (&mut self.plants, 0.0, 8.0),
            (&mut self.fronds, 0.0, 3.0),
            (&mut self.size, 0.2, 3.0),
            (&mut self.reach, 0.0, 30.0),
            (&mut self.open, 0.0, 1.0),
            (&mut self.thickets, 0.5, 50.0),
            (&mut self.stalk_thick, 0.001, 0.03),
            (&mut self.leaflet, 0.012, 0.2),
            (&mut self.leaflets, 3.0, 24.0),
            (&mut self.fullness, 0.2, 1.5),
            (&mut self.wind, 0.0, 4.0),
            (&mut self.brown_share, 0.0, 1.0),
            (&mut self.yellow_share, 0.0, 1.0),
        ];
        all.extend(self.stalk.iter_mut().chain(&mut self.blade).map(|v| (v, 0.0, 2.0)));
        all.extend(self.branches.iter_mut().map(|v| (v, 2.0, 24.0)));
        all.extend(self.litter.iter_mut().map(|v| (v, 0.0, 100.0)));
        all.extend(self.seen.iter_mut().map(|v| (v, 0.0, 200.0)));
        for c in [
            &mut self.green_dark, &mut self.green_light, &mut self.yellow, &mut self.brown_dark, &mut self.brown_light,
            &mut self.litter_dark, &mut self.litter_light,
        ] {
            all.extend(c.iter_mut().map(|v| (v, 0.0, 1.0)));
        }
        all
    }
}

pub struct BrackenPlugin;

impl Plugin for BrackenPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(grow);
    }
}

struct Bracken<'a> {
    recipe: &'a BrackenRecipe,
    /// 0 to be looked at closely, 1 for some way off, 2 for further.
    simple: usize,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl<'a> Bracken<'a> {
    fn new(simple: usize, recipe: &'a BrackenRecipe) -> Self {
        Self { recipe, simple, positions: vec![], normals: vec![], colors: vec![], indices: vec![] }
    }

    /// `size` is 1 in the middle of a thicket and less at its edge.
    fn plant(&mut self, foot: Vec3, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(149).wrapping_add(i));
        let many = 1 + ((r(0) * 2.2 + size * 1.2) * self.recipe.fronds) as u32;
        let size = size * self.recipe.size;
        let first = r(1) * TAU;
        for n in 0..many {
            let k = 10 + n * 8;
            let turn = first + n as f32 * TAU / many as f32 + (r(k) - 0.5) * 1.3;
            let apart = Vec2::from_angle(turn + r(k + 1)) * 0.07 * n as f32;
            self.frond(foot + Vec3::new(apart.x, -0.03, apart.y), turn, size * (0.70 + 0.45 * r(k + 2)), seed.wrapping_mul(977).wrapping_add(n * 131));
        }
    }

    /// Last year's fronds, lying dark and brown under it: they hide the turf, and
    /// without them it seems to float. `up` is the slope they lie on.
    fn litter(&mut self, foot: Vec3, up: Vec3, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(211).wrapping_add(i));
        let across = up.cross(Vec3::Z).normalize_or(Vec3::X);
        let along = across.cross(up);
        let on = |v: Vec2| across * v.x + along * v.y;
        // Fewer and broader from further off.
        let (many, broad) = (self.recipe.litter[self.simple] as u32, [1.0, 1.8, 3.4][self.simple]);
        let size = size * self.recipe.size;
        let (dark, light) = (Vec3::from(self.recipe.litter_dark), Vec3::from(self.recipe.litter_light));
        for i in 0..many {
            let k = i * 6;
            let way = Vec2::from_angle(r(k) * TAU);
            let at = Vec2::from_angle(r(k + 1) * TAU) * 0.46 * size * r(k + 2).sqrt();
            let long = size * (0.10 + 0.16 * r(k + 3));
            let wide = way.perp() * 0.013 * size * broad * (0.6 + 0.8 * r(k + 4));
            let lift = up * (0.012 + 0.030 * r(k + 5));
            let color = dark.lerp(light, r(k + 4) * r(k + 5)).min(Vec3::splat(0.85));
            let from = foot + on(at - way * long * 0.5) + lift;
            self.leaf([from - on(wide), from + on(wide), foot + on(at + way * long) + lift * 0.6], up, color, 0.0);
        }
    }

    fn frond(&mut self, foot: Vec3, turn: f32, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(101).wrapping_add(i));
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        // Most to the knee, some to the hip: a roof with steps in it, not a carpet.
        let recipe = self.recipe;
        let stalk = size * (recipe.stalk[0] + recipe.stalk[1] * r(0) * r(0).sqrt());
        let long = size * (recipe.blade[0] + recipe.blade[1] * r(1));
        let lean = 0.16 + 0.26 * r(2);
        // How steeply the blade sets off, and how far it has bent over by its tip.
        let (rise, droop) = (0.75 + 0.35 * r(3), 0.95 + 0.55 * r(4));
        let bend = (r(5) - 0.5) * 0.7;
        let tint = self.tint(r(6), r(7));
        let sways = |high: f32| (0.055 * high * high).min(0.09) * recipe.wind;

        // The stalk: straight, thin, brown at the foot.
        let neck = foot + out * stalk * lean + Vec3::Y * stalk;
        self.stalk(foot, neck, recipe.stalk_thick * size, tint, sways(stalk));

        let pairs = recipe.branches[self.simple] as usize;
        let steps = pairs + 1;
        let mut at = neck;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let slope = rise - droop * t.sqrt() * 1.25;
            let heading = turn + bend * t;
            let flat = Vec3::new(heading.cos(), 0.0, heading.sin());
            let ahead = flat * slope.cos() + Vec3::Y * slope.sin();
            let across = Vec3::new(-flat.z, 0.0, flat.x);
            let up = ahead.cross(across) * -1.0;
            let up = if up.y < 0.0 { -up } else { up };
            // Side branches stand wide apart below and close towards the tip.
            let step = long * (1.45 - 0.9 * t) / steps as f32;
            // Three-cornered: the lowest pair is the longest, or nearly.
            let reach = long * 0.50 * (1.0 - t).powf(0.82) * if i == 0 { 0.88 } else { 1.0 };
            for side in [-1.0f32, 1.0] {
                let k = 20 + i as u32 * 6 + if side > 0.0 { 3 } else { 0 };
                let sweep = 0.24 + 0.30 * t + 0.16 * (r(k) - 0.5);
                let own = reach * (0.86 + 0.24 * r(k + 1));
                let way = (across * side + ahead * sweep + up * (0.20 * (r(k + 2) - 0.35))).normalize();
                let shade = tint * (0.84 + 0.30 * r(k + 2)) * (0.86 + 0.14 * t);
                self.branch(at + ahead * step * 0.35 * r(k), way, ahead, up, own, step, shade, sways(at.y - foot.y));
            }
            let next = at + ahead * step;
            if self.simple == 0 {
                self.strip(at, next, across * 0.0024 * size * (1.1 - t), up, tint * 0.8, sways(at.y - foot.y));
            }
            at = next;
        }
        // The very tip, all grown together.
        let flat = Vec3::new((turn + bend).cos(), 0.0, (turn + bend).sin());
        let across = Vec3::new(-flat.z, 0.0, flat.x) * long * 0.022;
        let tip = at + (flat * 0.9 - Vec3::Y * 0.35) * long * 0.09;
        self.leaf([at - across, at + across, tip], Vec3::Y, tint, sways(at.y - foot.y));
    }

    /// Green, yellower in some, and here and there one that has died and gone brown.
    fn tint(&self, own: f32, luck: f32) -> Vec3 {
        let recipe = self.recipe;
        if luck < recipe.brown_share {
            return Vec3::from(recipe.brown_dark).lerp(Vec3::from(recipe.brown_light), own);
        }
        let green = Vec3::from(recipe.green_dark).lerp(Vec3::from(recipe.green_light), own);
        if luck < recipe.yellow_share { green.lerp(Vec3::from(recipe.yellow), 0.55) } else { green }
    }

    /// A side branch: a thin rib with small leaves both ways, long in its
    /// lower half and running out to a point.
    #[allow(clippy::too_many_arguments)]
    fn branch(&mut self, from: Vec3, way: Vec3, ahead: Vec3, up: Vec3, long: f32, apart: f32, tint: Vec3, sway: f32) {
        // Never wider than the room between it and the next.
        let half = (apart * self.recipe.fullness).min(long * 0.27);
        let hang = |u: f32| from + way * long * u - Vec3::Y * long * 0.20 * u * u;
        let off = (ahead - way * ahead.dot(way)).normalize_or(ahead);
        let leaves = match self.simple {
            0 => ((long / self.recipe.leaflet) as usize).clamp(3, self.recipe.leaflets as usize),
            1 => ((long / 0.085) as usize).clamp(1, 3),
            _ => 1,
        };
        // Further off fewer leaves have to fill the same room.
        let filled = [0.96, 1.0, 1.0][self.simple];
        for i in 0..leaves {
            let u = i as f32 / leaves as f32;
            let each = 1.0 / leaves as f32;
            let (a, b) = (hang(u), hang(u + each * filled));
            // Broadest a third of the way out.
            let wide = half * (0.72 + 0.9 * u).min(1.0) * (1.0 - u).powf(0.7) * if self.simple == 0 { 1.12 } else { 1.0 };
            for side in [-1.0f32, 1.0] {
                let tip = hang((u + each * 0.75).min(1.0)) + off * side * wide - up * wide * 0.16;
                let tip = if leaves == 1 { tip - way * long * 0.45 } else { tip };
                let end = if leaves == 1 { hang(1.0) } else { b };
                let normal = (up + off * side * 0.30).normalize_or(up);
                self.leaf([a, end, tip], normal, tint * if side > 0.0 { 1.06 } else { 0.94 }, sway + 0.006 * self.recipe.wind * u);
            }
        }
        if self.simple == 0 {
            // What is left at the end.
            let u = 1.0 - 0.6 / leaves as f32;
            let w = off * half * 0.14;
            self.leaf([hang(u) - w, hang(u) + w, hang(1.06)], up, tint, sway);
        }
    }

    fn stalk(&mut self, from: Vec3, to: Vec3, thick: f32, tint: Vec3, sway: f32) {
        let sides = if self.simple == 0 { 3 } else { 2 };
        let first = self.positions.len() as u32;
        for (at, color, sway, thick) in [(from, Vec3::new(0.050, 0.030, 0.016), 0.0, thick * 1.25), (to, tint.lerp(Vec3::new(0.13, 0.12, 0.035), 0.5), sway, thick)] {
            for k in 0..sides {
                let a = Vec2::from_angle(k as f32 * TAU / sides as f32 + 0.6);
                let out = Vec3::new(a.x, 0.0, a.y);
                self.point(at + out * thick, (out + Vec3::Y * 0.4).normalize(), color, sway);
            }
        }
        for k in 0..if sides == 2 { 1 } else { sides } {
            let n = (k + 1) % sides;
            self.indices.extend([first + k, first + sides + k, first + n, first + n, first + sides + k, first + sides + n]);
        }
    }

    fn strip(&mut self, from: Vec3, to: Vec3, half: Vec3, up: Vec3, color: Vec3, sway: f32) {
        let first = self.positions.len() as u32;
        for p in [from - half, from + half, to - half, to + half] {
            self.point(p + up * 0.001, up, color, sway);
        }
        self.indices.extend([first, first + 1, first + 2, first + 1, first + 3, first + 2]);
    }

    fn leaf(&mut self, corners: [Vec3; 3], normal: Vec3, color: Vec3, sway: f32) {
        let first = self.positions.len() as u32;
        for (i, p) in corners.into_iter().enumerate() {
            // Paler at the tip, darker where it joins.
            self.point(p, normal, color * if i == 2 { 1.14 } else { 0.86 }, sway);
        }
        self.indices.extend([first, first + 1, first + 2]);
    }

    fn point(&mut self, at: Vec3, normal: Vec3, color: Vec3, sway: f32) {
        self.positions.push(at.to_array());
        self.normals.push(normal.to_array());
        self.colors.push(color.extend(sway).to_array());
    }

    /// Low down under the roof of blades it is dark.
    fn shaded(&mut self, floor: impl Fn(Vec3) -> f32) {
        for (p, c) in self.positions.iter().zip(&mut self.colors) {
            let high = (Vec3::from(*p).y - floor(Vec3::from(*p))).max(0.0);
            let light = 0.36 + 0.64 * (high / 0.75).min(1.0);
            for v in &mut c[..3] {
                *v = (*v * light).min(1.0);
            }
        }
    }

    fn mesh(self) -> Mesh {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices));
        packed(mesh, AttributeQuantization::Unorm8)
    }
}

/// Where one stands, the slope there, how big it is, and its seed.
pub(super) type One = (Vec3, Vec3, f32, u32);
type Stands = HashMap<(i32, i32), Vec<One>>;

fn grow(
    ready: On<Add<Shaped>>,
    mut commands: Commands,
    parts: Query<&Shaped>,
    names: Query<(Entity, &Name)>,
    placed: Query<&Transform>,
    parents: Query<&ChildOf>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
    switches: Res<Switches>,
) {
    if !switches.on("bracken") {
        return;
    }
    let Ok(shaped) = parts.get(ready.entity) else { return };
    let trunks: Vec<Vec2> = names
        .iter()
        .filter(|(_, name)| name.starts_with("pine_") && name.matches('_').count() == 2)
        .map(|(tree, _)| {
            // Nothing has told the trees where they are yet, so ask upwards.
            let mut at = Mat4::IDENTITY;
            let mut above = Some(tree);
            while let Some(one) = above {
                at = placed.get(one).map_or(Mat4::IDENTITY, |t| t.to_matrix()) * at;
                above = parents.get(one).ok().map(ChildOf::parent);
            }
            at.w_axis.truncate().xz()
        })
        .collect();
    let Some(mesh) = meshes.get(&shaped.whole) else { return };
    // Not in the house, nor against its walls.
    let built = |p: Vec3| [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().any(|d| area.room_at(p + *d * 0.8 + Vec3::Y).is_some());
    let recipe = &area.recipes.bracken;
    let stands = stands(mesh, shaped, &trunks, built, recipe);
    let [near, middling, far] = recipe.seen;
    // In order, whatever the file says.
    let seen = [0.0, near, middling.max(near), far.max(middling).max(near)];
    let mut drawn = [0; 3];
    let material = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: 0.75, reflectance: 0.2, ..default() },
        extension: PaintedLight::new(&area, Kind::Leaf),
    });
    for ((x, z), plants) in &stands {
        if drawn.iter().sum::<usize>() > MOST {
            warn!("bracken: the recipe asks for more than {MOST} triangles; the rest is left out");
            break;
        }
        let high = plants.iter().map(|p| p.0.y).sum::<f32>() / plants.len() as f32 + 0.5;
        let middle = Vec3::new((*x as f32 + 0.5) * STAND, high, (*z as f32 + 0.5) * STAND);
        for simple in 0..3 {
            let stand = stand(plants, middle, simple, recipe);
            drawn[simple] += stand.indices.len() / 3;
            let mesh = meshes.add(stand.mesh());
            // Close by, the shadow is thrown by the simpler shape: the full one twice was the dearest
            // thing about it. Under trees nobody misses the shadow a few steps away.
            if simple == 1 && recipe.shadow {
                commands.spawn((
                    (InArea, Layer::Plants),
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(middle),
                    VisibilityRange::abrupt(seen[0], seen[1]),
                    SHADOW_ONLY,
                ));
            }
            commands.spawn((
                (InArea, Layer::Plants),
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(middle),
                VisibilityRange::abrupt(seen[simple], seen[simple + 1]),
                NotShadowCaster,
            ));
        }
    }
    info!("bracken: {} plants under {} pines, in {} stands; {drawn:?} triangles", stands.values().map(Vec::len).sum::<usize>(), trunks.len(), stands.len());
}

/// A part of a thicket ready to be drawn: its shape, its middle, from and to how far it is seen,
/// and whether it is only there for its shadow.
pub(super) struct Piece {
    pub mesh: Mesh,
    pub middle: Vec3,
    pub seen: [f32; 2],
    pub shade: bool,
}

/// Fern in thickets wherever `ground` says what lies there, over a square of the world `wide` metres
/// each way from `middle`. Nothing for ground where none should be.
pub(super) fn sown(middle: Vec2, wide: f32, recipe: &BrackenRecipe, ground: impl Fn(Vec2) -> Option<(Vec3, Vec3)>) -> Vec<Vec<One>> {
    const CELL: f32 = 0.5;
    let side = (wide * 2.0 / CELL) as i32;
    let first = (middle - wide) / CELL;
    let first = IVec2::new(first.x.floor() as i32, first.y.floor() as i32);
    let mut stands = Stands::default();
    for k in 0..side * side {
        let cell = first + IVec2::new(k % side, k / side);
        let salt = super::strewn::number(cell.x, cell.y, 0xB7AC);
        let heart = (cell.as_vec2() + 0.5) * CELL;
        let thick = thicket(Vec3::new(heart.x, 0.0, heart.y), 0.0, recipe);
        for n in 0..(CELL * CELL * recipe.plants * thick + pseudo_rand(salt)) as u32 {
            let s = salt.wrapping_add(n * 3 + 1);
            let at = (cell.as_vec2() + Vec2::new(pseudo_rand(s), pseudo_rand(s + 1))) * CELL;
            if thick > 0.0 && let Some((spot, up)) = ground(at) {
                stands.entry(((at.x / STAND).floor() as i32, (at.y / STAND).floor() as i32)).or_default().push((spot, up, 0.62 + 0.45 * thick, s));
            }
        }
    }
    stands.into_values().collect()
}

/// The shapes of what was sown together. Any thread can do it.
pub(super) fn pieces(plants: &[One], recipe: &BrackenRecipe) -> Vec<Piece> {
    let middle = plants.iter().map(|p| p.0).sum::<Vec3>() / plants.len().max(1) as f32 + Vec3::Y * 0.5;
    let [near, middling, far] = recipe.seen;
    let seen = [0.0, near, middling.max(near), far.max(middling).max(near)];
    (0..3)
        .flat_map(|simple| {
            let mesh = stand(plants, middle, simple, recipe).mesh();
            // As in `grow`: close by, the simpler shape throws the shadow.
            let shade = (simple == 1 && recipe.shadow).then(|| Piece { mesh: mesh.clone(), middle, seen: [seen[0], seen[1]], shade: true });
            shade.into_iter().chain([Piece { mesh, middle, seen: [seen[simple], seen[simple + 1]], shade: false }])
        })
        .collect()
}

fn stand<'a>(plants: &[One], middle: Vec3, simple: usize, recipe: &'a BrackenRecipe) -> Bracken<'a> {
    let mut all = Bracken::new(simple, recipe);
    for &(foot, slope, size, seed) in plants {
        let mut one = Bracken::new(simple, recipe);
        one.plant(foot - middle, size, seed);
        one.shaded(|_| foot.y - middle.y);
        one.litter(foot - middle, slope, size, seed);
        let first = all.positions.len() as u32;
        all.positions.extend(one.positions);
        all.normals.extend(one.normals);
        all.colors.extend(one.colors);
        all.indices.extend(one.indices.iter().map(|i| i + first));
    }
    all
}

/// In thickets under the trees, with ways through between them.
fn stands(mesh: &Mesh, shaped: &Shaped, trunks: &[Vec2], built: impl Fn(Vec3) -> bool, recipe: &BrackenRecipe) -> Stands {
    let mut stands = Stands::default();
    let (Some(VertexAttributeValues::Float32x3(at)), Some(color), Some(indices), Some(VertexAttributeValues::Float32x2(joins))) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        mesh.indices(),
        mesh.attribute(Mesh::ATTRIBUTE_UV_0),
    ) else {
        return stands;
    };
    let grass = |i: usize| match color {
        VertexAttributeValues::Float32x4(c) => c[i][1],
        VertexAttributeValues::Unorm8x4(c) => c[i][1] as f32 / 255.0,
        VertexAttributeValues::Unorm16x4(c) => c[i][1] as f32 / 65535.0,
        _ => 0.0,
    };
    let corners: Vec<usize> = indices.iter().collect();
    for (n, tri) in corners.chunks_exact(3).take(shaped.faces_from).enumerate() {
        // Well inside the turf: off the path, the sand and the floor of the house.
        if tri.iter().any(|&i| joins[i][0] < 0.5 || grass(i) < 0.9) {
            continue;
        }
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let across = (b - a).cross(c - a);
        let heart = (a + b + c) / 3.0;
        let up = across.normalize_or(Vec3::Y);
        let up = if up.y < 0.0 { -up } else { up };
        if up.y < 0.75 {
            continue;
        }
        let trunk = trunks.iter().map(|t| t.distance(heart.xz())).fold(f32::MAX, f32::min);
        if trunk > recipe.reach + 2.0 {
            continue;
        }
        let salt = (n as u32).wrapping_mul(64).wrapping_add(7 << 27);
        let thick = thicket(heart, trunk, recipe);
        for k in 0..(across.length() * 0.5 * recipe.plants * thick + pseudo_rand(salt)) as u32 {
            let s = salt.wrapping_add(k * 3 + 1);
            let (mut u, mut v) = (pseudo_rand(s), pseudo_rand(s + 1));
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let spot = a + (b - a) * u + (c - a) * v;
            if trunks.iter().any(|t| t.distance(spot.xz()) < 0.45) || built(spot) {
                continue;
            }
            stands.entry(((spot.x / STAND).floor() as i32, (spot.z / STAND).floor() as i32)).or_default().push((spot, up, 0.62 + 0.45 * thick, s));
        }
    }
    stands
}

/// 1 where they stand thickest, 0 where none do.
fn thicket(at: Vec3, trunk: f32, recipe: &BrackenRecipe) -> f32 {
    let near = ((recipe.reach - trunk) / 2.5).clamp(0.0, 1.0);
    let company = patchy(at.x / recipe.thickets + 17.0, at.z / recipe.thickets, 61) * 0.65 + patchy(at.x / 1.3, at.z / 1.3 + 5.0, 67) * 0.35;
    near * ((company - recipe.open) * 5.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fronds_are_whole_and_stand_knee_high() {
        let recipe = BrackenRecipe::default();
        for seed in 0..60 {
            for simple in 0..3 {
                let mut plant = Bracken::new(simple, &recipe);
                plant.plant(Vec3::ZERO, 1.0, seed * 7919);
                plant.shaded(|_| 0.0);
                plant.litter(Vec3::ZERO, Vec3::new(0.3, 0.9, 0.3).normalize(), 1.0, seed);
                assert!(plant.indices.iter().all(|i| (*i as usize) < plant.positions.len()));
                assert!(plant.positions.iter().chain(&plant.normals).flatten().all(|v| v.is_finite()));
                assert!(plant.colors.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
                let high = plant.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
                assert!((0.4..1.9).contains(&high), "{high} m");
                let most = [2600, 900, 170][simple];
                assert!(plant.indices.len() / 3 < most, "{} triangles", plant.indices.len() / 3);
            }
        }
    }

    /// Every number of every point, and where they stand, in one.
    fn fingerprint(recipe: &BrackenRecipe) -> u64 {
        let mut all = 0xcbf2_9ce4_8422_2325u64;
        let mut take = |bits: u32| all = (all ^ bits as u64).wrapping_mul(0x0100_0000_01b3);
        let r = |i: u32| pseudo_rand(i * 31 + 5);
        let plants: Vec<One> = (0..24u32)
            .map(|i| (Vec3::new(r(i * 4) * 6.0, r(i * 4 + 1), r(i * 4 + 2) * 6.0), Vec3::new(0.2, 0.9, 0.1).normalize(), 0.62 + 0.45 * r(i * 4 + 3), i * 7919))
            .collect();
        for simple in 0..3 {
            let s = stand(&plants, Vec3::new(3.0, 0.5, 3.0), simple, recipe);
            s.positions.iter().chain(&s.normals).flatten().chain(s.colors.iter().flatten()).for_each(|v| take(v.to_bits()));
            s.indices.iter().for_each(|i| take(*i));
        }
        for i in 0..900 {
            let at = Vec3::new((i % 30) as f32 * 0.7, 0.0, (i / 30) as f32 * 0.7);
            take(thicket(at, i as f32 / 100.0, recipe).to_bits());
        }
        all
    }

    /// The usual recipe is the fern as it was when recipes came in. Changed how it is
    /// built, on purpose? Then this is the new number.
    #[test]
    fn the_usual_recipe_is_the_usual_fern() {
        let mut recipe = BrackenRecipe::default();
        assert_eq!(fingerprint(&recipe), 0xb09f_3954_a6e8_0547, "{:#x}", fingerprint(&recipe));
        recipe.green_light[1] = 0.151;
        assert_ne!(fingerprint(&recipe), 0xb09f_3954_a6e8_0547);
    }

    /// Whatever is in the file: it can be read, and what it asks for is whole.
    #[test]
    fn the_recipe_in_the_file_can_be_grown() {
        let mut extremes = [BrackenRecipe::default(), BrackenRecipe::default()];
        extremes[0].bounds().into_iter().for_each(|(v, least, _)| *v = least);
        extremes[1].bounds().into_iter().for_each(|(v, _, most)| *v = most);
        for recipe in extremes.iter().chain([&crate::recipes::from_file::<BrackenRecipe>()]) {
            for simple in 0..3 {
                let s = stand(&[(Vec3::ZERO, Vec3::Y, 1.0, 5)], Vec3::ZERO, simple, recipe);
                assert!(s.positions.iter().chain(&s.normals).flatten().chain(s.colors.iter().flatten()).all(|v| v.is_finite()));
                assert!(s.colors.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
            }
        }
    }

    /// Where the thickets are, to know where to stand for a picture.
    #[test]
    #[ignore]
    fn where_they_are() {
        let trees = [[-13.7, 27.4], [-15.6, 52.5], [-18.6, 33.1], [0.2, 51.6], [11.3, 57.9], [-28.0, 35.5], [-11.0, 50.9], [-1.8, 43.6], [-14.1, 38.2], [6.5, 57.8], [-8.4, 37.7], [6.0, 26.9], [-20.7, 47.4], [-7.7, 45.9], [1.0, 36.4], [11.0, 43.5], [-4.8, 30.5], [-10.6, 42.1], [-7.1, 24.6], [0.8, 21.6]].map(Vec2::from);
        for z in 0..44 {
            let row: String = (0..50)
                .map(|x| {
                    let p = Vec3::new(18.0 - x as f32, 0.0, 18.0 + z as f32);
                    let trunk = trees.iter().map(|t| t.distance(p.xz())).fold(f32::MAX, f32::min);
                    if trunk < 0.75 { 'T' } else { b" .:-=+*#%@"[(thicket(p, trunk, &crate::recipes::from_file()) * 9.0) as usize] as char }
                })
                .collect();
            println!("{:>3} {row}", 18 + z);
        }
    }

    /// For looking at without the game: `scripts/look/bracken.py`.
    #[test]
    #[ignore]
    fn drawn_to_a_file() {
        // As the file has it, so that a changed number can be looked at.
        let recipe = crate::recipes::from_file::<BrackenRecipe>();
        let plants: Vec<_> = (0..40u32)
            .map(|i| (Vec3::new(pseudo_rand(i * 5) * 4.0 - 2.0, 0.0, pseudo_rand(i * 5 + 1) * 4.0 - 2.0), Vec3::Y, 0.7 + 0.35 * pseudo_rand(i * 5 + 2), i * 7919))
            .collect();
        for simple in 0..3 {
            for (name, plants) in [("one", &plants[3..4]), ("many", &plants[..])] {
                let s = stand(plants, if name == "one" { plants[0].0 } else { Vec3::ZERO }, simple, &recipe);
                let text = format!("[{:?},{:?},{:?},{:?}]", s.positions, s.normals, s.colors, s.indices);
                std::fs::write(format!("target/bracken-{name}-{simple}.json"), text).unwrap();
            }
        }
    }
}
