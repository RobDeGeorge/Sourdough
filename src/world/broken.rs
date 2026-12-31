//! What breaking things sound like (note 110). `breaking.rs` tells what broke and how hard it was struck, the sounds are the bench's
//! (`src/ui/bench.rs`): a crack, then what falls down piece by piece.

use bevy::prelude::*;

use super::breaking::{Broke, Stuff};
use super::splinters::Landed;
use super::pseudo_rand;
use super::hearing::{HearingSystems, happens};
use crate::messages::ToUi;
use crate::rings::{self, Shard};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

pub struct BrokenPlugin;

impl Plugin for BrokenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (crash, shards).in_set(HearingSystems).run_if(in_state(AppState::Playing)));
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

/// Whether the pieces are heard where and when they really land (James O'Brien and others, 2002): then the breaking itself is only the crack.
pub(super) fn land(switches: &Switches) -> bool {
    bench(switches) && switches.on("shards_land")
}

/// The same without what falls down.
fn cracks(sound: &'static str) -> &'static str {
    match sound {
        "break_barrel" => "crack_barrel",
        "break_crate" => "crack_crate",
        "break_bucket" => "crack_bucket",
        "break_float" => "crack_float",
        "break_bottle" => "crack_bottle",
        "break_ware" => "crack_ware",
        "break_chair" => "crack_chair",
        other => other,
    }
}

/// Metres from the ear within which one is heard, and so many in one picture: the hardest.
const HEARD: f32 = 20.0;
const LAND_AT_ONCE: usize = 8;

fn shard(l: &Landed, ear: Vec3) -> Shard {
    let stuff = match (l.iron, l.stuff) {
        (true, _) => rings::Stuff::Iron,
        (_, Stuff::Wood) => rings::Stuff::Wood,
        (_, Stuff::Glass) => rings::Stuff::Glass,
        (_, Stuff::Ware) => rings::Stuff::Ware,
    };
    let size = l.half.max_element();
    // A crumb is not a stave.
    let blow = (l.into / 5.0 * (size / 0.25).max(0.0).powf(0.6).min(1.3)).clamp(0.0, 1.0);
    Shard { stuff, size, blow, who: l.half.x.to_bits() ^ l.half.z.to_bits().rotate_left(13) ^ l.half.y.to_bits().rotate_left(7), off: (l.at - ear).to_array() }
}

fn shards(switches: Res<Switches>, ear: Single<&Transform, With<PlayerCamera>>, mut landed: MessageReader<Landed>, mut ui: MessageWriter<ToUi>) {
    if landed.is_empty() {
        return;
    }
    let mut all: Vec<Shard> = landed.read().filter(|l| land(&switches) && l.at.distance(ear.translation) < HEARD).map(|l| shard(l, ear.translation)).collect();
    all.sort_by(|a, b| b.blow.total_cmp(&a.blow));
    all.truncate(LAND_AT_ONCE);
    ui.write_batch(all.into_iter().map(ToUi::Shard));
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
            ui.write(happens(&ear, if land(&switches) { cracks(one.sound) } else { one.sound }, one.at, one.force, 14.0));
        }
        *left > 0.0
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stave_is_heavier_than_a_splinter_and_a_hoop_is_iron() {
        let of = |stuff, iron, long, into| shard(&Landed { at: Vec3::X, stuff, iron, half: Vec3::new(long, 0.01, 0.04), into }, Vec3::ZERO);
        assert!(of(Stuff::Wood, false, 0.4, 3.0).blow > 1.8 * of(Stuff::Wood, false, 0.08, 3.0).blow);
        assert!(of(Stuff::Glass, false, 0.05, 4.0).blow > of(Stuff::Glass, false, 0.05, 1.0).blow);
        assert_eq!(of(Stuff::Wood, true, 0.3, 2.0).stuff, rings::Stuff::Iron);
        assert!(["break_barrel", "break_crate", "break_bucket", "break_float", "break_bottle", "break_ware", "break_chair"].iter().all(|s| cracks(s).starts_with("crack_")));
    }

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
