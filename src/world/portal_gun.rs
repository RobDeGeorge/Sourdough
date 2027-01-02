//! The portal gun (the owner's note 56): left mouse button the blue portal, right one the orange. Its bolt flies to where
//! one looks; there a portal opens if wall, rock or ground is even enough, else it only sprays. What the two are to each
//! other is in `portal.rs`, how one sees through them in `see_through.rs`, how one goes through in `player/through.rs`.
//! It is taken with G like all that one holds (`in_hand.rs`); put back in its place it closes both.

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::hearing::{heard, of_a_gun};
use super::holster::Pouch;
use super::in_hand::{Carried, Glows, Kept, POST, Place, dark_wood, keep, pieces};
use super::loose::Loose;
use super::origin::Origin;
use super::painted::Painted;
use super::portal::{self, HALF, Portal, Way};
use super::see_through::Portals;
use super::swing::{Heft, Pose, SWORD, Sway};
use super::tiles::{Land, Plan, Raw};
use super::{Burst, pseudo_rand};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::messages::ToUi;
use crate::player::motion::{Motion, met_by_blows};
use crate::player::{CameraSystems, MoveMode, Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const FILE: &str = "things/portal-gun.glb";
/// What it is kept in on the leg: `models/holster.py`, in the gun's own axes.
const HOLSTER: &str = "things/holster.glb";
/// Where it lies until the laboratory has a stand for it, from the middle of the workshop's round.
const LIES: Vec2 = Vec2::new(POST.x - 0.6, POST.y - 1.3);
/// How high its grip hangs over that stand.
const OVER: f32 = 1.03;
/// The stand's name in the laboratory's file.
const STAND: &str = "Stand_Portal_Gun";
/// In the hand: right of the eye, below it and before it.
pub(super) const HELD: Vec3 = Vec3::new(0.17, -0.19, -0.36);
/// The middle of its muzzle, from the grip.
const MUZZLE: Vec3 = Vec3::new(0.0, 0.078, -0.277);
/// As far as it shoots, and how fast a bolt flies there.
const FAR: f32 = 90.0;
const FAST: f32 = 85.0;
/// From one shot to the next, in seconds.
const RESTS: f32 = 0.28;
/// How uneven a place may be for a portal, in metres either way.
const UNEVEN: f32 = 0.17;
const GLOW: f32 = 900.0;

#[derive(Resource)]
struct Coming(Handle<Gltf>);

#[derive(Component)]
struct Gun {
    /// Seconds until it can shoot again.
    rests: f32,
    /// How far back the last shot has thrown it, 0 to 1.
    kicked: f32,
    sway: Sway,
}

/// One of the two moons about the core; the second turns the other way.
#[derive(Component)]
struct Moon(f32);

/// The stand it lies on until there is another.
#[derive(Component)]
struct Trestle;

/// What is on its way flies to the same place in the land, though the middle of the numbers has moved.
fn move_along(mut bolts: Query<&mut Bolt>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        for mut bolt in &mut bolts {
            bolt.from -= off;
            bolt.to -= off;
            if let Some(opens) = &mut bolt.opens {
                opens.at -= off;
            }
        }
    }
}

/// On its way to where it opens, or does not.
#[derive(Component)]
struct Bolt {
    which: usize,
    from: Vec3,
    to: Vec3,
    /// Out of what it meets there.
    out: Vec3,
    age: f32,
    opens: Option<Portal>,
}

#[derive(Resource)]
struct Leather(Handle<Gltf>);

/// The holster's strap is there twice: over the gun, and open as soon as the hand goes there.
#[derive(Component)]
struct Strap {
    shut: bool,
}

#[derive(Resource)]
struct Light {
    ball: Handle<Mesh>,
    looks: [Handle<StandardMaterial>; 2],
}

pub struct PortalGunPlugin;

