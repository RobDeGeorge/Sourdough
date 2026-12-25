//! Light in an area: moonlight, afterglow, lanterns, embers and the beacon.

use bevy::camera::visibility::RenderLayers;
use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster};
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;

use super::air::unsteady;
use super::hanging::OfLamp;
use super::beam::{BeamMaterial, beam_mesh};
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;

/// WebGL2 allows one directional light and one shadow cascade. Asking for more
/// is not an error there: the extras silently disappear. So ask for less.
const FULL_LIGHTING: bool = false;

/// Blender lamp watts to Bevy lumens, matched by eye against the Cycles renders.
const WATTS_TO_LUMENS: f32 = 250.0;

#[derive(Component)]
struct Flicker {
    base_intensity: f32,
    lamp: usize,
    amount: f32,
    home: Vec3,
    /// How far the brightest part of the flame wanders, and its shadows with it.
    dance: f32,
    casts: bool,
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
        .add_systems(OnEnter(AppState::Playing), gather_round)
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
    let mut shaded = false;
    for (idx, lamp) in area.layout.lights.iter().enumerate() {
        let origin = Vec3::from(lamp.pos);
        let fire = lamp.embers > 0;
        let intensity = lamp.watts * WATTS_TO_LUMENS * if fire { 3.6 } else { 1.0 };
        // Between how the colours read on screen and as light: neither alone
        // looks like flame on sand.
        let [r, g, b] = lamp.color.map(|c| c.powf(1.5));
        commands.spawn((
            InArea,
            OfLamp(origin),
            Name::new(lamp.name.clone()),
            PointLight {
                color: Color::linear_rgb(r, g, b),
                intensity,
                range: if lamp.watts > 140.0 { 15.0 } else { 13.5 },
                radius: 0.12,
                // The browser can shade one point light, so the first fire has it.
                shadow_maps_enabled: false,
                shadow_depth_bias: 0.06,
                ..default()
            },
            Transform::from_translation(origin),
            Flicker {
                base_intensity: intensity,
                lamp: area.layout.beacons.len() + idx,
                amount: lamp.flicker,
                home: origin + if fire { Vec3::Y * 0.22 } else { Vec3::ZERO },
                dance: if fire { 0.07 } else { 0.0 },
                casts: fire && !std::mem::replace(&mut shaded, true),
            },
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

/// Drawing a fire's shadows means drawing the world around it six more times,
/// so only do it for somebody near enough to see them.
const SHADOWS_WITHIN: f32 = 13.0;

fn flicker(
    time: Res<Time>,
    blaze: Res<super::Blaze>,
    eye: Query<&Transform, (With<PlayerCamera>, Without<Flicker>)>,
    mut lights: Query<(&mut PointLight, &mut Transform, &Flicker)>,
) {
    let eye = eye.single().map_or(Vec3::ZERO, |e| e.translation);
    let t = time.elapsed_secs_wrapped();
    for (mut light, mut at, f) in &mut lights {
        light.intensity = f.base_intensity * unsteady(f.lamp, f.amount, t) * if f.dance > 0.0 { 1.0 + blaze.0 * 0.9 } else { 1.0 };
        if !f.casts {
            continue;
        }
        let near = eye.distance(f.home) < SHADOWS_WITHIN + if light.shadow_maps_enabled { 1.5 } else { 0.0 };
        if light.shadow_maps_enabled != near {
            light.shadow_maps_enabled = near;
        }
        if f.dance > 0.0 {
            let sway = Vec3::new(
                (t * 5.3).sin() + (t * 11.9).sin() * 0.6,
                (t * 7.1).sin() * 0.9 + (t * 15.7).sin() * 0.5,
                (t * 6.1 + 2.0).sin() + (t * 13.3).sin() * 0.6,
            );
            at.translation = f.home + sway * f.dance * 0.6;
        }
    }
}

/// The layer of things that throw shadows from a lantern in the hand.
pub const LAMPLIT: usize = 2;

/// What a fire's shadows are made of: things this near it, on a layer of their
/// own. The land itself is left out: it is large, and hides nothing from a fire.
pub const FIRELIT: RenderLayers = RenderLayers::layer(1);
const ROUND_THE_FIRE: f32 = 9.0;

fn gather_round(
    mut commands: Commands,
    fires: Query<(Entity, &Flicker)>,
    things: Query<(Entity, &GlobalTransform, &Aabb), (With<Mesh3d>, Without<NotShadowCaster>)>,
    camera: Query<Entity, With<PlayerCamera>>,
) {
    let Some((fire, f)) = fires.iter().find(|(_, f)| f.casts) else { return };
    commands.entity(fire).insert(FIRELIT);
    for eye in &camera {
        commands.entity(eye).insert(FIRELIT.with(0).with(LAMPLIT));
    }
    for (thing, at, bounds) in &things {
        let middle = at.transform_point(bounds.center.into());
        let size = at.radius_vec3a(bounds.half_extents);
        if size < 8.0 && middle.distance(f.home) - size < ROUND_THE_FIRE {
            commands.entity(thing).insert(FIRELIT.with(0));
        }
    }
}

fn turn_beacon(time: Res<Time>, mut beacons: Query<(&mut Transform, &LighthouseBeacon)>) {
    for (mut transform, beacon) in &mut beacons {
        transform.rotate_y(beacon.speed * time.delta_secs());
    }
}
