//! What there is to hear: how near the surf and the fire are, what is
//! underfoot, and what just hit what. The page makes the sounds: web/sound.js.

use avian3d::prelude::*;
use bevy::ecs::relationship::Relationship;
use bevy::mesh::VertexAttributeValues;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::water::Sea;
use super::Splash;
use super::body::{Touch, Trod};
use super::real_space::{self, Lasting, Sounded};
use super::brook::Voice;
use super::camp::{FIRE, PAN_STEAMS};
use super::day::Now;
use super::geometry::AreaRoot;
use super::wind::wind_at;
use crate::area::CurrentArea;
use crate::messages::{Part, ToUi};
use crate::player::motion::{BOUGH, LOOSE, Motion};
use crate::player::moves::Moves;
use crate::player::swim::Swim;
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// Metres to a square of the map of the ground.
const SQUARE: f32 = 0.8;
const STRIDE: f32 = 0.78;
/// Reports of the air a second.
const AIR_RATE: f32 = 20.0;

/// What the ground is made of, coarsely, and where the tide line runs.
#[derive(Resource, Default)]
pub(super) struct GroundMap {
    amounts: HashMap<IVec2, Vec4>,
    /// Where the sea can meet the land, from the lowest tide to the highest.
    shore: Vec<Vec3>,
}

impl GroundMap {
    /// Sand, turf, rock and the rest, near there.
    pub fn at(&self, p: Vec3) -> Option<Vec4> {
        self.amounts.get(&(p.xz() / SQUARE).round().as_ivec2()).copied()
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HearingSystems;

pub struct HearingPlugin;

impl Plugin for HearingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GroundMap>().add_observer(survey).add_systems(
            Update,
            (air, hums, footsteps, splashes, knocks, super::rubs::rubs.run_if(super::rubs::near)).in_set(HearingSystems).in_set(crate::state::Playing),
        )
        .add_systems(Update, dives.after(crate::player::CameraSystems).in_set(crate::state::Playing))
        .add_systems(Update, heart.in_set(crate::state::Playing))
        .add_systems(OnExit(AppState::Playing), |mut ui: MessageWriter<ToUi>| _ = ui.write(UP));
    }
}

/// With less life than this one hears one's heart.
const FAINT: f32 = 0.3;

/// Seconds to the next beat, and how loud this one is: the less is left, the quicker and the louder. Nothing for the well and the fallen.
fn beats(left: f32) -> Option<(f32, f32)> {
    let low = 1.0 - left / FAINT;
    (left > 0.0 && low > 0.0).then_some((1.1 - 0.4 * low, (0.4 + 0.9 * low).min(1.0)))
}

fn heart(time: Res<Time>, me: Query<&crate::health::Health, With<Player>>, mut wait: Local<f32>, mut ui: MessageWriter<ToUi>) {
    *wait = (*wait - time.delta_secs()).max(0.0);
    if *wait == 0.0
        && let Some((next, loud)) = me.single().ok().and_then(|h| beats(h.left()))
    {
        *wait = next;
        ui.write(ToUi::Heart { loud });
    }
}

/// Ears in the air.
const UP: ToUi = ToUi::Under { deep: 0.0, pull: None, swims: false };
/// Where in a stroke the arms begin to pull: `swims` in postures.rs.
const PULLS: f32 = 0.22;

/// Whether one's ears are under water: under the wave that is drawn, not the calm sea. They go in a little deeper than they come out, or a
/// ripple at the ear would open and shut them.
fn goes_under(was: bool, deep: f32) -> bool {
    deep > if was { 0.0 } else { 0.03 }
}

