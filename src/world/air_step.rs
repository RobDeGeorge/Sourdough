//! The air step (the owner's word of 1 January, #482): what the second jump pushes off. For a moment a pane of light stands under
//! the lower foot, takes the kick and breaks; it stays where it was made. A band on the left wrist makes it, and the light on it
//! burns while there is a step to be had. When one may jump again is `player/moves.rs` and nothing here has a say in it.
//!
//! Whoever wants a pane elsewhere, upright at a wall for one, writes a `Plate`.

use avian3d::math::*;
use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use super::body::{Ends, Stands};
use super::in_hand::paint;
use super::lights::{OTHERS, OWN_EYE};
use super::painted::{Kind, Painted};
use crate::area::{CurrentArea, InArea};
use crate::messages::ToUi;
use crate::player::motion::{LOOSE, Motion};
use crate::player::moves::Moves;
use crate::player::{MoveMode, Player};
use crate::state::AppState;
use crate::switches::Switches;
use crate::world::layers::Layer;

/// The one colour of it all: pane, shine and the light on the band.
const COLOUR: LinearRgba = LinearRgba::rgb(0.42, 0.76, 1.0);
/// The sheet it is drawn on goes so far out from the middle, in metres: the pane is 0.225 and has a faint edge of light round it.
const SHEET: f32 = 0.33;
/// Until the last piece is gone, in seconds: `GONE` in air_step.wesl.
const LASTS: f32 = 0.9;
/// Its shine on legs and ground is gone sooner.
const SHINES: f32 = 0.45;
/// What it throws on the legs at its brightest, in lumens, and how far. It hangs a little under the plate: on the plate it burnt the soles white and was gone a picture later.
const SHINE: f32 = 12000.0;
/// And on the ground straight below, in the picture's own units, from how high up at most, and how wide, in metres from the middle.
const BELOW: (f32, f32, f32) = (0.5, 2.6, 1.3);
const REACH: f32 = 3.0;
/// The pane leans towards where one goes, at a run by so much.
const LEANS: f32 = 0.30;
/// Three: one can jump, land and jump again in less time than a pane stands, or have one at a wall besides.
const AT_ONCE: usize = 3;
/// With one's own eyes pane and shine are below and a moment later behind: so the light is also seen on the ground ahead and on the
/// hands. How strong on the ground, in the picture's own units, how wide, how far ahead of the feet standing and so many seconds of
/// one's way more, in metres; on the hands in lumens, from so far below and before the eye.
const AHEAD: (f32, f32, f32, f32) = (0.14, 2.8, 1.5, 0.12);
const ON_HANDS: (f32, Vec3) = (5000.0, Vec3::new(0.0, -0.85, -0.45));
/// By day no light shows, so a ring runs out from under the feet, as high as the soles: one looks down on it, and a moment later sees it
/// ahead with the head up. How long it lasts, in seconds, how far it gets, in metres, and how much of it is left at night.
const RING: (f32, f32, f32) = (0.42, 6.0, 0.25);
/// The sun or moon from which on it is day to the eye, in lux, and from which on night.
const DAY: (f32, f32) = (5000.0, 1500.0);
/// It fades by half in so many seconds: a breath, not a flash.
const HALVES: f32 = 0.085;
/// The band: how far up from the wrist, how wide round the arm and how broad, in metres. It goes round the cuff, which is 10 to 10.7 cm
/// across in all three jumpers: with 9.4 and then 7 cm it sat inside the sleeve, and nobody ever saw it (2 January).
const UP_THE_ARM: f32 = 0.014;
const ROUND: f32 = 0.060;
const BROAD: f32 = 0.016;

