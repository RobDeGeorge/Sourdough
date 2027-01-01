//! The ground brush (docs/building.md): raise, lower, smooth and flatten the land in tiles by hand.
//!
//! What is kept of a stroke is not the way of the hand but what came of it: by how many millimetres the land is higher or
//! lower than it was baked, every half metre. Such sums come out the same in any order and on every tile, and taking one
//! back leaves nothing behind. They lie in the same list on kora as the things that were placed (`_ground_` and a number:
//! `src/ui/desktop/build.rs`), so undo, save and what is kept beside the game are the same too.
//!
//! The sum goes into the tile in memory, where all else reads it. Whatever stands on the land goes along by `Moved`.

use std::sync::Arc;

use base64::Engine;
use bevy::camera::visibility::VisibilityRange;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::platform::time::Instant;
use serde::Serialize;
use serde_json::{Value, json};

use super::*;
use crate::messages::ToGame;
use crate::world::boat::Boat;
use crate::world::ship::Ship;

/// Metres a second in the middle of the brush.
const RATE: f32 = 1.5;
/// The steepest it makes, as metres up to a metre along: 43 degrees. Past 44 no herbs grow (`grass.rs`) and turf looks
/// painted on; past 48 nobody walks. For more height, a wider brush.
const STEEPEST: f32 = 0.94;
/// It digs no deeper than this over the sea, and piles no higher than that.
const LOWEST: f32 = 0.6;
const HIGHEST: f32 = 60.0;
/// So far round what is built it does nothing, and over so many metres more it comes to its full strength.
const OFF: f32 = 2.0;
const OFF_WATER: f32 = 6.0;
const FADES: f32 = 3.0;
const RING: usize = 64;
/// Points to a metre of the land, and the most to a side of one stroke: a longer one goes on as the next. As in build.py.
const PER: i32 = 2;
const SIDE: i32 = 160;
/// Names in the list that are strokes.
pub const GROUND: &str = "_ground_";
/// Open ground on the land's plan (`places`), where one may dig. On all the others something stands.
const OPEN: [&str; 7] = ["green", "clearing", "strand", "eastfield", "outlook", "seaview", "hilltop"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Raise,
    Lower,
    Smooth,
    Flatten,
}

/// What the hand does: `placing.rs`. And what comes of it, for the panel.
#[derive(Resource)]
pub struct Brush {
    pub on: bool,
    /// Where one points, in the world as it is now.
    pub at: Option<Vec3>,
    /// From where one looks, and which way.
    pub look: Option<(Vec3, Vec3)>,
    pub wide: f32,
    pub kind: Kind,
    pub held: bool,
    /// Why it does nothing here.
    pub why: Option<&'static str>,
    pub strokes: usize,
}

impl Default for Brush {
    fn default() -> Self {
        Self { on: false, at: None, look: None, wide: 8.0, kind: Kind::Raise, held: false, why: None, strokes: 0 }
    }
}

/// The land was made higher or lower here: whoever keeps a height goes along. Points as in a stroke.
#[derive(Message, Clone)]
pub struct Moved {
    least: IVec2,
    size: IVec2,
    /// Metres, and how high it is there now.
    by: Vec<f32>,
    now: Vec<f32>,
    /// By this hand, a little each picture; else all at once, by the list from kora.
    pub hand: bool,
}

impl Moved {
    /// How much higher the land became at a place in it (x and z), and how high it is.
    pub fn at(&self, land: Vec2) -> Option<(f32, f32)> {
        let p = Vec2::new(land.x, -land.y) * PER as f32 - self.least.as_vec2();
        let most = (self.size - 1).as_vec2();
        if p.min_element() < 0.0 || p.x > most.x || p.y > most.y {
            return None;
        }
        let first = p.min(most - 1.0).max(Vec2::ZERO).floor();
        let (i, t) = (first.as_ivec2(), p - first);
        let read = |v: &[f32]| {
            let one = |x: i32, y: i32| v[((i.y + y).min(self.size.y - 1) * self.size.x + (i.x + x).min(self.size.x - 1)) as usize];
            one(0, 0).lerp(one(1, 0), t.x).lerp(one(0, 1).lerp(one(1, 1), t.x), t.y)
        };
        let by = read(&self.by);
        (by != 0.0).then(|| (by, read(&self.now)))
    }
}

/// A stroke is done: `things.rs` adds what stood there, and sends both on their way.
#[derive(Message, Clone)]
pub struct Stroke(pub String, pub Value);

/// Numbers for the points of the land, in squares, as far as anybody was there.
struct Field<T>(HashMap<IVec2, Box<[T]>>);

impl<T> Default for Field<T> {
    fn default() -> Self {
        Self(default())
    }
}

const PIECE: i32 = 64;

impl<T: Copy + Default + std::ops::AddAssign> Field<T> {
    fn at(&self, p: IVec2) -> T {
        let k = p.rem_euclid(IVec2::splat(PIECE));
        self.0.get(&p.div_euclid(IVec2::splat(PIECE))).map_or(T::default(), |f| f[(k.y * PIECE + k.x) as usize])
    }

    fn add(&mut self, p: IVec2, by: T) {
        let k = p.rem_euclid(IVec2::splat(PIECE));
        self.0.entry(p.div_euclid(IVec2::splat(PIECE))).or_insert_with(|| vec![T::default(); (PIECE * PIECE) as usize].into())[(k.y * PIECE + k.x) as usize] += by;
    }

    fn touches(&self, least: IVec2, most: IVec2) -> bool {
        let of = |p: IVec2| p.div_euclid(IVec2::splat(PIECE));
        let (from, to) = (of(least), of(most));
        (from.x..=to.x).any(|x| (from.y..=to.y).any(|y| self.0.contains_key(&IVec2::new(x, y))))
    }
}

/// Millimetres up, by points of the land in Blender's directions.
#[derive(Clone, Debug, PartialEq)]
struct Patch {
    least: IVec2,
    size: IVec2,
    by: Vec<i16>,
}

impl Patch {
    fn points(&self) -> impl Iterator<Item = (IVec2, i32)> + '_ {
        self.by.iter().enumerate().map(|(k, by)| (self.least + IVec2::new(k as i32 % self.size.x, k as i32 / self.size.x), *by as i32))
    }

    fn read(words: &Value) -> Option<Self> {
        let two = |key: &str, least: i64, most: i64| {
            let v = words[key].as_array().filter(|v| v.len() == 2)?;
            let one = |k: usize| v[k].as_i64().filter(|n| (least..=most).contains(n)).map(|n| n as i32);
            Some(IVec2::new(one(0)?, one(1)?))
        };
        let (least, size) = (two("least", -6000, 6000)?, two("size", 1, SIDE as i64)?);
        let packed = base64::engine::general_purpose::STANDARD.decode(words["by"].as_str()?).ok()?;
        let mut raw = vec![];
        let long = (size.x * size.y * 2) as u64;
        std::io::Read::read_to_end(&mut std::io::Read::take(flate2::read::ZlibDecoder::new(&packed[..]), long + 1), &mut raw).ok()?;
        (raw.len() as u64 == long).then(|| Self { least, size, by: raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect() })
    }

    fn write(&self, kind: Kind, at: Vec2, wide: f32) -> Value {
        let raw: Vec<u8> = self.by.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut packer = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        let packed = std::io::Write::write_all(&mut packer, &raw).and_then(|()| packer.finish()).unwrap_or_default();
        let round = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
        json!({ "brush": kind, "at": [round(at.x), round(at.y)], "wide": round(wide), "least": [self.least.x, self.least.y], "size": [self.size.x, self.size.y], "by": base64::engine::general_purpose::STANDARD.encode(packed) })
    }
}

/// A tile as it was baked, and the file it came in.
struct Layer {
    base: Arc<Vec<u8>>,
    file: AssetId<Raw>,
}

/// The stroke in the hand.
struct Live {
    kind: Kind,
    at: Vec2,
    wide: f32,
    least: IVec2,
    most: IVec2,
    /// Where the hand was last.
    last: Vec2,
    /// What flatten makes of it.
    to: f32,
}

