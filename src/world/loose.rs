//! Things that are not fixed down. Tagged `solid = "loose"` in Blender, they
//! fall, roll, float, and can be pushed, picked up and thrown.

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
/// Seconds after which a thing that still bobs about has found its place too.
const SETTLED_BY: f32 = 5.0;

#[derive(Component)]
pub struct Loose {
    /// Points spread through it, each standing for an equal share of its bulk.
    points: Vec<Vec3>,
    /// Its middle, seen from its origin.
    centre: Vec3,
    half: Vec3,
    /// Cubic metres, and about how tall each share is.
    volume: f32,
    chunk: f32,
    layer: LayerMask,
    wet: bool,
    /// Somebody is leaning on it this tick.
    leaned_on: bool,
    /// Where it belongs: where it was built, then where it first came to lie.
    pub home: Transform,
    /// It has found its place, or somebody moved it before it could.
    settled: bool,
    age: f32,
}

impl Loose {
    /// Its middle, seen from its origin.
    pub fn middle(&self) -> Vec3 {
        self.centre
    }

    /// Somebody is moving it: wherever it lies down now is not its home.
    pub fn taken(&mut self) {
        self.settled = true;
    }

    /// Is it where it belongs? What floats goes up, down and round as it likes.
    pub fn at_home(&self, now: &Transform) -> bool {
        let off = now.translation - self.home.translation;
        off.xz().length() < 0.25 && (self.wet || (off.y.abs() < 0.25 && now.rotation.angle_between(self.home.rotation) < 0.35))
    }

    pub fn wet(&self) -> bool {
        self.wet
    }

    pub fn half(&self) -> Vec3 {
        self.half
    }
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
            .add_systems(FixedUpdate, (settle, wake_with_the_tide, float, shove, carry, bring_back).run_if(in_state(AppState::Playing)));
    }
}

/// Metres a thing sinks into what it lies on.
const BEDS_IN: f32 = 0.014;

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
        Loose { points, centre: (lo + hi) * 0.5 * size, half, volume, chunk: half.min_element().max(0.03) * 0.8, layer, wet: false, leaned_on: false, home: at, settled: false, age: 0.0 },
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
        // The usual limits put a thing to sleep half way through settling.
        SleepThreshold { linear: 0.04, angular: 0.05 },
    ));
    for (part, mut shape, _) in shells {
        // A finger's width smaller than it looks: things bed into sand, and
        // the solver always keeps a hair of air between two shapes.
        let less = Vec3::ONE - (BEDS_IN / half.max(Vec3::splat(BEDS_IN * 8.0)));
        shape.set_scale(less, 8);
        let shape = Collider::compound(vec![((lo + hi) * 0.5 * (Vec3::ONE - less), Quat::IDENTITY, shape)]);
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

/// Things are built a little above the ground, and drop and roll until they lie
/// still, or float on whatever tide there is. That is where they belong.
fn settle(time: Res<Time>, mut things: Query<(&mut Loose, &Transform, Has<Sleeping>)>) {
    for (mut thing, at, still) in &mut things {
        if thing.settled {
            continue;
        }
        thing.age += time.delta_secs();
        if still || thing.age > SETTLED_BY {
            if at.translation.distance(thing.home.translation) < 2.5 {
                thing.home = *at;
            }
            thing.settled = true;
        }
    }
}

/// Water holds things up by what they push aside, and drags at them.
/// Things asleep on the sand do not feel the sea come up round them, nor those
/// afloat that it has gone: stir them each time it has moved a little.
fn wake_with_the_tide(mut commands: Commands, sea: Sea, mut last: Local<f32>, asleep: Query<(Entity, &Transform), (With<Loose>, With<Sleeping>)>) {
    let Some(level) = sea.level() else { return };
    if (level - *last).abs() < 0.02 {
        return;
    }
    *last = level;
    for (thing, at) in &asleep {
        if (at.translation.y - level).abs() < 0.7 {
            commands.entity(thing).remove::<Sleeping>();
        }
    }
}

/// A stick rocking on the swell turns further in a step than it is thick, and is then swept
/// through the whole shore as though it had been thrown: with the driftwood that took half the
/// time physics had. Afloat and slow, meeting things is enough. Whether it is so now, given
/// whether it was before, so that it does not go to and fro.
fn adrift(wet: bool, speed: f32, turning: f32, before: bool) -> bool {
    let much = if before { 1.4 } else { 1.0 };
    wet && speed < 1.5 * much && turning < 5.0 * much
}

fn float(
    time: Res<Time>,
    sea: Sea,
    mut commands: Commands,
    mut things: Query<(Entity, &mut Loose, &Transform, &Mass, Forces, Has<SweptCcd>), Without<Sleeping>>,
    mut splashes: MessageWriter<Splash>,
) {
    let dt = time.delta_secs();
    for (body, mut thing, at, mass, mut forces, unswept) in &mut things {
        let Some(level) = sea.surface(at.translation) else {
            if unswept {
                commands.entity(body).remove::<SweptCcd>();
            }
            continue;
        };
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
        let calm = adrift(thing.wet, speed.length(), forces.angular_velocity().length(), unswept);
        if calm && !unswept {
            commands.entity(body).insert(SweptCcd::default().with_filter(CcdFilter::NONE));
        } else if !calm && unswept {
            commands.entity(body).remove::<SweptCcd>();
        }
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
        thing.taken();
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
    mut things: Query<(&mut Loose, &Mass, Forces)>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let look = camera.forward();
    let set_layer = |commands: &mut Commands, body: Entity, layer: LayerMask, meets: LayerMask| {
        for part in std::iter::once(body).chain(parts.iter_descendants(body)).filter(|p| layers.contains(*p)) {
            commands.entity(part).insert(CollisionLayers::new(layer, meets));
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
            set_layer(&mut commands, body, thing.layer, LayerMask::ALL);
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
        if let Ok((mut thing, ..)) = things.get_mut(body) {
            thing.taken();
        }
        // Carried things do not get in the way of whoever carries them, and do
        // not catch under the seats of a boat on the way to the hand.
        set_layer(&mut commands, body, LOOSE, LayerMask(!super::boat::BOAT.0));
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
    // Hands also keep it the right way up.
    let spin = forces.angular_velocity() * (1.0 - ease * 0.7);
    let upright = (forces.rotation() * Vec3::Y).cross(Vec3::Y);
    *forces.angular_velocity_mut() = spin + upright * ease * 2.2;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_floats_calmly_goes_unswept() {
        assert!(adrift(true, 0.4, 2.0, false), "a stick on the swell");
        assert!(!adrift(false, 0.4, 2.0, true), "out of the water");
        assert!(!adrift(true, 6.0, 0.0, true), "thrown in");
        assert!(!adrift(true, 0.2, 12.0, true), "spinning");
        assert!(!adrift(true, 1.8, 0.0, false) && adrift(true, 1.8, 0.0, true), "no to and fro at the limit");
    }
}