/// A pane here, with its face that way, for this foot.
#[derive(Message, Clone, Copy, Debug)]
pub struct Plate {
    /// Where the sole is.
    pub at: Vec3,
    /// Out of the pane, towards whoever pushes off it.
    pub faces: Dir3,
    /// Left 0, right 1.
    pub foot: usize,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct PlateMaterial {
    #[uniform(0)]
    colour: Vec4,
    #[uniform(0)]
    kick: Vec4,
}

impl Material for PlateMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/air_step.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// One of the panes: how old it is while it is there. Hidden between two jumps; never made anew, so its program is there.
#[derive(Component)]
struct Pane(Option<f32>, Entity);

#[derive(Component)]
struct Shines;

/// The shine on the ground under a pane, and how strong it is at its best: by how high the pane stands. It is drawn and no lamp:
/// for a lamp all ground changes its shader for three seconds, and pays up to a millisecond (`lamplit.rs`).
#[derive(Component)]
struct Pool(f32);

/// What one's own eye sees of it: on the ground ahead, and the lamp for the hands.
#[derive(Component)]
struct Glow;

#[derive(Component)]
struct OnHands;

/// The ring for one's own eye: how old it is, and how fast it goes along with whoever made it.
#[derive(Component)]
struct Ring(Option<f32>, Vec3);

#[derive(Component)]
struct Band;

/// The light on the band, and whether it is on; not yet told at first. It is made anew with every area, so it has to say so itself.
#[derive(Component)]
struct Ready(Handle<StandardMaterial>, Option<bool>);

pub struct AirStepPlugin;

impl Plugin for AirStepPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<PlateMaterial>::default())
            .add_message::<Plate>()
            .add_systems(OnEnter(AppState::Building), set_up)
            .add_systems(Update, (push_off, comes, goes, glows, rings, wear).chain().after(Stands).in_set(crate::state::Playing));
        #[cfg(feature = "autotest")]
        app.add_systems(Last, tells.in_set(crate::state::Playing));
    }
}

fn set_up(
    mut commands: Commands,
    area: Res<CurrentArea>,
    (mut meshes, mut plates, mut painted, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<PlateMaterial>>, ResMut<Assets<Painted>>, ResMut<Assets<StandardMaterial>>),
) {
    let sheet = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(SHEET)));
    for _ in 0..AT_ONCE {
        let look = plates.add(PlateMaterial { colour: COLOUR.to_vec4().with_w(LASTS), kick: Vec4::ZERO });
        let pool = plates.add(PlateMaterial { colour: COLOUR.to_vec4(), kick: Vec4::new(0.0, 0.0, SHEET, -1.0) });
        let pool = commands.spawn(((InArea, Layer::People), Name::new("Air_Step_Pool"), Pool(0.0), Mesh3d(sheet.clone()), MeshMaterial3d(pool), Transform::default(), Visibility::Hidden, NotShadowCaster)).id();
        commands
            .spawn(((InArea, Layer::People), Name::new("Air_Step"), Pane(None, pool), Mesh3d(sheet.clone()), MeshMaterial3d(look), Transform::default(), Visibility::Hidden, NotShadowCaster))
            // On the layers of one's own body, which `lamplit.rs` does not count: the ground keeps its shader.
            .with_child((Shines, RenderLayers::layer(OTHERS).with(OWN_EYE), PointLight { color: COLOUR.into(), intensity: 0.0, range: REACH, radius: 0.1, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(0.0, -0.30, 0.0)));
    }
    let own = plates.add(PlateMaterial { colour: COLOUR.to_vec4(), kick: Vec4::new(0.0, 1.0, SHEET, -1.0) });
    let mine = RenderLayers::layer(OWN_EYE);
    commands.spawn(((InArea, Layer::People), Name::new("Air_Step_Glow"), Glow, mine.clone(), Mesh3d(sheet), MeshMaterial3d(own), Transform::default(), Visibility::Hidden, NotShadowCaster));
    let ring = plates.add(PlateMaterial { colour: COLOUR.to_vec4(), kick: Vec4::new(0.0, 0.0, RING.1, -2.0) });
    let sheet = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(RING.1)));
    commands.spawn(((InArea, Layer::People), Name::new("Air_Step_Ring"), Ring(None, Vec3::ZERO), mine.clone(), Mesh3d(sheet), MeshMaterial3d(ring), Transform::default(), Visibility::Hidden, NotShadowCaster));
    commands.spawn(((InArea, Layer::People), Name::new("Air_Step_On_Hands"), OnHands, mine, PointLight { color: COLOUR.into(), intensity: 0.0, range: 2.0, radius: 0.1, shadow_maps_enabled: false, ..default() }, Transform::default(), Visibility::Hidden));
    let metal = painted.add(paint(&area, Kind::Plain, [0.16, 0.17, 0.19], 0.35, 1.0));
    let light = looks.add(StandardMaterial { base_color: Color::BLACK, fog_enabled: false, ..default() });
    commands
        .spawn(((InArea, Layer::People), Name::new("Air_Step_Band"), Band, Transform::default(), Visibility::Hidden))
        .with_children(|band| {
            // Along z, as it is drawn out of its ring.
            band.spawn((Mesh3d(meshes.add(Extrusion::new(Annulus::new(ROUND - 0.0035, ROUND), BROAD))), MeshMaterial3d(metal)));
            band.spawn((Ready(light.clone(), None), Mesh3d(meshes.add(Sphere::new(0.008))), MeshMaterial3d(light), Transform::from_xyz(-ROUND, 0.0, 0.0), NotShadowCaster));
        });
}

