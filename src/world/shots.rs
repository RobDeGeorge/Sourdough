//! What flies slowly enough to be seen and dodged: a robot's bolt today; a fireball, a spike of ice or whatever is thrown are
//! further lines of `SHOTS`. Belongs to the kit: how one looks, flies, hurts and bursts is all data, and whoever shoots says only
//! `kit.fire(...)`. A shot is no body: each picture it looks along the piece it flies, so nothing is too thin for it, and an open
//! portal lets it through.
//!
//! To join: a name in `What`, a line in `SHOTS`. Its speed and harm can be numbers of `assets/feel.json`, by the names given there.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParamValidationError;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::hearing::happens;
use super::ice::Ice;
use super::layers::Layer;
use super::see_through::Portals;
use super::water::Sea;
use super::{Blow, Burst, By, Dust, Fumes, Ignite, Splash, Spray, Struck, pseudo_rand, rifle};
use crate::area::{CurrentArea, InArea};
use crate::feel::Feel;
use crate::health::{Harm, Health, Kind};
use crate::messages::ToUi;
use crate::player::{Jar, PlayerCamera};
use crate::state::AppState;

/// What pulls down whoever walks, too: `player/motion.rs`.
pub(super) const FALLS: f32 = 14.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    RobotBolt,
    Fireball,
    IceSpike,
}

pub struct Look {
    /// The bright middle and the glow round it, which fades to nothing outwards: colour, brightness, and how thick, in metres.
    pub core: (LinearRgba, f32, f32),
    pub halo: (LinearRgba, f32, f32),
    /// From end to end; as thick as long is a ball.
    pub long: f32,
    /// Lumens of its own light, in the colour of the glow.
    pub light: f32,
}

