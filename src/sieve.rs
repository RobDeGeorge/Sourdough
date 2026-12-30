//! Falls anybody through the land? `MINDTIDE_SIEVE=2 MINDTIDE_BLIND=1 mindtide` goes over the whole map, a square of land at a
//! time, sets a walker down every 2 m, and lets each run a second, one way or another, jumping or not, with the game's own
//! steps against all that is solid. It names each place where one ends up under the ground.
//!
//! `MINDTIDE_CRAWL=16.45,2.87,24.41` begins there instead, with the feet at that place, and finds out how far somebody comes
//! who crouches, and how far standing: a line for each place reached, with the room overhead and how many of twelve ways
//! are blocked.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::area::CurrentArea;
use crate::player::motion::{self, LOOSE, Motion, Solids};
use crate::player::under::{Under, under};
use crate::player::{MoveMode, Player};
use crate::world::tiles::Firm;

const WIDE: f32 = 32.0;
const TICK: std::time::Duration = std::time::Duration::from_micros(15_625);
const TICKS: usize = 64;
/// Frames one waits after the land is there, until it is known to what looks for it.
const SETTLES: u32 = 12;

#[derive(Resource)]
pub struct Sieve {
    every: f32,
    squares: Vec<Vec2>,
    at: usize,
    ready: u32,
    waited: u32,
    count: [usize; 4],
    /// Places where land is drawn above the sea and nothing solid is there.
    holes: usize,
    /// The same, where it is left out on purpose and there is a floor below.
    cut: usize,
}

pub fn wanted() -> Option<Sieve> {
    let every: f32 = std::env::var("MINDTIDE_SIEVE").ok()?.parse().expect("MINDTIDE_SIEVE is a distance in metres");
    // One that was stopped goes on where it was: the number of its last line of squares.
    let from = std::env::var("MINDTIDE_SIEVE_FROM").map_or(0, |n| n.parse().expect("MINDTIDE_SIEVE_FROM is a number of squares"));
    Some(Sieve { every, squares: vec![], at: from, ready: 0, waited: 0, count: [0; 4], holes: 0, cut: 0 })
}

#[derive(Resource)]
pub struct Crawl(Vec3, u32);

pub fn crawls() -> Option<Crawl> {
    let said = std::env::var("MINDTIDE_CRAWL").ok()?;
    let p: Vec<f32> = said.split(',').map(|v| v.parse().expect("MINDTIDE_CRAWL is x,y,z")).collect();
    Some(Crawl(Vec3::new(p[0], p[1], p[2]), 0))
}

/// As far as this from the beginning, and so many places at most.
const ROUND: f32 = 40.0;
const PLACES: usize = 20_000;
const WAYS: usize = 12;

pub fn crawl(mut asked: ResMut<Crawl>, query: MoveAndSlide, player: Single<(Entity, &mut Motion, &mut MoveMode), With<Player>>, mut exit: MessageWriter<AppExit>) {
    let (me, mut body, mut mode) = player.into_inner();
    *mode = MoveMode::Fly;
    *body = Motion::standing_at(asked.0);
    asked.1 += 1;
    if asked.1 < 400 {
        return;
    }
    let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(!LOOSE);
    for (how, shape) in [("LOW", motion::low_collider()), ("TALL", motion::body_collider())] {
        let solids = Solids { query: &query, shape: &shape, filter: &filter };
        let mut first = Motion::standing_at(asked.0 + Vec3::Y * 0.03);
        if how == "LOW" {
            first.crouch();
        }
        for hit in query.spatial_query.shape_intersections(&shape, first.pos.into(), Quat::IDENTITY, &filter) {
            println!("{how} begins inside of {hit:?}");
        }
        let cell = |p: Vec3| (p * Vec3::new(6.0, 3.0, 6.0)).round().as_ivec3();
        let mut seen = bevy::platform::collections::HashSet::from([cell(first.pos)]);
        let mut left = std::collections::VecDeque::from([first]);
        let mut count = 0;
        while let Some(m) = left.pop_front() {
            let mut blocked = 0;
            for way in 0..WAYS {
                let turn = way as f32 / WAYS as f32 * std::f32::consts::TAU;
                let mut to = m;
                to.vel = Vec3::ZERO;
                for _ in 0..12 {
                    motion::advance(&mut to, &solids, Vec3::new(turn.cos(), 0.0, turn.sin()) * 2.0, false, TICK);
                }
                blocked += (to.pos.xz().distance(m.pos.xz()) < 0.05) as usize;
                if to.ground.is_some() && to.pos.distance(asked.0) < ROUND && seen.len() < PLACES && seen.insert(cell(to.pos)) {
                    left.push_back(to);
                }
            }
            let f = m.feet();
            let room = query.spatial_query.cast_ray((f + Vec3::Y * 0.1).into(), Dir3::Y, 9.0, true, &filter).map_or(9.0, |h| h.distance as f32 + 0.1);
            println!("{how} {:.2} {:.2} {:.2} {room:.2} {blocked}", f.x, f.y, f.z);
            count += 1;
        }
        println!("{how} reached {count} places");
    }
    exit.write(AppExit::Success);
}

/// A number from 0 to 1 that is always the same for the same place.
fn dice(p: Vec2, k: f32) -> f32 {
    ((p.x * 12.9898 + p.y * 78.233 + k * 37.719).sin() * 43758.547).rem_euclid(1.0)
}

