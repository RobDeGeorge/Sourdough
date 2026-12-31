//! Lightning in a thunderstorm (note 133): when and where it strikes, the bolt one sees, and its light on land, sea and rain, which for that
//! moment is the light of the sky's own sun or moon, so it costs no light and no shadow of its own. Its way is `crate::bolt`, and so is its
//! thunder's (`ui/thunder.rs`). The clouds that light up from within are the sky's: it reads `Flash`. Switch `lightning`.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, SimulationLightSystems};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::layers::Layer;
use super::day::Now;
use super::lights::{Heaven, Heavens};
use super::origin::Shifted;
use super::pseudo_rand;
use super::sky::Flash;
use crate::area::{CurrentArea, InArea};
use crate::bolt::{Piece, bolt};
use crate::messages::{ToGame, ToUi};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Metres over the sea at which the clouds hang.
const CLOUDS: f32 = 850.0;
/// The nearest and the farthest it comes by itself.
const NEAR: f32 = 280.0;
const FAR: f32 = 6500.0;
/// Beyond this the clouds are lost in the haze, and their light with them: one would hear thunder from nothing.
const HAZE: f32 = 7800.0;
/// The bolt is drawn no further off than this, and as large as it looks from there: beyond it nothing is drawn.
const DRAWN: f32 = 600.0;
/// Lux on the land from one that strikes near by; a clear noon has 8000.
const LUX: f32 = 7000.0;
/// Seconds between the beginnings of two strikes, at the least. With three pulses to a strike there are never more than three in a second.
const APART: f32 = 2.0;
const PULSES: usize = 3;

struct Strike {
    age: f32,
    top: Vec3,
    /// Where its light on land and sea comes from.
    shines: Vec3,
    /// How much of its light comes here.
    near: f32,
    /// When it lights up again, and how strongly.
    pulses: [(f32, f32); PULSES],
}

impl Strike {
    fn new(seed: u32, top: Vec3, near: f32) -> Self {
        let r = |n: u32| pseudo_rand(seed.wrapping_mul(31).wrapping_add(n));
        // As far apart as return strokes really are, 40 to 100 ms.
        let second = 0.05 + 0.05 * r(1);
        let third = second + 0.05 + 0.05 * r(2);
        Self { age: 0.0, top, shines: top, near, pulses: [(0.0, 1.0), (second, 0.35 + 0.5 * r(3)), (third, if r(4) < 0.6 { 0.25 + 0.4 * r(5) } else { 0.0 })] }
    }

    /// How bright it is now, 0 to 1. `soft`: one slow swell and no flicker.
    fn bright(&self, soft: bool) -> f32 {
        if soft {
            let t = self.age / 0.9;
            return if (0.0..1.0).contains(&t) { 0.3 * (t * std::f32::consts::PI).sin().powi(2) } else { 0.0 };
        }
        let of = |(at, how): (f32, f32)| {
            let t = self.age - at;
            if t < 0.0 { 0.0 } else { how * (-t / 0.055).exp() }
        };
        let all = self.pulses.into_iter().map(of).fold(0.0, f32::max);
        if all < 0.004 { 0.0 } else { all }
    }

    fn over(&self) -> bool {
        self.age > 1.0
    }
}

#[derive(Resource, Default)]
struct Storm {
    wait: f32,
    count: u32,
    /// Somebody asked for one: near by, or out at sea.
    asked: Option<bool>,
    now: Option<Strike>,
    soft: bool,
    /// The light of the sky is not as `lights.rs` left it.
    lit: bool,
}

#[derive(Component)]
struct Bolt;

/// Whether there is a flash, and a few pictures more, in which the bolt goes and the sea is as before.
fn strikes(storm: Res<Storm>, mut awake: Local<crate::state::Awake>) -> bool {
    awake.while_(storm.now.is_some() || storm.lit)
}

pub struct LightningPlugin;

impl Plugin for LightningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Storm>()
            .add_systems(Update, (asks, strike, glare.after(Heavens)).chain().in_set(crate::state::Playing).run_if(resource_exists::<Now>).run_if(resource_exists::<CurrentArea>))
            .add_systems(PostUpdate, (on_the_sea.run_if(resource_exists::<Now>), bolt_fades.before(SimulationLightSystems::UpdateDirectionalLightCascades)).run_if(strikes))
            .add_systems(OnExit(AppState::Playing), |mut storm: ResMut<Storm>, mut flash: ResMut<Flash>| (storm.now, storm.lit, flash.strength) = (None, false, 0.0));
    }
}

