//! Thorn trees with heather round them on land in tiles. Only where: the cove's own stand
//! where their recipes say, and what they look like is for `hawthorn.rs` and `heather.rs`.
//!
//! As in `strewn.rs` the world is laid out in cells, and each may hold one heath: the place of
//! a tree and a few drifts about it. All of it follows from the number of the cell and the
//! ground there, never from a tile, so it may lie across the edge of one and no seam shows.
//!
//! There are a few shapes of each, made once while the place is built, and set down again and
//! again: turned, sized and tilted as the ground lies.

use std::sync::Arc;

use avian3d::prelude::*;
use bevy::camera::primitives::{Aabb, MeshAabb};
use bevy::camera::visibility::{NoAutoAabb, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use serde::Deserialize;

use super::heather::{self, Taken};
use super::lights::SHADOW_ONLY;
use super::origin::{Origin, frame};
use super::painted::Painted;
use super::tiles::{Kept, Land, Plan, Raw, SMALLEST, Square, eye};
use super::hawthorn;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::motion::Motion;
use crate::state::AppState;
use crate::switches::Switches;

use super::strewn::{Rule, Spot, number, share, strewn};

/// `heaths` in an area's `area.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct HeathRule {
    /// Whole metres from one to the next where they stand thickest.
    pub apart: i32,
    /// Of the places that would do, how many have one.
    pub share: f32,
    /// Of the heaths by bare rock, how many have a thorn tree in them.
    pub trees: f32,
    /// Metres above the sea, from and to: dry, and out of the high wind.
    pub high: [f32; 2],
    /// Steepest ground: metres up for each along.
    pub steep: f32,
    /// How near bare rock has to be for a thorn, in metres.
    pub rock: f32,
}

impl Default for HeathRule {
    fn default() -> Self {
        Self { apart: 40, share: 0.66, trees: 0.8, high: [3.0, 45.0], steep: 0.38, rock: 16.0 }
    }
}

/// No bush of a heath reaches further than this from its tree, whole metres.
pub(super) const REACH: i32 = 10;
/// So far round it other things that grow are looked at.
const ROUND: i32 = 12;
/// How many places in a cell are looked at.
const LOOKS: u32 = 48;
/// How uneven the ground under a drift may be, in metres: its bushes stand on one plane.
const EVEN: f32 = 0.16;
/// The most drifts to a tree.
const MOST: u32 = 3;

/// One shape set down somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stand {
    /// Which of the shapes there are.
    pub(super) kind: usize,
    /// Metres from the least corner of its cell, and its height.
    pub(super) at: Vec3,
    pub(super) turn: Quat,
    pub(super) size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Heath {
    /// Its middle, metres from the least corner of the cell.
    pub(super) at: Vec2,
    /// Not each has one: they are dear, and it is the heather that gives the colour.
    pub(super) tree: Option<Stand>,
    pub(super) drifts: Vec<Stand>,
}

/// In steps that add up exactly.
fn fine(v: f32) -> f32 {
    (v * 256.0).floor() / 256.0
}

/// The cells whose heath may reach into a square of the world.
pub(super) fn cells(rule: &HeathRule, least: IVec2, wide: i32) -> impl Iterator<Item = IVec2> + use<> {
    let apart = IVec2::splat(rule.apart.max(1));
    let (from, to) = ((least - REACH).div_euclid(apart), (least + wide + REACH - 1).div_euclid(apart));
    (from.x..=to.x).flat_map(move |x| (from.y..=to.y).map(move |z| IVec2::new(x, z)))
}

/// The plane that lies best through the ground round a spot: its height there, how it slopes, and how far off it the ground is.
fn plane(at: Vec2, reach: f32, ground: &impl Fn(Vec2) -> Spot) -> (f32, Vec2, f32) {
    const SIDES: usize = 8;
    let rim: [(Vec2, f32); SIDES] = std::array::from_fn(|k| {
        let out = Vec2::from_angle(k as f32 * std::f32::consts::TAU / SIDES as f32) * reach;
        (out, ground(at + out).high)
    });
    let middle = ground(at).high;
    let high = (middle + rim.iter().map(|r| r.1).sum::<f32>()) / (SIDES + 1) as f32;
    let slope = rim.iter().map(|(out, h)| *out * *h).sum::<Vec2>() * 2.0 / (SIDES as f32 * reach * reach);
    let off = rim.iter().map(|(out, h)| (h - high - slope.dot(*out)).abs()).fold((middle - high).abs(), f32::max);
    (high, slope, off)
}

