//! What lies in and along fresh water: boulders and a flat rock to sit on round the pool, stones
//! in the banks, and stepping stones where a path goes through. Where they lie follows from the
//! stream and the paths in the land's `tiles.json`; their shapes are `assets/things/wet_stones`.

use avian3d::prelude::*;
use bevy::camera::primitives::MeshAabb;
use bevy::camera::visibility::{NoAutoAabb, VisibilityRange};
use bevy::gltf::{Gltf, GltfAssetLabel, GltfMesh};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::herbs::patchy;
use super::brook::{REACH, Still, Stream, foot};
use super::fern;
use super::heather;
use super::lights::SHADOW_ONLY;
use super::collision;
use super::origin::Origin;
use super::seats::Seat;
use super::painted::{Kind, Painted, PaintedLight};
use super::strewn::{number, share};
use super::tiles::{Land, Plan};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::state::AppState;
use crate::switches::Switches;

/// The files, in the order `Stone::kind` counts: boulders from large to small, the flat rock,
/// the stepping stones. And how far off each is still drawn.
const SHAPES: [(&str, f32); 12] = [
    ("wet-boulder-1", 220.0),
    ("wet-boulder-2", 170.0),
    ("wet-boulder-3", 170.0),
    ("wet-boulder-4", 150.0),
    ("wet-boulder-5", 100.0),
    ("wet-boulder-6", 90.0),
    ("flat-rock", 220.0),
    ("step-stone-1", 90.0),
    ("step-stone-2", 90.0),
    ("step-stone-3", 90.0),
    ("step-stone-4", 90.0),
    ("step-stone-5", 90.0),
];
const FLAT: usize = 6;
const STEPS: usize = 7;

pub struct BanksPlugin;

impl Plugin for BanksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| {
            commands.remove_resource::<Shapes>();
            commands.remove_resource::<Birches>();
        })
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, plant.run_if(resource_exists::<Birches>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, set_down.run_if(resource_exists::<Shapes>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

#[derive(Resource)]
struct Shapes(Vec<Handle<Mesh>>);

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("stream_stones") {
        let shape = |name: &str| assets.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("things/wet_stones/{name}.glb")));
        commands.insert_resource(Shapes(SHAPES.iter().map(|(name, _)| shape(name)).collect()));
    }
}

