//! What one carries and does not hold hangs on the body, where everybody can see it: `holds.rs` says where. The body tells here each
//! picture where its chest and hips are, and whoever changes what is in the hand reads it. Switch `things_on_body`.

use bevy::prelude::*;

use super::body::{Figure, Stands};
use super::clearance::Bulk;
use super::gait::{ARMS, HIPS, Pose as Body};
use super::holds::{self, Held, Near, Trunk, Way};
use super::in_hand::{Carried, Place, free};
use super::swing::Pose as At;
use crate::player::{MoveMode, Player, PlayerCamera};
use crate::switches::Switches;

#[derive(Resource, Default)]
pub struct OnBody {
    /// Chest and hips as they are drawn, in the world.
    drawn: Option<Trunk>,
    /// The same from the eye, which looks level, as it will be in the next picture: so nothing lags behind whoever runs.
    near: Option<Trunk>,
    /// How much further out each thing lies on the clothes of whoever one is now.
    fits: Vec<(&'static str, f32)>,
    /// The whole body, as `near`, and how thick it is.
    body: Option<Body>,
    /// Both as they are in this one and were in the two before, this one last, and how long each took.
    was: std::collections::VecDeque<(Trunk, Body, f32)>,
    bulk: Bulk,
    /// The eye it is counted from, looking level.
    eye: Transform,
    /// Seated in the ship, whose seat has a back, or nobody is to be seen it could hang on: then it is not seen either.
    pub packed: bool,
}

/// What a thing is kept in on the body: seen as long as one carries that thing, also while it is in the hand.
#[derive(Component)]
pub struct Pouch(pub &'static str);

fn level(look: Quat) -> Quat {
    Quat::from_rotation_y(look.to_euler(EulerRot::YXZ).0)
}

impl OnBody {
    /// Where the right shoulder is, as an eye sees it that looks like this.
    pub fn shoulder(&self, look: Quat) -> Vec3 {
        let turned = level(look).inverse() * look;
        self.body.as_ref().map_or(holds::SHOULDER, |b| turned.inverse() * b.at[ARMS[1][1]])
    }

    pub fn tell(&mut self, trunk: Trunk, body: &Body, eye: &Transform, dt: f32) {
        self.eye = Transform { rotation: level(eye.rotation), ..*eye };
        let back = self.eye.rotation.inverse();
        let now = Body { at: body.at.map(|at| back * (at - eye.translation)), turn: body.turn.map(|turn| back * turn), ..*body };
        let seen = trunk.seen(eye.translation, self.eye.rotation);
        // After a leap to somewhere else nothing goes on as it was.
        if self.was.back().is_some_and(|(_, was, _)| was.at[HIPS].distance(now.at[HIPS]) > 0.15) {
            self.was.clear();
        }
        self.was.push_back((seen, now, dt));
        while self.was.len() > 3 {
            self.was.pop_front();
        }
        self.drawn = Some(trunk);
        (self.near, self.body) = match self.was.iter().collect::<Vec<_>>()[..] {
            [a, b, c] => (Some(Trunk::guess([a.0, b.0, c.0], [b.2, c.2])), Some(holds::guess([&a.1, &b.1, &c.1], [b.2, c.2]))),
            _ => self.was.back().map_or((None, None), |(trunk, body, _)| (Some(*trunk), Some(body.clone()))),
        };
    }

    fn fit(&self, name: &str) -> f32 {
        self.fits.iter().find(|f| f.0 == name).map_or(0.0, |f| f.1)
    }

    /// Home and way of a thing, as an eye sees them that looks like this. None while there is no body, or the thing has no place on it.
    pub fn way(&self, name: &str, look: Quat) -> Option<(&'static Held, Way)> {
        let it = holds::of(name)?;
        Some((it, it.way(&self.near?.seen(Vec3::ZERO, level(look).inverse() * look), self.fit(name))))
    }

    /// How deep a ball lies in the body and the way out, as an eye sees it that looks like this.
    pub fn inside(&self, at: Vec3, round: f32, look: Quat) -> Option<(f32, Vec3)> {
        let turned = level(look).inverse() * look;
        self.bulk.inside(self.body.as_ref()?, turned * at, round).map(|(deep, out)| (deep, turned.inverse() * out))
    }

    /// Where a thing hangs in the world.
    fn hangs(&self, it: &Held, trunk: &Trunk, name: &str) -> Transform {
        let home = it.way(trunk, self.fit(name))[0];
        let back = self.eye.rotation.inverse();
        let seen = At { at: back * (home.at - self.eye.translation), turn: back * home.turn };
        let inside = |at: Vec3, round: f32| self.bulk.inside(&self.was.back()?.1, at, round);
        let by = it.pushed(seen, Near { inside: &inside, shoulder: holds::SHOULDER });
        Transform { translation: home.at + self.eye.rotation * by, rotation: home.turn, scale: Vec3::ONE }
    }

    /// It hangs there for all to see.
    pub fn shows(&self, name: &str) -> bool {
        self.drawn.is_some() && !self.packed && holds::of(name).is_some_and(|it| !it.pouch)
    }
}

pub struct HolsterPlugin;

impl Plugin for HolsterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OnBody>().add_systems(Update, (fit.run_if(resource_exists::<Figure>), hang).chain().after(Stands).in_set(crate::state::Playing));
    }
}

/// Somebody else, other clothes or a new thing: what hangs on the back is laid on anew.
fn fit(figure: Res<Figure>, mut on: ResMut<OnBody>, new: Query<(), Added<Carried>>, things: Query<&Carried>) {
    if !figure.is_changed() && new.is_empty() {
        return;
    }
    on.bulk = figure.bulk.clone();
    on.fits = things.iter().filter_map(|t| Some((t.name, holds::of(t.name)?.fits(&figure.bulk, &figure.joints, figure.eyes)))).collect();
}

fn hang(
    (on, switches): (Res<OnBody>, Res<Switches>),
    mode: Single<&MoveMode, With<Player>>,
    mut things: Query<(&Carried, &mut Transform), Without<PlayerCamera>>,
    mut pouches: Query<(&Pouch, &mut Transform, &mut Visibility), (Without<Carried>, Without<PlayerCamera>)>,
) {
    let trunk = on.drawn.filter(|_| switches.on("things_on_body") && !on.packed);
    for (pouch, mut at, mut seen) in &mut pouches {
        let worn = trunk.zip(holds::of(pouch.0)).filter(|_| things.iter().any(|(t, _)| t.name == pouch.0 && t.place != Place::Rack));
        seen.set_if_neq(if worn.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((trunk, it)) = worn {
            at.set_if_neq(on.hangs(it, &trunk, pouch.0));
        }
    }
    let Some(trunk) = trunk else { return };
    let free = free(**mode);
    for (thing, mut at) in &mut things {
        if (thing.place == Place::Belt || thing.place == Place::Hand && !free) && let Some(it) = holds::of(thing.name) {
            at.set_if_neq(on.hangs(it, &trunk, thing.name));
        }
    }
}
