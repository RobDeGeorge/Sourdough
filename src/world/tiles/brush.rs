//! The ground brush, a first try (docs/plans/ground-brush.md): raise and lower the land in tiles by hand. Nothing is kept.
//! What is changed lies in a layer of its own over the baked land: that comes in steps of 4 mm, and many
//! small strokes would round it to stairs. The sum of both goes into the tile in memory, where all else reads it.

use std::sync::Arc;

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::platform::time::Instant;

use super::*;

/// Metres a second in the middle of the brush.
const RATE: f32 = 1.5;
/// The steepest it makes, as metres up to a metre along: 43 degrees. Past 44 no herbs grow (`grass.rs`) and turf looks
/// painted on; past 48 nobody walks. For more height, a wider brush.
const STEEPEST: f32 = 0.94;
/// It digs no deeper than this over the sea, and piles no higher than that.
const LOWEST: f32 = 0.6;
const HIGHEST: f32 = 60.0;
/// So far it stays away from ground that is not the land's own, and from fresh water.
const OFF: f32 = 3.0;
const OFF_WATER: f32 = 6.0;
const RING: usize = 64;

/// What the hand does: `placing.rs`.
#[derive(Resource)]
pub struct Brush {
    pub on: bool,
    /// Where one points, in the world as it is now.
    pub at: Option<Vec3>,
    pub wide: f32,
    /// Up, down, or nothing.
    pub push: f32,
}

impl Default for Brush {
    fn default() -> Self {
        Self { on: false, at: None, wide: 8.0, push: 0.0 }
    }
}

/// What has been done to one tile.
struct Layer {
    /// As it was baked, and the file it came in.
    base: Arc<Vec<u8>>,
    file: AssetId<Raw>,
    /// Metres up, and how much steeper towards x and towards y, in Blender's directions.
    by: Vec<[f32; 3]>,
}

#[derive(Resource, Default)]
pub(super) struct Layers {
    tiles: HashMap<IVec2, Layer>,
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

/// One touch: where, in Blender's directions, half as wide as the brush, and metres up in its middle.
#[derive(Clone, Copy)]
struct Dab {
    at: Vec2,
    half: f32,
    up: f32,
}

impl Dab {
    /// Metres up at a place, and how much steeper it gets there. Every tile asks for its own points, rim and all, and
    /// two that share one come to the same.
    fn by(self, p: Vec2) -> [f32; 3] {
        let off = p - self.at;
        let left = 1.0 - off.length_squared() / (self.half * self.half);
        if left <= 0.0 {
            return [0.0; 3];
        }
        let steeper = off * (-4.0 * left * self.up / (self.half * self.half));
        [self.up * left * left, steeper.x, steeper.y]
    }

    fn tiles(self, tile: i32) -> impl Iterator<Item = IVec2> {
        let on = |p: Vec2| (p / tile as f32).floor().as_ivec2();
        // Whole steps wide of it: the points on a rim belong to both tiles.
        let (from, to) = (on(self.at - self.half - 0.5), on(self.at + self.half + 0.5));
        (from.x..=to.x).flat_map(move |x| (from.y..=to.y).map(move |y| IVec2::new(x, y)))
    }

    /// The points of a tile that it may reach: least and most of either way.
    fn reach(self, tile: IVec2, wide: i32, points: usize) -> [std::ops::RangeInclusive<usize>; 2] {
        let step = wide as f32 / (points - 1) as f32;
        let at = (self.at - (tile * wide).as_vec2()) / step;
        let range = |v: f32| ((v - self.half / step).ceil().max(0.0) as usize)..=((v + self.half / step).floor().clamp(-1.0, (points - 1) as f32) as i32).max(0) as usize;
        [range(at.x), range(at.y)]
    }
}

fn slope_of(raw: &[u8], all: usize, k: usize) -> Vec2 {
    let read = |o: usize| i16::from_le_bytes([raw[all * 2 + k * 4 + o], raw[all * 2 + k * 4 + o + 1]]) as f32 / 32767.0;
    let n = Vec2::new(read(0), read(2));
    -n / (1.0 - n.length_squared()).max(0.0025).sqrt()
}

impl Layer {
    fn new(file: AssetId<Raw>, raw: &Raw, all: usize) -> Self {
        Self { base: raw.0.clone(), file, by: vec![[0.0; 3]; all] }
    }