fn dives(
    time: Res<Time>,
    sea: Sea,
    switches: Res<Switches>,
    trod: Res<Trod>,
    ear: Single<&Transform, With<PlayerCamera>>,
    me: Query<(&Swim, &Motion), With<Player>>,
    mut ui: MessageWriter<ToUi>,
    mut was: Local<(bool, f32, f32)>,
) {
    let (under, wait, stroke) = &mut *was;
    let deep = sea.surface(ear.translation).map_or(-1.0, |level| level - ear.translation.y);
    let now = switches.on("ears_under_water") && goes_under(*under, deep);
    let begins = (trod.stroke - PULLS).floor() > (std::mem::replace(stroke, trod.stroke) - PULLS).floor();
    let (swims, speed) = me.single().map_or((false, 0.0), |(swim, body)| (matches!(swim, Swim::Yes { .. }), body.vel.length()));
    // Lying still one only treads water.
    let pull = (now && swims && begins && speed > 0.3).then(|| (0.35 + 0.2 * speed).min(1.0));
    *wait -= time.delta_secs();
    if now != *under || pull.is_some() || now && *wait <= 0.0 {
        *wait = 0.1;
        ui.write(if now { ToUi::Under { deep: deep.max(0.01), pull, swims } } else { UP });
    }
    *under = now;
}

fn survey(
    ready: On<WorldInstanceReady>,
    roots: Query<(), With<AreaRoot>>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    parts: Query<&Mesh3d>,
    meshes: Res<Assets<Mesh>>,
    area: Res<CurrentArea>,
    mut map: ResMut<GroundMap>,
) {
    // Only the land itself, not a creature that comes later: it has no ground, and would wipe this out.
    if !roots.contains(ready.entity) {
        return;
    }
    *map = default();
    let sea = area.def.water_level_y.unwrap_or(-1000.0);
    for part in children.iter_descendants(ready.entity) {
        let ground = parents.get(part).ok().and_then(|p| names.get(p.get()).ok()).is_some_and(|n| n.as_str() == "Ground");
        let Some(mesh) = parts.get(part).ok().filter(|_| ground).and_then(|m| meshes.get(&m.0)) else { continue };
        let Some(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()) else { continue };
        let colors: Vec<Vec4> = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(c)) => c.iter().map(|c| Vec4::from(*c)).collect(),
            Some(VertexAttributeValues::Unorm8x4(c)) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 255.0))).collect(),
            Some(VertexAttributeValues::Unorm16x4(c)) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 65535.0))).collect(),
            _ => continue,
        };
        let mut shore: HashMap<IVec3, Vec3> = default();
        for (p, c) in points.iter().zip(colors) {
            let p = Vec3::from(*p);
            map.amounts.insert((p.xz() / SQUARE).round().as_ivec2(), c);
            if (p.y - sea).abs() < 0.9 {
                let square = (p.xz() / 3.0).round().as_ivec2();
                shore.insert(square.extend(((p.y - sea) / 0.3).round() as i32), p);
            }
        }
        map.shore.extend(shore.values());
    }
}

/// How loud something is here, and which way it lies.
pub(super) fn heard(ear: &Transform, at: Vec3, reach: f32) -> (f32, [f32; 3]) {
    let off = at - ear.translation;
    let far = off.length();
    (1.0 / (1.0 + (far / reach).powi(2)), off.normalize_or(Vec3::NEG_Y).to_array())
}

/// Something sounds once, there: `loud` is 0..1 close by, and it is half as loud `reach` metres off.
pub(super) fn happens(ear: &Transform, what: &'static str, at: Vec3, loud: f32, reach: f32) -> ToUi {
    let (gain, way) = heard(ear, at, reach);
    ToUi::Happens { what, loud, off: (at - ear.translation).to_array(), old: (gain * loud, way) }
}

/// A sound of the portal gun or the rifle, `at` that place: those of the bench (`sound_guns`), or as before, from that side.
pub(super) fn of_a_gun(switches: &Switches, ear: &Transform, what: &'static str, at: Vec3, loud: f32, old: (f32, [f32; 3])) -> ToUi {
    match switches.on("sound_guns") {
        true => ToUi::Happens { what, loud, off: (at - ear.translation).to_array(), old },
        false => ToUi::Sound { what, gain: old.0, way: old.1 },
    }
}

/// What sounds once goes its real ways, and is seen in `sound see`.
pub(super) fn also_seen(mut said: MessageReader<ToUi>, ear: Single<&Transform, With<PlayerCamera>>, mut seen: MessageWriter<Sounded>) {
    for s in said.read() {
        if let ToUi::Happens { what, loud, off, .. } = s {
            seen.write(Sounded { what, at: ear.translation + Vec3::from(*off), loud: *loud });
        }
    }
}

