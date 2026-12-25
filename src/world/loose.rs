//! Things that are not fixed down. Tagged `solid = "loose"` in Blender, they
//! fall, roll, float, and can be pushed, picked up and thrown. A `"boat"` is
//! moored: it rides the swell and dips when somebody steps in.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::Splash;
use super::water::Sea;
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::motion::{BODY_HEIGHT, BODY_RADIUS, LOOSE, MOVABLE, Motion};
use crate::player::{PlayerCamera, PlayerIntent};
use crate::state::AppState;

/// How hard someone can shove, in newtons, and how far they can reach.
const SHOVE: f32 = 420.0;
const REACH: f32 = 2.6;
/// The work one good throw puts into a thing, in joules.
const THROW: f32 = 420.0;
const FASTEST_THROW: f32 = 11.0;
const WATER_DENSITY: f32 = 1000.0;
const G: f32 = 9.81;

#[derive(Component)]
pub struct Loose {
    /// Points spread through it, each standing for an equal share of its bulk.
    points: Vec<Vec3>,
    /// Its middle, seen from its origin.
    centre: Vec3,
    /// Cubic metres, and about how tall each share is.
    volume: f32,
    chunk: f32,
    layer: LayerMask,
    wet: bool,
    /// Somebody is leaning on it this tick.
    leaned_on: bool,
    home: Transform,
}

#[derive(Component)]
struct Boat {
    home: Transform,
    half: Vec3,
    /// Height, pitch and roll away from rest, and how fast each is changing.
    lean: Vec3,
    pace: Vec3,
}

/// What is being carried.
#[derive(Resource, Default)]
pub struct Hands(pub Option<Entity>);

pub struct LoosePlugin;

impl Plugin for LoosePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hands>()
            .add_systems(OnEnter(AppState::Building), |mut hands: ResMut<Hands>| hands.0 = None)
            .add_systems(Update, reach_out.after(super::stones::throw).run_if(in_state(AppState::Playing)))
            .add_systems(FixedUpdate, (float, shove, carry, ride_swell, bring_back).run_if(in_state(AppState::Playing)));
    }
}

/// Make one object loose. `shells` are its parts and their shapes.
pub fn let_go(
    commands: &mut Commands,
    object: Entity,
    at: Transform,
    shells: Vec<(Entity, Collider, Aabb3)>,
    density: f32,
) {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (_, _, b) in &shells {
        (lo, hi) = (lo.min(b.min), hi.max(b.max));
    }
    let size = at.scale;
    let half = (hi - lo) * 0.5 * size;
    let mut points = Vec::new();
    for x in [-0.55, 0.55] {
        for y in [-0.7, 0.0, 0.7] {
            for z in [-0.55, 0.55] {
                points.push((lo + hi) * 0.5 + (hi - lo) * 0.5 * Vec3::new(x, y, z));
            }
        }
    }
    // A thing filling about two thirds of its box, as most things do.
    let volume = half.x * half.y * half.z * 8.0 * 0.66;
    let mass = (volume * density).max(0.05);
    let small = mass < 4.0;
    let layer = if small { LOOSE } else { MOVABLE };
    let size = half * 2.0;
    let turn = Vec3::new(size.y * size.y + size.z * size.z, size.x * size.x + size.z * size.z, size.x * size.x + size.y * size.y);
    commands.entity(object).insert((
        Loose { points, centre: (lo + hi) * 0.5 * size, volume, chunk: half.min_element().max(0.03) * 0.8, layer, wet: false, leaned_on: false, home: at },
        RigidBody::Dynamic,
        Mass(mass),
        AngularInertia::new((turn * mass / 12.0).max(Vec3::splat(1e-4))),
        CenterOfMass((lo + hi) * 0.5 * size),
        NoAutoMass,
        NoAutoAngularInertia,
        NoAutoCenterOfMass,
        TransformInterpolation,
        LinearDamping(0.25),
        AngularDamping(3.5),
    ));
    for (part, shape, _) in shells {
        commands.entity(part).insert((
            shape,
            CollisionLayers::new(layer, LayerMask::ALL),
            Friction::new(0.6),
            Restitution::new(0.12),
        ));
    }
}

