//! The islanders are heard: what `islanders.rs` says they feel becomes a voice without words, and their mouths move as it does.
//! Sound and mouth are made from the same number (`src/voice.rs`), each on its own.

use bevy::prelude::*;

use super::hearing::HearingSystems;
use super::islanders::{Mouth, Uttered};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;
use crate::voice::{Says, Score};

pub struct UttersPlugin;

impl Plugin for UttersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Speaking>().add_systems(Update, utter.in_set(HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

/// Whose mouth moves, as what, and for how long already.
#[derive(Resource, Default)]
struct Speaking(Vec<(Entity, Score, f32)>);

fn says(what: &str) -> Option<Says> {
    match what {
        "smile" => Some(Says::Greets),
        "surprise" => Some(Says::Starts),
        "anger" => Some(Says::Grumbles),
        "fear" => Some(Says::Fears),
        _ => None,
    }
}

fn utter(time: Res<Time>, switches: Res<Switches>, ear: Single<&Transform, With<PlayerCamera>>, mut told: MessageReader<Uttered>, mut speaking: ResMut<Speaking>, mut mouths: Query<&mut Mouth>, mut ui: MessageWriter<ToUi>) {
    let on = switches.on("islanders_voices");
    speaking.0.retain_mut(|(by, score, t)| {
        *t += time.delta_secs();
        let goes_on = on && *t < score.lasts();
        // Whoever is gone has no mouth any more.
        let Ok(mut mouth) = mouths.get_mut(*by) else { return false };
        mouth.0 = goes_on.then(|| Vec2::from(score.mouth(*t)));
        goes_on
    });
    for one in told.read().filter(|_| on) {
        let Some(says) = says(one.what) else { continue };
        speaking.0.retain(|s| s.0 != one.by);
        speaking.0.push((one.by, Score::new(says, one.much, one.seed), 0.0));
        ui.write(ToUi::Utters { who: one.who, says, much: one.much, seed: one.seed, off: (one.at - ear.translation).to_array() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_feeling_but_sadness_is_heard() {
        let silent: Vec<&str> = super::super::faces::FEELINGS.into_iter().filter(|f| says(f).is_none()).collect();
        assert_eq!(silent, ["sadness"]);
    }
}
