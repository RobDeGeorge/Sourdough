//! Lanterns to carry. A loose object whose name starts with `Prop_lantern`,
//! with a light tagged beside its wick in Blender, takes that light and its
//! flame with it. The sea puts it out; any other flame lights it again.
//!
//! Its shadows come one of two ways. In the hand they are worked out afresh
//! every frame, which the browser can do for one lamp at a time. Left standing,
//! it feels its way round with rays, a few each frame, and fills in its square
//! of the map that `lamp_light` in painted.wesl reads, like the fixed lamps.

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::RenderLayers;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::air::Air;
use super::boat::Boat;
use super::hanging::OfLamp;
use super::merge::Together;
use super::hearing::heard;
use super::lights::{Flickers, LAMPLIT, SHADOW_ONLY, Turn};
use super::loose::{Hands, Loose};
use super::painted::{Painted, SharedAir};
use super::sky::SkyMaterial;
use super::water::{OceanMaterial, Sea};
use crate::area::{CurrentArea, LAMP_SIDE, LAMPS_WIDE};
use crate::messages::ToUi;
use crate::player::{Player, PlayerCamera};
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
    /// Somebody wants it lit, or out.
    pub asked: Option<bool>,
    /// Put out by hand beside a flame, it does not catch again until it has been away from there.
    kept_out: bool,
    /// What painted.wesl should light things with when its map is used.
    gives: Vec4,
    from: From,
    feeling: Feeling,
    told: (Vec3, bool, bool),
    glass: Option<Handle<Painted>>,
    glow: LinearRgba,
}

impl HandLamp {
    pub fn flame(&self, at: &Transform) -> Vec3 {
        at.transform_point(self.wick)
    }
}

/// Where its shadows come from.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum From {
    /// Nowhere, so it shines through things. Only while nothing better is ready.
    #[default]
    Nowhere,
    /// Drawn every frame.
    Live,
    /// Its own square of the lamp map.
    Map,
}

/// How far it has got feeling its way round.
#[derive(Default)]
struct Feeling {
    /// Two bytes for each direction, high one first, as in `Layout::reach`.
    found: Vec<u8>,
    began: Vec3,
    wait: f32,
    /// Where it stood for the map now in use.
    knows: Option<Vec3>,
}

/// This light or flame goes where that lamp goes.
#[derive(Component)]
struct RidesOn(Entity);

pub struct HandLampPlugin;

impl Plugin for HandLampPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Playing), take_up)
            .add_systems(
                Update,
                (
                    (soak_and_catch, feel_around, cast, follow).chain().before(Flickers),
                    // On coming to an area its air is laid down afresh, and what somebody carries comes on top.
                    tell_the_air.after(Flickers).after(super::day::paint_the_air),
                )
                    .run_if(in_state(AppState::Playing)),
            );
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
                asked: None,
                kept_out: false,
                gives: Air::gives(light),
                from: From::Nowhere,
                feeling: Feeling::default(),
                told: (Vec3::ZERO, true, false),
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
    boats: Query<(&Boat, &Transform)>,
    mut lamps: Query<(&mut HandLamp, &Transform)>,
    mut painted: ResMut<Assets<Painted>>,
    mut ui: MessageWriter<ToUi>,
) {
    for (mut lamp, at) in &mut lamps {
        let wick = at.transform_point(lamp.wick);
        let dry = !sea.surface(wick).is_some_and(|top| top > wick.y) || boats.iter().any(|(boat, at)| boat.holds(at, wick));
        let asked = if lamp.asked.is_some() { lamp.asked.take() } else { None };
        // Whoever turns the wheel hears it, also when the wick is wet.
        if let Some(want) = asked {
            ui.write(ToUi::Switched { what: "lantern_wheel", on: want });
        }
        let lit = if let Some(want) = asked {
            lamp.kept_out = !want;
            want && dry
        } else if lamp.lit {
            dry
        } else {
            let fires = area.layout.lights.iter().filter(|l| l.embers > 0).map(|l| (Vec3::from(l.pos), 0.5));
            let beside = others
                .iter()
                // A flame that is out has no size.
                .filter(|o| o.scale.x > 0.01)
                .map(|o| (o.translation, 0.0))
                .chain(fires)
                .any(|(flame, size)| flame.distance(wick) < CATCHES + size);
            if lamp.kept_out && !beside {
                lamp.kept_out = false;
            }
            beside && !lamp.kept_out
        };
        if lit == lamp.lit {
            continue;
        }
        lamp.lit = lit;
        if let Some(mut glass) = lamp.glass.as_ref().and_then(|g| painted.get_mut(g)) {
            glass.base.emissive = if lit { lamp.glow } else { LinearRgba::BLACK };
        }
        let (gain, way) = heard(&ear, wick, 6.0);
        ui.write(ToUi::Sound { what: if lit { "catch" } else { "hiss" }, gain, way });
    }
}

