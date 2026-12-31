//! What a tree sounds like that breaks (note 99): the crack, the fall for as long as it takes, the landing. `felling.rs` tells it as
//! `Felled`, the sounds are the bench's (`src/ui/bench.rs`); with the bench off it is a heavy knock at both ends.

use bevy::prelude::*;

use super::broken::bench;
use super::felling::{Felled, Moment};
use super::hearing::HearingSystems;
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Of the trees that crack in the same picture so many are heard, the nearest first, one shortly after the other.
const AT_ONCE: usize = 2;
const APART: f32 = 0.11;
/// Whatever falls for longer than was reckoned, times this and so many seconds, has been put up again.
const LATE: [f32; 2] = [2.0, 2.0];

pub struct TreeCriesPlugin;

impl Plugin for TreeCriesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut falling: ResMut<Falling>| *falling = Falling::default())
            .init_resource::<Falling>()
            .add_systems(Update, cry.in_set(HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

#[derive(Resource, Default)]
struct Falling {
    /// For each tree that falls, in how many seconds it is given up.
    trees: Vec<f32>,
    /// Cracks that wait for their turn.
    wait: Vec<(f32, Felled)>,
}

/// 0 a young tree, 1 one of the largest.
fn large(tree: &Felled) -> f32 {
    (0.5 * (tree.tall - 3.0) / 17.0 + 0.5 * (tree.thick - 0.06) / 0.44).clamp(0.0, 1.0)
}

/// One second is 0, four are 1.
fn long(takes: f32) -> f32 {
    (takes.max(1.0).ln() / 4.0f32.ln()).clamp(0.0, 1.0)
}

/// What is heard of it: the name, and force, size and length.
fn sounds(tree: &Felled, last: bool) -> Vec<(&'static str, [f32; 3])> {
    match tree.what {
        Moment::Cracks { force, takes } => vec![("tree_crack", [force, large(tree), 0.0]), ("tree_falls", [force, large(tree), long(takes)])],
        Moment::Lands { fast } => vec![("tree_lands", [(fast / 22.0).clamp(0.1, 1.0), large(tree), last as u8 as f32])],
        Moment::Lies => vec![],
    }
}

impl Falling {
    /// What happened now, and what of it is heard in this picture; with each whether no other tree still falls.
    fn step(&mut self, dt: f32, ear: Vec3, told: Vec<Felled>) -> Vec<(Felled, bool)> {
        self.trees.retain_mut(|left| {
            *left -= dt;
            *left > 0.0
        });
        self.wait.iter_mut().for_each(|w| w.0 -= dt);
        let mut now = vec![];
        let mut cracks = vec![];
        for tree in told {
            match tree.what {
                Moment::Cracks { takes, .. } => {
                    self.trees.push(takes * LATE[0] + LATE[1]);
                    cracks.push(tree);
                }
                Moment::Lands { .. } => {
                    // Which one it was does not matter, only how many are left.
                    self.trees.pop();
                    now.push((tree, self.trees.is_empty()));
                }
                Moment::Lies => {}
            }
        }
        cracks.sort_by(|a, b| a.at.distance(ear).total_cmp(&b.at.distance(ear)));
        self.wait.extend(cracks.into_iter().take(AT_ONCE).enumerate().map(|(n, tree)| (n as f32 * APART, tree)));
        self.wait.retain(|(left, tree)| {
            if *left <= 0.0 {
                now.push((*tree, false));
            }
            *left > 0.0
        });
        now
    }
}

fn cry(time: Res<Time>, switches: Res<Switches>, ear: Single<&Transform, With<PlayerCamera>>, mut told: MessageReader<Felled>, mut falling: ResMut<Falling>, mut ui: MessageWriter<ToUi>) {
    let told: Vec<Felled> = told.read().copied().collect();
    if told.is_empty() && falling.trees.is_empty() && falling.wait.is_empty() {
        return;
    }
    let bench = bench(&switches);
    for (tree, last) in falling.step(time.delta_secs(), ear.translation, told) {
        let off = tree.at - ear.translation;
        for (what, turns) in sounds(&tree, last) {
            if bench {
                ui.write(ToUi::Tree { what, turns, off: off.to_array() });
            } else if what != "tree_falls" {
                let gain = (1.0 / (1.0 + off.length() / 14.0)).min(1.0);
                let mass = 60.0 + 1200.0 * tree.thick;
                ui.write(ToUi::Knock { stone: false, mass, force: 0.5 + 0.5 * turns[0], off: off.to_array(), old: ("knock_heavy", gain, off.normalize_or_zero().to_array()) });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(x: f32, what: Moment) -> Felled {
        Felled { at: Vec3::X * x, what, tall: 9.0, thick: 0.15, needles: true }
    }

    #[test]
    fn a_tree_cracks_falls_and_lands() {
        let mut falling = Falling::default();
        let now = falling.step(0.02, Vec3::ZERO, vec![tree(5.0, Moment::Cracks { force: 0.8, takes: 2.0 })]);
        let heard: Vec<_> = now.iter().flat_map(|(t, last)| sounds(t, *last)).collect();
        assert_eq!(heard.iter().map(|h| h.0).collect::<Vec<_>>(), ["tree_crack", "tree_falls"]);
        assert!((heard[1].1[2] - 0.5).abs() < 0.01, "two seconds are half way from one to four");
        let now = falling.step(2.0, Vec3::ZERO, vec![tree(5.0, Moment::Lands { fast: 11.0 })]);
        assert_eq!(sounds(&now[0].0, now[0].1), [("tree_lands", [0.5, large(&now[0].0), 1.0])], "none falls any more");
        assert!(sounds(&tree(0.0, Moment::Lies), true).is_empty());
        assert!(long(0.2) == 0.0 && long(9.0) == 1.0);
    }

    #[test]
    fn a_grove_is_two_cracks_and_the_fall_goes_on_until_the_last_lies() {
        let mut falling = Falling::default();
        let all = (1..=6).rev().map(|n| tree(n as f32, Moment::Cracks { force: 0.8, takes: 2.0 })).collect();
        let first = falling.step(0.02, Vec3::ZERO, all);
        assert!(first.len() == 1 && first[0].0.at.x == 1.0, "the nearest at once");
        let next: Vec<_> = (0..20).flat_map(|_| falling.step(0.02, Vec3::ZERO, vec![])).collect();
        assert!(next.len() == 1 && next[0].0.at.x == 2.0);
        for n in 1..=6 {
            let now = falling.step(0.02, Vec3::ZERO, vec![tree(n as f32, Moment::Lands { fast: 9.0 })]);
            assert_eq!(now[0].1, n == 6, "{n}");
        }
        // One that was put up again in mid-fall is not waited for.
        falling.step(0.02, Vec3::ZERO, vec![tree(1.0, Moment::Cracks { force: 0.8, takes: 2.0 })]);
        falling.step(7.0, Vec3::ZERO, vec![]);
        assert!(falling.trees.is_empty());
    }
}
