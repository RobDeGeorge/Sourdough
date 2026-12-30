//! Robots to practise on (note 62): the Stoker, the owner's choice on the dashboard. They stand, look at whoever comes
//! near, stagger when `Struck`, lose what is hit too often, go down when the furnace in the ribs goes out, and after a
//! while put themselves together again. They do not hit back. The model is `assets/things/robot.glb`: every part has its
//! origin in the joint it turns on, and a plainer twin called `_Far`.
//!
//! What is fast is moved by `pose`: every part turns a little on its joint like something on a spring. What has come off
//! is a body like any other, and hangs together with others by joints of the physics engine where nothing broke.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::TAU;

use super::hearing::heard;
use super::origin::Origin;
use super::stage::Stage;
use super::painted::Painted;
use super::tiles::{Land, Plan, Raw};
use super::yard;
use super::{Burst, Struck, pseudo_rand};
use crate::area::{AreaHandles, CurrentArea, InArea, Places};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::player::motion::LOOSE;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/robot.glb";
/// Where three of them stand, by the smithy: in a row across this place, so far apart. The others have bays in the laboratory.
const PLACE: &str = "green";
const ROW: usize = 3;
const APART: f32 = 2.4;
/// Metres from which the plainer twin is drawn, from which nothing is, and from which they stand still.
const PLAIN: f32 = 16.0;
const GONE: f32 = 90.0;
const ASLEEP: f32 = 40.0;
/// How near one has to be to be looked at.
const LOOKS: f32 = 14.0;
/// Seconds of peace after which it gathers itself: when it has fallen, and when it only lacks something.
const LIES: f32 = 6.0;
const LACKS: f32 = 10.0;
/// Seconds a part takes to come back, and between one ring of joints and the next.
const COMES: f32 = 0.9;
const NEXT: f32 = 0.35;
/// How bright coals and eyes are, before the eye has got used to it; how much more when the furnace is hit.
const EMBER: f32 = 1500.0;
const FLASH: f32 = 3.0;
/// The light of the coals on ribs and door: how strong, how far, and where, from the furnace's own joint.
const SHINE: f32 = 900.0;
const SHINES: f32 = 0.9;
const SHINE_AT: Vec3 = Vec3::new(0.0, -0.03, -0.27);
/// The furnace's mouth seen from the waist, and how far from its middle counts as hit.
const MOUTH: Vec3 = Vec3::new(0.0, 0.345, -0.27);
const MOUTH_HALF: Vec3 = Vec3::new(0.12, 0.14, 0.14);

/// A part: its name in the file after `Robot_`, what it hangs on, how much it takes before it comes off (1 is a quick
/// cut with a sword), and how readily it swings when hit.
struct Link(&'static str, usize, f32, f32);

const HIPS: usize = 0;
const CHEST: usize = 1;
const HEAD: usize = 2;
const FURNACE: usize = 3;
const DOOR: usize = 4;
/// Left leg, then right: thigh, shin, foot.
const LEGS: [[usize; 3]; 2] = [[15, 16, 17], [18, 19, 20]];
const MANY: usize = 21;
const LINKS: [Link; MANY] = [
    Link("Hips", 0, 5.0, 0.0),
    Link("Chest", HIPS, 7.0, 4.5),
    Link("Head", CHEST, 2.2, 9.0),
    Link("Furnace", CHEST, 3.2, 0.0),
    Link("Door", FURNACE, 1.0, 0.0),
    Link("Plate_L", CHEST, 0.9, 0.0),
    Link("Plate_R", CHEST, 0.9, 0.0),
    Link("Pipe_L", CHEST, 0.9, 0.0),
    Link("Pipe_R", CHEST, 0.9, 0.0),
    Link("UpperArm_L", CHEST, 2.4, 13.0),
    Link("Forearm_L", 9, 1.8, 13.0),
    Link("Hand_L", 10, 1.2, 10.0),
    Link("UpperArm_R", CHEST, 2.4, 13.0),
    Link("Forearm_R", 12, 1.8, 13.0),
    Link("Claw_R", 13, 1.2, 10.0),
    Link("Thigh_L", HIPS, 2.8, 0.0),
    Link("Shin_L", 15, 2.2, 0.0),
    Link("Foot_L", 16, 2.2, 0.0),
    Link("Thigh_R", HIPS, 2.8, 0.0),
    Link("Shin_R", 18, 2.2, 0.0),
    Link("Foot_R", 19, 2.2, 0.0),
];

/// A part by its name in the file, for a film.
pub fn part(name: &str) -> Option<usize> {
    LINKS.iter().position(|l| l.0 == name)
}

/// Whether `part` is `on` or hangs on it, however many joints away.
fn hangs_on(mut part: usize, on: usize) -> bool {
    while part != on && part != HIPS {
        part = LINKS[part].1;
    }
    part == on
}

/// Bolted on rather than hung on a joint.
fn bolted(part: usize) -> bool {
    (FURNACE..=8).contains(&part)
}

/// Joints from the feet up to a part: in this order they come back.
fn turn_of(part: usize) -> f32 {
    match part {
        15..=20 => (20 - part) as f32 % 3.0,
        HIPS => 3.0,
        CHEST => 4.0,
        FURNACE | HEAD | 9 | 12 => 5.0,
        10 | 13 | 5..=8 => 6.0,
        _ => 7.0,
    }
}

/// For pictures and tests, by `autotest.rs`: hit all of them here, or bring them back.
#[derive(Resource, Default)]
pub struct Practice(pub Option<String>);

pub struct RobotsPlugin;

impl Plugin for RobotsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bays>()
            .init_resource::<Practice>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands, mut bays: ResMut<Bays>| {
                commands.remove_resource::<Coming>();
                bays.0.clear();
            })
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(
                Update,
                (find_bays, stand.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)), lift.after(super::tiles::brush::paint), glow).chain(),
            )
            .add_systems(FixedUpdate, (lose, hit, mend, step).chain().run_if(in_state(AppState::Playing)));
    }
}

/// The model, whether those on the green stand already, and how many a film still waits for.
#[derive(Resource)]
struct Coming(Handle<Gltf>, bool, usize);

