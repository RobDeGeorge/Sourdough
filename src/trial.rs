//! A trial, never to be handed in: what the physics costs, and for whom. `MINDTIDE_TRIAL=1`: every second another way, in turns, so that
//! all are measured under the same sky.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use avian3d::prelude::{AngularVelocity, Collisions, LinearVelocity, RigidBody, RigidBodyColliders, RigidBodyDisabled, Sleeping};
use bevy::prelude::*;

const WAYS: [&str; 3] = ["as it is, A", "as it is, B", "what is out of its range passed over"];
/// Seconds of each, and pictures after a change that do not count.
const EACH: f32 = 1.5;
const SETTLE: u32 = 20;
const BOOK: &str = "House_book_mara";

static WAY: AtomicU8 = AtomicU8::new(0);
static FIRST: AtomicU8 = AtomicU8::new(0);

/// What the rings did in each way: microseconds for moving the square, for asking what is near, for the cells; cells, solids near, pictures.
static RINGS: std::sync::Mutex<[[f64; 6]; 3]> = std::sync::Mutex::new([[0.0; 6]; 3]);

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
            WAY.store(first, Relaxed);
            FIRST.store(first, Relaxed);
            app.add_systems(First, (turn, who_runs, pass_over).chain().before(crate::cores::in_a_row)).add_systems(Last, (awake, book, asked, sides));
        }
    }
}

