//! The ship takes harm, burns, and blows up: `wreck.rs` keeps the account, here it is seen. The pieces are cut from her own plain
//! hull while the place is loaded, so nothing has to be fetched or worked out in the moment she goes. The switch is `ship_breaks`.

use avian3d::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::flight::{Craft, Footing};
use super::loose::Loose;
use super::painted::Painted;
use super::ship::{Aboard, Ship};
use super::wreck::{Stage, Told};
use super::{Blow, Bubbles, Burst, By, Fumes, ShipNews, pseudo_rand};
use crate::world::layers::Layer;
use crate::area::InArea;
use crate::player::motion::{LOOSE, Motion};
use crate::player::{MoveMode, Player, PlayerCamera};

/// What she weighs, in kilograms, for blows told in newton seconds.
pub const WEIGHS: f32 = 2500.0;
/// Middle of each pod, where the smoke comes out.
const POD: Vec3 = Vec3::new(2.93, 1.44, 1.2);
/// Seconds the pieces lie about, and the smoke stands over the place.
const LIES: f32 = 120.0;
const SMOKES: f32 = 40.0;
/// Seconds in which they dwindle away where she is to stand again.
const CLEARS: f32 = 3.0;
/// Where she is while there is no ship: out of everybody's way.
const NOWHERE: f32 = -600.0;

/// Which piece a triangle of the hull goes with, by its middle: the wings, bow, tail, and the hull's two halves.
pub fn piece_of(at: Vec3) -> usize {
    match at {
        _ if at.x.abs() > 1.25 && at.z < 2.0 => usize::from(at.x > 0.0),
        _ if at.z < -1.9 => 2,
        _ if at.z > 2.2 => 3,
        _ => 4 + usize::from(at.x > 0.0),
    }
}
pub const CUT: usize = 6;

/// One part of the hull's mesh: only the triangles of that piece, and the corners they use.
pub fn cut(mesh: &Mesh, piece: usize) -> Option<(Mesh, Vec<Vec3>)> {
    let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let corners: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
    let mine: Vec<u32> = corners.chunks_exact(3).filter(|t| piece_of(t.iter().map(|i| Vec3::from(places[*i as usize])).sum::<Vec3>() / 3.0) == piece).flatten().copied().collect();
    if mine.is_empty() {
        return None;
    }
    let points = mine.iter().map(|i| Vec3::from(places[*i as usize])).collect();
    Some((mesh.clone().with_inserted_indices(bevy::mesh::Indices::U32(mine)), points))
}

/// Where she can be marked, seen from outside and the way in, and how far a mark reaches from its middle: bow, flanks, wings, tail.
const SPOTS: [(Vec3, Vec3); 8] = [
    (Vec3::new(4.0, 0.45, -2.9), Vec3::NEG_X),
    (Vec3::new(-4.0, 0.45, -2.9), Vec3::X),
    (Vec3::new(4.0, 0.35, 1.2), Vec3::NEG_X),
    (Vec3::new(-4.0, 0.35, 1.2), Vec3::X),
    (Vec3::new(2.05, 4.0, 0.75), Vec3::NEG_Y),
    (Vec3::new(-2.05, 4.0, 0.75), Vec3::NEG_Y),
    (Vec3::new(4.0, 0.95, 3.0), Vec3::NEG_X),
    (Vec3::new(-4.0, 0.95, 3.0), Vec3::X),
];
const MARK: f32 = 0.62;

/// Her skin as triangles: corners and which way they face.
pub type Skin = Vec<[(Vec3, Vec3); 3]>;

pub fn skin(mesh: &Mesh) -> Skin {
    let read = |what| mesh.attribute(what).and_then(|a| a.as_float3());
    let (Some(places), Some(faces), Some(corners)) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL), mesh.indices()) else { return vec![] };
    let corners: Vec<usize> = corners.iter().collect();
    corners.chunks_exact(3).map(|t| [0, 1, 2].map(|k| (Vec3::from(places[t[k]]), Vec3::from(faces[t[k]])))).collect()
}

