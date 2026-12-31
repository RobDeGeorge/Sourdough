//! The cannon on the hill (note 131): climb in at the mouth, turn and raise it by looking round, hold the left button for more
//! powder, let go, and after a short fuse one flies. E or a jump climbs out again. A flight out of it never hurts:
//! `Soft` in `player/harm.rs`. Of plain shapes for now, till the feeling is right. Switch `cannon`.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::f32::consts::TAU;

use super::hearing::happens;
use super::in_hand::{dark_wood, paint};
use super::layers::Layer;
use super::origin::{Origin, Shifted};
use super::painted::{Kind, Painted};
use super::tiles::{Firm, Land, Plan, Raw};
use super::water::Sea;
use super::{Burst, Dust, pseudo_rand, rifle, seats, ship};
use crate::area::{CurrentArea, InArea};
use crate::feel::Feel;
use crate::interaction::{Claimed, Noticing};
use crate::messages::{ToGame, ToUi};
use crate::player::harm::Soft;
use crate::player::motion::{HALF_HEIGHT, Motion};
use crate::player::swim::Swim;
use crate::player::{CameraSystems, EYE_HEIGHT, MoveMode, MoveSystems, Outlook, Player, PlayerCamera, PlayerIntent};
use crate::switches::Switches;

/// x and z on the hill, and what it looks towards at first: inland, where one comes down on land with any powder, up to 238 m off.
/// Whoever wants the sea or the lighthouse turns it.
/// The owner pointed at the rim, 2.7 m from here: there the hill falls away, and nobody would reach the mouth.
const HERE: Vec2 = Vec2::new(-62.6, 147.6);
const AHEAD: Vec2 = Vec2::new(0.97, -0.26);
/// The barrel turns about a point so high; it reaches so far ahead of that, and so far back.
const HIGH: f32 = 1.5;
const LONG: f32 = 2.3;
const BACK: f32 = 1.0;
const BORE: f32 = 0.42;
/// How deep in the barrel the eye is, and how far before the mouth one is when the flight begins.
const DEEP: f32 = 0.55;
const BEFORE: f32 = 1.5;
/// Radians: as low as it lies when nobody is in it, and as steep as it goes.
const LOW: f32 = 0.07;
const STEEP: f32 = 1.13;
/// Radians a second, for something heavy on a good bearing.
const TURNS: f32 = 1.1;
/// Seconds to climb in or out, until all the powder is in, and for the fuse.
const CLIMBS: f32 = 0.9;
const FILLS: f32 = 1.6;
const FUSE: f32 = 0.8;
/// From so near one climbs in, in metres from under the mouth, or from the middle of it all; and its feet are so far below the barrel.
const NEAR: f32 = 1.9;
const ROUND: f32 = 2.8;
const BELOW: f32 = 3.0;
/// Metres a second with hardly any powder, and with all of it.
const SPEEDS: [f32; 2] = [20.0, 62.0];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Waits,
    /// Somebody climbs in, from there, so many seconds.
    Enters(Vec3, f32),
    /// Somebody is in it, with so much powder, 0 to 1.
    Holds(f32),
    Burns(f32, f32),
    Leaves(Vec3, f32),
}

#[derive(Component, Clone, Copy)]
struct Cannon {
    /// The point the barrel turns about.
    at: Vec3,
    /// Round, and up.
    aims: Vec2,
    does: Does,
    /// Where whoever is in it stood, to climb out to.
    came: Vec3,
    /// 1 when it has just been fired: how far the barrel has run back, and how much the view shakes.
    kicked: f32,
    carriage: Entity,
    barrel: Entity,
}

impl Cannon {
    fn turn(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.aims.x, self.aims.y, 0.0)
    }

    fn way(&self) -> Vec3 {
        self.turn() * Vec3::NEG_Z
    }

    fn mouth(&self) -> Vec3 {
        self.at + self.way() * LONG
    }

    /// The middle of whoever is in it: their eye looks out of the barrel.
    fn inside(&self) -> Vec3 {
        self.at + self.way() * (LONG - DEEP) + Vec3::Y * (HALF_HEIGHT - EYE_HEIGHT)
    }

    /// From there to before its mouth, `t` going from 0 to 1: in a bow round the side one comes from, for the straight way may lead through
    /// the barrel.
    fn round(&self, from: Vec3, t: f32) -> Vec3 {
        let (way, to) = (self.way(), Vec3::Y * (HALF_HEIGHT - EYE_HEIGHT));
        let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
        let off = (from - self.at).dot(side);
        let ends = self.mouth() + way * 0.4 + to;
        let over = ends + way * 0.5 + side * (3.6 - 1.4 * off.abs()).max(1.4) * if off < 0.0 { -1.0 } else { 1.0 };
        from * (1.0 - t).powi(2) + over * 2.0 * t * (1.0 - t) + ends * t * t
    }

    /// Follows the eyes, as quickly as something so heavy can.
    fn follow(&mut self, look: Vec2, dt: f32) {
        let round = (look.x - self.aims.x + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
        let step = TURNS * dt;
        self.aims.x += (round * 6.0 * dt).clamp(-step, step);
        self.aims.y += ((look.y.clamp(LOW, STEEP) - self.aims.y) * 6.0 * dt).clamp(-step, step);
    }
}

