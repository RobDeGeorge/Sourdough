//! A trial, never to be handed in: what the physics costs, and for whom. `MINDTIDE_TRIAL=1`: every second another way, in turns, so that
//! all are measured under the same sky.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use avian3d::prelude::{AngularVelocity, Collisions, LinearVelocity, RigidBody, RigidBodyColliders, RigidBodyDisabled, Sleeping};
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::schedule::{MultiThreadedExecutor, SingleThreadedExecutor};
use bevy::light::SimulationLightSystems;
use bevy::prelude::*;
use bevy::ui::UiSystems;

const WAYS: [&str; 7] = ["as it is, A", "as it is, B", "PostUpdate on one core", "menus and signs not laid out", "shadows: what is in sight kept as it was", "all that is in sight kept as it was", "lamps not sorted anew"];
/// Seconds of each, and pictures after a change that do not count.
const EACH: f32 = 1.0;
const SETTLE: u32 = 12;
const BOOK: &str = "House_book_mara";

static WAY: AtomicU8 = AtomicU8::new(0);
static FIRST: AtomicU8 = AtomicU8::new(0);

/// What the rings did in each way: microseconds for moving the square, for asking what is near, for the cells; cells, solids near, pictures.
static RINGS: std::sync::Mutex<[[f64; 6]; 7]> = std::sync::Mutex::new([[0.0; 6]; 7]);

pub fn rings(what: usize, much: f64) {
    if let Ok(mut all) = RINGS.lock() {
        all[WAY.load(Relaxed) as usize][what] += much;
    }
}

pub fn no_rings() -> bool {
    false
}

pub fn only_near() -> bool {
    false
}

/// Only the trial before this one asked for it.
pub fn paint<M: Material>(_: &mut App) {}

pub struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        if let Ok(first) = std::env::var("MINDTIDE_TRIAL") {
            // Which way comes first, or on a walk each would always be measured at the same places.
            let first = first.parse::<u8>().unwrap_or(0) % WAYS.len() as u8;
            FIRST.store(first, Relaxed);
            app.configure_sets(PostUpdate, (UiSystems::Layout.run_if(but(&[3])), UiSystems::PostLayout.run_if(but(&[3])), UiSystems::Content.run_if(but(&[3]))));
            // Who was in sight is marked anew in each picture, and whoever is not gets hidden: so that stops too.
            app.configure_sets(PostUpdate, (VisibilitySystems::CheckVisibility.run_if(but(&[5])), VisibilitySystems::MarkNewlyHiddenEntitiesInvisible.run_if(but(&[5]))));
            app.configure_sets(PostUpdate, (SimulationLightSystems::CheckLightVisibility.run_if(but(&[4, 5])), SimulationLightSystems::AssignLightsToClusters.run_if(but(&[6]))));
            app.add_systems(First, (turn, who_runs).chain()).add_systems(Last, (awake, book));
        }
    }
}

/// Who runs the systems that get a picture ready to be drawn.
fn who_runs(mut parts: ResMut<Schedules>, mut were: Local<bool>) {
    let row = WAY.load(Relaxed) == 2;
    if row == std::mem::replace(&mut *were, row) {
        return;
    }
    let Some(part) = parts.get_mut(PostUpdate) else { return };
    if row {
        part.set_executor(SingleThreadedExecutor::new());
    } else {
        part.set_executor(MultiThreadedExecutor::new());
    }
}

/// Not in these ways.
fn but(ways: &'static [u8]) -> impl Fn() -> bool + Clone {
    move || !ways.contains(&WAY.load(Relaxed))
}

