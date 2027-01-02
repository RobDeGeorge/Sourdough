//! What the Skimmer sounds like (note 155): her fan, that starts up, pulls and runs down with a weight of its own, the air past whoever
//! rides her, the spray under her floats, her hop, and how she touches down. The sounds are the bench's (`src/ui/bench.rs`), behind the
//! switch `skimmer_sound`.

use bevy::prelude::*;

use super::hearing::{HearingSystems, happens};
use super::real_space::{self, Lasting};
use super::skim::{Ride, Sledge};
use super::skimmer::Skimmer;
use crate::messages::{Skims, ToUi};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Over the mouth of her engine: within it her own hull would stand before the sound.
const HEARD: Vec3 = Vec3::new(0.0, 1.75, 1.90);
/// Seconds from one word about her to the next.
const WAITS: f32 = 0.05;
/// How many seconds the fan takes to come up to what is asked, and to run down. Light blades in a duct: quicker than the big ship.
const TURNS: [f32; 2] = [0.28, 0.60];
/// As fast as the air goes by with the burner, metres a second; and from here to there she throws up water.
const FASTEST: f32 = 38.0;
const THROWS: [f32; 2] = [3.0, 25.0];
/// In the air longer than this, and coming down faster, she is heard to land; `HARD` is as hard as it gets. Metres a second, as her air
/// begins to bear her: after a full hop that is 1.7, for it reaches far down.
const FLEW: f32 = 0.20;
const SOFT: f32 = 1.0;
const HARD: f32 = 4.5;

/// What is left of her from one picture to the next.
#[derive(Default)]
struct Fan {
    spin: f32,
    pressed: f32,
    /// How long she has been in the air, and how fast she came down.
    flew: f32,
    falls: f32,
    /// Seconds since her last kick: where that gets less she has kicked anew, or been put back home.
    since: f32,
}

impl Fan {
    /// So she sounds now, without where; and whether she hops, lands or kicks, and how hard, 0 to 1.
    fn step(&mut self, s: &Sledge, goes: Ride, afloat: bool, dt: f32) -> (Skims, [Option<f32>; 3]) {
        let (gas, pace) = (goes.gas.clamp(0.0, 1.0), s.vel.length());
        let (fast, burn) = ((pace / FASTEST).clamp(0.0, 1.0), if goes.burn { gas } else { 0.0 });
        let flies = s.aloft > 0.06;
        let lean = (s.roll.abs() / 0.5).clamp(0.0, 1.0);
        // With nothing under her the air has an easy way out, and the fan races.
        let want = s.power * (0.30 + 0.28 * gas + 0.20 * fast + 0.20 * burn + 0.05 * lean + if flies { 0.10 } else { 0.0 });
        self.spin += (want - self.spin) * (1.0 - (-dt / TURNS[usize::from(want < self.spin)]).exp());

        let hops = (s.pressed < self.pressed && self.pressed > 0.15 && s.vel.y > 1.0 && s.aloft < 0.12).then_some(self.pressed);
        self.pressed = s.pressed;
        let kicks = (s.since < self.since && s.since < 0.5).then_some(1.0);
        self.since = s.since;
        let lands = (!flies && self.flew > FLEW && self.falls > SOFT).then(|| (self.falls / HARD).min(1.0));
        if flies {
            (self.flew, self.falls) = (s.aloft, -s.vel.y);
        } else {
            (self.flew, self.falls) = (0.0, 0.0);
        }

        let low = afloat && !flies && s.power > 0.1;
        let spray = if low { ((pace - THROWS[0]) / (THROWS[1] - THROWS[0])).clamp(0.0, 1.0) } else { 0.0 };
        let push = (gas * (0.45 + 0.55 * burn) * if flies { 0.35 } else { 1.0 }).max(1.0 - s.since / 0.5) * s.power;
        (Skims { spin: self.spin, push, lean, press: s.pressed, fast: fast.powf(0.8), spray, ..default() }, [hops, lands, kicks])
    }
}

pub struct SkimmerCriesPlugin;

impl Plugin for SkimmerCriesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, cry.in_set(HearingSystems).in_set(crate::state::Playing))
            // Nobody tells of her any more: else she hums on through the loading.
            .add_systems(OnExit(AppState::Playing), |mut ui: MessageWriter<ToUi>| _ = ui.write(ToUi::Skims(Skims::default())));
    }
}

