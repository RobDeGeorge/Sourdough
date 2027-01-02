//! What one carries and does not hold hangs on the body, where everybody can see it: `holds.rs` says where. The body tells here each
//! picture where its chest and hips are, and whoever changes what is in the hand reads it. Switch `things_on_body`.

use bevy::prelude::*;

use super::body::{Figure, Stands};
use super::calm::{Calm, Follows};
use super::clearance::Bulk;
use super::gait::{ARMS, CHEST, HEAD, HIPS, Places, Pose as Body};
use super::holds::{self, Held, Near, Trunk, Way};
use super::in_hand::{Carried, Place, free};
use super::swing::Pose as At;
use crate::player::{MoveMode, Player, PlayerCamera};
use crate::feel::Feel;
use crate::switches::Switches;

#[derive(Resource, Default)]
pub struct OnBody {
    /// Chest and hips as they are drawn, in the world.
    drawn: Option<Trunk>,
    /// The same from the eye, which looks level, as it will be in the next picture: so nothing lags behind whoever runs.
    near: Option<Trunk>,
    /// How much further out each thing lies on the clothes of whoever one is now.
    fits: Vec<(&'static str, f32)>,
    /// How far further out each is held, for the chest of whoever one is now.
    rests: Vec<(&'static str, Vec3)>,
    /// From the chest to the right shoulder, standing straight.
    joint: Vec3,
    /// The whole body, as `near`, and how thick it is.
    body: Option<Body>,
    /// Both as they are in this one and were in the two before, this one last, and how long each took.
    was: std::collections::VecDeque<(Trunk, Body, f32)>,
    bulk: Bulk,
    /// The eye it is counted from, looking level.
    eye: Transform,
    /// Seconds since the body was told of last.
    silent: f32,
    /// Seated in the ship, whose seat has a back, or nobody is to be seen it could hang on: then it is not seen either.
    pub packed: bool,
    /// What one carries, what was last in the hand first.
    last: Vec<&'static str>,
    /// Of those, what is seen on the body: the rest is in the bag.
    out: Vec<&'static str>,
    /// Just now taken from the bag: it is seen once the hand has it.
    from_bag: Option<&'static str>,
    /// Seen from outside somebody stands with soft knees, and their eyes are lower than the eye that looks: what they hold goes with them.
    pub sunk: Vec3,
    /// Of that, what the lowered eyes are to blame for.
    low: Vec3,
    /// What has its butt at the shoulder, and how far it is there.
    shoulders: Option<&'static str>,
    at_shoulder: f32,
    /// One's left arm is not yet where something wants it: until then no glove but that arm's own is to be seen.
    pub reaches: bool,
    /// How far the left shoulder is to be ahead for what is in the hand, seen from outside.
    pub turned: f32,
    /// What is in the hand.
    hand: Option<&'static str>,
    /// Chest and hips without the jolts of a stride, for what hangs on them. Switch `calm_gear`; None: as they are.
    calm: Calm,
    follows: Option<Follows>,
}

/// From the grip of a pouch up to where it hangs on the belt.
const LOOP: Vec3 = Vec3::new(0.0, 0.045, 0.0);

/// So long without a word of the body, in seconds, and what was is forgotten.
const SILENT: f32 = 0.25;

/// What a thing is kept in on the body: seen as long as one carries that thing, also while it is in the hand.
#[derive(Component)]
pub struct Pouch(pub &'static str);

/// A pouch swings about its loop; all else hangs still.
fn swung(it: &Held, home: At, by: Quat) -> At {
    if !it.pouch {
        return home;
    }
    let turn = (by * home.turn).normalize();
    At { at: home.at + home.turn * LOOP - turn * LOOP, turn }
}

fn level(look: Quat) -> Quat {
    Quat::from_rotation_y(look.to_euler(EulerRot::YXZ).0)
}

impl OnBody {
    /// Where the right shoulder is, as an eye sees it that looks like this.
    pub fn shoulder(&self, look: Quat) -> Vec3 {
        let turned = level(look).inverse() * look;
        self.body.as_ref().map_or(holds::SHOULDER, |b| turned.inverse() * holds::shoulder(b, self.joint))
    }

    pub fn tell(&mut self, trunk: Trunk, body: &Body, eye: &Transform, dt: f32) {
        self.silent = 0.0;
        self.eye = Transform { rotation: level(eye.rotation), ..*eye };
        let back = self.eye.rotation.inverse();
        let trunk = match self.follows {
            // From the eye: whoever runs, falls or is taken along takes along what hangs there.
            Some(how) => self.calm.step(&trunk.seen(eye.translation, Quat::IDENTITY), how, dt).seen(-eye.translation, Quat::IDENTITY),
            None => trunk,
        };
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
        self.pushes(dt);
    }

    /// What hangs there goes out of the way of thighs and clothes, and stays out of it for a while.
    fn pushes(&mut self, dt: f32) {
        let (Some(_), Some((trunk, body, _))) = (self.follows, self.was.back()) else { return };
        let inside = |at: Vec3, round: f32| self.bulk.inside(body, at, round);
        let near = Near { inside: &inside, shoulder: holds::SHOULDER };
        for (name, off) in &self.fits {
            let Some(it) = holds::of(name).filter(|it| it.pouch || self.out.contains(name)) else { continue };
            let home = swung(it, it.way(trunk, *off)[0], self.eye.rotation.inverse() * self.calm.swung() * self.eye.rotation);
            self.calm.push(*name, it, home, trunk.turned(it), near, dt);
        }
    }

    /// Where the eyes of the body are, which is seen from `outside`, against the one that looks.
    pub fn sinks(&mut self, outside: bool, close: bool, body: &Body, rest: &Places, eyes: Vec3, eye: &Transform, dt: f32) {
        let to = if outside { (body.at[HEAD] + body.turn[HEAD] * (eyes - rest[HEAD]) - eye.translation).clamp_length_max(0.35) } else { Vec3::ZERO };
        let much = 1.0 - (-12.0 * dt).exp();
        self.low = self.low.lerp(to, much);
        let held = self.hand.filter(|_| outside).filter(|n| holds::of(n).and_then(|it| it.outside).is_some_and(|o| close || o.swings == 0.0));
        self.turned = held.and_then(holds::of).and_then(|it| it.outside).map_or(0.0, |h| h.turned);
        // What was at the shoulder last is that until it has left it.
        self.shoulders = held.or(self.shoulders);
        self.at_shoulder += (if held.is_some() { 1.0 } else { 0.0 } - self.at_shoulder) * much;
    }

    /// After `tell`, whose body it takes: how what is in the hand goes with the body, and a gun with the shoulder.
    pub fn settles(&mut self, look: Quat) {
        self.sunk = self.low;
        let Some(name) = self.shoulders.filter(|_| self.at_shoulder > 1e-3) else { return };
        let (Some(how), Some((_, body, _))) = (holds::of(name).and_then(|it| it.outside), self.was.back()) else { return };
        let level = self.eye.rotation;
        let by = how.moves(body, level.inverse() * look, super::draw::manner(name).rest, |at, round| self.bulk.inside(body, at, round));
        self.sunk = self.low.lerp(level * by, self.at_shoulder).clamp_length_max(0.6);
    }

    /// `many` long things are seen on the back and one at the belt, those one used last; whatever is in the hand keeps its place.
    fn order(&mut self, carried: &[&'static str], hand: Option<&'static str>, many: usize) {
        self.hand = hand;
        // What was taken from the bag hangs on the back once it is put away.
        if hand.is_none() {
            self.from_bag = None;
        }
        self.last.retain(|n| carried.contains(n));
        self.last.extend(carried.iter().filter(|n| !self.last.contains(n)).copied().collect::<Vec<_>>());
        if let Some(name) = hand.filter(|n| self.last.first() != Some(n)) {
            self.from_bag = (!self.out.contains(&name)).then_some(name);
            self.last.retain(|n| *n != name);
            self.last.insert(0, name);
        }
        let (mut back, mut belt) = (0, 0);
        self.out = self.last.iter().copied().filter(|n| {
            let Some(it) = holds::of(n).filter(|it| !it.pouch) else { return false };
            let (count, most) = if it.on_the_back() { (&mut back, many) } else { (&mut belt, 1) };
            *count += 1;
            *count <= most
        }).collect();
    }

    fn fit(&self, name: &str) -> f32 {
        self.fits.iter().find(|f| f.0 == name).map_or(0.0, |f| f.1)
    }

    /// How far what is in the hand is held further out for a broad chest, in the world's directions. At the shoulder, as others see a gun, that is
    /// seen to already.
    pub fn off_chest(&self, name: &str, look: Quat) -> Vec3 {
        self.rests.iter().find(|r| r.0 == name).map_or(Vec3::ZERO, |r| level(look) * r.1 * (1.0 - self.at_shoulder))
    }

    /// Home and way of a thing, as an eye sees them that looks like this. None while there is no body, or the thing has no place on it.
    pub fn way(&self, name: &str, look: Quat) -> Option<(&'static Held, Way)> {
        let it = holds::of(name)?;
        let trunk = self.near?.seen(Vec3::ZERO, level(look).inverse() * look);
        let mut way = it.way(&trunk, self.fit(name));
        if self.follows.is_some() {
            way[0] = swung(it, way[0], look.inverse() * self.calm.swung() * look);
            way[0].at += trunk.turned(it) * self.calm.aside(name);
        }
        Some((it, way))
    }

    /// How deep a ball lies in the body and the way out, as an eye sees it that looks like this.
    pub fn inside(&self, at: Vec3, round: f32, look: Quat) -> Option<(f32, Vec3)> {
        let turned = level(look).inverse() * look;
        self.bulk.inside(self.body.as_ref()?, turned * at, round).map(|(deep, out)| (deep, turned.inverse() * out))
    }

    /// Where a thing hangs in the world.
    fn hangs(&self, it: &Held, trunk: &Trunk, name: &str) -> Transform {
        let home = it.way(trunk, self.fit(name))[0];
        if self.follows.is_some() {
            let home = swung(it, home, self.calm.swung());
            return Transform { translation: home.at + trunk.turned(it) * self.calm.aside(name), rotation: home.turn, scale: Vec3::ONE };
        }
        let back = self.eye.rotation.inverse();
        let seen = At { at: back * (home.at - self.eye.translation), turn: back * home.turn };
        let inside = |at: Vec3, round: f32| self.bulk.inside(&self.was.back()?.1, at, round);
        let by = it.pushed(seen, Near { inside: &inside, shoulder: holds::SHOULDER });
        Transform { translation: home.at + self.eye.rotation * by, rotation: home.turn, scale: Vec3::ONE }
    }

    /// What an arm that hangs free has to keep off: the balls of all that is seen on hip and back, on a body held like this.
    /// Made calm a thing does not hang where the bare bones would have it: then it is where one sees it, by the eye as it is now.
    pub fn gear(&self, trunk: &Trunk, eye: &Transform) -> Vec<(Vec3, f32)> {
        if self.packed {
            return vec![];
        }
        let back = level(eye.rotation).inverse();
        let calm = self.near.filter(|_| self.follows.is_some()).map(|near| near.seen(-(back * eye.translation), back));
        let home = |it: &Held, name: &str| calm.as_ref().map_or_else(|| it.way(trunk, self.fit(name))[0], |calm| {
            let at = self.hangs(it, calm, name);
            At { at: at.translation, turn: at.rotation }
        });
        let worn = self.last.iter().filter(|n| self.hand != Some(**n) && (self.out.contains(n) || holds::of(n).is_some_and(|it| it.pouch)));
        worn.filter_map(|n| Some((*n, holds::of(n)?))).flat_map(|(name, it)| it.worn(home(it, name))).collect()
    }

    /// It hangs there for all to see.
    pub fn shows(&self, name: &str) -> bool {
        self.drawn.is_some() && !self.packed && (self.out.contains(&name) || in_a_pouch(name))
    }

    /// The hand is on its way to it, and it hangs there to be seen.
    pub fn waits(&self, name: &str) -> bool {
        self.shows(name) && (self.from_bag != Some(name) || in_a_pouch(name))
    }
}

/// It takes no place on the back, and is seen in its open pouch.
fn in_a_pouch(name: &str) -> bool {
    holds::of(name).is_some_and(|it| it.pouch)
}

pub struct HolsterPlugin;

impl Plugin for HolsterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OnBody>().add_systems(Update, (order, fit.run_if(resource_exists::<Figure>), hang).chain().after(Stands).in_set(crate::state::Playing));
    }
}

/// Somebody else, other clothes or a new thing: what hangs on the back is laid on anew.
fn fit(figure: Res<Figure>, mut on: ResMut<OnBody>, new: Query<(), Added<Carried>>, things: Query<&Carried>) {
    if !figure.is_changed() && new.is_empty() {
        return;
    }
    on.bulk = figure.bulk.clone();
    on.joint = figure.joints[ARMS[1][1]] - figure.joints[CHEST];
    on.rests = things.iter().filter_map(|t| Some((t.name, holds::of(t.name)?.rests(super::draw::manner(t.name).rest, &figure.bulk, &figure.joints, figure.eyes)))).collect();
    on.fits = things.iter().filter_map(|t| Some((t.name, holds::of(t.name)?.fits(&figure.bulk, &figure.joints, figure.eyes)))).collect();
}

fn order(time: Res<Time>, mut on: ResMut<OnBody>, feel: Option<Res<Feel>>, switches: Res<Switches>, things: Query<&Carried>) {
    // Nobody told where the body is, in a seat or a ship perhaps: what hung there begins anew and not with the pace of before.
    on.silent += time.delta_secs();
    if on.silent > SILENT {
        on.calm.forget();
    }
    let usual = Follows::default();
    let of = |name, usual| feel.as_ref().map_or(usual, |f| f.get(name, usual));
    on.follows = switches.on("calm_gear").then(|| Follows { at: of("gear.follows", usual.at).max(1.0), turn: of("gear.turns", usual.turn).max(1.0), swing: of("gear.swings", usual.swing) });
    let mut carried: Vec<_> = things.iter().filter(|t| t.place != Place::Rack).map(|t| (t.one, t.name)).collect();
    carried.sort_unstable();
    let carried: Vec<_> = carried.into_iter().map(|c| c.1).collect();
    let hand = things.iter().find(|t| t.place == Place::Hand).map(|t| t.name);
    on.order(&carried, hand, feel.map_or(2.0, |f| f.get("hands.on_back", 2.0)).round().max(0.0) as usize);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_long_things_and_one_at_the_belt_and_the_rest_is_in_the_bag() {
        let all = ["Axe", "Hammer", "Sword", "Laser_Rifle", "Portal_Gun", "Hop_Glass"];
        let mut on = OnBody::default();
        let holds = |on: &mut OnBody, what| on.order(&all, what, 2);
        holds(&mut on, None);
        assert_eq!(on.out, ["Axe", "Hammer", "Portal_Gun"]);
        // From the bag: it takes the place of what was used longest ago.
        holds(&mut on, Some("Laser_Rifle"));
        assert!(on.from_bag == Some("Laser_Rifle") && on.out == ["Laser_Rifle", "Axe", "Portal_Gun"], "{:?}", on.out);
        // Put away and taken up again it comes from the back, for there it hangs now.
        holds(&mut on, None);
        holds(&mut on, Some("Laser_Rifle"));
        assert!(on.from_bag.is_none());
        holds(&mut on, Some("Axe"));
        assert!(on.from_bag.is_none() && on.out == ["Axe", "Laser_Rifle", "Portal_Gun"], "{:?}", on.out);
        // The glass is in its pouch and takes no place on the back.
        holds(&mut on, Some("Hop_Glass"));
        assert_eq!(on.out, ["Axe", "Laser_Rifle", "Portal_Gun"]);
        on.order(&all[..1], None, 2);
        assert_eq!(on.out, ["Axe"]);
    }

    /// At a run the thigh swings and the gun hardly does: an arm keeps off the gun one sees.
    #[test]
    fn an_arm_keeps_off_what_hangs_there_where_it_is_seen() {
        for turned in [0.0, 1.2] {
            let look = Quat::from_rotation_y(turned);
            let mut on = OnBody { follows: Some(Follows::default()), ..default() };
            on.order(&["Portal_Gun"], None, 2);
            let it = holds::of("Portal_Gun").unwrap();
            let still = Body { at: [Vec3::ZERO; 27], turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
            let dt = 1.0 / 120.0;
            let mut apart = 0.0f32;
            for i in 0..360 {
                let t = i as f32 * dt;
                let eye = Transform { translation: Vec3::new(3.0, 1.62, 0.0) + look * Vec3::NEG_Z * 4.0 * t, rotation: look, scale: Vec3::ONE };
                let swing = look * Quat::from_rotation_x((t * std::f32::consts::TAU * 1.4).sin() * 0.7);
                let raw = Trunk { chest: (eye.translation, look), hips: (eye.translation, look), thigh: (eye.translation, swing) };
                let gear = on.gear(&raw, &eye);
                on.tell(raw, &Body { at: still.at.map(|_| eye.translation), turn: still.turn.map(|_| look), ..still }, &eye, dt);
                if i > 180 {
                    let seen: Vec<_> = it.balls({
                        let at = on.hangs(it, &on.drawn.unwrap(), "Portal_Gun");
                        At { at: at.translation, turn: at.rotation }
                    }).collect();
                    let bare: Vec<_> = it.balls(it.way(&raw, on.fit("Portal_Gun"))[0]).collect();
                    assert_eq!(gear.len(), seen.len());
                    for ((a, b), c) in gear.iter().zip(&seen).zip(&bare) {
                        assert!(a.0.distance(b.0) < 0.01, "{i}: the arm keeps off a place {:.3} away", a.0.distance(b.0));
                        apart = apart.max(c.0.distance(b.0));
                    }
                }
            }
            assert!(apart > 0.10, "the bare bones would have done as well: {apart}");
        }
    }
}