fn air(
    time: Res<Time>,
    area: Res<CurrentArea>,
    map: Res<GroundMap>,
    ear: Single<&Transform, With<PlayerCamera>>,
    now: Option<Res<Now>>,
    brooks: Query<(&Voice, &Transform), Without<PlayerCamera>>,
    caves: Query<&Transform, (With<super::cave::Hollow>, Without<PlayerCamera>)>,
    labs: Query<&Transform, (With<super::lab::Lab>, Without<PlayerCamera>)>,
    (switches, hush, den, mut lasting): (Res<Switches>, Res<super::prowl::Hush>, Res<super::cellar::Den>, ResMut<Lasting>),
    space: SpatialQuery,
    tides: Sea,
    mut wait: Local<f32>,
    mut ui: MessageWriter<ToUi>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 1.0 / AIR_RATE;
    // Surf comes from the whole shore at once; the near part leads.
    let (mut sum, mut lean, mut sea) = (0.0, Vec3::ZERO, 0.0f32);
    let level = tides.level().unwrap_or(0.0);
    let mut nearest = None;
    for at in map.shore.iter().filter(|at| (at.y - level).abs() < 0.3) {
        let (gain, way) = heard(&ear, *at, 9.0);
        sum += gain;
        lean += gain * Vec3::from(way);
        if gain > sea {
            (sea, nearest) = (gain, Some(*at));
        }
    }
    let fires = area.layout.lights.iter().filter(|l| l.embers > 0);
    let (fire, fire_way) = fires
        .map(|l| heard(&ear, l.pos.into(), 3.2))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or_default();
    if let Some(l) = area.layout.lights.iter().filter(|l| l.embers > 0).min_by(|a, b| Vec3::from(a.pos).distance(ear.translation).total_cmp(&Vec3::from(b.pos).distance(ear.translation))) {
        lasting.say(real_space::FIRE, l.pos.into());
    }
    lasting.say(real_space::FEET, ear.translation - Vec3::Y * 1.45);
    let camp = area.layout.lights.iter().find(|l| l.name == FIRE && switches.on("camp") && switches.on("pan"));
    let pan = camp.map_or(0.0, |l| pan_heard((Vec3::from(l.pos) + PAN_STEAMS).distance(ear.translation)));
    let here = ear.translation;
    let square = (here.xz() / SQUARE).round().as_ivec2();
    // The land has one stream; of several, the loudest.
    let water = brooks.iter().map(|(voice, at)| voice.from(here - at.translation)).max_by(|a, b| (a.fall + a.brook).total_cmp(&(b.fall + b.brook))).unwrap_or_default();
    // Crickets sing where there is grass all round, out of the salt.
    let around = |r: f32| (0..8).map(move |i| (r, i as f32 * std::f32::consts::FRAC_PI_4));
    let turf: f32 = around(5.0)
        .chain(around(12.0))
        .filter_map(|(r, turn)| map.amounts.get(&((here.xz() + Vec2::from_angle(turn) * r) / SQUARE).round().as_ivec2()))
        .map(|c| c.y)
        .sum::<f32>()
        / 16.0;
    let above = if map.shore.is_empty() { 0.0 } else { here.y - area.def.water_level_y.unwrap_or(here.y) };
    let crickets = turf.powf(1.5) * (1.0 - sea).max(0.0).powi(2) * (1.0 - (above - 9.0) / 12.0).clamp(0.0, 1.0);
    let hard = now.as_ref().map_or(0.0, |n| n.weather.rain);
    // They sit out the rain.
    let crickets = crickets * now.map_or(1.0, |n| 0.12 + 0.88 * n.dark()) * (1.0 - hard) * hush.0;
    let (open, roof) = if hard > 0.0 { overhead(&space, here) } else { (1.0, 0.0) };
    let (wave_due, wave) = nearest.map_or((f32::INFINITY, 0.0), |at| tides.next_crest(at));
    // Rock keeps out far more than walls do; a rest of the surf comes down through it.
    let shut = 1.0 - 0.8 * den.rock(here);
    ui.write(ToUi::Air {
        wave_due,
        wave: wave * shut,
        gale: super::wind::gale(),
        crickets: crickets * shut,
        // Fading over the last metre by the open door.
        indoors: area.room_at(here).map_or(0.0, |_| {
            let out = (0..8).filter(|i| area.room_at(here + Vec3::new((*i as f32 * std::f32::consts::FRAC_PI_4).cos(), 0.0, (*i as f32 * std::f32::consts::FRAC_PI_4).sin()) * 0.9).is_none()).count();
            1.0 - out as f32 * 0.06
        }).max(caves.iter().map(|at| 0.9 * super::cave::Hollow::inside(here - at.translation)).fold(0.0, f32::max))
        .max(labs.iter().filter(|_| switches.on("lab") && switches.on("place_sounds")).map(|at| 0.85 * smooth(1.0 - super::lab::out(at, here) / 1.5)).fold(0.0, f32::max)).max(0.95 * den.rock(here)),
        facing: ear.forward().to_array(),
        sea: sea * shut,
        sea_way: lean.normalize_or(Vec3::NEG_Z).to_array(),
        // Short when it pulls every way at once.
        sea_wide: 1.0 - (lean / sum.max(1e-6)).length().min(1.0),
        fall: water.fall * shut,
        fall_way: water.fall_way.to_array(),
        brook: water.brook * shut,
        brook_way: water.brook_way.to_array(),
        brook_wide: water.brook_wide,
        fire: fire * shut,
        fire_way,
        pan: pan * shut,
        wind: (wind_at(here, time.elapsed_secs_wrapped()).xz().length() * 0.5 + (here.y * 0.02).clamp(0.0, 0.6)) * shut,
        grass: map.amounts.get(&square).map_or(0.0, |c| c.y) * shut,
        rain: hard * open * shut,
        roof: hard * roof * shut,
    });
}

