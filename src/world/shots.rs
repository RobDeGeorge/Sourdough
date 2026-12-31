//! What flies slowly enough to be seen and dodged: a robot's bolt today; a fireball, a spike of ice or whatever is thrown are
//! further lines of `SHOTS`. Belongs to the kit: how one looks, flies, hurts and bursts is all data, and whoever shoots says only
//! `kit.fire(...)`. A shot is no body: each picture it looks along the piece it flies, so nothing is too thin for it, and an open
//! portal lets it through.
//!
//! To join: a name in `What`, a line in `SHOTS`. Its speed and harm can be numbers of `assets/feel.json`, by the names given there.

use avian3d::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::layers::Layer;
use super::see_through::Portals;
use super::{Blow, Burst, By, Ignite, rifle};
use crate::area::InArea;
use crate::feel::Feel;
use crate::health::{Harm, Health, Kind};
use crate::state::AppState;

/// What pulls down whoever walks, too: `player/motion.rs`.
const FALLS: f32 = 14.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    RobotBolt,
}

pub struct Look {
    /// The bright middle and the glow round it: colour, brightness, and how thick, in metres.
    pub core: (LinearRgba, f32, f32),
    pub halo: (LinearRgba, f32, f32),
    /// From end to end; as thick as long is a ball.
    pub long: f32,
    /// Lumens of its own light, in the colour of the glow.
    pub light: f32,
}

pub struct Shot {
    pub what: What,
    pub look: Look,
    /// Metres a second, and the name of that number in feel.json.
    pub speed: (f32, &'static str),
    /// 0 flies straight, 1 falls as a stone does.
    pub falls: f32,
    /// Metres until it is spent.
    pub far: f32,
    /// Of a hundred, for whoever has `Health`, with its name in feel.json.
    pub harm: (f32, &'static str),
    pub kind: Kind,
    pub by: By,
    /// Newton seconds, to what it meets.
    pub push: f32,
    /// It bursts so wide, and hurts and pushes less towards the edge; 0 is only what it meets.
    pub bursts: f32,
    pub burns: bool,
    pub sparks: u32,
    pub flash: f32,
}

const RED: LinearRgba = LinearRgba::rgb(1.0, 0.10, 0.045);

pub const SHOTS: [Shot; 1] = [Shot {
    what: What::RobotBolt,
    look: Look { core: (LinearRgba::rgb(1.0, 0.72, 0.60), 30_000.0, 0.014), halo: (RED, 3_000.0, 0.045), long: 0.7, light: 30_000.0 },
    speed: (22.0, "robots.bolt"),
    falls: 0.0,
    far: 40.0,
    harm: (14.0, "robots.harm"),
    kind: Kind::Shot,
    by: By::Robot,
    // It knocks a bottle down and breaks no barrel.
    push: 5.0,
    bursts: 0.0,
    burns: false,
    sparks: 10,
    flash: 90_000.0,
}];

impl What {
    fn shot(self) -> &'static Shot {
        &SHOTS[SHOTS.iter().position(|s| s.what == self).unwrap_or(0)]
    }
}

impl Shot {
    /// How much of its harm and push somebody so far from the burst gets.
    fn part(&self, far: f32) -> f32 {
        if self.bursts > 0.0 { (1.0 - far / self.bursts).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// What they are drawn with: made once, so that a shot costs no new paint.
#[derive(Resource)]
pub struct Kit {
    rod: Handle<Mesh>,
    /// Middle and glow of each, in the order of `SHOTS`.
    looks: Vec<[Handle<StandardMaterial>; 2]>,
}

#[derive(Component)]
struct Flying {
    shot: &'static Shot,
    vel: Vec3,
    left: f32,
    /// Everything but whoever shot it.
    meets: SpatialQueryFilter,
}

impl Kit {
    /// `meets` leaves out whoever shoots.
    pub fn fire(&self, commands: &mut Commands, feel: &Feel, what: What, from: Vec3, way: Dir3, meets: SpatialQueryFilter) {
        let shot = what.shot();
        let look = &shot.look;
        let Some(paints) = SHOTS.iter().position(|s| s.what == what).and_then(|i| self.looks.get(i)) else { return };
        commands
            .spawn((
                (InArea, Layer::Things),
                Name::new(format!("Shot_{what:?}")),
                Flying { shot, vel: *way * feel.get(shot.speed.1, shot.speed.0), left: shot.far, meets },
                Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Y, *way)),
                Visibility::default(),
                PointLight { color: look.halo.0.into(), intensity: look.light, range: 6.0, radius: 0.05, shadow_maps_enabled: false, ..default() },
            ))
            .with_children(|on| {
                for ((_, _, wide), paint) in [look.core, look.halo].iter().zip(paints) {
                    // The capsule is three high: its middle, and half a ball at each end.
                    on.spawn((Mesh3d(self.rod.clone()), MeshMaterial3d(paint.clone()), Transform::from_scale(Vec3::new(*wide, look.long / 3.0, *wide)), NotShadowCaster));
                }
            });
    }
}

pub struct ShotsPlugin;

impl Plugin for ShotsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Building), kit).add_systems(Update, fly.run_if(in_state(AppState::Playing)));
    }
}

fn kit(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut paints: ResMut<Assets<StandardMaterial>>) {
    let mut paint = |(colour, bright, _): (LinearRgba, f32, f32)| {
        paints.add(StandardMaterial { base_color: Color::BLACK, emissive: colour * bright, emissive_exposure_weight: 1.0, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() })
    };
    let looks = SHOTS.iter().map(|s| [paint(s.look.core), paint(s.look.halo)]).collect();
    commands.insert_resource(Kit { rod: meshes.add(Capsule3d::new(1.0, 1.0)), looks });
}

