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
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;

use super::beam::beam_mesh;
use super::day::Now;
use super::flight::FASTEST;
use super::ship::Ship;
use super::water::Sea;
use crate::player::Player;
use crate::state::AppState;
use crate::switches::{Switch, switched_on};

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

/// What the lamp gives where it lands, in lux, standing and in the air. The moons
/// give up to 2700, and it should cut through the dark: brighter than a true one.
const LANDS: (f32, f32) = (1800.0, 14000.0);
/// How far it reaches, and how wide it is: radians off its middle, full and none.
const REACH: f32 = 240.0;
const CONE: (f32, f32) = (0.08, 0.25);
/// How much of it is seen in the air, and how wide the glass is.
const BEAM: f32 = 60.0;
const GLASS: f32 = 0.12;
const WARM: LinearRgba = LinearRgba::rgb(1.0, 0.80, 0.52);
/// Warmer in the air, for there it is laid over a blue night.
const HAZE: LinearRgba = LinearRgba::rgb(1.0, 0.69, 0.40);

/// How far to tip the lamp down this high above the ground, and how far off it
/// then lands. She looks for the ground some way ahead, not straight below.
fn aim(high: f32) -> (f32, f32) {
    let tip = high.max(0.0).atan2(80.0).clamp(0.10, 0.30);
    (tip, (high / tip.sin()).clamp(14.0, 140.0))
}

#[derive(ShaderType, Debug, Clone, Default)]
struct Blast {
    /// The middle of the nozzle, and how hard it blows, 0 to 1.
    mouth: Vec4,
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

    /// Both sides: standing in the jet, only the far one is there to draw it on.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(ShaderType, Debug, Clone, Default)]
struct Shine {
    /// The point of the cone, and how strong.
    lamp: Vec4,
    /// Which way, and how far.
    along: Vec4,
    /// The cosine of how wide; how high the ground is where it lands.
    size: Vec4,
    color: LinearRgba,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
struct ShineMaterial {
    #[uniform(0)]
    shine: Shine,
}

impl Material for ShineMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/lamp_beam.wesl".into()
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

    /// Its far side is what you see from within.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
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

/// Sits at the glass and tips up and down.
#[derive(Component)]
struct NoseLamp {
    light: Entity,
    beam: Entity,
    paint: Handle<ShineMaterial>,
    /// How high it is above what is under it.
    high: f32,
}

pub struct ShipLightsPlugin;

impl Plugin for ShipLightsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MaterialPlugin::<JetMaterial>::default(), MaterialPlugin::<ShineMaterial>::default()))
            .add_systems(Update, (fit, shine.run_if(resource_exists::<Now>).run_if(switched_on("ship_lamp"))).run_if(in_state(AppState::Playing)))
            // Where the pods have just been turned to, or the jets would trail behind.
            .add_systems(PostUpdate, (blow.run_if(switched_on("ship_jets")), hang.run_if(switched_on("ship_lamp"))).after(TransformSystems::Propagate).run_if(in_state(AppState::Playing)));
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
    mut beams: ResMut<Assets<ShineMaterial>>,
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
            commands.entity(nozzle).insert((Switch::new("ship_jets"), Jet { paint, wide, room: space, light }, place.with_scale(Vec3::ONE)));
        }

        let mut lamps = called("Ship_Lamp_");
        if lamps.is_empty() {
            lamps.push(commands.spawn((Transform::from_translation(NOSE), Visibility::default(), ChildOf(ship))).id());
        }
        let cone = meshes.add(beam_mesh(Vec3::NEG_Z, BEAM, GLASS, GLASS + BEAM * CONE.1.tan()));
        for lamp in lamps {
            let paint = beams.add(ShineMaterial::default());
            let pivot = commands.spawn((Transform::default(), Visibility::Hidden, ChildOf(lamp))).id();
            let light = commands
                .spawn((
                    SpotLight { color: WARM.into(), intensity: 0.0, range: REACH, inner_angle: CONE.0, outer_angle: CONE.1, shadow_maps_enabled: false, ..default() },
                    Transform::default(),
                    ChildOf(pivot),
                ))
                .id();
            let beam = commands.spawn((NotShadowCaster, Mesh3d(cone.clone()), MeshMaterial3d(paint.clone()), Transform::default(), Visibility::Inherited, ChildOf(pivot))).id();
            commands.entity(pivot).insert((Switch::new("ship_lamp"), NoseLamp { light, beam, paint, high: 0.0 }));
        }
    }
}

