//! Flowers of a meadow by the sea: thrift, ox-eye daisy, meadow buttercup and bird's-foot
//! trefoil, after `reference/thrift`, `daisy`, `buttercup` and `trefoil`. They stand in drifts,
//! each kind in its own, running into each other; thicker along paths and in the open,
//! thinner under the pines. Note 37. Switch `flowers`.
//!
//! They wear the paint of mullein (`PaintedLight::mullein`): every point brings its colour, and
//! its alpha says how far wind moves it; 2 is added to the second uv so that nothing is taken for
//! a felted leaf.

use std::f32::consts::TAU;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use serde::{Deserialize, Serialize};

use super::edges::Shaped;
use super::grass::packed;
use super::heather::Taken;
use super::herbs::patchy;
use super::painted::{Painted, PaintedLight};
use super::pseudo_rand;
use super::soft::Further;
use crate::area::CurrentArea;
use crate::player::PlayerCamera;
use crate::recipes::Recipe;

/// One kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowerRecipe {
    /// Plants to a square metre in the middle of a drift.
    plants: f32,
    /// How wide the drifts are, in metres, and how much of the meadow is without: 0 to 1.
    drift: f32,
    open: f32,
    /// How high it stands, in metres: at the least, and what luck adds.
    tall: [f32; 2],
    /// Flowers to a plant: at the least, and what luck adds.
    heads: [f32; 2],
    /// Half the width of a flower, in metres.
    wide: f32,
    /// How many are over.
    withered: f32,
    /// Petals in their depth and at the rim; the middle, or for trefoil the buds; when it is over.
    dark: [f32; 3],
    light: [f32; 3],
    heart: [f32; 3],
    dead: [f32; 3],
}

/// All of them: `assets/recipes/flowers.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowersRecipe {
    /// Metres from the eye up to which they are drawn in full, simply, and as dots.
    seen: [f32; 3],
    /// How much larger the dots are, and what share of the flowers still has one.
    dots: [f32; 2],
    /// How much more of the meadow they take along paths and edges, and how many metres that reaches.
    by_path: [f32; 2],
    /// How many are left under a pine, and how far out from its trunk that reaches.
    shade: [f32; 2],
    /// Where they stand thickest: x, z, how far that reaches. Elsewhere the share `elsewhere` of it.
    places: Vec<[f32; 3]>,
    elsewhere: f32,
    /// Where thrift covers the turf in cushions and little else flowers, as on a headland in the salt wind: x, z, how far.
    pub(super) pinks: Vec<[f32; 3]>,
    stem: [f32; 3],
    leaf: [f32; 3],
    wind: f32,
    thrift: FlowerRecipe,
    daisy: FlowerRecipe,
    buttercup: FlowerRecipe,
    trefoil: FlowerRecipe,
}

impl Default for FlowersRecipe {
    fn default() -> Self {
        Self {
            seen: [7.0, 22.0, 130.0],
            dots: [1.85, 1.0],
            by_path: [0.13, 4.0],
            shade: [0.3, 2.6],
            places: vec![[-14.0, 34.0, 30.0], [-64.0, 50.0, 26.0]],
            elsewhere: 0.06,
            pinks: vec![[-120.0, -6.0, 15.0], [-141.0, -22.0, 16.0]],
            stem: [0.085, 0.14, 0.03],
            leaf: [0.026, 0.062, 0.012],
            wind: 1.0,
            thrift: FlowerRecipe {
                plants: 4.0,
                drift: 5.5,
                open: 0.61,
                tall: [0.14, 0.12],
                heads: [5.0, 11.0],
                wide: 0.0125,
                withered: 0.14,
                dark: [0.52, 0.16, 0.44],
                light: [0.86, 0.34, 0.72],
                heart: [0.55, 0.24, 0.48],
                dead: [0.5, 0.35, 0.22],
            },
            daisy: FlowerRecipe {
                plants: 7.5,
                drift: 8.0,
                open: 0.585,
                tall: [0.3, 0.26],
                heads: [2.0, 4.0],
                wide: 0.024,
                withered: 0.05,
                dark: [0.62, 0.62, 0.58],
                light: [0.84, 0.84, 0.8],
                heart: [0.8, 0.46, 0.012],
                dead: [0.22, 0.16, 0.07],
            },
            buttercup: FlowerRecipe {
                plants: 7.0,
                drift: 7.0,
                open: 0.585,
                tall: [0.26, 0.24],
                heads: [3.0, 5.0],
                wide: 0.0145,
                withered: 0.06,
                dark: [0.72, 0.36, 0.004],
                light: [0.95, 0.66, 0.006],
                heart: [0.66, 0.4, 0.01],
                dead: [0.1, 0.14, 0.03],
            },
            trefoil: FlowerRecipe {
                plants: 5.0,
                drift: 4.0,
                open: 0.61,
                tall: [0.09, 0.09],
                heads: [6.0, 10.0],
                wide: 0.0135,
                withered: 0.06,
                dark: [0.84, 0.5, 0.006],
                light: [0.92, 0.68, 0.02],
                heart: [0.72, 0.18, 0.012],
                dead: [0.16, 0.1, 0.04],
            },
        }
    }
}

