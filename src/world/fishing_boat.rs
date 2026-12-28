//! The old fisherman's boat, at anchor in the east bay (note 66). One file, `assets/things/fishing-boat.glb`: her bow is
//! at -z and the sea stands at 0, as in the model. She lies behind her anchor with the bow to the wind of `wind.rs`,
//! sheers slowly from side to side, rides the swell that is drawn, and takes along whoever stands on her deck. What is
//! called `Solid_...` in the file is never drawn, only bumped into. Her lantern burns when the other lamps do.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::TAU;

use super::camp;
use super::lamps::StandingLamp;
use super::lights::FIRELIT;
use super::origin::Origin;
use super::painted::Painted;
use super::water::Sea;
use super::yard;
use crate::area::{CurrentArea, InArea};
use crate::player::motion::Motion;
use crate::player::{MoveMode, MoveSystems};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/fishing-boat.glb";
/// Where the anchor lies, and how far behind it her middle is.
const ANCHOR: Vec2 = Vec2::new(12.0, 243.5);
const ROPE: f32 = 13.0;
/// The way the wind blows, as the steady part of `wind_at`.
const DOWNWIND: Vec2 = Vec2::new(1.0, 0.35);
/// Half her width at the water, and half her length.
const HALF: Vec2 = Vec2::new(1.35, 3.6);
/// Where one stands on her, from her middle: deck, cabin top and roof.
const ABOARD: [Vec3; 2] = [Vec3::new(-1.6, 0.3, -4.4), Vec3::new(1.6, 3.2, 4.2)];
const LANTERN: Vec3 = Vec3::new(0.0, 2.81, -0.30);
const LIGHT: (f32, f32) = (9000.0, 11.0);
/// She lies this much deeper than she was drawn, so that her red bottom stays wet.
const DEEPER: f32 = 0.06;
/// Metres from which ropes, cleats and nets are not made out.
const SMALL: f32 = 90.0;

pub struct FishingBoatPlugin;

impl Plugin for FishingBoatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>())
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, moor.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, windows)
            .add_systems(FixedUpdate, ride.after(MoveSystems).run_if(in_state(AppState::Playing)));
    }
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("fishing_boat") {
        commands.insert_resource(Coming(assets.load(MODEL)));
    }
}

#[derive(Component, Default)]
struct Moored {
    /// Height, pitch and roll, and how fast they change.
    lean: Vec3,
    pace: Vec3,
    /// She has been put on the water once.
    afloat: bool,
}

/// The panes of wheelhouse and cabin, and how far they were last lit: behind them burns a small lamp when the one on the roof does.
#[derive(Component)]
struct Panes(Handle<Painted>, f32);

const BEHIND_PANES: LinearRgba = LinearRgba::rgb(95.0, 44.0, 11.0);

fn windows(mut panes: Query<(&mut Panes, &Children)>, lamps: Query<&StandingLamp>, mut painted: ResMut<Assets<Painted>>) {
    for (mut its, on_her) in &mut panes {
        let Some(lit) = on_her.iter().find_map(|c| lamps.get(c).ok()).map(|l| l.lit) else { continue };
        // A changed paint is sent to the card anew, so only while it comes up or dies away.
        if its.1 == lit || (its.1 - lit).abs() < 0.02 && lit != 0.0 && lit != 1.0 {
            continue;
        }
        if let Some(mut glass) = painted.get_mut(&its.0) {
            glass.base.emissive = BEHIND_PANES * lit;
            its.1 = lit;
        }
    }
}

/// So many whole swings in the hour after which the clock begins anew, so that she does not jump then.
fn swing(t: f32, times: f32, later: f32) -> f32 {
    (t / 3600.0 * TAU * times + later).sin()
}

/// Which way her bow looks, and where her middle is on the land.
fn lies(t: f32) -> (f32, Vec2) {
    // At heading 0 the bow looks along -z.
    let wind = DOWNWIND.x.atan2(DOWNWIND.y);
    let rope = wind + 0.15 * swing(t, 29.0, -0.7) + 0.05 * swing(t, 67.0, 0.4);
    let heading = wind + 0.27 * swing(t, 29.0, 0.0) + 0.10 * swing(t, 67.0, 1.1);
    (heading, ANCHOR + Vec2::new(rope.sin(), rope.cos()) * ROPE)
}

