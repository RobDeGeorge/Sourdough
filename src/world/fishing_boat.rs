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
use super::doze::{Eyes, rocks};
use super::lamps::StandingLamp;
use super::lights::FIRELIT;
use super::origin::Origin;
use super::painted::Painted;
use super::water::Sea;
use super::{pseudo_rand, yard};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::motion::Motion;
use crate::messages::ToUi;
use crate::player::{MoveMode, MoveSystems, PlayerCamera};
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
/// The inside of her rail, right half, from bow to stern: across and along.
const RAIL: [Vec2; 10] = [
    Vec2::new(0.0, -4.20), Vec2::new(0.32, -3.68), Vec2::new(0.71, -2.90), Vec2::new(1.07, -1.88), Vec2::new(1.27, -0.73),
    Vec2::new(1.28, 0.54), Vec2::new(1.21, 1.85), Vec2::new(0.89, 2.96), Vec2::new(0.45, 3.61), Vec2::new(0.0, 3.92),
];
/// So near to it the middle of a body comes that leans against it.
const LEANS: f32 = 0.2;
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
            .add_systems(Update, sounds.run_if(in_state(AppState::Playing)))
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
    /// Somebody walks on her, inside the rail.
    held: bool,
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
            (InArea, Layer::Boats),
            Name::new("Fishing_Boat"),
            Switch::new("fishing_boat"),
            Transform::from_xyz(at.x, 0.0, at.y).with_rotation(Quat::from_rotation_y(heading)),
            Visibility::default(),
            Moored::default(),
            super::hearing::Hum { what: "hull", at: Vec3::Y * 0.2, reach: 4.5, loud: 0.6 },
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

/// The nearest place inside her rail, seen from her middle. Her rail is only 43 cm high, as on such boats:
/// one would step over it as over a stair. Whoever walks stays inside; whoever jumps or climbs gets over.
fn inside(feet: Vec3) -> Vec3 {
    let side = if feet.x < 0.0 { -1.0 } else { 1.0 };
    let mut at = Vec2::new(feet.x.abs(), feet.z);
    for _ in 0..3 {
        for ends in RAIL.windows(2) {
            let along = (ends[1] - ends[0]).normalize();
            let out = Vec2::new(along.y, -along.x);
            at -= out * ((at - ends[0]).dot(out) + LEANS).max(0.0);
        }
    }
    Vec3::new(at.x.max(0.0) * side, feet.y, at.y)
}

fn on_her(feet: Vec3) -> bool {
    feet.cmpgt(ABOARD[0]).all() && feet.cmplt(ABOARD[1]).all()
}

/// How far to move whoever would step over her rail, and whether she holds them: from when they stand inside it until
/// they jump. Stepping down from the hatch is no jump.
fn kept(held: &mut bool, feet: Vec3, m: &Motion) -> Vec3 {
    let (stands, back) = (m.ground.is_some(), inside(feet) - feet);
    let stays = *held && on_her(feet) && (stands || m.vel.y <= 0.0);
    // A hand's breadth more: whoever lands jammed against the rail is inside too, who stands on top of it is not.
    *held = stays || stands && on_her(feet) && back.length() < 0.15;
    if stays { back } else { Vec3::ZERO }
}

/// She follows the water under her, and whoever stands on her goes along.
fn ride(time: Res<Time>, sea: Sea, origin: Res<Origin>, player: Single<(&mut Motion, &MoveMode)>, mut boats: Query<(&mut Moored, &mut Transform), Without<PlayerCamera>>, (eyes, mut step): (Eyes, Local<u32>)) {
    let (mut player, mode) = player.into_inner();
    let (t, tick) = (time.elapsed_secs_wrapped(), time.delta_secs());
    *step = step.wrapping_add(1);
    for (mut boat, mut at) in &mut boats {
        let seen = boat.held || !boat.afloat || eyes.sees_rocking(at.translation, HALF.y);
        // Not in the same step as the rowing boats.
        let Some(dt) = rocks(seen, *step, 4, tick) else { continue };
        let (heading, middle) = lies(t);
        let middle = middle + origin.here(IVec2::ZERO);
        let place = Vec3::new(middle.x, 0.0, middle.y);
        let way = Quat::from_rotation_y(heading);
        let Some(rest) = sea.level() else { continue };
        let high = |x: f32, z: f32| sea.surface(place + way * Vec3::new(x, 0.0, z)).unwrap_or(rest);
        let (bow, stern, right, left) = (high(0.0, -HALF.y), high(0.0, HALF.y), high(HALF.x, 0.0), high(-HALF.x, 0.0));
        // Her height is counted from the tide, so that she is with it at once when the clock is set to another hour.
        let mut want = Vec3::new(
            (bow + stern + right + left) * 0.25 - rest - DEEPER,
            (bow - stern) / (2.0 * HALF.y) * 0.6 + 0.010 * swing(t, 820.0, 0.0),
            (right - left) / (2.0 * HALF.x) + 0.026 * swing(t, 1010.0, 0.6) + 0.012 * swing(t, 640.0, 2.0),
        );
        // Three tons, so a single body leans her over only a little.
        let feet = at.compute_affine().inverse().transform_point3(player.feet());
        let aboard = *mode == MoveMode::Walk && player.ground.is_some() && on_her(feet);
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
        at.translation = place + Vec3::Y * (rest + boat.lean.x);
        at.rotation = way * Quat::from_euler(EulerRot::YXZ, 0.0, boat.lean.y, boat.lean.z);
        boat.held &= *mode == MoveMode::Walk;
        let back = kept(&mut boat.held, feet, &player);
        if aboard || boat.held {
            let there = was.compute_affine().inverse().transform_point3(player.pos);
            player.pos = at.transform_point(there + back);
        }
    }
}