pub struct Shot {
    pub what: What,
    pub look: Look,
    /// Metres a second, and the name of that number in feel.json.
    pub speed: (f32, &'static str),
    /// 0 flies straight, 1 falls as a stone does.
    pub falls: f32,
    /// Metres until it is spent.
    pub far: f32,
    /// Of a hundred, for whoever has `Health`, with its name in feel.json.
    pub harm: (f32, &'static str),
    pub kind: Kind,
    /// A `By::Blast` hurts everybody round it by itself (`dangers.rs`); then `harm` is only for whoever it hits, on top.
    pub by: By,
    /// Newton seconds, to what it meets; of a blast, as strong as it is (`breaking.rs`).
    pub push: f32,
    /// How hard a robot feels it, 1 being a quick cut with the sword; 0 not at all.
    pub strikes: f32,
    /// It bursts so wide, and hurts and pushes less towards the edge; 0 is only what it meets.
    pub bursts: f32,
    pub burns: bool,
    pub sparks: u32,
    pub flash: f32,
    /// It draws flames after it.
    pub trails: bool,
    /// It is of ice: it stays in what it meets for so many seconds, melts away at last, and slows a robot down.
    pub sticks: f32,
    /// What one hears when it goes by close to the ear.
    pub passes: Option<&'static str>,
}

/// So many stick at once, and the oldest makes room; for so many seconds a robot is slow after one; and so much of their length goes in.
const STUCK: usize = 12;
const COLD: f32 = 4.0;
const DEEP: f32 = 0.28;
/// Seconds in which it melts away at the end.
const MELTS: f32 = 2.5;
/// How much of what is under it the frost hides at most, how long it lies, in seconds, and how wide, in metres.
const THIN: f32 = 0.42;
const LIES: f32 = 4.5;
const FROSTED: f32 = 0.24;

/// So many bodies round a burst feel it as a blow.
const NEAREST: usize = 5;

/// So near it has to go by to be heard, in metres.
const CLOSE: f32 = 3.0;

const RED: LinearRgba = LinearRgba::rgb(1.0, 0.10, 0.045);

const EMBER: LinearRgba = LinearRgba::rgb(1.0, 0.30, 0.045);
const FROST: LinearRgba = LinearRgba::rgb(0.22, 0.58, 1.0);

pub const SHOTS: [Shot; 3] = [Shot {
    what: What::RobotBolt,
    look: Look { core: (LinearRgba::rgb(1.0, 0.72, 0.60), 30_000.0, 0.009), halo: (RED, 6_000.0, 0.11), long: 1.1, light: 30_000.0 },
    speed: (22.0, "robots.bolt"),
    falls: 0.0,
    far: 40.0,
    harm: (10.0, "robots.harm"),
    kind: Kind::Shot,
    by: By::Robot,
    // It knocks a bottle down and breaks no barrel.
    push: 5.0,
    strikes: 0.0,
    bursts: 0.0,
    burns: false,
    sparks: 10,
    flash: 90_000.0,
    trails: false,
    sticks: 0.0,
    passes: Some("bolt_passes"),
}, Shot {
    what: What::Fireball,
    look: Look { core: (LinearRgba::rgb(1.0, 0.82, 0.50), 34_000.0, 0.045), halo: (EMBER, 14_000.0, 0.26), long: 0.15, light: 220_000.0 },
    speed: (18.0, "spells.fire_speed"),
    falls: 0.35,
    far: 60.0,
    harm: (20.0, "spells.fire_harm"),
    kind: Kind::Fire,
    by: By::Blast,
    // A barrel within half a metre breaks.
    push: 26_000.0,
    strikes: 3.4,
    bursts: 2.5,
    burns: true,
    sparks: 45,
    flash: 260_000.0,
    trails: true,
    sticks: 0.0,
    passes: None,
}, Shot {
    what: What::IceSpike,
    look: Look { core: (LinearRgba::rgb(0.72, 0.90, 1.0), 9_000.0, 0.016), halo: (FROST, 3_000.0, 0.09), long: 0.42, light: 14_000.0 },
    speed: (30.0, "spells.ice_speed"),
    falls: 0.10,
    far: 50.0,
    harm: (12.0, "spells.ice_harm"),
    kind: Kind::Shot,
    by: By::Shot,
    // Each cracks a barrel a little less than it holds.
    push: 13.0,
    strikes: 1.3,
    bursts: 0.0,
    burns: false,
    // No sparks from ice, and no smoke with them: chips of it fly instead, below.
    sparks: 0,
    flash: 9_000.0,
    trails: false,
    sticks: 8.0,
    passes: None,
}];

impl What {
    fn shot(self) -> &'static Shot {
        &SHOTS[SHOTS.iter().position(|s| s.what == self).unwrap_or(0)]
    }
}

impl Shot {
    /// How much of its harm and push somebody so far from the burst gets.
    fn part(&self, far: f32) -> f32 {
        if self.bursts > 0.0 { (1.0 - far / self.bursts).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// What they are drawn with: made once, so that a shot costs no new paint.
#[derive(Resource)]
pub struct Kit {
    rod: Handle<Mesh>,
    /// One metre square, and what is drawn on it is brightest in the middle and nothing at the rim.
    pub sheet: Handle<Mesh>,
    /// Middle and glow of each, in the order of `SHOTS`.
    looks: Vec<[Handle<StandardMaterial>; 2]>,
    /// What burning ones have besides: the tongues they draw after them.
    pub tongues: Handle<StandardMaterial>,
    /// A spike of ice, one long and one thick, its point to +Y.
    pub ice: (Handle<Mesh>, Handle<Ice>),
    /// Its paint once it has struck, with less light of its own, and the frost round it, drawn on `sheet`.
    struck: Handle<Ice>,
    frost: Handle<StandardMaterial>,
}

/// A spike has hit something and stays in it.
#[derive(Message, Clone, Copy)]
struct Sticks {
    on: Entity,
    at: Transform,
    /// Which way the ground, or whatever it is, looks there.
    out: Vec3,
    /// Seconds.
    stays: f32,
}

/// This body has become so cold, for so many seconds: `robots.rs`.
#[derive(Message, Clone, Copy)]
pub struct Chilled {
    pub body: Entity,
    pub seconds: f32,
}

/// One that sticks: how long it still does, and how it stood at first.
#[derive(Component)]
struct Stuck(f32, Transform);

/// The frost where one went in, and how long it lies.
#[derive(Component)]
struct Frost(f32);

/// A sheet that always turns its face to the eye: all round, or about the way its parent points (its Y).
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Faces {
    Round,
    Along,
}

/// A sheet of fire is never twice the same: it turns, is mirrored and grows and shrinks, each by its own number.
#[derive(Component, Clone, Copy)]
pub struct Flickers {
    pub seed: u32,
    pub size: Vec2,
}

impl Flickers {
    /// How it stands at this moment, on top of facing the eye: turned about its own middle, and its size.
    fn now(&self, faces: Faces, t: f32) -> (Quat, Vec3) {
        let step = (t * 24.0) as u32;
        let r = |k: u32| pseudo_rand(self.seed.wrapping_mul(7919).wrapping_add(step.wrapping_mul(13)).wrapping_add(k));
        let mirrored = if r(0) < 0.5 { -1.0 } else { 1.0 };
        let grown = Vec2::new(0.88 + 0.24 * r(1), 0.82 + 0.36 * r(2));
        match faces {
            Faces::Round => (Quat::from_rotation_z(r(3) * std::f32::consts::TAU), (self.size * grown.x).extend(1.0) * Vec3::new(mirrored, 1.0, 1.0)),
            Faces::Along => (Quat::IDENTITY, (self.size * grown).extend(1.0) * Vec3::new(mirrored, 1.0, 1.0)),
        }
    }
}

/// It lights up what is round it, with so many lumens; but only the nearest of its sort does. Each with a light of its own cost
/// up to half a millisecond in a fight with five robots (31 December).
#[derive(Component)]
pub struct Lit {
    pub sort: Sort,
    pub colour: LinearRgba,
    pub lumens: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Muzzle,
    Flying,
    /// In the palm of whoever holds the spell book.
    Hand,
}

/// The one light there is for a sort.
#[derive(Component)]
struct Lamp(Sort);

#[derive(Component)]
struct Flying {
    shot: &'static Shot,
    vel: Vec3,
    left: f32,
    /// How strong it is: 1 is as its line has it.
    much: f32,
    /// It has been heard going by.
    passed: bool,
    /// Everything but whoever shot it.
    meets: SpatialQueryFilter,
}

impl Kit {
    /// `meets` leaves out whoever shoots.
    pub fn fire(&self, commands: &mut Commands, feel: &Feel, what: What, from: Vec3, way: Dir3, meets: SpatialQueryFilter) {
        self.throw(commands, feel, what, from, way, meets, 1.0);
    }

    /// The same, and so many times as strong: it is larger, too.
    #[allow(clippy::too_many_arguments)]
    pub fn throw(&self, commands: &mut Commands, feel: &Feel, what: What, from: Vec3, way: Dir3, meets: SpatialQueryFilter, much: f32) {
        let shot = what.shot();
        let look = &shot.look;
        let Some(paints) = SHOTS.iter().position(|s| s.what == what).and_then(|i| self.looks.get(i)) else { return };
        commands
            .spawn((
                (InArea, Layer::Things),
                Name::new(format!("Shot_{what:?}")),
                Flying { shot, vel: *way * feel.get(shot.speed.1, shot.speed.0), left: shot.far, much, passed: false, meets },
                Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Y, *way)).with_scale(Vec3::splat(grown(shot, 0.0, much))),
                Visibility::default(),
                Lit { sort: Sort::Flying, colour: look.halo.0, lumens: look.light * much },
            ))
            .with_children(|on| {
                let (thin, wide) = (look.core.2, look.halo.2);
                // The capsule is three high: its middle, and half a ball at each end.
                if shot.sticks > 0.0 {
                    on.spawn((Mesh3d(self.ice.0.clone()), MeshMaterial3d(self.ice.1.clone()), Transform::from_scale(spike(look)), NotShadowCaster));
                } else {
                    on.spawn((Mesh3d(self.rod.clone()), MeshMaterial3d(paints[0].clone()), Transform::from_scale(Vec3::new(thin, look.long / 3.0, thin)), NotShadowCaster));
                }
                // One glow along it, and a round one for whoever it comes at.
                if shot.trails {
                    // Two sheets of tongues behind it, one longer than the other, and a ragged ball for whoever looks after it.
                    for (seed, size) in [(1, Vec2::new(0.42, 1.15)), (2, Vec2::new(0.30, 0.75))] {
                        on.spawn((Faces::Along, Flickers { seed, size }, Mesh3d(self.sheet.clone()), MeshMaterial3d(self.tongues.clone()), Transform::from_xyz(0.0, 0.13 - size.y * 0.5, 0.0).with_scale(size.extend(1.0)), NotShadowCaster));
                    }
                    let size = Vec2::splat(wide * 2.0);
                    on.spawn((Faces::Round, Flickers { seed: 3, size }, Mesh3d(self.sheet.clone()), MeshMaterial3d(paints[1].clone()), Transform::from_scale(size.extend(1.0)), NotShadowCaster));
                    return;
                }
                for (faces, high) in [(Faces::Along, look.long * 1.3), (Faces::Round, wide * 2.0)] {
                    let across = if faces == Faces::Round { wide * 2.0 } else { wide };
                    on.spawn((faces, Mesh3d(self.sheet.clone()), MeshMaterial3d(paints[1].clone()), Transform::from_scale(Vec3::new(across, high, 1.0)), NotShadowCaster));
                }
            });
    }
}

/// How large it is after so many metres: fire leaves the hand small and spreads.
fn grown(shot: &Shot, flown: f32, much: f32) -> f32 {
    much.sqrt() * if shot.trails { 0.3 + 0.7 * (flown / 2.5).min(1.0) } else { 1.0 }
}

fn spike(look: &Look) -> Vec3 {
    Vec3::new(look.core.2 * 2.0, look.long, look.core.2 * 2.0)
}

/// Crystals cut into one mesh. Where a side is on the paint says how far it is to its edges: `ice.wesl`.
#[derive(Default)]
struct Cut {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
}

impl Cut {
    fn side(&mut self, corners: [(Vec3, [f32; 2]); 3]) {
        let [a, b, c] = corners.map(|c| c.0);
        let Ok(normal) = Dir3::new((b - a).cross(c - a)) else { return };
        for (p, uv) in corners {
            self.points.push(p);
            self.normals.push(*normal);
            self.uvs.push(uv);
        }
    }

