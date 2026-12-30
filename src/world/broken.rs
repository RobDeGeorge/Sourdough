//! What breaking things sound like (note 110). `breaking.rs` tells what broke and how hard it was struck, the sounds are the bench's
//! (`src/ui/bench.rs`): a crack, then what falls down piece by piece.

use bevy::prelude::*;

use super::breaking::Broke;
use super::pseudo_rand;
use super::hearing::{HearingSystems, happens};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

pub struct BrokenPlugin;

impl Plugin for BrokenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, crash.in_set(HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

/// Whether the bench is there for it; else it is a heavy knock, as before.
pub(super) fn bench(switches: &Switches) -> bool {
    switches.on("sound_bench") && switches.on("sound_guns")
}

/// Of one kind that breaks in the same picture so many are heard, one shortly after the other: the bench counts what comes at once as one.
const AT_ONCE: usize = 3;
const APART: f32 = 0.08;

/// Which are heard, and in how many seconds: the loudest of each kind first.
fn in_turn(ear: Vec3, mut broke: Vec<Broke>) -> Vec<(f32, Broke)> {
    let loud = |b: &Broke| (0.55 + 0.45 * b.force) / (1.0 + (b.at.distance(ear) / 14.0).powi(2));
    broke.sort_by(|a, b| loud(b).total_cmp(&loud(a)));
    let mut counts: Vec<(&'static str, usize)> = vec![];
    let mut all = vec![];
    for one in broke {
        let n = match counts.iter_mut().find(|c| c.0 == one.sound) {
            Some(c) => {
                c.1 += 1;
                c.1
            }
            None => {
                counts.push((one.sound, 0));
                0
            }
        };
        if n < AT_ONCE {
            // Not like a clock.
            all.push((n as f32 * APART * (0.85 + 0.3 * pseudo_rand(one.at.x.to_bits() ^ n as u32)), one));
        }
    }
    all
}

fn crash(time: Res<Time>, switches: Res<Switches>, ear: Single<&Transform, With<PlayerCamera>>, mut broke: MessageReader<Broke>, mut wait: Local<Vec<(f32, Broke)>>, mut ui: MessageWriter<ToUi>) {
    let new: Vec<Broke> = broke.read().copied().filter(|_| bench(&switches)).collect();
    if new.is_empty() && wait.is_empty() {
        return;
    }
    wait.iter_mut().for_each(|w| w.0 -= time.delta_secs());
    wait.extend(in_turn(ear.translation, new));
    wait.retain(|(left, one)| {
        if *left <= 0.0 {
            ui.write(happens(&ear, one.sound, one.at, one.force, 14.0));
        }
        *left > 0.0
    });
}

#[cfg(test)]
mod tests {
    use super::super::breaking::Stuff;
    use super::*;

    #[test]
    fn ten_at_once_are_a_few_one_after_the_other() {
        let one = |sound, far: f32| Broke { at: Vec3::X * far, stuff: Stuff::Wood, sound, mass: 9.0, force: 0.6 };
        let mut all: Vec<Broke> = (1..=10).rev().map(|n| one("break_crate", n as f32)).collect();
        all.push(one("break_float", 30.0));
        let heard = in_turn(Vec3::ZERO, all);
        let crates: Vec<&(f32, Broke)> = heard.iter().filter(|h| h.1.sound == "break_crate").collect();
        assert_eq!((heard.len(), crates.len()), (AT_ONCE + 1, AT_ONCE));
        assert!(crates[0].0 == 0.0 && crates[0].1.at.x == 1.0, "the nearest at once");
        assert!(crates.windows(2).all(|w| w[1].0 > w[0].0 + 0.04) && crates[AT_ONCE - 1].0 < 0.3);
        assert!(heard.iter().any(|h| h.1.sound == "break_float" && h.0 == 0.0));
    }
}