/// What stands in one cell; `None` if nothing does. `ground` answers for metres from the cell's least
/// corner, and has to know it for `ROUND` metres past the cell, and as far as `rock`. `trees` are how many shapes there are
/// of those, `reaches` how far each shape of a drift goes, `others` what else is strewn there.
pub(super) fn heath(rule: &HeathRule, cell: IVec2, trees: usize, reaches: &[f32], others: &[Rule], ground: impl Fn(Vec2) -> Spot) -> Option<Heath> {
    const SALT: u32 = 0x4EA7_4E12;
    let own = number(cell.x, cell.y, SALT);
    let luck = |k: u32| share(number(own as i32, k as i32, SALT));
    let apart = rule.apart.max(1);
    if luck(0) >= rule.share {
        return None;
    }
    let turf = |s: &Spot| s.cover[1] >= 0.85 && s.high >= rule.high[0] && s.high <= rule.high[1];
    // What else grows there, and how much room it wants. Only what likes turf: the rest is not in the way.
    let least = IVec2::splat(-ROUND);
    let beside: std::cell::OnceCell<Vec<(Vec2, bool)>> = default();
    let clear = |p: Vec2, tall: f32, low: f32| {
        let beside = beside.get_or_init(|| {
            let others: Vec<Rule> = others.iter().map(|r| if r.on[1] > 0.1 { r.clone() } else { Rule { share: 0.0, apart: 1000.0, ..r.clone() } }).collect();
            strewn(&others, cell * apart + least, apart + ROUND * 2, |p| ground(p + least.as_vec2()))
                .into_iter()
                .map(|s| (s.at.xz() + least.as_vec2(), matches!(others[s.rule].kind.as_str(), "pine" | "birch")))
                .collect()
        });
        beside.iter().all(|(q, t)| q.distance(p) > if *t { tall } else { low })
    };
    // The best of many places in the cell, so that any land gets its heaths and none goes by a lucky number:
    // open to the wind, on a hump or by an edge where the ground falls away, and near bare rock.
    let mut best: Option<(f32, u32, Vec2, bool)> = None;
    for n in 0..LOOKS {
        let at = (Vec2::new(luck(10 + n * 2), luck(11 + n * 2)) * 0.8 + 0.1) * apart as f32;
        let at = Vec2::new(fine(at.x), fine(at.y));
        let spot = ground(at);
        // North is +x: a slope that way lies in shade.
        if !turf(&spot) || spot.up.xz().length() / spot.up.y.max(0.01) > rule.steep || spot.up.x > 0.12 {
            continue;
        }
        let round = |r: f32| (0..8).map(move |k| at + Vec2::from_angle(k as f32 * 0.785 + r) * r);
        let falls = round(10.0).map(|p| (spot.high - ground(p).high).clamp(-3.0, 3.0)).sum::<f32>() / 8.0;
        let rocky = (1..=4).any(|k| round(rule.rock * k as f32 * 0.25).any(|p| ground(p).cover[2] >= 0.35));
        let mark = falls + if rocky { 1.0 } else { 0.0 } + luck(300 + n) * 0.5;
        if best.is_none_or(|b| mark > b.0) && clear(at, 4.0, 2.0) {
            best = Some((mark, n, at, rocky));
        }
    }
    let (_, n, at, rocky) = best?;
    let luck = |k: u32| luck(1000 + n * 100 + k);
    let tree = (trees > 0 && rocky && clear(at, 5.5, 2.2) && luck(4) < rule.trees).then(|| Stand {
        kind: (luck(0) * trees as f32) as usize % trees.max(1),
        at: Vec3::new(at.x, ground(at).high, at.y),
        // They all lean from the same wind.
        turn: Quat::from_rotation_y((luck(1) - 0.5) * 0.8 - std::f32::consts::FRAC_PI_2),
        size: 0.85 + 0.35 * luck(2),
    });
    let mut drifts: Vec<Stand> = vec![];
    let mut taken: Vec<(Vec2, f32)> = vec![];
    let many = if reaches.is_empty() { 0 } else { 1 + (luck(3) * MOST as f32) as u32 };
    for d in 0..many.min(MOST) {
        // A few tries for each; where neither will do, there is one less.
        for t in 0..4 {
            let luck = |k: u32| luck(10 + (d * 4 + t) * 6 + k);
            let kind = (luck(0) * reaches.len() as f32) as usize % reaches.len();
            let size = 0.88 + 0.24 * luck(1);
            let reach = reaches[kind] * size;
            // The first at the foot of the tree, the others round about.
            let away = if d == 0 && t == 0 { if tree.is_some() { 1.2 + luck(2) } else { 0.0 } } else { 3.0 + luck(2) * 3.0 }.min(REACH as f32 - reach - 1.5);
            let p = at + Vec2::from_angle(luck(3) * std::f32::consts::TAU) * away;
            let (high, slope, off) = plane(p, reach * 0.75, &ground);
            let on_turf = (0..6).all(|k| turf(&ground(p + Vec2::from_angle(k as f32 * 1.047) * reach * 0.8))) && turf(&ground(p));
            if off > EVEN || slope.length() > rule.steep || !on_turf || !clear(p, reach + 1.8, reach + 0.6) || taken.iter().any(|(q, r)| q.distance(p) < (r + reach) * 0.75) {
                continue;
            }
            let up = Vec3::new(-slope.x, 1.0, -slope.y).normalize();
            let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(luck(4) * std::f32::consts::TAU);
            drifts.push(Stand { kind, at: Vec3::new(p.x, high - off * 0.5, p.y), turn, size });
            taken.push((p, reach));
            break;
        }
    }
    (tree.is_some() || !drifts.is_empty()).then_some(Heath { at, tree, drifts })
}

