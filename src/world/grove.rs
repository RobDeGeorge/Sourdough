//! Trees, bushes and rocks on land in tiles: draws what `strewn.rs` says stands
//! there, with the shapes in `tiles/growing.glb` (blender/gather_growth.py).
//!
//! Near by each is a thing of its own, whole or thinned out. Further off a
//! whole square of them is one mesh of clumps, and far off of specks.

use std::sync::{Arc, LazyLock};

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::camera::{primitives::{Aabb, MeshAabb}, visibility::NoAutoAabb};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::tasks::{Task, TaskPool, futures::check_ready};

use super::collision;
use super::lights::{FarShade, SHADOW_ONLY};
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight, dressed};
use super::timber::Timber;
use super::strewn::{Rule, Stands, strewn};
use super::through::Through;
use super::tiles::{Behind, EARLY_HANDS, Kept, Land, MORE_UNSEEN, Plan, Raw, Square, eye};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::player::motion::Motion;
use crate::state::AppState;

const FAR: i32 = 128;
/// Metres within which each is a thing of its own, and within which there are clumps.
const EACH: f32 = 64.0;
/// Nothing counts as larger than this in choosing its level, metres.
const TALL: f32 = 14.0;
const CLUMPS: f32 = 230.0;
/// Metres within which they can be walked into.
const SOLID: f32 = 36.0;
/// The browser has one thread: there they are made between two pictures, for so many seconds.
const PER_FRAME: f32 = 0.002;
/// MINDTIDE_ONETHREAD does the same elsewhere, to measure one against the other.
pub(super) static ONE_THREAD: LazyLock<bool> = LazyLock::new(|| cfg!(target_arch = "wasm32") || super::survey::asked("onethread").is_some());
/// Elsewhere they grow beside the pictures, so many lots at a time.
const AT_ONCE: usize = 8;
/// Who grows them: see `hands` in tiles.rs.
static HANDS: LazyLock<TaskPool> = LazyLock::new(|| super::tiles::hands("Trees"));
/// Points handed to the graphics card in one picture; a lot that has more goes alone.
pub(super) const HANDED: usize = 60_000;

/// One shape, at each of its levels: mesh, and what it is painted with.
struct Model {
    levels: [Vec<(Handle<Mesh>, Handle<Painted>)>; 4],
    /// The last two, for putting many together.
    far: [Option<Plain>; 2],
    solid: Option<Collider>,
    /// Its thick wood, for the ship.
    wood: Timber,
    /// From where it stands to its furthest point.
    reach: f32,
    paint: Handle<Painted>,
    /// Grows upright; what does not lies as the ground does.
    upright: bool,
}

struct Plain {
    at: Vec<Vec3>,
    up: Vec<Vec3>,
    color: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

/// A square of the world with everything on it, one way or another.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Lot {
    square: Square,
    how: How,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum How {
    Each,
    Clumps,
    /// And whether the fine ground had come when it was made.
    Specks(bool),
}

struct One {
    model: (usize, usize),
    at: Transform,
    level: usize,
    parts: Vec<Entity>,
    solid: Option<Entity>,
}

#[derive(Default)]
struct Made {
    drawn: Vec<Entity>,
    ones: Vec<One>,
}

impl Made {
    fn clear(&mut self, commands: &mut Commands) {
        self.drawn.drain(..).for_each(|e| commands.entity(e).despawn());
        self.ones.drain(..).flat_map(|o| o.parts.into_iter().chain(o.solid)).for_each(|e| commands.entity(e).despawn());
    }
}

#[derive(Resource)]
pub(super) struct Growing {
    file: Handle<Gltf>,
    /// For each rule, the shapes of its kind. Empty until the file has come.
    models: Arc<Vec<Vec<Model>>>,
    lots: HashMap<Lot, Made>,
    /// Where the ground was changed by hand: they stay until the new ones are there.
    old: HashMap<Lot, Made>,
    /// What another thread is at.
    coming: HashMap<Lot, Coming>,
    /// What it needs to know, the same for every lot. None until the plan has come.
    ways: Option<Arc<Ways>>,
}

enum Coming {
    Growing(Task<Grown>),
    Ready(Grown),
}

struct Ways {
    rules: Vec<Rule>,
    plan: Plan,
    own_ground: Option<f32>,
}

/// What stands on one lot, counted from its corner, before anything of it is in the world.
#[derive(Default)]
struct Grown {
    ones: Vec<((usize, usize), Transform)>,
    heaps: Vec<(Handle<Painted>, Mesh, Option<Aabb>)>,
    points: usize,
    /// Seconds of work.
    took: f32,
    /// When it was done.
    done: Option<Instant>,
}

/// Until all of them stand for the first time: when it began, lots, seconds of work, the longest, and how long finished ones waited.
#[derive(Default)]
struct Tally {
    began: Option<Instant>,
    lots: usize,
    work: f32,
    longest: f32,
    waited: f32,
    told: bool,
}

pub struct GrovePlugin;

impl Plugin for GrovePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Growing>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(
                Update,
                (gather, (move_along, lift, stand, step).chain().after(super::tiles::fall_behind)).run_if(resource_exists::<Growing>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)),
            );
    }
}

