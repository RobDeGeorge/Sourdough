//! What the app as a whole is doing.

use bevy::prelude::*;

use crate::messages::ToGame;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppState {
    /// Reading the area description.
    #[default]
    Loading,
    /// Spawning the area and its colliders.
    Building,
    /// The player is in the world.
    Playing,
}

/// True while a menu, dialogue or other panel has the player's attention.
/// The world keeps moving; the player does not.
#[derive(Resource, Default)]
pub struct PanelOpen(pub bool);

/// Whoever must first put something on the screen holds the world back: building it stops
/// everything else for seconds.
#[derive(Resource, Default)]
pub struct NotYet(pub bool);

/// How much to leave out so that a slow machine keeps up. The page measures and
/// decides; whoever draws something dear looks here.
///
/// 1: only the moon casts shadows. 2: and only close by. 3: nothing does.
#[derive(Resource, Default)]
pub struct Ease(pub u8);

fn take_it_easy(mut asked: MessageReader<ToGame>, mut ease: ResMut<Ease>) {
    for ask in asked.read() {
        if let ToGame::Ease { level } = ask {
            ease.0 = (*level).min(3);
        }
    }
}

/// All that happens only while the player is in the world: `.in_set(Playing)`. The state is asked for once in each schedule and
/// not once for every line that adds systems: that was 133 times a picture.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Playing;

/// How many pictures a set stays awake after its reason has gone, so that whoever is in it can clear away.
const STAYS_UP: u8 = 3;

/// For the condition of a set that sleeps: awake as long as there is a reason, and a few pictures more. Awake at first, too.
///
/// Who sleeps misses messages, and on waking reads those of the picture before. So whoever has a `MessageReader` stays out of
/// such a set, unless the condition itself knows of the message. What is `Changed` or `Added` is still so on waking.
#[derive(Default)]
pub struct Awake(u8);

impl Awake {
    pub fn while_(&mut self, reason: bool) -> bool {
        self.0 = if reason { 0 } else { (self.0 + 1).min(STAYS_UP + 1) };
        self.0 <= STAYS_UP
    }
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>().init_resource::<PanelOpen>().init_resource::<NotYet>().init_resource::<Ease>().add_systems(PreUpdate, take_it_easy)
            .configure_sets(PreUpdate, Playing.run_if(in_state(AppState::Playing)))
            .configure_sets(Update, Playing.run_if(in_state(AppState::Playing)))
            .configure_sets(PostUpdate, Playing.run_if(in_state(AppState::Playing)))
            .configure_sets(Last, Playing.run_if(in_state(AppState::Playing)))
            .configure_sets(FixedUpdate, Playing.run_if(in_state(AppState::Playing)))
            .configure_sets(FixedPostUpdate, Playing.run_if(in_state(AppState::Playing)));
    }
}

/// How the hop glass feels: `world/hop.rs`.
#[derive(Resource, Debug, Clone, Copy)]
pub struct Hop {
    /// This share of one's speed one keeps on arriving.
    pub keeps: f32,
    /// It comes back to the hand by itself, instead of a new one on its stand.
    pub returns: bool,
}

impl Default for Hop {
    fn default() -> Self {
        Self { keeps: 1.0, returns: true }
    }
}

/// Whose eyes one sees with on foot: one's own, or somebody's behind one or before one. `player/outside.rs`.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Eye {
    #[default]
    Own,
    Behind,
    Front,
}

impl Eye {
    pub fn next(self) -> Self {
        match self {
            Self::Own => Self::Behind,
            Self::Behind => Self::Front,
            Self::Front => Self::Own,
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Self::Own => "first person",
            Self::Behind => "third person",
            Self::Front => "from the front",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_awake_stays_so_a_little_and_wakes_at_once() {
        let mut awake = Awake::default();
        let mut said = |reasons: &[bool]| reasons.iter().map(|r| awake.while_(*r)).collect::<Vec<_>>();
        assert_eq!(said(&[false; 5]), [true, true, true, false, false], "awake at first");
        assert_eq!(said(&[true, false, false, false, false, true]), [true, true, true, true, false, true]);
        said(&[false; 1000]);
        assert_eq!(said(&[true]), [true]);
    }

    #[test]
    fn whoever_plays_runs_only_while_playing() {
        #[derive(Resource, Default)]
        struct Ran(Vec<&'static str>);
        let mut app = App::new();
        app.add_plugins((bevy::state::app::StatesPlugin, StatePlugin)).add_message::<ToGame>().init_resource::<Ran>();
        app.add_systems(PreUpdate, (|mut ran: ResMut<Ran>| ran.0.push("pre")).in_set(Playing))
            .add_systems(Update, (|mut ran: ResMut<Ran>| ran.0.push("update")).in_set(Playing))
            .add_systems(PostUpdate, (|mut ran: ResMut<Ran>| ran.0.push("post")).in_set(Playing))
            .add_systems(Last, (|mut ran: ResMut<Ran>| ran.0.push("last")).in_set(Playing));
        app.update();
        assert!(app.world().resource::<Ran>().0.is_empty());
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();
        app.world_mut().resource_mut::<Ran>().0.clear();
        app.update();
        assert_eq!(app.world().resource::<Ran>().0, ["pre", "update", "post", "last"]);
    }

    /// In a schedule for which `StatePlugin` says nothing the set would not hold anybody back.
    #[test]
    fn whoever_plays_does_so_in_a_schedule_that_knows_of_it() {
        fn look(folder: &std::path::Path, found: &mut u32) {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    look(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("src/state.rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (at, _) in text.match_indices("in_set(crate::state::Playing)") {
                        let said = text[..at].rfind("add_systems(").map(|i| text[i + 12..].trim_start());
                        let known = ["PreUpdate", "Update", "PostUpdate", "Last", "FixedUpdate", "FixedPostUpdate"];
                        assert!(said.is_some_and(|said| known.iter().any(|k| said.strip_prefix(k).is_some_and(|s| s.starts_with(',')))), "{path:?}");
                        *found += 1;
                    }
                }
            }
        }
        let mut found = 0;
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        assert!(found > 100, "{found}");
    }
}