impl FlowersRecipe {
    fn kind(&self, kind: Kind) -> &FlowerRecipe {
        match kind {
            Kind::Thrift => &self.thrift,
            Kind::Daisy => &self.daisy,
            Kind::Buttercup => &self.buttercup,
            Kind::Trefoil => &self.trefoil,
        }
    }

    /// How much more, or less, grows here than a metre further on.
    fn place(&self, x: f32, z: f32) -> f32 {
        self.elsewhere + (1.0 - self.elsewhere) * within(&self.places, x, z)
    }

    /// 1 where the sea pinks are, 0 a little way off.
    fn pink(&self, x: f32, z: f32) -> f32 {
        within(&self.pinks, x, z)
    }
}

fn within(places: &[[f32; 3]], x: f32, z: f32) -> f32 {
    places.iter().map(|[px, pz, wide]| 1.0 - ((x - px).hypot(z - pz) / wide.max(1.0) - 0.7).clamp(0.0, 0.3) / 0.3).fold(0.0, f32::max)
}

impl Recipe for FlowersRecipe {
    const NAME: &'static str = "flowers";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![(&mut self.elsewhere, 0.0, 1.0), (&mut self.wind, 0.0, 4.0)];
        all.extend(self.seen.iter_mut().map(|v| (v, 0.0, 200.0)));
        let [larger, share] = &mut self.dots;
        all.extend([(larger, 0.5, 4.0), (share, 0.0, 1.0)]);
        let [more, reach] = &mut self.by_path;
        all.extend([(more, 0.0, 1.0), (reach, 0.1, 30.0)]);
        let [left, out] = &mut self.shade;
        all.extend([(left, 0.0, 1.0), (out, 0.1, 10.0)]);
        all.extend(self.places.iter_mut().chain(&mut self.pinks).flatten().map(|v| (v, -300.0, 300.0)));
        all.extend(self.stem.iter_mut().chain(&mut self.leaf).map(|v| (v, 0.0, 1.0)));
        for f in [&mut self.thrift, &mut self.daisy, &mut self.buttercup, &mut self.trefoil] {
            all.extend([(&mut f.plants, 0.0, 20.0), (&mut f.drift, 0.5, 60.0), (&mut f.open, 0.0, 1.0), (&mut f.wide, 0.002, 0.1), (&mut f.withered, 0.0, 1.0)]);
            all.extend(f.tall.iter_mut().map(|v| (v, 0.02, 1.2)));
            all.extend(f.heads.iter_mut().map(|v| (v, 0.0, 40.0)));
            all.extend(f.dark.iter_mut().chain(&mut f.light).chain(&mut f.heart).chain(&mut f.dead).map(|v| (v, 0.0, 1.0)));
        }
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Thrift,
    Daisy,
    Buttercup,
    Trefoil,
}

const KINDS: [Kind; 4] = [Kind::Thrift, Kind::Daisy, Kind::Buttercup, Kind::Trefoil];

/// One plant: where, what, and the number its shape comes from.
#[derive(Clone, Copy)]
pub struct Spot {
    at: Vec3,
    kind: Kind,
    seed: u32,
}

impl Spot {
    /// Low ones would drown in turf, so it keeps short round them: where, and how far.
    pub fn low(&self) -> Option<(Vec2, f32)> {
        matches!(self.kind, Kind::Thrift | Kind::Trefoil).then_some((self.at.xz(), 0.10))
    }
}

/// Plots this wide, each drawn three ways: close by, some way off, and as dots.
const PLOT: f32 = 8.0;
/// Only where somebody can come near, as mullein.
pub const REACH: f32 = 75.0;

