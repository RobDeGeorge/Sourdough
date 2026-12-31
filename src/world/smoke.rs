//! Smoke and sparks. Hot air rises, cools and spreads, and the wind has its
//! way with it. Smoke is one body of air: its puffs drag and push each other,
//! roll over at the edge of a rising column, and swirl behind whatever moves
//! through them (`mingle`). Everything airborne is one mesh, rebuilt each frame.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::day::Now;
use super::wind::wind_at;
use super::brook::Ponds;
use super::origin::Origin;
use super::tide::Tide;
use super::{Blaze, Burst, Drips, Dust, Splash, Spray, pseudo_rand};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::motion::Motion;
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct SmokeMaterial {
    #[uniform(0)]
    unused: Vec4,
}

impl Material for SmokeMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/smoke.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Smoke,
    /// Off something hot: thin, and soon gone.
    Steam,
    Spark,
    Drop,
    Mist,
    /// Fine droplets, torn along their way.
    Veil,
    Fly,
    /// Under water.
    Bubble,
    /// Of a wreck.
    Flame,
    Soot,
}

#[derive(Clone, Copy)]
struct Bit {
    kind: Kind,
    pos: Vec3,
    vel: Vec3,
    /// Degrees above the air around it, more or less.
    heat: f32,
    age: f32,
    life: f32,
    size: f32,
    seed: u32,
    /// How the air here turns over: the axis, and radians a second.
    spin: Vec3,
    /// Where it last looked for walls, and how far the nearest one was.
    looked: Vec3,
    open: f32,
    /// How high the fresh water under it stands, for mist.
    over: f32,
}

impl Bit {
    /// Has it come far enough since then to touch anything? Asking costs a search of the whole
    /// shore, and most smoke is up in the open.
    fn near_walls(&self, room: f32) -> bool {
        self.pos.distance(self.looked) + room >= self.open
    }

    const NONE: Self = Self { kind: Kind::Smoke, pos: Vec3::ZERO, vel: Vec3::ZERO, heat: 0.0, age: 0.0, life: 1.0, size: 0.1, seed: 0, spin: Vec3::ZERO, looked: Vec3::ZERO, open: 0.0, over: NOWHERE };
}

/// Something solid on its way through the air.
struct Mover {
    at: Vec3,
    vel: Vec3,
    wide: f32,
    /// Half its height, for somebody standing.
    tall: f32,
}

/// A firefly. Dark most of the time; every few seconds it climbs and glows.
struct Fly {
    at: Vec3,
    vel: Vec3,
    /// The middle of its patch, and how far it strays.
    home: Vec3,
    stray: f32,
    ground: f32,
    /// Seconds into its round, and how long a round is.
    beat: f32,
    round: f32,
    seed: u32,
}

/// How brightly it glows, by seconds into the round.
fn glow(beat: f32) -> f32 {
    let up = (beat / 0.35).clamp(0.0, 1.0);
    up * up * (1.0 - ((beat - 0.45) / 1.1).clamp(0.0, 1.0)).powi(2)
}

struct Fire {
    at: Vec3,
    /// Where its smoke comes out, if it burns under a roof.
    chimney: Option<Vec3>,
    sparks: f32,
    /// A pan that steams, and when it does next.
    pan: Option<Vec3>,
    next_steam: f32,
    next_smoke: f32,
    next_spark: f32,
}

#[derive(Resource, Default)]
struct Airborne {
    bits: Vec<Bit>,
    fires: Vec<Fire>,
    flies: Vec<Fly>,
    mesh: Handle<Mesh>,
    count: u32,
    frame: u32,
    sky: Vec3,
    /// 1 when fireflies are about.
    dark: f32,
    floor: f32,
}

const MOST: usize = 620;

/// The height of fresh water where there is none.
const NOWHERE: f32 = -10_000.0;

pub struct SmokePlugin;

impl Plugin for SmokePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Airborne>()
            .add_plugins(crate::ready::PaintPlugin::<SmokeMaterial>::default())
            .add_systems(OnEnter(AppState::Building), clear_air)
            .add_systems(Update, (tint.run_if(resource_exists::<Now>), take_up, splash, veil, fizz, billow, dust, shower, drift, mix, deflect, flit, super::wash::pass.run_if(resource_exists::<CurrentArea>), draw).chain());
    }
}

/// Fires that somebody else lit.
fn take_up(mut air: ResMut<Airborne>, hearths: Query<(&Transform, &super::fire::Hearth), Added<super::fire::Hearth>>) {
    for (at, hearth) in &hearths {
        air.fires.push(Fire { at: at.translation, chimney: Some(hearth.chimney), sparks: hearth.sparks, pan: None, next_steam: 0.0, next_smoke: 0.0, next_spark: 0.0 });
    }
}

fn clear_air(
    mut commands: Commands,
    mut air: ResMut<Airborne>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SmokeMaterial>>,
    area: Res<CurrentArea>,
    switches: Res<crate::switches::Switches>,
    mut wash: ResMut<super::wash::Wash>,
) {
    wash.clear();
    air.bits.clear();
    air.fires = area
        .layout
        .lights
        .iter()
        .filter(|l| l.embers > 0)
        .map(|l| Fire {
            at: l.pos.into(),
            chimney: area.room_at(l.pos.into()).and(area.def.house.as_ref()).and_then(|h| h.chimney).map(Vec3::from),
            sparks: l.embers as f32 * 0.35, pan: (l.name == super::camp::FIRE && switches.on("pan") && switches.on("camp")).then(|| Vec3::from(l.pos) + super::camp::PAN_STEAMS), next_steam: 0.0, next_smoke: 0.0,
            next_spark: 0.0,
        })
        .collect();
    air.flies.clear();
    if let Some(def) = area.def.fireflies.as_ref().filter(|d| !d.around.is_empty()) {
        for i in 0..def.count as u32 {
            let r = |k: u32| pseudo_rand(i * 31 + k + 5000);
            let [x, z, stray] = def.around[i as usize % def.around.len()];
            let turn = r(0) * std::f32::consts::TAU;
            let home = Vec3::new(x, 0.0, z);
            let round = 4.5 + 3.0 * r(2);
            air.flies.push(Fly {
                at: home + Vec3::new(turn.cos(), 0.0, turn.sin()) * stray * r(1).sqrt(),
                vel: Vec3::ZERO,
                home,
                stray,
                ground: f32::NAN,
                beat: r(3) * round,
                round,
                seed: i * 53 + 7,
            });
        }
    }
    air.floor = area.def.water_level_y.unwrap_or(-1000.0);
    air.mesh = meshes.add(sheet(&[], Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ZERO, &[], &[]));
    commands.spawn((
        (InArea, Layer::Fire),
        NotShadowCaster,
        (NoFrustumCulling, NoAutoAabb, super::afterwards::Afterwards),
        Mesh3d(air.mesh.clone()),
        MeshMaterial3d(materials.add(SmokeMaterial { unused: Vec4::ZERO })),
        Transform::default(),
    ));
}

