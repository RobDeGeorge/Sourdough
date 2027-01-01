//! A trial, never to be handed in: what a picture would gain if the engine did not go through all things once for each paint, and if
//! nothing of the physics moved. `MINDTIDE_TRIAL=1`: every second another way, in turns, so that all are measured under the same sky.

use std::marker::PhantomData;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use avian3d::prelude::{AngularVelocity, LinearVelocity, Physics, PhysicsTime, RigidBody, RigidBodyDisabled, Sleeping};
use bevy::asset::{AssetEventSystems, prelude::AssetChanged};
use bevy::ecs::schedule::ScheduleCleanupPolicy;
use bevy::mesh::mark_3d_meshes_as_changed_if_their_assets_changed;
use bevy::pbr::{EntitiesNeedingSpecialization, check_entities_needing_specialization};
use bevy::prelude::*;

const WAYS: [&str; 6] =
    ["as it is", "no check of the paints", "a plain check, not on all cores", "physics stands still", "without open_sea", "without dry_land"];
/// Seconds of each, and pictures after a change that do not count.
const EACH: f32 = 1.0;
const SETTLE: u32 = 12;

static WAY: AtomicU8 = AtomicU8::new(0);

fn is(way: u8) -> impl FnMut() -> bool + Clone {
    move || WAY.load(Relaxed) == way
}

/// What is done to each paint once all plugins are there.
#[derive(Resource, Default)]
struct Paints(Vec<(fn(&mut App), fn(&mut App))>);

pub fn paint<M: Material>(app: &mut App) {
    app.init_resource::<Paints>().world_mut().resource_mut::<Paints>().0.push((take_out::<M>, put_in::<M>));
}

fn take_out<M: Material>(app: &mut App) {
    let many = app.remove_systems_in_set(PostUpdate, check_entities_needing_specialization::<M>, ScheduleCleanupPolicy::RemoveSystemsOnly);
    if !matches!(many, Ok(1)) {
        error!("TRIAL {}: taken out {many:?}", std::any::type_name::<M>());
    }
}

fn put_in<M: Material>(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            check_entities_needing_specialization::<M>.run_if(|| !matches!(WAY.load(Relaxed), 1 | 2)),
            nothing::<M>.run_if(is(1)),
            plainly::<M>.run_if(is(2)),
        )
            .chain()
            .after(AssetEventSystems)
            .after(mark_3d_meshes_as_changed_if_their_assets_changed),
    );
}

fn nothing<M: Material>(mut found: ResMut<EntitiesNeedingSpecialization<M>>) {
    found.changed.clear();
    found.removed.clear();
}

/// The same questions as the engine's, asked by one core.
#[allow(clippy::type_complexity)]
fn plainly<M: Material>(
    new: Query<Entity, (Or<(Changed<Mesh3d>, AssetChanged<Mesh3d>, Changed<MeshMaterial3d<M>>, AssetChanged<MeshMaterial3d<M>>)>, With<MeshMaterial3d<M>>)>,
    mut found: ResMut<EntitiesNeedingSpecialization<M>>,
    (mut shapes, mut paints): (RemovedComponents<Mesh3d>, RemovedComponents<MeshMaterial3d<M>>),
    _paint: Local<PhantomData<M>>,
) {
    found.changed.clear();
    found.removed.clear();
    found.changed.extend(&new);
    found.removed.extend(shapes.read().chain(paints.read()));
}

pub struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Paints>();
        if let Ok(first) = std::env::var("MINDTIDE_TRIAL") {
            // Which way comes first, or on a walk each would always be measured at the same places.
            WAY.store(first.parse::<u8>().unwrap_or(0) % WAYS.len() as u8, Relaxed);
            app.add_systems(First, turn).add_systems(Last, awake);
        }
    }

    fn finish(&self, app: &mut App) {
        if std::env::var_os("MINDTIDE_TRIAL").is_none() {
            return;
        }
        let paints = std::mem::take(&mut app.world_mut().resource_mut::<Paints>().0);
        let begun = std::time::Instant::now();
        paints.iter().for_each(|(out, _)| out(app));
        paints.iter().for_each(|(_, back)| back(app));
        println!("TRIAL {} paints changed over in {:.0} ms", paints.len(), begun.elapsed().as_secs_f32() * 1000.0);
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
    for (at, name) in [(4, "open_sea"), (5, "dry_land")] {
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
