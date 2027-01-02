//! Ladders and ropes to climb by one's own keys (switch `climbs`): whoever stands one up puts a `Climb` on it, and the rest is
//! `moves.rs`. Looked up anew in every tick, so nobody hangs on to one that has gone, and a shift of the world moves both alike.

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

use super::input::PlayerIntent;
use super::motion::{LOOSE, Motion, TRUNK};
use crate::switches::Switches;
use crate::world::loose::{Grasp, Hands, Loose};

/// Something to climb, in the space of the entity it is on; `Near` has it in the world's.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Climb {
    pub foot: Vec3,
    /// Of a ladder as high as the floor one gets off on, or there is no getting off.
    pub top: Vec3,
    /// Level, from whoever climbs towards the ladder; zero for a rope, which has no front.
    pub into: Vec3,
    /// From one rung to the next. On a rope, from hand to hand.
    pub rung: f32,
}

impl Climb {
    pub fn rope(&self) -> bool {
        self.into == Vec3::ZERO
    }

    /// Where it is at that height.
    pub fn at(&self, y: f32) -> Vec3 {
        let high = (self.top.y - self.foot.y).max(0.01);
        self.foot.lerp(self.top, ((y - self.foot.y) / high).clamp(0.0, 1.0))
    }

    fn placed(&self, by: &GlobalTransform) -> Self {
        let into = (by.affine().transform_vector3(self.into)).with_y(0.0).normalize_or_zero();
        Self { foot: by.transform_point(self.foot), top: by.transform_point(self.top), into, rung: self.rung }
    }

    fn off(&self, p: Vec3) -> f32 {
        self.at(p.y).distance(p)
    }
}

/// A cable to slide along by the hands, from one end to the other (switch `zip_lines`), in the space of the entity it is on.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Cable(pub [Vec3; 2]);

impl Cable {
    pub fn long(&self) -> f32 {
        self.0[0].distance(self.0[1])
    }

    /// Which way it goes, from the first end to the second.
    pub fn along(&self) -> Vec3 {
        (self.0[1] - self.0[0]).normalize_or(Vec3::X)
    }

    /// How far from the first end its nearest place to that one is.
    pub fn nearest(&self, p: Vec3) -> f32 {
        (p - self.0[0]).dot(self.along()).clamp(0.0, self.long())
    }

    pub fn at(&self, far: f32) -> Vec3 {
        self.0[0] + self.along() * far
    }

    fn off(&self, p: Vec3) -> f32 {
        self.at(self.nearest(p)).distance(p)
    }
}

/// The nearest within a step or two, as it stands in the world now; and whether one has a thing in the arms, so that both hands are
/// not free to hold on to an edge. What has its place on the back is put there meanwhile (`in_hand.rs`). Last:
/// whether what one goes at may be gone up like a wall (switch `wall_climb`): nothing that moves, such as the ship, and no trunk.
#[derive(Resource, Default)]
pub struct Near(pub Option<Climb>, pub Option<Cable>, pub bool, pub bool);

const LOOKS: f32 = 3.0;

/// Nobody climbs with a crate in both arms; with a lantern in one hand they do.
pub fn look(
    (switches, hands): (Res<Switches>, Res<Hands>),
    me: Single<(Entity, &Motion)>,
    things: Query<(&Loose, Option<&Grasp>)>,
    all: Query<(Entity, &Climb)>,
    cables: Query<(Entity, &Cable)>,
    places: TransformHelper,
    (space, intent, parts, bodies, layers): (SpatialQuery, Res<PlayerIntent>, Query<&ColliderOf>, Query<&RigidBody>, Query<&CollisionLayers>),
    mut near: ResMut<Near>,
) {
    let (one, me) = *me;
    let free = !hands.0.and_then(|h| things.get(h).ok()).is_some_and(|(thing, grasp)| thing.fills_both_arms(grasp.copied().unwrap_or_default()));
    // A lantern goes on the belt meanwhile (`on_the_hook` in loose.rs).
    near.2 = hands.0.is_some_and(|h| !things.get(h).is_ok_and(|(_, grasp)| grasp.is_some_and(|g| g.hangs)));
    near.3 = switches.on("wall_climb")
        && me.ground.is_none()
        && Dir3::new(intent.walk_direction()).is_ok_and(|way| {
            let hit = space.cast_ray(me.pos.real(), way, 1.2, true, &SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([one]));
            hit.is_none_or(|h| {
                let body = parts.get(h.entity).map_or(h.entity, |c| c.body);
                bodies.get(body).map_or(true, |b| b.is_static()) && !layers.get(h.entity).is_ok_and(|l| l.memberships.has_all(TRUNK))
            })
        });
    near.0 = all
        .iter()
        .filter(|_| free && switches.on("climbs"))
        .filter_map(|(it, climb)| Some(climb.placed(&places.compute_global_transform(it).ok()?)))
        .map(|climb| (climb.off(me.pos), climb))
        .filter(|(off, _)| *off < LOOKS)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, climb)| climb);
    near.1 = cables
        .iter()
        .filter(|_| free && switches.on("zip_lines"))
        .filter_map(|(it, cable)| places.compute_global_transform(it).ok().map(|by| Cable(cable.0.map(|end| by.transform_point(end)))))
        .map(|cable| (cable.off(me.pos + Vec3::Y), cable))
        .filter(|(off, _)| *off < LOOKS)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, cable)| cable);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::motion::{body_collider, tests::{block, world}};
    use bevy::ecs::system::RunSystemOnce;

    /// Whoever asks has a body of their own in the middle of it all, and that is none of the walls.
    #[test]
    fn what_stands_firm_is_gone_up_and_what_moves_is_not() {
        for (body, goes) in [(RigidBody::Static, true), (RigidBody::Kinematic, false)] {
            let mut app = world(vec![]);
            let (shape, at) = block(Vec3::new(6.0, 6.0, 1.0), Vec3::new(0.0, 3.0, -1.2));
            app.world_mut().spawn((body, shape, at));
            let me = Motion::standing_at(Vec3::Y * 0.6);
            app.world_mut().spawn((me, RigidBody::Kinematic, body_collider(), Transform::from_translation(me.pos)));
            app.insert_resource(Switches::with(&["wall_climb"])).init_resource::<Hands>().init_resource::<Near>();
            app.insert_resource(PlayerIntent { travel: Vec3::Z, ..default() });
            (0..3).for_each(|_| app.update());
            app.world_mut().run_system_once(look).unwrap();
            assert_eq!(app.world().resource::<Near>().3, goes, "{body:?}");
        }
    }
}
