//! Shore crabs at the tide line, after `reference/crab`: they follow the sea up and down the beach, pick
//! at the sand, run sideways from whoever comes close and fast, and lift their claws at whoever comes
//! too close. The model is `assets/things/shore_crab` from `blender/shore_crab.py`.
//!
//! There is no walk to play: every foot stands where it was put until the body has gone on too far, then
//! it steps, and each leg is bent to reach its foot. `Crab` is only the movement and knows nothing of the
//! game: `Shore` is what it may ask.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::doze::{Doze, Eyes, Since, steps};
use super::origin::{Origin, Shifted};
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use super::surf::Surf;
use super::water::Sea;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Roughly where each lives, x and z: singles and pairs. It is the tide line near there that they keep to.
const HOMES: [Vec2; 8] = [
    Vec2::new(-6.5, -9.0),
    Vec2::new(-7.4, -9.6),
    Vec2::new(-13.0, -11.0),
    Vec2::new(1.5, -8.0),
    Vec2::new(4.5, -7.5),
    Vec2::new(5.2, -8.2),
    Vec2::new(11.0, -9.0),
    Vec2::new(-20.0, -12.0),
];
/// Colours to multiply the skin by: as painted, orange, green, dark. TINTS in `blender/shore_crab.py`.
const TINTS: [[f32; 3]; 4] = [[1.0, 1.0, 1.0], [1.75, 1.02, 0.62], [0.85, 1.12, 0.80], [0.62, 0.60, 0.62]];
/// Metres of water they like over them, from just out of it.
const LIKED: std::ops::Range<f32> = -0.07..0.24;
/// Further off than this nobody sees them, and they stand still.
const SEEN: f32 = 32.0;
/// Closer than this they are drawn with every joint.
const CLOSE: f32 = 6.0;

// Measures of the model, in metres. Upper leg, shin and tip; the tip is bent down by so much from the shin.
const UPPER: f32 = 0.0273;
const SHIN: f32 = 0.0301;
const TIP: f32 = 0.0220;
const BEND: f32 = 27.0 * PI / 180.0;
const HIP: f32 = 0.014;
/// Hips on the right: x and z, which way the leg goes out in degrees (forwards is more), its size.
const HIPS: [(f32, f32, f32, f32); 4] = [(0.0210, -0.0070, 30.0, 0.98), (0.0221, -0.0003, 6.0, 1.08), (0.0203, 0.0066, -19.0, 1.04), (0.0168, 0.0133, -46.0, 0.86)];
/// Arm, hand and finger of the right claw as in the script: hanging, and lifted at somebody.
type Claw = ([f32; 3], [f32; 3], f32);
const REST: Claw = ([0.0, 6.0, 32.0], [-18.0, 12.0, 104.0], -10.0);
const UP: Claw = ([0.0, -24.0, 34.0], [-20.0, -38.0, 28.0], -38.0);

/// What a crab may ask about where it is.
trait Shore {
    /// The ground just under a place, and which way it faces. None: nothing there, or something in the way.
    fn ground(&self, p: Vec3) -> Option<(f32, Vec3)>;
    /// Nothing solid that way, for so many metres.
    fn clear(&self, from: Vec3, way: Vec2, far: f32) -> bool;
    /// Metres of water there now; below zero is dry.
    fn deep(&self, p: Vec2) -> Option<f32>;
}

/// A leg of the right side is 0 to 3, of the left 4 to 7, from the front.
fn hip(leg: usize) -> (Vec3, f32, f32) {
    let (x, z, out, size) = HIPS[leg % 4];
    let side = if leg < 4 { 1.0 } else { -1.0 };
    let out = if leg < 4 { out } else { 180.0 - out };
    (Vec3::new(x * side, HIP, z), out.to_radians(), size)
}

/// Shin and tip as one: how long, and how far below the shin's own line.
fn lower() -> (f32, f32) {
    let (along, down) = (SHIN + TIP * BEND.cos(), TIP * BEND.sin());
    (along.hypot(down), down.atan2(along))
}