fn speed(powder: f32, most: f32) -> f32 {
    SPEEDS[0] + (most - SPEEDS[0]) * powder.clamp(0.0, 1.0)
}

/// Whoever leaves the mouth that way.
fn flies(cannon: &Cannon, powder: f32, most: f32) -> Motion {
    let mut motion = Motion::standing_at(cannon.mouth() + cannon.way() * BEFORE - Vec3::Y * HALF_HEIGHT);
    (motion.vel, motion.flung) = (cannon.way() * speed(powder, most), true);
    motion
}

/// So near it one may want to climb in.
const ABOUT: f32 = 30.0;

/// Whether it is near, does anything, or somebody still flies from it. After that the eyes come up again for a while: `Eyes::Rising`.
fn matters(time: Res<Time>, cannons: Query<&Cannon>, player: Option<Single<(&Motion, Has<Soft>), With<Player>>>, mut since: Local<f32>) -> bool {
    let (at, soft) = player.map_or((Vec3::INFINITY, false), |p| (p.0.pos, p.1));
    let reason = soft || cannons.iter().any(|c| c.does != Does::Waits || c.kicked > 0.0 || c.at.distance_squared(at) < ABOUT * ABOUT);
    *since = if reason { 0.0 } else { *since + time.delta_secs() };
    *since < RISES + 1.0
}

pub struct CannonPlugin;

impl Plugin for CannonPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, set_up.run_if(resource_exists::<Land>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(
                Update,
                (
                    choose.after(seats::Choosing).before(Noticing),
                    shakes.after(ship::outlook).before(CameraSystems),
                    eyes.before(CameraSystems),
                    landed,
                )
                    .in_set(crate::state::Playing)
                    .run_if(matters),
            )
            .init_resource::<Trials>()
            .add_systems(FixedUpdate, (work, trials).chain().after(MoveSystems).in_set(crate::state::Playing));
    }
}

