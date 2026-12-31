//! Loose things as they are heard: struck, dragged over the ground, rolled. What the physics finds where they touch becomes
//! `crate::rings::Touch`; each then rings by what it is made of. Switch `things_ring`; without it they only knock, in `hearing.rs`.

use avian3d::prelude::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::hearing::GroundMap;
use super::loose::{Hands, Loose};
use super::real_space::Sounded;
use super::water::Sea;
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::rings::{Stuff, Touch};
use crate::switches::Switches;

/// Metres from the ear within which it is looked at, and so many things at most: the nearest.
const HEARD: f32 = 22.0;
const MOST: usize = 6;
/// Metres a second below which nothing is heard: things that come to rest creep.
const CREEPS: f32 = 0.08;
/// Metres a second lost at once that count as a blow, and what is a hard one.
const JOLT: (f32, f32) = (0.7, 6.0);

pub(super) fn on(switches: &Switches) -> bool {
    switches.on("things_ring")
}

/// How fast it slips over what it touches, and how fast it rolls there. `arm`: from its middle to where it touches.
fn moves(vel: Vec3, turns: Vec3, arm: Vec3, normal: Vec3, other: Vec3) -> (f32, f32) {
    let along = |v: Vec3| v - normal * v.dot(normal);
    let (slips, goes) = (along(vel + turns.cross(arm) - other).length(), along(vel - other).length());
    let over = |v: f32| if v < CREEPS { 0.0 } else { v };
    (over(slips), over((goes - slips).max(0.0)))
}

/// Heavy things are heard more than light ones.
fn weighs(mass: f32) -> f32 {
    (mass / 15.0).max(0.0).powf(0.25).clamp(0.3, 1.5)
}

#[derive(Default)]
pub(super) struct Known {
    vel: Vec3,
    sounds: bool,
}

/// Whether anything is awake near the ear, and once more after that: then the last of them is told that it is over.
pub(super) fn near(ear: Single<&Transform, With<PlayerCamera>>, awake: Query<&Transform, (With<Loose>, Without<Sleeping>, Without<RigidBodyDisabled>)>, mut was: Local<bool>) -> bool {
    let now = awake.iter().any(|at| at.translation.distance_squared(ear.translation) < HEARD * HEARD);
    std::mem::replace(&mut *was, now) || now
}

