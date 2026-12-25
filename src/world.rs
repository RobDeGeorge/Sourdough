use bevy::pbr::CascadeShadowConfigBuilder;
use bevy::prelude::*;

use crate::meta::BiomeMeta;

#[derive(Component)]
pub struct FlickerLantern {
    pub base_intensity: f32,
    pub phase: f32,
}

#[derive(Component)]
pub struct LighthouseBeacon {
    pub speed: f32,
}

pub fn setup_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    meta: Res<BiomeMeta>,
) {
    // Load Photogrammetry-upgraded Blender glTF scene
    commands.spawn((
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset("biomes/twinmoon_cove.glb"))),
        Transform::default(),
    ));

    // Grounded twilight skylight ambient (lifts shadowed photogrammetry cliffs & pines cleanly)
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.56, 0.54, 0.72),
        brightness: 460.0,
    });

    // Primary twilight moonlit directional key light with crisp cascade shadows
    let luma_dir = Vec3::from_array(meta.moons.luma_dir).normalize_or(Vec3::new(0.38, 0.34, -0.86));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.94, 0.89, 0.86),
            illuminance: 3400.0,
            shadows_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 0.4,
            maximum_distance: 95.0,
            first_cascade_far_bound: 14.0,
            ..default()
        }
        .build(),
        Transform::from_translation(luma_dir * 70.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Low amber horizon afterglow rim light
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.56, 0.32),
            illuminance: 950.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(-40.0, 10.0, -35.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Warm flickering tungsten/fire point lights at every lantern & campfire
    for (idx, lantern) in meta.lanterns.iter().enumerate() {
        let intensity = if lantern.intensity <= 0.0 {
            26000.0
        } else if lantern.intensity < 500.0 {
            lantern.intensity * 480.0
        } else {
            lantern.intensity
        };
        let is_campfire = lantern.kind == "campfire" || lantern.intensity > 90.0;
        let range = if is_campfire {
            22.0
        } else if lantern.kind == "porch" {
            16.0
        } else {
            13.5
        };
        commands.spawn((
            PointLight {
                color: Color::srgb(lantern.color[0], lantern.color[1], lantern.color[2]),
                intensity,
                range,
                radius: 0.12,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(Vec3::from_array(lantern.pos)),
            FlickerLantern {
                base_intensity: intensity,
                phase: idx as f32 * 1.73,
            },
        ));
    }

    // Soft atmospheric Cove Lighthouse Beacon (subtle misty volumetric cone + sweeping warm spot)
    if let Some(beacon) = &meta.lighthouse_beacon {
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
                        shadows_enabled: false,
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
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, 0.0)
                        .looking_at(Vec3::new(0.0, -5.0, -30.0), Vec3::Y),
                ));

                parent.spawn((
                    Mesh3d(cone_mesh),
                    MeshMaterial3d(cone_mat),
                    Transform::from_xyz(0.0, -2.8, -18.2)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - 0.15)),
                ));
            });
    }
}

pub fn animate_world_lights(
    time: Res<Time>,
    mut lanterns: Query<(&mut PointLight, &FlickerLantern)>,
    mut beacons: Query<(&mut Transform, &LighthouseBeacon)>,
) {
    let t = time.elapsed_secs();
    for (mut light, f) in &mut lanterns {
        let wave = (t * 3.1 + f.phase).sin() * 0.055 + (t * 7.3 + f.phase * 1.9).sin() * 0.03;
        light.intensity = f.base_intensity * (1.0 + wave);
    }
    for (mut tf, b) in &mut beacons {
        tf.rotate_y(b.speed * time.delta_secs());
    }
}
