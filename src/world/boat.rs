//! A boat to row. Tagged `solid = "boat"` in Blender. It rides the swell, dips
//! when somebody steps in, and goes where its oars push it. Its bow points along
//! +Y in Blender. Oars are objects named `Oar_L` and `Oar_R`, made in
//! `blender/props.py` with their pivot at the origin and the blade along +X.

use avian3d::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use std::f32::consts::{PI, TAU};

use super::doze::{Eyes, rocks};
use super::loose::{Aabb3, Hands, Loose};
use super::painted::Painted;
use super::water::Sea;
use super::{Splash, Spray, Stir};
use crate::area::CurrentArea;
use crate::messages::{ToGame, ToUi};
use crate::player::motion::{BODY_HEIGHT, BODY_RADIUS, HALF_HEIGHT, Motion};
use crate::player::{EYE_HEIGHT, MoveMode, MoveSystems, Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;

/// Boats are solid to people but not to water, rays into the sea, or themselves.
pub const BOAT: LayerMask = LayerMask(1 << 3);

/// Eyes of somebody sitting on the middle seat, in the boat's own space.
const SEATED_EYE: Vec3 = Vec3::new(0.0, 1.06, 0.34);
/// Where the oars turn: out, up and forward from the boat's middle.
const LOCK: Vec3 = Vec3::new(0.70, 0.50, -0.06);
/// From the lock to the middle of the blade.
const BLADE: f32 = 1.42;
/// Seconds for one stroke, and how hard it pushes.
const STROKE: f32 = 1.9;
const PUSH: f32 = 1.75;
const TWIST: f32 = 1.25;
/// How soon water stops the hull: lengthwise, sideways, and turning.
const GLIDE: f32 = 0.55;
const SLIP: f32 = 2.6;
const SPIN: f32 = 1.2;
const REACH: f32 = 2.7;
/// Walking or swimming against her side for so long, or about in her, one sits down at the oars; and after standing in her for so long.
const STEP_IN: [f32; 2] = [0.25, 1.0];
/// Whoever looks at a loose thing that lies so near, and so straight, wants that and not the oars.
const WANTS: [f32; 2] = [2.6, 0.93];
/// Rowing astern against the shore for so long, one gets out.
const STEP_OUT: f32 = 0.7;
/// From the body's middle to her side, when one leans against it.
const TOUCH: f32 = BODY_RADIUS + 0.3;
/// Seconds from the rail to the seat.
const SITS: f32 = 0.7;
/// How hard sand holds the keel: lying there, and with somebody shoving her off.
const SAND: [f32; 2] = [3.0, 1.2];

#[derive(Component)]
pub struct Boat {
    /// Where it was built.
    berth: Transform,
    /// Where it is on the water, before the swell moves it.
    place: Vec3,
    heading: f32,
    vel: Vec3,
    spin: f32,
    half: Vec3,
    /// How deep its bottom sits below its middle point, less what sinks into sand.
    draught: f32,
    /// How far the ground holds it above the water it would float on.
    aground: f32,
    /// Bow up or down, where it lies on a slope.
    lie: f32,
    /// Height, pitch and roll away from rest, and how fast each is changing.
    lean: Vec3,
    pace: Vec3,
    /// How far through a stroke, and what each arm is doing: left, right.
    stroke: f32,
    arms: Vec2,
    /// 0 when the oars lie inside, 1 when they are in the locks.
    ready: f32,
    /// Where the rower came from, and how far they are from there to the seat.
    from: Vec3,
    seated: f32,
}

/// An unseen lid over the inside of a hull (`Dry_Boat` in Blender). It is drawn
/// before the sea, so no wave shows through the floor.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct DryMaterial {
    #[uniform(0)]
    unused: Vec4,
}

impl Material for DryMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/dry.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    /// Before the sea: see `OceanMaterial`.
    fn depth_bias(&self) -> f32 {
        -20_000.0
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
            depth.bias = default();
        }
        Ok(())
    }
}

#[derive(Component)]
struct Oar {
    side: f32,
    stowed: Transform,
}

/// Something set down in a boat. It rides there until it is picked up.
#[derive(Component)]
pub struct Cargo {
    boat: Entity,
    place: usize,
    at: Transform,
}

/// Where things are set down, in the boat's own space: bow first, in view.
const PLACES: [Vec2; 3] = [Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0), Vec2::new(0.0, -0.55)];

/// The boat being rowed, if any.
#[derive(Resource, Default)]
pub struct Aboard(pub Option<Entity>);

impl Boat {
    /// Is this place between its sides? The sea stays out of there, even when a
    /// wave beside the boat stands higher than what lies on its floor.
    pub fn holds(&self, at: &Transform, p: Vec3) -> bool {
        let p = at.compute_affine().inverse().transform_point3(p);
        let along = p.z / self.half.z;
        along.abs() < 1.0 && p.x.abs() < self.half.x * beam(along)
    }

    /// How far it is to her side, level, and which way. Nothing for whoever is between her sides.
    fn gap(&self, at: &Transform, p: Vec3) -> (f32, Vec3) {
        let p = at.compute_affine().inverse().transform_point3(p);
        let along = (p.z / self.half.z).clamp(-1.0, 1.0);
        let wide = self.half.x * beam(along);
        let off = Vec3::new(p.x.clamp(-wide, wide) - p.x, 0.0, along * self.half.z - p.z);
        (off.length(), at.rotation * off.normalize_or_zero())
    }

    /// Does somebody with their feet here, going that way, mean to get in? Either they stand on her
    /// boards, or they press against her side from the sand or the water. Not from a dock above her. Says how long it takes.
    fn invites(&self, at: &Transform, feet: Vec3, stands: bool, way: Vec3) -> Option<f32> {
        let high = at.compute_affine().inverse().transform_point3(feet).y;
        if self.holds(at, feet) {
            return (stands && high > -0.3 && high < self.half.y * 2.0 + 0.1).then_some(STEP_IN[(way == Vec3::ZERO) as usize]);
        }
        let (gap, there) = self.gap(at, feet);
        (gap < TOUCH && high > -2.2 && high < 0.35 && way.dot(there) > 0.6).then_some(STEP_IN[0])
    }