/// Where a foot stands under a crab at rest, from the middle of the crab.
fn stands(leg: usize) -> Vec3 {
    let (hip, way, size) = hip(leg);
    let lift = 33f32.to_radians();
    let drop = HIP / size + UPPER * lift.sin();
    let out = (UPPER * lift.cos() + (lower().0.powi(2) - drop * drop).sqrt()) * size;
    (hip + Quat::from_rotation_y(way) * Vec3::X * out).with_y(0.0)
}

/// How a leg has to turn at the hip and bend at the knee so that its foot is there.
fn reach(leg: usize, foot: Vec3) -> (Quat, Quat) {
    let (hip, _, size) = hip(leg);
    let off = (foot - hip) / size;
    let (long, below) = lower();
    let out = off.xz().length();
    let far = out.hypot(off.y).clamp((long - UPPER) * 1.02, (long + UPPER) * 0.998);
    let lift = off.y.atan2(out) + ((UPPER * UPPER + far * far - long * long) / (2.0 * UPPER * far)).clamp(-1.0, 1.0).acos();
    let line = Vec2::from_angle(off.y.atan2(out)) * far - Vec2::from_angle(lift) * UPPER;
    let shin = line.to_angle() + below;
    (Quat::from_rotation_y((-off.z).atan2(off.x)) * Quat::from_rotation_z(lift), Quat::from_rotation_z(shin - lift))
}