fn asks(mut asks: MessageReader<ToGame>, mut storm: ResMut<Storm>) {
    for ask in asks.read() {
        match ask {
            ToGame::Strike { near } => storm.asked = Some(*near),
            ToGame::Flashes { soft } => storm.soft = *soft,
            _ => {}
        }
    }
}

/// How far off the storm is: it comes nearer and goes off again, once in some seven minutes.
fn away(t: f32) -> f32 {
    let k = 0.5 + 0.5 * (t / 68.0).sin() * (0.8 + 0.2 * (t / 23.0).sin());
    NEAR * (FAR / NEAR).powf(k.clamp(0.0, 1.0))
}

/// Seconds until the next: seldom when it is far off.
fn pause(away: f32, dice: f32) -> f32 {
    let usual = 9.0 + 26.0 * (away / FAR);
    // Now two in a row, now a long while nothing.
    (usual * (0.05 + -(1.0 - dice).max(1e-3).ln())).clamp(APART, usual * 3.0)
}

fn strike(
    mut commands: Commands,
    time: Res<Time>,
    now: Res<Now>,
    switches: Res<Switches>,
    eye: Single<&Transform, With<PlayerCamera>>,
    space: avian3d::prelude::SpatialQuery,
    sea: super::water::Sea,
    mut storm: ResMut<Storm>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    mut ui: MessageWriter<ToUi>,
) {
    let asked = storm.asked.take();
    if let Some(it) = &mut storm.now {
        it.age += time.delta_secs();
        if it.over() {
            storm.now = None;
        }
    }
    let blows = now.weather.storm > 0.6 && switches.on("lightning");
    if !blows && asked.is_none() {
        // The first one lets one wait a little.
        storm.wait = 6.0;
        return;
    }
    storm.wait -= time.delta_secs();
    if storm.now.is_some() || (asked.is_none() && storm.wait > 0.0) {
        return;
    }
    storm.count += 1;
    let seed = storm.count.wrapping_mul(7919).wrapping_add((time.elapsed_secs() * 16.0) as u32);
    let r = |n: u32| pseudo_rand(seed.wrapping_add(n * 101));
    let far = match asked {
        Some(true) => 300.0,
        Some(false) => 1000.0,
        None => (away(time.elapsed_secs_wrapped()) * (0.7 + 0.7 * r(1))).clamp(NEAR, HAZE),
    };
    storm.wait = pause(far, r(2)).max(APART);
    let ahead = eye.forward();
    let eye = eye.translation;
    // Asked for, it is before one's eyes or out over the sea, which lies towards -z.
    let turn = match asked {
        Some(false) => -std::f32::consts::FRAC_PI_2 + (r(3) - 0.5) * 0.6,
        Some(true) => ahead.z.atan2(ahead.x) + (r(3) - 0.5) * 0.7,
        None => r(3) * std::f32::consts::TAU,
    };
    let there = Vec2::from(eye.xz()) + Vec2::from_angle(turn) * far;
    let level = sea.level().unwrap_or(0.0);
    let cloud = level + CLOUDS;
    // Most of them never leave the clouds.
    let down = asked.is_some() || r(4) < 0.4;
    let (top, foot) = if down {
        let lean = Vec2::from_angle(r(5) * std::f32::consts::TAU) * 260.0 * r(6);
        let from = Vec3::new(there.x, cloud - 5.0, there.y);
        let ground = space.cast_ray(from, Dir3::NEG_Y, CLOUDS, true, &default()).map_or(level, |hit| (from.y - hit.distance).max(level));
        (Vec3::new(there.x + lean.x, cloud, there.y + lean.y), Vec3::new(there.x, ground, there.y))
    } else {
        let along = Vec2::from_angle(r(5) * std::f32::consts::TAU) * (500.0 + 1200.0 * r(6));
        (Vec3::new(there.x, cloud + 60.0, there.y), Vec3::new(there.x + along.x, cloud + 160.0 * r(7), there.y + along.y))
    };
    // For the sound of a film, which is made afterwards.
    info!("lightning {seed} from {:?} to {:?}", (top - eye).to_array(), (foot - eye).to_array());
    ui.write(ToUi::Thunder { seed, top: (top - eye).to_array(), foot: (foot - eye).to_array() });
    // Half of it a kilometre off; what stays in the clouds reaches the land through them.
    let near = 1.0 / (1.0 + (far / 1000.0).powi(2)) * if down { 1.0 } else { 0.35 };
    // All of the bolt shines, not its upper end: so it glitters on the water below it, and shadows are long.
    storm.now = Some(Strike { shines: if down { top.lerp(foot, 0.65) } else { top }, ..Strike::new(seed, top, near) });
    if down {
        let paint = paints.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, base_color: Color::BLACK, ..default() });
        let shape = meshes.add(ribbons(&bolt(seed, top, foot), eye));
        commands.spawn(((InArea, Layer::Sky), Bolt, Name::new("Lightning"), Mesh3d(shape), MeshMaterial3d(paint), Transform::from_translation(eye), NotShadowCaster, NoFrustumCulling));
    }
}

