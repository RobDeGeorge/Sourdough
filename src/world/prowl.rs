//! What is heard of the werewolf: his steps in the needles, breath and growl close by, now and then a branch, the crickets
//! that fall silent while he is near, and his howl with the hill's answer. Whoever moves him puts `Prowl` on him and
//! writes `Howl`; where and when he comes is not decided here. All behind his own switch, "werewolf".

use bevy::prelude::*;

use super::hearing::{happens, heard};
use super::origin::Origin;
use super::{Dust, pseudo_rand};
use crate::area::{AreaHandles, CurrentArea, Places};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Stands,
    /// On two legs.
    Stalks,
    /// On hands and feet.
    Runs,
    /// Down on them, and still: he hides.
    Crouches,
}

/// Seconds since he last drew breath, and since he last snarled: his body goes along with what is heard of him.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Throat {
    pub breath: f32,
    pub snarl: f32,
}

impl Default for Throat {
    fn default() -> Self {
        Self { breath: 9.0, snarl: 99.0 }
    }
}

/// On the thing whose place is his.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Prowl {
    pub mood: Mood,
    /// How many rounds of his gait he has gone: it only grows, and its rest is the share of the round he is in.
    /// So a foot is heard when it is seen to come down.
    pub rounds: f32,
    /// In a leap: no foot comes down till he lands.
    pub aloft: bool,
}

/// He howls, from here. He need not be there.
#[derive(Message, Clone, Copy, Debug)]
pub struct Howl {
    pub at: Vec3,
}

/// What is left of the crickets.
#[derive(Resource)]
pub(super) struct Hush(pub f32);

impl Default for Hush {
    fn default() -> Self {
        Self(1.0)
    }
}

pub struct ProwlPlugin;

impl Plugin for ProwlPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hush>().init_resource::<Throat>()
            .init_resource::<OnItsWay>()
            .add_message::<Howl>()
            .add_systems(OnExit(AppState::Playing), |mut hush: ResMut<Hush>, mut coming: ResMut<OnItsWay>| (*hush, *coming) = default())
            .add_systems(Update, (howls, prowls).run_if(in_state(AppState::Playing)));
    }
}

/// So near his middle is an arm's length before his teeth.
const ARM: f32 = 1.9;
/// From here on he growls at whoever comes to him where he hides, more and more; and so long he suffers one within an arm's length.
const WARNS: f32 = 5.0;
const SUFFERS: f32 = 3.0;

/// How close, from 0 where he begins to growl to 1 at an arm's length.
fn close(off: f32) -> f32 {
    ((WARNS - off) / (WARNS - ARM)).clamp(0.0, 1.0)
}

/// Hidden, with somebody within `WARNS`: what he does now, and how many seconds until the next.
fn warns(off: f32, stays: f32, c: f32) -> (&'static str, f32) {
    if stays > SUFFERS {
        return ("wolf_snarl", 2.2 + c);
    }
    // A growl takes up to 3.5 seconds; the nearer, the sooner comes the next.
    ("wolf_growl", 3.6 + 2.6 * c * (1.0 - 0.7 * close(off)))
}

/// When in a round a foot or a hand comes down.
fn feet(mood: Mood) -> &'static [f32] {
    match mood {
        Mood::Stands | Mood::Crouches => &[],
        Mood::Stalks => &[0.0, 0.5],
        // Hind, hind, hand, hand: between the lope's and the gallop's, a hundredth of a second off at most.
        Mood::Runs => &[0.0, 0.12, 0.49, 0.62],
    }
}

/// How many have come down between two moments. Whoever is put somewhere else has not walked there.
fn came_down(mood: Mood, before: f32, now: f32) -> u32 {
    if !(0.0..1.0).contains(&(now - before)) {
        return 0;
    }
    feet(mood).iter().map(|f| ((now - f).floor() - (before - f).floor()) as u32).sum()
}

/// The crickets near him stop at once and take their time to begin again.
fn hushed(was: f32, off: f32, dt: f32) -> f32 {
    let to = ((off - 26.0) / 20.0).clamp(0.0, 1.0);
    was + (to - was) * (1.0 - (-dt / if to < was { 0.5 } else { 7.0 }).exp())
}

/// Through a wall little of it comes.
const WALLS: f32 = 0.35;

#[derive(Default)]
struct Breath {
    rounds: f32,
    mood: Mood,
    aloft: bool,
    /// Seconds until he breathes, and until he growls.
    breath: f32,
    growl: f32,
    /// How long somebody has been within an arm's length of him.
    stays: f32,
    dice: u32,
}

