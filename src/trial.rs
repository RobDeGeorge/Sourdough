//! Trial 16, never to be handed in: lamp shadows by their share, windows asked in another order, and what the rest is made of. Every 128
//! pictures another of eleven ways, by their count alone, so that shader and program agree without a word: `trial_way` in air.wesl.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use bevy::diagnostic::{DiagnosticPath, DiagnosticsStore, FrameCount};
use bevy::prelude::*;

use crate::world::layers::{Hidden, Layer};

const WAYS: [&str; 11] = [
    "as it is, A",
    "as it is, B",
    "lamp shadows by share, low limit",
    "lamp shadows by share, high limit",
    "windows asked in another order",
    "windows without what stands before them",
    "windows: only the squares asked",
    "no grass",
    "no people",
    "no haze or fog",
    "high limit and windows in another order",
];
const EACH: u32 = 128;
/// Pictures after a change that do not count: the card's own times come some pictures late.
const SETTLE: u32 = 20;

static WAY: AtomicU8 = AtomicU8::new(0);

pub struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(First, (turn, layers).chain().after(bevy::time::TimeSystems));
    }
}

/// Eleven ways in a round; each round in another order.
fn way_at(pictures: u32) -> (u32, u8) {
    let s = pictures / EACH;
    let round = s / 11;
    (round, (((s % 11) * (round % 10 + 1) + round) % 11) as u8)
}

#[derive(Default)]
struct Took {
    pictures: Vec<f32>,
    /// Of the card: what is solid, what is drawn before it, what is seen through.
    card: [f64; 3],
}

fn turn(count: Res<FrameCount>, time: Res<Time>, real: Res<Time<Real>>, store: Res<DiagnosticsStore>, mut took: Local<[Took; 11]>, (mut pictures, mut was): (Local<u32>, Local<u32>)) {
    let (round, way) = way_at(count.0);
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

/// What is left out goes by the layers of the page dev.
fn layers(hidden: Option<ResMut<Hidden>>) {
    let Some(mut hidden) = hidden else { return };
    for (way, layer) in [(7, Layer::Grass), (8, Layer::People), (9, Layer::Weather)] {
        if hidden.has(layer) != (WAY.load(Relaxed) == way) {
            hidden.turn(layer);
        }
    }
}
