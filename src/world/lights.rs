//! Light in an area: moonlight, afterglow, lanterns, embers and the beacon.

use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster};
use bevy::prelude::*;

use super::air::unsteady;
use super::beam::{BeamMaterial, beam_mesh};
use crate::area::{CurrentArea, InArea};
use crate::state::AppState;

/// WebGL2 allows one directional light and one shadow cascade. Asking for more
/// is not an error there: the extras silently disappear. So ask for less.
const FULL_LIGHTING: bool = false;

/// Blender lamp watts to Bevy lumens, matched by eye against the Cycles renders.
const WATTS_TO_LUMENS: f32 = 310.0;

#[derive(Component)]
struct Flicker {
    base_intensity: f32,
    lamp: usize,
    amount: f32,
}

#[derive(Component)]
struct LighthouseBeacon {
    speed: f32,
}

pub struct LightsPlugin;

impl Plugin for LightsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::Building),
            (setup_sky_light, setup_lanterns, setup_beacon),
        )
        .add_systems(Update, (flicker, turn_beacon));
    }
}

fn setup_sky_light(mut commands: Commands, area: Res<CurrentArea>) {
    commands.insert_resource(GlobalAmbientLight { brightness: 0.0, ..default() });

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
    let [r, g, b] = area.def.look.moonlight;
    commands.spawn((
        InArea,
        Name::new("Moonlight"),
        DirectionalLight {
            color: Color::linear_rgb(r, g, b),
            illuminance: area.def.look.moon_lux,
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
    area: Res<CurrentArea>,
) {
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
            Flicker { base_intensity: intensity, lamp: area.layout.beacons.len() + idx, amount: lamp.flicker },
        ));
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
        // The beam in the air runs level, far out over the sea; the pool of light
        // it drags across the land comes from the spot lamp below.
        let cone_mesh = meshes.add(beam_mesh(Vec3::new(0.0, -1.6, -30.0), 150.0, 0.55, 6.5));
        let cone_mat = beams.add(BeamMaterial::beam(LinearRgba::new(1.0, 0.80, 0.50, 0.42)));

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
    let t = time.elapsed_secs_wrapped();
    for (mut light, f) in &mut lights {
        light.intensity = f.base_intensity * unsteady(f.lamp, f.amount, t);
    }
}

fn turn_beacon(time: Res<Time>, mut beacons: Query<(&mut Transform, &LighthouseBeacon)>) {
    for (mut transform, beacon) in &mut beacons {
        transform.rotate_y(beacon.speed * time.delta_secs());
    }
}