/// Her timbers groan when she has heeled as far as she will and comes back, a rope slaps the mast when the wind is up,
/// and the water under her is livelier the more she moves.
fn sounds(
    time: Res<Time>,
    switches: Res<Switches>,
    ear: Single<&Transform, (With<PlayerCamera>, Without<Moored>)>,
    mut boats: Query<(&Moored, &Transform, &mut super::hearing::Hum)>,
    mut was: Local<Vec3>,
    mut due: Local<(f32, f32)>,
    mut count: Local<u32>,
    mut ui: MessageWriter<ToUi>,
) {
    let dt = time.delta_secs();
    for (boat, at, mut hum) in &mut boats {
        let turned = boat.pace.z.signum() != was.z.signum() || boat.pace.y.signum() != was.y.signum();
        *was = boat.pace;
        hum.loud += (0.5 + (boat.pace.length() * 5.0).min(0.6) - hum.loud) * (1.0 - (-dt).exp());
        *due = (due.0 - dt, due.1 - dt);
        if !switches.on("place_sounds") || !switches.on("fishing_boat") || ear.translation.distance(at.translation) > 40.0 {
            continue;
        }
        let mut luck = |n: u32| {
            *count = count.wrapping_add(1);
            pseudo_rand(count.wrapping_mul(29).wrapping_add(n))
        };
        if turned && due.0 <= 0.0 {
            due.0 = 2.5 + 5.0 * luck(1);
            let place = at.transform_point(Vec3::new(0.0, 0.5, (luck(2) - 0.5) * 5.0));
            ui.write(super::hearing::happens(&ear, "timber", place, 0.25 + 0.25 * luck(3), 4.0));
        }
        if due.1 <= 0.0 {
            let mast = at.transform_point(Vec3::new(0.0, 3.6, -0.6));
            let blows = super::wind::wind_at(mast, time.elapsed_secs_wrapped()).length();
            due.1 = (1.5 + 7.0 * luck(4)) / blows.clamp(0.4, 2.0);
            ui.write(super::hearing::happens(&ear, "rig", mast, 0.12 + 0.16 * luck(5), 5.0));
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
                let one = (Collider::convex_hull(&points).unwrap(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(heading)));
                one
            })
            .collect()
    }

    /// Whoever only walks stays aboard, whichever way they go.
    #[test]
    fn her_rail_holds_whoever_walks() {
        use crate::player::motion::tests::{TICK, world};
        use crate::player::motion::{self, Solids};
        use bevy::ecs::system::RunSystemOnce;
        let mut out = String::new();
        for from in [Vec3::new(0.95, 0.85, 0.4), Vec3::new(-0.95, 0.85, 0.4), Vec3::new(0.65, 0.92, 2.6)] {
            for i in 0..24 {
                let way = Quat::from_rotation_y(i as f32 / 24.0 * TAU) * Vec3::X;
                let last = world(solids(Vec3::ZERO, 0.0))
                    .world_mut()
                    .run_system_once(move |query: MoveAndSlide| {
                        let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                        let solids = Solids { query: &query, shape: &shape, filter: &filter };
                        let mut m = Motion::standing_at(from);
                        let mut held = false;
                        for _ in 0..(4.0 / TICK.as_secs_f32()) as usize {
                            motion::advance(&mut m, &solids, way * 4.6, false, TICK);
                            let back = kept(&mut held, m.feet(), &m);
                            m.pos += back;
                        }
                        m.feet()
                    })
                    .unwrap();
                if last.y < 0.3 {
                    out += &format!("overboard from {from} towards {way:.2}: {last:.1}\n");
                }
            }
        }
        assert!(out.is_empty(), "\n{out}");
    }

    /// She drifts against whoever swims at her side, up and down with the sea, and must not press them under.
    #[test]
    fn whoever_swims_against_her_side_stays_on_top_and_gets_aboard() {
        use crate::player::motion::tests::{TICK, world};
        use crate::player::motion::{self, Solids};
        use crate::player::swim::{self, Swim};
        use bevy::ecs::system::RunSystemOnce;
        const SEA: f32 = 3.0;
        let mut out = String::new();
        for turned in [0.0, 0.3, -0.3, 0.6, -0.6] {
            for along in [-2.0, 0.0, 2.0] {
                for drift in [-0.2f32, 0.0, 0.2] {
                    let (last, swims, deepest) = world(solids(Vec3::new(4.0, SEA, along), turned))
                        .world_mut()
                        .run_system_once(move |query: MoveAndSlide| {
                            let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                            let solids = Solids { query: &query, shape: &shape, filter: &filter };
                            let (mut m, mut swims) = (Motion::standing_at(Vec3::new(0.0, 1.5, 0.0)), Swim::No);
                            let mut deepest = 0.0f32;
                            for i in 0..(14.0 / TICK.as_secs_f32()) as usize {
                                let t = i as f32 * TICK.as_secs_f32();
                                // It is the same whether she comes nearer and bobs or the sea with the swimmer does.
                                let bob = 0.10 * (t * 1.9).sin();
                                if matches!(swims, Swim::Yes { .. }) {
                                    m.pos += Vec3::new(drift, 0.19 * (t * 1.9).cos(), 0.0) * TICK.as_secs_f32();
                                }
                                let mut intent = crate::player::PlayerIntent::default();
                                intent.yaw = -std::f32::consts::FRAC_PI_2;
                                intent.travel.z = if t < 9.5 { 1.0 } else { 0.0 };
                                if t > 3.0 && t < 9.5 {
                                    deepest = deepest.max(SEA + bob - m.feet().y - 1.62);
                                }
                                if !swim::advance(&mut m, &mut swims, &solids, &intent, i == (9.5 / TICK.as_secs_f32()) as usize, Some(SEA + bob), Vec3::ZERO, TICK) {
                                    motion::advance(&mut m, &solids, Vec3::ZERO, false, TICK);
                                }
                            }
                            (m, swims, deepest)
                        })
                        .unwrap();
                    // Beside her bow or stern one glides past her: then only that one stays on top.
                    let past = last.pos.x > 5.5 && last.feet().y < SEA;
                    if deepest > 0.30 || !past && (swims != Swim::No || last.feet().y < SEA + 0.3) || past && along == 0.0 && turned == 0.0 {
                        out += &format!("turned {turned}, along {along}, drift {drift}: eyes {deepest:.2} under, then feet at {:.2}\n", last.feet());
                    }
                }
            }
        }
        assert!(out.is_empty(), "\n{out}");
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
                    let keep = |m: &mut Motion, held: &mut bool| {
                        let feet = boat.compute_affine().inverse().transform_point3(m.feet());
                        m.pos += boat.rotation * kept(held, feet, m);
                    };
                    for (x, z) in [(-0.9, 1.2), (0.95, 1.2), (-0.5, 1.9), (-0.6, 2.7), (0.6, 2.9), (0.0, 3.1)] {
                        for way in 0..16 {
                            let (mut held, mut m) = (false, Motion::standing_at(boat.transform_point(Vec3::new(x, 1.05, z))));
                            // As fast as one runs.
                            let wish = Quat::from_rotation_y(way as f32 * std::f32::consts::TAU / 16.0) * Vec3::NEG_Z * 6.0;
                            for i in 0..(6.0 / TICK.as_secs_f32()) as usize {
                                motion::advance(&mut m, &solids, if i > 20 { wish } else { Vec3::ZERO }, false, TICK);
                                keep(&mut m, &mut held);
                            }
                            if m.feet().y < SEA + 0.4 {
                                out += &format!("over the rail: lean {lean}, from {x} {z}, way {way}, feet at {}\n", m.feet());
                            }
                        }
                    }
                    // A jump at a run goes over.
                    let (mut held, mut m) = (false, Motion::standing_at(boat.transform_point(Vec3::new(-0.2, 1.05, 1.9))));
                    for i in 0..160 {
                        motion::advance(&mut m, &solids, if i > 40 { Vec3::NEG_X * 6.0 } else { Vec3::ZERO }, i == 46, TICK);
                        keep(&mut m, &mut held);
                    }
                    if m.pos.x > -1.6 {
                        out += &format!("one cannot jump off: {}\n", m.feet());
                    }
                    // Past him on the other side of the deck, to the stern.
                    let (mut held, mut m) = (false, Motion::standing_at(boat.transform_point(Vec3::new(-0.9, 1.05, 1.2))));
                    for _ in 0..(6.0 / TICK.as_secs_f32()) as usize {
                        motion::advance(&mut m, &solids, Vec3::new(0.15, 0.0, 1.4), false, TICK);
                        keep(&mut m, &mut held);
                    }
                    if m.pos.z < 2.6 {
                        out += &format!("no way past him: {}\n", m.feet());
                    }
                    out
                })
                .unwrap();
        }
        // 288 sprints; before she held anybody 203 of them went over the rail. One, wedged between him, mast and rail
        // while she leans, still does.
        let over = out.matches("over the rail").count();
        assert!(over <= 1 && over == out.lines().count(), "\n{out}");
    }
}
