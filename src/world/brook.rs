//! Fresh water on land in tiles: a stream, its falls and the pool under them.
//! Where it runs is written in the land's `tiles.json`, by the recipe that also
//! dug its bed: `waters` in blender/land/island.py.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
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
use super::water::Detail;
use crate::world::layers::Layer;
use crate::graphics::Much;
use crate::switches::Switches;
use crate::state::AppState;
use crate::area::{CurrentArea, InArea};
use crate::player::motion::Motion;

/// The water's surface, from the pond it comes out of, if it has one, and the pool it falls into.
#[derive(Debug, Clone, Deserialize)]
#[serde(from = "Baked")]
pub struct Stream {
    pub(super) line: Vec<Vec3>,
    /// How deep the ground lies under it at each point, from side to side; below zero it stands out.
    pub(super) deep: Vec<[f32; MANY]>,
    pub(super) pool: Still,
    /// The pond up on the hill.
    pub(super) spring: Option<Still>,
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
    #[serde(default)]
    spring: Option<Still>,
}

impl From<Baked> for Stream {
    fn from(b: Baked) -> Self {
        let mut s = Self { line: b.line, deep: b.deep, pool: b.pool, spring: b.spring, mouth: None };
        s.run_out();
        over_in_one(&mut s.line);
        s
    }
}

/// So far below the edge the baked fall is right again, in metres.
const ROUNDS: f32 = 2.4;

/// The recipe ends the bed with a small drop, then goes on level, and only then lets the water fall. Drawn so it went over
/// twice: a roll of green water hung under the first edge, and the white began below that with a square top (notes 50 and 78).
/// It goes over in one curve instead, as thrown: from the last of the bed, as steep as that is, into the fall.
fn over_in_one(line: &mut [Vec3]) {
    let steep = |line: &[Vec3], i: usize| drop(line[i - 1], line[i]);
    let mut i = 3;
    while i < line.len() {
        let twice = steep(line, i) > 0.85 && steep(line, i - 1) < 0.5 && (i + 1..line.len().min(i + 8)).any(|n| steep(line, n) < 0.8 && line[n - 1].y > line[i - 1].y - 1.0);
        let edge = i - 2;
        let Some(last) = twice.then(|| (i..line.len()).find(|n| line[*n].y < line[edge].y - ROUNDS)).flatten() else {
            i += 1;
            continue;
        };
        let (from, to) = (line[edge], line[last]);
        let across = to.xz() - from.xz();
        let far = across.length();
        let slope = (line[edge - 1].y - from.y).max(0.0) / line[edge - 1].xz().distance(from.xz()).max(0.01);
        let falls = from.y - to.y - slope * far;
        for n in edge + 1..last {
            let k = (n - edge) as f32 / (last - edge) as f32;
            let at = from.xz() + across * k;
            line[n] = Vec3::new(at.x, from.y - slope * far * k - falls * k * k, at.y);
        }
        i = last + 1;
    }
}

/// From where to where of `WIDE` it is the bed round the middle, as far as its first bank on either side. Where the
/// ground sinks away without a bank, that is the cliff: the bed ends before it.
fn bed(deep: &[f32; MANY]) -> std::ops::Range<usize> {
    // Where the cliff has begun already is not its middle, if there is any better.
    let middle = (5..9).filter(|n| deep[*n] < 0.7).max_by(|a, b| deep[*a].total_cmp(&deep[*b])).unwrap_or(MANY / 2);
    let sinks = |inner: usize, outer: usize| deep[outer] > deep[inner] + 0.25;
    let (mut from, mut to) = (middle, middle);
    while from > 0 && deep[from] > 0.0 && !sinks(from, from - 1) {
        from -= 1;
    }
    while to < MANY - 1 && deep[to] > 0.0 && !sinks(to, to + 1) {
        to += 1;
    }
    from * FINER..to * FINER + 1
}

/// The same of a sheet that has drawn together to `wide` metres on either side. As wide as it will fall it may hang out
/// over the edge; beside that only its bed holds it.
fn held(deep: &[f32; MANY], wide: f32) -> std::ops::Range<usize> {
    let bed = bed(deep);
    let last = (WIDE - 1) as f32;
    let aside = |n: usize| (n as f32 / last * 2.0 - 1.0) * REACH;
    let own = HALF * spread(0.0);
    let point = |x: f32| (x / wide + 1.0) * 0.5 * last;
    let from = point(aside(bed.start).min(-own)).ceil().max(0.0) as usize;
    let to = point(aside(bed.end - 1).max(own)).floor().min(last) as usize;
    from..to + 1
}

/// The bed and its banks, as far as the ground rises on either side: where it sinks again behind a bank, that is the cliff.
fn banks(deep: &[f32; MANY]) -> std::ops::Range<usize> {
    let bed = bed(deep);
    let (mut from, mut to) = (bed.start / FINER, (bed.end - 1) / FINER);
    while from > 0 && deep[from - 1] < deep[from] + 0.08 {
        from -= 1;
    }
    while to < MANY - 1 && deep[to + 1] < deep[to] + 0.08 {
        to += 1;
    }
    from * FINER..to * FINER + 1
}

/// How wide a fall is against `HALF`: as narrow at its edge as the bed it comes from, then wider the further it has fallen.
fn spread(fallen: f32) -> f32 {
    0.60 * (1.0 + 0.13 * fallen.min(11.0))
}

/// How much of it falls, by its steepness, and not only runs down a slope: 0 to 1.
fn thrown(steep: f32) -> f32 {
    smooth((steep - 0.66) / 0.26)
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

    fn nearest(&self, p: Vec3) -> Option<(&Self, usize)> {
        let far = |i: &usize| self.line[*i].distance_squared(p);
        (0..self.line.len()).min_by(|a, b| far(a).total_cmp(&far(b))).map(|i| (self, i))
    }

    /// `Ponds::flow`. As fast as `running` draws it.
    fn flow(&self, p: Vec3) -> Vec3 {
        let Some((_, i)) = self.nearest(p) else { return Vec3::ZERO };
        let (a, b) = (self.line[i.saturating_sub(1)], self.line[(i + 1).min(self.line.len() - 1)]);
        let along = (b - a).normalize_or_zero();
        let off = p - self.line[i];
        let level = along.with_y(0.0).normalize_or_zero();
        let k = off.dot(level.cross(Vec3::Y)) / REACH;
        // Past either end, on the bank, or high over it.
        if k.abs() >= 1.0 || off.dot(along).abs() > 1.0 || off.length() > REACH + 0.5 {
            return Vec3::ZERO;
        }
        let steep = drop(a, b);
        let pace = (0.55 + 2.0 * steep.sqrt()) * (1.0 - k * k);
        let still = [Some(&self.pool), self.spring.as_ref()].into_iter().flatten().any(|s| s.holds(p.xz(), 0.0) && p.y < s.middle.y + 0.5);
        // Where it falls into a pool only the way it goes over the water is left.
        if still { level * pace.min(1.2) * THROUGH } else { along * pace }
    }

    /// How high the running water stands at a place, if there is any to put a foot in. In a fall there is none.
    fn level(&self, p: Vec3) -> Option<f32> {
        let far = |l: &Vec3| l.xz().distance_squared(p.xz());
        let i = (0..self.line.len()).min_by(|a, b| far(&self.line[*a]).total_cmp(&far(&self.line[*b])))?;
        let at = self.line[i];
        if far(&at) > (REACH + 1.0) * (REACH + 1.0) {
            return None;
        }
        let (a, b) = (self.line[i.saturating_sub(1)], self.line[(i + 1).min(self.line.len() - 1)]);
        let along = (b - a).with_y(0.0).normalize_or_zero();
        let off = (p - at).with_y(0.0);
        // The same way across as `running` has it.
        let k = off.dot(along.cross(Vec3::Y)) / REACH;
        if drop(a, b) > FALLS || k.abs() >= 1.0 || off.dot(along).abs() > 1.0 {
            return None;
        }
        let full = self.deep.get(i).map_or(0.25 * (1.0 - k * k), |d| {
            let n = (k + 1.0) * 0.5 * (MANY - 1) as f32;
            d[n as usize].lerp(d[(n as usize + 1).min(MANY - 1)], n.fract())
        });
        let lies = full * self.left(i, k);
        // Down the hill it falls half a metre in one: from point to point, not in steps.
        let level = at.y - (full - lies) + off.dot(along) * (b.y - a.y) / (b - a).with_y(0.0).length().max(0.01);
        (full > 0.0 && lies > 0.02 && p.y > level - lies - BELOW).then_some(level)
    }

    /// Whether running water or the pond, or `beside` metres next to it, is here. Not the pool.
    pub(super) fn runs(&self, p: Vec2, beside: f32) -> bool {
        self.line.iter().step_by(4).any(|l| l.xz().distance_squared(p) < (HALF + beside) * (HALF + beside)) || self.spring.as_ref().is_some_and(|s| s.holds(p, beside))
    }

    /// Where it runs and nothing can grow: places (x and z) with how far that goes round each. It spreads at its mouth.
    pub(super) fn bare(&self) -> impl Iterator<Item = Vec3> + '_ {
        let open = move |i: usize| self.mouth.map_or(0.0, |m| smooth((i as f32 + 12.0 - m as f32) / 24.0));
        let ends = self.line.len().saturating_sub(SOAKS as usize / 2);
        self.line.iter().enumerate().take(ends).step_by(3).map(move |(i, p)| p.xz().extend(1.15f32.lerp(1.75, open(i)))).chain(self.spring.iter().flat_map(|s| s.discs(1.5, 0.0)))
    }

    /// Where the water is and `beside` metres more: places (x and z) with how far that goes round each.
    pub(super) fn wet(&self, beside: f32) -> impl Iterator<Item = Vec3> + '_ {
        // Every fourth point is one metre on.
        let pool = self.pool.edge.iter().map(|e| e.distance(self.pool.middle.xz())).fold(0.0, f32::max);
        self.line.iter().step_by(4).map(move |p| p.xz().extend(HALF + beside)).chain([self.pool.middle.xz().extend(pool + beside)]).chain(self.spring.iter().flat_map(move |s| s.discs(3.0, beside)))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Still {
    pub(super) middle: Vec3,
    pub(super) edge: Vec<Vec2>,
    /// How deep it is, ring by ring from the middle out; the pool goes by `RINGS`.
    #[serde(default)]
    pub(super) rings: Vec<Ring>,
}

