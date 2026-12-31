//! Songbirds in the trees by day, and an owl by night. Every tree has its number, and of the trees round about those with
//! the lowest have the birds: always the same trees and the same kinds, so whoever comes back finds them again. They are heard and not seen; `ui/nature.rs` has the owner's sound
//! engine sing them, each from its own tree. They hold their breath in the rain, when somebody stands under their tree, and
//! while the werewolf is about. Switch `songbirds`.

use std::hash::{Hash, Hasher};

use bevy::prelude::*;

use super::day::Now;
use super::origin::Origin;
use super::prowl::Hush;
use super::timber::Timber;
use crate::messages::{PERCHES, Perch, ToUi};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// One bird to so many trees, where there are few.
const LIVES: usize = 2;
/// They are looked for so near, and forgotten a little further off, or one on the edge would come and go.
const NEAR: f32 = 38.0;
const GONE: f32 = 50.0;
/// Two birds do not sing from one crown.
const APART: f32 = 7.0;
/// The owl keeps off.
const OWL: std::ops::Range<f32> = 20.0..45.0;
/// The engine's kinds of songbird, and behind them the owl.
const KINDS: u32 = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sits {
    key: u32,
    kind: u8,
    /// In the world's own numbers: the middle may move.
    at: Vec3,
}

#[derive(Default)]
struct Wood {
    sits: Vec<Sits>,
    look: f32,
    tell: f32,
    told: bool,
}

pub struct SongbirdsPlugin;

impl Plugin for SongbirdsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sing.run_if(in_state(AppState::Playing)));
    }
}

/// The number of the tree that stands there, whoever asks and from wherever they came.
fn number(at: Vec3) -> u32 {
    let mut h = std::hash::DefaultHasher::new();
    ((at.x * 4.0).round() as i32, (at.z * 4.0).round() as i32).hash(&mut h);
    h.finish() as u32
}

/// Who lives in these trees, for somebody at `ear`: those who were there stay as long as they are not left far behind.
fn choose(was: &[Sits], ear: Vec3, night: bool, trees: impl Iterator<Item = (Vec3, u32)>) -> Vec<Sits> {
    let away = |at: Vec3| (at - ear).xz().length();
    let mut all: Vec<Sits> = was.iter().filter(|s| (s.kind as u32 == KINDS) == night && away(s.at) < GONE).copied().collect();
    let mut free: Vec<Sits> = trees
        .filter(|(at, _)| if night { OWL.contains(&away(*at)) } else { away(*at) < NEAR })
        .map(|(at, key)| Sits { key, kind: if night { KINDS } else { key % KINDS } as u8, at })
        .collect();
    free.sort_by_key(|s| s.key);
    let most = if night { 1 } else { PERCHES.min(free.len().div_ceil(LIVES)) };
    for s in free {
        if all.len() >= most {
            break;
        }
        if all.iter().all(|a| a.key != s.key && a.at.distance(s.at) > APART) {
            all.push(s);
        }
    }
    all
}

/// How much keeps one of them silent: 0 nothing, 1 everything.
fn hushed(away: f32, rain: f32, storm: f32, calm: f32) -> f32 {
    let close = 1.0 - ((away - 5.0) / 5.0).clamp(0.0, 1.0);
    // They feel a thunderstorm come: it is still before the first drop, long before the first strike.
    (close * 0.9).max(rain * 0.95).max(storm / 0.2).max(1.0 - calm).clamp(0.0, 1.0)
}

/// How much they sing: most at sunrise, less by noon, and once more towards the evening.
fn eager(hour: f32) -> f32 {
    let bump = |at: f32, wide: f32| (-((hour - at) / wide).powi(2)).exp();
    (0.3 + 0.7 * bump(6.8, 1.6) + 0.3 * bump(18.0, 1.4)).min(1.0)
}

