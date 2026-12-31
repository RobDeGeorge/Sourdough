//! Light in an area: moonlight, afterglow, lanterns, embers and the beacon.

use bevy::camera::visibility::RenderLayers;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, Cascades, GlobalAmbientLight, NotShadowCaster, SimulationLightSystems};
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;

use super::day::Now;
use super::air::{MAX_LAMPS, unsteady};
use super::hanging::OfLamp;
use super::beam::{BeamMaterial, beam_mesh};
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::{AppState, Ease};
use crate::switches::Switches;

/// WebGL2 allows one directional light and one shadow cascade. Asking for more
/// is not an error there: the extras silently disappear. So ask for less.
const FULL_LIGHTING: bool = false;

#[derive(Component)]
pub struct Flicker {
    base_intensity: f32,
    lamp: usize,
    amount: f32,
    home: Vec3,
    /// How far the brightest part of the flame wanders, and its shadows with it.
    dance: f32,
    pub casts: bool,
    /// painted.wesl does not know it, so it shines from afar too, and without a hand-over.
    alone: bool,
}

#[cfg(test)]
impl Flicker {
    pub fn for_tests() -> Self {
        Self { base_intensity: 1.0, lamp: 0, amount: 0.0, home: Vec3::ZERO, dance: 0.07, casts: true, alone: false }
    }
}

/// Those that say how bright the sun or moon is and where: whoever changes that for a moment comes after them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Heavens;

/// The sun, or by night the moon.
#[derive(Component)]
pub(super) struct Heaven;

/// The great lamp, and how bright it is when lit.
#[derive(Component)]
struct GreatLamp(f32);

/// How strong its beam is in the air when it burns.
const BEAM: f32 = 0.42;

#[derive(Component)]
struct GreatBeam;

#[derive(Component)]
struct LighthouseBeacon {
    speed: f32,
}

/// The browser can work out moving shadows for one lamp at a time. This says
/// whose turn it is; `hand_lamp.rs` and `flicker` settle it between them.
#[derive(Resource, Default)]
pub struct Turn {
    /// Somebody is near enough to the big fire to see its shadows move.
    pub by_the_fire: bool,
    /// The lantern in the hand has them.
    pub lantern: bool,
    /// The fire makes do with the shadows worked out for it in Blender.
    pub fire_waits: bool,
}

pub struct LightsPlugin;

impl Plugin for LightsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::Building),
            (setup_sky_light, setup_lanterns, setup_beacon),
        )
        .init_resource::<Turn>()
        .insert_resource(ShadowReach(std::env::var("MINDTIDE_SHADOWS").ok().and_then(|m| m.parse().ok()).unwrap_or_else(|| crate::graphics::asked().map_or(0.0, |g| g.shadows))))
        .add_systems(PostUpdate, shade_far_off)
        .add_systems(OnEnter(AppState::Playing), gather_round)
        .add_systems(Update, folk_by_the_fire.run_if(in_state(AppState::Playing).and_then(|on: Res<Switches>| on.on("fire_folk"))))
        .add_systems(Update, (flicker.in_set(Flickers), turn_beacon, ease_moon, wheel_heaven.in_set(Heavens), turn_heaven.in_set(Heavens).run_if(resource_exists::<Now>)))
        .add_systems(
            PostUpdate,
            steady_shadows
                .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                .before(SimulationLightSystems::UpdateLightFrusta),
        );
    }
}

/// A fire burning lower than this, 1 being by night, throws no moving shadows.
const EMBERS: f32 = 0.12;