pub(super) fn rubs(
    ear: Single<&Transform, With<PlayerCamera>>,
    (switches, hands, map): (Res<Switches>, Res<Hands>, Res<GroundMap>),
    water: Sea,
    touching: Collisions,
    things: Query<(Entity, &Loose, &Transform, &LinearVelocity, &AngularVelocity, &ComputedMass, &RigidBodyColliders, Option<&Name>, Option<&super::breaking::Piece>), (Without<Sleeping>, Without<RigidBodyDisabled>)>,
    others: Query<(&LinearVelocity, &AngularVelocity, &Transform)>,
    owners: Query<&ColliderOf>,
    names: Query<&Name>,
    mut before: Local<HashMap<Entity, Known>>,
    (mut ui, mut seen): (MessageWriter<ToUi>, MessageWriter<Sounded>),
) {
    let mut was = std::mem::take(&mut *before);
    if !on(&switches) {
        return;
    }
    // The two largest boards are bodies like any other: with the shards their first fall is heard too.
    let lands = super::broken::land(&switches);
    let mut near: Vec<_> = things.iter().filter(|t| t.2.translation.distance(ear.translation) < HEARD && (lands || !t.8.is_some_and(|p| p.hushed()))).collect();
    near.sort_by(|a, b| a.2.translation.distance_squared(ear.translation).total_cmp(&b.2.translation.distance_squared(ear.translation)));
    near.truncate(MOST);
    for (thing, loose, at, vel, turns, mass, parts, name, _) in near {
        let middle = at.translation + at.rotation * loose.middle();
        let old = was.remove(&thing);
        let sounded = old.as_ref().is_some_and(|o| o.sounds);
        let jolt = old.map_or(0.0, |o| if vel.length() > o.vel.length() { 0.0 } else { (o.vel - vel.0).length() });
        let wet = water.here(middle).is_some_and(|(_, level)| middle.y < level);
        let (mut slips, mut rolls, mut deaf, mut points) = (0.0, 0.0, 0f32, 0.0);
        if !wet {
            for part in parts.iter() {
                for pair in touching.collisions_with(part).filter(|p| p.is_touching()) {
                    let other = if pair.collider1 == part { pair.collider2 } else { pair.collider1 };
                    let body = owners.get(other).map_or(other, |o| o.body);
                    if names.get(body).is_ok_and(|n| n.as_str() == "Ground") {
                        // Dry sand swallows nearly all, turf half.
                        let c = map.at(middle).unwrap_or(Vec4::X);
                        deaf = deaf.max((c.x + 0.6 * c.y).clamp(0.0, 1.0));
                    }
                    for m in &pair.manifolds {
                        for p in &m.points {
                            let theirs = others.get(body).map_or(Vec3::ZERO, |(v, w, t)| v.0 + w.0.cross(p.point - t.translation));
                            let (s, r) = moves(vel.0, turns.0, p.point - middle, m.normal, theirs);
                            (slips, rolls, points) = (slips + s, rolls + r, points + 1.0);
                        }
                    }
                }
            }
        }
        if points > 0.0 {
            (slips, rolls) = (slips / points, rolls / points);
        }
        // What one holds against a wall does not scrape along with every step.
        if hands.0 == Some(thing) {
            (slips, rolls) = (0.0, 0.0);
        }
        let heavy = weighs(mass.value());
        let blow = if wet || jolt < JOLT.0 { 0.0 } else { (jolt / JOLT.1 * heavy).min(1.0) };
        let sounds = slips > 0.0 || rolls > 0.0;
        before.insert(thing, Known { vel: vel.0, sounds });
        if blow > 0.0 {
            seen.write(Sounded { what: "knock", at: middle, loud: blow });
        }
        // Once more when it ends, so that it is told so.
        if sounds || blow > 0.0 || sounded {
            ui.write(ToUi::Touch(Touch {
                id: thing.to_bits(),
                stuff: name.map_or(Stuff::Wood, |n| Stuff::of(n)),
                size: loose.half().max_element(),
                off: (middle - ear.translation).to_array(),
                blow,
                slips,
                rolls,
                turns: turns.length() / std::f32::consts::TAU,
                press: heavy,
                deaf,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_rolls_and_a_sledge_slips() {
        let (vel, arm) = (Vec3::X * 2.0, Vec3::NEG_Y * 0.4);
        // Forward along x with the ground below: it turns about -z.
        let (slips, rolls) = moves(vel, Vec3::NEG_Z * 5.0, arm, Vec3::Y, Vec3::ZERO);
        assert!(slips == 0.0 && (rolls - 2.0).abs() < 1e-4, "{slips} {rolls}");
        assert_eq!(moves(vel, Vec3::ZERO, arm, Vec3::Y, Vec3::ZERO), (2.0, 0.0));
        // Spinning on the spot it only slips.
        let (slips, rolls) = moves(Vec3::ZERO, Vec3::NEG_Z * 5.0, arm, Vec3::Y, Vec3::ZERO);
        assert!((slips - 2.0).abs() < 1e-4 && rolls == 0.0);
        // Falling, creeping, or carried along by a boat, nothing is heard.
        assert_eq!(moves(Vec3::NEG_Y * 5.0, Vec3::ZERO, arm, Vec3::Y, Vec3::ZERO), (0.0, 0.0));
        assert_eq!(moves(Vec3::X * 0.05, Vec3::ZERO, arm, Vec3::Y, Vec3::ZERO), (0.0, 0.0));
        assert_eq!(moves(vel, Vec3::ZERO, arm, Vec3::Y, vel), (0.0, 0.0));
    }

    /// It works while something near is awake, and one picture longer.
    #[test]
    fn nothing_is_done_while_all_sleeps() {
        #[derive(Resource, Default)]
        struct Ran(u32);
        let mut app = App::new();
        app.init_resource::<Ran>().add_systems(Update, (|mut ran: ResMut<Ran>| ran.0 += 1).run_if(near));
        app.world_mut().spawn((PlayerCamera::default(), Transform::default()));
        let thing = app.world_mut().spawn((Loose::of_nothing(), Transform::from_xyz(5.0, 0.0, 0.0), Sleeping)).id();
        let mut ran = |app: &mut App| { app.update(); std::mem::take(&mut app.world_mut().resource_mut::<Ran>().0) };
        assert_eq!(ran(&mut app), 0);
        app.world_mut().entity_mut(thing).remove::<Sleeping>();
        assert_eq!([ran(&mut app), ran(&mut app)], [1, 1]);
        app.world_mut().entity_mut(thing).get_mut::<Transform>().unwrap().translation.x = HEARD + 1.0;
        assert_eq!([ran(&mut app), ran(&mut app), ran(&mut app)], [1, 0, 0]);
    }

    #[test]
    fn a_barrel_weighs_more_than_a_mug() {
        assert!(weighs(40.0) > 2.0 * weighs(0.3) && weighs(1e6) <= 1.5 && weighs(0.0) >= 0.3);
    }
}