fn fly(
    mut commands: Commands,
    (time, feel, open): (Res<Time>, Res<Feel>, Res<Portals>),
    space: SpatialQuery,
    bodies: Query<&ColliderOf>,
    living: Query<(Entity, &Transform), (With<Health>, Without<Flying>)>,
    mut flying: Query<(Entity, &mut Flying, &mut Transform)>,
    (mut harms, mut blows, mut bursts, mut ignites): (MessageWriter<Harm>, MessageWriter<Blow>, MessageWriter<Burst>, MessageWriter<Ignite>),
) {
    let dt = time.delta_secs();
    for (one, mut it, mut at) in &mut flying {
        let shot = it.shot;
        it.vel.y -= FALLS * shot.falls * dt;
        let mut goes = (it.vel.length() * dt).min(it.left);
        it.left -= goes;
        // Through a portal and on, but not for ever within one picture.
        for _ in 0..4 {
            let Ok(way) = Dir3::new(it.vel) else { break };
            let hit = space.cast_ray(at.translation, way, goes, true, &it.meets);
            let far = hit.map_or(goes, |h| h.distance);
            if let Some((d, on)) = rifle::enters(&open, at.translation, *way, (far + 0.3).min(goes)) {
                it.vel = on.turns() * it.vel;
                at.translation = on.place(at.translation + *way * d) + it.vel.normalize_or_zero() * 0.02;
                goes = (goes - d).max(0.0);
                continue;
            }
            at.translation += *way * far;
            let Some(hit) = hit else { break };
            it.left = 0.0;
            let body = bodies.get(hit.entity).map_or(hit.entity, |c| c.body);
            let much = feel.get(shot.harm.1, shot.harm.0);
            for (on, place) in &living {
                let part = if on == body { 1.0 } else { shot.part(place.translation.distance(at.translation)) };
                if part > 0.0 {
                    harms.write(Harm { on, much: much * part, kind: shot.kind, from: Some(at.translation - *way) });
                }
            }
            if shot.bursts > 0.0 {
                blows.write(Blow { at: at.translation, push: Vec3::Y * shot.push, wide: shot.bursts, by: shot.by, on: None });
            } else if !living.contains(body) {
                blows.write(Blow { at: at.translation, push: *way * shot.push, wide: 0.1, by: shot.by, on: Some(body) });
            }
            if shot.burns {
                ignites.write(Ignite(body));
            }
            // Nobody is to see sparks fly from their own chest.
            if !living.contains(body) {
                bursts.write(Burst { at: at.translation + hit.normal * 0.03, sparks: shot.sparks });
            }
            rifle::flash(&mut commands, at.translation + hit.normal * 0.1, shot.flash);
            break;
        }
        at.rotation = Quat::from_rotation_arc(Vec3::Y, it.vel.normalize_or(Vec3::Y));
        if it.left <= 0.0 {
            commands.entity(one).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::motion::tests::{TICK, block, world};

    #[test]
    fn each_has_its_line_and_its_numbers_are_in_the_file() {
        let feel = Feel::of_the_file();
        for shot in &SHOTS {
            assert_eq!(shot.what.shot().what, shot.what);
            assert_eq!(feel.came_as(shot.speed.1), Some(shot.speed.0), "{}", shot.speed.1);
            assert_eq!(feel.came_as(shot.harm.1), Some(shot.harm.0), "{}", shot.harm.1);
        }
    }

    /// Fires along +X at somebody ten metres off, with a wall between them or not, and says what harm came of it.
    fn harm(wall: bool, shot: &'static Shot) -> f32 {
        let mut app = world(if wall { vec![block(Vec3::new(0.05, 3.0, 4.0), Vec3::new(5.0, 1.5, 0.0))] } else { vec![] });
        app.add_message::<Harm>().add_message::<Blow>().add_message::<Burst>().add_message::<Ignite>().init_resource::<Portals>().init_resource::<Feel>();
        app.add_systems(Update, fly);
        let at = Transform::from_xyz(10.0, 1.0, 0.0);
        app.world_mut().spawn((Health::default(), RigidBody::Kinematic, Collider::capsule(0.3, 1.15), at));
        app.update();
        app.world_mut().spawn((Flying { shot, vel: Vec3::X * shot.speed.0, left: shot.far, meets: default() }, Transform::from_xyz(0.0, 1.0, 0.0)));
        let mut all = 0.0;
        for _ in 0..(3.0 / TICK.as_secs_f32()) as usize {
            app.update();
            all += app.world_mut().resource_mut::<Messages<Harm>>().drain().map(|h| h.much).sum::<f32>();
        }
        assert_eq!(app.world_mut().query::<&Flying>().iter(app.world()).count(), 0, "it is spent");
        all
    }

    #[test]
    fn it_hits_once_and_not_through_a_wall() {
        assert_eq!(harm(false, &SHOTS[0]), 14.0);
        assert_eq!(harm(true, &SHOTS[0]), 0.0);
    }

    #[test]
    fn a_burst_hurts_less_further_off() {
        let fire = Shot { bursts: 4.0, look: Look { core: SHOTS[0].look.core, halo: SHOTS[0].look.halo, long: 0.3, light: 0.0 }, ..SHOTS_0 };
        assert_eq!((fire.part(0.0), fire.part(2.0), fire.part(5.0)), (1.0, 0.5, 0.0));
        assert_eq!(SHOTS[0].part(0.1), 0.0);
    }

    const SHOTS_0: Shot = {
        let [one] = SHOTS;
        one
    };
}