/// Her lamp burns when the others do, and looks for the ground.
fn shine(
    now: Res<Now>,
    time: Res<Time>,
    ships: Query<&Ship>,
    space: SpatialQuery,
    sea: Sea,
    player: Single<Entity, With<Player>>,
    mut lamps: Query<(&mut NoseLamp, &mut Transform, &mut Visibility)>,
    mut lights: Query<&mut SpotLight>,
    mut beams: Query<&mut Visibility, Without<NoseLamp>>,
) {
    let Some(craft) = ships.iter().next().map(Ship::craft) else { return };
    let lit = now.lamps[0];
    let from = craft.pos + Vec3::Y;
    let filter = SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT);
    for (mut lamp, mut at, mut seen) in &mut lamps {
        seen.set_if_neq(if lit > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        if lit <= 0.02 {
            continue;
        }
        let ground = space.cast_ray(from, Dir3::NEG_Y, 250.0, true, &filter).map(|h| from.y - h.distance);
        let floor = ground.into_iter().chain(sea.surface(from)).fold(from.y - 250.0, f32::max);
        // Slowly, as somebody turning it by hand; tree tops do not make it nod.
        let high = lamp.high + (from.y - floor - lamp.high) * (1.0 - (-1.5 * time.delta_secs()).exp());
        lamp.high = high;
        let (tip, far) = aim(high);
        at.rotation = Quat::from_rotation_x(-tip);
        if let Ok(mut light) = lights.get_mut(lamp.light) {
            let lands = LANDS.0.lerp(LANDS.1, ((high - 3.0) / 12.0).clamp(0.0, 1.0));
            light.intensity = 4.0 * std::f32::consts::PI * lands * far * far * lit;
        }
        if let Ok(mut beam) = beams.get_mut(lamp.beam) {
            beam.set_if_neq(if lit > 0.3 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// Tell the beam where the lamp has just been turned to.
fn hang(now: Option<Res<Now>>, lamps: Query<(&NoseLamp, &GlobalTransform)>, mut paints: ResMut<Assets<ShineMaterial>>) {
    let lit = now.map_or(0.0, |n| n.lamps[0]);
    if lit <= 0.3 {
        return;
    }
    for (lamp, at) in &lamps {
        let Some(mut paint) = paints.get_mut(&lamp.paint) else { continue };
        let along = at.forward().as_vec3();
        // The cone comes to a point a little behind the glass.
        let point = at.translation() - along * (GLASS / CONE.1.tan());
        paint.shine = Shine {
            lamp: point.extend(1.8 * (lit - 0.3) / 0.7),
            along: along.extend(BEAM),
            size: Vec4::new(CONE.1.cos(), at.translation().y - lamp.high - 1.0, 0.0, 0.0),
            color: HAZE,
        };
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
            paint.blast = Blast { mouth: from.extend(power), along: along.as_vec3().extend(long), size: Vec4::new(wide, floor, wide * ROOM, 0.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_finds_the_ground_ahead() {
        // Standing, it looks nearly level; higher up it lands ahead of her and in reach.
        assert_eq!(aim(1.5).0, 0.10);
        for high in [6.0, 12.0, 23.0, 30.0] {
            let (tip, far) = aim(high);
            assert!((far * tip.sin() - high).abs() < 0.01 && far * tip.cos() > 30.0, "{high}: {tip} {far}");
        }
        assert!((0..120).all(|h| aim(h as f32).1 < REACH * 0.6));
    }
}
