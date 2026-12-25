//! Lanterns to carry. A loose object whose name starts with `Prop_lantern`,
//! with a light tagged beside its wick in Blender, takes that light and its
//! flame with it. The sea puts it out; any other flame lights it again.

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::RenderLayers;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::air::Air;
use super::hanging::OfLamp;
use super::merge::Together;
use super::hearing::heard;
use super::lights::LAMPLIT;
use super::loose::Loose;
use super::painted::Painted;
use super::sky::SkyMaterial;
use super::water::{OceanMaterial, Sea};
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::{AppState, Ease};

/// How near a lit wick has to come to another flame to catch.
const CATCHES: f32 = 0.9;
/// The air is told where the lamp is whenever it has moved this far.
const TOLD_EVERY: f32 = 0.04;

#[derive(Component)]
pub struct HandLamp {
    /// Its flame, seen from its origin.
    wick: Vec3,
    /// Its place in the shared list of lamps, and its strength there.
    lamp: usize,
    strength: f32,
    pub lit: bool,
    told: (Vec3, bool),
    glass: Option<Handle<Painted>>,
    glow: LinearRgba,
}

/// This light or flame goes where that lamp goes.
#[derive(Component)]
struct RidesOn(Entity);

pub struct HandLampPlugin;

impl Plugin for HandLampPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Playing), take_up)
            .add_systems(Update, (soak_and_catch, follow, cast, tell_the_air).chain().run_if(in_state(AppState::Playing)));
    }
}

fn take_up(
    mut commands: Commands,
    area: Res<CurrentArea>,
    things: Query<(Entity, &Name, &Transform), With<Loose>>,
    lights: Query<(Entity, &OfLamp)>,
    children: Query<&Children>,
    parts: Query<(&MeshMaterial3d<Painted>, &GltfMaterialName)>,
    mut painted: ResMut<Assets<Painted>>,
) {
    for (thing, _, at) in things.iter().filter(|(_, n, _)| n.starts_with("Prop_lantern")) {
        let Some((i, light)) = area
            .layout
            .lights
            .iter()
            .enumerate()
            .find(|(_, l)| Vec3::from(l.pos).distance(at.translation) < 0.7)
        else {
            warn!("a hand lantern has no light beside it");
            continue;
        };
        let place = Vec3::from(light.pos);
        for (e, _) in lights.iter().filter(|(_, of)| of.0.distance(place) < 0.01) {
            commands.entity(e).insert((RidesOn(thing), RenderLayers::layer(LAMPLIT))).remove::<OfLamp>();
        }
        // Glass of its own, so it can go dark without the others.
        let mut glass = None;
        let mut glow = LinearRgba::BLACK;
        for part in children.iter_descendants(thing) {
            if let Ok((look, name)) = parts.get(part)
                && name.0 == "Lantern_Glass"
                && let Some(mut own) = painted.get(&look.0).cloned()
            {
                own.extension.keep_lit();
                glow = own.base.emissive;
                let own = painted.add(own);
                commands.entity(part).insert(MeshMaterial3d(own.clone()));
                glass = Some(own);
            }
        }
        let wick = at.compute_affine().inverse().transform_point3(place);
        commands.entity(thing).insert((
            HandLamp {
                wick,
                lamp: area.layout.beacons.len() + i,
                // A strong light on the ground, but no more haze than its fellows.
                strength: light.watts / 300.0,
                lit: true,
                told: (Vec3::ZERO, true),
                glass,
                glow,
            },
            // Oil in the tank: it stands up, and floats upright.
            CenterOfMass(wick.with_x(0.0).with_z(0.0) * 1.25),
        ));
    }
}

fn soak_and_catch(
    sea: Sea,
    ear: Single<&Transform, With<PlayerCamera>>,
    area: Res<CurrentArea>,
    others: Query<&Transform, With<OfLamp>>,
    mut lamps: Query<(&mut HandLamp, &Transform)>,
    mut painted: ResMut<Assets<Painted>>,
    mut ui: MessageWriter<ToUi>,
) {
    for (mut lamp, at) in &mut lamps {
        let wick = at.transform_point(lamp.wick);
        let lit = if lamp.lit {
            !sea.surface(wick).is_some_and(|top| top > wick.y)
        } else {
            let fires = area.layout.lights.iter().filter(|l| l.embers > 0).map(|l| (Vec3::from(l.pos), 0.5));
            others
                .iter()
                .map(|o| (o.translation, 0.0))
                .chain(fires)
                .any(|(flame, size)| flame.distance(wick) < CATCHES + size)
        };
        if lit == lamp.lit {
            continue;
        }
        lamp.lit = lit;
        if let Some(mut glass) = lamp.glass.as_ref().and_then(|g| painted.get_mut(g)) {
            glass.base.emissive = if lit { lamp.glow } else { LinearRgba::BLACK };
        }
        let (gain, pan) = heard(&ear, wick, 6.0);
        ui.write(ToUi::Sound { what: if lit { "catch" } else { "hiss" }, gain, pan });
    }
}