/// How far off a drift can be made out on open land, and the tree: heaths nearer than that are there.
const DRIFTS: f32 = 130.0;
/// Seconds a frame for finding out what stands where.
const PER_FRAME: f32 = 0.001;

/// A mesh to be drawn from so far to so far, and how large it is, for nobody can measure it later.
struct Part {
    mesh: Handle<Mesh>,
    size: Option<Aabb>,
    paint: Handle<Painted>,
    seen: [f32; 2],
    /// Only its shadow.
    shadow: bool,
}

impl Part {
    /// The same, but the farthest shape goes on as far as `end`.
    fn put_as_far_as(&self, commands: &mut Commands, at: Transform, last: f32, end: f32) -> Entity {
        let part = self.put(commands, at);
        if self.seen[1] >= last && !self.shadow {
            commands.entity(part).insert(VisibilityRange::abrupt(self.seen[0], end.max(last)));
        }
        part
    }

    fn put(&self, commands: &mut Commands, at: Transform) -> Entity {
        let mut part = commands.spawn(((InArea, Layer::Plants), Mesh3d(self.mesh.clone()), MeshMaterial3d(self.paint.clone()), at, VisibilityRange::abrupt(self.seen[0], self.seen[1])));
        if let Some(size) = self.size {
            part.insert((size, NoAutoAabb));
        }
        if self.shadow { part.insert(SHADOW_ONLY) } else { part.insert(NotShadowCaster) };
        part.id()
    }
}

/// The shapes, and what is known of the heaths near by.
#[derive(Resource)]
pub struct Heaths {
    rule: HeathRule,
    /// None of either where its switch is off.
    trees: Vec<(Vec<Part>, Option<Collider>)>,
    drifts: Vec<Vec<Part>>,
    /// The bushes of each drift, for the grass.
    bushes: Vec<Vec<(Vec2, f32)>>,
    /// By cell, once the ground there had come.
    known: HashMap<IVec2, Option<Arc<Heath>>>,
    up: HashMap<IVec2, Vec<Entity>>,
    /// The thorns on the open slopes, and what is there of each once its ground had come. They are in nobody's way: heaths, grass
    /// and all that is strewn never hear of them, so everything else stands as it would without.
    slopes: Vec<(Vec2, Vec<Entity>)>,
}

/// How far off a thorn on an open slope is seen: there is nothing else on it to tell how large the hill is.
const SLOPES: f32 = 300.0;

/// How one of them stands. `at` is in the world, and so is the answer.
pub(super) fn on_slope(n: usize, at: Vec2, spot: &Spot) -> Stand {
    let own = number(n as i32, 0, 0x7403_4E51);
    let luck = |k: i32| share(number(own as i32, k, 0x7403_4E51));
    // As deep as the ground falls away under the lower side of the bole.
    let falls = spot.up.xz().length() / spot.up.y.max(0.1) * 0.15;
    Stand {
        kind: n % hawthorn::KINDS,
        at: Vec3::new(at.x, spot.high - falls, at.y),
        // The same wind as for the others.
        turn: Quat::from_rotation_y((luck(1) - 0.5) * 0.8 - std::f32::consts::FRAC_PI_2),
        size: 0.85 + 0.35 * luck(2),
    }
}

/// What one has to have to find out what stands somewhere.
pub(super) struct Sower<'a> {
    pub(super) land: &'a Land,
    pub(super) plan: &'a Plan,
    pub(super) raws: &'a Assets<Raw>,
    pub(super) area: &'a CurrentArea,
}