/// Where they stand. `first` is the number of the first triangle, as for grass; `within` how far
/// from the middle they may be; `taken` is where bushes are, `pines` where trunks are.
pub(super) fn spots(mesh: &Mesh, shaped: &Shaped, first: usize, within: f32, recipe: &FlowersRecipe, taken: &Taken, pines: &[Vec2]) -> Vec<Spot> {
    let mut spots = vec![];
    let (Some(VertexAttributeValues::Float32x3(at)), Some(color), Some(indices), Some(VertexAttributeValues::Float32x2(joins))) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        mesh.indices(),
        mesh.attribute(Mesh::ATTRIBUTE_UV_0),
    ) else {
        return spots;
    };
    let grass = |i: usize| match color {
        VertexAttributeValues::Float32x4(c) => c[i][1],
        VertexAttributeValues::Unorm8x4(c) => c[i][1] as f32 / 255.0,
        VertexAttributeValues::Unorm16x4(c) => c[i][1] as f32 / 65535.0,
        _ => 0.0,
    };
    let corners: Vec<usize> = indices.iter().collect();
    for (n, tri) in corners.chunks_exact(3).take(shaped.faces_from).enumerate().map(|(n, tri)| (n + first, tri)) {
        // In the turf, off the path and the sand.
        if tri.iter().any(|&i| joins[i][0] < 0.12 || grass(i) < 0.7) {
            continue;
        }
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let across = (b - a).cross(c - a);
        let heart = (a + b + c) / 3.0;
        if heart.x.abs().max(heart.z.abs()) > within || heart.y < 2.0 || across.normalize_or(Vec3::Y).y.abs() < 0.72 {
            continue;
        }
        let inside = tri.iter().map(|&i| joins[i][0]).sum::<f32>() / 3.0;
        let beside = recipe.by_path[0] * (-inside / recipe.by_path[1]).exp();
        let pine = pines.iter().map(|p| p.distance(heart.xz())).fold(f32::MAX, f32::min);
        let light = recipe.shade[0] + (1.0 - recipe.shade[0]) * ((pine / recipe.shade[1] - 0.6) / 0.6).clamp(0.0, 1.0);
        let (here, wide) = (recipe.place(heart.x, heart.z), light * across.length() * 0.5);
        let pink = recipe.pink(heart.x, heart.z);
        for (k, kind) in KINDS.into_iter().enumerate() {
            let (f, k) = (recipe.kind(kind), k as u32);
            // Thrift holds on where little else does: at the rim, over rock and sand.
            let beside = if kind == Kind::Thrift { beside * 1.6 } else { beside };
            let lie = patchy(heart.x / f.drift + 17.0 * k as f32, heart.z / f.drift - 9.0 * k as f32, 61 + k * 6);
            // Dense in the middle and ragged at the rim: finer spots in it, and a few strays.
            let fine = patchy(heart.x / 1.1, heart.z / 1.1, 83 + k * 6) - 0.5;
            let (here, open) = if kind == Kind::Thrift { (here.max(pink) * wide, f.open - 0.12 * pink) } else { (here * wide, f.open) };
            let thick = ((lie + beside + fine * 0.22 - open) / 0.16).clamp(0.0, 1.0).powf(1.4).max(0.012);
            let salt = (n as u32).wrapping_mul(256).wrapping_add(k << 6).wrapping_add(7 << 27);
            for i in 0..((here * f.plants * thick + pseudo_rand(salt)) as u32).min(20) {
                let seed = salt.wrapping_add(i * 3 + 1);
                let (mut u, mut v) = (pseudo_rand(seed), pseudo_rand(seed + 1));
                if u + v > 1.0 {
                    (u, v) = (1.0 - u, 1.0 - v);
                }
                let spot = a + (b - a) * u + (c - a) * v;
                if taken.room(spot) > 0.7 && pine > 0.45 {
                    spots.push(Spot { at: spot, kind, seed });
                }
            }
        }
    }
    spots
}

/// What they wear.
pub fn paint(area: &CurrentArea, painted: &mut Assets<Painted>) -> Handle<Painted> {
    painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: 0.9, reflectance: 0.1, ..default() },
        extension: PaintedLight::mullein(area),
    })
}

/// A plot as it is drawn some way off, and all it takes to draw it for somebody who stands in it. That is
/// ten times as much, so it is made on another thread when one comes near, and goes when one has left.
#[derive(Component)]
pub struct UpClose {
    spots: Arc<[Spot]>,
    recipe: Arc<FlowersRecipe>,
    coming: Option<Task<Mesh>>,
    /// The fine drawing, and pictures since it was put there: it needs a moment before it can take over.
    here: Option<(Entity, u8)>,
}

/// How far before it is needed the fine drawing is asked for, and how far beyond that it is kept.
const EARLY: f32 = 6.0;
const KEPT: f32 = 4.0;