/// Round about -Z: the outside from the back to the mouth, over its edge and down the bore. Radius, and how far ahead.
fn barrel() -> Mesh {
    let outside = [(0.0, -1.22), (0.11, -1.18), (0.13, -1.10), (0.07, -1.02), (0.30, -0.99), (0.56, -0.90), (0.62, -0.70), (0.62, -0.55), (0.67, -0.52), (0.67, -0.42), (0.61, -0.39), (0.60, 0.40), (0.65, 0.43), (0.65, 0.53), (0.58, 0.56), (0.52, 1.75), (0.56, 1.79), (0.56, 1.87), (0.52, 1.91), (0.53, 2.08), (0.61, 2.20), (0.61, LONG)];
    // One looks out through it from close by, so its edge is round and it is cut into short pieces, each with a shade of its own.
    let edge = (0..=4).map(|k| (k as f32 / 4.0 * TAU / 4.0).sin_cos()).map(|(sin, cos)| (BORE + 0.03 * (1.0 - sin), LONG - 0.03 * (1.0 - cos)));
    let bore: Vec<(f32, f32)> = edge.chain((1..=PIECES).map(|k| (BORE, (LONG - 0.03).lerp(0.2, k as f32 / PIECES as f32)))).chain([(0.0, 0.1)]).collect();
    const PIECES: usize = 24;
    const ROUND: usize = 96;
    let (mut points, mut normals, mut uvs, mut colours) = (vec![], vec![], vec![], vec![]);
    // Every strip has its own points, so that its edges stay edges.
    for pair in outside.windows(2).chain([[outside[21], bore[0]]].iter().map(|p| &p[..])).chain(bore.windows(2)) {
        let within = pair[1].0 <= BORE + 0.03 && pair[1].1 > 0.0;
        let [(r0, a0), (r1, a1)] = [pair[0], pair[1]];
        let out = Vec2::new(a1 - a0, r0 - r1).normalize_or(Vec2::X);
        for i in 0..ROUND {
            let corner = |i: usize, r: f32, a: f32| {
                let turn = i as f32 / ROUND as f32 * TAU;
                let side = Vec3::new(turn.cos(), turn.sin(), 0.0);
                (side * r - Vec3::Z * a, side * out.x - Vec3::Z * out.y, [turn, a])
            };
            let [a, b, c, d] = [corner(i, r0, a0), corner(i + 1, r0, a0), corner(i + 1, r1, a1), corner(i, r1, a1)];
            // Worn along its length by what has gone through it, bright where a ball has scraped.
            let k = ((LONG - a1) / 0.12) as u32;
            let (worn, scraped) = (pseudo_rand(i as u32 * 31 + 5), pseudo_rand(i as u32 * 57 + k / 5 * 13 + 1) > 0.95);
            let shade = |a: f32| {
                if !within {
                    return [1.0; 4];
                }
                let deep = ((LONG - a) / (DEEP * 1.15)).clamp(0.0, 1.0).powf(0.7);
                let light = 1.0_f32.lerp(0.10, deep);
                let c = light * (0.70 + 0.40 * worn) * if scraped { 1.7 } else { 1.0 };
                [c, c, c, light]
            };
            // Counter-clockwise from where its normal points, or one looks through the wall onto the far one.
            for ((p, n, uv), a) in [(a, a0), (c, a1), (b, a0), (a, a0), (d, a1), (c, a1)] {
                colours.push(shade(a));
                points.push(p);
                normals.push(n);
                uvs.push(uv);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
}

fn set_up(
    mut commands: Commands,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (area, switches): (Res<CurrentArea>, Res<Switches>),
    there: Query<(), With<Cannon>>,
    (mut meshes, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>),
) {
    if !there.is_empty() || !area.def.tiles || !switches.on("cannon") {
        return;
    }
    let Some(plan) = plans.get(&land.plan) else { return };
    let Some(ground) = land.spot(plan, &raws, HERE) else { return };
    let off = origin.here(IVec2::ZERO);
    let foot = Vec3::new(HERE.x + off.x, ground.high, HERE.y + off.y);
    let brass = painted.add(paint(&area, Kind::Plain, [0.42, 0.25, 0.085], 0.38, 0.9));
    let dark = painted.add(dark_wood(&area));
    let iron = painted.add(paint(&area, Kind::Plain, [0.05, 0.05, 0.055], 0.6, 0.6));

    let own = || (InArea, Layer::Things);
    // It goes deep enough for the slope.
    commands
        .spawn((own(), Name::new("Cannon_Bed"), Transform::from_translation(foot - Vec3::Y * 0.6), Visibility::default(), RigidBody::Static, Collider::cylinder(1.45, 1.7)))
        .with_children(|on| {
            on.spawn((Mesh3d(meshes.add(Cylinder::new(1.45, 1.7))), MeshMaterial3d(dark.clone())));
            on.spawn((Mesh3d(meshes.add(Cylinder::new(1.38, 0.05))), MeshMaterial3d(iron.clone()), Transform::from_xyz(0.0, 0.86, 0.0)));
        });
    let aims = Vec2::new((-AHEAD.x).atan2(-AHEAD.y), LOW);
    let at = foot + Vec3::Y * HIGH;
    let cheek = Vec3::new(0.16, 1.25, 1.7);
    let carriage = commands
        .spawn((
            own(),
            Name::new("Cannon_Carriage"),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(aims.x)),
            Visibility::default(),
            RigidBody::Kinematic,
            Collider::compound([-1.0, 1.0].map(|side| (Vec3::new(side * 0.78, -0.55, 0.1), Quat::IDENTITY, Collider::cuboid(cheek.x, cheek.y, cheek.z))).to_vec()),
            TransformInterpolation,
        ))
        .with_children(|on| {
            let side = meshes.add(Cuboid::from_size(cheek));
            for x in [-0.78, 0.78] {
                on.spawn((Mesh3d(side.clone()), MeshMaterial3d(dark.clone()), Transform::from_xyz(x, -0.55, 0.1)));
            }
            on.spawn((Mesh3d(meshes.add(Cylinder::new(0.11, 1.84))), MeshMaterial3d(iron.clone()), Transform::from_rotation(Quat::from_rotation_z(TAU / 4.0))));
            on.spawn((Mesh3d(meshes.add(Cuboid::new(1.5, 0.16, 0.24))), MeshMaterial3d(dark.clone()), Transform::from_xyz(0.0, -1.05, 0.75)));
        })
        .id();
    let along = Quat::from_rotation_x(TAU / 4.0);
    let barrel = commands
        .spawn((
            own(),
            Name::new("Cannon_Barrel"),
            Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, aims.x, aims.y, 0.0)),
            Mesh3d(meshes.add(barrel())),
            MeshMaterial3d(brass),
            RigidBody::Kinematic,
            Collider::compound(vec![(Vec3::Z * (BACK - LONG) * 0.5, along, Collider::cylinder(0.6, LONG + BACK))]),
            TransformInterpolation,
        ))
        .id();
    commands.spawn((own(), Name::new("Cannon"), Transform::from_translation(at), Cannon { at, aims, does: Does::Waits, came: Vec3::ZERO, kicked: 0.0, carriage, barrel }));
    info!("the cannon stands at {foot:.1}");
}