/// Wood smoke is grey; it only borrows the colour of the hour.
fn tint(now: Res<Now>, mut air: ResMut<Airborne>) {
    let sky = &now.sky;
    let around = sky.low * 0.6 + sky.mid * 0.4 + sky.horizon * 0.12 + sky.light * now.lux * 0.000009;
    air.sky = around.lerp(Vec3::splat(around.element_sum() / 3.0), 0.6) * sky.sky_light;
    // Fireflies keep to their grass when it rains.
    air.dark = now.dark() * (1.0 - now.weather.rain * 3.0).max(0.0);
}

/// A thing falls in: a crown of drops leaps up round it, and when the hole it
/// made closes, a jet springs from the middle.
fn splash(mut splashes: MessageReader<Splash>, mut sprays: MessageReader<Spray>, mut air: ResMut<Airborne>) {
    let air = &mut *air;
    let mut next = || {
        air.count = air.count.wrapping_add(1);
        air.count.wrapping_mul(97)
    };
    for hit in splashes.read() {
        let s = hit.strength;
        let ring = 0.05 + 0.13 * s;
        let crown = (14.0 + s * 34.0).min(100.0) as u32;
        for i in 0..crown {
            let seed = next();
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            // Drops leave the rim in bunches, as fingers.
            let fingers = 7.0 + (s * 3.0).floor();
            let turn = ((i as f32 / crown as f32 * fingers).floor() + 0.5 + (r(0) - 0.5) * 0.5) / fingers * std::f32::consts::TAU;
            let way = Vec3::new(turn.cos(), 0.0, turn.sin());
            let up = (1.5 + 1.5 * r(1)) * s.sqrt();
            air.bits.push(Bit {
                kind: Kind::Drop,
                pos: hit.at + way * ring,
                vel: way * up * (0.35 + 0.30 * r(2)) + Vec3::Y * up,
                heat: 0.0,
                age: -0.04 * r(4),
                life: 1.8,
                size: 0.005 + 0.014 * r(3) * r(3) * (0.6 + 0.4 * s),
                seed,
                ..Bit::NONE
            });
        }
        let jet = if s > 0.3 { (4.0 + s * 9.0) as u32 } else { 0 };
        for i in 0..jet {
            let seed = next();
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let k = (i + 1) as f32 / jet as f32;
            air.bits.push(Bit {
                kind: Kind::Drop,
                pos: hit.at,
                vel: Vec3::new(r(0) - 0.5, 0.0, r(1) - 0.5) * 0.35 + Vec3::Y * (1.2 + 2.6 * k) * s.sqrt(),
                heat: 0.0,
                age: -0.16 - 0.10 * s.min(2.0),
                life: 1.8,
                // Thick at the foot, breaking into beads at the top.
                size: 0.012 + 0.020 * (1.0 - k) * s.min(1.6),
                seed,
                ..Bit::NONE
            });
        }
        // Drops too fine to be told apart: a fine veil that is gone at once. A cloud that hung over it looked like smoke.
        for _ in 0..(10.0 + s * 26.0).min(90.0) as u32 {
            let seed = next();
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let turn = r(0) * std::f32::consts::TAU;
            let vel = (Vec3::new(turn.cos(), 0.0, turn.sin()) * (0.3 + 0.8 * r(1)) + Vec3::Y * (0.9 + 1.7 * r(2))) * s.sqrt();
            air.bits.push(Bit { kind: Kind::Drop, pos: hit.at + vel * 0.02, vel, heat: 0.0, age: -0.05 * r(3), life: 0.5, size: 0.0025 + 0.0035 * r(4), seed, ..Bit::NONE });
        }
        // Only what falls in heavily, a crate or somebody who jumps, throws up a little mist as well.
        for _ in 0..((s - 1.4) * 4.0).clamp(0.0, 8.0) as u32 {
            let seed = next();
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let puff = mist(seed, hit.at + Vec3::new(r(0) - 0.5, 0.2, r(1) - 0.5) * ring * 2.0, Vec3::Y * (0.8 + r(2)) * s.sqrt(), 0.05 + 0.05 * s);
            air.bits.push(Bit { life: 0.25 + 0.2 * r(3), ..puff });
        }
    }
    for spray in sprays.read() {
        let fast = spray.push.length();
        for i in 0..spray.drops {
            let seed = next();
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let start = Vec3::new(r(0) - 0.5, 0.0, r(1) - 0.5) * spray.wide;
            let loose = Vec3::new(r(2) - 0.5, (r(3) - 0.35) * 0.8, r(4) - 0.5) * fast * 0.9;
            let vel = spray.push * (0.45 + 0.75 * r(5)) + loose;
            air.bits.push(Bit { kind: Kind::Drop, pos: spray.at + start, vel, heat: 0.0, age: -0.10 * r(6), life: 1.8, size: 0.005 + 0.012 * r(7) * r(7), seed, ..Bit::NONE });
            if spray.mist > 0.0 && i % 5 == 0 {
                air.bits.push(mist(seed, spray.at + start, spray.push * (0.5 + 0.4 * r(5)), (0.10 + 0.16 * r(6)) * (0.5 + spray.mist)));
            }
        }
    }
}

/// A white puff of drops too fine to see singly.
/// The low fan under something fast: many small shreds, and drops that are only just seen.
fn veil(mut veils: MessageReader<super::wash::Veil>, mut air: ResMut<Airborne>) {
    for v in veils.read() {
        for i in 0..v.count {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let fast = v.push.length();
            let loose = Vec3::new(r(0) - 0.5, (r(1) - 0.4) * 0.6, r(2) - 0.5) * fast * 0.35;
            let (pos, vel) = (v.at + v.along * r(3), v.push * (0.6 + 0.7 * r(4)) + loose);
            let bit = if i % 2 == 0 {
                Bit { kind: Kind::Veil, life: 0.24 + 0.24 * r(5), size: 0.055 + 0.075 * r(6), ..Bit::NONE }
            } else {
                Bit { kind: Kind::Drop, life: 0.45, size: 0.0025 + 0.0035 * r(6), ..Bit::NONE }
            };
            air.bits.push(Bit { pos, vel, seed, ..bit });
        }
    }
}