/// Empties called `Robot_1` and so on, which the laboratory keeps for them, as long as they are empty: -z is where a robot looks.
#[derive(Resource, Default)]
struct Bays(Vec<Entity>);

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, stage: Res<Stage>, assets: Res<AssetServer>) {
    if area.def.tiles && switches.on("robots") {
        commands.insert_resource(Coming(assets.load(MODEL), false, stage.wanted));
    }
}

fn find_bays(mut bays: ResMut<Bays>, new: Query<(Entity, &Name), Added<Name>>) {
    for (bay, _) in new.iter().filter(|(_, name)| name.strip_prefix("Robot_").is_some_and(|n| n.parse::<u8>().is_ok())) {
        bays.0.push(bay);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold {
    Fast,
    Off,
    /// Come off together with what it is bolted to, and rides on it.
    Rides,
    /// On its way back from where it lay, so many seconds; below 0 it waits for its turn.
    Back(Transform, f32),
}

#[derive(Clone, Copy)]
struct Member {
    body: Entity,
    hold: Hold,
    hurt: f32,
    /// How far it is turned on its joint, and how fast it turns.
    bend: Vec3,
    speed: Vec3,
}

#[derive(Component)]
pub(super) struct Robot {
    /// Between the feet, and the way it looks.
    stands: Transform,
    parts: Vec<Member>,
    joints: Vec<Entity>,
    /// Where the joints are when it stands, from `stands`.
    rest: [Vec3; MANY],
    /// How far the hips are pushed aside, and how fast.
    off: Vec3,
    pace: Vec3,
    /// Where it looks: aside, and up.
    looks: Vec2,
    /// Seconds since it was last hit.
    quiet: f32,
    fallen: bool,
    ember: Option<Handle<Painted>>,
    shine: Entity,
    /// The fire: 1 burns, 0 is out; and what a hit adds for a moment.
    fire: f32,
    flash: f32,
    shown: f32,
    own: u32,
    /// Its head is on the way to somewhere else.
    turns: bool,
    /// Which of a film's robots it is; it then does as it is told.
    acts: Option<usize>,
}

impl Robot {
    /// Where its fire is, and how much of it burns.
    pub(super) fn coals(&self) -> (Vec3, f32) {
        (self.stands.transform_point(self.rest[FURNACE]), self.fire * self.fire)
    }
}

#[derive(Component)]
struct Belongs {
    robot: Entity,
    part: usize,
}

/// Turned about the joint so that `from` lies along `to`.
fn towards(from: Vec3, to: Vec3) -> Quat {
    Quat::from_rotation_arc(from.normalize_or(Vec3::NEG_Y), to.normalize_or(Vec3::NEG_Y))
}

/// Where every part is, seen from between the feet.
fn pose(rest: &[Vec3; MANY], bend: impl Fn(usize) -> Vec3, off: Vec3) -> [Transform; MANY] {
    stride(rest, bend, off, [(Vec3::ZERO, 0.0); 2])
}

/// The same, with each foot away from where it stands and its toes up by so much.
fn stride(rest: &[Vec3; MANY], bend: impl Fn(usize) -> Vec3, off: Vec3, feet: [(Vec3, f32); 2]) -> [Transform; MANY] {
    let mut at = [Transform::IDENTITY; MANY];
    at[HIPS] = Transform::from_translation(rest[HIPS] + off).with_rotation(Quat::from_scaled_axis(Vec3::new(off.z, 0.0, -off.x) * 0.8));
    for part in 1..LEGS[0][0] {
        let on = LINKS[part].1;
        at[part] = at[on] * Transform::from_translation(rest[part] - rest[on]).with_rotation(Quat::from_scaled_axis(bend(part)));
    }
    // The feet stay where they are, so hips that give way bend the knees.
    for ([thigh, shin, foot], (step, toes)) in LEGS.into_iter().zip(feet) {
        let (hip, ankle) = (at[HIPS].transform_point(rest[thigh] - rest[HIPS]), rest[foot] + step);
        let (upper, lower) = ((rest[shin] - rest[thigh]).length(), (rest[foot] - rest[shin]).length());
        let way = ankle - hip;
        let far = way.length().clamp((upper - lower).abs() + 0.01, upper + lower - 0.002);
        let along = way.normalize_or(Vec3::NEG_Y);
        let down = (upper * upper - lower * lower + far * far) / (2.0 * far);
        // The knee goes the way it went at rest.
        let was = rest[shin] - rest[thigh];
        let out = (was - along * was.dot(along)).normalize_or(Vec3::NEG_Z);
        let knee = hip + along * down + out * (upper * upper - down * down).max(0.0).sqrt();
        at[thigh] = Transform::from_translation(hip).with_rotation(towards(was, knee - hip));
        at[shin] = Transform::from_translation(knee).with_rotation(towards(rest[foot] - rest[shin], ankle - knee));
        at[foot] = Transform::from_translation(ankle).with_rotation(Quat::from_rotation_x(toes));
    }
    at
}

/// Left arm, then right: upper arm, forearm, hand.
const ARMS: [[usize; 3]; 2] = [[9, 10, 11], [12, 13, 14]];

/// Bring a wrist to where it is wanted, as far as the arm goes; the elbow keeps out and back.
fn grasp(rest: &[Vec3; MANY], at: &mut [Transform; MANY], arm: usize, to: Vec3, much: f32) {
    let [upper, fore, hand] = ARMS[arm];
    let (a, b) = ((rest[fore] - rest[upper]).length(), (rest[hand] - rest[fore]).length());
    let (shoulder, was) = (at[upper].translation, at[hand]);
    let wrist = was.translation.lerp(to, much);
    let way = wrist - shoulder;
    let far = way.length().clamp((a - b).abs() + 0.02, a + b - 0.004);
    let along = way.normalize_or(Vec3::NEG_Y);
    let down = (a * a - b * b + far * far) / (2.0 * far);
    let bent = at[fore].translation - shoulder;
    let aside = at[CHEST].rotation * Vec3::new(if arm == 0 { -0.8 } else { 0.8 }, -0.5, 0.45);
    let hint = bent.normalize_or_zero().lerp(aside, much);
    let out = (hint - along * hint.dot(along)).normalize_or(Vec3::Z);
    let elbow = shoulder + along * down + out * (a * a - down * down).max(0.0).sqrt();
    let wrist = shoulder + along * far;
    let turned = |part: usize, next: usize, from: Vec3, to: Vec3, now: Quat| {
        let is = now * (rest[next] - rest[part]);
        towards(is, to - from) * now
    };
    let (first, second) = (turned(upper, fore, shoulder, elbow, at[upper].rotation), turned(fore, hand, elbow, wrist, at[fore].rotation));
    let own = at[fore].rotation.inverse() * was.rotation;
    at[upper].rotation = first;
    at[fore] = Transform::from_translation(elbow).with_rotation(second);
    at[hand] = Transform::from_translation(wrist).with_rotation(second * own);
}

fn stand(
    mut commands: Commands,
    mut coming: ResMut<Coming>,
    assets: Res<AssetServer>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (handles, named): (Res<AreaHandles>, Res<Assets<Places>>),
    (area, state, mut bays): (Res<CurrentArea>, Res<State<AppState>>, ResMut<Bays>),
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (meshes, looks): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
    places: Query<Ref<GlobalTransform>>,
    mut paints: Local<Option<bevy::platform::collections::HashMap<AssetId<bevy::gltf::GltfMaterial>, Handle<Painted>>>>,
    mut count: Local<u32>,
) {
    if coming.1 && coming.2 == 0 && bays.0.is_empty() || !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let (Some(gltf), Some(plan), Some(named)) = (gltfs.get(&coming.0), plans.get(&land.plan), named.get(&handles.places)) else { return };
    // The land comes in pieces and the laboratory when it is ready, before them or after: each stands as soon as its place is there.
    let mut spots: Vec<Transform> = vec![];
    if !coming.1 {
        if let (Some(at), Some(from)) = (plan.place(PLACE), named.places.get(PLACE)) {
            let off = origin.here(IVec2::ZERO);
            // They look at whoever comes to the place.
            let ahead = (Vec2::new(from.pos[0], from.pos[2]) - at).normalize_or(Vec2::NEG_Y);
            let spot = |i: usize| at + ahead.perp() * (i as f32 - (ROW - 1) as f32 * 0.5) * APART;
            let high: Option<Vec<f32>> = (0..ROW).map(|i| land.spot(plan, &raws, spot(i)).map(|s| s.high)).collect();
            for (i, high) in high.into_iter().flatten().enumerate() {
                spots.push(Transform::from_xyz(spot(i).x + off.x, high, spot(i).y + off.y).with_rotation(Quat::from_rotation_y((-ahead.x).atan2(-ahead.y))));
            }
            coming.1 = !spots.is_empty();
        } else {
            coming.1 = true;
        }
    }
    // A bay says where it is only in the picture after it has come, and after the middle of the numbers has moved.
    if *state.get() == AppState::Playing && !origin.is_changed() {
        bays.0.retain(|bay| match places.get(*bay) {
            Ok(at) if at.is_added() => true,
            Ok(at) => {
                spots.push(at.compute_transform().with_scale(Vec3::ONE));
                false
            }
            Err(_) => false,
        });
    }
    let natural = spots.len();
    let acting = std::mem::take(&mut coming.2);
    spots.extend((0..acting).map(|i| Transform::from_xyz(i as f32 * 3.0, -300.0, 0.0)));
    if spots.is_empty() {
        return;
    }
    let paints = paints.insert(yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area));
    let coals = gltf.named_materials.get("Robot_Ember").map(|m| m.id());

    let mut models: Vec<(Vec<(Handle<Mesh>, AssetId<bevy::gltf::GltfMaterial>, bool)>, Option<Collider>)> = (0..MANY).map(|_| (vec![], None)).collect();
    let mut rest = [Vec3::ZERO; MANY];
    let mut found = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let Some(name) = node.name.strip_prefix("Robot_") else { continue };
        let (name, far) = name.strip_suffix("_Far").map_or((name, false), |n| (n, true));
        let Some(part) = LINKS.iter().position(|l| l.0 == name) else {
            warn!("{MODEL}: nobody knows the part {name}");
            continue;
        };
        found += far as usize;
        rest[part] = node.transform.translation;
        let mut points = vec![];
        for piece in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(material) = &piece.material else { continue };
            models[part].0.push((piece.mesh.clone(), material.id(), far));
            if far && let Some(own) = meshes.get(&piece.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)).and_then(|p| p.as_float3()) {
                points.extend(own.iter().map(|p| Vec3::from(*p)));
            }
        }
        if far {
            models[part].1 = Collider::convex_hull(&points);
        }
    }
    if found != MANY {
        warn!("{MODEL}: {found} parts of {MANY}, so none stands");
        return;
    }
    for (nth, stands) in spots.iter().enumerate() {
        *count += 1;
        let acts = nth.checked_sub(natural);
        let ember = coals.and_then(|m| paints.get(&m)).and_then(|p| painted.get(p)).cloned().map(|mut own| {
            own.base.emissive_exposure_weight = 1.0;
            own.extension.surface.by_itself();
            painted.add(own)
        });
        let robot = commands.spawn((InArea, Name::new("Stoker"))).id();
        let at = pose(&rest, |_| Vec3::ZERO, Vec3::ZERO);
        let parts: Vec<Member> = (0..MANY)
            .map(|part| {
                let mut body = commands.spawn((
                    InArea,
                    Name::new(format!("Stoker_{}", LINKS[part].0)),
                    Switch::new("robots"),
                    Belongs { robot, part },
                    *stands * at[part],
                    Visibility::default(),
                    RigidBody::Kinematic,
                    ColliderDensity(1500.0),
                    if acts.is_some() { CollisionLayers::NONE } else { standing() },
                    TransformInterpolation,
                ));
                if let Some(shell) = &models[part].1 {
                    body.insert((shell.clone(), Friction::new(0.7), Restitution::new(0.15)));
                }
                let body = body.id();
                for (mesh, material, far) in &models[part].0 {
                    let paint = if Some(*material) == coals { ember.as_ref() } else { paints.get(material) };
                    let Some(paint) = paint else { continue };
                    let seen = if *far { VisibilityRange::abrupt(PLAIN, GONE) } else { VisibilityRange::abrupt(0.0, PLAIN) };
                    let mut piece = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), Transform::IDENTITY, seen, ChildOf(body)));
                    if Some(*material) == coals {
                        piece.insert(NotShadowCaster);
                    }
                }
                Member { body, hold: Hold::Fast, hurt: 0.0, bend: Vec3::ZERO, speed: Vec3::ZERO }
            })
            .collect();
        let shine = commands
            .spawn((
                PointLight { color: Color::linear_rgb(1.0, 0.36, 0.08), intensity: SHINE, range: SHINES, radius: 0.05, shadow_maps_enabled: false, ..default() },
                Transform::from_translation(SHINE_AT),
                ChildOf(parts[FURNACE].body),
            ))
            .id();
        commands.entity(robot).insert(Robot {
            stands: *stands,
            parts,
            joints: vec![],
            rest,
            off: Vec3::ZERO,
            pace: Vec3::ZERO,
            looks: Vec2::ZERO,
            quiet: 100.0,
            fallen: false,
            ember,
            shine,
            fire: 1.0,
            flash: 0.0,
            shown: -1.0,
            own: *count,
            turns: false,
            acts,
        });
    }
    info!("robots: {} stand, the first at {:.1}", spots.len(), spots[0].translation);
}

