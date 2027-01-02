//! Things that are not fixed down. Tagged `solid = "loose"` in Blender, they
//! fall, roll, float, and can be pushed, picked up and thrown.

use avian3d::dynamics::solver::FlushContactStatusChangeQueue;
use avian3d::prelude::*;
use bevy::prelude::*;

use super::Splash;
use super::uses::{ARRIVES, For, Uses};
use super::water::Sea;
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::motion::{BODY_HEIGHT, BODY_RADIUS, HALF_HEIGHT, LOOSE, MOVABLE, Motion};
use crate::player::moves::Moves;
use crate::player::outside::Outside;
use crate::player::{MoveMode, PlayerCamera, PlayerIntent, Stoop};
use crate::state::AppState;
use crate::switches::Switches;

/// How hard someone can shove, in newtons, and how far they can reach.
pub const SHOVE: f32 = 420.0;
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
    fidgets: Fidgets,
}

/// Where a thing has been about for how long.
#[derive(Clone, Copy, Default)]
struct Fidgets {
    spot: Vec3,
    turn: Quat,
    stays: f32,
}

/// Whoever has not got further than this, in metres and radians, for so many seconds is going nowhere.
const ABOUT: (f32, f32) = (0.12, 0.5);
const GOING_NOWHERE: f32 = 4.0;

impl Fidgets {
    /// Is it still about the same spot, and has it been long enough?
    fn on_the_spot(&mut self, at: &Transform, dt: f32) -> bool {
        if at.translation.distance(self.spot) > ABOUT.0 || at.rotation.angle_between(self.turn) > ABOUT.1 {
            *self = Self { spot: at.translation, turn: at.rotation, stays: 0.0 };
        }
        self.stays += dt;
        self.stays >= GOING_NOWHERE
    }
}

impl Loose {
    /// For tests of what is done with one.
    #[cfg(test)]
    pub fn of_nothing() -> Self {
        Loose { points: vec![], centre: Vec3::ZERO, half: Vec3::splat(0.1), volume: 0.0, chunk: 0.1, layer: LayerMask::NONE, wet: false, leaned_on: false, home: default(), settled: false, age: 0.0, fidgets: default() }
    }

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

/// How a thing is held by whoever is seen from outside. Without it: by its middle.
#[derive(Component, Clone, Copy, Default, Debug)]
pub struct Grasp {
    /// How far it has been lifted off its own middle, as a glass is to the mouth, in the thing's own axes.
    pub at: Vec3,
    /// By a handle on top, so it hangs from the hand.
    pub hangs: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Holding {
    /// The right hand round it.
    One,
    /// The right hand over it.
    Under,
    /// A hand on each side.
    Both,
}

/// How far to each side two hands still reach.
const SPREAD: f32 = 0.32;
/// How far before the eyes the near side of a crate is that two hands hold at the belly: just clear of one's own solid body, so that it
/// is not pushed while it is carried and does not jump when it is let go.
const AT_BELLY: f32 = BODY_RADIUS + 0.01;

impl Holding {
    fn of(half: Vec3, hangs: bool) -> Self {
        if hangs {
            Self::Under
        } else if half.x.max(half.z) < 0.11 && half.y < 0.25 {
            Self::One
        } else {
            Self::Both
        }
    }

    /// Where the middle of the thing is, seen from the eyes: as near as an arm reaches, and clear of the body.
    fn place(self, half: Vec3, low: bool) -> Vec3 {
        match self {
            Self::One => Vec3::new(0.19, -0.34, -0.47),
            Self::Under => Vec3::new(0.25, -0.36 - half.y, -0.50),
            // At the belly with bent elbows, as people carry. Further off and higher the arms are at full stretch and the shoulders turn into balls.
            Self::Both if low && half.x.max(half.z) <= SPREAD => Vec3::new(0.0, -0.58, -(AT_BELLY + half.x.max(half.z))),
            Self::Both => Vec3::new(0.0, -0.46, -(BODY_RADIUS + 0.10 + half.x.max(half.z))),
        }
    }

    /// Where the wrists are, left and right, from that middle.
    fn wrists(self, half: Vec3, low: bool) -> [Option<Vec3>; 2] {
        let wide = half.x.max(half.z);
        // The palms lie against the sides: in the middle, or near the edge towards oneself, where bent arms reach.
        let back = if wide > SPREAD { wide } else if low { wide * 0.8 } else { 0.0 };
        match self {
            // The palm lies against it, and the wrist is behind that.
            Self::One => [None, Some(Vec3::new(half.x.min(half.z) + 0.015, -0.01, 0.085))],
            Self::Under => [None, Some(Vec3::new(0.02, half.y + 0.05, 0.08))],
            Self::Both => [-1.0, 1.0].map(|side| Some(Vec3::new(side * (wide.min(SPREAD) + 0.03), -0.03, back + 0.09))),
        }
    }
}

/// Which way the arms go: as one looks, but nobody carries a thing over their head or between their feet.
fn before(look: Quat) -> Quat {
    let (yaw, pitch, _) = look.to_euler(EulerRot::YXZ);
    Quat::from_euler(EulerRot::YXZ, yaw, pitch.clamp(-0.5, 0.5), 0.0)
}

/// The way to it round one's own body: whoever turns about quickly has it on the far side, and straight there it would press against
/// their back and stay. Both flat, from the eyes.
fn way_round(now: Vec3, to: Vec3) -> Quat {
    /// Radians it goes ahead of where the thing is. Further, and it cuts the corner through one's shoulder.
    const AHEAD: f32 = 0.5;
    let (Some(now), Some(flat)) = (now.with_y(0.0).try_normalize(), to.with_y(0.0).try_normalize()) else { return Quat::IDENTITY };
    let off = flat.cross(now).y.atan2(flat.dot(now));
    Quat::from_rotation_y(off - off.clamp(-AHEAD, AHEAD))
}

impl Loose {
    /// Whether it takes both arms to carry it.
    pub fn fills_both_arms(&self, grasp: Grasp) -> bool {
        Holding::of(self.half, grasp.hangs) == Holding::Both
    }