/// The strokes of every area, as they came; none for one nobody has built in.
#[derive(Resource, Default)]
pub struct Strokes(HashMap<String, HashMap<String, Value>>);

#[derive(Resource)]
pub struct Layers {
    tiles: HashMap<IVec2, Layer>,
    /// The same for the land far off, and from where to where it does not know yet what was done.
    far: Option<Layer>,
    far_due: Option<(IVec2, IVec2)>,
    /// All strokes that count, by name; and what they come to, in millimetres.
    strokes: HashMap<String, (Value, Patch)>,
    sum: Field<i32>,
    /// What the hand has done since, in metres.
    now: Field<f32>,
    live: Option<Live>,
    /// Made here and not yet seen in the list: what comes without them is older.
    fresh: HashMap<String, Instant>,
    stale: bool,
    count: u32,
    locks: Option<Vec<Lock>>,
    /// The shade under trees of the patches one is at, worked out once.
    left: HashMap<Square, Option<Vec<f32>>>,
    held: HashSet<Square>,
    /// The smallest squares that it reached.
    under: HashSet<Square>,
    /// Shades that must be worked out anew, one in a picture.
    late: Vec<Square>,
    old_grass: Vec<(Square, Meadow)>,
    told: Told,
}

impl Default for Layers {
    fn default() -> Self {
        let (tiles, strokes, sum, now, left, held, under) = default();
        Self { tiles, far: None, far_due: None, strokes, sum, now, live: None, fresh: default(), stale: true, count: 0, locks: None, left, held, under, late: vec![], old_grass: vec![], told: default() }
    }
}

/// How it went, for the log.
#[derive(Default)]
struct Told {
    /// The last pictures before it.
    before: std::collections::VecDeque<f32>,
    holding: Vec<f32>,
    after: Vec<f32>,
    work: Vec<f32>,
    let_go: Option<Instant>,
}

/// Ground that is not to be moved: round a place (x and z), and why.
#[derive(Clone, Copy)]
struct Lock {
    at: Vec2,
    round: f32,
    why: &'static str,
}

const BUILT: &str = "Something stands here that cannot move";
const WATER: &str = "Too near the water";
const COVE: &str = "Not in the cove: its ground is made in one piece";
const CAVE: &str = "The cave is under here";
const WOOD: &str = "Not in this old wood";
const SHIP: &str = "The ship stands here";
const BOAT: &str = "A boat lies here";
const SEA: &str = "Too near the sea";
const HIGH: &str = "It gets no higher than this";
const STEEP: &str = "As steep as it gets: a wider brush goes on";
const COMING: &str = "The land here is still coming";
const EDGE: &str = "Here the map ends";

/// The rowing boat that `blender/set_in.py` pulls up on the lagoon's sand (BEACHED), with its oars and the sailor beside it.
const BEACHED: (Vec2, f32) = (Vec2::new(174.9, 102.3), 3.0);

fn locks(plan: &Plan, area: &CurrentArea) -> Vec<Lock> {
    let mut all: Vec<Lock> = plan.places.iter().filter(|p| !OPEN.contains(&p.name.as_str()) && p.name != "pond").map(|p| Lock { at: p.at, round: p.wide + OFF, why: if p.name == "cave" { CAVE } else { BUILT } }).collect();
    all.push(Lock { at: BEACHED.0, round: BEACHED.1 + OFF, why: BOAT });
    all.extend(crate::world::places::built().chain(crate::world::wood::built()).map(|(at, round)| Lock { at, round: round + OFF, why: BUILT }));
    all.extend([&area.def.wood, &area.def.grove].into_iter().flatten().map(|w| Lock { at: w.at, round: w.wide + 4.0, why: WOOD }));
    for s in &plan.streams {
        all.extend(s.bare().map(|p| Lock { at: p.xy(), round: p.z + OFF_WATER, why: WATER }));
    }
    for s in plan.streams.iter().flat_map(|s| s.spring.iter().chain([&s.pool])).chain(&plan.stills) {
        let round = s.edge.iter().map(|e| e.distance(s.middle.xz())).fold(0.0, f32::max);
        all.push(Lock { at: s.middle.xz(), round: round + OFF_WATER, why: WATER });
    }
    all.extend([plan.hole, plan.back].into_iter().flatten().map(|[a, b, c, d]| Lock { at: Vec2::new(a + c, b + d) * 0.5, round: 14.0, why: CAVE }));
    all
}

/// How strong the brush is at a place, 0 to 1, and what is in its way.
fn strength(locks: &[Lock], own: Option<f32>, p: Vec2) -> (f32, Option<&'static str>) {
    let cove = own.map(|half| (p.abs().max_element() - half - OFF, COVE));
    let near = locks.iter().map(|l| (l.at.distance(p) - l.round, l.why)).chain(cove).min_by(|a, b| a.0.total_cmp(&b.0));
    near.map_or((1.0, None), |(off, why)| {
        let t = (off / FADES).clamp(0.0, 1.0);
        (t * t * (3.0 - 2.0 * t), (off <= 0.5).then_some(why))
    })
}

fn slope_of(raw: &[u8], all: usize, k: usize) -> Vec2 {
    let read = |o: usize| i16::from_le_bytes([raw[all * 2 + k * 4 + o], raw[all * 2 + k * 4 + o + 1]]) as f32 / 32767.0;
    let n = Vec2::new(read(0), read(2));
    -n / (1.0 - n.length_squared()).max(0.0025).sqrt()
}

/// The land as the brush sees it: points everywhere, whichever tile they lie in.
struct Lie<'a> {
    plan: &'a Plan,
    tiles: &'a HashMap<IVec2, Layer>,
    sum: &'a Field<i32>,
    now: &'a Field<f32>,
}

