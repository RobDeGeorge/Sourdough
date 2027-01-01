//! Ladders and ropes to climb by one's own keys (switch `climbs`): whoever stands one up puts a `Climb` on it, and the rest is
//! `moves.rs`. Looked up anew in every tick, so nobody hangs on to one that has gone, and a shift of the world moves both alike.

use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

use super::motion::Motion;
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

/// The nearest within a step or two, as it stands in the world now.
#[derive(Resource, Default)]
pub struct Near(pub Option<Climb>);

const LOOKS: f32 = 3.0;

/// Nobody climbs with a crate in both arms; with a lantern in one hand they do.
pub fn look(
    (switches, hands): (Res<Switches>, Res<Hands>),
    me: Single<&Motion>,
    things: Query<(&Loose, Option<&Grasp>)>,
    all: Query<(Entity, &Climb)>,
    places: TransformHelper,
    mut near: ResMut<Near>,
) {
    let free = !hands.0.and_then(|h| things.get(h).ok()).is_some_and(|(thing, grasp)| thing.fills_both_arms(grasp.copied().unwrap_or_default()));
    near.0 = all
        .iter()
        .filter(|_| free && switches.on("climbs"))
        .filter_map(|(it, climb)| Some(climb.placed(&places.compute_global_transform(it).ok()?)))
        .map(|climb| (climb.off(me.pos), climb))
        .filter(|(off, _)| *off < LOOKS)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, climb)| climb);
}
