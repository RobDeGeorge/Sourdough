//! Trees, bushes and rocks on land in tiles: draws what `strewn.rs` says stands
//! there, with the shapes in `tiles/growing.glb` (blender/gather_growth.py).
//!
//! Near by each is a thing of its own, whole or thinned out. Further off a
//! whole square of them is one mesh of clumps, and far off of specks.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::platform::time::Instant;
use bevy::prelude::*;

use super::collision;
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::strewn::{Rule, Stands, strewn};
use super::tiles::{Behind, Land, Plan, Raw, Square, eye};
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::player::motion::Motion;
use crate::state::AppState;

const FAR: i32 = 128;
/// Metres within which each is a thing of its own, and within which there are clumps.
const EACH: f32 = 64.0;
const CLUMPS: f32 = 230.0;
/// Metres within which they can be walked into.
const SOLID: f32 = 36.0;
/// Seconds a frame for making them.
const PER_FRAME: f32 = 0.002;

/// One shape, at each of its levels: mesh, and what it is painted with.
struct Model {
    levels: [Vec<(Handle<Mesh>, Handle<Painted>)>; 4],
    /// The last two, for putting many together.
    far: [Option<Plain>; 2],
    solid: Option<Collider>,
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

#[derive(Resource)]
struct Growing {
    file: Handle<Gltf>,
    /// For each rule, the shapes of its kind. Empty until the file has come.
    models: Vec<Vec<Model>>,
    lots: HashMap<Lot, Made>,
}

pub struct GrovePlugin;

impl Plugin for GrovePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Growing>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(
                Update,
                (gather, (stand, step).chain().after(super::tiles::fall_behind)).run_if(resource_exists::<Growing>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)),
            );
    }
}