impl Lie<'_> {
    fn by(&self, p: IVec2) -> f32 {
        self.sum.at(p) as f32 * 0.001 + self.now.at(p)
    }

    fn baked(&self, base: &[u8], k: usize) -> f32 {
        self.plan.low + u16::from_le_bytes([base[k * 2], base[k * 2 + 1]]) as f32 / 65535.0 * (self.plan.high - self.plan.low)
    }

    fn high(&self, p: IVec2) -> Option<f32> {
        let side = self.plan.points as i32 - 1;
        let k = p.rem_euclid(IVec2::splat(side));
        let layer = self.tiles.get(&p.div_euclid(IVec2::splat(side)))?;
        Some(self.baked(&layer.base, (k.y * (side + 1) + k.x) as usize) + self.by(p))
    }

    /// Where a look falls on the land as it was before the stroke in the hand: on the hill that rises there the brush would
    /// climb towards whoever holds it. From x and z in the land's own numbers.
    fn seen(&self, from: Vec3, way: Vec3, most: f32) -> Option<Vec3> {
        let over = |far: f32| {
            let at = from + way * far;
            let p = Vec2::new(at.x, -at.z) * PER as f32;
            let (i, t) = (p.floor().as_ivec2(), p - p.floor());
            let was = |x: i32, y: i32| self.high(i + IVec2::new(x, y)).map(|h| h - self.now.at(i + IVec2::new(x, y)));
            let ground = was(0, 0)?.lerp(was(1, 0)?, t.x).lerp(was(0, 1)?.lerp(was(1, 1)?, t.x), t.y);
            Some(at.y - ground)
        };
        let mut last = (0.0, over(0.0)?);
        for k in 1..(most / 0.25) as i32 {
            let far = k as f32 * 0.25;
            let now = over(far)?;
            if now <= 0.0 && last.1 > 0.0 {
                return Some(from + way * last.0.lerp(far, last.1 / (last.1 - now)));
            }
            last = (far, now);
        }
        None
    }

    /// Put the sum of the baked land and all strokes into a tile, from one point to another.
    fn write(&self, tile: IVec2, layer: &Layer, raw: &mut Arc<Vec<u8>>, least: IVec2, most: IVec2) {
        let raw = Arc::make_mut(raw).as_mut_slice();
        let (plan, side) = (self.plan, self.plan.points as i32);
        let corner = tile * (side - 1);
        let (from, to) = ((least - corner).max(IVec2::ZERO), (most - corner).min(IVec2::splat(side - 1)));
        let all = plan.points * plan.points;
        for j in from.y..=to.y {
            for i in from.x..=to.x {
                let (p, k) = (corner + IVec2::new(i, j), (j * side + i) as usize);
                self.put(&layer.base, raw, all, k, p);
            }
        }
    }

    /// The height and slope of one point, the `k`th of `all` in these bytes.
    fn put(&self, base: &[u8], raw: &mut [u8], all: usize, k: usize, p: IVec2) {
        let plan = self.plan;
        let high = ((self.baked(base, k) + self.by(p) - plan.low) / (plan.high - plan.low) * 65535.0).round().clamp(0.0, 65535.0) as u16;
        raw[k * 2..][..2].copy_from_slice(&high.to_le_bytes());
        // Both tiles that share a rim find the same: they ask the same points.
        let steeper = Vec2::new(self.by(p + IVec2::X) - self.by(p - IVec2::X), self.by(p + IVec2::Y) - self.by(p - IVec2::Y)) * (PER as f32 * 0.5);
        if steeper == Vec2::ZERO {
            raw[all * 2 + k * 4..][..4].copy_from_slice(&base[all * 2 + k * 4..][..4]);
            return;
        }
        let slope = slope_of(base, all, k) + steeper;
        let up = Vec3::new(-slope.x, -slope.y, 1.0).normalize();
        for (o, v) in [(0, up.x), (2, up.y)] {
            raw[all * 2 + k * 4 + o..][..2].copy_from_slice(&((v * 32767.0).round() as i16).to_le_bytes());
        }
    }

    /// The same for the land far off, which has a file of its own: some of the very same points, 4, 8 or 16 metres apart.
    /// A hill narrower than that may stand between them, as one that was baked may. Gives the squares that changed.
    fn write_far(&self, base: &[u8], raw: &mut Arc<Vec<u8>>, least: IVec2, most: IVec2) -> Vec<Square> {
        let raw = Arc::make_mut(raw).as_mut_slice();
        let mut changed = vec![];
        for (s, start, corner, every) in far_patches(self.plan) {
            let side = self.plan.patch as i32;
            let all = (side as usize + 1).pow(2);
            let part = start..start + all * POINT;
            let from = (least - corner + every - 1).div_euclid(IVec2::splat(every)).max(IVec2::ZERO);
            let to = (most - corner).div_euclid(IVec2::splat(every)).min(IVec2::splat(side));
            if from.x > to.x || from.y > to.y {
                continue;
            }
            for y in from.y..=to.y {
                for x in from.x..=to.x {
                    self.put(&base[part.clone()], &mut raw[part.clone()], all, (y * (side + 1) + x) as usize, corner + IVec2::new(x, y) * every);
                }
            }
            changed.push(s);
        }
        changed
    }
}

/// The patches of `far.land`, in the order of `far` in `bake_tiles.py`: the square, where its bytes begin, its first
/// point, and how many points of the tiles lie from one of its points to the next.
fn far_patches(plan: &Plan) -> impl Iterator<Item = (Square, usize, IVec2, i32)> {
    let one = (plan.patch + 1).pow(2) * POINT;
    let (size, patch) = (plan.size, plan.patch as i32);
    std::iter::successors(Some(size), |wide| Some(wide / 2))
        .take_while(move |wide| *wide > plan.tile)
        .flat_map(move |wide| (0..(size / wide).pow(2)).map(move |k| (wide, IVec2::new(k % (size / wide), k / (size / wide)))))
        .enumerate()
        .map(move |(n, (wide, at))| {
            let s = Square { wide, x: at.x - size / wide / 2, y: at.y - size / wide / 2 };
            (s, n * one, (at * wide - size / 2) * PER, wide * PER / patch)
        })
}

fn tiles_of(plan: &Plan, least: IVec2, most: IVec2) -> impl Iterator<Item = IVec2> + use<> {
    let side = IVec2::splat(plan.points as i32 - 1);
    // One on a rim belongs to both.
    let (from, to) = ((least - 1).div_euclid(side), most.div_euclid(side));
    (from.x..=to.x).flat_map(move |x| (from.y..=to.y).map(move |y| IVec2::new(x, y)))
}

/// One touch: its middle in points of the land, half as wide as the brush in points, and how long it lasts.
struct Dab {
    kind: Kind,
    at: Vec2,
    half: f32,
    time: f32,
    to: f32,
}

impl Dab {
    /// How far it looks past what it changes.
    fn looks(&self) -> i32 {
        if self.kind == Kind::Smooth { (self.half * 0.25).round().max(2.0) as i32 } else { 1 }
    }

    fn bounds(&self) -> (IVec2, IVec2) {
        ((self.at - self.half).ceil().as_ivec2(), (self.at + self.half).floor().as_ivec2())
    }

    /// What it changes, by points, or why nothing.
    fn lay(&self, lie: &Lie, strong: impl Fn(IVec2) -> f32) -> Result<Vec<(IVec2, f32)>, &'static str> {
        let (least, most) = self.bounds();
        let far = self.looks();
        let wide = most.x - least.x + 1 + 2 * far;
        let mut high = vec![];
        for y in least.y - far..=most.y + far {
            for x in least.x - far..=most.x + far {
                high.push(lie.high(IVec2::new(x, y)).ok_or(COMING)?);
            }
        }
        let k = |p: IVec2| ((p.y - least.y + far) * wide + p.x - least.x + far) as usize;
        let mut new = high.clone();
        let mut all = vec![];
        for y in least.y..=most.y {
            for x in least.x..=most.x {
                let p = IVec2::new(x, y);
                let out = p.as_vec2().distance(self.at) / self.half;
                if out >= 1.0 {
                    continue;
                }
                let was = high[k(p)];
                let soft = (1.0 - out * out) * (1.0 - out * out);
                let most = RATE * self.time;
                let by = strong(p) * match self.kind {
                    Kind::Raise => soft * most,
                    Kind::Lower => -soft * most,
                    Kind::Smooth => {
                        let round = [IVec2::X, IVec2::Y, IVec2::ONE, IVec2::new(1, -1)].into_iter().flat_map(|w| [w, -w]).map(|w| high[k(p + w * far)]).sum::<f32>();
                        (round / 8.0 - was) * (1.0 - (-8.0 * self.time).exp()) * soft.sqrt()
                    }
                    Kind::Flatten => {
                        // Half as wide as the ring it is a level shelf. Wider, and its edge would be too steep on a hillside.
                        let t = ((1.0 - out) / 0.5).clamp(0.0, 1.0);
                        ((self.to - was) * (1.0 - (-5.0 * self.time).exp())).clamp(-2.0 * most, 2.0 * most) * t * t * (3.0 - 2.0 * t)
                    }
                };
                if by.abs() < 1e-6 {
                    continue;
                }
                let now = was + by;
                if was < LOWEST || now < LOWEST {
                    return Err(SEA);
                }
                if by > 0.0 && now > HIGHEST {
                    return Err(HIGH);
                }
                new[k(p)] = now;
                all.push((p, by));
            }
        }
        // Smoothing makes nothing steeper than it is close by.
        if self.kind != Kind::Smooth {
            let steep = |v: &[f32], p: IVec2| Vec2::new(v[k(p + IVec2::X)] - v[k(p - IVec2::X)], v[k(p + IVec2::Y)] - v[k(p - IVec2::Y)]).length() * PER as f32 * 0.5;
            if all.iter().any(|(p, _)| steep(&new, *p) > STEEPEST && steep(&new, *p) > steep(&high, *p) + 1e-5) {
                return Err(STEEP);
            }
        }
        Ok(all)
    }
}

/// How far a body goes along when the ground under it goes from one height to another. Who stands on it stays on it. Who
/// hangs in the air is only pushed up, but never comes under it.
pub fn along(feet: f32, was: f32, now: f32, stands: bool) -> f32 {
    match feet - was {
        // Under it already: in a cave, or below something.
        above if above < -0.4 => 0.0,
        above if stands && above < 0.4 => now - was,
        _ => (now - feet).max(0.0),
    }
}

