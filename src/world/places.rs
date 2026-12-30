//! What plans 4, 5 and 6 of the island put down: ledges and a cairn on the hill, a
//! boardwalk over the dunes, steps down the headland. One file, `assets/things/places.glb` from
//! blender/places.py. Not part of the baked land: each comes to stand on the ground as it is, once
//! that has loaded. Only the steps have heights of their own, for which the land has a cleft.

use avian3d::prelude::*;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::collision;
use super::origin::Origin;
use super::painted::{Painted, PaintedLight};
use super::tiles::{Land, Plan, Raw};
use super::yard;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/places.glb";
const ROCK: &str = "Rock_Wet";

/// Which way a thing's front looks, its -z.
#[derive(Clone, Copy, Debug)]
enum Front {
    /// Down the slope it lies on, turned so many degrees from that, and leaning with the ground by half.
    Down(f32),
    /// So many degrees from south towards west.
    To(f32),
}

struct Thing {
    name: &'static str,
    switch: &'static str,
    /// Where in the world, x and z.
    at: [f32; 2],
    front: Front,
    /// How far it is let into the ground.
    sunk: f32,
}

const fn thing(name: &'static str, switch: &'static str, at: [f32; 2], front: Front, sunk: f32) -> Thing {
    Thing { name, switch, at, front, sunk }
}

const THINGS: [Thing; 8] = [
    thing("Ledge_Long", "hill_stones", [-112.0, 177.0], Front::Down(8.0), 0.12),
    thing("Ledge_Low", "hill_stones", [-115.0, 171.5], Front::Down(-25.0), 0.05),
    thing("Ledge_Step", "hill_stones", [-55.5, 174.0], Front::Down(-10.0), 0.10),
    thing("Ledge_Low", "hill_stones", [-52.5, 169.0], Front::Down(30.0), 0.08),
    thing("Ledge_Step", "hill_stones", [-107.5, 147.0], Front::Down(12.0), 0.10),
    thing("Cairn", "hill_stones", [-73.5, 155.0], Front::To(20.0), 0.06),
    thing("Old_Post_A", "boardwalk", [151.2, 60.6], Front::To(70.0), 0.0),
    thing("Old_Post_B", "boardwalk", [148.9, 93.2], Front::To(200.0), 0.0),
];

/// The boardwalk: along this x, from z to z.
const WALK: (f32, [f32; 2]) = (150.0, [60.0, 94.0]);
/// A piece is 3 m long; this is what it takes up with the gap to the next.
const STEP: f32 = 3.06;
/// Sand stands this high over a piece's origin, and its boards 4 cm above that.
const BURIED: f32 = 0.05;
/// The most its ends may stand clear of the sand where the dune is sharp.
const MOST_LIFT: f32 = 0.05;
/// In no order that one would notice, and some turned round.
const PIECES: [(&str, bool); 13] = [
    ("Boardwalk_C", false), ("Boardwalk_A", false), ("Boardwalk_B", true), ("Boardwalk_A", true), ("Boardwalk_D", false), ("Boardwalk_C", true), ("Boardwalk_A", false),
    ("Boardwalk_B", false), ("Boardwalk_C", false), ("Boardwalk_A", true), ("Boardwalk_D", true), ("Boardwalk_B", true), ("Boardwalk_C", true),
];

/// The steps: the edge one steps off from first, and how much further south and lower each flight is.
/// The cleft for them is in blender/land/island.py.
const EDGE: Vec3 = Vec3::new(-155.2, 9.4, 6.5);
const FLIGHT: Vec3 = Vec3::new(-4.6, -3.0, 0.0);
/// So wide are the treads between the stones at their sides, and so fine they are measured from back to front.
const TREAD: f32 = 1.4;
const SLICE: f32 = 0.05;
const FLIGHTS: [&str; 3] = ["Rock_Steps_A", "Rock_Steps_B", "Rock_Steps_C"];

/// The hill's path where it is steepest, from below, x and z: `way("hill")` in blender/land/island.py.
const CLIMB: [[f32; 2]; 10] = [
    [-129.6, 148.4], [-128.0, 149.8], [-125.2, 150.7], [-123.3, 150.9], [-121.3, 151.0], [-119.3, 151.1], [-117.3, 151.1], [-115.3, 151.1],
    [-113.3, 151.3], [-111.3, 151.3],
];
/// Worn slabs in it: one wherever the ground has risen so far, measured every so many metres.
const RISE: f32 = 0.19;
const BIT: f32 = 0.05;
/// So many together, then so many metres of bare path.
const TOGETHER: [usize; 5] = [9, 13, 6, 11, 8];
const BARE: f32 = 1.3;
const SLABS: [&str; 5] = ["Path_Step_A", "Path_Step_D", "Path_Step_B", "Path_Step_E", "Path_Step_C"];