    /// Six-sided and flat on every side, thickest near its back: a long point before that, a short blunt end behind.
    fn crystal(&mut self) {
        let rings = [(0.35, -0.5), (1.0, -0.26), (0.80, 0.08), (0.0, 0.5)];
        let corner = |k: usize, (r, y): (f32, f32)| {
            let turn = (k % 6) as f32 / 6.0 * std::f32::consts::TAU;
            // No two sides are quite as wide.
            let r = r * [1.0, 0.86, 1.05, 0.92, 1.0, 0.80][k % 6];
            Vec3::new(turn.cos() * r, y, turn.sin() * r)
        };
        // The left half of the paint is for sides with four corners, the right one for those with three.
        let three = [[0.51, 0.0], [0.99, 0.0], [0.75, 1.0]];
        for k in 0..6 {
            // Its back is one flat side: only the outer edge of this third of it is a real one.
            let cap = [[0.75, 0.0], [0.75, 0.0], [0.75, 0.5]];
            self.side([(corner(k, rings[0]), cap[0]), (corner(k + 1, rings[0]), cap[1]), (Vec3::Y * rings[0].1, cap[2])]);
            for pair in rings.windows(2) {
                let [a, b, c, d] = [corner(k, pair[0]), corner(k + 1, pair[0]), corner(k + 1, pair[1]), corner(k, pair[1])];
                if pair[1].0 == 0.0 {
                    self.side([(a, three[0]), (d, three[2]), (b, three[1])]);
                    continue;
                }
                let four = [[0.01, 0.0], [0.49, 0.0], [0.49, 1.0], [0.01, 1.0]];
                self.side([(a, four[0]), (d, four[3]), (b, four[1])]);
                self.side([(b, four[1]), (d, four[3]), (c, four[2])]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
    }
}

fn crystal() -> Cut {
    let mut cut = Cut::default();
    cut.crystal();
    cut
}

/// Where a spike so long goes into what it struck, from its middle.
fn enters(long: f32) -> f32 {
    long * (0.5 - DEEP)
}

/// Which way a spike lies once it sticks: a little steeper than it flew and each a little another way. Exactly along its flight,
/// whoever threw it would see nothing of it but its blunt end.
fn leans(way: Vec3, out: Vec3, at: Vec3) -> Vec3 {
    let own = |k: u32| pseudo_rand((at.x * 1000.0) as i32 as u32 ^ ((at.z * 1000.0) as i32 as u32).wrapping_mul(31_337) ^ k.wrapping_mul(7919)) - 0.5;
    let aside = Vec3::new(own(1), own(2), own(3)).reject_from_normalized(way).normalize_or(way.any_orthonormal_vector());
    // Never against the other turn: the two would cancel out, and it would lie along its flight after all.
    let aside = if aside.dot(out) > 0.0 { -aside } else { aside };
    (way - out * 0.35 + aside * 0.32).normalize_or(way)
}

/// Where it goes in, a breath of frost lies on what it struck: thin everywhere, torn at its border and full of holes, so that grass
/// and iron show through.
fn frost(p: Vec2) -> f32 {
    let far = p.length() + 0.95 * (ragged(p * 2.6 + 3.0) - 0.5) + 0.40 * (ragged(p * 8.0 + 9.0) - 0.5);
    let t = ((0.80 - far) / 0.55).clamp(0.0, 1.0);
    let torn = ((ragged(p * 6.5 + 21.0) * 0.55 + ragged(p * 17.0) * 0.45 - 0.34) / 0.34).clamp(0.0, 1.0);
    // Never up to the end of the sheet.
    THIN * t * (0.12 + 0.88 * torn) * ((1.0 - p.length()) / 0.12).clamp(0.0, 1.0)
}

fn frost_paint(images: &mut Assets<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgb(0.86, 0.94, 1.0),
        base_color_texture: Some(images.add(covers(frost))),
        emissive: LinearRgba::rgb(0.035, 0.05, 0.06),
        emissive_exposure_weight: 0.0,
        perceptual_roughness: 0.75,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    }
}

/// White everywhere, and as thick as `much` says at each place from -1 to 1.
fn covers(much: fn(Vec2) -> f32) -> Image {
    const SIZE: u32 = 128;
    let at = |i: u32| (i as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
    let dots = (0..SIZE * SIZE).flat_map(|i| [255, 255, 255, (much(Vec2::new(at(i % SIZE), at(i / SIZE))).clamp(0.0, 1.0) * 255.0).round() as u8]).collect();
    Image::new(Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 }, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

/// Spikes stay where they hit; on what moves they go along, and with what breaks they are gone.
fn stick(mut commands: Commands, kit: Option<Res<Kit>>, mut new: MessageReader<Sticks>, stuck: Query<(Entity, &Stuck)>, (bodies, kinds, places): (Query<&ColliderOf>, Query<&RigidBody>, Query<&GlobalTransform>)) {
    let Some(kit) = kit else { return };
    let mut old: Vec<_> = stuck.iter().map(|(e, s)| (s.0, e)).collect();
    old.sort_by(|a, b| b.0.total_cmp(&a.0));
    for it in new.read() {
        let Ok(place) = places.get(it.on) else { continue };
        if old.len() >= STUCK && let Some((_, oldest)) = old.pop() {
            commands.entity(oldest).try_despawn();
        }
        let still = kinds.get(bodies.get(it.on).map_or(it.on, |c| c.body)).is_ok_and(|k| k.is_static());
        let at = if still { it.at } else { GlobalTransform::from(it.at).reparented_to(place) };
        let mut spike = commands.spawn(((InArea, Layer::Things), Name::new("Ice_Spike"), Stuck(it.stays, at), Mesh3d(kit.ice.0.clone()), MeshMaterial3d(kit.struck.clone()), NotShadowCaster, at));
        if !still {
            spike.insert(ChildOf(it.on));
        }
        let spike = spike.id();
        // Flat on what was struck, a hair above it.
        let lies = it.at.transform_point(Vec3::Y * enters(1.0)) + it.out * 0.006;
        let lies = Transform::from_translation(lies).with_rotation(Quat::from_rotation_arc(Vec3::Z, it.out.normalize_or(Vec3::Y))).with_scale(Vec3::splat(FROSTED));
        let lies = if still { lies } else { GlobalTransform::from(lies).reparented_to(place) };
        let mut frost = commands.spawn(((InArea, Layer::Things), Name::new("Ice_Frost"), Frost(LIES), Mesh3d(kit.sheet.clone()), MeshMaterial3d(kit.frost.clone()), NotShadowCaster, lies));
        if !still {
            frost.insert(ChildOf(it.on));
        }
        // Only those that are there already make room.
        old.insert(0, (it.stays, spike));
    }
}

/// It ends where it struck, and now and then a drop falls from it.
fn melt(mut commands: Commands, time: Res<Time>, mut stuck: Query<(Entity, &mut Stuck, &mut Transform, &GlobalTransform)>, mut drops: MessageWriter<Spray>) {
    let dt = time.delta_secs();
    for (one, mut it, mut at, there) in &mut stuck {
        let was = it.0;
        it.0 -= dt;
        // Each at moments of its own, more of them at the end.
        let every = if it.0 < MELTS { 0.45 } else { 1.7 };
        let own = one.to_bits() as u32 as f32 * 0.37;
        if ((was + own) / every).floor() != ((it.0 + own) / every).floor() {
            drops.write(Spray { at: there.transform_point(Vec3::Y * -0.1), push: Vec3::NEG_Y * 0.1, drops: 1, wide: 0.01, mist: 0.0 });
        }
        if it.0 <= 0.0 {
            commands.entity(one).try_despawn();
        } else if it.0 < MELTS {
            let k = it.0 / MELTS;
            let high = 0.35 + 0.65 * k;
            at.scale = it.1.scale * Vec3::new(k.sqrt(), high, k.sqrt());
            // It draws back to where it went in, or its point would come out into the air.
            at.translation = it.1.translation + it.1.rotation * Vec3::Y * enters(it.1.scale.y) * (1.0 - high);
        }
    }
}

/// The frost is gone before its spike: it shrinks away.
fn thaw(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Frost, &mut Transform)>) {
    for (one, mut left, mut at) in &mut all {
        left.0 -= time.delta_secs();
        if left.0 <= 0.0 {
            commands.entity(one).try_despawn();
        } else if left.0 < MELTS {
            at.scale = Vec3::splat(FROSTED * (left.0 / MELTS).sqrt());
        }
    }
}

/// When all that flies has gone on.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Flies;

/// Whether anything flies, sticks or glows: also in the hand, at a robot's muzzle and in a gust, whose sheets `face` turns to the eye.
#[allow(clippy::type_complexity)]
fn anything(
    there: Query<(), Or<(With<Flying>, With<Stuck>, With<Frost>)>>,
    mut sticks: MessageReader<Sticks>,
    lit: Query<&Lit>,
    sheets: Query<&ChildOf, With<Faces>>,
    seen: Query<&Visibility>,
    mut awake: Local<crate::state::Awake>,
) -> bool {
    let comes = sticks.read().count() > 0;
    let shows = || sheets.iter().any(|of| seen.get(of.parent()).is_ok_and(|seen| *seen != Visibility::Hidden));
    awake.while_(comes || !there.is_empty() || lit.iter().any(|lit| lit.lumens > 0.0) || shows())
}

pub struct ShotsPlugin;

impl Plugin for ShotsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Sticks>().add_message::<Chilled>();
        app.add_systems(OnEnter(AppState::Building), kit).add_systems(Update, (fly.in_set(Flies), (face, shine, (stick, melt, thaw).chain())).chain().in_set(crate::state::Playing).run_if(anything));
    }
}

/// Nothing at the rim, and no step on the way there.
fn soft(from_middle: f32) -> f32 {
    let t = (1.0 - from_middle).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t) * t
}

/// White in the middle, black at the rim, for what is added to the picture.
fn soft_dot() -> Image {
    const SIZE: u32 = 64;
    let at = |i: u32| (i as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
    let dots = (0..SIZE * SIZE)
        .flat_map(|i| {
            let much = (soft(at(i % SIZE).hypot(at(i / SIZE))) * 255.0).round() as u8;
            [much, much, much, 255]
        })
        .collect();
    let size = Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

/// Between 0 and 1, smooth from one whole number to the next.
fn rough(p: Vec2) -> f32 {
    let (at, t) = (p.floor(), p.fract_gl());
    let t = t * t * (Vec2::splat(3.0) - 2.0 * t);
    let corner = |x: f32, y: f32| pseudo_rand(((at.x + x) as i32 as u32).wrapping_mul(1619) ^ ((at.y + y) as i32 as u32).wrapping_mul(31_337));
    corner(0.0, 0.0).lerp(corner(1.0, 0.0), t.x).lerp(corner(0.0, 1.0).lerp(corner(1.0, 1.0), t.x), t.y)
}

/// The same, coarse and fine together.
pub(super) fn ragged(p: Vec2) -> f32 {
    rough(p) * 0.55 + rough(p * 2.1 + 17.0) * 0.30 + rough(p * 4.3 + 5.0) * 0.15
}

/// A ball of fire, by a place from -1 to 1: hot in the middle, torn at the rim. 1 is hottest.
fn ball(p: Vec2) -> f32 {
    let out = p.length();
    // Along the rim in steps that close.
    let round = p.normalize_or(Vec2::X) * 2.6;
    let rim = 0.34 + 0.60 * ragged(round + Vec2::splat(9.0 - out * 1.7));
    let heat = (1.0 - out / rim).clamp(0.0, 1.0);
    heat * heat * (1.0 - ((out - 0.8) / 0.2).clamp(0.0, 1.0))
}

/// Tongues that stream from a round head near the top: y is 1 there and -1 at their tips.
pub fn tongues(p: Vec2) -> f32 {
    let back = ((0.6 - p.y) / 1.6).clamp(0.0, 1.0);
    // They sway more the further back they are, and between them it is torn.
    let x = p.x + (rough(Vec2::new(4.0, p.y * 2.2 + 20.0)) - 0.5) * 0.8 * back;
    let out = Vec2::new(x / (0.62 - 0.12 * back), (p.y - 0.6) / if p.y > 0.6 { 0.38 } else { 1.6 }).length();
    let torn = rough(Vec2::new(x * 4.5 + 3.0, p.y * 1.7 + 8.0)) * 0.65 + rough(Vec2::new(x * 10.0 + 1.0, p.y * 3.6 + 4.0)) * 0.35;
    let heat = (1.0 - out - (torn * 1.5 - 0.35) * back.powf(0.6)).clamp(0.0, 1.0);
    (heat * 1.25).min(1.0) * (1.0 - ((p.x.abs() - 0.85) / 0.15).clamp(0.0, 1.0))
}

/// Fire drawn on a sheet: yellow white where it is hottest, then orange, and red where it ends.
fn drawn_fire(heat: fn(Vec2) -> f32, [wide, high]: [u32; 2]) -> Image {
    let at = |i: u32, of: u32| (i as f32 + 0.5) / of as f32 * 2.0 - 1.0;
    let dots = (0..wide * high)
        .flat_map(|i| {
            let h = heat(Vec2::new(at(i % wide, wide), -at(i / wide, high)));
            [h.powf(0.9), 0.80 * h.powf(1.9), 0.42 * h.powf(3.4)].map(|c| (c * 255.0).round() as u8).into_iter().chain([255])
        })
        .collect();
    let size = Extent3d { width: wide, height: high, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

/// The tongues again as they stand in the hand, close to the eye: darker streaks run up in them, and they are never all white.
fn streaked(p: Vec2) -> f32 {
    let runs = rough(Vec2::new(p.x * 5.5 + 9.0, p.y * 1.3 + 2.0)) * 0.6 + rough(Vec2::new(p.x * 12.0 + 4.0, p.y * 2.8 + 6.0)) * 0.4;
    tongues(p).powf(1.25) * (0.42 + 0.85 * runs).min(1.0)
}

pub fn hand_fire(images: &mut Assets<Image>) -> StandardMaterial {
    StandardMaterial { emissive_texture: Some(images.add(drawn_fire(streaked, [128, 320]))), ..glow_paint(images, LinearRgba::WHITE, 6_000.0) }
}

/// Paint for a ball of fire, for a sheet that `Flickers`.
fn fire_paint(images: &mut Assets<Image>, bright: f32) -> StandardMaterial {
    StandardMaterial { emissive_texture: Some(images.add(drawn_fire(ball, [128, 128]))), ..glow_paint(images, LinearRgba::WHITE, bright) }
}

/// Paint for a sheet that glows and has no rim.
pub fn glow_paint(images: &mut Assets<Image>, colour: LinearRgba, bright: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::BLACK,
        emissive: colour * bright,
        emissive_texture: Some(images.add(soft_dot())),
        emissive_exposure_weight: 1.0,
        // A sheet that shone in the light would show that it is one.
        reflectance: 0.0,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

fn kit(mut commands: Commands, area: Res<CurrentArea>, mut ices: ResMut<Assets<Ice>>, mut meshes: ResMut<Assets<Mesh>>, mut paints: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mut paint = |(colour, bright, _): (LinearRgba, f32, f32)| {
        paints.add(StandardMaterial { base_color: Color::BLACK, emissive: colour * bright, emissive_exposure_weight: 1.0, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() })
    };
    let cores: Vec<_> = SHOTS.iter().map(|s| paint(s.look.core)).collect();
    let looks = cores.into_iter().zip(&SHOTS).map(|(core, s)| {
        let halo = if s.trails { fire_paint(&mut images, s.look.halo.1) } else { glow_paint(&mut images, s.look.halo.0, s.look.halo.1) };
        [core, paints.add(halo)]
    }).collect();
    let tongues = StandardMaterial { emissive_texture: Some(images.add(drawn_fire(tongues, [96, 256]))), ..glow_paint(&mut images, LinearRgba::WHITE, 11_000.0) };
    let ice = (meshes.add(crystal().mesh()), ices.add(Ice::new(&area, 2.6)));
    let (struck, frost) = (ices.add(Ice::new(&area, 0.5)), paints.add(frost_paint(&mut images)));
    commands.insert_resource(Kit { ice, struck, frost, rod: meshes.add(Capsule3d::new(1.0, 1.0)), sheet: meshes.add(Rectangle::new(1.0, 1.0)), looks, tongues: paints.add(tongues) });
    for sort in [Sort::Muzzle, Sort::Flying, Sort::Hand] {
        commands.spawn((InArea, Name::new(format!("Lamp_{sort:?}")), Lamp(sort), Transform::default(), Visibility::Hidden, PointLight { intensity: 0.0, range: 7.0, radius: 0.05, shadow_maps_enabled: false, ..default() }));
    }
}

/// How such a sheet has to stand in the world, with `along` the way its parent points.
fn turned(faces: Faces, eye: &Transform, at: Vec3, along: Vec3) -> Quat {
    let to_eye = (eye.translation - at).reject_from(along);
    match faces {
        // Looked at from straight ahead there is no better side than another.
        Faces::Along if to_eye.length() > 1e-3 => {
            let z = to_eye.normalize();
            Quat::from_mat3(&Mat3::from_cols(along.cross(z), along, z))
        }
        _ => eye.rotation,
    }
}

fn face(
    time: Res<Time>,
    eye: Single<&Transform, (With<PlayerCamera>, Without<Faces>)>,
    parents: Query<(&GlobalTransform, &Transform, Has<Flying>), Without<Faces>>,
    mut sheets: Query<(&Faces, &ChildOf, &mut Transform, Option<&Flickers>)>,
) {
    for (faces, of, mut at, flickers) in &mut sheets {
        let Ok((there, now, flies)) = parents.get(of.parent()) else { continue };
        // One that has only just been shot has no place in the world yet but this.
        let (place, stands) = if flies { (now.translation, now.rotation) } else { (there.translation(), there.rotation()) };
        at.rotation = stands.inverse() * turned(*faces, &eye, place, stands * Vec3::Y);
        if let Some(flickers) = flickers {
            let (turn, size) = flickers.now(*faces, time.elapsed_secs());
            (at.rotation, at.scale) = (at.rotation * turn, size);
        }
    }
}

/// The nearest of each sort lights up what is round it.
fn shine(
    eye: Single<&Transform, (With<PlayerCamera>, Without<Lamp>)>,
    all: Query<(&Lit, &GlobalTransform, &Transform, Has<Flying>), Without<Lamp>>,
    mut lamps: Query<(&Lamp, &mut Transform, &mut Visibility, &mut PointLight)>,
) {
    for (lamp, mut at, mut seen, mut light) in &mut lamps {
        let near = all
            .iter()
            .filter(|(lit, ..)| lit.sort == lamp.0 && lit.lumens > 0.0)
            .map(|(lit, there, now, flies)| (lit, if flies { now.translation } else { there.translation() }))
            .min_by(|a, b| a.1.distance_squared(eye.translation).total_cmp(&b.1.distance_squared(eye.translation)));
        seen.set_if_neq(if near.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((lit, place)) = near {
            at.translation = place;
            (light.color, light.intensity) = (lit.colour.into(), lit.lumens);
            // What is bright is large as well: a point would be a hard spot on a floor that shines.
            light.radius = rifle::wide(lit.lumens);
        }
    }
}

/// Where on the piece from here to there it is nearest to the ear, if it is past it at the end of that, and not further off than `CLOSE`.
fn goes_by(from: Vec3, to: Vec3, ear: Vec3) -> Option<Vec3> {
    let way = to - from;
    let t = (ear - from).dot(way) / way.length_squared().max(1e-9);
    let nearest = from + way * t.max(0.0);
    (t < 1.0 && nearest.distance(ear) < CLOSE).then_some(nearest)
}

fn fly(
    mut commands: Commands,
    (time, feel, open): (Res<Time>, Res<Feel>, Res<Portals>),
    (space, sea): (SpatialQuery, Result<Sea, SystemParamValidationError>),
    (bodies, places): (Query<&ColliderOf>, Query<&GlobalTransform, Without<Flying>>),
    living: Query<(Entity, &Transform), (With<Health>, Without<Flying>)>,
    eye: Option<Single<&Transform, (With<PlayerCamera>, Without<Flying>)>>,
    mut flying: Query<(Entity, &mut Flying, &mut Transform)>,
    (mut harms, mut blows, mut struck, mut bursts, mut fumes, mut ignites, mut brands, mut wet, mut ui): (MessageWriter<Harm>, MessageWriter<Blow>, MessageWriter<Struck>, MessageWriter<Burst>, MessageWriter<Fumes>, MessageWriter<Ignite>, MessageWriter<rifle::Brand>, (MessageWriter<Splash>, MessageWriter<Dust>, MessageWriter<Sticks>, MessageWriter<Chilled>, MessageWriter<Spray>, MessageWriter<Jar>), MessageWriter<ToUi>),
) {
    let dt = time.delta_secs();
    for (one, mut it, mut at) in &mut flying {
        let shot = it.shot;
        it.vel.y -= FALLS * shot.falls * dt;
        let mut goes = (it.vel.length() * dt).min(it.left);
        it.left -= goes;
        if shot.trails {
            // So many for every metre, however fast the pictures come: small flames that run after it, a thread of smoke, sparks that fall.
            let (was, flown) = (shot.far - it.left - goes, shot.far - it.left);
            let due = |each: f32| (was / each) as u32 != (flown / each) as u32;
            let big = it.much.sqrt();
            if due(0.25) {
                fumes.write(Fumes { at: at.translation, push: it.vel * 0.30 + Vec3::Y * 0.2, count: 1, wide: 0.03, size: 0.055 * big, fire: true });
            }
            if due(1.1) {
                fumes.write(Fumes { at: at.translation, push: it.vel * 0.04 + Vec3::Y * 0.2, count: 1, wide: 0.02, size: 0.035 * big, fire: false });
            }
            if due(0.8) {
                bursts.write(Burst { at: at.translation, sparks: 2 });
            }
            at.scale = Vec3::splat(grown(shot, flown, it.much));
        }
        // Through a portal and on, but not for ever within one picture.
        for _ in 0..4 {
            let Ok(way) = Dir3::new(it.vel) else { break };
            let hit = space.cast_ray(at.translation, way, goes, true, &it.meets);
            let far = hit.map_or(goes, |h| h.distance);
            if let Some((d, on)) = rifle::enters(&open, at.translation, *way, (far + 0.3).min(goes)) {
                it.vel = on.turns() * it.vel;
                at.translation = on.place(at.translation + *way * d) + it.vel.normalize_or_zero() * 0.02;
                goes = (goes - d).max(0.0);
                continue;
            }
            let was = at.translation;
            at.translation += *way * far;
            // Not when it ends at one's own chest.
            if hit.is_none_or(|h| !living.contains(bodies.get(h.entity).map_or(h.entity, |c| c.body)))
                && let (false, Some(what), Some(eye)) = (it.passed, shot.passes, &eye)
                && let Some(near) = goes_by(was, at.translation, eye.translation)
            {
                it.passed = true;
                ui.write(happens(eye, what, near, 1.0 - near.distance(eye.translation) / CLOSE, 6.0));
            }
            let Some(hit) = hit else {
                // Fire goes out in water, with a hiss and a cloud of steam; ice goes in with a splash.
                if (shot.burns || shot.sticks > 0.0)
                    && let Some(top) = sea.as_ref().ok().and_then(|sea| sea.surface(at.translation))
                    && at.translation.y < top
                {
                    let there = at.translation.with_y(top);
                    it.left = 0.0;
                    wet.0.write(Splash { at: there, strength: if shot.burns { 0.5 } else { 0.2 } * it.much });
                    if shot.burns {
                        wet.1.write(Dust { at: there + Vec3::Y * 0.1, push: Vec3::Y * 1.6, wide: 0.35, puffs: 10 });
                    }
                    if shot.burns && let Some(eye) = &eye {
                        ui.write(happens(eye, "hiss", there, 1.0, 20.0));
                    }
                }
                break;
            };
            it.left = 0.0;
            if let Some(eye) = &eye {
                let what = if shot.bursts > 0.0 { Some(("fire_burst", 34.0)) } else if shot.sticks > 0.0 { Some(("ice_hits", 16.0)) } else { None };
                if let Some((what, reach)) = what {
                    ui.write(happens(eye, what, at.translation, 0.5 * it.much, reach));
                    if shot.bursts > 0.0 {
                        wet.5.write(Jar { at: at.translation, much: 0.8 * it.much, reach: 5.0 });
                    }
                }
            }
            let body = bodies.get(hit.entity).map_or(hit.entity, |c| c.body);
            let (wide, much) = (shot.bursts * it.much.sqrt(), feel.get(shot.harm.1, shot.harm.0) * it.much);
            for (on, place) in &living {
                let part = if on == body { 1.0 } else if shot.by == By::Blast { 0.0 } else { shot.part(place.translation.distance(at.translation)) };
                if part > 0.0 {
                    harms.write(Harm { on, much: much * part, kind: shot.kind, from: Some(at.translation - *way) });
                }
            }
            if shot.bursts > 0.0 {
                blows.write(Blow { at: at.translation, push: Vec3::Y * shot.push * it.much, wide, by: shot.by, on: None });
            } else if !living.contains(body) {
                blows.write(Blow { at: at.translation, push: *way * shot.push * it.much, wide: 0.1, by: shot.by, on: Some(body) });
            }
            if shot.strikes > 0.0 {
                struck.write(Struck { body, at: at.translation, push: *way * shot.strikes * it.much });
                // And what is round a burst, the nearest of it: a robot is many bodies, and not each is to be knocked off at once.
                let mut near: Vec<(f32, Entity, Vec3)> = vec![];
                if wide > 0.0 {
                    for part in space.shape_intersections(&Collider::sphere(wide), at.translation, Quat::IDENTITY, &it.meets) {
                        let other = bodies.get(part).map_or(part, |c| c.body);
                        if let Ok(place) = places.get(other)
                            && other != body
                            && !near.iter().any(|n| n.1 == other)
                        {
                            near.push((place.translation().distance(at.translation), other, place.translation()));
                        }
                    }
                }
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (far, body, place) in near.into_iter().take(NEAREST).filter(|n| n.0 < wide) {
                    struck.write(Struck { body, at: place, push: (place - at.translation).normalize_or(Vec3::Y) * shot.strikes * it.much * (1.0 - far / wide) });
                }
            }
            // Not in anybody alive: it would stand before their own eyes.
            if shot.sticks > 0.0 && !living.contains(body) {
                let size = spike(&shot.look) * it.much.sqrt();
                let into = leans(*way, hit.normal, at.translation);
                let lies = Transform::from_translation(at.translation - into * enters(size.y)).with_rotation(Quat::from_rotation_arc(Vec3::Y, into)).with_scale(size);
                wet.2.write(Sticks { on: hit.entity, at: lies, out: hit.normal, stays: shot.sticks });
                wet.3.write(Chilled { body, seconds: COLD * it.much });
                wet.4.write(Spray { at: at.translation + hit.normal * 0.05, push: hit.normal * 1.6 + Vec3::Y * 0.6, drops: 7, wide: 0.05, mist: 0.0 });
            }
            if shot.trails {
                fumes.write(Fumes { at: at.translation + hit.normal * 0.15, push: hit.normal * 2.2 + Vec3::Y * 1.0, count: 20, wide: 0.28 * it.much, size: 0.32, fire: true });
                fumes.write(Fumes { at: at.translation + hit.normal * 0.4, push: hit.normal * 1.1 + Vec3::Y * 1.3, count: 14, wide: 0.55 * it.much, size: 0.26, fire: false });
            }
            if shot.burns {
                brands.write(rifle::Brand { at: at.translation, normal: hit.normal, wide: 1.1 * it.much.sqrt(), on: hit.entity });
                ignites.write(Ignite(body));
            }
            // Nobody is to see sparks fly from their own chest.
            if !living.contains(body) {
                // With many sparks at once comes the pale smoke of a fireplace, lit from below; a ball of fire has its own.
                let at_once = if shot.trails { 2 } else { shot.sparks };
                for _ in 0..shot.sparks / at_once.max(1) {
                    bursts.write(Burst { at: at.translation + hit.normal * 0.03, sparks: at_once });
                }
            }
            rifle::flash(&mut commands, at.translation + hit.normal * 0.1, shot.flash * it.much, shot.look.halo.0);
            break;
        }
        at.rotation = Quat::from_rotation_arc(Vec3::Y, it.vel.normalize_or(Vec3::Y));
        if it.left <= 0.0 {
            commands.entity(one).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::motion::tests::{TICK, block, world};

    #[test]
    fn each_has_its_line_and_its_numbers_are_in_the_file() {
        let feel = Feel::of_the_file();
        for shot in &SHOTS {
            assert_eq!(shot.what.shot().what, shot.what);
            assert_eq!(feel.came_as(shot.speed.1), Some(shot.speed.0), "{}", shot.speed.1);
            assert_eq!(feel.came_as(shot.harm.1), Some(shot.harm.0), "{}", shot.harm.1);
        }
    }

    /// Fires along +X at somebody ten metres off, with a wall between them or not, and says what harm came of it.
    fn harm(wall: bool, shot: &'static Shot) -> f32 {
        let mut app = world(if wall { vec![block(Vec3::new(0.05, 3.0, 4.0), Vec3::new(5.0, 1.5, 0.0))] } else { vec![] });
        app.add_message::<Harm>().add_message::<Blow>().add_message::<Burst>().add_message::<Ignite>().add_message::<ToUi>().add_message::<Struck>().add_message::<Fumes>().add_message::<rifle::Brand>().add_message::<Splash>().add_message::<Jar>().add_message::<Spray>().add_message::<Dust>().add_message::<Sticks>().add_message::<Chilled>().init_resource::<Portals>().init_resource::<Feel>();
        app.add_systems(Update, fly);
        let at = Transform::from_xyz(10.0, 1.0, 0.0);
        app.world_mut().spawn((Health::default(), RigidBody::Kinematic, Collider::capsule(0.3, 1.15), at));
        app.update();
        app.world_mut().spawn((Flying { shot, vel: Vec3::X * shot.speed.0, left: shot.far, much: 1.0, passed: false, meets: default() }, Transform::from_xyz(0.0, 1.0, 0.0)));
        let mut all = 0.0;
        for _ in 0..(3.0 / TICK.as_secs_f32()) as usize {
            app.update();
            all += app.world_mut().resource_mut::<Messages<Harm>>().drain().map(|h| h.much).sum::<f32>();
        }
        assert_eq!(app.world_mut().query::<&Flying>().iter(app.world()).count(), 0, "it is spent");
        all
    }

    #[test]
    fn it_hits_once_and_not_through_a_wall() {
        for shot in &SHOTS {
            assert_eq!((harm(false, shot), harm(true, shot)), (shot.harm.0, 0.0), "{:?}", shot.what);
        }
    }

    #[test]
    fn it_is_heard_once_it_is_past_and_only_close_by() {
        let ear = Vec3::new(10.0, 1.6, 1.0);
        assert_eq!(goes_by(Vec3::Y, Vec3::new(9.0, 1.0, 0.0), ear), None, "still coming");
        assert!(goes_by(Vec3::new(9.8, 1.0, 0.0), Vec3::new(10.2, 1.0, 0.0), ear).is_some_and(|at| at.distance(Vec3::new(10.0, 1.0, 0.0)) < 1e-3));
        assert_eq!(goes_by(Vec3::new(9.8, 1.0, -4.0), Vec3::new(10.2, 1.0, -4.0), ear), None, "too far off");
    }

    #[test]
    fn a_sheet_shows_the_eye_its_face() {
        let eye = Transform::from_xyz(3.0, 2.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y);
        for along in [Vec3::X, Vec3::new(1.0, 2.0, -0.5).normalize()] {
            let turn = turned(Faces::Along, &eye, Vec3::ZERO, along);
            assert!((turn * Vec3::Y).distance(along) < 1e-3 && turn.is_normalized());
            assert!((turn * Vec3::Z).dot(eye.translation) > 0.0 && (turn * Vec3::X).dot(eye.translation).abs() < 1e-3);
        }
        assert_eq!(turned(Faces::Round, &eye, Vec3::ZERO, Vec3::X), eye.rotation);
        assert!(turned(Faces::Along, &eye, Vec3::ZERO, eye.translation.normalize()).is_finite());
    }

    #[test]
    fn a_glow_has_no_rim() {
        assert_eq!((soft(0.0), soft(1.0), soft(1.4)), (1.0, 0.0, 0.0));
        assert!((1..20).all(|i| soft(i as f32 / 20.0) < soft((i - 1) as f32 / 20.0)) && soft(0.95) < 0.01);
    }

    #[test]
    fn only_the_nearest_lights_up_the_room() {
        let mut app = App::new();
        app.add_systems(Update, shine);
        app.world_mut().spawn((PlayerCamera::default(), Transform::default()));
        let lamp = app.world_mut().spawn((Lamp(Sort::Muzzle), Transform::default(), Visibility::Hidden, PointLight::default())).id();
        let glows = [(9.0, 500.0), (4.0, 300.0), (1.0, 0.0)].map(|(x, lumens)| {
            let at = Transform::from_xyz(x, 0.0, 0.0);
            app.world_mut().spawn((Lit { sort: Sort::Muzzle, colour: RED, lumens }, at, GlobalTransform::from(at))).id()
        });
        app.update();
        let has = |app: &App| (app.world().get::<PointLight>(lamp).unwrap().intensity, app.world().get::<Transform>(lamp).unwrap().translation.x, *app.world().get::<Visibility>(lamp).unwrap());
        assert_eq!(has(&app), (300.0, 4.0, Visibility::Inherited));
        for g in glows {
            app.world_mut().get_mut::<Lit>(g).unwrap().lumens = 0.0;
        }
        app.update();
        assert_eq!(has(&app).2, Visibility::Hidden);
    }

    /// A sheet whose rim is not quite dark shows that it is one.
    #[test]
    fn fire_ends_before_its_sheet_does() {
        for k in 0..=100 {
            let a = k as f32 / 50.0 - 1.0;
            for p in [Vec2::new(a, 1.0), Vec2::new(a, -1.0), Vec2::new(1.0, a), Vec2::new(-1.0, a)] {
                assert!(ball(p) < 0.004 && tongues(p) < 0.004, "{p}: {} {}", ball(p), tongues(p));
            }
        }
        assert!(ball(Vec2::ZERO) > 0.9 && tongues(Vec2::new(0.0, 0.6)) > 0.3);
    }

    #[test]
    fn a_spike_looks_outwards_on_every_side() {
        let cut = crystal();
        assert!(cut.points.len() == cut.normals.len() && cut.points.len() >= 6 * 6 * 3);
        for (p, n) in cut.points.chunks(3).zip(cut.normals.chunks(3)) {
            assert!(((p[0] + p[1] + p[2]) / 3.0 + Vec3::Y * 0.1).dot(n[0]) > 0.0, "{p:?} {}", n[0]);
        }
    }

    #[test]
    fn the_flame_in_the_hand_has_light_and_dark_in_it() {
        let inside: Vec<f32> = (0..400).map(|i| Vec2::new((i % 20) as f32 / 20.0 - 0.5, (i / 20) as f32 / 16.0 - 0.4)).filter(|p| tongues(*p) > 0.5).map(streaked).collect();
        let mean = inside.iter().sum::<f32>() / inside.len() as f32;
        let apart = (inside.iter().map(|h| (h - mean).powi(2)).sum::<f32>() / inside.len() as f32).sqrt();
        assert!(inside.len() > 40 && (0.3..0.8).contains(&mean) && apart > 0.08, "{} {mean} {apart}", inside.len());
    }

    #[test]
    fn frost_is_thin_torn_and_gone_at_the_border() {
        let at = |i: usize| (i as f32 + 0.5) / 40.0 * 2.0 - 1.0;
        let inside: Vec<f32> = (0..1600).map(|i| Vec2::new(at(i % 40), at(i / 40))).filter(|p| p.length() < 0.45).map(frost).collect();
        let mean = inside.iter().sum::<f32>() / inside.len() as f32;
        let bare = inside.iter().filter(|f| **f < THIN * 0.3).count() as f32 / inside.len() as f32;
        assert!((0.10..0.33).contains(&mean) && bare > 0.10, "it hides {mean} of what is under it, and {bare} of it is holes");
        let round: Vec<f32> = (0..64).map(|k| Vec2::from_angle(k as f32 / 64.0 * std::f32::consts::TAU)).map(|way| (0..50).rev().map(|i| i as f32 / 50.0).find(|r| frost(way * *r) > 0.06).unwrap_or(0.0)).collect();
        let (least, most) = (round.iter().copied().fold(1.0, f32::min), round.iter().copied().fold(0.0, f32::max));
        assert!(most - least > 0.2, "its border is ragged: {least} to {most}");
        assert!((0..64).all(|k| frost(Vec2::from_angle(k as f32)) < 1e-4));
    }

    #[test]
    fn a_spike_lies_so_that_who_threw_it_sees_its_length() {
        for i in 0..2000 {
            let way = Vec3::new(0.3, -0.6 - (i % 60) as f32 * 0.02, 1.0).normalize();
            for out in [Vec3::Y, -way, Vec3::NEG_Z] {
                let into = leans(way, out, Vec3::new(i as f32 * 0.37, 1.0, 4.0 - i as f32 * 0.11));
                let turned = into.angle_between(way).to_degrees();
                assert!((12.0..45.0).contains(&turned), "{turned}");
                assert!(into.dot(out) < -0.2, "it goes in, not along");
            }
        }
    }

    #[test]
    fn spikes_stay_a_while_and_the_oldest_makes_room() {
        let mut app = App::new();
        app.init_resource::<Time>().add_message::<Sticks>().add_message::<Spray>();
        app.insert_resource(Kit { rod: default(), sheet: default(), looks: vec![], tongues: default(), ice: default(), struck: default(), frost: default() });
        app.add_systems(Update, (stick, melt).chain());
        let wall = app.world_mut().spawn((RigidBody::Static, GlobalTransform::default())).id();
        let crate_ = app.world_mut().spawn((RigidBody::Dynamic, Transform::from_xyz(5.0, 0.0, 0.0), GlobalTransform::from_xyz(5.0, 0.0, 0.0))).id();
        let many = |app: &mut App| app.world_mut().query::<&Stuck>().iter(app.world()).count();
        for on in std::iter::repeat_n(wall, STUCK + 3).chain([crate_]) {
            app.world_mut().write_message(Sticks { on, at: Transform::from_xyz(6.0, 0.0, 0.0), out: Vec3::Y, stays: 8.0 });
            app.update();
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(20));
        }
        app.update();
        assert_eq!(many(&mut app), STUCK);
        let along: Vec<_> = app.world_mut().query_filtered::<(&ChildOf, &Transform), With<Stuck>>().iter(app.world()).map(|(of, at)| (of.parent(), at.translation.x)).collect();
        assert_eq!(along, [(crate_, 1.0)], "it goes along with what moves");
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(9));
        app.update();
        app.update();
        assert_eq!(many(&mut app), 0);
    }

    #[test]
    fn a_burst_hurts_less_further_off() {
        let fire = What::Fireball.shot();
        assert_eq!((fire.part(0.0), fire.part(fire.bursts / 2.0), fire.part(fire.bursts + 1.0)), (1.0, 0.5, 0.0));
        assert_eq!(What::RobotBolt.shot().part(0.1), 0.0);
    }
}