fn follow(
    lamps: Query<(&HandLamp, &Transform), Without<RidesOn>>,
    mut riders: Query<(&RidesOn, &mut Transform, &mut Visibility)>,
) {
    for (on, mut at, mut seen) in &mut riders {
        let Ok((lamp, thing)) = lamps.get(on.0) else { continue };
        at.translation = thing.transform_point(lamp.wick);
        seen.set_if_neq(if lamp.lit { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The browser can shade one lamp at a time. The big fire comes first; away
/// from it, the lantern throws the shadows of whatever stands round it.
const SHADOWS_WITHIN: f32 = 3.5;
const ROUND_THE_LAMP: f32 = 3.5;

fn cast(
    mut commands: Commands,
    time: Res<Time>,
    ease: Res<Ease>,
    eye: Single<&Transform, With<PlayerCamera>>,
    lamps: Query<(&HandLamp, &Transform)>,
    mut lights: Query<(&mut PointLight, Option<&RidesOn>)>,
    things: Query<(Entity, &GlobalTransform, &Aabb, Option<&RenderLayers>, Has<Together>), (With<Mesh3d>, Without<NotShadowCaster>)>,
    parents: Query<&ChildOf>,
    mut wait: Local<f32>,
) {
    let mut taken = ease.0 > 0 || lights.iter().any(|(l, on)| on.is_none() && l.shadow_maps_enabled);
    let mut casting = None;
    for (mut light, on) in &mut lights {
        let Some((on, (lamp, at))) = on.and_then(|on| Some((on.0, lamps.get(on.0).ok()?))) else { continue };
        let wick = at.transform_point(lamp.wick);
        let casts = lamp.lit && !taken && wick.distance(eye.translation) < SHADOWS_WITHIN;
        taken |= casts;
        if casts {
            casting = Some((on, wick));
        }
        if light.shadow_maps_enabled != casts {
            light.shadow_maps_enabled = casts;
            *wait = 0.0;
        }
    }
    *wait -= time.delta_secs();
    let Some((own, wick)) = casting else { return };
    if *wait > 0.0 {
        return;
    }
    *wait = 0.3;
    for (thing, at, bounds, layers, together) in &things {
        let size = at.radius_vec3a(bounds.half_extents);
        let near = (size < 8.0 || together)
            && at.transform_point(bounds.center.into()).distance(wick) - size < ROUND_THE_LAMP
            // Not its own frame: that would put its own light out.
            && !parents.iter_ancestors(thing).any(|p| p == own);
        let had = layers.is_some_and(|l| l.intersects(&RenderLayers::layer(LAMPLIT)));
        if near != had {
            let now = layers.cloned().unwrap_or_default();
            commands.entity(thing).insert(if near { now.with(LAMPLIT) } else { now.without(LAMPLIT) });
        }
    }
}

/// Haze and water glow round lamps, so they need to know where this one is.
fn tell_the_air(
    mut lamps: Query<(&mut HandLamp, &Transform)>,
    mut painted: ResMut<Assets<Painted>>,
    mut seas: ResMut<Assets<OceanMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
) {
    for (mut lamp, at) in &mut lamps {
        let now = at.transform_point(lamp.wick);
        if now.distance(lamp.told.0) < TOLD_EVERY && lamp.told.1 == lamp.lit {
            continue;
        }
        lamp.told = (now, lamp.lit);
        let entry = now.extend(if lamp.lit { lamp.strength } else { 0.0 });
        let set = |air: &mut Air| {
            if let Some(l) = air.lamps.get_mut(lamp.lamp) {
                *l = entry;
            }
        };
        painted.iter_mut().for_each(|(_, m)| set(&mut m.extension.air));
        seas.iter_mut().for_each(|(_, m)| set(&mut m.air));
        skies.iter_mut().for_each(|(_, m)| set(&mut m.air));
    }
}
