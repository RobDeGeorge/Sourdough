//! Land too large to load whole. It comes in tiles as you walk, made by
//! `blender/bake_tiles.py`, and is drawn in patches: small ones underfoot, each
//! twice as wide as the last further off, all with the same number of points.
//! An area has it if its `area.json` says `"tiles": true`.
//!
//! Tiles are counted as in Blender, x and y; y towards the sea is -z here.

use std::sync::Arc;

use avian3d::parry::shape::{HeightFieldCellStatus, SharedShape};
use avian3d::prelude::*;
use bevy::asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader};
use bevy::ecs::system::SystemParam;
use bevy::camera::{primitives::{Aabb, MeshAabb}, visibility::NoAutoAabb};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, TaskPool, TaskPoolBuilder, futures::check_ready};
use serde::Deserialize;

pub mod brush;
mod lifted;

use super::wood::Floors;
use super::origin::{Origin, frame};
use super::soft::Further;
use super::strewn::{Spot, sky_left};
use super::painted::{Kind, LandPaint, Painted, PaintedLight};
use super::edges::Shaped;
use super::loose::Loose;
use super::grass::{GrassPaint, GrassRecipe, Grown, Lawn, Piece, grow_on, so_thick};
use super::heath::{Heaths, Sower};
use super::heather::Taken;
use super::herbs::HerbRecipe;
use super::surf::{Surf, Water};
use super::water::SeaPaint;
use super::waiting::{Goes, Waiting, bytes, goes};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::graphics::{Graphics, Much};
use crate::player::motion::Motion;
use crate::state::AppState;
use crate::switches::Switches;

/// A patch is cut in four when the eye is nearer than this many times its width.
const SPLIT: f32 = 1.5;
/// Metres to a side of the smallest patch.
pub const SMALLEST: i32 = 32;
/// Solid ground reaches at least this far round the player.
const SOLID: f32 = 40.0;
/// Grass is grown on squares this near, a little before it can be seen.
/// `Further` moves it out, and the ground there must then be drawn in its smallest patches.
const GRASS: f32 = 74.0;
/// Grown so many metres at a time, to spread the work over frames.
const BED: usize = 4;
/// Seconds of new land to make in one frame, at most; one patch at the least.
const PER_FRAME: f32 = 0.002;
/// Squares whose grass other threads grow at the same time.
const MEADOWS_AT_ONCE: usize = 6;
/// Grass that comes late, further than this from the eye, rises out of the ground: from so deep, in so many seconds.
const RISES_FROM: f32 = 40.0;
const RISES: (f32, f32) = (1.2, 1.5);
/// Land is made ready where one will be in so many seconds, and no more metres ahead than this.
const LEAD: f32 = 1.6;
const LEAD_MOST: f32 = 64.0;
/// Pieces of meadow are handed over so many metres before they can be seen.
const SOONER: f32 = 14.0;
/// Who grows the meadows. Not Bevy's own pool of four: the shaders are built there, for seconds each, and
/// while one flies over new land a hundred of them stand before the grass (28 December 2026: up to 28 s).
static MEADOW_HANDS: std::sync::LazyLock<TaskPool> = std::sync::LazyLock::new(|| hands("Meadows"));
/// And the ground itself, which must not wait for a meadow either.
static LAND_HANDS: std::sync::LazyLock<TaskPool> = std::sync::LazyLock::new(|| hands("Land"));

/// A few threads for one sort of work that must wait for no other.
pub(super) fn hands(name: &str) -> TaskPool {
    let many = std::thread::available_parallelism().map_or(1, |all| all.get() / 6).clamp(1, 3);
    TaskPoolBuilder::new().num_threads(many).thread_name(name.to_string()).build()
}

/// Nobody sees the world yet: until it stands all may take its time and all hands, and no picture is waited for. Then a
/// pool of its own grows it, for Bevy's own is full of shaders that wait for each other.
pub(super) fn unseen(state: &Option<Res<State<AppState>>>) -> bool {
    state.as_ref().is_some_and(|now| *now.get() != AppState::Playing)
}

/// Seconds of a picture for new land, and how many times more of all else, as long as nobody sees it.
const PER_FRAME_UNSEEN: f32 = 0.05;
pub(super) const MORE_UNSEEN: usize = 12;
pub(super) static EARLY_HANDS: std::sync::LazyLock<TaskPool> = std::sync::LazyLock::new(|| {
    let many = std::thread::available_parallelism().map_or(1, |all| all.get() / 2).clamp(1, 8);
    TaskPoolBuilder::new().num_threads(many).thread_name("Early".to_string()).build()
});

/// Short turf is seen no further than this: `Grown::pieces`.
const SHORT_ENDS: f32 = 37.0;
/// Points of grass handed to the graphics card in one picture. Where one comes down to land some twenty
/// million are wanted at once; at 60 000 they took ten seconds.
const HANDED: usize = 160_000;

/// Bytes to a point: height, which way is up, what it is made of.
const POINT: usize = 10;

#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
pub struct Plan {
    /// Metres across the whole land, and one tile of it.
    pub(super) size: i32,
    tile: i32,
    /// Steps to a side of a patch; points to a side of a tile.
    pub(super) patch: usize,
    points: usize,
    low: f32,
    high: f32,
    /// Where the open sea gets to: `surf.rs`.
    #[serde(default)]
    calm: super::surf::Calm,
    /// Fresh water: `brook.rs`.
    #[serde(default)]
    pub(super) streams: Vec<super::brook::Stream>,
    /// Water that stands by itself: the tide pools.
    #[serde(default)]
    pub(super) stills: Vec<super::brook::Still>,
    /// Open ground, kept free for what will be built there.
    #[serde(default)]
    pub(super) places: Vec<Place>,
    /// Points along the paths, a step and a half apart.
    #[serde(default)]
    pub(super) ways: Vec<Vec2>,
    /// Where the ground is left out, for the way into a cave: least x and z, most x and z.
    #[serde(default)]
    pub(super) hole: Option<[f32; 4]>,
    /// And for the way in behind the waterfall, which leads to the same cave.
    #[serde(default)]
    pub(super) back: Option<[f32; 4]>,
}

impl Plan {
    /// At which sides of a square the land ends: least and most x, least and most of the other.
    fn ends(&self, s: Square) -> [bool; 4] {
        let (low, half) = (s.least(), self.size / 2);
        [low.x == -half, low.x + s.wide == half, low.y == -half, low.y + s.wide == half]
    }

    /// The middle of an open place, by its name.
    pub(super) fn place(&self, name: &str) -> Option<Vec2> {
        self.places.iter().find(|p| p.name == name).map(|p| p.at)
    }

    /// Whether something that grows would be in the way here.
    pub(super) fn kept_free(&self, p: Vec2) -> bool {
        kept_free(&self.places, &self.ways, p)
    }
}

fn kept_free(places: &[Place], ways: &[Vec2], p: Vec2) -> bool {
    places.iter().any(|place| place.holds(p)) || ways.iter().any(|w| w.distance_squared(p) < 1.9 * 1.9)
}

/// What decides which trees shade the ground, to take along to another thread.
struct Shades {
    places: Vec<Place>,
    ways: Vec<Vec2>,
    rules: Vec<super::strewn::Rule>,
    own_ground: Option<f32>,
}

impl Shades {
    /// None with the switch `tree_shade` off.
    fn of(plan: &Plan, area: &CurrentArea, switches: &Switches) -> Option<Self> {
        switches.on("tree_shade").then(|| Self { places: plan.places.clone(), ways: plan.ways.clone(), rules: area.def.strewn.clone(), own_ground: area.def.own_ground })
    }
}

/// Ground that other threads make: 14 to 18 ms for a square under trees, and that in one picture (kora, 31 December).
#[derive(Default)]
struct Making {
    squares: HashMap<Square, Task<Option<Mesh>>>,
    shades: Option<Arc<Option<Shades>>>,
    /// `Land::touches` when they were begun: ground that was changed by hand since is made anew.
    touches: u32,
}
/// So many at once; the nearest first.
const MADE_AT_ONCE: usize = 8;

#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    #[serde(default)]
    name: String,
    at: Vec2,
    wide: f32,
}

impl Place {
    fn holds(&self, p: Vec2) -> bool {
        self.at.distance_squared(p) < self.wide * self.wide
    }
}

#[derive(Asset, TypePath)]
pub struct Raw(Arc<Vec<u8>>);

#[derive(TypePath, Default)]
struct RawLoader;

impl AssetLoader for RawLoader {
    type Asset = Raw;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<Raw, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(Raw(Arc::new(bytes)))
    }

    fn extensions(&self) -> &[&str] {
        &["land"]
    }
}

/// One square of land: how wide, and which, counted from the middle.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Square {
    pub(super) wide: i32,
    pub(super) x: i32,
    pub(super) y: i32,
}

impl Square {
    pub(super) fn quarters(self) -> [Square; 4] {
        let wide = self.wide / 2;
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| Square { wide, x: self.x * 2 + i, y: self.y * 2 + j })
    }

    /// The corner with the least x and the least y, in Blender's directions.
    fn corner(self) -> IVec2 {
        IVec2::new(self.x, self.y) * self.wide
    }

    /// Its corner with the least x and the least z, in whole metres of the world.
    pub(super) fn least(self) -> IVec2 {
        let c = self.corner();
        IVec2::new(c.x, -c.y - self.wide)
    }

    /// Its middle, seen from the middle of the numbers.
    fn middle(self, from: Origin) -> Vec3 {
        let c = from.here(self.least()) + self.wide as f32 * 0.5;
        Vec3::new(c.x, 0.0, c.y)
    }

    /// Metres along the ground to its nearest edge.
    pub(super) fn away(self, from: Vec3, origin: Origin) -> f32 {
        let gap = (from.xz() - self.middle(origin).xz()).abs() - self.wide as f32 * 0.5;
        gap.max(Vec2::ZERO).length()
    }

    pub(super) fn overlaps(self, other: Square) -> bool {
        let (a, b) = (self.corner(), other.corner());
        a.x < b.x + other.wide && b.x < a.x + self.wide && a.y < b.y + other.wide && b.y < a.y + self.wide
    }

    /// The larger square that this one is part of.
    pub(super) fn under(self, wide: i32) -> Square {
        let c = self.corner().div_euclid(IVec2::splat(wide));
        Square { wide, x: c.x, y: c.y }
    }

    fn holding(at: Vec3, wide: i32, origin: Origin) -> Square {
        let at = origin.square(at.xz(), wide);
        Square { wide, x: at.x, y: -at.y - 1 }
    }
}

/// Ground that the scene brings itself, in the middle of the land, seen from one
/// square. The land leaves it out, and dips under its edge so that no crack shows.
#[derive(Clone, Copy, Default)]
struct Own {
    half: f32,
    /// The middle of the square, in the world.
    from: Vec2,
    /// `hole` and `back` of the land's plan.
    holes: [Option<[f32; 4]>; 2],
    /// A shaft that goes down through it: where its middle is, x and z, and how far out the land is left away.
    shaft: Option<Vec3>,
    /// Whether the rock is open at the cinema's door.
    cinema: bool,
    /// The middle level of the sea.
    sea: f32,
    /// The middle of the tent's hall, which lies under the land, x and z in the world.
    hall: Option<Vec2>,
}

/// Coarser ground than this has no hole: from so far off the mouth of the cave is painted on.
const HOLE_STEP: f32 = 1.0;
/// From where the land is left out round the well's shaft to where the flags end.
const SHAFT_FLAGS: f32 = 0.9;

impl Own {
    fn seen_from(area: &CurrentArea, plan: &Plan, s: Square, [well, cinema]: [bool; 2]) -> Own {
        Own { half: area.def.own_ground.unwrap_or(0.0), from: s.least().as_vec2() + s.wide as f32 * 0.5, holes: [plan.hole, plan.back], shaft: if well { super::well::shaft(plan) } else { None }, cinema, sea: area.def.water_level_y.unwrap_or(f32::MIN), hall: super::camp::hall(area) }
    }