/// The ground under a cell and round it, from the squares `keep` hands out. None if one of them is still on its way.
pub(super) fn ground(rule: &HeathRule, cell: IVec2, plan: &Plan, own: Option<f32>, keep: impl Fn(Square) -> Option<Kept>) -> Option<impl Fn(Vec2) -> Spot> {
    let apart = rule.apart.max(1);
    let least = cell * apart;
    // Rock is looked for that far too.
    let round = ROUND.max(rule.rock.ceil() as i32);
    let (from, to) = ((least - round - 1).div_euclid(IVec2::splat(SMALLEST)), (least + apart + round + 1).div_euclid(IVec2::splat(SMALLEST)));
    let mut kept: Vec<(IVec2, Option<Kept>)> = vec![];
    for x in from.x..=to.x {
        for z in from.y..=to.y {
            let s = Square { wide: SMALLEST, x, y: -z - 1 };
            // Past the edge of the map there is nothing to wait for.
            let here = if Land::on_map(plan, s) { Some(keep(s)?) } else { None };
            kept.push((IVec2::new(x, z), here));
        }
    }
    let (low, high) = (from * SMALLEST, (to + 1) * SMALLEST);
    let wet: Vec<Vec3> = plan.streams.iter().flat_map(|s| s.wet(1.5)).filter(|w| w.xy().cmpge(low.as_vec2() - w.z).all() && w.xy().cmple(high.as_vec2() + w.z).all()).collect();
    Some(move |p: Vec2| {
        let nothing = Spot { high: -1000.0, up: Vec3::Y, cover: [0.0; 3] };
        let whole = p.floor();
        let there = least + whole.as_ivec2();
        let world = there.as_vec2() + (p - whole);
        // What was set into the land has its own, and nothing may lie across its edge: the two grounds are not quite level.
        if own.is_some_and(|half| world.abs().max_element() < half + 3.0) || plan.kept_free(world) || wet.iter().any(|w| w.xy().distance_squared(world) < w.z * w.z) {
            return nothing;
        }
        let which = there.div_euclid(IVec2::splat(SMALLEST));
        let Some((_, Some(kept))) = kept.iter().find(|k| k.0 == which) else { return nothing };
        kept.points().spot((there - which * SMALLEST).as_vec2() + (p - whole), SMALLEST as f32, plan.patch)
    })
}

/// Every bush that may reach into a square, in the numbers patterns are made with, and half its width.
/// `None` as soon as one of the cells is not known yet.
fn bushes(rule: &HeathRule, shapes: &[Vec<(Vec2, f32)>], least: IVec2, wide: i32, mut known: impl FnMut(IVec2) -> Option<Option<Arc<Heath>>>) -> Option<Vec<(Vec2, f32)>> {
    let mut all = vec![];
    for cell in cells(rule, least, wide) {
        let Some(heath) = known(cell)? else { continue };
        let corner = frame(least) + (cell * rule.apart.max(1) - least).as_vec2();
        for d in &heath.drifts {
            let foot = |p: Vec2| (d.turn * Vec3::new(p.x, 0.0, p.y) * d.size + d.at).xz() + corner;
            all.extend(shapes[d.kind].iter().map(|(p, half)| (foot(*p), half * d.size)));
        }
    }
    Some(all)
}

/// Whether a place in the world is on a square or so far beside it.
fn within(s: Square, at: Vec2, beside: f32) -> bool {
    let p = at - s.least().as_vec2();
    p.min_element() >= -beside && p.max_element() <= s.wide as f32 + beside
}

impl Heaths {
    /// What stands in a cell; the outer none is for not knowing yet.
    fn look(&mut self, sower: &Sower, cell: IVec2) -> Option<Option<Arc<Heath>>> {
        if let Some(known) = self.known.get(&cell) {
            return Some(known.clone());
        }
        let ground = ground(&self.rule, cell, sower.plan, sower.area.def.own_ground, |s| sower.land.keep(sower.plan, sower.raws, s))?;
        let found = heath(&self.rule, cell, hawthorn::KINDS, &heather::REACHES, &sower.area.def.strewn, ground).map(Arc::new);
        self.known.insert(cell, found.clone());
        Some(found)
    }

    /// The ground of these was changed by hand: whatever stands on it or looked at it is found anew.
    /// All that stands on these squares.
    pub(super) fn on(&self, squares: &[Square]) -> impl Iterator<Item = Entity> {
        let cells: std::collections::HashSet<IVec2> = squares.iter().flat_map(|s| cells(&self.rule, s.least(), s.wide)).collect();
        let slopes: Vec<Entity> = self.slopes.iter().filter(|(at, _)| squares.iter().any(|s| within(*s, *at, 0.0))).flat_map(|(_, up)| up.iter().copied()).collect();
        cells.into_iter().filter_map(|cell| self.up.get(&cell)).flatten().copied().chain(slopes)
    }

