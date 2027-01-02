//! The hop glass (the owner's note 127): a glass ball in brass, thrown to where one wants to be. Hold the left button and it
//! flies further, let go and it is on its way; where it breaks one stands a moment later. It never sets anybody down where a
//! body has no room: then it comes back to the hand.

use avian3d::prelude::*;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::beam::BeamMaterial;
use super::hearing::of_a_gun;
use super::holster::Pouch;
use super::in_hand::{Carried, Glows, Place, pieces};
use super::painted::{Painted, dressed};
use super::portal::Way;
use super::see_through::Portals;
use super::swing::{Heft, Pose, SWORD, Sway};
use super::water::Sea;
use super::{Burst, Splash};
use crate::area::{CurrentArea, InArea};
use crate::messages::{ToGame, ToUi};
use crate::player::motion::{BODY_HEIGHT, BODY_RADIUS, HALF_HEIGHT, LOOSE, LOW_HALF, Motion, body_collider, low_collider};
use crate::player::moves::Moves;
use crate::player::swim::Swim;
use crate::player::{CameraSystems, MoveMode, Player, PlayerCamera, PlayerIntent};
use crate::state::{AppState, Hop};
use crate::switches::{Switch, Switches};
use crate::world::layers::Layer;

pub(super) const NAME: &str = "Hop_Glass";
const FILE: &str = "things/hop-glass.glb";
/// In the hand, and drawn back for a throw.
pub(super) const HELD: Vec3 = Vec3::new(0.19, -0.17, -0.40);
const BACK: Vec3 = Vec3::new(0.09, 0.09, 0.17);
/// As fast as it leaves the hand after a mere click and after the longest pull, in metres a second, and how long that takes.
const SLOWEST: f32 = 8.0;
const FASTEST: f32 = 24.0;
const PULLS: f32 = 0.7;
const FALLS: f32 = 13.0;
/// After so many seconds in the air it has gone nowhere.
const LONGEST: f32 = 7.0;
/// From when it breaks until one stands there, in seconds.
const MOMENT: f32 = 0.10;
/// Until there is another on the stand.
const ANEW: f32 = 4.0;
const GLOW: f32 = 1500.0;
pub(crate) const BALL: f32 = 0.036;

#[derive(Resource)]
struct Coming(Handle<Gltf>);

#[derive(Component, Default)]
struct Glass {
    /// How long it has been drawn back.
    pulled: Option<f32>,
    /// Its place on the stand, and how long until there is one again.
    home: Option<Transform>,
    anew: Option<f32>,
    sway: Sway,
}

/// The light that winds in it.
#[derive(Component)]
struct Swirl;

/// Thrown, from there and at that speed, so many seconds ago.
#[derive(Component)]
struct Flies {
    from: Vec3,
    speed: Vec3,
    age: f32,
    all: f32,
}

impl Flies {
    fn at(&self, age: f32) -> Vec3 {
        self.from + self.speed * age - Vec3::Y * 0.5 * FALLS * age * age
    }

    fn fast(&self, age: f32) -> Vec3 {
        self.speed - Vec3::Y * FALLS * age
    }
}

/// Somebody is about to stand there.
#[derive(Component)]
struct Arrives {
    feet: Vec3,
    low: bool,
    left: f32,
}

/// The light it leaves behind.
#[derive(Component)]
struct Pop {
    age: f32,
    look: Handle<BeamMaterial>,
}

#[derive(Resource)]
struct Kit {
    parts: Vec<(String, Handle<Mesh>, Handle<Painted>, Transform)>,
    round: Handle<Mesh>,
}

/// From further off nobody sees the light turn in it.
const SEEN: f32 = 60.0;

/// Whether one is in the hand, thrown, about to be there again, or stands where it can be seen.
#[allow(clippy::type_complexity)]
fn matters(
    glass: Query<(&Carried, &Glass, &GlobalTransform)>,
    away: Query<(), Or<(With<Flies>, With<Arrives>, With<Pop>)>>,
    eye: Option<Single<&Transform, With<PlayerCamera>>>,
    mut awake: Local<crate::state::Awake>,
) -> bool {
    let near = |at: &GlobalTransform| eye.as_ref().is_none_or(|eye| eye.translation.distance_squared(at.translation()) < SEEN * SEEN);
    let does = |(carried, glass, at): (&Carried, &Glass, &GlobalTransform)| match carried.place {
        _ if glass.home.is_none() || glass.anew.is_some() || glass.pulled.is_some() => true,
        Place::Hand => true,
        Place::Belt => false,
        Place::Rack => near(at),
    };
    awake.while_(!away.is_empty() || glass.iter().any(does))
}

