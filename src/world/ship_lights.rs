//! What the ship gives off: the blue jets behind her engines, and the lamp in
//! her nose. How she flies is `flight.rs`, her parts are `ship.rs`; all that is
//! asked of them here is how hard she works.
//!
//! Her model says where: an empty called `Ship_Jet_..` under a pod, or
//! `Ship_Lamp_..`, each with -Z the way it blows or shines. The scale of a jet
//! is how wide its nozzle is open. Without them the places below are used,
//! measured from the model.

use avian3d::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;

use super::beam::{BeamMaterial, beam_mesh};
use super::day::Now;
use super::flight::FASTEST;
use super::ship::Ship;
use super::water::Sea;
use crate::player::Player;
use crate::state::AppState;

/// The lip of the nozzle, in a pod, and how wide it is open.
const LIP: Vec3 = Vec3::new(0.0, 0.0, 0.93);
const WIDE: f32 = 0.21;
/// The glass in her nose.
const NOSE: Vec3 = Vec3::new(0.0, 0.49, -4.36);
/// Below this the engines only glow.
const LIGHTS_UP: f32 = 0.03;
/// How many times its own width a jet can spread, along the ground too.
/// jet.wesl stays inside it.
const ROOM: f32 = 4.2;

/// How strong the lamp is, how far it reaches, and how wide: radians off its middle.
const LUMENS: f32 = 420_000.0;
const REACH: f32 = 75.0;
const CONE: (f32, f32) = (0.09, 0.25);
/// How much of it hangs in the air.
const BEAM: f32 = 26.0;

#[derive(ShaderType, Debug, Clone, Default)]
struct Blast {
    /// The middle of the nozzle, and how hard it blows, 0 to 1.
    from: Vec4,
    /// Which way, and how far.
    along: Vec4,
    /// How wide it leaves; how high the ground or sea under it is; how much room it has to the side.
    size: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
struct JetMaterial {
    #[uniform(0)]
    blast: Blast,
}

impl Material for JetMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/jet.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }
}

/// Sits at a nozzle, -Z the way it blows.
#[derive(Component)]
struct Jet {
    paint: Handle<JetMaterial>,
    wide: f32,
    room: Entity,
    light: Entity,
}

#[derive(Component)]
struct NoseLamp;

/// The light seen hanging in the air.
#[derive(Component)]
struct NoseBeam;

pub struct ShipLightsPlugin;

impl Plugin for ShipLightsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<JetMaterial>::default())
            .add_systems(Update, (fit, shine.run_if(resource_exists::<Now>)).run_if(in_state(AppState::Playing)))
            // Where the pods have just been turned to, or the jets would trail behind.
            .add_systems(PostUpdate, blow.after(TransformSystems::Propagate).run_if(in_state(AppState::Playing)));
    }
}