/// The list as it is now, from kora or from beside the game. Only the last counts: each is the whole.
pub(super) fn listen(mut messages: MessageReader<ToGame>, mut strokes: ResMut<Strokes>, mut layers: ResMut<Layers>) {
    let Some(ToGame::Things { areas, .. }) = messages.read().filter(|m| matches!(m, ToGame::Things { .. })).last() else { return };
    let new: HashMap<String, HashMap<String, Value>> = areas.iter().map(|(a, list)| (a.clone(), list.iter().filter(|(n, _)| n.starts_with(GROUND)).map(|(n, w)| (n.clone(), w.clone())).collect())).collect();
    if strokes.0 != new {
        strokes.0 = new;
        layers.stale = true;
    }
    // Also where nothing is new: then it has seen what was made here.
    if !layers.fresh.is_empty() {
        layers.stale = true;
    }
}

/// Which strokes went and came, and what that comes to at every point. None if nothing changed.
fn sort_out(layers: &mut Layers, strokes: &Strokes, area: &str) -> Option<(IVec2, IVec2, Field<i32>)> {
    let shipped;
    let wanted = match strokes.0.get(area) {
        Some(list) => list,
        None => {
            shipped = crate::world::things::shipped(area).into_iter().filter(|(n, _)| n.starts_with(GROUND)).collect();
            &shipped
        }
    };
    layers.fresh.retain(|name, since| !wanted.contains_key(name) && since.elapsed().as_secs_f32() < 10.0);
    let gone: Vec<String> = layers.strokes.iter().filter(|(n, (words, _))| !layers.fresh.contains_key(*n) && wanted.get(*n) != Some(words)).map(|(n, _)| n.clone()).collect();
    let mut net = Field::<i32>::default();
    let (mut least, mut most) = (IVec2::MAX, IVec2::MIN);
    let mut lay = |patch: &Patch, sign: i32| {
        patch.points().filter(|(_, by)| *by != 0).for_each(|(p, by)| net.add(p, by * sign));
        (least, most) = (least.min(patch.least), most.max(patch.least + patch.size - 1));
    };
    for name in &gone {
        if let Some((_, patch)) = layers.strokes.remove(name) {
            lay(&patch, -1);
        }
    }
    for (name, words) in wanted {
        if layers.strokes.contains_key(name) {
            continue;
        }
        let Some(patch) = Patch::read(words) else {
            if !gone.is_empty() || layers.sum.0.is_empty() {
                warn!("{name}: this stroke of the ground cannot be read, and is left out");
            }
            continue;
        };
        lay(&patch, 1);
        layers.strokes.insert(name.clone(), (words.clone(), patch));
    }
    if least.x > most.x {
        return None;
    }
    // Strokes that became one on kora change nothing here: only where something is left.
    let (mut from, mut to) = (IVec2::MAX, IVec2::MIN);
    for (at, piece) in &net.0 {
        for (k, by) in piece.iter().enumerate().filter(|(_, by)| **by != 0) {
            let p = *at * PIECE + IVec2::new(k as i32 % PIECE, k as i32 / PIECE);
            (from, to) = (from.min(p), to.max(p));
            layers.sum.add(p, *by);
        }
    }
    (from.x <= to.x).then_some((from, to, net))
}

/// A tile that comes is changed before anybody reads it.
pub(super) fn arrive(mut layers: ResMut<Layers>, strokes: Res<Strokes>, area: Res<CurrentArea>, land: Res<Land>, plans: Res<Assets<Plan>>, mut raws: ResMut<Assets<Raw>>) {
    let Some(plan) = plans.get(&land.plan) else { return };
    // Nothing is drawn yet: all strokes there are go in with the tiles.
    if layers.stale && land.drawn.is_empty() && layers.tiles.is_empty() {
        layers.stale = false;
        _ = sort_out(&mut layers, &strokes, &area.id);
        info!("ground: {} strokes count", layers.strokes.len());
    }
    for (tile, handle) in &land.tiles {
        prepare(&mut layers, plan, *tile, handle, &mut raws);
    }
    prepare_far(&mut layers, plan, &land.far, &mut raws);
    layers.tiles.retain(|t, _| land.tiles.contains_key(t));
}

/// The land far off, as `prepare` does it for a tile.
fn prepare_far(layers: &mut Layers, plan: &Plan, handle: &Handle<Raw>, raws: &mut Assets<Raw>) {
    if layers.far.as_ref().is_some_and(|l| l.file == handle.id()) {
        return;
    }
    let Some(raw) = raws.get(handle).filter(|r| r.0.len() == far_patches(plan).count() * (plan.patch + 1).pow(2) * POINT) else { return };
    let layer = Layer { base: raw.0.clone(), file: handle.id() };
    let pieces = || layers.sum.0.keys().copied();
    if let (Some(least), Some(most)) = (pieces().reduce(IVec2::min), pieces().reduce(IVec2::max))
        && let Some(mut raw) = raws.get_mut(handle)
    {
        // One further: the slope beside it changes too.
        Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.write_far(&layer.base, &mut raw.0, least * PIECE - 1, (most + 1) * PIECE);
    }
    (layers.far, layers.far_due) = (Some(layer), None);
}

/// Keep the baked land of a tile, and put into it what was done there. Whether it is there.
fn prepare(layers: &mut Layers, plan: &Plan, tile: IVec2, handle: &Handle<Raw>, raws: &mut Assets<Raw>) -> bool {
    if layers.tiles.get(&tile).is_some_and(|l| l.file == handle.id()) {
        return true;
    }
    let Some(raw) = raws.get(handle).filter(|r| r.0.len() == plan.points * plan.points * POINT) else { return false };
    let layer = Layer { base: raw.0.clone(), file: handle.id() };
    let side = plan.points as i32 - 1;
    let (least, most) = (tile * side, tile * side + side);
    if layers.sum.touches(least - 1, most + 1)
        && let Some(mut raw) = raws.get_mut(handle)
    {
        Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.write(tile, &layer, &mut raw.0, least, most);
    }
    layers.tiles.insert(tile, layer);
    true
}