/// The ground under them rises or sinks: `tiles/brush.rs`.
fn lift(origin: Res<Origin>, mut moved: MessageReader<super::tiles::brush::Moved>, mut robots: Query<&mut Robot>, mut parts: Query<&mut Transform, With<Belongs>>) {
    let off = origin.here(IVec2::ZERO);
    for m in moved.read() {
        for mut robot in &mut robots {
            let up = m.at(robot.stands.translation.xz() - off).map_or(0.0, |(by, _)| by);
            robot.stands.translation.y += up;
            for part in &robot.parts {
                let Ok(mut at) = parts.get_mut(part.body) else { continue };
                // Whole ones go with their feet; what lies about goes with the ground it lies on.
                let by = if matches!(part.hold, Hold::Fast | Hold::Back(..)) { up } else { m.at(at.translation.xz() - off).map_or(0.0, |(by, _)| by) };
                at.translation.y += by;
            }
        }
    }
}

/// One bumps into what stands, and it does not mind what lies about.
fn standing() -> CollisionLayers {
    CollisionLayers::new(LayerMask::DEFAULT, LayerMask(LayerMask::ALL.0 & !LOOSE.0))
}

/// What lies about is in nobody's way, and rests on whatever is firm. Two of them lie in one another rather than burst apart.
fn lying() -> CollisionLayers {
    CollisionLayers::new(LOOSE, LayerMask::DEFAULT)
}