/// Which way the pane faces for somebody who leaves it at this speed.
fn leaning(speed: Vec3) -> Dir3 {
    let along = (speed.with_y(0.0) / 6.0).clamp_length_max(1.0);
    Dir3::new(Vec3::Y + along * LEANS).unwrap_or(Dir3::Y)
}

/// The lower of two soles, and whose it is.
fn lower(soles: [Vec3; 2]) -> (Vec3, usize) {
    let foot = usize::from(soles[1].y < soles[0].y);
    (soles[foot], foot)
}

/// Whether there has been a second jump since the last look: its clock began, or began again.
fn jumped(was: Option<f32>, now: Option<f32>) -> bool {
    now.is_some_and(|now| was.is_none_or(|was| now < was))
}

fn push_off(player: Single<(&Motion, &Moves, &MoveMode), With<Player>>, switches: Res<Switches>, ends: Res<Ends>, mut was: Local<Option<f32>>, mut plates: MessageWriter<Plate>) {
    let (motion, moves, mode) = *player;
    let now = moves.second();
    let jumps = jumped(std::mem::replace(&mut *was, now), now);
    if !jumps || *mode != MoveMode::Walk || !switches.on("air_step") {
        return;
    }
    let (at, foot) = ends.0.map_or((motion.feet(), 0), |ends| lower(ends.soles));
    plates.write(Plate { at, faces: leaning(motion.vel), foot });
}