/// All of them at once, when the land's plan and every shape are here.
fn set_down(mut commands: Commands, shapes: Res<Shapes>, land: Res<Land>, plans: Res<Assets<Plan>>, area: Res<CurrentArea>, origin: Res<Origin>, switches: Res<Switches>, assets: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
    let Some(plan) = plans.get(&land.plan) else { return };
    let Some(all) = shapes.0.iter().map(|h| meshes.get(h)).collect::<Option<Vec<_>>>() else { return };
    commands.remove_resource::<Shapes>();
    if plan.streams.is_empty() {
        return;
    }
    let solid: Vec<Option<Collider>> = all.iter().map(|mesh| collision::collider(Some(SolidDef::Hull), mesh)).collect();
    let paint = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, ..default() },
        extension: PaintedLight::wet_stone(&area),
    });
    let middle = origin.here(IVec2::ZERO);
    let mut green = vec![];
    if switches.on("stream_birches") {
        let places: Vec<Green> = plan.streams.iter().flat_map(|s| birches(s, &plan.ways)).collect();
        commands.insert_resource(Birches { file: assets.load(format!("areas/{}/tiles/growing.glb", area.id)), places });
    }
    for s in &plan.streams {
        let mut stones = around(&s.pool, foot(s));
        stones.extend(along(s, &plan.ways));
        if switches.on("stream_banks") {
            stones.extend(above(s, &plan.ways));
        }
        stones.extend(s.spring.iter().flat_map(|p| shore(p, s.line.iter().find(|l| !p.holds(l.xz(), 0.0)).copied(), &plan.ways)));
        stones.extend(stepping(&s.line, &s.deep, REACH, &plan.ways, SHAPES.len() - STEPS).into_iter().map(|stone| Stone { kind: STEPS + stone.kind, ..stone }));
        info!("banks: {} stones in and by the stream", stones.len());
        if switches.on("stream_ferns") {
            green.extend(ferns(s, &plan.ways, &stones));
        }
        for stone in stones {
            let at = Transform {
                translation: stone.at + Vec3::new(middle.x, 0.0, middle.y),
                rotation: Quat::from_rotation_y(stone.turn),
                scale: Vec3::splat(stone.size),
            };
            let mut put = commands.spawn(((InArea, Layer::Rocks), Name::new(SHAPES[stone.kind].0), Mesh3d(shapes.0[stone.kind].clone()), MeshMaterial3d(paint.clone()), at, VisibilityRange::abrupt(0.0, SHAPES[stone.kind].1)));
            if let Some(solid) = solid[stone.kind].clone() {
                put.insert((RigidBody::Static, solid));
            }
            if stone.kind == FLAT {
                let mut seat = seat_on(&stone, s.pool.middle);
                seat.translation += Vec3::new(middle.x, 0.0, middle.y);
                commands.spawn(((InArea, Layer::Rocks), Name::new("flat-rock-seat"), Seat { wide: 1.1, reach: 1.85 }, seat));
            }
        }
    }
    if green.is_empty() {
        return;
    }
    let leaf = heather::paint(&area, &mut painted);
    let shapes: Vec<_> = (0..fern::KINDS)
        .map(|kind| {
            [0, 1, 2].map(|simple| {
                let mesh = fern::mesh(kind, simple);
                (mesh.get_aabb(), meshes.add(mesh))
            })
        })
        .collect();
    info!("banks: {} ferns", green.len());
    for f in green {
        let at = Transform {
            translation: f.at + Vec3::new(middle.x, 0.0, middle.y),
            rotation: Quat::from_rotation_arc(Vec3::Y, f.up) * Quat::from_rotation_y(f.turn),
            scale: Vec3::splat(f.size),
        };
        // The simplest shape throws the shadow of all of them, near by.
        let drawn = [(0, 0.0, fern::SEEN[0], false), (1, fern::SEEN[0], fern::SEEN[1], false), (2, fern::SEEN[1], fern::SEEN[2], false), (2, 0.0, 22.0, true)];
        for (simple, from, to, shadow) in drawn {
            let (size, mesh) = &shapes[f.kind][simple];
            let mut part = commands.spawn(((InArea, Layer::Plants), Mesh3d(mesh.clone()), MeshMaterial3d(leaf.clone()), at, VisibilityRange::abrupt(from, to)));
            if let Some(size) = size {
                part.insert((*size, NoAutoAabb));
            }
            if shadow { part.insert(SHADOW_ONLY) } else { part.insert(NotShadowCaster) };
        }
    }
}

/// Birches still to be planted: their shapes are those of the island's woods (`grove.rs`).
#[derive(Resource)]
struct Birches {
    file: Handle<Gltf>,
    places: Vec<Green>,
}

const BIRCHES: usize = 5;
/// How far off each way of drawing one ends.
const BIRCH_SEEN: [f32; 4] = [13.0, 46.0, 140.0, 420.0];

#[allow(clippy::too_many_arguments)]
fn plant(mut commands: Commands, birches: Res<Birches>, area: Res<CurrentArea>, origin: Res<Origin>, files: Res<Assets<Gltf>>, shapes: Res<Assets<GltfMesh>>, meshes: Res<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
    let Some(file) = files.get(&birches.file) else { return };
    let mut paint = |kind: Kind| {
        let cull_mode = if kind == Kind::Leaf { None } else { StandardMaterial::default().cull_mode };
        painted.add(Painted {
            base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, cull_mode, ..default() },
            extension: PaintedLight::new(&area, kind),
        })
    };
    // All of it, or wait.
    let mut found = vec![];
    for tree in 1..=BIRCHES {
        for (material, level) in [("Leaf_Birch", 0), ("Leaf_Birch", 1), ("Leaf_Birch", 2), ("Leaf_Birch", 3), ("Bark", 0), ("Bark", 1)] {
            let name = format!("birch_{tree}.{material}.{level}");
            let Some(shape) = file.named_meshes.get(name.as_str()) else {
                error!("nothing in growing.glb is called {name}: no birches by the stream");
                commands.remove_resource::<Birches>();
                return;
            };
            let Some(mesh) = shapes.get(shape).and_then(|m| m.primitives.first()).map(|p| p.mesh.clone()).filter(|m| meshes.contains(m)) else { return };
            found.push((tree - 1, material == "Bark", level, mesh));
        }
    }
    commands.remove_resource::<Birches>();
    let (leaf, bark) = (paint(Kind::Leaf), paint(Kind::Bark));
    let middle = origin.here(IVec2::ZERO);
    info!("banks: {} birches", birches.places.len());
    for b in &birches.places {
        let at = Transform {
            translation: b.at + Vec3::new(middle.x, 0.0, middle.y),
            rotation: Quat::from_rotation_arc(Vec3::Y, b.up) * Quat::from_rotation_y(b.turn),
            scale: Vec3::splat(b.size),
        };
        for (_, wood, level, mesh) in found.iter().filter(|f| f.0 == b.kind) {
            let paint = if *wood { &bark } else { &leaf };
            let from = if *level == 0 { 0.0 } else { BIRCH_SEEN[level - 1] };
            let mut part = commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), at, VisibilityRange::abrupt(from, BIRCH_SEEN[*level])));
            if *level != 1 {
                part.insert(NotShadowCaster);
            }
            // Near by the next simpler one throws the shadow.
            if *level == 1 {
                commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), at, VisibilityRange::abrupt(0.0, from), SHADOW_ONLY));
            }
        }
        commands.spawn(((InArea, Layer::Plants), RigidBody::Static, Collider::capsule_endpoints(0.11, Vec3::ZERO, Vec3::Y * 4.0), at));
    }
}