impl Robot {
    fn rand(&mut self) -> f32 {
        self.own = self.own.wrapping_add(7);
        pseudo_rand(self.own.wrapping_mul(131))
    }

    /// Take these off, all with the speed of the blow; `broken` says which of them hold on to nothing.
    fn drop(&mut self, commands: &mut Commands, bodies: &Query<&Transform, With<Belongs>>, which: &[usize], broken: &[usize], push: Vec3) {
        let middle = self.stands.transform_point(self.rest[CHEST]);
        for &part in which {
            let body = self.parts[part].body;
            let Ok(at) = bodies.get(body) else { continue };
            let member = &mut self.parts[part];
            (member.bend, member.speed) = (Vec3::ZERO, Vec3::ZERO);
            if bolted(part) && !broken.contains(&part) {
                member.hold = Hold::Rides;
                commands.entity(body).insert(CollisionLayers::NONE);
                continue;
            }
            member.hold = Hold::Off;
            let lever = at.translation - middle;
            let spin = Vec3::new(self.rand() - 0.5, self.rand() - 0.5, self.rand() - 0.5) * 7.0;
            let away = lever.normalize_or_zero() * (0.4 + 0.6 * self.rand());
            commands.entity(body).insert((
                RigidBody::Dynamic,
                lying(),
                LinearVelocity(push * 1.8 + away + Vec3::Y * (0.6 + 0.9 * self.rand())),
                AngularVelocity(spin),
                LinearDamping(0.3),
                AngularDamping(1.6),
                SweptCcd::default().with_threshold(0.9),
            ));
        }
        for &part in which.iter().filter(|p| !broken.contains(p) && !bolted(**p)) {
            let on = LINKS[part].1;
            if part != on && self.parts[on].hold == Hold::Off {
                let joint = SphericalJoint::new(self.parts[on].body, self.parts[part].body).with_local_anchor1(self.rest[part] - self.rest[on]).with_local_anchor2(Vec3::ZERO);
                let limp = joint.with_swing_limits(0.0, 1.2).with_twist_limits(-0.6, 0.6);
                self.joints.push(commands.spawn((InArea, limp, JointCollisionDisabled, JointDamping { linear: 0.0, angular: 3.0 })).id());
            }
        }
    }

    /// Everything that hangs on this part, and the part.
    fn from_here(&self, part: usize) -> Vec<usize> {
        (0..MANY).filter(|p| self.parts[*p].hold == Hold::Fast && hangs_on(*p, part)).collect()
    }

    fn fall(&mut self, commands: &mut Commands, bodies: &Query<&Transform, With<Belongs>>, at: usize, push: Vec3) {
        self.fallen = true;
        let which = self.from_here(HIPS);
        // The head rolls away, plates and pipes mostly, and of the limbs every third.
        let broken: Vec<usize> = which.iter().copied().filter(|&p| p == at || p == HEAD || self.rand() < if (5..=8).contains(&p) { 0.7 } else { 0.35 }).filter(|p| *p != FURNACE).collect();
        self.drop(commands, bodies, &which, &broken, push * 0.6);
    }
}