/// Where any of it stands, x and z, and how far round that.
pub fn built() -> impl Iterator<Item = (Vec2, f32)> {
    let walk = (0..=17).map(|k| (Vec2::new(WALK.0, WALK.1[0] + k as f32 * 2.0), 2.0));
    let steps = (0..=5).map(|k| (Vec2::new(EDGE.x - k as f32 * 3.5, EDGE.z), 4.0));
    THINGS.iter().map(|t| (Vec2::from(t.at), 3.0)).chain(walk).chain(steps).chain(CLIMB.iter().map(|p| (Vec2::from(*p), 2.0)))
}

pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

/// What waits for ground under it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wait {
    Thing(usize),
    Walk,
    Steps,
    Climb,
}

#[derive(Resource)]
struct Coming {
    file: Handle<Gltf>,
    left: Vec<Wait>,
    paints: Option<HashMap<AssetId<bevy::gltf::GltfMaterial>, Handle<Painted>>>,
    /// The stones of the hill are grey like it, the steps warm like their cliff.
    grey: Handle<Painted>,
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if !area.def.tiles || area.def.wood.is_none() {
        return;
    }
    let (hill, walk) = (switches.on("hill_stones"), switches.on("boardwalk"));
    let mut left: Vec<Wait> = (0..THINGS.len()).filter(|&n| if THINGS[n].switch == "boardwalk" { walk } else { hill }).map(Wait::Thing).collect();
    left.extend(walk.then_some(Wait::Walk));
    left.extend(hill.then_some(Wait::Climb));
    left.extend(switches.on("rock_steps").then_some(Wait::Steps));
    commands.insert_resource(Coming { file: assets.load(MODEL), left, paints: None, grey: default() });
}

/// Its -z so many degrees from south towards west.
fn turned(degrees: f32) -> Quat {
    // Unturned, -z looks west.
    Quat::from_rotation_y((90.0 - degrees).to_radians())
}

/// Where it stands, on ground that slopes like that.
fn stands(front: Front, up: Vec3) -> Quat {
    match front {
        Front::To(degrees) => turned(degrees),
        Front::Down(aside) => {
            let down = Vec3::new(up.x, 0.0, up.z).normalize_or(Vec3::NEG_X);
            let turn = Quat::from_rotation_arc(Vec3::NEG_Z, down);
            // An arc of half a turn may go over the top.
            let turn = if (turn * Vec3::Y).y < 0.99 { Quat::from_rotation_y(std::f32::consts::PI) } else { turn };
            Quat::from_rotation_arc(Vec3::Y, (up + Vec3::Y).normalize()) * Quat::from_rotation_y(aside.to_radians()) * turn
        }
    }
}

/// The pieces of the walk one after the other, over ground so high at each z.
fn laid(from: f32, to: f32, high: impl Fn(f32) -> f32) -> Vec<(f32, f32, Quat)> {
    let mut out = vec![];
    let mut z = from;
    while out.len() < PIECES.len() {
        // As far along the ground as a piece is long.
        let mut end = z + STEP;
        for _ in 0..4 {
            end = z + STEP / 1.0_f32.hypot((high(end) - high(z)) / (end - z));
        }
        if end > to + 0.5 {
            break;
        }
        let (a, b, middle) = (high(z), high(end), (z + end) / 2.0);
        // Lifted a little over a hump, but no more: sand on the boards looks right, a piece in the air does not.
        let hump = [0.25_f32, 0.5, 0.75].map(|t| high(z + (end - z) * t) - (a + (b - a) * t)).into_iter().fold(0.0, f32::max);
        out.push((middle, (a + b) / 2.0 + hump.min(MOST_LIFT), Quat::from_rotation_x(-((b - a) / (end - z)).atan())));
        z = end;
    }
    out
}