/// Makes them something to draw, seen no further than `far`: each plot for some way off, then as dots.
pub fn pieces(spots: &[Spot], recipe: &FlowersRecipe, far: f32) -> Vec<(Mesh, Vec3, VisibilityRange, Option<UpClose>)> {
    let mut pieces = vec![];
    let mut plots: HashMap<IVec2, Vec<Spot>> = HashMap::default();
    for spot in spots {
        plots.entry((spot.at.xz() / PLOT).floor().as_ivec2()).or_default().push(*spot);
    }
    let [near, middling, most] = recipe.seen;
    let middling = middling.max(near);
    let mut drawn = [0; 2];
    let numbers = Arc::new(recipe.clone());
    for (key, mut plants) in plots {
        let high = plants.iter().map(|p| p.at.y).sum::<f32>() / plants.len() as f32 + 0.2;
        let middle = Vec3::new((key.x as f32 + 0.5) * PLOT, high, (key.y as f32 + 0.5) * PLOT);
        plants.iter_mut().for_each(|p| p.at -= middle);
        let plants: Arc<[Spot]> = plants.into();
        for (simple, seen) in [(1, VisibilityRange::abrupt(0.0, middling)), (2, VisibilityRange::abrupt(middling, most.min(far).max(middling)))] {
            let Some(mesh) = plot(&plants, recipe, simple) else { continue };
            drawn[simple - 1] += mesh.indices().map_or(0, |i| i.len() / 3);
            let close = (simple == 1).then(|| UpClose { spots: plants.clone(), recipe: numbers.clone(), coming: None, here: None });
            pieces.push((mesh, middle, seen, close));
        }
    }
    debug!("flowers: {} plants, {drawn:?} triangles", spots.len());
    pieces
}

/// Plants that stand round the middle of their plot, as one.
fn plot(plants: &[Spot], recipe: &FlowersRecipe, simple: usize) -> Option<Mesh> {
    let mut shape = Shape { recipe, simple, ..Shape::new(recipe) };
    plants.iter().for_each(|p| shape.plant(p, p.at));
    (!shape.indices.is_empty()).then(|| shape.mesh())
}

/// The fine drawing of the plots round the player.
pub fn come_close(
    mut commands: Commands,
    eye: Single<&GlobalTransform, With<PlayerCamera>>,
    further: Res<Further>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plots: Query<(Entity, &GlobalTransform, &MeshMaterial3d<Painted>, &mut VisibilityRange, &mut UpClose)>,
) {
    let mut busy = plots.iter().filter(|p| p.4.coming.is_some()).count();
    for (plot_here, at, paint, mut seen, mut up) in &mut plots {
        let [near, middling, _] = up.recipe.seen;
        let middling = middling.max(near);
        let far = at.translation().distance(eye.translation());
        let come = further.at(near) + EARLY;
        let wanted = far < come;
        if up.coming.is_none() && up.here.is_none() && !wanted {
            continue;
        }
        if let Some((fine, age)) = up.here {
            if far > come + KEPT {
                commands.entity(fine).despawn();
                up.here = None;
                *seen = VisibilityRange::abrupt(0.0, middling);
            } else if age < 4 {
                up.here = Some((fine, age + 1));
                if age == 3 {
                    // Both change in one picture.
                    commands.entity(fine).insert(VisibilityRange::abrupt(0.0, near));
                    *seen = VisibilityRange::abrupt(near, middling);
                }
            }
        } else if let Some(task) = &mut up.coming {
            let Some(mesh) = check_ready(task) else { continue };
            up.coming = None;
            busy -= 1;
            // Drawn from so near that nobody sees it, until it has reached the graphics card.
            let fine = commands.spawn((ChildOf(plot_here), NotShadowCaster, Mesh3d(meshes.add(mesh)), paint.clone(), Transform::default(), VisibilityRange::abrupt(0.0, 0.01))).id();
            up.here = Some((fine, 0));
        } else if busy < 2 {
            let (spots, recipe) = (up.spots.clone(), up.recipe.clone());
            up.coming = Some(AsyncComputeTaskPool::get().spawn(async move { plot(&spots, &recipe, 0).unwrap_or_else(|| Shape::new(&recipe).mesh()) }));
            busy += 1;
        }
    }
}

struct Shape<'a> {
    recipe: &'a FlowersRecipe,
    /// 0 to be looked at closely, 1 for some way off, 2 a dot of colour.
    simple: usize,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

/// A flower on its stalk: its middle, the way it faces, two ways across, and how far wind moves it.
struct Head {
    at: Vec3,
    face: Vec3,
    side: Vec3,
    over: Vec3,
    sway: f32,
}