fn moor(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (meshes, looks): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    let (heading, at) = lies(0.0);
    let at = at + origin.here(IVec2::ZERO);
    let boat = commands
        .spawn((
            InArea,
            Name::new("Fishing_Boat"),
            Switch::new("fishing_boat"),
            Transform::from_xyz(at.x, 0.0, at.y).with_rotation(Quat::from_rotation_y(heading)),
            Visibility::default(),
            Moored::default(),
            super::fisherman::HisBoat,
            RigidBody::Kinematic,
            TransformInterpolation,
        ))
        .id();
    let glass = gltf.named_materials.get("Boat_Lantern").and_then(|m| paints.get(&m.id())).cloned();
    camp::light_as(&mut commands, &mut painted, boat, "boat_lantern", LANTERN, [None, glass], LIGHT);
    if let Some(panes) = gltf.named_materials.get("Boat_Panes").and_then(|m| paints.get(&m.id())).cloned() {
        if let Some(mut panes) = painted.get_mut(&panes) {
            // As in camp.rs: measured like all other light.
            panes.base.emissive_exposure_weight = 1.0;
        }
        commands.entity(boat).insert(Panes(panes, -1.0));
    }
    let mut solid = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            if name.starts_with("Solid_") {
                if let Some(shell) = meshes.get(&part.mesh).and_then(Collider::convex_hull_from_mesh) {
                    commands.spawn((shell, Name::new(node.name.clone()), node.transform, ChildOf(boat)));
                    solid += 1;
                }
                continue;
            }
            let Some(material) = part.material.as_ref() else { continue };
            let Some(paint) = paints.get(&material.id()) else { continue };
            let is = |name: &str| gltf.named_materials.get(name).is_some_and(|m| m.id() == material.id());
            let mut piece = commands.spawn((Name::new(node.name.clone()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), node.transform, FIRELIT.with(0), ChildOf(boat)));
            // The lantern would stand in its own light, and thin rope throws no shadow worth its price.
            if is("Boat_Lantern") || is("Boat_Panes") || is("Boat_Fittings") {
                piece.insert(NotShadowCaster);
            }
            if is("Boat_Fittings") && name != "Boat_Rig" {
                piece.insert(VisibilityRange::abrupt(0.0, SMALL));
            }
        }
    }
    info!("fishing boat: at anchor at {:.1} {:.1}, {solid} solid parts", at.x, at.y);
}

/// The inside of her rail, from bow to stern: how far aft, and how far from the middle.
const RAIL: [(f32, f32); 9] = [(-3.95, 0.0), (-3.65, 0.34), (-2.9, 0.73), (-1.88, 1.08), (-0.73, 1.26), (0.54, 1.26), (1.85, 1.20), (2.97, 0.88), (3.75, 0.30)];
/// So near the rail the middle of a body comes that stands on her deck.
const KEPT: f32 = 0.33;

/// Whoever stands on her stays inside the rail; it takes a jump to go over. The rail is low, and a body steps up on
/// what is lower than a table: without this one ran straight into the sea.
fn inside(feet: Vec3) -> Vec3 {
    let z = feet.z.clamp(-3.1, 3.05);
    let i = RAIL.iter().rposition(|r| r.0 <= z).unwrap_or(0).min(RAIL.len() - 2);
    let ((a, wide), (b, next)) = (RAIL[i], RAIL[i + 1]);
    // Square to the rail, which runs in towards bow and stern.
    let runs_in = (next - wide) / (b - a);
    let room = (wide + runs_in * (z - a) - KEPT * (1.0 + runs_in * runs_in).sqrt()).max(0.05);
    Vec3::new(feet.x.clamp(-room, room), feet.y, z)
}

/// Stands on her, or has only hopped off the hatch: her deck is 0.65 m up amidships and rises to both ends.
fn on_deck(feet: Vec3, stands: bool) -> bool {
    let low = feet.y < 0.70 + 0.045 * feet.z * feet.z + 0.35 && inside(feet).distance(feet) < 0.25;
    (stands || low) && feet.cmpgt(ABOARD[0]).all() && feet.cmplt(ABOARD[1]).all()
}