/// Birches on the banks below the ford, by ones, twos and threes, young ones, each leaning out over
/// the water to the light.
fn birches(s: &Stream, ways: &[Vec2]) -> Vec<Green> {
    let ford = (0..s.line.len()).min_by(|a, b| nearest(ways, s.line[*a]).total_cmp(&nearest(ways, s.line[*b])));
    let (mut all, mut i, mut n): (Vec<Green>, _, _) = (vec![], ford.unwrap_or(0) + 28, 9000);
    let mut right = true;
    loop {
        n += 1;
        // Four points to a metre. A company, then a gap, then mostly the other bank.
        let close = luck(n, 30) < 0.5;
        i += if close { 7 + (luck(n, 31) * 7.0) as usize } else { 42 + (luck(n, 31) * 40.0) as usize };
        right ^= !close && luck(n, 32) < 0.75;
        let (Some(at), Some(next), Some(deep)) = (s.line.get(i), s.line.get(i + 1), s.deep.get(i)) else { return all };
        if at.y < 0.75 {
            return all;
        }
        let side = (*next - *at).with_y(0.0).normalize_or(Vec3::X).cross(Vec3::Y);
        let k = if right { deep.len() - 1 - (n & 1) } else { n & 1 };
        let high = -deep[k];
        let out = k as f32 / (deep.len() - 1) as f32 * 2.0 * REACH - REACH;
        let place = *at + side * out + Vec3::Y * (high + 0.02);
        if !(0.25..1.4).contains(&high) || nearest(ways, place) < 2.4 {
            continue;
        }
        let lean = 0.08 + 0.17 * luck(n, 33);
        let up = (Vec3::Y - side * out.signum() * lean + (*next - *at).normalize_or_zero() * (luck(n, 34) - 0.5) * 0.12).normalize();
        all.push(Green { kind: number(n as i32, 2, 9) as usize % BIRCHES, at: place, up, turn: luck(n, 35) * std::f32::consts::TAU, size: 0.46 + 0.36 * luck(n, 36) });
    }
}

/// Metres from a place to the nearest path.
fn nearest(ways: &[Vec2], p: Vec3) -> f32 {
    ways.iter().map(|w| w.distance(p.xz())).fold(f32::MAX, f32::min)
}

/// Something green on the bank.
#[derive(Debug, Clone, Copy)]
struct Green {
    kind: usize,
    at: Vec3,
    up: Vec3,
    turn: f32,
    size: f32,
}