impl Head {
    fn out(&self, angle: f32) -> Vec3 {
        self.side * angle.cos() + self.over * angle.sin()
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> Vec3 {
    Vec3::from(a).lerp(Vec3::from(b), t.clamp(0.0, 1.0))
}

impl<'a> Shape<'a> {
    fn new(recipe: &'a FlowersRecipe) -> Self {
        Self { recipe, simple: 0, positions: vec![], normals: vec![], colors: vec![], uvs: vec![], indices: vec![] }
    }

    fn point(&mut self, at: Vec3, normal: Vec3, color: Vec3, sway: f32) -> u32 {
        self.positions.push(at.to_array());
        self.normals.push(normal.normalize_or(Vec3::Y).to_array());
        self.colors.push(color.extend(sway).clamp(Vec4::ZERO, Vec4::ONE).to_array());
        self.uvs.push([1.0, 2.5]);
        self.positions.len() as u32 - 1
    }

    fn plant(&mut self, spot: &Spot, root: Vec3) {
        let r = |i: u32| pseudo_rand(spot.seed.wrapping_mul(173).wrapping_add(i));
        let recipe = self.recipe;
        let f = recipe.kind(spot.kind);
        let heads = (f.heads[0] + f.heads[1] * r(0) * r(1).sqrt()).round() as u32;
        let tall = f.tall[0] + f.tall[1] * r(2);
        // How far out from the foot its flowers are.
        let spread = match spot.kind {
            Kind::Thrift => 0.13,
            Kind::Trefoil => 0.22,
            Kind::Daisy => 0.09,
            Kind::Buttercup => 0.12,
        };
        if self.simple < 2 {
            self.leaves(spot, root, spread);
        }
        for i in 0..heads {
            let k = 10 + i * 9;
            if self.simple == 2 && r(k + 8) > recipe.dots[1] {
                continue;
            }
            let angle = i as f32 * 2.4 + r(3) * TAU + (r(k) - 0.5) * 1.1;
            let way = Vec3::new(angle.cos(), 0.0, angle.sin());
            let out = spread * ((i as f32 + 0.5) / heads as f32).sqrt() * (0.7 + 0.6 * r(k + 1));
            let high = tall * (0.72 + 0.36 * r(k + 2));
            let foot = root + way * out * if spot.kind == Kind::Trefoil { 0.8 } else { 0.35 };
            let top = root + way * (out + high * 0.10 * r(k + 3)) + Vec3::Y * high;
            // Daisies all look up and a little to the sun; the others where they like.
            let lean = match spot.kind {
                Kind::Daisy => Vec3::new(-0.12, 1.0, -0.30) + way * 0.30 * r(k + 4),
                Kind::Thrift => Vec3::Y + way * 0.35 * r(k + 4),
                Kind::Buttercup => Vec3::Y + way * 0.75 * r(k + 4),
                Kind::Trefoil => Vec3::Y * 0.9 + way * 0.6,
            };
            let face = lean.normalize_or(Vec3::Y);
            let side = face.cross(Vec3::new(0.31, 0.2, 0.93)).normalize_or(Vec3::X);
            let head = Head { at: top, face, side, over: face.cross(side), sway: 0.05 * high * recipe.wind };
            if self.simple < 2 {
                self.stalk(foot, top, head.sway, r(k + 5));
            }
            let over = r(k + 6) < f.withered;
            let size = f.wide * (0.8 + 0.4 * r(k + 7));
            let own = r(k + 5);
            if self.simple == 2 {
                self.dot(&head, f, spot.kind, size * recipe.dots[0], over, own);
                continue;
            }
            match spot.kind {
                Kind::Thrift => self.thrift(&head, f, size, over, own),
                Kind::Daisy => self.daisy(&head, f, size, over, own),
                Kind::Buttercup => self.buttercup(&head, f, size, over, own),
                Kind::Trefoil => self.trefoil(&head, f, size, over, own),
            }
        }
    }

    /// A thin ribbon that bows a little; nobody sees that it has no back.
    fn stalk(&mut self, from: Vec3, to: Vec3, sway: f32, own: f32) {
        let thick = if self.simple == 0 { 0.0011 } else { 0.0022 };
        let side = Vec3::new((own * 40.0).cos(), 0.0, (own * 40.0).sin());
        let color = Vec3::from(self.recipe.stem) * (0.75 + 0.5 * own);
        let steps = if self.simple == 0 { 2 } else { 1 };
        let first = self.positions.len() as u32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            // Out first, then up.
            let at = from.lerp(to, t) + (from - to).with_y(0.0) * 0.5 * t * (1.0 - t);
            let normal = Vec3::Y * 0.5 + side.cross(Vec3::Y);
            self.point(at - side * thick, normal - side * 0.5, color * (0.45 + 0.55 * t), sway * t * t);
            self.point(at + side * thick, normal + side * 0.5, color * (0.45 + 0.55 * t), sway * t * t);
        }
        for i in 0..steps as u32 {
            let a = first + i * 2;
            self.indices.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }

    /// What is on the ground: a cushion of needles, a mat of small leaves, or a few spoons.
    fn leaves(&mut self, spot: &Spot, root: Vec3, spread: f32) {
        let r = |i: u32| pseudo_rand(spot.seed.wrapping_mul(211).wrapping_add(700 + i));
        let (many, long, wide, rise) = match spot.kind {
            Kind::Thrift => ([14, 6], 0.085, 0.0038, 0.85),
            Kind::Trefoil => ([12, 5], 0.030, 0.0110, 0.35),
            Kind::Daisy => ([6, 3], 0.075, 0.0085, 0.55),
            Kind::Buttercup => ([7, 3], 0.075, 0.0130, 0.70),
        };
        let green = Vec3::from(self.recipe.leaf);
        let grown = if self.simple == 0 { 1.0 } else { 1.7 };
        for i in 0..many[self.simple] {
            let k = i * 5;
            let angle = i as f32 * 2.4 + r(k) * 0.9;
            let way = Vec3::new(angle.cos(), 0.0, angle.sin());
            // A mat is leaf all over; the rest grows from the foot.
            let (at, up) = if spot.kind == Kind::Trefoil {
                (root + way * spread * (0.2 + 0.9 * r(k + 1)) + Vec3::Y * (0.02 + 0.06 * r(k + 2)), rise)
            } else {
                (root + way * spread * 0.25 * r(k + 1), rise * (0.6 + 0.7 * r(k + 2)))
            };
            let long = long * (0.7 + 0.6 * r(k + 3));
            let tip = at + (way + Vec3::Y * up).normalize() * long;
            let half = at.lerp(tip, 0.55) + Vec3::Y * long * 0.12;
            let side = Vec3::new(-way.z, 0.0, way.x) * wide * grown;
            let color = green * (0.7 + 0.7 * r(k + 4));
            let normal = Vec3::Y - way * up * 0.5;
            let a = self.point(at, normal, color * 0.45, 0.0);
            let b = self.point(half - side, normal - side * 20.0, color, 0.002);
            let c = self.point(half + side, normal + side * 20.0, color, 0.002);
            let d = self.point(tip, normal, color * 1.25, 0.004);
            self.indices.extend([a, b, c, c, b, d]);
        }
    }

    /// One petal: narrow at the foot, broad towards the end.
    fn petal(&mut self, foot: Vec3, tip: Vec3, across: Vec3, normal: Vec3, [deep, rim]: [Vec3; 2], sway: f32) {
        let broad = foot.lerp(tip, 0.68);
        let a = self.point(foot, normal, deep, sway);
        let b = self.point(broad - across, normal - across.normalize_or(Vec3::ZERO) * 0.2, rim, sway);
        let c = self.point(broad + across, normal + across.normalize_or(Vec3::ZERO) * 0.2, rim, sway);
        let d = self.point(tip, normal, rim, sway);
        self.indices.extend([a, b, c, c, b, d]);
    }

    /// A low dome of so many corners.
    fn dome(&mut self, head: &Head, lift: f32, wide: f32, high: f32, corners: u32, [rim, top]: [Vec3; 2]) {
        let base = head.at + head.face * lift;
        let peak = self.point(base + head.face * high, head.face, top, head.sway);
        for i in 0..corners {
            let out = head.out(i as f32 * TAU / corners as f32);
            self.point(base + out * wide, head.face * 0.5 + out, rim, head.sway);
        }
        for i in 0..corners {
            self.indices.extend([peak, peak + 1 + i, peak + 1 + (i + 1) % corners]);
        }
    }

    /// A ball of papery florets over a skirt of brown scales.
    fn thrift(&mut self, head: &Head, f: &FlowerRecipe, size: f32, over: bool, own: f32) {
        let tones = if over { [Vec3::from(f.dead) * 0.55, Vec3::from(f.dead)] } else { [mix(f.dark, f.light, own * 0.4), mix(f.dark, f.light, 0.6 + 0.4 * own)] };
        if self.simple > 0 {
            self.dome(head, -size * 0.35, size * 1.05, size * 1.3, 5, [tones[0], tones[1]]);
            return;
        }
        self.dome(head, -size * 0.55, size * 0.62, size * 0.9, 6, [Vec3::from(f.dead) * 0.35, tones[0] * 0.8]);
        for i in 0..8u32 {
            // Evenly over the upper two thirds of a ball.
            let up = 1.0 - 1.25 * (i as f32 + 0.5) / 8.0;
            let out = head.out(i as f32 * 2.4 + own * 9.0) * (1.0 - up * up).max(0.0).sqrt() + head.face * up;
            let own = pseudo_rand(i.wrapping_mul(37).wrapping_add((own * 1e6) as u32));
            let side = out.cross(head.face + head.side * 0.3).normalize_or(head.side);
            let over_way = side.cross(out);
            let at = head.at + out * size * (0.62 + 0.12 * own);
            for turn in [0.3 + own, 3.3 + own] {
                let way = side * f32::cos(turn) + over_way * f32::sin(turn);
                self.petal(at, at + (way * 0.60 + out * 0.42) * size, way.cross(out) * size * 0.42, out, [tones[0], tones[1] * (0.85 + 0.25 * own)], head.sway);
            }
        }
    }

    fn daisy(&mut self, head: &Head, f: &FlowerRecipe, size: f32, over: bool, own: f32) {
        let gold = Vec3::from(f.heart);
        let eye = size * 0.36;
        if over {
            self.dome(head, 0.0, eye * 1.2, eye * 0.9, 5, [Vec3::from(f.dead) * 0.6, Vec3::from(f.dead)]);
            return;
        }
        if self.simple > 0 {
            self.dome(head, 0.0, size * 0.96, size * 0.05, 7, [Vec3::from(f.light); 2]);
            self.dome(head, size * 0.07, eye * 1.1, eye * 0.35, 4, [gold * 0.8, gold]);
            return;
        }
        self.dome(head, 0.0, eye, eye * 0.42, 7, [gold * 0.62, gold]);
        let petals = 13 + (own * 5.0) as u32;
        for i in 0..petals {
            let luck = pseudo_rand(i.wrapping_mul(53).wrapping_add((own * 1e6) as u32));
            let angle = (i as f32 + 0.35 * luck) * TAU / petals as f32;
            let out = head.out(angle);
            // Some hang, some rise, no two alike.
            let lift = head.face * (0.16 * (luck - 0.65) + 0.05 * (i % 2) as f32) * size;
            let tip = head.at + out * size * (0.88 + 0.2 * luck) + lift;
            self.petal(head.at + out * eye * 0.7, tip, out.cross(head.face) * size * 0.145, head.face - out * 0.25 * (luck - 0.3), [Vec3::from(f.dark), Vec3::from(f.light)], head.sway);
        }
    }

    /// Five broad petals in a cup, shining, round a tuft of stamens.
    fn buttercup(&mut self, head: &Head, f: &FlowerRecipe, size: f32, over: bool, own: f32) {
        if over {
            self.dome(head, 0.0, size * 0.35, size * 0.5, 5, [Vec3::from(f.dead) * 0.7, Vec3::from(f.dead)]);
            return;
        }
        let cup = 0.35 + 0.35 * own;
        if self.simple > 0 {
            let low = self.point(head.at, head.face, Vec3::from(f.dark), head.sway);
            for i in 0..5 {
                let out = head.out(i as f32 * TAU / 5.0 + own * 6.0);
                self.point(head.at + (out + head.face * cup) * size, head.face * 0.8 - out * 0.3, mix(f.dark, f.light, 0.8), head.sway);
            }
            for i in 0..5 {
                self.indices.extend([low, low + 1 + i, low + 1 + (i + 1) % 5]);
            }
            return;
        }
        for i in 0..5 {
            let out = head.out(i as f32 * TAU / 5.0 + own * 6.0);
            let across = out.cross(head.face);
            let normal = head.face * 0.85 - out * cup * 0.7;
            // Round at the end: two corners, not a point.
            let foot = self.point(head.at, normal, Vec3::from(f.dark), head.sway);
            for (far, aside) in [(0.62, 0.60), (0.98, 0.34), (0.98, -0.34), (0.62, -0.60)] {
                self.point(head.at + (out * far + across * aside + head.face * cup * far * far) * size, normal, mix(f.dark, f.light, far), head.sway);
            }
            for c in 1..4 {
                self.indices.extend([foot, foot + c, foot + c + 1]);
            }
        }
        self.dome(head, size * 0.12, size * 0.30, size * 0.22, 6, [Vec3::from(f.heart) * 0.75, Vec3::from(f.heart)]);
    }

    /// A few pea flowers in a ring, each a hood over a keel; young ones orange.
    fn trefoil(&mut self, head: &Head, f: &FlowerRecipe, size: f32, over: bool, own: f32) {
        let flowers = if self.simple == 0 { 4 + (own * 3.0) as u32 } else { 3 };
        for i in 0..flowers {
            let luck = pseudo_rand(i.wrapping_mul(71).wrapping_add((own * 1e6) as u32));
            let out = head.out(i as f32 * TAU / flowers as f32 + own * 6.0);
            let across = out.cross(head.face);
            let tone = if over { Vec3::from(f.dead) } else if luck < 0.2 { Vec3::from(f.heart) } else { mix(f.dark, f.light, luck) };
            let foot = head.at + out * size * 0.15;
            let tip = head.at + (out + head.face * 0.25) * size;
            if self.simple > 0 {
                self.petal(foot, tip + head.face * size * 0.3, across * size * 0.5, head.face, [tone * 0.85, tone], head.sway);
                continue;
            }
            // The keel, and the hood that stands up behind it.
            self.petal(foot, tip, across * size * 0.24, head.face + out * 0.2, [tone * 0.8, tone], head.sway);
            self.petal(foot + out * size * 0.2, foot + (out * 0.35 + head.face * 0.95) * size, across * size * 0.42, head.face * 0.4 + out, [tone * 0.8, tone], head.sway);
        }
    }

    /// From far one dot of its colour: a flat three-sided roof, seen from above and from the side.
    fn dot(&mut self, head: &Head, f: &FlowerRecipe, kind: Kind, size: f32, over: bool, own: f32) {
        // White carries by itself; as large as the others it lies there like scraps of paper.
        let size = if kind == Kind::Daisy { size * 0.65 } else { size };
        let tone = if over {
            Vec3::from(f.dead)
        } else if kind == Kind::Daisy {
            Vec3::from(f.light).lerp(Vec3::from(f.heart), 0.14)
        } else {
            mix(f.dark, f.light, 0.4 + 0.5 * own)
        };
        self.dome(head, -size * 0.4, size * 1.1, size * 0.9, 3, [tone * 0.9, tone]);
    }

    fn mesh(self) -> Mesh {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices));
        packed(mesh, AttributeQuantization::Unorm8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::from_file;

    #[test]
    fn every_kind_is_whole_and_no_taller_than_asked() {
        for recipe in [FlowersRecipe::default(), from_file()] {
            for (kind, simple, seed) in KINDS.iter().flat_map(|k| (0..3).flat_map(move |s| (0..40).map(move |n| (*k, s, n * 7919)))) {
                let mut shape = Shape { simple, ..Shape::new(&recipe) };
                shape.plant(&Spot { at: Vec3::ZERO, kind, seed }, Vec3::ZERO);
                let f = recipe.kind(kind);
                let most = (f.tall[0] + f.tall[1]) * 1.1 + f.wide * recipe.dots[0] * 2.0 + 0.1;
                assert!(shape.positions.iter().flatten().all(|v| v.is_finite()) && shape.positions.iter().all(|p| p[1] < most && p[1] > -0.05), "{kind:?} {simple} {seed}");
                assert!(shape.normals.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 0.01));
                assert!(shape.indices.iter().all(|i| (*i as usize) < shape.positions.len()) && shape.indices.len() % 3 == 0);
                let triangles = shape.indices.len() / 3;
                assert!(triangles < [2200, 260, 60][simple], "{kind:?} {simple}: {triangles}");
            }
        }
    }

    #[test]
    fn the_file_is_the_usual() {
        assert_eq!(from_file::<FlowersRecipe>(), FlowersRecipe::default());
    }

    #[test]
    fn thickest_where_the_recipe_says() {
        let recipe = FlowersRecipe { places: vec![[10.0, 0.0, 20.0]], elsewhere: 0.25, ..default() };
        assert_eq!(recipe.place(10.0, 5.0), 1.0);
        assert_eq!(recipe.place(60.0, 0.0), 0.25);
        assert!((0.3..0.95).contains(&recipe.place(27.0, 0.0)));
        let recipe = FlowersRecipe { pinks: vec![[100.0, 0.0, 10.0]], ..recipe };
        assert_eq!((recipe.pink(103.0, 0.0), recipe.pink(120.0, 0.0), recipe.place(100.0, 0.0)), (1.0, 0.0, 0.25));
    }
}