pub fn sift(mut sieve: ResMut<Sieve>, area: Res<CurrentArea>, firm: Firm, query: MoveAndSlide, player: Single<(Entity, &mut Motion, &mut MoveMode), With<Player>>, mut exit: MessageWriter<AppExit>) {
    let sieve = &mut *sieve;
    let (me, mut body, mut mode) = player.into_inner();
    let b = area.layout.bounds;
    if sieve.squares.is_empty() {
        let many = |a: f32, b: f32| ((b - a) / WIDE).ceil() as usize;
        let (wide, long) = (many(b.min_x, b.max_x), many(b.min_z, b.max_z));
        // To and fro, or the land has to come anew at the end of each row.
        sieve.squares = (0..long).flat_map(|j| (0..wide).map(move |i| (if j % 2 == 0 { i } else { wide - 1 - i }, j))).map(|(i, j)| Vec2::new(b.min_x, b.min_z) + (Vec2::new(i as f32, j as f32) + 0.5) * WIDE).collect();
        println!("{} squares of {WIDE} m, a walker every {} m", sieve.squares.len(), sieve.every);
        // For many machines at once, each with its share: up to this one, which is no longer walked.
        if let Ok(to) = std::env::var("MINDTIDE_SIEVE_TO") {
            sieve.squares.truncate(to.parse().expect("MINDTIDE_SIEVE_TO is a number of squares"));
            println!("walked from {} to {}", sieve.at, sieve.squares.len());
        }
    }
    let Some(&middle) = sieve.squares.get(sieve.at) else {
        let [walked, blocked, fell, late] = sieve.count;
        println!("{} places are left out of the land for the well or a cave, with a floor below", sieve.cut);
        println!("SIEVE {walked} walkers, {fell} fell through; {blocked} places were taken, {late} squares never came, {} holes", sieve.holes);
        exit.write(if fell == 0 && late == 0 && sieve.holes == 0 { AppExit::Success } else { AppExit::error() });
        return;
    };
    let high = Vec3::new(middle.x, 60.0, middle.y);
    *mode = MoveMode::Fly;
    *body = Motion::standing_at(high);
    let there = (-1..=1).all(|i| (-1..=1).all(|j| firm.at(high + Vec3::new(i as f32, 0.0, j as f32) * WIDE * 0.75)));
    sieve.ready = if there { sieve.ready + 1 } else { 0 };
    sieve.waited += 1;
    if sieve.ready < SETTLES && sieve.waited < 3000 {
        return;
    }
    sieve.count[3] += !there as usize;
    let sea = area.def.water_level_y.unwrap_or(-1000.0);
    let (shape, filter) = (motion::body_collider(), SpatialQueryFilter::from_excluded_entities([me]).with_mask(!LOOSE));
    let solids = Solids { query: &query, shape: &shape, filter: &filter };
    let land = |e: Entity| firm.is_land(e);
    let space = &query.spatial_query;
    let many = (WIDE / sieve.every) as i32;
    for k in 0..many * many {
        let p = middle - WIDE * 0.5 + (Vec2::new((k % many) as f32, (k / many) as f32) + 0.5) * sieve.every;
        let from = Vec3::new(p.x, 400.0, p.y);
        let Some(hit) = space.cast_ray_predicate(from, Dir3::NEG_Y, 800.0, true, &filter, &land) else {
            // Sea, or a hole: only the land's own data can say.
            if let Some(high) = firm.drawn(from).filter(|high| *high > sea) {
                // The well's shaft and the mouth of the cave are cut out of the land, and have a floor of their own.
                let floor = space.cast_ray(from.with_y(high + 0.3).into(), Dir3::NEG_Y, 40.0, true, &filter);
                if firm.cut(from) && floor.is_some() {
                    sieve.cut += 1;
                    continue;
                }
                sieve.holes += 1;
                if sieve.holes <= 20 {
                    println!("HOLE at {:.2}: the land is drawn there, and nothing is solid", from.with_y(high));
                }
            }
            continue;
        };
        let start = from.with_y(400.0 - hit.distance);
        if start.y < sea - 0.3 {
            continue;
        }
        let mut m = Motion::standing_at(start + Vec3::Y * 0.08);
        if !space.shape_intersections(&shape, m.pos + Vec3::Y * 0.05, Quat::IDENTITY, &filter).is_empty() {
            sieve.count[1] += 1;
            continue;
        }
        sieve.count[0] += 1;
        let turn = dice(p, 0.0) * std::f32::consts::TAU;
        let wish = Vec3::new(turn.cos(), 0.0, turn.sin()) * if dice(p, 1.0) < 0.7 { 8.4 } else { 4.6 };
        let leaps = dice(p, 2.0) < 0.5;
        for tick in 0..TICKS {
            let before = m;
            let jump = leaps && m.ground.is_some() && tick % 20 == 10;
            motion::advance(&mut m, &solids, wish, jump, TICK);
            let now = under(space, &filter, &land, &m);
            if now != Under::No {
                sieve.count[2] += 1;
                println!("FELL from {start:.2} by {wish:.1}, tick {tick}: {now:?}, feet {:.2}, before {:.2}", m.feet(), before.feet());
                break;
            }
        }
    }
    (sieve.at, sieve.ready, sieve.waited) = (sieve.at + 1, 0, 0);
    if sieve.at % 64 == 0 {
        println!("{} squares, {:?}, {} holes", sieve.at, sieve.count, sieve.holes);
    }
}