    pub(super) fn forget(&mut self, squares: &[Square], commands: &mut Commands) {
        let round = ROUND.max(self.rule.rock.ceil() as i32) + 1;
        for cell in squares.iter().flat_map(|s| cells(&self.rule, s.least() - round, s.wide + 2 * round)).collect::<Vec<_>>() {
            self.known.remove(&cell);
            self.up.remove(&cell).into_iter().flatten().for_each(|e| commands.entity(e).despawn());
        }
        for (at, up) in &mut self.slopes {
            if squares.iter().any(|s| within(*s, *at, 1.0)) {
                up.drain(..).for_each(|e| commands.entity(e).despawn());
            }
        }
    }

    /// Where the grass of a square has to make way; none if that is not known yet.
    pub(super) fn taken(&mut self, sower: &Sower, s: Square) -> Option<Taken> {
        // Nothing takes root in running water either.
        let corner = frame(s.least()) - s.least().as_vec2();
        let near = |w: Vec3| (w.xy() - s.least().as_vec2()).cmpge(Vec2::splat(-3.0)).all() && (w.xy() - s.least().as_vec2()).cmple(Vec2::splat(s.wide as f32 + 3.0)).all();
        let water: Vec<(Vec2, f32)> = sower.plan.streams.iter().flat_map(|w| w.bare()).filter(|w| near(*w)).map(|w| (w.xy() + corner, w.z)).collect();
        if self.drifts.is_empty() {
            return Some(Taken::by(water.into_iter()));
        }
        let (rule, shapes) = (self.rule.clone(), std::mem::take(&mut self.bushes));
        let all = bushes(&rule, &shapes, s.least(), s.wide, |cell| self.look(sower, cell));
        self.bushes = shapes;
        Some(Taken::by(all?.into_iter().chain(water)))
    }
}

pub struct HeathPlugin;

impl Plugin for HeathPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Heaths>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(
                Update,
                stand.after(super::tiles::fall_behind).run_if(resource_exists::<Heaths>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)),
            );
    }
}

/// All the shapes, before anybody arrives.
fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, mut meshes: ResMut<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
    let Some(rule) = area.def.heaths.clone().filter(|_| area.def.tiles) else { return };
    let began = Instant::now();
    let mut part = |mesh: Mesh, paint: &Handle<Painted>, seen: [f32; 2], shadow: bool| Part { size: mesh.get_aabb(), mesh: meshes.add(mesh), paint: paint.clone(), seen, shadow };
    let mut all = Heaths { rule, trees: vec![], drifts: vec![], bushes: vec![], known: default(), up: default(), slopes: vec![] };
    if switches.on("hawthorn") {
        let recipe = &area.recipes.hawthorn;
        let [leaf, bark] = hawthorn::paints(&area, &mut painted);
        let [near, middling, far] = recipe.seen;
        let ends = [0.0, near, middling.max(near), far.max(middling).max(near)];
        for kind in 0..hawthorn::KINDS {
            let model = hawthorn::model(kind, recipe);
            let mut parts = vec![part(model.wood, &bark, [0.0, ends[1]], false)];
            for (simple, mesh) in model.leaves.into_iter().enumerate() {
                let drawn = part(mesh, &leaf, [ends[simple], ends[simple + 1]], false);
                if simple == 1 && recipe.shadow {
                    parts.push(Part { mesh: drawn.mesh.clone(), size: drawn.size, paint: leaf.clone(), seen: [0.0, ends[2]], shadow: true });
                }
                parts.push(drawn);
            }
            all.trees.push((parts, model.solid));
        }
        // The places are the island's.
        if switches.on("slope_thorns") && area.id == "island_cove" {
            all.slopes = recipe.slopes.iter().map(|p| (Vec2::from_array(*p), vec![])).collect();
        }
    }
    if switches.on("heather") {
        let recipe = &area.recipes.heather;
        let leaf = heather::paint(&area, &mut painted);
        let [near, middling, _] = recipe.seen;
        let ends = [0.0, near, middling.max(near), heather::PATCH.max(middling).max(near), DRIFTS];
        for kind in 0..heather::REACHES.len() {
            let pattern = heather::pattern(kind, recipe);
            let mut parts = vec![];
            for (simple, mesh) in pattern.meshes.into_iter().enumerate() {
                let drawn = part(mesh, &leaf, [ends[simple], ends[simple + 1].max(ends[simple])], false);
                if simple == 2 && recipe.shadow {
                    parts.push(Part { mesh: drawn.mesh.clone(), size: drawn.size, paint: leaf.clone(), seen: [0.0, ends[2]], shadow: true });
                }
                parts.push(drawn);
            }
            all.drifts.push(parts);
            all.bushes.push(pattern.bushes);
        }
    }
    info!("heaths: {} trees and {} drifts to set down, made in {:.0} ms", all.trees.len(), all.drifts.len(), began.elapsed().as_secs_f32() * 1000.0);
    commands.insert_resource(all);
}