/// The mark at one of the `SPOTS`: her own skin round it, lifted off by a hair, with the picture laid flat on it. And its middle.
pub fn mark(skin: &Skin, spot: usize, lift: f32) -> Option<(Vec3, Mesh)> {
    let (from, way) = *SPOTS.get(spot)?;
    let mut near = f32::MAX;
    for t in skin {
        let [a, b, c] = t.map(|c| c.0);
        let face = (b - a).cross(c - a);
        let slope = face.dot(way);
        // Only what faces whoever looks from there; by thin edges one goes past.
        if slope > -0.3 * face.length() || face.length_squared() < 1e-12 {
            continue;
        }
        let far = face.dot(a - from) / slope;
        let at = from + way * far;
        let inside = [(a, b), (b, c), (c, a)].iter().all(|(p, q)| (*q - *p).cross(at - *p).dot(face) >= 0.0);
        if inside && far > 0.0 && far < near {
            near = far;
        }
    }
    if near == f32::MAX {
        return None;
    }
    let middle = from + way * near;
    // How the skin lies there on the whole, and not at one rivet.
    let out = skin.iter().flatten().filter(|(p, n)| p.distance(middle) < 0.35 && n.dot(way) < -0.3).map(|(_, n)| *n).sum::<Vec3>().try_normalize().unwrap_or(-way);
    // Along the picture runs the way she flies.
    let along = (Vec3::Z - out * out.z).try_normalize()?;
    let across = out.cross(along);
    let (mut places, mut faces, mut flat) = (vec![], vec![], vec![]);
    for t in skin {
        let off = t.map(|c| c.0 - middle);
        let face = (off[1] - off[0]).cross(off[2] - off[0]).normalize_or_zero();
        let on = off.map(|p| Vec2::new(p.dot(along), p.dot(across)) / MARK);
        let (low, high) = (on[0].min(on[1]).min(on[2]), on[0].max(on[1]).max(on[2]));
        if face.dot(out) < 0.35 || off.iter().any(|p| p.dot(out).abs() > 0.45) || low.max_element() > 1.0 || high.min_element() < -1.0 {
            continue;
        }
        for (k, (p, n)) in t.iter().enumerate() {
            places.push((*p + *n * lift).to_array());
            faces.push(n.to_array());
            // Beyond the picture nothing of it is seen: its rim is clear.
            flat.push((on[k] * 0.5 + 0.5).to_array());
        }
    }
    if places.is_empty() {
        return None;
    }
    let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, faces)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, flat);
    Some((middle, mesh))
}

pub const MARKS: usize = SPOTS.len();

/// A mark on her, and where on her it is. Hidden until she is hit.
#[derive(Component)]
pub struct Mark(pub Vec3);

/// At least so many marks go with a stage, and no more once she is mended to it.
fn marks_of(stage: Stage) -> usize {
    match stage {
        Stage::Whole | Stage::Gone => 0,
        Stage::Scarred => 2,
        Stage::Smoking => 4,
        Stage::Burning => 6,
        Stage::Lost => MARKS,
    }
}

/// Which of the marks are to be seen, after blows at these places on her. What a stage asks for beyond them begins on the wing of
/// her worse side: there whoever flies her sees it, from behind as well.
fn marked(marks: &[Vec3], mut shown: Vec<bool>, hits: &[Vec3], stage: Stage, better: bool, side: f32) -> Vec<bool> {
    let next = |shown: &[bool], at: Vec3| (0..marks.len()).filter(|i| !shown[*i]).min_by(|a, b| marks[*a].distance(at).total_cmp(&marks[*b].distance(at)));
    for hit in hits {
        if let Some(i) = next(&shown, *hit) {
            shown[i] = true;
        }
    }
    let wing = Vec3::new(2.05 * side, 1.6, 0.75);
    let (many, last) = (marks_of(stage), hits.last().copied().unwrap_or(wing));
    let on_wing = (0..marks.len()).filter(|i| marks[*i].distance(wing) < 0.5).any(|i| shown[i]);
    if !on_wing && shown.iter().filter(|s| **s).count() < many && let Some(i) = next(&shown, wing) {
        shown[i] = true;
    }
    while shown.iter().filter(|s| **s).count() < many.min(marks.len()) {
        let Some(i) = next(&shown, last) else { break };
        shown[i] = true;
    }
    while better && shown.iter().filter(|s| **s).count() > many {
        let Some(i) = shown.iter().rposition(|s| *s) else { break };
        shown[i] = false;
    }
    shown
}