/// Ferns along the stream below the pool, in companies with gaps between them, on the ground beside
/// the water that `deep` knows of. Not in the path, not in a stone, not where salt water comes.
fn ferns(s: &Stream, ways: &[Vec2], stones: &[Stone]) -> Vec<Green> {
    let mut all: Vec<Green> = vec![];
    for (i, (at, deep)) in s.line.iter().zip(&s.deep).enumerate().skip(4) {
        let Some(next) = s.line.get(i + 1) else { break };
        if at.y > s.pool.middle.y - 0.01 || at.y < 0.9 {
            continue;
        }
        // The line begins in the pool, and the ledge that leads in behind the fall is no bank of it.
        let out = at.xz() - s.pool.middle.xz();
        let shore = s.pool.edge.iter().map(|e| *e - s.pool.middle.xz()).max_by(|a, b| a.normalize_or_zero().dot(out).total_cmp(&b.normalize_or_zero().dot(out)));
        if shore.is_some_and(|e| out.length() < e.length()) {
            continue;
        }
        let side = (*next - *at).with_y(0.0).normalize_or(Vec3::X).cross(Vec3::Y);
        for right in [0, 1] {
            let n = i * 2 + right + 5000;
            // Four points to a metre.
            let company = patchy(i as f32 / 17.0 + 40.0 * right as f32, 3.0, 83);
            if luck(n, 20) > 0.42 * ((company - 0.42) * 4.0).clamp(0.0, 1.0) {
                continue;
            }
            // From just above the water to where its data ends.
            let last = deep.len() - 1;
            let from_edge = (luck(n, 21) * 3.0) as usize;
            let k = if right == 1 { last - 1 - from_edge.min(last - 1) } else { 1 + from_edge };
            let high = -deep[k];
            if !(0.10..1.1).contains(&high) {
                continue;
            }
            let wide = 2.0 * REACH / last as f32;
            let place = *at + side * (k as f32 * wide - REACH) + Vec3::Y * (high - 0.02);
            let lean = (deep[k + 1] - deep[k - 1]) / (2.0 * wide);
            let up = (Vec3::Y + side * lean).normalize();
            let free = |p: Vec2, room: f32| p.distance_squared(place.xz()) > room * room;
            if ways.iter().all(|w| free(*w, 1.7)) && stones.iter().all(|p| free(p.at.xz(), 0.75)) && all.iter().all(|f| free(f.at.xz(), 0.55)) {
                all.push(Green { kind: number(n as i32, 1, 7) as usize % fern::KINDS, at: place, up: up.lerp(Vec3::Y, 0.5).normalize(), turn: luck(n, 22) * std::f32::consts::TAU, size: 0.72 + 0.55 * luck(n, 23) });
            }
        }
    }
    all
}

/// Round the pool, seen from its middle: how far round from where the fall comes down, in
/// degrees, how far out, which shape and how large. The stream goes out about opposite the fall.
const ROUND: [(f32, f32, usize, f32); 14] = [
    (34.0, 0.98, 0, 1.55),
    (49.0, 0.92, 5, 1.2),
    (58.0, 1.02, 3, 1.3),
    (70.0, 0.96, 4, 1.2),
    (81.0, 1.00, 5, 1.0),
    (98.0, 0.99, 2, 1.0),
    (111.0, 0.94, 5, 0.85),
    (132.0, 1.02, FLAT, 1.15),
    (-34.0, 0.98, 2, 1.5),
    (-54.0, 1.02, 1, 1.6),
    (-67.0, 0.93, 4, 1.1),
    (-78.0, 1.00, 5, 1.5),
    (-100.0, 1.00, 3, 1.1),
    (-128.0, 1.01, 4, 0.9),
];
/// The plainest side of each boulder, in degrees from x to z: that one looks away from the pool.
const BACK: [f32; FLAT] = [85.0, -125.0, -10.0, 110.0, -10.0, -150.0];

fn around(pool: &Still, foot: Option<Vec3>) -> Vec<Stone> {
    let Some(foot) = foot.filter(|_| !pool.edge.is_empty()) else { return vec![] };
    let middle = pool.middle.xz();
    let to = |p: Vec2| (p - middle).normalize_or(Vec2::X);
    ROUND
        .iter()
        .enumerate()
        .map(|(n, &(round, out, kind, size))| {
            let way = Vec2::from_angle(round.to_radians()).rotate(to(foot.xz()));
            let edge = pool.edge.iter().max_by(|a, b| to(**a).dot(way).total_cmp(&to(**b).dot(way))).unwrap();
            let at = middle + way * edge.distance(middle) * out;
            // The flat rock looks over the water with its long side.
            let turn = match BACK.get(kind) {
                Some(back) => back.to_radians() - way.to_angle() + (luck(n, 11) - 0.5) * 0.8,
                None => way.y.atan2(-way.x) + std::f32::consts::FRAC_PI_2,
            };
            Stone { kind, at: Vec3::new(at.x, pool.middle.y - 0.08, at.y), turn, size }
        })
        .collect()
}

/// How high the top of the flat rock lies above its origin.
const FLAT_TOP: f32 = 0.45;

/// Where one sits on the flat rock: near its edge towards the water, looking out over it.
fn seat_on(stone: &Stone, water: Vec3) -> Transform {
    let out = (water - stone.at).with_y(0.0).normalize_or(Vec3::X);
    Transform::from_translation(stone.at + out * 0.35 * stone.size + Vec3::Y * FLAT_TOP * stone.size).looking_to(out, Vec3::Y)
}