fn begin(mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>) {
    if area.def.tiles && !area.def.strewn.is_empty() {
        commands.insert_resource(Growing { file: assets.load(format!("areas/{}/tiles/growing.glb", area.id)), models: default(), lots: default(), old: default(), coming: default(), ways: None });
    }
}

/// Sort out the shapes, once their file is here.
fn gather(mut growing: ResMut<Growing>, area: Res<CurrentArea>, files: Res<Assets<Gltf>>, shapes: Res<Assets<GltfMesh>>, meshes: Res<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
    if !growing.models.is_empty() {
        return;
    }
    let Some(file) = files.get(&growing.file) else { return };
    let mut paints: HashMap<String, Handle<Painted>> = default();
    let mut all = vec![];
    for rule in &area.def.strewn {
        let mut kind = vec![];
        for number in 1.. {
            let start = format!("{}_{number}.", rule.kind);
            let mut names: Vec<&str> = file.named_meshes.keys().map(|n| &**n).filter(|n| n.starts_with(&start)).collect();
            if names.is_empty() {
                break;
            }
            names.sort();
            let mut model = Model { levels: default(), far: default(), solid: None, wood: default(), reach: 0.0, paint: default(), upright: true };
            for name in names {
                let Some((material, level)) = name[start.len()..].rsplit_once('.').and_then(|(m, l)| Some((m, l.parse::<usize>().ok().filter(|l| *l < 4)?))) else { continue };
                // All of the file, or none of it.
                let Some(handle) = shapes.get(&file.named_meshes[name]).and_then(|m| m.primitives.first()).map(|p| p.mesh.clone()) else { return };
                let Some(mesh) = meshes.get(&handle) else { return };
                let paint = paints
                    .entry(material.to_string())
                    .or_insert_with(|| {
                        // As in a scene: "Leaf_Pine" has holes between its needles, "Leaf_Needles" has none.
                        let mut paint = dressed(material, StandardMaterial::default(), &area);
                        if material == "Rock" {
                            // Dark where the tide reaches, as the ground they lie on.
                            paint.extension = PaintedLight::tidal(&area, Kind::Rock);
                        }
                        painted.add(paint)
                    })
                    .clone();
                if level == 0 {
                    let shape = match material {
                        "Bark" => Some(SolidDef::Trunk { radius: 0.2, height: 4.0 }),
                        "Rock" => Some(SolidDef::Hull),
                        _ => None,
                    };
                    if shape.is_some() {
                        model.solid = collision::collider(shape, mesh);
                    }
                    if material == "Bark" {
                        model.wood = Timber::of(mesh);
                    }
                    model.upright &= material != "Rock";
                }
                if level >= 2 {
                    let Some(plain) = Plain::of(mesh) else {
                        error!("{name} is not made as it should be");
                        continue;
                    };
                    model.reach = plain.at.iter().map(|p| p.length()).fold(model.reach, f32::max);
                    model.far[level - 2] = Some(plain);
                    model.paint = paint.clone();
                }
                model.levels[level].push((handle, paint));
            }
            kind.push(model);
        }
        if kind.is_empty() {
            error!("nothing in growing.glb is called {}", rule.kind);
        }
        all.push(kind);
    }
    growing.models = Arc::new(all);
}