/// How high over `ear` something is that keeps the rain off.
fn roof_over(space: &SpatialQuery, ear: Vec3) -> Option<f32> {
    const ABOVE: f32 = 90.0;
    // What is no higher than your hat is not a roof.
    space.cast_ray(ear + Vec3::Y * ABOVE, Dir3::NEG_Y, ABOVE - 0.35, true, &SpatialQueryFilter::from_mask(!BOUGH)).map(|hit| ABOVE - hit.distance)
}

/// How much of the rain round about falls in the open, and how near over your head it drums on something. Felt
/// out from high above, so a tower is as high as its top, and in the cave there is a whole hill to fall on.
fn overhead(space: &SpatialQuery, ear: Vec3) -> (f32, f32) {
    let roof = |by: Vec2| roof_over(space, ear + Vec3::new(by.x, 0.0, by.y));
    let ring = |far: f32, n: usize| (0..n).map(move |i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / n as f32) * far);
    let near: Vec<_> = ring(0.0, 1).chain(ring(0.8, 4)).map(roof).collect();
    let about: Vec<_> = ring(4.0, 6).chain(ring(9.0, 6)).map(roof).collect();
    let free = |of: &[Option<f32>]| of.iter().filter(|r| r.is_none()).count() as f32 / of.len() as f32;
    (0.55 * free(&near) + 0.45 * free(&about), near.iter().flatten().map(|high| drums(*high)).sum::<f32>() / near.len() as f32)
}