/// Turned about x, y and z as in Blender, in degrees, said in the game's axes.
fn turned([x, y, z]: [f32; 3], side: f32, mirror: bool) -> Quat {
    let z = if side > 0.0 { z } else if mirror { 180.0 - z } else { -z };
    Quat::from_rotation_y(z.to_radians()) * Quat::from_rotation_z(-y.to_radians()) * Quat::from_rotation_x((x * side).to_radians())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mood {
    /// Stands and picks at the sand, for so many seconds more.
    Rest(f32),
    Walk(Vec2),
    /// Runs that way, for so many seconds more.
    Flee(Vec2, f32),
    /// Claws up.
    Threat(f32),
}

#[derive(Clone, Copy)]
struct Foot {
    at: Vec3,
    /// In the air: from where, how far along, and how many seconds the step takes.
    step: Option<(Vec3, f32, f32)>,
}

struct Crab {
    at: Vec3,
    up: Vec3,
    /// Turned about its height; at 0 it looks to -Z. It walks along its own x.
    yaw: f32,
    speed: f32,
    size: f32,
    home: Vec2,
    mood: Mood,
    feet: [Foot; 8],
    /// Neighbouring legs step by turns: whose turn it is.
    turn: usize,
    /// 0 hanging, 1 lifted.
    claws: f32,
    /// Goes round while it eats.
    picking: f32,
    seed: u32,
}

impl Crab {
    fn new(home: Vec2, at: Vec3, up: Vec3, seed: u32) -> Self {
        let own = |n| pseudo_rand(seed + n);
        let mut crab = Self {
            at,
            up,
            yaw: own(1) * TAU,
            speed: 0.0,
            size: 0.62 + 0.48 * own(2),
            home,
            mood: Mood::Rest(1.0 + 6.0 * own(3)),
            feet: [Foot { at, step: None }; 8],
            turn: 0,
            claws: 0.0,
            picking: own(4) * TAU,
            seed: seed + 10,
        };
        for leg in 0..8 {
            crab.feet[leg].at = crab.rest(leg);
        }
        crab
    }

    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_add(1);
        pseudo_rand(self.seed)
    }

    fn shift(&mut self, by: Vec3) {
        self.at += by;
        self.home += by.xz();
        for foot in &mut self.feet {
            foot.at += by;
            if let Some(step) = &mut foot.step {
                step.0 += by;
            }
        }
        match &mut self.mood {
            Mood::Walk(goal) => *goal += by.xz(),
            Mood::Rest(_) | Mood::Flee(..) | Mood::Threat(_) => {}
        }
    }

    fn turn(&self) -> Quat {
        Quat::from_rotation_arc(Vec3::Y, self.up) * Quat::from_rotation_y(self.yaw)
    }

    /// Where a foot likes to stand now.
    fn rest(&self, leg: usize) -> Vec3 {
        self.at + self.turn() * stands(leg) * self.size
    }

    /// Somewhere at the water's edge near home, wherever the tide has put it.
    fn goal(&mut self, shore: &impl Shore) -> Option<Vec2> {
        (0..40).find_map(|i| {
            let far = (0.4 + 0.9 * self.chance()) * (1.0 + i as f32 * 0.12);
            let to = self.home + Vec2::from_angle(self.chance() * TAU) * far;
            shore.deep(to).is_some_and(|d| LIKED.contains(&d)).then_some(to)
        })
    }

    /// Could it go on that way?
    fn free(&self, shore: &impl Shore, way: Vec2, far: f32) -> bool {
        let to = self.at + (way * far).extend(0.0).xzy();
        let deep = |p: Vec3| shore.deep(p.xz()).unwrap_or(-9.0);
        let fine = |d: f32| (-0.5..1.2).contains(&d);
        shore.clear(self.at + Vec3::Y * 0.04, way, far + 0.05) && shore.ground(to).is_some_and(|(y, up)| (y - self.at.y).abs() < far * 0.9 && up.y > 0.7) && (fine(deep(to)) || !fine(deep(self.at)))
    }

    /// The best way out: away from them, rather into the water, and not into a wall.
    fn way_out(&self, shore: &impl Shore, from: Vec2) -> Option<Vec2> {
        let away = (self.at.xz() - from).normalize_or(Vec2::X);
        let here = shore.deep(self.at.xz()).unwrap_or(0.0);
        (0..12)
            .map(|i| Vec2::from_angle(i as f32 * TAU / 12.0).rotate(away))
            .filter(|way| self.free(shore, *way, 0.12))
            .map(|way| (way.dot(away) + (shore.deep(self.at.xz() + way * 0.5).unwrap_or(-1.0) - here).clamp(-0.3, 0.3) * 1.6, way))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, way)| way)
    }

    /// `who`: where somebody is, and how fast they go.
    fn live(&mut self, shore: &impl Shore, who: Option<(Vec2, f32)>, dt: f32) {
        let near = who.map(|(at, fast)| (at, at.distance(self.at.xz()), 0.55 + 0.6 * fast.min(5.0)));
        let alarm = near.filter(|(_, far, scares)| far < scares);
        self.mood = match self.mood {
            Mood::Rest(_) | Mood::Walk(_) if alarm.is_some() => {
                let (from, far, _) = alarm.expect("just asked");
                match self.way_out(shore, from) {
                    Some(way) if far > 0.75 || self.chance() < 0.4 => Mood::Flee(way, 0.9 + self.chance()),
                    _ => Mood::Threat(1.2 + 1.8 * self.chance()),
                }
            }
            Mood::Rest(left) if left > 0.0 => Mood::Rest(left - dt),
            Mood::Rest(_) => self.goal(shore).map_or(Mood::Rest(4.0), Mood::Walk),
            Mood::Walk(to) if to.distance(self.at.xz()) < 0.04 || !self.free(shore, (to - self.at.xz()).normalize_or(Vec2::X), 0.07) => Mood::Rest(2.0 + 12.0 * self.chance().powi(2)),
            Mood::Flee(_, left) if left <= 0.0 => match alarm.and_then(|(from, ..)| self.way_out(shore, from)) {
                Some(way) => Mood::Flee(way, 0.6),
                None => Mood::Rest(3.0 + 4.0 * self.chance()),
            },
            Mood::Flee(way, left) if self.free(shore, way, 0.10) => Mood::Flee(way, left - dt),
            Mood::Flee(..) => match near.and_then(|(from, ..)| self.way_out(shore, from)) {
                Some(way) => Mood::Flee(way, 0.5),
                None => Mood::Threat(2.0),
            },
            // Then it makes off, if it can.
            Mood::Threat(left) if left <= 0.0 => match alarm.and_then(|(from, ..)| self.way_out(shore, from)) {
                Some(way) => Mood::Flee(way, 1.2),
                None => Mood::Rest(2.0),
            },
            Mood::Threat(left) => Mood::Threat(left - dt),
            other => other,
        };
        let (way, wanted, haste) = match self.mood {
            Mood::Walk(to) => ((to - self.at.xz()).normalize_or(Vec2::X), 0.13, 2.4),
            Mood::Flee(way, _) => (way, 0.62, 8.0),
            _ => (Vec2::ZERO, 0.0, 3.0),
        };
        // Sideways: whichever side is nearer to the way leads. Lifted claws face who comes.
        let to = |v: Vec2| (-v.y).atan2(v.x);
        let nearest = |a: f32| (a + PI).rem_euclid(TAU) - PI;
        let off = if way != Vec2::ZERO {
            let right = nearest(to(way) - self.yaw);
            if right.abs() < PI / 2.0 { right } else { nearest(right + PI) }
        } else if let (Mood::Threat(_), Some((from, ..))) = (self.mood, near) {
            nearest(to(from - self.at.xz()) - PI / 2.0 - self.yaw)
        } else {
            0.0
        };
        let spin = off.clamp(-haste * dt, haste * dt);
        self.yaw = nearest(self.yaw + spin);
        let wanted = wanted * self.size.sqrt() * off.cos().max(0.0).powi(4);
        self.speed += (wanted - self.speed) * (1.0 - (-dt * 12.0).exp());
        let going = way * self.speed;
        self.at += (going * dt).extend(0.0).xzy();
        if let Some((y, up)) = shore.ground(self.at) {
            let ease = 1.0 - (-dt * 14.0).exp();
            self.at.y += (y - self.at.y) * ease;
            self.up = self.up.lerp(up, ease * 0.6).normalize_or(Vec3::Y);
        }
        self.walk(going.extend(0.0).xzy(), spin / dt, dt);
        let up = f32::from(matches!(self.mood, Mood::Threat(_)));
        self.claws += (up - self.claws) * (1.0 - (-dt * 9.0).exp());
        if matches!(self.mood, Mood::Rest(_)) {
            self.picking = (self.picking + dt * 2.6) % (TAU * 8.0);
        }
    }

    /// `going` in metres a second, `spin` in radians.
    fn walk(&mut self, going: Vec3, spin: f32, dt: f32) {
        let rests: [Vec3; 8] = std::array::from_fn(|leg| self.rest(leg));
        // How fast the ground goes by under each foot: a turning body moves them too.
        let at = self.at;
        let goes = |leg: usize| going + Vec3::Y.cross(rests[leg] - at) * spin;
        let most = (0..8).map(|leg| goes(leg).length()).fold(0.0, f32::max);
        let takes = (0.028 * self.size / (most + 0.05)).clamp(0.055, 0.2);
        for (leg, foot) in self.feet.iter_mut().enumerate() {
            let Some((from, along, takes)) = &mut foot.step else { continue };
            *along += dt / *takes;
            // It comes down ahead, as far as the body will go while it stands there.
            let to = rests[leg] + goes(leg) * (*takes * (0.5 + (1.0 - *along).max(0.0)));
            let k = along.clamp(0.0, 1.0);
            foot.at = from.lerp(to, k * k * (3.0 - 2.0 * k)) + self.up * ((k * PI).sin() * 0.011 * self.size);
            if *along >= 1.0 {
                foot.step = None;
            }
        }
        if self.feet.iter().any(|f| f.step.is_some()) {
            return;
        }
        let of = |leg: usize| (leg % 4 + leg / 4) % 2;
        let off = |turn| (0..8).filter(|l| of(*l) == turn).map(|l| self.feet[l].at.distance(rests[l])).fold(0.0, f32::max);
        let enough = 0.006 * self.size;
        let turn = if off(1 - self.turn) > enough { 1 - self.turn } else { self.turn };
        if off(turn) > enough {
            self.turn = turn;
            for leg in (0..8).filter(|l| of(*l) == turn) {
                self.feet[leg].step = Some((self.feet[leg].at, 0.0, takes));
            }
        }
    }

    fn placed(&self) -> Transform {
        // It lifts its front when it lifts its claws.
        Transform::from_translation(self.at).with_rotation(self.turn()).with_scale(Vec3::splat(self.size))
    }

    fn part(&self, part: Part, now: &mut Transform) {
        // The body rears up on its legs, which stay where they are.
        let body = Transform::from_xyz(0.0, 0.006 * self.claws, 0.0).with_rotation(Quat::from_rotation_x(0.22 * self.claws));
        let leg = |leg: usize| {
            let local = self.turn().inverse() * (self.feet[leg].at - self.at) / self.size;
            reach(leg, body.compute_affine().inverse().transform_point3(local))
        };
        let claw = |side: f32| {
            // Now one claw, now the other, goes down to the sand and back to the mouth.
            let round = self.picking / TAU;
            let mine = (round.floor() as i32 % 2 == 0) == (side > 0.0) && matches!(self.mood, Mood::Rest(_));
            let eats = if mine { ((1.0 - (round.fract() * TAU).cos()) * 0.5).powi(2) } else { 0.0 };
            let mix = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * self.claws);
            let (mut arm, mut hand) = (mix(REST.0, UP.0), mix(REST.1, UP.1));
            arm[1] -= 7.0 * eats;
            hand[1] -= 16.0 * eats;
            hand[2] += 16.0 * eats;
            (arm, hand, REST.2 + (UP.2 - REST.2) * self.claws + 9.0 * eats)
        };
        match part {
            Part::Body => *now = body,
            Part::Leg(n) => now.rotation = leg(n).0,
            Part::Shin(n) => now.rotation = leg(n).1,
            Part::Arm(side) => now.rotation = turned(claw(side).0, side, true),
            Part::Hand(side) => now.rotation = turned(claw(side).1, side, false),
            Part::Finger(side) => now.rotation = Quat::from_rotation_z(-claw(side).2.to_radians()),
            Part::Whole | Part::Far => {}
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Whole,
    Far,
    Body,
    Leg(usize),
    Shin(usize),
    /// 1 on the right, -1 on the left.
    Arm(f32),
    Hand(f32),
    Finger(f32),
}