    /// Where the wrists are of whoever holds it, seen from outside.
    pub fn wrists(&self, at: &Transform, grasp: Grasp, look: Quat, low: bool) -> [Option<Vec3>; 2] {
        let middle = at.translation + at.rotation * (self.centre + grasp.at);
        Holding::of(self.half, grasp.hangs).wrists(self.half, low).map(|w| w.map(|w| middle + before(look) * w))
    }
}

/// How high the eyes of one's own body are as it is drawn, and how fast they go up. Down steps the camera comes after the feet and the body
/// gives at the knees: what is in the hands goes with the body, or it would be in front of the face.
#[derive(Resource, Default)]
pub struct Head {
    high: Option<f32>,
    goes: f32,
}

impl Head {
    pub fn goes_to(&mut self, high: f32, dt: f32) {
        /// Further in one picture one has been put somewhere else.
        const LEAPS: f32 = 1.0;
        self.goes = self.high.filter(|was| dt > 1e-4 && (high - was).abs() < LEAPS).map_or(0.0, |was| ((high - was) / dt).clamp(-7.0, 7.0));
        self.high = Some(high);
    }
}

/// What is being carried.
#[derive(Resource, Default)]
pub struct Hands(pub Option<Entity>);

/// Whoever needs their hands for something else lets go of what they carry. It is as solid again as it was, for boats too.
pub fn lets_go(commands: &mut Commands, hands: &mut Hands) {
    let Some(body) = hands.0.take() else { return };
    commands.queue(move |world: &mut World| {
        let Some(layer) = world.get::<Loose>(body).map(|l| l.layer) else { return };
        let mut parts = vec![body];
        while let Some(part) = parts.pop() {
            parts.extend(world.get::<Children>(part).into_iter().flatten().copied());
            if world.get::<CollisionLayers>(part).is_some() {
                world.entity_mut(part).insert(CollisionLayers::new(layer, LayerMask::ALL));
            }
        }
    });
}

/// What the hands are on their way to, or what they are setting down: switch `hands_things`.
#[derive(Resource, Default)]
pub struct Way {
    /// The thing, where it was when they set out, and for how long they have been under way.
    fetch: Option<(Entity, Vec3, f32)>,
    /// Where its middle shall be, and for how long it has been on its way there.
    put: Option<(Vec3, f32)>,
}

/// What goes faster than this is caught as it comes, at once: the hand would be too late.
const ROLLS: f32 = 0.4;
/// Pushed further than this meanwhile, a thing is no longer where the hand goes.
const SLIPS: f32 = 0.35;
/// So far from the eyes one still sets a thing down; further off it is let go, as ever.
const SETS_DOWN: f32 = 1.50;
/// And so far along one's gaze one looks for a place: down on the ground is further off, but there one bends.
const LOOKS: f32 = 2.3;
/// The arms are long enough for what is as high as this above the soles; for lower things one bends at the knees, but not lower than
/// one crouches, and not for a hand's breadth.
const HANDS_AT: f32 = 0.92;
const BENDS: [f32; 2] = [0.12, 0.70];
/// Seconds the knees take for a metre, before the hands set out.
const BENDS_IN: f32 = 0.55;

/// How far the eye goes down for something whose middle is so high above the soles.
fn bends(high: f32) -> f32 {
    let far = HANDS_AT - high;
    if far < BENDS[0] { 0.0 } else { far.min(BENDS[1]) }
}

/// Where a thing may stand if there is no room where one looks: what one looks at first, then hand by hand towards oneself, but never
/// so near that it stands on one's own feet.
fn nearer(seen: Vec3, eye: Vec3, wide: f32) -> impl Iterator<Item = Vec3> {
    let back = (eye - seen).with_y(0.0);
    let free = back.length() - BODY_RADIUS - wide;
    (0..=6).map(|i| i as f32 * 0.08).filter(move |d| *d == 0.0 || *d <= free).map(move |d| seen + back.normalize_or_zero() * d)
}

/// Where the middle of a thing comes to stand that one sets down with such a gaze, if there is a place for it within reach. `deep` says
/// how far one bends for something at such a place.
fn finds_place(space: &SpatialQuery, solid: &SpatialQueryFilter, eye: Vec3, look: Dir3, half: Vec3, turned: Quat, deep: &dyn Fn(Vec3) -> f32) -> Option<Vec3> {
    let first = space.cast_ray(eye, look, LOOKS, true, solid)?;
    // Who looks at the side of a bowl means the table before it, and not the top of what else lies about.
    let flat = first.normal.y > 0.7;
    let firm = SpatialQueryFilter { mask: if flat { solid.mask } else { LayerMask::DEFAULT }, ..solid.clone() };
    let deeper = if flat { 0.20 } else { 0.50 };
    let room = Collider::cuboid(half.x * 1.8, half.y * 1.8, half.z * 1.8);
    nearer(eye + *look * first.distance, eye, half.x.max(half.z)).find_map(|on| {
        // Still on the same table or floor.
        let under = space.cast_ray(on + Vec3::Y * 0.10, Dir3::NEG_Y, deeper, true, &firm).filter(|u| u.distance > 0.0 && u.normal.y > 0.7)?;
        let on = on + Vec3::Y * (0.10 - under.distance);
        let to = on + Vec3::Y * (half.y + 0.008);
        let reached = (eye - Vec3::Y * deep(to)).distance(on) <= SETS_DOWN;
        (reached && space.shape_intersections(&room, to + Vec3::Y * 0.02, turned, solid).is_empty()).then_some(to)
    })
}

/// It is there when it is as near as this; and what is in its way does not hold it up for longer than this.
const THERE: f32 = 0.025;
const TRIES: f32 = 0.9;
/// Nobody bangs a glass on the table.
const GENTLY: f32 = 1.6;

pub struct LoosePlugin;

impl Plugin for LoosePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hands>()
            .init_resource::<Head>()
            .init_resource::<Way>()
            .init_resource::<Uses>()
            .add_systems(OnEnter(AppState::Building), |mut hands: ResMut<Hands>, mut way: ResMut<Way>| (hands.0, *way) = (None, Way::default()))
            .add_systems(Update, reach_out.after(super::stones::throw).in_set(crate::state::Playing))
            // What calms a thing that has nearly stopped is in `float`. While a large land was still coming it stood
            // without that for seconds: the lantern on the dock rocked until it fell between two planks.
            .add_systems(FixedUpdate, (settle, wake_with_the_tide, lay_to_rest.before(float), float).before(shove).run_if(in_state(AppState::Building).or_else(in_state(AppState::Playing))))
            .add_systems(FixedUpdate, (shove, (carry, past_oneself), bring_back).in_set(crate::state::Playing));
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
        Loose { points, centre: (lo + hi) * 0.5 * at.scale, half, volume, chunk: half.min_element().max(0.03) * 0.8, layer, wet: false, leaned_on: false, home: at, settled: false, age: 0.0, fidgets: Fidgets::default() },
        RigidBody::Dynamic,
        Mass(mass),
        AngularInertia::new((turn * mass / 12.0).max(Vec3::splat(1e-4))),
        CenterOfMass((lo + hi) * 0.5 * size),
        NoAutoMass,
        NoAutoAngularInertia,
        NoAutoCenterOfMass,
        TransformInterpolation,
        // Ground and dock are shells: a thing is through once its middle is, half its thickness in
        // a step, which is what Avian measures by. It would look for that from half as far on, and
        // a stick on the swell was swept through the whole shore all the time.
        SweptCcd::default().with_threshold(0.9),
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
    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }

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
fn settle(time: Res<Time>, mut things: Query<(&mut Loose, &Transform, Has<Sleeping>), Without<RigidBodyDisabled>>) {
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

/// A crate wedged on top of two others shuffled a few centimetres to and fro for ever: the engine lets nothing sleep that moves,
/// and each time everything near was painted anew, which one saw as a jerk (30 December). What only fidgets is put to sleep;
/// whoever pushes it wakes it as ever, and then it is let go sooner.
fn lay_to_rest(
    mut commands: Commands,
    time: Res<Time>,
    hands: Res<Hands>,
    mut things: Query<(Entity, &mut Loose, &Transform), (Without<Sleeping>, Without<RigidBodyDisabled>)>,
) {
    let mut going = Vec::new();
    let mut still = Vec::new();
    for (thing, mut loose, at) in &mut things {
        let held = hands.0 == Some(thing);
        if held {
            // Whoever stands still with it holds it still. Counted, it would go to sleep the moment it is let go, and hang in the air.
            loose.fidgets.stays = 0.0;
        }
        if loose.fidgets.on_the_spot(at, time.delta_secs()) && !loose.wet && !loose.leaned_on && !held {
            still.push((thing, at.translation));
        } else if loose.fidgets.stays < 1.0 || held || loose.leaned_on {
            going.push(at.translation);
        }
    }
    for (thing, at) in still {
        // What touches it sleeps with it: not while something still rolls there.
        if going.iter().any(|g| g.distance(at) < 1.5) {
            continue;
        }
        // Avian cuts an island in two before it sleeps, and for that every contact has to be accounted for: of what was taken away in this
        // same frame some are still waiting. Left in the chain they stop the program (or spoil the chain) at the next tick: 30 December.
        commands.queue(FlushContactStatusChangeQueue);
        commands.queue(SleepBody(thing));
        if let Ok((_, mut loose, _)) = things.get_mut(thing) {
            loose.fidgets.stays = GOING_NOWHERE - 1.5;
        }
    }
}

/// Sand and grass hold a thing that has nearly stopped, even a round one. What has nothing under it gains a whole tick's fall from one
/// tick to the next: held as well, whatever is let go of would sink like a feather.
fn ground_holds(speed: Vec3, dt: f32) -> bool {
    speed.length() < 0.35 && speed.y > -0.7 * G * dt
}

fn float(
    time: Res<Time>,
    sea: Sea,
    mut things: Query<(&mut Loose, &Transform, &Mass, Forces), Without<Sleeping>>,
    mut splashes: MessageWriter<Splash>,
) {
    let _watch = super::survey::watch("what floats");
    let dt = time.delta_secs();
    for (mut thing, at, mass, mut forces) in &mut things {
        // Running water takes things along, and over the edge.
        let flow = sea.flow(at.translation);
        if flow.y < -1.5 {
            let pull = (flow - forces.linear_velocity()) * mass.0 * 1.5;
            forces.apply_force(pull.with_y(pull.y.min(0.0)));
        }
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
            let drag = (forces.velocity_at_point(p) - flow.with_y(0.0)) * mass.0 * share * sunk;
            let hold = Vec3::new(1.6, 4.0, 1.6).min(Vec3::splat(0.5 / dt));
            forces.apply_force_at_point(Vec3::Y * lift - drag * hold, p);
        }
        let speed = forces.linear_velocity();
        if under > 0.05 && !thing.wet && speed.y < -0.6 {
            let size = (thing.volume * 6.0).cbrt();
            splashes.write(Splash { at: at.translation.with_y(level), strength: (speed.length() * 0.22 * size).clamp(0.2, 2.6) });
        }
        thing.wet = under > 0.02;
        if !std::mem::take(&mut thing.leaned_on) && !thing.wet && ground_holds(speed, dt) {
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
    let pace = if intent.hurries() { 4.5 } else { 2.6 };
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

pub(super) fn reach_out(
    mut commands: Commands,
    intent: Res<PlayerIntent>,
    mut hands: ResMut<Hands>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    bodies: Query<&ColliderOf>,
    parts: Query<&Children>,
    layers: Query<(), With<CollisionLayers>>,
    mut things: Query<(&mut Loose, &Mass, Option<&Grasp>, Has<RigidBodyDisabled>, Forces)>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
    (time, switches, player): (Res<Time>, Res<Switches>, Single<(Entity, &MoveMode, &Motion, Option<&Moves>)>),
    (mut way, mut uses, stoop): (ResMut<Way>, ResMut<Uses>, Option<ResMut<Stoop>>),
) {
    let look = camera.forward();
    let (me, mode, motion, moves) = *player;
    // On a ladder, a rope or a cable one hand has to hold on: nothing is taken that needs both, or one would fall.
    let climbs = moves.is_some_and(|m| m.climbing().is_some() || m.gliding().is_some());
    let takes = |thing: &Loose, grasp: Option<&Grasp>| !climbs || !thing.fills_both_arms(grasp.copied().unwrap_or_default());
    let by_hand = switches.on("hands_things") && *mode == MoveMode::Walk;
    let deep = |middle: Vec3| if by_hand && motion.ground.is_some() && switches.on("stoops") { bends(middle.y - motion.feet().y) } else { 0.0 };
    if let Some(mut stoop) = stoop {
        // Whoever walks on stands up.
        let low = way.fetch.map(|f| f.1).or(way.put.map(|p| p.0)).filter(|_| intent.travel == Vec3::ZERO);
        stoop.to = low.map_or(0.0, deep);
    }
    let set_layer = |commands: &mut Commands, body: Entity, layer: LayerMask, meets: LayerMask| {
        for part in std::iter::once(body).chain(parts.iter_descendants(body)).filter(|p| layers.contains(*p)) {
            commands.entity(part).insert(CollisionLayers::new(layer, meets));
        }
    };
    if let Some(body) = hands.0 {
        let Ok((thing, mass, _, _, mut forces)) = things.get_mut(body) else {
            (hands.0, way.put) = (None, None);
            return;
        };
        let lost = forces.position().distance(camera.translation) > REACH + 1.6;
        let middle = forces.position() + forces.rotation() * thing.centre;
        let mut there = false;
        // Carried off meanwhile, one still has it.
        way.put = way.put.filter(|(to, _)| to.distance(camera.translation) < SETS_DOWN + 1.5);
        if let Some((to, since)) = &mut way.put {
            *since += time.delta_secs();
            there = middle.distance(*to) < THERE || *since > TRIES + deep(*to);
        } else if intent.grab && !intent.throw && !lost && by_hand {
            // On to what one looks at, if it is flat, near enough, and free. One's own body is solid too, and the eyes are inside it.
            let solid = SpatialQueryFilter::from_mask(MOVABLE | LayerMask::DEFAULT).with_excluded_entities([body, me].into_iter().chain(parts.iter_descendants(body)));
            let turned = Quat::from_rotation_y(forces.rotation().to_euler(EulerRot::YXZ).0);
            way.put = finds_place(&space, &solid, camera.translation, look, thing.half, turned, &deep).map(|to| (to, 0.0));
        }
        if intent.throw || lost || there || intent.grab && way.put.is_none() {
            if there && !intent.throw {
                *forces.linear_velocity_mut() = Vec3::ZERO;
                *forces.angular_velocity_mut() = Vec3::ZERO;
            }
            (hands.0, way.put) = (None, None);
            set_layer(&mut commands, body, thing.layer, LayerMask::ALL);
            if intent.throw {
                *forces.linear_velocity_mut() = look * (2.0 * THROW / mass.0).sqrt().min(FASTEST_THROW) + Vec3::Y * 0.8;
            }
        }
        say(&mut ui, &mut told, hands.0.map(|_| "carrying"));
        return;
    }
    way.put = None;
    let mut found_by_hand = None;
    if let Some((body, was, since)) = &mut way.fetch {
        *since += time.delta_secs();
        // Broken, gone, pushed away, one has walked off or got on a ladder meanwhile: the hands come back empty.
        let still = things.get_mut(*body).ok().and_then(|(thing, _, grasp, broken, forces)| {
            let at = Transform::from_translation(forces.position()).with_rotation(forces.rotation());
            let middle = at.transform_point(thing.centre);
            (!broken && by_hand && takes(&thing, grasp) && middle.distance(*was) < SLIPS && middle.distance(camera.translation) < REACH + 0.6)
                .then(|| thing.wrists(&at, grasp.copied().unwrap_or_default(), intent.look(), switches.on("carries_low")))
        });
        match still {
            Some(wrists) => {
                // One has bent far enough: now the hands go.
                if *since >= 0.0 && *since - time.delta_secs() < 0.0 {
                    uses.fetch(wrists);
                } else {
                    uses.follow(For::Thing, wrists);
                }
                if *since >= ARRIVES {
                    found_by_hand = Some(*body);
                }
            }
            None => {
                way.fetch = None;
                uses.let_go(For::Thing);
            }
        }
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
        bodies.get(hit).map(|c| c.body).ok().filter(|b| things.get(*b).is_ok_and(|(thing, _, grasp, ..)| takes(thing, grasp)))
    });
    if by_hand && intent.grab && way.fetch.is_none() && let Some(body) = found && let Ok((thing, _, grasp, _, forces)) = things.get_mut(body) {
        let at = Transform::from_translation(forces.position()).with_rotation(forces.rotation());
        let middle = at.transform_point(thing.centre);
        let first = deep(middle) * BENDS_IN;
        if forces.linear_velocity().length() > ROLLS {
            found_by_hand = Some(body);
        } else {
            if first == 0.0 {
                uses.fetch(thing.wrists(&at, grasp.copied().unwrap_or_default(), intent.look(), switches.on("carries_low")));
            }
            way.fetch = Some((body, middle, -first));
        }
    }
    if let Some(body) = found_by_hand.or(found.filter(|_| intent.grab && !by_hand)) {
        hands.0 = Some(body);
        way.fetch = None;
        uses.let_go(For::Thing);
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

/// Where what hangs by a handle is while both hands are needed: on a hook at the left hip, seen from the middle of the body (note 175).
const HOOK: Vec3 = Vec3::new(-0.36, -0.06, 0.04);

/// Whether it hangs there now: whoever holds on to an edge, or gets up over a high one, has no hand for it.
pub fn on_the_hook(moves: Option<&Moves>, grasp: Option<&Grasp>, switches: &Switches) -> bool {
    grasp.is_some_and(|g| g.hangs) && moves.is_some_and(|m| m.both_hands()) && switches.on("both_hands_hang")
}

/// Held out in front by a firm grip, so it still bumps into the world.
fn carry(
    time: Res<Time>,
    hands: Res<Hands>,
    intent: Res<PlayerIntent>,
    camera: Single<&Transform, With<PlayerCamera>>,
    player: Option<Single<(&MoveMode, &Motion, Option<&Moves>)>>,
    (outside, switches, way, head): (Option<Res<Outside>>, Option<Res<Switches>>, Option<Res<Way>>, Res<Head>),
    mut things: Query<(&Mass, &Loose, Option<&Grasp>, Forces)>,
    mut went: Local<Option<Vec3>>,
) {
    let was = went.take();
    let Some(Ok((mass, thing, grasp, mut forces))) = hands.0.map(|h| things.get_mut(h)) else { return };
    let look = intent.look();
    let away = 0.95 + thing.volume.cbrt() * 0.9;
    // Out of one's own eyes it floats where it does not hide the view; seen from outside it is in the hands.
    let on = |what: &str| switches.as_ref().is_some_and(|s| s.on(what));
    let seen = outside.is_some_and(|o| o.off > 0.0) && on("arms_lift");
    let middle = forces.position() + forces.rotation() * thing.centre;
    let hook = player.as_ref().zip(switches.as_ref()).filter(|(p, s)| on_the_hook(p.2, grasp, s)).map(|(p, _)| (p.1.pos + Quat::from_rotation_y(intent.yaw) * HOOK, p.1.vel));
    // In the hands it goes along with whoever carries it, also down a drop: along as they walk, up and down as their head is drawn, and
    // not from the camera, which stands where it stood a picture ago. Only drawn after them it trailed by a hand's breadth at a walk
    // and by two at a run: one ran into it, and it tipped and rode up to the face.
    let along = player.filter(|p| seen && on("carries_low") && *p.0 == MoveMode::Walk).map(|p| p.1);
    let eyes = along.map_or(camera.translation, |m| Vec3::new(m.pos.x, head.high.unwrap_or(camera.translation.y), m.pos.z));
    let target = eyes
        + match seen {
            true => {
                let to = before(look) * Holding::of(thing.half, grasp.is_some_and(|g| g.hangs)).place(thing.half, on("carries_low"));
                way_round(middle - eyes, to) * to
            }
            false => look * Vec3::new(0.0, -0.36, -away),
        };
    let target = hook.map_or(target, |h| h.0);
    let firm = (260.0 / mass.0).clamp(5.0, 14.0);
    let put = way.and_then(|w| w.put);
    let goes = hook.map(|h| h.1).or(along.filter(|_| put.is_none()).map(|m| m.vel.with_y(head.goes)));
    let want = match put {
        Some((to, _)) => ((to - middle) * firm).clamp_length_max(GENTLY),
        None => ((target - middle) * firm).clamp_length_max(9.0) + goes.unwrap_or_default(),
    };
    let ease = 1.0 - (-18.0 * time.delta_secs()).exp();
    // Whoever starts, stops or lands takes it along at once; the rest it makes up for.
    let now = forces.linear_velocity() + goes.zip(was).map_or(Vec3::ZERO, |(goes, was)| (goes - was).clamp_length_max(JOLTS));
    *went = goes;
    *forces.linear_velocity_mut() = now.lerp(want, ease) + Vec3::Y * G * time.delta_secs();
    // Hands also keep it the right way up.
    let (calms, held) = match seen && on("carries_low") {
        true => (1.0, righted(forces.rotation()) * 6.0),
        false => (0.7, (forces.rotation() * Vec3::Y).cross(Vec3::Y) * 2.2),
    };
    let spin = forces.angular_velocity() * (1.0 - ease * calms);
    *forces.angular_velocity_mut() = spin + held * ease;
}

/// More than this in one step, in metres a second, is no step and no landing, but a portal.
const JOLTS: f32 = 12.0;

/// The turn that puts it upright again, the shortest way, in radians about its axis: the more it has tipped over the more, also past a
/// right angle, where it would else come back ever more slowly.
fn righted(turn: Quat) -> Vec3 {
    Quat::from_rotation_arc((turn * Vec3::Y).normalize(), Vec3::Y).to_scaled_axis()
}

/// Carried round quickly, a thing at the belly cuts the corner through one's own solid body, and there it would catch and stay at the
/// side. So as long as it is beside or behind whoever holds it, they do not stop what is loose. Ahead they do, and keep it off themselves.
/// Let go there it goes on past them, and is solid to them once it is clear: else the two would be flung apart.
fn past_oneself(
    mut commands: Commands,
    hands: Res<Hands>,
    intent: Res<PlayerIntent>,
    (outside, switches): (Option<Res<Outside>>, Option<Res<Switches>>),
    player: Single<(Entity, &Motion, Option<&CollisionLayers>, Option<&Moves>)>,
    things: Query<(&Loose, &Transform)>,
    grasps: Query<&Grasp>,
    (parts, layers): (Query<&Children>, Query<(), With<CollisionLayers>>),
    (mut had, mut leaves): (Local<Option<Entity>>, Local<Option<Entity>>),
) {
    let (me, motion, now, moves) = *player;
    let hook = switches.as_ref().is_some_and(|s| on_the_hook(moves, hands.0.and_then(|h| grasps.get(h).ok()), s));
    let on = hook || switches.is_some_and(|s| s.on("carries_low") && s.on("arms_lift")) && outside.is_some_and(|o| o.off > 0.0);
    let past = |body: Entity| things.get(body).ok().map(|(thing, at)| (thing, at.transform_point(thing.centre) - motion.pos));
    let beside = on
        && hands.0.and_then(past).is_some_and(|(_, to)| {
            to.with_y(0.0).normalize_or_zero().dot((Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z).with_y(0.0)) < IN_FRONT
        });
    let set_layer = |commands: &mut Commands, body: Entity, layer: LayerMask| {
        for part in std::iter::once(body).chain(parts.iter_descendants(body)).filter(|p| layers.contains(*p)) {
            commands.entity(part).insert(CollisionLayers::new(layer, LayerMask::ALL));
        }
    };
    let within = |body: Entity| past(body).filter(|(thing, to)| {
        to.with_y(0.0).length() < BODY_RADIUS + thing.half.with_y(0.0).length() && to.y.abs() < HALF_HEIGHT + thing.half.y
    });
    // Taken up again it is held, and its layer with it.
    *leaves = leaves.filter(|l| hands.0 != Some(*l));
    if let Some(body) = had.take().filter(|b| hands.0 != Some(*b) && within(*b).is_some()) {
        // Another that was still on its way is solid now.
        if let Some((other, (thing, _))) = leaves.and_then(|l| Some((l, past(l)?))) {
            set_layer(&mut commands, other, thing.layer);
        }
        set_layer(&mut commands, body, LOOSE);
        *leaves = Some(body);
    } else if let Some(body) = leaves.filter(|l| within(*l).is_none()) {
        if let Some((thing, _)) = past(body) {
            set_layer(&mut commands, body, thing.layer);
        }
        *leaves = None;
    }
    // Only what was beside one as it was let go; ahead it has been kept off all along.
    *had = hands.0.filter(|_| beside);
    let want = CollisionLayers::new(LayerMask::DEFAULT, if beside || leaves.is_some() { !LOOSE } else { LayerMask::ALL });
    if now.copied().unwrap_or_default() != want {
        // Put anew, not changed in place, as with the things themselves.
        commands.entity(me).insert(want);
    }
}

/// Up to some 35 degrees to either side is ahead.
const IN_FRONT: f32 = 0.82;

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
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::player::motion::tests::world;

    /// For what lies on the ground one bends till the arms reach it, for what stands on a table not at all.
    #[test]
    fn one_bends_as_far_as_the_arms_need() {
        assert_eq!([bends(0.86), bends(1.3)], [0.0; 2], "on a table");
        for cm in (10..=120).step_by(5) {
            let high = cm as f32 / 100.0;
            let shoulder = crate::player::EYE_HEIGHT - bends(high) - 0.25;
            assert!((shoulder - high).max(0.0).hypot(0.45) < 0.75, "out of reach at {high} m");
            assert!(crate::player::EYE_HEIGHT - bends(high) > 0.90 && bends(high) >= bends(high + 0.05));
        }
    }

    #[derive(Resource)]
    struct Clock(f32);

    /// Let go because one climbs or boards, a crate is as solid as it was: nobody walks through it, and it does not fall through boats.
    #[test]
    fn what_is_let_go_is_solid_again() {
        let (mut app, thing) = shaken(0.0);
        let layer = app.world().get::<Loose>(thing).unwrap().layer;
        let held = CollisionLayers::new(LOOSE, LayerMask(!super::super::boat::BOAT.0));
        let parts: Vec<Entity> = app.world_mut().query_filtered::<(Entity, &CollisionLayers), Without<Loose>>().iter(app.world()).filter(|(_, l)| l.memberships == layer).map(|(e, _)| e).collect();
        assert!(!parts.is_empty());
        for part in &parts {
            app.world_mut().entity_mut(*part).insert(held);
        }
        app.insert_resource(Hands(Some(thing)));
        app.world_mut().run_system_once(|mut commands: Commands, mut hands: ResMut<Hands>| lets_go(&mut commands, &mut hands)).unwrap();
        assert!(app.world().resource::<Hands>().0.is_none());
        assert!(parts.iter().all(|p| *app.world().get::<CollisionLayers>(*p).unwrap() == CollisionLayers::new(layer, LayerMask::ALL)));
    }

    /// With a body round one's eyes, as in the game: on the table, before a barrel, and nowhere if it is too far.
    #[test]
    fn a_place_is_found_out_of_a_body_of_ones_own() {
        use crate::player::motion::tests::block;
        let table = block(Vec3::new(1.5, 0.73, 0.8), Vec3::new(0.0, 0.365, -1.2));
        let barrel = block(Vec3::new(0.56, 0.83, 0.56), Vec3::new(5.35, 0.415, -1.2));
        let mut app = world([table, barrel]);
        let places = [(0.0, Vec3::new(0.0, 0.73, -1.05), Vec3::new(0.042, 0.075, 0.042)), (5.0, Vec3::new(5.35, 0.35, -0.92), Vec3::new(0.29, 0.165, 0.22)), (-8.0, Vec3::new(-8.0, 0.0, -6.0), Vec3::splat(0.1))];
        let found = places.map(|(x, seen, half)| {
            let me = app.world_mut().spawn((RigidBody::Kinematic, Collider::capsule(BODY_RADIUS, BODY_HEIGHT - 2.0 * BODY_RADIUS), Transform::from_xyz(x, BODY_HEIGHT * 0.5, 0.0))).id();
            (0..3).for_each(|_| app.update());
            let eye = Vec3::new(x, crate::player::EYE_HEIGHT, 0.0);
            app.world_mut()
                .run_system_once(move |space: SpatialQuery| {
                    let solid = SpatialQueryFilter::from_mask(MOVABLE | LayerMask::DEFAULT);
                    let find = |solid: &SpatialQueryFilter| finds_place(&space, solid, eye, Dir3::new(seen - eye).unwrap(), half, Quat::IDENTITY, &|to: Vec3| bends(to.y));
                    // One's own body in the way: this is how everything came to be dropped.
                    assert_eq!(find(&solid), None);
                    find(&solid.clone().with_excluded_entities([me]))
                })
                .unwrap()
        });
        let glass = found[0].expect("no place on the table");
        assert!((glass.y - 0.73 - 0.083).abs() < 0.01 && glass.z < -0.8, "{glass}");
        let crate_ = found[1].expect("no place before the barrel");
        assert!(crate_.y < 0.2 && crate_.z > -0.72, "{crate_}");
        assert_eq!(found[2], None);
    }

    /// What one looks at comes first; then nearer, but not onto one's own feet.
    #[test]
    fn a_place_is_looked_for_towards_oneself() {
        let (eye, seen) = (Vec3::new(10.0, 8.17, 12.4), Vec3::new(10.4, 6.55, 13.2));
        let all: Vec<Vec3> = nearer(seen, eye, 0.29).collect();
        assert_eq!(all[0], seen);
        assert!(all.len() >= 4, "{all:?}");
        assert!(all.iter().skip(1).all(|p| p.y == seen.y && p.with_y(0.0).distance(eye.with_y(0.0)) >= BODY_RADIUS + 0.28));
        // Straight before one's feet there is only the one.
        assert_eq!(nearer(Vec3::new(10.1, 6.55, 12.5), eye, 0.29).count(), 1);
    }

    /// A crate on the floor that something keeps shaking, as the solver shook the one on the dock.
    fn shaken(by: f32) -> (App, Entity) {
        let mut app = world([]);
        app.init_resource::<Hands>().insert_resource(Clock(0.0));
        let shape = Collider::cuboid(0.6, 0.2, 0.4);
        let half = Vec3::new(0.3, 0.1, 0.2);
        let object = app.world_mut().spawn((Transform::from_xyz(0.0, 0.1, 0.0), Visibility::default())).id();
        let part = app.world_mut().spawn((Transform::default(), ChildOf(object))).id();
        let_go(&mut app.world_mut().commands(), object, Transform::from_xyz(0.0, 0.1, 0.0), vec![(part, shape, Aabb3 { min: -half, max: half })], 190.0);
        app.world_mut().flush();
        app.add_systems(
            FixedUpdate,
            (lay_to_rest, move |mut clock: ResMut<Clock>, mut bodies: Query<&mut LinearVelocity, (With<Loose>, Without<Sleeping>)>| {
                clock.0 += 1.0;
                for mut v in &mut bodies {
                    v.x = if by > 0.0 { by } else { (clock.0 * 0.4).sin() * 0.25 };
                }
            })
                .chain(),
        );
        (app, object)
    }

    /// Where something lies after a while, seen from where the scene has it.
    struct Rest {
        name: String,
        off: Vec3,
        /// Degrees its upright leans.
        leans: f32,
        awake: bool,
    }

    /// The cove's own scene, and what comes to rest in it: of what is loose whatever is `meant`. Any start but 0 sets every thing down a millimetre or so beside its place.
    fn cove_at_rest(scene: &(crate::area::Layout, Vec<(String, Transform, Vec<Mesh>)>), meant: impl Fn(&str) -> bool, firmly: bool, start: u32, seconds: f32) -> Vec<Rest> {
        let (mut still, mut things) = (vec![], vec![]);
        for (name, at, meshes) in &scene.1 {
            let solid = scene.0.solids.get(name).copied();
            let shells = || meshes.iter().filter_map(move |m| Some((super::super::collision::collider_as(solid, m, firmly)?, Aabb3::of(m))));
            match solid {
                Some(crate::area::SolidDef::Loose { density }) if meant(name) => things.push((name.clone(), *at, density, shells().collect::<Vec<_>>())),
                Some(crate::area::SolidDef::Loose { .. }) => {}
                _ => still.extend(shells().map(|(shape, _)| (shape, *at))),
            }
        }
        assert!(still.len() > 200 && things.len() > 10, "{} and {}", still.len(), things.len());

        let mut app = world(still);
        app.init_resource::<Hands>();
        // The part of `float` that calms what has nearly stopped: there is no sea here.
        app.add_systems(FixedUpdate, (lay_to_rest, |time: Res<Time>, mut all: Query<(&mut LinearVelocity, &mut AngularVelocity), (With<Loose>, Without<Sleeping>)>| {
            for (mut goes, mut turns) in all.iter_mut().filter(|(goes, _)| ground_holds(goes.0, time.delta_secs())) {
                goes.0 *= 0.3;
                turns.0 *= 0.3;
            }
        }).chain());
        let homes: Vec<Transform> = things.iter().map(|t| t.1).collect();
        for (n, (name, mut at, density, shells)) in things.into_iter().enumerate() {
            if start > 0 {
                let r = |k: u32| super::super::pseudo_rand((start * 1000 + n as u32 * 7 + k).wrapping_mul(97)) - 0.5;
                at.translation += Vec3::new(r(0) * 0.003, (r(1) + 0.5) * 0.002, r(2) * 0.003);
                at.rotate_y(r(3) * 0.01);
            }
            let object = app.world_mut().spawn((Name::new(name), at, Visibility::default())).id();
            let shells = shells.into_iter().map(|(shape, around)| (app.world_mut().spawn((Transform::default(), ChildOf(object))).id(), shape, around)).collect();
            let_go(&mut app.world_mut().commands(), object, at, shells, density);
            app.world_mut().flush();
        }
        for _ in 0..(seconds / crate::player::motion::tests::TICK.as_secs_f32()) as usize {
            app.update();
        }
        let mut all = app.world_mut().query_filtered::<(&Name, &Transform, Has<Sleeping>), With<Loose>>();
        let names: Vec<&String> = scene.1.iter().map(|t| &t.0).filter(|n| meant(n) && matches!(scene.0.solids.get(*n), Some(crate::area::SolidDef::Loose { .. }))).collect();
        all.iter(app.world())
            .filter_map(|(name, at, sleeps)| {
                let home = homes[names.iter().position(|n| n.as_str() == name.as_str())?];
                Some(Rest { name: name.to_string(), off: at.translation - home.translation, leans: (at.rotation * Vec3::Y).angle_between(home.rotation * Vec3::Y).to_degrees(), awake: !sleeps })
            })
            .collect()
    }

    /// A minute in the house, on the porch and on the dock: whatever is loose there lies still, but for the sticks on the water. Mara's book
    /// turned on her nightstand for ever (1 January), and what never sleeps costs the physics in every step.
    #[test]
    fn a_minute_after_the_start_everything_in_the_cove_lies_still() {
        let ashore = |name: &str| !name.starts_with("stick_") || name.contains("house");
        let all = cove_at_rest(&super::super::collision::cove(), ashore, super::super::collision::firmly(), 0, 60.0);
        let restless: Vec<_> = all.iter().filter(|t| t.awake).map(|t| format!("{}, {} from its place", t.name, t.off)).collect();
        assert!(restless.is_empty(), "still awake: {restless:?}");
        // On the nightstand, and not half a hand's breadth in it, as it was.
        let book = all.iter().find(|t| t.name == "House_book_mara").unwrap();
        assert!(book.off.y.abs() < 0.015, "the book lies {} from its place", book.off);
        // The topmost of the pile on the dock lies across the other two: it has not slid off.
        let crate_ = all.iter().find(|t| t.name == "Prop_crate3_2").unwrap();
        assert!(crate_.off.length() < 0.15 && crate_.leans < 12.0, "the topmost crate lies {} from its place and leans {:.0} degrees", crate_.off, crate_.leans);
    }

    /// Six crates in a row that touch. One goes, and later another in the very frame in which the first is put to sleep.
    fn one_goes_as_another_is_laid_to_rest(accounted: bool) {
        let mut app = world([]);
        let row: Vec<Entity> = (0..6)
            .map(|i| app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(0.4, 0.4, 0.4), Transform::from_xyz(i as f32 * 0.399, 0.2, 0.0))).id())
            .collect();
        (0..10).for_each(|_| app.update());
        app.world_mut().despawn(row[5]);
        app.update();
        app.world_mut().despawn(row[3]);
        if accounted {
            FlushContactStatusChangeQueue.apply(app.world_mut());
        }
        SleepBody(row[0]).apply(app.world_mut()).unwrap();
        (0..60).for_each(|_| app.update());
        assert!(app.world().get_entity(row[4]).is_ok());
    }

    #[test]
    fn what_goes_as_another_is_laid_to_rest_leaves_nothing_behind() {
        one_goes_as_another_is_laid_to_rest(true);
    }

    /// All asleep together, and then some of them go in one tick: nobody splits anything there.
    #[test]
    fn what_goes_from_among_sleepers_when_all_are_laid_to_rest_leaves_nothing_behind() {
        let mut app = world([]);
        let row: Vec<Entity> = (0..6)
            .map(|i| app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(0.4, 0.4, 0.4), Transform::from_xyz(i as f32 * 0.399, 0.2, 0.0))).id())
            .collect();
        assert!(sleeps_after(&mut app, row[0], 600).is_some(), "the row never slept");
        [5, 3, 1].into_iter().for_each(|i| _ = app.world_mut().despawn(row[i]));
        (0..200).for_each(|_| app.update());
        assert!([0, 2, 4].iter().all(|i| app.world().get_entity(row[*i]).is_ok()));
    }