fn sing(
    time: Res<Time>,
    switches: Res<Switches>,
    (now, origin, calm): (Option<Res<Now>>, Res<Origin>, Res<Hush>),
    ear: Single<&Transform, With<PlayerCamera>>,
    trees: Query<(&Timber, &GlobalTransform)>,
    mut wood: Local<Wood>,
    (mut ui, mut lasting): (MessageWriter<ToUi>, ResMut<super::real_space::Lasting>),
) {
    let dt = time.delta_secs();
    wood.tell -= dt;
    wood.look -= dt;
    if wood.tell > 0.0 {
        return;
    }
    wood.tell = 0.1;
    let off = origin.0.as_vec2();
    let off = Vec3::new(off.x, 0.0, off.y);
    let ear = ear.translation + off;
    let dark = now.as_ref().map_or(0.0, |n| n.dark());
    // At dusk the last ones have gone before the owl begins.
    let (day, night) = (dark < 0.55, dark > 0.9);
    if !switches.on("songbirds") || !day && !night {
        wood.sits.clear();
    } else if wood.look <= 0.0 {
        wood.look = 1.5;
        let found = trees.iter().filter_map(|(timber, at)| {
            let at = at.compute_transform();
            let place = at.translation + off;
            ((place - ear).xz().length() < GONE).then(|| (place, number(place), timber, at))
        });
        // A bird sits high, but not at the top of a redwood.
        let perches = found.filter_map(|(place, n, timber, at)| {
            let top = timber.top()? * at.scale.y;
            Some((place + Vec3::Y * (top * 0.8).min(13.0), n))
        });
        let new = choose(&wood.sits, ear, night, perches);
        if new != wood.sits {
            debug!("songbirds: {:?}", new.iter().map(|s| (s.kind, (s.at - ear).length().round())).collect::<Vec<_>>());
        }
        wood.sits = new;
    }
    if wood.sits.is_empty() && !wood.told {
        return;
    }
    wood.told = !wood.sits.is_empty();
    let (rain, storm) = now.as_ref().map_or((0.0, 0.0), |n| (n.weather.rain, n.weather.storm));
    let much = now.as_ref().map_or(0.6, |n| eager(n.hour));
    let mut birds = [None; PERCHES];
    for (to, s) in birds.iter_mut().zip(&wood.sits) {
        let way = s.at - ear;
        *to = Some(Perch { key: s.key, kind: s.kind, off: way.to_array(), eager: much, hush: hushed(way.length(), rain, storm, calm.0) });
    }
    for s in &wood.sits {
        lasting.say(super::real_space::BIRDS + s.key as u64, s.at);
    }
    ui.write(ToUi::Songs { birds });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wood() -> Vec<(Vec3, u32)> {
        (0..900).map(|i| Vec3::new((i % 30) as f32 * 5.0 + super::super::pseudo_rand(i), 8.0, (i / 30) as f32 * 5.0)).map(|at| (at, number(at))).collect()
    }

    #[test]
    fn the_same_birds_are_there_when_one_comes_back() {
        let trees = wood();
        let here = Vec3::new(70.0, 1.7, 70.0);
        let first = choose(&[], here, false, trees.iter().copied());
        assert_eq!(first.len(), PERCHES);
        let mut all = first.clone();
        for step in 0..40 {
            all = choose(&all, here + Vec3::X * step as f32 * 10.0, false, trees.iter().copied());
        }
        assert!(all.is_empty(), "left behind: {all:?}");
        let again = choose(&all, here, false, trees.iter().rev().copied());
        assert_eq!(first, again);
        let mut kinds: Vec<u8> = first.iter().map(|s| s.kind).collect();
        kinds.sort();
        kinds.dedup();
        assert!(kinds.len() > 2 && kinds.iter().all(|k| (*k as u32) < KINDS), "{kinds:?}");
    }

    #[test]
    fn nobody_changes_trees_while_one_walks_a_little() {
        let trees = wood();
        let here = Vec3::new(70.0, 1.7, 70.0);
        let first = choose(&[], here, false, trees.iter().copied());
        assert_eq!(first, choose(&first, here + Vec3::new(3.0, 0.0, -2.0), false, trees.iter().copied()));
    }

    #[test]
    fn a_few_trees_have_a_bird_too() {
        for n in 1..12 {
            let trees = (0..n).map(|i| Vec3::new(i as f32 * 8.0 - 30.0, 6.0, 5.0)).map(|at| (at, number(at)));
            let there = choose(&[], Vec3::ZERO, false, trees).len();
            assert!((1..=6).contains(&there), "{n} trees, {there} birds");
        }
    }

    #[test]
    fn by_night_there_is_one_owl_and_not_overhead() {
        let trees = wood();
        let here = Vec3::new(70.0, 1.7, 70.0);
        let day = choose(&[], here, false, trees.iter().copied());
        let night = choose(&day, here, true, trees.iter().copied());
        assert!(night.len() == 1 && night[0].kind as u32 == KINDS && (night[0].at - here).xz().length() > 20.0);
    }

    #[test]
    fn they_hold_their_breath() {
        assert!(hushed(2.0, 0.0, 0.0, 1.0) > 0.8 && hushed(20.0, 0.0, 0.0, 1.0) == 0.0 && hushed(20.0, 1.0, 0.0, 1.0) > 0.9 && hushed(20.0, 0.0, 0.0, 0.0) == 1.0);
        // A thunderstorm comes up out of a blue sky: silent before it rains, and before lightning strikes (at 0.6).
        use super::super::weather::{Kind, Weather};
        let mut now = Weather::from(Kind::Clear);
        while hushed(20.0, now.rain, now.storm, 1.0) < 1.0 {
            now = now.towards(Kind::Storm.into(), 0.01);
        }
        assert!(now.rain == 0.0 && now.storm < 0.3, "{now:?}");
        assert!(eager(6.5) > 0.9 && eager(12.5) < 0.4 && eager(18.0) > 0.5);
    }
}