    /// Whether the piece of ground with this middle, `step` across, is left out for the cave or the well.
    fn open(&self, x: f32, z: f32, step: f32) -> bool {
        let p = self.from + Vec2::new(x, z);
        step <= HOLE_STEP
            && (self.holes.iter().flatten().any(|[a, b, c, d]| p.x > *a && p.x < *c && p.y > *b && p.y < *d)
                || self.sunk(x, z)
                || self.cinema && super::cinema::mouth(p))
    }

    /// Whether this is over the well's shaft; `x` and `z` from the middle of the square.
    fn sunk(&self, x: f32, z: f32) -> bool {
        self.shaft.is_some_and(|w| (self.from + Vec2::new(x, z)).distance_squared(w.xy()) < w.z * w.z)
    }

    /// Whether an edge's point there, with its neighbours `step` from it, has the tent's hall under it.
    fn over_hall(&self, x: f32, z: f32, step: f32) -> bool {
        self.hall.is_some_and(|hall| (self.from + Vec2::new(x, z) - hall).abs().max_element() < super::big_tent::HALF_ROOM + step)
    }

    /// Whether this place in the world lies in the well, or under its wall and flags.
    fn walled(&self, here: Vec2) -> bool {
        self.shaft.is_some_and(|w| here.distance_squared(w.xy()) < (w.z + SHAFT_FLAGS).powi(2))
    }

    /// How far inside its edge a spot is; `x` and `z` from the middle of the square.
    fn inside(&self, x: f32, z: f32) -> f32 {
        self.half - (self.from + Vec2::new(x, z)).abs().max_element()
    }

    /// How far to lower the land there, where its points are `step` apart.
    fn dip(&self, x: f32, z: f32, step: f32) -> f32 {
        if self.half > 0.0 && self.inside(x, z) > 0.01 { 0.6 + step * 0.5 } else { 0.0 }
    }
}

/// Points of one square, read out of a file.
pub(super) struct Points<'a> {
    raw: &'a [u8],
    /// Points in a row of the file, and in all of it.
    row: usize,
    all: usize,
    /// The first point, and points from one to the next.
    from: (usize, usize),
    every: usize,
    low: f32,
    span: f32,
}

/// The same, to take along to another thread: the file stays for as long as somebody has this.
pub(super) struct Kept {
    file: Arc<Vec<u8>>,
    part: std::ops::Range<usize>,
    row: usize,
    all: usize,
    from: (usize, usize),
    every: usize,
    low: f32,
    span: f32,
}

impl Kept {
    pub(super) fn points(&self) -> Points<'_> {
        let &Kept { row, all, from, every, low, span, .. } = self;
        Points { raw: &self.file[self.part.clone()], row, all, from, every, low, span }
    }
}

impl Points<'_> {
    fn index(&self, i: usize, j: usize) -> usize {
        (self.from.1 + j * self.every) * self.row + self.from.0 + i * self.every
    }

    fn height(&self, i: usize, j: usize) -> f32 {
        let at = self.index(i, j) * 2;
        self.low + u16::from_le_bytes([self.raw[at], self.raw[at + 1]]) as f32 / 65535.0 * self.span
    }

    fn up(&self, i: usize, j: usize) -> Vec3 {
        let at = self.all * 2 + self.index(i, j) * 4;
        let read = |k: usize| i16::from_le_bytes([self.raw[at + k], self.raw[at + k + 1]]) as f32 / 32767.0;
        let (x, y) = (read(0), read(2));
        Vec3::new(x, (1.0 - x * x - y * y).max(0.0).sqrt(), -y)
    }

    /// The ground at a spot so many metres from the corner with the least x and
    /// z of a square this wide, between the points it lies among. From the points
    /// alone, or what grows there would change as one comes near.
    pub(super) fn spot(&self, at: Vec2, wide: f32, steps: usize) -> Spot {
        let most = steps as f32;
        let p = (Vec2::new(at.x, wide - at.y) / wide * most).clamp(Vec2::ZERO, Vec2::splat(most));
        let first = p.min(Vec2::splat(most - 1.0)).floor();
        let (i, j, t) = (first.x as usize, first.y as usize, p - first);
        let mut spot = Spot { high: 0.0, up: Vec3::ZERO, cover: [0.0; 3] };
        for (i, j, much) in [(i, j, (1.0 - t.x) * (1.0 - t.y)), (i + 1, j, t.x * (1.0 - t.y)), (i, j + 1, (1.0 - t.x) * t.y), (i + 1, j + 1, t.x * t.y)] {
            spot.high += self.height(i, j) * much;
            spot.up += self.up(i, j) * much;
            let cover = self.just_here(i, j);
            (0..3).for_each(|k| spot.cover[k] += cover[k] * much);
        }
        spot.up = spot.up.normalize_or(Vec3::Y);
        spot
    }

    fn just_here(&self, i: usize, j: usize) -> [f32; 4] {
        let at = self.all * 6 + self.index(i, j) * 4;
        [0, 1, 2, 3].map(|k| self.raw[at + k] as f32 / 255.0)
    }

    /// Of points left out, as further off, what lies among them counts too, or a
    /// path would come and go. At the rim of a tile only what lies along it:
    /// the next tile has to come to the same.
    fn cover(&self, i: usize, j: usize) -> [f32; 4] {
        let (x, y) = (self.from.0 + i * self.every, self.from.1 + j * self.every);
        let reach = |v: usize| (self.every / 2).min(v).min(self.row - 1 - v);
        let (rx, ry) = (reach(x), reach(y));
        let mut sum = [0.0; 4];
        for y in y - ry..=y + ry {
            for x in x - rx..=x + rx {
                let at = self.all * 6 + (y * self.row + x) * 4;
                (0..4).for_each(|k| sum[k] += self.raw[at + k] as f32 / 255.0);
            }
        }
        let cover = sum.map(|v| v / ((2 * rx + 1) * (2 * ry + 1)) as f32);
        if self.every == 1 { cover } else { trodden(cover) }
    }
}

/// A path is narrower than far points are apart. It shows a little wider than
/// it is there, or it would be lost. `far` in `bake_tiles.py` does the same.
fn trodden(cover: [f32; 4]) -> [f32; 4] {
    let path = (1.0 - cover[0] - cover[1] - cover[2]).clamp(0.0, 1.0);
    let rest = (1.0 - (path * 1.6).min(1.0)) / (1.0 - path).max(0.001);
    [cover[0] * rest, cover[1] * rest, cover[2] * rest, cover[3]]
}

#[derive(Resource)]
pub struct Land {
    pub(super) plan: Handle<Plan>,
    far: Handle<Raw>,
    tiles: HashMap<IVec2, Handle<Raw>>,
    folder: String,
    pub(super) paint: Handle<Painted>,
    /// Whether the sea round it all is there.
    open_sea: bool,
    /// Whether the well has its shaft, and the rock its door to the cinema: the switches `well` and `cinema`.
    opens: [bool; 2],
    drawn: HashMap<Square, Entity>,
    making: Making,
    solid: HashMap<Square, Entity>,
    grass: HashMap<Square, Meadow>,
    /// What of it has grown and is not on the graphics card yet.
    waiting: Waiting,
    /// How thick it was grown: the page "graphics".
    thick: Much,
    grass_paint: GrassPaint,
    /// Meadows grow on threads of their own, and further ahead: the switch `early_meadows`.
    early: bool,
    /// Where the eye was when it was last decided what to draw.
    looked: Option<Vec3>,
    wanted: Vec<Square>,
    /// How far ahead one will be soon, for whoever flies fast, and where one was a moment ago.
    lead: Vec3,
    was: Option<Vec3>,
    /// Squares whose ground was changed by hand the last time, and how often that was: what stands there stands anew.
    pub(super) touched: Vec<Square>,
    pub(super) touches: u32,
    /// How often squares came to `drawn` or went.
    draws: u32,
    /// All the grass that was wanted stood when `plant` last looked, and nothing waited: from here.
    rest: Option<Rest>,
}

/// What decides which grass there should be.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rest {
    at: Vec3,
    ahead: Vec3,
    further: Further,
    thick: Much,
    origin: Origin,
    touches: u32,
    draws: u32,
}

impl Rest {
    /// Whether it can stay as it is: grass is handed over `SOONER` than it can be seen.
    fn holds(&self, now: &Rest) -> bool {
        self.at.distance(now.at) < 1.0 && self.ahead.distance(now.ahead) < 1.0 && Rest { at: now.at, ahead: now.ahead, ..*self } == *now
    }
}

/// Whether there is ground to put the player on yet. Always, where land is not in tiles.
#[derive(Resource)]
pub struct Underfoot(pub bool);

/// Whether the land close by is coarser than it should be, or has no grass yet.
#[derive(Resource, Default)]
pub struct Behind(pub bool);

impl Default for Underfoot {
    fn default() -> Self {
        Self(true)
    }
}

/// The grass on one square, and how far it has got.
#[derive(Default)]
struct Meadow {
    /// What another thread is growing.
    coming: Option<Task<Vec<(Piece, Option<Aabb>)>>>,
    beds_done: usize,
    grown: Grown,
    /// With how big each is, if that was found out on the way.
    /// What can be seen from furthest comes last here, and is handed over first.
    left: Option<Vec<(Piece, Option<Aabb>)>>,
    parts: Vec<Entity>,
    /// What stood here before somebody chose thinner or thicker plants. It goes once the new is there.
    old: Vec<Entity>,
    /// Bytes in `left`.
    held: usize,
    /// There was no room for it to wait; so far off the first of it would be seen.
    dropped: Option<f32>,
    /// What the heather on it takes; none until that is known.
    taken: Option<Arc<Taken>>,
    done: bool,
}

impl Meadow {
    /// All is there that can be seen of it from so far, and from a little nearer.
    fn enough(&self, away: f32, further: Further) -> bool {
        if let Some(seen) = self.dropped {
            return away > further.at(seen) + SOONER;
        }
        self.done || self.left.as_ref().is_some_and(|left| left.last().is_none_or(|((_, _, _, seen, _), _)| away > further.at(seen.end_margin.end) + SOONER))
    }
}

impl Meadow {
    /// Something of it has grown and is not handed over yet.
    fn waits(&self) -> bool {
        self.left.as_ref().is_some_and(|left| !left.is_empty())
    }

    /// From the beginning again; what stands here stays until then.
    fn anew(&mut self) {
        let parts = std::mem::take(&mut self.parts);
        self.old.extend(parts);
        (self.coming, self.beds_done, self.grown, self.left, self.done) = (None, 0, Grown::default(), None, false);
        (self.held, self.dropped) = (0, None);
    }

    /// Gives what waits here away; it grows anew if somebody comes near. What stands stays.
    fn drop_waiting(&mut self) -> Option<Vec<(Piece, Option<Aabb>)>> {
        let left = self.left.take()?;
        (self.dropped, self.held) = (left.last().map(|((_, _, _, seen, _), _)| seen.end_margin.end), 0);
        Some(left)
    }
}

/// What is seen from furthest at the end.
fn in_line(pieces: impl Iterator<Item = (Piece, Option<Aabb>)>) -> Vec<(Piece, Option<Aabb>)> {
    let mut line: Vec<_> = pieces.collect();
    line.sort_by(|a, b| a.0.3.end_margin.end.total_cmp(&b.0.3.end_margin.end));
    line
}

impl Land {
    /// The ground at a place in the world, once the land there has come.
    pub(super) fn spot(&self, plan: &Plan, raws: &Assets<Raw>, world: Vec2) -> Option<Spot> {
        let s = Square::holding(Vec3::new(world.x, 0.0, world.y), SMALLEST, Origin::default());
        Some(self.points(plan, raws, s)?.spot(world - s.least().as_vec2(), s.wide as f32, plan.patch))
    }

    /// How many files with ground are here or on their way.
    pub(super) fn tiles_known(&self) -> usize {
        self.tiles.len()
    }

    fn tile_file(&self, tile: IVec2) -> String {
        format!("{}/at_{}_{}.land", self.folder, tile.x, tile.y)
    }

