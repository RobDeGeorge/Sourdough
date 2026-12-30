//! What the ship sounds like when she takes harm (note 102): a blow, a pod that misses a beat, the alarm, and the end of her. `ship_wreck.rs`
//! tells what happened, the sounds are the bench's (`src/ui/bench.rs`).

use bevy::prelude::*;

use super::hearing::{HearingSystems, of_a_gun};
use super::ship::Ship;
use super::wreck::{FUSE, Stage, Told};
use super::ShipNews;
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Seconds between two calls of the alarm: as it begins, and just before the end.
const CALLS: [f32; 2] = [1.0, 0.28];
/// A blow of so many metres a second is as loud as it gets.
const HARDEST: f32 = 38.0;

/// Calls faster and faster, for as long as she can still be left.
#[derive(Resource, Default)]
struct Alarm {
    /// Seconds since it began.
    on: Option<f32>,
    next: f32,
}

impl Alarm {
    fn told(&mut self, what: Told) {
        match what {
            Told::Now(Stage::Lost) => *self = Self { on: Some(0.0), next: 0.0 },
            Told::Now(_) | Told::Blast => self.on = None,
            Told::Hit(_) | Told::Cough => {}
        }
    }

    /// Does it call now?
    fn step(&mut self, dt: f32) -> bool {
        let Some(on) = &mut self.on else { return false };
        let calls = *on >= self.next;
        if calls {
            self.next = *on + CALLS[0] + (CALLS[1] - CALLS[0]) * (*on / FUSE).min(1.0);
        }
        *on += dt;
        calls
    }
}

pub struct ShipCriesPlugin;

impl Plugin for ShipCriesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Alarm>()
            .add_systems(OnEnter(AppState::Loading), |mut alarm: ResMut<Alarm>| *alarm = Alarm::default())
            .add_systems(Update, cry.in_set(HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

fn cry(
    time: Res<Time>,
    switches: Res<Switches>,
    ear: Single<&Transform, With<PlayerCamera>>,
    ships: Query<&Ship>,
    mut news: MessageReader<ShipNews>,
    mut alarm: ResMut<Alarm>,
    mut ui: MessageWriter<ToUi>,
) {
    let mut say = |what: &'static str, at: Vec3, loud: f32| {
        let off = at - ear.translation;
        let near = 1.0 / (1.0 + off.length() / 12.0);
        ui.write(of_a_gun(&switches, &ear, what, at, loud, (loud * near, off.normalize_or_zero().to_array())));
    };
    for ShipNews { at, what } in news.read() {
        alarm.told(*what);
        match what {
            Told::Hit(hard) => say("ship_hit", *at, 0.35 + 0.65 * (hard / HARDEST).clamp(0.0, 1.0)),
            Told::Cough => say("ship_cough", *at, 1.0),
            Told::Blast => say("ship_blast", *at, 1.0),
            Told::Now(_) => {}
        }
    }
    if alarm.step(time.delta_secs())
        && let Some(ship) = ships.iter().next()
    {
        say("ship_alarm", ship.craft.pos + Vec3::Y * 1.4, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alarm_calls_faster_and_faster_and_ends_with_her() {
        let mut alarm = Alarm::default();
        assert!(!alarm.step(0.01));
        alarm.told(Told::Now(Stage::Lost));
        let calls: Vec<f32> = (0..500).filter(|_| alarm.step(0.01)).map(|_| 0.0).collect();
        assert!((7..=12).contains(&calls.len()), "{}", calls.len());
        alarm.told(Told::Blast);
        assert!((0..500).all(|_| !alarm.step(0.01)));

        alarm.told(Told::Now(Stage::Lost));
        let at: Vec<usize> = (0..500).filter(|_| alarm.step(0.01)).collect();
        let gaps: Vec<usize> = at.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(at[0] == 0 && gaps.windows(2).all(|g| g[1] <= g[0] + 1) && gaps[gaps.len() - 1] < 50, "{gaps:?}");
        // Mended from the page of the makers.
        alarm.told(Told::Now(Stage::Whole));
        assert!(!alarm.step(1.0));
    }
}