fn prowls(
    time: Res<Time>,
    ear: Single<&Transform, With<PlayerCamera>>,
    area: Res<CurrentArea>,
    switches: Res<Switches>,
    wolves: Query<(&Prowl, &GlobalTransform)>,
    (mut hush, mut throat): (ResMut<Hush>, ResMut<Throat>),
    mut he: Local<Breath>,
    mut ui: MessageWriter<ToUi>,
    mut dusts: MessageWriter<Dust>,
) {
    let dt = time.delta_secs();
    let near = wolves.iter().filter(|_| switches.on("werewolf")).map(|(prowl, at)| (prowl, at.translation(), at.translation().distance(ear.translation), *at.forward())).min_by(|a, b| a.2.total_cmp(&b.2));
    let quiet = hushed(hush.0, near.map_or(f32::MAX, |n| n.2), dt);
    if hush.0 != quiet {
        hush.0 = quiet;
    }
    let Some((prowl, at, off, ahead)) = near else { return };
    let mut roll = || {
        he.dice = he.dice.wrapping_add(1);
        pseudo_rand(he.dice.wrapping_mul(7919))
    };
    let (a, b, c) = (roll(), roll(), roll());
    let mut said: Vec<(&'static str, f32, f32)> = vec![];
    let walls = if area.room_at(ear.translation).is_some() { WALLS } else { 1.0 };
    let mut say = |what: &'static str, high: f32, reach: f32, loud: f32| {
        let (gain, way) = heard(&ear, at + Vec3::Y * high, reach);
        ui.write(ToUi::Sound { what, gain: gain * loud * walls, way });
    };
    // The bench has a breath, a growl and a snarl for him, told how close one is; without it, as before.
    let bench = super::broken::bench(&switches);
    // In the cellar's cleft.
    let hides = prowl.mood == Mood::Crouches;
    let steps = if he.mood == prowl.mood && !prowl.aloft { came_down(prowl.mood, he.rounds, prowl.rounds) } else { 0 };
    let lands = he.aloft && !prowl.aloft;
    (he.rounds, he.mood, he.aloft) = (prowl.rounds, prowl.mood, prowl.aloft);
    let runs = prowl.mood == Mood::Runs;
    // What his feet throw up: a wisp as each comes down, his hands before him and his hind feet under him; more where he lands.
    if off < 35.0 && (lands || steps > 0 && runs) {
        let hands = !lands && (0.3..0.95).contains(&prowl.rounds.rem_euclid(1.0));
        let under = at + ahead * if hands { 0.75 } else { 0.1 } + Vec3::Y * 0.06;
        let (wide, puffs, up) = if lands { (0.7, 5, 0.5) } else { (0.16, 1, 0.3) };
        dusts.write(Dust { at: under, push: Vec3::Y * up - ahead * 0.5, wide, puffs });
    }
    if (steps > 0 || lands) && off < 45.0 {
        if lands {
            say("wolf_lands", 0.0, 9.0, 1.0);
        } else {
            say("wolf_step", 0.0, 6.0, if runs { 1.0 } else { 0.7 });
        }
        // Seldom, and further off than one hears his feet.
        if a < if runs { 0.02 } else { 0.05 } {
            say("branch", 0.0, 12.0, 0.9);
        }
    }
    (throat.breath, throat.snarl) = (throat.breath + dt, throat.snarl + dt);
    he.breath -= dt;
    if he.breath < 0.0 {
        throat.breath = 0.0;
        he.breath = match prowl.mood {
            Mood::Runs => 1.3,
            Mood::Crouches => 3.0 + 0.8 * b,
            _ => 2.6 + 1.2 * b,
        };
        if !bench && off < 22.0 {
            say("wolf_breath", 1.6, 6.0, 1.0);
        } else if off < 22.0 && !(hides && off < WARNS) {
            // Growling he has no breath left for it.
            said.push(("wolf_breath", if hides { 0.7 } else { 1.6 }, close(off)));
        }
    }
    he.growl -= dt;
    // He growls when one comes at him, and then he runs: from 24 to 18 m there are only 1.5 to 4 seconds.
    he.stays = if hides && off < ARM { he.stays + dt } else { 0.0 };
    if hides && bench && off < WARNS {
        if he.growl < 0.0 {
            let what;
            (what, he.growl) = warns(off, he.stays, c);
            if what == "wolf_snarl" {
                // Not at once again.
                he.stays = -4.0 * b;
                throat.snarl = 0.0;
            }
            said.push((what, 0.7, close(off)));
        }
    } else if hides && off < ARM {
        // The one place where whoever comes too near a hidden wolf is warned.
        if he.growl < 0.0 {
            he.growl = 3.5 + 2.0 * c;
            say("growl", 0.7, 4.0, 0.6);
        }
    } else if off > 24.0 || runs || hides {
        he.growl = he.growl.max(0.6);
    } else if he.growl < 0.0 {
        he.growl = 8.0 + 9.0 * c;
        if bench {
            said.push(("wolf_growl", 1.6, 0.35));
        } else {
            say("growl", 1.6, 9.0, 1.0);
        }
    }
    // They come from him, through whatever is between.
    for (what, high, near) in said {
        ui.write(happens(&ear, what, at + Vec3::Y * high, near.max(0.02), 6.0));
    }
}

/// Metres sound goes in a second.
const PACE: f32 = 340.0;