    /// The points of a square, if the file they are in has come.
    pub(super) fn points<'a>(&self, plan: &Plan, raws: &'a Assets<Raw>, s: Square) -> Option<Points<'a>> {
        Some(self.find(plan, raws, s)?.2)
    }

    pub(super) fn keep(&self, plan: &Plan, raws: &Assets<Raw>, s: Square) -> Option<Kept> {
        let (file, start, Points { raw, row, all, from, every, low, span }) = self.find(plan, raws, s)?;
        Some(Kept { file: file.clone(), part: start..start + raw.len(), row, all, from, every, low, span })
    }

    /// The file, where in it the points begin, and the points.
    fn find<'a>(&self, plan: &Plan, raws: &'a Assets<Raw>, s: Square) -> Option<(&'a Arc<Vec<u8>>, usize, Points<'a>)> {
        let (low, span) = (plan.low, plan.high - plan.low);
        if s.wide > plan.tile {
            let side = plan.patch + 1;
            let one = side * side * POINT;
            let (mut before, mut wide) = (0, plan.size);
            while wide > s.wide {
                before += (plan.size / wide).pow(2) as usize;
                wide /= 2;
            }
            let across = plan.size / s.wide;
            // The whole land is one square, not four round the middle.
            let (x, y) = if across == 1 { (0, 0) } else { (s.x + across / 2, s.y + across / 2) };
            let at = (before + (y * across + x) as usize) * one;
            let file = &raws.get(&self.far)?.0;
            let raw = file.get(at..at + one)?;
            return Some((file, at, Points { raw, row: side, all: side * side, from: (0, 0), every: 1, low, span }));
        }
        let corner = s.corner();
        let tile = corner.div_euclid(IVec2::splat(plan.tile));
        let raw = &raws.get(self.tiles.get(&tile)?)?.0;
        let all = plan.points * plan.points;
        if raw.len() != all * POINT {
            return None;
        }
        let per_metre = (plan.points - 1) as i32 / plan.tile;
        let from = (corner - tile * plan.tile) * per_metre;
        let every = s.wide as usize * (plan.points - 1) / plan.tile as usize / plan.patch;
        Some((raw, 0, Points { raw, row: plan.points, all, from: (from.x as usize, from.y as usize), every: every.max(1), low, span }))
    }

    /// Metres from the eye down to the ground of this square, roughly and a little less. Of the square itself, not
    /// of the ground under the eye: over a valley the hill ahead is near.
    fn high(&self, plan: &Plan, raws: &Assets<Raw>, at: Vec3, s: Square) -> f32 {
        let half = plan.patch / 2;
        self.points(plan, raws, s).map_or(0.0, |p| (at.y - p.height(half, half) - 10.0).max(0.0))
    }

    pub(super) fn on_map(plan: &Plan, s: Square) -> bool {
        let c = s.corner();
        let half = plan.size / 2;
        c.min_element() >= -half && c.max_element() + s.wide <= half
    }
}

/// The ground that a place set into the land brought along: a thin sheet too, with the land's own running on up to a metre below.
#[derive(Component)]
pub struct OwnGround;

/// Whether there is solid ground somewhere, for whoever is about to be put there. It is laid only
/// round the player, a piece a frame: after a jump it comes a moment later.
#[derive(SystemParam)]
pub struct Firm<'w, 's> {
    land: Option<Res<'w, Land>>,
    area: Option<Res<'w, CurrentArea>>,
    origin: Res<'w, Origin>,
    plans: Res<'w, Assets<Plan>>,
    raws: Res<'w, Assets<Raw>>,
    parents: Query<'w, 's, &'static ChildOf>,
    grounds: Query<'w, 's, (), With<Heights>>,
    owns: Query<'w, 's, (), With<OwnGround>>,
    cellars: Query<'w, 's, &'static GlobalTransform, With<super::cellar::Cellar>>,
    tent: Option<Res<'w, super::big_tent::Doorway>>,
}

impl Firm<'_, '_> {
    /// Whether what one walks on there is land in tiles: a thin sheet, with nothing under it. A place that is set into the
    /// land has ground of its own, and the sheet runs on below that, through its cellar too: there it says nothing.
    pub fn tiled(&self, at: Vec3) -> bool {
        self.land.is_some() && self.area.as_ref().is_some_and(|area| !on_own_ground(at, area.def.own_ground))
    }

    /// Whether land is laid in thin sheets here at all, so that somebody can come under it.
    pub fn sheets(&self) -> bool {
        self.land.is_some()
    }

    /// Whether somebody is where one belongs under the ground, with the open shaft overhead.
    pub fn in_cellar(&self, at: Vec3) -> bool {
        self.cellars.iter().any(|c| super::cellar::rooms(c.affine().inverse().transform_point3(at))) || self.tent.as_ref().is_some_and(|t| t.holds(at))
    }

    /// How far the tent's opening moves whoever is there now, between the tent and its hall.
    pub fn tent_takes(&self, at: Vec3) -> Vec3 {
        self.tent.as_ref().map_or(Vec3::ZERO, |t| t.takes(at))
    }

    /// Says whether something solid is the ground one walks on about there, and not the sheet that runs on below it: where a place
    /// brought its own ground only that counts, or whoever fell through it onto the land's would seem to stand (30 December).
    pub fn ground(&self, at: Vec3) -> impl Fn(Entity) -> bool + '_ {
        let own = self.area.as_ref().is_some_and(|area| on_own_ground(at, area.def.own_ground));
        move |part| self.owns.contains(part) || !own && self.parents.get(part).is_ok_and(|p| self.grounds.contains(p.parent()))
    }

    /// Always, where land is not in tiles, and on ground that the place set into it brought along.
    pub fn at(&self, at: Vec3) -> bool {
        let (Some(land), Some(area)) = (&self.land, &self.area) else { return true };
        let s = Square::holding(at, SMALLEST, *self.origin);
        // Past the edge of the map there is only sea, and nothing to wait for.
        !area.def.tiles
            || on_own_ground(at, area.def.own_ground)
            || land.solid.contains_key(&s)
            || self.plans.get(&land.plan).is_some_and(|plan| !Land::on_map(plan, s))
    }

    /// How high the land is drawn right there, by its own data, if that part of it is loaded: whether or not anything solid is there.
    pub fn drawn(&self, at: Vec3) -> Option<f32> {
        let (land, origin) = (self.land.as_ref()?, self.origin.0.as_vec2());
        land.spot(self.plans.get(&land.plan)?, &self.raws, at.xz() + origin).map(|s| s.high)
    }

    /// How much sand, turf and rock the land has right there, if that part of it is loaded.
    pub fn cover(&self, at: Vec3) -> Option<[f32; 3]> {
        let (land, origin) = (self.land.as_ref()?, self.origin.0.as_vec2());
        land.spot(self.plans.get(&land.plan)?, &self.raws, at.xz() + origin).map(|s| s.cover)
    }

    /// Whether the land is left out there on purpose, for the mouth of a cave or the well.
    pub fn cut(&self, at: Vec3) -> bool {
        let (Some(land), Some(area)) = (&self.land, &self.area) else { return false };
        let Some(plan) = self.plans.get(&land.plan) else { return false };
        let s = Square::holding(at, SMALLEST, *self.origin);
        let own = Own::seen_from(area, plan, s, land.opens);
        let p = at.xz() + self.origin.0.as_vec2() - own.from;
        // A piece of the ground is left out by where its middle is: so a place at the rim counts by its neighbours.
        [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().any(|by| own.open(p.x + by.x * 0.5, p.y + by.y * 0.5, HOLE_STEP))
    }

    /// How high the land is about there, if that part of it is loaded.
    pub fn height(&self, at: Vec3) -> Option<f32> {
        let (land, plan) = (self.land.as_ref()?, self.plans.get(&self.land.as_ref()?.plan)?);
        let half = plan.patch / 2;
        land.points(plan, &self.raws, Square::holding(at, SMALLEST, *self.origin)).map(|p| p.height(half, half))
    }
}

pub struct TilesPlugin;

impl Plugin for TilesPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<Plan>()
            .init_asset::<Raw>()
            .init_asset_loader::<RawLoader>()
            .register_asset_loader(crate::area::JsonLoader::<Plan>::default())
            .init_resource::<Underfoot>()
            .init_resource::<Behind>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands, mut under: ResMut<Underfoot>, mut behind: ResMut<Behind>, mut origin: ResMut<Origin>| {
                commands.remove_resource::<Land>();
                commands.insert_resource(brush::Layers::default());
                commands.insert_resource(lifted::Lifted::default());
                behind.0 = false;
                *origin = default();
                under.0 = true;
            })
            .init_resource::<brush::Brush>()
            .init_resource::<brush::Layers>()
            .init_resource::<lifted::Lifted>()
            .init_resource::<brush::Strokes>()
            .add_message::<brush::Moved>()
            .add_message::<brush::Stroke>()
            .add_systems(PreUpdate, brush::arrive.after(bevy::asset::AssetTrackingSystems).run_if(resource_exists::<Land>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, brush::listen.before(brush::paint))
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(PreUpdate, move_along.run_if(resource_exists::<Land>))
            // After the hour has been told to every surface, which does not know of this.
            .add_systems(PostUpdate, tell_the_grass.run_if(resource_exists::<Land>))
            .add_systems(Update, (lead, choose, lifted::get_ready, brush::paint, draw, set_down, brush::ring, hold, plant, rise, fall_behind).chain().run_if(resource_exists::<Land>.and_then(resource_exists::<CurrentArea>)));
    }
}

fn begin(mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>, mut painted: ResMut<Assets<Painted>>, mut lands: ResMut<LandPaint>, mut under: ResMut<Underfoot>, switches: Res<Switches>) {
    if !area.def.tiles {
        return;
    }
    under.0 = false;
    commands.remove_resource::<SeaPaint>();
    let folder = format!("areas/{}/tiles", area.id);
    let paint = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, ..default() },
        // Without the lines for lamps until one is in sight: `lamplit.rs`.
        extension: PaintedLight { lamps: false, ..PaintedLight::tidal(&area, Kind::Land) },
    });
    lands.0.push(paint.clone());
    commands.insert_resource(Land {
        plan: assets.load(format!("{folder}/tiles.json")),
        far: assets.load(format!("{folder}/far.land")),
        tiles: default(),
        folder,
        paint,
        open_sea: false,
        opens: [switches.on("well"), switches.on("cinema")],
        drawn: default(),
        making: default(),
        solid: default(),
        grass: default(),
        waiting: default(),
        thick: Much::Usual,
        grass_paint: GrassPaint::new(&area, &mut painted, &switches),
        early: switches.on("early_meadows"),
        looked: None,
        wanted: vec![],
        lead: Vec3::ZERO,
        was: None,
        touched: vec![],
        touches: 0,
        draws: 0,
        rest: None,
    });
}

/// Which way one is going, and how fast, by foot, on wings or in the ship.
fn lead(mut land: ResMut<Land>, time: Res<Time>, area: Res<CurrentArea>, player: Query<&Motion>) {
    let (at, by) = (eye(&area, &player), time.delta_secs());
    let went = at - land.was.replace(at).unwrap_or(at);
    // Nobody flies that far in one picture: a jump.
    let ahead = if by <= 0.0 || went.length() > 20.0 { Vec3::ZERO } else { (went / by * LEAD).with_y(0.0).clamp_length_max(LEAD_MOST) };
    let ease = 1.0 - (-by * 3.0).exp();
    land.lead = land.lead + (ahead - land.lead) * ease;
}

/// The player's place, or where they are about to be.
pub(super) fn eye(area: &CurrentArea, player: &Query<&Motion>) -> Vec3 {
    player.iter().next().map_or(area.spawn.pos.into(), |m| m.pos)
}

/// Where the eye was is kept from one frame to the next.
fn move_along(mut land: ResMut<Land>, mut shifts: MessageReader<super::origin::Shifted>) {
    for by in shifts.read() {
        land.looked = land.looked.map(|at| at - by.0);
        land.was = land.was.map(|at| at - by.0);
    }
}