/// Whether somebody with their feet there can climb in.
fn reaches(feet: Vec3, at: Vec3, mouth: Vec3) -> bool {
    let below = at.y - feet.y;
    (0.0..BELOW).contains(&below) && (feet.xz().distance(mouth.xz()) < NEAR || feet.xz().distance(at.xz()) < ROUND)
}

/// Climbing in and out, and the powder.
fn choose(
    time: Res<Time>,
    mut intent: ResMut<PlayerIntent>,
    mut claimed: ResMut<Claimed>,
    player: Single<(&Motion, &mut MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut cannons: Query<&mut Cannon>,
    mut ui: MessageWriter<ToUi>,
) {
    let (motion, mut mode) = player.into_inner();
    for mut cannon in &mut cannons {
        let feet = motion.feet();
        match cannon.does {
            Does::Waits if *mode == MoveMode::Walk && motion.ground.is_some() && !claimed.0 => {
                let mouth = cannon.mouth();
                if reaches(feet, cannon.at, mouth) {
                    claimed.0 = true;
                    if std::mem::take(&mut intent.interact) {
                        *mode = MoveMode::Barrel;
                        cannon.does = Does::Enters(motion.pos, 0.0);
                        cannon.came = motion.pos;
                        // Facing out of it, as one will sit there.
                        intent.yaw = cannon.aims.x;
                        ui.write(happens(&camera, "joint", mouth, 0.5, 9.0));
                    }
                }
            }
            Does::Holds(powder) => {
                claimed.0 = true;
                if std::mem::take(&mut intent.interact) || std::mem::take(&mut intent.jump) {
                    cannon.does = Does::Leaves(cannon.came + Vec3::Y * 0.05, 0.0);
                } else if intent.using {
                    cannon.does = Does::Holds((powder + time.delta_secs() / FILLS).min(1.0));
                } else if powder > 0.0 {
                    cannon.does = Does::Burns(powder, 0.0);
                    ui.write(happens(&camera, "hiss", cannon.at, 0.8, 9.0));
                }
            }
            Does::Waits => {}
            _ => claimed.0 = true,
        }
    }
}

fn work(
    mut commands: Commands,
    (time, feel, intent): (Res<Time>, Res<Feel>, Res<PlayerIntent>),
    mut shifted: MessageReader<Shifted>,
    player: Single<(Entity, &mut Motion, &mut MoveMode), With<Player>>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Cannon>)>,
    mut cannons: Query<&mut Cannon>,
    mut parts: Query<&mut Transform, (Without<PlayerCamera>, Without<Cannon>)>,
    (mut dusts, mut bursts, mut ui): (MessageWriter<Dust>, MessageWriter<Burst>, MessageWriter<ToUi>),
) {
    let (me, mut motion, mut mode) = player.into_inner();
    let dt = time.delta_secs();
    let off: Vec3 = shifted.read().map(|s| s.0).sum();
    for mut cannon in &mut cannons {
        let cannon = &mut *cannon;
        cannon.at -= off;
        cannon.came -= off;
        cannon.kicked *= (-3.0 * dt).exp();
        if cannon.kicked < 0.01 {
            cannon.kicked = 0.0;
        }
        let had = (cannon.aims, cannon.kicked);
        // Whoever was taken elsewhere, or flies free, is no longer in it.
        if cannon.does != Does::Waits && *mode != MoveMode::Barrel {
            cannon.does = Does::Waits;
        }
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        match cannon.does {
            Does::Waits => {
                // It comes down again for the next one, once the smoke has gone.
                if cannon.kicked == 0.0 {
                    cannon.aims.y = cannon.aims.y.max(LOW) - (cannon.aims.y - LOW).clamp(0.0, 0.35 * dt);
                }
            }
            Does::Enters(from, t) => {
                let t = t + dt / CLIMBS;
                motion.pos = if t < 0.6 { cannon.round(from, smooth(t / 0.6)) } else { cannon.round(from, 1.0).lerp(cannon.inside(), smooth(((t - 0.6) / 0.4).min(1.0))) };
                cannon.does = if t >= 1.0 { Does::Holds(0.0) } else { Does::Enters(from, t) };
            }
            Does::Holds(_) => {
                cannon.follow(Vec2::new(intent.yaw, intent.pitch), dt);
                motion.pos = cannon.inside();
            }
            Does::Burns(powder, t) => {
                motion.pos = cannon.inside();
                if (t * 20.0) as u32 != ((t + dt) * 20.0) as u32 {
                    bursts.write(Burst { at: cannon.at - cannon.way() * 0.8 + Vec3::Y * 0.6, sparks: 3 });
                }
                cannon.does = Does::Burns(powder, t + dt);
                if t + dt >= FUSE {
                    let (mouth, way) = (cannon.mouth(), cannon.way());
                    *motion = flies(cannon, powder, feel.get("cannon.speed", SPEEDS[1]));
                    *mode = MoveMode::Walk;
                    commands.entity(me).insert(Soft);
                    (cannon.does, cannon.kicked) = (Does::Waits, 1.0);
                    bursts.write(Burst { at: mouth, sparks: 40 });
                    for (far, much) in [(0.3, 9.0), (1.0, 6.0), (1.8, 3.0)] {
                        dusts.write(Dust { at: mouth + way * far, push: way * much + Vec3::Y * 0.6, wide: 0.7, puffs: 9 });
                    }
                    rifle::flash(&mut commands, mouth + way * 0.5, 900_000.0, LinearRgba::rgb(1.0, 0.52, 0.20));
                    ui.write(happens(&camera, "touchdown", mouth, 1.0, 60.0));
                }
            }
            Does::Leaves(to, t) => {
                let t = t + dt / CLIMBS;
                motion.pos = cannon.inside().lerp(to, smooth(t.min(1.0)));
                cannon.does = Does::Leaves(to, t);
                if t >= 1.0 {
                    *mode = MoveMode::Walk;
                    cannon.does = Does::Waits;
                }
            }
        }
        if *mode == MoveMode::Barrel {
            (motion.vel, motion.ground) = (Vec3::ZERO, None);
        }
        if had != (cannon.aims, cannon.kicked) || off != Vec3::ZERO {
            if let Ok(mut carriage) = parts.get_mut(cannon.carriage) {
                *carriage = Transform::from_translation(cannon.at).with_rotation(Quat::from_rotation_y(cannon.aims.x));
            }
            if let Ok(mut barrel) = parts.get_mut(cannon.barrel) {
                *barrel = Transform::from_translation(cannon.at - cannon.way() * 0.35 * cannon.kicked).with_rotation(cannon.turn());
            }
        }
    }
}