fn mist(seed: u32, pos: Vec3, vel: Vec3, size: f32) -> Bit {
    Bit { kind: Kind::Mist, pos, vel, heat: 0.0, age: 0.0, life: 0.55 + 0.45 * pseudo_rand(seed ^ 91), size, seed, ..Bit::NONE }
}

/// Sand goes out low along the ground, then hangs a moment.
fn dust(mut dusts: MessageReader<Dust>, mut air: ResMut<Airborne>) {
    for d in dusts.read() {
        for _ in 0..d.puffs {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let off = Vec3::new(r(0) - 0.5, 0.15 * r(1), r(2) - 0.5) * d.wide;
            let puff = mist(seed, d.at + off, d.push * (0.6 + 0.7 * r(3)) + off * 1.5, 0.20 + 0.28 * r(4));
            air.bits.push(Bit { life: 0.9 + 0.9 * r(5), ..puff });
        }
    }
}

fn fizz(mut bubbles: MessageReader<super::Bubbles>, mut air: ResMut<Airborne>) {
    for some in bubbles.read() {
        for _ in 0..some.count {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let off = Vec3::new(r(0) - 0.5, r(1) - 0.5, r(2) - 0.5) * 2.0;
            // One in four is a whole cloud of tiny ones.
            let cloud = r(3) < 0.25;
            air.bits.push(Bit {
                kind: Kind::Bubble,
                pos: some.at + off * some.wide,
                vel: some.push * (0.6 + 0.6 * r(4)) + off * 0.5,
                life: if cloud { 0.9 + 0.8 * r(5) } else { 1.6 + 2.0 * r(5) },
                size: if cloud { 0.14 + 0.16 * r(6) } else { 0.008 + 0.022 * r(6) * r(6) },
                seed,
                ..Bit::NONE
            });
        }
    }
}

fn billow(mut fumes: MessageReader<super::Fumes>, mut air: ResMut<Airborne>) {
    for some in fumes.read() {
        for _ in 0..some.count {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let off = Vec3::new(r(0) - 0.5, r(1) - 0.5, r(2) - 0.5) * 2.0;
            air.bits.push(Bit {
                kind: if some.fire { Kind::Flame } else { Kind::Soot },
                pos: some.at + off * some.wide,
                vel: some.push * (0.7 + 0.6 * r(3)) + off * (0.4 + some.push.length() * 0.10),
                heat: 1.0,
                life: if some.fire { 0.35 + 0.45 * r(4) } else { 4.0 + 4.0 * r(4) },
                size: some.size * (0.7 + 0.6 * r(5)),
                seed,
                ..Bit::NONE
            });
        }
    }
}

fn shower(mut bursts: MessageReader<Burst>, mut air: ResMut<Airborne>) {
    for burst in bursts.read() {
        // Whatever fell knocks the smoke out of the fire in a ball.
        for _ in 0..burst.sparks / 3 {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let out = Vec3::new(r(0) - 0.5, 0.0, r(1) - 0.5) * 2.4;
            air.bits.push(Bit { pos: burst.at + out * 0.12, vel: out + Vec3::Y * (0.5 + r(2)), heat: 0.8, life: 5.0 + 3.0 * r(3), size: 0.12 + 0.10 * r(4), seed, ..Bit::NONE });
        }
        for _ in 0..burst.sparks {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            let turn = r(0) * std::f32::consts::TAU;
            let out = 0.2 + 1.1 * r(1);
            air.bits.push(Bit {
                kind: Kind::Spark,
                pos: burst.at,
                vel: Vec3::new(turn.cos() * out, 1.4 + 3.2 * r(2), turn.sin() * out),
                heat: 1.0,
                // Not all in the same moment, or they stand there like a bunch of flowers.
                age: -0.09 * r(5),
                life: 1.0 + 2.6 * r(3),
                size: 0.006 + 0.008 * r(4),
                seed,
                ..Bit::NONE
            });
        }
    }
}