/// Which squares to draw from here, and which tiles that needs.
fn choose(origin: Res<Origin>, mut land: ResMut<Land>, area: Res<CurrentArea>, player: Query<&Motion>, plans: Res<Assets<Plan>>, raws: Res<Assets<Raw>>, assets: Res<AssetServer>, further: Res<Further>, mut short: Local<bool>) {
    let _watch = super::survey::watch("choose");
    let Some(plan) = plans.get(&land.plan) else { return };
    let at = eye(&area, &player);
    // Where something was still on its way the land stayed coarse: look again until
    // it has come, or whoever stands still never gets it.
    if land.looked.is_some_and(|was| was.distance(at) < 3.0) && !*short && !further.is_changed() {
        return;
    }
    *short = false;
    land.looked = Some(at);
    let half = plan.size / 2;
    let mut asks: HashSet<IVec2> = default();
    let mut wanted = vec![];
    let mut open: Vec<Square> = [(-1, -1), (0, -1), (-1, 0), (0, 0)].map(|(x, y)| Square { wide: half, x, y }).into();
    while let Some(s) = open.pop() {
        // Height above it counts as distance too.
        let away = s.away(at, *origin).min(s.away(at + land.lead, *origin)).hypot((at.y - 30.0).max(0.0));
        if s.wide > SMALLEST && (away < s.wide as f32 * SPLIT || further.0 > 1.0 && away < further.at(GRASS)) {
            let parts = s.quarters();
            if parts[0].wide == plan.tile {
                asks.extend(parts.map(|p| IVec2::new(p.x, p.y)));
            }
            if parts.iter().all(|p| land.points(plan, &raws, *p).is_some()) {
                open.extend(parts);
                continue;
            }
            *short = true;
        }
        wanted.push(s);
    }
    wanted.sort_by(|a, b| a.away(at, *origin).total_cmp(&b.away(at, *origin)).then(a.wide.cmp(&b.wide)));
    land.wanted = wanted;
    let far_off = plan.tile as f32 * 4.0;
    let tile = plan.tile;
    land.tiles.retain(|t, _| asks.contains(t) || Square { wide: tile, x: t.x, y: t.y }.away(at, *origin) < far_off);
    for t in asks {
        if !land.tiles.contains_key(&t) {
            let handle = assets.load(land.tile_file(t));
            land.tiles.insert(t, handle);
        }
    }
}

/// How far the view goes over land in tiles, and how high you can fly.
pub const VIEW: f32 = 1800.0;
pub const CEILING: f32 = 400.0;

/// Make what is missing, a little each frame. What it replaces stays until all
/// of it is there, so no hole ever shows.
fn draw(
    origin: Res<Origin>,
    mut commands: Commands,
    mut land: ResMut<Land>,
    area: Res<CurrentArea>,
    sea: Option<Res<SeaPaint>>,
    mut surf: ResMut<Surf>,
    plans: Res<Assets<Plan>>,
    raws: Res<Assets<Raw>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut seen: Query<&mut Visibility>,
    (switches, state): (Res<Switches>, Option<Res<State<AppState>>>),
) {
    let _watch = super::survey::watch("draw");
    let (Some(plan), Some(sea)) = (plans.get(&land.plan), sea) else { return };
    if !land.open_sea {
        land.open_sea = true;
        if let Some(level) = area.def.water_level_y {
            surf.calm = plan.calm.clone();
            let mut water = open_sea(plan.size, level);
            surf.teach(&mut water, Water::Beside, Vec2::ZERO);
            let middle = origin.here(IVec2::ZERO);
            commands.spawn(((InArea, Layer::Water), Name::new("Open sea"), Mesh3d(meshes.add(water)), MeshMaterial3d(sea.0.clone()), Transform::from_xyz(middle.x, 0.0, middle.y), NotShadowCaster));
        }
    }
    let began = bevy::platform::time::Instant::now();
    let missing: Vec<Square> = land.wanted.iter().copied().filter(|s| !land.drawn.contains_key(s)).collect();
    let mut changed = false;
    let mut making = std::mem::take(&mut land.making);
    if making.touches != land.touches {
        making.squares.clear();
        making.touches = land.touches;
    }
    if plans.is_changed() || area.is_changed() || switches.is_changed() {
        making.shades = None;
    }
    making.squares.retain(|s, _| land.wanted.contains(s));
    let shades = making.shades.get_or_insert_with(|| Arc::new(Shades::of(plan, &area, &switches))).clone();
    // Nobody waits for a picture before the world stands; and in a browser there is no other thread.
    let elsewhere = !unseen(&state) && !*super::grove::ONE_THREAD;
    for s in missing {
        let Some(points) = land.points(plan, &raws, s) else { continue };
        let own = Own::seen_from(&area, plan, s, land.opens);
        let made = if let Some(task) = making.squares.get_mut(&s) {
            let Some(mesh) = check_ready(task) else { continue };
            making.squares.remove(&s);
            mesh
        } else if elsewhere {
            if making.squares.len() < MADE_AT_ONCE && let Some(kept) = land.keep(plan, &raws, s) {
                let (patch, shades) = (plan.patch, shades.clone());
                making.squares.insert(s, LAND_HANDS.spawn(async move { shaded(&kept.points(), patch, s, own, (*shades).as_ref()) }));
            }
            continue;
        } else {
            shaded(&points, plan.patch, s, own, (*shades).as_ref())
        };
        let part = commands
            .spawn(((InArea, Layer::Ground), Name::new("Tile"), Transform::from_translation(s.middle(*origin)), Visibility::Hidden))
            .id();
        if let Some(mesh) = made {
            commands.entity(part).insert((Mesh3d(meshes.add(mesh)), MeshMaterial3d(land.paint.clone())));
        }
        if s.wide > SMALLEST * 2 {
            commands.entity(part).insert(NotShadowCaster);
        }
        if let Some(mut water) = area.def.water_level_y.and_then(|level| water(&points, plan.patch, s.wide as f32, level, own, plan.ends(s))) {
            surf.teach(&mut water, Water::Beside, frame(s.least()) + s.wide as f32 * 0.5);
            commands.entity(part).with_child((Mesh3d(meshes.add(water)), MeshMaterial3d(sea.0.clone()), NotShadowCaster, Layer::Water));
        }
        land.drawn.insert(s, part);
        changed = true;
        if began.elapsed().as_secs_f32() > if unseen(&state) { PER_FRAME_UNSEEN } else { PER_FRAME } {
            break;
        }
    }
    land.making = making;
    let wanted: HashSet<Square> = land.wanted.iter().copied().collect();
    let old: Vec<Square> = land.drawn.keys().copied().filter(|s| !wanted.contains(s)).collect();
    if !changed && old.is_empty() {
        return;
    }
    land.draws = land.draws.wrapping_add(1);
    let mut kept = vec![];
    for s in old {
        if land.wanted.iter().any(|w| w.overlaps(s) && !land.drawn.contains_key(w)) {
            kept.push(s);
        } else if let Some(part) = land.drawn.remove(&s) {
            commands.entity(part).despawn();
        }
    }
    for (s, part) in &land.drawn {
        let show = !wanted.contains(s) || !kept.iter().any(|k| k.overlaps(*s));
        let how = if show { Visibility::Inherited } else { Visibility::Hidden };
        match seen.get_mut(*part) {
            Ok(mut v) => _ = v.set_if_neq(how),
            Err(_) => _ = commands.entity(*part).insert(how),
        }
    }
}

/// Solid ground, only round the player.
fn set_down(origin: Res<Origin>, mut commands: Commands, mut land: ResMut<Land>, area: Res<CurrentArea>, player: Query<&Motion>, plans: Res<Assets<Plan>>, raws: Res<Assets<Raw>>, mut under: ResMut<Underfoot>) {
    let _watch = super::survey::watch("set_down");
    let Some(plan) = plans.get(&land.plan) else { return };
    let at = eye(&area, &player);
    let here = Square::holding(at, SMALLEST, *origin);
    let round = (-2..=2).flat_map(|x| (-2..=2).map(move |y| Square { x: here.x + x, y: here.y + y, ..here }));
    let mut near: Vec<Square> = round.filter(|s| Land::on_map(plan, *s) && s.away(at, *origin) < SOLID).collect();
    near.sort_by(|a, b| a.away(at, *origin).total_cmp(&b.away(at, *origin)));
    let mut whole = true;
    for s in &near {
        if land.solid.contains_key(s) {
            continue;
        }
        let Some(points) = land.points(plan, &raws, *s) else {
            whole = false;
            continue;
        };
        let part = commands
            .spawn(((InArea, Layer::Ground), laid(s.middle(*origin), solid(&points, plan.patch, s.wide as f32, Own::seen_from(&area, plan, *s, land.opens)))))
            .id();
        land.solid.insert(*s, part);
        // One a frame, but all of them before anybody arrives.
        if under.0 {
            break;
        }
    }
    land.solid.retain(|s, part| {
        let keep = s.away(at, *origin) < SOLID * 1.6;
        if !keep {
            commands.entity(*part).despawn();
        }
        keep
    });
    if whole && !land.wanted.is_empty() && land.wanted.iter().all(|s| land.drawn.contains_key(s)) {
        under.0 = true;
    }
}

/// Loose things lie still while there is no solid ground under them, or they
/// would be through the land before anybody comes near. The ground of a place that is set into the land
/// came with it, dock and all: there they drop and settle at once, as they do in that place alone.
/// Held first and let go later, the lantern on the dock fell over, and lay between two planks.
fn hold(origin: Res<Origin>, area: Res<CurrentArea>, mut commands: Commands, land: Res<Land>, things: Query<(Entity, &Transform, Has<RigidBodyDisabled>), (With<Loose>, Without<super::layers::Halted>)>) {
    for (thing, at, held) in &things {
        let bare = !on_own_ground(at.translation, area.def.own_ground) && !land.solid.contains_key(&Square::holding(at.translation, SMALLEST, *origin));
        if bare && !held {
            commands.entity(thing).insert(RigidBodyDisabled);
        } else if held && !bare {
            commands.entity(thing).remove::<RigidBodyDisabled>();
        }
    }
}

/// A metre from its edge the land's own pieces count again: what lies there may roll onto them.
fn on_own_ground(at: Vec3, half: Option<f32>) -> bool {
    half.is_some_and(|half| at.xz().abs().max_element() < half - 1.0)
}

pub(super) fn fall_behind(origin: Res<Origin>, land: Res<Land>, area: Res<CurrentArea>, player: Query<&Motion>, plans: Res<Assets<Plan>>, raws: Res<Assets<Raw>>, further: Res<Further>, lawns: Query<&Lawn>, mut behind: ResMut<Behind>, mut was: Local<[bool; 3]>) {
    let at = eye(&area, &player);
    let plan = plans.get(&land.plan);
    let off = |s: &Square| s.away(at, *origin).hypot(plan.map_or(0.0, |plan| land.high(plan, &raws, at, *s)));
    let near = |s: &Square| s.away(at, *origin) < 100.0;
    let why = [
        land.wanted.iter().any(|s| near(s) && !land.drawn.contains_key(s)),
        land.tiles.iter().any(|(t, raw)| near(&Square { wide: 128, x: t.x, y: t.y }) && !raws.contains(raw)),
        land.wanted.iter().any(|s| s.wide == SMALLEST && s.away(at, *origin) < 30.0 && off(s) < 30.0 && !land.grass.get(s).is_some_and(|m| m.enough(off(s), *further))) || lawns.iter().any(Lawn::busy),
    ];
    behind.0 = why.contains(&true);
    if *was != why {
        info!("start: behind with ground {}, tiles {}, grass {}", why[0], why[1], why[2]);
        *was = why;
    }
}