/// Which crab a part belongs to.
#[derive(Component)]
struct Of(usize);

/// Where the crabs are and their size, for whoever wants to look at one, and for the shade under them. Those that found no place are missing.
#[derive(Resource, Default)]
pub struct Whereabouts(pub Vec<Vec4>);

#[derive(Resource)]
struct Crabs {
    /// None until somebody has come near enough for the ground to be there.
    all: [Option<Crab>; HOMES.len()],
    /// Seconds until those without a place look again.
    looks: f32,
    before: Option<Vec3>,
}

pub struct CrabsPlugin;

impl Plugin for CrabsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Whereabouts>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands, mut known: ResMut<Whereabouts>| {
                commands.remove_resource::<Crabs>();
                known.0.clear();
            })
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, live.run_if(resource_exists::<Crabs>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing)).and_then(awake)));
    }
}

/// They doze while nobody can see any of them. A place that is still to be found counts as if one were there.
fn awake(crabs: Res<Crabs>, sea: Sea, origin: Res<Origin>, eyes: Eyes, mut doze: Doze) -> bool {
    let level = sea.level().unwrap_or(0.0);
    let near = crabs.all.iter().zip(HOMES).any(|(crab, rough)| {
        let at = crab.as_ref().map_or_else(|| (rough - origin.patterns()).extend(level).xzy(), |c| c.at);
        eyes.may_see(at, if crab.is_some() { 1.0 } else { 6.0 }, SEEN + 20.0)
    });
    doze.over(near, 0.09)
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>, mut paints: ResMut<Assets<Painted>>) {
    let here = matches!(area.id.as_str(), "twinmoon_cove" | "island_cove");
    if area.def.water_level_y.is_none() || !here || !switches.on("crabs") {
        return;
    }
    let file = "things/shore_crab/shore_crab.glb";
    // The meshes in the order of the file.
    let shapes: [Handle<Mesh>; 12] = std::array::from_fn(|mesh| assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(file)));
    let picture = |n| assets.load(GltfAssetLabel::Texture(n).from_asset(file));
    let paints = TINTS.map(|[r, g, b]| {
        let base = StandardMaterial {
            base_color: Color::linear_rgb(r, g, b),
            base_color_texture: Some(picture(0)),
            metallic_roughness_texture: Some(picture(1)),
            perceptual_roughness: 1.0,
            metallic: 0.0,
            fog_enabled: false,
            ..default()
        };
        paints.add(Painted { base, extension: PaintedLight::new(&area, Kind::Plain) })
    });
    for n in 0..HOMES.len() {
        let paint = MeshMaterial3d(paints[[0, 2, 1, 0, 3, 0, 2, 0][n % 8]].clone());
        let thing = |part: Part, shape: usize, at: Transform| (part, Of(n), Mesh3d(shapes[shape].clone()), paint.clone(), at);
        commands.spawn(((InArea, Layer::Animals), Part::Whole, Of(n), Transform::default(), Visibility::Hidden)).with_children(|crab| {
            crab.spawn((thing(Part::Far, 11, Transform::default()), NotShadowCaster));
            crab.spawn(thing(Part::Body, 10, Transform::default())).with_children(|body| {
                for leg in 0..8 {
                    let (hip, _, size) = hip(leg);
                    body.spawn(thing(Part::Leg(leg), 9, Transform::from_translation(hip).with_scale(Vec3::splat(size)))).with_children(|l| {
                        l.spawn(thing(Part::Shin(leg), 8, Transform::from_xyz(UPPER, 0.0, 0.0))).with_children(|s| {
                            s.spawn((Mesh3d(shapes[7].clone()), paint.clone(), Transform::from_xyz(SHIN, 0.0, 0.0).with_rotation(Quat::from_rotation_z(-BEND))));
                        });
                    });
                }
                for (side, finger) in [(1.0, 3), (-1.0, 0)] {
                    body.spawn(thing(Part::Arm(side), finger + 2, Transform::from_xyz(0.0175 * side, HIP, -0.014))).with_children(|a| {
                        a.spawn(thing(Part::Hand(side), finger + 1, Transform::from_xyz(0.0273, 0.0, 0.0))).with_children(|h| {
                            h.spawn(thing(Part::Finger(side), finger, Transform::from_xyz(0.0196, if side > 0.0 { 0.0045 } else { 0.0037 }, 0.0)));
                        });
                    });
                    let eye = Quat::from_rotation_y((if side > 0.0 { 62f32 } else { 118.0 }).to_radians()) * Quat::from_rotation_z(48f32.to_radians());
                    body.spawn((Mesh3d(shapes[6].clone()), paint.clone(), Transform::from_xyz(0.0098 * side, 0.0214, -0.0196).with_rotation(eye)));
                }
            });
        });
    }
    commands.insert_resource(Crabs { all: Default::default(), looks: 0.0, before: None });
}