pub struct HopPlugin;

impl Plugin for HopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hop>()
            .add_systems(PreUpdate, move_along)
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(
                Update,
                (stands, wield.in_set(super::in_hand::Holds), fly, arrive, pop)
                    .chain()
                    .after(CameraSystems)
                    .after(super::in_hand::Shows)
                    .in_set(crate::state::Playing)
                    .run_if(resource_exists::<Kit>.and_then(matters)),
            )
            .add_systems(Update, draws_shut.after(super::in_hand::Shows).in_set(crate::state::Playing).run_if(resource_exists::<Kit>));
    }
}

/// What is on its way flies to the same place in the land, though the middle of the numbers has moved.
fn move_along(mut flying: Query<&mut Flies>, mut coming: Query<&mut Arrives>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        flying.iter_mut().for_each(|mut f| f.from -= off);
        coming.iter_mut().for_each(|mut a| a.feet -= off);
    }
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    commands.remove_resource::<Coming>();
    commands.remove_resource::<Kit>();
    if area.def.tiles && switches.on("hop_glass") {
        commands.insert_resource(Coming(assets.load(FILE)));
    }
}

fn set_up(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    (mut meshes, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>),
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = super::yard::paints(FILE, gltf, &assets, &looks, &mut painted, &area);
    let mut glows = vec![];
    if let Some(its) = gltf.named_materials.get("Hop_Glow").and_then(|m| paints.get(&m.id()))
        && let Some(mut paint) = painted.get_mut(its)
    {
        paint.extension.surface.by_itself();
        paint.base.emissive_exposure_weight = 1.0;
        paint.base.emissive = paint.base.emissive * GLOW;
        glows.push((its.clone(), paint.base.emissive));
    }
    let (pouch, parts): (Vec<_>, Vec<_>) = pieces(gltf, &paints, &nodes, &shapes).into_iter().partition(|p| p.0.starts_with("Hop_Pouch"));
    let holds = commands.spawn(((InArea, Layer::People), Name::new("Hop_Pouch"), Switch::new("hop_glass"), Pouch(NAME), Transform::default(), Visibility::Hidden)).id();
    for (name, shape, paint, at) in pouch {
        commands.spawn((Name::new("Hop_Pouch_Part"), Mouth { shut: name == "Hop_Pouch_Shut" }, Visibility::Inherited, Mesh3d(shape), MeshMaterial3d(paint), at, ChildOf(holds)));
    }
    // It has no place before the laboratory stands.
    let glass = commands
        .spawn((
            (InArea, Layer::Things),
            Name::new(NAME),
            Switch::new("hop_glass"),
            Carried::new(NAME, 6, None),
            Glows { paints: glows, now: 1.0 },
            Glass::default(),
            Transform::default(),
            Visibility::Hidden,
        ))
        .id();
    dress(&mut commands, glass, &parts);
    commands.insert_resource(Kit { parts, round: meshes.add(Sphere::new(1.0)) });
}

/// The pouch is there twice: open, with the glass in it, and drawn shut as soon as the hand has taken that out, and until one
/// that was thrown and comes back is there again. Whoever sits or rides has it in there, though it counts as in the hand.
#[derive(Component)]
struct Mouth {
    shut: bool,
}