/// Drawn a few times right before the eye, too small to be seen: the graphics card makes its programs behind the loader then, and
/// not in the moment she is hit or blows up. For a while by the clock as well: what still waits for its picture asks for no
/// program, and on a fast computer ten pictures are over before that is there.
#[derive(Component)]
pub struct Once(u8, f32);

pub fn once(commands: &mut Commands, mesh: Handle<Mesh>, paint: Handle<Painted>) {
    commands.spawn(((InArea, Layer::Boats), Once(10, 4.0), Mesh3d(mesh), MeshMaterial3d(paint), Transform::from_scale(Vec3::splat(0.0005)), NotShadowCaster));
}

pub fn show_once(mut commands: Commands, time: Res<Time<Real>>, eye: Single<&GlobalTransform, With<PlayerCamera>>, mut all: Query<(Entity, &mut Once, &mut Transform)>) {
    for (entity, mut once, mut at) in &mut all {
        at.translation = eye.translation() + eye.forward() * 2.0;
        *once = Once(once.0.saturating_sub(1), once.1 - time.delta_secs().min(0.1));
        if once.0 == 0 && once.1 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// A piece of her, hidden until she blows up.
#[derive(Component)]
pub struct Piece {
    /// Its middle, in her space.
    middle: Vec3,
    shape: Collider,
    left: f32,
    /// Where it was a tick ago.
    was: Vec3,
}

/// A shape, its paint, and where in her space the shape has its own zero.
pub type Look = (Handle<Mesh>, Handle<Painted>, Vec3);

/// Make one ready.
pub fn make(commands: &mut Commands, looks: Vec<Look>, points: Vec<Vec3>) {
    let middle = points.iter().sum::<Vec3>() / points.len().max(1) as f32;
    // A little smaller than it looks, or the pieces throw each other apart in the first moment.
    let Some(shape) = super::ship_shape::whole(points.into_iter().map(|p| (p - middle) * 0.85)) else { return };
    for (mesh, paint, _) in &looks {
        once(commands, mesh.clone(), paint.clone());
    }
    let piece = commands.spawn(((InArea, Layer::Boats), Name::new("Ship_Piece"), Piece { middle, shape, left: 0.0, was: Vec3::ZERO }, Transform::from_xyz(0.0, NOWHERE, 0.0), Visibility::Hidden)).id();
    for (mesh, paint, off) in looks {
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::from_translation(off - middle), NotShadowCaster, ChildOf(piece)));
    }
}

/// The light of the blast, and what goes on smoking where it was.
#[derive(Resource, Default)]
pub struct Embers {
    at: Vec3,
    left: f32,
    puff: f32,
    count: u32,
}

#[derive(Component)]
pub struct Flash;

pub fn flash(commands: &mut Commands) {
    commands.spawn(((InArea, Layer::Lights), Flash, PointLight { intensity: 0.0, range: 90.0, color: Color::srgb(1.0, 0.62, 0.28), shadow_maps_enabled: false, ..default() }, Transform::from_xyz(0.0, NOWHERE, 0.0), Visibility::Hidden));
}

