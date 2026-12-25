//! Light in an area: moonlight, afterglow, lanterns, embers and the beacon.

use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster};
use bevy::prelude::*;

use super::pseudo_rand;
use crate::area::CurrentArea;
use crate::state::AppState;

/// WebGL2 allows one directional light and one shadow cascade. Asking for more
/// is not an error there: the extras silently disappear. So ask for less.
const FULL_LIGHTING: bool = cfg!(not(target_arch = "wasm32"));

/// Blender lamp watts to Bevy lumens, matched by eye against the Cycles renders.
const WATTS_TO_LUMENS: f32 = 480.0;

#[derive(Component)]
struct Flicker {
    base_intensity: f32,
    phase: f32,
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

    let moonlight = Vec3::from(area.moons.luma_dir).normalize_or(Vec3::Y);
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

/// A light and two drifting embers for every lantern and fire.
fn setup_lanterns(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    area: Res<CurrentArea>,
) {
    let mote_mesh = meshes.add(Sphere::new(0.026).mesh().ico(0).unwrap());
    let mote_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.78, 0.40, 0.8),
        emissive: LinearRgba::new(2.8, 1.6, 0.5, 1.0),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    for (idx, lantern) in area.lanterns.iter().enumerate() {
        let origin = Vec3::from(lantern.pos);
        let intensity = lantern.intensity * WATTS_TO_LUMENS;
        let [r, g, b] = lantern.color;
        commands.spawn((
            Name::new(lantern.name.clone()),
            PointLight {
                color: Color::srgb(r, g, b),
                intensity,
                range: if lantern.intensity > 90.0 { 22.0 } else { 13.5 },
                radius: 0.12,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(origin),
            Flicker { base_intensity: intensity, phase: idx as f32 * 1.73 },
        ));
        for j in 0..2u32 {
            let seed = (idx as u32) * 13 + j * 29 + 1;
            commands.spawn((
                NotShadowCaster,
                Mesh3d(mote_mesh.clone()),
                MeshMaterial3d(mote_mat.clone()),
                Transform::from_translation(origin),
                FloatingEmber {
                    origin,
                    phase: pseudo_rand(seed) * std::f32::consts::TAU,
                    radius: 0.28 + pseudo_rand(seed + 5) * 0.55,
                    height: 0.75 + pseudo_rand(seed + 9) * 1.0,
                },
            ));
        }
    }
}

fn setup_beacon(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    area: Res<CurrentArea>,
) {
    // Soft atmospheric Cove Lighthouse Beacon (subtle misty volumetric cone + sweeping warm spot)
    if let Some(beacon) = &area.lighthouse_beacon {
        let beacon_pos = Vec3::from_array(beacon.pos);
        let cone_mesh = meshes.add(Cone {
            radius: 4.8,
            height: 36.0,
        });
        let cone_mat = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.86, 0.58, 0.018),
            emissive: LinearRgba::new(0.24, 0.18, 0.08, 1.0),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            cull_mode: None,
            ..default()
        });

        commands
            .spawn((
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
                        .looking_at(Vec3::new(0.0, -5.0, -30.0), Vec3::Y),
                ));

                parent.spawn((
                    NotShadowCaster,
                    Mesh3d(cone_mesh),
                    MeshMaterial3d(cone_mat),
                    Transform::from_xyz(0.0, -2.8, -18.2)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - 0.15)),
                ));
            });
    }
}

fn flicker(time: Res<Time>, mut lights: Query<(&mut PointLight, &Flicker)>) {
    let t = time.elapsed_secs();
    for (mut light, f) in &mut lights {
        let wave = (t * 3.1 + f.phase).sin() * 0.055 + (t * 7.3 + f.phase * 1.9).sin() * 0.03;
        light.intensity = f.base_intensity * (1.0 + wave);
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
