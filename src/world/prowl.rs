//! What is heard of the werewolf: his steps in the needles, breath and growl close by, now and then a branch, the crickets
//! that fall silent while he is near, and his howl with the hill's answer. Whoever moves him puts `Prowl` on him and
//! writes `Howl`; where and when he comes is not decided here. All behind his own switch, "werewolf".

use bevy::prelude::*;

use super::hearing::heard;
use super::origin::Origin;
use super::pseudo_rand;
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
}

/// On the thing whose place is his.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Prowl {
    pub mood: Mood,
    /// How many rounds of his gait he has gone: it only grows, and its rest is the share of the round he is in.
    /// So a foot is heard when it is seen to come down.
    pub rounds: f32,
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
        app.init_resource::<Hush>()
            .init_resource::<OnItsWay>()
            .add_message::<Howl>()
            .add_systems(OnExit(AppState::Playing), |mut hush: ResMut<Hush>, mut coming: ResMut<OnItsWay>| (*hush, *coming) = default())
            .add_systems(Update, (howls, prowls).run_if(in_state(AppState::Playing)));
    }
}

/// So near his middle is an arm's length before his teeth; and what one hears then.
const ARM: f32 = 1.9;
const WARNS: &str = "growl";

/// When in a round a foot or a hand comes down.
fn feet(mood: Mood) -> &'static [f32] {
    match mood {
        Mood::Stands => &[],
        Mood::Stalks => &[0.0, 0.5],
        Mood::Runs => &[0.0, 0.35, 0.45, 0.84],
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
    /// Seconds until he breathes, and until he growls.
    breath: f32,
    growl: f32,
    dice: u32,
}

fn prowls(
    time: Res<Time>,
    ear: Single<&Transform, With<PlayerCamera>>,
    area: Res<CurrentArea>,
    switches: Res<Switches>,
    wolves: Query<(&Prowl, &GlobalTransform)>,
    mut hush: ResMut<Hush>,
    mut he: Local<Breath>,
    mut ui: MessageWriter<ToUi>,
) {
    let dt = time.delta_secs();
    let near = wolves.iter().filter(|_| switches.on("werewolf")).map(|(prowl, at)| (prowl, at.translation(), at.translation().distance(ear.translation))).min_by(|a, b| a.2.total_cmp(&b.2));
    let quiet = hushed(hush.0, near.map_or(f32::MAX, |n| n.2), dt);
    if hush.0 != quiet {
        hush.0 = quiet;
    }
    let Some((prowl, at, off)) = near else { return };
    let mut roll = || {
        he.dice = he.dice.wrapping_add(1);
        pseudo_rand(he.dice.wrapping_mul(7919))
    };
    let (a, b, c) = (roll(), roll(), roll());
    let walls = if area.room_at(ear.translation).is_some() { WALLS } else { 1.0 };
    let mut say = |what: &'static str, high: f32, reach: f32, loud: f32| {
        let (gain, way) = heard(&ear, at + Vec3::Y * high, reach);
        ui.write(ToUi::Sound { what, gain: gain * loud * walls, way });
    };
    // Down on hands and feet, and still: he hides, in the cellar's cleft.
    let hides = he.mood == prowl.mood && prowl.mood == Mood::Runs && he.rounds == prowl.rounds;
    let steps = if he.mood == prowl.mood { came_down(prowl.mood, he.rounds, prowl.rounds) } else { 0 };
    (he.rounds, he.mood) = (prowl.rounds, prowl.mood);
    let runs = prowl.mood == Mood::Runs;
    if steps > 0 && off < 45.0 {
        say("wolf_step", 0.0, 6.0, if runs { 1.0 } else { 0.7 });
        // Seldom, and further off than one hears his feet.
        if a < if runs { 0.02 } else { 0.05 } {
            say("branch", 0.0, 12.0, 0.9);
        }
    }
    he.breath -= dt;
    if he.breath < 0.0 {
        he.breath = if runs { 1.3 } else { 2.6 + 1.2 * b };
        if off < 22.0 {
            say("wolf_breath", 1.6, 6.0, 1.0);
        }
    }
    he.growl -= dt;
    // He growls when one comes at him, and then he runs: from 24 to 18 m there are only 1.5 to 4 seconds.
    if hides && off < ARM {
        // The one place where whoever comes too near a hidden wolf is warned: his own sound for it goes in here.
        if he.growl < 0.0 {
            he.growl = 3.5 + 2.0 * c;
            say(WARNS, 0.7, 4.0, 0.6);
        }
    } else if off > 24.0 || runs {
        he.growl = he.growl.max(0.6);
    } else if he.growl < 0.0 {
        he.growl = 8.0 + 9.0 * c;
        say("growl", 1.6, 9.0, 1.0);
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
        for (mood, each) in [(Mood::Stands, 0), (Mood::Stalks, 2), (Mood::Runs, 4)] {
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