    /// Back to where it was built, lying still. Was it anywhere else?
    pub fn go_home(&mut self) -> bool {
        let ahead = self.berth.rotation * Vec3::NEG_Z;
        let heading = (-ahead.x).atan2(-ahead.z);
        let turned = Vec2::from_angle(self.heading).angle_to(Vec2::from_angle(heading)).abs();
        let away = (self.place - self.berth.translation).xz().length() > 0.25 || turned > 0.15;
        (self.place, self.heading) = (self.berth.translation, heading);
        (self.vel, self.spin) = (Vec3::ZERO, 0.0);
        if away {
            (self.aground, self.lie) = (0.0, 0.0);
        }
        away
    }
}

pub struct BoatPlugin;

impl Plugin for BoatPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<DryMaterial>::default())
            .init_resource::<Aboard>()
            .init_resource::<Grips>()
            .add_systems(OnEnter(AppState::Building), |mut aboard: ResMut<Aboard>| aboard.0 = None)
            .add_systems(OnEnter(AppState::Playing), (ship_oars, keep_dry).chain())
            .add_systems(Update, (climb, work_oars).in_set(crate::state::Playing))
            .add_systems(FixedUpdate, (row, ride, carry_cargo).chain().after(MoveSystems).in_set(crate::state::Playing));
    }
}

pub fn moor(commands: &mut Commands, object: Entity, at: Transform, bounds: Aabb3) {
    let ahead = at.rotation * Vec3::NEG_Z;
    commands.entity(object).insert((
        Boat {
            berth: at,
            place: at.translation,
            heading: (-ahead.x).atan2(-ahead.z),
            vel: Vec3::ZERO,
            spin: 0.0,
            half: (bounds.max - bounds.min) * 0.5,
            draught: (-bounds.min.y - 0.07).max(0.0),
            aground: 0.0,
            lie: 0.0,
            lean: Vec3::ZERO,
            pace: Vec3::ZERO,
            stroke: 0.0,
            arms: Vec2::ZERO,
            ready: 0.0,
            from: Vec3::ZERO,
            seated: 1.0,
        },
        RigidBody::Kinematic,
        TransformInterpolation,
    ));
}

/// Metres over her middle where her lid lies: level with the lowest of her rim. Modelled a hand lower, it let the crests
/// of the surf in.
const LID: f32 = 0.44;

/// More than this over the still water is worth a line in the log.
const HIGH: f32 = 0.9;

/// How high the ground under bow, middle and stern holds her over still water, and how far it tips her bow up. Below 0 it
/// does not touch her, and an end without ground is borne by the water: taken for a hole, it had her stand on her nose.
fn lies(fore: f32, middle: f32, aft: f32, half: f32) -> (f32, f32) {
    let (bow, stern) = (fore.max(0.0), aft.max(0.0));
    let ends = if bow.max(stern) > 0.0 { (bow + stern) * 0.5 } else { fore.max(aft) };
    (middle.max(ends).max(-0.5), ((bow - stern) / (1.4 * half)).clamp(-0.35, 0.35))
}

/// What the ground does to her from below.
struct Keel {
    half: f32,
    draught: f32,
    aground: f32,
    lie: f32,
}

impl Keel {
    /// How far the ground under a place along her would lift the keel there, over still water at `rest`, and what ground that is.
    /// Looked for from just above the keel as she lies, so a dock overhead is not a floor. Only if that is under the ground already,
    /// for one end of her is up a beach, from higher: the beams of a dock were in reach from there, and she climbed up on it.
    fn bed(&self, space: &SpatialQuery, filter: &SpatialQueryFilter, place: Vec3, way: Quat, rest: f32, along: f32) -> (f32, Option<Entity>) {
        let above = self.aground.max(0.0);
        let found = |over: f32, deep: f32| {
            let from = (place + way * Vec3::Z * along).with_y(rest + above + over);
            space.cast_ray(from, Dir3::NEG_Y, deep, true, filter).map(|h| (from.y - h.distance - rest + self.draught, Some(h.entity)))
        };
        // What stands higher than this beside her stops her: `row` feels for it.
        found(0.08 + (-along * self.lie).max(0.0), 30.0).or_else(|| found(0.25 + along.abs() * 0.3, 4.0)).unwrap_or((-3.0, None))
    }

    /// A step of settling on whatever ground there is under her, and by what she is held up.
    fn settle(&mut self, space: &SpatialQuery, filter: &SpatialQueryFilter, place: Vec3, way: Quat, rest: f32, dt: f32) -> [Option<Entity>; 3] {
        let [(fore, a), (middle, b), (aft, c)] = [-0.7, 0.0, 0.7].map(|part| self.bed(space, filter, place, way, rest, self.half * part));
        let (held, slope) = lies(fore, middle, aft, self.half);
        // Resting on the slope, she lies along it.
        let rests = (self.aground / 0.10).clamp(0.0, 1.0);
        self.lie += (slope * rests - self.lie) * (1.0 - (-2.0 * dt).exp());
        self.aground += (held - self.aground).clamp(-0.6 * dt, 0.6 * dt);
        [a, b, c]
    }
}

/// How much higher she must ride for no crest to come over her lid, `level` being the water at a place in her.
fn swamped(turn: Quat, lift: f32, half: Vec3, level: impl Fn(Vec3) -> f32) -> f32 {
    let mut most = 0.0f32;
    for i in -3..=3 {
        let t = i as f32 / 3.4;
        for side in [-1.0, 0.0, 1.0] {
            let at = Vec3::new(side * half.x * beam(t), 0.0, half.z * t);
            most = most.max(level(at) + 0.02 - lift - (turn * at.with_y(LID)).y);
        }
    }
    most
}