/// Grass, nearest first, a few milliseconds of it each frame.
fn plant((origin, further, state, graphics): (Res<Origin>, Res<Further>, Option<Res<State<AppState>>>, Option<Res<Graphics>>), mut commands: Commands, mut whole: ResMut<Land>, mut heaths: Option<ResMut<Heaths>>, area: Res<CurrentArea>, player: Query<&Motion>, plans: Res<Assets<Plan>>, raws: Res<Assets<Raw>>, mut meshes: ResMut<Assets<Mesh>>, mut came: MessageReader<AssetEvent<Raw>>) {
    let _watch = super::survey::watch("plant");
    let came = came.read().count() > 0;
    let Some(plan) = plans.get(&whole.plan) else { return };
    let at = eye(&area, &player);
    // Grass takes longer than land, so it looks further ahead.
    let early = whole.early;
    let lead = whole.lead * if early { 1.5 } else { 1.0 };
    let ahead = at + lead;
    let thick = graphics.map_or(Much::Usual, |g| g.plants());
    let now = Rest { at, ahead, further: *further, thick, origin: *origin, touches: whole.touches, draws: whole.draws };
    if !came && whole.rest.is_some_and(|rest| rest.holds(&now)) {
        return;
    }
    let mut meadows = std::mem::take(&mut whole.grass);
    let mut waiting = std::mem::take(&mut whole.waiting);
    if std::mem::replace(&mut whole.thick, thick) != thick {
        meadows.values_mut().for_each(Meadow::anew);
        // How large they are has to be learnt again.
        waiting = default();
    }
    let land = &*whole;
    // From high up there is none to see.
    let away = |s: &Square| s.away(at, *origin).hypot(land.high(plan, &raws, at, *s));
    let soon = |s: &Square| s.away(ahead, *origin).hypot(land.high(plan, &raws, at, *s));
    let reach = further.at(GRASS);
    meadows.retain(|s, meadow| {
        let far = away(s).min(soon(s));
        // Begun for a place that lies behind by now: nobody waits for it any more.
        let left_behind = meadow.coming.is_some() && meadow.parts.is_empty() && meadow.old.is_empty() && far > reach && soon(s) > away(s);
        let keep = far < reach * 1.3 && !left_behind;
        if !keep {
            meadow.parts.drain(..).for_each(|part| commands.entity(part).despawn());
        }
        // A picture later than the last of the new was handed over, so that there is never a hole.
        if !keep || !meadow.old.is_empty() && meadow.enough(away(s), *further) {
            meadow.old.drain(..).for_each(|part| commands.entity(part).despawn());
        }
        keep
    });
    let here = Square::holding(at, SMALLEST, *origin);
    let most = ((reach + lead.length()) / SMALLEST as f32).ceil() as i32;
    let mut near: Vec<Square> = (-most..=most)
        .flat_map(|x| (-most..=most).map(move |y| Square { x: here.x + x, y: here.y + y, ..here }))
        .filter(|s| Land::on_map(plan, *s) && away(s).min(soon(s)) < reach && land.drawn.contains_key(s) && !meadows.get(s).is_some_and(|m| m.enough(away(s).min(soon(s)), *further)))
        .collect();
    // Whatever is or will be nearest first.
    let first = |s: &Square| away(s).min(soon(s));
    near.sort_by(|a, b| first(a).total_cmp(&first(b)));
    let one_thread = *super::grove::ONE_THREAD;
    // What has grown makes room for the next, also where there is no time to hand it over yet.
    for meadow in meadows.values_mut() {
        if let Some(pieces) = meadow.coming.as_mut().and_then(check_ready) {
            meadow.coming = None;
            meadow.held = pieces.iter().map(|((mesh, ..), _)| bytes(mesh)).sum();
            waiting.came(meadow.held);
            meadow.left = Some(pieces);
            meadow.beds_done = (SMALLEST as usize / BED).pow(2);
        }
    }
    let mut coming = meadows.values().filter(|m| m.coming.is_some()).count();
    waiting.count(meadows.values().map(|m| m.held).sum(), coming);
    // Too much of it: what lies furthest behind goes for good, one square a picture, and the rest to the card before its time.
    let mut crowd: Vec<Square> = vec![];
    if waiting.crowded() {
        // All that is not handed over anyway: also what lies a little too far off, or whose ground is not drawn finely enough.
        let called: HashSet<Square> = near.iter().copied().collect();
        crowd.extend(meadows.iter().filter(|(s, m)| m.waits() && !called.contains(*s)).map(|(s, _)| *s));
        crowd.sort_by(|a, b| first(a).total_cmp(&first(b)));
        if let Some(behind) = crowd.iter().rposition(|s| goes(away(s), soon(s)) == Goes::ForGood)
            && let Some(meadow) = meadows.get_mut(&crowd.remove(behind))
        {
            waiting.held = waiting.held.saturating_sub(meadow.held);
            let left = meadow.drop_waiting();
            // Hundreds of lists: not while the picture waits.
            AsyncComputeTaskPool::get().spawn(async move { drop(left) }).detach();
        }
    }
    let mut handed = 0;
    let began = bevy::platform::time::Instant::now();
    // Once this frame has handed over enough, the rest may still begin to grow.
    let mut full = false;
    // The long blades and the flowers of all squares first: a twentieth of the points, and what a flyer sees.
    let long = if early { further.at(SHORT_ENDS) + SOONER + 0.1 } else { 0.0 };
    // Nothing wanted now? Then what has grown and cannot be seen yet goes to the graphics card too, a little at a
    // time: waiting here it fills the game's own memory.
    let idle = near.is_empty() && coming == 0;
    if idle {
        near.extend(meadows.iter().filter(|(_, m)| m.waits()).map(|(s, _)| *s).min_by(|a, b| away(a).total_cmp(&away(b))));
    }
    let unseen = unseen(&state);
    let (at_once, per_frame) = if unseen { (MEADOWS_AT_ONCE * MORE_UNSEEN, PER_FRAME_UNSEEN) } else { (MEADOWS_AT_ONCE, PER_FRAME) };
    let portion = if unseen { HANDED * MORE_UNSEEN } else if idle { HANDED / 8 } else if early { HANDED } else { super::grove::HANDED };
    let wanted = [long, 0.0].into_iter().flat_map(|least| near.iter().map(move |s| (least, *s, false)));
    'all: for (least, s, early_out) in wanted.chain(crowd.iter().map(|s| (0.0, *s, true))) {
        if early_out && (full || !waiting.crowded()) {
            break;
        }
        if full && (one_thread || coming >= at_once || meadows.get(&s).is_some_and(|m| m.coming.is_some() || m.left.is_some())) {
            continue;
        }
        let Some(points) = land.points(plan, &raws, s) else { continue };
        let meadow = meadows.entry(s).or_default();
        let across = SMALLEST as usize / BED;
        if meadow.taken.is_none() {
            // A bush may reach over from the next square, and that may lie in a tile that has not come.
            let sower = Sower { land, plan, raws: &raws, area: &area };
            let Some(taken) = heaths.as_mut().map_or(Some(Taken::default()), |h| h.taken(&sower, s)) else { continue };
            // Nor does anything grow in the tent, or reach into it.
            let corner = frame(s.least()) - s.least().as_vec2();
            let tent = super::camp::kept_bare(&area).filter(|(at, _)| (*at - s.least().as_vec2()).cmpge(Vec2::splat(-3.0)).all() && (*at - s.least().as_vec2()).cmple(Vec2::splat(s.wide as f32 + 3.0)).all());
            meadow.taken = Some(Arc::new(taken.and(tent.map(|(at, wide)| (at + corner, wide)))));
        }
        let taken = meadow.taken.clone().unwrap_or_default();
        if meadow.dropped.is_some() {
            meadow.anew();
        }
        if !one_thread && meadow.left.is_none() {
            if meadow.coming.is_none() && coming < at_once && waiting.room() && let Some(kept) = land.keep(plan, &raws, s) {
                let (patch, own, floors, paint, recipes) = (plan.patch, Own::seen_from(&area, plan, s, land.opens), Floors::of(&area.def), land.grass_paint.clone(), so_thick(thick, &area.recipes.grass, &area.recipes.herbs));
                meadow.coming = Some(if unseen { &*EARLY_HANDS } else if early { &*MEADOW_HANDS } else { AsyncComputeTaskPool::get() }.spawn(async move {
                    let mut grown = Grown::default();
                    (0..across * across).for_each(|k| sprout(&kept.points(), patch, s, k, own, floors, &recipes, &paint, &taken, &mut grown));
                    in_line(grown.pieces(&paint).map(|piece| { let size = piece.0.get_aabb(); (piece, size) }))
                }));
                coming += 1;
                waiting.coming = coming;
            }
            continue;
        }
        let near = if idle || early_out { 0.0 } else { away(&s).min(soon(&s)).max(least) };
        while !meadow.enough(near, *further) && (!early_out || waiting.crowded()) {
            if meadow.beds_done < across * across {
                let _watch = super::survey::watch("one bed");
                sprout(&points, plan.patch, s, meadow.beds_done, Own::seen_from(&area, plan, s, land.opens), Floors::of(&area.def), &so_thick(thick, &area.recipes.grass, &area.recipes.herbs), &land.grass_paint, &taken, &mut meadow.grown);
                meadow.beds_done += 1;
            } else {
                let left = meadow.left.get_or_insert_with(|| in_line(std::mem::take(&mut meadow.grown).pieces(&land.grass_paint).map(|piece| (piece, None))));
                let _watch = super::survey::watch("one piece");
                match left.pop() {
                    Some(((mesh, paint, at, seen, close), size)) => {
                        handed += mesh.count_vertices();
                        let size_held = bytes(&mesh).min(meadow.held);
                        meadow.held -= size_held;
                        waiting.held = waiting.held.saturating_sub(size_held);
                        // From the numbers of patterns to here.
                        let off = origin.here(s.least()) - frame(s.least());
                        // Only what one would see spring up; what comes in time stands at once, or a flyer is past before it is up.
                        let late = meadow.old.is_empty() && away(&s) > RISES_FROM && away(&s) < further.at(seen.end_margin.end);
                        let at = at + Vec3::new(off.x, if late { -RISES.0 } else { 0.0 }, off.y);
                        let part = commands.spawn(((InArea, Layer::Grass), NotShadowCaster, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_translation(at), seen)).id();
                        if late {
                            commands.entity(part).insert(Rising(0.0));
                        }
                        if let Some(size) = size {
                            commands.entity(part).insert((size, NoAutoAabb));
                        }
                        if let Some(close) = close {
                            commands.entity(part).insert(close);
                        }
                        meadow.parts.push(part);
                    }
                    None => (meadow.left, meadow.done) = (None, true),
                }
            }
            if began.elapsed().as_secs_f32() > per_frame || !one_thread && handed > portion {
                full = true;
                continue 'all;
            }
        }
    }
    waiting.tell("grass");
    whole.rest = (idle && meadows.values().all(|m| m.coming.is_none() && m.old.is_empty() && !m.waits())).then_some(now);
    whole.grass = meadows;
    whole.waiting = waiting;
}

/// A piece of meadow on its way up, and how much of the way it has gone.
#[derive(Component)]
struct Rising(f32);

fn rise(mut commands: Commands, time: Res<Time>, mut rising: Query<(Entity, &mut Rising, &mut Transform)>) {
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    for (part, mut way, mut place) in &mut rising {
        let next = (way.0 + time.delta_secs() / RISES.1).min(1.0);
        // By steps, for the whole world may be moved meanwhile.
        place.translation.y += RISES.0 * (ease(next) - ease(way.0));
        way.0 = next;
        if next >= 1.0 {
            commands.entity(part).remove::<Rising>();
        }
    }
}

/// On land in tiles flowers too go under before the last square of them: `ends` in painted.wesl.
fn tell_the_grass(land: Res<Land>, mut painted: ResMut<Assets<Painted>>) {
    for paint in land.grass_paint.all() {
        if painted.get(paint).is_some_and(|m| m.extension.air.sky[3].w == 0.0)
            && let Some(mut m) = painted.get_mut(paint)
        {
            m.extension.air.sky[3].w = 1.0;
        }
    }
}

/// What grows on one bed of a square. Knows nothing of the world as it is now, so any thread can do it.
fn sprout(points: &Points, patch: usize, s: Square, k: usize, own: Own, floors: Floors, (grass, herbs): &(GrassRecipe, HerbRecipe), paints: &GrassPaint, taken: &Taken, grown: &mut Grown) {
    let across = SMALLEST as usize / BED;
    // Every plant in the world has a number of its own.
    let first = (s.x as usize).wrapping_mul(0x9E37_79B1) ^ (s.y as usize).wrapping_mul(0x85EB_CA77) ^ (k * 0x1_0001);
    if let Some(bed) = bed(points, patch, s, (k % across, k / across), patch / across, own, floors) {
        let (first, shaped) = (first & 0x3FFF_FFFF, Shaped { lips: vec![], faces_from: usize::MAX, whole: default() });
        let low = grown.flower(&bed, &shaped, first, paints, taken);
        grow_on(&bed, &shaped, first, grass, herbs, low.as_ref().unwrap_or(taken), grown);
    }
}

