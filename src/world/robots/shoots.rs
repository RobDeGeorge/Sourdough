//! The robots shoot back (note 128). Peaceful until struck, or until all are told to on the Dev page. Then the right arm comes
//! up and follows whoever plays, stands still while the muzzle glows, and lets go of a bolt that flies where one stood when the
//! glow began: a step aside is enough. The first and every second one go past on purpose. Nothing here throws dice but for a small scatter. Switch `robots_shoot`.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::{Belongs, CHEST, Hold, Robot};
use crate::dev::{DevList, Tool};
use crate::feel::Feel;
use crate::health::{Down, Health};
use crate::messages::{ToGame, ToUi};
use crate::player::motion::Motion;
use crate::player::{MoveMode, Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::{Switches, switched_on};
use crate::world::hearing::{happens, of_a_gun};
use crate::world::painted::Painted;
use crate::world::shots::{Faces, Lit, Sort};
use crate::world::{rifle, shots};

/// The right arm: shoulder, elbow, hand.
pub(super) const ARM: [usize; 3] = [12, 13, 14];
/// Seconds: the arm comes up, and it aims.
const LIFTS: f32 = 0.6;
const AIMS: f32 = 0.5;
/// How quickly the aim follows, a second.
const FOLLOWS: f32 = 7.0;
/// Left alone for so long, or so far away, it is peaceful again.
const ANGRY: f32 = 20.0;
const REACH: f32 = 40.0;
/// So many at most have the arm up, and so many seconds lie between two shots.
const AT_ONCE: usize = 3;
const BETWEEN: f32 = 0.4;
/// Seconds after all were told to, before the first of them stirs.
pub(super) const WARNED: f32 = 2.0;
/// Radians the bolt goes astray at most.
const ASTRAY: f32 = 0.026;
/// Metres by which one goes past that is meant to.
const BESIDE: f32 = 0.9;
/// From the hand's joint to the muzzle.
const MUZZLE: f32 = 0.42;
/// Metres from which the pistol cannot be made out.
const FAR: f32 = 45.0;
const RED: LinearRgba = LinearRgba::rgb(1.0, 0.10, 0.045);

/// How one shot goes on, each with the seconds it has lasted.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    /// The second number: so long until the next.
    Rests(f32, f32),
    Lifts(f32),
    Aims(f32),
    /// The aim stands still from here on.
    Warns(f32),
}

pub(super) struct Fight {
    /// Seconds for which it is still angry.
    angry: f32,
    does: Does,
    /// 0 the arm hangs, 1 it points.
    raised: f32,
    /// What it points at, in the world.
    at: Vec3,
    /// Shots since it woke.
    shots: u32,
}

impl Default for Fight {
    fn default() -> Self {
        Self { angry: 0.0, does: Does::Rests(0.0, 0.3), raised: 0.0, at: Vec3::ZERO, shots: 0 }
    }
}

impl Fight {
    pub(super) fn struck(&mut self) {
        if self.angry <= 0.0 {
            self.shots = 0;
        }
        self.angry = ANGRY;
    }

    /// Where the next bolt goes, `side` being -1 or 1. The first after it woke and every second one from then on go past on
    /// purpose, near enough to be seen and heard.
    fn next(&mut self, muzzle: Vec3, side: f32, astray: Vec3) -> Vec3 {
        self.shots += 1;
        let way = (self.at - muzzle).normalize_or_zero();
        if self.shots % 2 == 1 {
            (self.at + way.cross(Vec3::Y).normalize_or(Vec3::X) * side * BESIDE - muzzle).normalize_or_zero()
        } else {
            way + astray
        }
    }

    pub(super) fn awake(&self) -> bool {
        self.angry > 0.0 || self.raised > 0.0
    }

    pub(super) fn angry(&self) -> bool {
        self.angry > 0.0
    }

    pub(super) fn arm_is_up(&self) -> bool {
        !matches!(self.does, Does::Rests(..))
    }

    /// 0 to 1 while it warns.
    fn glows(&self, warns: f32) -> f32 {
        if let Does::Warns(t) = self.does { (t / warns.max(0.05)).clamp(0.05, 1.0) } else { 0.0 }
    }

    /// The turn of the upper arm that lets the whole arm point there; `hangs` is the way from shoulder to hand at rest, `to` the
    /// one from the shoulder to what it points at, both as the chest sees them.
    pub(super) fn turn(&self, hangs: Vec3, to: Vec3) -> Vec3 {
        if self.raised <= 0.0 {
            return Vec3::ZERO;
        }
        let k = self.raised * self.raised * (3.0 - 2.0 * self.raised);
        Quat::from_rotation_arc(hangs.normalize_or(Vec3::NEG_Y), to.normalize_or(Vec3::NEG_Z)).to_scaled_axis() * k
    }