/// So far of the way to the edge, how deep it is towards each point of that; below zero the ground stands out.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct Ring {
    out: f32,
    deep: Vec<f32>,
}

/// Which water it is.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    #[default]
    Sea,
    /// A pond or a pool: it stands still, and rings spread on it.
    Still(usize),
    /// A stream: one wades in it and it splashes, but it carries every ring away.
    Runs,
}

/// All fresh water of this land. Whoever wades, swims, floats or splashes asks `Sea`, which knows both this and the sea.
/// Places are in the axes of the land.
#[derive(Resource, Default)]
pub struct Ponds {
    still: Vec<Still>,
    streams: Vec<Stream>,
    /// The black pool in the cave: `cave.rs`.
    dark: Option<Still>,
}

/// Steeper than this, as the sine of its slope, it falls and nobody stands in it. The stream on the hill has 0.53.
const FALLS: f32 = 0.7;
/// So far under the bed of a water, and it is not that water any more: a cave may lie below a pond.
const BELOW: f32 = 1.0;
/// So far from a stream, in metres, its rings are still seen and go on.
const BANK: f32 = 4.0;
/// How much of its pace is left where it goes through still water.
const THROUGH: f32 = 0.3;

/// The number of the black pool, and how high over still water one can be and still be told that it is there: its room.
const DARK: usize = usize::MAX;
const ROOM: f32 = 5.0;

impl Ponds {
    fn of(streams: &[Stream], stills: &[Still]) -> Self {
        let still = streams.iter().flat_map(|s| [Some(&s.pool), s.spring.as_ref()]).flatten().chain(stills).filter(|p| !p.edge.is_empty()).cloned().collect();
        Self { still, streams: streams.to_vec(), dark: None }
    }

    pub(super) fn set_dark(&mut self, pool: Still) {
        self.dark = Some(pool);
    }

    /// Still water here or `beside` metres off, and no more than `high` below. Under the lip of a fall lies its pool, and over
    /// the black pool a hill: whoever stands up there is not in them.
    fn stands(&self, p: Vec3, beside: f32, high: f32) -> Option<(Body, f32)> {
        let open = self.still.iter().enumerate().filter(|(_, s)| p.y < s.middle.y + high);
        let dark = self.dark.iter().map(|s| (DARK, s)).filter(|(_, s)| p.y < s.middle.y + ROOM);
        open.chain(dark).find(|(_, s)| s.reaches_down_to(p.y) && s.holds(p.xz(), beside)).map(|(i, s)| (Body::Still(i), s.middle.y))
    }

    /// The water at a place, and how high it stands there, if there is any.
    pub(super) fn here(&self, p: Vec3) -> Option<(Body, f32)> {
        self.stands(p, 0.0, ROOM).or_else(|| self.streams.iter().find_map(|s| s.level(p)).map(|y| (Body::Runs, y)))
    }

    /// Fresh water no more than `beside` metres off, a stream at most `BANK`, and how high it stands.
    pub(super) fn near(&self, p: Vec3, beside: f32) -> Option<(Body, f32)> {
        let runs = || {
            let at = self.streams.iter().filter_map(|s| s.nearest(p)).map(|(s, i)| s.line[i]).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))?;
            (at.distance(p) < REACH + BANK).then_some((Body::Runs, at.y))
        };
        // From above one sees the rings on a pond for a while yet. At the lip of a fall the stream is nearer than the pool.
        let far = |(body, level): &(Body, f32)| (level - p.y).abs() + if *body == Body::Runs { 1.0 } else { 0.0 }; // a pool goes before the stream that leaves it
        self.stands(p, beside, 4.0 * ROOM).into_iter().chain(runs()).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Which way the water goes at a place, and how fast, in metres a second: along a stream and down its falls,
    /// quickest in the middle, and slowly through a pool from where it comes in to where it leaves.
    pub(super) fn flow(&self, p: Vec3) -> Vec3 {
        self.streams.iter().map(|s| s.flow(p)).find(|f| *f != Vec3::ZERO).unwrap_or(Vec3::ZERO)
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Detail)]
pub struct BrookMaterial {
    /// Where the simulated water is, while it is a pond's and not the sea's, and the slopes of its surface: `stir` in water.rs.
    #[uniform(0)]
    pub pool: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub slopes: Option<Handle<Image>>,
    /// `Pool::rings`.
    #[uniform(3)]
    pub rings: [Vec4; super::ripples::RINGS],
    /// Round what stands in it: only there the picture is searched for it. Middle and radius, 0 for nothing.
    #[uniform(4)]
    pub thing: Vec4,
    /// What lies on its bottom: bed.rs.
    #[texture(5)]
    #[sampler(6)]
    pub bed: Handle<Image>,
    /// What stands round a pool, which it mirrors instead of the sky: `Round`. All zero for nothing.
    #[uniform(7)]
    pub round: [Vec4; WAYS / 2 + 1],
    #[uniform(100)]
    pub air: Air,
    /// Still water, which is given the picture of what stands in it: `behind` in brook.wesl. The card copies the
    /// whole picture for it once, so a stream goes without.
    pub sees: bool,
    /// White water that lies on the pool: drawn after it, whichever of the two is nearer.
    pub on_top: bool,
    pub much: Much,
}

impl From<&BrookMaterial> for Detail {
    fn from(brook: &BrookMaterial) -> Self {
        Self(brook.much)
    }
}

impl BrookMaterial {
    pub fn new(area: &CurrentArea) -> Self {
        Self { pool: Vec4::ZERO, slopes: None, rings: [Vec4::ZERO; super::ripples::RINGS], thing: Vec4::ZERO, bed: super::bed::BED, round: [Vec4::ZERO; WAYS / 2 + 1], air: Air::of(area), sees: false, on_top: false, much: Much::Usual }
    }
}

impl Material for BrookMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/brook.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Drawn after all that is solid and before the sea, with a copy of the picture so far.
    fn reads_view_transmission_texture(&self) -> bool {
        self.sees
    }

    /// After the sea, before flames and glass.
    fn depth_bias(&self) -> f32 {
        if self.on_top { -8_900.0 } else { -9_000.0 }
    }

    /// One can stand behind a fall.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        key.bind_group_data.tell(descriptor);
        Ok(())
    }
}

/// Where a fall comes down, in the axes of its parent.
#[derive(Component)]
struct Foot {
    at: Vec3,
    /// Along the line on which it comes down.
    side: Vec3,
    /// Away from the cliff.
    out: Vec3,
    due: f32,
    turn: u32,
}

#[derive(Component)]
struct Brook;

/// So many directions round a pool, from +x towards +z. The same in `brook.wesl`.
const WAYS: usize = 32;

/// They go in even steps along a square stood on its corner, not along a circle: so the card needs no arc tangent.
fn way(k: usize) -> Vec2 {
    let d = k as f32 * 4.0 / WAYS as f32;
    let (x, y) = if d < 2.0 { (1.0 - d, 1.0 - (d - 1.0).abs()) } else { (d - 3.0, (d - 3.0).abs() - 1.0) };
    Vec2::new(x, y).normalize()
}

/// So far off, in metres, a hill still counts.
const LOOKS_ROUND: f32 = 45.0;

/// A pool that has yet to be told what stands round it: under a cliff it would mirror sky where there is rock.
#[derive(Component)]
struct Round(Vec3);

/// The middle of the water, with how far off the walls are on the whole between, then two directions to each: how far off the ground hides most of the sky there,
/// and how high it stands over the water. Nothing while some of the land has not come.
fn round(middle: Vec3, high: impl Fn(Vec2) -> Option<f32>) -> Option<[Vec4; WAYS / 2 + 1]> {
    let mut ways = [Vec2::ZERO; WAYS];
    for (k, wall) in ways.iter_mut().enumerate() {
        let to = way(k);
        let mut off = 3.0;
        *wall = Vec2::new(off, 0.0);
        while off < LOOKS_ROUND {
            let over = high(middle.xz() + to * off)? - middle.y;
            if over / off > wall.y / wall.x {
                *wall = Vec2::new(off, over);
            }
            off += 0.5;
        }
    }
    let mean = ways.iter().map(|w| w.x).sum::<f32>() / WAYS as f32;
    let mut told = [Vec4::new(middle.x, mean, middle.z, 1.0); WAYS / 2 + 1];
    for (two, pair) in told[1..].iter_mut().zip(ways.chunks(2)) {
        *two = pair[0].extend(pair[1].x).extend(pair[1].y);
    }
    Some(told)
}