/// The powder makes the barrel tremble, and the shot throws the view back.
fn shakes(time: Res<Time>, cannons: Query<&Cannon>, player: Single<&MoveMode, With<Player>>, soft: Query<(), With<Soft>>, mut view: ResMut<Outlook>) {
    let Some(cannon) = cannons.iter().next() else { return };
    let much = match cannon.does {
        Does::Holds(powder) => 0.10 * powder,
        Does::Burns(powder, t) => 0.10 * powder + 0.25 * t,
        _ if !soft.is_empty() => cannon.kicked,
        _ => return,
    };
    if **player == MoveMode::Ride {
        return;
    }
    let t = time.elapsed_secs();
    view.shake += Vec3::new((t * 47.0).sin(), (t * 61.0 + 1.0).sin(), (t * 53.0 + 2.0).sin()) * much * 0.06;
    if !soft.is_empty() {
        view.wide += 0.30 * cannon.kicked;
    }
}

/// Where to look in the flight, up being more than 0: along it, but well below while it still climbs, so that one sees the island come.
fn ahead(vel: Vec3) -> f32 {
    (vel.y.atan2(vel.xz().length()) * 0.6 - 0.35).clamp(-0.85, STEEP)
}

/// How long the head takes to come up again once one is down, in seconds, and to where.
const RISES: f32 = 1.5;
const LEVEL: f32 = -0.08;

/// Whose the view is in a flight.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Eyes {
    #[default]
    Free,
    /// It goes with the flight, and was left like this.
    Led(Vec2),
    /// One is down, for so long.
    Rising(Vec2, f32),
    /// The mouse was moved: until the next shot.
    Own,
}

/// Shot out one would look at nothing but sky: the head tips over with the flight, and comes up again after it. Whoever moves the mouse
/// has the view to themselves until the next shot.
fn eyes(time: Res<Time>, feel: Res<Feel>, player: Single<(&Motion, Has<Soft>, &MoveMode), With<Player>>, mut intent: ResMut<PlayerIntent>, mut eyes: Local<Eyes>) {
    let (motion, soft, mode) = *player;
    let (now, dt) = (Vec2::new(intent.yaw, intent.pitch), time.delta_secs());
    let flies = soft && motion.flung && motion.ground.is_none();
    *eyes = match *eyes {
        Eyes::Led(had) | Eyes::Rising(had, _) if had.distance(now) > 1e-4 => Eyes::Own,
        Eyes::Free if flies => Eyes::Led(now),
        Eyes::Led(had) if !flies => Eyes::Rising(had, 0.0),
        Eyes::Rising(_, t) if t > RISES || *mode != MoveMode::Walk => Eyes::Free,
        Eyes::Own if !soft => Eyes::Free,
        as_it_was => as_it_was,
    };
    let much = feel.get("cannon.eyes", 1.6);
    let (to, quick) = match *eyes {
        Eyes::Led(_) => (ahead(motion.vel), much),
        Eyes::Rising(..) => (LEVEL, much * 2.0),
        _ => return,
    };
    intent.pitch += (to - intent.pitch) * (1.0 - (-quick * dt).exp());
    match &mut *eyes {
        Eyes::Led(had) => had.y = intent.pitch,
        Eyes::Rising(had, t) => (had.y, *t) = (intent.pitch, *t + dt),
        _ => (),
    }
}