    pub(super) fn aims_at(&self) -> Vec3 {
        self.at
    }

    /// One tick on; `sees` is where whoever it sees has the chest, `may` whether it is its turn, `rests` how long it will rest.
    /// True when it shoots.
    fn go_on(&mut self, dt: f32, sees: Option<Vec3>, may: bool, warns: f32, rests: f32) -> bool {
        self.angry = (self.angry - dt).max(0.0);
        let sees = sees.filter(|_| self.angry > 0.0);
        let down = Does::Rests(0.0, 0.5);
        self.does = match self.does {
            Does::Rests(t, long) => match sees {
                Some(at) if t >= long && may => {
                    if self.raised == 0.0 {
                        self.at = at;
                    }
                    Does::Lifts(0.0)
                }
                _ => Does::Rests(t + dt, long),
            },
            // What it has begun to warn of it does, whether it still sees anybody or not.
            Does::Warns(t) if t + dt >= warns => {
                self.does = Does::Rests(0.0, rests);
                return true;
            }
            Does::Warns(t) => Does::Warns(t + dt),
            _ if sees.is_none() => down,
            Does::Lifts(t) if self.raised >= 1.0 && t >= 0.1 => Does::Aims(0.0),
            Does::Lifts(t) => Does::Lifts(t + dt),
            Does::Aims(t) if t >= AIMS && may => Does::Warns(0.0),
            Does::Aims(t) => Does::Aims(t + dt),
        };
        if let (Some(at), Does::Lifts(_) | Does::Aims(_)) = (sees, self.does) {
            self.at += (at - self.at) * (1.0 - (-FOLLOWS * dt).exp());
        }
        // Between two shots the arm stays where it is, for as long as there is somebody.
        let up = self.arm_is_up() || (sees.is_some() && self.raised > 0.0);
        self.raised = (self.raised + if up { dt } else { -dt } / LIFTS).clamp(0.0, 1.0);
        false
    }

    /// Down at once: the arm is off, or all of it lies there.
    fn drop(&mut self) {
        (self.does, self.raised) = (Does::Rests(0.0, 1.0), 0.0);
    }
}

/// All of them, whether struck or not.
#[derive(Resource, Default)]
pub struct Rising(pub bool);

/// Seconds since any of them last began to warn.
#[derive(Resource, Default)]
struct Since(f32);

/// The robots' own iron, from their file (`stand`): the pistol's file has no paint.
#[derive(Resource)]
pub(super) struct Iron(pub Handle<Painted>);

/// Made with the robots' toolkit, `models/robot-pistol/pistol.py`: +y runs to the muzzle, +z is its upper side.
const PISTOL: &str = "things/robot-pistol.glb";

#[derive(Resource)]
struct Pistol {
    file: Handle<Gltf>,
    halo: Handle<StandardMaterial>,
    core: Handle<StandardMaterial>,
}

/// What its pistol glows with.
#[derive(Component)]
struct Armed {
    glow: Entity,
}

#[derive(Component)]
struct Glow;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Rising>()
        .init_resource::<Since>()
        .dev_list("Robots", |_| {
            vec![Tool::moved(
                "Robots Fight Back",
                "All robots within 40 metres shoot at you, whether you hit them or not. Off, only one that you have hit does, for 20 seconds.\n\nWhen the muzzle glows, step aside.",
                |w| if w.resource::<Rising>().0 { "on" } else { "off" }.into(),
                |w, _| {
                    let mut rising = w.resource_mut::<Rising>();
                    rising.0 = !rising.0;
                },
            )]
        })
        .add_systems(OnEnter(AppState::Building), kit)
        .add_systems(Update, asked)
        .add_systems(Update, arm.run_if(in_state(AppState::Playing)).run_if(switched_on("robots_shoot")).run_if(resource_exists::<Pistol>))
        .add_systems(FixedUpdate, fight.after(super::hit).before(super::step).run_if(in_state(AppState::Playing)).run_if(switched_on("robots_shoot")).run_if(resource_exists::<Pistol>));
}

fn asked(mut asks: MessageReader<ToGame>, mut rising: ResMut<Rising>) {
    if let Some(fight) = asks.read().filter_map(|a| if let ToGame::Robots { fight } = a { Some(*fight) } else { None }).last() {
        rising.0 = fight;
    }
}

