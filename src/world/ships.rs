//! How the ship and the Skimmer go, moved while one flies or rides: every number of it with its limits and the page's words.
//! The ship's own flight is `flight.rs`, the Skimmer's ride `skim.rs`, the page `ui/desktop/ships.rs`. Switch `ships_page`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::flight::Feels;
use super::skim;
use crate::switches::Switches;
use crate::tries::{Line, Numbers, Tries, line, turned};

/// The parts of the page.
pub const PARTS: [&str; 2] = ["Ship", "Skimmer"];

/// A number with how it was built, its least and its most.
pub struct Number {
    pub line: Line,
    usual: f32,
    least: f32,
    most: f32,
}

const fn number([usual, least, most]: [f32; 3], line: Line) -> Number {
    Number { line, usual, least, most }
}

/// So much of what is missing every second: the page says how long it takes instead.
pub const RATE: &str = "a second";
/// The same the other way round, in seconds.
pub const TAKES: &str = "s to settle";
/// Radians, which the page shows as degrees.
pub const ANGLE: &str = "rad";
pub const SPINS: &str = "rad/s";

pub static NUMBERS: [Number; 33] = [
    number([17.0, 8.0, 38.0], line(0, "ship_cruise", "How Fast She Flies", "m/s", 1.0, "Flying on without Shift.")),
    number([61.0, 42.0, 90.0], line(0, "ship_hurry", "How Fast in a Hurry", "m/s", 1.0, "With Shift held and the burner lit. 61 is 220 km/h.")),
    number([0.75, 0.2, 3.0], line(0, "ship_gathers", "How Soon She Gets There", RATE, 0.05, "How long she takes to her full speed. More is quicker off the mark, less is heavier.")),
    number([0.75, 0.0, 3.0], line(0, "ship_push", "How Hard the Burner Kicks", RATE, 0.05, "What the burner adds to that when you hold Shift. More presses you into the seat, at nothing the burner is only a flame.")),
    number([0.85, 0.2, 3.0], line(0, "ship_brakes", "How Hard She Brakes", RATE, 0.05, "How soon she slows when you let go, or fly slower. More stops her short, less lets her run on.")),
    number([1.45, 0.4, 3.0], line(0, "ship_turns", "How Quickly She Turns", SPINS, 0.05, "The fastest her bow comes round, when you look far to the side. More is nimble, less is a big ship.")),
    number([2.4, 1.0, 5.0], line(0, "ship_follows", "How Closely She Follows", RATE, 0.1, "How soon her bow is where you look. More hangs on your eyes, less comes after them slowly.")),
    number([1.1, 0.2, 5.0], turned(line(0, "ship_grips", "How Far She Drifts", RATE, 0.1, "How long she still slides the old way after a turn. More is like ice, less is like rails."))),
    number([0.75, 0.0, 1.2], line(0, "ship_leans", "How Far She Leans", ANGLE, 0.05, "How far she lies over in a curve at the most. It is only seen and felt, she turns no quicker for it.")),
    number([8.0, 2.0, 25.0], line(0, "ship_climbs", "How Fast She Climbs", "m/s", 0.5, "Straight up, with Space. Half as fast again with Shift.")),
    number([6.5, 2.0, 20.0], line(0, "ship_sinks", "How Fast She Sinks", "m/s", 0.5, "Straight down. Close to the ground she always catches herself.")),
    number([2.2, 0.8, 6.0], line(0, "ship_heeds", "How Soon She Rises", RATE, 0.1, "How soon she goes up or down as you ask. More is at once, less is heavy and soft.")),
    number([6.0, 2.0, 20.0], line(0, "ship_astern", "How Fast She Backs Up", "m/s", 0.5, "Flying backwards.")),
    number([0.9, 0.4, 2.0], line(0, "ship_roll", "How Long a Barrel Roll Is", "s", 0.05, "Left or right twice. Less whips her round, more rolls her over lazily.")),
    number([6.0, 0.0, 14.0], line(0, "ship_aside", "How Far a Roll Carries", "m", 0.5, "How far to the side a barrel roll brings her.")),
    number([9.7, 4.0, 20.0], line(0, "ship_dives", "How Fast Under Water", "m/s", 0.5, "Diving on without Shift.")),
    number([14.0, 6.0, 30.0], line(0, "ship_dives_fast", "Under Water in a Hurry", "m/s", 0.5, "The same with Shift. Never slower than without.")),
    number([4.0, 1.5, 10.0], line(0, "ship_heaves", "Up and Down Under Water", "m/s", 0.25, "Straight up and down below the surface. Coming up fast she leaps out.")),
    number([25.0, 8.0, 45.0], line(1, "skimmer_fast", "How Fast She Goes", "m/s", 1.0, "Full gas without Shift.")),
    number([38.0, 10.0, 65.0], line(1, "skimmer_burn", "How Fast in a Hurry", "m/s", 1.0, "The same with the burner. Never slower than without.")),
    number([1.24, 0.4, 4.0], turned(line(1, "skimmer_eager", "How Soon She Gets There", TAKES, 0.05, "How long she takes to her full speed. More is quicker off the mark."))),
    number([14.0, 4.0, 40.0], line(1, "skimmer_brakes", "How Hard She Brakes", "m/s²", 1.0, "Holding back while she still goes on. More stops her short.")),
    number([1.9, 0.6, 4.0], line(1, "skimmer_turns", "How Quickly She Turns", SPINS, 0.1, "How quickly her bow comes round when she is slow. At full speed it is less than half of that.")),
    number([1.7, 0.3, 8.0], turned(line(1, "skimmer_grip", "How Far She Drifts", RATE, 0.1, "How long a slide in a curve goes on while you give gas. More is like ice, less is like rails."))),
    number([3.6, 0.5, 12.0], turned(line(1, "skimmer_catches", "How Far Off the Gas", RATE, 0.1, "The same once you let go of the gas: then she catches herself."))),
    number([0.6, 0.0, 1.0], line(1, "skimmer_lean", "How Far She Leans", ANGLE, 0.05, "How far she lies into a fast curve.")),
    number([1.5, 0.3, 5.0], line(1, "skimmer_hop", "How High She Hops", "m", 0.1, "Press her down with Space and let go.")),
    number([1.5, 0.0, 6.0], line(1, "skimmer_kick", "How High the Boost Kicks", "m", 0.1, "Space again in the air: so much higher she goes.")),
    number([9.0, 0.0, 25.0], line(1, "skimmer_kicks_on", "How Far the Boost Pushes", "m/s", 0.5, "So much faster she is after it, the way she points.")),
    number([1.0, 0.0, 3.0], line(1, "skimmer_kicks", "Boosts in the Air", "", 1.0, "How many she has in one flight. She is ready again a moment after she lands.")),
    number([1.0, 0.4, 2.0], line(1, "skimmer_high", "How High She Rides", "m", 0.05, "Over the ground and the sea. Low is quicker to look at, high passes over more.")),
    number([7.0, 3.0, 14.0], line(1, "skimmer_stiff", "How Stiff Her Springs Are", "", 0.5, "More feels every stone, less floats and dips.")),
    number([0.5, 0.25, 1.5], line(1, "skimmer_soft", "How Soon She Steadies", "", 0.05, "Less and she rocks on after a bump, more and she lies like a board.")),
];