/// A piece of ground for grass to grow on, where it stands in the world; none if it is bare.
fn bed(points: &Points, patch: usize, s: Square, which: (usize, usize), steps: usize, own: Own, floors: Floors) -> Option<Mesh> {
    let step = s.wide as f32 / patch as f32;
    let corner = frame(s.least());
    let (mut at, mut up, mut cover, mut inside) = (vec![], vec![], vec![], vec![]);
    for j in 0..=steps {
        for i in 0..=steps {
            let (i, j) = (which.0 * steps + i, which.1 * steps + j);
            let half = s.wide as f32 * 0.5;
            let taken = own.half > 0.0 && own.inside(i as f32 * step - half, half - j as f32 * step) > -0.01;
            let mut c = if taken { [1.0, 0.0, 0.0, 1.0] } else { points.cover(i, j) };
            let (x, z) = (i as f32 * step, s.wide as f32 - j as f32 * step);
            // Needles choke the turf. Hard ground, not sand, or marram would come up.
            let here = s.least().as_vec2() + Vec2::new(x, z);
            // Nothing hangs over the well's water, or comes up through the flags round it.
            let bare = if own.walled(here) { c[1] } else { floors.bare(here) * c[1] };
            (c[1], c[2]) = (c[1] - bare, c[2] + bare);
            // Nor does it grow where the tide comes every day, though the paint runs on into the water.
            let drowned = c[1] * (1.0 - ((points.height(i, j) - own.sea - 0.22) / 0.3).clamp(0.0, 1.0));
            (c[1], c[2]) = (c[1] - drowned, c[2] + drowned);
            at.push([corner.x + x, points.height(i, j), corner.y + z]);
            up.push(points.up(i, j).to_array());
            // Metres inside the turf, as near as the paint tells.
            inside.push([(c[1] - 0.5) * 2.0, 0.0]);
            cover.push(c);
        }
    }
    if cover.iter().all(|c| c[1] < 0.1) {
        return None;
    }
    let side = steps as u32 + 1;
    // Along the same diagonal as `ground`, or that comes through what lies flat on it.
    let faces = (0..steps as u32).flat_map(|j| (0..steps as u32).map(move |i| (i, j))).flat_map(|(i, j)| {
        let [a, b, c, d] = [j * side + i, j * side + i + 1, (j + 1) * side + i + 1, (j + 1) * side + i];
        let h = |v: u32| at[v as usize][1];
        if (h(a) - h(c)).abs() > (h(b) - h(d)).abs() { [a, b, d, b, c, d] } else { [a, b, c, a, c, d] }
    });
    let faces: Vec<u32> = faces.collect();
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD)
            .with_inserted_indices(Indices::U32(faces))
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, cover)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, inside),
    )
}

fn solid(points: &Points, steps: usize, wide: f32, own: Own) -> Collider {
    // By x, then by z.
    let step = wide / steps as f32;
    let place = |k: usize| k as f32 * step - wide * 0.5;
    let heights = (0..=steps).map(|i| (0..=steps).map(|k| points.height(i, steps - k) - own.dip(place(i), place(k), step)).collect()).collect();
    let whole = Collider::heightfield(heights, Vec3::new(wide, 1.0, wide));
    let middle = |k: usize| place(k) + step * 0.5;
    let open: Vec<(usize, usize)> = (0..steps).flat_map(|i| (0..steps).map(move |k| (i, k))).filter(|&(i, k)| own.open(middle(i), middle(k), step)).collect();
    if open.is_empty() {
        return whole;
    }
    let mut field = whole.shape_scaled().as_heightfield().expect("a field of heights").clone();
    for (i, k) in open {
        field.set_cell_status(k, i, HeightFieldCellStatus::CELL_REMOVED);
    }
    SharedShape::new(field).into()
}

/// Ground in tiles, a field of heights. Rays go through it quickly, but asking how near
/// something is to it goes over every triangle it has: ask by a ray straight down.
#[derive(Component)]
pub struct Heights;

/// The solid sheet of such a piece of ground. It hangs from the one with the `Heights`, and it is the one a ray or a shape meets: whoever
/// compares what was hit with the `Heights` never finds the ground (1 January 2027, the rings on the water).
#[derive(Component)]
pub struct Sheet;

/// A piece of solid ground, as it is laid round the player.
pub(super) fn laid(middle: Vec3, solid: Collider) -> impl Bundle {
    (Heights, Name::new("Ground"), Transform::from_translation(middle), Visibility::default(), children![(Sheet, RigidBody::Static, solid, Transform::default())])
}

/// Every so many metres along the end of the land, land's sea and open sea have a point in common: `EVERY` in ocean.wesl.
const SHARED: i32 = 8;

/// Deep sea on all sides of the land, as far as can be seen from its edge.
fn open_sea(size: i32, level: f32) -> Mesh {
    const CELL: i32 = 128;
    let half = size / 2;
    let out = (VIEW as i32 / CELL + 1) * CELL + half;
    let many = out * 2 / CELL;
    let place = |i: i32| i * CELL - out;
    let (mut at, mut faces) = (vec![], Vec::<u16>::new());
    for j in 0..=many {
        for i in 0..=many {
            at.push([place(i) as f32, level, -place(j) as f32]);
        }
    }
    for j in 0..many {
        for i in 0..many {
            // The land has its own.
            if [i, j].iter().all(|&k| (-half..half).contains(&place(k))) {
                continue;
            }
            let p = |i: i32, j: i32| (j * (many + 1) + i) as u16;
            let round = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            // Where the land begins on the other side of one edge, that one has points in between.
            let ends = |(i, j): (i32, i32)| (place(i), place(j));
            let shared = (0..4).find(|&k| {
                let (a, b) = (ends(round[k]), ends(round[(k + 1) % 4]));
                (a.0 == b.0 && a.0.abs() == half && a.1.abs().max(b.1.abs()) <= half) || (a.1 == b.1 && a.1.abs() == half && a.0.abs().max(b.0.abs()) <= half)
            });
            let corner = |k: usize| p(round[k % 4].0, round[k % 4].1);
            let Some(k) = shared else {
                faces.extend([0, 1, 2, 0, 2, 3].map(corner));
                continue;
            };
            // A fan from the corner before that edge.
            let (from, to) = (ends(round[k]), ends(round[(k + 1) % 4]));
            let (tip, mut last) = (corner(k + 3), corner(k));
            for n in 1..CELL / SHARED {
                let on = |a: i32, b: i32| (a + (b - a) / (CELL / SHARED) * n) as f32;
                at.push([on(from.0, to.0), level, -on(from.1, to.1)]);
                let next = (at.len() - 1) as u16;
                faces.extend([tip, last, next]);
                last = next;
            }
            faces.extend([tip, last, corner(k + 1), tip, corner(k + 1), corner(k + 2)]);
        }
    }
    let all = at.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; all])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32, 1.0, 0.0, 1.0]; all])
        .with_inserted_indices(Indices::U16(faces))
}

/// The sea over a patch, where there is any. It knows what `sea_mesh` in
/// blender/make_land.py tells it: how deep it is, and how far the shore. And which points lie on an edge: `along_the_edge` in
/// ocean.wesl. `ends`: at which of its sides the land ends, least and most x, least and most of the other.
fn water(points: &Points, steps: usize, wide: f32, level: f32, own: Own, ends: [bool; 4]) -> Option<Mesh> {
    let side = steps + 1;
    let step = wide / steps as f32;
    let (mut at, mut known, mut wet) = (Vec::with_capacity(side * side), Vec::with_capacity(side * side), vec![false; side * side]);
    for j in 0..side {
        for i in 0..side {
            let deep = level - points.height(i, j);
            let up = points.up(i, j);
            let shore = (deep / (up.xz().length() / up.y.max(0.05)).max(0.06)).clamp(-20.0, 40.0);
            wet[j * side + i] = deep > -1.4;
            at.push([i as f32 * step - wide * 0.5, level, wide * 0.5 - j as f32 * step]);
            // Rows go the other way than z: the first has the most of it.
            let sides = [i == 0, i == steps, j == steps, j == 0];
            let last = (0..4).find(|&k| sides[k] && ends[k]);
            let edge = last.or((0..4).find(|&k| sides[k])).map_or(0.0, |k| if k < 2 { 1.0 } else { 0.5 });
            known.push([((deep + 1.0) / 9.0).clamp(0.0, 1.0), (shore / 40.0 + 0.25).clamp(0.0, 1.0), edge, if last.is_some() { 0.0 } else { 1.0 }]);
        }
    }
    let mut faces: Vec<u16> = vec![];
    for j in 0..steps {
        for i in 0..steps {
            let [a, b, c, d] = [j * side + i, j * side + i + 1, (j + 1) * side + i + 1, (j + 1) * side + i];
            let taken = own.half > 0.0 && [a, b, c, d].iter().all(|&v| own.inside(at[v][0], at[v][2]) > -0.01);
            if !taken && (wet[a] || wet[b] || wet[c] || wet[d]) {
                faces.extend([a, b, c, a, c, d].map(|v| v as u16));
            }
        }
    }
    if faces.is_empty() {
        return None;
    }
    let up = vec![[0.0, 1.0, 0.0]; at.len()];
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, known)
            .with_inserted_indices(Indices::U16(faces)),
    )
}

/// How much of the sky the trees leave to each point of a patch.
fn shadow(points: &Points, patch: usize, s: Square, shades: &Shades) -> Option<Vec<f32>> {
    sky_left(&shades.rules, s.least(), s.wide, patch, |p| {
        let mut spot = points.spot(p, s.wide as f32, patch);
        let place = s.least().as_vec2() + p;
        // No tree stands there: the same as in `grove.rs`.
        if kept_free(&shades.places, &shades.ways, place) || shades.own_ground.is_some_and(|half| place.abs().max_element() < half + 1.0) {
            spot.high = f32::MIN;
        }
        spot
    })
}

/// The ground of a square, darker under its trees.
fn shaded(points: &Points, patch: usize, s: Square, own: Own, shades: Option<&Shades>) -> Option<Mesh> {
    let mut mesh = ground(points, patch, s.wide as f32, own)?;
    shade(&mut mesh, shades.and_then(|shades| shadow(points, patch, s, shades)), patch);
    Some(mesh)
}

/// The shade under the trees, into the openness that the ground carries. The skirt has it from its rim.
fn shade(mesh: &mut Mesh, left: Option<Vec<f32>>, steps: usize) {
    let Some(left) = left else { return };
    let Some(VertexAttributeValues::Float32x4(cover)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) else { return };
    let side = steps + 1;
    let rims = (0..side).chain((0..side).map(|j| j * side + steps)).chain((0..side).rev().map(|i| steps * side + i)).chain((0..side).rev().map(|j| j * side));
    for (c, k) in cover.iter_mut().zip((0..side * side).chain(rims)) {
        c[3] *= left[k];
    }
}

