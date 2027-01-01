//! Trial 14, never to be handed in: what the card's work at the slow spots is made of. Every two seconds another of nine ways, by the
//! clock alone, so that shader and program agree without a word: `trial_way` in air.wesl. Leaves are changed in their material.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

use bevy::diagnostic::{DiagnosticPath, DiagnosticsStore};
use bevy::prelude::*;

use crate::world::layers::{Hidden, Layer};
use crate::world::painted::Painted;

const WAYS: [&str; 9] = [
    "as it is, A",
    "as it is, B",
    "no lamps, no glow",
    "no light from windows",
    "leaves in one colour",
    "all but water and sky in one colour",
    "water hidden",
    "leaves without holes",
    "leaves write no depth",
];
const EACH: f32 = 2.0;
/// Pictures after a change that do not count: the card's own times come some pictures late.
const SETTLE: u32 = 20;

static WAY: AtomicU8 = AtomicU8::new(0);
static NO_WRITE: AtomicBool = AtomicBool::new(false);

pub fn rings(_: usize, _: f64) {}

pub fn no_rings() -> bool {
    false
}

pub fn no_write() -> bool {
    NO_WRITE.load(Relaxed)
}

pub fn paint<M: Material>(_: &mut App) {}

pub struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(First, (turn, leaves, water).chain().after(bevy::time::TimeSystems));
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

/// Leaves without holes need another program, and so do those that write no depth: their materials are told.
fn leaves(mut paints: ResMut<Assets<Painted>>, mut was: Local<(bool, bool)>) {
    let way = WAY.load(Relaxed);
    let now = (way == 7, way == 8);
    if std::mem::replace(&mut *was, now) == now {
        return;
    }
    NO_WRITE.store(now.1, Relaxed);
    let all: Vec<_> = paints.iter().filter(|(_, p)| p.extension.is_leaf() && (p.base.alpha_mode == AlphaMode::Mask(0.0) || p.base.alpha_mode == AlphaMode::Opaque)).map(|(id, _)| id).collect();
    for id in all {
        let Some(mut paint) = paints.get_mut(id) else { continue };
        // What has no holes is opaque already, and is told apart by how much it lets through: only what was cut has the cutting taken away.
        if now.0 && paint.base.alpha_mode == AlphaMode::Mask(0.0) {
            paint.base.alpha_mode = AlphaMode::Opaque;
            paint.base.depth_bias = WHOLE;
        } else if !now.0 && paint.base.depth_bias == WHOLE {
            paint.base.alpha_mode = AlphaMode::Mask(0.0);
            paint.base.depth_bias = 0.0;
        }
    }
}

/// So small that it moves nothing: it only says which leaves had holes.
const WHOLE: f32 = 0.001;

fn water(mut hidden: ResMut<Hidden>) {
    if hidden.has(Layer::Water) != (WAY.load(Relaxed) == 6) {
        hidden.turn(Layer::Water);
    }
}