/// Small stones in both banks of the stream on the hill, from the pond down to the first fall: in twos and threes,
/// half sunk, some of them with a foot in the water.
fn above(s: &Stream, ways: &[Vec2]) -> Vec<Stone> {
    let Some(pond) = &s.spring else { return vec![] };
    let falls = s.line.windows(2).position(|w| w[0].y - w[1].y > 0.85 * w[0].distance(w[1]) && !pond.holds(w[0].xz(), 2.0)).unwrap_or(s.line.len());
    let (mut all, mut i, mut n) = (vec![], 0, 700);
    loop {
        i += if luck(n, 5) < 0.55 { 1 + (luck(n, 6) * 3.0) as usize } else { 6 + (luck(n, 6) * 15.0) as usize };
        n += 1;
        let (Some(at), Some(deep), Some(next)) = (s.line.get(i), s.deep.get(i), s.line.get(i + 1)) else { return all };
        if i + 4 > falls {
            return all;
        }
        if pond.holds(at.xz(), 0.6) {
            continue;
        }
        // Companies keep to one side for a while.
        let right = luck(n / 4, 7) < 0.5;
        let edge = if right { deep.iter().rposition(|d| *d > 0.0) } else { deep.iter().position(|d| *d > 0.0) };
        let Some(edge) = edge else { continue };
        let side = (*next - *at).with_y(0.0).normalize_or(Vec3::X).cross(Vec3::Y);
        let out = (luck(n, 10) - 0.35) * 0.55;
        let across = (edge as f32 / (deep.len() - 1) as f32 * 2.0 - 1.0) * REACH + if right { out } else { -out };
        // On the ground there, whatever the water does.
        let row = ((across / REACH + 1.0) * 0.5 * (deep.len() - 1) as f32).clamp(0.0, (deep.len() - 1) as f32);
        let k = (row as usize).min(deep.len() - 2);
        let high = -deep[k].lerp(deep[k + 1], row - k as f32);
        let size = 0.28 + 0.62 * luck(n, 9).powi(2);
        let place = *at + side * across + Vec3::Y * (high - 0.10 * size);
        if ways.iter().any(|w| w.distance(place.xz()) < 2.6) {
            continue;
        }
        all.push(Stone { kind: [5, 4, 5, 3, 4, 5][n % 6], at: place, turn: luck(n, 8) * std::f32::consts::TAU, size });
    }
}

/// Smaller ones in the banks below the pool, by ones and twos, clear of the paths.
fn along(s: &Stream, ways: &[Vec2]) -> Vec<Stone> {
    let far = s.pool.edge.iter().map(|e| e.distance(s.pool.middle.xz())).fold(0.0, f32::max) + 2.0;
    let last = s.line.iter().rposition(|p| p.distance(s.pool.middle) < far).unwrap_or(0);
    let (mut all, mut i, mut n) = (vec![], last, 100);
    loop {
        // Four points to a metre. Every third or so has a neighbour close by.
        i += if luck(n, 5) < 0.35 { 4 + (luck(n, 6) * 4.0) as usize } else { 20 + (luck(n, 6) * 26.0) as usize };
        n += 1;
        // Where it meets the salt water nothing green grows.
        let (Some(at), Some(deep), Some(next)) = (s.line.get(i), s.deep.get(i), s.line.get(i + 60)) else { return all };
        let right = luck(n, 7) < 0.5;
        let edge = if right { deep.iter().rposition(|d| *d > 0.0) } else { deep.iter().position(|d| *d > 0.0) };
        let Some(edge) = edge else { continue };
        let side = (s.line[i + 1] - *at).with_y(0.0).normalize_or(Vec3::X).cross(Vec3::Y);
        let across = (edge as f32 / (deep.len() - 1) as f32 * 2.0 - 1.0) * REACH + if right { 0.12 } else { -0.12 };
        let place = *at + side * across - Vec3::Y * 0.06;
        if ways.iter().any(|w| w.distance(place.xz()) < 2.6) || next.y <= 0.0 {
            continue;
        }
        let kind = [5, 4, 3, 5, 2, 4][n % 6];
        all.push(Stone { kind, at: place, turn: luck(n, 8) * std::f32::consts::TAU, size: 0.7 + 0.4 * luck(n, 9) });
    }
}