fn comes(
    mut asked: MessageReader<Plate>,
    camera: Single<&Transform, (With<crate::player::PlayerCamera>, Without<Pane>)>,
    mut panes: Query<(&mut Pane, &mut Transform, &mut Visibility, &MeshMaterial3d<PlateMaterial>)>,
    mut pools: Query<(&mut Pool, &mut Transform, &mut Visibility), (Without<Pane>, Without<crate::player::PlayerCamera>)>,
    (space, body): (SpatialQuery, Single<Entity, With<Player>>),
    mut looks: ResMut<Assets<PlateMaterial>>,
    mut ui: MessageWriter<ToUi>,
    mut count: Local<u32>,
) {
    for plate in asked.read() {
        // One that is free, or the oldest.
        let Some((mut pane, mut at, mut shown, look)) = panes.iter_mut().max_by(|a, b| a.0.0.unwrap_or(f32::MAX).total_cmp(&b.0.0.unwrap_or(f32::MAX))) else { return };
        *count = (*count + 1) % 64;
        pane.0 = Some(0.0);
        // No two stand alike, and the foot is not quite in the middle: a left one pushes left of it.
        let turn = Quat::from_rotation_arc(Vec3::Y, *plate.faces) * Quat::from_rotation_y(*count as f32 * 2.4);
        let kick = camera.right().with_y(0.0).normalize_or_zero() * if plate.foot == 0 { -0.03 } else { 0.03 };
        let on_it = turn.inverse() * kick;
        *at = Transform { translation: plate.at - kick, rotation: turn, scale: Vec3::ONE };
        shown.set_if_neq(Visibility::Inherited);
        if let Some(mut look) = looks.get_mut(&look.0) {
            look.kick = Vec4::new(on_it.x, on_it.z, SHEET, *count as f32);
        }
        if let Ok((mut pool, mut lies, mut shown)) = pools.get_mut(pane.1) {
            let filter = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([*body]);
            let below = space.cast_ray(plate.at.real(), Dir3::NEG_Y, BELOW.1.real(), true, &filter).filter(|h| h.distance > 0.05);
            shown.set_if_neq(if below.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            if let Some(hit) = below {
                let (deep, up) = (hit.distance.f32(), hit.normal.f32());
                pool.0 = BELOW.0 * (1.0 - deep / BELOW.1);
                *lies = Transform { translation: plate.at - Vec3::Y * deep + up * 0.03, rotation: Quat::from_rotation_arc(Vec3::Y, up), scale: Vec3::splat(BELOW.2 / SHEET) };
            }
        }
        ui.write(ToUi::Sound { what: "air_step", gain: 0.6, way: [0.0, -1.4, 0.0] });
    }
}

/// How much of its shine there is at that age: up at once, and gone before the pane is.
fn shines(age: f32) -> f32 {
    let left = 1.0 - (age / (SHINES * 0.8)).min(1.0);
    (age / 0.03).min(1.0) * left * left
}

fn goes(
    time: Res<Time>,
    mut panes: Query<(&mut Pane, &mut Visibility, &MeshMaterial3d<PlateMaterial>, &Children)>,
    mut pools: Query<(&Pool, &mut Visibility, &MeshMaterial3d<PlateMaterial>), Without<Pane>>,
    mut looks: ResMut<Assets<PlateMaterial>>,
    mut lights: Query<&mut PointLight, With<Shines>>,
) {
    for (mut pane, mut shown, look, children) in &mut panes {
        let Some(age) = pane.0 else { continue };
        let age = age + time.delta_secs();
        pane.0 = (age < LASTS).then_some(age);
        if pane.0.is_none() {
            shown.set_if_neq(Visibility::Hidden);
        }
        if let Some(mut look) = looks.get_mut(&look.0) {
            look.colour.w = age;
        }
        if let Ok((pool, mut shown, look)) = pools.get_mut(pane.1) {
            if let Some(mut look) = looks.get_mut(&look.0) {
                look.kick.x = pool.0 * shines(age);
            }
            if pane.0.is_none() {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
        for child in children {
            if let Ok(mut light) = lights.get_mut(*child) {
                light.intensity = SHINE * shines(age);
            }
        }
    }
}

/// How strong one's own light is now: up within two pictures, down softly, and from wherever it was when the next jump comes.
fn breathes(was: f32, rising: bool, passed: f32) -> f32 {
    if rising { (was + passed / 0.03).min(1.0) } else { was * 0.5_f32.powf(passed / HALVES) }
}

/// The light of a step with one's own eyes. Nothing of it is seen from outside: it is on the layer of the own eye.
fn glows(
    time: Res<Time>,
    mut asked: MessageReader<Plate>,
    player: Single<(Entity, &Motion), With<Player>>,
    camera: Single<&GlobalTransform, With<crate::player::PlayerCamera>>,
    glow: Single<(&mut Transform, &mut Visibility, &MeshMaterial3d<PlateMaterial>), With<Glow>>,
    hands: Single<(&mut Transform, &mut PointLight, &mut Visibility), (With<OnHands>, Without<Glow>)>,
    space: SpatialQuery,
    mut looks: ResMut<Assets<PlateMaterial>>,
    (mut much, mut rising): (Local<f32>, Local<bool>),
) {
    let (body, motion) = *player;
    let (mut lies, mut shown, look) = glow.into_inner();
    if let Some(plate) = asked.read().last() {
        *rising = true;
        let ahead = camera.forward().with_y(0.0).normalize_or_zero() * AHEAD.2 + motion.vel.with_y(0.0) * AHEAD.3;
        let filter = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([body]);
        // From the height of the knee: a step up ahead is found as well.
        let from = plate.at + ahead + Vec3::Y * 0.5;
        let below = space.cast_ray(from.real(), Dir3::NEG_Y, (BELOW.1 + 0.5).real(), true, &filter).filter(|h| h.distance > 0.05 && h.normal.y > 0.5);
        shown.set_if_neq(if below.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(hit) = below {
            let up = hit.normal.f32();
            *lies = Transform { translation: from - Vec3::Y * hit.distance.f32() + up * 0.06, rotation: Quat::from_rotation_arc(Vec3::Y, up), scale: Vec3::splat(AHEAD.1 / SHEET) };
        }
    }
    if *much == 0.0 && !*rising {
        return;
    }
    *much = breathes(*much, *rising, time.delta_secs());
    if *much >= 1.0 {
        *rising = false;
    } else if !*rising && *much < 0.01 {
        *much = 0.0;
        shown.set_if_neq(Visibility::Hidden);
    }
    if let Some(mut look) = looks.get_mut(&look.0) {
        look.kick.x = AHEAD.0 * *much;
    }
    let (mut at, mut light, mut lit) = hands.into_inner();
    // Dark, it would still be sent to the card in every picture.
    lit.set_if_neq(if *much > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    at.translation = camera.transform_point(ON_HANDS.1);
    light.intensity = ON_HANDS.0 * *much;
}

/// How far out the ring is at that age: fast at first, slower and slower.
fn runs_out(age: f32) -> f32 {
    let left = 1.0 - (age / RING.0).clamp(0.0, 1.0);
    RING.1 * 0.97 * (1.0 - left * left)
}

/// It goes along with the one who made it, or a runner would be at its edge before it is seen.
fn rings(
    time: Res<Time>,
    now: Option<Res<super::day::Now>>,
    mut asked: MessageReader<Plate>,
    motion: Single<&Motion, With<Player>>,
    ring: Single<(&mut Ring, &mut Transform, &mut Visibility, &MeshMaterial3d<PlateMaterial>)>,
    mut looks: ResMut<Assets<PlateMaterial>>,
) {
    let (mut ring, mut at, mut shown, look) = ring.into_inner();
    if let Some(plate) = asked.read().last() {
        *ring = Ring(Some(0.0), motion.vel.with_y(0.0));
        *at = Transform::from_translation(plate.at);
        shown.set_if_neq(Visibility::Inherited);
    }
    let Some(age) = ring.0 else { return };
    let age = age + time.delta_secs();
    at.translation += ring.1 * time.delta_secs();
    ring.0 = (age < RING.0).then_some(age);
    if ring.0.is_none() {
        shown.set_if_neq(Visibility::Hidden);
    }
    let day = now.map_or(1.0, |now| ((now.lux - DAY.1) / (DAY.0 - DAY.1)).clamp(0.0, 1.0));
    if let Some(mut look) = looks.get_mut(&look.0) {
        let left = 1.0 - (age / RING.0).min(1.0);
        look.kick.x = runs_out(age);
        look.kick.y = (left * 1.8).min(1.0) * RING.2.lerp(1.0, day);
    }
}

fn wear(
    (ends, switches): (Res<Ends>, Res<Switches>),
    moves: Single<&Moves, With<Player>>,
    band: Single<(&mut Transform, &mut Visibility), With<Band>>,
    mut ready: Single<&mut Ready>,
    mut looks: ResMut<Assets<StandardMaterial>>,
) {
    let (mut at, mut shown) = band.into_inner();
    let wrist = ends.0.and_then(|ends| ends.wrist).filter(|_| switches.on("air_step"));
    shown.set_if_neq(if wrist.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some((elbow, wrist, turn)) = wrist else { return };
    let up = (elbow - wrist).normalize_or(Vec3::Y);
    // Its z runs up the arm, and its light is on the back of the hand: out to the left where the arm hangs.
    let out = (turn * Vec3::NEG_X).reject_from_normalized(up).normalize_or(up.any_orthonormal_vector());
    *at = Transform::from_translation(wrist + up * UP_THE_ARM).with_rotation(Quat::from_mat3(&Mat3::from_cols(-out, up.cross(-out), up)));
    let is = moves.second().is_none();
    if ready.1 != Some(is) && let Some(mut look) = looks.get_mut(&ready.0) {
        ready.1 = Some(is);
        // In the picture's own units: the same by day and by night.
        look.emissive = COLOUR * if is { 2.0 } else { 0.02 };
        look.emissive_exposure_weight = 0.0;
    }
}

/// Twice a second, for the walks: where the band is, and whether any eye draws it. Nobody has seen it in any film (2 January).
#[cfg(feature = "autotest")]
#[allow(clippy::type_complexity)]
fn tells(
    time: Res<Time>,
    ends: Res<Ends>,
    bands: Query<(Entity, &Transform, &Visibility, Option<&Children>), With<Band>>,
    parts: Query<(Has<Ready>, Option<&GlobalTransform>, Option<&InheritedVisibility>, Option<&ViewVisibility>, Has<Mesh3d>, Has<MeshMaterial3d<Painted>>, Has<MeshMaterial3d<StandardMaterial>>, Option<&RenderLayers>, Option<&bevy::camera::primitives::Aabb>)>,
    ready: Query<&Ready>,
    looks: Res<Assets<StandardMaterial>>,
    mut due: Local<f32>,
) {
    *due -= time.delta_secs();
    if *due > 0.0 {
        return;
    }
    *due = 0.5;
    println!("BAND {} of them, {} lights; ends {:?}", bands.iter().count(), ready.iter().count(), ends.0);
    for (_, at, shown, children) in &bands {
        println!("BAND at {:.2}, {shown:?}, size {:?}", at.translation, at.scale);
        for child in children.into_iter().flatten() {
            let Ok((light, global, inherits, seen, mesh, metal, standard, layers, round)) = parts.get(*child) else { continue };
            println!("BAND part: light {light}, at {:?}, inherits {:?}, seen {:?}, mesh {mesh}, metal {metal}, standard {standard}, {layers:?}, {round:?}", global.map(|g| g.translation()), inherits.map(|i| i.get()), seen.map(|s| s.get()));
        }
    }
    for one in &ready {
        println!("BAND light {:?}: {:?}", one.1, looks.get(&one.0).map(|l| l.emissive));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_jump_in_the_air_makes_one_pane() {
        let path = [None, Some(0.0), Some(0.016), Some(0.2), None, Some(0.01), Some(0.0), Some(0.016)];
        let made = path.windows(2).filter(|w| jumped(w[0], w[1])).count();
        assert_eq!(made, 3);
    }

    #[test]
    fn it_lies_level_for_whoever_goes_straight_up_and_leans_the_way_one_runs() {
        assert_eq!(*leaning(Vec3::Y * 5.0), Vec3::Y);
        let at_a_run = leaning(Vec3::new(9.0, 5.0, 0.0));
        assert!(at_a_run.x > 0.2 && at_a_run.y > 0.9);
    }

    #[test]
    fn it_stands_under_the_lower_foot() {
        assert_eq!(lower([Vec3::Y, Vec3::Y * 0.8]).1, 1);
        assert_eq!(lower([Vec3::Y * 0.7, Vec3::Y * 0.8]).1, 0);
    }

    #[test]
    fn one_flash_and_then_nothing() {
        assert!(shines(0.0) == 0.0 && shines(0.03) > 0.7 && shines(LASTS) == 0.0);
        let after: Vec<f32> = (3..36).map(|i| shines(i as f32 * 0.01)).collect();
        assert!(after.windows(2).all(|w| w[1] <= w[0]));
    }

    #[test]
    fn ones_own_light_breathes_and_never_drops_between_two_steps() {
        let (mut much, mut seen) = (0.0, vec![]);
        for i in 0..90 {
            // Three steps, a third of a second apart.
            much = breathes(much, i < 60 && i % 20 < 2, 1.0 / 60.0);
            seen.push(much);
        }
        assert!(seen[1] > 0.99 && seen[12] < 0.5 && seen[89] < 0.02);
        assert!(seen[1..60].windows(2).all(|w| w[1] > w[0] * 0.85), "no picture far darker than the one before");
    }

    /// An eye 1.62 m over the soles with the head up sees from 2.8 m on what is as high as they are: half a picture is 30 degrees.
    #[test]
    fn the_ring_is_seen_with_the_head_up_for_five_pictures_at_least() {
        let sees = 1.62 / 30.0_f32.to_radians().tan();
        let seen = (0..60).map(|i| i as f32 / 30.0).filter(|age| *age < RING.0 * 0.9 && runs_out(*age) > sees).count();
        assert!(seen >= 5, "{seen}");
        assert!(runs_out(RING.0) < RING.1, "it is gone before the sheet ends");
    }

    /// The shader has numbers of its own.
    #[test]
    fn the_shader_lasts_as_long() {
        let text = include_str!("../../assets/shaders/air_step.wesl");
        assert!(text.contains(&format!("const GONE: f32 = {LASTS:?};")));
    }
}