/// Points every `BIT` metres along a line.
fn along(line: &[[f32; 2]]) -> Vec<Vec2> {
    let mut out = vec![];
    let mut over = 0.0;
    for w in line.windows(2) {
        let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
        let long = a.distance(b);
        while over < long {
            out.push(a.lerp(b, over / long));
            over += BIT;
        }
        over -= long;
    }
    out
}

/// At which of these points, whose heights these are, a slab lies.
fn slabs(high: &[f32]) -> Vec<usize> {
    let (mut out, mut from, mut n, mut flight, mut lying) = (vec![], high.first().copied().unwrap_or_default(), 0, 0, 0);
    while n < high.len() {
        if high[n] - from >= RISE {
            out.push(n);
            from = high[n];
            lying += 1;
            if lying == TOGETHER[flight % TOGETHER.len()] {
                (lying, flight) = (0, flight + 1);
                n += (BARE / BIT) as usize;
                from = high.get(n).copied().unwrap_or(from);
            }
        }
        n += 1;
    }
    out
}

fn shell(name: &str, mesh: &Mesh) -> Option<Collider> {
    match name {
        // Level and clean, as the treads of the rock steps are.
        _ if SLABS.contains(&name) => Some(Collider::compound(vec![(Vec3::new(0.0, -0.22, 0.0), Quat::IDENTITY, Collider::cuboid(1.2, 0.4, 0.6))])),
        "Cairn" | "Old_Post_A" | "Old_Post_B" => collision::collider(Some(SolidDef::Hull), mesh),
        _ => collision::collider(None, mesh),
    }
}