fn draws_shut(mode: Single<&MoveMode, With<Player>>, mut glass: Query<(&Carried, &mut Visibility), (With<Glass>, Without<Mouth>)>, flying: Query<(), With<Flies>>, mut mouths: Query<(&Mouth, &mut Visibility)>) {
    let thrown = !flying.is_empty();
    let out = thrown || glass.iter().any(|(g, _)| g.place == Place::Hand && g.draw.ready() && super::in_hand::free(**mode));
    // It is in the air and not in the pouch as well.
    for (_, mut seen) in glass.iter_mut().filter(|(g, _)| thrown && g.place == Place::Belt) {
        seen.set_if_neq(Visibility::Hidden);
    }
    for (mouth, mut seen) in &mut mouths {
        seen.set_if_neq(if mouth.shut == out { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn dress(commands: &mut Commands, whole: Entity, parts: &[(String, Handle<Mesh>, Handle<Painted>, Transform)]) {
    for (name, shape, paint, at) in parts {
        let mut part = commands.spawn((Name::new("Hop_Glass_Part"), Mesh3d(shape.clone()), MeshMaterial3d(paint.clone()), *at, NotShadowCaster, ChildOf(whole)));
        if name == "Hop_Glass_Swirl" {
            part.insert(Swirl);
        }
    }
}

/// Its stand is the third in the row, as far from the rifle's as that is from the portal gun's; a plain one, for now.
/// Those two are in the laboratory's file, and may come before the glass or after it.
fn stands(
    mut commands: Commands,
    time: Res<Time>,
    named: Query<(&Name, &GlobalTransform), Without<Carried>>,
    mut glass: Query<(&mut Carried, &mut Glass, &mut Transform)>,
    (mut meshes, mut painted, area): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>, Res<CurrentArea>),
    mut asks: Local<f32>,
) {
    for (mut carried, mut glass, mut at) in &mut glass {
        if let Some(left) = glass.anew {
            let left = left - time.delta_secs();
            glass.anew = (left > 0.0).then_some(left);
            if left <= 0.0 && let Some(home) = glass.home {
                (carried.rack, *at) = (Some(home), home);
            }
        }
        // All names are gone through once a second, and only until the stands are there.
        *asks -= time.delta_secs();
        if glass.home.is_some() || *asks > 0.0 {
            continue;
        }
        *asks = 1.0;
        let find = |what: &str| named.iter().find(|(name, _)| name.as_str() == what).map(|(_, at)| at.compute_transform());
        let (Some(gun), Some(rifle)) = (find("Stand_Portal_Gun"), find("Stand_Laser_Rifle")) else { continue };
        let place = Transform { translation: rifle.translation + (rifle.translation - gun.translation), ..rifle };
        (glass.home, carried.rack) = (Some(place), Some(place));
        if carried.place == Place::Rack {
            *at = place;
        }
        // The other two hang so high over the floor.
        const OVER: f32 = 1.22;
        const TALL: f32 = 1.06;
        // Painted, or the light of the hall, which is no lamp of the engine, would pass it by.
        let dark = painted.add(dressed("Hop_Glass_Stand", StandardMaterial { base_color: Color::linear_rgb(0.060, 0.066, 0.074), perceptual_roughness: 0.42, ..default() }, &area));
        let mut rim = dressed("Hop_Glass_Rim", StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.45, 1.35, 1.60), emissive_exposure_weight: 0.0, ..default() }, &area);
        rim.extension.surface.by_itself();
        let rim = painted.add(rim);
        commands.spawn((
            (InArea, Layer::Things),
            Name::new("Hop_Glass_Stand"),
            Switch::new("hop_glass"),
            Mesh3d(meshes.add(ConicalFrustum { radius_top: 0.13, radius_bottom: 0.20, height: TALL })),
            MeshMaterial3d(dark),
            Transform::from_translation(place.translation - Vec3::Y * (OVER - TALL * 0.5)),
            RigidBody::Static,
            Collider::cylinder(0.18, TALL),
            // Light runs round its top and round its foot, as with the other two.
            children![
                (Mesh3d(meshes.add(Torus { minor_radius: 0.007, major_radius: 0.128 })), MeshMaterial3d(rim.clone()), Transform::from_xyz(0.0, TALL * 0.5, 0.0), NotShadowCaster),
                (Mesh3d(meshes.add(Torus { minor_radius: 0.009, major_radius: 0.204 })), MeshMaterial3d(rim), Transform::from_xyz(0.0, 0.009 - TALL * 0.5, 0.0), NotShadowCaster),
            ],
        ));
    }
}

/// Where it is, as the eye sees it, `k` of the way drawn back, and how the hand lies round it: the fingers point to its -z, the thumb
/// to its y. Held it lies in the open palm, the arm comes up from below right; drawn back the palm is behind it.
pub(crate) fn held(k: f32) -> Pose {
    let lies = |fingers: Vec3, palm: Vec3| {
        let thumb = fingers.cross(palm).normalize();
        Quat::from_mat3(&Mat3::from_cols(thumb.cross(-fingers.normalize()), thumb, -fingers.normalize()))
    };
    let (rests, back) = (lies(Vec3::new(-0.05, 0.60, -0.80), Vec3::new(-0.60, 0.60, 0.20)), lies(Vec3::new(0.0, 0.97, -0.10), Vec3::new(0.0, -0.10, -0.97)));
    Pose { at: HELD + BACK * k, turn: rests.slerp(back, k) }
}

/// How fast it leaves the hand after so long a pull.
fn throws(pulled: f32) -> f32 {
    let k = (pulled / PULLS).clamp(0.0, 1.0);
    SLOWEST + (FASTEST - SLOWEST) * k * (2.0 - k)
}

fn wield(
    mut commands: Commands,
    (time, kit, hop, switches): (Res<Time>, Res<Kit>, Res<Hop>, Res<Switches>),
    intent: Res<PlayerIntent>,
    player: Single<(Entity, &Motion, &MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    mut glass: Query<(&mut Carried, &mut Glass, &mut Transform), Without<PlayerCamera>>,
    mut swirls: Query<&mut Transform, (With<Swirl>, Without<PlayerCamera>, Without<Glass>)>,
    mut ui: MessageWriter<ToUi>,
) {
    let (me, motion, mode) = *player;
    let dt = time.delta_secs();
    for (mut carried, mut glass, mut at) in &mut glass {
        if carried.place == Place::Belt {
            glass.pulled = None;
            continue;
        }
        let pulled = glass.pulled.map_or(0.0, |p| (p / PULLS).min(1.0));
        swirls.iter_mut().for_each(|mut s| s.rotate_local_y((0.7 + 9.0 * pulled) * dt));
        if carried.place != Place::Hand || !matches!(mode, MoveMode::Walk) {
            glass.pulled = None;
            continue;
        }
        let pace = if motion.ground.is_some() { motion.vel.with_y(0.0).length() } else { 0.0 };
        glass.sway.step(&Heft { lags: 0.7, ..SWORD }, Vec2::new(intent.yaw, intent.pitch), pace, dt);
        let k = pulled * pulled * (3.0 - 2.0 * pulled);
        let pose = glass.sway.put_on(held(k));
        let pose = carried.draw.put_on(pose);
        *at = Transform { translation: camera.transform_point(pose.at), rotation: camera.rotation * pose.turn, scale: Vec3::ONE };
        if !carried.draw.ready() || intent.second {
            glass.pulled = None;
            continue;
        }
        if intent.use_hand && glass.pulled.is_none() {
            glass.pulled = Some(0.0);
        } else if let Some(pulled) = &mut glass.pulled {
            *pulled += dt;
        }
        if intent.using || intent.use_hand {
            continue;
        }
        let Some(pulled) = glass.pulled.take() else { continue };

        // It flies from before the eyes and not from the hand, or it would go past what one looks at; not from behind a wall.
        let look = *camera.forward();
        let eye = camera.translation;
        let filter = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([me]);
        let free = space.cast_ray(eye, camera.forward(), 0.4, true, &filter).is_none();
        let from = if free { eye + look * 0.35 - Vec3::Y * 0.05 } else { eye };
        let speed = (look + Vec3::Y * 0.10).normalize() * throws(pulled) + motion.vel * 0.5;
        let ball = commands.spawn(((InArea, Layer::Things), Name::new("Hop_Glass_Thrown"), Flies { from, speed, age: 0.0, all: 0.0 }, Transform::from_translation(from), Visibility::default())).id();
        dress(&mut commands, ball, &kit.parts);
        ui.write(of_a_gun(&switches, &camera, "portal_blue", from, 0.25, (0.25, default())));
        if hop.returns {
            // One keeps it: it is in the bag until it is back.
            carried.place = Place::Belt;
        } else {
            (carried.place, carried.rack, glass.anew) = (Place::Rack, None, Some(ANEW));
        }
    }
}

/// Where a body has room next to the place it broke at: the soles, and whether one has to crouch there. Everywhere it looks
/// can be reached from that place through the air, so nobody is set down in rock, under the land or behind a wall.
fn room(space: &SpatialQuery, filter: &SpatialQueryFilter, hit: Vec3, normal: Vec3, way: Vec3) -> Option<(Vec3, bool)> {
    let clear = hit + normal * 0.08;
    let out = normal.with_y(0.0);
    let feet = if normal.y > 0.6 {
        hit
    } else if normal.y < -0.6 {
        clear - Vec3::Y * (BODY_HEIGHT + 0.05)
    } else {
        // At a wall one hangs in the air for a moment, with the chest where it broke.
        hit + out.normalize_or_zero() * (BODY_RADIUS + 0.07) - Vec3::Y * 0.9
    };
    let back = -way.with_y(0.0).normalize_or_zero();
    let shapes = [(false, body_collider(), HALF_HEIGHT), (true, low_collider(), LOW_HALF)];
    shapes.iter().find_map(|(low, shape, half)| {
        [0.0, 0.25, 0.5, 0.9].into_iter().find_map(|b| {
            [0.03, 0.12, 0.25, 0.45, 0.8, -0.3, -0.7, 1.2].into_iter().map(|up| feet + back * b + Vec3::Y * up).find(|feet| {
                let middle = *feet + Vec3::Y * *half;
                let Ok((dir, far)) = Dir3::new_and_length(middle - clear) else { return false };
                space.shape_intersections(shape, middle, Quat::IDENTITY, filter).is_empty() && space.cast_ray(clear, dir, far, true, filter).is_none()
            })
        })
        .map(|feet| (feet, *low))
    })
}

fn fly(
    mut commands: Commands,
    (time, open, kit, switches, hop): (Res<Time>, Res<Portals>, Res<Kit>, Res<Switches>, Res<Hop>),
    player: Single<Entity, With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    (space, sea, owners, bodies): (SpatialQuery, Sea, Query<&ColliderOf>, Query<&RigidBody>),
    mut flying: Query<(Entity, &mut Flies, &mut Transform), Without<PlayerCamera>>,
    mut glass: Query<(&mut Carried, &mut Glass)>,
    mut lights: ResMut<Assets<BeamMaterial>>,
    (mut bursts, mut splashes, mut ui, mut game): (MessageWriter<Burst>, MessageWriter<Splash>, MessageWriter<ToUi>, MessageWriter<ToGame>),
) {
    // In pieces this long it is asked what it meets: the arc between two of them is as good as straight.
    const STEP: f32 = 1.0 / 60.0;
    let filter = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([*player]);
    for (one, mut ball, mut at) in &mut flying {
        let mut left = time.delta_secs().min(0.25);
        // Where it broke, if it did, and where one can stand there.
        let mut broke: Option<(Vec3, Option<(Vec3, bool)>)> = None;
        while left > 1e-5 && broke.is_none() {
            let dt = left.min(STEP);
            left -= dt;
            let (a, b) = (ball.at(ball.age), ball.at(ball.age + dt));
            ball.all += dt;
            let Ok((way, far)) = Dir3::new_and_length(b - a) else {
                ball.age += dt;
                continue;
            };
            let hit = space.cast_ray(a, way, far + BALL, true, &filter);
            // The wall behind a portal is solid, so that is asked first.
            let through = if let [Some(x), Some(y)] = open.0 {
                [Way { from: x, to: y }, Way { from: y, to: x }].into_iter().find_map(|w| w.ray(a, *way, far + 0.15).map(|r| (w, r.1)))
            } else {
                None
            };
            if let Some((through, from)) = through {
                let speed = through.speed(ball.fast(ball.age));
                (ball.from, ball.speed, ball.age) = (from, speed, 0.0);
            } else if let Some(hit) = hit {
                let place = a + *way * hit.distance;
                let body = owners.get(hit.entity).map_or(hit.entity, |c| c.body);
                // Nobody is put on or into what moves: the ship, a boat, a door.
                let firm = bodies.get(body).is_ok_and(|b| b.is_static());
                broke = Some((place, firm.then(|| room(&space, &filter, place, hit.normal, *way)).flatten()));
            } else if let Some(water) = sea.surface(b).filter(|w| b.y < *w && a.y >= *w - 0.3)
                && space.cast_ray(b.with_y(water), Dir3::NEG_Y, 1.3, true, &filter).is_none()
            {
                // Deep water: one is in it to the neck. Where it is shallow the ground stops it.
                let place = b.with_y(water);
                splashes.write(Splash { at: place, strength: 0.8 });
                broke = Some((place, room(&space, &filter, place - Vec3::Y * 0.9, Vec3::Y, *way).map(|_| (place - Vec3::Y * 1.3, false))));
            } else {
                ball.age += dt;
                if ball.all > LONGEST {
                    broke = Some((b, None));
                }
            }
        }
        at.translation = ball.at(ball.age);
        at.rotate_x(9.0 * time.delta_secs());
        let Some((place, stands)) = broke else { continue };
        commands.entity(one).despawn();
        bursts.write(Burst { at: place, sparks: 18 });
        let look = lights.add(BeamMaterial::halo(LinearRgba::rgb(0.18, 0.75, 1.0).with_alpha(0.0), 2.5));
        commands.spawn(((InArea, Layer::Things), Pop { age: 0.0, look: look.clone() }, Mesh3d(kit.round.clone()), MeshMaterial3d(look), Transform::from_translation(place).with_scale(Vec3::splat(0.1)), NotShadowCaster));
        let what = if stands.is_some() { "portal_open" } else { "portal_no" };
        ui.write(of_a_gun(&switches, &camera, what, place, 0.8, (0.6, default())));
        if let Some((feet, low)) = stands {
            commands.spawn((InArea, Arrives { feet, low, left: MOMENT }));
        }
        if stands.is_none() || hop.returns {
            for (mut carried, mut glass) in &mut glass {
                (carried.place, glass.anew) = (Place::Belt, None);
                carried.rack = glass.home;
                game.write(ToGame::InHand { what: Some(NAME.into()) });
            }
        }
    }
}

fn arrive(
    mut commands: Commands,
    (time, hop, switches): (Res<Time>, Res<Hop>, Res<Switches>),
    mut coming: Query<(Entity, &mut Arrives)>,
    player: Single<(Entity, &mut Player, &mut Motion, &MoveMode, &mut Moves, &mut Swim)>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    (mut bursts, mut ui): (MessageWriter<Burst>, MessageWriter<ToUi>),
) {
    let (me, mut player, mut motion, mode, mut moves, mut swim) = player.into_inner();
    for (one, mut to) in &mut coming {
        to.left -= time.delta_secs();
        if to.left > 0.0 {
            continue;
        }
        commands.entity(one).despawn();
        // Whoever has sat down or gone aboard in between stays there.
        if *mode != MoveMode::Walk {
            continue;
        }
        bursts.write(Burst { at: motion.pos, sparks: 14 });
        let low = to.low || motion.low;
        let mut there = Motion::standing_at(to.feet);
        if low {
            there.crouch();
        }
        there.vel = motion.vel * hop.keeps;
        if switches.on("hops_keep") {
            there.vel = along(&space, me, &there);
            moves.hops(&there, motion.low);
        } else {
            moves.stop();
        }
        *motion = there;
        player.arrives(&there);
        swim.set_if_neq(Swim::No);
        ui.write(of_a_gun(&switches, &camera, "portal_through", camera.translation - Vec3::Y * 0.3, 0.5, (0.5, default())));
    }
}

/// A wall this close ahead of where one arrives turns one along it, in metres.
const AHEAD: f32 = 0.5;

/// The speed one arrives with: along a wall close ahead, and nothing of it into the wall. In a corner both walls count.
fn along(space: &SpatialQuery, me: Entity, there: &Motion) -> Vec3 {
    // After a short hop one's own body still stands where one came from.
    let filter = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([me]);
    let mut flat = there.vel.with_y(0.0);
    for _ in 0..2 {
        let Ok(way) = Dir3::new(flat) else { break };
        let wall = [-0.6, 0.0, 0.6].into_iter().find_map(|up| {
            let hit = space.cast_ray(there.pos + Vec3::Y * up * there.half(), way, BODY_RADIUS + AHEAD, true, &filter)?;
            (hit.distance > 0.0 && hit.normal.y.abs() < 0.5).then(|| hit.normal.with_y(0.0).normalize_or_zero())
        });
        let Some(out) = wall else { break };
        flat -= out * flat.dot(out).min(0.0);
    }
    flat.with_y(there.vel.y)
}

/// How bright the light is so long after it broke, and how wide, in metres.
fn shines(age: f32) -> (f32, f32) {
    let k = (age / 0.35).min(1.0);
    (4_000.0 * (1.0 - k) * (1.0 - k), 0.15 + 0.75 * k * (2.0 - k))
}

fn pop(mut commands: Commands, time: Res<Time>, mut pops: Query<(Entity, &mut Pop, &mut Transform)>, mut lights: ResMut<Assets<BeamMaterial>>) {
    for (one, mut pop, mut at) in &mut pops {
        pop.age += time.delta_secs();
        let (bright, wide) = shines(pop.age);
        at.scale = Vec3::splat(wide);
        if let Some(mut look) = lights.get_mut(&pop.look) {
            look.set_strength(bright);
        }
        if bright == 0.0 {
            commands.entity(one).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::motion::{self, Solids, tests::{block, world}};
    use crate::player::moves::{Ask, Both, Flow, MovesRecipe, carried};
    use std::time::Duration;
    use bevy::ecs::system::RunSystemOnce;

    fn asks(solids: Vec<(Collider, Transform)>, hit: Vec3, normal: Vec3, way: Vec3) -> Option<(Vec3, bool)> {
        let mut app = world(solids);
        app.world_mut().run_system_once(move |space: SpatialQuery| room(&space, &SpatialQueryFilter::default(), hit, normal, way)).unwrap()
    }

    #[test]
    fn on_open_ground_one_stands_where_it_broke() {
        let (feet, low) = asks(vec![], Vec3::new(5.0, 0.0, 2.0), Vec3::Y, Vec3::new(1.0, -1.0, 0.0)).unwrap();
        assert!(!low && feet.distance(Vec3::new(5.0, 0.0, 2.0)) < 0.1, "{feet}");
    }

    #[test]
    fn at_a_wall_one_stands_before_it() {
        let wall = block(Vec3::new(1.0, 6.0, 20.0), Vec3::new(8.5, 3.0, 0.0));
        let (feet, _) = asks(vec![wall], Vec3::new(8.0, 2.0, 0.0), Vec3::NEG_X, Vec3::X).unwrap();
        assert!(feet.x < 8.0 - BODY_RADIUS && feet.x > 7.0 && feet.y > 0.0, "{feet}");
    }

    #[test]
    fn under_something_low_one_crouches_and_where_nobody_fits_nobody_is_put() {
        let over = |high: f32| block(Vec3::new(20.0, 1.0, 20.0), Vec3::new(5.0, high + 0.5, 0.0));
        let ask = |high: f32| asks(vec![over(high)], Vec3::new(5.0, 0.0, 0.0), Vec3::Y, Vec3::X);
        assert!(ask(1.35).is_some_and(|(feet, low)| low && feet.y < 0.2), "{:?}", ask(1.35));
        assert_eq!(ask(0.7), None);
        assert!(ask(3.0).is_some_and(|(_, low)| !low));
    }

    #[test]
    fn it_never_sets_one_down_behind_a_thin_wall() {
        // One and a half hand's breadths of room before a thin wall, and all the room one could want behind it.
        let near = block(Vec3::new(0.05, 6.0, 20.0), Vec3::new(5.0, 3.0, 0.0));
        let other = block(Vec3::new(1.0, 6.0, 20.0), Vec3::new(4.2, 3.0, 0.0));
        assert_eq!(asks(vec![near, other], Vec3::new(4.85, 0.0, 0.0), Vec3::Y, Vec3::NEG_X), None);
    }

    /// Somebody who moves as in the game, and the glass's second half.
    fn mover(solids: Vec<(Collider, Transform)>, feet: Vec3, vel: Vec3) -> App {
        let mut app = world(solids);
        app.insert_resource(Switches::with(&["hops_keep"])).init_resource::<Hop>().add_message::<Burst>().add_message::<ToUi>();
        app.world_mut().spawn((PlayerCamera::default(), Transform::default()));
        let motion = Motion { vel, ..Motion::standing_at(feet) };
        app.world_mut().spawn((Player::default(), motion, MoveMode::Walk, Moves::default(), Swim::No));
        app
    }

    /// So many ticks ahead with Shift, Ctrl in the first of them if asked.
    fn moves_on(app: &mut App, ticks: usize, way: Vec3, ctrl: bool) -> (Motion, Moves) {
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide, me: Single<(&mut Motion, &mut Moves)>| {
                let (mut m, mut s) = me.into_inner();
                let (tall, low, filter, r, dt) = (body_collider(), low_collider(), SpatialQueryFilter::default(), MovesRecipe::default(), Duration::from_secs_f32(1.0 / 64.0));
                let both = Both { tall: Solids { query: &query, shape: &tall, filter: &filter }, low: Solids { query: &query, shape: &low, filter: &filter } };
                for i in 0..ticks {
                    let ask = Ask { way, sprint: true, jump: false, crouch: ctrl && i == 0, air: false, hangs: false, climb: None, cable: None, keys: Vec2::ZERO, flow: Flow { keeps: true, slopes: true, ..default() } };
                    if !s.advance(&mut m, &both, ask, &r, dt) {
                        let wish = way * if m.low { r.crouched } else { r.run };
                        let wish = carried(&mut m, &s, ask, wish, &r, dt);
                        let solids = if m.low { &both.low } else { &both.tall };
                        motion::advance(&mut m, solids, wish, false, dt);
                    }
                }
                (*m, *s)
            })
            .unwrap()
    }

    /// The glass has broken there.
    fn hops(app: &mut App, feet: Vec3) -> (Motion, Moves) {
        app.world_mut().spawn(Arrives { feet, low: false, left: 0.0 });
        app.world_mut().run_system_once(arrive).unwrap();
        app.world_mut().run_system_once(|me: Single<(&Motion, &Moves)>| (*me.0, *me.1)).unwrap()
    }

    fn flat(m: &Motion) -> f32 {
        m.vel.with_y(0.0).length()
    }

    /// Note 180: whoever slides and throws it slides on over there.
    #[test]
    fn a_slide_goes_on_where_the_glass_breaks() {
        // On the level just as long, and no faster, as without it; but for the two centimetres it falls over there, which brake nobody.
        let still = |hop: bool| {
            let mut app = mover(vec![], Vec3::X * -18.0, Vec3::X * 8.4);
            moves_on(&mut app, 8, Vec3::X, false);
            let (was, s) = moves_on(&mut app, 20, Vec3::X, true);
            assert!(s.sliding());
            if hop {
                let (m, s) = hops(&mut app, Vec3::new(0.0, 0.02, 9.0));
                assert!(s.sliding() && m.low && (m.vel - was.vel).length() < 1e-3, "{m:?}");
            }
            moves_on(&mut app, 30, Vec3::X, false)
        };
        let ((a, s), (b, _)) = (still(true), still(false));
        assert!(s.sliding() && a.low && flat(&a) <= flat(&b) + 0.1 && flat(&a) > flat(&b) - 0.3, "{} against {}", flat(&a), flat(&b));
        // Downhill it takes the slope at once: it falls that way from x 10 to 50.
        let slope = (Collider::cuboid(40.0, 1.0, 10.0), Transform::from_xyz(30.0, 10.0, 0.0).with_rotation(Quat::from_rotation_z(-0.26)));
        let mut app = mover(vec![slope], Vec3::X * -18.0, Vec3::X * 8.4);
        moves_on(&mut app, 8, Vec3::X, false);
        let (was, _) = moves_on(&mut app, 40, Vec3::X, true);
        let top = 10.0 + 0.5 / 0.26f32.cos() + 15.0 * 0.26f32.tan();
        hops(&mut app, Vec3::new(15.0, top + 0.05, 0.0));
        let (m, s) = moves_on(&mut app, 50, Vec3::X, false);
        assert!(s.sliding() && m.pos.x > 18.0 && flat(&m) > flat(&was), "{m:?} after {}", flat(&was));
    }

    #[test]
    fn close_before_a_wall_one_goes_along_it() {
        let mut app = mover(vec![block(Vec3::new(1.0, 6.0, 20.0), Vec3::new(8.5, 3.0, 0.0))], Vec3::X * -18.0, Vec3::new(6.0, 0.0, 6.0));
        moves_on(&mut app, 4, Vec3::new(1.0, 0.0, 1.0).normalize(), true);
        let (m, s) = hops(&mut app, Vec3::new(7.5, 0.02, 0.0));
        assert!(s.sliding() && m.vel.x.abs() < 0.01 && m.vel.z > 5.0, "{m:?}");
    }

    #[test]
    fn a_run_stays_a_run_and_a_fall_a_fall() {
        let mut app = mover(vec![], Vec3::X * -18.0, Vec3::X * 8.4);
        let (was, _) = moves_on(&mut app, 20, Vec3::X, false);
        let (m, s) = hops(&mut app, Vec3::new(0.0, 0.02, 9.0));
        assert!(!m.low && !s.busy() && (m.vel - was.vel).length() < 1e-3);
        let (m, s) = moves_on(&mut app, 30, Vec3::X, false);
        assert!(!m.low && !s.busy() && (flat(&m) - 8.4).abs() < 0.1, "{m:?}");
        let mut app = mover(vec![], Vec3::Y * 30.0, Vec3::new(3.0, -9.0, 0.0));
        let (m, _) = hops(&mut app, Vec3::new(0.0, 12.0, 9.0));
        assert!(m.ground.is_none() && m.vel.distance(Vec3::new(3.0, -9.0, 0.0)) < 1e-3);
        // Off a ladder or an edge one falls.
        let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        app.world_mut().entity_mut(me).insert(Moves::at_an_edge());
        assert!(!hops(&mut app, Vec3::new(0.0, 12.0, 0.0)).1.busy());
    }

    #[test]
    fn ten_hops_in_a_row_are_no_faster_than_one() {
        let mut app = mover(vec![], Vec3::X * -18.0, Vec3::X * 8.4);
        moves_on(&mut app, 8, Vec3::X, false);
        let mut last = flat(&moves_on(&mut app, 4, Vec3::X, true).0);
        for i in 0..10 {
            hops(&mut app, Vec3::new(-18.0, 0.02, i as f32));
            // Ctrl again as soon as one is there would end the slide; held down it is no new press.
            let now = flat(&moves_on(&mut app, 4, Vec3::X, false).0);
            assert!(now <= last + 0.01, "hop {i}: {last} and then {now}");
            last = now;
        }
    }

    #[test]
    fn the_longer_the_pull_the_further_it_flies() {
        assert_eq!((throws(0.0), throws(PULLS), throws(9.0)), (SLOWEST, FASTEST, FASTEST));
        assert!((1..20).all(|i| throws(i as f32 * 0.035) > throws((i - 1) as f32 * 0.035)));
        let far = |pulled: f32| {
            let ball = Flies { from: Vec3::Y * 1.6, speed: Vec3::new(1.0, 0.5, 0.0).normalize() * throws(pulled), age: 0.0, all: 0.0 };
            (1..).map(|i| ball.at(i as f32 * 0.01)).find(|p| p.y < 0.0).unwrap().x
        };
        assert!(far(0.0) > 4.0 && far(0.0) < 9.0 && far(1.0) > 30.0 && far(1.0) < 50.0, "{} and {}", far(0.0), far(1.0));
    }
}