fn fit(
    mut commands: Commands,
    ships: Query<Entity, Added<Ship>>,
    children: Query<&Children>,
    names: Query<&Name>,
    places: Query<&Transform>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut jets: ResMut<Assets<JetMaterial>>,
    mut beams: ResMut<Assets<BeamMaterial>>,
) {
    for ship in &ships {
        let parts: Vec<(Entity, &str)> = children.iter_descendants(ship).filter_map(|e| Some((e, names.get(e).ok()?.as_str()))).collect();
        let called = |what: &str| parts.iter().filter(|(_, n)| n.starts_with(what)).map(|p| p.0).collect::<Vec<_>>();

        let mut nozzles = called("Ship_Jet_");
        let aft = Transform::from_translation(LIP).with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        if nozzles.is_empty() {
            nozzles = called("Ship_Pod_").into_iter().map(|pod| commands.spawn((aft, Visibility::default(), ChildOf(pod))).id()).collect();
        }
        // One long, one wide, from the nozzle along -Z.
        let room = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(20).build().rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).translated_by(Vec3::NEG_Z * 0.5));
        for nozzle in nozzles {
            let paint = jets.add(JetMaterial::default());
            let space = commands.spawn((Mesh3d(room.clone()), MeshMaterial3d(paint.clone()), NotShadowCaster, Transform::default(), Visibility::Hidden, ChildOf(nozzle))).id();
            let light = commands
                .spawn((
                    PointLight { color: Color::linear_rgb(0.16, 0.42, 1.0), intensity: 0.0, range: 9.0, radius: 0.2, shadow_maps_enabled: false, ..default() },
                    Transform::from_translation(Vec3::NEG_Z * 0.8),
                    Visibility::Hidden,
                    ChildOf(nozzle),
                ))
                .id();
            // Its scale is a measure and must not shrink what hangs on it.
            let place = places.get(nozzle).copied().unwrap_or(aft);
            let wide = if place.scale.x < 0.9 { place.scale.x } else { WIDE };
            commands.entity(nozzle).insert((Jet { paint, wide, room: space, light }, place.with_scale(Vec3::ONE)));
        }

        let mut lamps = called("Ship_Lamp_");
        if lamps.is_empty() {
            // A little down, so that it finds the ground ahead.
            let ahead = Transform::from_translation(NOSE).with_rotation(Quat::from_rotation_x(-0.10));
            lamps.push(commands.spawn((ahead, Visibility::default(), ChildOf(ship))).id());
        }
        let cone = meshes.add(beam_mesh(Vec3::NEG_Z, BEAM, 0.13, BEAM * 0.19));
        for lamp in lamps {
            commands.spawn((
                NoseLamp,
                SpotLight { color: Color::linear_rgb(1.0, 0.80, 0.52), intensity: 0.0, range: REACH, inner_angle: CONE.0, outer_angle: CONE.1, shadow_maps_enabled: false, ..default() },
                Transform::default(),
                Visibility::Hidden,
                ChildOf(lamp),
            ));
            commands.spawn((
                NoseBeam,
                NotShadowCaster,
                Mesh3d(cone.clone()),
                MeshMaterial3d(beams.add(BeamMaterial::beam(LinearRgba::new(1.0, 0.80, 0.52, 0.55)))),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(lamp),
            ));
        }
    }
}

/// Her lamp burns when the others do.
fn shine(now: Res<Now>, mut lamps: Query<(&mut SpotLight, &mut Visibility), With<NoseLamp>>, mut beams: Query<&mut Visibility, (With<NoseBeam>, Without<NoseLamp>)>) {
    let lit = now.lamps[0];
    for (mut lamp, mut seen) in &mut lamps {
        if lamp.intensity != LUMENS * lit {
            lamp.intensity = LUMENS * lit;
        }
        seen.set_if_neq(if lit > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
    }
    for mut seen in &mut beams {
        seen.set_if_neq(if lit > 0.5 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn blow(
    ships: Query<&Ship>,
    jets: Query<(&Jet, &GlobalTransform)>,
    space: SpatialQuery,
    sea: Sea,
    player: Single<Entity, With<Player>>,
    mut paints: ResMut<Assets<JetMaterial>>,
    mut rooms: Query<(&mut Transform, &mut Visibility), Without<PointLight>>,
    mut lights: Query<(&mut PointLight, &mut Visibility)>,
) {
    let Some(craft) = ships.iter().next().map(Ship::craft) else { return };
    let filter = SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT);
    for (jet, at) in &jets {
        let (Ok((mut room, mut seen)), Ok((mut light, mut lit))) = (rooms.get_mut(jet.room), lights.get_mut(jet.light)) else { continue };
        let on = craft.power > LIGHTS_UP;
        let show = if on { Visibility::Inherited } else { Visibility::Hidden };
        seen.set_if_neq(show);
        lit.set_if_neq(show);
        if !on {
            continue;
        }
        let power = craft.power.min(1.0);
        let fast = (craft.vel.length() / FASTEST).clamp(0.0, 1.0) * craft.cruise;
        let long = 0.35 + 2.6 * power + 2.2 * power * fast;
        let (from, along) = (at.translation(), at.forward());
        let wide = jet.wide;
        // It does not go into the ground or the sea, but out along it.
        let ground = space.cast_ray(from, Dir3::NEG_Y, long + 1.0, true, &filter).map(|h| from.y - h.distance);
        let floor = ground.into_iter().chain(sea.surface(from)).fold(-1000.0, f32::max);
        room.set_if_neq(Transform::from_scale(Vec3::new(wide * ROOM, wide * ROOM, long)));
        light.intensity = 90_000.0 * power * power;
        if let Some(mut paint) = paints.get_mut(&jet.paint) {
            paint.blast = Blast { from: from.extend(power), along: along.as_vec3().extend(long), size: Vec4::new(wide, floor, wide * ROOM, 0.0) };
        }
    }
}
