//! What lies in and along fresh water: boulders and a flat rock to sit on round the pool, stones
//! in the banks, and stepping stones where a path goes through. Where they lie follows from the
//! stream and the paths in the land's `tiles.json`; their shapes are `assets/things/wet_stones`.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

use super::brook::{REACH, Still, Stream, foot};
use super::collision;
use super::origin::Origin;
use super::painted::{Painted, PaintedLight};
use super::strewn::{number, share};
use super::tiles::{Land, Plan};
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
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Shapes>())
            .add_systems(OnEnter(AppState::Building), begin)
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
fn set_down(mut commands: Commands, shapes: Res<Shapes>, land: Res<Land>, plans: Res<Assets<Plan>>, area: Res<CurrentArea>, origin: Res<Origin>, meshes: Res<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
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
    for s in &plan.streams {
        let mut stones = around(&s.pool, foot(s));
        stones.extend(along(s, &plan.ways));
        stones.extend(stepping(&s.line, &s.deep, REACH, &plan.ways, SHAPES.len() - STEPS).into_iter().map(|stone| Stone { kind: STEPS + stone.kind, ..stone }));
        info!("banks: {} stones in and by the stream", stones.len());
        for stone in stones {
            let at = Transform {
                translation: stone.at + Vec3::new(middle.x, 0.0, middle.y),
                rotation: Quat::from_rotation_y(stone.turn),
                scale: Vec3::splat(stone.size),
            };
            let mut put = commands.spawn((InArea, Name::new(SHAPES[stone.kind].0), Mesh3d(shapes.0[stone.kind].clone()), MeshMaterial3d(paint.clone()), at, VisibilityRange::abrupt(0.0, SHAPES[stone.kind].1)));
            if let Some(solid) = solid[stone.kind].clone() {
                put.insert((RigidBody::Static, solid));
            }
        }
    }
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

/// Smaller ones in the banks below the pool, by ones and twos, clear of the paths.
fn along(s: &Stream, ways: &[Vec2]) -> Vec<Stone> {
    let far = s.pool.edge.iter().map(|e| e.distance(s.pool.middle.xz())).fold(0.0, f32::max) + 2.0;
    let last = s.line.iter().rposition(|p| p.distance(s.pool.middle) < far).unwrap_or(0);
    let (mut all, mut i, mut n) = (vec![], last, 100);
    loop {
        // Four points to a metre. Every third or so has a neighbour close by.
        i += if luck(n, 5) < 0.35 { 4 + (luck(n, 6) * 4.0) as usize } else { 22 + (luck(n, 6) * 34.0) as usize };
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
        Still { middle, edge: (0..48).map(|k| middle.xz() + Vec2::from_angle(-k as f32 / 48.0 * std::f32::consts::TAU) * 6.0).collect() }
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
    fn stones_in_the_banks_leave_the_path_free() {
        let (_, deep, ways) = ford();
        let long: Vec<Vec3> = (0..500).map(|i| Vec3::new(i as f32 * 0.25, 2.9 - i as f32 * 0.003, 0.0)).collect();
        let s = Stream { deep: vec![deep[0]; long.len()], pool: pool(long[0]), line: long };
        let ways: Vec<Vec2> = ways.iter().map(|w| *w + Vec2::X * 30.0).collect();
        let stones = along(&s, &ways);
        assert!((6..=25).contains(&stones.len()), "{} stones", stones.len());
        assert!(stones.iter().all(|p| (0.9..1.9).contains(&p.at.z.abs()) && ways.iter().all(|w| w.distance(p.at.xz()) > 2.5)), "{stones:?}");
    }

    #[test]
    fn none_where_no_path_goes_through() {
        let (line, deep, _) = ford();
        assert!(stepping(&line, &deep, 2.6, &[Vec2::new(10.0, 8.0)], 5).is_empty());
        assert!(stepping(&line, &deep, 2.6, &[], 5).is_empty());
        assert!(stepping(&[], &deep, 2.6, &[Vec2::ZERO], 5).is_empty());
    }
}