impl Plain {
    fn of(mesh: &Mesh) -> Option<Self> {
        let list = |a| Some(mesh.attribute(a)?.as_float3()?.iter().map(|v| Vec3::from(*v)).collect::<Vec<_>>());
        let color = match mesh.attribute(Mesh::ATTRIBUTE_COLOR)? {
            VertexAttributeValues::Float32x4(c) => c.clone(),
            VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| c.map(|v| v as f32 / 65535.0)).collect(),
            VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| c.map(|v| v as f32 / 255.0)).collect(),
            _ => return None,
        };
        Some(Self { at: list(Mesh::ATTRIBUTE_POSITION)?, up: list(Mesh::ATTRIBUTE_NORMAL)?, color, faces: mesh.indices()?.iter().map(|i| i as u32).collect() })
    }
}

/// Which level is right this far off, for something so large.
fn level(away: f32, large: f32, was: Option<usize>) -> usize {
    // A redwood is no finer for being high: what you see close by is its foot.
    let large = large.min(TALL);
    let ends = [5.0 + large * 1.5, 16.0 + large * 5.5];
    // It changes a little later than it would have been made, or it flickers.
    let slack = |k: usize| match was {
        Some(l) if l <= k => 1.12,
        Some(_) => 0.95,
        None => 1.0,
    };
    (0..2).find(|&k| away < ends[k] * slack(k)).unwrap_or(2)
}

/// How far off something of this size can still be made out.
fn lost(large: f32) -> f32 {
    large * 260.0
}

/// Where a thing is, from the corner of its square.
fn place(rule: &Rule, model: &Model, s: &Stands) -> Transform {
    let turn = Quat::from_rotation_y(s.turn);
    let lie = if model.upright { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Y, s.up) };
    let deep = rule.sunk * s.size;
    Transform { translation: s.at - Vec3::Y * deep, rotation: lie * turn, scale: Vec3::splat(s.size) }
}

/// Which lots there should be, seen from here.
fn lots(land: &Land, plan: &Plan, raws: &Assets<Raw>, at: Vec3, origin: Origin, through: &Through) -> Vec<Lot> {
    let away = |s: Square| s.away(at, origin).hypot((at.y - 30.0).max(0.0));
    // Through a scope the trees of its cone are things of their own as well, as far out as they look near.
    let scoped = |s: Square| {
        let half = s.wide as f32 * 0.5;
        through.looks() && through.holds_ground(origin.here(s.least()) + half, half * 1.42) && through.seems(away(s), true) < EACH
    };
    let half = plan.size / 2 / FAR;
    let mut all = vec![];
    for x in -half..half {
        for y in -half..half {
            let square = Square { wide: FAR, x, y };
            let fine = land.points(plan, raws, square).is_some();
            if !fine || away(square) > CLUMPS && !scoped(square) {
                all.push(Lot { square, how: How::Specks(fine) });
                continue;
            }
            for part in square.quarters().into_iter().flat_map(|q| q.quarters()) {
                all.push(Lot { square: part, how: if away(part) < EACH || scoped(part) { How::Each } else { How::Clumps } });
            }
        }
    }
    all.sort_by(|a, b| away(a.square).total_cmp(&away(b.square)));
    all
}