/// She follows the water under her, and whoever stands on her goes along.
fn ride(time: Res<Time>, sea: Sea, origin: Res<Origin>, player: Single<(&mut Motion, &MoveMode)>, mut boats: Query<(&mut Moored, &mut Transform)>) {
    let (mut player, mode) = player.into_inner();
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs());
    for (mut boat, mut at) in &mut boats {
        let (heading, middle) = lies(t);
        let middle = middle + origin.here(IVec2::ZERO);
        let place = Vec3::new(middle.x, 0.0, middle.y);
        let way = Quat::from_rotation_y(heading);
        let Some(rest) = sea.level() else { continue };
        let high = |x: f32, z: f32| sea.surface(place + way * Vec3::new(x, 0.0, z)).unwrap_or(rest);
        let (bow, stern, right, left) = (high(0.0, -HALF.y), high(0.0, HALF.y), high(HALF.x, 0.0), high(-HALF.x, 0.0));
        let mut want = Vec3::new(
            (bow + stern + right + left) * 0.25 - DEEPER,
            (bow - stern) / (2.0 * HALF.y) * 0.6 + 0.010 * swing(t, 820.0, 0.0),
            (right - left) / (2.0 * HALF.x) + 0.026 * swing(t, 1010.0, 0.6) + 0.012 * swing(t, 640.0, 2.0),
        );
        // Three tons, so a single body leans her over only a little.
        let feet = at.compute_affine().inverse().transform_point3(player.feet());
        let aboard = *mode == MoveMode::Walk && on_deck(feet, player.ground.is_some());
        if aboard {
            want += Vec3::new(-0.01, feet.z / HALF.y * 0.008, -feet.x / HALF.x * 0.022);
        }
        let boat = &mut *boat;
        if !boat.afloat {
            (boat.lean, boat.afloat) = (want, true);
        }
        // Heavier than the rowing boat: she answers slower.
        boat.pace += ((want - boat.lean) * Vec3::new(7.0, 5.0, 5.0) - boat.pace * Vec3::new(2.6, 1.8, 1.3)) * dt;
        boat.lean += boat.pace * dt;
        let was = *at;
        at.translation = place + Vec3::Y * boat.lean.x;
        at.rotation = way * Quat::from_euler(EulerRot::YXZ, 0.0, boat.lean.y, boat.lean.z);
        if aboard {
            let there = was.compute_affine().inverse().transform_point3(player.pos);
            // Quicker than one runs, and still no jerk for who has just climbed over.
            let kept = there.move_towards(inside(there), 9.0 * dt);
            player.pos = at.transform_point(kept);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::math::ToRealPrecision;

    #[test]
    fn she_lies_behind_her_anchor_with_the_bow_to_the_wind() {
        let wind = super::super::wind::wind_at(Vec3::new(0.0, 5.0, 0.0), 0.0).xz().normalize();
        for t in 0..3600 {
            let (heading, at) = lies(t as f32);
            let bow = (Quat::from_rotation_y(heading) * Vec3::NEG_Z).xz();
            assert!(bow.dot(wind) < -0.7, "{t}: her bow looks {bow}, the wind blows {wind}");
            assert!((at - ANCHOR).normalize().dot(DOWNWIND.normalize()) > 0.95);
            // There the sea is five metres deep and more; nearer the beach she would touch at low water.
            assert!(at.y < 254.0 && at.y > 243.0 && at.x < 30.0, "{at}");
        }
    }

    #[test]
    fn she_does_not_jump_when_the_clock_begins_anew() {
        let ((a, from), (b, to)) = (lies(3599.99), lies(0.0));
        assert!((a - b).abs() < 1e-3 && from.distance(to) < 1e-2);
        for t in 0..3600 {
            assert!(lies(t as f32).1.distance(lies(t as f32 + 1.0).1) < 0.25, "slow enough to swim after");
        }
    }

    /// What is solid of her, from the file, with her water line at this height and her middle here.
    fn solids(at: Vec3, heading: f32) -> Vec<(Collider, Transform)> {
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(MODEL)).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let (bytes, number) = (&glb[28 + long..], |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize);
        let named = said["nodes"].as_array().unwrap().iter().filter(|n| n["name"].as_str().unwrap().starts_with("Solid_"));
        named
            .map(|node| {
                let of = &said["accessors"][number(&said["meshes"][number(&node["mesh"])]["primitives"][0]["attributes"]["POSITION"])];
                let view = &said["bufferViews"][number(&of["bufferView"])];
                let (from, step) = (number(&view["byteOffset"]) + number(&of["byteOffset"]), number(&view["byteStride"]).max(12));
                let one = |i: usize, k: usize| f32::from_le_bytes(bytes[from + i * step + k * 4..][..4].try_into().unwrap());
                let points = (0..number(&of["count"])).map(|i| Vec3::new(one(i, 0), one(i, 1), one(i, 2)).real()).collect::<Vec<_>>();
                (Collider::convex_hull(&points).unwrap(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(heading)))
            })
            .collect()
    }

    #[test]
    fn one_swims_up_to_her_side_and_climbs_aboard() {
        use crate::player::motion::tests::{TICK, world};
        use crate::player::motion::{self, Solids};
        use crate::player::swim::{self, Swim};
        use bevy::ecs::system::RunSystemOnce;
        const SEA: f32 = 3.0;
        // Swimming towards +x at her side, she as she swings: to a place along her side, turned so far.
        let mut out = String::new();
        for (along, turned) in [(0.0, 0.0), (0.0, 0.35), (0.0, -0.35), (-1.5, 0.0), (1.5, 0.0), (2.4, 0.2), (0.0, std::f32::consts::PI)] {
            let mut app = world(solids(Vec3::new(4.0, SEA, along), turned));
            let (last, swims, side) = app
                .world_mut()
                .run_system_once(move |query: MoveAndSlide| {
                    let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                    let solids = Solids { query: &query, shape: &shape, filter: &filter };
                    let (mut m, mut swims) = (Motion::standing_at(Vec3::new(0.0, 1.5, 0.0)), Swim::No);
                    let mut side = 0.0;
                    for i in 0..(9.0 / TICK.as_secs_f32()) as usize {
                        let mut intent = crate::player::PlayerIntent::default();
                        intent.yaw = -std::f32::consts::FRAC_PI_2;
                        intent.travel.z = if i < 320 { 1.0 } else { 0.0 };
                        if i == 330 {
                            side = m.pos.x;
                        }
                        if !swim::advance(&mut m, &mut swims, &solids, &intent, i == 340, Some(SEA), Vec3::ZERO, TICK) {
                            motion::advance(&mut m, &solids, Vec3::ZERO, false, TICK);
                        }
                    }
                    (m, swims, side)
                })
                .unwrap();
            let aboard = last.ground.is_some() && last.feet().y > SEA + 0.4 && swims == Swim::No;
            out += &format!("{} along {along}, turned {turned}: her side at {side:.2}, then feet at {}\n", if aboard && side < 4.0 { "ok  " } else { "FAIL" }, last.feet());
        }
        assert!(!out.contains("FAIL"), "\n{out}");
    }

    /// From everywhere on the work deck, walking anywhere: nobody goes over the rail without a jump, also when she leans.
    #[test]
    fn the_rail_holds_with_the_fisherman_aboard() {
        use crate::player::motion::tests::{TICK, world};
        use crate::player::motion::{self, Solids};
        use bevy::ecs::system::RunSystemOnce;
        const SEA: f32 = 3.0;
        let mut out = String::new();
        for lean in [-0.05, 0.0, 0.05] {
            let boat = Transform::from_xyz(0.0, SEA, 0.0).with_rotation(Quat::from_rotation_z(lean));
            let hers = solids(Vec3::ZERO, 0.0).into_iter().chain(crate::world::fisherman::aboard()).map(|(c, t)| (c, boat * t));
            let mut app = world(hers.collect::<Vec<_>>());
            out += &app
                .world_mut()
                .run_system_once(move |query: MoveAndSlide| {
                    let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                    let solids = Solids { query: &query, shape: &shape, filter: &filter };
                    let mut out = String::new();
                    // As `ride` does it.
                    let keep = |m: &mut Motion| {
                        if on_deck(boat.compute_affine().inverse().transform_point3(m.feet()), m.ground.is_some()) {
                            let on = boat.compute_affine().inverse().transform_point3(m.pos);
                            m.pos = boat.transform_point(on.move_towards(inside(on), 9.0 * TICK.as_secs_f32()));
                        }
                    };
                    for (x, z) in [(-0.9, 1.2), (0.95, 1.2), (-0.5, 1.9), (-0.6, 2.7), (0.6, 2.9), (0.0, 3.1)] {
                        for way in 0..16 {
                            let mut m = Motion::standing_at(boat.transform_point(Vec3::new(x, 1.05, z)));
                            // As fast as one runs.
                            let wish = Quat::from_rotation_y(way as f32 * std::f32::consts::TAU / 16.0) * Vec3::NEG_Z * 6.0;
                            for i in 0..(6.0 / TICK.as_secs_f32()) as usize {
                                motion::advance(&mut m, &solids, if i > 20 { wish } else { Vec3::ZERO }, false, TICK);
                                keep(&mut m);
                            }
                            if m.feet().y < SEA + 0.4 {
                                out += &format!("over the rail: lean {lean}, from {x} {z}, way {way}, feet at {}\n", m.feet());
                            }
                        }
                    }
                    // A jump at a run goes over.
                    let mut m = Motion::standing_at(boat.transform_point(Vec3::new(-0.2, 1.05, 1.9)));
                    for i in 0..160 {
                        motion::advance(&mut m, &solids, if i > 40 { Vec3::NEG_X * 6.0 } else { Vec3::ZERO }, i == 46, TICK);
                        keep(&mut m);
                    }
                    if m.pos.x > -1.6 {
                        out += &format!("one cannot jump off: {}\n", m.feet());
                    }
                    // Past him on the other side of the deck, to the stern.
                    let mut m = Motion::standing_at(boat.transform_point(Vec3::new(-0.9, 1.05, 1.2)));
                    for _ in 0..(6.0 / TICK.as_secs_f32()) as usize {
                        motion::advance(&mut m, &solids, Vec3::new(0.15, 0.0, 1.4), false, TICK);
                        keep(&mut m);
                    }
                    if m.pos.z < 2.6 {
                        out += &format!("no way past him: {}\n", m.feet());
                    }
                    out
                })
                .unwrap();
        }
        // 288 sprints; before `inside` there were 203 over the rail. One, wedged between him, mast and rail while she leans, still is.
        let over = out.matches("over the rail").count();
        assert!(over <= 1 && over == out.lines().count(), "\n{out}");
    }
}
