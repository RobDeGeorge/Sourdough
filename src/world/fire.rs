//! Flames: a fire for every light in an area that throws embers, and a small
//! steady one on the wick of every other lamp.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::burning::Burning;
use super::day::Now;
use super::hanging::OfLamp;
use super::lamps::StandingLamp;
use super::loose::Loose;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::player::outside::EyeStands;
use crate::state::AppState;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct FireMaterial {
    #[uniform(0)]
    fire: Vec4,
}

impl Material for FireMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/fire.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

/// Turns about its upright axis to face the viewer.
#[derive(Component)]
struct FacesYou;

/// A tongue of the camp fire: its root and its size when nobody feeds it.
#[derive(Component)]
struct Tongue {
    root: Vec3,
    size: Vec2,
}

pub struct FirePlugin;

impl Plugin for FirePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<FireMaterial>::default())
            .add_systems(OnEnter(AppState::Building), (light_fires, light_wicks))
            .add_systems(Update, (leap, kindle, set_alight, cling, give_wick, tend, trim.run_if(resource_exists::<Now>)))
            .add_systems(PostUpdate, face_viewer.in_set(EyeStands));
    }
}

/// The flame's root sits this far under the light it belongs to.
const BELOW_LIGHT: f32 = 0.34;

fn light_fires(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    area: Res<CurrentArea>,
) {
    let card = meshes.add(Rectangle::new(1.0, 1.0));
    for light in area.layout.lights.iter().filter(|l| l.embers > 0) {
        let root = Vec3::from(light.pos) - Vec3::Y * BELOW_LIGHT;
        // One tall column, and low tongues all round the logs, each on its own beat.
        // On a hearth it has to stay under the lintel.
        // The one at the camp is a cooking fire, a third lower: a pan stands at its edge.
        let small = if area.room_at(light.pos.into()).is_some() { 0.55 } else if light.name == super::camp::FIRE { 0.67 } else { 1.0 };
        for (at, wide, tall, beat, bright) in [
            (Vec3::new(0.0, 0.03, 0.0), 0.95, 1.45, 0.0, 0.95),
            (Vec3::new(0.24, 0.0, 0.10), 0.62, 0.72, 7.3, 0.80),
            (Vec3::new(-0.25, 0.0, 0.06), 0.66, 0.66, 13.1, 0.80),
            (Vec3::new(0.05, 0.0, -0.25), 0.72, 0.80, 21.7, 0.75),
            (Vec3::new(-0.06, -0.02, 0.27), 0.60, 0.48, 31.9, 0.80),
        ].map(|(at, wide, tall, beat, bright)| (at * small, wide * small, (if small < 0.6 { f32::min(tall, 1.15) } else { tall }) * small, beat, bright)) {
            commands.spawn((
                (InArea, Layer::Fire),
                FacesYou,
                Tongue { root: root + at, size: Vec2::new(wide, tall) },
                NotShadowCaster,
                Mesh3d(card.clone()),
                MeshMaterial3d(fires.add(FireMaterial { fire: Vec4::new(beat, bright, -tall, wide) })),
                Transform::from_translation(root + at + Vec3::Y * tall * 0.5)
                    .with_scale(Vec3::new(wide, tall, 1.0)),
            ));
        }
    }
}

/// A lamp flame is this big for a lamp of a hundred watts.
const WICK: Vec2 = Vec2::new(0.085, 0.135);

fn light_wicks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    area: Res<CurrentArea>,
) {
    let card = meshes.add(Rectangle::new(1.0, 1.0));
    for (i, light) in area.layout.lights.iter().enumerate().filter(|(_, l)| l.embers == 0) {
        let size = WICK * (light.watts / 100.0).clamp(0.3, 1.0).powf(0.35);
        commands.spawn((
            (InArea, Layer::Fire),
            OfLamp(light.pos.into()),
            Wick { lamp: area.layout.beacons.len() + i, size, carried: !light.fixed },
            FacesYou,
            NotShadowCaster,
            Mesh3d(card.clone()),
            MeshMaterial3d(fires.add(FireMaterial { fire: Vec4::new(i as f32 * 3.7, 1.0, 1.0, 0.0) })),
            Transform::from_translation(light.pos.into()).with_scale(size.extend(1.0)),
        ));
    }
}

/// The flame of a lamp, and which.
#[derive(Component)]
struct Wick {
    lamp: usize,
    size: Vec2,
    carried: bool,
}

/// Put out in the morning and lit at dusk.
fn trim(now: Res<Now>, mut wicks: Query<(&Wick, &mut Transform)>) {
    if !now.is_changed() {
        return;
    }
    for (wick, mut at) in &mut wicks {
        let lit = if wick.carried { 1.0 } else { now.lamps.get(wick.lamp).copied().unwrap_or(1.0) };
        at.scale = (wick.size * lit).extend(1.0);
    }
}

/// The flame of a lamp that is not in the layout.
#[derive(Component)]
struct WickOf(Entity);

fn give_wick(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut fires: ResMut<Assets<FireMaterial>>, fresh: Query<Entity, Added<StandingLamp>>) {
    for lamp in &fresh {
        commands.spawn((
            (InArea, Layer::Fire),
            WickOf(lamp),
            FacesYou,
            NotShadowCaster,
            Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))),
            MeshMaterial3d(fires.add(FireMaterial { fire: Vec4::new(5.3, 1.0, 1.0, 0.0) })),
            Transform::from_scale(Vec3::ZERO),
        ));
    }
}

