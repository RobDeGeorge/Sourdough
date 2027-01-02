//! The laser rifle (the owner's note 57). Left mouse button: a beam that is there at once as far as one sees, lights up
//! what it passes and what it meets, and leaves a mark that glows and cools. Right button: through the scope, eight times
//! nearer. What it strikes hears of it by `Struck`, dry wood catches fire, and an open portal lets the beam through.
//! It is taken with G like all that one holds: `in_hand.rs`.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::beam::BeamMaterial;
use super::hearing::{heard, of_a_gun};
use super::in_hand::{Carried, Glows, Kept, POST, Place, dark_wood, keep, pieces};
use super::loose::Loose;
use super::origin::Origin;
use super::painted::Painted;
use super::portal::{Portal, Way};
use super::see_through::Portals;
use super::shots::ragged;
use super::swing::{Heft, Pose, SWORD, Sway};
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use super::{Burst, Dust, Ignite, Splash, Struck};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::messages::ToUi;
use crate::player::motion::{Motion, met_by_blows};
use crate::player::outside::Outside;
use crate::player::{CameraSystems, MoveMode, Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const FILE: &str = "things/laser-rifle.glb";
/// Where it lies until the laboratory has a stand for it, from the middle of the workshop's round.
const LIES: Vec2 = Vec2::new(POST.x + 0.9, POST.y - 1.6);
const OVER: f32 = 1.03;
const STAND: &str = "Stand_Laser_Rifle";
/// At the hip; and with the eye behind the scope, whose eyepiece is 15 cm over the grip.
pub(super) const HIP: Vec3 = Vec3::new(0.18, -0.20, -0.26);
const AIMED: Vec3 = Vec3::new(0.0, -0.15, -0.19);
const MUZZLE: Vec3 = Vec3::new(0.0, 0.07, -0.862);
/// How many times nearer the scope brings things, and how long it takes to be behind it.
pub(super) const NEARER: f32 = 8.0;
const LIFTS: f32 = 0.16;
/// From here on, of the way up, one sees through the glass and not the rifle.
const BEHIND: f32 = 0.86;
const FAR: f32 = 600.0;
const RESTS: f32 = 0.85;
/// So hard it strikes: 1 is a quick blow with the sword.
const HARD: f32 = 1.5;
/// Seconds that a beam is seen, and that a mark glows and stays.
const LASTS: f32 = 0.38;
/// Beside whoever shot it goes out sooner: from then on its near end runs along it, so many metres a second.
const LETS_GO: f32 = 0.09;
const RUNS: f32 = 90.0;
/// Nobody gets so far in a moment: whoever does went through a portal, and the beam stays behind.
const LEAPS: f32 = 3.0;
const GLOWS: f32 = 7.0;
const STAYS: f32 = 60.0;
const MARKS: usize = 24;
const RED: LinearRgba = LinearRgba::rgb(1.0, 0.10, 0.045);

#[derive(Resource)]
struct Coming(Handle<Gltf>);

#[derive(Component)]
struct Rifle {
    rests: f32,
    kicked: f32,
    /// 0 at the hip, 1 behind the scope.
    raised: f32,
    sway: Sway,
    /// Where its muzzle is and which way it looks, while it is in the hand.
    tip: Option<(Vec3, Vec3)>,
    /// One looks through the glass: then the beam begins below it, and no rifle is seen.
    through: bool,
}

#[derive(Component)]
struct Trestle;

/// One piece of a beam: from wall to wall, or from portal to portal.
#[derive(Component)]
struct Beam {
    age: f32,
    /// Half as wide as when it is fresh.
    wide: f32,
    look: Look,
    bright: f32,
    /// This piece came out of the rifle and hangs on its muzzle: `hangs`.
    of_gun: bool,
}

/// The core has an edge, the light round it has none.
enum Look {
    Core(Handle<StandardMaterial>),
    Soft(Handle<BeamMaterial>),
}

/// The light at the rifle's own muzzle.
#[derive(Component)]
struct AtTheMuzzle;

#[derive(Component)]
struct Flash {
    age: f32,
    bright: f32,
}

#[derive(Component)]
struct Mark {
    age: f32,
    /// Metres: 0 for the rifle's small ones.
    wide: f32,
    look: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct Kit {
    rod: Handle<Mesh>,
    sheet: Handle<Mesh>,
    burnt: Handle<Image>,
    /// What a fire leaves, and what still glows in it.
    soot: [Handle<Image>; 2],
}

/// The dark round of the scope, over the whole picture.
#[derive(Component)]
struct Round;

pub struct RiflePlugin;

impl Plugin for RiflePlugin {
    fn build(&self, app: &mut App) {
        keep::<Rifle>(app);
        app.add_message::<Brand>()
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, (wield.in_set(super::in_hand::Holds), brand, from_the_barrel.after(super::apart::keep), fade).chain().after(CameraSystems).after(super::in_hand::Shows).in_set(crate::state::Playing));
    }
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    commands.remove_resource::<Coming>();
    if area.def.tiles && switches.on("rifle") {
        commands.insert_resource(Coming(assets.load(FILE)));
    }
}

/// A round picture: `of` gives white and how much of it there is, by the distance from the middle, 0 to 1 at the rim.
fn round(size: u32, of: impl Fn(Vec2) -> (u8, f32)) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / size as f32 * 2.0 - 1.0;
            let (white, much) = of(p);
            data.extend([white, white, white, (much.clamp(0.0, 1.0) * 255.0) as u8]);
        }
    }
    Image::new(Extent3d { width: size, height: size, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// Soot by a place from -1 to 1: torn like smoke, and never so thick that nothing is seen of what is under it.
fn soot(p: Vec2) -> f32 {
    let far = p.length() + 0.55 * (ragged(p * 2.1 + 31.0) - 0.5) + 0.30 * (ragged(p * 6.0 + 4.0) - 0.5);
    let grain = 0.72 + 0.56 * (ragged(p * 11.0 + 13.0) - 0.25);
    0.84 * (smooth(0.0, 1.0, (0.78 - far) / 0.62) * grain).min(1.0) * ((1.0 - p.length()) / 0.12).clamp(0.0, 1.0)
}

/// What still glows in it: a few pieces near the middle.
fn embers(p: Vec2) -> f32 {
    let far = p.length() + 0.6 * (ragged(p * 2.8 + 50.0) - 0.5);
    ((0.52 - far) / 0.40).clamp(0.0, 1.0) * ((ragged(p * 12.0 + 70.0) - 0.42) / 0.22).clamp(0.0, 1.0)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// What the scope lays over the picture: black but for a round, two hairs, and a small ring in the middle.
fn glass(p: Vec2) -> (u8, f32) {
    let r = p.length();
    let dark = smooth(0.90, 0.965, r);
    let hair = |across: f32, along: f32| (1.0 - smooth(0.0011, 0.0030, across.abs())) * smooth(0.035, 0.05, along.abs());
    let thick = |across: f32, along: f32| (1.0 - smooth(0.0045, 0.0070, across.abs())) * smooth(0.42, 0.44, along.abs());
    let ring = 1.0 - smooth(0.0012, 0.0032, (r - 0.022).abs());
    let lines = hair(p.x, p.y).max(hair(p.y, p.x)).max(thick(p.x, p.y)).max(thick(p.y, p.x)).max(ring) * 0.85;
    (0, dark.max(lines))
}

fn set_up(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, looks, mut painted, mut images): (ResMut<Assets<Mesh>>, Res<Assets<StandardMaterial>>, ResMut<Assets<Painted>>, ResMut<Assets<Image>>),
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let (Some(gltf), Some(plan)) = (gltfs.get(&coming.0), plans.get(&land.plan)) else { return };
    let Some(middle) = plan.place("workshop") else { return };
    // Not before the ground there has come.
    let Some(ground) = land.spot(plan, &raws, middle + LIES) else { return };
    commands.remove_resource::<Coming>();
    let off = origin.here(IVec2::ZERO);
    let foot = Vec3::new(middle.x + LIES.x + off.x, ground.high, middle.y + LIES.y + off.y);

    let paints = super::yard::paints(FILE, gltf, &assets, &looks, &mut painted, &area);
    let mut glows = vec![];
    if let Some(its) = gltf.named_materials.get("Rifle_Glow").and_then(|m| paints.get(&m.id()))
        && let Some(mut glow) = painted.get_mut(its)
    {
        glow.extension.surface.by_itself();
        glow.base.emissive_exposure_weight = 1.0;
        glow.base.emissive = glow.base.emissive * 900.0;
        glows.push((its.clone(), glow.base.emissive));
    }
    let rack = Transform::from_translation(foot + Vec3::Y * OVER).with_rotation(Quat::from_rotation_y(2.6));
    let rifle = commands
        .spawn((
            (InArea, Layer::Things),
            Name::new("Laser_Rifle"),
            Switch::new("rifle"),
            Carried::new("Laser_Rifle", 4, Some(rack)),
            Glows { paints: glows, now: 1.0 },
            Rifle { rests: 0.0, kicked: 0.0, raised: 0.0, sway: default(), tip: None, through: false },
            rack,
            Visibility::default(),
        ))
        .id();
    for (_, shape, paint, at) in pieces(gltf, &paints, &nodes, &shapes) {
        commands.spawn((Name::new("Laser_Rifle_Part"), Mesh3d(shape), MeshMaterial3d(paint), at, NotShadowCaster, ChildOf(rifle)));
    }
    let dark = painted.add(dark_wood(&area));
    let pole = commands.spawn(((InArea, Layer::Things), Trestle, Name::new("Laser_Rifle_Stand"), Switch::new("rifle"), Transform::from_translation(foot), Visibility::default(), RigidBody::Static, Collider::compound(vec![(Vec3::Y * 0.45, Quat::IDENTITY, Collider::cylinder(0.16, 0.90))]))).id();
    for (shape, high) in [(Cylinder::new(0.17, 0.05), 0.025), (Cylinder::new(0.045, 0.90), 0.45), (Cylinder::new(0.12, 0.04), 0.90)] {
        commands.spawn((Name::new("Laser_Rifle_Part"), Mesh3d(meshes.add(shape)), MeshMaterial3d(dark.clone()), Transform::from_xyz(0.0, high, 0.0), ChildOf(pole)));
    }
    let burnt = images.add(round(64, |p| {
        let turn = p.y.atan2(p.x);
        let ragged = 0.07 * (turn * 5.0).sin() + 0.05 * (turn * 11.0 + 1.0).sin();
        (255, 1.0 - smooth(0.25, 0.92, p.length() + ragged))
    }));
    let soot = [images.add(round(128, |p| (255, soot(p)))), images.add(round(128, |p| ((embers(p) * 255.0) as u8, 1.0)))];
    commands.insert_resource(Kit { rod: meshes.add(Cylinder::new(1.0, 1.0)), sheet: meshes.add(Rectangle::new(1.0, 1.0)), burnt, soot });
    // As high as the picture and as wide as high, with black on both sides.
    let black = || (Node { flex_grow: 1.0, height: percent(100), ..default() }, BackgroundColor(Color::BLACK));
    let scope = images.add(round(1024, glass));
    commands
        .spawn(((InArea, Layer::Things), Round, Name::new("Scope"), GlobalZIndex(-5), Visibility::Hidden, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }))
        .with_children(|over| {
            over.spawn(black());
            over.spawn((ImageNode::new(scope), Node { height: percent(100), aspect_ratio: Some(1.0), flex_shrink: 0.0, ..default() }));
            over.spawn(black());
        });
}

/// The laboratory keeps a place for it: that is its own from then on.
impl Kept for Rifle {
    const STAND: &'static str = STAND;
    type Until = Trestle;
}

/// Where a straight line next goes into an open portal, no further than `far`: how far that is, and the way on.
pub(super) fn enters(open: &Portals, from: Vec3, look: Vec3, far: f32) -> Option<(f32, Way)> {
    let [Some(a), Some(b)] = open.0 else { return None };
    let goes = |p: &Portal| p.crossed(from, from + look * far).map(|k| k * far);
    [Way { from: a, to: b }, Way { from: b, to: a }].into_iter().filter_map(|w| Some((goes(&w.from)?, w))).min_by(|a, b| a.0.total_cmp(&b.0))
}

fn wield(
    mut commands: Commands,
    (time, kit, open, switches): (Res<Time>, Option<Res<Kit>>, Res<Portals>, Res<Switches>),
    mut intent: ResMut<PlayerIntent>,
    player: Single<(Entity, &Motion, &MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    (space, sea, bodies, kinds, places): (SpatialQuery, Sea, Query<&ColliderOf>, Query<&RigidBody>, Query<&GlobalTransform>),
    mut guns: Query<(&mut Carried, &mut Rifle, &mut Transform, &mut Visibility), (Without<PlayerCamera>, Without<Round>)>,
    mut things: Query<(&mut Loose, Forces), Without<Rifle>>,
    mut round: Query<&mut Visibility, With<Round>>,
    marks: Query<(Entity, &Mark)>,
    (mut looks, mut softs): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<BeamMaterial>>),
    (mut struck, mut blows, mut splashes, mut bursts, mut dusts, mut ignites, mut ui): (MessageWriter<Struck>, MessageWriter<super::Blow>, MessageWriter<Splash>, MessageWriter<Burst>, MessageWriter<Dust>, MessageWriter<Ignite>, MessageWriter<ToUi>),
) {
    let (me, motion, mode) = *player;
    let dt = time.delta_secs();
    // On land without a rifle nothing brings it back.
    if guns.is_empty() {
        intent.zoom = 1.0;
    }
    for (mut carried, mut gun, mut at, mut seen) in &mut guns {
        gun.rests -= dt;
        let was = gun.tip.take();
        gun.kicked *= (-7.0 * dt).exp();
        let held = carried.place == Place::Hand && matches!(mode, MoveMode::Walk | MoveMode::Fly);
        let ready = carried.draw.ready();
        let up = if held && intent.second { 1.0 } else { 0.0 };
        gun.raised = if held && ready { gun.raised + (up - gun.raised).clamp(-dt / LIFTS, dt / LIFTS) } else { 0.0 };
        let raised = smooth(0.0, 1.0, gun.raised);
        let through = raised > BEHIND;
        gun.through = through;
        intent.zoom = if through { NEARER } else { 1.0 + 0.5 * raised };
        for mut round in &mut round {
            round.set_if_neq(if through { Visibility::Inherited } else { Visibility::Hidden });
        }
        if !held {
            continue;
        }
        if through {
            seen.set_if_neq(Visibility::Hidden);
        }
        let pace = if motion.ground.is_some() { motion.vel.with_y(0.0).length() } else { 0.0 };
        gun.sway.step(&Heft { lags: 1.3, ..SWORD }, Vec2::new(intent.yaw, intent.pitch), pace, dt);
        let kick = gun.kicked;
        let hip = gun.sway.put_on(Pose { at: HIP, turn: Quat::from_rotation_y(0.03) });
        let aimed = Pose { at: AIMED, turn: Quat::IDENTITY };
        let mut pose = hip.towards(aimed, raised);
        if ready {
            carried.pose = Pose { at: HIP, turn: Quat::from_rotation_y(0.03) }.towards(aimed, raised);
        }
        pose.at += Vec3::new(0.0, 0.010, 0.075) * kick;
        pose.turn *= Quat::from_rotation_x(0.07 * kick);
        let pose = carried.draw.put_on(pose);
        *at = Transform { translation: camera.transform_point(pose.at), rotation: camera.rotation * pose.turn, scale: Vec3::ONE };
        let muzzle = if through { camera.transform_point(Vec3::new(0.0, -0.06, -0.3)) } else { at.transform_point(MUZZLE) };
        gun.tip = Some((muzzle, *camera.forward())).filter(|_| was.is_none_or(|(was, _)| was.distance(muzzle) < LEAPS));

        let Some(kit) = kit.as_ref().filter(|_| ready && intent.use_hand && gun.rests <= 0.0) else { continue };
        (gun.rests, gun.kicked) = (RESTS, 1.0);
        gun.tip = Some((muzzle, *camera.forward()));
        ui.write(of_a_gun(&switches, &camera, "laser", muzzle, 0.7, (0.7, default())));
        commands.spawn(((InArea, Layer::Things), AtTheMuzzle, Flash { age: 0.0, bright: 90_000.0 }, PointLight { color: RED.into(), range: 9.0, radius: 0.05, shadow_maps_enabled: false, ..default() }, Transform::from_translation(muzzle)));

        let (mut from, mut look, mut starts, mut left) = (camera.translation, *camera.forward(), muzzle, FAR);
        // In at one portal and out at the other, but not for ever between two that face each other.
        for piece in 0..5 {
            let filter = met_by_blows(me);
            let Ok(way) = Dir3::new(look) else { break };
            let hit = space.cast_ray(from, way, left, false, &filter);
            let far = hit.map_or(left, |h| h.distance);
            let goes_on = enters(&open, from, look, far + 0.3);
            let to = from + look * goes_on.map_or(far, |(d, _)| d);
            draw(&mut commands, &mut looks, &mut softs, kit, starts, to, piece == 0);
            if let Some(top) = sea.surface(to) && to.y < top && from.y > top {
                let p = from.lerp(to, (from.y - top) / (from.y - to.y));
                splashes.write(Splash { at: p, strength: 0.30 });
                dusts.write(Dust { at: p, push: Vec3::Y * 1.2, wide: 0.12, puffs: 3 });
            }
            if let Some((d, on)) = goes_on {
                (starts, look) = (on.place(to), on.turns() * look);
                from = starts + look * 0.02;
                left -= d;
                continue;
            }
            let Some(hit) = hit else { break };
            let body = bodies.get(hit.entity).map_or(hit.entity, |c| c.body);
            let strikes = Struck { body, at: to, push: look * HARD };
            struck.write(strikes);
            blows.write(strikes.blow(super::By::Shot));
            ignites.write(Ignite(body));
            bursts.write(Burst { at: to + hit.normal * 0.03, sparks: 16 });
            dusts.write(Dust { at: to, push: hit.normal * 0.5 + Vec3::Y * 0.4, wide: 0.05, puffs: 2 });
            commands.spawn(((InArea, Layer::Things), Flash { age: 0.0, bright: 220_000.0 }, PointLight { color: RED.into(), range: 14.0, radius: 0.05, shadow_maps_enabled: false, ..default() }, Transform::from_translation(to + hit.normal * 0.25)));
            let (gain, side) = heard(&camera, to, 22.0);
            ui.write(ToUi::Sound { what: "hiss", gain: gain * 0.5, way: side });
            if let Ok((mut thing, mut forces)) = things.get_mut(body) {
                thing.taken();
                forces.apply_linear_impulse_at_point(look * 7.0, to);
            } else if let Ok(kind) = kinds.get(body) {
                if let Ok(normal) = Dir3::new(hit.normal) {
                    mark(&mut commands, kit, &mut looks, &marks, &places, (to, normal), 0.17, 0.0, (hit.entity, places.get(hit.entity).ok().filter(|_| !kind.is_static())));
                }
            }
            break;
        }
    }
}

/// The rifle has its place now: `apart.rs` has taken it clear of the legs, and to the shoulder of whoever is seen from outside. Beam
/// and light begin at the barrel as it is drawn, and not where it was before that, beside the scope (the owner's note 187).
#[allow(clippy::type_complexity)]
fn from_the_barrel(
    outside: Res<Outside>,
    space: SpatialQuery,
    me: Single<Entity, With<Player>>,
    mut guns: Query<(&mut Rifle, &Transform)>,
    mut lights: Query<&mut Transform, (With<AtTheMuzzle>, Without<Rifle>)>,
    mut beams: Query<(&Beam, &mut Transform), (Without<Rifle>, Without<AtTheMuzzle>)>,
) {
    for (mut gun, at) in &mut guns {
        if gun.through {
            continue;
        }
        let Some((tip, _)) = &mut gun.tip else { continue };
        *tip = at.transform_point(MUZZLE);
        let tip = *tip;
        for mut light in &mut lights {
            light.translation = tip;
        }
        // What is hit the crosshair says. From outside one sees what stands between that and the barrel: there the beam ends, to look at.
        if outside.off == 0.0 {
            continue;
        }
        for (beam, mut at) in beams.iter_mut().filter(|(b, _)| b.of_gun && b.age == 0.0) {
            let to = at.translation + at.rotation * Vec3::Y * at.scale.y / 2.0;
            let Ok((way, long)) = Dir3::new_and_length(to - tip) else { continue };
            let Some(hit) = space.cast_ray(tip, way, long, false, &met_by_blows(*me)).filter(|h| h.distance > 0.02 && h.distance < long - 0.05) else { continue };
            *at = Transform { translation: tip + way * hit.distance / 2.0, rotation: Quat::from_rotation_arc(Vec3::Y, *way), scale: at.scale.with_y(hit.distance) };
            debug!("the beam ends {:.2} m from the barrel, {:.2} m short", hit.distance, long - hit.distance);
        }
    }
}

/// Something hot burnt a spot there, so wide in metres; it cools and fades as the rifle's do. `on` is the solid part it is on.
#[derive(Message, Clone, Copy, Debug)]
pub struct Brand {
    pub at: Vec3,
    pub normal: Vec3,
    pub wide: f32,
    pub on: Entity,
}

/// So old a wide one is when it comes: a metre of white-hot ground would be a lamp.
const DULL: f32 = 4.0;
/// Wider than this it is what a fire leaves.
const LARGE: f32 = 0.5;

fn brand(
    mut commands: Commands,
    kit: Option<Res<Kit>>,
    mut brands: MessageReader<Brand>,
    marks: Query<(Entity, &Mark)>,
    (bodies, kinds, places): (Query<&ColliderOf>, Query<&RigidBody>, Query<&GlobalTransform>),
    mut looks: ResMut<Assets<StandardMaterial>>,
) {
    let Some(kit) = kit else { return };
    for spot in brands.read() {
        // What can be carried or broken takes its mark along nowhere: only what stays, or flies as a whole, gets one.
        let still = kinds.get(bodies.get(spot.on).map_or(spot.on, |c| c.body)).is_ok_and(|k| !k.is_dynamic());
        let Ok(normal) = Dir3::new(spot.normal) else { continue };
        if still {
            mark(&mut commands, &kit, &mut looks, &marks, &places, (spot.at, normal), spot.wide, DULL, (spot.on, places.get(spot.on).ok().filter(|_| kinds.get(spot.on).is_ok_and(|k| !k.is_static()))));
        }
    }
}

/// A burnt spot; the oldest makes room for it. On something that moves, whose place is given, it goes along.
#[allow(clippy::too_many_arguments)]
fn mark(commands: &mut Commands, kit: &Kit, looks: &mut Assets<StandardMaterial>, marks: &Query<(Entity, &Mark)>, places: &Query<&GlobalTransform>, (at, normal): (Vec3, Dir3), wide: f32, age: f32, (on, moves): (Entity, Option<&GlobalTransform>)) {
    if marks.iter().len() >= MARKS && let Some((oldest, _)) = marks.iter().max_by(|a, b| a.1.age.total_cmp(&b.1.age)) {
        commands.entity(oldest).try_despawn();
    }
    let fire = wide > LARGE;
    // Where it has burnt already it burns anew: one over the other they would be a black hole.
    for (old, _) in marks.iter().filter(|(e, m)| fire && m.wide > LARGE && places.get(*e).is_ok_and(|p| p.translation().distance(at) < 0.35 * wide)) {
        commands.entity(old).try_despawn();
    }
    let [dark, hot] = if fire { &kit.soot } else { &[kit.burnt.clone(), kit.burnt.clone()] };
    let look = looks.add(StandardMaterial {
        base_color: Color::linear_rgba(0.004, 0.003, 0.003, 0.9),
        base_color_texture: Some(dark.clone()),
        emissive_texture: Some(hot.clone()),
        emissive_exposure_weight: 1.0,
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 1.0,
        depth_bias: 40.0,
        ..default()
    });
    // A wide one lies higher, or the ground comes through it where it is not flat.
    let flat = Transform::from_translation(at + normal * (0.012 + 0.02 * wide)).looking_to(-normal, normal.any_orthonormal_vector()).with_scale(Vec3::splat(wide));
    // Each lies another way round.
    let turn = if fire { (at.x * 7.3 + at.y * 3.1 + at.z * 5.7).rem_euclid(1.0) * std::f32::consts::TAU } else { 0.0 };
    let flat = flat * Transform::from_rotation(Quat::from_rotation_z(turn));
    let mark = ((InArea, Layer::Things), Mark { age, wide: if fire { wide } else { 0.0 }, look: look.clone() }, Mesh3d(kit.sheet.clone()), MeshMaterial3d(look), NotShadowCaster);
    match moves {
        // On the ship it flies along.
        Some(place) => _ = commands.spawn((mark, GlobalTransform::from(flat).reparented_to(place), ChildOf(on))),
        None => _ = commands.spawn((mark, flat)),
    }
}

/// How large something is that shines so brightly, in metres.
pub(super) fn wide(lumens: f32) -> f32 {
    (lumens / 600_000.0).clamp(0.05, 0.45)
}

/// Light for a moment, where something was shot or hit, in the colour of what it was.
pub(super) fn flash(commands: &mut Commands, at: Vec3, bright: f32, colour: LinearRgba) {
    commands.spawn((
        (InArea, Layer::Things),
        Flash { age: 0.0, bright },
        PointLight { color: colour.into(), range: 9.0, radius: wide(bright), shadow_maps_enabled: false, ..default() },
        Transform::from_translation(at),
    ));
}

/// White-hot in the middle, red round that, and a wide faint glow: the haze it lights on its way.
fn draw(commands: &mut Commands, looks: &mut Assets<StandardMaterial>, softs: &mut Assets<BeamMaterial>, kit: &Kit, from: Vec3, to: Vec3, of_gun: bool) {
    let Ok((way, long)) = Dir3::new_and_length(to - from) else { return };
    let turn = Quat::from_rotation_arc(Vec3::Y, *way);
    for (wide, colour, bright, soft) in [(0.006, LinearRgba::rgb(1.0, 0.72, 0.60), 30_000.0, 0.0), (0.026, RED, 6_000.0, 3.0), (0.110, RED, 340.0, 4.0)] {
        let look = match soft > 0.0 {
            true => Look::Soft(softs.add(BeamMaterial::ray(colour.with_alpha(bright), way, soft))),
            false => Look::Core(looks.add(StandardMaterial { base_color: Color::BLACK, emissive: colour * bright, emissive_exposure_weight: 1.0, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() })),
        };
        let mut rod = commands.spawn_empty();
        match &look {
            Look::Core(look) => rod.insert(MeshMaterial3d(look.clone())),
            Look::Soft(look) => rod.insert(MeshMaterial3d(look.clone())),
        };
        rod.insert((
            (InArea, Layer::Things),
            Beam { age: 0.0, wide, look, bright, of_gun },
            Mesh3d(kit.rod.clone()),
            Transform { translation: from + *way * long / 2.0, rotation: turn, scale: Vec3::new(wide, long, wide) },
            NotShadowCaster,
        ));
    }
}

/// A beam that came out of a muzzle and glows for so long already: where its near end is now, and how much of it is seen.
/// It hangs on the muzzle wherever that goes, and ends where it struck; whoever ran on used to have it in the back (the owner's
/// note 158). Turned aside it fades, and turned away, or with its end passed, there is none.
fn hangs((tip, looks): (Vec3, Vec3), to: Vec3, age: f32) -> Option<(Vec3, f32)> {
    let (way, long) = Dir3::new_and_length(to - tip).ok()?;
    let seen = smooth(0.55, 0.90, way.dot(looks));
    let gone = (age - LETS_GO).max(0.0) * RUNS;
    (seen > 0.0 && gone < long).then(|| (tip + *way * gone, seen))
}

/// How bright a mark still glows after so many seconds, and in which colour: yellow, then red, then only black.
fn cools(age: f32) -> LinearRgba {
    let hot = (1.0 - age / GLOWS).clamp(0.0, 1.0);
    LinearRgba::rgb(1.0, 0.10 + 0.45 * hot * hot, 0.02 + 0.12 * hot.powi(4)) * (9_000.0 * hot.powi(3))
}

fn fade(
    mut commands: Commands,
    time: Res<Time>,
    (mut looks, mut softs): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<BeamMaterial>>),
    mut beams: Query<(Entity, &mut Beam, &mut Transform)>,
    guns: Query<&Rifle>,
    mut flashes: Query<(Entity, &mut Flash, &mut PointLight)>,
    mut marks: Query<(Entity, &mut Mark)>,
) {
    let dt = time.delta_secs();
    for (one, mut beam, mut at) in &mut beams {
        beam.age += dt;
        let left = (1.0 - beam.age / LASTS).max(0.0);
        if left == 0.0 {
            commands.entity(one).despawn();
            continue;
        }
        let mut seen = 1.0;
        if beam.of_gun {
            let to = at.translation + at.rotation * Vec3::Y * at.scale.y / 2.0;
            let Some((near, much)) = guns.iter().find_map(|gun| gun.tip).and_then(|tip| hangs(tip, to, beam.age)) else {
                commands.entity(one).despawn();
                continue;
            };
            let Ok((way, long)) = Dir3::new_and_length(to - near) else { continue };
            (at.translation, at.rotation, at.scale.y) = (near.midpoint(to), Quat::from_rotation_arc(Vec3::Y, *way), long);
            seen = much;
            if let Look::Soft(soft) = &beam.look && let Some(mut look) = softs.get_mut(soft) {
                look.set_way(way);
            }
        }
        at.scale = Vec3::new(beam.wide * (0.4 + 0.6 * left), at.scale.y, beam.wide * (0.4 + 0.6 * left));
        let bright = beam.bright * left * left * seen;
        match &beam.look {
            Look::Core(core) => {
                if let Some(mut look) = looks.get_mut(core) {
                    let was = look.emissive;
                    let most = was.red.max(1e-6);
                    look.emissive = LinearRgba::rgb(was.red / most, was.green / most, was.blue / most) * bright;
                }
            }
            Look::Soft(soft) => {
                if let Some(mut look) = softs.get_mut(soft) {
                    look.set_strength(bright);
                }
            }
        }
    }
    for (one, mut flash, mut light) in &mut flashes {
        flash.age += dt;
        let left = (1.0 - flash.age / LASTS).max(0.0);
        light.intensity = flash.bright * left * left;
        if left == 0.0 {
            commands.entity(one).despawn();
        }
    }
    for (one, mut mark) in &mut marks {
        let was = mark.age;
        mark.age += dt;
        if mark.age > STAYS {
            commands.entity(one).despawn();
        } else if was < GLOWS || mark.age > STAYS - 4.0 {
            if let Some(mut look) = looks.get_mut(&mark.look) {
                look.emissive = cools(mark.age);
                look.base_color.set_alpha(0.9 * ((STAYS - mark.age) / 4.0).min(1.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    #[test]
    fn a_mark_cools_from_yellow_to_red_to_nothing() {
        let (hot, warm, cold) = (cools(0.0), cools(3.5), cools(GLOWS));
        assert!(hot.green / hot.red > 2.0 * warm.green / warm.red);
        assert!(hot.red > 5.0 * warm.red && warm.red > 0.0 && cold.red == 0.0);
    }

    /// The owner's note 187: aiming level, up, down and at a run, with the rifle taken to the shoulder after it was put before the eyes.
    #[test]
    fn the_beam_begins_at_the_barrel_as_it_is_drawn() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default())).init_resource::<Outside>();
        app.finish();
        app.world_mut().spawn(Player::default());
        app.update();
        for (pitch, run) in [(0.0, 0.0), (0.9, 0.0), (-0.9, 0.0), (0.0, 8.0)] {
            let eye = Transform::from_xyz(0.0, 2.0, -run * 0.1).with_rotation(Quat::from_rotation_x(pitch));
            let before = Transform { translation: eye.transform_point(HIP), ..eye };
            let drawn = Transform { translation: before.translation + Vec3::new(0.05, -0.22, -0.18), ..eye };
            let far = eye.translation + eye.forward() * 20.0;
            let world = app.world_mut();
            let gun = world.spawn((Rifle { rests: 0.0, kicked: 1.0, raised: 0.0, sway: default(), tip: Some((before.transform_point(MUZZLE), *eye.forward())), through: false }, drawn)).id();
            let light = world.spawn((AtTheMuzzle, Transform::from_translation(before.transform_point(MUZZLE)))).id();
            world.run_system_once(from_the_barrel).unwrap();
            let (tip, looks) = world.get::<Rifle>(gun).unwrap().tip.unwrap();
            let (near, _) = hangs((tip, looks), far, 0.0).unwrap();
            let muzzle = drawn.transform_point(MUZZLE);
            assert!(near.distance(muzzle) < 0.02 && world.get::<Transform>(light).unwrap().translation.distance(muzzle) < 0.02, "{pitch} {run}");
            assert!(near.distance(before.transform_point(MUZZLE)) > 0.2, "it was no test");
            world.despawn(gun);
            world.despawn(light);
        }
    }

    /// The owner's note 158: running, sliding, jumping, past the very place it struck, and turning round.
    #[test]
    fn nobody_runs_through_ones_own_beam() {
        const TICK: f32 = 1.0 / 60.0;
        for (pace, up, turns) in [(8.0, 0.0, 0.0), (14.0, -3.0, 0.0), (8.0, 4.0, 0.0), (8.0, 0.0, 9.0), (0.0, 0.0, 14.0), (-8.0, 0.0, 0.0)] {
            for far in [0.4, 1.5, 6.0, 300.0] {
                // The eye looks a little aside of where the muzzle is, as in the hand.
                let (start, to) = (Vec3::new(0.18, 1.5, -0.9), Vec3::new(0.0, 1.6, -0.9 - far));
                let mut ticks = 0;
                for n in 0..(LASTS / TICK) as u32 {
                    let t = n as f32 * TICK;
                    let looks = Quat::from_rotation_y(turns * t) * Vec3::NEG_Z;
                    let tip = start + Vec3::new(0.0, up * t, -pace * t);
                    let Some((near, seen)) = hangs((tip, looks), to, t) else { continue };
                    ticks += 1;
                    assert!((0.0..=1.0).contains(&seen) && seen > 0.0);
                    for k in 0..=20 {
                        let p = near.lerp(to, k as f32 / 20.0);
                        assert!((p - tip).dot(looks) > -1e-4, "{p} lies behind the muzzle at {tip}, {far} m, {pace} m/s, after {t} s");
                    }
                    // Beside whoever shot, it is over by then.
                    assert!(t <= 0.15 || near.distance(tip) > 4.0, "{t}");
                }
                assert!(ticks > 0, "fired, it is there at once");
                assert!(far < 100.0 || turns > 0.0 || ticks > 20, "a long one is seen to its end: {ticks}");
            }
        }
        assert!(hangs((Vec3::ZERO, Vec3::NEG_Z), Vec3::Z, 0.0).is_none(), "passed");
    }

    #[test]
    fn what_a_fire_leaves_is_torn_and_hides_not_all() {
        let all: Vec<Vec2> = (0..1600).map(|i| Vec2::new((i % 40) as f32 + 0.5, (i / 40) as f32 + 0.5) / 20.0 - 1.0).collect();
        assert!(all.iter().all(|p| soot(*p) <= 0.85), "something of what is under it is always seen");
        let middle: Vec<f32> = all.iter().filter(|p| p.length() < 0.3).map(|p| soot(*p)).collect();
        assert!(middle.iter().sum::<f32>() / middle.len() as f32 > 0.5, "but it is dark");
        let round: Vec<f32> = (0..64).map(|k| Vec2::from_angle(k as f32 / 64.0 * std::f32::consts::TAU)).map(|way| (0..50).rev().map(|i| i as f32 / 50.0).find(|r| soot(way * *r) > 0.12).unwrap_or(0.0)).collect();
        let (least, most) = (round.iter().copied().fold(1.0, f32::min), round.iter().copied().fold(0.0, f32::max));
        assert!(most - least > 0.25, "its border is torn: {least} to {most}");
        assert!((0..64).all(|k| soot(Vec2::from_angle(k as f32)) < 1e-4));
        let glows = all.iter().filter(|p| embers(**p) > 0.3).count() as f32 / all.len() as f32;
        assert!((0.01..0.15).contains(&glows), "{glows} of it glows");
    }

    #[test]
    fn a_beam_goes_in_at_one_portal_and_out_at_the_other() {
        let open = Portals([Some(Portal::on(Vec3::new(0.0, 1.5, 0.0), Vec3::X, Vec3::X)), Some(Portal::on(Vec3::new(20.0, 1.5, 9.0), Vec3::NEG_X, Vec3::X))]);
        let (far, way) = enters(&open, Vec3::new(5.0, 1.5, 0.2), Vec3::NEG_X, 30.0).expect("it is in the way");
        assert!((far - 5.0).abs() < 1e-3);
        assert!((way.turns() * Vec3::NEG_X).distance(Vec3::NEG_X) < 1e-3);
        assert!(way.place(Vec3::new(0.0, 1.5, 0.2)).distance(Vec3::new(20.0, 1.5, 9.2)) < 1e-3);
        assert!(enters(&open, Vec3::new(5.0, 1.5, 3.0), Vec3::NEG_X, 30.0).is_none(), "beside it");
        assert!(enters(&open, Vec3::new(5.0, 1.5, 0.2), Vec3::NEG_X, 3.0).is_none(), "a wall stands before it");
        assert!(enters(&Portals([open.0[0], None]), Vec3::new(5.0, 1.5, 0.2), Vec3::NEG_X, 30.0).is_none(), "one alone leads nowhere");
    }

    #[test]
    fn the_scope_is_open_in_the_middle_and_dark_at_the_rim() {
        assert_eq!(glass(Vec2::new(0.3, 0.2)).1, 0.0);
        assert_eq!(glass(Vec2::new(0.9, 0.5)).1, 1.0);
        assert!(glass(Vec2::new(0.0, 0.3)).1 > 0.5, "a hair");
        assert_eq!(glass(Vec2::ZERO).1, 0.0, "nothing before the target itself");
    }
}