fn begin(mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>) {
    if area.def.tiles && !area.def.strewn.is_empty() {
        commands.insert_resource(Growing { file: assets.load(format!("areas/{}/tiles/growing.glb", area.id)), models: vec![], lots: default() });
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
            let mut model = Model { levels: default(), far: default(), solid: None, reach: 0.0, paint: default(), upright: true };
            for name in names {
                let Some((material, level)) = name[start.len()..].rsplit_once('.').and_then(|(m, l)| Some((m, l.parse::<usize>().ok().filter(|l| *l < 4)?))) else { continue };
                // All of the file, or none of it.
                let Some(handle) = shapes.get(&file.named_meshes[name]).and_then(|m| m.primitives.first()).map(|p| p.mesh.clone()) else { return };
                let Some(mesh) = meshes.get(&handle) else { return };
                let paint = paints
                    .entry(material.to_string())
                    .or_insert_with(|| {
                        let kind = match material {
                            "Rock" => Kind::Rock,
                            "Bark" => Kind::Bark,
                            _ => Kind::Leaf,
                        };
                        let cull_mode = if kind == Kind::Leaf { None } else { StandardMaterial::default().cull_mode };
                        painted.add(Painted {
                            base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, cull_mode, ..default() },
                            extension: PaintedLight::new(&area, kind),
                        })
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
    growing.models = all;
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
fn lots(land: &Land, plan: &Plan, raws: &Assets<Raw>, at: Vec3, origin: Origin) -> Vec<Lot> {
    let away = |s: Square| s.away(at, origin).hypot((at.y - 30.0).max(0.0));
    let half = plan.size / 2 / FAR;
    let mut all = vec![];
    for x in -half..half {
        for y in -half..half {
            let square = Square { wide: FAR, x, y };
            let fine = land.points(plan, raws, square).is_some();
            if away(square) > CLUMPS || !fine {
                all.push(Lot { square, how: How::Specks(fine) });
                continue;
            }
            for part in square.quarters().into_iter().flat_map(|q| q.quarters()) {
                all.push(Lot { square: part, how: if away(part) < EACH { How::Each } else { How::Clumps } });
            }
        }
    }
    all.sort_by(|a, b| away(a.square).total_cmp(&away(b.square)));
    all
}

/// Put up what is missing, nearest first, and take away what it replaces.
fn stand(
    mut commands: Commands,
    mut growing: ResMut<Growing>,
    origin: Res<Origin>,
    land: Res<Land>,
    area: Res<CurrentArea>,
    player: Query<&Motion>,
    plans: Res<Assets<Plan>>,
    raws: Res<Assets<Raw>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut behind: ResMut<Behind>,
) {
    let _watch = super::survey::watch("stand");
    let Some(plan) = plans.get(&land.plan) else { return };
    let growing = &mut *growing;
    if growing.models.is_empty() {
        behind.0 = true;
        return;
    }
    let at = eye(&area, &player);
    let wanted = lots(&land, plan, &raws, at, *origin);
    let began = Instant::now();
    let mut late: Vec<Lot> = vec![];
    for lot in &wanted {
        if growing.lots.contains_key(lot) {
            continue;
        }
        if began.elapsed().as_secs_f32() > PER_FRAME {
            late.push(*lot);
            continue;
        }
        // Far off the ground is only known roughly, by larger squares.
        let from = [lot.square.wide, FAR, FAR * 2].into_iter().find_map(|wide| {
            let over = lot.square.under(wide);
            Some((over, land.points(plan, &raws, over)?))
        });
        let Some((over, points)) = from else {
            late.push(*lot);
            continue;
        };
        let least = lot.square.least();
        let offset = (least - over.least()).as_vec2();
        let here = strewn(&area.def.strewn, least, lot.square.wide, |p| {
            let mut spot = points.spot(p + offset, over.wide as f32, plan.patch);
            // A step off the edge, or a crown would hang into what stands there.
            if area.def.own_ground.is_some_and(|half| (least.as_vec2() + p).abs().max_element() < half + 1.0) {
                spot.high = f32::MIN;
            }
            spot
        });
        let mut made = Made::default();
        let corner = origin.here(least);
        let corner = Vec3::new(corner.x, 0.0, corner.y);
        let mut heaps: HashMap<Handle<Painted>, Plain> = default();
        for s in &here {
            let Some(kind) = growing.models.get(s.rule).filter(|k| !k.is_empty()) else { continue };
            let which = s.own as usize % kind.len();
            let model = &kind[which];
            let mut place = place(&area.def.strewn[s.rule], model, s);
            if lot.how == How::Each {
                place.translation += corner;
                made.ones.push(One { model: (s.rule, which), at: place, level: usize::MAX, parts: vec![], solid: None });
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
            let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, heap.at)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, heap.up)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, heap.color)
                .with_inserted_indices(Indices::U32(heap.faces));
            let part = commands.spawn((InArea, Name::new("Grove"), NotShadowCaster, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_translation(corner), Visibility::default())).id();
            made.drawn.push(part);
        }
        growing.lots.insert(*lot, made);
    }
    let keep: HashSet<Lot> = wanted.iter().copied().collect();
    growing.lots.retain(|lot, made| {
        // What it gives way to may not be there yet.
        let stays = keep.contains(lot) || late.iter().any(|l| l.square.overlaps(lot.square));
        if !stays {
            made.drawn.drain(..).for_each(|e| commands.entity(e).despawn());
            made.ones.iter().flat_map(|o| o.parts.iter().chain(&o.solid)).for_each(|e| commands.entity(*e).despawn());
        }
        stays
    });
    behind.0 |= late.iter().any(|l| l.square.away(at, *origin) < CLUMPS);
}

/// The near ones: how finely each is drawn, and whether it is solid.
fn step(mut commands: Commands, mut growing: ResMut<Growing>, area: Res<CurrentArea>, player: Query<&Motion>, mut shifts: MessageReader<super::origin::Shifted>, mut turn: Local<usize>) {
    let _watch = super::survey::watch("step");
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    let at = eye(&area, &player);
    let Growing { models, lots, .. } = &mut *growing;
    *turn = turn.wrapping_add(1);
    for (k, one) in lots.values_mut().flat_map(|m| &mut m.ones).enumerate() {
        one.at.translation -= off;
        // Newly made ones now, the rest by turns.
        if one.level != usize::MAX && !(k + *turn).is_multiple_of(8) {
            continue;
        }
        let model = &models[one.model.0][one.model.1];
        let large = model.reach * one.at.scale.x;
        let away = one.at.translation.distance(at);
        let now = level(away, large, (one.level != usize::MAX).then_some(one.level));
        if now != one.level {
            one.parts.drain(..).for_each(|e| commands.entity(e).despawn());
            for (mesh, paint) in &model.levels[now] {
                let mut part = commands.spawn((InArea, Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), one.at, Visibility::default()));
                if now == 2 {
                    part.insert(NotShadowCaster);
                }
                one.parts.push(part.id());
            }
            one.level = now;
        }
        // What you would step over is not in the way.
        if away < SOLID && one.solid.is_none() && large > 0.3 {
            one.solid = model.solid.clone().map(|c| commands.spawn((InArea, RigidBody::Static, c, one.at)).id());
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