/// For `Tries`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Goes;

impl Numbers for Goes {
    fn limits(name: &str) -> Option<(f32, f32)> {
        NUMBERS.iter().find(|n| n.line.name == name).map(|n| (n.least, n.most))
    }

    fn usual(name: &str) -> Option<f32> {
        NUMBERS.iter().find(|n| n.line.name == name).map(|n| n.usual)
    }
}

/// What the player has set, over how the two were built. Kept from one game to the next by the page.
#[derive(Resource, Clone, Debug, PartialEq, Default, Serialize, Deserialize, Deref, DerefMut)]
#[serde(transparent)]
pub struct Ships(pub Tries<Goes>);

impl Ships {
    pub(super) fn flies(&self) -> Feels {
        let mut f = Feels::default();
        for (name, to) in &self.moved {
            let goes = match name.as_str() {
                "ship_cruise" => &mut f.cruise,
                "ship_hurry" => &mut f.hurry,
                "ship_gathers" => &mut f.gathers,
                "ship_push" => &mut f.push,
                "ship_brakes" => &mut f.brakes,
                "ship_turns" => &mut f.turns,
                "ship_follows" => &mut f.follows,
                "ship_grips" => &mut f.grips,
                "ship_leans" => &mut f.leans,
                "ship_climbs" => &mut f.climbs,
                "ship_sinks" => &mut f.sinks,
                "ship_heeds" => &mut f.heeds,
                "ship_astern" => &mut f.astern,
                "ship_roll" => &mut f.roll,
                "ship_aside" => &mut f.aside,
                "ship_dives" => &mut f.dives,
                "ship_dives_fast" => &mut f.dives_fast,
                "ship_heaves" => &mut f.heaves,
                _ => continue,
            };
            *goes = *to;
        }
        f
    }