/// Each piece as a strip that faces the eye, which is at nought. Far ones come nearer and grow smaller: they look the same.
fn ribbons(pieces: &[Piece], eye: Vec3) -> Mesh {
    let (mut at, mut tint, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    let top = pieces.first().map_or(0.0, |p| p.from.y);
    let bottom = pieces.iter().map(|p| p.to.y).fold(top, f32::min);
    for p in pieces {
        let (a, b) = (p.from - eye, p.to - eye);
        let (off, along) = ((a + b).length() * 0.5, b - a);
        let aside = along.cross(a + b).normalize_or_zero();
        // Some two points wide on a usual screen, however far off; a thick arm close by.
        // Thicker where it comes from the cloud than where it ends.
        let high = ((p.from.y - bottom) / (top - bottom).max(1.0)).clamp(0.0, 1.0);
        let wide = (0.25 + off * 0.0013) * (0.4 + 0.6 * p.strong) * (0.7 + 0.7 * high);
        let near = (DRAWN / off.max(1.0)).min(1.0);
        let start = at.len() as u32;
        for (end, side) in [(a, -1.0), (a, 1.0), (b, -1.0), (b, 1.0)] {
            at.push(((end + aside * wide * side) * near).to_array());
            // It comes out of the cloud, not out of a hole in it.
            let in_cloud = ((top - end.y - eye.y) / 140.0).clamp(0.0, 1.0);
            // And far off it goes down into the haze over the water.
            let haze = 0.8 * (off / 1200.0).min(1.0) * (-(end.y + eye.y - bottom).max(0.0) / 35.0).exp();
            let much = in_cloud * p.strong * (1.0 - haze);
            tint.push([much, much, much, 1.0f32]);
        }
        faces.extend([start, start + 1, start + 2, start + 2, start + 1, start + 3]);
    }
    let up = vec![[0.0f32, 1.0, 0.0]; at.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, tint)
        .with_inserted_indices(Indices::U32(faces))
}

/// Its light on everything: for that moment the sky's own light is brighter and comes from there.
fn glare(now: Res<Now>, mut storm: ResMut<Storm>, mut flash: ResMut<Flash>, eye: Single<&Transform, (With<PlayerCamera>, Without<Heaven>)>, mut heaven: Query<(&mut DirectionalLight, &mut Transform), With<Heaven>>, mut shifts: MessageReader<Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if let Some(it) = &mut storm.now {
        it.top -= off;
        it.shines -= off;
    }
    let (bright, top, shines, near) = storm.now.as_ref().map_or((0.0, Vec3::ZERO, Vec3::ZERO, 0.0), |it| (it.bright(storm.soft), it.top, it.shines, it.near));
    if bright == 0.0 && !storm.lit {
        return;
    }
    (flash.at, flash.strength) = (top, bright);
    storm.lit = bright > 0.0;
    let much = LUX * near * bright;
    let own = Vec3::new(now.sky.light.x, now.sky.light.y, now.sky.light.z);
    let sum = now.lux + much;
    // At nought it is just as `turn_heaven` leaves it.
    let tint = if sum > 0.0 { (own * now.lux + Vec3::new(0.74, 0.84, 1.0) * much) / sum } else { own };
    for (mut light, mut at) in &mut heaven {
        light.color = Color::linear_rgb(tint.x, tint.y, tint.z);
        light.illuminance = sum;
        // By day the sun stays where it is: its shadows are the stronger.
        if much > now.lux {
            let way = (shines - eye.translation).normalize_or(Vec3::Y);
            *at = Transform::from_translation(way.with_y(way.y.max(0.12)).normalize() * 70.0).looking_at(Vec3::ZERO, Vec3::Y);
        }
    }
}

/// The sea mirrors the bright clouds, and glitters under the bolt.
fn on_the_sea(now: Res<Now>, storm: Res<Storm>, eye: Query<&Transform, With<PlayerCamera>>, mut seas: ResMut<Assets<super::water::OceanMaterial>>, mut was: Local<bool>) {
    let it = storm.now.as_ref().map(|it| (it.shines, it.bright(storm.soft))).filter(|it| it.1 > 0.0);
    if it.is_none() && !*was {
        return;
    }
    *was = it.is_some();
    let Ok(eye) = eye.single() else { return };
    for (_, sea) in seas.iter_mut() {
        match it {
            Some((shines, bright)) => sea.set_flash((shines - eye.translation).normalize_or(Vec3::Y), bright),
            None => sea.set_other(now.other),
        }
    }
}

fn bolt_fades(mut commands: Commands, storm: Res<Storm>, bolts: Query<(Entity, &MeshMaterial3d<StandardMaterial>), With<Bolt>>, mut paints: ResMut<Assets<StandardMaterial>>) {
    for (bolt, paint) in &bolts {
        let Some(it) = &storm.now else {
            commands.entity(bolt).despawn();
            continue;
        };
        // The channel goes dark long before the clouds do: a few flickers and gone, no gray thread.
        let bright = (it.bright(storm.soft) - 0.12).max(0.0) * 10.0;
        if let Some(mut paint) = paints.get_mut(&paint.0) {
            paint.base_color = Color::linear_rgb(bright * 0.80, bright * 0.86, bright);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_more_than_three_flashes_in_a_second() {
        for seed in 0..200 {
            let mut it = Strike::new(seed, Vec3::Y, 1.0);
            for soft in [false, true] {
                // Each time it grows brighter counts as one.
                let (mut rises, mut was, mut climbs) = (0, 0.0, false);
                for n in 0..1000 {
                    it.age = n as f32 / 1000.0;
                    let bright = it.bright(soft);
                    assert!((0.0..=1.0).contains(&bright));
                    if bright > was + 1e-6 && !climbs {
                        (rises, climbs) = (rises + 1, true);
                    } else if bright < was {
                        climbs = false;
                    }
                    was = bright;
                }
                assert!(rises <= if soft { 1 } else { PULSES }, "{seed}: {rises}");
                assert!(was == 0.0 || soft && was < 0.01, "it is over within a second: {was}");
            }
        }
        assert!((0..1000).all(|n| pause(NEAR, n as f32 / 1000.0) >= APART), "and the next one waits until this one is over");
    }

    #[test]
    fn it_comes_nearer_and_goes_off_again() {
        let all: Vec<f32> = (0..1800).map(|t| away(t as f32)).collect();
        assert!(all.iter().all(|a| (NEAR..=FAR).contains(a)));
        assert!(all.iter().any(|a| *a < 600.0) && all.iter().any(|a| *a > 4500.0));
        let usual = |far: f32| (0..1000).map(|n| pause(far, n as f32 / 1000.0)).sum::<f32>() / 1000.0;
        println!("near by every {:.0} s, far off every {:.0} s", usual(NEAR), usual(FAR));
        assert!(usual(FAR) > 2.0 * usual(NEAR));
    }

    #[test]
    fn a_far_bolt_looks_as_large_as_it_is() {
        let eye = Vec3::new(5.0, 2.0, -3.0);
        let pieces = bolt(4, Vec3::new(3000.0, 850.0, 0.0), Vec3::new(3000.0, 0.0, 0.0));
        let mesh = ribbons(&pieces, eye);
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!(at.len(), pieces.len() * 4);
        assert!(at.iter().all(|p| Vec3::from(*p).is_finite() && Vec3::from(*p).length() < DRAWN * 1.1));
        let (seen, really) = (Vec3::from(at[0]).normalize(), (pieces[0].from - eye).normalize());
        assert!(seen.dot(really) > 0.9999);
    }
}