/// What a blow does: it swings, it hurts, and what was hurt enough comes off.
fn hit(
    mut commands: Commands,
    mut struck: MessageReader<Struck>,
    mut practice: ResMut<Practice>,
    whose: Query<&Belongs>,
    bodies: Query<&Transform, With<Belongs>>,
    mut robots: Query<(Entity, &mut Robot)>,
    mut speeds: Query<(&mut LinearVelocity, &mut AngularVelocity), With<Belongs>>,
    ear: Single<&Transform, (With<PlayerCamera>, Without<Belongs>)>,
    (mut bursts, mut ui): (MessageWriter<Burst>, MessageWriter<ToUi>),
) {
    let mut blows: Vec<Struck> = struck.read().copied().collect();
    if let Some(what) = practice.0.take() {
        for (_, robot) in &robots {
            // As if somebody stood before it and hit it from its left.
            let (part, hard) = match what.as_str() {
                "arm" => (9, 2.6),
                "head" => (HEAD, 2.6),
                "furnace" => (CHEST, 4.4),
                "door" => (CHEST, 1.2),
                _ => (CHEST, 1.6),
            };
            let from = robot.rest[part] + if matches!(what.as_str(), "furnace" | "door") { MOUTH } else { Vec3::new(0.0, 0.08, -0.06) };
            blows.push(Struck { body: robot.parts[part].body, at: robot.stands.transform_point(from), push: robot.stands.rotation * Vec3::new(0.5, 0.0, 0.85).normalize() * hard });
        }
    }
    for blow in blows {
        let Ok(&Belongs { robot, part }) = whose.get(blow.body) else { continue };
        let Ok((_, mut robot)) = robots.get_mut(robot) else { continue };
        let robot = &mut *robot;
        let hard = blow.push.length();
        match robot.parts[part].hold {
            // What lies there is knocked about.
            Hold::Off => {
                robot.quiet = robot.quiet.min(1.0);
                if let Ok((mut speed, mut spin)) = speeds.get_mut(blow.body) {
                    speed.0 += blow.push * 2.4 + Vec3::Y * 0.9 * hard;
                    spin.0 += blow.push.cross(Vec3::Y) * -4.0;
                    commands.entity(blow.body).remove::<Sleeping>();
                }
                continue;
            }
            Hold::Back(..) | Hold::Rides => continue,
            Hold::Fast => {}
        }
        robot.quiet = 0.0;
        let push = robot.stands.rotation.inverse() * blow.push;
        // It swings on its own joint, and shakes what that hangs on.
        let (mut on, mut much) = (part, 1.0);
        while on != HIPS {
            if let Ok(joint) = bodies.get(robot.parts[on].body) {
                let lever = robot.stands.rotation.inverse() * (blow.at - joint.translation);
                robot.parts[on].speed += (lever.cross(push) * LINKS[on].3 * much).clamp_length_max(9.0);
            }
            (on, much) = (LINKS[on].1, much * 0.7);
        }
        let low = (15..=20).contains(&part);
        robot.pace += push.with_y(0.0) * if low { 0.35 } else { 0.55 } - Vec3::Y * hard * if low { 0.8 } else { 0.25 };

        // Chest and door are before the furnace: what comes in at its mouth hits the fire.
        let into = bodies.get(robot.parts[CHEST].body).is_ok_and(|chest| {
            let at = chest.compute_affine().inverse().transform_point3(blow.at) - MOUTH;
            matches!(part, CHEST | DOOR | FURNACE) && at.abs().cmplt(MOUTH_HALF).all()
        });
        let mut hurt = vec![(part, hard)];
        if into {
            robot.flash = (robot.flash + 0.5 * hard).min(1.5);
            hurt = vec![(FURNACE, hard)];
            if robot.parts[DOOR].hold == Hold::Fast {
                hurt.push((DOOR, hard));
            }
        }
        let (gain, way) = heard(&ear, blow.at, 9.0);
        for (part, hard) in hurt {
            if robot.parts[part].hold != Hold::Fast {
                continue;
            }
            robot.parts[part].hurt += hard;
            if robot.parts[part].hurt < LINKS[part].2 {
                continue;
            }
            let down = matches!(part, HIPS | CHEST | FURNACE) || (15..=20).contains(&part);
            let sparks = if down { 34 } else { 16 };
            bursts.write(Burst { at: blow.at, sparks });
            ui.write(if down { ToUi::Sound { what: "touchdown", gain: gain * 0.8, way } } else { super::hearing::happens(&ear, "clang", blow.at, 0.8, 9.0) });
            if down {
                robot.fall(&mut commands, &bodies, part, blow.push);
                break;
            }
            let which = robot.from_here(part);
            robot.drop(&mut commands, &bodies, &which, &[part], blow.push);
        }
    }
}

/// What a film has struck off, once for every picture that asks.
fn lose(mut commands: Commands, stage: Option<Res<Stage>>, bodies: Query<&Transform, With<Belongs>>, mut robots: Query<&mut Robot>) {
    let Some(stage) = stage else { return };
    for mut robot in &mut robots {
        let robot = &mut *robot;
        let Some(act) = robot.acts.and_then(|i| stage.actors.get(i)) else { continue };
        for &(part, push) in &act.lose {
            if robot.parts[part].hold != Hold::Fast {
                continue;
            }
            if part == HIPS {
                robot.fall(&mut commands, &bodies, part, push);
            } else {
                let which = robot.from_here(part);
                robot.drop(&mut commands, &bodies, &which, &[part], push);
            }
        }
    }
}

/// Left in peace for long enough, all that came off goes back to its place, from the feet up.
fn mend(mut commands: Commands, time: Res<Time>, stage: Option<Res<Stage>>, bodies: Query<&Transform, With<Belongs>>, mut robots: Query<&mut Robot>) {
    for mut robot in &mut robots {
        robot.quiet += time.delta_secs();
        if let Some(act) = robot.acts.and_then(|i| stage.as_ref()?.actors.get(i)) {
            robot.quiet = if act.mends { 100.0 } else { 0.0 };
        }
        let lost = robot.parts.iter().any(|p| p.hold == Hold::Off);
        if !lost || robot.quiet < if robot.fallen { LIES } else { LACKS } {
            continue;
        }
        for joint in std::mem::take(&mut robot.joints) {
            commands.entity(joint).despawn();
        }
        let first = (0..MANY).filter(|p| matches!(robot.parts[*p].hold, Hold::Off | Hold::Rides)).map(turn_of).fold(f32::MAX, f32::min);
        for part in 0..MANY {
            let member = &mut robot.parts[part];
            let (Hold::Off | Hold::Rides, Ok(at)) = (member.hold, bodies.get(member.body)) else { continue };
            (member.hold, member.hurt) = (Hold::Back(*at, (first - turn_of(part)) * NEXT), 0.0);
            commands.entity(member.body).insert((RigidBody::Kinematic, CollisionLayers::NONE, LinearVelocity::ZERO, AngularVelocity::ZERO)).remove::<(SweptCcd, Sleeping)>();
        }
        if !robot.fallen {
            continue;
        }
        (robot.off, robot.pace) = (Vec3::ZERO, Vec3::ZERO);
    }
}