    /// Heaps of boards that sleep and go one by one, as after a walk with the hammer (a piece is a loose thing too); with `rests`, one of each heap is laid to rest again and again.
    fn heaps_go(rests: bool, accounted: bool) {
        let mut app = world([]);
        let mut dice = 7u32;
        let mut roll = move || {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 8) as f32 / (1u32 << 24) as f32
        };
        let mut boards = vec![];
        for heap in 0..8 {
            for n in 0..14 {
                let at = Vec3::new(heap as f32 * 1.6 - 6.0 + roll() * 0.4, 0.1 + n as f32 * 0.09, roll() * 0.4);
                let turn = Quat::from_rotation_y(roll() * 6.0);
                // As pieces are made: the body, and its shape on a child.
                let (set, half) = (Transform::from_translation(at).with_rotation(turn), Vec3::new(0.35, 0.025, 0.06));
                let board = app.world_mut().spawn((set, Visibility::default())).id();
                let part = app.world_mut().spawn((Transform::default(), ChildOf(board))).id();
                let_go(&mut app.world_mut().commands(), board, set, vec![(part, Collider::cuboid(0.7, 0.05, 0.12), Aabb3 { min: -half, max: half })], 420.0);
                boards.push(board);
            }
        }
        app.world_mut().flush();
        let kept: Vec<Entity> = boards.iter().copied().step_by(14).collect();
        (0..900).for_each(|_| app.update());
        let sleeping = boards.iter().filter(|b| app.world().get::<Sleeping>(**b).is_some()).count();
        println!("{sleeping} of {} sleep", boards.len());
        let mut going: Vec<(usize, Entity)> = boards.iter().filter(|b| !kept.contains(b)).map(|b| ((roll() * 300.0) as usize, *b)).collect();
        for tick in 0..500 {
            going.retain(|(when, board)| *when > tick || !app.world_mut().despawn(*board));
            if rests && tick % 7 == 0 {
                if accounted {
                    FlushContactStatusChangeQueue.apply(app.world_mut());
                }
                kept.iter().for_each(|k| SleepBody(*k).apply(app.world_mut()).unwrap());
            }
            app.update();
        }
        assert!(going.is_empty());
    }

    #[test]
    fn heaps_go_and_nobody_is_laid_to_rest() {
        heaps_go(false, false);
    }

    #[test]
    fn heaps_go_as_others_are_laid_to_rest() {
        heaps_go(true, true);
    }

    #[test]
    #[should_panic]
    fn heaps_go_unaccounted_for() {
        heaps_go(true, false);
    }

    /// Avian 0.8.0 as it is. Does this fail, a newer one has mended it, and the flush in `lay_to_rest` may go.
    #[test]
    #[should_panic]
    fn without_accounting_for_it_avian_stops() {
        one_goes_as_another_is_laid_to_rest(false);
    }

    fn sleeps_after(app: &mut App, thing: Entity, ticks: usize) -> Option<usize> {
        (0..ticks).find(|_| {
            app.update();
            app.world().get::<Sleeping>(thing).is_some()
        })
    }

    #[test]
    fn what_only_fidgets_is_laid_to_rest_and_wakes_when_pushed() {
        let (mut app, crate_) = shaken(0.0);
        let first = sleeps_after(&mut app, crate_, 1000).expect("it never came to rest");
        assert!(first > 200, "too soon: {first}");
        let at = app.world().get::<Transform>(crate_).unwrap().translation;
        (0..200).for_each(|_| app.update());
        assert!(app.world().get::<Transform>(crate_).unwrap().translation.distance(at) < 0.001);
        // Pushed, it goes; let be, it lies down sooner than the first time.
        app.world_mut().entity_mut(crate_).remove::<Sleeping>();
        app.update();
        assert!(app.world().get::<Sleeping>(crate_).is_none());
        let again = sleeps_after(&mut app, crate_, 1000).expect("it did not come to rest again");
        assert!(again < first, "{first}, then {again}");
    }

    /// The lantern that hung in the air where the hand had let go of it (30 December).
    #[test]
    fn what_was_held_still_for_long_falls_when_it_is_let_go() {
        let mut app = world([]);
        app.init_resource::<Hands>();
        let (shape, half) = (Collider::cuboid(0.2, 0.4, 0.2), Vec3::new(0.1, 0.2, 0.1));
        let up = Transform::from_xyz(0.0, 1.5, 0.0);
        let lantern = app.world_mut().spawn((up, Visibility::default())).id();
        let part = app.world_mut().spawn((Transform::default(), ChildOf(lantern))).id();
        let_go(&mut app.world_mut().commands(), lantern, up, vec![(part, shape, Aabb3 { min: -half, max: half })], 190.0);
        app.world_mut().flush();
        app.world_mut().resource_mut::<Hands>().0 = Some(lantern);
        let hold = move |hands: Res<Hands>, mut bodies: Query<(&mut Transform, &mut LinearVelocity), With<Loose>>| {
            for (mut at, mut v) in bodies.iter_mut().filter(|_| hands.0.is_some()) {
                (at.translation, v.0) = (up.translation, Vec3::ZERO);
            }
        };
        // As `float` does it, which needs a sea.
        let ground = |time: Res<Time>, mut bodies: Query<&mut LinearVelocity, (With<Loose>, Without<Sleeping>)>| {
            bodies.iter_mut().filter(|v| ground_holds(v.0, time.delta_secs())).for_each(|mut v| v.0 *= 0.3);
        };
        app.add_systems(FixedUpdate, (hold, lay_to_rest, ground).chain());
        (0..600).for_each(|_| app.update());
        let height = |app: &App| app.world().get::<Transform>(lantern).unwrap().translation.y;
        assert!(height(&app) > 1.3, "it was not held: {}", height(&app));
        app.world_mut().resource_mut::<Hands>().0 = None;
        (0..60).for_each(|_| app.update());
        assert!(height(&app) < 0.4, "it hangs in the air at {}", height(&app));
    }

    /// Nobody pushes here by a force of ours: something large that moves by itself runs into it, as the ship does.
    #[test]
    fn what_was_laid_to_rest_is_knocked_aside_and_shot_away() {
        let (mut app, crate_) = shaken(0.0);
        sleeps_after(&mut app, crate_, 1000).expect("it never came to rest");
        let from = app.world().get::<Transform>(crate_).unwrap().translation;
        app.world_mut().spawn((RigidBody::Kinematic, Collider::cuboid(1.0, 1.0, 1.0), Transform::from_xyz(from.x, 0.6, from.z - 1.5), LinearVelocity(Vec3::Z * 3.0)));
        (0..64).for_each(|_| app.update());
        let now = app.world().get::<Transform>(crate_).unwrap().translation;
        assert!(now.z > from.z + 0.8, "run into at 3 m/s it went from {from} to {now}");

        let (mut app, crate_) = shaken(0.0);
        sleeps_after(&mut app, crate_, 1000).expect("it never came to rest");
        let from = app.world().get::<Transform>(crate_).unwrap().translation;
        app.world_mut()
            .run_system_once(|mut things: Query<Forces, With<Loose>>| {
                for mut thing in &mut things {
                    thing.apply_linear_impulse(Vec3::Z * 60.0);
                }
            })
            .unwrap();
        (0..30).for_each(|_| app.update());
        let now = app.world().get::<Transform>(crate_).unwrap().translation;
        assert!(now.z > from.z + 0.2, "struck it went from {from} to {now}");
    }

    #[test]
    fn what_is_on_its_way_goes_on() {
        // Slower than this the floor's friction holds it, and the engine itself lets it sleep after half a second.
        let (mut app, crate_) = shaken(0.25);
        assert_eq!(sleeps_after(&mut app, crate_, 800), None);
        assert!(app.world().get::<Transform>(crate_).unwrap().translation.x > 0.9);
    }

    #[test]
    fn it_comes_round_the_body_and_not_through_it() {
        let to = Vec3::new(0.0, -0.46, -0.62);
        for begins in [3.0_f32, -3.0, 2.0, -1.4, 0.3] {
            let mut now = Quat::from_rotation_y(begins) * to;
            for _ in 0..60 {
                let next = way_round(now, to) * to;
                assert!(next.xz().normalize().dot(now.xz().normalize()) > 0.5, "from {begins} it is sent through the body");
                now = now.lerp(next, 0.2);
                assert!(now.xz().length() > 0.52, "from {begins}: {} m from the neck", now.xz().length());
            }
            assert!(now.distance(to) < 0.02, "from {begins} it ends at {now}");
        }
    }

    #[test]
    fn the_middle_is_the_middle() {
        // A lantern's origin is its hook: all of it is below that.
        let mut app = App::new();
        let (shape, part) = (Collider::cuboid(0.12, 0.28, 0.09), app.world_mut().spawn_empty().id());
        let lantern = app.world_mut().spawn_empty().id();
        let box_ = Aabb3 { min: Vec3::new(-0.06, -0.28, -0.045), max: Vec3::new(0.06, 0.0, 0.045) };
        let_go(&mut app.world_mut().commands(), lantern, Transform::default(), vec![(part, shape, box_)], 190.0);
        app.world_mut().flush();
        assert!(app.world().get::<Loose>(lantern).unwrap().middle().distance(Vec3::new(0.0, -0.14, 0.0)) < 1e-4);
    }

    /// Somebody seen from outside who carries the crate of `shaken` at the belly, in a world where nothing else pushes it.
    fn carried() -> (App, Entity, Entity) {
        let mut app = world([]);
        let mut outside = Outside::default();
        outside.off = 2.0;
        app.init_resource::<Hands>().init_resource::<Head>().init_resource::<PlayerIntent>().insert_resource(outside).insert_resource(Switches::with(&["carries_low", "arms_lift"]));
        let half = Vec3::new(0.3, 0.1, 0.2);
        let thing = app.world_mut().spawn((Transform::default(), Visibility::default())).id();
        let part = app.world_mut().spawn((Transform::default(), ChildOf(thing))).id();
        let_go(&mut app.world_mut().commands(), thing, Transform::default(), vec![(part, Collider::cuboid(0.6, 0.2, 0.4), Aabb3 { min: -half, max: half })], 190.0);
        app.world_mut().flush();
        let up = Vec3::Y * 20.0;
        let motion = Motion::standing_at(up);
        let body = crate::player::motion::body_collider();
        let me = app.world_mut().spawn((RigidBody::Kinematic, body, Transform::from_translation(motion.pos), MoveMode::Walk, motion)).id();
        app.world_mut().spawn((PlayerCamera::default(), Transform::from_translation(up + Vec3::Y * crate::player::EYE_HEIGHT)));
        (app, thing, me)
    }

    fn put(app: &mut App, thing: Entity, to: Vec3) {
        app.world_mut().get_mut::<Transform>(thing).unwrap().translation = to;
        *app.world_mut().get_mut::<Position>(thing).unwrap() = Position(to);
        app.world_mut().get_mut::<LinearVelocity>(thing).unwrap().0 = Vec3::ZERO;
    }

    #[test]
    fn what_one_holds_does_not_catch_on_oneself() {
        let (mut app, thing, me) = carried();
        let past = app.world_mut().register_system(past_oneself);
        let held = CollisionLayers::new(LOOSE, LayerMask(!super::super::boat::BOAT.0));
        let (crate_, wall) = (CollisionLayers::new(MOVABLE, LayerMask::ALL), CollisionLayers::default());
        let middle = app.world().get::<Motion>(me).unwrap().pos;
        let mut meets = |has: Option<Entity>, turned: f32, far: f32| {
            app.world_mut().resource_mut::<Hands>().0 = has;
            put(&mut app, thing, middle + Quat::from_rotation_y(turned) * Vec3::NEG_Z * far);
            app.world_mut().run_system(past).unwrap();
            let mine = app.world().get::<CollisionLayers>(me).copied().unwrap_or_default();
            [held, crate_, wall].map(|other| mine.interacts_with(other))
        };
        assert_eq!(meets(None, 2.0, 0.5), [true; 3]);
        for turned in [1.0, -1.0, 2.0, 3.1] {
            assert_eq!(meets(Some(thing), turned, 0.53), [false, true, true], "beside and behind it goes past, {turned}");
        }
        assert_eq!(meets(None, 3.1, 0.53), [false, true, true], "let go there it is still on its way past");
        assert_eq!(meets(None, 3.1, 1.2), [true; 3], "clear of one it is solid again");
        assert_eq!(meets(Some(thing), 0.3, 0.53), [true; 3], "ahead it is kept off");
        assert_eq!(meets(None, 0.3, 0.53), [true; 3]);
        assert_eq!(meets(Some(thing), 2.0, 0.53), [false, true, true]);
        app.insert_resource(Switches::with(&["arms_lift"]));
        app.world_mut().resource_mut::<Hands>().0 = Some(thing);
        app.world_mut().run_system(past).unwrap();
        assert!(app.world().get::<CollisionLayers>(me).unwrap().interacts_with(held), "switched off it is as it was");
    }

    /// At a run, stopping, down a drop and down steps it stays where the hands are. The feet are on the next step at once, and the camera
    /// comes after them: what counts is the head as it is drawn.
    #[test]
    fn what_one_carries_goes_along() {
        let (mut app, thing, me) = carried();
        app.world_mut().resource_mut::<Hands>().0 = Some(thing);
        let half = app.world().get::<Loose>(thing).unwrap().half;
        let place = Holding::Both.place(half, true);
        let start = app.world().get::<Motion>(me).unwrap().pos;
        let eye = Vec3::Y * (crate::player::EYE_HEIGHT - HALF_HEIGHT);
        put(&mut app, thing, start + eye + place);
        app.add_systems(FixedUpdate, (carry, past_oneself));
        let (mut pos, mut lag) = (start, 0.0_f32);
        for tick in 0..210 {
            let vel = match tick {
                30..70 => Vec3::NEG_Z * 5.5,
                90..120 => Vec3::new(0.0, (tick - 90) as f32 * -0.2, -3.0),
                150..180 => Vec3::NEG_Z * 5.5,
                _ => Vec3::ZERO,
            };
            pos += vel / 60.0;
            if [155, 160, 165].contains(&tick) {
                (pos.y, lag) = (pos.y - 0.25, lag + 0.25);
            }
            lag *= (-14.0_f32 / 60.0).exp();
            let camera = pos + eye + Vec3::Y * lag;
            let head = camera - Vec3::Y * lag.min(0.24);
            let mut motion = app.world_mut().get_mut::<Motion>(me).unwrap();
            (motion.pos, motion.vel, motion.ground) = (pos, vel, (!(90..120).contains(&tick)).then_some(Vec3::Y));
            app.world_mut().get_mut::<Transform>(me).unwrap().translation = pos;
            app.world_mut().query_filtered::<&mut Transform, With<PlayerCamera>>().single_mut(app.world_mut()).unwrap().translation = camera;
            app.world_mut().resource_mut::<Head>().goes_to(head.y, 1.0 / 60.0);
            app.update();
            let off = app.world().get::<Position>(thing).unwrap().0 - (head + place);
            assert!(off.with_y(0.0).length() < 0.12 && off.y.abs() < 0.16, "in step {tick} it is {off} from the hands");
            let turn = app.world().get::<Rotation>(thing).unwrap().0;
            assert!(righted(turn).length() < 0.2, "in step {tick} it has tipped by {}", righted(turn).length());
        }
    }

    /// Note 175: a lantern hangs at the hip while one hangs from an edge, and is in the hand again afterwards; a crate stays where it is.
    #[test]
    fn the_lantern_is_on_the_belt_while_both_hands_hold_on() {
        for hangs in [true, false] {
            let (mut app, thing, me) = carried();
            app.insert_resource(Switches::with(&["arms_lift", "carries_low", "both_hands_hang"]));
            app.world_mut().resource_mut::<Hands>().0 = Some(thing);
            app.world_mut().entity_mut(thing).insert(Grasp { hangs, ..default() });
            app.add_systems(FixedUpdate, (carry, past_oneself));
            // In the hands it is in the layer that one's own body can leave out, as `reach_out` puts it.
            let parts: Vec<Entity> = app.world().get::<Children>(thing).unwrap().iter().collect();
            parts.into_iter().for_each(|part| drop(app.world_mut().entity_mut(part).insert(CollisionLayers::new(LOOSE, LayerMask::ALL))));
            let from = app.world().get::<Motion>(me).unwrap().pos;
            put(&mut app, thing, from + Vec3::new(0.3, 0.2, -0.4));
            let mut off = |moves: Moves| {
                app.world_mut().entity_mut(me).insert(moves);
                (0..90).for_each(|_| app.update());
                app.world().get::<Position>(thing).unwrap().0 - from
            };
            assert!(off(Moves::default()).z < -0.2);
            let at = off(Moves::at_an_edge());
            assert_eq!(at.distance(HOOK) < 0.12, hangs, "it is at {at}");
            assert!(off(Moves::default()).z < -0.2, "it did not come back to the hand");
        }
    }

    /// Let go beside oneself, inside one's own solid body, it falls and is not flung.
    #[test]
    fn what_is_let_go_beside_oneself_is_not_flung() {
        let (mut app, thing, me) = carried();
        app.add_systems(FixedUpdate, past_oneself);
        app.world_mut().resource_mut::<Hands>().0 = Some(thing);
        let from = app.world().get::<Motion>(me).unwrap().pos + Vec3::new(0.42, 0.0, 0.0);
        for _ in 0..3 {
            put(&mut app, thing, from);
            app.update();
        }
        app.world_mut().resource_mut::<Hands>().0 = None;
        app.world_mut().run_system_once(move |mut commands: Commands, parts: Query<&Children>, layers: Query<(), With<CollisionLayers>>| {
            for part in std::iter::once(thing).chain(parts.iter_descendants(thing)).filter(|p| layers.contains(*p)) {
                commands.entity(part).insert(CollisionLayers::new(MOVABLE, LayerMask::ALL));
            }
        }).unwrap();
        let mut aside = 0.0_f32;
        for _ in 0..90 {
            app.update();
            aside = aside.max(app.world().get::<LinearVelocity>(thing).unwrap().0.with_y(0.0).length());
        }
        assert!(aside < 0.3, "flung aside at {aside} m/s");
        let solid = app.world_mut().query_filtered::<&CollisionLayers, (Without<Loose>, Without<Motion>)>().iter(app.world()).any(|l| l.memberships == MOVABLE);
        assert!(solid, "having fallen past, it is solid again");
    }

    #[test]
    fn what_has_tipped_over_in_the_hands_comes_upright() {
        for (axis, tipped) in [(Vec3::X, 0.4_f32), (Vec3::Z, 1.5), (Vec3::NEG_X, 2.8)] {
            let mut turn = Quat::from_axis_angle(axis, tipped) * Quat::from_rotation_y(0.7);
            let (mut spin, ease) = (Vec3::ZERO, 1.0 - (-18.0_f32 / 60.0).exp());
            assert!((righted(turn).length() - tipped).abs() < 1e-3);
            for _ in 0..30 {
                spin = spin * (1.0 - ease) + righted(turn) * 6.0 * ease;
                turn = Quat::from_scaled_axis(spin / 60.0) * turn;
            }
            assert!(righted(turn).length() < 0.05, "after half a second still {} tipped over", righted(turn).length());
        }
        assert!(righted(Quat::from_rotation_y(2.0)).length() < 1e-3, "how it is turned about stays");
    }

    #[test]
    fn what_one_holds_is_within_reach_and_clear_of_the_body() {
        // A glass, a lantern, a small crate and a large one, and a log: half their sizes.
        let glass = Vec3::new(0.04, 0.075, 0.04);
        for (half, hangs, how) in [(glass, false, Holding::One), (Vec3::new(0.09, 0.16, 0.09), true, Holding::Under), (Vec3::splat(0.12), false, Holding::Both), (Vec3::splat(0.22), false, Holding::Both), (Vec3::new(0.6, 0.12, 0.12), false, Holding::Both)] {
            assert_eq!(Holding::of(half, hangs), how);
            let wide = half.x.max(half.z);
            for low in [false, true] {
                let place = how.place(half, low);
                assert!(-place.z - wide > BODY_RADIUS, "{how:?} is in the body");
                for (wrist, side) in how.wrists(half, low).into_iter().zip([-1.0, 1.0]) {
                    let Some(wrist) = wrist else { continue };
                    // The shoulder is 18 cm beside the neck and 25 below the eyes; an arm is 57 cm long as far as the wrist.
                    let far = (place + wrist).distance(Vec3::new(side * 0.18, -0.25, 0.05));
                    assert!((0.2..0.68).contains(&far), "{how:?}: {far} m");
                    if low && how == Holding::Both && wide <= SPREAD {
                        // Seen from outside the shoulders are up to 8 cm behind the eyes.
                        let far = (place + wrist).distance(Vec3::new(side * 0.17, -0.28, 0.08));
                        assert!((0.38..0.53).contains(&far), "the elbows are bent: {far} m");
                        assert!(wrist.z - 0.09 <= wide, "the palm is on it");
                    }
                }
            }
        }
        let up = before(Quat::from_euler(EulerRot::YXZ, 1.0, 1.4, 0.0)) * Vec3::NEG_Z;
        assert!(up.y < 0.5);
    }

    /// Looks at a crate on the ground and grabs it once; what is in the hands a second later, and whether one still holds on.
    fn grabs(climbs_after: Option<(usize, Moves)>, by_hand: bool) -> (bool, bool) {
        let (mut app, _) = shaken(0.0);
        let eye = Transform::from_xyz(0.0, 1.5, 1.0).looking_at(Vec3::new(0.0, 0.1, 0.0), Vec3::Y);
        app.init_resource::<Way>().init_resource::<Uses>().init_resource::<PlayerIntent>().add_message::<ToUi>();
        app.insert_resource(if by_hand { Switches::with(&["hands_things"]) } else { Switches::default() }).add_systems(Update, reach_out);
        app.world_mut().spawn((PlayerCamera::default(), eye));
        let me = app.world_mut().spawn((MoveMode::Walk, Motion::standing_at(Vec3::new(0.0, 0.0, 1.0)), Moves::default())).id();
        for i in 0..64 {
            if let Some((_, on)) = climbs_after.filter(|(from, _)| *from == i) {
                *app.world_mut().get_mut::<Moves>(me).unwrap() = on;
            }
            app.world_mut().resource_mut::<PlayerIntent>().grab = i == 10;
            app.update();
        }
        (app.world().resource::<Hands>().0.is_some(), app.world().get::<Moves>(me).is_some_and(|m| m.climbing().is_some() || m.gliding().is_some()))
    }

    #[test]
    fn nobody_on_a_ladder_takes_what_needs_both_arms() {
        for by_hand in [true, false] {
            assert_eq!(grabs(None, by_hand), (true, false), "on the ground one has it");
            assert_eq!(grabs(Some((0, Moves::on_a_ladder())), by_hand), (false, true), "on a ladder not");
            assert_eq!(grabs(Some((0, Moves::on_a_cable())), by_hand), (false, true), "nor on a cable");
        }
        assert_eq!(grabs(Some((14, Moves::on_a_ladder())), true), (false, true), "nor if one gets on it while the hands are on their way");
    }

    #[test]
    fn not_while_it_is_carried() {
        let (mut app, crate_) = shaken(0.0);
        app.world_mut().resource_mut::<Hands>().0 = Some(crate_);
        assert_eq!(sleeps_after(&mut app, crate_, 600), None);
    }
}