fn drift(time: Res<Time>, blaze: Res<Blaze>, tide: Option<Res<Tide>>, area: Option<Res<CurrentArea>>, fresh: Option<(Res<Ponds>, Res<Origin>)>, mut drips: ResMut<Drips>, mut air: ResMut<Airborne>) {
    let _watch = super::survey::watch("smoke");
    // A long pause between frames must not throw everything out of the world.
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs_wrapped();
    let air = &mut *air;

    for fire in &mut air.fires {
        fire.next_smoke -= dt;
        fire.next_spark -= dt;
        while fire.next_smoke <= 0.0 {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            // Fresh wood smokes more.
            let thin = if fire.chimney.is_some() { 3.0 } else { 1.0 };
            fire.next_smoke += (0.055 + 0.035 * r(0)) * thin / (1.0 + blaze.0 * 0.5);
            air.bits.push(Bit {
                kind: Kind::Smoke,
                pos: fire.chimney.map_or(fire.at + Vec3::Y * 0.55, |c| c + Vec3::Y * 0.1) + Vec3::new(r(1) - 0.5, 0.0, r(2) - 0.5) * if fire.chimney.is_some() { 0.12 } else { 0.35 },
                vel: Vec3::Y * (0.9 + 0.4 * r(3)),
                heat: 1.0,
                age: 0.0,
                life: 7.0 + 4.0 * r(4),
                size: 0.13 + 0.08 * r(5),
                seed,
                ..Bit::NONE
            });
        }
        fire.next_steam -= dt;
        while let Some(pan) = fire.pan.filter(|_| fire.next_steam <= 0.0) {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            fire.next_steam += 0.10 + 0.10 * r(0);
            air.bits.push(Bit {
                kind: Kind::Steam,
                pos: pan + Vec3::new(r(1) - 0.5, 0.0, r(2) - 0.5) * 0.13,
                vel: Vec3::Y * (0.18 + 0.14 * r(3)),
                heat: 0.35,
                life: 1.1 + 0.9 * r(4),
                size: 0.022 + 0.016 * r(5),
                seed,
                ..Bit::NONE
            });
        }
        while fire.next_spark <= 0.0 && fire.sparks > 0.0 {
            air.count = air.count.wrapping_add(1);
            let seed = air.count.wrapping_mul(97);
            let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
            // Fires spit: mostly one at a time, now and then a burst.
            fire.next_spark += if r(0) < 0.35 { 0.02 } else { (0.3 + 1.2 * r(6)) / (fire.sparks.max(0.5) * (1.0 + blaze.0 * 3.0)) };
            air.bits.push(Bit {
                kind: Kind::Spark,
                pos: fire.at + Vec3::new(r(1) - 0.5, 0.0, r(2) - 0.5) * 0.3,
                vel: Vec3::new(r(3) - 0.5, 1.6 + 1.8 * r(4), r(5) - 0.5) * if fire.chimney.is_some() { 0.45 } else { 1.0 },
                heat: 1.0,
                age: 0.0,
                life: 0.9 + 2.2 * r(7) * r(7),
                size: 0.006 + 0.006 * r(8),
                seed,
                ..Bit::NONE
            });
        }
    }

    for b in &mut air.bits {
        b.age += dt;
        if b.age < 0.0 {
            continue;
        }
        // No wind blows in a room.
        let mut around = if area.as_ref().is_some_and(|a| a.room_at(b.pos).is_some()) { Vec3::Y * 0.3 } else { wind_at(b.pos, t) };
        if b.kind == Kind::Bubble {
            // No wind down there: they wobble on their way up.
            let turn = b.seed as f32 + b.age * 9.0;
            around = Vec3::new(turn.sin(), 0.0, (turn * 0.83).cos()) * 0.12;
        }
        if b.kind == Kind::Smoke {
            // Slow wide eddies pull the whole plume about, more as it cools.
            let (q, loose) = (b.pos * 0.55 - Vec3::Y * t * 0.55, 1.0 - 0.7 * b.heat);
            around += Vec3::new((q.y * 1.9 + t * 0.21).sin() + 0.6 * (q.y * 3.7 + 1.0).sin(), 0.35 * (q.x * 2.0 + q.z).sin(), (q.y * 1.6 + 2.0).cos()) * 0.42 * loose;
        }
        // Heat lifts; the air drags towards its own speed; big puffs drag least.
        let (lift, drag, cooling) = match b.kind {
            Kind::Smoke => (1.9 * b.heat, 1.3 / (1.0 + b.size), 0.36),
            Kind::Steam => (1.3 * b.heat, 1.6, 0.9),
            Kind::Flame => (4.5 * b.heat, 1.4, 1.2),
            Kind::Soot => (2.2 * b.heat, 1.1 / (1.0 + b.size), 0.30),
            Kind::Spark => (3.4 * b.heat - 0.9, 1.5, 0.55),
            Kind::Drop | Kind::Fly => (-9.8, 0.25, 0.0),
            Kind::Mist => (-5.0, 2.2, 0.0),
            Kind::Veil => (-6.0, 1.4, 0.0),
            // Large ones climb faster: 0.4 to 1 m/s.
            Kind::Bubble => (1.4 + (b.size * 40.0).min(2.0), 3.2, 0.0),
        };
        b.vel.y += lift * dt;
        b.vel += (around - b.vel) * (1.0 - (-drag * dt).exp());
        b.heat *= (-cooling * dt).exp();
        b.pos += b.vel * dt;
        b.spin *= (-0.55 * dt).exp();
        if b.kind == Kind::Smoke {
            // Mixing with clean air spreads it, fast at first.
            b.size += (0.15 * b.heat + 0.075) * dt;
        }
        if b.kind == Kind::Soot {
            b.size += (0.35 * b.heat + 0.16) * dt;
        }
        if b.kind == Kind::Flame {
            b.size *= (0.9 * dt).exp();
        }
        if b.kind == Kind::Steam {
            b.size += 0.06 * dt;
        }
        if b.kind == Kind::Veil {
            b.size += 0.22 * dt;
        }
        if b.kind == Kind::Mist {
            b.size += 0.45 * dt;
        }
        if b.kind == Kind::Bubble && b.size > 0.1 {
            b.size += 0.30 * dt;
        }
    }
    if let (Some(tide), Some(area)) = (tide, area) {
        air.floor = tide.level(&area).unwrap_or(-1000.0);
    }
    let sea = air.floor;
    let floor = |p: Vec3| {
        let fresh = fresh.as_ref().and_then(|(ponds, origin)| {
            let middle = origin.here(IVec2::ZERO);
            ponds.here(p - Vec3::new(middle.x, 0.0, middle.y))
        });
        fresh.map_or(sea, |(_, level)| level.max(sea))
    };
    // A puff over a pond ends softly above it: the water cut it off in a straight line, and it hung in the water as a grey smudge.
    if let Some((ponds, origin)) = &fresh {
        let middle = origin.here(IVec2::ZERO);
        for b in air.bits.iter_mut().filter(|b| b.kind == Kind::Mist) {
            b.over = ponds.here(b.pos - Vec3::new(middle.x, 0.0, middle.y)).map_or(NOWHERE, |(_, level)| level);
        }
    }
    drips.0.clear();
    air.bits.retain(|b| {
        let home = b.kind == Kind::Drop && b.age > 0.0 && b.vel.y <= 0.0 && b.pos.y < floor(b.pos);
        // The big ones leave rings of their own.
        if home && b.size > 0.012 && drips.0.len() < 12 {
            drips.0.push(b.pos);
        }
        // At the surface a bubble bursts.
        let out = b.kind == Kind::Bubble && b.pos.y > floor(b.pos) - 0.05;
        b.age < b.life && !home && !out
    });
    let extra = air.bits.len().saturating_sub(MOST);
    air.bits.drain(..extra);
}