fn step(
    mut commands: Commands,
    time: Res<Time>,
    mut robots: Query<&mut Robot>,
    mut bodies: Query<&mut Transform, With<Belongs>>,
    ear: Single<&Transform, (With<PlayerCamera>, Without<Belongs>)>,
    switches: Res<Switches>,
    (stage, space): (Option<Res<Stage>>, SpatialQuery),
    (mut bursts, mut ui): (MessageWriter<Burst>, MessageWriter<ToUi>),
) {
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs());
    for mut robot in &mut robots {
        let robot = &mut *robot;
        let acts = robot.acts.and_then(|i| stage.as_ref()?.actors.get(i));
        if let Some(act) = acts {
            robot.stands = act.stands;
            if act.grounded {
                let from = act.stands.translation + Vec3::Y * 1.2;
                if let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, 6.0, true, &SpatialQueryFilter::from_mask(LayerMask::DEFAULT)) {
                    robot.stands.translation.y = from.y - hit.distance;
                }
            }
        }
        let busy = robot.quiet < LACKS + 8.0 || acts.is_some();
        let far = ear.translation.distance(robot.stands.translation);
        if far > ASLEEP && !busy {
            continue;
        }
        for member in &mut robot.parts {
            member.speed += (-member.bend * 46.0 - member.speed * 3.6) * dt;
            member.bend = (member.bend + member.speed * dt).clamp_length_max(1.1);
        }
        robot.pace += (-robot.off * 60.0 - robot.pace * 5.5) * dt;
        robot.off = (robot.off + robot.pace * dt).clamp(Vec3::new(-0.13, -0.16, -0.13), Vec3::new(0.13, 0.03, 0.13));

        // It turns its head after whoever is near, slowly, as heavy things do.
        let eye = robot.stands.compute_affine().inverse().transform_point3(ear.translation) - robot.rest[HEAD] - Vec3::Y * 0.12;
        let sees = far < LOOKS && eye.z < 0.3 && robot.fire > 0.5 && acts.is_none();
        let want = if let Some(act) = acts {
            act.looks.map_or(Vec2::ZERO, |(to, much)| {
                let to = robot.stands.compute_affine().inverse().transform_point3(to) - robot.rest[HEAD] - Vec3::Y * 0.12;
                Vec2::new((-to.x).atan2(-to.z).clamp(-1.5, 1.5), (to.y / to.xz().length().max(0.3)).atan().clamp(-0.7, 0.8)) * much
            })
        } else if sees { Vec2::new((-eye.x).atan2(-eye.z).clamp(-0.8, 0.8), (eye.y / eye.xz().length().max(0.3)).atan().clamp(-0.35, 0.3)) } else { Vec2::ZERO };
        let turn = if acts.is_some() { ((want - robot.looks) * 7.0).clamp_length_max(5.0) } else { ((want - robot.looks) * 2.2).clamp_length_max(1.1) };
        robot.looks += turn * dt;
        // Heard when it sets out, and not again before it has come to rest.
        if !robot.turns && turn.length() > 0.5 {
            robot.turns = true;
            if switches.on("place_sounds") {
                let (gain, way) = heard(&ear, robot.stands.transform_point(robot.rest[HEAD]), 3.5);
                ui.write(ToUi::Sound { what: "joint", gain: gain * 0.35, way });
            }
        } else if turn.length() < 0.08 {
            robot.turns = false;
        }

        let own = robot.own as f32 % 7.0;
        let breath = (t * 0.25 * TAU + own).sin() * robot.fire;
        let (parts, looks) = (&robot.parts, robot.looks);
        let (told, feet) = acts.map_or(([Vec3::ZERO; MANY], [(Vec3::ZERO, 0.0); 2]), |a| (a.bends, a.feet));
        let mut at = stride(
            &robot.rest,
            |part| {
                parts[part].bend
                    + told[part]
                    + match part {
                        CHEST => Vec3::new(breath * 0.012, looks.x * 0.2, (t * 0.11 * TAU + own).sin() * 0.012),
                        HEAD => Vec3::new(looks.y, looks.x * 0.8, 0.0),
                        9 | 12 => Vec3::new(breath * 0.02, 0.0, 0.0),
                        10 | 13 => Vec3::new(breath * -0.03, 0.0, 0.0),
                        _ => Vec3::ZERO,
                    }
            },
            robot.off + Vec3::Y * (breath * 0.004 - 0.004) + acts.map_or(Vec3::ZERO, |a| a.off),
            feet,
        );
        if let Some(act) = acts {
            for (arm, reach) in act.reach.iter().enumerate() {
                if let Some((to, much)) = reach.filter(|r| r.1 > 0.001) {
                    grasp(&robot.rest, &mut at, arm, to, much);
                }
            }
            for (part, to) in &act.free {
                at[*part] = *to;
            }
        }
        for part in 0..MANY {
            if robot.parts[part].hold == Hold::Rides {
                let on = LINKS[part].1;
                if let Ok([mut body, on_it]) = bodies.get_many_mut([robot.parts[part].body, robot.parts[on].body]) {
                    *body = *on_it * Transform::from_translation(robot.rest[part] - robot.rest[on]);
                }
                continue;
            }
            let member = &mut robot.parts[part];
            let Ok(mut body) = bodies.get_mut(member.body) else { continue };
            let goal = robot.stands * at[part];
            match member.hold {
                Hold::Off | Hold::Rides => {}
                Hold::Fast => *body = goal,
                Hold::Back(from, gone) => {
                    let gone = gone + dt;
                    let k = (gone / COMES).clamp(0.0, 1.0);
                    if k >= 1.0 {
                        member.hold = Hold::Fast;
                        *body = goal;
                        commands.entity(member.body).insert(if acts.is_some() { CollisionLayers::NONE } else { standing() });
                        bursts.write(Burst { at: goal.translation, sparks: 3 });
                        let (gain, way) = heard(&ear, goal.translation, 7.0);
                        ui.write(ToUi::Sound { what: "rung", gain: gain * 0.5, way });
                        continue;
                    }
                    member.hold = Hold::Back(from, gone);
                    let k = k * k * (3.0 - 2.0 * k);
                    *body = Transform {
                        translation: from.translation.lerp(goal.translation, k) + Vec3::Y * 0.9 * k * (1.0 - k),
                        rotation: from.rotation.slerp(goal.rotation, k),
                        scale: Vec3::ONE,
                    };
                }
            }
        }
        if robot.fallen && robot.parts.iter().all(|p| p.hold == Hold::Fast) {
            robot.fallen = false;
        }
        let burns = !robot.fallen && robot.parts[FURNACE].hold == Hold::Fast;
        if let Some(act) = acts.filter(|_| burns) {
            (robot.fire, robot.flash) = (act.fire.clamp(0.0, 1.0), (act.fire - 1.0).max(0.0) / FLASH);
            continue;
        }
        robot.fire = robot.fire.move_towards(burns as u8 as f32, dt / if burns { 1.6 } else { 0.9 });
        robot.flash *= (-3.5 * dt).exp();
    }
}