/// The box a mesh fills.
#[derive(Clone, Copy)]
pub struct Aabb3 {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb3 {
    pub fn of(mesh: &Mesh) -> Self {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap_or_default();
        points.iter().fold(Self { min: Vec3::MAX, max: Vec3::MIN }, |b, p| Self {
            min: b.min.min(Vec3::from(*p)),
            max: b.max.max(Vec3::from(*p)),
        })
    }
}

pub fn moor(commands: &mut Commands, object: Entity, at: Transform, bounds: Aabb3) {
    commands.entity(object).insert((
        Boat { home: at, half: (bounds.max - bounds.min) * 0.5, lean: Vec3::ZERO, pace: Vec3::ZERO },
        RigidBody::Kinematic,
        TransformInterpolation,
    ));
}

/// Water holds things up by what they push aside, and drags at them.
fn float(
    time: Res<Time>,
    sea: Sea,
    mut things: Query<(&mut Loose, &Transform, &Mass, Forces), Without<Sleeping>>,
    mut splashes: MessageWriter<Splash>,
) {
    let dt = time.delta_secs();
    for (mut thing, at, mass, mut forces) in &mut things {
        let Some(level) = sea.surface(at.translation) else { continue };
        let thing = &mut *thing;
        let share = 1.0 / thing.points.len() as f32;
        let mut under = 0.0;
        for point in &thing.points {
            let p = at.transform_point(*point);
            let sunk = ((level - p.y) / (2.0 * thing.chunk) + 0.5).clamp(0.0, 1.0);
            if sunk <= 0.0 {
                continue;
            }
            under += sunk * share;
            let lift = WATER_DENSITY * G * thing.volume * share * sunk;
            // Enough drag to settle in a second or two, never enough to reverse.
            let drag = forces.velocity_at_point(p) * mass.0 * share * sunk;
            let hold = Vec3::new(1.6, 4.0, 1.6).min(Vec3::splat(0.5 / dt));
            forces.apply_force_at_point(Vec3::Y * lift - drag * hold, p);
        }
        let speed = forces.linear_velocity();
        if under > 0.05 && !thing.wet && speed.y < -0.6 {
            let size = (thing.volume * 6.0).cbrt();
            splashes.write(Splash { at: at.translation.with_y(level), strength: (speed.length() * 0.22 * size).clamp(0.2, 2.6) });
        }
        thing.wet = under > 0.02;
        // Sand and grass hold a thing that has nearly stopped, even a round one.
        if !std::mem::take(&mut thing.leaned_on) && !thing.wet && speed.length() < 0.35 {
            *forces.linear_velocity_mut() *= 0.3;
            *forces.angular_velocity_mut() *= 0.3;
        }
    }
}

/// Walking into something leans on it.
fn shove(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    hands: Res<Hands>,
    player: Single<&Motion>,
    space: SpatialQuery,
    bodies: Query<&ColliderOf>,
    mut things: Query<(&mut Loose, &Mass, Forces)>,
) {
    let way = intent.walk_direction();
    if way.length_squared() < 0.01 {
        return;
    }
    let pace = if intent.sprint { 4.5 } else { 2.6 };
    let shape = Collider::capsule(BODY_RADIUS + 0.10, BODY_HEIGHT - 2.0 * BODY_RADIUS - 0.1);
    let filter = SpatialQueryFilter::from_mask(MOVABLE | LOOSE);
    let mut met: Vec<Entity> = Vec::new();
    for part in space.shape_intersections(&shape, player.pos, Quat::IDENTITY, &filter) {
        let Ok(body) = bodies.get(part).map(|c| c.body) else { continue };
        if met.contains(&body) || hands.0 == Some(body) {
            continue;
        }
        met.push(body);
        let Ok((mut thing, mass, mut forces)) = things.get_mut(body) else { continue };
        let middle = forces.position() + forces.rotation() * thing.centre;
        if (middle - player.pos).with_y(0.0).dot(way) <= 0.0 || middle.y < player.feet().y - 0.3 {
            continue;
        }
        thing.leaned_on = true;
        let short = (pace - forces.linear_velocity().dot(way)).max(0.0);
        let impulse = (SHOVE * time.delta_secs()).min(short * mass.0 * 0.5);
        // Hands go a little above the middle, so round things roll.
        let hold = middle + Vec3::Y * 0.12_f32.min(player.pos.y - middle.y).max(0.0);
        forces.apply_linear_impulse_at_point(way * impulse, hold);
    }
}

fn reach_out(
    mut commands: Commands,
    intent: Res<PlayerIntent>,
    mut hands: ResMut<Hands>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    bodies: Query<&ColliderOf>,
    parts: Query<&Children>,
    layers: Query<(), With<CollisionLayers>>,
    mut things: Query<(&Loose, &Mass, Forces)>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let look = camera.forward();
    let set_layer = |commands: &mut Commands, body: Entity, layer: LayerMask| {
        for part in std::iter::once(body).chain(parts.iter_descendants(body)).filter(|p| layers.contains(*p)) {
            commands.entity(part).insert(CollisionLayers::new(layer, LayerMask::ALL));
        }
    };
    if let Some(body) = hands.0 {
        let Ok((thing, mass, mut forces)) = things.get_mut(body) else {
            hands.0 = None;
            return;
        };
        let lost = forces.position().distance(camera.translation) > REACH + 1.6;
        if intent.throw || intent.grab || lost {
            hands.0 = None;
            set_layer(&mut commands, body, thing.layer);
            if intent.throw {
                *forces.linear_velocity_mut() = look * (2.0 * THROW / mass.0).sqrt().min(FASTEST_THROW) + Vec3::Y * 0.8;
            }
        }
        say(&mut ui, &mut told, hands.0.map(|_| "carrying"));
        return;
    }
    let found = [0.0, 0.14].into_iter().find_map(|wide| {
        // Straight ahead first, then anything close to it.
        let filter = SpatialQueryFilter::from_mask(MOVABLE | LOOSE | LayerMask::DEFAULT);
        let hit = if wide == 0.0 {
            space.cast_ray(camera.translation, look, REACH, true, &filter).map(|h| h.entity)
        } else {
            let filter = SpatialQueryFilter::from_mask(MOVABLE | LOOSE);
            let how = ShapeCastConfig::from_max_distance(REACH);
            space.cast_shape(&Collider::sphere(wide), camera.translation, Quat::IDENTITY, look, &how, &filter).map(|h| h.entity)
        }?;
        bodies.get(hit).map(|c| c.body).ok().filter(|b| things.contains(*b))
    });
    if intent.grab
        && let Some(body) = found
    {
        hands.0 = Some(body);
        // Carried things do not get in the way of whoever carries them.
        set_layer(&mut commands, body, LOOSE);
        commands.entity(body).remove::<Sleeping>();
    }
    say(&mut ui, &mut told, if hands.0.is_some() { Some("carrying") } else { found.map(|_| "within_reach") });
}

fn say(ui: &mut MessageWriter<ToUi>, told: &mut Option<&'static str>, now: Option<&'static str>) {
    if *told != now {
        *told = now;
        ui.write(ToUi::Hands { state: now });
    }
}

/// Held out in front by a firm grip, so it still bumps into the world.
fn carry(
    time: Res<Time>,
    hands: Res<Hands>,
    intent: Res<PlayerIntent>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut things: Query<(&Mass, &Loose, Forces)>,
) {
    let Some(Ok((mass, thing, mut forces))) = hands.0.map(|h| things.get_mut(h)) else { return };
    let look = intent.look();
    let away = 0.95 + thing.volume.cbrt() * 0.9;
    let target = camera.translation + look * Vec3::new(0.0, -0.28, -away);
    let firm = (260.0 / mass.0).clamp(5.0, 14.0);
    let want = ((target - forces.position() - forces.rotation() * thing.centre) * firm).clamp_length_max(9.0);
    let ease = 1.0 - (-18.0 * time.delta_secs()).exp();
    let now = forces.linear_velocity();
    *forces.linear_velocity_mut() = now.lerp(want, ease) + Vec3::Y * G * time.delta_secs();
    let spin = forces.angular_velocity();
    *forces.angular_velocity_mut() = spin * (1.0 - ease * 0.7);
}

/// A moored boat follows the water under it, and the weight in it.
fn ride_swell(
    time: Res<Time>,
    sea: Sea,
    player: Single<&Motion>,
    mut boats: Query<(&mut Boat, &mut Transform)>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (mut boat, mut at) in &mut boats {
        let boat = &mut *boat;
        let level = |local: Vec3| sea.surface(boat.home.transform_point(local)).unwrap_or(0.0) - sea.level().unwrap_or(0.0);
        let (x, z) = (boat.half.x, boat.half.z);
        let (bow, stern) = (level(Vec3::Z * z), level(-Vec3::Z * z));
        let (right, left) = (level(Vec3::X * x), level(-Vec3::X * x));
        // Height, pitch, roll. Little waves are felt more in the roll.
        let mut want = Vec3::new(
            (bow + stern) * 0.5,
            (stern - bow) / (2.0 * z) * 1.3 + (t * 1.1).sin() * 0.008,
            (right - left) / (2.0 * x) + (t * 1.7 + 0.6).sin() * 0.022,
        );
        let feet = at.compute_affine().inverse().transform_point3(player.feet());
        if player.ground.is_some() && feet.x.abs() < x && feet.z.abs() < z && feet.y > -0.3 && feet.y < boat.half.y * 2.0 + 0.1 {
            want += Vec3::new(-0.06, feet.z / z * 0.05, -feet.x / x * 0.11);
        }
        // Springs: how quickly it answers, and how soon it stops rocking.
        let stiff = Vec3::new(14.0, 9.0, 12.0);
        boat.pace += ((want - boat.lean) * stiff - boat.pace * Vec3::new(2.4, 1.4, 1.1)) * dt;
        boat.lean += boat.pace * dt;
        let sway = Vec3::new((t * 0.31).sin() * 0.05, boat.lean.x, (t * 0.23 + 1.0).sin() * 0.06);
        at.translation = boat.home.translation + sway;
        at.rotation = boat.home.rotation
            * Quat::from_euler(EulerRot::YXZ, (t * 0.19).sin() * 0.03, boat.lean.y, boat.lean.z);
    }
}

/// Anything lost over the edge turns up again where it began.
fn bring_back(
    area: Res<CurrentArea>,
    mut things: Query<(&Loose, &mut Transform, &mut LinearVelocity, &mut AngularVelocity)>,
) {
    let b = area.layout.bounds;
    for (thing, mut at, mut vel, mut spin) in &mut things {
        let p = at.translation;
        let out = p.x < b.min_x || p.x > b.max_x || p.z < b.min_z || p.z > b.max_z || p.y < -25.0;
        if out || !p.is_finite() {
            *at = thing.home;
            vel.0 = Vec3::ZERO;
            spin.0 = Vec3::ZERO;
        }
    }
}
