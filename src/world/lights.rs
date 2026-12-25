//! Light in an area: moonlight, afterglow, lanterns, embers and the beacon.

use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster};
use bevy::prelude::*;

use super::pseudo_rand;
use super::beam::{BeamMaterial, beam_mesh};
use crate::area::{CurrentArea, InArea};
use crate::state::AppState;

/// WebGL2 allows one directional light and one shadow cascade. Asking for more
/// is not an error there: the extras silently disappear. So ask for less.
const FULL_LIGHTING: bool = cfg!(not(target_arch = "wasm32"));

/// Blender lamp watts to Bevy lumens, matched by eye against the Cycles renders.
const WATTS_TO_LUMENS: f32 = 310.0;

#[derive(Component)]
struct Flicker {
    base_intensity: f32,
    phase: f32,
    amount: f32,
}

#[derive(Component)]
struct LighthouseBeacon {
    speed: f32,
}

#[derive(Component)]
struct FloatingEmber {
    origin: Vec3,
    phase: f32,
    radius: f32,
    height: f32,
}

pub struct LightsPlugin;

impl Plugin for LightsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::Building),
            (setup_sky_light, setup_lanterns, setup_beacon),
        )
        .add_systems(Update, (flicker, turn_beacon, float_embers));
    }
}

fn setup_sky_light(mut commands: Commands, area: Res<CurrentArea>) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.56, 0.54, 0.72),
        brightness: 460.0,
        ..default()
    });

    let moonlight = Vec3::from(area.def.moons.luma_dir).normalize_or(Vec3::Y);
    let shadows = if FULL_LIGHTING {
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 0.4,
            maximum_distance: 95.0,
            first_cascade_far_bound: 14.0,
            ..default()
        }
    } else {
        // One cascade has to cover everything: keep it near, where it shows.
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.1,
            maximum_distance: 45.0,
            ..default()
        }
    };
    commands.spawn((
        InArea,
        Name::new("Moonlight"),
        DirectionalLight {
            color: Color::srgb(0.94, 0.89, 0.86),
            illuminance: 3400.0,
            shadow_maps_enabled: true,
            ..default()
        },
        shadows.build(),
        Transform::from_translation(moonlight * 70.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    if FULL_LIGHTING {
        commands.spawn((
            InArea,
            Name::new("Afterglow"),
            DirectionalLight {
                color: Color::srgb(1.0, 0.56, 0.32),
                illuminance: 950.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(-40.0, 10.0, -35.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
}

fn setup_lanterns(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    area: Res<CurrentArea>,
) {
    let spark = meshes.add(Sphere::new(0.011).mesh().ico(1).unwrap());
    let glow = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(5.0, 1.9, 0.45),
        unlit: true,
        ..default()
    });
    for (idx, lamp) in area.layout.lights.iter().enumerate() {
        let origin = Vec3::from(lamp.pos);
        let intensity = lamp.watts * WATTS_TO_LUMENS;
        let [r, g, b] = lamp.color;
        commands.spawn((
            InArea,
            Name::new(lamp.name.clone()),
            PointLight {
                color: Color::srgb(r, g, b),
                intensity,
                range: if lamp.watts > 140.0 { 22.0 } else { 13.5 },
                radius: 0.12,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(origin),
            Flicker { base_intensity: intensity, phase: idx as f32 * 1.73, amount: lamp.flicker },
        ));
        for j in 0..lamp.embers {
            let seed = (idx as u32) * 131 + j * 29 + 1;
            commands.spawn((
                InArea,
                NotShadowCaster,
                Mesh3d(spark.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_translation(origin),
                FloatingEmber {
                    origin,
                    phase: pseudo_rand(seed) * std::f32::consts::TAU,
                    radius: 0.05 + pseudo_rand(seed + 5) * 0.22,
                    height: 0.8 + pseudo_rand(seed + 9) * 1.3,
                },
            ));
        }
    }
}

fn setup_beacon(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut beams: ResMut<Assets<BeamMaterial>>,
    area: Res<CurrentArea>,
) {
    // Soft atmospheric Cove Lighthouse Beacon (subtle misty volumetric cone + sweeping warm spot)
    for beacon in &area.layout.beacons {
        let beacon_pos = Vec3::from_array(beacon.pos);
        let aim = Vec3::new(0.0, -5.0, -30.0);
        let cone_mesh = meshes.add(beam_mesh(aim, 34.0, 0.45, 4.6));
        let cone_mat = beams.add(BeamMaterial::beam(LinearRgba::new(1.0, 0.80, 0.50, 0.16)));

        commands
            .spawn((
                InArea,
                Transform::from_translation(beacon_pos),
                Visibility::default(),
                LighthouseBeacon { speed: 0.22 },
            ))
            .with_children(|parent| {
                parent.spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.82, 0.48),
                        intensity: 165_000.0,
                        range: 36.0,
                        radius: 0.45,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::default(),
                ));

                parent.spawn((
                    SpotLight {
                        color: Color::srgb(1.0, 0.84, 0.52),
                        intensity: 1_100_000.0,
                        range: 105.0,
                        outer_angle: 0.30,
                        inner_angle: 0.12,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, 0.0)
                        .looking_at(aim, Vec3::Y),
                ));

                parent.spawn((
                    NotShadowCaster,
                    Mesh3d(cone_mesh),
                    MeshMaterial3d(cone_mat),
                ));
            });
    }
}

fn flicker(time: Res<Time>, mut lights: Query<(&mut PointLight, &Flicker)>) {
    let t = time.elapsed_secs();
    for (mut light, f) in &mut lights {
        let wave = (t * 3.1 + f.phase).sin() * 0.055 + (t * 7.3 + f.phase * 1.9).sin() * 0.03;
        light.intensity = f.base_intensity * (1.0 + wave * f.amount);
    }
}

fn turn_beacon(time: Res<Time>, mut beacons: Query<(&mut Transform, &LighthouseBeacon)>) {
    for (mut transform, beacon) in &mut beacons {
        transform.rotate_y(beacon.speed * time.delta_secs());
    }
}

fn float_embers(time: Res<Time>, mut embers: Query<(&mut Transform, &FloatingEmber)>) {
    let t = time.elapsed_secs();
    for (mut transform, ember) in &mut embers {
        let a = t * 0.55 + ember.phase;
        let lift = ((t * 0.26 + ember.phase * 0.3) % 1.0) * ember.height;
        transform.translation =
            ember.origin + Vec3::new(a.cos() * ember.radius, lift - 0.08, a.sin() * ember.radius);
        let fade = (lift / ember.height * std::f32::consts::PI).sin().max(0.12);
        transform.scale = Vec3::splat(fade);
    }
}