#[derive(SystemParam)]
pub struct Around<'w, 's> {
    commands: Commands<'w, 's>,
    origin: Res<'w, Origin>,
    area: Res<'w, CurrentArea>,
    plans: Res<'w, Assets<Plan>>,
    raws: ResMut<'w, Assets<Raw>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    drawn: Query<'w, 's, &'static Mesh3d>,
    children: Query<'w, 's, &'static Children>,
    switches: Res<'w, Switches>,
    time: Res<'w, Time<Real>>,
    further: Res<'w, Further>,
    strokes: Res<'w, Strokes>,
    lifted: ResMut<'w, super::lifted::Lifted>,
    images: ResMut<'w, Assets<Image>>,
    looks: Query<'w, 's, &'static MeshMaterial3d<Painted>>,
    /// Heather and the like: each goes up as a whole.
    whole: Query<'w, 's, &'static mut Transform, (With<VisibilityRange>, Without<Loose>)>,
    moved: MessageWriter<'w, Moved>,
    done: MessageWriter<'w, Stroke>,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn paint(
    mut a: Around,
    mut brush: ResMut<Brush>,
    mut layers: ResMut<Layers>,
    mut land: ResMut<Land>,
    mut heaths: Option<ResMut<Heaths>>,
    mut player: Query<&mut Motion>,
    mut loose: Query<(Entity, &mut Transform), With<Loose>>,
    mut ships: Query<&mut Ship>,
    boats: Query<&GlobalTransform, With<Boat>>,
) {
    let began = Instant::now();
    let _watch = crate::world::survey::watch("brush");
    let Some(plan) = a.plans.get(&land.plan) else { return };
    let (layers, land) = (&mut *layers, &mut *land);
    let off = a.origin.here(IVec2::ZERO);
    let by_time = a.time.delta_secs();
    let mut worked = None;
    let mut why = None;
    let held = brush.on && brush.held;

    if let (Some(live), Some((from, way))) = (&layers.live, brush.look.filter(|_| held)) {
        let lie = Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now };
        let shift = Vec3::new(off.x, 0.0, off.y);
        brush.at = Some(lie.seen(from - shift, way, 60.0).map_or(Vec3::new(live.last.x, live.to, live.last.y) + shift, |p| p + shift));
    }
    if let Some(at) = brush.at.filter(|_| brush.on) {
        let here = at.xz() - off;
        if layers.locks.is_none() {
            layers.locks = Some(locks(plan, &a.area));
        }
        let half = brush.wide * 0.5;
        let own = a.area.def.own_ground;
        let mut near: Vec<Lock> = layers.locks.iter().flatten().filter(|l| l.at.distance(here) < l.round + half + FADES).copied().collect();
        near.extend(ships.iter().map(|s| Lock { at: s.craft().pos.xz() - off, round: 5.5, why: SHIP }).filter(|l| l.at.distance(here) < 30.0));
        near.extend(boats.iter().map(|b| Lock { at: b.translation().xz() - off, round: 4.0, why: BOAT }).filter(|l| l.at.distance(here) < 30.0));
        why = strength(&near, own, here).1;
        if here.abs().max_element() + half + 2.0 > plan.size as f32 * 0.5 {
            why = Some(EDGE);
        }
        // Said before one tries.
        let middle = (Vec2::new(here.x, -here.y) * PER as f32).round().as_ivec2();
        if why.is_none() && (Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }).high(middle).is_some_and(|high| high < LOWEST) {
            why = Some(SEA);
        }
        if held && why.is_none() {
            let mut dab = Dab { kind: brush.kind, at: Vec2::new(here.x, -here.y) * PER as f32, half: half * PER as f32, time: by_time.min(0.05), to: 0.0 };
            let (least, most) = dab.bounds();
            for tile in tiles_of(plan, least - dab.looks(), most + dab.looks()) {
                if let Some(handle) = land.tiles.get(&tile) {
                    prepare(layers, plan, tile, handle, &mut a.raws);
                }
            }
            let lie = Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now };
            dab.to = layers.live.as_ref().map(|l| l.to).or_else(|| lie.high(dab.at.round().as_ivec2())).unwrap_or(0.0);
            match dab.lay(&lie, |p| strength(&near, own, Vec2::new(p.x as f32, -p.y as f32) / PER as f32).0) {
                Err(reason) => why = Some(reason),
                Ok(points) if points.is_empty() => {}
                Ok(points) => {
                    points.iter().for_each(|(p, by)| layers.now.add(*p, *by));
                    let live = layers.live.get_or_insert(Live { kind: brush.kind, at: here, wide: brush.wide, least, most, last: here, to: dab.to });
                    (live.least, live.most, live.last) = (live.least.min(least), live.most.max(most), here);
                    let size = most - least + 1;
                    let mut by = vec![0.0; (size.x * size.y) as usize];
                    points.iter().for_each(|(p, up)| by[((p.y - least.y) * size.x + p.x - least.x) as usize] = *up);
                    worked = Some((least, most, by));
                }
            }
        }
    }
    if brush.why != why {
        brush.why = why;
    }
    // Let go, or so long that it goes on as the next.
    let long = |l: &Live| (l.most - l.least).max_element() + 2 * (brush.wide * PER as f32) as i32 > SIDE;
    if layers.live.as_ref().is_some_and(|l| !held || long(l) || l.kind != brush.kind)
        && let Some((name, words)) = finish(layers)
    {
        a.done.write(Stroke(name, words));
    }
    // By hand first: what comes from kora waits until the hand rests.
    let by_hand = worked.is_some();
    if worked.is_none() && layers.stale && layers.live.is_none() {
        layers.stale = false;
        worked = sort_out(layers, &a.strokes, &a.area.id).map(|(least, most, net)| {
            let size = most - least + 1;
            (least, most, (0..size.x * size.y).map(|k| net.at(least + IVec2::new(k % size.x, k / size.x)) as f32 * 0.001).collect())
        });
        if worked.is_some() {
            info!("ground: {} strokes count", layers.strokes.len());
        }
    }
    if brush.strokes != layers.strokes.len() {
        brush.strokes = layers.strokes.len();
    }

    if let Some((least, most, by)) = worked {
        // The slope of the points beside it changes too.
        let (from, to) = (least - 1, most + 1);
        layers.far_due = Some(layers.far_due.map_or((from, to), |(a, b)| (a.min(from), b.max(to))));
        for tile in tiles_of(plan, from, to) {
            let Some(handle) = land.tiles.get(&tile) else { continue };
            if !prepare(layers, plan, tile, handle, &mut a.raws) {
                continue;
            }
            if let Some(mut raw) = a.raws.get_mut(handle) {
                Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.write(tile, &layers.tiles[&tile], &mut raw.0, from, to);
            }
        }
        let size = most - least + 1;
        let lie = Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now };
        let now = (0..size.x * size.y).map(|k| lie.high(least + IVec2::new(k % size.x, k / size.x)).unwrap_or(f32::MIN)).collect();
        let moved = Moved { least, size, by, now, hand: by_hand };
        for mut m in &mut player {
            if let Some((by, now)) = moved.at(m.pos.xz() - off) {
                m.pos.y += along(m.pos.y - m.half(), now - by, now, m.ground.is_some());
            }
        }
        for (thing, mut t) in &mut loose {
            if let Some((by, now)) = moved.at(t.translation.xz() - off)
                && (-0.3..1.5).contains(&(t.translation.y - now + by))
            {
                t.translation.y += by;
                a.commands.entity(thing).remove::<avian3d::prelude::Sleeping>();
            }
        }
        for mut ship in &mut ships {
            let pos = ship.craft().pos;
            if let Some((by, now)) = moved.at(pos.xz() - off) {
                let up = along(ship.feet(), now - by, now, true);
                ship.lift(up);
            }
        }
        // In metres of the world.
        let (low, high) = (Vec2::new(from.x as f32, -to.y as f32) / PER as f32, Vec2::new(to.x as f32, -from.y as f32) / PER as f32);
        let reach = |s: &Square| {
            let least = s.least().as_vec2();
            least.cmple(high).all() && (least + s.wide as f32).cmpge(low).all()
        };
        let on = |v: i32| v.div_euclid(SMALLEST * PER);
        layers.under.extend((on(from.x)..=on(to.x)).flat_map(|x| (on(from.y)..=on(to.y)).map(move |y| Square { wide: SMALLEST, x, y })));
        let reached: Vec<Square> = (on(from.x)..=on(to.x)).flat_map(|x| (on(from.y)..=on(to.y)).map(move |y| Square { wide: SMALLEST, x, y })).collect();
        for s in &reached {
            if let Some(meadow) = land.grass.get(s) {
                let stands = layers.old_grass.iter().any(|(old, _)| old == s);
                // The flowers drawn finely near by hang on their plots.
                let parts: Vec<Entity> = meadow.parts.iter().flat_map(|p| std::iter::once(*p).chain(a.children.get(*p).into_iter().flatten().copied())).collect();
                a.lifted.wear(*s, &parts, stands, &a.looks, &mut a.commands);
            }
        }
        for (k, by) in moved.by.iter().enumerate().filter(|(_, by)| **by != 0.0) {
            a.lifted.add(least + IVec2::new(k as i32 % size.x, k as i32 / size.x), *by);
        }
        a.lifted.show(&mut a.images);
        for thing in heaths.iter().flat_map(|h| h.on(&reached)) {
            if let Ok(mut t) = a.whole.get_mut(thing)
                && let Some((by, _)) = moved.at(t.translation.xz() - off)
            {
                t.translation.y += by;
            }
        }
        let patches: Vec<Square> = land.drawn.keys().copied().filter(|s| s.wide <= plan.tile && reach(s)).collect();
        for s in patches {
            let left = layers.left.entry(s).or_insert_with(|| land.points(plan, &a.raws, s).and_then(|p| shadow(&p, plan.patch, s, &Shades::of(plan, &a.area, &a.switches)?)));
            redraw(&mut a.meshes, &a.drawn, land, plan, &a.raws, &a.area, s, left.clone());
            layers.held.insert(s);
        }
        for (s, part) in land.solid.iter().filter(|(s, _)| reach(s)) {
            if let (Some(points), Ok(inner)) = (land.points(plan, &a.raws, *s), a.children.get(*part)) {
                a.commands.entity(inner[0]).insert(solid(&points, plan.patch, s.wide as f32, Own::seen_from(&a.area, plan, *s, land.opens)));
            }
        }
        a.moved.write(moved);
        let told = &mut layers.told;
        if told.let_go.take().is_some() {
            (told.after, told.holding, told.work) = default();
            told.before.clear();
        }
        told.holding.push(by_time * 1000.0);
        told.work.push(began.elapsed().as_secs_f32() * 1000.0);
        if by_hand {
            return;
        }
    }

    // Nobody sees it from where the hand is: once, when it lets go.
    if layers.live.is_none()
        && let Some((from, to)) = layers.far_due.take()
        && let Some(far) = &layers.far
        && let Some(mut raw) = a.raws.get_mut(&land.far)
    {
        let changed = Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.write_far(&far.base, &mut raw.0, from, to);
        layers.late.extend(changed.into_iter().filter(|s| land.drawn.contains_key(s)));
    }
    if layers.live.is_none() && !layers.held.is_empty() {
        // Let go: what grows there grows anew. The old stays until then.
        a.lifted.let_go();
        let held: Vec<Square> = layers.held.drain().collect();
        let squares: Vec<Square> = layers.under.drain().collect();
        for s in &squares {
            if let Some(mut meadow) = land.grass.remove(s) {
                (meadow.coming, meadow.left) = (None, None);
                layers.old_grass.push((*s, meadow));
            }
        }
        if let Some(heaths) = &mut heaths {
            heaths.forget(&squares, &mut a.commands);
        }
        (land.touched, land.touches) = (squares, land.touches + 1);
        layers.late.extend(held);
        layers.told.let_go = Some(began);
    }
    if let Some(s) = layers.late.pop() {
        layers.left.remove(&s);
        if let Some(points) = land.points(plan, &a.raws, s) {
            let left = Shades::of(plan, &a.area, &a.switches).and_then(|shades| shadow(&points, plan.patch, s, &shades));
            redraw(&mut a.meshes, &a.drawn, land, plan, &a.raws, &a.area, s, left);
        }
    }
    let at = player.iter().next().map_or(Vec3::ZERO, |m| m.pos);
    layers.old_grass.retain_mut(|(s, old)| {
        let away = s.away(at, *a.origin);
        let stays = away < a.further.at(GRASS) && !land.grass.get(s).is_some_and(|m| m.enough(away, *a.further));
        if !stays {
            old.parts.drain(..).for_each(|part| a.commands.entity(part).despawn());
        }
        stays
    });
    let told = &mut layers.told;
    if told.let_go.is_none() {
        told.before.push_back(by_time * 1000.0);
        if told.before.len() > 100 {
            told.before.pop_front();
        }
    }
    if let Some(since) = told.let_go {
        told.after.push(by_time * 1000.0);
        if layers.old_grass.is_empty() && layers.late.is_empty() {
            let sum = |v: &mut Vec<f32>| {
                v.sort_by(f32::total_cmp);
                let n = v.len().max(1);
                format!("{} pictures, mean {:.1} ms, 99 in 100 under {:.1}, worst {:.1}", v.len(), v.iter().sum::<f32>() / n as f32, v.get(n * 99 / 100).unwrap_or(&0.0), v.last().unwrap_or(&0.0))
            };
            info!("ground brush: {} squares; before {}; held {}; its own work {}; grass stood {:.2} s after, {}", land.touched.len(), sum(&mut told.before.drain(..).collect()), sum(&mut told.holding), sum(&mut told.work), since.elapsed().as_secs_f32(), sum(&mut told.after));
            *told = default();
        }
    }
}