fn look_round(
    mut commands: Commands,
    land: Res<Land>,
    plans: Res<Assets<Plan>>,
    raws: Res<Assets<super::tiles::Raw>>,
    pools: Query<(Entity, &Round, &MeshMaterial3d<BrookMaterial>)>,
    mut paints: ResMut<Assets<BrookMaterial>>,
) {
    let Some(plan) = plans.get(&land.plan) else { return };
    for (pool, Round(middle), paint) in &pools {
        if let Some(told) = round(*middle, |at| land.spot(plan, &raws, at).map(|s| s.high))
            && let Some(mut paint) = paints.get_mut(&paint.0)
        {
            paint.round = told;
            commands.entity(pool).remove::<Round>();
        }
    }
}

/// Every still water lies there twice, once as `sees` and once without. The card copies the whole picture for the first, a
/// third of the time it has beside the pond, so that one is shown only while the ship is in it.
#[derive(Component)]
struct Mirrored {
    of: Still,
    sees: bool,
}

/// All of the ship, wings and all, is so near its middle.
const SHIP: f32 = 7.5;
/// From further off nobody sees into the water.
const SEEN_INTO: f32 = 70.0;

/// Whether anything of the ship can be in the picture, whatever its shape: 75 degrees to every side.
fn in_picture(eye: &Transform, ship: Vec3) -> bool {
    let to = ship - eye.translation;
    let far = to.length();
    far < SHIP + 1.0 || eye.forward().angle_between(to) - (SHIP / far).asin() < 75f32.to_radians()
}

impl Mirrored {
    /// Whether the ship is in it or close over it, both in the water's own axes.
    fn has(&self, ship: Vec3) -> bool {
        self.of.holds(ship.xz(), 2.0) && (-4.0..8.0).contains(&(ship.y - self.of.middle.y))
    }
}

fn look_in(
    ships: Query<&Transform, With<super::ship::Ship>>,
    eye: Single<&Transform, (With<crate::player::PlayerCamera>, Without<super::ship::Ship>)>,
    waters: Query<&Transform, With<Brook>>,
    mut sheets: Query<(&Mirrored, &ChildOf, &MeshMaterial3d<BrookMaterial>, &mut Visibility)>,
    mut paints: ResMut<Assets<BrookMaterial>>,
) {
    let ship = ships.iter().map(|at| at.translation).find(|at| at.distance(eye.translation) < SEEN_INTO && in_picture(&eye, *at));
    for (sheet, water, paint, mut shown) in &mut sheets {
        let Ok(water) = waters.get(water.parent()) else { continue };
        let ship = ship.filter(|at| sheet.has(at - water.translation));
        shown.set_if_neq(if ship.is_some() == sheet.sees { Visibility::Inherited } else { Visibility::Hidden });
        // It bobs: telling the paint each time is dear, so the round is a little too wide instead.
        if let (true, Some(at)) = (sheet.sees, ship)
            && paints.get(&paint.0).is_some_and(|paint| paint.thing.xyz().distance(at) > 0.4)
            && let Some(mut paint) = paints.get_mut(&paint.0)
        {
            paint.thing = at.extend(SHIP + 0.4);
        }
    }
}

/// What a stream sounds like, in the axes of its parent: where it runs, a metre apart, with how
/// loud it is there; from where to where it falls, and which way it goes on.
#[derive(Component, Default)]
pub(super) struct Voice {
    runs: Vec<(Vec3, f32)>,
    falls: Vec<(Vec3, Vec3, Vec3)>,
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
                voice.falls.push((lip, w[0], ((w[1] - w[0]) * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero()));
            }
            // On the flat it only talks to itself; in the pool it is still.
            if i % 4 == 0 && s.pool.out(w[0]) > 1.0 && s.spring.as_ref().is_none_or(|p| p.out(w[0]) > 1.0) {
                voice.runs.push((w[0], 0.35 + 0.65 * smooth(steep * 1.7)));
            }
        }
        voice
    }

    /// `ear` in the same axes. A fall is half as loud at six metres, faint at forty, and at eighty there is nothing
    /// left of it (the owner's note 82). A stream is heard from beside it.
    pub(super) fn from(&self, ear: Vec3) -> Murmur {
        let mut all = Murmur::default();
        for (lip, foot, _) in &self.falls {
            // Most of it comes from below, where the water strikes.
            let low = Vec3::new(foot.x, ear.y.clamp(foot.y, foot.y.lerp(lip.y, 0.4)), foot.z);
            let far = low.distance(ear);
            let high = ((lip.y - foot.y) / 8.0).clamp(0.0, 1.0).sqrt();
            let loud = high / (1.0 + far / 6.0) * (1.0 - far / 80.0).max(0.0).powi(2);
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

    /// For `sound see`: the foot of the nearest fall, a metre out of the rock the way the water goes on, and how high it is; and where the stream runs loudest near `ear`, four
    /// places at most, some metres apart, with how strong it is there.
    pub(super) fn shown(&self, ear: Vec3) -> (Option<(Vec3, f32)>, Vec<(Vec3, f32)>) {
        let fall = self.falls.iter().map(|(lip, foot, on)| (*foot + *on, lip.y - foot.y)).filter(|f| f.0.distance(ear) < 80.0).min_by(|a, b| a.0.distance(ear).total_cmp(&b.0.distance(ear)));
        let mut near: Vec<(Vec3, f32)> = self.runs.iter().filter(|r| r.0.distance(ear) < 25.0).copied().collect();
        near.sort_by(|a, b| a.0.distance(ear).total_cmp(&b.0.distance(ear)));
        let mut runs: Vec<(Vec3, f32)> = Vec::new();
        for r in near {
            if runs.len() < 4 && runs.iter().all(|o| o.0.distance(r.0) > 3.5) {
                runs.push(r);
            }
        }
        (fall, runs)
    }
}

pub struct BrookPlugin;

impl Plugin for BrookPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<BrookMaterial>::default())
            .init_resource::<Ponds>()
            .add_systems(OnEnter(AppState::Loading), |mut ponds: ResMut<Ponds>| *ponds = default())
            // Until one plays both lie there, so that the card's programs for both are made while the loader waits.
            .add_systems(Update, look_in.run_if(in_state(AppState::Playing)))
            .add_systems(Update, (flow, look_round, splash, boil).run_if(resource_exists::<Land>.and_then(resource_exists::<CurrentArea>)));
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
    mut ponds: ResMut<Ponds>,
    switches: Res<Switches>,
) {
    if !there.is_empty() {
        return;
    }
    let see = switches.on("pond_sees");
    let Some(plan) = plans.get(&land.plan) else { return };
    let middle = origin.here(IVec2::ZERO);
    let Ponds { still, streams, .. } = Ponds::of(&plan.streams, &plan.stills);
    (ponds.still, ponds.streams) = (still, streams); // the cave's pool stays: it may have come first
    for s in &plan.streams {
        let paint = paints.add(BrookMaterial::new(&area));
        let mut brook = commands.spawn(((InArea, Layer::Water), Brook, Name::new("Brook"), Voice::of(s), Transform::from_xyz(middle.x, 0.0, middle.y), Visibility::default()));
        // Never left out for being out of sight: so the card's program for it is made while the loader waits,
        // and nobody comes to a pond without its surface. It is a few small sheets.
        brook.with_child((Mesh3d(meshes.add(running(s))), MeshMaterial3d(paint.clone()), NotShadowCaster, NoFrustumCulling));
        // The pool lies under its cliff; the pond up on the hill has only sky.
        let below = paints.add(BrookMaterial::new(&area));
        for (mesh, of, paint, under) in [(standing(&s.pool, Struck::of(s), false), &s.pool, &below, true)].into_iter().chain(s.spring.as_ref().map(|p| (standing(p, None, true), p, &paint, false))) {
            let sheet = Mesh3d(meshes.add(mesh));
            let mut plain = brook.commands();
            let plain = plain.spawn((sheet.clone(), MeshMaterial3d(paint.clone()), Visibility::default(), NotShadowCaster, NoFrustumCulling)).id();
            if under {
                brook.commands().entity(plain).insert(Round(of.middle));
            }
            if see {
                brook.commands().entity(plain).insert(Mirrored { of: of.clone(), sees: false });
                let sees = paints.add(BrookMaterial { sees: true, ..BrookMaterial::new(&area) });
                brook.with_child((Mirrored { of: of.clone(), sees: true }, sheet, MeshMaterial3d(sees), Visibility::default(), NotShadowCaster, NoFrustumCulling));
            }
            brook.add_child(plain);
        }
        if let Some(struck) = Struck::of(s) {
            // Kept where it can be changed: `boil` moves it.
            let mesh = boiling(&s.pool, struck).mesh_kept();
            let paint = paints.add(BrookMaterial { on_top: true, ..BrookMaterial::new(&area) });
            brook.with_child((Boil { struck, flat: s.pool.middle.y + 0.012 }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), NotShadowCaster, NoFrustumCulling));
            brook.insert(Foot { at: struck.foot, side: Vec3::new(struck.side.x, 0.0, struck.side.y), out: (s.pool.middle - struck.foot).with_y(0.0).normalize_or_zero(), due: 0.0, turn: 0 });
        }
    }
    if !plan.stills.is_empty() {
        // Tide pools: clear to the bottom, under the open sky. The sea covers them when it is high.
        let paint = paints.add(BrookMaterial::new(&area));
        let mut pools = commands.spawn(((InArea, Layer::Water), Brook, Name::new("Tide pools"), Transform::from_xyz(middle.x, 0.0, middle.y), Visibility::default()));
        for pool in &plan.stills {
            pools.with_child((Mesh3d(meshes.add(standing(pool, None, true))), MeshMaterial3d(paint.clone()), NotShadowCaster));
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

/// Where a fall comes down on its pool: not in a point but along a line across it, as wide as its strands hang.
#[derive(Clone, Copy)]
struct Struck {
    foot: Vec3,
    side: Vec2,
}

/// So far to either side of its middle it comes down, in metres.
const LANDS: f32 = 1.2;

impl Struck {
    fn of(s: &Stream) -> Option<Self> {
        let w = s.line.windows(2).rev().find(|w| drop(w[0], w[1]) > 0.85)?;
        Some(Self { foot: w[1], side: (w[1] - w[0]).with_y(0.0).cross(Vec3::Y).xz().normalize_or(Vec2::X) })
    }

    /// How far a place on the water is from there (x and z), and which way that leads.
    fn off(&self, at: Vec2) -> Vec2 {
        let off = at - self.foot.xz();
        off - self.side * off.dot(self.side).clamp(-LANDS, LANDS)
    }
}

impl Still {
    pub(super) fn moved(mut self, by: Vec3) -> Self {
        self.middle += by;
        self.edge.iter_mut().for_each(|e| *e += by.xz());
        self
    }

    /// Whether a place (x and z) is in it, or no more than `beside` metres from its edge.
    pub(super) fn holds(&self, p: Vec2, beside: f32) -> bool {
        let off = p.distance(self.middle.xz());
        let out = self.out(Vec3::new(p.x, 0.0, p.y));
        // Along the line from the middle: a little less than the shortest way.
        out < 1.0 || off - off / out < beside
    }

    /// Whether something so high up is over it or in it, and not in the ground below.
    fn reaches_down_to(&self, y: f32) -> bool {
        let deepest = self.rings.iter().flat_map(|r| &r.deep).copied().fold(if self.rings.is_empty() { POOL_DEEP } else { 0.0 }, f32::max);
        y > self.middle.y - deepest - BELOW
    }

    /// Circles that cover it and `beside` metres more: places (x and z) with how far that goes round each.
    fn discs(&self, step: f32, beside: f32) -> impl Iterator<Item = Vec3> + '_ {
        let far = self.edge.iter().map(|e| e.distance(self.middle.xz())).fold(0.0, f32::max);
        let n = (far / step).ceil() as i32;
        let all = (-n..=n).flat_map(move |i| (-n..=n).map(move |j| self.middle.xz() + Vec2::new(i as f32, j as f32) * step));
        all.filter(|p| self.holds(*p, 0.0)).map(move |p| p.extend(step * 0.75 + beside))
    }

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
/// The pool under a fall, in its middle; the same in the recipe.
const POOL_DEEP: f32 = 1.35;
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
        self.kept(RenderAssetUsages::RENDER_WORLD)
    }

    fn mesh_kept(self) -> Mesh {
        self.kept(RenderAssetUsages::default())
    }

    fn kept(self, by: RenderAssetUsages) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, by)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.known)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.way)
            .with_inserted_indices(Indices::U32(self.faces))
    }
}