/// Everything on one lot. Knows nothing of the world as it is now, so any thread can do it.
fn grow(lot: Lot, over: Square, land: &Kept, models: &[Vec<Model>], ways: &Ways) -> Grown {
    let began = Instant::now();
    let points = land.points();
    let least = lot.square.least();
    let offset = (least - over.least()).as_vec2();
    let here = strewn(&ways.rules, least, lot.square.wide, |p| {
        let mut spot = points.spot(p + offset, over.wide as f32, ways.plan.patch);
        if ways.plan.kept_free(least.as_vec2() + p) {
            spot.high = f32::MIN;
        }
        // A step off the edge, or a crown would hang into what stands there.
        if ways.own_ground.is_some_and(|half| (least.as_vec2() + p).abs().max_element() < half + 1.0) {
            spot.high = f32::MIN;
        }
        spot
    });
    let mut grown = Grown::default();
    let mut heaps: HashMap<Handle<Painted>, Plain> = default();
    for s in &here {
        let Some(kind) = models.get(s.rule).filter(|k| !k.is_empty()) else { continue };
        let which = s.own as usize % kind.len();
        let model = &kind[which];
        // Dry rocks do not stand in a stream: `banks.rs` lays wet ones there.
        if !model.upright && ways.plan.streams.iter().any(|w| w.runs(least.as_vec2() + s.at.xz(), 0.5)) {
            continue;
        }
        let place = place(&ways.rules[s.rule], model, s);
        if lot.how == How::Each {
            grown.ones.push(((s.rule, which), place));
            continue;
        }
        // By the square and not by the thing, so that none goes while you look.
        let least_far = if lot.how == How::Clumps { EACH } else { CLUMPS };
        if lost(model.reach * s.size) < least_far {
            continue;
        }
        let Some(shape) = &model.far[(lot.how != How::Clumps) as usize] else { continue };
        let heap = heaps.entry(model.paint.clone()).or_insert_with(|| Plain { at: vec![], up: vec![], color: vec![], faces: vec![] });
        let first = heap.at.len() as u32;
        // No two quite the same green.
        let shade = if model.upright { 0.82 + (s.own % 1024) as f32 / 1024.0 * 0.36 } else { 1.0 };
        heap.at.extend(shape.at.iter().map(|p| place.transform_point(*p)));
        heap.up.extend(shape.up.iter().map(|n| place.rotation * *n));
        heap.color.extend(shape.color.iter().map(|c| [c[0] * shade, c[1] * shade, c[2] * shade, c[3]]));
        heap.faces.extend(shape.faces.iter().map(|f| f + first));
    }
    for (paint, heap) in heaps {
        grown.points += heap.at.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, heap.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, heap.up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, heap.color)
            .with_inserted_indices(Indices::U32(heap.faces));
        let size = mesh.get_aabb();
        grown.heaps.push((paint, mesh, size));
    }
    (grown.took, grown.done) = (began.elapsed().as_secs_f32(), Some(Instant::now()));
    grown
}

/// The things near by know where they are; before any new ones are put up, or those would be moved twice.
fn move_along(mut growing: ResMut<Growing>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        let growing = &mut *growing;
        growing.lots.values_mut().chain(growing.old.values_mut()).flat_map(|m| &mut m.ones).for_each(|one| one.at.translation -= off);
    }
}

/// The ground rises or sinks under them by hand: they go along until they are grown anew.
fn lift(mut growing: ResMut<Growing>, origin: Res<Origin>, mut moved: MessageReader<super::tiles::brush::Moved>, mut drawn: Query<&mut Transform>) {
    let off = origin.here(IVec2::ZERO);
    for m in moved.read() {
        let growing = &mut *growing;
        for one in growing.lots.values_mut().chain(growing.old.values_mut()).flat_map(|m| &mut m.ones) {
            let Some((by, _)) = m.at(one.at.translation.xz() - off) else { continue };
            one.at.translation.y += by;
            for part in one.parts.iter().chain(&one.solid) {
                if let Ok(mut at) = drawn.get_mut(*part) {
                    at.translation.y += by;
                }
            }
        }
    }
}