/// Give the nearest boat its oars and its lid.
fn ship_oars(
    mut commands: Commands,
    oars: Query<(Entity, &Name, &Transform), Without<Boat>>,
    boats: Query<(Entity, &Boat)>,
    children: Query<&Children>,
    meshes: Query<(), With<Mesh3d>>,
    lids: Query<&Mesh3d>,
    shapes: Res<Assets<Mesh>>,
    mut dry: ResMut<Assets<DryMaterial>>,
) {
    for (oar, name, at) in &oars {
        let side = match name.as_str() {
            "Oar_L" => -1.0,
            "Oar_R" => 1.0,
            "Dry_Boat" => 0.0,
            _ => continue,
        };
        let Some((boat, b)) = boats
            .iter()
            .min_by(|a, b| a.1.place.distance(at.translation).total_cmp(&b.1.place.distance(at.translation)))
        else {
            return;
        };
        let stowed = Transform::from_matrix(b.berth.to_matrix().inverse() * at.to_matrix());
        if side == 0.0 {
            // Up to the rim, and as wide as she is there.
            let own = children.iter_descendants(oar).filter_map(|p| lids.get(p).ok()).filter_map(|m| shapes.get(&m.0)).map(|m| Aabb3::of(m).max.y).fold(0.0, f32::max);
            let stowed = Transform { translation: stowed.translation + Vec3::Y * if own > 0.0 { LID - own } else { 0.0 }, scale: stowed.scale * Vec3::new(1.02, 1.0, 1.0), ..stowed };
            commands.entity(oar).insert((stowed, ChildOf(boat)));
            for part in children.iter_descendants(oar).filter(|p| meshes.contains(*p)) {
                commands
                    .entity(part)
                    .remove::<(MeshMaterial3d<StandardMaterial>, MeshMaterial3d<super::painted::Painted>)>()
                    .insert((MeshMaterial3d(dry.add(DryMaterial { unused: Vec4::ZERO })), NotShadowCaster));
            }
            continue;
        }
        commands.entity(oar).insert((Oar { side, stowed }, stowed, ChildOf(boat)));
    }
}

/// The floor of a boat lies lower than the sea round it, and is dry. The planks are
/// painted with what the dock is painted with, so a boat gets paint of its own that says so.
fn keep_dry(
    mut commands: Commands,
    boats: Query<Entity, With<Boat>>,
    children: Query<&Children>,
    parts: Query<&MeshMaterial3d<Painted>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let mut done: HashMap<AssetId<Painted>, Handle<Painted>> = HashMap::default();
    for part in boats.iter().flat_map(|boat| children.iter_descendants(boat)) {
        let Ok(paint) = parts.get(part) else { continue };
        if !done.contains_key(&paint.0.id()) {
            let Some(mut own) = painted.get(&paint.0).cloned() else { continue };
            own.extension.keep_dry();
            done.insert(paint.0.id(), painted.add(own));
        }
        commands.entity(part).insert(MeshMaterial3d(done[&paint.0.id()].clone()));
    }
}

fn turned(heading: f32) -> Quat {
    Quat::from_rotation_y(heading)
}

/// How wide the hull is at a distance along it, -1 at the bow to 1 at the stern.
fn beam(along: f32) -> f32 {
    if along < 0.0 { 1.0 - along.abs().powf(2.4) * 0.8 } else { 1.0 - along * along * 0.25 }
}

/// What the feet are about, beside a boat and in it.
#[derive(Default)]
struct Feet {
    /// How long they have meant to get in, or out.
    meant: f32,
    /// Just out of this one: not in again before they have stood still or gone away.
    left: Option<Entity>,
}