fn tend(mut commands: Commands, lamps: Query<(&StandingLamp, &GlobalTransform)>, mut wicks: Query<(Entity, &WickOf, &mut Transform)>) {
    for (wick, of, mut at) in &mut wicks {
        let Ok((lamp, place)) = lamps.get(of.0) else {
            commands.entity(wick).despawn();
            continue;
        };
        // A small lantern: a flame half the size of those on the dock.
        let (scale, place) = ((WICK * 0.5 * lamp.lit).extend(1.0), place.translation());
        if at.scale != scale || at.translation != place {
            (at.scale, at.translation) = (scale, place);
        }
    }
}

/// A flame on something that is burning.
#[derive(Component)]
struct ClingsTo {
    thing: Entity,
    at: Vec3,
    size: Vec2,
    age: f32,
}

fn set_alight(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    burning: Query<(Entity, &Loose), Added<Burning>>,
) {
    for (thing, loose) in &burning {
        let card = meshes.add(Rectangle::new(1.0, 1.0));
        let wide = loose.half();
        for (side, tall, beat) in [(-0.55, 0.62, 3.1), (0.5, 0.74, 11.9), (0.0, 0.55, 27.3)] {
            commands.spawn((
                (InArea, Layer::Fire),
                FacesYou,
                NotShadowCaster,
                Mesh3d(card.clone()),
                MeshMaterial3d(fires.add(FireMaterial { fire: Vec4::new(beat, 0.8, -tall, 0.5) })),
                Transform::from_scale(Vec3::ZERO),
                ClingsTo { thing, at: loose.middle() + wide * Vec3::new(side, 0.0, side * 0.7), size: Vec2::new(0.5, tall), age: 0.0 },
            ));
        }
    }
}

fn cling(
    mut commands: Commands,
    time: Res<Time>,
    burning: Query<(&Transform, &Burning), Without<ClingsTo>>,
    mut flames: Query<(Entity, &mut ClingsTo, &mut Transform)>,
) {
    for (flame, mut on, mut place) in &mut flames {
        let Ok((thing, _)) = burning.get(on.thing).map_err(|_| ()).and_then(|b| if b.1.gone { Err(()) } else { Ok(b) }) else {
            commands.entity(flame).despawn();
            continue;
        };
        on.age += time.delta_secs();
        // Catches slowly, and dies down as the wood goes.
        let left = burning.get(on.thing).map_or(0.0, |b| b.1.left());
        let k = (on.age * 0.7).min(1.0) * (left * 2.2).min(1.0);
        let size = on.size * (0.25 + 0.75 * k) * (k * 8.0).min(1.0);
        place.scale = size.extend(1.0);
        place.translation = thing.transform_point(on.at) + Vec3::Y * size.y * 0.42;
    }
}

/// Fed, the flames stand taller.
fn leap(blaze: Res<super::Blaze>, mut tongues: Query<(&Tongue, &mut Transform)>) {
    if !blaze.is_changed() {
        return;
    }
    for (tongue, mut at) in &mut tongues {
        let size = tongue.size * Vec2::new(1.0 + blaze.0 * 0.28, 1.0 + blaze.0 * 0.62);
        at.scale = size.extend(1.0);
        at.translation = tongue.root + Vec3::Y * size.y * 0.5;
    }
}

/// A fire that does not come from the area's own list, such as the smith's: at its place it burns low among the coals,
/// and its smoke goes up a pipe (`smoke.rs`).
#[derive(Component)]
pub(super) struct Hearth {
    /// Where the pipe ends, in the world.
    pub chimney: Vec3,
    pub sparks: f32,
}

/// How far the coals lie under the middle of such a fire.
const OVER_COALS: f32 = 0.20;

fn kindle(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut fires: ResMut<Assets<FireMaterial>>, hearths: Query<&Transform, Added<Hearth>>) {
    for hearth in &hearths {
        let card = meshes.add(Rectangle::new(1.0, 1.0));
        let root = hearth.translation - Vec3::Y * OVER_COALS;
        for (at, wide, tall, beat) in [(Vec3::ZERO, 0.30, 0.40, 3.0), (Vec3::new(0.05, -0.01, 0.10), 0.22, 0.25, 11.7), (Vec3::new(-0.05, -0.01, -0.09), 0.23, 0.22, 19.3)] {
            commands.spawn((
                (InArea, Layer::Fire),
                FacesYou,
                crate::switches::Switch::new("smithy"),
                NotShadowCaster,
                Mesh3d(card.clone()),
                MeshMaterial3d(fires.add(FireMaterial { fire: Vec4::new(beat, 0.55, -tall, wide) })),
                Transform::from_translation(root + at + Vec3::Y * tall * 0.5).with_scale(Vec3::new(wide, tall, 1.0)),
            ));
        }
    }
}

fn face_viewer(
    camera: Query<&Transform, (With<PlayerCamera>, Without<FacesYou>)>,
    mut cards: Query<&mut Transform, With<FacesYou>>,
) {
    let Ok(camera) = camera.single() else { return };
    for mut card in &mut cards {
        let to = camera.translation - card.translation;
        card.rotation = Quat::from_rotation_y(to.x.atan2(to.z));
    }
}