struct Around<'a, 'w, 's> {
    level: f32,
    middle: f32,
    surf: &'a Surf,
    off: Vec2,
    space: &'a SpatialQuery<'w, 's>,
}

impl Shore for Around<'_, '_, '_> {
    fn ground(&self, p: Vec3) -> Option<(f32, Vec3)> {
        let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
        let hit = self.space.cast_ray(p + Vec3::Y * 0.2, Dir3::NEG_Y, 0.6, true, &solid)?;
        // At once: that is the inside of something.
        (hit.distance > 1e-4).then_some((p.y + 0.2 - hit.distance, hit.normal))
    }

    fn clear(&self, from: Vec3, way: Vec2, far: f32) -> bool {
        let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
        Dir3::new(way.extend(0.0).xzy()).is_ok_and(|way| self.space.cast_ray(from, way, far, true, &solid).is_none())
    }

    fn deep(&self, p: Vec2) -> Option<f32> {
        Some(self.surf.spot(p + self.off)?.deep + self.level - self.middle)
    }
}

impl Around<'_, '_, '_> {
    /// The nearest place at the water's edge with firm, open ground.
    fn edge(&self, rough: Vec2) -> Option<(Vec3, Vec3)> {
        (0..500).map(|i| rough + Vec2::from_angle(i as f32 * 2.399_963) * (i as f32).sqrt() * 0.45).find_map(|p| {
            let deep = self.deep(p).filter(|d| (LIKED.start..0.14).contains(d))?;
            let (y, up) = self.ground(p.extend(self.level - deep).xzy())?;
            // A rock is hollow to a ray that begins in it. From well above one sees that something is there.
            let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
            let open = self.space.cast_ray(Vec3::new(p.x, y + 3.0, p.y), Dir3::NEG_Y, 2.95, true, &solid).is_none();
            (up.y > 0.85 && open).then_some((Vec3::new(p.x, y, p.y), up))
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn live(
    mut crabs: ResMut<Crabs>,
    sea: Sea,
    surf: Res<Surf>,
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    (time, mut slept): (Res<Time>, Local<Since>),
    eye: Single<&Transform, With<PlayerCamera>>,
    mut shifts: MessageReader<Shifted>,
    mut known: ResMut<Whereabouts>,
    mut parts: Query<(&Part, &Of, &mut Transform, &mut Visibility), Without<PlayerCamera>>,
) {
    let (Some(level), Some(middle)) = (sea.level(), area.def.water_level_y) else { return };
    let crabs = &mut *crabs;
    let moved: Vec3 = shifts.read().map(|s| s.0).sum();
    let shore = Around { level, middle, surf: &surf, off: origin.patterns(), space: &space };
    let (who, since) = (eye.translation, slept.last(&time));
    let (many, dt) = steps(since);
    // Who has just been put here from elsewhere did not walk here.
    let fast = crabs.before.map_or(0.0, |b| (who + moved - b).length() / since.max(1e-3));
    let fast = if fast > 12.0 { 0.0 } else { fast };
    crabs.before = Some(who);
    crabs.looks -= since.min(1.0);
    let looks = crabs.looks <= 0.0;
    if looks {
        crabs.looks = 1.0;
    }
    for (n, crab) in crabs.all.iter_mut().enumerate() {
        let home = HOMES[n] - shore.off;
        if let Some(crab) = crab {
            crab.shift(moved);
        }
        let far = crab.as_ref().map_or(home, |c| c.at.xz()).distance(who.xz());
        // The tide went on without it while nobody was looking.
        let stranded = far > SEEN && crab.as_ref().is_some_and(|c| shore.deep(c.at.xz()).is_none_or(|d| !(-0.3..0.7).contains(&d)));
        if looks && (stranded || crab.is_none()) && far < SEEN + 20.0
            && let Some((at, up)) = shore.edge(home)
        {
            info!("crabs: number {n} lives near {:.1}", at.xz() + shore.off);
            *crab = Some(Crab::new(at.xz(), at, up, 4_001 + n as u32 * 977));
        }
        if let Some(crab) = crab
            && far < SEEN
        {
            // Somebody up on the dock, or in the air, is no danger.
            let danger = (who.y - crab.at.y < 2.4).then_some((who.xz(), fast));
            (0..many).for_each(|_| crab.live(&shore, danger, dt));
        }
    }
    known.0.clear();
    known.0.extend(crabs.all.iter().flatten().map(|c| c.at.extend(c.size)));
    for (part, of, mut at, mut shown) in &mut parts {
        let Some(crab) = &crabs.all[of.0] else { continue };
        let far = crab.at.distance(who);
        let see = |yes| if yes { Visibility::Inherited } else { Visibility::Hidden };
        match part {
            Part::Whole => {
                shown.set_if_neq(see(far < SEEN));
                if far < SEEN {
                    *at = crab.placed();
                }
            }
            Part::Far => {
                shown.set_if_neq(see(far >= CLOSE));
            }
            Part::Body => {
                shown.set_if_neq(see(far < CLOSE));
            }
            _ => {}
        }
        if far < CLOSE && !matches!(part, Part::Whole | Part::Far) {
            crab.part(*part, &mut at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A beach that slopes down to the west, with a wall across it to the north.
    struct Beach;

    impl Shore for Beach {
        fn ground(&self, p: Vec3) -> Option<(f32, Vec3)> {
            (p.x < 3.0).then_some((p.z * 0.12, Vec3::new(0.0, 1.0, -0.12).normalize()))
        }

        fn clear(&self, from: Vec3, way: Vec2, far: f32) -> bool {
            from.x + way.x * far < 3.0
        }

        fn deep(&self, p: Vec2) -> Option<f32> {
            Some(-p.y * 0.12)
        }
    }

    fn crab(seed: u32) -> Crab {
        Crab::new(Vec2::ZERO, Vec3::ZERO, Vec3::Y, seed)
    }

    #[test]
    fn a_leg_reaches_the_foot_it_is_given() {
        for leg in 0..8 {
            for off in [Vec3::ZERO, Vec3::new(0.01, 0.0, 0.006), Vec3::new(-0.008, 0.007, -0.01)] {
                let foot = stands(leg) + off;
                let (hip, _, size) = hip(leg);
                let (thigh, shin) = reach(leg, foot);
                let tip = Quat::from_rotation_z(-BEND);
                let end = hip + thigh * (Vec3::X * UPPER + shin * (Vec3::X * SHIN + tip * Vec3::X * TIP)) * size;
                assert!(end.distance(foot) < 2e-4, "leg {leg}: {end} for {foot}");
            }
        }
    }

    #[test]
    fn it_stands_as_the_model_does() {
        // Hand and arm on the right and left, from the file.
        let near = |a: Quat, b: [f32; 4]| a.dot(Quat::from_array(b)).abs() > 0.9999;
        assert!(near(turned(REST.0, 1.0, true), [-0.014, 0.275, -0.05, 0.96]));
        assert!(near(turned(REST.0, -1.0, true), [-0.05, 0.96, -0.014, 0.275]));
        assert!(near(turned(REST.1, 1.0, false), [-0.177, 0.784, 0.059, 0.592]));
        assert!(near(turned(REST.1, -1.0, false), [0.177, -0.784, 0.059, 0.592]));
        // The knee is up, the foot out to its side.
        for leg in 0..8 {
            assert!(((reach(leg, stands(leg)).0 * Vec3::X).y - 33f32.to_radians().sin()).abs() < 0.01);
            assert!((stands(leg).x > 0.03) == (leg < 4));
        }
    }

    #[test]
    fn it_walks_sideways_and_a_standing_foot_stays() {
        let mut c = crab(5);
        let (mut along, mut across) = (0.0, 0.0);
        for _ in 0..60 * 300 {
            let (at, feet) = (c.at, c.feet);
            c.live(&Beach, None, 1.0 / 60.0);
            let went = Quat::from_rotation_y(-c.yaw) * (c.at - at).with_y(0.0);
            along += went.x.abs();
            across += went.z.abs();
            let standing = feet.iter().zip(&c.feet).filter(|(a, b)| a.step.is_none() && b.step.is_none());
            assert!(standing.clone().all(|(a, b)| a.at == b.at));
            assert!(feet.iter().filter(|f| f.step.is_none()).count() >= 4, "too few feet on the ground");
            for (leg, foot) in c.feet.iter().enumerate() {
                assert!(foot.at.distance(c.rest(leg)) < 0.04, "leg {leg} is left behind");
            }
            assert!((-0.35..0.6).contains(&Beach.deep(c.at.xz()).unwrap()));
        }
        assert!(along > 2.0 && across < along * 0.25, "sideways {along:.2} m, forwards {across:.2} m");
    }

    #[test]
    fn it_runs_from_who_runs_and_minds_nobody_who_stands() {
        for seed in 0..20 {
            let mut c = crab(seed * 50);
            let who = Vec2::new(0.9, 0.9);
            for _ in 0..120 {
                c.live(&Beach, Some((who, 0.0)), 1.0 / 60.0);
                assert!(matches!(c.mood, Mood::Rest(_) | Mood::Walk(_)));
            }
            let mut c = crab(seed * 50);
            for _ in 0..150 {
                c.live(&Beach, Some((who, 4.0)), 1.0 / 60.0);
            }
            assert!(c.at.xz().distance(who) > 1.9, "only {:.2} m away, {:?}", c.at.xz().distance(who), c.mood);
            assert!(c.at.x < 3.0 && c.at.is_finite());
        }
    }

    #[test]
    fn lifted_claws_face_who_comes() {
        let mut c = crab(3);
        c.mood = Mood::Threat(3.0);
        let who = Vec2::new(-0.3, 0.2);
        (0..90).for_each(|_| c.live(&Beach, Some((who, 0.0)), 1.0 / 60.0));
        let front = Quat::from_rotation_y(c.yaw) * Vec3::NEG_Z;
        assert!(front.xz().dot(who.normalize()) > 0.95, "it looks {front}");
        assert!(c.claws > 0.95);
    }
}