/// Every tick after she has flown.
#[allow(clippy::too_many_arguments)]
pub fn suffer(
    mut commands: Commands,
    time: Res<Time>,
    mut blows: ParamSet<(MessageReader<Blow>, MessageWriter<Blow>)>,
    owners: Query<&ColliderOf>,
    mut ships: Query<(Entity, &mut Ship, &mut Transform, &mut Visibility), (Without<Piece>, Without<Mark>)>,
    mut marks: Query<(&Mark, &mut Visibility), (Without<Ship>, Without<Piece>, Without<Flash>)>,
    mut aboard: ResMut<Aboard>,
    player: Single<(&mut Motion, &mut MoveMode), With<Player>>,
    (mut fumes, mut bubbles, mut bursts, mut news): (MessageWriter<Fumes>, MessageWriter<Bubbles>, MessageWriter<Burst>, MessageWriter<ShipNews>),
    mut embers: ResMut<Embers>,
    mut pieces: Query<(Entity, &mut Piece, &mut Transform, &mut Visibility), (Without<Ship>, Without<Flash>, Without<Mark>)>,
    mut light: Query<(&mut PointLight, &mut Transform, &mut Visibility), (With<Flash>, Without<Ship>, Without<Piece>, Without<Mark>)>,
    mut things: Query<(&Loose, &ComputedMass, Forces)>,
) {
    let dt = time.delta_secs();
    let dealt: Vec<Blow> = blows.p0().read().filter(|b| !matches!(b.by, By::Ship | By::Blast)).copied().collect();
    let (mut motion, mut mode) = player.into_inner();
    for (me, mut ship, mut at, mut seen) in &mut ships {
        let ship = &mut *ship;
        let (place, turn) = (ship.craft.pos, ship.craft.attitude());
        for blow in &dealt {
            let on_her = blow.on.is_some_and(|on| on == me || owners.get(on).is_ok_and(|c| c.body == me)) || blow.on.is_none() && blow.at.distance(place) < blow.wide + 2.0;
            if on_her {
                ship.hurts.push((blow.push.length() / WEIGHS, turn.inverse() * (blow.at - place)));
            }
        }
        let (before, mut hits) = (ship.wreck.told(), Vec::new());
        for (hard, on) in std::mem::take(&mut ship.hurts) {
            let side = on.x;
            if ship.wreck.take(hard, side) {
                hits.push(on);
                news.write(ShipNews { at: place, what: Told::Hit(hard) });
                bursts.write(Burst { at: place + turn * Vec3::new(side.clamp(-1.2, 1.2), 0.5, 0.0), sparks: (hard * 1.5) as u32 + 8 });
            }
        }
        let home = ship.craft.footing == Footing::Ground && ship.craft.power < 0.02 && place.distance(ship.stands.pos) < 10.0;
        let told = ship.wreck.step(home, dt);
        if let Some(stage) = told.stage {
            news.write(ShipNews { at: place, what: Told::Now(stage) });
        }
        let stage = ship.wreck.stage();
        if !hits.is_empty() || told.stage.is_some() {
            // In the order they were made, whatever order they are kept in.
            let mut on_her: Vec<_> = marks.iter_mut().collect();
            on_her.sort_by(|a, b| a.0.0.to_array().partial_cmp(&b.0.0.to_array()).unwrap_or(std::cmp::Ordering::Equal));
            let places: Vec<Vec3> = on_her.iter().map(|m| m.0.0).collect();
            let shown = on_her.iter().map(|m| *m.1 != Visibility::Hidden).collect();
            for ((_, seen), show) in on_her.iter_mut().zip(marked(&places, shown, &hits, stage, stage < before || stage == Stage::Gone, ship.wreck.side)) {
                seen.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        let below = ship.craft.footing == Footing::Under;
        let pod = place + turn * (POD * Vec3::new(ship.wreck.side, 1.0, 1.0));
        if told.cough {
            ship.craft.power *= 0.45;
            ship.shaken = ship.shaken.max(0.25);
            news.write(ShipNews { at: pod, what: Told::Cough });
        }
        embers.puff -= dt;
        if embers.puff <= 0.0 && (Stage::Smoking..=Stage::Lost).contains(&stage) {
            embers.puff = if stage == Stage::Smoking { 0.14 } else { 0.07 };
            let push = ship.craft.vel * 0.5 + Vec3::Y * 1.2;
            if below {
                bubbles.write(Bubbles { at: pod, push, count: 3, wide: 0.3 });
            } else {
                fumes.write(Fumes { at: pod, push, count: if told.cough { 6 } else { 1 }, wide: 0.2, size: 0.28, fire: false });
                if stage >= Stage::Burning {
                    fumes.write(Fumes { at: pod, push, count: 2, wide: 0.25, size: if stage == Stage::Lost { 0.42 } else { 0.28 }, fire: true });
                }
            }
        }
        if told.blast {
            news.write(ShipNews { at: place, what: Told::Blast });
            blows.p1().write(Blow { at: place, push: Vec3::Y * 60_000.0, wide: 9.0, by: By::Blast, on: None });
            let up = Vec3::Y * 4.5 + ship.craft.vel * 0.25;
            if below {
                bubbles.write(Bubbles { at: place, push: Vec3::Y * 2.0, count: 160, wide: 2.2 });
            } else {
                fumes.write(Fumes { at: place + Vec3::Y, push: up, count: 70, wide: 2.0, size: 1.1, fire: true });
                fumes.write(Fumes { at: place + Vec3::Y * 1.5, push: up * 0.8, count: 45, wide: 2.2, size: 1.0, fire: false });
                bursts.write(Burst { at: place + Vec3::Y, sparks: 90 });
            }
            *embers = Embers { at: place, left: if below { 0.0 } else { SMOKES }, puff: 0.0, count: embers.count };
            for (mut lamp, mut lies, mut lit) in &mut light {
                lamp.intensity = 60_000_000.0;
                lies.translation = place + Vec3::Y * 2.0;
                *lit = Visibility::Inherited;
            }
            // Whoever is thrown out gets none of it in the face: on their side nothing flies.
            let clear = if aboard.on(me) { (turn * Vec3::NEG_X * ship.wreck.side).with_y(0.0).normalize_or(Vec3::X) } else { Vec3::ZERO };
            for (i, (entity, mut piece, mut lies, mut shown)) in pieces.iter_mut().enumerate() {
                let r = |k: u32| pseudo_rand(embers.count.wrapping_mul(97) + i as u32 * 13 + k) - 0.5;
                piece.left = LIES;
                *lies = Transform { translation: place + turn * piece.middle, rotation: turn, scale: Vec3::ONE };
                *shown = Visibility::Inherited;
                let out = turn * piece.middle.normalize_or(Vec3::Y);
                let mut way = ship.craft.vel * 0.45 + out * (5.0 + 5.0 * (r(0) + 0.5)) + Vec3::Y * (5.0 + 6.0 * (r(1) + 0.5));
                way -= clear * (way.dot(clear).max(0.0) * 1.4 + 2.5);
                // Out of the middle of her: on her back, or with a wing in the sand, some of her was under the ground already.
                piece.was = place + Vec3::Y;
                fling(&mut commands, entity, &piece.shape, way, Vec3::new(r(2), r(3), r(4)) * 9.0);
            }
            for (_, mass, mut thing) in &mut things {
                let off = thing.position() - place;
                let near = 1.0 - off.length() / 11.0;
                if near > 0.0 {
                    let push = (off.normalize_or(Vec3::Y) + Vec3::Y * 0.5) * mass.value() * 7.0 * near;
                    thing.apply_linear_impulse(push);
                }
            }
            if aboard.on(me) {
                // Thrown clear, out over the side that is whole. Nobody dies of it.
                *aboard = default();
                *mode = MoveMode::Walk;
                let side = clear;
                *motion = Motion::standing_at(place + side * 4.5 + Vec3::Y * 1.8);
                motion.vel = side * 8.0 + ship.craft.vel.with_y(0.0) * 0.3 + Vec3::Y * 7.5;
                motion.flung = true;
            }
            *seen = Visibility::Hidden;
            ship.craft = Craft::resting(Vec3::new(place.x, NOWHERE, place.z), ship.craft.heading);
            at.translation = ship.craft.pos;
        }
        // Where she is about to stand no wreck lies in the way: it is gone just before.
        let soon = ship.wreck.returns();
        if told.back || (soon > 0.0 && soon < CLEARS) {
            for (entity, mut piece, mut lies, _) in &mut pieces {
                if piece.left > 0.0 && lies.translation.distance(ship.stands.pos) < 14.0 {
                    // Awake, or what it leans on is not told that it dwindles.
                    commands.entity(entity).remove::<Sleeping>();
                    lies.scale = Vec3::splat((soon / CLEARS).clamp(0.02, 1.0));
                    if soon < 0.1 {
                        piece.left = piece.left.min(0.001);
                    }
                }
            }
        }
        if told.back {
            ship.craft = ship.stands;
            *at = Transform::from_translation(ship.craft.pos).with_rotation(ship.craft.attitude());
            *seen = Visibility::Inherited;
        }
    }
    if embers.left > 0.0 {
        // Over the place stands a column that thins out.
        embers.left -= dt;
        let much = embers.left / SMOKES;
        if embers.puff <= 0.0 {
            embers.puff = 0.10 + 0.20 * (1.0 - much);
            embers.count = embers.count.wrapping_add(1);
            fumes.write(Fumes { at: embers.at + Vec3::Y * 0.4, push: Vec3::Y * 2.2, count: 1, wide: 0.8, size: 0.6, fire: false });
            if much > 0.7 {
                fumes.write(Fumes { at: embers.at, push: Vec3::Y * 1.2, count: 2, wide: 1.0, size: 0.45, fire: true });
            }
        }
    }
    for (mut lamp, _, mut lit) in &mut light {
        if lamp.intensity > 0.0 {
            lamp.intensity *= (-7.0 * dt).exp();
            if lamp.intensity < 5_000.0 {
                lamp.intensity = 0.0;
                *lit = Visibility::Hidden;
            }
        }
    }
    for (entity, mut piece, mut lies, mut shown) in &mut pieces {
        if piece.left > 0.0 {
            piece.left -= dt;
            if piece.left <= 0.0 {
                // Nothing of it stays that costs anything.
                *shown = Visibility::Hidden;
                lies.translation = Vec3::Y * NOWHERE;
                set_aside(&mut commands, entity);
            }
        }
    }
}

/// Off it goes, whether it hung ready or lies asleep somewhere from the last time.
fn fling(commands: &mut Commands, piece: Entity, shape: &Collider, way: Vec3, spin: Vec3) {
    commands.entity(piece).remove::<Sleeping>().insert((
        RigidBody::Dynamic,
        shape.clone(),
        CollisionLayers::new(LOOSE, LayerMask::DEFAULT),
        ColliderDensity(120.0),
        (LinearDamping(0.25), AngularDamping(1.2), Friction::new(0.7)),
        LinearVelocity(way),
        AngularVelocity(spin),
        TransformInterpolation,
    ));
}

/// Ground is a shell, and a piece torn off at full speed goes further in a tick than it is thick: whatever passes with its middle
/// through something fixed is put back on the side it came from, and goes no further that way.
pub fn stay_above(
    space: SpatialQuery,
    fixed: Query<&RigidBody>,
    owners: Query<&ColliderOf>,
    mut pieces: Query<(&mut Piece, &mut Transform, &mut LinearVelocity), Without<Sleeping>>,
) {
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    let still = |e: Entity| fixed.get(owners.get(e).map_or(e, |o| o.body)).is_ok_and(|b| b.is_static());
    for (mut piece, mut at, mut speed) in &mut pieces {
        if piece.left <= 0.0 {
            continue;
        }
        let was = std::mem::replace(&mut piece.was, at.translation);
        let Ok((way, far)) = Dir3::new_and_length(at.translation - was) else { continue };
        // The first it meets, so the uppermost where two lie under one another.
        let Some(hit) = space.cast_ray_predicate(was, way, far, true, &solid, &still).filter(|h| h.distance > 0.0) else { continue };
        let up = if hit.normal.dot(*way) > 0.0 { -hit.normal } else { hit.normal };
        at.translation = was + *way * hit.distance + up * 0.08;
        piece.was = at.translation;
        let into = speed.0.dot(up).min(0.0);
        speed.0 -= up * into;
    }
}

/// It lies about no longer. Body and shape stay on it, touching nothing: taken off one that sleeps among others, the physics
/// loses count of who touches whom and stops the game.
fn set_aside(commands: &mut Commands, piece: Entity) {
    commands
        .entity(piece)
        .insert((RigidBody::Kinematic, CollisionLayers::NONE, LinearVelocity::ZERO, AngularVelocity::ZERO))
        .remove::<(Sleeping, TransformInterpolation)>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::motion::tests::world;

    /// Two of its queries reaching for the same thing would stop the game as it begins.
    #[test]
    fn what_wrecks_her_can_begin() {
        let _ = IntoSystem::into_system(suffer).initialize(&mut World::new());
        let _ = IntoSystem::into_system(show_once).initialize(&mut World::new());
        let _ = IntoSystem::into_system(stay_above).initialize(&mut World::new());
    }

    /// How many of eight thin pieces end up under the ground, from a crash at full dash, 220 km/h, steeply down. The ground is a
    /// shell, and a metre under it lies another, as near the cove.
    fn lost_in_the_ground(kept: bool) -> usize {
        let sheet = |y: f32| {
            let c = |x: f32, z: f32| Vec3::new(x * 150.0, y, z * 150.0);
            (Collider::trimesh(vec![c(-1.0, -1.0), c(-1.0, 1.0), c(1.0, 1.0), c(1.0, -1.0)], vec![[0, 1, 2], [0, 2, 3]]), Transform::default())
        };
        let mut app = world([sheet(4.0), sheet(3.0)]);
        app.add_systems(FixedUpdate, stay_above.run_if(move || kept));
        let vel = Vec3::new(0.7, -0.7, 0.1).normalize() * 220.0 / 3.6;
        let pieces: Vec<Entity> = (0..8)
            .map(|i| {
                let i = i as f32;
                // From a hand under the ground to a metre and a half above it.
                let from = Vec3::new((i % 3.0) * 1.6 - 1.6, 3.8 + i * 0.22, (i * 0.37).sin() * 3.0);
                let shape = Collider::cuboid(1.9, 0.22, 1.3);
                let piece = Piece { middle: Vec3::ZERO, shape: shape.clone(), left: LIES, was: Vec3::new(0.0, 5.0, 0.0) };
                let id = app.world_mut().spawn((piece, Transform::from_translation(from))).id();
                fling(&mut app.world_mut().commands(), id, &shape, vel * 0.45 + Vec3::Y * 2.0, Vec3::new(i - 4.0, 2.0, 4.0 - i));
                id
            })
            .collect();
        app.world_mut().flush();
        (0..64 * 12).for_each(|_| app.update());
        let ends: Vec<f32> = pieces.iter().map(|p| app.world().get::<Transform>(*p).unwrap().translation.y).collect();
        println!("kept {kept}: {ends:?}");
        assert!(ends.iter().all(|y| *y < 6.0), "none hangs in the air: {ends:?}");
        ends.iter().filter(|y| **y < 4.0).count()
    }

    #[test]
    fn none_goes_through_the_ground_at_full_dash() {
        assert!(lost_in_the_ground(false) > 0, "then it tries nothing");
        assert_eq!(lost_in_the_ground(true), 0);
    }

    /// They come down in a heap, fall asleep, and are cleared away, some first and the rest later; and all that twice, the second
    /// time out of their sleep.
    #[test]
    fn a_heap_of_sleeping_pieces_is_cleared_away_and_used_again() {
        /// Down they come, or away they go: in the physics' own tick, as `suffer` does it.
        #[derive(Resource, Default)]
        struct Asked(Vec<(Entity, Option<Vec3>)>);
        let mut app = world([]);
        app.init_resource::<Asked>().add_systems(FixedUpdate, |mut commands: Commands, mut asked: ResMut<Asked>, mut places: Query<&mut Transform>| {
            for (piece, to) in std::mem::take(&mut asked.0) {
                *places.get_mut(piece).unwrap() = Transform::from_translation(to.unwrap_or(Vec3::Y * NOWHERE));
                if to.is_some() {
                    commands.entity(piece).remove::<Sleeping>().insert((
                        (RigidBody::Dynamic, Collider::cuboid(1.4, 0.5, 2.2), CollisionLayers::new(LOOSE, LayerMask::ALL), ColliderDensity(120.0)),
                        (LinearDamping(0.25), AngularDamping(1.2), Friction::new(0.7), LinearVelocity::ZERO, AngularVelocity(Vec3::ONE)),
                        TransformInterpolation,
                    ));
                } else {
                    set_aside(&mut commands, piece);
                }
            }
        });
        let pieces: Vec<Entity> = (0..8).map(|_| app.world_mut().spawn(Transform::from_xyz(0.0, NOWHERE, 0.0)).id()).collect();
        let sleeping = |app: &mut App| pieces.iter().filter(|p| app.world().get::<Sleeping>(**p).is_some()).count();
        for round in 0..3 {
            let falls = |i: usize| Vec3::new((i % 3) as f32 * 0.7, 1.0 + i as f32 * 0.8, (i % 2) as f32 * 0.6);
            app.world_mut().resource_mut::<Asked>().0 = pieces.iter().enumerate().map(|(i, p)| (*p, Some(falls(i)))).collect();
            (0..64).for_each(|_| app.update());
            let mut ticks = 0;
            while sleeping(&mut app) < pieces.len() && ticks < 64 * 40 {
                app.update();
                ticks += 1;
            }
            println!("round {round}: {} asleep after {ticks} ticks", sleeping(&mut app));
            assert_eq!(sleeping(&mut app), pieces.len(), "round {round}: not all asleep");
            if round == 1 {
                // Blown up again while they still lie there.
                continue;
            }
            for some in [&pieces[2..5], &pieces[..2], &pieces[5..]] {
                app.world_mut().resource_mut::<Asked>().0 = some.iter().map(|p| (*p, None)).collect();
                (0..40).for_each(|_| app.update());
            }
            let low: Vec<f32> = pieces.iter().map(|p| app.world().get::<Transform>(*p).unwrap().translation.y).collect();
            assert!(low.iter().all(|y| (y - NOWHERE).abs() < 1.0), "they stay where they are put: {low:?}");
        }
    }

    #[test]
    fn a_blow_marks_the_place_it_hit_and_mending_takes_marks_away() {
        let marks: Vec<Vec3> = SPOTS.iter().map(|(from, way)| *from + *way * if way.y < 0.0 { 2.4 } else { 3.0 }).collect();
        let count = |s: &[bool]| s.iter().filter(|x| **x).count();
        let tail = marked(&marks, vec![false; MARKS], &[Vec3::new(-1.0, 1.0, 3.2)], Stage::Scarred, false, -1.0);
        assert!(tail[7] && tail[5] && count(&tail) == 2, "{tail:?}");
        let more = marked(&marks, tail.clone(), &[], Stage::Smoking, false, -1.0);
        assert!(count(&more) == 4 && more[7]);
        // Not worse by a stage, and yet one more to see.
        assert_eq!(count(&marked(&marks, more.clone(), &[Vec3::NEG_Z * 3.0], Stage::Smoking, false, 1.0)), 5);
        assert_eq!(count(&marked(&marks, vec![true; MARKS], &[Vec3::ZERO], Stage::Lost, false, 1.0)), MARKS);
        assert_eq!(count(&marked(&marks, more.clone(), &[], Stage::Scarred, true, 1.0)), 2);
        assert_eq!(count(&marked(&marks, more, &[], Stage::Whole, true, 1.0)), 0);
        assert!(marked(&[], vec![], &[Vec3::ZERO], Stage::Lost, false, 1.0).is_empty());
    }

    #[test]
    fn a_mark_lies_on_the_skin_that_faces_out() {
        // Two walls of a box, one behind the other, and both faces of a third in between that is seen from its edge.
        let wall = |x: f32, face: f32| -> Skin {
            let c = |y: f32, z: f32| (Vec3::new(x, y, z), Vec3::X * face);
            let (a, b, d, e) = (c(-1.0, -4.5), c(2.0, -4.5), c(2.0, 4.5), c(-1.0, 4.5));
            if face > 0.0 { vec![[a, b, d], [a, d, e]] } else { vec![[a, d, b], [a, e, d]] }
        };
        let box_: Skin = [wall(1.0, 1.0), wall(-1.0, -1.0)].concat();
        let (at, mesh) = mark(&box_, 0, 0.004).expect("no mark at the bow");
        assert!((at.x - 1.0).abs() < 1e-4, "{at}");
        let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert!(places.len() == 6 && places.iter().all(|p| (p[0] - 1.004).abs() < 1e-4), "{places:?}");
        assert!((mark(&box_, 1, 0.0).unwrap().0.x + 1.0).abs() < 1e-4);
        // Nothing over the wings.
        assert!(mark(&box_, 4, 0.0).is_none());
    }

    #[test]
    fn every_triangle_goes_with_one_piece_and_none_is_lost() {
        // A grid as wide and long as she is.
        let at = |i: usize, j: usize| [i as f32 * 0.25 - 2.75, 0.5, j as f32 * 0.25 - 4.5];
        let (wide, long) = (23, 37);
        let places: Vec<[f32; 3]> = (0..wide).flat_map(|i| (0..long).map(move |j| at(i, j))).collect();
        let mut corners = Vec::new();
        for i in 0..wide - 1 {
            for j in 0..long - 1 {
                let k = (i * long + j) as u32;
                corners.extend([k, k + 1, k + long as u32, k + 1, k + 1 + long as u32, k + long as u32]);
            }
        }
        let all = corners.len();
        let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places).with_inserted_indices(bevy::mesh::Indices::U32(corners));
        let pieces: Vec<_> = (0..CUT).map(|p| cut(&mesh, p).expect("an empty piece")).collect();
        assert_eq!(pieces.iter().map(|(m, _)| m.indices().unwrap().len()).sum::<usize>(), all);
        assert!(pieces.iter().all(|(_, points)| points.len() > 60));
    }
}