/// Getting in and out. No key has to be known: one walks or swims against her side, or steps into her, and
/// sits. A jump gets one out, over the side where there is no shore; so does backing against the shore.
fn climb(
    mut commands: Commands,
    time: Res<Time>,
    intent: ResMut<PlayerIntent>,
    mut hands: ResMut<Hands>,
    things: Query<(Entity, &Loose, &Transform), Without<PlayerCamera>>,
    cargo: Query<&Cargo>,
    mut aboard: ResMut<Aboard>,
    mut requests: MessageReader<ToGame>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Boat>)>,
    player: Single<(Entity, &mut Motion, &mut MoveMode)>,
    mut boats: Query<(Entity, &mut Boat, &Transform)>,
    space: SpatialQuery,
    sea: Sea,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
    mut feet: Local<Feet>,
) {
    let dt = time.delta_secs();
    let intent = intent.into_inner();
    let (me, mut motion, mut mode) = player.into_inner();
    if requests.read().any(|r| matches!(r, ToGame::ReturnToSpawn)) {
        for (_, mut boat, _) in &mut boats {
            boat.go_home();
        }
    }
    // Flying off, or being sent home, also counts as getting out.
    if *mode != MoveMode::Row {
        aboard.0 = None;
    }
    let now = if let Some((_, boat, _)) = aboard.0.and_then(|b| boats.get(b).ok()) {
        let level = sea.level().unwrap_or(0.0);
        if boat.seated < 1.0 {
            // Ease round to the bow, wherever one looked while getting in.
            let k = 1.0 - (-6.0 * dt).exp();
            let turn = (boat.heading - intent.yaw + PI).rem_euclid(TAU) - PI;
            intent.yaw += turn * k;
            intent.pitch += (-0.16 - intent.pitch) * k;
        }
        let ashore = landing(&space, me, boat, level, camera.forward().as_vec3());
        // Astern against the shore, and she goes no further: out over the stern, if it is dry there.
        let aft = turned(boat.heading) * Vec3::Z;
        let stuck = intent.travel.z < -0.3 && boat.seated >= 1.0 && boat.vel.length() < 0.25;
        feet.meant = if stuck { feet.meant + dt } else { 0.0 };
        let behind = if feet.meant > STEP_OUT {
            landing(&space, me, boat, level, aft).filter(|f| f.y > level - 0.05 && (f - boat.place).with_y(0.0).normalize_or_zero().dot(aft) > 0.7)
        } else {
            None
        };
        let out = steps_out(intent, boat.seated >= 1.0, ashore, behind, || overboard(&space, me, boat, level, camera.forward().as_vec3()));
        if let Some(there) = out {
            *feet = Feet { meant: 0.0, left: aboard.0 };
            aboard.0 = None;
            *mode = MoveMode::Walk;
            *motion = Motion::standing_at(there + Vec3::Y * 0.03);
        }
        Some(if ashore.is_some() { "landing" } else { "afloat" })
    } else if *mode == MoveMode::Walk {
        let near = boats
            .iter()
            .map(|(e, _, at)| (at.translation.distance(motion.feet() + Vec3::Y * 0.4), e))
            .filter(|(far, _)| *far < REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if intent.travel.xz() == Vec2::ZERO || near.is_none() {
            feet.left = None;
        }
        let way = intent.walk_direction();
        let invited = near.and_then(|(_, e)| boats.get(e).ok()).and_then(|(e, boat, at)| {
            if feet.left == Some(e) { None } else { boat.invites(at, motion.feet(), motion.ground.is_some(), way) }
        });
        let invited = invited.filter(|_| {
            !things.iter().any(|(e, thing, at)| {
                let to = at.transform_point(thing.middle() / at.scale) - camera.translation;
                hands.0 != Some(e) && to.length() < WANTS[0] && to.normalize_or_zero().dot(camera.forward().as_vec3()) > WANTS[1]
            })
        });
        feet.meant = if invited.is_some() { feet.meant + dt } else { 0.0 };
        if let (true, Some((_, entity))) = (intent.interact || invited.is_some_and(|wait| feet.meant > wait), near)
            && let Ok((_, mut boat, hull)) = boats.get_mut(entity)
        {
            feet.meant = 0.0;
            // Rowing takes both hands: what they held goes on the boards.
            if let Some((body, thing)) = hands.0.take().and_then(|b| Some((b, things.get(b).ok()?.1))) {
                let taken = |i: usize| cargo.iter().any(|c| c.boat == entity && c.place == i);
                let place = (0..PLACES.len()).find(|i| !taken(*i)).unwrap_or(0);
                let over = Vec3::new(PLACES[place].x, 1.5, PLACES[place].y);
                let filter = SpatialQueryFilter::from_mask(BOAT);
                let down = Dir3::new(hull.rotation * Vec3::NEG_Y).unwrap_or(Dir3::NEG_Y);
                let drop = space.cast_ray(hull.transform_point(over), down, 1.6, true, &filter).map_or(1.3, |h| h.distance);
                let at = Transform::from_translation(over - Vec3::Y * (drop - thing.half().y) - thing.middle());
                commands.entity(body).insert((Cargo { boat: entity, place, at }, RigidBody::Kinematic));
                ui.write(ToUi::Sound { what: "knock_light", gain: 0.3, way: [0.0, -1.0, 0.0] });
            }
            aboard.0 = Some(entity);
            *mode = MoveMode::Row;
            motion.vel = Vec3::ZERO;
            motion.ground = None;
            (boat.from, boat.seated) = (motion.pos, 0.0);
            commands.entity(entity).remove::<Sleeping>();
        }
        near.map(|_| "near")
    } else {
        *feet = Feet::default();
        None
    };
    if *told != now {
        *told = now;
        ui.write(ToUi::Boat { state: now });
    }
}

/// Where somebody in her gets out now, if they do. The key that takes them out is used up with that: whoever stepped out beside
/// the Skimmer was on her with the same press, if she happened to look at the keys after the boat did (#421).
fn steps_out(intent: &mut PlayerIntent, seated: bool, ashore: Option<Vec3>, behind: Option<Vec3>, overboard: impl FnOnce() -> Option<Vec3>) -> Option<Vec3> {
    if std::mem::take(&mut intent.jump) && seated {
        ashore.or_else(overboard)
    } else if intent.interact {
        intent.interact = ashore.is_none();
        ashore
    } else {
        behind
    }
}

/// Somewhere to stand beside the boat: nearest first, and best the way we look.
fn landing(space: &SpatialQuery, me: Entity, boat: &Boat, level: f32, look: Vec3) -> Option<Vec3> {
    let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(LayerMask::DEFAULT);
    let body = Collider::capsule(BODY_RADIUS * 0.9, BODY_HEIGHT - 2.0 * BODY_RADIUS);
    let way = turned(boat.heading);
    let mut best: Option<(f32, Vec3)> = None;
    for i in 0..16 {
        let angle = i as f32 * TAU / 16.0;
        let out = way * Vec3::new(angle.sin(), 0.0, -angle.cos());
        // The hull is longer than it is wide.
        let rim = 1.0 / ((angle.sin() / 0.85).powi(2) + (angle.cos() / 2.0).powi(2)).sqrt();
        for more in [0.35, 0.9, 1.4] {
            let from = boat.place.with_y(level + 2.0) + out * (rim + more);
            let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, 2.35, true, &filter) else { continue };
            let feet = from - Vec3::Y * hit.distance;
            if hit.normal.y < 0.75 || feet.y > level + 1.75 {
                continue;
            }
            let cost = more - 0.8 * out.dot(look) + if feet.y < level { 0.6 } else { 0.0 };
            if best.is_some_and(|(c, _)| c <= cost)
                || !space.shape_intersections(&body, feet + Vec3::Y * (HALF_HEIGHT + 0.12), Quat::IDENTITY, &filter).is_empty()
            {
                continue;
            }
            best = Some((cost, feet));
        }
    }
    best.map(|(_, feet)| feet)
}

/// A place in the water beside her, for whoever jumps out where there is no shore: the side one looks to first.
fn overboard(space: &SpatialQuery, me: Entity, boat: &Boat, level: f32, look: Vec3) -> Option<Vec3> {
    let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(LayerMask::DEFAULT);
    let body = Collider::capsule(BODY_RADIUS * 0.9, BODY_HEIGHT - 2.0 * BODY_RADIUS);
    let way = turned(boat.heading);
    let side = way * Vec3::X * if look.dot(way * Vec3::X) < 0.0 { -1.0 } else { 1.0 };
    [side * (boat.half.x + 0.55), -side * (boat.half.x + 0.55), way * Vec3::Z * (boat.half.z + 0.55)].into_iter().find_map(|out| {
        let from = boat.place.with_y(level + 2.0) + out;
        // To the chest, or as deep as it is.
        let down = space.cast_ray(from, Dir3::NEG_Y, 3.3, true, &filter).map_or(3.3, |h| h.distance);
        let feet = from - Vec3::Y * down;
        space.shape_intersections(&body, feet + Vec3::Y * (HALF_HEIGHT + 0.12), Quat::IDENTITY, &filter).is_empty().then_some(feet)
    })
}