/// Have grown what is missing, nearest first, put it up when it is ready, and take away what it replaces.
fn stand(
    mut commands: Commands,
    mut growing: ResMut<Growing>,
    origin: Res<Origin>,
    land: Res<Land>,
    (area, through, state): (Res<CurrentArea>, Res<Through>, Option<Res<State<AppState>>>),
    player: Query<&Motion>,
    plans: Res<Assets<Plan>>,
    raws: Res<Assets<Raw>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut behind: ResMut<Behind>,
    mut tally: Local<Tally>,
    mut touched: Local<(u32, Option<Instant>)>,
) {
    let _watch = super::survey::watch("stand");
    let Some(plan) = plans.get(&land.plan) else { return };
    let growing = &mut *growing;
    if growing.models.is_empty() {
        behind.0 = true;
        return;
    }
    let ways = growing.ways.get_or_insert_with(|| Arc::new(Ways { rules: area.def.strewn.clone(), plan: plan.clone(), own_ground: area.def.own_ground })).clone();
    let at = eye(&area, &player);
    let wanted = lots(&land, plan, &raws, at, *origin, &through);
    if touched.0 != land.touches {
        *touched = (land.touches, (land.touches > 0).then(Instant::now));
        let under = |lot: &Lot| land.touched.iter().any(|s| s.overlaps(lot.square));
        growing.coming.retain(|lot, _| !under(lot));
        for (lot, made) in growing.lots.extract_if(|lot, _| under(lot)) {
            // Changed twice before the first was done: the older ones still stand.
            if let Some(mut twice) = growing.old.insert(lot, made) {
                twice.clear(&mut commands);
            }
        }
    }
    let began = Instant::now();
    if growing.lots.is_empty() && growing.coming.is_empty() {
        *tally = Tally { began: Some(began), ..default() };
    }
    let one_thread = *ONE_THREAD;
    let unseen = super::tiles::unseen(&state);
    let (at_once, most) = if unseen { (AT_ONCE * MORE_UNSEEN, HANDED * MORE_UNSEEN) } else { (AT_ONCE, HANDED) };
    let mut handed = 0;
    let mut late: Vec<Lot> = vec![];
    for lot in &wanted {
        if growing.lots.contains_key(lot) {
            continue;
        }
        let ready = match growing.coming.remove(lot) {
            Some(Coming::Ready(grown)) => Some(grown),
            Some(Coming::Growing(mut task)) => {
                let grown = check_ready(&mut task);
                if grown.is_none() {
                    growing.coming.insert(*lot, Coming::Growing(task));
                }
                grown
            }
            None if if one_thread { began.elapsed().as_secs_f32() > PER_FRAME } else { growing.coming.len() >= at_once } => None,
            None => {
                // Far off the ground is only known roughly, by larger squares.
                let from = [lot.square.wide, FAR, FAR * 2].into_iter().find_map(|wide| {
                    let over = lot.square.under(wide);
                    Some((over, land.keep(plan, &raws, over)?))
                });
                from.and_then(|(over, kept)| {
                    if one_thread {
                        return Some(grow(*lot, over, &kept, &growing.models, &ways));
                    }
                    let (lot, models, ways) = (*lot, growing.models.clone(), ways.clone());
                    let task = if unseen { &*EARLY_HANDS } else { &*HANDS }.spawn(async move { grow(lot, over, &kept, &models, &ways) });
                    growing.coming.insert(lot, Coming::Growing(task));
                    None
                })
            }
        };
        let Some(grown) = ready else {
            late.push(*lot);
            continue;
        };
        if !one_thread && handed > 0 && handed + grown.points > most {
            growing.coming.insert(*lot, Coming::Ready(grown));
            late.push(*lot);
            continue;
        }
        handed += grown.points;
        tally.lots += 1;
        tally.work += grown.took;
        tally.longest = tally.longest.max(grown.took);
        tally.waited = tally.waited.max(grown.done.map_or(0.0, |d| d.elapsed().as_secs_f32()));
        let corner = origin.here(lot.square.least());
        let corner = Vec3::new(corner.x, 0.0, corner.y);
        let ones = grown.ones.into_iter().map(|(model, place)| One { model, at: place.with_translation(place.translation + corner), level: usize::MAX, parts: vec![], solid: None });
        let mut made = Made { drawn: vec![], ones: ones.collect() };
        for (paint, mesh, size) in grown.heaps {
            let part = commands.spawn(((InArea, Layer::Trees), Name::new("Grove"), FarShade, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_translation(corner), Visibility::default())).id();
            // Or Bevy measures it, twice, while everybody waits.
            if let Some(size) = size {
                commands.entity(part).insert((size, NoAutoAabb));
            }
            made.drawn.push(part);
        }
        growing.lots.insert(*lot, made);
        if let Some(mut old) = growing.old.remove(lot) {
            old.clear(&mut commands);
        }
    }
    if late.is_empty() && !tally.told {
        tally.told = true;
        info!("grove: {} lots stand after {:.1} s; {:.1} s of work, the longest {:.2} s, finished ones waited {:.2} s at most", tally.lots, tally.began.map_or(0.0, |b| b.elapsed().as_secs_f32()), tally.work, tally.longest, tally.waited);
    }
    let keep: HashSet<Lot> = wanted.iter().copied().collect();
    if let Some(bare) = late.iter().filter(|l| !growing.lots.keys().any(|k| k.square.overlaps(l.square))).map(|l| l.square.away(at, *origin)).min_by(f32::total_cmp) {
        super::survey::bare(bare);
        behind.0 = true;
    }
    // Nobody waits for these any more.
    growing.coming.retain(|lot, _| keep.contains(lot));
    growing.lots.retain(|lot, made| {
        // What it gives way to may not be there yet.
        let stays = keep.contains(lot) || late.iter().any(|l| l.square.overlaps(lot.square));
        if !stays {
            made.clear(&mut commands);
        }
        stays
    });
    growing.old.retain(|lot, made| {
        let stays = keep.contains(lot);
        if !stays {
            made.clear(&mut commands);
        }
        stays
    });
    if growing.old.is_empty()
        && let Some(since) = touched.1.take()
    {
        info!("ground brush: trees stood {:.2} s after", since.elapsed().as_secs_f32());
    }
    behind.0 |= late.iter().any(|l| l.square.away(at, *origin) < CLUMPS);
}

