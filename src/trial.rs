//! A trial, never to be handed in: what the physics costs, and for whom. `MINDTIDE_TRIAL=1`: every second another way, in turns, so that
//! all are measured under the same sky.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use avian3d::prelude::{AngularVelocity, ColliderDisabled, Collisions, LinearVelocity, Physics, PhysicsTime, RigidBody, RigidBodyColliders, RigidBodyDisabled, Sleeping};
use bevy::prelude::*;

const WAYS: [&str; 6] = ["as it is", "without the restless book", "without the robots' bodies", "physics stands still", "without open_sea", "without robots and all that is awake"];
/// Seconds of each, and pictures after a change that do not count.
const EACH: f32 = 1.0;
const SETTLE: u32 = 12;
const BOOK: &str = "House_book_mara";

static WAY: AtomicU8 = AtomicU8::new(0);

/// Only the trial before this one asked for it.
pub fn paint<M: Material>(_: &mut App) {}

pub struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        if let Ok(first) = std::env::var("MINDTIDE_TRIAL") {
            // Which way comes first, or on a walk each would always be measured at the same places.
            WAY.store(first.parse::<u8>().unwrap_or(0) % WAYS.len() as u8, Relaxed);
            app.add_systems(First, (turn, leave_out).chain()).add_systems(Last, (awake, book));
        }
    }
}

/// Taken out by the trial, to be put back.
#[derive(Component)]
struct Out;

#[allow(clippy::type_complexity)]
fn leave_out(mut commands: Commands, mut was: Local<u8>, all: Query<(Entity, &Name, &RigidBody, Has<Sleeping>), (Without<RigidBodyDisabled>, Without<Out>)>, out: Query<Entity, With<Out>>) {
    let way = WAY.load(Relaxed);
    if *was == way {
        return;
    }
    *was = way;
    for thing in &out {
        commands.entity(thing).remove::<(Out, RigidBodyDisabled, ColliderDisabled)>();
    }
    for (thing, name, body, sleeps) in &all {
        let (book, robot) = (name.as_str() == BOOK, name.starts_with("Stoker_"));
        if match way {
            1 => book,
            2 => robot,
            5 => robot || body.is_dynamic() && !sleeps,
            _ => false,
        } {
            commands.entity(thing).insert((Out, RigidBodyDisabled, ColliderDisabled));
        }
    }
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

fn turn(time: Res<Time<Real>>, (mut physics, mut switches): (ResMut<Time<Physics>>, ResMut<crate::switches::Switches>), mut took: Local<[Vec<f32>; 6]>, (mut since, mut pictures, mut turns): (Local<f32>, Local<u32>, Local<u32>)) {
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
    let next = (way + 1) % WAYS.len();
    WAY.store(next as u8, Relaxed);
    for (at, name) in [(4, "open_sea")] {
        if switches.on(name) == (next == at) {
            switches.turn(name);
        }
    }
    if next == 3 { physics.pause() } else { physics.unpause() }
    // Told in every second round, and then counted anew: what is told last belongs to where one stands last.
    if (*turns).is_multiple_of(12) {
        for (name, all) in WAYS.iter().zip(took.iter_mut()) {
            all.sort_by(f32::total_cmp);
            let of = |f: &[f32]| f.iter().sum::<f32>() / f.len().max(1) as f32;
            let slow = all.len() - (all.len() / 20).max(1).min(all.len());
            println!("TRIAL at {:.0} s, {name}: {:.2} ms, middle {:.2}, slowest twentieth {:.2}, {} pictures", time.elapsed_secs(), of(all), all.get(all.len() / 2).unwrap_or(&0.0), of(&all[slow..]), all.len());
            all.clear();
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
