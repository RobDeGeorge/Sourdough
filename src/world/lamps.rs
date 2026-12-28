//! Lamps that stay put, put out and lit by hand: look at one within reach and press E.
//!
//! Left alone, a lamp follows the hour (`Now::by_hour`). One that somebody has touched stays as
//! they left it, whatever the hour, and after the next start too: `keep.rs`. Everything that
//! belongs to a lamp - flame, glass, haze, the light on the walls and its shadows - goes by
//! `Now::lamps`, so that number alone is changed here, over half a second.

use std::collections::BTreeMap;

use bevy::prelude::*;

use super::air::MAX_LAMPS;
use super::day::Now;
use super::hand_lamp::HandLamp;
use super::hearing::heard;
use super::loose::Hands;
use super::seats::Choosing;
use crate::area::{CurrentArea, LightDef};
use crate::interaction::{Claimed, Noticing, Somebody, faces_somebody, in_reach};
use crate::messages::{ToGame, ToUi};
use crate::player::{MoveMode, PlayerCamera, PlayerIntent};
use crate::state::AppState;

/// From the eye to the flame, at most.
const REACH: f32 = 2.3;
/// How far beside the middle of the view a lamp may be, in metres, and still be meant.
const BESIDE: f32 = 0.24;
/// Seconds from lit to out.
const TAKES: f32 = 0.5;

/// Which lamps somebody has set, by name, and to what; and how bright each is just now.
#[derive(Resource, Default)]
pub struct ByHand {
    set: BTreeMap<String, bool>,
    shown: [Option<f32>; MAX_LAMPS],
}

impl ByHand {
    /// One step for one lamp: `hour` is what it would be if nobody had touched it.
    fn step(&mut self, lamp: usize, name: &str, hour: f32, dt: f32) -> f32 {
        let Some(&lit) = self.set.get(name) else {
            self.shown[lamp] = None;
            return hour;
        };
        let goal = if lit { 1.0 } else { 0.0 };
        // Found so on arriving, it does not go out before one's eyes.
        let was = self.shown[lamp].unwrap_or(goal);
        let now = was + (goal - was).clamp(-dt / TAKES, dt / TAKES);
        self.shown[lamp] = Some(now);
        now
    }

    /// Light it if it is out, and the other way round. `now` is how bright it is.
    fn turn(&mut self, lamp: usize, name: &str, now: f32) -> bool {
        let lit = now < 0.5;
        self.set.insert(name.to_string(), lit);
        self.shown[lamp] = Some(now);
        lit
    }
}

/// The lamp that E would turn now, if one is meant.
#[derive(Resource, Default)]
struct Meant(bool);

/// What else is within reach and goes by E, as it was last said: a boat, a seat, a door, the ship.
/// A lantern in the hand is always there, so it lets all of them go first.
#[derive(Resource, Default)]
struct Others([bool; 4]);

fn listen(mut said: MessageReader<ToUi>, mut others: ResMut<Others>) {
    for word in said.read() {
        match word {
            ToUi::Boat { state } => others.0[0] = state.is_some(),
            ToUi::Seat { state } => others.0[1] = state.is_some(),
            ToUi::Door { state } => others.0[2] = state.is_some(),
            // Beside her there is only a word about where the ladder is.
            ToUi::Ship { state } => others.0[3] = state.is_some_and(|s| s != "beside"),
            ToUi::Arriving { .. } => *others = default(),
            _ => {}
        }
    }
}

pub struct LampsPlugin;

impl Plugin for LampsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ByHand>()
            .init_resource::<Meant>()
            .init_resource::<Others>()
            .add_systems(PreUpdate, burn.after(super::day::Hours).run_if(resource_exists::<Now>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(
                Update,
                (
                    remember,
                    listen.before(reach),
                    // Before a seat or a door can take the key: whoever looks straight at a lamp means the lamp.
                    reach.before(Choosing).run_if(in_state(AppState::Playing)),
                    // A seat has the last word on what is claimed, so say it again after that.
                    (|meant: Res<Meant>, mut claimed: ResMut<Claimed>| claimed.0 |= meant.0).after(Choosing).before(Noticing).run_if(in_state(AppState::Playing)),
                ),
            )
            .add_systems(OnExit(AppState::Playing), |mut meant: ResMut<Meant>| meant.0 = false);
    }
}

/// How the player left them, from the settings.
fn remember(mut asked: MessageReader<ToGame>, mut hand: ResMut<ByHand>) {
    for ask in asked.read() {
        if let ToGame::Lamps { set } = ask {
            hand.set = set.clone();
        }
    }
}

/// Lamps with a flame one can turn down; not a fire, nor one that is carried.
fn fixed(area: &CurrentArea) -> impl Iterator<Item = (usize, &LightDef)> {
    let first = area.layout.beacons.len();
    area.layout.lights.iter().enumerate().map(move |(i, l)| (first + i, l)).filter(|(i, l)| *i < MAX_LAMPS && l.fixed && !l.is_fire())
}

fn burn(time: Res<Time>, area: Res<CurrentArea>, mut hand: ResMut<ByHand>, mut now: ResMut<Now>) {
    let dt = time.delta_secs().min(0.1);
    let hand = hand.bypass_change_detection();
    let (before, mut lamps) = (hand.shown, now.by_hour);
    for (i, lamp) in fixed(&area) {
        lamps[i] = hand.step(i, &lamp.name, now.by_hour[i], dt);
    }
    // Only while one goes up or down: then every surface there is hears of it at once, which is dear.
    if before != hand.shown {
        now.set_lamps(lamps);
    } else if lamps != now.lamps {
        // A new hour, which everybody hears of in turn.
        now.bypass_change_detection().lamps = lamps;
    }
}