/// What feet meet on a flight: level treads with clean edges, so close over the stone that nobody
/// sees it. The edges of the stone are worn round, and a foot takes that for a slope too steep to stand on.
/// From back to front (-z is the way down): (from z, to z, height), none lower than one further down.
fn treads(points: &[Vec3]) -> Vec<(f32, f32, f32)> {
    let Some((low, high)) = points.iter().map(|p| (p.z, p.z)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { return Vec::new() };
    let mut tops = vec![f32::MIN; ((high - low) / SLICE).ceil().max(1.0) as usize];
    let last = tops.len() - 1;
    for p in points.iter().filter(|p| p.x.abs() < TREAD * 0.4) {
        let n = (((p.z - low) / SLICE) as usize).min(last);
        tops[n] = tops[n].max(p.y);
    }
    let mut all: Vec<(f32, f32, f32)> = Vec::new();
    for (n, &top) in tops.iter().enumerate() {
        let (from, to) = (low + n as f32 * SLICE, low + (n + 1) as f32 * SLICE);
        match all.last_mut() {
            Some(before) if top < before.2 + 0.03 => *before = (before.0, to, before.2.max(top)),
            _ if top > f32::MIN => all.push((from, to, top)),
            _ => {}
        }
    }
    all
}

fn flight(points: &[Vec3]) -> Option<Collider> {
    let parts: Vec<_> = treads(points)
        .into_iter()
        .map(|(from, to, top)| (Vec3::new(0.0, top + 0.005 - 0.25, (from + to) * 0.5), Quat::IDENTITY, Collider::cuboid(TREAD, 0.5, to - from)))
        .collect();
    (!parts.is_empty()).then(|| Collider::compound(parts))
}

/// One a frame, or a hitch would tell where they are.
fn set_down(
    mut commands: Commands,
    mut coming: ResMut<Coming>,
    assets: Res<AssetServer>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (meshes, looks): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if coming.left.is_empty() {
        commands.remove_resource::<Coming>();
        return;
    }
    if !assets.is_loaded_with_dependencies(&coming.file) {
        return;
    }
    let (Some(gltf), Some(plan)) = (gltfs.get(&coming.file), plans.get(&land.plan)) else { return };
    let spot = |x: f32, z: f32| land.spot(plan, &raws, Vec2::new(x, z));
    let ready = coming.left.iter().enumerate().find_map(|(k, &wait)| {
        let put: Vec<(&str, &str, Transform)> = match wait {
            Wait::Thing(n) => {
                let t = &THINGS[n];
                let s = spot(t.at[0], t.at[1])?;
                vec![(t.name, t.switch, Transform::from_xyz(t.at[0], s.high - t.sunk, t.at[1]).with_rotation(stands(t.front, s.up)))]
            }
            Wait::Walk => {
                let (x, [from, to]) = WALK;
                let ground: Vec<f32> = (0..=((to - from + 4.0) * 2.0) as i32).map(|k| spot(x, from + k as f32 * 0.5).map(|s| s.high)).collect::<Option<_>>()?;
                let high = |z: f32| {
                    let p = ((z - from) * 2.0).clamp(0.0, (ground.len() - 2) as f32);
                    let k = (p as usize).min(ground.len() - 2);
                    ground[k] + (ground[k + 1] - ground[k]) * (p - k as f32)
                };
                let round = Quat::from_rotation_y(std::f32::consts::PI);
                laid(from, to, high)
                    .into_iter()
                    .zip(PIECES)
                    .map(|((z, high, lies), (name, back))| (name, "boardwalk", Transform::from_xyz(x, high - BURIED, z).with_rotation(if back { lies * round } else { lies })))
                    .collect()
            }
            Wait::Climb => {
                let line = along(&CLIMB);
                spot(line[0].x, line[0].y)?;
                let ground: Vec<f32> = line.iter().map(|p| spot(p.x, p.y).map(|s| s.high)).collect::<Option<_>>()?;
                slabs(&ground)
                    .into_iter()
                    .enumerate()
                    .map(|(k, n)| {
                        let down = line[n.saturating_sub(6)] - line[(n + 6).min(line.len() - 1)];
                        // No two lie quite alike.
                        let odd = |by: f32| (k as f32 * by).sin();
                        let lies = Quat::from_rotation_y((-down.x).atan2(-down.y) + 0.07 * odd(2.4)) * Quat::from_rotation_z(0.012 * odd(4.1));
                        let aside = down.normalize_or_zero().perp() * 0.06 * odd(1.7);
                        (SLABS[k % SLABS.len()], "hill_stones", Transform::from_xyz(line[n].x + aside.x, ground[n] + 0.035, line[n].y + aside.y).with_rotation(lies))
                    })
                    .collect()
            }
            Wait::Steps => {
                spot(EDGE.x, EDGE.z)?;
                FLIGHTS.iter().enumerate().map(|(n, name)| (*name, "rock_steps", Transform::from_translation(EDGE + FLIGHT * n as f32).with_rotation(turned(0.0)))).collect()
            }
        };
        Some((k, put))
    });
    let Some((k, put)) = ready else { return };
    coming.left.swap_remove(k);
    if coming.paints.is_none() {
        let mut paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
        // The rock's own colours say where it is wet and mossy.
        if let Some(paint) = gltf.named_materials.get(ROCK).and_then(|m| paints.get_mut(&m.id())) {
            let stone = |extension| Painted { base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, ..default() }, extension };
            *paint = painted.add(stone(PaintedLight::wet_stone(&area)));
            coming.grey = painted.add(stone(PaintedLight::grey_stone(&area)));
        }
        coming.paints = Some(paints);
    }
    let Some(paints) = &coming.paints else { return };
    let off = origin.here(IVec2::ZERO);
    for (name, switch, mut place) in put {
        let Some(node) = gltf.named_nodes.get(name).and_then(|n| nodes.get(n)) else {
            warn!("{MODEL} has no {name}");
            continue;
        };
        place.translation += Vec3::new(off.x, 0.0, off.y);
        let whole = commands.spawn(((InArea, Layer::Buildings), Name::new(name.to_owned()), Switch::new(switch), place, Visibility::default())).id();
        let mut stone = Vec::new();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(mut paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) else { continue };
            if switch == "hill_stones" {
                paint = &coming.grey;
            }
            let iron = gltf.named_materials.get("Iron_Forged") == part.material.as_ref();
            let piece = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), ChildOf(whole))).id();
            // Nails and rings stop nobody.
            if !iron && let Some(shell) = meshes.get(&part.mesh).and_then(|mesh| shell(name, mesh)) {
                commands.entity(piece).insert((RigidBody::Static, shell));
            }
            if switch == "rock_steps" && let Some(at) = meshes.get(&part.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)).and_then(|a| a.as_float3()) {
                stone.extend(at.iter().map(|&p| Vec3::from(p)));
            }
        }
        if let Some(shell) = flight(&stone) {
            commands.spawn((RigidBody::Static, shell, Transform::default(), ChildOf(whole)));
        }
        info!("places: {name} at {:.1}", place.translation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worn_edges_get_clean_treads() {
        // Three treads 40 cm deep and 25 cm high, their edges rounded, a stone at the side, uneven by a centimetre.
        let mut points = vec![Vec3::new(1.2, 3.0, -0.5)];
        for n in 0..120 {
            let z = -0.01 * n as f32;
            let (tread, along) = ((n / 40) as f32, (n % 40) as f32 * 0.01);
            let worn = 0.12 * ((along - 0.34) / 0.06).max(0.0).powi(2);
            points.extend([-0.3, 0.0, 0.3].map(|x| Vec3::new(x, -0.25 * tread - worn + 0.01 * (n % 2) as f32, z)));
        }
        let found = treads(&points);
        assert!(found.windows(2).all(|w| w[1].2 > w[0].2 && (w[1].0 - w[0].1).abs() < 1e-4), "they climb, without gaps: {found:?}");
        assert!(found.windows(2).all(|w| w[1].2 - w[0].2 < 0.3), "none too high: {found:?}");
        assert!((found.last().unwrap().2 - 0.01).abs() < 1e-4, "the stone at the side is none: {found:?}");
        for p in &points[1..] {
            let over = found.iter().find(|t| p.z >= t.0 - 1e-4 && p.z <= t.1 + 1e-4).unwrap().2;
            assert!(over > p.y - 1e-4, "stone stands out at {p}: {found:?}");
        }
    }

    #[test]
    fn slabs_climb_with_the_path() {
        let line = along(&CLIMB);
        assert!(line.windows(2).all(|w| (w[0].distance(w[1]) - BIT).abs() < 0.01));
        let high: Vec<f32> = (0..line.len()).map(|n| 25.0 + n as f32 * BIT * 0.55).collect();
        let lie = slabs(&high);
        assert!((30..50).contains(&lie.len()), "{}", lie.len());
        assert!(lie.windows(2).all(|w| high[w[1]] - high[w[0]] < 1.0 && high[w[1]] - high[w[0]] >= RISE), "{lie:?}");
        assert!(slabs(&vec![3.0; 200]).is_empty(), "none where it is level");
    }

    #[test]
    fn fronts_look_where_they_should() {
        let looks = |q: Quat| q * Vec3::NEG_Z;
        assert!(looks(turned(0.0)).distance(Vec3::NEG_X) < 1e-5, "south: {}", looks(turned(0.0)));
        assert!(looks(turned(90.0)).distance(Vec3::NEG_Z) < 1e-5, "west: {}", looks(turned(90.0)));
        for (x, z) in [(0.3, 0.0), (-0.3, 0.1), (0.0, 0.3), (0.0, -0.3), (0.2, 0.2)] {
            let up = Vec3::new(x, 1.0, z).normalize();
            let q = stands(Front::Down(0.0), up);
            let to = looks(q);
            assert!(Vec2::new(to.x, to.z).normalize().dot(Vec2::new(x, z).normalize()) > 0.99, "{up}: {to}");
            assert!((q * Vec3::Y).y > 0.95 && to.y < 0.0, "{up} stands upright and leans down");
        }
    }

    #[test]
    fn the_walk_has_no_gaps_and_follows_the_dune() {
        let dune = |z: f32| 1.2 + 3.6 * (((z - 60.0) / 12.0).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin();
        let pieces = laid(60.0, 94.0, dune);
        assert!((11..=13).contains(&pieces.len()), "{}", pieces.len());
        let end = |(z, y, q): (f32, f32, Quat), way: f32| Vec3::new(0.0, y, z) + q * Vec3::Z * 1.5 * way;
        for w in pieces.windows(2) {
            let gap = end(w[0], 1.0).distance(end(w[1], -1.0));
            assert!(gap < 0.2, "{gap}");
        }
        for (z, y, _) in &pieces {
            assert!((y - dune(*z)).abs() < 0.12, "{z}: {y} over {}", dune(*z));
        }
        assert!(pieces.last().unwrap().0 > 90.0);
    }

    #[test]
    fn no_piece_juts_out_of_a_sharp_crest() {
        let crest = |z: f32| 5.0 - ((z - 80.0).abs() * 0.6).min(3.0);
        for (z, y, q) in laid(60.0, 94.0, crest) {
            for way in [-1.0, 1.0] {
                let end = Vec3::new(0.0, y, z) + q * Vec3::Z * 1.5 * way;
                assert!(end.y - crest(end.z) < 0.12, "{z}: {} over the sand", end.y - crest(end.z));
            }
        }
    }
}
