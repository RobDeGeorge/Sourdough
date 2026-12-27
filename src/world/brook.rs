//! Fresh water on land in tiles: a stream, its falls and the pool under them.
//! Where it runs is written in the land's `tiles.json`, by the recipe that also
//! dug its bed: `waters` in blender/land/island.py.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use serde::Deserialize;

use super::{Dust, Spray};
use super::air::Air;
use super::origin::Origin;
use super::tiles::{Land, Plan};
use crate::area::{CurrentArea, InArea};
use crate::player::motion::Motion;

/// The water's surface, from the spring on, and the pool it falls into.
#[derive(Debug, Clone, Deserialize)]
#[serde(from = "Baked")]
pub struct Stream {
    pub(super) line: Vec<Vec3>,
    /// How deep the ground lies under it at each point, from side to side; below zero it stands out.
    pub(super) deep: Vec<[f32; MANY]>,
    pub(super) pool: Still,
    /// From where on it has no banks any more, but runs out over the shore.
    pub(super) mouth: Option<usize>,
}

/// As it is written in `tiles.json`.
#[derive(Deserialize)]
struct Baked {
    line: Vec<Vec3>,
    #[serde(default)]
    deep: Vec<[f32; MANY]>,
    pool: Still,
}

impl From<Baked> for Stream {
    fn from(b: Baked) -> Self {
        let mut s = Self { line: b.line, deep: b.deep, pool: b.pool, mouth: None };
        s.run_out();
        s
    }
}

/// Points before the mouth at which the water begins to come down to the ground, and after it when it is there.
const LOWER: usize = 36;
const LOW: usize = 16;
/// How thick it lies on the open shore, and over how many points at the very end it soaks away.
const THIN: f32 = 0.07;
const SOAKS: f32 = 20.0;

impl Stream {
    /// The recipe lets the water fall evenly to the end of the line. Where the banks end the shore drops
    /// away under it, and it stood there half a metre high. So from there on it lies on the ground, thin.
    fn run_out(&mut self) {
        let open = |d: &[f32; MANY]| d[0] > 0.0 && d[MANY - 1] > 0.0;
        if self.deep.len() != self.line.len() || !self.deep.last().is_some_and(open) {
            return;
        }
        let mouth = self.deep.iter().rposition(|d| !open(d)).map_or(0, |i| i + 1);
        self.mouth = Some(mouth);
        let mut last = f32::MAX;
        for i in mouth.saturating_sub(LOWER)..self.line.len() {
            let (at, deep) = (&mut self.line[i], &mut self.deep[i]);
            let middle = deep[4..MANY - 4].iter().sum::<f32>() / (MANY - 8) as f32;
            let down = smooth((i + LOWER - mouth.min(i + LOWER)) as f32 / (LOWER + LOW) as f32);
            // Water does not run uphill.
            let high = at.y.lerp(at.y - middle + THIN, down).min(at.y).min(last);
            deep.iter_mut().for_each(|d| *d -= at.y - high);
            (at.y, last) = (high, high);
        }
    }

    /// How much of the water is left at a point, `k` from -1 to 1 across: on the open shore it frays at the sides,
    /// and at the end it soaks into the sand.
    fn left(&self, i: usize, k: f32) -> f32 {
        let Some(mouth) = self.mouth else { return 1.0 };
        let open = smooth((i as f32 + 12.0 - mouth as f32) / 24.0);
        let n = i as f32 + if k < 0.0 { 400.0 } else { 0.0 };
        let rim = 0.84 + 0.09 * (n * 0.31).sin() + 0.07 * (n * 0.83 + 1.7).sin();
        let sides = smooth((rim - k.abs()) / 0.40);
        1f32.lerp(sides, open) * smooth((self.line.len() - 1 - i) as f32 / SOAKS)
    }

    /// Whether running water, or `beside` metres next to it, is here. Not the pool.
    pub(super) fn runs(&self, p: Vec2, beside: f32) -> bool {
        self.line.iter().step_by(4).any(|l| l.xz().distance_squared(p) < (HALF + beside) * (HALF + beside))
    }