/// The game's own switches, turned over and over.
fn who_runs(mut switches: ResMut<crate::switches::Switches>) {
    for (way, name) in [] as [(u8, &str); 0] {
        if switches.on(name) == (WAY.load(Relaxed) == way) {
            switches.turn(name);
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

fn turn(time: Res<Time<Real>>, mut took: Local<[Vec<f32>; 3]>, (mut since, mut pictures, mut turns): (Local<f32>, Local<u32>, Local<u32>)) {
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
    // had stood still. In two rounds each way comes once after each other one.
    let (round, place) = ((*turns as usize / 3) % 2, *turns as usize % 3);
    let next = (FIRST.load(Relaxed) as usize + place * (round + 1)) % WAYS.len();
    WAY.store(next as u8, Relaxed);
    // Told in every second round, and then counted anew: what is told last belongs to where one stands last.
    if (*turns).is_multiple_of(3) {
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
                println!("TRIAL RINGS {name}: a picture {:.0} us moving, {:.0} us near, {:.0} us cells, {:.0} cells, {:.1} still to come, {} pictures", a[0] / per, a[1] / per, a[2] / per, a[3] / per, a[4] / per, a[5]);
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

/// How many things the engine asks about in every picture, and how many of them never move. Every five seconds; changes nothing.
#[allow(clippy::type_complexity)]
fn asked(
    time: Res<Time<Real>>,
    mut due: Local<f32>,
    mut first: Local<std::collections::HashMap<Entity, (GlobalTransform, bool)>>,
    eye: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    cameras: Query<(&Camera, Option<&Name>)>,
    all: Query<(
        Entity,
        &GlobalTransform,
        &InheritedVisibility,
        &ViewVisibility,
        (Has<Mesh3d>, Has<bevy::light::NotShadowCaster>, Has<bevy::mesh::skinning::SkinnedMesh>, Has<bevy::camera::visibility::NoFrustumCulling>),
        Option<&bevy::camera::primitives::Aabb>,
        Option<&bevy::camera::visibility::VisibilityRange>,
    )>,
    names: Query<&Name>,
    above: Query<&ChildOf>,
) {
    if time.elapsed_secs() < *due {
        return;
    }
    *due = time.elapsed_secs() + 5.0;
    let Ok(eye) = eye.single() else { return };
    let eye = eye.translation();
    let mut n = std::collections::BTreeMap::<&str, u32>::new();
    let mut whose = std::collections::HashMap::<String, [u32; 2]>::new();
    for (e, at, shown, seen, (mesh, no_shadow, skin, always), bounds, range) in &all {
        let (was, moved) = first.entry(e).or_insert((*at, false));
        *moved |= *was != *at;
        let moved = *moved;
        let mut add = |what| *n.entry(what).or_default() += 1;
        add("01 asked in all");
        if !mesh {
            add("02 no shape at all");
            continue;
        }
        add("03 shapes");
        if !shown.get() {
            add("04 shapes hidden");
            continue;
        }
        add("05 shapes shown");
        add(if moved { "06 shown, has moved" } else { "07 shown, never moved" });
        if skin { add("08 shown, with bones") }
        if always { add("09 shown, never left out") }
        // To the nearest side of the ball round it.
        let far = bounds.map_or(at.translation().distance(eye), |b| at.transform_point(b.center.into()).distance(eye) - at.radius_vec3a(b.half_extents)).max(0.0);
        let middle = at.translation().distance(eye);
        let out = range.is_some_and(|r| middle < r.start_margin.start || middle >= r.end_margin.end);
        if range.is_some() { add("10 shown, with a range") }
        if out { add("11 shown, out of its range") }
        if seen.get() { add("12 in sight of eye, light or lamp") }
        if !no_shadow {
            add("13 asked for shadows");
            if !moved { add("14 asked for shadows, never moved") }
            if far > 60.0 { add("15 asked for shadows, over 60 m off") }
            if far > 120.0 { add("16 asked for shadows, over 120 m off") }
            if out { add("17 asked for shadows, out of its range") }
        }
        let name = std::iter::once(e).chain(above.iter_ancestors(e)).last().and_then(|root| names.get(root).ok()).map_or("-", |n| n.as_str());
        let name: String = name.chars().take_while(|c| !c.is_ascii_digit()).collect();
        let sum = whose.entry(name).or_default();
        sum[0] += 1;
        sum[1] += !moved as u32;
    }
    first.retain(|e, _| all.contains(*e));
    let t = time.elapsed_secs();
    println!("ASKED {t:.0} s, eyes: {}", cameras.iter().filter(|c| c.0.is_active).map(|c| c.1.map_or("-", |n| n.as_str())).collect::<Vec<_>>().join(", "));
    for (what, much) in n {
        println!("ASKED {t:.0} s, {what}: {much}");
    }
    let mut whose: Vec<_> = whose.into_iter().collect();
    whose.sort_by_key(|w| std::cmp::Reverse(w.1[0]));
    for (name, [much, still]) in whose.into_iter().take(15) {
        println!("ASKED {t:.0} s, of {name}: {much}, never moved {still}");
    }
}

/// How many things change sides for the shadows, a second, and how fast the eye goes. Not while the switch itself turns them all over.
fn sides(
    time: Res<Time<Real>>,
    fresh: Query<(), Added<crate::world::shade_reach::Beyond>>,
    mut back: RemovedComponents<crate::world::shade_reach::Beyond>,
    eye: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    (mut way, mut since, mut from): (Local<u8>, Local<u32>, Local<Option<(f32, Vec3)>>),
    mut sum: Local<[usize; 4]>,
) {
    let (out, back) = (fresh.iter().count(), back.read().count());
    let Ok(eye) = eye.single() else { return };
    *since += 1;
    if std::mem::replace(&mut *way, WAY.load(Relaxed)) != WAY.load(Relaxed) {
        *since = 0;
    }
    if *since < 15 || *way == 2 {
        *from = None;
        *sum = default();
        return;
    }
    let (begun, place) = *from.get_or_insert((time.elapsed_secs(), eye.translation()));
    *sum = [sum[0] + out, sum[1] + back, sum[2].max(out + back), sum[3] + 1];
    let took = time.elapsed_secs() - begun;
    if took >= 0.7 {
        println!("SIDES {:.0} s, at {:.0} m/s: {} out and {} back in {took:.2} s, at most {} in one of {} pictures", time.elapsed_secs(), eye.translation().distance(place) / took, sum[0], sum[1], sum[2], sum[3]);
        *from = None;
        *sum = default();
    }
}

/// Hides what is out of its range anyway, and has the engine pass it over: what could that save at most? Only what has stood still for
/// ten seconds and has nothing hanging from it. For whoever stands still; afterwards each is shown again as it was.
#[allow(clippy::type_complexity)]
fn pass_over(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut stood: Local<std::collections::HashMap<Entity, GlobalTransform>>,
    mut hidden: Local<Vec<(Entity, Visibility)>>,
    eyes: Query<(&Camera, &GlobalTransform)>,
    things: Query<
        (Entity, &GlobalTransform, &Visibility, &InheritedVisibility, &bevy::camera::visibility::VisibilityRange, Option<&bevy::camera::primitives::Aabb>, Has<Children>, Has<bevy::mesh::skinning::SkinnedMesh>),
        With<Mesh3d>,
    >,
) {
    use bevy::camera::visibility::NoCpuCulling;
    const ROOM: f32 = 10.0;
    let t = time.elapsed_secs();
    if stood.is_empty() {
        if t > 15.0 {
            *stood = things.iter().map(|k| (k.0, *k.1)).collect();
        }
        return;
    }
    let on = WAY.load(Relaxed) == 2 && t > 25.0;
    if on && hidden.is_empty() {
        let eyes: Vec<Vec3> = eyes.iter().filter(|e| e.0.is_active).map(|e| e.1.translation()).collect();
        let mut n = [0; 6];
        for (e, at, shows, shown, range, bounds, parent, skin) in &things {
            if !shown.get() {
                continue;
            }
            let middle = bounds.filter(|_| range.use_aabb).map_or(at.translation(), |b| at.transform_point(b.center.into()));
            let out = |room: f32| eyes.iter().all(|eye| {
                let far = eye.distance(middle);
                far < range.start_margin.start - room || far > range.end_margin.end + room
            });
            n[0] += out(0.0) as u32;
            if !out(ROOM) {
                continue;
            }
            n[1] += 1;
            if parent { n[2] += 1 }
            if skin { n[3] += 1 }
            let moved = stood.get(&e).is_none_or(|was| was != at);
            if moved { n[4] += 1 }
            if parent || skin || moved {
                continue;
            }
            n[5] += 1;
            commands.entity(e).try_insert((NoCpuCulling, Visibility::Hidden));
            hidden.push((e, *shows));
        }
        println!("PASSED {t:.0} s: {} out of their range, {} by {ROOM} m; of those {} with children, {} with bones, {} moved; hidden {}", n[0], n[1], n[2], n[3], n[4], n[5]);
    } else if !on {
        for (e, was) in hidden.drain(..) {
            commands.entity(e).try_remove::<NoCpuCulling>().try_insert(was);
        }
    }
}