    /// The sum of the baked land and this at a point: metres up, and the slope.
    fn sum(&self, plan: &Plan, k: usize, more: [f32; 3]) -> (f32, Vec2) {
        let all = plan.points * plan.points;
        let [up, x, y] = self.by[k];
        let baked = plan.low + u16::from_le_bytes([self.base[k * 2], self.base[k * 2 + 1]]) as f32 / 65535.0 * (plan.high - plan.low);
        (baked + up + more[0], slope_of(&self.base, all, k) + Vec2::new(x + more[1], y + more[2]))
    }

    fn write(&self, plan: &Plan, raw: &mut [u8], k: usize) {
        let all = plan.points * plan.points;
        let (high, slope) = self.sum(plan, k, [0.0; 3]);
        let high = ((high - plan.low) / (plan.high - plan.low) * 65535.0).round().clamp(0.0, 65535.0) as u16;
        raw[k * 2..][..2].copy_from_slice(&high.to_le_bytes());
        let up = Vec3::new(-slope.x, -slope.y, 1.0).normalize();
        for (o, v) in [(0, up.x), (2, up.y)] {
            raw[all * 2 + k * 4 + o..][..2].copy_from_slice(&((v * 32767.0).round() as i16).to_le_bytes());
        }
    }
}

/// Lay a touch over the tiles, or none of it where it would get too steep, too low or too high.
fn lay(layers: &mut HashMap<IVec2, Layer>, plan: &Plan, dab: Dab, mut write: impl FnMut(IVec2, &Layer, &[usize])) -> bool {
    let step = plan.tile as f32 / (plan.points - 1) as f32;
    let mut all = vec![];
    for tile in dab.tiles(plan.tile) {
        // One of them is not there yet: then nothing, or a step would show at its rim.
        let Some(layer) = layers.get(&tile) else { return false };
        let [across, along] = dab.reach(tile, plan.tile, plan.points);
        for j in along {
            for i in across.clone() {
                let by = dab.by((tile * plan.tile).as_vec2() + Vec2::new(i as f32, j as f32) * step);
                if by[0] == 0.0 {
                    continue;
                }
                let k = j * plan.points + i;
                let ((_, was), (high, slope)) = (layer.sum(plan, k, [0.0; 3]), layer.sum(plan, k, by));
                if slope.length() > STEEPEST && slope.length() > was.length() || high < LOWEST || dab.up > 0.0 && high > HIGHEST {
                    return false;
                }
                all.push((tile, k, by));
            }
        }
    }
    for (tile, k, by) in &all {
        let layer = layers.get_mut(tile).expect("looked at above");
        (0..3).for_each(|n| layer.by[*k][n] += by[n]);
    }
    for tile in dab.tiles(plan.tile) {
        let points: Vec<usize> = all.iter().filter(|a| a.0 == tile).map(|a| a.1).collect();
        if !points.is_empty() {
            write(tile, &layers[&tile], &points);
        }
    }
    true
}

/// How far a body goes along when the ground under it goes from one height to another. Who stands on it stays on it. Who
/// hangs in the air is only pushed up, but never comes under it.
fn along(feet: f32, was: f32, now: f32, stands: bool) -> f32 {
    match feet - was {
        // Under it already: in a cave, or below something.
        above if above < -0.4 => 0.0,
        above if stands && above < 0.4 => now - was,
        _ => (now - feet).max(0.0),
    }
}

/// Whether the brush may work there: its middle on the map.
fn allowed(plan: &Plan, area: &CurrentArea, at: Vec2, half: f32) -> bool {
    let inside = area.def.own_ground.is_some_and(|own| at.abs().max_element() < own + OFF + half);
    let cave = [plan.hole, plan.back].iter().flatten().any(|[a, b, c, d]| at.cmpge(Vec2::new(*a, *b) - half - 12.0).all() && at.cmple(Vec2::new(*c, *d) + half + 12.0).all());
    let wet = plan.streams.iter().any(|s| s.runs(at, OFF_WATER + half)) || plan.stills.iter().any(|s| s.middle.xz().distance(at) < 6.0 + OFF_WATER + half);
    !inside && !cave && !wet && at.abs().max_element() + half < plan.size as f32 * 0.5
}

#[derive(SystemParam)]
pub(super) struct Around<'w, 's> {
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
}

#[allow(clippy::type_complexity)]
pub(super) fn paint(
    mut a: Around,
    brush: Res<Brush>,
    mut layers: ResMut<Layers>,
    mut land: ResMut<Land>,
    mut heaths: Option<ResMut<Heaths>>,
    mut player: Query<&mut Motion>,
    mut loose: Query<(Entity, &mut Transform), With<Loose>>,
) {
    let began = Instant::now();
    let _watch = crate::world::survey::watch("brush");
    let Some(plan) = a.plans.get(&land.plan) else { return };
    let layers = &mut *layers;
    // A tile that went and came again is as it was baked.
    for (tile, layer) in &mut layers.tiles {
        if let Some(handle) = land.tiles.get(tile)
            && handle.id() != layer.file
            && let Some(mut raw) = a.raws.get_mut(handle)
            && raw.0.len() == plan.points * plan.points * POINT
        {
            (layer.file, layer.base) = (handle.id(), raw.0.clone());
            let bytes = Arc::make_mut(&mut raw.0);
            (0..layer.by.len()).filter(|k| layer.by[*k][0] != 0.0).for_each(|k| layer.write(plan, bytes, k));
        }
    }
    let by = a.time.delta_secs();
    let mut worked = false;
    if let Some(at) = brush.at.filter(|_| brush.on && brush.push != 0.0) {
        let here = at.xz() - a.origin.here(IVec2::ZERO);
        let dab = Dab { at: Vec2::new(here.x, -here.y), half: brush.wide * 0.5, up: RATE * brush.push * by.min(0.05) };
        if allowed(plan, &a.area, here, dab.half) {
            for tile in dab.tiles(plan.tile) {
                if let (false, Some(handle)) = (layers.tiles.contains_key(&tile), land.tiles.get(&tile))
                    && let Some(raw) = a.raws.get(handle)
                    && raw.0.len() == plan.points * plan.points * POINT
                {
                    layers.tiles.insert(tile, Layer::new(handle.id(), raw, plan.points * plan.points));
                }
            }
            let place = |p: Vec3| p.xz() - a.origin.here(IVec2::ZERO);
            // Whoever and whatever stands there goes along.
            let high = |raws: &Assets<Raw>, p: Vec3| if place(p).distance(here) < dab.half { land.spot(plan, raws, place(p)).map(|s| s.high) } else { None };
            let feet = player.iter().next().and_then(|m| Some((m.pos.y - m.half(), high(&a.raws, m.pos)?, m.ground.is_some())));
            let lying: Vec<(Entity, f32)> = loose.iter().filter_map(|(e, t)| Some((e, high(&a.raws, t.translation)?, t.translation.y))).filter(|(_, ground, y)| (-0.3..1.5).contains(&(y - ground))).map(|(e, ground, _)| (e, ground)).collect();
            let raws = &mut a.raws;
            worked = lay(&mut layers.tiles, plan, dab, |tile, layer, points| {
                let Some(mut raw) = land.tiles.get(&tile).and_then(|h| raws.get_mut(h)) else { return };
                let bytes = Arc::make_mut(&mut raw.0);
                points.iter().for_each(|k| layer.write(plan, bytes, *k));
            });
            if worked {
                let high = |p: Vec3| land.spot(plan, &a.raws, place(p)).map(|s| s.high);
                if let (Some((feet, was, stands)), Some(mut m)) = (feet, player.iter_mut().next())
                    && let Some(now) = high(m.pos)
                {
                    m.pos.y += along(feet, was, now, stands);
                }
                for (thing, was) in lying {
                    if let Ok((_, mut t)) = loose.get_mut(thing)
                        && let Some(now) = high(t.translation)
                    {
                        t.translation.y += now - was;
                        a.commands.entity(thing).remove::<Sleeping>();
                    }
                }
                let reach = |s: &Square| {
                    let least = s.least().as_vec2();
                    (here - here.clamp(least, least + s.wide as f32)).length() < dab.half + 0.5
                };
                let on = |v: f32| (v / SMALLEST as f32).floor() as i32;
                let (from, to) = (dab.at - dab.half - 0.5, dab.at + dab.half + 0.5);
                layers.under.extend((on(from.x)..=on(to.x)).flat_map(|x| (on(from.y)..=on(to.y)).map(move |y| Square { wide: SMALLEST, x, y })));
                let under: Vec<Square> = land.drawn.keys().copied().filter(|s| s.wide <= plan.tile && reach(s)).collect();
                for s in under {
                    let left = layers.left.entry(s).or_insert_with(|| land.points(plan, &a.raws, s).and_then(|p| shadow(&p, plan, &a.area, s, &a.switches)));
                    redraw(&mut a.meshes, &a.drawn, &land, plan, &a.raws, &a.area, s, left.clone());
                    layers.held.insert(s);
                }
                for (s, part) in land.solid.iter().filter(|(s, _)| reach(s)) {
                    if let (Some(points), Ok(inner)) = (land.points(plan, &a.raws, *s), a.children.get(*part)) {
                        a.commands.entity(inner[0]).insert(solid(&points, plan.patch, s.wide as f32, Own::seen_from(&a.area, plan, *s)));
                    }
                }
            }
        }
    }

    let told = &mut layers.told;
    if worked {
        if told.let_go.take().is_some() {
            (told.after, told.holding, told.work) = default();
            told.before.clear();
        }
        told.holding.push(by * 1000.0);
        told.work.push(began.elapsed().as_secs_f32() * 1000.0);
        return;
    }
    if brush.push == 0.0 && !layers.held.is_empty() {
        // Let go: what grows there grows anew. The old stays until then.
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
            let left = shadow(&points, plan, &a.area, s, &a.switches);
            redraw(&mut a.meshes, &a.drawn, &land, plan, &a.raws, &a.area, s, left);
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
        told.before.push_back(by * 1000.0);
        if told.before.len() > 100 {
            told.before.pop_front();
        }
    }
    if let Some(since) = told.let_go {
        told.after.push(by * 1000.0);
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

/// The same mesh with new points: what draws it knows of nothing, and no picture is without ground.
#[allow(clippy::too_many_arguments)]
fn redraw(meshes: &mut Assets<Mesh>, drawn: &Query<&Mesh3d>, land: &Land, plan: &Plan, raws: &Assets<Raw>, area: &CurrentArea, s: Square, left: Option<Vec<f32>>) {
    let (Some(points), Some(mesh)) = (land.points(plan, raws, s), land.drawn.get(&s).and_then(|e| drawn.get(*e).ok())) else { return };
    if let Some(mut new) = ground(&points, plan.patch, s.wide as f32, Own::seen_from(area, plan, s)) {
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
    (brush, land, plans, raws, origin, area): (Res<Brush>, Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>, Res<CurrentArea>),
    (mut meshes, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut ring: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &mut Visibility), With<Ring>>,
    player: Query<&Motion>,
) {
    let Some(plan) = plans.get(&land.plan) else { return };
    let Ok((mesh, look, mut seen)) = ring.single_mut() else {
        if brush.on {
            let look = looks.add(StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, ..default() });
            let mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
            commands.spawn((InArea, Ring, Name::new("Brush_Ring"), Mesh3d(mesh), MeshMaterial3d(look), Transform::default(), Visibility::Hidden, NotShadowCaster, bevy::camera::visibility::NoFrustumCulling));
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
    let color = if allowed(plan, &area, at.xz() - off, half) { Color::linear_rgb(2.0, 0.95, 0.2) } else { Color::linear_rgb(2.0, 0.08, 0.04) };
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

    /// Level ground ten metres up.
    fn flat(plan: &Plan) -> Raw {
        let all = plan.points * plan.points;
        let high = ((10.0 - plan.low) / (plan.high - plan.low) * 65535.0) as u16;
        let mut raw = vec![0; all * POINT];
        (0..all).for_each(|k| raw[k * 2..][..2].copy_from_slice(&high.to_le_bytes()));
        Raw(Arc::new(raw))
    }

    /// Hold it so many pictures long at a place, over the four tiles round the middle.
    fn hold(plan: &Plan, at: Vec2, up: f32, pictures: usize) -> (HashMap<IVec2, Layer>, HashMap<IVec2, Vec<u8>>, usize) {
        let raw = flat(plan);
        let tiles = [(-1, -1), (0, -1), (-1, 0), (0, 0)].map(|(x, y)| IVec2::new(x, y));
        let mut layers: HashMap<IVec2, Layer> = tiles.iter().map(|t| (*t, Layer::new(AssetId::default(), &raw, plan.points * plan.points))).collect();
        let mut files: HashMap<IVec2, Vec<u8>> = tiles.iter().map(|t| (*t, raw.0.to_vec())).collect();
        let done = (0..pictures).filter(|_| lay(&mut layers, plan, Dab { at, half: 4.0, up }, |t, layer, points| points.iter().for_each(|k| layer.write(plan, files.get_mut(&t).unwrap(), *k)))).count();
        (layers, files, done)
    }

    #[test]
    fn two_tiles_agree_on_their_rim() {
        let plan = plan();
        let (_, files, done) = hold(&plan, Vec2::new(0.3, 40.2), 0.02, 60);
        assert_eq!(done, 60);
        let (side, all) = (plan.points, plan.points * plan.points);
        let (left, right) = (&files[&IVec2::new(-1, 0)], &files[&IVec2::new(0, 0)]);
        let mut changed = 0;
        for j in 0..side {
            let (a, b) = (j * side + side - 1, j * side);
            assert_eq!(left[a * 2..][..2], right[b * 2..][..2], "height at {j}");
            assert_eq!(left[all * 2 + a * 4..][..4], right[all * 2 + b * 4..][..4], "slope at {j}");
            changed += (left[a * 2..][..2] != flat(&plan).0[a * 2..][..2]) as usize;
        }
        assert!(changed > 10, "only {changed} points of the rim moved");
    }

    #[test]
    fn small_touches_add_up_and_the_slope_is_that_of_the_ground() {
        let plan = plan();
        let (layers, files, _) = hold(&plan, Vec2::new(40.0, 40.0), 0.001, 1000);
        let (side, all) = (plan.points, plan.points * plan.points);
        let raw = &files[&IVec2::ZERO];
        let high = |i: usize, j: usize| u16::from_le_bytes([raw[(j * side + i) * 2], raw[(j * side + i) * 2 + 1]]) as f32 / 65535.0 * 255.0 - 40.0;
        assert!((high(80, 80) - 11.0).abs() < 0.01, "{}", high(80, 80));
        for i in 73..88 {
            let there = (high(i + 1, 80) - high(i - 1, 80)) / 1.0;
            let told = slope_of(raw, all, 80 * side + i).x;
            assert!((there - told).abs() < 0.03, "{i}: {there} and {told}");
        }
        assert!(layers[&IVec2::ZERO].by[0] == [0.0; 3]);
    }

    #[test]
    fn it_stops_before_it_is_too_steep_or_too_deep() {
        let plan = plan();
        let (layers, _, done) = hold(&plan, Vec2::new(40.0, 40.0), 0.025, 2000);
        assert!(done < 2000);
        let steepest = |l: &HashMap<IVec2, Layer>| (0..plan.points * plan.points).map(|k| l[&IVec2::ZERO].sum(&plan, k, [0.0; 3]).1.length()).fold(0.0, f32::max);
        assert!((0.8..0.95).contains(&steepest(&layers)), "{}", steepest(&layers));
        let (layers, _, _) = hold(&plan, Vec2::new(40.0, 40.0), -0.025, 2000);
        assert!(steepest(&layers) < 0.95);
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

    #[test]
    fn a_tile_that_is_not_there_stops_it() {
        let plan = plan();
        assert_eq!(hold(&plan, Vec2::new(-128.0, 10.0), 0.02, 3).2, 0);
    }
}