impl Plugin for PortalGunPlugin {
    fn build(&self, app: &mut App) {
        keep::<Gun>(app);
        app.add_systems(PreUpdate, move_along);
        app.add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, sew.run_if(resource_exists::<Leather>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, buckles.after(super::in_hand::Shows).in_set(crate::state::Playing))
            .add_systems(Update, set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, (wield.in_set(super::in_hand::Holds), from_the_barrel.after(super::apart::keep), fly, closes, heard_going).chain().after(CameraSystems).in_set(crate::state::Playing))
            .add_systems(FixedUpdate, things_go_through.in_set(crate::state::Playing));
    }
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    commands.remove_resource::<Coming>();
    commands.remove_resource::<Leather>();
    if area.def.tiles && switches.on("portals") {
        commands.insert_resource(Coming(assets.load(FILE)));
        if switches.on("holster") {
            commands.insert_resource(Leather(assets.load(HOLSTER)));
        }
    }
}

fn sew(
    mut commands: Commands,
    coming: Res<Leather>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Leather>();
    let paints = super::yard::paints(HOLSTER, gltf, &assets, &looks, &mut painted, &area);
    let holds = commands.spawn(((InArea, Layer::People), Name::new("Holster"), Switch::new("holster"), Pouch("Portal_Gun"), Transform::default(), Visibility::Hidden)).id();
    for (name, shape, paint, at) in pieces(gltf, &paints, &nodes, &shapes) {
        let mut part = commands.spawn((Name::new("Holster_Part"), Visibility::Inherited, Mesh3d(shape), MeshMaterial3d(paint), at, ChildOf(holds)));
        if name != "Holster" {
            part.insert(Strap { shut: name == "Holster_Shut" });
        }
    }
}