fn kit(mut commands: Commands, assets: Res<AssetServer>, mut looks: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Pistol {
        file: assets.load(PISTOL),
        halo: looks.add(shots::glow_paint(&mut images, RED, 6_000.0)),
        core: looks.add(shots::glow_paint(&mut images, LinearRgba::rgb(1.0, 0.72, 0.60), 30_000.0)),
    });
}

/// How it lies in the claw: its muzzle along the arm, its sight to the front, which is above once the arm points.
fn lies(along: Vec3) -> Quat {
    let up = Vec3::NEG_Z.reject_from_normalized(along).normalize_or(Vec3::Y);
    Quat::from_mat3(&Mat3::from_cols(along.cross(up), along, up))
}

/// The pistol along the arm, and at its end what glows: it turns its face to the eye, so that it is seen from every side,
/// and the nearest one lights up the dark.
fn arm(mut commands: Commands, kit: Res<Pistol>, iron: Option<Res<Iron>>, shots: Res<shots::Kit>, (gltfs, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfMesh>>), new: Query<(Entity, &Robot), Without<Armed>>) {
    let (Some(iron), Some(file)) = (iron, gltfs.get(&kit.file)) else { return };
    let mesh = |name: &str| file.named_meshes.get(name).and_then(|m| shapes.get(m)).and_then(|m| m.primitives.first()).map(|p| p.mesh.clone());
    for (robot, its) in &new {
        let along = its.hangs();
        let hand = its.parts[ARM[2]].body;
        for (name, seen) in [("Pistol", VisibilityRange::abrupt(0.0, super::PLAIN)), ("Pistol_Far", VisibilityRange::abrupt(super::PLAIN, FAR))] {
            if let Some(mesh) = mesh(name) {
                commands.spawn((Name::new("Robot_Pistol"), Mesh3d(mesh), MeshMaterial3d(iron.0.clone()), Transform::from_rotation(lies(along)), seen, ChildOf(hand)));
            }
        }
        let glow = commands
            .spawn((
                Glow,
                Transform::from_translation(along * MUZZLE).with_scale(Vec3::splat(0.01)),
                Visibility::Hidden,
                Lit { sort: Sort::Muzzle, colour: RED, lumens: 0.0 },
                ChildOf(hand),
            ))
            .with_children(|on| {
                for (paint, wide) in [(&kit.core, 1.6), (&kit.halo, 4.0)] {
                    on.spawn((Faces::Round, Mesh3d(shots.sheet.clone()), MeshMaterial3d(paint.clone()), Transform::from_scale(Vec3::new(wide, wide, 1.0)), NotShadowCaster));
                }
            })
            .id();
        commands.entity(robot).insert(Armed { glow });
    }
}

/// Whether nothing stands between.
fn sees(space: &SpatialQuery, from: Vec3, to: Vec3, whom: Entity, filter: &SpatialQueryFilter) -> bool {
    let Ok((way, far)) = Dir3::new_and_length(to - from) else { return true };
    space.cast_ray(from, way, far + 0.5, true, filter).is_some_and(|hit| hit.entity == whom)
}