/// How bright the coals are: they breathe a little, flare up when hit, and hardly glimmer when the fire is out.
fn ember(fire: f32, flash: f32, t: f32) -> f32 {
    // Three slow waves that never meet the same way twice, so that nobody can count along.
    let breath = 0.80 + 0.11 * (t * 0.83).sin() + 0.06 * (t * 2.17 + 1.0).sin() + 0.03 * (t * 5.3 + 2.0).sin();
    (0.015 + 0.985 * fire * fire) * breath + FLASH * flash
}

fn glow(time: Res<Time>, mut painted: ResMut<Assets<Painted>>, eye: Query<&GlobalTransform, With<PlayerCamera>>, mut lights: Query<&mut PointLight>, mut robots: Query<&mut Robot>) {
    let Ok(eye) = eye.single() else { return };
    for mut robot in &mut robots {
        if robot.shown >= 0.0 && robot.acts.is_none() && eye.translation().distance(robot.stands.translation) > ASLEEP {
            continue;
        }
        let now = ember(robot.fire, robot.flash, time.elapsed_secs_wrapped() + robot.own as f32);
        // A changed paint is sent to the card anew.
        if (robot.shown - now).abs() < 0.03 {
            continue;
        }
        robot.shown = now;
        if let Ok(mut light) = lights.get_mut(robot.shine) {
            light.intensity = SHINE * now;
        }
        if let Some(mut paint) = robot.ember.as_ref().and_then(|p| painted.get_mut(p)) {
            paint.base.emissive = LinearRgba::rgb(1.0, 1.0, 1.0) * (EMBER * now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::motion::tests::{TICK, world};

    /// As in the model.
    fn rest() -> [Vec3; MANY] {
        let mut rest = [Vec3::new(0.0, 1.4, 0.0); MANY];
        rest[HIPS] = Vec3::new(0.0, 0.945, 0.1);
        for (side, [thigh, shin, foot]) in [-1.0, 1.0].into_iter().zip(LEGS) {
            rest[thigh] = Vec3::new(0.165 * side, 0.845, 0.09);
            rest[shin] = Vec3::new(0.215 * side, 0.49, -0.085);
            rest[foot] = Vec3::new(0.225 * side, 0.105, 0.06);
        }
        rest
    }

    #[test]
    fn whatever_a_part_hangs_on_comes_before_it() {
        for (i, link) in LINKS.iter().enumerate().skip(1) {
            assert!(link.1 < i, "{}", link.0);
        }
        assert_eq!(LINKS[LEGS[1][2]].0, "Foot_R");
        assert!(hangs_on(14, 12) && hangs_on(DOOR, CHEST) && !hangs_on(HEAD, 9) && !hangs_on(CHEST, HEAD));
    }

    #[test]
    fn at_rest_everything_is_where_the_model_has_it() {
        let rest = rest();
        for (at, was) in pose(&rest, |_| Vec3::ZERO, Vec3::ZERO).iter().zip(rest) {
            assert!(at.translation.distance(was) < 1e-3, "{} {was}", at.translation);
            assert!(at.rotation.angle_between(Quat::IDENTITY) < 0.01);
        }
    }

    #[test]
    fn pushed_aside_it_bends_its_knees_and_keeps_its_feet() {
        let rest = rest();
        for off in [Vec3::new(0.13, -0.16, 0.13), Vec3::new(-0.13, 0.03, -0.13), Vec3::new(0.0, -0.16, 0.0)] {
            let at = pose(&rest, |_| Vec3::ZERO, off);
            for [thigh, shin, foot] in LEGS {
                assert!(at[foot].translation.distance(rest[foot]) < 1e-4);
                let bone = at[thigh].translation.distance(at[shin].translation);
                assert!((bone - rest[thigh].distance(rest[shin])).abs() < 1e-3);
                // The shin reaches the ankle, or nearly, when the leg is as long as it gets.
                let ankle = at[shin].transform_point(rest[foot] - rest[shin]);
                assert!(ankle.distance(rest[foot]) < 0.03, "{off}: {}", ankle.distance(rest[foot]));
                assert!(at[shin].translation.z < at[thigh].translation.z.max(rest[foot].z), "the knee goes forward");
            }
        }
    }

    #[test]
    fn it_comes_back_from_the_feet_up() {
        for [thigh, shin, foot] in LEGS {
            assert!(turn_of(foot) < turn_of(shin) && turn_of(shin) < turn_of(thigh) && turn_of(thigh) < turn_of(HIPS));
        }
        for part in 1..LEGS[0][0] {
            assert!(turn_of(part) > turn_of(LINKS[part].1), "{}", LINKS[part].0);
        }
    }

    #[test]
    fn the_fire_flares_when_hit_and_goes_out() {
        assert!(ember(1.0, 1.0, 3.0) > 3.0 * ember(1.0, 0.0, 3.0));
        assert!(ember(0.0, 0.0, 3.0) < 0.03);
    }

    /// One robot on a floor, of the real model's joints but with small boxes for bodies, and an eye beside it.
    fn yard() -> (App, Entity) {
        let mut app = world([]);
        app.add_message::<Struck>().add_message::<Burst>().add_message::<ToUi>().init_resource::<Practice>().init_resource::<Switches>();
        app.add_systems(FixedUpdate, (hit, mend, step).chain());
        app.world_mut().spawn((PlayerCamera::default(), Transform::from_xyz(0.0, 1.7, -4.0)));
        let mut rest = rest();
        for (part, at) in [(CHEST, [0.0, 0.945, 0.1]), (HEAD, [0.0, 1.505, -0.02]), (FURNACE, [0.0, 1.285, -0.015]), (DOOR, [-0.08, 1.29, -0.196]), (9, [-0.365, 1.53, -0.02]), (10, [-0.405, 1.155, 0.03]), (11, [-0.375, 0.8, -0.165])] {
            rest[part] = at.into();
        }
        let robot = app.world_mut().spawn_empty().id();
        let at = pose(&rest, |_| Vec3::ZERO, Vec3::ZERO);
        let parts: Vec<Member> = (0..MANY)
            .map(|part| {
                let body = (Belongs { robot, part }, at[part], RigidBody::Kinematic, Collider::cuboid(0.12, 0.2, 0.12), ColliderDensity(1500.0), standing());
                Member { body: app.world_mut().spawn(body).id(), hold: Hold::Fast, hurt: 0.0, bend: Vec3::ZERO, speed: Vec3::ZERO }
            })
            .collect();
        let whole = Robot { stands: Transform::IDENTITY, parts, joints: vec![], rest, off: Vec3::ZERO, pace: Vec3::ZERO, looks: Vec2::ZERO, quiet: 100.0, fallen: false, ember: None, shine: Entity::PLACEHOLDER, fire: 1.0, flash: 0.0, shown: -1.0, own: 1, turns: false, acts: None };
        app.world_mut().entity_mut(robot).insert(whole);
        app.update();
        (app, robot)
    }

    fn after(app: &mut App, seconds: f32) {
        for _ in 0..(seconds / TICK.as_secs_f32()) as usize {
            app.update();
        }
    }

    fn order(app: &mut App, what: &str) {
        app.world_mut().resource_mut::<Practice>().0 = Some(what.into());
    }

    fn off(app: &App, robot: Entity) -> Vec<&'static str> {
        app.world().get::<Robot>(robot).unwrap().parts.iter().zip(&LINKS).filter(|(p, _)| p.hold != Hold::Fast).map(|(_, l)| l.0).collect()
    }

    /// The lowest and the farthest from the middle that any part lies.
    fn heap(app: &App, robot: Entity) -> (f32, f32) {
        let parts = &app.world().get::<Robot>(robot).unwrap().parts;
        let at: Vec<Vec3> = parts.iter().map(|p| app.world().get::<Transform>(p.body).unwrap().translation).collect();
        assert!(at.iter().all(|p| p.is_finite()));
        (at.iter().map(|p| p.y).fold(f32::MAX, f32::min), at.iter().map(|p| p.xz().length()).fold(0.0, f32::max))
    }

    #[test]
    fn a_push_only_makes_it_stagger() {
        let (mut app, robot) = yard();
        order(&mut app, "push");
        after(&mut app, 0.15);
        let (bent, off_) = { let r = app.world().get::<Robot>(robot).unwrap(); (r.parts[CHEST].bend.length(), r.off.length()) };
        assert!(bent > 0.05 && bent < 0.9 && off_ > 0.01, "{bent} {off_}");
        after(&mut app, 4.0);
        assert!(off(&app, robot).is_empty());
        assert!(app.world().get::<Robot>(robot).unwrap().parts[CHEST].bend.length() < 0.02, "and it stands still again");
    }

    #[test]
    fn an_arm_comes_off_whole_and_goes_back() {
        let (mut app, robot) = yard();
        order(&mut app, "arm");
        after(&mut app, 0.1);
        assert_eq!(off(&app, robot), ["UpperArm_L", "Forearm_L", "Hand_L"]);
        after(&mut app, 3.0);
        let (low, far) = heap(&app, robot);
        assert!(low > -0.02 && far < 6.0, "{low} {far}");
        // Its elbow holds.
        let at = |part: usize| app.world().get::<Transform>(app.world().get::<Robot>(robot).unwrap().parts[part].body).unwrap().translation;
        let elbow = at(9).distance(at(10));
        let hand = at(10).distance(at(11));
        assert!((elbow - 0.38).abs() < 0.06 && (hand - 0.41).abs() < 0.06, "{elbow} {hand}");
        after(&mut app, LACKS);
        assert!(off(&app, robot).is_empty(), "{:?}", off(&app, robot));
    }

    #[test]
    fn with_its_fire_out_it_falls_and_gets_up() {
        let (mut app, robot) = yard();
        order(&mut app, "furnace");
        after(&mut app, 3.0);
        assert_eq!(off(&app, robot).len(), MANY);
        assert!(app.world().get::<Robot>(robot).unwrap().fire < 0.01);
        let (low, far) = heap(&app, robot);
        let lie: Vec<_> = app.world().get::<Robot>(robot).unwrap().parts.iter().zip(&LINKS).map(|(p, l)| (l.0, app.world().get::<Transform>(p.body).unwrap().translation.round())).collect();
        assert!(low > -0.02 && far < 6.0, "{low} {far} {lie:?}");
        after(&mut app, LIES + 5.0);
        assert!(off(&app, robot).is_empty(), "{:?}", off(&app, robot));
        let robot = app.world().get::<Robot>(robot).unwrap();
        assert!(!robot.fallen && robot.fire > 0.5 && robot.joints.is_empty());
        let head = app.world().get::<Transform>(robot.parts[HEAD].body).unwrap().translation;
        assert!(head.distance(robot.rest[HEAD]) < 0.05, "{head}");
    }
}