/// Round the pond on the hill: companies of stones with bare shore between them, more of them
/// where the water runs out, half in the water.
fn shore(pond: &Still, out: Option<Vec3>, ways: &[Vec2]) -> Vec<Stone> {
    let middle = pond.middle.xz();
    let mut all = vec![];
    for (k, edge) in pond.edge.iter().enumerate() {
        let next = pond.edge[(k + 1) % pond.edge.len()];
        for part in 0..(edge.distance(next) / 0.45).ceil().max(1.0) as usize {
            let n = 20_000 + k * 16 + part;
            let on = edge.lerp(next, luck(n, 40));
            let door = out.map_or(99.0, |o| o.xz().distance(on));
            let company = patchy(on.x / 3.1, on.y / 3.1, 29) + 0.30 * (1.0 - door / 7.0).max(0.0);
            // The very outflow stays open.
            if door < 1.7 || luck(n, 41) > ((company - 0.52) * 3.2).clamp(0.0, 0.75) {
                continue;
            }
            let at = middle + (on - middle) * (0.93 + 0.10 * luck(n, 42));
            if ways.iter().any(|w| w.distance(at) < 1.6) {
                continue;
            }
            let big = luck(n, 43) < 0.12;
            let kind = if big { [1, 2, 3][n % 3] } else { [3, 4, 5, 5][n % 4] };
            let size = if big { 0.9 + 0.5 * luck(n, 44) } else { 0.45 + 0.55 * luck(n, 44) };
            all.push(Stone { kind, at: Vec3::new(at.x, pond.middle.y - 0.05 - 0.08 * size, at.y), turn: luck(n, 45) * std::f32::consts::TAU, size });
        }
    }
    all
}

/// One stone, in the axes of the world, at the height of the water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stone {
    /// Which of the shapes.
    pub kind: usize,
    pub at: Vec3,
    pub turn: f32,
    pub size: f32,
}

/// From the middle of one to the middle of the next: a step, with nobody having to jump.
const STEP: f32 = 0.72;
/// A path further from the water than this does not go through it.
const MEETS: f32 = 1.5;

/// A number from 0 to 1 that is always the same for the same stone.
fn luck(stone: usize, what: u32) -> f32 {
    share(number(stone as i32, 0, 0xF0_2D + what))
}