/// Why it never rests: where it is to the last digit, and what touches it.
#[allow(clippy::type_complexity)]
fn book(time: Res<Time<Real>>, mut due: Local<f32>, all: Query<(&Name, &Transform, &LinearVelocity, &AngularVelocity, &RigidBodyColliders, Has<Sleeping>)>, names: Query<&Name>, above: Query<&ChildOf>, hits: Collisions) {
    if time.elapsed_secs() < *due {
        return;
    }
    *due = time.elapsed_secs() + 3.1;
    for (_, at, goes, turns, parts, sleeps) in all.iter().filter(|b| b.0.as_str() == BOOK) {
        println!("TRIAL BOOK at {:.1} s, sleeps {sleeps}: {:?} {:?}, goes {:?}, turns {:?}", time.elapsed_secs(), at.translation, at.rotation, goes.0, turns.0);
        for part in parts.iter() {
            for hit in hits.collisions_with(part) {
                let other = if hit.collider1 == part { hit.collider2 } else { hit.collider1 };
                let named = std::iter::once(other).chain(above.iter_ancestors(other)).filter_map(|e| names.get(e).ok()).take(3).map(|n| n.to_string()).collect::<Vec<_>>().join(" < ");
                println!("TRIAL BOOK   beside {named}, touches {}, {} faces", hit.is_touching(), hit.manifolds.len());
            }
        }
    }
}

fn turn(time: Res<Time<Real>>, mut took: Local<[Vec<f32>; 7]>, (mut since, mut pictures, mut turns): (Local<f32>, Local<u32>, Local<u32>)) {
    // Not before the world has been drawn for a while: lists that were never filled can't be kept as they were.
    if time.elapsed_secs() < 14.0 {
        return;
    }
    let way = WAY.load(Relaxed) as usize;
    *since += time.delta_secs();
    *pictures += 1;
    if *pictures > SETTLE {
        took[way].push(time.delta_secs() * 1000.0);
    }
    if *since < EACH {
        return;
    }
    (*since, *pictures, *turns) = (0.0, 0, *turns + 1);
    // Each round in another order: a second can suffer from the one before it, and in trial 4 the plain one always came after the physics
    // had stood still. In six rounds each way comes once after each other one.
    let (round, place) = ((*turns as usize / 7) % 6, *turns as usize % 7);
    let next = (FIRST.load(Relaxed) as usize + place * (round + 1)) % WAYS.len();
    WAY.store(next as u8, Relaxed);
    // Told in every second round, and then counted anew: what is told last belongs to where one stands last.
    if (*turns).is_multiple_of(7) {
        for (name, all) in WAYS.iter().zip(took.iter_mut()) {
            all.sort_by(f32::total_cmp);
            let of = |f: &[f32]| f.iter().sum::<f32>() / f.len().max(1) as f32;
            let slow = all.len() - (all.len() / 20).max(1).min(all.len());
            println!("TRIAL at {:.0} s, {name}: {:.2} ms, middle {:.2}, slowest twentieth {:.2}, {} pictures", time.elapsed_secs(), of(all), all.get(all.len() / 2).unwrap_or(&0.0), of(&all[slow..]), all.len());
            all.clear();
        }
        if let Ok(mut all) = RINGS.lock() {
            for (name, a) in WAYS.iter().zip(all.iter_mut()) {
                let per = a[5].max(1.0);
                println!("TRIAL RINGS {name}: a picture {:.0} us moving, {:.0} us near, {:.0} us cells, {:.0} cells, {:.1} solids near, {} pictures", a[0] / per, a[1] / per, a[2] / per, a[3] / per, a[4] / per, a[5]);
                *a = [0.0; 6];
            }
        }
    }
}

/// Which things are awake, every ten seconds.
#[allow(clippy::type_complexity)]
fn awake(time: Res<Time<Real>>, mut due: Local<f32>, all: Query<(&RigidBody, Option<&Name>, &GlobalTransform, &LinearVelocity, &AngularVelocity, Has<Sleeping>), Without<RigidBodyDisabled>>) {
    if time.elapsed_secs() < *due {
        return;
    }
    *due = time.elapsed_secs() + 10.0;
    let dynamic = all.iter().filter(|b| b.0.is_dynamic());
    let (asleep, up): (Vec<_>, Vec<_>) = dynamic.partition(|b| b.5);
    let other = all.iter().filter(|b| b.0.is_kinematic()).count();
    println!("TRIAL AWAKE at {:.0} s: {} of {} that can move, and {other} that are led", time.elapsed_secs(), up.len(), up.len() + asleep.len());
    for (_, name, at, goes, turns, _) in up.iter().take(40) {
        let at = at.translation();
        println!("TRIAL AWAKE   {} at {:.0} {:.1} {:.0}, {:.3} m/s, {:.3} a second", name.map_or("?", |n| n.as_str()), at.x, at.y, at.z, goes.length(), turns.length());
    }
}