/// The stroke in the hand becomes one like the others.
fn finish(layers: &mut Layers) -> Option<(String, Value)> {
    let live = layers.live.take()?;
    let size = live.most - live.least + 1;
    let by: Vec<i16> = (0..size.x * size.y).map(|k| (layers.now.at(live.least + IVec2::new(k % size.x, k / size.x)) * 1000.0).round() as i16).collect();
    layers.now.0.clear();
    let patch = Patch { least: live.least, size, by };
    if patch.by.iter().all(|by| *by == 0) {
        return None;
    }
    patch.points().filter(|(_, by)| *by != 0).for_each(|(p, by)| layers.sum.add(p, by));
    layers.count += 1;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    // The later ones come later by name, also on kora.
    let name = format!("{GROUND}{now:013}_{}_{}", std::process::id(), layers.count);
    let words = patch.write(live.kind, live.at, live.wide);
    layers.strokes.insert(name.clone(), (words.clone(), patch));
    layers.fresh.insert(name.clone(), Instant::now());
    Some((name, words))
}

/// The same mesh with new points: what draws it knows of nothing, and no picture is without ground.
#[allow(clippy::too_many_arguments)]
fn redraw(meshes: &mut Assets<Mesh>, drawn: &Query<&Mesh3d>, land: &Land, plan: &Plan, raws: &Assets<Raw>, area: &CurrentArea, s: Square, left: Option<Vec<f32>>) {
    let (Some(points), Some(mesh)) = (land.points(plan, raws, s), land.drawn.get(&s).and_then(|e| drawn.get(*e).ok())) else { return };
    if let Some(mut new) = ground(&points, plan.patch, s.wide as f32, Own::seen_from(area, plan, s, land.opens)) {
        shade(&mut new, left, plan.patch);
        _ = meshes.insert(mesh.id(), new);
    }
}

#[derive(Component)]
pub(super) struct Ring;