/// Oars push, water drags, and anything solid pushes back.
fn row(
    time: Res<Time>,
    area: Res<CurrentArea>,
    aboard: Res<Aboard>,
    mut intent: ResMut<PlayerIntent>,
    space: SpatialQuery,
    sea: Sea,
    rower: Single<Entity, With<Player>>,
    mut boats: Query<(Entity, &mut Boat)>,
    mut stirs: MessageWriter<Stir>,
    mut splashes: MessageWriter<Splash>,
    mut sprays: MessageWriter<Spray>,
    mut ui: MessageWriter<ToUi>,
) {
    let dt = time.delta_secs();
    let Some(level) = sea.level() else { return };
    let filter = SpatialQueryFilter::from_excluded_entities([*rower]).with_mask(LayerMask::DEFAULT);
    for (entity, mut boat) in &mut boats {
        let boat = &mut *boat;
        let mine = aboard.0 == Some(entity);
        let (ahead, turn) = if mine { (intent.travel.z, intent.travel.x) } else { (0.0, 0.0) };
        let hard = mine && intent.sprint;
        let want = Vec2::new((ahead + turn).clamp(-1.0, 1.0), (ahead - turn).clamp(-1.0, 1.0));
        boat.arms = boat.arms.lerp(want, 1.0 - (-5.0 * dt).exp());
        boat.ready = boat.ready.move_towards(mine as u8 as f32, dt * 1.6);
        let working = boat.arms.abs().max_element();

        let before = boat.stroke;
        if working > 0.04 {
            boat.stroke = (boat.stroke + dt / STROKE * if hard { 1.4 } else { 1.0 }).fract();
        } else {
            // The first pull after a rest bites at once.
            boat.stroke = 0.0;
        }
        let bite = (boat.stroke * TAU).sin().max(0.0);
        let strength = if hard { 1.45 } else { 1.0 };
        let fore = turned(boat.heading) * Vec3::NEG_Z;
        let across = turned(boat.heading) * Vec3::X;
        boat.vel += fore * (boat.arms.x + boat.arms.y) * bite * PUSH * strength * dt;
        boat.spin += (boat.arms.y - boat.arms.x) * (0.12 + 0.62 * bite) * TWIST * dt;

        let (along, aside) = (boat.vel.dot(fore), boat.vel.dot(across));
        boat.vel = fore * along * (-GLIDE * dt).exp() + across * aside * (-SLIP * dt).exp();
        boat.spin *= (-SPIN * dt).exp();
        if !mine && boat.vel.length() < 0.02 && boat.spin.abs() < 0.01 {
            continue;
        }
        boat.place += boat.vel * dt;
        let was = boat.heading;
        boat.heading += boat.spin * dt;

        if boat.aground > 0.05 {
            // Sand holds the keel; you can still shove her off, slowly.
            let holds = (-SAND[mine as usize] * dt).exp();
            boat.vel *= holds;
            boat.spin *= holds;
        }
        let level = level + boat.aground.max(0.0);

        // Feel outwards from the keel all round the hull.
        let feeler = 0.12;
        let mut bump = 0.0f32;
        let mut feel = |boat: &mut Boat, from: Vec3, way: Vec3, reach: f32| {
            let high = from.y;
            let from = from.with_y(0.0);
            let r = turned(boat.heading);
            let (arm, way) = (r * from, r * way);
            let origin = (boat.place + arm).with_y(level + feeler + 0.02 + high);
            let how = ShapeCastConfig { max_distance: reach - feeler, ignore_origin_penetration: false, ..default() };
            let Ok(dir) = Dir3::new(way) else { return };
            let Some(hit) = space.cast_shape(&Collider::sphere(feeler), origin, Quat::IDENTITY, dir, &how, &filter) else { return };
            let deep = (reach - feeler - hit.distance).max(0.0);
            let arm = arm + way * (reach - deep);
            boat.place -= way * deep * 0.25;
            boat.heading -= arm.cross(way).y * deep * 0.06;
            let into = (boat.vel + Vec3::Y.cross(arm) * boat.spin).dot(way);
            if into > 0.0 {
                bump = bump.max(into);
                boat.vel -= way * into * 0.7;
                boat.spin -= arm.cross(way).y * into * 0.18;
            }
        };
        let (wide, long) = (boat.half.x, boat.half.z);
        for i in -3..=3 {
            let t = i as f32 / 3.4;
            for side in [-1.0, 1.0] {
                feel(boat, Vec3::Z * long * t, Vec3::X * side, wide * beam(t));
            }
        }
        for end in [-1.0, 1.0] {
            feel(boat, Vec3::Z * end * long * 0.5, Vec3::Z * end, long * 0.5);
        }
        if mine {
            // Mind your head under the dock.
            for way in [Vec3::NEG_Z, Vec3::Z, Vec3::X, Vec3::NEG_X] {
                feel(boat, SEATED_EYE - Vec3::Y * 0.2, way, 0.5);
            }
        }
        if bump > 0.45 {
            ui.write(ToUi::Sound { what: "knock_heavy", gain: (bump * 0.5).min(0.9), way: [0.0, -1.0, 0.0] });
        }

        let (b, edge) = (area.layout.bounds, area.def.edge_margin);
        let kept = Vec3::new(boat.place.x.clamp(b.min_x + edge, b.max_x - edge), boat.place.y, boat.place.z.clamp(b.min_z + edge, b.max_z - edge));
        if kept != boat.place {
            boat.vel *= 0.95;
            boat.place = kept;
        }
        if mine {
            intent.yaw += boat.heading - was;
        }

        // What the water sees of it: a bow wave, and each dip of the oars.
        let pace = boat.vel.length();
        if pace > 0.15 {
            let nose = boat.place + fore * long * 0.55 * along.signum();
            stirs.write(Stir { at: nose, radius: 0.85, push: boat.vel * 3.6 * dt });
            // Each pull drives her through the water: it curls off both bows.
            if pace > 1.1 && before < 0.2 && boat.stroke >= 0.2 {
                for side in [-1.0, 1.0] {
                    let out = across * side;
                    sprays.write(Spray {
                        at: (nose + out * wide * 0.45).with_y(level + 0.03),
                        push: out * 0.8 + boat.vel * 0.7 + Vec3::Y * (0.5 + 0.4 * pace),
                        drops: (4.0 + pace * 5.0) as u32,
                        wide: 0.3,
                        mist: 0.0,
                    });
                }
            }
        }
        if working > 0.2 {
            let dips = before > boat.stroke;
            let leaves = before < 0.5 && boat.stroke >= 0.5;
            for (side, arm) in [(-1.0, boat.arms.x), (1.0, boat.arms.y)] {
                if arm.abs() < 0.2 {
                    continue;
                }
                let tip = boat.place + turned(boat.heading) * (reach_of(side, sweep(boat.stroke, arm)) * BLADE + LOCK * Vec3::new(side, 0.0, 1.0));
                stirs.write(Stir { at: tip, radius: 0.4, push: -fore * arm * bite * 9.0 * dt });
                if dips {
                    splashes.write(Splash { at: tip.with_y(level), strength: 0.22 });
                }
            }
            if dips || leaves {
                // In the lock on one side, then the other.
                let side = across * if dips { -0.5 } else { 0.5 };
                ui.write(ToUi::Sound { what: "oar", gain: if dips { 0.5 } else { 0.32 }, way: (side - Vec3::Y * 0.6).to_array() });
            }
        }
    }
}