/// Smoke moves as one: what the puffs do to each other, and what people and
/// thrown things do to them.
fn mix(
    time: Res<Time>,
    mut air: ResMut<Airborne>,
    player: Query<&Motion, With<Player>>,
    things: Query<(&Transform, &LinearVelocity, &ColliderAabb), (With<super::loose::Loose>, Without<Sleeping>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let mut movers: Vec<Mover> = things
        .iter()
        .filter(|(_, vel, _)| vel.length_squared() > 0.25)
        .map(|(at, vel, size)| Mover { at: at.translation, vel: vel.0, wide: (size.size().max_element() * 0.5).clamp(0.08, 0.5), tall: 0.0 })
        .collect();
    if let Ok(body) = player.single() {
        movers.push(Mover { at: body.pos, vel: body.vel.clamp_length_max(9.0), wide: 0.32, tall: 0.6 });
    }
    mingle(&mut air.bits, &movers, dt);
}

fn mingle(bits: &mut [Bit], movers: &[Mover], dt: f32) {
    let mut puffs: Vec<usize> = (0..bits.len()).filter(|i| bits[*i].kind == Kind::Smoke).collect();
    puffs.sort_unstable_by(|a, b| bits[*a].pos.x.total_cmp(&bits[*b].pos.x));
    let largest = puffs.iter().fold(0.0f32, |most, i| most.max(bits[*i].size));
    // Where the gap in x is too wide for any two to touch, another fire's smoke begins: each fire by itself.
    let mut left = puffs.as_mut_slice();
    while !left.is_empty() {
        let end = left.windows(2).position(|w| bits[w[1]].pos.x - bits[w[0]].pos.x > largest * 2.2).map_or(left.len(), |k| k + 1);
        let (fire, others) = std::mem::take(&mut left).split_at_mut(end);
        mingle_one(bits, fire, movers, dt);
        left = others;
    }
}

/// The puffs of one fire, which may touch each other.
fn mingle_one(bits: &mut [Bit], puffs: &mut [usize], movers: &[Mover], dt: f32) {
    // In order of height: smoke stands in columns, and each needs to look only at those beside it.
    puffs.sort_unstable_by(|a, b| bits[*a].pos.y.total_cmp(&bits[*b].pos.y));
    let was: Vec<Bit> = puffs.iter().map(|i| bits[*i]).collect();
    let largest = was.iter().fold(0.0f32, |most, b| most.max(b.size));
    for (me, i) in puffs.iter().enumerate() {
        let a = was[me];
        let (mut crowd, mut push, mut share, mut carried, mut warmer, mut warmth) =
            (0.0f32, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.0f32);
        let far = (a.size + largest) * 1.1;
        let first = was.partition_point(|b| b.pos.y < a.pos.y - far);
        for (other, b) in was.iter().enumerate().skip(first) {
            let off = b.pos - a.pos;
            if off.y > far {
                break;
            }
            let reach = (a.size + b.size) * 1.1;
            let d2 = off.length_squared();
            if other == me || d2 > reach * reach {
                continue;
            }
            let near = (1.0 - d2.sqrt() / reach).powi(2);
            let way = off.normalize_or_zero();
            crowd += near;
            push -= way * near;
            share += (b.vel - a.vel) * near;
            // Its turning carries me round it.
            carried += b.spin.cross(-off) * near;
            warmer += way * (b.heat - a.heat) * near;
            warmth += (b.heat - a.heat) * near;
        }
        let p = &mut bits[*i];
        let all = crowd.max(1.0);
        // Too many in one place press outwards.
        p.vel += push / all * (crowd - 1.2).clamp(0.0, 3.0) * 0.9 * dt;
        p.vel += share / all * (1.0 - (-1.1 * dt).exp());
        p.heat += warmth / all * (1.0 - (-0.8 * dt).exp());
        p.pos += (carried / all).clamp_length_max(1.6) * dt;
        // Hot air climbs past cool: the edge between them turns over, and a
        // column rolls up into billows.
        p.spin += warmer.cross(Vec3::Y) * 55.0 * dt;
        for m in movers {
            let up = (a.pos.y - m.at.y).clamp(-m.tall, m.tall);
            let off = a.pos - m.at - Vec3::Y * up;
            let reach = m.wide * 2.2 + a.size * 0.6;
            if off.x.abs() > reach || off.z.abs() > reach {
                continue;
            }
            let far = off.length();
            let fast = m.vel.length();
            if far > reach || fast < 0.3 {
                continue;
            }
            let near = 1.0 - far / reach;
            let out = off.normalize_or_zero();
            let ahead = m.vel / fast;
            // Aside in front of it; dragged along behind it, turning over.
            p.vel += out.reject_from(ahead) * near * fast * 5.0 * dt;
            p.vel += (m.vel * 0.7 - p.vel) * (1.0 - (-7.0 * near * dt).exp());
            p.spin += (-out).cross(ahead) * near * fast * 9.0 * dt;
        }
        p.spin = p.spin.clamp_length_max(5.0);
    }
}

/// Further from a wall than this a puff does not care how far.
const OPEN: f32 = 4.0;

/// The solids, for asking which is nearest.
#[derive(SystemParam)]
struct Walls<'w, 's> {
    space: SpatialQuery<'w, 's>,
    solids: Query<'w, 's, (&'static ColliderAabb, &'static Position, &'static Rotation, &'static Collider, Option<&'static CollisionLayers>)>,
}

impl Walls<'_, '_> {
    /// The nearest place on a solid within `OPEN`, and whether `at` lies in that solid. `SpatialQuery::project_point` has no such limit:
    /// for a puff in the open it went on to the ships, the loose things and the halls under the ground, each time.
    fn nearest(&self, at: Vec3, filter: &SpatialQueryFilter, beside: &mut Vec<(f32, Entity)>) -> Option<(Vec3, bool)> {
        beside.clear();
        self.space.aabb_intersections_with_aabb_callback(ColliderAabb::from_min_max(at - OPEN, at + OPEN), |solid| {
            if let Ok((room, _, _, _, layers)) = self.solids.get(solid)
                && filter.test(solid, layers.copied().unwrap_or_default())
            {
                beside.push((at.distance_squared(at.clamp(room.min, room.max)), solid));
            }
            true
        });
        beside.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let (mut best, mut found) = (OPEN * OPEN, None);
        for (room, solid) in beside.iter() {
            // It and all after it lie further off than what was found.
            if *room > best {
                break;
            }
            let Ok((_, place, turn, shape, _)) = self.solids.get(*solid) else { continue };
            let (point, inside) = shape.project_point(place.0, *turn, at, false);
            let far = at.distance_squared(point);
            if far < best {
                (best, found) = (far, Some((point, inside)));
            }
        }
        found
    }
}

/// Smoke goes round walls and under eaves. Each puff looks every sixth frame.
fn deflect(mut air: ResMut<Airborne>, walls: Walls, mut beside: Local<Vec<(f32, Entity)>>) {
    let _watch = super::survey::watch("smoke round things");
    air.frame = air.frame.wrapping_add(1);
    let turn = air.frame % 6;
    let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    for b in &mut air.bits {
        if b.kind != Kind::Smoke || b.seed % 6 != turn || b.age < 0.4 {
            continue;
        }
        // The ragged edge may touch; the thick of it may not.
        let room = (b.size * 0.65).min(0.8);
        if !b.near_walls(room) {
            continue;
        }
        // Not for ever: the ship may come by.
        (b.looked, b.open) = (b.pos, OPEN);
        let Some((point, inside)) = walls.nearest(b.pos, &filter, &mut beside) else { continue };
        let away = b.pos - point;
        let gap = if inside { -away.length() } else { away.length() };
        b.open = gap;
        if gap >= room {
            continue;
        }
        let out = if inside { -away } else { away }.normalize_or(Vec3::Y);
        b.pos += out * (room - gap).min(0.22);
        let into = -b.vel.dot(out).min(0.0);
        b.vel += out * into;
        // What cannot go on goes sideways: under a roof smoke rolls out flat.
        let turn = b.seed as f32 * 2.4;
        let any = Vec3::new(turn.cos(), 0.3 * turn.sin(), turn.sin());
        let along = (b.vel.normalize_or_zero() + any).reject_from(out).normalize_or_zero();
        b.vel += along * into * 0.7;
        b.spin += out.cross(along) * into * 0.8;
        b.heat *= 0.96;
    }
}

fn flit(
    time: Res<Time>,
    mut air: ResMut<Airborne>,
    space: SpatialQuery,
    eye: Query<&Transform, With<PlayerCamera>>,
    state: Res<State<AppState>>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Ok(eye) = eye.single() else { return };
    let (dt, t) = (time.delta_secs().min(0.05), time.elapsed_secs_wrapped());
    let frame = air.frame;
    let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    for (i, f) in air.flies.iter_mut().enumerate() {
        // Mind the ground, a few of them each frame.
        if f.ground.is_nan() || (frame as usize + i).is_multiple_of(40) {
            let from = f.at.with_y(if f.ground.is_nan() { 40.0 } else { f.at.y + 1.0 });
            f.ground = space.cast_ray(from, Dir3::NEG_Y, 80.0, true, &filter).map_or(f.at.y - 1.0, |h| from.y - h.distance);
            if f.at.y < f.ground {
                f.at.y = f.ground + 0.4 + pseudo_rand(f.seed);
            }
        }
        f.beat += dt;
        if f.beat > f.round {
            f.beat -= f.round;
        }
        let s = f.seed as f32;
        let wander = Vec3::new((t * 0.71 + s).sin() + (t * 0.29 + s * 1.7).sin(), 0.0, (t * 0.63 + s * 2.3).cos() + (t * 0.37 + s * 0.9).sin()) * 0.35;
        let off = f.at - f.home;
        let back = -off.with_y(0.0) * (off.xz().length() / f.stray - 0.9).max(0.0) * 0.5;
        // Sinks between flashes; climbs through each one, so it draws a hook.
        let high = f.at.y - f.ground;
        let rise = if f.beat < 1.4 { 0.75 } else { (0.75 - high).clamp(-0.45, 0.45) };
        let from_you = f.at - eye.translation;
        let shy = from_you.normalize_or_zero().with_y(0.1) * (1.6 - from_you.length()).max(0.0) * 1.6;
        let want = wander + back + shy + Vec3::Y * rise + wind_at(f.at, t) * 0.10;
        f.vel = f.vel.lerp(want, 1.0 - (-2.2 * dt).exp());
        f.at += f.vel * dt;
    }
}

fn draw(
    mut air: ResMut<Airborne>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<&Transform, With<PlayerCamera>>,
    wash: Res<super::wash::Wash>,
) {
    let Ok(camera) = camera.single() else { return };
    let eye = camera.translation;
    let ahead = camera.forward().as_vec3();
    let lit: Vec<Bit> = air
        .flies
        .iter()
        .filter(|f| glow(f.beat) * air.dark > 0.01 && !f.ground.is_nan() && f.at.distance_squared(eye) < 3600.0)
        // Never smaller than a pixel or two, however far.
        .map(|f| Bit { kind: Kind::Fly, pos: f.at, vel: f.vel, heat: glow(f.beat) * air.dark, age: 0.0, life: 1.0, size: 0.075 + 0.0035 * f.at.distance(eye), seed: f.seed, ..Bit::NONE })
        .collect();
    air.bits.extend(lit);
    // Far puffs first, so near ones lie over them.
    air.bits.sort_by(|a, b| (b.pos - eye).dot(ahead).total_cmp(&(a.pos - eye).dot(ahead)));
    let fires: Vec<Vec3> = air.fires.iter().map(|f| f.at).collect();
    let built = sheet(&air.bits, eye, camera.right().as_vec3(), camera.up().as_vec3(), air.sky, &fires, &wash.ribs().collect::<Vec<_>>());
    if let Some(mut mesh) = meshes.get_mut(&air.mesh) {
        *mesh = built;
    }
    air.bits.retain(|b| b.kind != Kind::Fly);
}

/// A card for every bit. UV: the corner, plus twice a number of its own in U
/// to vary the puff, and in V what it is: 0 smoke, 2 spark, 4 drop, 6 firefly,
/// 8 a veil of droplets, 10 foam on the sea.
/// The second UV: how high the fresh water under it stands.
fn sheet(bits: &[Bit], eye: Vec3, right: Vec3, up: Vec3, sky: Vec3, fires: &[Vec3], foam: &[Vec<super::wash::Rib>]) -> Mesh {
    let n = bits.len().max(1);
    let (mut at, mut uvs, mut colors, mut indices) =
        (Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 6));
    let mut over = Vec::with_capacity(n * 4);
    // What lies on the water first, under all that flies.
    for line in foam {
        let first = at.len() as u32;
        for rib in line {
            for (side, edge) in rib.edges.into_iter().enumerate() {
                at.push(edge.to_array());
                uvs.push([side as f32, 10.5]);
                colors.push((sky * 3.0 + Vec3::splat(0.03)).extend(rib.white).to_array());
                over.push([NOWHERE, 0.0]);
            }
        }
        indices.extend((0..line.len() as u32 - 1).flat_map(|i| [0, 1, 2, 1, 3, 2].map(|k| first + 2 * i + k)));
    }
    for b in bits.iter().filter(|b| b.age >= 0.0) {
        let young = b.age / b.life;
        let (color, x, y, what) = match b.kind {
            Kind::Smoke => {
                let shown = (young * 9.0).min(1.0) * (1.0 - young).powf(1.6);
                // The fire lights the underside of its own smoke.
                let glow: Vec3 = fires
                    .iter()
                    .map(|f| Vec3::new(1.0, 0.36, 0.10) * (1.1 / (0.5 + f.distance_squared(b.pos))))
                    .sum();
                let c = sky * 1.9 + glow * 0.75;
                // Drawn out a little along its way.
                let along = b.vel * 0.05;
                let x = right * b.size * (1.0 + along.dot(right).abs().min(0.35));
                let y = up * b.size * (1.0 + along.dot(up).abs().min(0.35));
                (c.extend(0.44 * shown), x, y, 0.0)
            }
            Kind::Steam => {
                let shown = (young * 5.0).min(1.0) * (1.0 - young).powf(1.4);
                let glow: Vec3 = fires.iter().map(|f| Vec3::new(1.0, 0.36, 0.10) * (0.7 / (0.5 + f.distance_squared(b.pos)))).sum();
                ((sky * 2.4 + glow * 0.75).extend(0.20 * shown), right * b.size, up * b.size * 1.35, 0.0)
            }
            Kind::Spark => {
                // Drawn out along the way it is going.
                // Close to the eye it is a hot thread, not a leaf: a few pixels wide at any distance.
                let far = b.pos.distance(eye);
                let thin = b.size.min(0.0016 * far);
                let way = (b.vel * 0.022).clamp_length_max((0.018 * far).min(0.07)) + up * thin;
                let across = way.cross(right.cross(up)).normalize_or(right) * thin;
                let heat = (1.0 - young).powi(2);
                let c = Vec3::new(5.0, 1.6 * heat + 0.35, 0.35 * heat) * (0.25 + heat);
                (c.extend(1.0), across, way, 2.0)
            }
            Kind::Fly => ((Vec3::new(1.5, 2.3, 0.28) * b.heat).extend(1.0), right * b.size, up * b.size, 6.0),
            Kind::Mist => {
                let shown = (young * 7.0).min(1.0) * (1.0 - young).powi(2);
                ((sky * 3.0 + Vec3::splat(0.05)).extend(0.42 * shown), right * b.size, up * b.size, 0.0)
            }
            Kind::Veil => {
                let shown = (young * 9.0).min(1.0) * (1.0 - young).powf(1.3);
                let way = b.vel.normalize_or(up) * b.size * 2.6;
                let across = way.cross(right.cross(up)).normalize_or(right) * b.size;
                ((sky * 3.1 + Vec3::splat(0.04)).extend(0.60 * shown), across, way, 8.0)
            }
            Kind::Flame => {
                let shown = (young * 10.0).min(1.0) * (1.0 - young).powf(1.3);
                let c = Vec3::new(4.2, 1.5 * (1.0 - young) + 0.35, 0.28 * (1.0 - young));
                (c.extend(0.55 * shown), right * b.size * 0.8, up * b.size * 1.25, 0.0)
            }
            Kind::Soot => {
                let shown = (young * 8.0).min(1.0) * (1.0 - young).powf(1.2);
                // Lit from below by its own fire while it is young.
                let c = sky * 0.42 + Vec3::new(0.9, 0.30, 0.07) * (0.35 * (1.0 - young * 6.0).max(0.0));
                (c.extend(0.62 * shown), right * b.size, up * b.size, 0.0)
            }
            Kind::Bubble => {
                let shown = (young * 12.0).min(1.0) * (1.0 - young).sqrt();
                let c = sky * 2.2 + Vec3::new(0.02, 0.05, 0.05);
                let cloud = b.size > 0.1;
                (c.extend(if cloud { 0.30 } else { 0.70 } * shown), right * b.size, up * b.size * 0.85, if cloud { 0.0 } else { 4.0 })
            }
            Kind::Drop => {
                let way = (b.vel * 0.016).clamp_length_max(0.09) + up * b.size;
                let across = way.cross(right.cross(up)).normalize_or(right) * b.size;
                ((sky * 3.2 + Vec3::splat(0.06)).extend(0.75), across, way, 4.0)
            }
        };
        let first = at.len() as u32;
        let own = (b.seed % 64) as f32 * 2.0;
        for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            at.push((b.pos + x * u + y * v).to_array());
            uvs.push([own + (u + 1.0) * 0.5, what + (v + 1.0) * 0.5]);
            colors.push(color.to_array());
            over.push([b.over, 0.0]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    if at.is_empty() {
        at = vec![[0.0, -500.0, 0.0]; 4];
        uvs = vec![[0.0; 2]; 4];
        colors = vec![[0.0; 4]; 4];
        indices = vec![0, 1, 2];
    }
    over.resize(at.len(), [NOWHERE, 0.0]);
    let normals = vec![[0.0, 1.0, 0.0]; at.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, over)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn smoke_in_the_open_need_not_look_again() {
        let new = Bit { pos: Vec3::Y * 9.0, ..Bit::NONE };
        assert!(new.near_walls(0.5), "it has not looked yet");
        let up = Bit { looked: Vec3::Y * 9.0, open: 4.0, ..new };
        assert!(!up.near_walls(0.5));
        assert!(!Bit { pos: Vec3::Y * 12.0, ..up }.near_walls(0.5));
        assert!(Bit { pos: Vec3::Y * 12.6, ..up }.near_walls(0.5));
    }

    #[test]
    fn smoke_of_one_fire_is_the_same_whatever_burns_elsewhere() {
        let here = |k: usize| Bit { pos: Vec3::new(pseudo_rand(k as u32), pseudo_rand(k as u32 + 99) * 2.0, pseudo_rand(k as u32 + 777)), heat: (k % 7) as f32, size: 0.1 + 0.05 * (k % 5) as f32, spin: Vec3::X, ..Bit::NONE };
        let mut alone: Vec<Bit> = (0..60).map(here).collect();
        let mut among = alone.clone();
        among.extend((0..60).map(|k| Bit { pos: here(k).pos + Vec3::X * 8.0, size: 1.5, ..here(k) }));
        among.extend((0..60).map(|k| Bit { pos: here(k).pos - Vec3::X * 8.0, ..here(k) }));
        mingle(&mut alone, &[], DT);
        mingle(&mut among, &[], DT);
        for (k, (a, b)) in alone.iter().zip(&among).enumerate() {
            assert!(a.pos.distance(b.pos) < 1e-5 && a.vel.distance(b.vel) < 1e-4 && a.spin.distance(b.spin) < 1e-3, "{k}");
        }
        let pushed = alone.iter().enumerate().filter(|(k, a)| a.vel != here(*k).vel || a.pos != here(*k).pos).count();
        assert!(pushed > 30, "they do move each other: {pushed}");
    }

    /// The sum as it was before each fire was taken by itself: every pair of the cloud.
    #[test]
    fn no_pair_that_touches_is_missed() {
        let r = |k: usize, n: u32| pseudo_rand(k as u32 * 97 + n);
        // Three columns, two of them near enough to mingle.
        let start: Vec<Bit> = (0..240)
            .map(|k| {
                let foot = [0.0, 1.4, 9.0][k % 3];
                let pos = Vec3::new(foot + r(k, 1), r(k, 2) * 9.0, r(k, 3));
                Bit { pos, heat: 4.0 * r(k, 4), size: 0.1 + 0.5 * r(k, 5), vel: Vec3::Y * r(k, 6), spin: Vec3::new(r(k, 7), 0.0, r(k, 8)), ..Bit::NONE }
            })
            .collect();
        let mut now = start.clone();
        mingle(&mut now, &[], DT);
        let mut met = 0;
        for (k, a) in start.iter().enumerate() {
            let (mut crowd, mut share) = (0.0f32, Vec3::ZERO);
            for (_, b) in start.iter().enumerate().filter(|(other, _)| *other != k) {
                let far = b.pos.distance(a.pos);
                let reach = (a.size + b.size) * 1.1;
                if far <= reach {
                    let near = (1.0 - far / reach).powi(2);
                    (crowd, share, met) = (crowd + near, share + (b.heat - a.heat) * near * Vec3::X, met + 1);
                }
            }
            let heat = a.heat + share.x / crowd.max(1.0) * (1.0 - (-0.8 * DT).exp());
            assert!((heat - now[k].heat).abs() < 1e-4, "{k}: {heat} {}", now[k].heat);
        }
        assert!(met > 500, "{met}");
    }

    /// Within `OPEN` it finds what the engine's own search finds, and beyond it nothing.
    #[test]
    fn the_short_search_finds_the_same_wall() {
        use crate::player::motion::tests::world;
        use bevy::ecs::system::RunSystemOnce;
        let r = |k: u32, n: u32| pseudo_rand(k * 131 + n) * 2.0 - 1.0;
        let points: Vec<_> = (0..=8).flat_map(|x| (0..=8).map(move |z| Vec3::new(x as f32 * 5.0 - 20.0, 0.3, z as f32 * 5.0 - 20.0))).collect();
        let at = |x: u32, z: u32| x * 9 + z;
        let faces = (0..8).flat_map(|x| (0..8).flat_map(move |z| [[at(x, z), at(x, z + 1), at(x + 1, z)], [at(x + 1, z), at(x, z + 1), at(x + 1, z + 1)]])).collect::<Vec<_>>();
        let mut solid = vec![(Collider::trimesh(points, faces), Transform::default())];
        for k in 0..40 {
            let shape = match k % 3 {
                0 => Collider::cuboid(1.0 + r(k, 1).abs(), 2.0, 0.4),
                1 => Collider::sphere(0.3 + r(k, 1).abs()),
                _ => Collider::convex_hull(&[Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z]).unwrap(),
            };
            solid.push((shape, Transform::from_xyz(r(k, 2) * 15.0, 1.0 + r(k, 3) * 5.0, r(k, 4) * 15.0).with_rotation(Quat::from_euler(EulerRot::XYZ, r(k, 5) * 3.0, r(k, 6) * 3.0, 0.0))));
        }
        let mut app = world(solid);
        let (near, open) = app
            .world_mut()
            .run_system_once(move |walls: Walls| {
                let (mut beside, mut near, mut open) = (vec![], 0, 0);
                let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
                for k in 0..600 {
                    let at = Vec3::new(r(k, 11) * 16.0, 5.0 + r(k, 12) * 6.0, r(k, 13) * 16.0);
                    let whole = walls.space.project_point(at, false, &filter).unwrap();
                    let far = at.distance(whole.point);
                    match walls.nearest(at, &filter, &mut beside) {
                        Some((point, inside)) => {
                            assert!((at.distance(point) - far).abs() < 1e-3 && inside == whole.is_inside, "{at}: {point} {inside}, {whole:?}");
                            near += 1;
                        }
                        None => {
                            assert!(far > OPEN - 1e-3, "{at}: nothing found, but {whole:?}");
                            open += 1;
                        }
                    }
                }
                (near, open)
            })
            .unwrap();
        assert!(near > 100 && open > 30, "{near} near, {open} in the open");
    }

    fn cloud(heat: impl Fn(Vec3) -> f32) -> Vec<Bit> {
        let steps = || (-3..=3).map(|i| i as f32 * 0.15);
        steps()
            .flat_map(|x| steps().map(move |y| Vec3::new(x, y, 0.0)))
            .map(|pos| Bit { pos, heat: heat(pos), size: 0.2, ..Bit::NONE })
            .collect()
    }

    /// Up in the middle, down at the sides.
    #[test]
    fn a_hot_column_turns_over_at_its_edges() {
        let mut bits = cloud(|p| if p.x.abs() < 0.2 { 1.0 } else { 0.0 });
        mingle(&mut bits, &[], DT);
        let edge = |x: f32| bits.iter().filter(|b| (b.pos.x - x).abs() < 0.05).map(|b| b.spin.z).sum::<f32>();
        assert!(edge(0.3) < -0.01, "{}", edge(0.3));
        assert!(edge(-0.3) > 0.01, "{}", edge(-0.3));
    }

    #[test]
    fn walking_through_takes_smoke_along() {
        let mut bits = cloud(|_| 0.2);
        let walker = Mover { at: Vec3::ZERO, vel: Vec3::X * 4.0, wide: 0.32, tall: 0.6 };
        for _ in 0..6 {
            mingle(&mut bits, std::slice::from_ref(&walker), DT);
        }
        let middle = bits.iter().find(|b| b.pos.length() < 0.2).unwrap();
        assert!(middle.vel.x > 0.8, "{}", middle.vel);
        assert!(bits.iter().all(|b| b.pos.is_finite() && b.vel.length() < 8.0));
    }
}