    /// Where it runs and nothing can grow: places (x and z) with how far that goes round each. It spreads at its mouth.
    pub(super) fn bare(&self) -> impl Iterator<Item = Vec3> + '_ {
        let open = move |i: usize| self.mouth.map_or(0.0, |m| smooth((i as f32 + 12.0 - m as f32) / 24.0));
        let ends = self.line.len().saturating_sub(SOAKS as usize / 2);
        self.line.iter().enumerate().take(ends).step_by(3).map(move |(i, p)| p.xz().extend(1.15f32.lerp(1.75, open(i))))
    }

    /// Where the water is and `beside` metres more: places (x and z) with how far that goes round each.
    pub(super) fn wet(&self, beside: f32) -> impl Iterator<Item = Vec3> + '_ {
        // Every fourth point is one metre on.
        let pool = self.pool.edge.iter().map(|e| e.distance(self.pool.middle.xz())).fold(0.0, f32::max);
        self.line.iter().step_by(4).map(move |p| p.xz().extend(HALF + beside)).chain([self.pool.middle.xz().extend(pool + beside)])
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Still {
    pub(super) middle: Vec3,
    pub(super) edge: Vec<Vec2>,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct BrookMaterial {
    #[uniform(100)]
    pub air: Air,
}

impl Material for BrookMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/brook.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// After the sea, before flames and glass.
    fn depth_bias(&self) -> f32 {
        -9_000.0
    }

    /// One can stand behind a fall.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Where a fall comes down, in the axes of its parent.
#[derive(Component)]
struct Foot {
    at: Vec3,
    /// Away from the cliff.
    out: Vec3,
    due: f32,
}

#[derive(Component)]
struct Brook;

/// What a stream sounds like, in the axes of its parent: where it runs, a metre apart, with how
/// loud it is there, and from where to where it falls.
#[derive(Component, Default)]
pub(super) struct Voice {
    runs: Vec<(Vec3, f32)>,
    falls: Vec<(Vec3, Vec3)>,
}

/// Running water as it is heard from one place, 0..1.
#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Murmur {
    pub fall: f32,
    pub fall_way: Vec3,
    pub brook: f32,
    pub brook_way: Vec3,
    /// 0 when it all lies one way, 1 when it is all round.
    pub brook_wide: f32,
}

impl Voice {
    fn of(s: &Stream) -> Self {
        let mut voice = Self::default();
        let mut from: Option<Vec3> = None;
        for (i, w) in s.line.windows(2).enumerate() {
            let steep = drop(w[0], w[1]);
            if steep > 0.85 {
                from.get_or_insert(w[0]);
                continue;
            }
            if let Some(lip) = from.take() {
                voice.falls.push((lip, w[0]));
            }
            // On the flat it only talks to itself; in the pool it is still.
            if i % 4 == 0 && s.pool.out(w[0]) > 1.0 {
                voice.runs.push((w[0], 0.35 + 0.65 * smooth(steep * 1.7)));
            }
        }
        voice
    }

    /// `ear` in the same axes. A fall carries far: half as loud at six metres, and a murmur
    /// a hundred metres off. A stream is heard from beside it.
    pub(super) fn from(&self, ear: Vec3) -> Murmur {
        let mut all = Murmur::default();
        for (lip, foot) in &self.falls {
            // Most of it comes from below, where the water strikes.
            let low = Vec3::new(foot.x, ear.y.clamp(foot.y, foot.y.lerp(lip.y, 0.4)), foot.z);
            let far = low.distance(ear);
            let high = ((lip.y - foot.y) / 8.0).clamp(0.0, 1.0).sqrt();
            let loud = high / (1.0 + far / 6.0) * smooth((260.0 - far) / 120.0);
            if loud > all.fall {
                (all.fall, all.fall_way) = (loud, (low - ear).normalize_or(Vec3::NEG_Y));
            }
        }
        let (mut sum, mut lean) = (0.0, Vec3::ZERO);
        for (at, strong) in &self.runs {
            let off = *at - ear;
            let loud = strong / (1.0 + (off.length() / 2.5).powi(2));
            sum += loud;
            lean += loud * off.normalize_or(Vec3::NEG_Y);
            all.brook = all.brook.max(loud);
        }
        all.brook_way = lean.normalize_or(Vec3::NEG_Y);
        all.brook_wide = 1.0 - (lean / f32::max(sum, 1e-6)).length().min(1.0);
        all
    }
}