/// How far ahead a blade is, in radians.
fn sweep(stroke: f32, arm: f32) -> f32 {
    0.04 + 0.56 * arm * (stroke * TAU).cos()
}

/// Which way an oar points when swept that far ahead.
fn reach_of(side: f32, sweep: f32) -> Vec3 {
    Vec3::new(side * sweep.cos(), 0.0, -sweep.sin())
}

/// The boat follows the water under it, and the weight in it.
fn ride(
    time: Res<Time>,
    sea: Sea,
    space: SpatialQuery,
    aboard: Res<Aboard>,
    player: Single<(Entity, &mut Motion, &MoveMode)>,
    mut boats: Query<(Entity, &mut Boat, &mut Transform), Without<PlayerCamera>>,
    (eyes, mut step, names): (Eyes, Local<u32>, Query<&Name>),
) {
    let _watch = super::survey::watch("boat");
    let (me, mut player, mode) = player.into_inner();
    let (t, tick) = (time.elapsed_secs(), time.delta_secs());
    *step = step.wrapping_add(1);
    for (n, (entity, mut boat, mut at)) in boats.iter_mut().enumerate() {
        let seen = aboard.0 == Some(entity) || eyes.sees_rocking(at.translation, boat.half.z);
        let Some(dt) = rocks(seen, *step, n, tick) else { continue };
        let boat = &mut *boat;
        let was = at.translation.y;
        // Whoever has just been sent elsewhere is not carried back to the seat,
        // though `climb` may not have noticed yet that they are gone.
        let mine = aboard.0 == Some(entity) && *mode == MoveMode::Row;
        let way = turned(boat.heading);
        let rest = sea.level().unwrap_or(0.0);
        let level = |local: Vec3| sea.surface(boat.place + way * local).unwrap_or(0.0) - rest;
        let (x, z) = (boat.half.x, boat.half.z);
        let (bow, stern) = (level(Vec3::NEG_Z * z), level(Vec3::Z * z));
        let (right, left) = (level(Vec3::X * x), level(Vec3::NEG_X * x));
        // Height, pitch, roll. Little waves are felt more in the roll.
        let mut want = Vec3::new(
            (bow + stern) * 0.5,
            (bow - stern) / (2.0 * z) * 1.3 + (t * 1.1).sin() * 0.008,
            (right - left) / (2.0 * x) + (t * 1.7 + 0.6).sin() * 0.022,
        );
        if mine {
            // Each pull lifts the bow a little, and turning leans her over.
            let pull = (boat.stroke * TAU).sin().max(0.0) * (boat.arms.x + boat.arms.y);
            want += Vec3::new(-0.05, 0.012 * pull, 0.03 * boat.spin);
        } else {
            let feet = at.compute_affine().inverse().transform_point3(player.feet());
            if player.ground.is_some() && feet.x.abs() < x && feet.z.abs() < z && feet.y > -0.3 && feet.y < boat.half.y * 2.0 + 0.1 {
                want += Vec3::new(-0.06, feet.z / z * 0.05, -feet.x / x * 0.11);
            }
        }
        // Springs: how quickly it answers, and how soon it stops rocking.
        let stiff = Vec3::new(14.0, 9.0, 12.0);
        boat.pace += ((want - boat.lean) * stiff - boat.pace * Vec3::new(2.4, 1.4, 1.1)) * dt;
        boat.lean += boat.pace * dt;
        // The springs are slow for the steep front of a breaker: it lifts her at once, or it would run through her.
        // On the ground or on the water, whichever is higher: added up, a wave on the beach had her hang in the air.
        let ride = boat.lean.x.max(boat.aground);
        let over = swamped(at.rotation, ride, boat.half, |local| level(local));
        if over > 0.0 {
            boat.lean.x = ride + over;
            boat.pace.x = boat.pace.x.max(0.0);
        }
        // Left alone, it drifts about on its rope.
        let slack = 1.0 - boat.ready;
        let sway = Vec3::new((t * 0.31).sin() * 0.05, 0.0, (t * 0.23 + 1.0).sin() * 0.06) * slack;
        // Aground she heels over onto one side.
        let rested = (boat.aground / 0.10).clamp(0.0, 1.0);
        at.translation = boat.place + sway + Vec3::Y * (boat.lean.x.max(boat.aground) + sea.tide.height);
        // When the tide goes out from under her she settles on the bottom.
        // Nor is whoever stands in her: she took their feet for a sandbank and climbed up on them, higher and higher.
        let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(LayerMask::DEFAULT);
        let mut keel = Keel { half: z, draught: boat.draught, aground: boat.aground, lie: boat.lie };
        let under = keel.settle(&space, &filter, boat.place, way, rest, dt);
        // Seen once a metre and more up in the air, and nobody knew by what (#421): then it says so.
        let still = boat.place.y + sea.tide.height;
        if was <= still + HIGH && at.translation.y > still + HIGH {
            let what = under.map(|e| e.and_then(|e| names.get(e).ok()).map_or("nothing", |n| n.as_str()));
            warn!("the boat is {:.2} m over the water at {:.1}: ground {:.2} by {what:?}, waves {:.2}, tide {:.2}, tipped {:.2} {:.2}", at.translation.y - still, boat.place, keel.aground, boat.lean.x, sea.tide.height, boat.lean.y, boat.lean.z);
        }
        (boat.aground, boat.lie) = (keel.aground, keel.lie);
        at.rotation = way * Quat::from_euler(EulerRot::YXZ, (t * 0.19).sin() * 0.03 * slack, boat.lean.y * (1.0 - boat.lie.abs().min(0.1) * 9.0) + boat.lie, boat.lean.z + 0.10 * rested);
        if mine {
            boat.seated = (boat.seated + dt / SITS).min(1.0);
            let k = boat.seated * boat.seated * (3.0 - 2.0 * boat.seated);
            player.pos = boat.from.lerp(at.transform_point(SEATED_EYE) - Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT), k);
            player.vel = Vec3::ZERO;
        }
    }
}