/// From one number of `deep` to the next the drawn water has this many points: so small waves have a shape.
const FINER: usize = 3;
/// So far up its banks, in metres of height, the earth is dark and wet: `soaked` in brook.wesl.
const SOAKED: f32 = 0.30;
const WIDE: usize = (MANY - 1) * FINER + 1;
/// Metres from one little step to the next where the stream comes down a slope, and how high the water piles up over its lip.
const STEPS: f32 = 1.7;
const PILES: f32 = 0.42;

/// Down a slope water does not slide as one sheet: it goes level for a while, over a lip and down, and
/// throws itself up at the foot. How much higher it stands here than an even slope, for each metre that
/// one falls in a metre, and how white it is, 0 to 1. `x` metres across, `s` metres along.
fn stepped(x: f32, s: f32) -> (f32, f32) {
    // No lip runs straight across, and no two steps are equally long.
    let s = s + 0.75 * grain(x * 0.62, s * 0.21) + 0.28 * grain(x * 1.9 + 7.0, s * 0.6);
    let n = (s / STEPS).fract();
    // Rises over the even slope as far as the lip, at three fifths, and is down again at nine tenths.
    let (lip, foot) = (0.60, 0.90);
    let over = if n < lip { smooth(n / lip) } else { 1.0 - smooth((n - lip) / (foot - lip)) };
    let white = smooth((n - lip - 0.06) / 0.2).max(1.0 - smooth(n / 0.42));
    // Some steps are hardly there.
    let much = 0.55 + 0.45 * grain(x * 0.4 + 31.0, (s / STEPS).floor() * 3.7);
    ((over - 0.45) * much, white * much)
}

/// Even noise, -1 to 1.
fn grain(x: f32, y: f32) -> f32 {
    let at = |i: f32, j: f32| super::pseudo_rand((i as i32).wrapping_mul(7919).wrapping_add((j as i32).wrapping_mul(104_729)) as u32) * 2.0 - 1.0;
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (smooth(x - i), smooth(y - j));
    at(i, j).lerp(at(i + 1.0, j), u).lerp(at(i, j + 1.0).lerp(at(i + 1.0, j + 1.0), u), v)
}