/// Howls that are under way: what, how loud it set out, from where, and how many seconds yet.
#[derive(Resource, Default)]
struct OnItsWay(Vec<(&'static str, f32, Vec3, f32)>);

/// How loud a howl still is after so many metres.
fn howl_after(way: f32) -> f32 {
    0.55 / (1.0 + way / 150.0)
}

/// What arrives of one: itself, and what the hill gives back, late by the longer way.
fn arrive(from: Vec3, ear: Vec3, hill: Option<Vec3>) -> Vec<(&'static str, f32, Vec3, f32)> {
    let straight = from.distance(ear);
    let mut all = vec![("howl", howl_after(straight), from, straight / PACE)];
    if let Some(hill) = hill {
        let round = from.distance(hill) + hill.distance(ear);
        // With the hill beside him or beside us it is one sound and no answer.
        if round - straight > 0.3 * PACE {
            all.push(("howl_back", 0.6 * howl_after(round), hill, round / PACE));
        }
    }
    all
}

fn howls(
    time: Res<Time>,
    ear: Single<&Transform, With<PlayerCamera>>,
    area: Res<CurrentArea>,
    origin: Res<Origin>,
    (handles, spots): (Option<Res<AreaHandles>>, Res<Assets<Places>>),
    switches: Res<Switches>,
    mut howls: MessageReader<Howl>,
    mut coming: ResMut<OnItsWay>,
    mut ui: MessageWriter<ToUi>,
) {
    for howl in howls.read().filter(|_| switches.on("werewolf")) {
        let hill = handles.as_ref().and_then(|h| spots.get(&h.places)).and_then(|l| l.places.get("hilltop"));
        let hill = hill.map(|spot| Vec3::from(spot.target) - Vec3::new(origin.0.x as f32, 0.0, origin.0.y as f32));
        coming.0.extend(arrive(howl.at, ear.translation, hill));
    }
    let walls = if area.room_at(ear.translation).is_some() { WALLS } else { 1.0 };
    let dt = time.delta_secs();
    coming.0.retain_mut(|(what, gain, from, wait)| {
        *wait -= dt;
        if *wait <= 0.0 {
            ui.write(ToUi::Sound { what: *what, gain: *gain * walls, way: (*from - ear.translation).normalize_or(Vec3::Y).to_array() });
        }
        *wait > 0.0
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foot_is_heard_once_when_it_comes_down() {
        for (mood, each) in [(Mood::Stands, 0), (Mood::Stalks, 2), (Mood::Runs, 4), (Mood::Crouches, 0)] {
            let (mut rounds, mut all) = (0.01, 0);
            for _ in 0..1000 {
                all += came_down(mood, rounds, rounds + 0.01);
                rounds += 0.01;
            }
            assert!(all.abs_diff(each * 10) <= 1, "{mood:?}: {all}");
        }
        assert_eq!(came_down(Mood::Runs, 3.0, 9.0), 0);
        assert_eq!(came_down(Mood::Runs, 3.0, 1.0), 0);
    }

    #[test]
    fn hidden_he_growls_more_the_nearer_one_is_and_snarls_at_who_stays() {
        assert!(close(8.0) == 0.0 && close(ARM) == 1.0 && close(3.0) > close(4.0));
        let next = |off: f32| warns(off, 0.0, 1.0).1;
        assert!(next(2.0) < next(4.5) && next(ARM) >= 3.5, "one growl is over before the next");
        assert_eq!(warns(1.5, SUFFERS - 0.1, 0.5).0, "wolf_growl");
        assert_eq!(warns(1.5, SUFFERS + 0.1, 0.5).0, "wolf_snarl");
    }

    #[test]
    fn crickets_stop_fast_and_begin_again_slowly() {
        let after = |mut now: f32, off: f32, seconds: f32| {
            for _ in 0..(seconds * 60.0) as u32 {
                now = hushed(now, off, 1.0 / 60.0);
            }
            now
        };
        assert!(after(1.0, 10.0, 2.0) < 0.03);
        assert!(after(0.0, f32::MAX, 3.0) < 0.5 && after(0.0, f32::MAX, 40.0) > 0.98);
        assert!(after(1.0, 60.0, 60.0) > 0.999);
    }

    #[test]
    fn the_hill_answers_later_and_softer() {
        let ear = Vec3::new(60.0, 6.0, 100.0);
        let all = arrive(Vec3::new(-150.0, 10.0, -60.0), ear, Some(Vec3::new(-66.0, 40.0, 153.0)));
        assert_eq!(all.len(), 2);
        assert!(all[1].3 > all[0].3 + 0.3 && all[1].1 < all[0].1 * 0.7);
        // Beside the hill it is one with the howl.
        assert_eq!(arrive(Vec3::new(-60.0, 38.0, 150.0), ear, Some(Vec3::new(-66.0, 40.0, 153.0))).len(), 1);
        assert_eq!(arrive(Vec3::ZERO, ear, None).len(), 1);
    }
}