fn cry(
    time: Res<Time>,
    switches: Res<Switches>,
    ear: Single<&Transform, With<PlayerCamera>>,
    hers: Query<(&Skimmer, &Transform), Without<PlayerCamera>>,
    mut lasting: ResMut<Lasting>,
    (mut fan, mut wait, mut told): (Local<Fan>, Local<f32>, Local<bool>),
    mut ui: MessageWriter<ToUi>,
) {
    let her = hers.iter().next().filter(|_| switches.on("skimmer_sound"));
    let Some((her, at)) = her else {
        if std::mem::take(&mut *told) {
            *fan = Fan::default();
            ui.write(ToUi::Skims(Skims::default()));
        }
        return;
    };
    let (sledge, goes, afloat, ridden) = her.heard();
    let (is, [hops, lands, kicks]) = fan.step(sledge, goes, afloat, time.delta_secs());
    let under = at.transform_point(Vec3::Y * 0.3);
    if let Some(much) = hops {
        ui.write(happens(&ear, "skimmer_hop", under, much, 12.0));
    }
    if let Some(much) = kicks {
        ui.write(happens(&ear, "skimmer_boost", under, much, 9.0));
    }
    if let Some(hard) = lands {
        ui.write(happens(&ear, "skimmer_lands", under, hard, 16.0));
    }
    let sounds = is.spin > 0.015 || is.spray > 0.0;
    let place = at.transform_point(HEARD);
    if sounds {
        lasting.say(real_space::SKIMMER, place);
    }
    *wait -= time.delta_secs();
    // When she has fallen silent that is told once.
    if *wait > 0.0 && sounds || !sounds && !*told {
        return;
    }
    *wait = WAITS;
    *told = sounds;
    ui.write(ToUi::Skims(if sounds { Skims { off: (place - ear.translation).to_array(), aboard: ridden, ..is } } else { Skims::default() }));
}

#[cfg(test)]
mod tests {
    use super::super::skim::Feel;
    use super::*;

    const DT: f32 = 1.0 / 64.0;

    /// Sit down, idle, off, burner, a hard curve, a hop, over the sea, let go and get off: what the rider does at `t`.
    fn rides(t: f32) -> Ride {
        Ride {
            on: (0.8..19.6).contains(&t),
            gas: if (4.6..17.0).contains(&t) { 1.0 } else if (17.8..19.6).contains(&t) { -1.0 } else { 0.0 },
            burn: (7.0..10.0).contains(&t),
            turn: if (10.0..11.6).contains(&t) { 1.0 } else { 0.0 },
            press: (12.2..12.8).contains(&t) || (13.1..13.3).contains(&t),
        }
    }

    fn ride(seconds: f32) -> Vec<(f32, Skims, [Option<f32>; 3])> {
        let (mut s, mut fan) = (Sledge::resting(Vec3::ZERO, 0.0), Fan::default());
        (0..(seconds / DT) as usize)
            .map(|i| {
                let t = i as f32 * DT;
                let sea = t > 14.3;
                let under = s.springs(DT).map(|p| if sea { 0.10 * (p.x * 0.5 + p.z * 0.35 + t).sin() } else { 0.02 * (p.z * 0.9).sin() });
                s.step(&Feel::default(), rides(t), under, sea, DT);
                let (is, heard) = fan.step(&s, rides(t), sea, DT);
                (t, is, heard)
            })
            .collect()
    }

    #[test]
    fn her_fan_follows_the_hand_and_runs_down() {
        let all = ride(24.0);
        let at = |t: f32| all.iter().find(|a| a.0 >= t).unwrap().1;
        println!("idle {:.2}, gas {:.2}, burner {:.2}, off {:.3}", at(4.4).spin, at(6.9).spin, at(9.9).spin, at(23.9).spin);
        assert_eq!(at(0.5).spin, 0.0);
        assert!((0.25..0.36).contains(&at(4.4).spin) && at(4.4).push == 0.0);
        assert!(at(6.9).spin > at(4.4).spin + 0.3 && at(9.9).spin > at(6.9).spin + 0.2 && at(9.9).push > 0.9);
        // She comes up in about a second, and after her last rider is off the fan still turns for a while, then stands.
        assert!(at(1.2).spin < 0.12 && at(2.6).spin > 0.2);
        assert!(at(20.2).spin > 0.05 && at(23.9).spin < 0.015);
        assert!(at(11.3).lean > 0.5 && at(9.0).lean < 0.3, "{} {}", at(11.3).lean, at(9.0).lean);
        assert!(at(16.5).spray > 0.7 && at(9.0).spray == 0.0);
        assert!(all.iter().all(|a| [a.1.spin, a.1.push, a.1.lean, a.1.press, a.1.fast, a.1.spray].iter().all(|v| (0.0..=1.1).contains(v))));
    }

    #[test]
    fn one_hop_is_heard_once_and_so_is_its_end() {
        let all = ride(24.0);
        let when = |k: usize| all.iter().filter_map(|a| a.2[k].map(|v| (a.0, v))).collect::<Vec<_>>();
        let (hops, lands, kicks) = (when(0), when(1), when(2));
        println!("hops {hops:?}, lands {lands:?}");
        assert!(hops.len() == 1 && hops[0].1 > 0.9);
        assert!(kicks.len() == 1 && (13.05..13.2).contains(&kicks[0].0), "{kicks:?}");
        assert!(lands.len() == 1 && lands[0].0 > hops[0].0 + 0.5 && lands[0].1 > 0.3, "{lands:?}");
    }

    /// `SKIM_RIDE=<file>`: the ride, for `her_ride_to_listen_to` in `src/ui/bench.rs`.
    #[test]
    #[ignore]
    fn write_her_ride() {
        let rows: Vec<[f32; 10]> = ride(23.0).into_iter().map(|(t, s, [a, b, c])| [t, s.spin, s.push, s.lean, s.press, s.fast, s.spray, a.unwrap_or(0.0), b.unwrap_or(0.0), c.unwrap_or(0.0)]).collect();
        std::fs::write(std::env::var("SKIM_RIDE").unwrap(), serde_json::to_string(&rows).unwrap()).unwrap();
    }
}