pub struct BrookPlugin;

impl Plugin for BrookPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<BrookMaterial>::default())
            .add_systems(Update, (flow, splash).run_if(resource_exists::<Land>.and_then(resource_exists::<CurrentArea>)));
    }
}

fn flow(
    mut commands: Commands,
    land: Res<Land>,
    plans: Res<Assets<Plan>>,
    area: Res<CurrentArea>,
    origin: Res<Origin>,
    there: Query<(), With<Brook>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<BrookMaterial>>,
) {
    if !there.is_empty() {
        return;
    }
    let Some(plan) = plans.get(&land.plan) else { return };
    let middle = origin.here(IVec2::ZERO);
    for s in &plan.streams {
        let paint = paints.add(BrookMaterial { air: Air::of(&area) });
        let mut brook = commands.spawn((InArea, Brook, Name::new("Brook"), Voice::of(s), Transform::from_xyz(middle.x, 0.0, middle.y), Visibility::default()));
        for mesh in [running(s), standing(s)] {
            brook.with_child((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()), NotShadowCaster));
        }
        if let Some(at) = foot(s) {
            brook.insert(Foot { at, out: (s.pool.middle - at).with_y(0.0).normalize_or_zero(), due: 0.0 });
        }
    }
}

/// How steeply it goes down from one point to the next, 1 straight down.
fn drop(a: Vec3, b: Vec3) -> f32 {
    ((a.y - b.y) / a.distance(b).max(0.001)).clamp(0.0, 1.0)
}

/// The end of the last steep piece.
pub(super) fn foot(s: &Stream) -> Option<Vec3> {
    s.line.windows(2).rev().find(|w| drop(w[0], w[1]) > 0.85).map(|w| w[1])
}

impl Still {
    /// How far from the middle a place is, 1 at the edge.
    fn out(&self, at: Vec3) -> f32 {
        let off = (at - self.middle).xz();
        let turn = (-off.y).atan2(off.x).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        let k = turn * self.edge.len() as f32;
        let (i, rest) = (k as usize % self.edge.len(), k.fract());
        let edge = self.edge[i].distance(self.middle.xz()) * (1.0 - rest) + self.edge[(i + 1) % self.edge.len()].distance(self.middle.xz()) * rest;
        off.length() / edge.max(0.01)
    }
}

/// How far the sheet reaches to either side, and in how many places its depth is
/// known: `SHEET` in the recipe. The banks cover what is too much of it.
pub(super) const REACH: f32 = 2.6;
const MANY: usize = 14;
/// Half as wide it goes over an edge.
const HALF: f32 = 1.27;

#[derive(Default)]
struct Sheet {
    at: Vec<[f32; 3]>,
    up: Vec<[f32; 3]>,
    known: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    way: Vec<[f32; 2]>,
    faces: Vec<u32>,
}

impl Sheet {
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.known)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.way)
            .with_inserted_indices(Indices::U32(self.faces))
    }
}