/// What lies in a boat goes where the boat goes.
fn carry_cargo(
    mut commands: Commands,
    hands: Res<Hands>,
    boats: Query<&Transform, With<Boat>>,
    mut things: Query<(Entity, &Cargo, &mut Transform, &mut LinearVelocity, &mut AngularVelocity), Without<Boat>>,
) {
    for (thing, cargo, mut at, mut vel, mut spin) in &mut things {
        (vel.0, spin.0) = (Vec3::ZERO, Vec3::ZERO);
        let hull = boats.get(cargo.boat).ok().filter(|_| hands.0 != Some(thing));
        let Some(hull) = hull else {
            commands.entity(thing).remove::<Cargo>().insert(RigidBody::Dynamic);
            continue;
        };
        at.translation = hull.transform_point(cargo.at.translation);
        at.rotation = hull.rotation;
    }
}

/// Where the hands go on the oars, left and right, and which way the ends of these point, in the boat's own space; none while the oars lie inside.
#[derive(Resource, Default)]
pub(super) struct Grips(pub [Option<(Vec3, Vec3)>; 2]);

/// From the lock to the hands on an oar: `oar` in `blender/props.py`.
const HANDS: f32 = 0.53;

/// Lay the oars where the arms have them.
fn work_oars(boats: Query<&Boat>, aboard: Res<Aboard>, mut grips: ResMut<Grips>, mut oars: Query<(&Oar, &ChildOf, &mut Transform)>) {
    for (oar, parent, mut at) in &mut oars {
        let Ok(boat) = boats.get(parent.parent()) else { continue };
        let arm = if oar.side < 0.0 { boat.arms.x } else { boat.arms.y };
        let ahead = sweep(boat.stroke, arm);
        let bite = ((boat.stroke * TAU).sin() * 2.2 + 0.35).clamp(0.0, 1.0);
        let bite = bite * bite * (3.0 - 2.0 * bite) * arm.abs().min(1.0);
        let dip = 0.27 + 0.13 * bite;
        let turn = if oar.side < 0.0 { PI - ahead } else { ahead };
        // Blades lie flat on the way back, and stand up to pull.
        let feather = (1.0 - bite) * 1.2 * oar.side;
        let working = Transform {
            translation: LOCK * Vec3::new(oar.side, 1.0, 1.0),
            rotation: Quat::from_rotation_y(turn) * Quat::from_rotation_z(-dip) * Quat::from_rotation_x(feather),
            scale: Vec3::ONE,
        };
        let k = boat.ready * boat.ready * (3.0 - 2.0 * boat.ready);
        at.translation = oar.stowed.translation.lerp(working.translation, k) + Vec3::Y * 0.35 * (k * (1.0 - k)) * 4.0;
        at.rotation = oar.stowed.rotation.slerp(working.rotation, k);
        if aboard.0 == Some(parent.parent()) {
            grips.0[(oar.side > 0.0) as usize] = (k > 0.6).then(|| (at.transform_point(Vec3::NEG_X * HANDS), at.rotation * Vec3::NEG_X));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boat() -> Boat {
        Boat {
            berth: Transform::IDENTITY,
            place: Vec3::ZERO,
            heading: 0.0,
            vel: Vec3::ZERO,
            spin: 0.0,
            half: Vec3::new(0.75, 0.35, 2.0),
            draught: 0.2,
            aground: 0.0,
            lie: 0.0,
            lean: Vec3::ZERO,
            pace: Vec3::ZERO,
            stroke: 0.0,
            arms: Vec2::ZERO,
            ready: 0.0,
            from: Vec3::ZERO,
            seated: 1.0,
        }
    }

    #[test]
    fn an_end_without_ground_lies_on_the_water() {
        // The middle just touches, both ends hang over deep water: level.
        assert_eq!(lies(-3.0, 0.1, -2.0, 1.9), (0.1, 0.0));
        // Bow on the beach, stern afloat: the stern stays at the water.
        let (up, slope) = lies(0.4, 0.1, -3.0, 1.9);
        assert!((up - slope * 1.9 * 0.7).abs() < 1e-5 && slope > 0.0, "{up} {slope}");
        // Afloat, nothing holds her up, also in the trough of a wave.
        assert!(lies(-3.0, -3.0, -3.0, 1.9).0 < -0.4);
        assert!((lies(0.001, -3.0, -3.0, 1.9).0 - lies(-0.001, -3.0, -3.0, 1.9).0).abs() < 0.01, "no jerk when she touches");
    }

    #[test]
    fn one_press_gets_one_out_and_nothing_more() {
        let there = Some(Vec3::X);
        let mut intent = PlayerIntent { interact: true, ..default() };
        assert_eq!(steps_out(&mut intent, true, there, None, || None), there);
        assert!(!intent.interact, "whatever stands beside her must not take the same press");
        let mut intent = PlayerIntent { interact: true, ..default() };
        assert_eq!(steps_out(&mut intent, true, None, None, || there), None, "no shore: only a jump goes over the side");
        assert!(intent.interact);
        intent.jump = true;
        assert_eq!(steps_out(&mut intent, true, None, None, || there), there);
    }

    /// She lies still at a place for eight seconds, the water at `rest` over a floor 2.5 m down: how far the ground holds her up at most.
    fn lifted(solids: Vec<(Collider, Transform)>, place: Vec3, rest: f32) -> f32 {
        use bevy::ecs::system::RunSystemOnce;
        let solids: Vec<_> = solids.into_iter().map(|(c, at)| (c, at.with_translation(at.translation + Vec3::Y * 2.5))).collect();
        let mut app = crate::player::motion::tests::world(solids);
        app.world_mut()
            .run_system_once(move |space: SpatialQuery| {
                let mut keel = Keel { half: 1.9, draught: 0.16, aground: 0.0, lie: 0.0 };
                (0..480).fold(0.0f32, |most, _| {
                    keel.settle(&space, &SpatialQueryFilter::default(), place, Quat::IDENTITY, rest + 2.5, 1.0 / 60.0);
                    most.max(keel.aground)
                })
            })
            .unwrap()
    }

    /// The edge of the cove's dock: a beam from 0.6 m over the middle level, planks up to 1.05, a post that ends at 1.21. With the tide
    /// in, an end of her under it took the beam for a sandbank, and she climbed through the planks on to the dock.
    #[test]
    fn a_dock_overhead_is_no_sandbank() {
        let dock = || {
            let shell = |low: f32, high: f32| {
                let mesh = Mesh::from(Cuboid::new(3.0, high - low, 12.0));
                (Collider::trimesh_from_mesh(&mesh).unwrap(), Transform::from_xyz(0.0, (low + high) * 0.5, 6.0))
            };
            vec![shell(0.6, 0.88), shell(0.97, 1.05), shell(1.05, 1.21)]
        };
        for tide in [-0.4, -0.2, 0.0, 0.1, 0.2, 0.3, 0.4, 0.5] {
            for z in [-1.8, -1.0, 0.0, 1.5, 6.0] {
                let up = lifted(dock(), Vec3::new(0.0, 0.0, z), tide);
                assert!(up <= 0.0, "tide {tide}, her middle {z} m under the dock: lifted {up} m");
            }
        }
    }

    #[test]
    fn a_beach_holds_her_up_all_the_same() {
        let slab = |top: f32, tip: f32| {
            let turn = Quat::from_rotation_x(tip);
            vec![(Collider::cuboid(12.0, 1.0, 12.0), Transform::from_translation(Vec3::Y * top - turn * Vec3::Y * 0.5).with_rotation(turn))]
        };
        let flat = lifted(slab(0.1, 0.0), Vec3::ZERO, 0.0);
        assert!((flat - 0.26).abs() < 0.01, "flat sand a hand over the water: {flat}");
        // One end up the slope, the other in the water: the tide went out from under her.
        for tip in [0.25, -0.25] {
            let up = lifted(slab(-0.05, tip), Vec3::ZERO, 0.0);
            assert!((0.12..0.35).contains(&up), "on a slope of {tip}: {up}");
        }
    }

    #[test]
    fn no_crest_comes_over_the_lid() {
        let half = Vec3::new(0.74, 0.4, 1.9);
        assert_eq!(swamped(Quat::IDENTITY, 0.0, half, |_| 0.1), 0.0, "small waves leave her be");
        for (across, turn) in [(Vec3::Z, 0.0), (Vec3::X, 0.1), (Vec3::new(0.7, 0.0, 0.7), -0.1)] {
            let turn = Quat::from_rotation_z(turn);
            let crest = |p: Vec3| 0.7 * (-(p.dot(across) - 0.3).powi(2) * 2.0).exp();
            let up = swamped(turn, 0.0, half, crest);
            assert!(up > 0.1 && up < 0.6, "{up}");
            assert!(swamped(turn, up, half, crest) < 1e-4);
        }
    }

    #[test]
    fn whoever_walks_against_her_or_stands_in_her_gets_in() {
        let (b, at) = (boat(), Transform::from_xyz(10.0, 0.0, 5.0).with_rotation(turned(0.7)));
        let to = |p: Vec3| at.transform_point(p);
        let way = |p: Vec3| at.rotation * p;
        // Wading and swimming, from the side and the stern.
        assert!(b.invites(&at, to(Vec3::new(1.2, -0.4, 0.2)), true, way(Vec3::NEG_X)).is_some());
        assert!(b.invites(&at, to(Vec3::new(-1.2, -1.4, 0.2)), false, way(Vec3::X)).is_some());
        assert!(b.invites(&at, to(Vec3::new(0.0, -0.4, 2.4)), true, way(Vec3::NEG_Z)).is_some());
        // Standing on her boards, going nowhere.
        assert_eq!(b.invites(&at, to(Vec3::new(0.1, 0.0, -0.5)), true, Vec3::ZERO), Some(STEP_IN[1]));
        assert_eq!(b.invites(&at, to(Vec3::new(0.1, 0.0, -0.5)), true, way(Vec3::NEG_Z)), Some(STEP_IN[0]));
        // Falling past them is not standing.
        assert!(b.invites(&at, to(Vec3::new(0.1, 0.0, -0.5)), false, Vec3::ZERO).is_none());
    }

    #[test]
    fn whoever_only_passes_by_does_not() {
        let (b, at) = (boat(), Transform::IDENTITY);
        let beside = Vec3::new(1.2, -0.4, 0.2);
        assert!(b.invites(&at, beside, true, Vec3::ZERO).is_none(), "standing beside her");
        assert!(b.invites(&at, beside, true, Vec3::NEG_Z).is_none(), "along her side");
        assert!(b.invites(&at, beside, true, Vec3::X).is_none(), "away from her");
        assert!(b.invites(&at, beside.with_x(2.2), true, Vec3::NEG_X).is_none(), "too far off");
        assert!(b.invites(&at, beside.with_y(0.8), true, Vec3::NEG_X).is_none(), "on the dock above her");
    }
}