/// How far beside the middle of the view a place is, in metres, if it is ahead and within reach.
fn beside(eye: Vec3, ahead: Vec3, at: Vec3) -> Option<f32> {
    let to = at - eye;
    let along = to.dot(ahead);
    let off = (to - ahead * along).length();
    (along > 0.0 && to.length() < REACH && off < BESIDE).then_some(off)
}

/// What the look is on.
enum Target {
    Fixed(usize),
    Carried(Entity),
}

fn reach(
    area: Res<CurrentArea>,
    now: Option<Res<Now>>,
    (hands, others): (Res<Hands>, Res<Others>),
    mode: Single<&MoveMode>,
    eye: Single<&Transform, With<PlayerCamera>>,
    people: Query<&GlobalTransform, With<Somebody>>,
    mut intent: ResMut<PlayerIntent>,
    mut hand: ResMut<ByHand>,
    mut meant: ResMut<Meant>,
    mut carried: Query<(Entity, &mut HandLamp, &Transform), Without<PlayerCamera>>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let mut state = None;
    let free = matches!(**mode, MoveMode::Walk | MoveMode::Sit) && !faces_somebody(&area, &eye, &people);
    if let (true, Some(now)) = (free, now) {
        let (from, ahead) = (eye.translation, *eye.forward());
        let room = area.room_at(from);
        // Not through a wall.
        let near = |at: Vec3| beside(from, ahead, at).filter(|_| area.room_at(at) == room);
        let still = fixed(&area).filter_map(|(i, l)| Some((near(l.pos.into())?, Target::Fixed(i))));
        let others = carried.iter().filter_map(|(e, lamp, at)| {
            // In the hand it need not be looked at, but then anything else that wants the key goes first.
            let held = hands.0 == Some(e) && !others.0.contains(&true) && in_reach(&area, &eye).next().is_none();
            near(lamp.flame(at)).or(held.then_some(BESIDE)).map(|off| (off, Target::Carried(e)))
        });
        let target = still.chain(others).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| t);
        let press = target.is_some() && std::mem::take(&mut intent.interact);
        let (lit, at) = match target {
            Some(Target::Fixed(i)) => {
                let light = &area.layout.lights[i - area.layout.beacons.len()];
                let set = hand.set.get(&light.name).copied().unwrap_or(now.lamps[i] >= 0.5);
                let lit = if press { hand.turn(i, &light.name, now.lamps[i]) } else { set };
                if press {
                    ui.write(ToUi::Lamps { set: hand.set.clone() });
                }
                (Some(lit), Vec3::from(light.pos))
            }
            Some(Target::Carried(e)) => carried.get_mut(e).map_or((None, from), |(_, mut lamp, at)| {
                let place = lamp.flame(at);
                if press {
                    lamp.asked = Some(!lamp.lit);
                }
                (Some(lamp.lit != press), place)
            }),
            None => (None, from),
        };
        state = lit.map(|lit| if lit { "lit" } else { "out" });
        // The carried one makes its own sound.
        if press && let (Some(lit), Some(Target::Fixed(_))) = (lit, target) {
            let (gain, way) = heard(&eye, at, 6.0);
            ui.write(ToUi::Sound { what: if lit { "catch" } else { "hiss" }, gain: gain * 0.7, way });
        }
    }
    meant.0 = state.is_some();
    if *told != state {
        *told = state;
        ui.write(ToUi::Lamp { state });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_nobody_touched_follows_the_hour() {
        let mut hand = ByHand::default();
        assert_eq!(hand.step(3, "a", 0.0, 0.1), 0.0);
        assert_eq!(hand.step(3, "a", 1.0, 0.1), 1.0);
    }

    #[test]
    fn put_out_it_fades_and_stays_out_over_dusk() {
        let mut hand = ByHand::default();
        assert!(!hand.turn(3, "a", 1.0));
        let first = hand.step(3, "a", 1.0, 0.1);
        assert!((0.75..0.85).contains(&first), "at once {first}");
        (0..5).for_each(|_| _ = hand.step(3, "a", 1.0, 0.1));
        for hour in [1.0, 0.0, 1.0] {
            assert_eq!(hand.step(3, "a", hour, 0.1), 0.0);
        }
        assert_eq!(hand.step(4, "b", 1.0, 0.1), 1.0, "another went out with it");
        // And lit again it burns by day too.
        assert!(hand.turn(3, "a", 0.0));
        (0..6).for_each(|_| _ = hand.step(3, "a", 0.0, 0.1));
        assert_eq!(hand.step(3, "a", 0.0, 0.1), 1.0);
    }

    #[test]
    fn what_was_left_out_is_out_on_coming_back() {
        let mut hand = ByHand { set: [("a".to_string(), false)].into(), ..default() };
        assert_eq!(hand.step(3, "a", 1.0, 0.01), 0.0);
    }

    #[test]
    fn only_a_lamp_one_looks_at_within_reach() {
        let at = Vec3::new(1.5, 0.1, 0.0);
        assert!(beside(Vec3::ZERO, Vec3::X, at).is_some());
        assert!(beside(Vec3::ZERO, Vec3::Z, at).is_none());
        assert!(beside(Vec3::ZERO, Vec3::NEG_X, at).is_none());
        assert!(beside(Vec3::ZERO, Vec3::X, at * 2.0).is_none());
        assert!(beside(Vec3::ZERO, Vec3::X, Vec3::new(1.5, 0.5, 0.0)).is_none());
    }
}