/// The ribbon of the stream, falls and all.
fn running(s: &Stream) -> Mesh {
    let mut sheet = Sheet::default();
    let line = &s.line;
    let (mut late, mut torn, mut pace) = (0.0f32, 0.0f32, 0.8f32);
    let mut flat = Vec3::X;
    let mut hidden = true;
    let mut fallen = 0.0f32;
    // Metres since it left the pool.
    let mut since = f32::MAX;
    for i in 0..line.len() {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let along = (b - a).normalize_or(Vec3::X);
        flat = Vec3::new(along.x, 0.0, along.z).normalize_or(flat);
        let steep = drop(a, b);
        let long = line[i].distance(a);
        // In the pool there is the pool's own water; what falls goes down into it.
        let under = s.pool.out(line[i]) < 0.88 && line[i].y < s.pool.middle.y + 0.04;
        since = if under { 0.0 } else { since + long };
        // It leaves as clear and pale as the pool is there, and not along a line. A fall is white to its foot.
        let own_look = if steep.max(drop(a, line[i])) > 0.5 { 1.0 } else { smooth((since - long) / 2.4) };
        // It gathers speed as it falls, and loses it again on the flat.
        let want = 0.55 + 2.0 * steep.sqrt();
        pace = if steep > 0.6 { (pace * pace + 2.0 * 9.8 * (a.y - line[i].y).max(0.0)).sqrt() } else { pace + (want - pace) * (long * 1.5).min(1.0) };
        late += long / pace;
        torn += (((steep - 0.12) * 1.6).clamp(0.0, 1.0) - torn) * (long * if steep > 0.6 { 3.0 } else { 0.9 }).min(1.0);
        let side = flat.cross(Vec3::Y);
        let up = side.cross(along).normalize_or(Vec3::Y);
        // Drawn together at the lip, then wider and more torn the further it falls.
        let falls = steep > 0.85;
        fallen = if falls { fallen + (a.y - line[i].y).max(0.0) } else { 0.0 };
        let narrow = (1.0 - 0.22 * smooth(steep)) * (1.0 + 0.07 * fallen.min(9.0));
        let lip = smooth((steep - 0.45) / 0.4);
        let wide = REACH.lerp(HALF, lip);
        for n in 0..MANY {
            let k = n as f32 / (MANY - 1) as f32 * 2.0 - 1.0;
            let own = 0.25 * (1.0 - k * k);
            let full = s.deep.get(i).map_or(own, |d| d[n].lerp(own, lip));
            let lies = if full > 0.0 { full * s.left(i, k) } else { full };
            let deep = if full > 0.0 { lies * own_look } else { lies };
            let off = side * k * REACH.lerp(HALF * narrow, lip);
            // Thicker in the middle where it goes over.
            let at = line[i] + off + up * 0.10 * smooth(steep) * (1.0 - k * k) - Vec3::Y * (full - lies);
            sheet.at.push(at.into());
            sheet.up.push((up + side * k * 0.5 * smooth(steep)).normalize().into());
            sheet.known.push([deep * 0.5, torn, 0.45 * (1.0 - own_look), if falls { (0.1 + fallen * 0.1).min(1.0) } else { 0.0 }]);
            sheet.uv.push([k * wide, late]);
            sheet.way.push([flat.x, flat.z]);
        }
        if !hidden && (!under || drop(a, line[i]) > 0.7) {
            let (w, n) = (MANY as u32, i as u32);
            for k in 0..w - 1 {
                // All of it under the bank: nothing to see.
                let dry = |v: u32| sheet.known[v as usize][0] <= 0.0;
                let [a, b, c, d] = [(n - 1) * w + k, (n - 1) * w + k + 1, n * w + k + 1, n * w + k];
                if ![a, b, c, d].into_iter().all(dry) {
                    sheet.faces.extend([a, b, c, a, c, d]);
                }
            }
        }
        hidden = under;
    }
    sheet.mesh()
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The pool, in rings, white where the fall comes down.
fn standing(s: &Stream) -> Mesh {
    // `POOL_DEEP` in the recipe.
    const RINGS: [(f32, f32); 9] = [(0.0, 1.35), (0.2, 1.22), (0.4, 1.09), (0.55, 1.0), (0.7, 0.68), (0.8, 0.46), (0.9, 0.25), (0.96, 0.10), (1.0, 0.0)];
    let mut sheet = Sheet::default();
    let (middle, many) = (s.pool.middle, s.pool.edge.len());
    let foot = foot(s);
    for (out, deep) in RINGS {
        for edge in &s.pool.edge {
            let at = middle + Vec3::new(edge.x - middle.x, 0.0, edge.y - middle.z) * out;
            let torn = foot.map_or(0.0, |f| (1.05 - f.distance(at) / 3.4).clamp(0.0, 1.0));
            sheet.at.push(at.into());
            sheet.up.push([0.0, 1.0, 0.0]);
            sheet.known.push([deep * 0.5, torn, 1.0, 0.0]);
            sheet.uv.push([at.x - middle.x, at.z - middle.z]);
            sheet.way.push([0.0, 1.0]);
        }
    }
    for r in 0..RINGS.len() as u32 - 1 {
        let w = many as u32;
        for k in 0..w {
            let next = (k + 1) % w;
            let [a, b, c, d] = [r * w + k, r * w + next, (r + 1) * w + next, (r + 1) * w + k];
            sheet.faces.extend([a, b, c, a, c, d]);
        }
    }
    sheet.mesh()
}

/// Drops and mist at the foot of a fall, for somebody near enough to see them.
fn splash(time: Res<Time>, player: Query<&Motion>, mut feet: Query<(&mut Foot, &Transform)>, mut sprays: MessageWriter<Spray>, mut mists: MessageWriter<Dust>) {
    let Ok(player) = player.single() else { return };
    for (mut foot, base) in &mut feet {
        let at = base.translation + foot.at;
        foot.due -= time.delta_secs();
        if foot.due > 0.0 || at.distance_squared(player.pos) > 45.0 * 45.0 {
            continue;
        }
        foot.due = 0.16;
        sprays.write(Spray { at: at + Vec3::Y * 0.1, push: Vec3::Y * 2.1, drops: 10, wide: 1.3, mist: 1.0 });
        // And a slow white breath that rolls out over the pool: the falling water drives the air before it.
        mists.write(Dust { at: at + Vec3::Y * 0.25, push: foot.out * 0.9 + Vec3::Y * 0.7, puffs: 2, wide: 1.8 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Down a slope, over an edge, through a pool and out of it.
    fn stream() -> Stream {
        let mut line: Vec<Vec3> = (0..20).map(|i| Vec3::new(i as f32 * 0.5 - 12.0, 12.0 - i as f32 * 0.05, 0.0)).collect();
        line.extend((1..20).map(|i| Vec3::new(-2.5 + i as f32 * 0.05, 11.05 - i as f32 * 0.53, 0.0)));
        line.extend((0..40).map(|i| Vec3::new(-1.5 + i as f32 * 0.5, 0.98, 0.0)));
        let edge = (0..48).map(|k| Vec2::from_angle(-k as f32 / 48.0 * std::f32::consts::TAU) * 5.0).collect();
        Stream { line, deep: vec![], mouth: None, pool: Still { middle: Vec3::new(0.0, 0.98, 0.0), edge } }
    }

    fn numbers(mesh: &Mesh, of: bevy::mesh::MeshVertexAttribute) -> Vec<[f32; 3]> {
        mesh.attribute(of).unwrap().as_float3().unwrap().to_vec()
    }

    #[test]
    fn it_faces_up_or_out_and_has_no_bad_numbers() {
        for mesh in [running(&stream()), standing(&stream())] {
            let (at, up) = (numbers(&mesh, Mesh::ATTRIBUTE_POSITION), numbers(&mesh, Mesh::ATTRIBUTE_NORMAL));
            assert!(at.iter().chain(&up).flatten().all(|v| v.is_finite()));
            assert!(up.iter().all(|n| n[1] > -0.05), "water that looks down");
        }
        let falling = numbers(&running(&stream()), Mesh::ATTRIBUTE_NORMAL);
        assert!(falling.iter().any(|n| n[0] > 0.8), "a fall looks the way it goes");
    }

    #[test]
    fn the_pool_has_only_its_own_water() {
        let s = stream();
        let mesh = running(&s);
        let at = numbers(&mesh, Mesh::ATTRIBUTE_POSITION);
        let faces: Vec<usize> = mesh.indices().unwrap().iter().collect();
        assert!(faces.iter().any(|&v| at[v][0] > 6.0), "it goes on below the pool");
        assert!(faces.iter().any(|&v| at[v][1] > 5.0), "it falls");
        let end = faces.iter().filter(|&&v| at[v][0] < -1.0 && at[v][0] > -2.0).map(|&v| at[v][1]).fold(f32::MAX, f32::min);
        assert!(end < 1.05, "it ends in the air at {end}");
        for f in faces.chunks(3) {
            let m = f.iter().map(|&v| Vec3::from(at[v])).sum::<Vec3>() / 3.0;
            assert!(m.y > 1.1 || s.pool.out(m) > 0.75, "twice water at {m}");
        }
    }

    #[test]
    fn a_fall_is_loud_beside_it_and_a_murmur_far_off() {
        let voice = Voice::of(&stream());
        assert_eq!(voice.falls.len(), 1, "one fall, not many pieces: {:?}", voice.falls);
        let from = |x: f32, z: f32| voice.from(Vec3::new(x, 2.0, z));
        let (near, off, far, gone) = (from(0.5, 1.0), from(-1.5, 20.0), from(-1.5, 100.0), from(-1.5, 300.0));
        assert!(near.fall > 0.6 && off.fall < 0.4 * near.fall, "{near:?} {off:?}");
        assert!((0.02..0.1).contains(&far.fall) && gone.fall == 0.0, "{far:?} {gone:?}");
        assert!(off.fall_way.dot(Vec3::NEG_Z) > 0.9, "{off:?}");
    }

    #[test]
    fn a_stream_is_heard_from_beside_it() {
        let voice = Voice::of(&stream());
        let (beside, off) = (voice.from(Vec3::new(12.0, 2.5, 2.0)), voice.from(Vec3::new(12.0, 2.5, 25.0)));
        assert!(beside.brook > 0.1 && off.brook < 0.1 * beside.brook, "{beside:?} {off:?}");
        assert!(beside.brook_way.z < -0.4 && (0.0..1.0).contains(&beside.brook_wide), "{beside:?}");
    }

    #[test]
    fn it_leaves_the_pool_without_a_line() {
        let s = stream();
        let mesh = running(&s);
        let known = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap();
        let bevy::mesh::VertexAttributeValues::Float32x4(known) = known else { panic!("no colours") };
        let first = s.line.iter().rposition(|p| s.pool.out(*p) < 0.88).unwrap() + 1;
        let deep = |i: usize| known[i * MANY + MANY / 2][0];
        assert!(deep(first) < 0.01, "it begins {} deep", deep(first));
        assert!((first..first + 6).all(|i| deep(i + 1) >= deep(i)) && deep(first + 7) > 0.1, "it does not grow into a stream");
        // The fall keeps all of its water.
        let foot = s.line.iter().position(|p| p.distance(foot(&s).unwrap()) < 0.01).unwrap();
        assert!(deep(foot) > 0.1 && deep(foot - 3) > 0.1, "the fall fades at its foot");
    }

    /// Between banks first, then out over a shore that falls faster than the line does.
    #[test]
    fn at_its_mouth_it_lies_on_the_shore() {
        let line: Vec<Vec3> = (0..200).map(|i| Vec3::new(i as f32 * 0.25, 0.9 - i as f32 * 0.004, 0.0)).collect();
        let ground = |i: usize, n: usize| {
            let side = (n as f32 / 6.5 - 1.0).abs();
            let shore = 0.55 - i as f32 * 0.0055 + side * 0.05;
            shore + (1.0 - i as f32 / 110.0).max(0.0) * side * 1.5
        };
        let deep = (0..200).map(|i| std::array::from_fn(|n| line[i].y - ground(i, n))).collect();
        let s = Stream::from(Baked { line: line.clone(), deep, pool: Still { middle: Vec3::new(-30.0, 1.0, 0.0), edge: vec![Vec2::new(-29.0, 0.0); 8] } });
        let mouth = s.mouth.unwrap();
        assert!((40..130).contains(&mouth), "the banks end at {mouth}");
        assert_eq!(s.line[mouth - 40], line[mouth - 40], "further up nothing changes");
        assert!(s.line.windows(2).all(|w| w[1].y <= w[0].y), "it runs uphill");
        let mesh = running(&s);
        for (v, at) in numbers(&mesh, Mesh::ATTRIBUTE_POSITION).iter().enumerate() {
            let (i, n) = (v / MANY, v % MANY);
            let over = at[1] - ground(i, n);
            if i > mouth + LOW {
                assert!(over < 0.12, "{over} m above the shore at {i}, {n}");
                if n == 0 || n == MANY - 1 || i == 199 {
                    assert!(over < 0.001, "it ends with an edge {over} m high at {i}, {n}");
                }
            }
        }
    }

    #[test]
    fn the_foot_is_where_the_fall_ends() {
        assert!(foot(&stream()).unwrap().distance(Vec3::new(-1.55, 0.98, 0.0)) < 0.7);
    }
}