fn buckles(mode: Single<&MoveMode, With<Player>>, guns: Query<&Carried, With<Gun>>, mut straps: Query<(&Strap, &mut Visibility)>) {
    // Whoever sits or rides has it in there, though it counts as in the hand.
    let hangs = guns.iter().any(|gun| gun.place != Place::Hand || !super::in_hand::free(**mode));
    for (strap, mut seen) in &mut straps {
        seen.set_if_neq(if strap.shut == hangs { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn set_up(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, mut looks, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Painted>>),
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
    for (name, one) in &gltf.named_materials {
        if (name.starts_with("Portal_Glow") || &**name == "Portal_Core")
            && let Some(its) = paints.get(&one.id())
            && let Some(mut paint) = painted.get_mut(its)
        {
            paint.extension.surface.by_itself();
            paint.base.emissive_exposure_weight = 1.0;
            paint.base.emissive = paint.base.emissive * GLOW;
            glows.push((its.clone(), paint.base.emissive));
        }
    }
    let rack = Transform::from_translation(foot + Vec3::Y * OVER).with_rotation(Quat::from_rotation_y(2.2));
    let gun = commands
        .spawn((
            (InArea, Layer::Things),
            Name::new("Portal_Gun"),
            Switch::new("portals"),
            Carried::new("Portal_Gun", 3, Some(rack)),
            Glows { paints: glows, now: 1.0 },
            Gun { rests: 0.0, kicked: 0.0, sway: default() },
            rack,
            Visibility::default(),
        ))
        .id();
    for (name, shape, paint, at) in pieces(gltf, &paints, &nodes, &shapes) {
        let mut part = commands.spawn((Name::new("Portal_Gun_Part"), Mesh3d(shape), MeshMaterial3d(paint), at, NotShadowCaster, ChildOf(gun)));
        match name.as_str() {
            "Portal_Moon_A" => _ = part.insert(Moon(1.0)),
            "Portal_Moon_B" => _ = part.insert(Moon(-0.7)),
            _ => {}
        }
    }
    // A foot, a pole and a plate, for the time being.
    let wood = painted.add(dark_wood(&area));
    let foot_of = commands.spawn(((InArea, Layer::Things), Trestle, Name::new("Portal_Gun_Stand"), Switch::new("portals"), Transform::from_translation(foot), Visibility::default(), RigidBody::Static, Collider::compound(vec![(Vec3::Y * 0.45, Quat::IDENTITY, Collider::cylinder(0.16, 0.90))]))).id();
    for (shape, high) in [(Cylinder::new(0.17, 0.05), 0.025), (Cylinder::new(0.045, 0.90), 0.45), (Cylinder::new(0.12, 0.04), 0.90)] {
        commands.spawn((Name::new("Portal_Gun_Part"), Mesh3d(meshes.add(shape)), MeshMaterial3d(wood.clone()), Transform::from_xyz(0.0, high, 0.0), ChildOf(foot_of)));
    }
    let glow = [LinearRgba::rgb(0.10, 0.45, 1.0), LinearRgba::rgb(1.0, 0.42, 0.06)].map(|c| looks.add(StandardMaterial { base_color: Color::BLACK, emissive: c * 6000.0, emissive_exposure_weight: 1.0, unlit: false, ..default() }));
    commands.insert_resource(Light { ball: meshes.add(Sphere::new(0.05)), looks: glow });
}

/// The laboratory keeps a place for it: that is its own from then on.
impl Kept for Gun {
    const STAND: &'static str = STAND;
    type Until = Trestle;
}

/// What a bolt meets, and whether a portal holds on it.
#[derive(SystemParam)]
struct Walls<'w, 's> {
    space: SpatialQuery<'w, 's>,
    owners: Query<'w, 's, &'static ColliderOf>,
    bodies: Query<'w, 's, &'static RigidBody>,
    paints: Query<'w, 's, &'static GltfMaterialName>,
}

impl Walls<'_, '_> {
    /// Rock, ground and wall hold one; not a door or a ship, and in the laboratory only what was made for it.
    fn holds(&self, what: Entity) -> bool {
        let body = self.owners.get(what).map_or(what, |c| c.body);
        self.bodies.get(body).is_ok_and(|b| b.is_static()) && self.paints.get(what).map_or(true, |paint| takes(&paint.0))
    }

    fn portal(&self, hit: Vec3, normal: Vec3, look: Vec3, filter: &SpatialQueryFilter) -> Option<Portal> {
        const BEFORE: f32 = 0.45;
        let depth = |p: Vec3, out: Vec3| {
            let hit = self.space.cast_ray(p + out * BEFORE, Dir3::new(-out).ok()?, BEFORE + 0.6, false, filter)?;
            self.holds(hit.entity).then_some((hit.distance - BEFORE, hit.normal))
        };
        // Rock faces every way within a hand's breadth: what counts is how the whole place lies.
        let first = Portal::on(hit, normal, look);
        let mut out = normal;
        for i in 0..8 {
            let (s, c) = (i as f32 / 8.0 * std::f32::consts::TAU).sin_cos();
            if let Some((_, n)) = depth(hit + first.turn * (Vec2::new(c, s) * HALF * 0.7).extend(0.0), normal) {
                out += n;
            }
        }
        let wish = Portal::on(hit, out, look);
        let out = wish.out();
        let mut found = portal::fits(wish, 0.6, |p| depth(p, out).is_some_and(|(d, _)| d.abs() < UNEVEN))?;
        // In front of whatever stands out of the wall there.
        let mut proud = 0.0f32;
        for ring in [0.0, 0.35, 0.7, 1.0] {
            for i in 0..12 {
                let (s, c) = (i as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                let (d, _) = depth(found.at + found.turn * (Vec2::new(c, s) * HALF * ring).extend(0.0), out)?;
                proud = proud.max(-d);
            }
        }
        found.at += out * proud.min(UNEVEN);
        Some(found)
    }
}

/// By the name of its paint: everything out in the world, and of the laboratory its white walls only.
fn takes(paint: &str) -> bool {
    !paint.starts_with("Lab_") || paint == "Lab_Portal_Wall"
}

/// Whether the button went down just now. It has to be told of the letting go too: `down && !replace(..)` skipped
/// that, and the orange portal could be shot only once in a whole game.
fn clicked(was: &mut bool, down: bool) -> bool {
    let before = std::mem::replace(was, down);
    down && !before
}

fn wield(
    mut commands: Commands,
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    player: Single<(Entity, &Motion, &MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    walls: Walls,
    light: Option<Res<Light>>,
    mut pressed: Local<bool>,
    mut guns: Query<(&Carried, &mut Gun, &mut Transform), (Without<PlayerCamera>, Without<Moon>)>,
    mut moons: Query<(&Moon, &mut Transform), Without<PlayerCamera>>,
    (mut ui, switches): (MessageWriter<ToUi>, Res<Switches>),
) {
    let (me, motion, mode) = *player;
    let second = clicked(&mut pressed, intent.second);
    let dt = time.delta_secs();
    for (carried, mut gun, mut at) in &mut guns {
        gun.rests -= dt;
        gun.kicked *= (-9.0 * dt).exp();
        for (moon, mut at) in &mut moons {
            at.rotate_local_z(moon.0 * (0.5 + 16.0 * gun.kicked) * dt);
        }
        if carried.place != Place::Hand || !matches!(mode, MoveMode::Walk | MoveMode::Fly) {
            continue;
        }
        let pace = if motion.ground.is_some() { motion.vel.with_y(0.0).length() } else { 0.0 };
        gun.sway.step(&Heft { lags: 0.9, ..SWORD }, Vec2::new(intent.yaw, intent.pitch), pace, dt);
        let kick = gun.kicked;
        let pose = gun.sway.put_on(Pose { at: HELD + Vec3::new(0.0, 0.012, 0.055) * kick, turn: Quat::from_rotation_y(0.05) * Quat::from_rotation_x(0.13 * kick) });
        let pose = carried.draw.put_on(pose);
        *at = Transform { translation: camera.transform_point(pose.at), rotation: camera.rotation * pose.turn, scale: Vec3::ONE };
        if !carried.draw.ready() {
            continue;
        }

        let which = if intent.use_hand { 0 } else if second { 1 } else { continue };
        let Some(light) = light.as_ref().filter(|_| gun.rests <= 0.0) else { continue };
        (gun.rests, gun.kicked) = (RESTS, 1.0);
        let look = *camera.forward();
        let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities([me]);
        // It flies no further than what it meets first, and there only what `holds` takes a portal: no ship, no boat, no crate.
        let hit = walls.space.cast_ray(camera.translation, camera.forward(), FAR, false, &met_by_blows(me));
        let to = camera.translation + look * hit.map_or(FAR, |h| h.distance);
        let opens = hit.filter(|h| walls.holds(h.entity)).and_then(|h| walls.portal(to, h.normal, look, &filter));
        commands.spawn((
            (InArea, Layer::Things),
            Bolt { which, from: at.transform_point(MUZZLE), to, out: hit.map_or(-look, |h| h.normal), age: 0.0, opens },
            Mesh3d(light.ball.clone()),
            MeshMaterial3d(light.looks[which].clone()),
            Transform::from_translation(at.transform_point(MUZZLE)),
            NotShadowCaster,
        ));
        ui.write(of_a_gun(&switches, &camera, if which == 0 { "portal_blue" } else { "portal_orange" }, at.transform_point(MUZZLE), 0.55, (0.55, default())));
    }
}

/// A bolt begins at the barrel as it is drawn, after `apart.rs` has given it its place: as the rifle's beam does (note 187).
fn from_the_barrel(guns: Query<(&Carried, &Transform), (With<Gun>, Without<Bolt>)>, mut bolts: Query<(&mut Bolt, &mut Transform)>) {
    let Some((_, gun)) = guns.iter().find(|(c, _)| c.place == Place::Hand) else { return };
    for (mut bolt, mut at) in bolts.iter_mut().filter(|(b, _)| b.age == 0.0) {
        bolt.from = gun.transform_point(MUZZLE);
        at.translation = bolt.from;
    }
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut open: ResMut<Portals>,
    mut bolts: Query<(Entity, &mut Bolt, &mut Transform), Without<PlayerCamera>>,
    (mut bursts, mut ui, switches): (MessageWriter<Burst>, MessageWriter<ToUi>, Res<Switches>),
) {
    for (one, mut bolt, mut at) in &mut bolts {
        bolt.age += time.delta_secs();
        let long = bolt.from.distance(bolt.to) / FAST;
        let k = (bolt.age / long.max(0.02)).min(1.0);
        at.translation = bolt.from.lerp(bolt.to, k);
        // Drawn out along its way.
        at.look_to(bolt.to - bolt.from, Vec3::Y);
        at.scale = Vec3::new(1.0, 1.0, 5.0) * (0.8 + 0.3 * pseudo_rand((bolt.age * 400.0) as u32));
        if k < 1.0 {
            continue;
        }
        commands.entity(one).despawn();
        let (gain, way) = heard(&camera, bolt.to, 16.0);
        let other = open.0[1 - bolt.which];
        match bolt.opens.filter(|new| other.is_none_or(|other| portal::apart(new, &other))) {
            Some(new) => {
                open.0[bolt.which] = Some(new);
                ui.write(of_a_gun(&switches, &camera, "portal_open", bolt.to, 1.0, (gain, way)));
            }
            None => {
                bursts.write(Burst { at: bolt.to + bolt.out * 0.05, sparks: 14 });
                ui.write(of_a_gun(&switches, &camera, "portal_no", bolt.to, 0.8, (gain * 0.8, way)));
            }
        }
    }
}

/// Whoever goes through hears it.
fn heard_going(player: Single<&Motion, With<Player>>, camera: Single<&Transform, With<PlayerCamera>>, switches: Res<Switches>, mut was: Local<bool>, mut ui: MessageWriter<ToUi>) {
    if !std::mem::replace(&mut *was, player.flung) && player.flung {
        ui.write(of_a_gun(&switches, &camera, "portal_through", camera.translation - Vec3::Y * 0.3, 0.6, (0.6, default())));
    }
}

/// Put back in its place, it takes its portals with it.
fn closes(guns: Query<&Carried, With<Gun>>, mut open: ResMut<Portals>, mut had: Local<bool>) {
    let has = guns.iter().any(|gun| gun.place != Place::Rack);
    if std::mem::replace(&mut *had, has) && !has {
        *open = default();
    }
}

/// Whatever can be thrown goes through as well: a stone, a ball, a crate that fits.
fn things_go_through(
    time: Res<Time>,
    open: Res<Portals>,
    mut things: Query<(&mut Position, &mut Rotation, &mut LinearVelocity, &mut AngularVelocity), With<Loose>>,
) {
    let [Some(a), Some(b)] = open.0 else { return };
    for (mut at, mut turn, mut speed, mut spin) in &mut things {
        let Some(way) = [Way { from: a, to: b }, Way { from: b, to: a }].into_iter().find(|w| falls_in(&w.from, at.f32(), speed.0, time.delta_secs())) else { continue };
        let turns = way.turns();
        let out = way.to.out();
        // As far before the other as it still was from this one, and a little more.
        let before = -way.from.seen(at.f32()).z;
        let place = way.place(at.f32());
        let place = place + out * (before + 0.05 - (place - way.to.at).dot(out)).max(0.0);
        at.0 = place.real();
        turn.0 = turns * turn.0;
        speed.0 = way.speed(speed.0);
        spin.0 = turns * spin.0;
    }
}

/// Asked before the wall is met: afterwards its speed is gone.
fn falls_in(from: &Portal, at: Vec3, speed: Vec3, dt: f32) -> bool {
    let (out, far) = (from.out(), -from.seen(at).z);
    let into = -speed.dot(out);
    // On the floor also what lies there.
    let wants = into > 0.4 || out.y > 0.7;
    wants && far > 0.0 && far < 0.26 + into.max(0.0) * dt * 2.0 && from.holds(at, 0.12)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_the_laboratory_only_its_white_walls_take_one() {
        assert!(takes("Lab_Portal_Wall") && takes("Rock") && !takes("Lab_Pane_Front") && !takes("Lab_Floor"));
    }

    #[test]
    fn every_press_of_the_right_button_shoots_once() {
        let mut was = false;
        let shots = [false, true, true, true, false, false, true, false, true, true].map(|down| clicked(&mut was, down));
        assert_eq!(shots, [false, true, false, false, false, false, true, false, true, false]);
    }

    #[test]
    fn a_thing_goes_in_before_the_wall_has_stopped_it() {
        let wall = Portal::on(Vec3::new(0.0, 1.25, 0.0), Vec3::X, Vec3::X);
        let at = |x: f32, z: f32| Vec3::new(x, 1.2, z);
        assert!(falls_in(&wall, at(0.5, 0.0), Vec3::NEG_X * 12.0, 0.0156), "thrown");
        assert!(!falls_in(&wall, at(1.5, 0.0), Vec3::NEG_X * 12.0, 0.0156), "not there yet");
        assert!(!falls_in(&wall, at(0.2, 0.0), Vec3::X * 3.0, 0.0156), "it has just come out");
        assert!(!falls_in(&wall, at(0.2, 0.5), Vec3::NEG_X * 3.0, 0.0156), "beside it");
        assert!(!falls_in(&wall, at(0.2, 0.0), Vec3::ZERO, 0.0156), "it only lies there");
    }
}