fn follow(
    lamps: Query<(&HandLamp, &Transform), Without<RidesOn>>,
    mut riders: Query<(&RidesOn, &mut Transform, &mut Visibility, Has<PointLight>)>,
) {
    for (on, mut at, mut seen, light) in &mut riders {
        let Ok((lamp, thing)) = lamps.get(on.0) else { continue };
        at.translation = thing.transform_point(lamp.wick);
        // Lit from its map, it needs no light of the engine's.
        let shines = lamp.lit && !(light && lamp.from == From::Map);
        seen.set_if_neq(if shines { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Directions tried in a frame: a whole look round takes 48 frames.
const FEELS: usize = 192;
/// Metres that a full 16 bits of the map stand for: `FARTHEST` in reach.py.
const FARTHEST: f32 = 40.0;
/// Seconds between looks round while it stands still, in case things moved.
const LOOKS_EVERY: f32 = 8.0;
/// It still knows its surroundings this far from where it last looked.
const SAME_PLACE: f32 = 0.05;
/// Beyond this from the eye nobody can tell.
const WORTH_IT: f32 = 60.0;

/// Which way direction `k` of a lamp's square goes: `directions` in reach.py.
fn direction(k: usize) -> Vec3 {
    let side = LAMP_SIDE as f32;
    let a = ((k % LAMP_SIDE) as f32 + 0.5) / side * 2.0 - 1.0;
    let b = ((k / LAMP_SIDE) as f32 + 0.5) / side * 2.0 - 1.0;
    let down = 1.0 - a.abs() - b.abs();
    let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
    let (x, z) = if down < 0.0 { ((1.0 - b.abs()) * sign(a), (1.0 - a.abs()) * sign(b)) } else { (a, b) };
    Vec3::new(x, -down, z).normalize()
}

fn feel_around(
    time: Res<Time>,
    hands: Res<Hands>,
    area: Res<CurrentArea>,
    eye: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    parts: Query<&Children>,
    player: Query<Entity, With<Player>>,
    mut images: ResMut<Assets<Image>>,
    mut lamps: Query<(Entity, &mut HandLamp, &Transform)>,
) {
    for (thing, mut lamp, at) in &mut lamps {
        let wick = at.transform_point(lamp.wick);
        let lamp = &mut *lamp;
        let (slot, range) = (lamp.lamp, lamp.gives.w);
        let me = &mut lamp.feeling;
        // Always on the move in the hand, where it has live shadows anyway.
        if !lamp.lit || hands.0 == Some(thing) || wick.distance(eye.translation) > WORTH_IT {
            me.found.clear();
            me.knows = me.knows.filter(|k| k.distance(wick) < SAME_PLACE);
            continue;
        }
        let moved = me.knows.is_none_or(|k| k.distance(wick) > SAME_PLACE * 0.4);
        me.wait -= time.delta_secs();
        if me.found.is_empty() {
            if me.wait > 0.0 && !moved {
                continue;
            }
            me.began = wick;
        }
        // Not its own frame, nor the one who carries it: they have no shadow.
        let own = std::iter::once(thing).chain(parts.iter_descendants(thing)).chain(&player);
        let filter = SpatialQueryFilter::from_excluded_entities(own);
        let first = me.found.len() / 2;
        for k in first..(first + FEELS).min(LAMP_SIDE * LAMP_SIDE) {
            let far = Dir3::new(direction(k))
                .ok()
                .and_then(|way| space.cast_ray(wick, way, range, false, &filter))
                .map_or(u16::MAX, |hit| (hit.distance / FARTHEST * 65535.0) as u16);
            me.found.extend(far.to_be_bytes());
        }
        if me.found.len() < LAMP_SIDE * LAMP_SIDE * 2 {
            continue;
        }
        let found = std::mem::take(&mut me.found);
        me.wait = LOOKS_EVERY;
        // Seen on the move it is a jumble of places, so look again.
        if me.began.distance(wick) > SAME_PLACE {
            continue;
        }
        me.knows = Some(wick);
        let (across, down) = (slot % LAMPS_WIDE * LAMP_SIDE, slot / LAMPS_WIDE * LAMP_SIDE);
        let line = |y: usize| {
            let start = ((down + y) * LAMP_SIDE * LAMPS_WIDE + across) * 2;
            start..start + LAMP_SIDE * 2
        };
        let rows = || found.chunks_exact(LAMP_SIDE * 2).enumerate();
        let same = images
            .get(&area.lamp_map)
            .and_then(|map| map.data.as_ref())
            .is_some_and(|dots| rows().all(|(y, row)| dots.get(line(y)) == Some(row)));
        if !same
            && let Some(mut map) = images.get_mut(&area.lamp_map)
            && let Some(dots) = map.data.as_mut()
        {
            for (y, row) in rows() {
                if let Some(place) = dots.get_mut(line(y)) {
                    place.copy_from_slice(row);
                }
            }
        }
    }
}

/// How near the eye a lantern is to have live shadows, and how near while it
/// has not yet felt its way round where it was put.
const SHADOWS_WITHIN: f32 = 3.5;
const SHADOWS_MEANWHILE: f32 = 9.0;
const ROUND_THE_LAMP: f32 = 3.5;

fn cast(
    mut commands: Commands,
    time: Res<Time>,
    ease: Res<Ease>,
    hands: Res<Hands>,
    mut turn: ResMut<Turn>,
    eye: Single<&Transform, With<PlayerCamera>>,
    mut lamps: Query<(Entity, &mut HandLamp, &Transform)>,
    mut lights: Query<(&mut PointLight, &RidesOn)>,
    things: Query<(Entity, &GlobalTransform, &Aabb, Option<&RenderLayers>, Has<Together>), (With<Mesh3d>, Without<NotShadowCaster>)>,
    parents: Query<&ChildOf>,
    mut wait: Local<f32>,
) {
    let mut casting = None;
    for (thing, mut lamp, at) in &mut lamps {
        let wick = at.transform_point(lamp.wick);
        let held = hands.0 == Some(thing);
        let away = wick.distance(eye.translation);
        let ready = !held && lamp.feeling.knows.is_some_and(|k| k.distance(wick) < SAME_PLACE);
        // The fire has live shadows first, unless the lantern is in the hand
        // or has just left it: the fire looks nearly as good without them.
        let live = away < SHADOWS_WITHIN && (held || !turn.by_the_fire) || away < SHADOWS_MEANWHILE && !ready;
        let from = if lamp.lit && live && ease.0 == 0 && casting.is_none() {
            casting = Some((thing, wick));
            From::Live
        } else if ready {
            From::Map
        } else {
            From::Nowhere
        };
        if lamp.from != from {
            lamp.from = from;
        }
    }
    let lantern = casting.is_some();
    if turn.lantern != lantern {
        turn.lantern = lantern;
    }
    for (mut light, on) in &mut lights {
        let casts = casting.is_some_and(|(c, _)| c == on.0);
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
        // A copy made for its shadow alone must not be seen.
        if layers.is_some_and(|l| l.intersects(&SHADOW_ONLY)) {
            continue;
        }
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

/// Haze and water glow round lamps, so they need to know where this one is, and
/// every surface who has the live shadows.
fn tell_the_air(
    turn: Res<Turn>,
    area: Res<CurrentArea>,
    mut waits: Local<Option<bool>>,
    mut lamps: Query<(&mut HandLamp, &Transform)>,
    mut shared: ResMut<SharedAir>,
    mut seas: ResMut<Assets<OceanMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut glow: Option<ResMut<super::glow::Glow>>,
) {
    let mut news = Vec::new();
    for (mut lamp, at) in &mut lamps {
        let now = at.transform_point(lamp.wick);
        let mapped = lamp.lit && lamp.from == From::Map;
        if now.distance(lamp.told.0) < TOLD_EVERY && (lamp.told.1, lamp.told.2) == (lamp.lit, mapped) {
            continue;
        }
        lamp.told = (now, lamp.lit, mapped);
        let entry = now.extend(if lamp.lit { lamp.strength } else { 0.0 });
        news.push((lamp.lamp, entry, if mapped { lamp.gives } else { Vec4::ZERO }));
    }
    // Another area has other surfaces, and they have not heard.
    let fresh = *waits != Some(turn.fire_waits) || area.is_changed();
    if news.is_empty() && !fresh {
        return;
    }
    *waits = Some(turn.fire_waits);
    let set = |air: &mut Air| {
        air.moon.w = turn.fire_waits as u32 as f32;
        for (i, place, gives) in &news {
            air.set_down(*i, *place, *gives);
        }
    };
    if let Some(air) = &mut shared.0 {
        set(air);
    }
    seas.iter_mut().for_each(|(_, m)| set(&mut m.air));
    skies.iter_mut().for_each(|(_, m)| set(&mut m.air));
    if let Some(glow) = &mut glow {
        set(&mut glow.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `reaches` in painted.wesl must find the direction where it was put.
    #[test]
    fn directions_fold_as_the_shader_folds_them() {
        for k in 0..LAMP_SIDE * LAMP_SIDE {
            let way = direction(k);
            let w = way / (way.x.abs() + way.y.abs() + way.z.abs());
            let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
            let (x, z) =
                if w.y > 0.0 { ((1.0 - w.z.abs()) * sign(w.x), (1.0 - w.x.abs()) * sign(w.z)) } else { (w.x, w.z) };
            let place = |v: f32| (v * 0.5 + 0.5) * LAMP_SIDE as f32 - 0.5;
            assert!((place(x) - (k % LAMP_SIDE) as f32).abs() < 0.01, "{k}");
            assert!((place(z) - (k / LAMP_SIDE) as f32).abs() < 0.01, "{k}");
        }
    }
}
