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
use crate::player::{MoveMode, Player};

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

/// A piece of her, hidden until she blows up.
#[derive(Component)]
pub struct Piece {
    /// Its middle, in her space.
    middle: Vec3,
    shape: Collider,
    left: f32,
}

/// A shape, its paint, and where in her space the shape has its own zero.
pub type Look = (Handle<Mesh>, Handle<Painted>, Vec3);

/// Make one ready.
pub fn make(commands: &mut Commands, looks: Vec<Look>, points: Vec<Vec3>) {
    let middle = points.iter().sum::<Vec3>() / points.len().max(1) as f32;
    // A little smaller than it looks, or the pieces throw each other apart in the first moment.
    let Some(shape) = super::ship_shape::whole(points.into_iter().map(|p| (p - middle) * 0.85)) else { return };
    let piece = commands.spawn(((InArea, Layer::Boats), Name::new("Ship_Piece"), Piece { middle, shape, left: 0.0 }, Transform::from_xyz(0.0, NOWHERE, 0.0), Visibility::Hidden)).id();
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
    mut ships: Query<(Entity, &mut Ship, &mut Transform, &mut Visibility), Without<Piece>>,
    mut aboard: ResMut<Aboard>,
    player: Single<(&mut Motion, &mut MoveMode), With<Player>>,
    (mut fumes, mut bubbles, mut bursts, mut news): (MessageWriter<Fumes>, MessageWriter<Bubbles>, MessageWriter<Burst>, MessageWriter<ShipNews>),
    mut embers: ResMut<Embers>,
    mut pieces: Query<(Entity, &mut Piece, &mut Transform, &mut Visibility), (Without<Ship>, Without<Flash>)>,
    mut light: Query<(&mut PointLight, &mut Transform, &mut Visibility), (With<Flash>, Without<Ship>, Without<Piece>)>,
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
                ship.hurts.push((blow.push.length() / WEIGHS, (turn.inverse() * (blow.at - place)).x));
            }
        }
        for (hard, side) in std::mem::take(&mut ship.hurts) {
            if ship.wreck.take(hard, side) {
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
                commands.entity(entity).insert((
                    RigidBody::Dynamic,
                    piece.shape.clone(),
                    CollisionLayers::new(LOOSE, LayerMask::DEFAULT),
                    ColliderDensity(120.0),
                    (LinearDamping(0.25), AngularDamping(1.2), Friction::new(0.7)),
                    LinearVelocity(way),
                    AngularVelocity(Vec3::new(r(2), r(3), r(4)) * 9.0),
                    TransformInterpolation,
                ));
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
            for (_, mut piece, mut lies, _) in &mut pieces {
                if piece.left > 0.0 && lies.translation.distance(ship.stands.pos) < 14.0 {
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
                commands.entity(entity).remove::<(RigidBody, Collider, LinearVelocity, AngularVelocity, TransformInterpolation)>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