/// Shots for the walks: `ToGame::Shots`.
#[derive(Resource, Default)]
struct Trials {
    many: u32,
    gone: u32,
    /// Somebody sat in it for the first, and it went off by the fuse.
    fuse: bool,
    /// Seconds in the air, and since it came down; and by the game's clock when it began.
    flies: Option<(f32, f32, f32)>,
    far: f32,
    swam: u32,
    bad: Vec<String>,
}

/// Whichever way, how steep, and how much powder.
fn shot(i: u32) -> (Vec2, f32) {
    (Vec2::new(i as f32 * 2.399, LOW + (STEEP - LOW) * (i % 7) as f32 / 6.0), (i % 11) as f32 / 10.0)
}

fn trials(
    mut commands: Commands,
    (time, feel, firm, water): (Res<Time>, Res<Feel>, Firm, Sea),
    mut asked: MessageReader<ToGame>,
    mut trials: ResMut<Trials>,
    player: Single<(Entity, &Player, &mut Motion, &MoveMode, &mut Swim)>,
    mut cannons: Query<&mut Cannon>,
    mut ui: MessageWriter<ToUi>,
) {
    for ask in asked.read() {
        if let ToGame::Shots { many } = ask {
            *trials = Trials { many: *many, ..default() };
        }
    }
    if trials.gone >= trials.many && trials.flies.is_none() {
        return;
    }
    let Some(mut cannon) = cannons.iter_mut().next() else {
        trials.many = 0;
        ui.write(ToUi::Answer { text: "There is no cannon here.".into(), ok: false });
        return;
    };
    let (me, player, mut motion, mode, mut swim) = player.into_inner();
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    let Some((t, down, began)) = trials.flies else {
        match (cannon.does, mode) {
            (Does::Holds(_), _) => (cannon.does, trials.fuse) = (Does::Burns(1.0, 0.0), true),
            (Does::Waits, MoveMode::Walk) => {
                let (aims, powder) = shot(trials.gone);
                *motion = flies(&Cannon { aims, ..*cannon }, powder, feel.get("cannon.speed", SPEEDS[1]));
                // Whoever still swam from the shot before would sink through the air like a feather, and never fly.
                *swim = Swim::No;
                commands.entity(me).insert(Soft);
            }
            _ => return,
        }
        trials.gone += 1;
        trials.flies = Some((0.0, 0.0, now));
        return;
    };
    let rests = *mode == MoveMode::Walk && t > 0.5 && (motion.ground.is_some() || *swim != Swim::No);
    let down = if rests { down + dt } else { 0.0 };
    trials.flies = Some((t + dt, down, began));
    if down < 0.5 && t < 40.0 {
        return;
    }
    let (aims, powder) = shot(trials.gone - 1);
    let feet = motion.feet();
    // The land's own data say where its top is, unless a place there brought its own ground.
    let under = firm.tiled(feet) && !firm.in_cellar(feet) && !firm.cut(feet) && firm.drawn(feet).is_some_and(|top| feet.y < top - 0.7);
    let swims = *swim != Swim::No;
    let wet = water.surface(motion.pos).is_some_and(|top| feet.y < top - 0.3);
    let wrong = if down < 0.5 { Some("never came down") } else if player.caught > began { Some("went through the ground and was lifted out") } else if under { Some("is under the ground") } else if swims && !wet { Some("swims where no water is") } else { None };
    if let Some(wrong) = wrong {
        let text = format!("shot {} ({:.0} degrees round, {:.0} up, powder {powder:.1}) {wrong}, at {feet:.1}", trials.gone, aims.x.to_degrees() % 360.0, aims.y.to_degrees());
        warn!("{text}");
        trials.bad.push(text);
    }
    trials.swam += swims as u32;
    trials.far = trials.far.max(feet.xz().distance(cannon.at.xz()));
    trials.flies = None;
    if trials.gone >= trials.many {
        let good = trials.gone as usize - trials.bad.len();
        let text = format!("{good} of {} shots came down well{}, {} of them in water, the farthest {:.0} m off. {}", trials.gone, if trials.fuse { " by the fuse" } else { "" }, trials.swam, trials.far, trials.bad.join("; "));
        ui.write(ToUi::Answer { text, ok: trials.bad.is_empty() });
    }
}