    pub(super) fn rides(&self) -> skim::Feel {
        let mut f = skim::Feel::default();
        for (name, to) in &self.moved {
            let goes = match name.as_str() {
                "skimmer_fast" => &mut f.fast,
                "skimmer_burn" => &mut f.burn,
                "skimmer_eager" => &mut f.eager,
                "skimmer_brakes" => &mut f.brakes,
                "skimmer_turns" => &mut f.turns,
                "skimmer_grip" => &mut f.grip[0],
                "skimmer_catches" => &mut f.grip[1],
                "skimmer_lean" => &mut f.lean,
                "skimmer_hop" => &mut f.hop,
                "skimmer_kick" => &mut f.kick,
                "skimmer_kicks_on" => &mut f.kicks_on,
                "skimmer_kicks" => &mut f.kicks,
                "skimmer_high" => &mut f.high,
                "skimmer_stiff" => &mut f.stiff,
                "skimmer_soft" => &mut f.soft,
                _ => continue,
            };
            *goes = *to;
        }
        f
    }

    /// As built while the page is switched off: what was set is kept, and counts again with it.
    pub(super) fn if_on(ships: Option<&Ships>, switches: &Switches) -> (Feels, skim::Feel) {
        ships.filter(|_| switches.on("ships_page")).map_or_else(Default::default, |s| (s.flies(), s.rides()))
    }
}

pub struct ShipsPlugin;