/// A ring on the ground where the brush would work, red where it may not.
#[allow(clippy::too_many_arguments)]
pub(super) fn ring(
    mut commands: Commands,
    (brush, land, plans, raws, origin): (Res<Brush>, Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (mut meshes, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut ring: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &mut Visibility), With<Ring>>,
    player: Query<&Motion>,
) {
    let Some(plan) = plans.get(&land.plan) else { return };
    let Ok((mesh, look, mut seen)) = ring.single_mut() else {
        if brush.on {
            let look = looks.add(StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, ..default() });
            let mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
            commands.spawn(((InArea, crate::world::layers::Layer::Things), Ring, Name::new("Brush_Ring"), Mesh3d(mesh), MeshMaterial3d(look), Transform::default(), Visibility::Hidden, NotShadowCaster, bevy::camera::visibility::NoFrustumCulling));
        }
        return;
    };
    let Some(at) = brush.at.filter(|_| brush.on) else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    let off = origin.here(IVec2::ZERO);
    let half = brush.wide * 0.5;
    let away = player.iter().next().map_or(10.0, |m| m.pos.distance(at));
    let thick = (away * 0.006).max(0.03);
    let (mut places, mut faces) = (vec![], vec![]);
    for k in 0..=RING {
        let way = Vec2::from_angle(k as f32 / RING as f32 * std::f32::consts::TAU);
        for half in [half - thick, half + thick] {
            let p = at.xz() + way * half;
            let high = land.spot(plan, &raws, p - off).map_or(at.y, |s| s.high);
            places.push([p.x, high + 0.12, p.y]);
        }
        if k < RING {
            let first = k as u32 * 2;
            faces.extend([0, 1, 2, 2, 1, 3].map(|v| first + v));
        }
    }
    let many = places.len();
    let new = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; many])
        .with_inserted_indices(Indices::U32(faces));
    _ = meshes.insert(mesh.id(), new);
    let color = if brush.why.is_none() { Color::linear_rgb(2.0, 0.95, 0.2) } else { Color::linear_rgb(2.0, 0.08, 0.04) };
    if looks.get(&look.0).is_some_and(|l| l.base_color != color)
        && let Some(mut l) = looks.get_mut(&look.0)
    {
        l.base_color = color;
    }
    seen.set_if_neq(Visibility::Visible);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        serde_json::from_str(r#"{"size": 1024, "tile": 128, "patch": 64, "points": 257, "low": -40.0, "high": 215.0}"#).unwrap()
    }

    /// Four tiles round the middle, as high as `high` says of every point.
    fn land(plan: &Plan, high: impl Fn(IVec2) -> f32) -> Layers {
        let mut layers = Layers::default();
        for tile in [(-1, -1), (0, -1), (-1, 0), (0, 0)].map(|(x, y)| IVec2::new(x, y)) {
            let side = plan.points as i32;
            let mut raw = vec![0; (side * side) as usize * POINT];
            for k in 0..side * side {
                let h = high(tile * (side - 1) + IVec2::new(k % side, k / side));
                let h = ((h - plan.low) / (plan.high - plan.low) * 65535.0).round() as u16;
                raw[k as usize * 2..][..2].copy_from_slice(&h.to_le_bytes());
            }
            layers.tiles.insert(tile, Layer { base: Arc::new(raw), file: AssetId::default() });
        }
        layers
    }

    /// Hold it so many pictures long, 20 ms each; how many of them did something, and what stopped it.
    fn hold(plan: &Plan, layers: &mut Layers, kind: Kind, at: Vec2, half: f32, pictures: usize) -> (usize, Option<&'static str>) {
        let (mut did, mut why) = (0, None);
        for _ in 0..pictures {
            let lie = Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now };
            let mut dab = Dab { kind, at: at * 2.0, half: half * 2.0, time: 0.02, to: 0.0 };
            dab.to = layers.live.as_ref().map(|l| l.to).or_else(|| lie.high(dab.at.round().as_ivec2())).unwrap_or(0.0);
            let (least, most) = dab.bounds();
            match dab.lay(&lie, |_| 1.0) {
                Ok(points) => {
                    points.iter().for_each(|(p, by)| layers.now.add(*p, *by));
                    layers.live.get_or_insert(Live { kind, at, wide: half * 2.0, least, most, last: at, to: dab.to });
                    did += 1;
                }
                Err(e) => why = Some(e),
            }
        }
        (did, why)
    }

    fn high(plan: &Plan, layers: &Layers, x: i32, y: i32) -> f32 {
        Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.high(IVec2::new(x, y)).unwrap()
    }

    fn file(plan: &Plan, layers: &Layers, tile: IVec2) -> Vec<u8> {
        let layer = &layers.tiles[&tile];
        let mut raw = layer.base.clone();
        let side = plan.points as i32 - 1;
        Lie { plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.write(tile, layer, &mut raw, tile * side, tile * side + side);
        raw.to_vec()
    }

    fn bumpy(p: IVec2) -> f32 {
        10.0 + (p.x as f32 * 0.7).sin() * 0.3 + (p.y as f32 * 0.9).cos() * 0.3
    }

    #[test]
    fn two_tiles_agree_on_their_rim_whatever_the_brush() {
        let plan = plan();
        for kind in [Kind::Raise, Kind::Lower, Kind::Smooth, Kind::Flatten] {
            let mut layers = land(&plan, bumpy);
            assert!(hold(&plan, &mut layers, kind, Vec2::new(0.3, 40.2), 5.0, 30).0 > 5, "{kind:?}");
            finish(&mut layers).unwrap();
            let (side, all) = (plan.points, plan.points * plan.points);
            let (left, right) = (file(&plan, &layers, IVec2::new(-1, 0)), file(&plan, &layers, IVec2::ZERO));
            let mut changed = 0;
            for j in 0..side {
                let (a, b) = (j * side + side - 1, j * side);
                assert_eq!(left[a * 2..][..2], right[b * 2..][..2], "height at {j}");
                assert_eq!(left[all * 2 + a * 4..][..4], right[all * 2 + b * 4..][..4], "slope at {j}");
                changed += (left[a * 2..][..2] != layers.tiles[&IVec2::new(-1, 0)].base[a * 2..][..2]) as usize;
            }
            assert!(changed > 10, "{kind:?}: only {changed} points of the rim moved");
        }
    }

    #[test]
    fn the_slope_is_that_of_the_ground() {
        let plan = plan();
        let mut layers = land(&plan, |_| 10.0);
        hold(&plan, &mut layers, Kind::Raise, Vec2::splat(40.0), 4.0, 40);
        assert!((high(&plan, &layers, 80, 80) - 11.2).abs() < 0.01, "{}", high(&plan, &layers, 80, 80));
        let raw = file(&plan, &layers, IVec2::ZERO);
        for i in 73..88 {
            let there = high(&plan, &layers, i + 1, 80) - high(&plan, &layers, i - 1, 80);
            let told = slope_of(&raw, plan.points * plan.points, 80 * plan.points + i as usize).x;
            assert!((there - told).abs() < 0.01, "{i}: {there} and {told}");
        }
    }

    #[test]
    fn it_stops_before_it_is_too_steep_or_too_deep() {
        let plan = plan();
        for kind in [Kind::Raise, Kind::Lower] {
            let mut layers = land(&plan, |_| 10.0);
            assert_eq!(hold(&plan, &mut layers, kind, Vec2::splat(40.0), 4.0, 400).1, Some(STEEP));
            let steepest = (60..100).map(|x| (high(&plan, &layers, x + 1, 80) - high(&plan, &layers, x - 1, 80)).abs()).fold(0.0, f32::max);
            assert!((0.85..0.941).contains(&steepest), "{steepest}");
        }
        let mut layers = land(&plan, |_| 1.0);
        assert_eq!(hold(&plan, &mut layers, Kind::Lower, Vec2::splat(40.0), 8.0, 400).1, Some(SEA));
        assert!(high(&plan, &layers, 80, 80) >= LOWEST);
        assert_eq!(hold(&plan, &mut land(&plan, |_| 0.4), Kind::Raise, Vec2::splat(40.0), 8.0, 3), (0, Some(SEA)), "the beach stays");
        assert_eq!(hold(&plan, &mut land(&plan, |_| 9.0), Kind::Raise, Vec2::new(-128.0, 10.0), 8.0, 3), (0, Some(COMING)));
    }

    #[test]
    fn smooth_takes_the_bumps_and_flatten_the_slope() {
        let plan = plan();
        let mut layers = land(&plan, bumpy);
        let rough = |l: &Layers| (74..86).map(|x| (high(&plan, l, x + 1, 80) - high(&plan, l, x, 80)).abs()).fold(0.0, f32::max);
        let before = rough(&layers);
        hold(&plan, &mut layers, Kind::Smooth, Vec2::splat(40.0), 6.0, 100);
        assert!(rough(&layers) < before * 0.25, "{} of {before}", rough(&layers));
        // A hillside of eleven degrees.
        let mut layers = land(&plan, |p| 20.0 + p.x as f32 * 0.1);
        hold(&plan, &mut layers, Kind::Flatten, Vec2::splat(40.0), 8.0, 150);
        let level: Vec<f32> = (76..=84).map(|x| high(&plan, &layers, x, 80)).collect();
        assert!(level.iter().all(|h| (h - 28.0).abs() < 0.05), "{level:?}");
        // As steep as a meadow hill gets, with a wide brush.
        let mut layers = land(&plan, |p| 20.0 + p.x as f32 * 0.15);
        let (_, why) = hold(&plan, &mut layers, Kind::Flatten, Vec2::splat(40.0), 7.0, 200);
        let level: Vec<f32> = (73..=87).map(|x| high(&plan, &layers, x, 80)).collect();
        assert!(level.iter().all(|h| (h - 32.0).abs() < 0.1), "{why:?} {level:?}");
    }

    #[test]
    fn a_hill_does_not_climb_towards_whoever_raises_it() {
        let plan = plan();
        let mut layers = land(&plan, |_| 10.0);
        let (from, way) = (Vec3::new(40.0, 11.7, -30.0), Vec3::new(0.0, -1.7, -10.0).normalize());
        let seen = |l: &Layers| Lie { plan: &plan, tiles: &l.tiles, sum: &l.sum, now: &l.now }.seen(from, way, 60.0).unwrap();
        assert!(seen(&layers).distance(Vec3::new(40.0, 10.0, -40.0)) < 0.02, "{}", seen(&layers));
        hold(&plan, &mut layers, Kind::Raise, Vec2::splat(40.0), 5.0, 60);
        assert!(seen(&layers).distance(Vec3::new(40.0, 10.0, -40.0)) < 0.02, "{}", seen(&layers));
        finish(&mut layers);
        assert!(seen(&layers).z > -38.5, "the next stroke begins on what is there");
        assert!(Lie { plan: &plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.seen(from, Vec3::Y, 60.0).is_none());
    }

    #[test]
    fn a_stroke_goes_to_kora_and_back_and_undo_leaves_nothing() {
        let plan = plan();
        let mut layers = land(&plan, bumpy);
        let as_baked = file(&plan, &layers, IVec2::ZERO);
        hold(&plan, &mut layers, Kind::Raise, Vec2::splat(40.0), 4.0, 30);
        let (name, words) = finish(&mut layers).unwrap();
        let made = file(&plan, &layers, IVec2::ZERO);
        assert_ne!(made, as_baked);
        let text = serde_json::to_string(&words).unwrap();
        assert!(text.len() < 2500, "{} letters", text.len());
        // The list came before the stroke was in it: it stays. Then with it, then after an undo.
        let area = |list: &[(&str, &Value)]| Strokes(HashMap::from([("isle".to_string(), list.iter().map(|(n, w)| (n.to_string(), (*w).clone())).collect())]));
        assert!(sort_out(&mut layers, &area(&[]), "isle").is_none());
        assert!(sort_out(&mut layers, &area(&[(&name, &words)]), "isle").is_none());
        assert_eq!(file(&plan, &layers, IVec2::ZERO), made);
        assert!(sort_out(&mut layers, &area(&[]), "isle").is_some());
        assert_eq!(file(&plan, &layers, IVec2::ZERO), as_baked);
        // Another game hears of it for the first time.
        let mut other = land(&plan, bumpy);
        assert!(sort_out(&mut other, &area(&[(&name, &serde_json::from_str(&text).unwrap())]), "isle").is_some());
        assert_eq!(file(&plan, &other, IVec2::ZERO), made);
        // Under another name it is the same ground, and what cannot be read is nothing.
        assert!(sort_out(&mut other, &area(&[("_ground_0_0500_0500", &words), ("_ground_9", &json!({ "by": "?" }))]), "isle").is_none());
        assert_eq!((file(&plan, &other, IVec2::ZERO), other.strokes.len()), (made, 1));
    }

    #[test]
    fn what_is_built_stays_and_no_step_shows_beside_it() {
        let locks = [Lock { at: Vec2::ZERO, round: 5.0, why: BUILT }];
        assert_eq!(strength(&locks, None, Vec2::new(4.0, 0.0)), (0.0, Some(BUILT)));
        assert_eq!(strength(&locks, None, Vec2::new(9.0, 0.0)), (1.0, None));
        let mut last = 0.0;
        for k in 0..40 {
            let s = strength(&locks, None, Vec2::new(5.0 + k as f32 * 0.1, 0.0)).0;
            assert!(s >= last && s - last < 0.06);
            last = s;
        }
        assert_eq!(strength(&[], Some(60.0), Vec2::new(-61.0, 20.0)).1, Some(COVE));
        assert_eq!(strength(&[], None, Vec2::ZERO), (1.0, None));
    }

    #[test]
    fn the_land_far_off_stands_where_the_near_land_does() {
        let plan = plan();
        let mut layers = land(&plan, bumpy);
        let tile_of = |p: IVec2| p.div_euclid(IVec2::splat(256));
        // What the tiles say of a point: height and slope. None beyond the four that are there.
        let near = |raw: &dyn Fn(IVec2) -> Vec<u8>, p: IVec2| {
            let (raw, k) = (raw(tile_of(p)), p.rem_euclid(IVec2::splat(256)));
            let k = (k.y * 257 + k.x) as usize;
            [&raw[k * 2..][..2], &raw[257 * 257 * 2 + k * 4..][..4]].concat()
        };
        let inside = |p: IVec2| p.cmpge(IVec2::splat(-256)).all() && p.cmplt(IVec2::splat(256)).all();
        let all = 65 * 65;
        let mut base = vec![0; 21 * all * POINT];
        assert_eq!(far_patches(&plan).count(), 21);
        let points = || far_patches(&plan).flat_map(|(s, start, corner, every)| (0..all).map(move |k| (s, start, k, corner + IVec2::new((k % 65) as i32, (k / 65) as i32) * every)));
        for (s, start, k, p) in points() {
            // Where the game looks for it.
            assert!(s.wide == 1024 || (s.corner() * PER).cmple(p).all() && ((s.corner() + s.wide) * PER).cmpge(p).all(), "{s:?} {p}");
            if inside(p) {
                let one = near(&|t| layers.tiles[&t].base.to_vec(), p);
                base[start + k * 2..][..2].copy_from_slice(&one[..2]);
            }
        }
        for at in [Vec2::new(40.0, 40.0), Vec2::splat(-48.0)] {
            hold(&plan, &mut layers, Kind::Raise, at, 12.0, 60);
            finish(&mut layers).unwrap();
        }
        let mut raw = Arc::new(base.clone());
        let lie = Lie { plan: &plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now };
        let changed = lie.write_far(&base, &mut raw, IVec2::splat(-160), IVec2::splat(160));
        assert!(changed.iter().any(|s| s.wide == 256) && changed.iter().any(|s| s.wide == 512));
        let files: HashMap<IVec2, Vec<u8>> = layers.tiles.keys().map(|t| (*t, file(&plan, &layers, *t))).collect();
        let mut moved = [0; 3];
        for (s, start, k, p) in points().filter(|(.., p)| inside(*p)) {
            let one = near(&|t| files[&t].clone(), p);
            assert_eq!(raw[start + k * 2..][..2], one[..2], "height at {p}");
            assert_eq!(raw[start + all * 2 + k * 4..][..4], one[2..], "slope at {p}");
            moved[(s.wide / 512) as usize] += (raw[start + k * 2..][..2] != base[start + k * 2..][..2]) as usize;
        }
        assert!(moved.iter().all(|n| *n > 0), "{moved:?}");
        // Taken back, nothing is left of it.
        layers.sum.0.clear();
        Lie { plan: &plan, tiles: &layers.tiles, sum: &layers.sum, now: &layers.now }.write_far(&base, &mut raw, IVec2::splat(-160), IVec2::splat(160));
        assert!(*raw == base);
    }

    #[test]
    fn whoever_keeps_a_height_hears_how_much() {
        let moved = Moved { least: IVec2::new(10, 20), size: IVec2::new(3, 2), by: vec![0.0, 1.0, 2.0, 0.0, 1.0, 2.0], now: vec![5.0; 6], hand: true };
        assert_eq!(moved.at(Vec2::new(5.75, -10.25)), Some((1.5, 5.0)));
        assert_eq!(moved.at(Vec2::new(5.0, -10.0)), None, "nothing changed there");
        assert_eq!(moved.at(Vec2::new(5.75, 10.25)), None);
    }

    #[test]
    fn nobody_comes_under_the_ground() {
        assert_eq!(along(5.0, 5.0, 6.0, true), 1.0);
        assert_eq!(along(5.0, 5.0, 4.0, true), -1.0, "goes down with it");
        assert_eq!(along(5.2, 5.0, 6.0, false), 0.8000002, "in the air, and the ground comes up to the feet");
        assert_eq!(along(9.0, 5.0, 6.0, false), 0.0, "high over it");
        assert_eq!(along(5.2, 5.0, 4.0, false), 0.0, "whoever flies does not fall with it");
        assert_eq!(along(2.0, 5.0, 6.0, true), 0.0, "in a hall under the hill");
    }
}