/// The flight is over a moment after one stands or swims.
fn landed(mut commands: Commands, time: Res<Time>, player: Single<(Entity, &Motion, &Swim, &MoveMode), (With<Player>, With<Soft>)>, mut since: Local<f32>) {
    let (me, motion, swim, mode) = *player;
    let over = motion.ground.is_some() || *swim != Swim::No || *mode != MoveMode::Walk;
    *since = if over { *since + time.delta_secs() } else { 0.0 };
    if *since > 0.3 {
        *since = 0.0;
        commands.entity(me).remove::<Soft>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::motion::{self, Solids, tests::{TICK, block, world}};
    use bevy::ecs::system::RunSystemOnce;

    fn cannon(yaw: f32, up: f32) -> Cannon {
        Cannon { at: Vec3::Y * (40.0 + HIGH), aims: Vec2::new(yaw, up), does: Does::Waits, came: Vec3::ZERO, kicked: 0.0, carriage: Entity::PLACEHOLDER, barrel: Entity::PLACEHOLDER }
    }

    /// Flat ground as the game lays it: thin sheets 32 m wide, of triangles 2 m wide, out to 512 m. One single block 1600 m wide is no
    /// ground to test on: so large, the physics is a centimetre out, and 3 of 1000 stood on it and were told that they did not.
    fn ground() -> Vec<(Collider, Transform)> {
        const N: usize = 16;
        let points: Vec<_> = (0..=N).flat_map(|x| (0..=N).map(move |z| Vec3::new(x as f32 * 2.0, 0.0, z as f32 * 2.0))).collect();
        let at = |x: usize, z: usize| (x * (N + 1) + z) as u32;
        let faces: Vec<_> = (0..N).flat_map(|x| (0..N).flat_map(move |z| [[at(x, z), at(x, z + 1), at(x + 1, z)], [at(x + 1, z), at(x, z + 1), at(x + 1, z + 1)]])).collect();
        let sheet = Collider::trimesh(points, faces);
        (-16..16).flat_map(|x| (-16..16).map(move |z| (x, z))).map(|(x, z)| (sheet.clone(), Transform::from_xyz(x as f32 * 32.0, 0.0, z as f32 * 32.0))).collect()
    }

    /// Where each comes down, from a hill 40 m high, among walls and posts.
    fn shots(all: Vec<(f32, f32, f32)>) -> Vec<Motion> {
        let mut solid = ground();
        for i in 0..24 {
            let turn = i as f32 * 2.4;
            let far = 25.0 + 9.0 * i as f32;
            solid.push(block(Vec3::new(0.6, 45.0, 0.6), Vec3::new(turn.cos() * far, 22.5, turn.sin() * far)));
            solid.push(block(Vec3::new(9.0, 14.0, 0.3), Vec3::new(turn.sin() * far, 7.0, turn.cos() * far)));
        }
        world(solid)
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                all.iter()
                    .map(|(yaw, up, powder)| {
                        let mut m = flies(&cannon(*yaw, *up), *powder, SPEEDS[1]);
                        for _ in 0..64 * 30 {
                            motion::advance(&mut m, &solids, Vec3::ZERO, false, TICK);
                            assert!(m.pos.is_finite() && m.feet().y > -0.05, "{yaw} {up} {powder}: through the ground at {}", m.feet());
                            if m.ground.is_some() {
                                break;
                            }
                        }
                        m
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    #[test]
    fn every_face_of_the_barrel_looks_where_its_normal_points() {
        // Kept for the renderer only, so its points can be read only before that.
        let mesh = barrel();
        let of = |what: bevy::mesh::MeshVertexAttribute| mesh.attribute(what).and_then(|v| v.as_float3()).unwrap().iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>();
        let (points, normals) = (of(Mesh::ATTRIBUTE_POSITION), of(Mesh::ATTRIBUTE_NORMAL));
        for (p, n) in points.chunks(3).zip(normals.chunks(3)) {
            let face = (p[1] - p[0]).cross(p[2] - p[0]);
            // At the tip of the knob, and at the end of the bore, one half of each is nothing.
            assert!(face.length() < 1e-7 || face.normalize().dot(n[0]) > 0.7, "{p:?} looks to {face:?}, its normal to {:?}", n[0]);
        }
        // And the outside looks outwards.
        assert!(points.iter().zip(&normals).filter(|(p, _)| p.xy().length() > 0.5).all(|(p, n)| p.xy().dot(n.xy()) > -1e-3));
    }

    #[test]
    fn nobody_climbs_in_through_the_wall() {
        for up in [LOW, 0.5, STEEP] {
            let it = cannon(0.4, up);
            for i in 0..48 {
                let turn = i as f32 / 48.0 * TAU;
                for far in [1.9, 2.8] {
                    let from = it.at - Vec3::Y * (HIGH - HALF_HEIGHT) + Vec3::new(turn.cos(), 0.0, turn.sin()) * far;
                    if !reaches(from - Vec3::Y * HALF_HEIGHT, it.at, it.mouth()) {
                        continue;
                    }
                    for k in 0..=40 {
                        let eye = it.round(from, k as f32 / 40.0) + Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT) - it.at;
                        let along = eye.dot(it.way());
                        let off = (eye - it.way() * along).length();
                        // Where one stands at first may be right under the barrel.
                        assert!(k < 6 || !(-1.0..LONG).contains(&along) || off > 0.68, "raised {up}, from {turn:.2} at {far} m: {along:.2} along and {off:.2} off after {k}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_eyes_go_with_the_flight_until_the_mouse_is_moved() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default()).insert_resource(Feel::default()).init_resource::<PlayerIntent>().add_systems(Update, eyes);
        let mut motion = Motion::standing_at(Vec3::Y * 30.0);
        (motion.vel, motion.ground, motion.flung) = (Vec3::new(20.0, -15.0, 0.0), None, true);
        let me = app.world_mut().spawn((Player::default(), motion, Soft, MoveMode::Walk)).id();
        let set = |app: &mut App, pitch: f32| app.world_mut().resource_mut::<PlayerIntent>().pitch = pitch;
        let flies = |app: &mut App| {
            for _ in 0..120 {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
                app.update();
            }
            app.world().resource::<PlayerIntent>().pitch
        };
        set(&mut app, 0.8);
        assert!((flies(&mut app) - ahead(Vec3::new(20.0, -15.0, 0.0))).abs() < 0.1);
        set(&mut app, 0.5);
        assert_eq!(flies(&mut app), 0.5, "it is pulled away from whoever looks round");
        // The next flight.
        app.world_mut().entity_mut(me).remove::<Soft>();
        flies(&mut app);
        app.world_mut().entity_mut(me).insert(Soft);
        assert!(flies(&mut app) < -0.5);
        // Down: up comes the head, and then nobody holds it any more.
        app.world_mut().entity_mut(me).remove::<Soft>();
        assert!((flies(&mut app) - LEVEL).abs() < 0.05);
        set(&mut app, 0.3);
        assert_eq!(flies(&mut app), 0.3);
        assert!(ahead(Vec3::NEG_Y * 30.0) > -0.9 && ahead(Vec3::new(1.0, 40.0, 0.0)) <= STEEP);
    }

    #[test]
    fn a_thousand_shots_all_come_down_where_one_can_stand() {
        let all: Vec<_> = (0..1000).map(|i| shot(i)).map(|(aims, powder)| (aims.x, aims.y, powder)).collect();
        for (m, shot) in shots(all.clone()).iter().zip(&all) {
            assert!(m.pos.xz().abs().max_element() < 512.0, "{shot:?}: past the edge of the ground");
            assert!(m.ground.is_some(), "{shot:?}: still in the air at {}", m.pos);
        }
    }

    #[test]
    fn more_powder_carries_further_and_all_of_it_to_the_far_beach() {
        let far = shots([0.0, 0.5, 1.0].map(|p| (0.37, 0.75, p)).to_vec()).iter().map(|m| m.pos.xz().length()).collect::<Vec<_>>();
        assert!(far[0] < far[1] && far[1] < far[2], "{far:?}");
        assert!(far[2] > 180.0 && far[2] < 420.0, "{far:?}");
    }

    #[test]
    fn one_climbs_in_from_all_round_but_not_from_the_foot_of_the_hill() {
        let one = cannon(1.0, LOW);
        let (at, mouth) = (one.at, one.mouth());
        for i in 0..12 {
            let side = Quat::from_rotation_y(i as f32 * TAU / 12.0) * Vec3::X;
            assert!(reaches(at + side * 2.2 - Vec3::Y * HIGH, at, mouth) && !reaches(at + side * 5.0 - Vec3::Y * HIGH, at, mouth));
            assert!(!reaches(at + side * 2.2 - Vec3::Y * 4.0, at, mouth));
        }
    }

    #[test]
    fn it_turns_the_short_way_round_and_not_too_steep() {
        let mut one = cannon(3.0, 0.3);
        for _ in 0..640 {
            one.follow(Vec2::new(-3.0, 1.5), 1.0 / 64.0);
        }
        assert!((one.aims.x - (TAU - 3.0)).abs() < 0.02 && (one.aims.y - STEEP).abs() < 0.02, "{}", one.aims);
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(set_up).initialize(&mut world);
        _ = IntoSystem::into_system(choose).initialize(&mut world);
        _ = IntoSystem::into_system(work).initialize(&mut world);
        _ = IntoSystem::into_system(shakes).initialize(&mut world);
        _ = IntoSystem::into_system(landed).initialize(&mut world);
        _ = IntoSystem::into_system(trials).initialize(&mut world);
    }
}