/// The ribbon of the stream, falls and all.
fn running(s: &Stream) -> Mesh {
    let mut sheet = Sheet::default();
    let line = &s.line;
    let (mut late, mut torn, mut pace) = (0.0f32, 0.0f32, 0.8f32);
    let mut flat = Vec3::X;
    let mut hidden = true;
    let mut fallen = 0.0f32;
    // Metres since it left still water: the pool, or the pond it comes from.
    let mut since = f32::MAX;
    let mut upland = false;
    let mut gone = 0.0f32;
    let mut falling = vec![];
    let within = |still: &Still, p: Vec3, much: f32| still.out(p) < much && p.y < still.middle.y + 0.04;
    for i in 0..line.len() {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let along = (if drop(a, line[i]) > 0.85 { line[i] - a } else { b - a }).normalize_or(Vec3::X);
        flat = Vec3::new(along.x, 0.0, along.z).normalize_or(flat);
        // Its last point lies in the pool but is reached by falling. As a point of the stream it spread to the width of the
        // whole bed on the last metre, and stood there like a tent.
        let steep = if drop(a, line[i]) > 0.85 { drop(a, line[i]).max(drop(a, b)) } else { drop(a, b) };
        let long = line[i].distance(a);
        // In the pool there is the pool's own water; what falls goes down into it.
        let sprung = s.spring.as_ref().is_some_and(|p| within(p, line[i], 0.97));
        let under = within(&s.pool, line[i], 0.88) || sprung;
        // On the bare hilltop, as far as the first fall.
        upland = if under { sprung } else { upland && steep <= 0.85 };
        since = if under { 0.0 } else { since + long };
        // It leaves as clear and pale as the pool is there, and not along a line. A fall is white to its foot.
        let own_look = if steep.max(drop(a, line[i])) > 0.5 { 1.0 } else { smooth((since - long) / 2.4) };
        // The pond's own look goes a few metres with it, bed and all, so nobody sees where one ends.
        let high = if upland && steep < 0.5 { 1.0 - smooth((since - long) / 7.0) } else { 0.0 };
        let own_look = if upland { 1.0 } else { own_look };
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
        let narrow = spread(fallen);
        let thrown = thrown(steep);
        // Only where it truly falls; on a slope it keeps its bed.
        let lip = smooth((steep - 0.80) / 0.3);
        // It draws together before it goes over. As wide as its bed up to the edge it hung out there as a plate, with nothing under it.
        let gather = if under { lip } else { lip.max(gathers(line, i)) };
        gone += long;
        // Neither in a fall nor on the flat.
        let steps = smooth((steep - 0.08) / 0.25) * (1.0 - lip) * smooth(since / 3.0);
        let wide = REACH.lerp(HALF, gather);
        // Just before the edge the cliff falls away beside the bed as well. No water stands out there in the air.
        let bed = match s.deep.get(i) {
            Some(deep) if gather > 0.0 && gather < 0.95 => held(deep, REACH.lerp(HALF * narrow, gather)),
            Some(deep) if gather == 0.0 && !under && before_fall(&line, i, 4.0).is_some() => banks(deep),
            _ => 0..WIDE,
        };
        for n in 0..WIDE {
            let k = n as f32 / (WIDE - 1) as f32 * 2.0 - 1.0;
            let own = 0.25 * (1.0 - k * k);
            let full = s.deep.get(i).map_or(own, |d| d[n / FINER].lerp(d[(n / FINER + 1).min(MANY - 1)], (n % FINER) as f32 / FINER as f32).lerp(own, gather));
            let lies = if full > 0.0 { full * s.left(i, k) } else { full };
            let deep = if under && lip > 0.0 { 0.0 } else if full > 0.0 { lies * own_look } else { lies };
            let deep = if bed.contains(&n) { deep } else { -0.5 };
            let off = side * k * REACH.lerp(HALF * narrow, gather);
            let (over, white) = stepped(k * wide, gone);
            // At the bank there is no water to pile up. And everywhere it goes over what lies on its bed.
            let room = smooth(lies / 0.22);
            let heap = room * (over * steps * steep.min(0.8) * PILES + 0.018 * grain(k * wide * 1.7 + 50.0, gone * 1.3) * (1.0 - lip));
            let torn = torn.lerp(white * room.max(0.35) * (0.45 + 0.9 * steep).min(1.0), steps);
            // Thicker in the middle where it goes over.
            // Beside the water the sheet lies on the bank as a film; not where it spreads over the shore, nor in a fall.
            let film = if full < 0.0 && gather <= 0.0 && s.mouth.is_none_or(|m| i + 20 < m) { 0.03 - full } else { 0.0 };
            // A sheet that is flat is a thread to who stands beside it: it bends forward in the middle, more the further it falls.
            let at = line[i] + off + up * (0.10 + 0.05 * fallen) * lip * (1.0 - k * k) + Vec3::Y * (heap - (full - lies) + film);
            sheet.at.push(at.into());
            sheet.up.push((up + side * k * 0.5 * smooth(steep)).normalize().into());
            sheet.known.push([deep * 0.5, torn, 0.45 * (1.0 - own_look), if thrown > 0.0 { (0.1 * thrown + fallen * FALLEN).min(1.0) } else if upland { -1.0 - high } else { 0.0 }]);
            sheet.uv.push([k * wide, late]);
            // Which way it runs, and as long as it is fast.
            sheet.way.push([flat.x * pace, flat.z * pace]);
        }
        if !hidden && (!under || drop(a, line[i]) > 0.7) {
            let (w, n) = (WIDE as u32, i as u32);
            for k in 0..w - 1 {
                // All of it under the bank: nothing to see.
                let dry = |v: u32| sheet.known[v as usize][0] <= -0.5 * SOAKED || gather > 0.0 && sheet.known[v as usize][0] <= 0.0;
                let [a, b, c, d] = [(n - 1) * w + k, (n - 1) * w + k + 1, n * w + k + 1, n * w + k];
                if ![a, b, c, d].into_iter().all(dry) {
                    sheet.faces.extend([a, b, c, a, c, d]);
                }
            }
        }
        if falls && lip > 0.4 {
            falling.push((line[i], side, up, late, fallen));
        }
        hidden = under;
    }
    strands(&mut sheet, &falling);
    // Which way each place faces, now that it goes up and down. In a fall it stays as it was.
    for i in 1..line.len().saturating_sub(1) {
        for n in 1..WIDE - 1 {
            let v = i * WIDE + n;
            let at = |v: usize| Vec3::from(sheet.at[v]);
            if sheet.known[v][3] > 0.0 {
                continue;
            }
            let up = (at(v + 1) - at(v - 1)).cross(at(v + WIDE) - at(v - WIDE)).normalize_or_zero();
            if up != Vec3::ZERO {
                sheet.up[v] = (if up.y < 0.0 { -up } else { up }).into();
            }
        }
    }
    sheet.mesh()
}

/// Metres fallen, as `brook.wesl` is told them: 0.1 at the lip, 1 after eleven.
const FALLEN: f32 = 0.08;

/// Four narrow veils that turn every way round the middle of a fall, each on a path of its own. So it has a body
/// from all sides, and gaps between its strands.
/// How far the stream has drawn together at this point of its line: 0 far from a fall, 1 where one begins.
fn gathers(line: &[Vec3], i: usize) -> f32 {
    const BEFORE: f32 = 1.8;
    before_fall(line, i, BEFORE).map_or(0.0, |far| smooth(1.0 - far / BEFORE))
}

/// Metres from here to where it next falls, if that is no further than `most`.
fn before_fall(line: &[Vec3], i: usize, most: f32) -> Option<f32> {
    let mut far = 0.0;
    for n in i + 1..line.len() {
        if drop(line[n - 1], line[n]) > 0.85 {
            return Some(far);
        }
        far += line[n].distance(line[n - 1]);
        if far > most {
            break;
        }
    }
    None
}

fn strands(sheet: &mut Sheet, falling: &[(Vec3, Vec3, Vec3, f32, f32)]) {
    const ACROSS: usize = 9;
    // How it is turned, where it hangs across the fall and how far before it, how wide.
    for (n, (turn, off, before, wide)) in [(1.05f32, -0.55f32, 0.10f32, 0.42f32), (-0.95, 0.15, 0.22, 0.50), (0.75, 0.80, 0.05, 0.38), (1.50, -0.15, 0.02, 0.34)].into_iter().enumerate() {
        let first = sheet.at.len() as u32;
        for (i, &(at, side, up, late, fallen)) in falling.iter().enumerate() {
            let spread = spread(fallen) / 0.78;
            let n = n as f32;
            let sway = Vec2::new((fallen * 0.42 + n * 2.1).sin(), (fallen * 0.55 + n * 3.7).sin()) * 0.016 * fallen;
            let middle = at + side * (off * spread + sway.x) + up * (before * spread + sway.y + 0.02 * fallen);
            let across = side * turn.cos() + up * turn.sin();
            for k in 0..ACROSS {
                let k = k as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0;
                sheet.at.push((middle + across * k * wide * spread).into());
                sheet.up.push(up.into());
                // It begins and ends in the white water, not along a cut: 0 at the top and at the foot.
                sheet.known.push([if i + 1 < falling.len() { 0.1 * smooth((fallen - 0.3) / 1.2) } else { 0.0 }, 1.0, 0.0, (0.1 + fallen * FALLEN).min(1.0)]);
                // Another part of the pattern for each, and the edge where the shader looks for it.
                sheet.uv.push([k * HALF, late]);
                sheet.way.push([0.0, 100.0 * (n + 1.0)]);
            }
            if i > 0 {
                let w = ACROSS as u32;
                for k in 0..w - 1 {
                    let (a, d) = (first + (i as u32 - 1) * w + k, first + i as u32 * w + k);
                    sheet.faces.extend([a, a + 1, d + 1, a, d + 1, d]);
                }
            }
        }
    }
}

/// How far from the foot of a fall the white water reaches, in metres; the same in `brook.wesl`.
const BOILS: f32 = 3.6;
const ROUND: usize = 48;
const OUT: usize = 18;

/// White water round the foot of a fall, on the pool: a low restless heap in the middle, foam that drifts out from it.
/// The first number says how much of it there is (none on the banks), the second how far out, the last that it is this.
fn boiling(pool: &Still, struck: Struck) -> Sheet {
    let mut sheet = Sheet::default();
    for r in 0..OUT {
        // Close together where it heaves.
        let far = (r as f32 / (OUT - 1) as f32).powf(1.5) * BOILS;
        for k in 0..ROUND {
            let way = Vec2::from_angle(k as f32 / ROUND as f32 * std::f32::consts::TAU);
            // Round the whole line on which it comes down: half of these places lie beside the ends of that.
            let from = struck.foot.xz() + struck.side * LANDS * (way.dot(struck.side) * 1.4).clamp(-1.0, 1.0);
            let at = from + way * far;
            let own = at - struck.foot.xz();
            let at = Vec3::new(at.x, pool.middle.y + 0.012, at.y);
            sheet.at.push(at.into());
            sheet.up.push([0.0, 1.0, 0.0]);
            sheet.known.push([smooth((0.97 - pool.out(at)) / 0.10), far / BOILS, 1.0, BOIL]);
            sheet.uv.push(own.into());
            sheet.way.push(way.into());
        }
    }
    for r in 0..OUT as u32 - 1 {
        let w = ROUND as u32;
        for k in 0..w {
            let next = (k + 1) % w;
            let [a, b, c, d] = [r * w + k, r * w + next, (r + 1) * w + next, (r + 1) * w + k];
            sheet.faces.extend([a, b, c, a, c, d]);
        }
    }
    sheet
}

/// What the last number of `known` says of white water round a fall.
const BOIL: f32 = -4.0;

/// How high the white water stands over the pool, `far` metres from the foot of the fall.
fn heaves(at: Vec2, far: f32, t: f32) -> f32 {
    let heap = (-(far / 0.75).powi(2)).exp();
    let rough = 0.55 * grain(at.x * 2.6 + t * 0.9, at.y * 2.6 - t * 2.3) + 0.45 * grain(at.x * 5.5 - t * 2.7, at.y * 5.5 + t * 3.1);
    (heap * (0.11 + 0.15 * rough) + 0.028 * rough * (1.0 - far / BOILS).max(0.0)).max(0.0)
}

#[derive(Component)]
struct Boil {
    struck: Struck,
    flat: f32,
}