/// Put up the heaths that can be seen from here, nearest first, and take away those far behind.
fn stand(origin: Res<Origin>, mut commands: Commands, mut heaths: ResMut<Heaths>, land: Res<Land>, area: Res<CurrentArea>, player: Query<&Motion>, plans: Res<Assets<Plan>>, raws: Res<Assets<Raw>>) {
    let _watch = super::survey::watch("heaths");
    let Some(plan) = plans.get(&land.plan) else { return };
    let heaths = &mut *heaths;
    let far = if heaths.trees.is_empty() { DRIFTS } else { area.recipes.hawthorn.seen[2].max(DRIFTS) };
    let apart = heaths.rule.apart.max(1);
    let at = eye(&area, &player);
    // From its middle; a heath lies within that and `REACH`.
    let half = Vec2::splat(apart as f32 * 0.5);
    let away = |cell: IVec2| (origin.here(cell * apart) + half - at.xz()).length() - half.length() - REACH as f32;
    heaths.up.retain(|cell, parts| {
        let stays = away(*cell) < far * 1.1;
        if !stays {
            parts.drain(..).for_each(|e| commands.entity(e).despawn());
        }
        stays
    });
    heaths.known.retain(|cell, _| away(*cell) < far * 1.5);
    let here = origin.square(at.xz(), apart);
    let round = (far + REACH as f32) as i32 / apart + 2;
    let mut missing: Vec<IVec2> = (-round..=round)
        .flat_map(|x| (-round..=round).map(move |z| here + IVec2::new(x, z)))
        .filter(|cell| away(*cell) < far && !heaths.up.contains_key(cell))
        .collect();
    missing.sort_by(|a, b| away(*a).total_cmp(&away(*b)));
    let sower = Sower { land: &land, plan, raws: &raws, area: &area };
    let began = Instant::now();
    for cell in missing {
        if began.elapsed().as_secs_f32() > PER_FRAME {
            break;
        }
        let Some(found) = heaths.look(&sower, cell) else { continue };
        let mut parts = vec![];
        if let Some(heath) = found {
            let corner = origin.here(cell * apart);
            let place = |s: &Stand| Transform { translation: s.at + Vec3::new(corner.x, 0.0, corner.y), rotation: s.turn, scale: Vec3::splat(s.size) };
            if let Some((tree, (shapes, solid))) = heath.tree.as_ref().and_then(|t| Some((t, heaths.trees.get(t.kind)?))) {
                let at = place(tree);
                parts.extend(shapes.iter().map(|p| p.put(&mut commands, at)));
                parts.extend(solid.clone().map(|solid| commands.spawn(((InArea, Layer::Plants), RigidBody::Static, solid, at)).id()));
            }
            let middle = (cell * apart).as_vec2() + heath.at;
            let drifts: Vec<IVec2> = heath.drifts.iter().map(|d| ((cell * apart).as_vec2() + d.at.xz()).round().as_ivec2()).collect();
            debug!("heath at {:.0} {:.0}: drifts {drifts:?}, tree {}", middle.x, middle.y, heath.tree.is_some());
            for d in &heath.drifts {
                if let Some(shapes) = heaths.drifts.get(d.kind) {
                    parts.extend(shapes.iter().map(|p| p.put(&mut commands, place(d))));
                }
            }
        }
        heaths.up.insert(cell, parts);
    }
    let here = origin.here(IVec2::ZERO);
    let last = area.recipes.hawthorn.seen[2];
    for (n, (p, up)) in heaths.slopes.iter_mut().enumerate().filter(|(_, (_, up))| up.is_empty()) {
        if (*p + here).distance(at.xz()) > SLOPES * 1.1 {
            continue;
        }
        let Some(spot) = land.spot(plan, &raws, *p) else { continue };
        let tree = on_slope(n, *p, &spot);
        let Some((shapes, solid)) = heaths.trees.get(tree.kind) else { continue };
        let at = Transform { translation: tree.at + Vec3::new(here.x, 0.0, here.y), rotation: tree.turn, scale: Vec3::splat(tree.size) };
        up.extend(shapes.iter().map(|part| part.put_as_far_as(&mut commands, at, last, SLOPES)));
        up.extend(solid.clone().map(|solid| commands.spawn(((InArea, Layer::Plants), RigidBody::Static, solid, at)).id()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREES: usize = 6;
    const REACHES: [f32; 4] = [2.4, 1.4, 2.0, 1.6];

    /// Rolling turf with bands of rock, told by the place in the world.
    fn land(p: Vec2) -> Spot {
        let high = |p: Vec2| 14.0 + (p.x / 31.0).sin() * 3.0 + (p.y / 43.0).cos() * 2.5;
        let up = Vec3::new(high(p - Vec2::X) - high(p + Vec2::X), 2.0, high(p - Vec2::Y) - high(p + Vec2::Y)).normalize();
        let rock = ((p.x * 0.6 + p.y).rem_euclid(26.0) < 6.0) as u8 as f32;
        Spot { high: high(p), up, cover: [0.0, 1.0 - rock, rock] }
    }

    fn here(rule: &HeathRule, cell: IVec2, others: &[Rule]) -> Option<Heath> {
        let least = (cell * rule.apart).as_vec2();
        heath(rule, cell, TREES, &REACHES, others, |p| land(least + p))
    }

    fn pines() -> Rule {
        Rule { kind: "pine".into(), apart: 5.0, share: 0.5, on: [0.0, 1.0, 0.0], high: [2.0, 60.0], steep: 0.6, least_steep: 0.0, size: [0.75, 1.3], sunk: 0.0, groves: 60.0, within: None, without: vec![] }
    }

    /// Every heath of a stretch of land, with where its tree is in the world.
    fn all(rule: &HeathRule, others: &[Rule]) -> Vec<(Vec2, Heath)> {
        (-12..12).flat_map(|x| (-12..12).map(move |z| IVec2::new(x, z))).filter_map(|c| here(rule, c, others).map(|h| ((c * rule.apart).as_vec2(), h))).collect()
    }

    #[test]
    fn it_is_the_same_whichever_square_asks() {
        let rule = HeathRule::default();
        // Two squares beside each other, and one over both: every heath that reaches into one of them is found from it.
        for (x, z) in [(0, 0), (-64, 96), (-32, -32), (1000 * 32, -777 * 32)] {
            let at = IVec2::new(x, z);
            let [a, b, both]: [Vec<IVec2>; 3] = [(at, 32), (at + IVec2::new(32, 0), 32), (at, 64)].map(|(least, wide)| cells(&rule, least, wide).collect());
            assert!(a.iter().chain(&b).all(|c| both.contains(c)));
            for c in &both {
                let Some(h) = here(&rule, *c, &[]) else { continue };
                assert_eq!(Some(&h), here(&rule, *c, &[]).as_ref());
                for s in h.drifts.iter().chain(&h.tree) {
                    let p = (*c * rule.apart).as_vec2() + s.at.xz();
                    // Widest it can be: a drift, or the crown and what lies under it.
                    let r = 2.4 * 1.12;
                    let touches = |least: IVec2| (p + r).cmpgt(least.as_vec2()).all() && (p - r).cmplt(least.as_vec2() + 32.0).all();
                    assert!(!touches(at) || a.contains(c), "{c} reaches into the first square unseen");
                    assert!(!touches(at + IVec2::new(32, 0)) || b.contains(c), "{c} reaches into the second square unseen");
                }
            }
        }
    }

    #[test]
    fn nothing_reaches_further_than_it_says() {
        for (_, h) in all(&HeathRule::default(), &[]) {
            for d in &h.drifts {
                let far = d.at.xz().distance(h.at) + REACHES[d.kind] * d.size;
                assert!(far <= REACH as f32, "{far}");
            }
        }
    }

    #[test]
    fn grass_makes_way_alike_on_both_sides_of_an_edge() {
        let rule = HeathRule::default();
        // One shape for all, wide enough to reach over any edge near by.
        let shapes: Vec<Vec<(Vec2, f32)>> = REACHES.iter().map(|r| (0..12).map(|k| (Vec2::from_angle(k as f32 * 0.52) * *r, 0.6)).chain([(Vec2::ZERO, 0.7)]).collect()).collect();
        let look = |cell: IVec2| Some(here(&rule, cell, &[]).map(Arc::new));
        let mut over = 0;
        for x in -8..8 {
            for z in -8..8 {
                let least = IVec2::new(x, z) * SMALLEST;
                let of = |least| Taken::by(bushes(&rule, &shapes, least, SMALLEST, look).unwrap().into_iter());
                let (left, right) = (of(least), of(least + IVec2::X * SMALLEST));
                // Along their common edge both say the same.
                for k in 0..=64 {
                    let p = least.as_vec2() + Vec2::new(SMALLEST as f32, k as f32 * 0.5);
                    let [a, b] = [&left, &right].map(|t| t.room(Vec3::new(p.x, 0.0, p.y)));
                    assert_eq!(a, b, "at {p}");
                    over += (a < 1.0) as usize;
                }
            }
        }
        assert!(over > 10, "no bush lay on any edge: nothing was tried");
        assert!(bushes(&rule, &shapes, IVec2::ZERO, SMALLEST, |_| None).is_none(), "it has to wait for the ground");
    }

    #[test]
    fn about_as_many_as_on_the_headland() {
        let found = all(&HeathRule::default(), &[pines()]);
        let drifts: usize = found.iter().map(|h| h.1.drifts.len()).sum();
        // The cove has 6 trees and 9 drifts on 120 m by 120 m.
        let coves = (24.0f32 * HeathRule::default().apart as f32 / 120.0).powi(2);
        let trees = found.iter().filter(|h| h.1.tree.is_some()).count();
        println!("{} heaths, {trees} trees and {drifts} drifts on land for {coves} coves", found.len());
        assert!((0.5..4.0).contains(&(trees as f32 / coves)), "{trees} trees");
        assert!((1.5..11.0).contains(&(drifts as f32 / coves)), "{drifts} drifts");
        assert!((0..TREES).all(|k| found.iter().any(|h| h.1.tree.is_some_and(|t| t.kind == k))));
    }

    #[test]
    fn they_stand_dry_and_sunny_by_the_rock_and_on_the_ground() {
        let rule = HeathRule::default();
        for (corner, h) in all(&rule, &[]) {
            let p = corner + h.at;
            let spot = land(p);
            assert!(h.tree.is_none_or(|t| (spot.high - t.at.y).abs() < 0.01) && spot.cover[1] == 1.0 && spot.up.x <= 0.121);
            assert!(h.tree.is_none() || (0..720).any(|k| land(p + Vec2::from_angle(k as f32 * 0.0175) * (k % 17) as f32).cover[2] > 0.5), "no rock near {p}");
            for d in &h.drifts {
                for k in 0..8 {
                    let out = d.turn * Vec3::from((Vec2::from_angle(k as f32 * 0.785) * REACHES[d.kind] * d.size * 0.75, 0.0)).xzy();
                    let foot = d.at + out;
                    assert!((land(corner + foot.xz()).high - foot.y).abs() < 0.3, "a drift hangs over the ground");
                }
            }
        }
        let bare = |high: f32, up: Vec3, cover: [f32; 3]| (0..400).filter_map(|k| heath(&rule, IVec2::new(k, 3), TREES, &REACHES, &[], |_| Spot { high, up, cover })).count();
        assert_eq!(bare(1.0, Vec3::Y, [0.0, 0.9, 0.4]), 0, "by the water");
        let far = |k| heath(&rule, IVec2::new(k, 3), TREES, &REACHES, &[], |_| Spot { high: 20.0, up: Vec3::Y, cover: [0.0, 1.0, 0.0] });
        assert!((0..400).filter_map(far).all(|h| h.tree.is_none() && !h.drifts.is_empty()), "a thorn far from any rock");
        assert_eq!(bare(20.0, Vec3::new(0.3, 0.95, 0.0), [0.0, 0.9, 0.4]), 0, "in the shade");
        assert!(bare(20.0, Vec3::Y, [0.0, 0.9, 0.4]) > 150);
    }

    #[test]
    fn they_leave_room_for_the_pines() {
        let (rule, others) = (HeathRule::default(), [pines()]);
        let mut seen = 0;
        for (corner, h) in all(&rule, &others) {
            let least = corner.as_ivec2() - 16;
            let trees = strewn(&others, least, rule.apart + 32, |p| land(least.as_vec2() + p));
            for t in &trees {
                let t = t.at.xz() - 16.0;
                assert!(t.distance(h.at) > if h.tree.is_some() { 5.4 } else { 3.9 });
                assert!(h.drifts.iter().all(|d| t.distance(d.at.xz()) > REACHES[d.kind] * d.size + 1.7));
            }
            seen += trees.len();
        }
        assert!(seen > 100);
    }
}