impl Growing {
    /// The thick wood of what grows round a place, in the world.
    pub(super) fn wood(&self, place: Vec3, reach: f32) -> impl Iterator<Item = Vec4> + '_ {
        let ones = self.lots.values().flat_map(|m| &m.ones);
        ones.map(|o| (&self.models[o.model.0][o.model.1], o))
            .filter(move |(m, o)| o.at.translation.distance(place) < reach + m.reach * o.at.scale.x)
            .flat_map(move |(m, o)| m.wood.near(&o.at, place, reach))
    }
}

/// The near ones: how finely each is drawn, and whether it is solid.
fn step(mut commands: Commands, mut growing: ResMut<Growing>, area: Res<CurrentArea>, player: Query<&Motion>, through: Res<Through>, mut turn: Local<usize>) {
    let _watch = super::survey::watch("step");
    let at = eye(&area, &player);
    let Growing { models, lots, .. } = &mut *growing;
    *turn = turn.wrapping_add(1);
    for (k, one) in lots.values_mut().flat_map(|m| &mut m.ones).enumerate() {
        // Newly made ones now, the rest by turns.
        if one.level != usize::MAX && !(k + *turn).is_multiple_of(8) && !through.is_changed() {
            continue;
        }
        let model = &models[one.model.0][one.model.1];
        let large = model.reach * one.at.scale.x;
        let away = one.at.translation.distance(at);
        let was = (one.level != usize::MAX).then_some(one.level);
        let held = through.holds(one.at.translation + Vec3::Y * large * 0.5, large * 0.6);
        let now = level(through.seems(away, held), large, was);
        // Its shadow is as far off as ever.
        let far_shade = now < 2 && level(away, large, None) == 2;
        if now != one.level {
            one.parts.drain(..).for_each(|e| commands.entity(e).despawn());
            for (mesh, paint) in &model.levels[now] {
                let mut part = commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), one.at, Visibility::default()));
                match now {
                    0 => _ = part.insert(NotShadowCaster),
                    1 if !far_shade => (),
                    _ => _ = part.insert(FarShade),
                }
                one.parts.push(part.id());
            }
            // The finest throw the shadow of the next: it is drawn once more for that,
            // and nobody counts the leaves of a shadow.
            if now == 0 && !far_shade {
                for (mesh, paint) in &model.levels[1] {
                    one.parts.push(commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), one.at, SHADOW_ONLY)).id());
                }
            }
            one.level = now;
        }
        // What you would step over is not in the way.
        if away < SOLID && one.solid.is_none() && large > 0.3 {
            one.solid = model.solid.clone().map(|c| commands.spawn(((InArea, Layer::Trees), RigidBody::Static, c, one.at)).id());
        } else if away > SOLID * 1.3
            && let Some(solid) = one.solid.take()
        {
            commands.entity(solid).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_do_not_flicker() {
        // At the very edge, whichever it is now it stays.
        let edge = 5.0 + 4.0 * 1.5;
        assert_eq!(level(edge + 0.5, 4.0, Some(0)), 0);
        assert_eq!(level(edge - 0.5, 4.0, Some(1)), 1);
        assert_eq!(level(edge - 0.5, 4.0, None), 0);
        assert_eq!(level(500.0, 4.0, Some(0)), 2);
    }

    #[test]
    fn a_small_square_knows_the_large_one_over_it() {
        for (x, y) in [(5, -3), (-1, -1), (0, 7)] {
            let s = Square { wide: 32, x, y };
            let over = s.under(128);
            assert!(over.overlaps(s));
            let from = s.least() - over.least();
            assert!(from.min_element() >= 0 && from.max_element() <= 96, "{from}");
        }
    }
}