fn fight(
    mut commands: Commands,
    (time, feel, kit, mut rising, switches): (Res<Time>, Res<Feel>, Res<shots::Kit>, ResMut<Rising>, Res<Switches>),
    (mut since, mut risen): (ResMut<Since>, Local<f32>),
    mut downs: MessageReader<Down>,
    space: SpatialQuery,
    player: Single<(Entity, &Motion, &MoveMode, Option<&Health>), With<Player>>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Belongs>, Without<Glow>)>,
    bodies: Query<&Transform, (With<Belongs>, Without<Glow>)>,
    mut robots: Query<(&mut Robot, &Armed)>,
    mut glows: Query<(&mut Transform, &mut Visibility, &mut Lit), With<Glow>>,
    mut ui: MessageWriter<ToUi>,
) {
    let (me, motion, mode, health) = *player;
    let dt = time.delta_secs();
    since.0 += dt;
    // Whoever has just gone down has peace, wherever they wake up: the lever goes up too, or they would be shot at again and again.
    let over = downs.read().count() > 0;
    if over && rising.0 {
        rising.0 = false;
    }
    // Told to be peaceful again, they are so at once.
    let calmed = !rising.0 && *risen > 0.0;
    *risen = if rising.0 { *risen + dt } else { 0.0 };
    let there = *mode != MoveMode::Fly && health.is_none_or(|h| !h.spared);
    let (warns, rests) = (feel.get("robots.warns", 0.4), feel.get("robots.rests", 2.0));
    let mut up = robots.iter().filter(|(r, _)| r.fight.arm_is_up()).count();
    for (mut robot, armed) in &mut robots {
        let robot = &mut *robot;
        let far = robot.stands.translation.distance(motion.pos);
        if over || calmed || far > REACH {
            robot.fight.angry = 0.0;
        } else if *risen > WARNED {
            robot.fight.struck();
        }
        if !robot.fight.awake() {
            continue;
        }
        let whole = !robot.fallen && robot.fire > 0.5 && ARM.iter().chain(&[CHEST]).all(|p| robot.parts[*p].hold == Hold::Fast);
        let had = robot.fight.does;
        let mut shoots = false;
        if whole {
            let filter = SpatialQueryFilter::from_excluded_entities(robot.parts.iter().map(|p| p.body));
            let shoulder = robot.stands.transform_point(robot.rest[ARM[0]]);
            let ahead = robot.stands.rotation.inverse() * (motion.pos - shoulder);
            let walks = robot.walk.as_ref().is_some_and(super::walk::Walk::moving);
            let seen = (there && !walks && ahead.z < -0.3 * ahead.length() && sees(&space, shoulder, motion.pos, me, &filter)).then_some(motion.pos);
            // To raise the arm there must be room among them; to warn, some time since the last.
            let may = if robot.fight.arm_is_up() { since.0 >= BETWEEN } else { up < AT_ONCE };
            let rest = rests * (0.75 + 0.5 * robot.rand());
            // Stiff with cold, all of it takes longer: arm, aim and warning.
            shoots = robot.fight.go_on(dt * robot.quick(), seen, may, warns, rest);
            match (had, robot.fight.does) {
                (Does::Rests(..), Does::Lifts(_)) => {
                    up += 1;
                    // Heard before it is seen.
                    ui.write(happens(&camera, "joint", shoulder, 0.6, 9.0));
                }
                (Does::Aims(_), Does::Warns(_)) => {
                    since.0 = 0.0;
                    // It fills, for as long as it glows.
                    let muzzle = bodies.get(robot.parts[ARM[2]].body).map_or(shoulder, |hand| hand.transform_point(robot.hangs() * MUZZLE));
                    ui.write(happens(&camera, "robot_charge", muzzle, 1.0, 16.0));
                }
                _ => {}
            }
            if shoots && let Ok(hand) = bodies.get(robot.parts[ARM[2]].body) {
                let muzzle = hand.transform_point(robot.hangs() * MUZZLE);
                let astray = Vec3::new(robot.rand() - 0.5, robot.rand() - 0.5, robot.rand() - 0.5) * 2.0 * ASTRAY;
                let side = if robot.rand() < 0.5 { -1.0 } else { 1.0 };
                let way = robot.fight.next(muzzle, side, astray);
                if let Ok(way) = Dir3::new(way) {
                    kit.fire(&mut commands, &feel, shots::What::RobotBolt, muzzle, way, filter);
                }
                rifle::flash(&mut commands, muzzle, 60_000.0, RED);
                ui.write(of_a_gun(&switches, &camera, "laser", muzzle, 0.5, (0.8, default())));
                // The arm is thrown up a little.
                robot.parts[ARM[0]].speed += Vec3::X * 1.6;
            }
        } else {
            robot.fight.drop();
        }
        if let Ok((mut at, mut seen, mut light)) = glows.get_mut(armed.glow) {
            let much = if shoots { 0.0 } else { robot.fight.glows(warns) };
            seen.set_if_neq(if much > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
            light.lumens = 40_000.0 * much * much;
            if much > 0.0 {
                at.scale = Vec3::splat(0.03 + 0.07 * much);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::motion::tests::{block, world};
    use bevy::ecs::system::RunSystemOnce;

    const DT: f32 = 1.0 / 64.0;

    /// Seconds until it shoots, and where it points then, for somebody who walks like that.
    fn shot(fight: &mut Fight, walks: impl Fn(f32) -> Option<Vec3>) -> Option<(f32, Vec3)> {
        (0..640).map(|i| i as f32 * DT).find_map(|t| fight.go_on(DT, walks(t), true, 0.4, 2.0).then_some((t, fight.at)))
    }

    #[test]
    fn it_is_peaceful_until_struck_and_again_after_a_while() {
        let here = Some(Vec3::new(0.0, 1.0, -10.0));
        let mut fight = Fight::default();
        assert_eq!(shot(&mut fight, |_| here), None);
        fight.struck();
        let (after, _) = shot(&mut fight, |_| here).unwrap();
        assert!(after > 1.4 && after < 2.2, "{after}");
        (0..(ANGRY / DT) as usize + 64).for_each(|_| _ = fight.go_on(DT, here, true, 0.4, 2.0));
        assert!(!fight.awake() && shot(&mut fight, |_| here).is_none());
    }

    #[test]
    fn whoever_stands_is_hit_and_whoever_steps_aside_is_not() {
        // From ten metres, a body 0.3 thick to each side.
        let flies = 10.0 / 22.0;
        for (pace, hit) in [(0.0, true), (4.6, false), (8.4, false)] {
            let mut fight = Fight::default();
            fight.struck();
            let walks = |t: f32| Vec3::new(pace * t, 1.0, -10.0);
            let (t, at) = shot(&mut fight, |t| Some(walks(t))).unwrap();
            assert_eq!((walks(t + flies).x - at.x).abs() < 0.3, hit, "at {pace} m/s: {at} and {}", walks(t + flies));
        }
        // One step within the glow and the flight, begun a quarter of a second after the glow.
        assert!(4.6 * (0.4 + flies - 0.25) > 1.0);
    }

    #[test]
    fn whoever_hides_before_the_glow_is_left_alone() {
        let mut fight = Fight::default();
        fight.struck();
        assert_eq!(shot(&mut fight, |t| (t < 0.9).then_some(Vec3::NEG_Z * 10.0)), None);
        assert_eq!(fight.raised, 0.0);
    }

    #[test]
    fn the_arm_points_where_it_should() {
        let fight = Fight { raised: 1.0, ..default() };
        let hangs = Vec3::new(0.1, -1.0, -0.1);
        for to in [Vec3::new(0.0, 0.0, -10.0), Vec3::new(5.0, 2.0, -5.0), Vec3::new(-6.0, -1.0, -3.0)] {
            let points = Quat::from_scaled_axis(fight.turn(hangs, to)) * hangs.normalize();
            assert!(points.angle_between(to) < 0.01, "{points} {to}");
        }
    }

    #[test]
    fn the_first_after_waking_and_every_second_go_past() {
        let muzzle = Vec3::new(0.0, 1.4, 0.0);
        for at in [Vec3::new(2.0, 1.0, 0.5), Vec3::new(-9.0, 1.2, 4.0), Vec3::new(0.0, 3.0, -30.0)] {
            let mut fight = Fight { at, ..default() };
            fight.struck();
            let mut past = |fight: &mut Fight, side| {
                let way = fight.next(muzzle, side, Vec3::ZERO).normalize();
                (at - muzzle).reject_from_normalized(way).length()
            };
            for side in [-1.0, 1.0, 1.0] {
                let far = past(&mut fight, side);
                assert!((0.6..1.5).contains(&far), "{far} m past, heard and seen but not felt");
                assert!(past(&mut fight, side) < 0.01);
            }
            // Struck again while it is awake, it does not begin anew; calmed down and woken, it does.
            fight.struck();
            assert_eq!(fight.shots, 6);
            fight.angry = 0.0;
            fight.struck();
            assert_eq!(fight.shots, 0);
        }
    }

    #[test]
    fn the_pistol_points_along_the_arm_with_its_sight_above() {
        let along = Vec3::new(0.01, -0.73, -0.145).normalize();
        let lies = lies(along);
        assert!((lies * Vec3::Y).distance(along) < 1e-4);
        // The arm comes up to the front: what hung down points ahead.
        let raised = Quat::from_rotation_arc(along, Vec3::NEG_Z);
        assert!((raised * lies * Vec3::Z).y > 0.95, "{}", raised * lies * Vec3::Z);
    }

    #[test]
    fn it_does_not_see_through_a_wall() {
        for (wall, seen) in [(false, true), (true, false)] {
            let mut solid = vec![block(Vec3::new(0.6, 1.8, 0.6), Vec3::new(0.0, 0.9, -10.0))];
            if wall {
                solid.push(block(Vec3::new(4.0, 3.0, 0.1), Vec3::new(0.0, 1.5, -5.0)));
            }
            let mut app = world(solid);
            let got = app
                .world_mut()
                .run_system_once(|space: SpatialQuery| {
                    let to = Vec3::new(0.0, 1.0, -10.0);
                    let whom = space.cast_ray(Vec3::new(0.0, 1.0, -20.0), Dir3::Z, 20.0, true, &default()).unwrap().entity;
                    sees(&space, Vec3::new(0.0, 1.4, 0.0), to, whom, &default())
                })
                .unwrap();
            assert_eq!(got, seen);
        }
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(arm).initialize(&mut world);
        _ = IntoSystem::into_system(fight).initialize(&mut world);
        _ = IntoSystem::into_system(crate::world::robots::step).initialize(&mut world);
    }
}