/// The heap of white water is never still. Only while somebody is near enough to see it.
fn boil(time: Res<Time>, player: Query<&Motion>, boils: Query<(&Boil, &Mesh3d, &GlobalTransform)>, mut meshes: ResMut<Assets<Mesh>>) {
    let Ok(player) = player.single() else { return };
    for (boil, mesh, place) in &boils {
        if place.transform_point(boil.struck.foot).distance_squared(player.pos) > 40.0 * 40.0 {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else { continue };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) else { continue };
        for p in at {
            let at = Vec2::new(p[0], p[2]);
            p[1] = boil.flat + heaves(at - boil.struck.foot.xz(), boil.struck.off(at).length(), time.elapsed_secs_wrapped());
        }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Still water under a roof, seen from its own middle: it mirrors no sky.
pub(super) fn dark(s: &Still) -> Mesh {
    let mut sheet = still_sheet(&Still { middle: Vec3::ZERO, edge: s.edge.iter().map(|e| e - s.middle.xz()).collect(), rings: s.rings.clone() }, None, false);
    sheet.known.iter_mut().for_each(|k| k[2] = 2.0);
    sheet.mesh()
}

fn standing(s: &Still, struck: Option<Struck>, high: bool) -> Mesh {
    still_sheet(s, struck, high).mesh()
}

/// So many metres from the foot of a fall its rings are seen; the same in `brook.wesl`.
const RINGS_REACH: f32 = 8.0;

/// The pool or the pond, in rings, white where a fall comes down. `high`: under the open sky, not between banks.
fn still_sheet(s: &Still, struck: Option<Struck>, high: bool) -> Sheet {
    const RINGS: [(f32, f32); 9] = [(0.0, POOL_DEEP), (0.2, 1.22), (0.4, 1.09), (0.55, 1.0), (0.7, 0.68), (0.8, 0.46), (0.9, 0.25), (0.96, 0.10), (1.0, 0.0)];
    let mut sheet = Sheet::default();
    let (middle, many) = (s.middle, s.edge.len());
    let baked = !s.rings.is_empty() && s.rings.iter().all(|r| r.deep.len() == many);
    let rings: Vec<(f32, Option<&Ring>, f32)> =
        if baked { s.rings.iter().map(|r| (r.out, Some(r), 0.0)).collect() } else { RINGS.iter().map(|(out, deep)| (*out, None, *deep)).collect() };
    for &(out, ring, deep) in &rings {
        for (k, edge) in s.edge.iter().enumerate() {
            let deep = ring.map_or(deep, |r| r.deep[k]);
            let at = middle + Vec3::new(edge.x - middle.x, 0.0, edge.y - middle.z) * out;
            // How near the foot of the fall is, for the rings that go out from it. The white water there is `boiling`.
            let off = struck.map(|s| s.off(at.xz()));
            let torn = off.map_or(0.0, |off| (1.0 - off.length() / RINGS_REACH).clamp(0.0, 1.0));
            let way = off.map_or(Vec2::Y, |off| off.normalize_or(Vec2::Y));
            sheet.at.push(at.into());
            sheet.up.push([0.0, 1.0, 0.0]);
            // Below nothing in the last place `brook.wesl` takes for water under the open sky, and from there to -2 for the pond's own.
            sheet.known.push([deep * 0.5, torn, 1.0, if high { -2.0 } else { 0.0 }]);
            sheet.uv.push([at.x - middle.x, at.z - middle.z]);
            sheet.way.push(way.into());
        }
    }
    for r in 0..rings.len() as u32 - 1 {
        let w = many as u32;
        for k in 0..w {
            let next = (k + 1) % w;
            let [a, b, c, d] = [r * w + k, r * w + next, (r + 1) * w + next, (r + 1) * w + k];
            sheet.faces.extend([a, b, c, a, c, d]);
        }
    }
    sheet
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
        // It strikes now here, now there, now harder and now softer: drops leap up, lean out over the pool and fall back.
        foot.turn = foot.turn.wrapping_add(1);
        let turn = foot.turn;
        let r = |i: u32| super::pseudo_rand(turn.wrapping_mul(131).wrapping_add(i));
        foot.due = 0.035 + 0.035 * r(0);
        let way = Quat::from_rotation_y((r(1) - 0.5) * 4.4) * foot.out;
        let hard = 0.5 + r(2) * r(2);
        // Anywhere on the line where it comes down.
        let along = foot.side * (r(5) * 2.0 - 1.0) * LANDS;
        let from = at + along + way * (0.10 + 0.45 * r(3));
        sprays.write(Spray { at: from + Vec3::Y * 0.06, push: way * (0.4 + 0.8 * r(4)) + Vec3::Y * 2.3 * hard, drops: 9, wide: 0.5, mist: 0.0 });
        // White, low and short: what bursts where it strikes.
        if turn.is_multiple_of(3) {
            sprays.write(Spray { at: from + Vec3::Y * 0.05, push: way * 0.5 + Vec3::Y * 1.5 * hard, drops: 10, wide: 0.7, mist: 0.6 });
        }
        // A soft veil over the white, as wide as the fall and as high as one's knee or hip: the falling water drives the air before it.
        if turn.is_multiple_of(2) {
            mists.write(Dust { at: at + along + foot.out * 0.5 * r(6) + Vec3::Y * 0.12, push: foot.out * 0.6 + Vec3::Y * (0.30 + 0.45 * r(7)), puffs: 1, wide: 1.0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_knows_the_cliff_behind_it() {
        // Ten metres of rock, eight metres off, on the side of +z; a bank a metre high all round.
        let land = |at: Vec2| Some(if at.y > 28.0 { 13.0 } else if at.distance(Vec2::new(5.0, 20.0)) > 6.0 { 4.0 } else { 2.0 });
        let told = round(Vec3::new(5.0, 3.0, 20.0), land).unwrap();
        assert_eq!(told[0].xzw(), Vec3::new(5.0, 20.0, 1.0));
        assert!((6.0..11.0).contains(&told[0].y), "{}", told[0].y);
        for (k, to) in [(0, Vec2::X), (4, Vec2::ONE.normalize()), (8, Vec2::Y), (16, -Vec2::X), (20, -Vec2::ONE.normalize()), (24, -Vec2::Y)] {
            assert!(super::way(k).distance(to) < 1e-5, "{k}: {}", super::way(k));
        }
        let way = |k: usize| if k % 2 == 0 { told[1 + k / 2].xy() } else { told[1 + k / 2].zw() };
        assert!(way(8).distance(Vec2::new(8.5, 10.0)) < 0.6, "{}", way(8));
        assert!(way(24).distance(Vec2::new(6.5, 1.0)) < 0.6, "{}", way(24));
        assert!(round(Vec3::ZERO, |at| (at.x < 30.0).then_some(0.0)).is_none(), "not before all of the land is there");
    }

    /// Down a slope, over an edge, through a pool and out of it.
    fn stream() -> Stream {
        let mut line: Vec<Vec3> = (0..20).map(|i| Vec3::new(i as f32 * 0.5 - 12.0, 12.0 - i as f32 * 0.05, 0.0)).collect();
        line.extend((1..20).map(|i| Vec3::new(-2.5 + i as f32 * 0.05, 11.05 - i as f32 * 0.53, 0.0)));
        line.extend((0..40).map(|i| Vec3::new(-1.5 + i as f32 * 0.5, 0.98, 0.0)));
        let edge = (0..48).map(|k| Vec2::from_angle(-k as f32 / 48.0 * std::f32::consts::TAU) * 5.0).collect();
        Stream { line, deep: vec![], mouth: None, spring: None, pool: Still { middle: Vec3::new(0.0, 0.98, 0.0), edge, rings: vec![] } }
    }

    #[test]
    fn a_ship_behind_ones_back_is_not_paid_for() {
        let eye = Transform::from_xyz(0.0, 2.0, 0.0).looking_to(Vec3::X, Vec3::Y);
        assert!(in_picture(&eye, Vec3::new(20.0, 0.0, 0.0)) && in_picture(&eye, Vec3::new(10.0, 0.0, 20.0)));
        // Standing under her wing one may still see some of her.
        assert!(in_picture(&eye, Vec3::new(-5.0, 1.0, 0.0)));
        assert!(!in_picture(&eye, Vec3::new(-20.0, 0.0, 0.0)));
    }

    #[test]
    fn only_a_ship_in_the_water_or_close_over_it_is_looked_for() {
        let pool = Mirrored { of: stream().pool, sees: true };
        for inside in [Vec3::new(0.0, 0.5, 0.0), Vec3::new(4.0, 3.0, 1.0), Vec3::new(5.5, 1.0, 0.0)] {
            assert!(pool.has(inside), "{inside}");
        }
        for away in [Vec3::new(9.0, 1.0, 0.0), Vec3::new(0.0, 20.0, 0.0), Vec3::new(0.0, -30.0, 0.0)] {
            assert!(!pool.has(away), "{away}");
        }
    }

    fn numbers(mesh: &Mesh, of: bevy::mesh::MeshVertexAttribute) -> Vec<[f32; 3]> {
        mesh.attribute(of).unwrap().as_float3().unwrap().to_vec()
    }

    /// The edge as it is baked: down by half a metre, level, and only then the fall.
    fn edge() -> Vec<Vec3> {
        let points = [(-3.27, 14.81), (-3.02, 14.80), (-2.78, 14.78), (-2.53, 14.76), (-2.28, 14.73), (-2.04, 14.71), (-1.79, 14.14), (-1.72, 14.12), (-1.64, 14.06), (-1.57, 13.96), (-1.49, 13.83), (-1.42, 13.65),
            (-1.34, 13.44), (-1.26, 13.19), (-1.19, 12.90), (-1.11, 12.56), (-1.04, 12.20), (-0.96, 11.79), (-0.89, 11.34), (-0.81, 10.86), (-0.74, 10.33), (-0.66, 9.77)];
        points.map(|(x, y)| Vec3::new(x, y, 148.7)).to_vec()
    }

    #[test]
    fn it_goes_over_the_edge_once_and_ever_steeper() {
        let mut line = edge();
        over_in_one(&mut line);
        let steep = line.windows(2).map(|w| drop(w[0], w[1])).collect::<Vec<_>>();
        assert!(steep.windows(2).skip(3).all(|w| w[1] > w[0] - 0.01), "{steep:?}");
        assert!(steep.windows(2).all(|w| (w[1] - w[0]).abs() < 0.3), "no corner: {steep:?}");
        assert_eq!((line[4], line[21]), (edge()[4], edge()[21]), "the bed and the fall stay");
        let once = line.clone();
        over_in_one(&mut line);
        assert_eq!(once, line, "and what is right is left alone");
        assert!(spread(0.0) < 0.65 && spread(11.0) > 1.4, "narrow at the edge, wide at the foot");
    }

    #[test]
    fn beside_the_bed_no_water_stands_in_the_air() {
        // Points 294 and 299 of the island's stream: a cliff beyond the left bank, and nothing under it at all.
        let deep = [1.0, -0.48, -0.36, -0.14, 0.08, 0.21, 0.25, 0.26, 0.19, -0.02, -0.21, -0.37, -0.46, -0.26];
        assert_eq!(bed(&deep), 3 * FINER..9 * FINER + 1);
        assert_eq!(bed(&[1.0; MANY]), 0..WIDE);
        // Points 295 and 296, the last before the edge: no bank on the left, the cliff begins at once.
        let last = [1.0, 1.0, 1.0, 0.82, 0.10, 0.20, 0.23, 0.22, 0.18, 0.02, -0.20, -0.36, -0.44, -0.15];
        assert_eq!(bed(&last), 4 * FINER..10 * FINER + 1);
        let edge = [1.0, 1.0, 1.0, 1.0, 0.79, 1.0, 0.27, 0.25, 0.18, 0.02, -0.20, -0.32, -0.40, -0.14];
        assert_eq!(bed(&edge), 6 * FINER..10 * FINER + 1);
        let over = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.86, 0.29, 1.0, 0.29, 0.09, -0.10, -0.31, -0.16];
        assert_eq!(bed(&over), 7 * FINER..7 * FINER + 1);
        // As wide as it falls it goes over, and no further beside that than its bed.
        for (deep, wide) in [(last, 2.1), (edge, 1.6), (last, REACH)] {
            let held = held(&deep, wide);
            let aside = |n: usize| (n as f32 / (WIDE - 1) as f32 * 2.0 - 1.0) * wide;
            assert!(aside(held.start) >= -1.01 && aside(held.start) <= -HALF * spread(0.0) + 0.15, "{held:?} of {wide}");
            assert!(aside(held.end - 1) <= 1.41 && aside(held.end - 1) >= HALF * spread(0.0) - 0.15, "{held:?} of {wide}");
        }
        // Points 290 to 293, before it draws together: the banks stay, what sinks behind the left one does not.
        let whole = [-0.69, -0.71, -0.59, -0.48, -0.37, -0.04, 0.27, 0.28, -0.08, -0.35, -0.48, -0.59, -0.7, -0.83];
        assert_eq!(banks(&whole), 0..WIDE);
        let sinks = [-0.28, -0.62, -0.5, -0.39, -0.25, 0.1, 0.32, 0.31, 0.1, -0.21, -0.4, -0.5, -0.6, -0.6];
        assert_eq!(banks(&sinks), FINER..WIDE);
        let gone = [0.21, -0.56, -0.43, -0.26, -0.06, 0.17, 0.28, 0.29, 0.2, -0.1, -0.31, -0.43, -0.52, -0.55];
        assert_eq!(banks(&gone), FINER..WIDE);
    }

    #[test]
    fn it_draws_together_before_it_falls() {
        let line: Vec<Vec3> = (0..12).map(|n| Vec3::new(n as f32 * 0.5, 0.0, 0.0)).chain((1..5).map(|n| Vec3::new(5.6, -(n as f32), 0.0))).collect();
        let all: Vec<f32> = (0..12).map(|i| gathers(&line, i)).collect();
        assert_eq!((all[0], all[11]), (0.0, 1.0), "{all:?}");
        assert!(all.windows(2).all(|w| w[0] <= w[1]), "{all:?}");
    }

    #[test]
    fn it_faces_up_or_out_and_has_no_bad_numbers() {
        for mesh in [running(&stream()), standing(&stream().pool, Struck::of(&stream()), false)] {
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
    fn a_fall_is_loud_beside_it_and_gone_at_eighty_metres() {
        let voice = Voice::of(&stream());
        assert_eq!(voice.falls.len(), 1, "one fall, not many pieces: {:?}", voice.falls);
        let from = |x: f32, z: f32| voice.from(Vec3::new(x, 2.0, z));
        let (near, off, far, gone) = (from(0.5, 1.0), from(-1.5, 20.0), from(-1.5, 40.0), from(-1.5, 81.0));
        assert!(near.fall > 0.6 && off.fall < 0.4 * near.fall, "{near:?} {off:?}");
        assert!((0.01..0.05).contains(&far.fall) && gone.fall == 0.0, "{far:?} {gone:?}");
        assert!(off.fall_way.dot(Vec3::NEG_Z) > 0.9, "{off:?}");
    }

    #[test]
    fn a_stream_is_heard_from_beside_it() {
        let voice = Voice::of(&stream());
        let (beside, off) = (voice.from(Vec3::new(12.0, 2.5, 2.0)), voice.from(Vec3::new(12.0, 2.5, 25.0)));
        assert!(beside.brook > 0.1 && off.brook < 0.1 * beside.brook, "{beside:?} {off:?}");
        assert!(beside.brook_way.z < -0.4 && (0.0..1.0).contains(&beside.brook_wide), "{beside:?}");
    }

    /// Once its last metre spread to the width of the whole stream, and stood in the pool like a tent.
    #[test]
    fn a_fall_is_no_tent_at_its_foot() {
        let s = stream();
        let foot = foot(&s).unwrap();
        let mesh = running(&s);
        let at = numbers(&mesh, Mesh::ATTRIBUTE_POSITION);
        let faces = mesh.indices().unwrap().iter().collect::<Vec<_>>();
        let falls = faces.chunks(3).filter(|f| f.iter().any(|&v| at[v][1] > foot.y + 0.3) && f.iter().any(|&v| at[v][1] < foot.y + 0.1 && Vec3::from(at[v]).distance(foot) < 4.0));
        let far = falls.flatten().map(|&v| Vec3::from(at[v]).with_y(foot.y).distance(foot)).fold(0.0, f32::max);
        assert!(far > 0.5 && far < 3.2, "{far}");
        assert!(foam_reaches(&s, Struck::of(&s).unwrap()));
        // Every strand comes down in white water, not only the middle one.
        let struck = Struck::of(&s).unwrap();
        assert!(struck.foot == foot && struck.off(foot.xz() + struck.side * LANDS).length() < 0.001 && struck.off(foot.xz() + struck.side * (LANDS + 1.0)).length() > 0.99);
    }

    /// The white water lies on the pool, heaves in the middle and never on the bank.
    fn foam_reaches(s: &Stream, struck: Struck) -> bool {
        let sheet = boiling(&s.pool, struck);
        let dry = sheet.at.iter().zip(&sheet.known).all(|(at, k)| s.pool.out(Vec3::from(*at)) < 0.97 || k[0] == 0.0);
        dry && (0..50).all(|i| (0.0..0.45).contains(&heaves(Vec2::ZERO, 0.0, i as f32 * 0.1)) && heaves(Vec2::X * BOILS, BOILS, i as f32 * 0.1) < 0.001)
    }

    #[test]
    fn it_leaves_the_pool_without_a_line() {
        let s = stream();
        let mesh = running(&s);
        let known = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap();
        let bevy::mesh::VertexAttributeValues::Float32x4(known) = known else { panic!("no colours") };
        let first = s.line.iter().rposition(|p| s.pool.out(*p) < 0.88).unwrap() + 1;
        let deep = |i: usize| known[i * WIDE + WIDE / 2][0];
        assert!(deep(first) < 0.01, "it begins {} deep", deep(first));
        assert!((first..first + 6).all(|i| deep(i + 1) >= deep(i)) && deep(first + 7) > 0.1, "it does not grow into a stream");
        // The fall keeps its water to the last step, and there goes over into the white water of `boiling`.
        let foot = s.line.iter().position(|p| p.distance(foot(&s).unwrap()) < 0.01).unwrap();
        assert!(deep(foot) == 0.0 && deep(foot - 1) > 0.1 && deep(foot - 3) > 0.1, "it ends too high or in a cut");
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
        let s = Stream::from(Baked { line: line.clone(), deep, pool: Still { middle: Vec3::new(-30.0, 1.0, 0.0), edge: vec![Vec2::new(-29.0, 0.0); 8], rings: vec![] }, spring: None });
        let mouth = s.mouth.unwrap();
        assert!((40..130).contains(&mouth), "the banks end at {mouth}");
        assert_eq!(s.line[mouth - 40], line[mouth - 40], "further up nothing changes");
        assert!(s.line.windows(2).all(|w| w[1].y <= w[0].y), "it runs uphill");
        let mesh = running(&s);
        for (v, at) in numbers(&mesh, Mesh::ATTRIBUTE_POSITION).iter().enumerate() {
            let (i, n) = (v / WIDE, v % WIDE);
            // Between two measured places the ground is taken to run straight.
            let (a, b) = (ground(i, n / FINER), ground(i, (n / FINER + 1).min(MANY - 1)));
            let over = at[1] - a.lerp(b, (n % FINER) as f32 / FINER as f32);
            if i > mouth + LOW {
                assert!(over < 0.12, "{over} m above the shore at {i}, {n}");
                if n == 0 || n == WIDE - 1 || i == 199 {
                    assert!(over < 0.001, "it ends with an edge {over} m high at {i}, {n}");
                }
            }
        }
    }

    /// As `stream`, out of a long pond.
    fn from_a_pond() -> Stream {
        let edge = (0..48).map(|k| Vec2::from_angle(-k as f32 / 48.0 * std::f32::consts::TAU) * Vec2::new(15.0, 9.0) + Vec2::new(-26.0, 0.0)).collect();
        Stream { spring: Some(Still { middle: Vec3::new(-26.0, 12.0, 0.0), edge, rings: vec![] }), ..stream() }
    }

    #[test]
    fn a_pond_feeds_it_without_a_line() {
        let s = from_a_pond();
        let mesh = running(&s);
        let known = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap();
        let bevy::mesh::VertexAttributeValues::Float32x4(known) = known else { panic!("no colours") };
        let first = s.line.iter().position(|p| s.spring.as_ref().unwrap().out(*p) >= 0.97).unwrap();
        // There it looks as the pond does, bed and all, and little by little like a stream.
        let high: Vec<f32> = known.iter().skip(first * WIDE + WIDE / 2).step_by(WIDE).map(|k| (-k[3] - 1.0).max(0.0)).collect(); // above nothing it falls
        assert!(first > 0 && high[0] > 0.95, "it begins at {first} with {}", high[0]);
        assert!(high.windows(2).all(|w| (w[0] - w[1]).abs() < 0.25), "a step: {high:?}");
        assert!(*high.last().unwrap() <= 0.0);
        assert_eq!(standing(s.spring.as_ref().unwrap(), None, true).count_vertices(), 9 * 48);
    }

    #[test]
    fn one_can_ask_how_high_a_pond_stands() {
        let s = from_a_pond();
        let ponds = Ponds::of(std::slice::from_ref(&s), &[]);
        assert_eq!(ponds.here(Vec3::new(-38.0, 11.0, 1.0)), Some((Body::Still(1), 12.0)));
        assert_eq!(ponds.here(Vec3::new(-26.0, 11.0, 10.0)), None);
        assert_eq!(ponds.here(Vec3::new(1.0, 0.0, 1.0)), Some((Body::Still(0), 0.98)));
        // A cave under the pond is dry, and rings are ready before one steps in.
        assert_eq!(ponds.here(Vec3::new(-38.0, 2.0, 1.0)), None);
        assert_eq!(ponds.near(Vec3::new(-26.0, 13.0, 10.0), 5.0), Some((Body::Still(1), 12.0)));
        assert_eq!(ponds.near(Vec3::new(-26.0, 13.0, 40.0), 5.0), None);
        // The cave's pool lies under the hill, and is water only down there.
        let mut ponds = ponds;
        ponds.set_dark(Still { middle: Vec3::new(40.0, 1.0, 0.0), ..s.pool.clone() });
        ponds.dark.as_mut().unwrap().edge.iter_mut().for_each(|e| e.x += 40.0);
        assert_eq!(ponds.here(Vec3::new(41.0, 0.5, 0.5)), Some((Body::Still(DARK), 1.0)));
        assert_eq!(ponds.here(Vec3::new(41.0, 20.0, 0.5)), None);
        assert!(s.runs(Vec2::new(-30.0, 5.0), 0.5) && !s.runs(Vec2::new(-30.0, 14.0), 0.5));
        // No grass in it, and none missing far off.
        let bare: Vec<Vec3> = s.bare().collect();
        let covered = |p: Vec2| bare.iter().any(|b| b.xy().distance(p) < b.z);
        for p in s.spring.as_ref().unwrap().edge.iter().map(|e| Vec2::new(-26.0, 0.0).lerp(*e, 0.85)) {
            assert!(covered(p), "grass in the pond at {p}");
        }
        assert!(!covered(Vec2::new(-26.0, 11.0)));
    }

    #[test]
    fn one_wades_in_a_stream_but_not_beside_it_nor_in_its_fall() {
        let ponds = Ponds::of(&[stream()], &[]);
        // Below the pool it runs along x at 0.98.
        let (body, level) = ponds.here(Vec3::new(12.0, 0.8, 0.3)).expect("water");
        assert!(body == Body::Runs && (level - 0.98).abs() < 0.3, "{level}");
        assert_eq!(ponds.here(Vec3::new(12.0, 0.8, 3.0)), None, "on the bank");
        assert_eq!(ponds.here(Vec3::new(12.0, -4.0, 0.3)), None, "far below it");
        assert_eq!(ponds.here(Vec3::new(40.0, 0.8, 0.0)), None, "past its end");
        assert_eq!(ponds.here(Vec3::new(-2.0, 6.0, 0.0)).filter(|(b, _)| *b == Body::Runs), None, "in the fall");
        // As steep as on the hill of the island one still wades, and the water has no steps.
        let mut hill = stream();
        hill.line = (0..60).map(|i| Vec3::new(i as f32 * 0.21, 30.0 - i as f32 * 0.13, 0.0)).collect();
        let hill = Ponds::of(&[hill], &[]);
        for i in 0..100 {
            let x = 1.0 + i as f32 * 0.1;
            let (_, level) = hill.here(Vec3::new(x, 30.0 - x * 0.62, 0.2)).expect("water on the hill");
            assert!((level - (30.0 - x * 0.619)).abs() < 0.02, "{level} at {x}");
        }
        // From the bank its rings are still seen; on the shore below or far off they are not.
        assert_eq!(ponds.near(Vec3::new(12.0, 1.8, 4.0), 5.0).map(|n| n.0), Some(Body::Runs));
        assert_eq!(ponds.near(Vec3::new(12.0, 1.8, 14.0), 5.0), None);
        // Over the edge of the pool, up at the lip: that is the stream's.
        assert_eq!(ponds.here(Vec3::new(-3.5, 11.6, 0.0)).map(|h| h.0), Some(Body::Runs));
        assert_eq!(ponds.near(Vec3::new(-3.5, 12.0, 3.2), 5.0).map(|h| h.0), Some(Body::Runs));
        // On the bank between the pool and the stream that leaves it: the pool's, for on that waves run.
        assert_eq!(ponds.near(Vec3::new(5.5, 1.8, 2.0), 5.0).map(|h| h.0), Some(Body::Still(0)));
        // On the hill it slopes, and so does what is asked.
        let high = |x: f32| ponds.here(Vec3::new(x, 11.5, 0.0)).expect("water").1;
        assert!(high(-10.0) > high(-6.0) + 0.2, "{} {}", high(-10.0), high(-6.0));
    }

    #[test]
    fn it_flows_down_its_bed_and_over_the_edge() {
        let ponds = Ponds::of(&[stream()], &[]);
        let middle = ponds.flow(Vec3::new(12.0, 0.9, 0.0));
        let side = ponds.flow(Vec3::new(12.0, 0.9, 2.0));
        assert!(middle.x > 0.4 && middle.z.abs() < 0.01, "{middle}");
        assert!(side.x > 0.05 && side.x < 0.6 * middle.x, "{side}");
        let hill = ponds.flow(Vec3::new(-8.0, 11.6, 0.0));
        assert!(hill.x > middle.x && hill.y < 0.0, "steeper is faster: {hill}");
        assert!(ponds.flow(Vec3::new(-2.0, 6.0, 0.0)).y < -1.0, "down the fall");
        let pool = ponds.flow(Vec3::new(2.0, 0.9, 0.0));
        assert!(pool.x > 0.05 && pool.x < 0.5 * middle.x && pool.y == 0.0, "slowly through the pool: {pool}");
        for dry in [Vec3::new(12.0, 0.9, 3.5), Vec3::new(12.0, 6.0, 0.0), Vec3::new(40.0, 0.9, 0.0), Vec3::new(1.0, 0.9, 4.0)] {
            assert_eq!(ponds.flow(dry), Vec3::ZERO, "at {dry}");
        }
    }

    #[test]
    fn the_foot_is_where_the_fall_ends() {
        assert!(foot(&stream()).unwrap().distance(Vec3::new(-1.55, 0.98, 0.0)) < 0.7);
    }
}