/// How well one hears the rain on a roof so many metres up.
fn drums(high: f32) -> f32 {
    1.0 - ((high - 1.5) / 9.0).clamp(0.0, 1.0)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Something in the world that goes on sounding: as loud as `loud` close by, half of it `reach` metres off, and gone at six
/// times that. `at` is seen from its transform. The names are in `HUMS` in synth.rs.
#[derive(Component)]
pub(super) struct Hum {
    pub what: &'static str,
    pub at: Vec3,
    pub reach: f32,
    pub loud: f32,
}

fn hum_heard(ear: &Transform, at: Vec3, reach: f32) -> (f32, [f32; 3]) {
    let (gain, way) = heard(ear, at, reach);
    (gain * smooth((6.0 - at.distance(ear.translation) / reach) / 3.0), way)
}

/// Of each kind the loudest, as often as the air.
fn hums(
    time: Res<Time>,
    ear: Single<&Transform, With<PlayerCamera>>,
    placed: Query<(&Hum, &Transform, &InheritedVisibility), Without<PlayerCamera>>,
    robots: Query<(&super::robots::Robot, &InheritedVisibility)>,
    labs: Query<&Transform, (With<super::lab::Lab>, Without<PlayerCamera>)>,
    caves: Query<&Transform, (With<super::cave::Hollow>, Without<PlayerCamera>)>,
    open: Res<super::see_through::Portals>,
    (switches, den, mut lasting): (Res<Switches>, Res<super::cellar::Den>, ResMut<Lasting>),
    mut wait: Local<f32>,
    mut before: Local<Vec<&'static str>>,
    mut ui: MessageWriter<ToUi>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 1.0 / AIR_RATE;
    let mut now: Vec<(&'static str, f32, [f32; 3])> = Vec::new();
    if switches.on("place_sounds") {
        let mut add = |what: &'static str, loud: f32, (gain, way): (f32, [f32; 3])| {
            let gain = gain * loud;
            match now.iter_mut().find(|n| n.0 == what) {
                Some(n) if n.1 < gain => (n.1, n.2) = (gain, way),
                Some(_) => {}
                None if gain > 0.004 => now.push((what, gain, way)),
                None => {}
            }
        };
        for (hum, at, _) in placed.iter().filter(|(_, _, shown)| shown.get()) {
            let place = at.transform_point(hum.at);
            let gain = hum_heard(&ear, place, hum.reach);
            if hum.what == "forge" && gain.0 > 0.004 {
                lasting.say(real_space::FORGE, place);
            }
            let loud = if hum.what == "crystal" { hum.loud * super::crystal::breath(time.elapsed_secs_wrapped()) } else { hum.loud };
            add(hum.what, loud, gain);
        }
        for (robot, _) in robots.iter().filter(|(_, shown)| shown.get()) {
            let (at, fire) = robot.coals();
            add("coals", fire, hum_heard(&ear, at, 1.6));
        }
        let gate = if switches.on("sound_guns") { "gate" } else { "portal" };
        let mut nearest = f32::INFINITY;
        for portal in open.0.iter().flatten() {
            let gain = hum_heard(&ear, portal.at, 1.8);
            let far = portal.at.distance(ear.translation);
            if gain.0 > 0.004 && far < nearest && gate == "gate" {
                nearest = far;
                lasting.say(real_space::GATE, portal.at);
            }
            add(gate, 1.0, gain);
        }
        for at in labs.iter().filter(|_| switches.on("lab")) {
            // The whole room hums; outside it comes from where the hall is.
            let out = super::lab::out(at, ear.translation);
            let way = if out > 0.0 { (at.translation - ear.translation).normalize_or(Vec3::Y) } else { Vec3::Y };
            add("lab", 1.0, (smooth((12.0 - out) / 6.0) / (1.0 + (out / 2.0).powi(2)), way.to_array()));
        }
        for at in &caves {
            add("hollow", 1.0, (super::cave::Hollow::rock(ear.translation - at.translation), [0.0, 1.0, 0.0]));
        }
        // Smaller than the cave: less of an answer.
        add("hollow", 0.7, (den.rock(ear.translation), [0.0, 1.0, 0.0]));
    }
    // What has gone is told once that it has.
    for what in before.iter().filter(|b| now.iter().all(|n| n.0 != **b)) {
        ui.write(ToUi::Hum { what, gain: 0.0, way: [0.0, -1.0, 0.0] });
    }
    before.clear();
    before.extend(now.iter().map(|n| n.0));
    for (what, gain, way) in now {
        ui.write(ToUi::Hum { what, gain, way });
    }
}

/// Beyond this nothing of it is heard.
const PAN_HEARD: f32 = 6.0;

/// How loud the pan is so far off: well under the fire, plain within three metres and gone at six.
fn pan_heard(far: f32) -> f32 {
    (1.0 / (1.0 + (far / 1.6).powi(2))) * ((PAN_HEARD - far) / 2.5).clamp(0.0, 1.0)
}

/// Seconds from one piece of a slide's scrape to the next; each lasts longer than that (`slide_sand` in synth.rs).
const SCRAPES: f32 = 0.14;

/// Seconds within which toes and heel belong to one step; and after a fall, in which the feet that then touch were heard already.
const ONE_STEP: f32 = 0.6;
const JUST_LANDED: f32 = 0.25;

fn footsteps(
    map: Res<GroundMap>,
    water: Sea,
    space: SpatialQuery,
    player: Query<(Entity, &Motion, Option<&Moves>), With<Player>>,
    ear: Single<&Transform, With<PlayerCamera>>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    mut last: Local<Vec3>,
    mut falling: Local<f32>,
    (mut left, trod, mut heard): (Local<bool>, Option<Res<Trod>>, Local<u32>),
    now: Option<Res<Now>>,
    (mut ui, mut seen): (MessageWriter<ToUi>, MessageWriter<Sounded>),
    (mut touches, switches, time, mut soles, mut fell): (MessageReader<Touch>, Res<Switches>, Res<Time>, Local<[Option<(bool, f32)>; 2]>, Local<f32>),
) {
    // Heel and toes, as they are drawn.
    let mut down = [[false; 2]; 2];
    touches.read().for_each(|t| down[t.foot.min(1)][t.toe as usize] = true);
    let by_parts = switches.on("heel_and_toe");
    let now_is = time.elapsed_secs();
    let Ok((me, body, moves)) = player.single() else { return };
    let feet = body.feet();
    let wall = moves.and_then(Moves::wall);
    let slides = moves.is_some_and(Moves::sliding);
    if body.ground.is_none() && wall.is_none() {
        *falling = falling.min(body.vel.y);
        return;
    }
    let landed = std::mem::take(&mut *falling) < -2.5;
    let gone = (feet - *last).xz().length();
    let pace = body.vel.xz().length();
    // On a wall the steps come quick; a slide is one long scrape, made of pieces that overlap.
    let apart = match wall {
        Some(_) => 1.2,
        None if slides => (pace * SCRAPES).max(0.25),
        None if pace > 6.0 => 1.5,
        None => 1.0,
    };
    // Somebody whose feet are seen is heard when one of them touches the ground, and there.
    let trod = trod.as_deref().filter(|t| t.counts && wall.is_none() && !slides);
    let mut part = Part::Whole;
    let mut toed = None;
    if landed {
        *fell = now_is;
    }
    if by_parts && trod.is_some() {
        for (foot, down) in down.into_iter().enumerate() {
            // What a step began long ago is no longer the same step.
            let before = soles[foot].filter(|b| now_is - b.1 < ONE_STEP).map(|b| b.0);
            match down {
                [false, false] => {}
                [true, true] => {
                    (part, toed) = (Part::Whole, Some(foot));
                    soles[foot] = None;
                }
                [_, toe] => {
                    (part, toed) = (Part::next(toe, before), Some(foot));
                    soles[foot] = part.first().then_some((toe, now_is));
                }
            }
        }
        // Both feet out of a leap are one sound, and that was made when one came down.
        toed = toed.filter(|_| landed || now_is - *fell > JUST_LANDED);
    }
    let due = match trod {
        Some(t) if by_parts => {
            *heard = t.steps;
            toed.is_some()
        }
        Some(t) => std::mem::replace(&mut *heard, t.steps) != t.steps,
        None => gone >= if slides { apart } else { STRIDE * apart },
    };
    if !landed && !due {
        return;
    }
    *last = feet;
    if gone > 4.0 {
        return;
    }
    *left = trod.map_or(!*left, |t| toed.unwrap_or(t.foot) == 0);
    let part = if landed { Part::Whole } else { part };
    let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(!LOOSE);
    let (from, to, far) = match wall.and_then(|out| Dir3::new(-out).ok()) {
        Some(to) => (body.pos, to, 1.2),
        None => (trod.filter(|_| !landed).map_or(feet, |t| t.at) + Vec3::Y * 0.3, Dir3::NEG_Y, 0.8),
    };
    let under = space.cast_ray(from, to, far, true, &filter);
    // Most solids are the nameless part of a thing with a name; a crown's boughs stand alone and have their own.
    let name = under.and_then(|h| parents.get(h.entity).ok().and_then(|p| names.get(p.get()).ok()).or_else(|| names.get(h.entity).ok().filter(|n| n.as_str() == "Boughs"))).map_or("", |n| n.as_str());
    let deep = wall.is_none() && water.here(feet).is_some_and(|(_, level)| feet.y < level + 0.03);
    let what = if deep && (name == "Ground" || name.is_empty()) {
        "step_water"
    } else if name == "Ground" {
        let c = map.amounts.get(&(feet.xz() / SQUARE).round().as_ivec2()).copied().unwrap_or(Vec4::X);
        if c.x > 0.5 {
            "step_sand"
        } else if c.y > 0.45 {
            "step_grass"
        } else if c.z > 0.5 {
            "step_stone"
        } else {
            "step_dirt"
        }
    } else if ["Dock", "Boat", "boat", "Barrel", "Prop_", "Log", "drift", "Porch", "Boards", "Boughs"].iter().any(|w| name.contains(w)) {
        "step_wood"
    } else if name.contains("Lighthouse") {
        // The house is one object; its floor is the porch.
        "step_wood"
    } else {
        "step_stone"
    };
    let what = match what {
        _ if !slides => what,
        "step_sand" => "slide_sand",
        "step_grass" => "slide_grass",
        "step_dirt" => "slide_dirt",
        "step_stone" => "slide_stone",
        "step_wood" => "slide_wood",
        _ => what,
    };
    let gain = if landed && !slides { 1.0 } else { (0.35 + pace * 0.06).min(0.9) };
    let side = match wall {
        Some(out) => -out * 0.4,
        None if slides => Vec3::ZERO,
        None => *ear.right() * if *left { -0.15 } else { 0.15 },
    };
    // Under a roof the ground stays dry, whatever the weather was.
    let wet = now.map_or(0.0, |n| n.weather.wet);
    let wet = if wet > 0.0 && roof_over(&space, ear.translation).is_some() { 0.0 } else { wet };
    if part.first() {
        seen.write(Sounded { what: "step", at: feet + Vec3::Y * 0.05, loud: gain * 0.5 });
    }
    ui.write(ToUi::Foot { what, gain, way: (side - Vec3::Y).to_array(), speed: pace, landed: landed && !slides, wet, part });
}

fn splashes(
    ear: Single<&Transform, With<PlayerCamera>>,
    mut splashes: MessageReader<Splash>,
    (mut ui, mut seen): (MessageWriter<ToUi>, MessageWriter<Sounded>),
) {
    for hit in splashes.read() {
        seen.write(Sounded { what: "splash", at: hit.at + Vec3::Y * 0.1, loud: hit.strength.min(1.0) });
        ui.write(ToUi::Splash { strength: hit.strength, off: (hit.at - ear.translation).to_array() });
    }
}

/// How big a piece of the ship is, by its kilograms: 0 a door, 1 a wing.
fn big(mass: f32) -> f32 {
    ((mass / 60.0).max(1.0).ln() / 12f32.ln()).min(1.0)
}

/// Things that stop suddenly have hit something.
fn knocks(
    ear: Single<&Transform, With<PlayerCamera>>,
    water: Sea,
    things: Query<(Entity, &RigidBody, &Transform, &LinearVelocity, &ComputedMass, Has<super::loose::Loose>, Option<&super::breaking::Piece>, Has<super::ship_wreck::Piece>), Without<Sleeping>>,
    switches: Res<Switches>,
    mut before: Local<HashMap<Entity, Vec3>>,
    (mut ui, mut seen): (MessageWriter<ToUi>, MessageWriter<Sounded>),
) {
    let was = std::mem::take(&mut *before);
    let rings = super::rubs::on(&switches);
    for (thing, kind, at, vel, mass, wooden, piece, hers) in &things {
        // Loose things ring by themselves: `rubs.rs`.
        if *kind != RigidBody::Dynamic || piece.is_some_and(|p| p.hushed()) || (wooden && rings) {
            continue;
        }
        before.insert(thing, vel.0);
        let Some(old) = was.get(&thing) else { continue };
        // A throw also changes the speed, but upwards in size, not down.
        let jolt = (*old - vel.0).length();
        if jolt < 1.3 || vel.length() > old.length() || water.here(at.translation).is_some_and(|(_, level)| at.translation.y < level) {
            continue;
        }
        // A piece of the ship is sheet and ribs, and no stone.
        if hers && super::broken::bench(&switches) {
            let force = (jolt * 0.09).min(1.0);
            seen.write(Sounded { what: "knock", at: at.translation, loud: force });
            ui.write(ToUi::Tree { what: "wreck_lands", turns: [force, big(mass.value()), 0.0], off: (at.translation - ear.translation).to_array() });
            continue;
        }
        let (gain, way) = heard(&ear, at.translation, 7.0);
        let what = match (wooden, mass.value()) {
            (true, m) if m > 14.0 => "knock_heavy",
            (true, _) => "knock_light",
            _ => "knock_stone",
        };
        seen.write(Sounded { what: "knock", at: at.translation, loud: (jolt * 0.16).min(1.0) });
        ui.write(ToUi::Knock { stone: !wooden, mass: mass.value(), force: (jolt * 0.16).min(1.0), off: (at.translation - ear.translation).to_array(), old: (what, gain * (jolt * 0.16).min(1.0), way) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heart_is_heard_only_when_little_is_left() {
        assert!(beats(1.0).is_none() && beats(FAINT).is_none() && beats(0.0).is_none());
        let (a, b) = (beats(0.25).unwrap(), beats(0.05).unwrap());
        assert!(b.0 < a.0 && b.1 > a.1 && b.0 > 0.6 && b.1 <= 1.0);
    }
    use crate::world::geometry::scenes;

    #[test]
    fn whoever_comes_later_leaves_the_ground_as_it_was() {
        let mut app = scenes::app();
        app.init_resource::<GroundMap>().add_observer(survey);
        scenes::come(&mut app, true);
        app.world_mut().resource_mut::<GroundMap>().amounts.insert(IVec2::ONE, Vec4::ONE);
        scenes::come(&mut app, false);
        assert_eq!(app.world().resource::<GroundMap>().amounts.len(), 1);
    }

    /// Sheet metal is not told as stone; anything else is, as before.
    #[test]
    fn a_piece_of_the_ship_does_not_sound_like_a_stone() {
        assert!(big(20.0) == 0.0 && big(5000.0) == 1.0 && big(200.0) > 0.3 && big(200.0) < 0.7);
    }

    #[test]
    fn a_roof_drums_when_it_is_near() {
        assert_eq!(drums(1.0), 1.0);
        assert!(drums(3.5) > 0.7 && drums(3.5) < 1.0);
        // From the foot of the lighthouse the top is too far to hear.
        assert_eq!(drums(24.0), 0.0);
    }

    #[test]
    fn what_hums_is_loud_beside_it_and_silent_further_off() {
        let far = |d: f32| hum_heard(&Transform::from_xyz(d, 0.0, 0.0), Vec3::ZERO, 3.0).0;
        assert!(far(0.5) > 0.9 && far(3.0) > 0.45 && far(9.0) < 0.12 && far(18.0) == 0.0);
    }

    #[test]
    fn the_pan_is_heard_beside_it_and_not_from_the_beach() {
        assert!(pan_heard(1.0) > 0.6 && pan_heard(3.0) > 0.12);
        assert!(pan_heard(5.0) < 0.05 && pan_heard(6.0) == 0.0 && pan_heard(40.0) == 0.0);
    }
}