/// The stones of the ford, from one bank to the other. `line` is the water's surface, `deep`
/// how deep it is at each point from `-reach` to `reach` across it, `ways` the points of the paths.
pub(super) fn stepping<const N: usize>(line: &[Vec3], deep: &[[f32; N]], reach: f32, ways: &[Vec2], kinds: usize) -> Vec<Stone> {
    let near = |p: &Vec3| ways.iter().map(|w| w.distance_squared(p.xz())).fold(f32::MAX, f32::min);
    let Some((i, off)) = line.iter().enumerate().map(|(i, p)| (i, near(p))).min_by(|a, b| a.1.total_cmp(&b.1)) else { return vec![] };
    if off > MEETS * MEETS || kinds == 0 {
        return vec![];
    }
    let Some(depth) = deep.get(i) else { return vec![] };
    let across = |n: usize| (n as f32 / (N - 1) as f32 * 2.0 - 1.0) * reach;
    let (Some(first), Some(last)) = (depth.iter().position(|d| *d > 0.0), depth.iter().rposition(|d| *d > 0.0)) else { return vec![] };
    let (from, to) = (across(first), across(last));
    // The same way round as the sheet of water in `brook.rs`.
    let along = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).with_y(0.0).normalize_or(Vec3::X);
    let side = along.cross(Vec3::Y);
    let many = ((to - from) / STEP).ceil() as usize + 1;
    (0..many)
        .map(|n| {
            let k = if many > 1 { n as f32 / (many - 1) as f32 } else { 0.5 };
            // Whoever laid them had no string to lay them by.
            let (over, down) = ((luck(n, 1) - 0.5) * 0.14, (luck(n, 2) - 0.5) * 0.34);
            Stone {
                kind: n % kinds,
                at: line[i] + side * (from + (to - from) * k + over) + along * down,
                turn: luck(n, 3) * std::f32::consts::TAU,
                size: 0.9 + 0.22 * luck(n, 4),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ford() -> (Vec<Vec3>, Vec<[f32; 14]>, Vec<Vec2>) {
        let line = (0..80).map(|i| Vec3::new(i as f32 * 0.25, 2.0 - i as f32 * 0.006, 0.0)).collect();
        // As it is on the island where the path goes through.
        let deep = vec![[-0.49, -0.37, -0.19, 0.06, 0.17, 0.23, 0.28, 0.27, 0.23, 0.17, 0.02, -0.2, -0.34, -0.48]; 80];
        (line, deep, (-6..=6).map(|k| Vec2::new(10.0, k as f32 * 1.5)).collect())
    }

    #[test]
    fn they_lead_from_bank_to_bank_a_step_apart() {
        let (line, deep, ways) = ford();
        let stones = stepping(&line, &deep, 2.6, &ways, 5);
        assert!((4..=6).contains(&stones.len()), "{stones:?}");
        for two in stones.windows(2) {
            let far = two[0].at.xz().distance(two[1].at.xz());
            assert!((0.45..0.95).contains(&far), "{far} m from one to the next");
            assert_ne!(two[0].kind, two[1].kind);
        }
        let (one, other) = (stones[0].at, stones[stones.len() - 1].at);
        assert!(one.z * other.z < 0.0 && one.z.abs().min(other.z.abs()) > 1.1, "{one} {other}");
        assert!(stones.iter().all(|s| (s.at.x - 10.0).abs() < 0.5 && (s.at.y - 1.76).abs() < 0.01), "{stones:?}");
    }

    fn pool(middle: Vec3) -> Still {
        Still { middle, rings: vec![], edge: (0..48).map(|k| middle.xz() + Vec2::from_angle(-k as f32 / 48.0 * std::f32::consts::TAU) * 6.0).collect() }
    }

    #[test]
    fn the_pool_keeps_its_fall_and_its_way_out_free() {
        let foot = Vec3::new(1.0, 2.9, 148.0);
        let stones = around(&pool(Vec3::new(3.0, 2.9, 147.0)), Some(foot));
        assert_eq!(stones.len(), ROUND.len());
        let fall = (foot.xz() - Vec2::new(3.0, 147.0)).normalize();
        for (n, stone) in stones.iter().enumerate() {
            let off = stone.at.xz() - Vec2::new(3.0, 147.0);
            assert!((5.4..6.3).contains(&off.length()), "in deep water or on land: {stone:?}");
            let round = off.normalize().dot(fall).clamp(-1.0, 1.0).acos().to_degrees();
            assert!((30.0..150.0).contains(&round), "in the way of the water: {stone:?}");
            assert!(stones[..n].iter().all(|other| other.at.distance(stone.at) > 0.9), "one in another: {stone:?}");
        }
    }

    #[test]
    fn one_sits_on_the_flat_rock_and_looks_over_the_pool() {
        let middle = Vec3::new(3.0, 2.9, 147.0);
        let stones = around(&pool(middle), Some(Vec3::new(1.0, 2.9, 148.0)));
        let rock = stones.iter().find(|s| s.kind == FLAT).unwrap();
        let seat = seat_on(rock, middle);
        assert!(seat.translation.xz().distance(rock.at.xz()) < 0.6 * rock.size, "beside the rock: {seat:?}");
        assert!(seat.forward().dot((middle - seat.translation).with_y(0.0).normalize()) > 0.99, "looks away: {seat:?}");
        assert!((0.3..0.7).contains(&(seat.translation.y - middle.y)), "{seat:?}");
    }

    #[test]
    fn the_stream_on_the_hill_has_stones_on_both_sides_and_none_in_its_middle() {
        let edge = (0..48).map(|k| Vec2::from_angle(-k as f32 / 48.0 * std::f32::consts::TAU) * 9.0 + Vec2::new(-9.0, 0.0)).collect();
        let line: Vec<Vec3> = (0..200).map(|i| Vec3::new(i as f32 * 0.25, 30.0 - i as f32 * 0.05, 0.0)).collect();
        let deep = vec![[-0.7, -0.6, -0.5, -0.3, 0.05, 0.4, 0.45, 0.45, 0.4, 0.05, -0.3, -0.5, -0.6, -0.7]; 200];
        let s = Stream { mouth: None, deep, pool: Still { middle: Vec3::new(60.0, 0.0, 0.0), edge: vec![], rings: vec![] }, spring: Some(Still { middle: Vec3::new(-9.0, 30.0, 0.0), edge, rings: vec![] }), line };
        let way = Vec2::new(25.0, 1.0);
        let all = above(&s, &[way]);
        assert!((12..90).contains(&all.len()), "{} stones", all.len());
        assert!(all.iter().any(|p| p.at.z > 0.5) && all.iter().any(|p| p.at.z < -0.5), "all on one side");
        assert!(all.iter().all(|p| p.at.z.abs() > 0.45 && p.at.xz().distance(way) > 2.5));
    }

    #[test]
    fn stones_in_the_banks_leave_the_path_free() {
        let (_, deep, ways) = ford();
        let long: Vec<Vec3> = (0..500).map(|i| Vec3::new(i as f32 * 0.25, 2.9 - i as f32 * 0.003, 0.0)).collect();
        let s = Stream { mouth: None, spring: None, deep: vec![deep[0]; long.len()], pool: pool(long[0]), line: long };
        let ways: Vec<Vec2> = ways.iter().map(|w| *w + Vec2::X * 30.0).collect();
        let stones = along(&s, &ways);
        assert!((6..=25).contains(&stones.len()), "{} stones", stones.len());
        assert!(stones.iter().all(|p| (0.9..1.9).contains(&p.at.z.abs()) && ways.iter().all(|w| w.distance(p.at.xz()) > 2.5)), "{stones:?}");
    }

    #[test]
    fn ferns_stand_on_the_banks() {
        let (_, deep, ways) = ford();
        let long: Vec<Vec3> = (0..500).map(|i| Vec3::new(i as f32 * 0.25, 2.9 - i as f32 * 0.003, 0.0)).collect();
        let s = Stream { mouth: None, spring: None, deep: vec![deep[0]; long.len()], pool: pool(long[0]), line: long };
        let ways: Vec<Vec2> = ways.iter().map(|w| *w + Vec2::X * 30.0).collect();
        let green = ferns(&s, &ways, &[]);
        assert!((25..=160).contains(&green.len()), "{} ferns", green.len());
        for f in &green {
            let water = 2.9 - f.at.x * 0.012;
            assert!(f.at.z.abs() > 1.5 && (0.05..0.5).contains(&(f.at.y - water)), "in the water or in the air: {f:?}");
            assert!(ways.iter().all(|w| w.distance(f.at.xz()) > 1.6), "in the path: {f:?}");
            // The ground rises away from the water, so its up leans to it.
            assert!(f.up.z * f.at.z <= 0.001, "{f:?}");
        }
    }

    #[test]
    fn stones_in_companies_round_a_pond() {
        let middle = Vec3::new(-87.0, 39.2, 166.0);
        let edge = (0..72).map(|k| middle.xz() + Vec2::from_angle(-k as f32 / 72.0 * std::f32::consts::TAU) * Vec2::new(16.0, 9.5)).collect();
        let pond = Still { middle, edge, rings: vec![] };
        let door = Vec3::new(-71.0, 39.2, 166.0);
        let all = shore(&pond, Some(door), &[]);
        assert!((20..140).contains(&all.len()), "{} stones", all.len());
        assert!(all.iter().all(|s| s.at.xz().distance(door.xz()) > 0.9 && (39.0..39.2).contains(&s.at.y)));
        assert!(all.iter().any(|s| s.at.x < -92.0) && all.iter().any(|s| s.at.x > -82.0));
    }

    #[test]
    fn birches_lean_over_the_water() {
        let (_, deep, ways) = ford();
        let long: Vec<Vec3> = (0..600).map(|i| Vec3::new(i as f32 * 0.25, 2.9 - i as f32 * 0.003, 0.0)).collect();
        let s = Stream { mouth: None, spring: None, deep: vec![deep[0]; long.len()], pool: pool(long[0]), line: long };
        let trees = birches(&s, &ways);
        assert!((5..=30).contains(&trees.len()), "{} birches", trees.len());
        assert!(trees.iter().any(|t| t.at.z > 0.0) && trees.iter().any(|t| t.at.z < 0.0), "all on one bank");
        for t in &trees {
            assert!(t.at.x > 15.0 && t.at.z.abs() > 2.0 && t.up.z * t.at.z < 0.0 && t.up.y > 0.94, "{t:?}");
        }
    }

    #[test]
    fn none_where_no_path_goes_through() {
        let (line, deep, _) = ford();
        assert!(stepping(&line, &deep, 2.6, &[Vec2::new(10.0, 8.0)], 5).is_empty());
        assert!(stepping(&line, &deep, 2.6, &[], 5).is_empty());
        assert!(stepping(&[], &deep, 2.6, &[Vec2::ZERO], 5).is_empty());
    }
}
