//! Trial 15, never to be handed in: what the card's work at the slow spots is made of. Every two seconds another of nine ways, by the
//! clock alone, so that shader and program agree without a word: `trial_way` in air.wesl. The leaves go by their switch.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use bevy::diagnostic::{DiagnosticPath, DiagnosticsStore};
use bevy::prelude::*;

const WAYS: [&str; 9] = [
    "as it is, A",
    "as it is, B",
    "leaves_first",
    "no lamps that stand",
    "no fire, no moving lamps",
    "no glow of lamps",
    "no light from windows",
    "no shafts from windows",
    "lamps without their shadows",
];
const EACH: f32 = 2.0;
/// Pictures after a change that do not count: the card's own times come some pictures late.
const SETTLE: u32 = 20;

static WAY: AtomicU8 = AtomicU8::new(0);

pub fn rings(_: usize, _: f64) {}

pub fn no_rings() -> bool {
    false
}

pub fn paint<M: Material>(_: &mut App) {}

pub struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(First, (turn, leaves).chain().after(bevy::time::TimeSystems)).add_systems(Last, proof);
    }
}

/// Nine ways in a round; each round in another order.
fn way_at(seconds: f32) -> (u32, u8) {
    let s = (seconds / EACH).floor() as u32;
    let round = s / 9;
    (round, (((s % 9) * [1, 2, 4, 5, 7, 8][round as usize % 6] + round) % 9) as u8)
}

#[derive(Default)]
struct Took {
    pictures: Vec<f32>,
    /// Of the card: what is solid, what is drawn before it, what is seen through.
    card: [f64; 3],
}

fn turn(time: Res<Time>, real: Res<Time<Real>>, store: Res<DiagnosticsStore>, mut took: Local<[Took; 9]>, (mut pictures, mut was): (Local<u32>, Local<u32>)) {
    let (round, way) = way_at(time.elapsed_secs_wrapped());
    // This picture's time belongs to the way before.
    if *pictures > SETTLE {
        let one = &mut took[WAY.load(Relaxed) as usize];
        one.pictures.push(real.delta_secs() * 1000.0);
        for (sum, path) in one.card.iter_mut().zip(["main_opaque_pass_3d", "early prepass", "main_transparent_pass_3d"]) {
            *sum += store.get(&DiagnosticPath::new(format!("render/{path}/elapsed_gpu"))).and_then(|d| d.value()).unwrap_or(0.0);
        }
    }
    *pictures += 1;
    if WAY.swap(way, Relaxed) != way {
        *pictures = 0;
    }
    if std::mem::replace(&mut *was, round) == round {
        return;
    }
    for (name, one) in WAYS.iter().zip(took.iter_mut()) {
        let Took { pictures: mut all, card } = std::mem::take(one);
        all.sort_by(f32::total_cmp);
        let of = |f: &[f32]| f.iter().sum::<f32>() / f.len().max(1) as f32;
        let slow = all.len() - (all.len() / 20).max(1).min(all.len());
        let t = time.elapsed_secs();
        println!("TRIAL at {t:.0} s, {name}: {:.2} ms, middle {:.2}, slowest twentieth {:.2}, {} pictures", of(&all), all.get(all.len() / 2).unwrap_or(&0.0), of(&all[slow..]), all.len());
        let card = card.map(|c| c / all.len().max(1) as f64);
        println!("TRIAL CARD at {t:.0} s, {name}: solid {:.2}, before it {:.2}, see-through {:.2}", card[0], card[1], card[2]);
    }
}

/// Whether the leaves were really told: the materials that wear it, half a second after each change to them and away.
fn proof(time: Res<Time>, paints: Res<Assets<crate::world::painted::Painted>>, switches: Res<crate::switches::Switches>, mut said: Local<Option<(bool, f32)>>, mut lines: Local<u32>) {
    let on = switches.on("leaves_first");
    let now = time.elapsed_secs();
    match *said {
        Some((was, at)) if was == on => {
            if at > 0.0 && now - at > 0.5 && *lines < 12 {
                let leaves = paints.iter().filter(|(_, p)| p.extension.is_leaf());
                println!("PROOF at {now:.0} s, leaves_first {on}: {} of {} leaf materials wear it", paints.iter().filter(|(_, p)| p.extension.is_leaf()).filter(|(_, p)| p.extension.first).count(), leaves.count());
                *lines += 1;
                *said = Some((on, 0.0));
            }
        }
        _ => *said = Some((on, now)),
    }
}

/// The game's own switch for the leaves.
fn leaves(mut switches: ResMut<crate::switches::Switches>) {
    if switches.on("leaves_first") != (WAY.load(Relaxed) == 2) {
        switches.turn("leaves_first");
    }
}