impl Plugin for ShipsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ships>();
        // `MINDTIDE_SHIPS=ship_cruise=30,skimmer_hop=3`: a walk with other numbers, to see that they reach them.
        #[cfg(feature = "autotest")]
        if let Ok(asked) = std::env::var("MINDTIDE_SHIPS") {
            let set = asked.split(',').map(|one| one.split_once('=').and_then(|(name, v)| Some((name.to_string(), v.parse().ok()?))).expect("MINDTIDE_SHIPS=name=number,…")).collect();
            app.world_mut().resource_mut::<Ships>().take(&set);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::flight::{Craft, Footing, Helm, Rest};
    use super::super::skim::{Ride, Sledge};
    use super::*;

    const DT: f32 = 1.0 / 64.0;

    #[test]
    fn every_number_reaches_its_ship_and_nothing_else() {
        let (flies, rides) = (Feels::default(), skim::Feel::default());
        assert_eq!((Ships::default().flies(), Ships::default().rides()), (flies, rides));
        for (i, n) in NUMBERS.iter().enumerate() {
            let name = n.line.name;
            assert!(n.least < n.usual && n.usual < n.most || n.usual == n.least, "{name}");
            assert!(n.line.step > 0.0 && n.line.step <= (n.most - n.least) / 3.0, "{name}");
            assert!(NUMBERS[..i].iter().all(|o| o.line.name != name && (o.line.part, o.line.title) != (n.line.part, n.line.title)), "{name} twice");
            assert!(n.line.title.len() <= 25, "{name}: too long for its line");
            let mut s = Ships::default();
            s.put(name, n.most, 0.0);
            // The usual of the page is the usual of the ship: with it set by hand it is as built.
            let (f, r) = (s.flies(), s.rides());
            assert_eq!((f != flies, r != rides), (n.line.part == 0, n.line.part == 1), "{name}");
            let mut usual = Ships::default();
            usual.moved.insert(name.into(), n.usual);
            assert_eq!((usual.flies(), usual.rides()), (flies, rides), "{name}");
        }
        assert!(NUMBERS.iter().map(|n| n.line.part).is_sorted());
    }

    /// Off the beach, out over the sea in a hurry, about, a roll, down into the water, up again, back and down.
    fn flight(craft: &mut Craft, mut each: impl FnMut(&mut Craft, usize, f32)) -> Vec<Vec3> {
        let sky = Helm { manned: true, swift: true, dives: true, ..default() };
        let legs = [
            (1.5, Helm { rise: 1.0, ..sky }),
            (4.0, Helm { ahead: 1.0, ..sky }),
            (5.0, Helm { ahead: 1.0, hurry: true, yaw: 1.2, pitch: 0.1, ..sky }),
            (0.1, Helm { ahead: 1.0, hurry: true, yaw: 1.2, roll: 1.0, ..sky }),
            (3.0, Helm { ahead: 1.0, yaw: -1.9, ..sky }),
            (2.0, Helm { yaw: -1.9, ..sky }),
            (2.0, Helm { ahead: -1.0, rise: 0.5, yaw: -1.0, ..sky }),
            (9.0, Helm { ahead: 1.0, yaw: 0.0, pitch: -0.6, ..sky }),
            (3.0, Helm { ahead: 1.0, hurry: true, yaw: 1.0, pitch: -0.1, ..sky }),
            (2.0, Helm { rise: -1.0, yaw: 1.0, ..sky }),
            (6.0, Helm { ahead: 1.0, hurry: true, rise: 1.0, yaw: 1.0, pitch: 0.7, ..sky }),
            (6.0, Helm { rise: -1.0, yaw: 2.0, ..sky }),
        ];
        let mut ends = Vec::new();
        for (leg, (seconds, helm)) in legs.into_iter().enumerate() {
            for _ in 0..(seconds / DT) as usize {
                let water = Some(0.0);
                let was = craft.vel;
                craft.step(&helm, Some(Rest { height: -25.0, up: Vec3::Y }), water, DT);
                each(craft, leg, (craft.vel - was).length() / DT);
            }
            ends.push(craft.pos);
        }
        ends
    }

    fn off() -> Craft {
        at(Vec3::ZERO, 0.3, Footing::Water, Feels::default())
    }

    fn at(pos: Vec3, heading: f32, footing: Footing, feels: Feels) -> Craft {
        let mut craft = Craft::resting(pos, heading);
        // Far out, or the wind turns her back before she dives.
        (craft.footing, craft.feels, craft.edge) = (footing, feels, 2000.0);
        craft
    }

    /// Where the same flight ended, leg by leg, before any of it could be moved (commit c6f8f3fa).
    #[test]
    fn with_all_at_usual_she_flies_as_she_did() {
        let was = [[0.000, 6.851, 0.000], [0.105, 10.423, -46.587], [-224.534, 35.693, -167.298], [-229.794, 36.199, -169.538], [-254.234, 38.404, -225.356], [-244.521, 38.407, -224.520], [-248.491, 44.642, -222.657], [-247.059, -14.120, -336.730], [-262.689, -20.852, -364.476], [-271.931, -25.000, -370.305], [-402.882, 89.644, -454.408], [-473.548, 63.758, -463.291]];
        let goes = flight(&mut off(), |_, _, _| ());
        for (leg, (goes, was)) in goes.iter().zip(was).enumerate() {
            assert!(goes.distance(was.into()) < 0.02, "leg {leg}: {goes} and not {was:?}");
        }
    }

    #[test]
    fn with_all_at_usual_the_skimmer_rides_as_she_did() {
        let was = [[-12.083, 0.329, -28.248], [-31.462, 0.526, -156.007], [-39.230, 0.651, -211.520], [-53.373, 0.917, -219.679], [-59.254, 1.003, -236.710], [-71.618, 1.208, -243.311]];
        let goes = rides(&skim::Feel::default(), |_| ());
        for (leg, (goes, was)) in goes.iter().zip(was).enumerate() {
            assert!(goes.distance(was.into()) < 0.02, "leg {leg}: {goes} and not {was:?}");
        }
    }

    /// Over waves and dunes: off, in a hurry, a curve, a hop, the brakes.
    fn rides(feel: &skim::Feel, mut each: impl FnMut(&Sledge)) -> Vec<Vec3> {
        let land = |p: Vec3| 0.35 * (p.x * 0.23).sin() + 0.5 * (p.z * 0.11).cos();
        let on = Ride { on: true, ..default() };
        let legs = [
            (3.0, Ride { gas: 1.0, ..on }),
            (4.0, Ride { gas: 1.0, burn: true, turn: 0.2, ..on }),
            (2.0, Ride { gas: 1.0, turn: -1.0, ..on }),
            (1.0, Ride { press: true, turn: 1.0, ..on }),
            (2.0, Ride { gas: 0.5, turn: 1.0, ..on }),
            (4.0, Ride { gas: -1.0, ..on }),
        ];
        let mut her = Sledge::resting(Vec3::ZERO.with_y(land(Vec3::ZERO)), 0.4);
        legs.iter()
            .map(|(seconds, ride)| {
                for _ in 0..(seconds / DT) as usize {
                    let under = her.springs(DT).map(land);
                    her.step(feel, *ride, under, false, DT);
                    each(&her);
                }
                her.pos
            })
            .collect()
    }

    /// Every one at its least and at its most, each half of them, and five hundred drawn by lot.
    fn sets() -> Vec<Ships> {
        let all = |pick: &mut dyn FnMut(usize, &Number) -> f32| {
            let mut s = Ships::default();
            NUMBERS.iter().enumerate().for_each(|(i, n)| s.put(n.line.name, pick(i, n), 0.0));
            s
        };
        let mut sets = vec![all(&mut |_, n| n.least), all(&mut |_, n| n.most), all(&mut |i, n| if i % 2 == 0 { n.least } else { n.most }), all(&mut |i, n| if i % 2 == 1 { n.least } else { n.most })];
        for n in &NUMBERS {
            for to in [n.least, n.most] {
                let mut s = Ships::default();
                s.put(n.line.name, to, 0.0);
                sets.push(s);
            }
        }
        let mut lot = 7u32;
        sets.extend((0..500).map(|_| {
            all(&mut |_, n| {
                lot = lot.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                [n.least, n.most, n.usual][(lot >> 16) as usize % 3]
            })
        }));
        sets
    }

    #[test]
    fn no_setting_makes_her_shake_sink_or_run_away() {
        for s in sets() {
            let feels = s.flies();
            let most = feels.hurry.max(feels.dives_fast).max(feels.dives) + feels.climbs.max(feels.sinks) * 1.5 + 40.0;
            let mut craft = at(Vec3::ZERO, 0.3, Footing::Water, feels);
            flight(&mut craft, |c, leg, _| {
                assert!(c.pos.is_finite() && c.vel.is_finite() && c.attitude().is_finite(), "{s:?}");
                assert!(c.vel.length() < most && c.pos.y > -25.1 && c.pos.y < 120.0, "leg {leg} {:?} {:?} {s:?}", c.pos, c.vel);
                assert!(c.bank.abs() <= feels.leans.max(0.41) && c.turn.abs() <= feels.turns.max(0.81), "{s:?}");
            });
            // Looked aside her bow goes there, no further than a hand's breadth past it, and then lies still.
            let mut craft = at(Vec3::Y * 40.0, 0.0, Footing::Air, feels);
            let helm = Helm { manned: true, swift: true, ahead: 1.0, yaw: 1.5, ..default() };
            let mut past = 0f32;
            for tick in 0..64 * 14 {
                craft.step(&helm, None, Some(0.0), DT);
                past = past.max(craft.heading - 1.5);
                assert!(tick < 64 * 12 || (craft.turn.abs() < 0.01 && (craft.heading - 1.5).abs() < 0.02), "she swings: {} {s:?}", craft.turn);
            }
            assert!(past < 0.15, "{past} past it: {s:?}");
        }
    }

    #[test]
    fn no_setting_throws_the_skimmer_into_the_sky_or_through_the_ground() {
        for s in sets() {
            let feel = s.rides();
            rides(&feel, |her| {
                assert!(her.pos.is_finite() && her.vel.is_finite() && her.attitude().is_finite(), "{s:?}");
                let land = 0.35 * (her.pos.x * 0.23).sin() + 0.5 * (her.pos.z * 0.11).cos();
                let high = her.pos.y - land;
                // No higher than a hop on top of the hardest throw the ground gives (`LEAPS` in skim.rs), and the dunes are a metre and a half from trough to crest.
                let most = feel.high + (7.0 + (2.0 * 9.81 * feel.hop).sqrt()).powi(2) / (2.0 * 9.81) + 2.0 + feel.kick * feel.kicks;
                assert!(high > -0.6 && high < most, "{high} high, {most} at most: {s:?}");
                assert!(her.vel.length() < feel.burn.max(feel.fast) + 20.0 + if feel.kicks > 0.0 { feel.kicks_on } else { 0.0 }, "{:?} {s:?}", her.vel);
            });
            // Left standing on level ground she comes to rest.
            let mut her = Sledge::resting(Vec3::ZERO, 0.0);
            for tick in 0..64 * 30 {
                her.step(&feel, Ride { on: true, ..default() }, [0.0; 4], false, DT);
                assert!(tick < 64 * 28 || her.vel.length() < 0.02, "she rocks on: {:?} {s:?}", her.vel);
            }
        }
    }

    /// Moved in the middle of a flight, every one from end to end, as a hand on a bar does it.
    #[test]
    fn a_number_moved_in_flight_does_not_jerk_her() {
        for n in NUMBERS.iter().filter(|n| n.line.part == 0) {
            let flown = |moves: bool| {
                let (mut tick, mut hardest, mut furthest) = (0, 0f32, 0f32);
                let mut s = Ships::default();
                let mut was: Option<(Vec3, Vec3)> = None;
                flight(&mut off(), |c, _, pull| {
                    tick += 1;
                    // Right into the middle of what she does, once a second.
                    if moves && tick % 64 == 0 {
                        s.put(n.line.name, if tick % 128 == 0 { n.least } else { n.most }, 0.0);
                        c.feels = s.flies();
                    }
                    if let Some((pos, _)) = was {
                        furthest = furthest.max((c.pos - pos).length() - c.vel.length().max(was.unwrap().1.length()) * DT);
                    }
                    was = Some((c.pos, c.vel));
                    hardest = hardest.max(pull);
                });
                (hardest, furthest)
            };
            let (usual, moved) = (flown(false), flown(true));
            // She never stands somewhere else from one tick to the next: no further than her own way and a roll carry her.
            assert!(moved.1 < usual.1.max(0.05) + 14.0 * 2.0 * DT / 0.4, "{}: {} m at one stroke, usually {}", n.line.name, moved.1, usual.1);
            assert!(moved.0 < usual.0.max(400.0) + 200.0, "{}: {} m/s², usually {}", n.line.name, moved.0, usual.0);
        }
    }
}