/// A patch of ground round its own middle, with a skirt that hides the crack
/// where it meets one with fewer points.
/// None where the scene has all of it.
fn ground(points: &Points, steps: usize, wide: f32, own: Own) -> Option<Mesh> {
    let side = steps + 1;
    let step = wide / steps as f32;
    let many = side * side + 4 * side;
    let (mut at, mut up, mut cover) = (Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many));
    for j in 0..side {
        for i in 0..side {
            let (x, z) = (i as f32 * step - wide * 0.5, wide * 0.5 - j as f32 * step);
            at.push([x, points.height(i, j) - own.dip(x, z, step), z]);
            up.push(points.up(i, j).to_array());
            cover.push(points.cover(i, j));
        }
    }
    let mut faces: Vec<u32> = Vec::with_capacity(steps * (steps + 4) * 6);
    let p = |i: usize, j: usize| (j * side + i) as u32;
    for j in 0..steps {
        for i in 0..steps {
            let [a, b, c, d] = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            if [a, b, c, d].iter().all(|&v| own.dip(at[v as usize][0], at[v as usize][2], step) > 0.0) {
                continue;
            }
            if own.open((i as f32 + 0.5) * step - wide * 0.5, wide * 0.5 - (j as f32 + 0.5) * step, step) {
                continue;
            }
            // Along the flatter diagonal, as in blender/make_land.py: ridges stay crisp.
            let h = |v: u32| at[v as usize][1];
            if (h(a) - h(c)).abs() > (h(b) - h(d)).abs() {
                faces.extend([a, b, d, b, c, d]);
            } else {
                faces.extend([a, b, c, a, c, d]);
            }
        }
    }
    if faces.is_empty() {
        return None;
    }
    // With points 2 m apart it reached 3.3 m down, through the ceiling of the tent's hall, and hung in the room while one came in on a slow machine.
    let deep = |x: f32, z: f32| if own.over_hall(x, z, step) { 0.4 } else { 0.3 + step * 1.5 };
    let rims: [Vec<u32>; 4] = [
        (0..side).map(|i| p(i, 0)).collect(),
        (0..side).map(|j| p(steps, j)).collect(),
        (0..side).rev().map(|i| p(i, steps)).collect(),
        (0..side).rev().map(|j| p(0, j)).collect(),
    ];
    for rim in rims {
        let first = at.len() as u32;
        for &v in &rim {
            let [x, y, z] = at[v as usize];
            at.push([x, y - deep(x, z), z]);
            up.push(up[v as usize]);
            cover.push(cover[v as usize]);
        }
        for k in 0..steps {
            let (a, b, low) = (rim[k], rim[k + 1], first + k as u32);
            // Over the well's shaft it would hang in the open like a curtain.
            let ([ax, _, az], [bx, _, bz], most) = (at[a as usize], at[b as usize], (wide - step) * 0.5);
            if step <= HOLE_STEP && own.sunk(((ax + bx) * 0.5).clamp(-most, most), ((az + bz) * 0.5).clamp(-most, most)) {
                continue;
            }
            faces.extend([a, low, b, b, low, low + 1]);
        }
    }
    let faces = Indices::U16(faces.into_iter().map(|v| v as u16).collect());
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, cover)
        .with_inserted_indices(faces);
    Some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::origin::AGAIN;

    const STEPS: usize = 4;

    /// Ground that is different everywhere, so nothing can be the wrong way round.
    fn file() -> Vec<u8> {
        let side = STEPS + 1;
        let mut raw = vec![0; side * side * POINT];
        for j in 0..side {
            for i in 0..side {
                let high = (i * 1000 + j * 7000) as u16;
                raw[(j * side + i) * 2..][..2].copy_from_slice(&high.to_le_bytes());
            }
        }
        raw
    }

    fn points(raw: &[u8]) -> Points<'_> {
        Points { raw, row: STEPS + 1, all: (STEPS + 1) * (STEPS + 1), from: (0, 0), every: 1, low: 0.0, span: 65.535 }
    }

    /// Land's low edge is not to hang into the tent's hall, however coarse it is (Maud's blue wedge, 2 January).
    #[test]
    fn the_edge_over_the_hall_hangs_less_deep() {
        let raw = file();
        let lowest = |hall: Option<Vec2>| {
            let mesh = ground(&points(&raw), STEPS, 32.0, Own { hall, ..default() }).unwrap();
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let side = STEPS + 1;
            (at[0][1] - at[side * side][1], at[side * side - 1][1] - at[side * side + 2 * side][1])
        };
        let (far, other) = lowest(None);
        assert!(far > 12.0 && other > 12.0, "{far} {other}");
        // Its middle under the first corner, 32 m from the last.
        let (over, beside) = lowest(Some(Vec2::new(-16.0, 16.0)));
        assert!((over - 0.4).abs() < 0.01 && beside > 12.0, "{over} {beside}");
    }

    #[test]
    fn only_things_on_land_in_tiles_wait_for_it() {
        let lantern = Vec3::new(-2.95, 1.32, -10.55);
        assert!(on_own_ground(lantern, Some(60.0)) && !on_own_ground(lantern, None));
        assert!(!on_own_ground(Vec3::new(59.5, 4.0, 0.0), Some(60.0)) && !on_own_ground(Vec3::new(0.0, 4.0, 104.0), Some(60.0)));
    }

    /// Not a test but a list, of a land that is there: where its heaths stand.
    /// `MINDTIDE_LAND=<folder of the area> cargo test --features autotest where_the_heaths_stand -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn where_the_heaths_stand() {
        use crate::world::{hawthorn, heath, heather};
        let folder = std::env::var("MINDTIDE_LAND").expect("MINDTIDE_LAND: the folder of an area with tiles");
        let read = |name: &str| std::fs::read(format!("{folder}/{name}")).unwrap_or_else(|e| panic!("{folder}/{name}: {e}"));
        let def: crate::area::AreaDef = serde_json::from_slice(&read("area.json")).unwrap();
        let plan: Plan = serde_json::from_slice(&read("tiles/tiles.json")).unwrap();
        let rule = def.heaths.clone().unwrap_or_default();
        let files = std::cell::RefCell::new(HashMap::<IVec2, Arc<Vec<u8>>>::default());
        // As `find` does it.
        let keep = |s: Square| {
            let (corner, tile) = (s.corner(), s.corner().div_euclid(IVec2::splat(plan.tile)));
            let file = files.borrow_mut().entry(tile).or_insert_with(|| Arc::new(read(&format!("tiles/at_{}_{}.land", tile.x, tile.y)))).clone();
            let from = (corner - tile * plan.tile) * ((plan.points - 1) as i32 / plan.tile);
            let every = s.wide as usize * (plan.points - 1) / plan.tile as usize / plan.patch;
            let part = 0..file.len();
            Some(Kept { file, part, row: plan.points, all: plan.points * plan.points, from: (from.x as usize, from.y as usize), every: every.max(1), low: plan.low, span: plan.high - plan.low })
        };
        let round = plan.size / 2 / rule.apart + 1;
        let (mut heaths, mut trees, mut drifts, mut slowest, mut turf) = (0, 0, 0, 0.0f32, 0);
        for cell in (-round..round).flat_map(|x| (-round..round).map(move |z| IVec2::new(x, z))) {
            let began = bevy::platform::time::Instant::now();
            let ground = heath::ground(&rule, cell, &plan, def.own_ground, keep).unwrap();
            let found = heath::heath(&rule, cell, hawthorn::KINDS, &heather::REACHES, &def.strewn, &ground);
            slowest = slowest.max(began.elapsed().as_secs_f32() * 1000.0);
            turf += (0..36).filter(|k| ground(Vec2::new((k % 6) as f32 + 0.5, (k / 6) as f32 + 0.5) * rule.apart as f32 / 6.0).cover[1] > 0.85).count();
            let Some(h) = found else { continue };
            let at = |p: Vec3| p + Vec3::new((cell.x * rule.apart) as f32, 0.0, (cell.y * rule.apart) as f32);
            trees += h.tree.is_some() as usize;
            heaths += 1;
            drifts += h.drifts.len();
            let t = at(Vec3::new(h.at.x, ground(h.at).high, h.at.y));
            println!("HEATH tree {:?} at {:.1} {:.1} {:.1}; drifts {}", h.tree.map(|t| t.kind), t.x, t.y, t.z, h.drifts.iter().map(|d| { let p = at(d.at); format!("{}: {:.1} {:.1} {:.1}", d.kind, p.x, p.y, p.z) }).collect::<Vec<_>>().join(" | "));
        }
        let coves = turf as f32 / 36.0 * (rule.apart as f32 / 120.0).powi(2);
        println!("HEATHS {heaths}, with {trees} trees and {drifts} drifts on turf for {coves:.1} coves; the slowest cell took {slowest:.1} ms");
        assert!(heaths > 0);
    }

    /// Other threads make the ground: at a run, on wings and after a jump back there is always some everywhere, never much of it
    /// is being made at once, and nothing is left over of what nobody wants any more.
    #[test]
    fn there_is_ground_everywhere_while_new_is_being_made() {
        let read = |name: &str| std::fs::read(format!("assets/areas/twinmoon_cove/{name}")).unwrap();
        let mut def: crate::area::AreaDef = serde_json::from_slice(&read("area.json")).unwrap();
        (def.water_level_y, def.own_ground) = (None, None);
        let layout: crate::area::Layout = serde_json::from_slice(&read("layout.json")).unwrap();
        let spawn = *layout.spawns.values().next().unwrap();
        let area = CurrentArea { id: "land".into(), def, layout, spawn, tune: default(), recipes: default(), lamp_map: default() };

        let plan: Plan = serde_json::from_value(serde_json::json!({ "size": 512, "tile": 32, "patch": STEPS, "points": 33, "low": 0.0, "high": 20.0 })).unwrap();
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default());
        let (mut plans, mut raws) = (Assets::<Plan>::default(), Assets::<Raw>::default());
        let plan = plans.add(plan);
        // The whole, its quarters and so on, down to squares of 64 m.
        let far = raws.add(Raw(Arc::new(file().repeat(1 + 4 + 16 + 64))));
        app.insert_resource(plans).insert_resource(raws).insert_resource(area).insert_resource(Origin(IVec2::ZERO)).insert_resource(SeaPaint(default())).init_resource::<Surf>().init_resource::<Assets<Mesh>>().insert_resource(Switches::with(&["tree_shade"]));
        app.insert_resource(Land { plan, far, tiles: default(), folder: default(), paint: default(), open_sea: true, opens: default(), drawn: default(), making: default(), solid: default(), grass: default(), waiting: default(), thick: Much::Usual, grass_paint: GrassPaint::none(), early: false, looked: None, wanted: vec![], lead: Vec3::ZERO, was: None, touched: vec![], touches: 0, draws: 0, rest: None });
        app.add_systems(Update, draw);

        let want = |x: f32| {
            let (mut open, mut wanted) = (vec![(-1, -1), (0, -1), (-1, 0), (0, 0)].into_iter().map(|(x, y)| Square { wide: 256, x, y }).collect::<Vec<_>>(), vec![]);
            while let Some(s) = open.pop() {
                if s.wide > 64 && s.away(Vec3::new(x, 0.0, 10.0), Origin(IVec2::ZERO)) < s.wide as f32 * 0.4 { open.extend(s.quarters()) } else { wanted.push(s) }
            }
            wanted
        };
        let step = |app: &mut App, x: f32| {
            app.world_mut().resource_mut::<Land>().wanted = want(x);
            app.update();
            let land = app.world().resource::<Land>();
            assert!(land.making.squares.len() <= MADE_AT_ONCE);
            let seen: Vec<Square> = land.drawn.iter().filter(|(_, e)| *app.world().get::<Visibility>(**e).unwrap() != Visibility::Hidden && app.world().get::<Mesh3d>(**e).is_some()).map(|(s, _)| *s).collect();
            (-4..4).flat_map(|x| (-4..4).map(move |y| Square { wide: 64, x, y })).filter(|s| !seen.iter().any(|o| o.overlaps(*s))).count()
        };
        let rest = |app: &mut App, x: f32| {
            for _ in 0..2000 {
                let bare = step(app, x);
                let land = app.world().resource::<Land>();
                if land.drawn.len() == land.wanted.len() && land.wanted.iter().all(|s| land.drawn.contains_key(s)) {
                    assert_eq!(bare, 0);
                    assert!(land.making.squares.is_empty());
                    let many = land.drawn.len();
                    assert_eq!(app.world_mut().query::<&Name>().iter(app.world()).filter(|n| n.as_str() == "Tile").count(), many, "what is not wanted is gone");
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            panic!("the ground never came");
        };
        rest(&mut app, -250.0);
        let far_ones = app.world().resource::<Land>().draws;
        // Metres in one picture: at a run, on wings, and faster than the ground can come.
        for go in [0.15, 1.0, 12.0] {
            let mut x = -250.0;
            while x < 250.0 {
                assert_eq!(step(&mut app, x), 0, "{go} m a picture, at {x}");
                x += go;
            }
            // Back before any of it has come, then forth again.
            for x in [-250.0, 250.0, 0.0, -250.0, -120.0, -250.0] {
                assert_eq!(step(&mut app, x), 0, "after a jump to {x}");
            }
            rest(&mut app, -250.0);
        }
        assert!(app.world().resource::<Land>().draws > far_ones + 10, "nothing was made on the way: this proves nothing");
    }

    #[test]
    fn the_grass_wakes_for_whatever_changes_it() {
        let rest = Rest { at: Vec3::Y * 9.0, ahead: Vec3::Y * 9.0, further: Further(1.0), thick: Much::Usual, origin: Origin(IVec2::ZERO), touches: 0, draws: 5 };
        let near = Vec3::new(0.4, 0.3, 0.4);
        assert!(rest.holds(&rest) && rest.holds(&Rest { at: rest.at + near, ahead: rest.ahead + near, ..rest }));
        for other in [
            Rest { at: rest.at + Vec3::X * 1.1, ..rest },
            Rest { ahead: rest.ahead + Vec3::X * 1.1, ..rest },
            Rest { further: Further(2.0), ..rest },
            Rest { origin: Origin(IVec2::new(0, 1)), ..rest },
            Rest { touches: 1, ..rest },
            Rest { draws: 6, ..rest },
        ] {
            assert!(!rest.holds(&other), "{other:?}");
        }
    }

    #[test]
    fn a_path_does_not_come_and_go_far_off() {
        // One point wide, slanting, over grass.
        let side = 65;
        let mut raw = vec![0; side * side * POINT];
        for j in 0..side {
            for i in 0..side {
                raw[side * side * 6 + (j * side + i) * 4 + 1] = if (i as i32 - 20 - j as i32 / 3).abs() <= 1 { 0 } else { 255 };
            }
        }
        let p = Points { raw: &raw, row: side, all: side * side, from: (0, 0), every: 4, low: 0.0, span: 1.0 };
        for j in 1..16 {
            let most = (0..17).map(|i| 1.0 - p.cover(i, j)[1]).fold(0.0, f32::max);
            assert!(most > 0.45, "row {j}: {most}");
        }
    }

    #[test]
    fn you_stand_on_what_you_see() {
        let raw = file();
        let shape = solid(&points(&raw), STEPS, 8.0, Own::default());
        let mesh = ground(&points(&raw), STEPS, 8.0, Own::default()).unwrap();
        for p in mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().take(25) {
            let from = Vec3::new(p[0] * 0.99, 100.0, p[2] * 0.99);
            let (far, _) = shape.cast_ray(Vec3::ZERO, Quat::IDENTITY, from, Vec3::NEG_Y, 200.0, true).expect("ground");
            assert!((100.0 - far - p[1]).abs() < 0.3, "{p:?} but solid at {}", 100.0 - far);
        }
    }

    #[test]
    fn a_meadow_hands_over_what_is_seen_from_furthest_first_and_waits_with_the_rest() {
        use bevy::camera::visibility::VisibilityRange;
        let piece = |to: f32| ((Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD), Handle::default(), Vec3::ZERO, VisibilityRange::abrupt(0.0, to), None), None);
        let mut meadow = Meadow { left: Some(in_line([15.0, 62.0, 37.0].map(piece).into_iter())), ..default() };
        let slow = Further(1.0);
        assert!(!meadow.enough(70.0, slow) && meadow.waits(), "blades are seen from 62 m");
        meadow.left.as_mut().unwrap().pop();
        assert!(meadow.enough(70.0, slow) && !meadow.enough(45.0, slow), "short turf comes at 37 m");
        assert!(!meadow.enough(70.0, Further(2.5)), "and sooner on a fast machine");
        meadow.left.as_mut().unwrap().clear();
        assert!(meadow.enough(0.0, slow) && !meadow.waits());
        assert!(!Meadow::default().enough(500.0, slow), "nothing has grown yet");
    }

    #[test]
    fn a_meadow_grown_anew_keeps_the_old_one_until_then() {
        let mut meadow = Meadow { left: Some(vec![]), parts: vec![Entity::PLACEHOLDER], beds_done: 64, done: true, ..default() };
        meadow.anew();
        assert_eq!((meadow.old.len(), meadow.parts.len(), meadow.beds_done), (1, 0, 0));
        assert!(!meadow.enough(0.0, Further(1.0)), "it has to grow first");
    }

    #[test]
    fn a_square_stays_put_when_the_middle_moves() {
        let s = Square { wide: 32, x: 40, y: -7 };
        let moved = Origin(IVec2::new(1024, 512));
        assert_eq!(s.middle(Origin::default()), Vec3::new(1296.0, 0.0, 208.0));
        assert_eq!(s.middle(Origin::default()) - Vec3::new(1024.0, 0.0, 512.0), s.middle(moved));
        // Found again from where it is now, and its plants get the same numbers.
        assert_eq!(Square::holding(s.middle(moved), 32, moved), s);
        assert_eq!(frame(s.least()), frame(s.least() + IVec2::new(AGAIN, -3 * AGAIN)));
    }

    #[test]
    fn faces_look_up() {
        let raw = file();
        let mesh = ground(&points(&raw), STEPS, 8.0, Own::default()).unwrap();
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
        let faces: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for f in faces.chunks(3).take(STEPS * STEPS * 2) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[f[k]]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
    }

    #[test]
    fn the_land_leaves_room_for_ground_of_the_scene() {
        let raw = file();
        // The place ends in the middle of the square, going along x.
        let own = Own { half: 60.0, from: Vec2::new(60.0, 0.0), holes: [None; 2], shaft: None, cinema: false, sea: 0.0, hall: None };
        let mesh = ground(&points(&raw), STEPS, 8.0, own).unwrap();
        let shape = solid(&points(&raw), STEPS, 8.0, own);
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
        let whole = points(&raw);
        for j in 0..=STEPS {
            for i in 0..=STEPS {
                let low = whole.height(i, j) - at[j * (STEPS + 1) + i][1];
                assert_eq!(low > 0.5, i < 2, "point {i} {j} is {low} lower");
            }
        }
        // Nothing is drawn further in than the one strip that dips under the edge.
        let faces: Vec<usize> = mesh.indices().unwrap().iter().collect();
        assert!(faces.chunks(3).take(STEPS * STEPS * 2).all(|f| f.iter().any(|&v| at[v][0] >= 0.0) || f.iter().any(|&v| v >= 25)));
        let (far, _) = shape.cast_ray(Vec3::ZERO, Quat::IDENTITY, Vec3::new(-3.9, 100.0, 0.0), Vec3::NEG_Y, 200.0, true).expect("ground");
        assert!(100.0 - far < whole.height(0, 2) - 0.5);
        let inside = Own { half: 60.0, from: Vec2::ZERO, holes: [None; 2], shaft: None, cinema: false, sea: 0.0, hall: None };
        assert!(ground(&points(&raw), STEPS, 8.0, inside).is_none());
    }

    #[test]
    fn the_way_into_the_cave_is_open() {
        let raw = file();
        // Squares of two metres; the hole is one of them, not in the middle.
        let own = Own { half: 0.0, from: Vec2::new(100.0, 50.0), holes: [None, Some([102.0, 48.0, 104.0, 50.0])], shaft: None, cinema: false, sea: 0.0, hall: None };
        let whole = |k: usize| k as f32 * 2.0 - 3.0;
        // As on the finest grid: the ground is asked for in pieces of a metre at most.
        assert!(!own.open(3.0, -1.0, 2.0) && own.open(3.0, -1.0, 1.0));
        let round = Own { from: Vec2::new(100.0, 50.0), shaft: Some(Vec3::new(101.0, 50.0, 1.5)), ..default() };
        assert!(round.open(2.4, 0.0, 0.5) && !round.open(2.6, 0.0, 0.5) && !round.open(1.0, 0.0, 2.0));
        assert!(round.walled(Vec2::new(103.0, 50.0)) && !round.walled(Vec2::new(104.0, 50.0)));
        // A shaft in the middle of one side: no flap of land hangs there.
        let beside = Own { from: Vec2::new(100.0, 50.0), shaft: Some(Vec3::new(102.0, 50.0, 1.2)), ..default() };
        let count = |own: Own| ground(&points(&raw), STEPS, 4.0, own).unwrap().indices().unwrap().len();
        // Two squares of land and two pieces of its edge.
        assert_eq!(count(Own { from: beside.from, ..default() }) - count(beside), 4 * 6);
        let small = Own { from: Vec2::new(100.0, 50.0), holes: [Some([101.0, 49.0, 102.0, 50.0]), None], ..default() };
        let shape = solid(&points(&raw), STEPS, 4.0, small);
        let drawn = ground(&points(&raw), STEPS, 4.0, small).unwrap().indices().unwrap().len();
        assert_eq!(ground(&points(&raw), STEPS, 4.0, Own::default()).unwrap().indices().unwrap().len() - drawn, 6);
        for i in 0..STEPS {
            for k in 0..STEPS {
                let (x, z) = (whole(i) * 0.5, whole(k) * 0.5);
                let hit = shape.cast_ray(Vec3::ZERO, Quat::IDENTITY, Vec3::new(x + 0.1, 100.0, z + 0.05), Vec3::NEG_Y, 200.0, true);
                assert_eq!(hit.is_none(), (i, k) == (3, 1), "square {i} {k}");
            }
        }
    }

    #[test]
    fn squares_know_their_place() {
        let s = Square::holding(Vec3::new(33.0, 0.0, -65.0), 32, Origin::default());
        assert_eq!((s.x, s.y), (1, 2));
        assert_eq!(s.away(Vec3::new(33.0, 5.0, -65.0), Origin::default()), 0.0);
        assert!(Square { wide: 64, x: 0, y: 1 }.overlaps(s) && !Square { wide: 64, x: 1, y: 1 }.overlaps(s));
        assert!(s.quarters().iter().all(|q| q.overlaps(s)));
    }

    /// Note 140: which way z runs was wrong once, and on two of the four sides one still saw through.
    #[test]
    fn the_sea_knows_at_which_side_the_land_ends() {
        let raw = file();
        for (side, out) in [Vec2::NEG_X, Vec2::X, Vec2::NEG_Y, Vec2::Y].into_iter().enumerate() {
            // `Plan::ends`: least and most x, least and most z.
            let mesh = water(&points(&raw), STEPS, 32.0, 100.0, Own::default(), [0, 1, 2, 3].map(|k| k == side)).unwrap();
            let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let Some(VertexAttributeValues::Float32x4(known)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!("no colours") };
            for (p, c) in at.iter().zip(known) {
                let there = Vec2::new(p[0], p[2]).dot(out) == 16.0;
                assert_eq!(c[3] == 0.0, there, "side {side}, {p:?}");
                assert!(!there || c[2] == if side < 2 { 1.0 } else { 0.5 }, "side {side}, {p:?}: {c:?}");
            }
        }
    }

    #[test]
    fn the_open_sea_begins_where_the_land_ends() {
        let mesh = open_sea(1024, 0.0);
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let Some(Indices::U16(faces)) = mesh.indices() else { panic!("no faces") };
        let mut covered = 0.0;
        for f in faces.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[f[k] as usize]));
            let up = (b - a).cross(c - a);
            assert!(up.y > 0.0, "it is seen from above");
            covered += up.y * 0.5;
            let middle = (a + b + c) / 3.0;
            assert!(middle.x.abs().max(middle.z.abs()) > 512.0);
        }
        let out = at.iter().map(|p| p[0]).fold(0.0, f32::max);
        assert!(out >= 512.0 + VIEW);
        assert_eq!(covered, (2.0 * out).powi(2) - 1024.0 * 1024.0);
        // Along the end of the land no face goes further than from one shared place to the next (note 140).
        let on = |p: &Vec3| p.x.abs().max(p.z.abs()) == 512.0;
        for f in faces.chunks(3) {
            let f = [0, 1, 2].map(|k| Vec3::from(at[f[k] as usize]));
            for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                let side = (a.x == b.x && a.x.abs() == 512.0) || (a.z == b.z && a.z.abs() == 512.0);
                assert!(!(side && on(&a) && on(&b)) || a.distance(b) == SHARED as f32, "{a} to {b}");
            }
        }
    }
}