fn setup_sky_light(mut commands: Commands, area: Res<CurrentArea>) {
    commands.insert_resource(GlobalAmbientLight { brightness: 0.0, ..default() });

    let moonlight = super::moons::at(0.0).0.way;
    let shadows = if FULL_LIGHTING {
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 0.4,
            maximum_distance: 95.0,
            first_cascade_far_bound: 14.0,
            ..default()
        }
        .build()
    } else {
        // One cascade has to cover everything: keep it near, where it shows.
        moon_shadows(MOON_SHADOWS[0], 0.0)
    };
    let [r, g, b] = area.def.look.moonlight;
    commands.spawn((
        InArea,
        Heaven,
        Name::new("Moonlight"),
        DirectionalLight {
            color: Color::linear_rgb(r, g, b),
            illuminance: area.def.look.moon_lux,
            shadow_maps_enabled: true,
            ..default()
        },
        RenderLayers::layer(0).union(&SHADOW_ONLY),
        shadows,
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

/// Lamps that stay put are lit by `lamp_light` in painted.wesl, walls and all.
/// These are the others: the fire, whose shadows move, and lanterns to carry.
fn setup_lanterns(mut commands: Commands, area: Res<CurrentArea>) {
    for (idx, lamp) in area.layout.lights.iter().enumerate() {
        let origin = Vec3::from(lamp.pos);
        // A camp fire further down the list than painted.wesl reads is wholly the engine's.
        let alone = lamp.is_fire() && idx + area.layout.beacons.len() >= MAX_LAMPS;
        let fire = alone || area.layout.first_fire() == Some(idx);
        if lamp.fixed && !fire {
            continue;
        }
        let intensity = lamp.lumens();
        let [r, g, b] = lamp.tint().to_array();
        commands.spawn((
            InArea,
            OfLamp(origin),
            Name::new(lamp.name.clone()),
            PointLight {
                color: Color::linear_rgb(r, g, b),
                intensity,
                range: lamp.range(),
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
                casts: fire,
                alone,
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
        let aim = Vec3::new(0.0, -9.0, -30.0);
        // The beam in the air runs level, far out over the sea; the pool of light
        // it drags across the land comes from the spot lamp below.
        let cone_mesh = meshes.add(beam_mesh(Vec3::new(0.0, -1.6, -30.0), 150.0, 0.55, 6.5));
        let cone_mat = beams.add(BeamMaterial::beam(LinearRgba::new(1.0, 0.80, 0.50, BEAM)));

        commands
            .spawn((
                InArea,
                Transform::from_translation(beacon_pos),
                Visibility::default(),
                LighthouseBeacon { speed: 0.22 },
            ))
            .with_children(|parent| {
                parent.spawn((
                    GreatLamp(1_800_000.0),
                    SpotLight {
                        color: Color::srgb(1.0, 0.84, 0.52),
                        intensity: 1_800_000.0,
                        range: 125.0,
                        outer_angle: 0.30,
                        inner_angle: 0.12,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, 0.0)
                        .looking_at(aim, Vec3::Y),
                ));

                parent.spawn((
                    GreatBeam,
                    super::layers::Layer::Lights,
                    NotShadowCaster,
                    Mesh3d(cone_mesh),
                    MeshMaterial3d(cone_mat),
                ));
            });
    }
}

/// When lamps get their brightness for this frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Flickers;

/// How far off the moon's shadows are drawn in the browser.
const MOON_SHADOWS: [f32; 2] = [45.0, 20.0];

/// How far off sun and moon still throw shadows, in metres: a second, coarser map takes over where the near one
/// ends. 0: by itself, `FAR_SHADOWS` on a fast machine and only the near one on others. May change at any moment;
/// 45 or less is the near one alone. `MINDTIDE_SHADOWS=240` for pictures.
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub struct ShadowReach(pub f32);

const FAR_SHADOWS: f32 = 240.0;

impl ShadowReach {
    fn metres(self, further: f32, ease: u8) -> f32 {
        match self.0 {
            _ if ease > 0 => 0.0,
            asked if asked > 0.0 => asked.min(600.0),
            _ if further > 1.2 => FAR_SHADOWS,
            _ => 0.0,
        }
    }

    /// As far as anything throws a shadow, for the menu.
    pub fn reaches(self, further: f32, ease: u8) -> f32 {
        self.metres(further, ease).max(MOON_SHADOWS[0])
    }
}

/// Throws a shadow only while the second map is drawn: it stands too far off for the near one.
#[derive(Component)]
#[require(NotShadowCaster)]
pub struct FarShade;

fn shade_far_off(mut commands: Commands, (ease, further, reach): (Res<Ease>, Res<super::soft::Further>, Res<ShadowReach>), new: Query<Entity, Added<FarShade>>, all: Query<Entity, With<FarShade>>, mut was: Local<bool>) {
    let on = reach.metres(further.0, ease.0) > MOON_SHADOWS[0];
    let mut tell = |e: Entity| {
        let mut tree = commands.entity(e);
        if on { tree.try_remove::<NotShadowCaster>() } else { tree.try_insert(NotShadowCaster) };
    };
    if std::mem::replace(&mut *was, on) != on {
        all.iter().for_each(&mut tell);
    } else if on {
        new.iter().for_each(&mut tell);
    }
}

fn moon_shadows(far: f32, to: f32) -> CascadeShadowConfig {
    let near = CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 0.1, maximum_distance: far, ..default() };
    if to <= far {
        return near.build();
    }
    CascadeShadowConfigBuilder { num_cascades: 2, first_cascade_far_bound: far, maximum_distance: to, ..near }.build()
}

fn turn_heaven(
    now: Res<Now>,
    mut heaven: Query<&mut DirectionalLight, With<Heaven>>,
    mut great: Query<(&mut SpotLight, &GreatLamp)>,
    mut beams: Query<(&mut Visibility, &MeshMaterial3d<BeamMaterial>), With<GreatBeam>>,
    mut mist: ResMut<Assets<BeamMaterial>>,
    fresh: Query<(), Added<Heaven>>,
) {
    if !now.is_changed() && fresh.is_empty() {
        return;
    }
    for mut light in &mut heaven {
        light.color = Color::linear_rgb(now.sky.light.x, now.sky.light.y, now.sky.light.z);
        light.illuminance = now.lux;
    }
    for (mut lamp, full) in &mut great {
        lamp.intensity = full.0 * now.lamps[0];
    }
    for (mut beam, paint) in &mut beams {
        beam.set_if_neq(if now.lamps[0] > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        let strength = BEAM * now.lamps[0];
        if mist.get(paint).is_some_and(|m| m.strength() != strength)
            && let Some(mut mist) = mist.get_mut(paint)
        {
            mist.set_strength(strength);
        }
    }
}

/// The sun and moons go round without a stop. In steps, however small, the edge
/// of every shadow would be seen to hop.
fn wheel_heaven(clock: Res<super::day::Clock>, mut heaven: Query<&mut Transform, With<Heaven>>) {
    let way = super::day::light_from(clock.day, clock.hour);
    // Never flat along the ground, where shadows would run for ever.
    let from = way.with_y(way.y.max(0.045)).normalize();
    for mut at in &mut heaven {
        at.set_if_neq(Transform::from_translation(from * 70.0).looking_at(Vec3::ZERO, Vec3::Y));
    }
}

/// How far ahead of the eye shadows lie stillest, in metres.
const STILLEST: f32 = 8.0;

/// A shadow map is a grid of squares some centimetres wide. Bevy pins it to the
/// middle of the world, so as the sun goes round, the grid sweeps over whatever
/// lies far from there and every edge flickers. Pin it to what is being looked at:
/// `slid` adds up how far the grid has to slide for that. Walking adds nothing, so
/// the shadows stay as steady under way as Bevy makes them.
fn steady_shadows(
    eye: Query<&GlobalTransform, With<PlayerCamera>>,
    mut heaven: Query<(&GlobalTransform, &mut Cascades), (With<Heaven>, Without<PlayerCamera>)>,
    mut before: Local<Option<Quat>>,
    mut slid: Local<Vec2>,
) {
    let (Ok(eye), Ok((light, mut cascades))) = (eye.single(), heaven.single_mut()) else { return };
    let turn = light.rotation();
    let still = eye.translation() + eye.forward() * STILLEST;
    if let Some(before) = before.replace(turn) {
        *slid += grid_slides(before, turn, still);
    }
    for cascade in cascades.cascades.values_mut().flatten() {
        let texel = cascade.texel_size;
        // Kept to a fraction that adds up exactly.
        let by = ((slid.rem_euclid(Vec2::splat(texel)) / texel * 64.0).floor() / 64.0 * texel).extend(0.0);
        cascade.world_from_cascade.w_axis += (turn * by).extend(0.0);
        cascade.clip_from_world.w_axis -= cascade.clip_from_cascade * by.extend(0.0);
    }
}

/// How far a place moves over the shadow grid when the light turns.
fn grid_slides(before: Quat, after: Quat, place: Vec3) -> Vec2 {
    (after.inverse() * place - before.inverse() * place).truncate()
}

/// Without shadows the sun would shine through the roof, so in a house they stay.
fn ease_moon(
    mut commands: Commands,
    (ease, further, reach): (Res<Ease>, Res<super::soft::Further>, Res<ShadowReach>),
    area: Option<Res<CurrentArea>>,
    eye: Query<&Transform, With<PlayerCamera>>,
    mut was_in: Local<bool>,
    mut moons: Query<(Entity, Ref<DirectionalLight>)>,
) {
    let inside = area.zip(eye.single().ok()).is_some_and(|(area, e)| area.room_at(e.translation).is_some());
    let moved = std::mem::replace(&mut *was_in, inside) != inside && ease.0 >= 3;
    for (moon, light) in &mut moons {
        if FULL_LIGHTING || !(ease.is_changed() || further.is_changed() || reach.is_changed() || moved || light.is_added()) {
            continue;
        }
        let shaded = ease.0 < 3 || inside;
        commands
            .entity(moon)
            .entry::<DirectionalLight>()
            .and_modify(move |mut l| l.shadow_maps_enabled = shaded);
        commands.entity(moon).insert(moon_shadows(MOON_SHADOWS[(ease.0 >= 2) as usize], reach.metres(further.0, ease.0)));
    }
}

/// Drawing a fire's shadows means drawing the world around it six more times,
/// so only do it for somebody near enough to see them. `lamp_light` in
/// painted.wesl knows this number too.
const SHADOWS_WITHIN: f32 = 13.0;

fn flicker(
    time: Res<Time>,
    blaze: Res<super::Blaze>,
    ease: Res<Ease>,
    now: Option<Res<Now>>,
    switches: Option<Res<Switches>>,
    mut turn: ResMut<Turn>,
    eye: Query<&Transform, (With<PlayerCamera>, Without<Flicker>)>,
    mut lights: Query<(&mut PointLight, &mut Transform, &Flicker)>,
) {
    let eye = eye.single().map_or(Vec3::ZERO, |e| e.translation);
    let t = time.elapsed_secs_wrapped();
    let still = switches.as_ref().is_some_and(|switches| switches.on("fire_view") && switches.on("still_fire"));
    let spares = switches.is_none_or(|switches| switches.on("pale_fire"));
    turn.by_the_fire = false;
    for (mut light, mut at, f) in &mut lights {
        light.intensity = f.base_intensity * unsteady(f.lamp, f.amount, t) * if f.dance > 0.0 { 1.0 + blaze.0 * 0.9 } else { 1.0 };
        if !f.casts {
            continue;
        }
        light.intensity *= now.as_ref().map_or(1.0, |n| if f.alone { n.camp_fire() } else { n.lamps[f.lamp] });
        let near = eye.distance(f.home) < SHADOWS_WITHIN;
        turn.by_the_fire |= near;
        // A slow computer has the ready-made shadows too, but they cannot
        // flare up with the fire when somebody feeds it.
        turn.fire_waits = turn.lantern || (ease.0 > 0 && blaze.0 < 0.05);
        if !f.alone && (!near || turn.fire_waits) {
            // Now painted.wesl lights it, from what was worked out before.
            light.intensity = 0.0;
        }
        // By day it is embers in the sun: nobody sees what shadow they throw, and drawing it was a sixth of a picture's work.
        let pale = spares && blaze.0 < 0.05 && now.as_ref().is_some_and(|n| if f.alone { n.camp_fire() } else { n.lamps[f.lamp] } < EMBERS);
        let shaded = near && ease.0 == 0 && !turn.fire_waits && !pale;
        if light.shadow_maps_enabled != shaded {
            light.shadow_maps_enabled = shaded;
        }
        if f.dance > 0.0 {
            let sway = Vec3::new(
                (t * 5.3).sin() + (t * 11.9).sin() * 0.6,
                (t * 7.1).sin() * 0.9 + (t * 15.7).sin() * 0.5,
                (t * 6.1 + 2.0).sin() + (t * 13.3).sin() * 0.6,
            );
            // Sides that are drawn in turn must all be drawn from one place: fire_view.rs.
            at.translation = f.home + if still && shaded { Vec3::ZERO } else { sway * f.dance * 0.6 };
        }
    }
}

/// The layer of things that throw shadows from a lantern in the hand.
pub const LAMPLIT: usize = 2;

/// What a fire's shadows are made of: things this near it, on a layer of their
/// own. The land itself is left out: it is large, and hides nothing from a fire.
pub const FIRELIT: RenderLayers = RenderLayers::layer(1);
/// What only the moonlight sees: it throws a shadow and is never drawn.
pub const SHADOW_ONLY: RenderLayers = RenderLayers::layer(9);
/// One's own body as one's own eye has it: no head, no collar. It throws no shadow.
pub const OWN_EYE: usize = 10;
/// One's own body whole, as whoever looks from elsewhere sees it: through a portal. The moon sees it too, for its shadow.
pub const OTHERS: usize = 11;
const ROUND_THE_FIRE: f32 = 9.0;

fn gather_round(
    mut commands: Commands,
    fires: Query<(Entity, &Flicker)>,
    things: Query<(Entity, &GlobalTransform, &Aabb, Option<&RenderLayers>), (With<Mesh3d>, Without<NotShadowCaster>)>,
    camera: Query<Entity, With<PlayerCamera>>,
) {
    let fires: Vec<_> = fires.iter().filter(|(_, f)| f.casts).collect();
    if fires.is_empty() {
        return;
    }
    for (fire, _) in &fires {
        commands.entity(*fire).insert(FIRELIT);
    }
    for eye in &camera {
        commands.entity(eye).insert(FIRELIT.with(0).with(LAMPLIT));
    }
    for (thing, at, bounds, layers) in &things {
        // Or a copy made for its shadow alone would be drawn as well.
        if layers.is_some_and(|l| l.intersects(&SHADOW_ONLY)) {
            continue;
        }
        let middle = at.transform_point(bounds.center.into());
        let size = at.radius_vec3a(bounds.half_extents);
        if size < 8.0 && fires.iter().any(|(_, f)| middle.distance(f.home) - size < ROUND_THE_FIRE) {
            commands.entity(thing).insert(FIRELIT.with(0));
        }
    }
}

/// Whoever has a body throws a shadow by the fire: animals as they come, and oneself, whose whole body no eye of one's own sees.
fn folk_by_the_fire(
    mut commands: Commands,
    mut fires: Query<(&Flicker, &mut RenderLayers), With<PointLight>>,
    folk: Query<Entity, (With<SkinnedMesh>, With<Mesh3d>, Without<NotShadowCaster>, Without<RenderLayers>)>,
) {
    for (_, mut layers) in fires.iter_mut().filter(|(f, l)| f.casts && !l.intersects(&RenderLayers::layer(OTHERS))) {
        *layers = layers.clone().with(OTHERS);
    }
    for body in &folk {
        commands.entity(body).insert(FIRELIT.with(0));
    }
}

fn turn_beacon(time: Res<Time>, mut beacons: Query<(&mut Transform, &LighthouseBeacon)>) {
    for (mut transform, beacon) in &mut beacons {
        transform.rotate_y(beacon.speed * time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_lies_still_where_you_look() {
        let sun = |hour| Transform::from_translation(super::super::day::light_from(0, hour)).looking_at(Vec3::ZERO, Vec3::Y).rotation;
        let here = Vec3::new(16.0, 8.0, 5.0);
        // A minute of play, in steps of a frame.
        let mut slid = Vec2::ZERO;
        let hours: Vec<f32> = (0..3600).map(|i| 14.0 + i as f32 / 3600.0 * 0.5).collect();
        for pair in hours.windows(2) {
            slid += grid_slides(sun(pair[0]), sun(pair[1]), here);
        }
        let on_grid = |hour: f32, place: Vec3, slid: Vec2| (sun(hour).inverse() * place).truncate() - slid;
        let (first, last) = (hours[0], hours[3599]);
        assert!(on_grid(first, here, Vec2::ZERO).distance(on_grid(last, here, slid)) < 0.01);
        // Bevy alone lets it sweep a metre and more.
        assert!(on_grid(first, here, Vec2::ZERO).distance(on_grid(last, here, Vec2::ZERO)) > 1.0);
    }
}
