//! Sounds made on the owner's sound bench (`vendor/sound-bench`): the anvil, the smith's bellows with the coals under
//! them, the air round a blade, and the ship's engines, behind the switch `sound_bench`. They are guests of the sound engine that
//! `nature.rs` holds: heard with the same ears, from as far off, in the same room and with the same echoes as fire and footsteps.
//!
//! All are loaded when it is switched on, on the thread that tells the sound card's thread what to play. That one is told by plain numbers
//! that lie between the two: nobody waits and nothing asks for memory there.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::{Acquire, Relaxed, Release}};

use nature_sound::{Control, Guest, Place, SoundId};
use sound_bench::{Patch, Player};

use super::nature::{loud, somewhere};
use super::synth::Engine;
use crate::messages::{Click, Skims, WayTo};

/// One of its sounds: its file, what the game turns in it, how many at once, and how loud it goes into ours. That was set beside
/// those of before: `beside_those_of_before`.
struct Made {
    file: &'static str,
    turns: &'static [&'static str],
    voices: usize,
    level: f32,
    /// The ship is behind her hood; and she has a leaner sound for whoever is not aboard.
    ship: bool,
    lean: bool,
    /// What one of it takes of a core of kora in its busiest second, all turned up and the machine full of other work, in hundredths; and
    /// how much it matters when all together is too much for `nature::MOST_WORK`: the least and quietest goes first.
    costs: f32,
    matters: f32,
}

const ANVIL: usize = 0;
const FORGE: usize = 1;
const BLADE: usize = 2;
/// Her engines for whoever flies her, and for all others.
const ABOARD: usize = 3;
const ASHORE: usize = 4;
/// A portal that stands open; and what sounds once of the portal gun and the rifle: its name in the game, how far it carries, how
/// large it is. They follow the ship's in `ALL`, in this order.
const GATE: usize = 5;
/// The fire behind her, burner and all, over either of the two: after the guns in `ALL`. And the weight under it, which has a slider.
const FIRE: usize = GATE + 1 + GUNS.len();
const GROUND: usize = FIRE + 1;
/// What there is instead of the fire while she dives.
const UNDER: usize = GROUND + 1;
/// As fast as she goes under water, and how long her weight swells when the fire catches again above it.
const DIVING: f32 = 14.0;
const CATCHES: f64 = 0.9;
/// Switches (note 112) and the menu (note 113): by the ear, at no place in the world. They follow what is heard of her under water.
const SMALL: [&str; 9] = ["lamp_click", "relay_click", "lantern_wheel", "ui_tick", "ui_key", "ui_slide", "ui_no", "ui_breath", "heart"];
/// The Skimmer's fan, and the air and the spray round her rider: last of `ALL`.
const SKIMMER: usize = UNDER + 1 + SMALL.len();
const SKIMS_BY: usize = SKIMMER + 1;
/// She is half as loud at 0.4 times as many metres, and gone at four times. Slower than this her fan is no longer heard as one, and fades.
const SKIMS: f32 = 40.0;
const STANDS_STILL: f32 = 0.12;
/// The least time from one tick of the menu to the next, and from one notch of a slider; so long after the last it is at its full strength.
const TICKS: f64 = 1.0 / 12.0;
const NOTCHES: f64 = 1.0 / 25.0;
const RESTED: f64 = 0.35;
/// As fast as she gets with it, in metres a second.
const FASTEST: f32 = 61.0;
pub(super) const GUNS: [(&str, f32, f32); 62] = [("portal_blue", 20.0, 0.3), ("portal_orange", 20.0, 0.3), ("portal_open", 32.0, 1.2), ("portal_no", 32.0, 0.4), ("portal_through", 6.0, 1.5), ("laser", 60.0, 0.3), ("ship_hit", 40.0, 3.0), ("ship_cough", 40.0, 0.8), ("ship_alarm", 14.0, 0.5), ("ship_blast", 160.0, 5.0), ("break_barrel", 16.0, 0.6), ("break_crate", 16.0, 0.5), ("break_bucket", 13.0, 0.35), ("break_float", 13.0, 0.3), ("break_bottle", 11.0, 0.2), ("break_ware", 11.0, 0.2), ("wolf_breath", 6.0, 0.4), ("wolf_growl", 7.0, 0.4), ("wolf_snarl", 9.0, 0.4), ("tree_crack", 45.0, 1.0), ("tree_falls", 28.0, 3.0), ("tree_lands", 45.0, 3.0), ("hold_sword", 4.0, 0.3), ("hold_axe", 4.0, 0.3), ("hold_hammer", 4.0, 0.3), ("hold_portal", 4.0, 0.3), ("hold_rifle", 4.0, 0.3), ("hold_lantern", 4.0, 0.3), ("hold_crate", 4.0, 0.3), ("hull_struck", 14.0, 0.5), ("wreck_lands", 40.0, 1.5), ("break_chair", 14.0, 0.4), ("slurp", 5.0, 0.2), ("robot_charge", 16.0, 0.3), ("bolt_passes", 6.0, 0.3), ("crack_barrel", 16.0, 0.6), ("crack_crate", 16.0, 0.5), ("crack_bucket", 13.0, 0.35), ("crack_float", 13.0, 0.3), ("crack_bottle", 11.0, 0.2), ("crack_ware", 11.0, 0.2), ("crack_chair", 14.0, 0.4), ("earth_spike", 26.0, 0.8), ("earth_wall", 28.0, 1.5), ("earth_sinks", 14.0, 1.2), ("earth_dull", 12.0, 0.5), ("fire_cast", 16.0, 0.3), ("fire_burst", 34.0, 1.5), ("ice_cast", 12.0, 0.3), ("ice_hits", 16.0, 0.3), ("gust_cast", 16.0, 0.8), ("gust_hits", 14.0, 0.8), ("page_turns", 5.0, 0.2), ("skimmer_hop", 20.0, 0.8), ("skimmer_lands", 30.0, 1.0), ("wheel_rises", 5.0, 0.2), ("wheel_fire", 5.0, 0.2), ("wheel_ice", 5.0, 0.2), ("wheel_wind", 5.0, 0.2), ("wheel_earth", 5.0, 0.2), ("wheel_taken", 5.0, 0.2), ("skimmer_boost", 40.0, 1.5)];
const DRIVE: &str = include_str!("../../vendor/sound-bench/sounds/aether_drive.json");
static ALL: [Made; 11 + GUNS.len() + SMALL.len()] = [
    Made { file: include_str!("../../vendor/sound-bench/sounds/anvil.json"), turns: &["heat"], voices: 4, level: 0.7, ship: false, lean: false, costs: 2.6, matters: 3.0 },
    // Its coals lie under it, so it is the whole forge.
    Made { file: include_str!("../../vendor/sound-bench/sounds/bellows.json"), turns: &["press", "draw"], voices: 2, level: 3.2, ship: false, lean: false, costs: 6.5, matters: 2.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/steel_whoosh.json"), turns: &["swing", "weight"], voices: 2, level: 0.45, ship: false, lean: false, costs: 2.8, matters: 3.0 },
    Made { file: DRIVE, turns: &["power", "wonder"], voices: 2, level: 0.18, ship: true, lean: false, costs: 13.4, matters: 8.0 },
    Made { file: DRIVE, turns: &["power", "wonder"], voices: 2, level: 0.18, ship: true, lean: true, costs: 6.0, matters: 8.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/portal_hum.json"), turns: &["near"], voices: 1, level: 0.2, ship: false, lean: true, costs: 6.4, matters: 1.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/portal_blue.json"), turns: &[], voices: 3, level: 0.78, ship: false, lean: false, costs: 4.7, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/portal_orange.json"), turns: &[], voices: 3, level: 1.1, ship: false, lean: false, costs: 4.7, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/portal_open.json"), turns: &[], voices: 2, level: 0.6, ship: false, lean: false, costs: 6.5, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/portal_no.json"), turns: &[], voices: 2, level: 0.6, ship: false, lean: false, costs: 3.6, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/portal_through.json"), turns: &[], voices: 2, level: 0.6, ship: false, lean: false, costs: 5.1, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/laser_rifle.json"), turns: &[], voices: 3, level: 0.7, ship: false, lean: false, costs: 4.5, matters: 4.0 },
    // The ship takes harm (note 102).
    Made { file: include_str!("../../vendor/sound-bench/sounds/ship_hit.json"), turns: &[], voices: 2, level: 0.5, ship: false, lean: false, costs: 3.2, matters: 8.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ship_cough.json"), turns: &[], voices: 2, level: 0.6, ship: false, lean: false, costs: 2.3, matters: 5.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ship_alarm.json"), turns: &[], voices: 2, level: 0.5, ship: false, lean: false, costs: 1.6, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ship_blast.json"), turns: &[], voices: 1, level: 0.55, ship: false, lean: false, costs: 6.0, matters: 10.0 },
    // Things that break (note 110), told how hard the blow was for them.
    Made { file: include_str!("../../vendor/sound-bench/sounds/break_barrel.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 3.7, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/break_crate.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 2.3, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/break_bucket.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 3.7, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/break_float.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 2.2, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/break_bottle.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 2.1, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/break_ware.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 1.2, matters: 3.0 },
    // The werewolf, told how close one is to him.
    Made { file: include_str!("../../vendor/sound-bench/sounds/wolf_breath.json"), turns: &["near"], voices: 2, level: 0.8, ship: false, lean: false, costs: 1.2, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wolf_growl.json"), turns: &["near"], voices: 2, level: 0.8, ship: false, lean: false, costs: 3.4, matters: 8.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wolf_snarl.json"), turns: &["near"], voices: 2, level: 0.8, ship: false, lean: false, costs: 3.5, matters: 8.0 },
    // A tree that breaks (note 99), told how hard, how large it is, and how long it falls.
    Made { file: include_str!("../../vendor/sound-bench/sounds/tree_crack.json"), turns: &["force", "size"], voices: 2, level: 0.9, ship: false, lean: false, costs: 2.0, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/tree_falls.json"), turns: &["force", "size", "long"], voices: 2, level: 0.9, ship: false, lean: false, costs: 2.9, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/tree_lands.json"), turns: &["force", "size"], voices: 2, level: 0.9, ship: false, lean: false, costs: 2.3, matters: 3.0 },
    // What one holds comes into the hand and goes again (note 94): how firmly, whether it comes, and how slowly.
    Made { file: include_str!("../../vendor/sound-bench/sounds/hold_sword.json"), turns: &["firm", "up", "slow"], voices: 2, level: 0.55, ship: false, lean: false, costs: 1.4, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/hold_axe.json"), turns: &["firm", "up", "slow"], voices: 2, level: 0.55, ship: false, lean: false, costs: 1.2, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/hold_hammer.json"), turns: &["firm", "up", "slow"], voices: 2, level: 0.55, ship: false, lean: false, costs: 1.2, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/hold_portal.json"), turns: &["firm", "up", "slow"], voices: 2, level: 0.55, ship: false, lean: false, costs: 2.6, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/hold_rifle.json"), turns: &["firm", "up", "slow"], voices: 2, level: 0.55, ship: false, lean: false, costs: 2.6, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/hold_lantern.json"), turns: &["firm", "up", "slow"], voices: 2, level: 0.55, ship: false, lean: false, costs: 1.3, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/hold_crate.json"), turns: &["firm", "up", "slow"], voices: 2, level: 0.55, ship: false, lean: false, costs: 1.3, matters: 4.0 },
    // Thin sheet under a blade (note 96), a piece of her that comes down, by how big it is; and a chair (note 110).
    Made { file: include_str!("../../vendor/sound-bench/sounds/hull_struck.json"), turns: &["force"], voices: 2, level: 0.5, ship: false, lean: false, costs: 1.5, matters: 4.5 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wreck_lands.json"), turns: &["force", "size"], voices: 3, level: 0.8, ship: false, lean: false, costs: 2.0, matters: 5.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/break_chair.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 1.5, matters: 5.0 },
    // A drink through a straw, told whether it is to the bottom (note 143). A robot's pistol fills, 0.4 s; and its bolt goes by, told how close.
    Made { file: include_str!("../../vendor/sound-bench/sounds/slurp.json"), turns: &["empty"], voices: 2, level: 0.45, ship: false, lean: false, costs: 1.5, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/robot_charge.json"), turns: &[], voices: 3, level: 0.5, ship: false, lean: false, costs: 2.2, matters: 6.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/bolt_passes.json"), turns: &["near"], voices: 3, level: 0.6, ship: false, lean: false, costs: 1.6, matters: 6.0 },
    // The breaking without what falls down: `shards_land`.
    Made { file: include_str!("../../vendor/sound-bench/sounds/crack_barrel.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 3.7, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/crack_crate.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 2.3, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/crack_bucket.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 3.7, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/crack_float.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 2.2, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/crack_bottle.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 2.1, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/crack_ware.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 1.2, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/crack_chair.json"), turns: &["force"], voices: 3, level: 0.7, ship: false, lean: false, costs: 1.5, matters: 5.0 },
    // The spell book (note 150): each is told how large or how full it is. Seven spikes run away from one, 55 ms apart.
    Made { file: include_str!("../../vendor/sound-bench/sounds/earth_spike.json"), turns: &["force"], voices: 7, level: 0.40, ship: false, lean: false, costs: 2.9, matters: 5.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/earth_wall.json"), turns: &["force"], voices: 2, level: 0.60, ship: false, lean: false, costs: 3.7, matters: 6.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/earth_sinks.json"), turns: &["force"], voices: 3, level: 0.50, ship: false, lean: false, costs: 2.2, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/earth_dull.json"), turns: &["force"], voices: 2, level: 0.90, ship: false, lean: false, costs: 0.8, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/fire_cast.json"), turns: &["force"], voices: 2, level: 0.80, ship: false, lean: false, costs: 2.6, matters: 5.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/fire_burst.json"), turns: &["force"], voices: 3, level: 0.90, ship: false, lean: false, costs: 3.5, matters: 6.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ice_cast.json"), turns: &["force"], voices: 3, level: 0.50, ship: false, lean: false, costs: 1.6, matters: 5.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ice_hits.json"), turns: &["force"], voices: 3, level: 0.80, ship: false, lean: false, costs: 1.3, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/gust_cast.json"), turns: &["force"], voices: 2, level: 0.80, ship: false, lean: false, costs: 2.7, matters: 5.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/gust_hits.json"), turns: &["force"], voices: 2, level: 0.70, ship: false, lean: false, costs: 1.4, matters: 3.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/page_turns.json"), turns: &["force"], voices: 2, level: 0.60, ship: false, lean: false, costs: 1.0, matters: 3.0 },
    // The Skimmer (note 155) lets go of her springs, and touches down.
    Made { file: include_str!("../../vendor/sound-bench/sounds/skimmer_hop.json"), turns: &["force"], voices: 2, level: 1.1, ship: false, lean: false, costs: 1.6, matters: 5.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/skimmer_lands.json"), turns: &["force"], voices: 2, level: 1.7, ship: false, lean: false, costs: 1.6, matters: 5.0 },
    // The ring of spells (note 177) rises, one of them comes to the front, and one is taken.
    Made { file: include_str!("../../vendor/sound-bench/sounds/wheel_rises.json"), turns: &["force"], voices: 2, level: 0.55, ship: false, lean: false, costs: 1.3, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wheel_fire.json"), turns: &["force"], voices: 3, level: 0.45, ship: false, lean: false, costs: 1.7, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wheel_ice.json"), turns: &["force"], voices: 3, level: 0.40, ship: false, lean: false, costs: 1.2, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wheel_wind.json"), turns: &["force"], voices: 3, level: 0.45, ship: false, lean: false, costs: 1.2, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wheel_earth.json"), turns: &["force"], voices: 3, level: 0.72, ship: false, lean: false, costs: 1.5, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/wheel_taken.json"), turns: &["force"], voices: 2, level: 0.50, ship: false, lean: false, costs: 1.4, matters: 4.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/skimmer_boost.json"), turns: &["force"], voices: 2, level: 1.5, ship: false, lean: false, costs: 2.2, matters: 6.0 },
    // Much of the fire lies on top of it, turbines, gusts, pops and burner, so neither is lean.
    Made { file: include_str!("../../vendor/sound-bench/sounds/aether_fire.json"), turns: &["thrust", "boost", "speed", "roll"], voices: 2, level: 0.33, ship: true, lean: false, costs: 19.7, matters: 6.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/aether_ground.json"), turns: &["thrust", "boost", "speed", "roll"], voices: 2, level: 0.33, ship: true, lean: false, costs: 7.1, matters: 6.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/aether_under.json"), turns: &["thrust", "boost", "speed"], voices: 2, level: 0.24, ship: true, lean: false, costs: 3.4, matters: 6.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/lamp_click.json"), turns: &["off"], voices: 3, level: 0.5, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/relay_click.json"), turns: &["off"], voices: 2, level: 0.6, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/lantern_wheel.json"), turns: &["off"], voices: 2, level: 0.5, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ui_tick.json"), turns: &[], voices: 3, level: 0.5, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ui_key.json"), turns: &["back"], voices: 3, level: 0.72, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ui_slide.json"), turns: &["value"], voices: 3, level: 0.6, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ui_no.json"), turns: &[], voices: 2, level: 0.9, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/ui_breath.json"), turns: &["shut"], voices: 2, level: 0.7, ship: false, lean: false, costs: 1.3, matters: 10.0 },
    // One's own, when little life is left.
    Made { file: include_str!("../../vendor/sound-bench/sounds/heart.json"), turns: &[], voices: 2, level: 0.6, ship: false, lean: false, costs: 1.0, matters: 9.0 },
    // The Skimmer under way.
    Made { file: include_str!("../../vendor/sound-bench/sounds/skimmer_fan.json"), turns: &["spin", "push", "lean", "press"], voices: 2, level: 0.22, ship: false, lean: false, costs: 6.0, matters: 8.0 },
    Made { file: include_str!("../../vendor/sound-bench/sounds/skimmer_air.json"), turns: &["fast", "spray", "turns"], voices: 2, level: 0.65, ship: false, lean: false, costs: 1.5, matters: 5.0 },
];
/// How far they carry, in metres: at so many a fifth is left.
const IRON: f32 = 45.0;
const HEARTH: f32 = 6.0;
const STANDS: f32 = 3.6;

/// What is told as something that happens, and is not one of the engine's own sounds.
pub fn of_the_guns(what: &str) -> bool {
    GUNS.iter().any(|g| g.0 == what)
}

#[derive(Default)]
struct Number(AtomicU32);

impl Number {
    fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}

/// What one sound is told.
#[derive(Default)]
struct Told {
    turns: [Number; 4],
    /// Goes up by one for each time it is struck.
    struck: AtomicU32,
    /// Goes up when what sounds is over in the world sooner than it was told: it fades.
    over: AtomicU32,
    /// Whether one that lasts is to go on.
    goes: AtomicBool,
    /// It goes on for another that ends: without its beginning.
    joins: AtomicBool,
    /// Above so many hertz the ship's hood, or the way from her, keeps it.
    dull: Number,
    /// The ship from outside: how many metres off she is.
    far: Number,
}

/// Metres a second that sound makes in air.
const AIR: f32 = 340.0;
/// Further off than this her sound takes no longer: it is hardly there.
const FURTHEST: f32 = 460.0;

/// The way through the air. What comes over takes its time, so a burner lit far off is heard later than it is seen; and when she
/// comes nearer that time gets shorter, which lifts the pitch, and lets it fall as she goes past.
struct Travels {
    rate: f32,
    kept: [Vec<f32>; 2],
    at: usize,
    /// In samples; smoothed twice, for the distance is told in steps.
    takes: [f64; 2],
    /// For so many samples the ship herself has been silent.
    silent: usize,
    /// Nobody listened for a while: what is kept here is of then.
    lost: bool,
    /// How loud what sets out now is: after such a while it begins softly.
    sets_out: f32,
}

impl Travels {
    fn new(rate: f32) -> Self {
        let room = ((FURTHEST / AIR * rate) as usize + 1024).next_power_of_two();
        Self { rate, kept: [vec![0.0; room], vec![0.0; room]], at: 0, takes: [0.0; 2], silent: usize::MAX, lost: false, sets_out: 1.0 }
    }

    fn wants(&self, far: f32) -> f64 {
        if far.is_finite() { (far.clamp(0.0, FURTHEST) / AIR * self.rate) as f64 } else { 0.0 }
    }

    /// Nothing is under way any more, and the way is as long as it is now.
    fn anew(&mut self, far: f32) {
        self.kept.iter_mut().for_each(|k| k.fill(0.0));
        (self.takes, self.silent, self.lost) = ([self.wants(far); 2], usize::MAX, false);
    }

    /// The last of it has come over.
    fn over(&self) -> bool {
        self.silent as f64 > self.takes[1] + 1.0
    }

    fn goes(&mut self, sides: [&mut [f32]; 2], far: f32, sounds: bool) {
        let (want, k) = (self.wants(far), 1.0 - (-1.0 / (0.12 * self.rate as f64)).exp());
        let room = self.kept[0].len();
        if sounds {
            self.silent = 0;
        }
        // Nothing overtakes its own sound, whatever leaps the ship is told to make.
        let most = 0.4;
        let [l, r] = sides;
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            self.takes[0] += ((want - self.takes[0]) * k).clamp(-most, most);
            self.takes[1] += ((self.takes[0] - self.takes[1]) * k).clamp(-most, most);
            let (whole, part) = (self.takes[1].floor(), self.takes[1].fract() as f32);
            self.sets_out = (self.sets_out + RISES).min(1.0);
            for (side, kept) in [l, r].into_iter().zip(&mut self.kept) {
                kept[self.at] = *side * self.sets_out;
                let of = |n: usize| kept[(self.at + room - whole as usize - n) & (room - 1)];
                *side = of(0) + (of(1) - of(0)) * part;
            }
            self.at = (self.at + 1) & (room - 1);
            if !sounds {
                self.silent = self.silent.saturating_add(1);
            }
        }
    }
}

/// What the hood and the air between leave of the ship.
struct Hood {
    rate: f32,
    at: f32,
    kept: [[f32; 2]; 2],
}

impl Hood {
    fn dulls(&mut self, sides: [&mut [f32]; 2], from: f32) {
        let want = if from.is_finite() { from.clamp(200.0, 16000.0) } else { 16000.0 };
        self.at += (want - self.at) * 0.03;
        let k = 1.0 - (-std::f32::consts::TAU * self.at / self.rate).exp();
        for (side, kept) in sides.into_iter().zip(&mut self.kept) {
            for x in side {
                kept[0] += (*x - kept[0]) * k;
                kept[1] += (kept[0] - kept[1]) * k;
                *x = kept[1];
            }
        }
    }
}

/// What is left from one sample to the next of what fades: it is 20 dB down in an eighth of a second.
const FADES: f32 = 0.9996;
/// Added for each sample while it comes back: a fiftieth of a second.
const RISES: f32 = 0.001;

/// One of them on the sound card's thread, as a guest of the engine.
struct Plays {
    player: Player,
    made: &'static Made,
    hood: Option<Hood>,
    travels: Option<Travels>,
    struck: u32,
    /// A blow that nobody heard in the block before.
    missed: u32,
    /// As in `Told`, and how loud it still is while it fades.
    over: u32,
    fades: Option<f32>,
    rises: bool,
    goes: bool,
    told: Arc<Told>,
}

impl Plays {
    fn new(rate: f32, seed: u32, made: &'static Made, told: Arc<Told>) -> Result<Self, String> {
        let mut player = Player::with_voices(rate, seed.max(1), made.voices);
        let patch = Patch::read(made.file)?;
        player.load(&if made.lean { patch.outside() } else { patch });
        let hood = made.ship.then_some(Hood { rate, at: 16000.0, kept: [[0.0; 2]; 2] });
        let travels = made.ship.then(|| Travels::new(rate));
        Ok(Self { player, made, hood, travels, struck: 0, missed: 0, over: 0, fades: None, rises: false, goes: false, told })
    }
}

impl Guest for Plays {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let (player, told) = (&mut self.player, &self.told);
        // First whether, then how: whoever tells it says how first.
        let (struck, goes) = (told.struck.load(Acquire), told.goes.load(Acquire));
        for (name, to) in self.made.turns.iter().zip(&told.turns) {
            player.input(name, to.get());
        }
        // Before the blow: what ended while nobody listened must not fade the next one.
        let over = told.over.load(Acquire);
        if over != self.over {
            self.over = over;
            (self.fades, self.rises) = (player.sounds().then_some(self.fades.unwrap_or(1.0)), false);
        }
        if struck != self.struck {
            (self.struck, self.missed) = (struck, struck);
            // Struck while it fades: it comes back in a glide, for a jump would click.
            self.rises = player.sounds();
            if !self.rises {
                self.fades = None;
            }
            player.start(0.0, 1.0);
        }
        if goes != self.goes {
            self.goes = goes;
            if let Some(travels) = self.travels.as_mut().filter(|t| goes && t.over()) {
                travels.anew(told.far.get());
            }
            match goes {
                true if told.joins.load(Relaxed) => player.join(0.0, 1.0),
                true => player.start(0.0, 1.0),
                false => player.stop(),
            }
        }
        // What she sounded like a moment ago is still on its way.
        if !player.sounds() && self.travels.as_ref().is_none_or(Travels::over) {
            return;
        }
        if let Some(travels) = self.travels.as_mut().filter(|t| t.lost) {
            travels.anew(told.far.get());
            travels.sets_out = 0.0;
        }
        for (left, right) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
            let (mut l, mut r) = ([0.0; 128], [0.0; 128]);
            let (l, r) = (&mut l[..left.len()], &mut r[..left.len()]);
            player.render(l, r);
            if let Some(hood) = &mut self.hood {
                hood.dulls([&mut *l, &mut *r], told.dull.get());
            }
            if let Some(still) = &mut self.fades {
                for (l, r) in l.iter_mut().zip(r.iter_mut()) {
                    *still = if self.rises { (*still + RISES).min(1.0) } else { *still * FADES };
                    (*l, *r) = (*l * *still, *r * *still);
                }
            }
            if let Some(travels) = &mut self.travels {
                travels.goes([&mut *l, &mut *r], told.far.get(), player.sounds());
            }
            left.iter_mut().zip(l).for_each(|(to, v)| *to += *v);
            right.iter_mut().zip(r).for_each(|(to, v)| *to += *v);
        }
        match self.fades {
            Some(still) if self.rises && still >= 1.0 => self.fades = None,
            Some(still) if !self.rises && still < 1e-4 => {
                self.fades = None;
                player.cut();
            }
            _ => {}
        }
    }

    fn quiet(&self) -> bool {
        !self.player.sounds() && self.travels.as_ref().is_none_or(Travels::over) && self.struck == self.told.struck.load(Relaxed) && self.goes == self.told.goes.load(Relaxed)
    }

    /// The ship's own are counted once: a second voice of them is only the tail of the first, while she starts anew.
    fn costs(&self) -> f32 {
        self.made.costs * if self.made.ship { 1 } else { self.player.sounding().max(1) } as f32
    }

    fn matters(&self) -> f32 {
        self.made.matters
    }

    /// A blow that nobody could hear is not heard later either. But where it fell is told by another way, which may be read one
    /// block later: only what has waited since the block before counts as missed.
    fn skipped(&mut self, _: usize) {
        // What sounds once and had to make room does not come back in its middle.
        if !self.goes && self.player.sounds() {
            self.player.cut();
        }
        if let Some(travels) = &mut self.travels {
            travels.lost = true;
            if !self.player.sounds() {
                travels.silent = usize::MAX;
            }
        }
        self.struck = self.missed;
        self.missed = self.told.struck.load(Relaxed);
    }
}

/// How the bellows go after a blow so many seconds ago: shut, a breath, and open again by their own weight. Then nothing more.
fn breath(since: f32) -> Option<[f32; 2]> {
    match since {
        s if s < 0.5 => Some([1.0 - 0.5 * s, 0.0]),
        s if s < 0.7 => Some([0.0; 2]),
        s if s < 1.7 => Some([0.0, 0.75 * (std::f32::consts::PI * (s - 0.7)).sin()]),
        _ => None,
    }
}

/// How much louder a light blade is made: it has none of a hammer's low rush, and was lost in the yard. Weight: 0 a sword, 1 a hammer.
fn light(weight: f32) -> f32 {
    1.0 + 0.8 * (1.0 - weight.clamp(0.0, 1.0))
}

/// With more bass than usual all of her steps back, or the loudest moments would clip.
fn room(deep: f32) -> f32 {
    1.0 / (1.0 + 0.68 * if deep.is_finite() { deep.clamp(0.0, 1.5) } else { 0.0 })
}

pub struct Bench {
    told: [Arc<Told>; ALL.len()],
    ids: [SoundId; ALL.len()],
    /// When the bellows were struck, and how hard.
    blown: Option<(f64, f32)>,
    /// Since when the blade has been still.
    still: Option<f64>,
    /// The ship as she was told of last, and how far one is aboard: her two sounds change places softly.
    ship: Engine,
    boarded: f32,
    /// From outside, how many metres off she was last.
    far: f32,
    /// When she came up out of the water last.
    risen: f64,
    now: f64,
    /// When the menu ticked last.
    ticked: f64,
    /// Whether one's ears are under water.
    wet: bool,
}

impl Bench {
    /// Loads all its sounds: not for the sound card's thread, nor for the one of the pictures.
    pub fn new(engine: &mut Control, rate: f32, seed: u32) -> Result<Self, String> {
        let told: [Arc<Told>; ALL.len()] = std::array::from_fn(|_| Arc::default());
        let mut ids = Vec::new();
        for (n, (made, told)) in ALL.iter().zip(&told).enumerate() {
            let plays = Plays::new(rate, seed.wrapping_add(n as u32 * 7919), made, told.clone());
            // All or none.
            match plays.and_then(|p| engine.guest(Box::new(p), Place::at([0.0, 0.0, -1.0]).volume(0.0)).map_err(|e| format!("{e:?}"))) {
                Ok(id) => ids.push(id),
                Err(why) => {
                    ids.into_iter().for_each(|id| engine.stop(id));
                    return Err(why);
                }
            }
        }
        let ids = ids.try_into().map_err(|_| "not all are there")?;
        Ok(Self { told, ids, blown: None, still: None, ship: Engine::default(), boarded: 0.0, far: 0.0, risen: f64::NEG_INFINITY, now: 0.0, ticked: -1.0, wet: false })
    }

    /// They die away, and are taken apart where nobody waits.
    pub fn leaves(self, engine: &mut Control) {
        self.ids.into_iter().for_each(|id| engine.stop(id));
    }

    pub fn skimmer_id(&self) -> SoundId {
        self.ids[SKIMMER]
    }

    pub fn forge_id(&self) -> SoundId {
        self.ids[FORGE]
    }

    pub fn gate_id(&self) -> SoundId {
        self.ids[GATE]
    }

    /// The nearest portal that stands open, as the coals: it gets richer the nearer one comes.
    pub fn gate(&mut self, engine: &mut Control, much: f32, way: [f32; 3], known: Option<(WayTo, f32)>) {
        if !(much.is_finite() && way.iter().all(|v| v.is_finite())) {
            return;
        }
        self.told[GATE].turns[0].set(much.clamp(0.0, 1.0));
        let level = ALL[GATE].level;
        engine.place(self.ids[GATE], match known {
            Some((it, times)) => Place::at(it.off).reach(STANDS).size(1.0).volume(loud(level * times)),
            None => somewhere(way, 0.4, level * much, 16000.0),
        });
        self.told[GATE].goes.store(much > 0.004, Release);
    }

    /// The coals, for as long as `much` is over nothing: so loud from that side, or from where they are, if that is known.
    pub fn forge(&mut self, engine: &mut Control, much: f32, way: [f32; 3], known: Option<(WayTo, f32)>) {
        if !(much.is_finite() && way.iter().all(|v| v.is_finite())) {
            return;
        }
        let level = ALL[FORGE].level;
        engine.place(self.ids[FORGE], match known {
            Some((it, times)) => Place::at(it.off).reach(HEARTH).size(0.4).volume(loud(level * times)),
            None => somewhere(way, 0.15, level * much, 16000.0),
        });
        self.told[FORGE].goes.store(much > 0.004, Release);
    }

    /// What more there is to tell of something that is about to happen: for a tree how large it is, and how long it falls.
    pub fn tells(&self, what: &str, more: [f32; 2]) {
        if let Some(i) = GUNS.iter().position(|g| g.0 == what) {
            let turns = &self.told[GATE + 1 + i].turns;
            turns[1..].iter().zip(more).for_each(|(turn, to)| turn.set(if to.is_finite() { to.clamp(0.0, 1.0) } else { 0.0 }));
        }
    }

    /// It is over in the world: what still sounds of it fades.
    pub fn ends(&self, what: &str) {
        if let Some(i) = GUNS.iter().position(|g| g.0 == what) {
            self.told[GATE + 1 + i].over.fetch_add(1, Release);
        }
    }

    /// Whether it knows what happened there, `off` metres from the ear, and which of the engine's sounds that is.
    pub fn happens(&mut self, engine: &mut Control, what: &str, hard: f32, off: [f32; 3], indoors: f32, now: f64) -> Option<Option<SoundId>> {
        match what {
            _ if what == "anvil" || of_the_guns(what) => {
                let gun = GUNS.iter().position(|g| g.0 == what);
                let (n, reach, size) = gun.map_or((ANVIL, IRON, 0.3), |i| (GATE + 1 + i, GUNS[i].1, GUNS[i].2));
                if hard.is_finite() && off.iter().all(|v| v.is_finite()) {
                    // The first thing told of these is how hard, or how near. What just gives way or is far off is not silent either.
                    let turns = gun.is_some() && !ALL[n].turns.is_empty();
                    if turns {
                        self.told[n].turns[0].set(hard.clamp(0.0, 1.0));
                    }
                    let hard = if turns && hard > 0.0 { 0.55 + 0.45 * hard } else { hard };
                    engine.place(self.ids[n], Place::at(off).reach(reach).size(size).volume(loud(ALL[n].level * hard.max(0.0))).blocked(0.7 * indoors));
                    // It has to be there before it sounds.
                    engine.update();
                    self.told[n].struck.fetch_add(1, Release);
                }
                Some(Some(self.ids[n]))
            }
            // It is heard from the forge, which goes on already.
            "bellows" => {
                self.blown = Some((now, (hard * 1.6).clamp(0.5, 1.0)));
                Some(None)
            }
            _ => None,
        }
    }

    /// Whether it has that small sound. `turn` goes to its one input.
    pub fn strikes(&mut self, engine: &mut Control, what: &str, turn: f32, times: f32) -> bool {
        let Some(n) = SMALL.iter().position(|s| *s == what).map(|i| UNDER + 1 + i) else { return false };
        if times.is_finite() && times > 0.0 {
            // Not every one has something to turn.
            self.told[n].turns[0].set(if turn.is_finite() { turn.clamp(0.0, 1.0) } else { 0.0 });
            // The menu is nowhere in the world, so no water is over it.
            engine.place(self.ids[n], Place::everywhere().aside(what.starts_with("ui_") || what == "heart").volume(loud(ALL[n].level * times)));
            // It has to be there before it sounds.
            engine.update();
            self.told[n].struck.fetch_add(1, Release);
        }
        true
    }

    /// Whoever sweeps over many lines hears few ticks, and the quicker the softer.
    pub fn click(&mut self, engine: &mut Control, kind: Click, times: f32, now: f64) {
        let since = now - self.ticked;
        let least = match kind {
            Click::Hover => TICKS,
            Click::Slide(_) => NOTCHES,
            _ => 0.0,
        };
        // A clock that began anew is not waited for.
        if (0.0..least).contains(&since) {
            return;
        }
        self.ticked = now;
        let rested = if (0.0..RESTED).contains(&since) { 0.35 + 0.65 * (since / RESTED) as f32 } else { 1.0 };
        let (what, turn, much) = match kind {
            Click::Hover => ("ui_tick", 0.0, rested),
            Click::Slide(to) => ("ui_slide", to, 0.5 + 0.5 * rested),
            Click::Choose => ("ui_key", 0.0, 1.0),
            Click::Back => ("ui_key", 1.0, 1.0),
            Click::No => ("ui_no", 0.0, 1.0),
            Click::Open => ("ui_breath", 0.0, 1.0),
            Click::Shut => ("ui_breath", 1.0, 1.0),
        };
        self.strikes(engine, what, turn, times * much);
        // The breath alone is lost in rain; as it shuts, the game says `Back` as well.
        if kind == Click::Open {
            self.strikes(engine, "ui_key", 0.0, times * 0.7);
        }
    }

    pub fn swing(&mut self, engine: &mut Control, fast: f32, weight: f32, times: f32) {
        let told = &self.told[BLADE];
        told.turns[0].set(fast);
        if fast > 0.0 && times.is_finite() {
            told.turns[1].set(weight);
            self.still = None;
            if !told.goes.load(Relaxed) {
                // Before one's own face, and on all sides.
                engine.place(self.ids[BLADE], Place::at([0.0, -0.2, 0.0]).reach(4.0).size(1.5).volume(loud(ALL[BLADE].level * light(weight) * times)));
                engine.update();
                told.goes.store(true, Release);
            }
        } else {
            self.still.get_or_insert(self.now);
        }
    }

    /// The Skimmer: her fan from where it is, and round whoever rides her the air and the spray.
    pub fn skims(&mut self, engine: &mut Control, s: &Skims, times: f32, known: Option<WayTo>) {
        let turns = [s.spin, s.push, s.lean, s.press, s.fast, s.spray];
        if !(turns.iter().chain(&s.off).all(|v| v.is_finite()) && times.is_finite()) {
            return;
        }
        let [spin, push, lean, press, fast, spray] = turns.map(|v| v.clamp(0.0, 1.0));
        let fan = &self.told[SKIMMER];
        fan.turns.iter().zip([spin, push, lean, press]).for_each(|(turn, to)| turn.set(to));
        let off = known.map_or(s.off, |it| it.off);
        engine.place(self.ids[SKIMMER], Place::at(off).reach(SKIMS).size(1.2).volume(loud(ALL[SKIMMER].level * times * (spin / STANDS_STILL).min(1.0))));
        fan.goes.store(spin > 0.015, Release);
        // Nobody else is so near to it.
        let air = &self.told[SKIMS_BY];
        air.turns.iter().zip([fast, spray, lean]).for_each(|(turn, to)| turn.set(to));
        engine.place(self.ids[SKIMS_BY], Place::everywhere().volume(loud(ALL[SKIMS_BY].level * times)));
        air.goes.store(s.aboard && fast.max(spray) > 0.02, Release);
    }

    /// Her engines: ten times a second, and at once when the burner is asked for.
    pub fn ship(&mut self, engine: &mut Control, e: &Engine, times: f32) {
        // From outside she dies away slowly, as whatever is loud does: half as loud at 28 m, a tenth at 160. `near` itself is from ship.rs.
        let near = match e.near {
            n if !n.is_finite() => 0.0,
            n if e.aboard => n,
            n => n.max(0.0).sqrt(),
        } * times;
        let far = if e.aboard || !e.near.is_finite() { 0.0 } else { 16.0 * (1.0 / e.near.clamp(1e-5, 1.0) - 1.0).sqrt() };
        // Whoever has boarded was last so far off.
        if !e.aboard {
            self.far = far;
        }
        let runs = e.power > 0.01;
        if runs && self.ship.power <= 0.01 {
            // She starts: whoever is in her or beside her hears one of them only.
            self.boarded = e.aboard as u8 as f32;
        }
        if self.ship.under && !e.under {
            self.risen = self.now;
        }
        self.ship = Engine { near, ..*e };
        let fast = if e.speed.is_finite() { (e.speed / FASTEST).clamp(0.0, 1.0) } else { 0.0 };
        let dull = match (e.inside, e.boost) {
            // Water takes all that is bright.
            (true, _) if e.under => 420.0,
            (false, _) if e.under => 300.0 + 500.0 * e.near,
            // Under the hood only the lower part gets in, and more of it when she is pushed.
            (true, false) => 1700.0 + 1500.0 * fast,
            (true, true) => 5200.0,
            (false, _) if e.aboard => 500.0 + 12000.0 * e.near,
            // The air takes the brightness first: from afar only the growl is left.
            (false, _) => 250.0 + 11000.0 / (1.0 + (far / 25.0).powf(1.3)),
        };
        for n in [ABOARD, ASHORE] {
            let told = &self.told[n];
            told.turns[0].set(e.power);
            told.turns[1].set(fast);
            told.dull.set(dull);
        }
        // Over the ground she hovers with little, and flies with most of it: `want` in flight.rs.
        let thrust = ((e.power - 0.42) / 0.28).clamp(0.0, 1.0);
        // On her back in the middle of a roll: what was at the left ear is at the right.
        let over = if e.roll.is_finite() { e.roll.abs().min(1.0) } else { 0.0 };
        for n in [FIRE, GROUND] {
            let told = &self.told[n];
            // Up out of the water the fire catches with a swell, burner or not.
            let swells = e.boost && !e.under || n == GROUND && !e.under && (0.0..CATCHES).contains(&(self.now - self.risen));
            told.turns.iter().zip([thrust, swells as u8 as f32, fast, over]).for_each(|(turn, to)| turn.set(to));
            told.dull.set(dull);
        }
        let told = &self.told[UNDER];
        let way = if e.speed.is_finite() { (e.speed / DIVING).clamp(0.0, 1.0) } else { 0.0 };
        told.turns.iter().zip([thrust, e.boost as u8 as f32, way]).for_each(|(turn, to)| turn.set(to));
        // The bubbles run along the hull itself; what is slow sounds dull through the water.
        told.dull.set(if e.inside { 800.0 + 1800.0 * way.powi(3) } else { 500.0 + 2000.0 * e.near * way });
        self.boards(engine);
    }

    /// The ears go under water, or come up.
    pub fn wets(&mut self, engine: &mut Control, wet: bool) {
        if wet != self.wet {
            self.wet = wet;
            self.boards(engine);
        }
    }

    fn boards(&mut self, engine: &mut Control) {
        let e = self.ship;
        // Both in the water, she and one's ears: nothing lies between but what `ship` has counted already.
        let past = self.wet && e.under;
        let runs = e.power > 0.01;
        // Within the second in which one gets in or out the way shrinks to nothing or grows: at once, it would be heard in the pitch.
        self.told[ASHORE].far.set(self.far);
        [FIRE, GROUND, UNDER].iter().for_each(|n| self.told[*n].far.set(self.far * (1.0 - self.boarded)));
        for (n, much) in [(ABOARD, self.boarded), (ASHORE, 1.0 - self.boarded)] {
            let level = ALL[n].level * room(e.deep) * if e.near.is_finite() { e.near.max(0.0) } else { 0.0 } * much.sqrt();
            // Within her there is no side, and what is outside does not answer. What the way takes of her brightness the hood does.
            let place = if e.inside || e.way.iter().any(|v| !v.is_finite()) { Place::everywhere().volume(loud(level)) } else { somewhere(e.way, 0.5, level, 16000.0) };
            engine.place(self.ids[n], place.aside(past));
            let told = &self.told[n];
            // One that is there already hands on to the other.
            told.joins.store(much < 1.0, Relaxed);
            told.goes.store(runs && much > 0.0, Release);
        }
        // It burns behind her, for whoever is in her as for all others.
        let more = |by: f32| if by.is_finite() { (1.0 + by).clamp(0.0, 2.5) } else { 1.0 };
        // Whoever stands outside has nothing between their ears and the fire.
        let open = 1.4 - 0.4 * self.boarded;
        for (n, much, goes) in [(FIRE, (more(e.louder) * open).min(2.5), !e.under), (GROUND, more(e.deep), true), (UNDER, 1.0, e.under)] {
            let level = ALL[n].level * room(e.deep) * much * if e.near.is_finite() { e.near.max(0.0) } else { 0.0 };
            let place = if e.inside || e.way.iter().any(|v| !v.is_finite()) { Place::everywhere().volume(loud(level)) } else { somewhere(e.way, 0.5, level, 16000.0) };
            engine.place(self.ids[n], place.aside(past));
            self.told[n].goes.store(runs && goes, Release);
        }
    }

    pub fn tick(&mut self, engine: &mut Control, now: f64) {
        let passed = (now - self.now).clamp(0.0, 0.1) as f32;
        self.now = now;
        let aboard = self.ship.aboard as u8 as f32;
        if self.boarded != aboard {
            self.boarded += (aboard - self.boarded).clamp(-passed, passed);
            self.boards(engine);
        }
        if let Some((from, hard)) = self.blown {
            let now = breath((now - from).max(0.0) as f32);
            for (to, v) in self.told[FORGE].turns.iter().zip(now.unwrap_or_default()) {
                to.set(v * hard);
            }
            if now.is_none() {
                self.blown = None;
            }
        }
        // What is silent costs as much as what is heard.
        if self.still.is_some_and(|since| now - since > 1.0) {
            self.still = None;
            self.told[BLADE].goes.store(false, Release);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::nature::Takes;
    use super::super::synth::{Air, Synth};
    use super::*;
    use std::time::Instant;
    use web_audio_api::context::OfflineAudioContext;

    const RATE: usize = 48000;
    const AHEAD: [f32; 3] = [0.0, 0.0, -1.0];

    /// The bench and the engine it is a guest of, without the graph.
    struct Desk {
        bench: Bench,
        engine: Control,
    }

    impl Desk {
        fn forge(&mut self, much: f32, way: [f32; 3]) {
            self.bench.forge(&mut self.engine, much, way, None);
        }
        fn happens(&mut self, what: &str, hard: f32, off: [f32; 3], now: f64) -> bool {
            self.bench.happens(&mut self.engine, what, hard, off, 0.0, now).is_some()
        }
        fn swing(&mut self, fast: f32, weight: f32, times: f32) {
            self.bench.swing(&mut self.engine, fast, weight, times);
        }
        fn ship(&mut self, e: &Engine, times: f32) {
            self.bench.ship(&mut self.engine, e, times);
        }
    }

    fn desk() -> (Desk, nature_sound::Mixer) {
        desk_by(5)
    }

    fn desk_by(seed: u32) -> (Desk, nature_sound::Mixer) {
        let config = nature_sound::Config { sample_rate: RATE as u32, seed, air: 0.0, max_work: super::super::nature::MOST_WORK, ..Default::default() };
        let (mut engine, mixer) = nature_sound::engine(config, nature_sound::Bank::new());
        engine.listener(nature_sound::Listener { forward: AHEAD, ..Default::default() });
        let bench = Bench::new(&mut engine, RATE as f32, seed).unwrap();
        (Desk { bench, engine }, mixer)
    }

    /// What is told at the start of each hundredth of a second, and what comes out.
    fn heard(seconds: f32, tell: impl FnMut(f32, &mut Desk)) -> [Vec<f32>; 2] {
        heard_by(5, seconds, tell)
    }

    /// With other chances: `seed` is thrown for everything that is left to chance.
    fn heard_by(seed: u32, seconds: f32, mut tell: impl FnMut(f32, &mut Desk)) -> [Vec<f32>; 2] {
        let (mut desk, mut mixer) = desk_by(seed);
        let mut out = [Vec::new(), Vec::new()];
        for n in 0..(seconds * 100.0) as usize {
            let t = n as f32 / 100.0;
            tell(t, &mut desk);
            desk.bench.tick(&mut desk.engine, t as f64);
            desk.engine.update();
            let mut both = [0.0; RATE / 50];
            mixer.render(&mut both);
            for pair in both.chunks_exact(2) {
                out[0].push(pair[0] * super::super::nature::LOUDER);
                out[1].push(pair[1] * super::super::nature::LOUDER);
            }
        }
        assert!(out.iter().flatten().all(|v| v.is_finite()));
        out
    }

    fn level(d: &[f32]) -> f32 {
        10.0 * (d.iter().map(|v| v * v).sum::<f32>() / d.len().max(1) as f32).max(1e-12).log10()
    }

    /// The first is no softer at its start than the later ones: whoever was silent does not fade in.
    #[test]
    fn every_blow_begins_at_full_strength() {
        let [_, r] = heard(11.0, |t, b| {
            if [0.5, 5.5, 10.5].contains(&t) {
                b.happens("anvil", 0.6, [1.0, 0.0, 0.0], t as f64);
            }
        });
        let starts = [0.5f32, 5.5, 10.5].map(|at| level(&r[(at * RATE as f32) as usize..][..RATE / 100]));
        assert!(starts.iter().all(|s| *s > -26.0), "{starts:?}");
    }

    /// Each of them sounds, from its side, and dies away; and a portal hums for as long as it stands open.
    #[test]
    fn the_guns_are_heard_from_their_side_and_end() {
        for (what, _, size) in GUNS {
            // Close to something as big as the ship the sound is all around, and has no side.
            // What one holds is heard where the hand is, and here it comes into it.
            let held = what.starts_with("hold");
            let off = if held { 0.45 } else { (1.5 * size).max(1.5) };
            let [l, r] = heard(7.0, |t, b| {
                if t == 0.5 {
                    if held {
                        b.bench.tells(what, [1.0, 0.545]);
                    }
                    assert!(b.happens(what, 0.7, [off, 0.0, -0.5], t as f64));
                }
            });
            let at = |d: &[f32], from: f32, to: f32| level(&d[(from * RATE as f32) as usize..(to * RATE as f32) as usize]);
            assert!(at(&l, 0.0, 0.49) < -90.0 && at(&r, 0.5, 1.0) > -45.0, "{what}: {} {}", at(&l, 0.0, 0.49), at(&r, 0.5, 1.0));
            assert!(at(&r, 0.5, 1.0) > at(&l, 0.5, 1.0) + 1.0, "{what} comes from the wrong side");
            assert!(at(&r, 6.0, 7.0) < at(&r, 0.5, 1.0) - 40.0, "{what} does not end: {}", at(&r, 6.0, 7.0));
        }
        let [l, _] = heard(9.0, |t, b| b.bench.gate(&mut b.engine, if (0.5..4.0).contains(&t) { 0.8 } else { 0.0 }, AHEAD, None));
        let at = |from: usize, to: usize| level(&l[from * RATE..to * RATE]);
        assert!(at(2, 4) > -60.0 && at(8, 9) < at(2, 4) - 40.0, "{} {}", at(2, 4), at(8, 9));
    }

    /// Too much at once: what is quiet and matters least is not worked out, and what costs little may still fit in.
    #[test]
    fn the_least_important_waits_when_all_is_too_much() {
        struct One(f32, f32, Arc<AtomicU32>);
        impl Guest for One {
            fn render(&mut self, _: &mut [f32], _: &mut [f32]) {
                self.2.fetch_add(1, Relaxed);
            }
            fn quiet(&self) -> bool {
                false
            }
            fn costs(&self) -> f32 {
                self.0
            }
            fn matters(&self) -> f32 {
                self.1
            }
        }
        // What it costs, how much it matters, how loud: she, a crash, a far hum, a click.
        let all = [(40.0, 6.0, 0.5), (15.0, 3.0, 0.7), (10.0, 1.0, 0.5), (4.0, 1.0, 0.2)];
        for (most, heard) in [(f32::INFINITY, [true; 4]), (69.0, [true; 4]), (60.0, [true, true, false, true]), (42.0, [true, false, false, false]), (1.0, [true, false, false, false])] {
            let config = nature_sound::Config { sample_rate: RATE as u32, air: 0.0, max_work: most, ..Default::default() };
            let (mut engine, mut mixer) = nature_sound::engine(config, nature_sound::Bank::new());
            let counts = all.map(|(costs, matters, loud)| {
                let count = Arc::new(AtomicU32::new(0));
                engine.guest(Box::new(One(costs, matters, count.clone())), Place::at([0.0, 0.0, -2.0]).volume(loud)).unwrap();
                count
            });
            engine.update();
            let mut out = vec![0.0; RATE];
            // The first moments may still fade.
            mixer.render(&mut out);
            let before = counts.each_ref().map(|c| c.load(Relaxed));
            mixer.render(&mut out);
            let on: [bool; 4] = std::array::from_fn(|n| counts[n].load(Relaxed) > before[n]);
            assert_eq!(on, heard, "of {most}");
        }
    }

    /// A far alarm goes before all that is near and loud, both where sounds are counted and where their work is.
    #[test]
    fn what_matters_most_is_heard_however_far() {
        struct Hums(f32, f32, Arc<AtomicU32>);
        impl Guest for Hums {
            fn render(&mut self, _: &mut [f32], _: &mut [f32]) {
                self.2.fetch_add(1, Relaxed);
            }
            fn quiet(&self) -> bool {
                false
            }
            fn costs(&self) -> f32 {
                self.0
            }
            fn matters(&self) -> f32 {
                self.1
            }
        }
        for (max_active, max_work) in [(3, f32::INFINITY), (24, 13.0)] {
            let config = nature_sound::Config { sample_rate: RATE as u32, air: 0.0, max_active, max_work, ..Default::default() };
            let (mut engine, mut mixer) = nature_sound::engine(config, nature_sound::Bank::new());
            let alarm = Arc::new(AtomicU32::new(0));
            for _ in 0..8 {
                engine.guest(Box::new(Hums(4.0, 3.0, Default::default())), Place::at([0.0, 0.0, -1.0]).volume(1.0)).unwrap();
            }
            engine.guest(Box::new(Hums(4.0, 10.0, alarm.clone())), Place::at([0.0, 0.0, -30.0]).reach(14.0).volume(0.3)).unwrap();
            engine.update();
            let mut out = vec![0.0; RATE];
            mixer.render(&mut out);
            assert!(alarm.load(Relaxed) > 100, "of {max_active} sounds and {max_work}: {}", alarm.load(Relaxed));
        }
    }

    fn skims(b: &mut Desk, s: Skims) {
        b.bench.skims(&mut b.engine, &s, 1.0, None);
    }

    const RIDDEN: Skims = Skims { spin: 0.30, push: 0.0, lean: 0.0, press: 0.0, fast: 0.0, spray: 0.0, off: [0.0, 0.13, 1.65], aboard: true };

    /// Note 155: silent she is while she stands, and at once louder and higher with the gas; and from afar softer, without the wind of her rider.
    #[test]
    fn the_skimmer_is_heard_and_falls_silent() {
        let run = |s: Skims| heard(5.0, move |t, b| skims(b, if (0.5..3.0).contains(&t) { s } else { Skims::default() }));
        let at = |l: &[f32], a: f32, b: f32| level(&l[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        let idle = run(RIDDEN);
        let gas = run(Skims { spin: 0.75, push: 0.45, fast: 0.6, ..RIDDEN });
        let most = run(Skims { spin: 1.0, push: 1.0, lean: 1.0, press: 1.0, fast: 1.0, spray: 1.0, ..RIDDEN });
        let away = run(Skims { spin: 0.75, push: 0.45, fast: 0.6, off: [0.0, 0.0, -60.0], aboard: false, ..RIDDEN });
        let loud = [&idle, &gas, &most, &away].map(|s| at(&s[0], 1.5, 3.0));
        let peak = most.iter().flatten().fold(0f32, |a, v| a.max(v.abs()));
        println!("idle, gas, all, 60 m off: {loud:.1?}; peak {peak:.2}; before and after {:.1} {:.1}", at(&gas[0], 0.0, 0.4), at(&gas[0], 4.5, 5.0));
        assert!(loud[0] > -42.0 && loud[1] > loud[0] + 5.0 && loud[2] > loud[1] && loud[3] < loud[1] - 8.0 && loud[3] > -55.0);
        assert!(peak < 0.9 && at(&gas[0], 0.0, 0.4) < -100.0 && at(&gas[0], 4.5, 5.0) < -70.0);
    }

    /// What is no number is no trouble.
    #[test]
    fn a_skimmer_told_nonsense_keeps_quiet() {
        let [l, _] = heard(0.5, |_, b| skims(b, Skims { spin: f32::NAN, ..RIDDEN }));
        assert!(l.iter().all(|v| v.abs() < 1e-4));
    }

    /// `SKIM_RIDE=<file of write_her_ride> SIDE_BY_SIDE=<folder> cargo test her_ride_to_listen_to -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn her_ride_to_listen_to() {
        let rows: Vec<[f32; 10]> = serde_json::from_str(&std::fs::read_to_string(std::env::var("SKIM_RIDE").unwrap()).unwrap()).unwrap();
        let mut next = 0;
        let began = Instant::now();
        let mut all = heard(23.0, |t, b| {
            while let Some(&[at, spin, push, lean, press, fast, spray, hops, lands, kicks]) = rows.get(next).filter(|r| r[0] <= t) {
                next += 1;
                let under = [0.0, -1.3, 0.25];
                [("skimmer_hop", hops), ("skimmer_lands", lands), ("skimmer_boost", kicks)].into_iter().filter(|w| w.1 > 0.0).for_each(|(what, much)| assert!(b.happens(what, much, under, at as f64)));
                skims(b, Skims { spin, push, lean, press, fast, spray, ..RIDDEN });
            }
        });
        println!("{:.2} % of a core, with our ears and echoes", began.elapsed().as_secs_f32() / 23.0 * 100.0);
        all.iter_mut().flatten().for_each(|x| *x *= 0.7 * 0.7);
        write("skimmer", "ride", [&all[0], &all[1]]);
        // And the big ship, hovering and with her burner, to lay beside it.
        let mut ship = heard(12.0, |t, b| b.ship(&Engine { power: if t < 6.0 { 0.45 } else { 0.9 }, speed: if t < 6.0 { 0.0 } else { 40.0 }, near: 1.0, way: [0.0, 0.2, 1.0], aboard: true, inside: true, boost: t > 6.0, ..Default::default() }, 1.0));
        ship.iter_mut().flatten().for_each(|x| *x *= 0.7 * 0.7);
        write("skimmer", "ship", [&ship[0], &ship[1]]);
    }

    /// Her engines, her end and what warns of it fit in together, whatever else goes on; and nothing alone is more than there is.
    #[test]
    fn what_matters_most_always_fits() {
        let most = super::super::nature::MOST_WORK;
        // All of the first rank at once, each with as many voices as it has; she counts once.
        let first: f32 = ALL.iter().enumerate().filter(|(n, m)| m.matters >= nature_sound::FIRST && *n != ASHORE && *n <= UNDER).map(|(_, m)| m.costs * if m.ship { 1 } else { m.voices } as f32).sum();
        let gun = |what: &str| ALL[GATE + 1 + GUNS.iter().position(|g| g.0 == what).unwrap()].costs;
        let she = ALL[ABOARD].costs + ALL[FIRE].costs + ALL[GROUND].costs;
        println!("the first rank {first:.1}, she and her end {:.1}", she + gun("ship_blast") + gun("ship_alarm") + gun("ship_hit"));
        assert!(first < most && she + gun("ship_blast") + gun("ship_alarm") + gun("ship_hit") < most, "{first}, {she}");
        assert!(ALL.iter().all(|m| m.costs > 0.0 && m.costs * m.voices as f32 <= most && m.matters > 0.0));
    }

    /// On a slow machine a tree lies later than was reckoned, or sooner: then its fall fades, and the next is whole again.
    #[test]
    fn a_fall_fades_when_the_tree_lies() {
        let [l, _] = heard(8.0, |t, b| {
            if t == 0.5 || t == 4.0 {
                b.bench.tells("tree_falls", [0.5, 1.0]);
                assert!(b.happens("tree_falls", 0.8, AHEAD, t as f64));
            }
            if t == 2.5 {
                b.bench.ends("tree_falls");
            }
        });
        let at = |a: f32, b: f32| level(&l[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        println!("before {:.1}, after {:.1}, the next {:.1}", at(2.0, 2.5), at(3.2, 3.9), at(6.0, 7.5));
        assert!(at(3.2, 3.9) < -80.0 && at(2.0, 2.5) > -60.0 && at(6.0, 7.5) > -60.0);
    }

    /// It had ended by itself, and nobody listened, when the tree lay: that must not take the next one's fall.
    #[test]
    fn a_fall_that_was_over_does_not_fade_the_next() {
        let play = |ends: Option<f32>| heard(9.0, move |t, b| {
            if t == 0.5 || t == 5.0 {
                b.bench.tells("tree_falls", [0.5, if t == 0.5 { 0.0 } else { 1.0 }]);
                assert!(b.happens("tree_falls", 0.8, AHEAD, t as f64));
            }
            if ends == Some(t) {
                b.bench.ends("tree_falls");
            }
        });
        let at = |l: &[f32], a: f32, b: f32| level(&l[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        let ([with, _], [without, _]) = (play(Some(4.5)), play(None));
        println!("the next one: {:.1}, and with nothing ended before it {:.1}", at(&with, 6.0, 8.5), at(&without, 6.0, 8.5));
        assert!(at(&without, 4.0, 4.5) < -80.0, "the first is over by itself");
        assert!(at(&with, 6.0, 8.5) > -60.0 && (at(&with, 6.0, 8.5) - at(&without, 6.0, 8.5)).abs() < 3.0);
    }

    /// The groan and the air last as long as the tree falls, and a large one is deeper when it lands.
    #[test]
    fn a_tree_falls_as_long_as_it_is_told() {
        let play = |what: &'static str, more: [f32; 2]| heard(6.0, move |t, b| {
            if t == 0.5 {
                b.bench.tells(what, more);
                assert!(b.happens(what, 0.8, AHEAD, t as f64));
            }
        });
        let at = |l: &[f32], a: f32, b: f32| level(&l[((0.5 + a) * RATE as f32) as usize..((0.5 + b) * RATE as f32) as usize]);
        let ([short, _], [long, _]) = (play("tree_falls", [0.5, 0.0]), play("tree_falls", [0.5, 1.0]));
        println!("falls, before it lies: {:.1} and {:.1}; after: {:.1} and {:.1}", at(&short, 0.6, 0.95), at(&long, 3.2, 3.8), at(&short, 2.2, 3.0), at(&long, 5.0, 5.5));
        assert!(at(&short, 0.6, 0.95) > at(&short, 2.2, 3.0) + 15.0, "over when it lies");
        assert!(at(&long, 3.2, 3.8) > at(&long, 1.0, 1.6) && at(&long, 3.2, 3.8) > at(&short, 3.2, 3.8) + 15.0, "still rising after three seconds");
        let ([small, _], [large, _]) = (play("tree_lands", [0.0, 0.0]), play("tree_lands", [1.0, 0.0]));
        println!("lands: small {:.1}, large {:.1}", at(&small, 0.0, 1.0), at(&large, 0.0, 1.0));
        assert!(at(&large, 0.0, 1.0) > at(&small, 0.0, 1.0) + 3.0);
    }

    /// Three crates and three barrels within a quarter of a second: one voice each, no louder than our limiter after it can hold, and an end.
    #[test]
    fn a_stack_comes_down_within_bounds_and_ends() {
        let sound = heard(9.0, |t, b| {
            if [0.5, 0.58, 0.66].iter().any(|at| (t - at).abs() < 0.004) {
                assert!(b.happens("break_crate", 1.0, [0.5, 0.0, -2.0], t as f64) && b.happens("break_barrel", 1.0, [-0.5, 0.0, -2.0], t as f64));
            }
        });
        let peak = sound.iter().flatten().fold(0f32, |a, v| a.max(v.abs()));
        println!("a stack: peak {peak:.2}");
        assert!((0.2..1.3).contains(&peak), "{peak}");
        assert!(level(&sound[0][RATE * 8..]) < -70.0, "it ends");
    }

    /// What one holds is over in time, the slower the longer, and never twice the same.
    #[test]
    fn what_one_holds_keeps_time() {
        for (what, ..) in GUNS.iter().filter(|g| g.0.starts_with("hold")) {
            let [l, _] = heard(9.0, |t, b| {
                if let Some(n) = [0.5, 2.5, 4.5, 6.5].iter().position(|at| (t - at).abs() < 0.004) {
                    b.bench.tells(what, [[1.0, 0.545], [1.0, 0.545], [0.0, 0.545], [1.0, 1.0]][n]);
                    assert!(b.happens(what, 0.8, AHEAD, t as f64));
                }
            });
            let of = |n: usize| &l[RATE * (1 + 4 * n) / 2..RATE * (1 + 4 * n) / 2 + RATE * 3 / 2];
            // Nine tenths of it have been heard after so many seconds.
            let long = |l: &[f32]| {
                let all: f32 = l.iter().map(|v| v * v).sum();
                let mut so_far = 0.0;
                l.iter().position(|v| { so_far += v * v; so_far > 0.9 * all }).unwrap() as f32 / RATE as f32
            };
            let peak = l.iter().fold(0f32, |a, v| a.max(v.abs()));
            println!("{what}: up {:.2} and {:.2} s, away {:.2}, slowly up {:.2}; {:.1} dB, peak {peak:.2}", long(of(0)), long(of(1)), long(of(2)), long(of(3)), level(&of(0)[..RATE / 2]));
            assert!(long(of(0)) < 0.55 && long(of(2)) < 0.35 && (0.01..0.7).contains(&peak), "{what}");
            // Going away is heard over calm air as well, which is at -53.
            for n in 0..4 {
                let loud = by_ear(&of(n)[..RATE / 2]);
                println!("  by ear {loud:.1}");
                assert!((-51.0..-28.0).contains(&loud), "{what}, {n}: {loud}");
            }
            let (a, b) = (of(0), of(1));
            let (ab, aa, bb) = a.iter().zip(b).fold((0.0, 0.0, 0.0), |(ab, aa, bb), (a, b)| (ab + a * b, aa + a * a, bb + b * b));
            assert!((ab / (aa * bb as f32).sqrt()).abs() < 0.95, "{what} is the same twice");
        }
    }

    /// Harder is louder, and no two are the same.
    #[test]
    fn what_breaks_is_heard_by_how_hard_it_was_struck() {
        for (what, ..) in GUNS.iter().filter(|g| g.0.starts_with("break")) {
            let [l, _] = heard(12.0, |t, b| {
                if let Some(n) = [0.5, 4.5, 8.5].iter().position(|at| (t - at).abs() < 0.004) {
                    assert!(b.happens(what, [0.35, 1.0, 1.0][n], AHEAD, t as f64));
                }
            });
            let of = |n: usize| &l[RATE * (1 + 8 * n) / 2..RATE * (1 + 8 * n) / 2 + RATE];
            let peak = l.iter().fold(0f32, |a, v| a.max(v.abs()));
            println!("{what}: soft {:.1}, hard {:.1} and {:.1}, peak {peak:.2}", level(of(0)), level(of(1)), level(of(2)));
            assert!(level(of(1)).max(level(of(2))) > level(of(0)) + 2.0 && peak < 1.0, "{what}");
            let (a, b) = (of(1), of(2));
            let (ab, aa, bb) = a.iter().zip(b).fold((0.0, 0.0, 0.0), |(ab, aa, bb), (a, b)| (ab + a * b, aa + a * a, bb + b * b));
            assert!((ab / (aa * bb as f32).sqrt()).abs() < 0.9, "{what} is the same twice");
        }
    }

    /// Where a blow falls is told a moment before it, and may be read a block later than the blow.
    #[test]
    fn a_blow_waits_one_block_for_its_place_and_no_longer() {
        let told: Arc<Told> = Default::default();
        let mut plays = Plays::new(RATE as f32, 5, &ALL[ANVIL], told.clone()).unwrap();
        for (blocks, rings) in [(1, true), (2, false)] {
            plays.skipped(128);
            told.struck.fetch_add(1, Release);
            (0..blocks).for_each(|_| plays.skipped(128));
            assert_eq!(!plays.quiet(), rings, "after {blocks}");
            // Heard, and rung out: then it does not come back when nobody listens for a block.
            let (mut l, mut r) = ([0.0; 128], [0.0; 128]);
            (0..RATE * 20 / 128).for_each(|_| plays.render(&mut l, &mut r));
            assert!(plays.quiet(), "it rings on");
            plays.skipped(128);
            assert!(plays.quiet(), "an old blow came back");
        }
    }

    #[test]
    fn the_anvil_rings_once_and_from_its_side() {
        let [l, r] = heard(3.0, |t, b| {
            if t == 0.5 {
                assert!(b.happens("anvil", 0.6, [1.0, 0.0, 0.0], 0.5));
            }
        });
        let at = RATE / 2;
        assert!(level(&r[..at]) < -110.0, "silent before");
        assert!(level(&r[at..at + RATE / 5]) > -45.0, "heard: {}", level(&r[at..at + RATE / 5]));
        // Whoever looks north, -z, has the east, +x, at the right hand.
        assert!(level(&r[at..]) > level(&l[at..]) + 3.0);
        assert!(level(&r[RATE * 5 / 2..]) < level(&r[at..at + RATE / 5]) - 25.0, "it dies away");
    }

    #[test]
    fn the_coals_glow_the_bellows_blow_and_all_ends_when_one_goes() {
        let [l, _] = heard(9.0, |t, b| {
            b.forge(if t < 6.0 { 0.8 } else { 0.0 }, AHEAD);
            if t == 3.0 {
                b.happens("bellows", 0.6, AHEAD, 3.0);
            }
        });
        let of = |a: f32, b: f32| level(&l[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        assert!(of(2.0, 3.0) > -70.0, "the coals: {}", of(2.0, 3.0));
        assert!(of(3.1, 3.5) > of(2.0, 3.0) + 4.0, "the blow: {} over {}", of(3.1, 3.5), of(2.0, 3.0));
        assert!(of(8.5, 9.0) < -100.0, "gone: {}", of(8.5, 9.0));
    }

    #[test]
    fn a_blade_is_heard_only_while_it_moves_and_faster_is_louder() {
        let of = |fastest: f32| {
            let [l, _] = heard(2.0, |t, b| b.swing(if t < 0.3 { fastest * (t / 0.3 * std::f32::consts::PI).sin() } else { 0.0 }, 0.0, 1.0));
            let (moves, still) = (level(&l[..RATE * 3 / 10]), level(&l[RATE..]));
            assert!(still < -75.0 && level(&l[RATE * 19 / 10..]) < -100.0, "still, it is silent: {still}");
            moves
        };
        let (slow, fast) = (of(0.3), of(1.0));
        assert!(fast > slow + 6.0 && fast > -50.0, "{slow} {fast}");
    }

    /// Between a voice's lows and the hiss of the trees, where the ear looks for it, a sword is no softer than a hammer.
    #[test]
    fn a_sword_is_heard_as_well_as_a_hammer() {
        let of = |weight: f32| {
            let [l, _] = heard(1.0, |t, b| b.swing(if t < 0.2 { 0.7 * (t / 0.2 * std::f32::consts::PI).sin() } else { 0.0 }, weight, 1.0));
            // One pole each: over 300 Hz, under 6000.
            let k = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / RATE as f32).exp();
            let (mut low, mut soft) = (0.0, 0.0);
            let band: Vec<f32> = l[..RATE * 3 / 10].iter().map(|v| {
                low += (v - low) * k(300.0);
                soft += (v - low - soft) * k(6000.0);
                soft
            }).collect();
            level(&band)
        };
        let (sword, hammer) = (of(0.0), of(1.0));
        println!("sword {sword:.1}, hammer {hammer:.1}");
        assert!((-1.0..6.0).contains(&(sword - hammer)), "sword {sword}, hammer {hammer}");
    }

    /// Each small sound is heard, is soft beside a gun, is over soon, and is another each time.
    #[test]
    fn switches_and_menu_are_heard_and_short() {
        use Click::*;
        let of = |kind: Click| heard(1.5, |t, b| if t == 0.1 { b.bench.click(&mut b.engine, kind, 1.0, t as f64) });
        let sums = |l: &[f32]| level(&l[RATE / 10..RATE * 3 / 10]);
        for kind in [Hover, Choose, Back, Slide(0.1), Slide(0.9), No, Open, Shut] {
            let [l, _] = of(kind);
            println!("{kind:?} {:.1}, peak {:.3}", sums(&l), l.iter().fold(0f32, |a, x| a.max(x.abs())));
            assert!((-75.0..-28.0).contains(&sums(&l)), "{kind:?}: {}", sums(&l));
            assert!(level(&l[RATE..]) < -80.0, "{kind:?} goes on: {}", level(&l[RATE..]));
        }
        assert!(sums(&of(Hover)[0]) < sums(&of(Choose)[0]) - 5.0, "to pass over a line is softer than to choose it");
        for what in &SMALL[..3] {
            let [l, _] = heard(4.0, |t, b| if [0.1, 2.1].contains(&t) { assert!(b.bench.strikes(&mut b.engine, what, (t > 1.0) as u8 as f32, 1.0)) });
            let (on, off) = (&l[RATE / 10..RATE / 2], &l[RATE * 21 / 10..RATE * 5 / 2]);
            println!("{what} on {:.1}, off {:.1}", level(on), level(off));
            assert!(level(on) > -65.0 && level(off) > -65.0 && level(&l[RATE * 3 / 2..RATE * 2]) < -80.0, "{what}");
            assert!(on.iter().zip(off).any(|(a, b)| (a - b).abs() > 1e-3), "{what} is the same on and off");
        }
    }

    #[test]
    fn a_heart_beats_twice_and_low() {
        let [l, _] = heard(2.0, |t, b| if t == 0.1 { assert!(b.bench.strikes(&mut b.engine, "heart", 0.0, 1.0)) });
        let part = |from: f32, to: f32| level(&l[(from * RATE as f32) as usize..(to * RATE as f32) as usize]);
        let (one, between, two) = (part(0.10, 0.20), part(0.31, 0.36), part(0.38, 0.48));
        let crossings = l[RATE / 10..RATE / 5].windows(2).filter(|w| w[0] * w[1] < 0.0).count();
        println!("heart {one:.1}, between {between:.1}, {two:.1} dB, some {} Hz", crossings * 5);
        assert!(one > between + 6.0 && two > between + 6.0 && one > two, "two thumps");
        assert!(crossings * 5 < 160, "dull: {} Hz", crossings * 5);
        assert!((-45.0..-14.0).contains(&one) && part(1.5, 2.0) < -75.0);
    }

    /// Fifty lines in half a second are few ticks; and what is no number is no trouble.
    #[test]
    fn a_sweep_over_the_menu_does_not_rattle() {
        let (mut desk, _mixer) = desk();
        for n in 0..50 {
            desk.bench.click(&mut desk.engine, Click::Hover, 1.0, n as f64 * 0.01);
        }
        let ticks = desk.bench.told[UNDER + 1 + 3].struck.load(Relaxed);
        assert!((5..=7).contains(&ticks), "{ticks}");
        desk.bench.click(&mut desk.engine, Click::Slide(f32::NAN), f32::NAN, f64::NAN);
        for (n, what) in SMALL.iter().enumerate() {
            assert!(ALL[UNDER + 1 + n].file.contains("\"name\"") && !what.is_empty());
        }
    }

    fn flies(power: f32, aboard: bool, boost: bool) -> Engine {
        Engine { power, near: 1.0, way: AHEAD, aboard, inside: aboard, boost, ..Default::default() }
    }

    /// Past at 40 m/s: as she comes the pitch is an eighth higher, and when she has gone a tenth lower.
    #[test]
    fn the_pitch_falls_as_she_goes_past() {
        let mut travels = Travels::new(RATE as f32);
        let far = |t: f32| ((t - 4.0) * 40.0).hypot(5.0);
        travels.anew(far(0.0));
        let mut l = vec![];
        for n in 0..RATE * 8 / 128 {
            let mut side: Vec<f32> = (0..128).map(|i| (std::f32::consts::TAU * (440.0 * ((n * 128 + i) as f32 / RATE as f32)).fract()).sin()).collect();
            let mut other = side.clone();
            // Told 25 times a second, as in the game.
            let t = ((n * 128) as f32 / RATE as f32 * 25.0).floor() / 25.0;
            travels.goes([&mut side, &mut other], far(t), true);
            l.extend(side);
        }
        let hz = |a: f32, b: f32| {
            let l = &l[(a * RATE as f32) as usize..(b * RATE as f32) as usize];
            l.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / (b - a)
        };
        println!("comes {:.0} Hz, goes {:.0} Hz", hz(2.0, 3.0), hz(5.0, 6.0));
        assert!((hz(2.0, 3.0) - 440.0 * AIR / (AIR - 40.0)).abs() < 10.0 && (hz(5.0, 6.0) - 440.0 * AIR / (AIR + 40.0)).abs() < 10.0);
        let leap = l[RATE..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
        assert!(leap < 0.08, "no click: {leap}");
    }

    /// She flew on unheard from 400 m to 5: she is heard from there at once and at her own pitch, and begins softly.
    #[test]
    fn what_comes_back_into_hearing_is_where_it_is() {
        let mut travels = Travels::new(RATE as f32);
        let mut phase = 0.0f32;
        let mut plays = |travels: &mut Travels, blocks: usize, far: f32| -> Vec<f32> {
            (0..blocks).flat_map(|_| {
                let mut side: Vec<f32> = (0..128).map(|_| { phase = (phase + 440.0 / RATE as f32).fract(); (std::f32::consts::TAU * phase).sin() }).collect();
                let mut other = side.clone();
                travels.goes([&mut side, &mut other], far, true);
                side
            }).collect()
        };
        travels.anew(400.0);
        plays(&mut travels, 800, 400.0);
        travels.anew(5.0);
        travels.sets_out = 0.0;
        let l = plays(&mut travels, 375, 5.0);
        let hz = l[RATE / 10..].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / 0.9;
        let leap = l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
        println!("back: {hz:.0} Hz, largest leap {leap:.3}");
        assert!((hz - 440.0).abs() < 4.0 && leap < 0.062);
        // And when she is silent, the rest still comes over while she flies off, and then it ends.
        let mut heard = 0;
        for n in 0..2000 {
            let (mut a, mut b) = ([0.0; 128], [0.0; 128]);
            travels.goes([&mut a, &mut b], 5.0 + 40.0 * n as f32 * 128.0 / RATE as f32, false);
            heard += a.iter().filter(|v| **v != 0.0).count();
            if travels.over() {
                break;
            }
        }
        assert!(travels.over() && (690..900).contains(&heard), "{heard}");
    }

    /// Half a kilometre off nothing is bright any more, and nothing is lost either.
    #[test]
    fn from_afar_a_growl_is_left_of_her() {
        let at = |far: f32, boost: bool| {
            let [l, _] = heard(5.0, |_, b| b.ship(&Engine { speed: 30.0, near: 1.0 / (1.0 + (far / 16.0).powi(2)), ..flies(if boost { 1.0 } else { 0.68 }, false, boost) }, 1.0));
            let l = &l[RATE * 3..];
            (level(l), over(l, 1500.0))
        };
        let (here, there, burns) = (at(5.0, false), at(150.0, false), at(400.0, true));
        println!("5 m {here:.1?}, 150 m {there:.1?}, 400 m with the burner {burns:.1?}");
        assert!((12.0..24.0).contains(&(here.0 - there.0)) && burns.0 > there.0 - 8.0);
        assert!(there.0 - there.1 > here.0 - here.1 + 4.0, "the high goes first");
    }

    /// `ship.bass` in assets/feel.json: her weight, and nothing else.
    #[test]
    fn the_slider_gives_her_weight() {
        let fly = |deep: f32| heard(5.0, |_, b| b.ship(&Engine { deep, speed: 25.0, ..flies(0.68, true, false) }, 1.0));
        let parts = |l: &[f32]| {
            let (mut low, k) = ([0.0; 2], 1.0 - (-std::f32::consts::TAU * 120.0 / RATE as f32).exp());
            let (deep, rest): (Vec<f32>, Vec<f32>) = l[RATE * 3..].iter().map(|v| {
                low[0] += (v - low[0]) * k;
                low[1] += (low[0] - low[1]) * k;
                (low[1], v - low[0])
            }).unzip();
            (level(&deep), level(&rest))
        };
        let [(none, _), (usual, bare), (much, full)] = [-1.0, 0.0, 1.0].map(|deep| parts(&fly(deep)[0]));
        println!("under 120 Hz: {none:.1}, {usual:.1}, {much:.1}; the rest: {bare:.1}, {full:.1}");
        assert!(usual > none + 3.0 && much > usual + 1.2 && much - full > usual - bare && full < bare + 6.0);
    }

    #[test]
    fn she_is_heard_and_pushed_and_falls_silent() {
        let fly = |pushed: bool| heard(12.0, |t, b| b.ship(&flies(if t < 6.0 { 0.6 } else { 0.0 }, true, pushed && (3.0..5.0).contains(&t)), 1.0));
        let ([calm, _], [push, _]) = (fly(false), fly(true));
        let of = |l: &[f32], a: f32, b: f32| level(&l[(a * RATE as f32) as usize..(b * RATE as f32) as usize]);
        assert!(of(&calm, 2.0, 3.0) > -45.0, "her chord: {}", of(&calm, 2.0, 3.0));
        println!("calm {:.1}, she lights it {:.1}, held {:.1}, let go {:.1}", of(&calm, 3.2, 4.0), of(&push, 3.1, 3.6), of(&push, 4.0, 5.0), of(&push, 7.0, 7.5));
        // By ear, for her bass is there in calm flight too and hardly weighs in it. Here her power stays as it is; with the game's own,
        // `the_burner_is_plain_over_full_flight` measures.
        let ear = |l: &[f32]| by_ear(&l[RATE * 31 / 10..RATE * 36 / 10]);
        println!("by ear: calm {:.1}, she lights it {:.1}", ear(&calm), ear(&push));
        assert!(ear(&push) > ear(&calm) + 10.0, "the push: {} over {}", ear(&push), ear(&calm));
        // Her low chord swells and sinks by itself, and the ear hardly weighs it: what stands out is over 300 Hz.
        let clear = |l: &[f32]| {
            let mut low = 0.0;
            level(&l[RATE * 4..RATE * 5].iter().map(|v| {
                low += (v - low) * (1.0 - (-std::f32::consts::TAU * 300.0 / RATE as f32).exp());
                v - low
            }).collect::<Vec<_>>())
        };
        println!("held, over 300 Hz: calm {:.1}, pushed {:.1}", clear(&calm), clear(&push));
        assert!(clear(&push) > clear(&calm) + 6.0, "held: {} over {}", clear(&push), clear(&calm));
        assert!(of(&push, 4.0, 5.0) > of(&calm, 4.0, 5.0) + 4.0, "held: {} over {}", of(&push, 4.0, 5.0), of(&calm, 4.0, 5.0));
        assert!(of(&push, 5.1, 5.4) > of(&calm, 5.1, 5.4) + 2.0, "it dies away, and is not cut off");
        assert!(of(&calm, 11.0, 12.0) < -80.0, "gone: {}", of(&calm, 11.0, 12.0));
        assert!(of(&push, 11.5, 12.0) < -60.0, "her weight goes last, but goes: {}", of(&push, 11.5, 12.0));
    }

    /// Note 97, with the power the game gives her: 0.68 ahead and 1 with the burner, so that her bass in plain flight does not eat up the push.
    #[test]
    fn the_burner_is_plain_over_full_flight() {
        let fly = |seed: u32, pushed: bool| {
            heard_by(seed, 5.0, |t, b| {
                let boost = pushed && t >= 3.0;
                b.ship(&Engine { speed: 25.0, ..flies(if boost { 1.0 - 0.32 * (-2.0 * (t - 3.0)).exp() } else { 0.68 }, true, boost) }, 1.0)
            })
        };
        // Her flame flickers as chance has it, and every sound added to `ALL` before it throws other dice for it. One half second of
        // one flight says little, then: twelve flights, and their middle.
        let flights: Vec<_> = (5..17).map(|seed| (fly(seed, false), fly(seed, true))).collect();
        for (a, z) in [(3.1, 3.6), (4.0, 5.0)] {
            let cut = |l: &[f32]| l[(a * RATE as f32) as usize..(z * RATE as f32) as usize].to_vec();
            let mut all = [Vec::new(), Vec::new(), Vec::new()];
            for ([calm, _], [push, _]) in &flights {
                let (was, is) = (cut(calm), cut(push));
                all[0].push(level(&is) - level(&was));
                all[1].push(over(&is, 300.0) - over(&was, 300.0));
                all[2].push(by_ear(&is) - by_ear(&was));
            }
            for (what, v) in ["over calm", "over 300 Hz", "by ear"].iter().zip(&all) {
                println!("{a} to {z} s, {what}: {}", v.iter().map(|d| format!("{d:.1}")).collect::<Vec<_>>().join(" "));
            }
            let [plain, clear, ear] = all.map(|v| v.iter().sum::<f32>() / v.len() as f32);
            // The first try with more bass had 9.4 and 9.7 here, the old sound 13.
            assert!(ear > 10.0, "by ear, from {a} s: {ear}, plainly {plain}, over 300 Hz {clear}");
            assert!(plain > 5.0 && clear > 7.0, "from {a} s: {plain}, {clear}");
        }
    }

    /// Twenty seconds: along through the air, under at 5, in a hurry from 9 to 12, up at 14, the burner from 17 to 19.
    fn dives(t: f32, inside: bool) -> Engine {
        let under = (5.0..14.0).contains(&t);
        let boost = (9.0..12.0).contains(&t) || (17.0..19.0).contains(&t);
        let power = match (under, boost) {
            (true, true) => 0.65,
            (true, false) => 0.5,
            (false, true) => 1.0,
            _ => 0.68,
        };
        let speed = if !under { if boost { 55.0 } else { 25.0 } } else if boost { 14.0 } else { 14.0 - 6.0 * ((t - 5.0) / 3.0).min(1.0) };
        Engine { speed, under, inside, near: if inside { 1.0 } else { 0.72 }, ..flies(power, true, boost) }
    }

    /// As the ear weighs it: the A curve, by its four corners.
    pub fn by_ear(l: &[f32]) -> f32 {
        let part = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / RATE as f32).exp();
        let (highs, k) = ([20.6, 20.6, 107.7, 737.9].map(part), part(12194.0));
        let (mut low, mut top) = ([0.0f32; 4], [0.0f32; 2]);
        level(&l.iter().map(|v| {
            let mut x = *v;
            for (low, by) in low.iter_mut().zip(highs) {
                *low += (x - *low) * by;
                x -= *low;
            }
            for top in &mut top {
                *top += (x - *top) * k;
                x = *top;
            }
            x * 1.259
        }).collect::<Vec<_>>())
    }

    #[test]
    fn the_ear_weighs_as_it_should() {
        // The A curve: 50 Hz -30.2 dB, 100 Hz -19.1, 1000 Hz 0, 4000 Hz +1.
        for (hz, by) in [(50.0f32, -30.2f32), (100.0, -19.1), (1000.0, 0.0), (4000.0, 1.0)] {
            let tone: Vec<f32> = (0..RATE * 2).map(|n| (std::f32::consts::TAU * (hz * n as f32 / RATE as f32).fract()).sin()).collect();
            let is = by_ear(&tone) - level(&tone);
            assert!((is - by).abs() < 1.0, "{hz} Hz: {is}, not {by}");
        }
    }

    /// The air over a corner, by a filter of two poles.
    fn over(l: &[f32], hz: f32) -> f32 {
        let (mut low, k) = ([0.0; 2], 1.0 - (-std::f32::consts::TAU * hz / RATE as f32).exp());
        level(&l.iter().map(|v| {
            low[0] += (v - low[0]) * k;
            let once = v - low[0];
            low[1] += (once - low[1]) * k;
            once - low[1]
        }).collect::<Vec<_>>())
    }

    #[test]
    fn under_water_her_fire_goes_out_and_catches_again() {
        let [l, _] = heard(17.0, |t, b| b.ship(&dives(t, true), 1.0));
        let of = |a: f32, b: f32| &l[(a * RATE as f32) as usize..(b * RATE as f32) as usize];
        let (air, slow, quick, up) = (of(3.0, 5.0), of(8.0, 9.0), of(10.0, 12.0), of(14.3, 15.3));
        println!("whole {:.1} {:.1} {:.1} {:.1}, over 1500 Hz {:.1} {:.1} {:.1} {:.1}", level(air), level(slow), level(quick), level(up), over(air, 1500.0), over(slow, 1500.0), over(quick, 1500.0), over(up, 1500.0));
        assert!(over(slow, 1500.0) < over(air, 1500.0) - 5.0, "the hiss is gone");
        assert!(level(slow) > level(air) - 12.0, "her weight stays");
        assert!(over(quick, 300.0) > over(slow, 300.0) + 2.0, "bubbles rush past the faster she is");
        assert!(level(up) > level(slow) + 3.0 && over(up, 1500.0) > over(slow, 1500.0) + 3.0, "it catches again");
        let step = |d: &[f32]| d.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step(of(4.9, 5.2)) < 3.0 * step(air).max(step(up)) && step(of(13.9, 14.2)) < 3.0 * step(up), "no crack at the water");
    }

    /// Past somebody ashore, at 5, 30 and 150 m, and the dive from the seat and from outside: `cargo test out_there -- --ignored --nocapture`, into `target/ears`.
    #[test]
    #[ignore]
    fn out_there() {
        std::fs::create_dir_all("target/ears").unwrap();
        let keep = |name: &str, sound: &[Vec<f32>; 2]| {
            let (n, rate) = (sound[0].len() as u32 * 4, RATE as u32);
            let mut file = Vec::new();
            for part in [&b"RIFF"[..], &(36 + n).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &rate.to_le_bytes(), &(rate * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &n.to_le_bytes()] {
                file.extend_from_slice(part);
            }
            for (l, r) in sound[0].iter().zip(&sound[1]) {
                [l, r].iter().for_each(|v| file.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
            }
            std::fs::write(format!("target/ears/{name}.wav"), file).unwrap();
        };
        for (far, boost) in [(5.0f32, false), (30.0, false), (150.0, false), (5.0, true), (400.0, true)] {
            // From the left to the right at 40 m/s, before one's face; past at 5 s.
            let sound = heard(10.0, |t, b| {
                let along = (t - 5.0) * 40.0;
                let away = along.hypot(far);
                b.ship(&Engine { speed: 40.0, near: 1.0 / (1.0 + (away / 16.0).powi(2)), way: [along / away, 0.0, -far / away], inside: false, ..flies(if boost { 1.0 } else { 0.68 }, false, boost) }, 1.0);
            });
            let at = |s: &[f32], t: f32| level(&s[((t - 0.25) * RATE as f32) as usize..((t + 0.25) * RATE as f32) as usize]);
            for t in [2.0, 4.0, 5.0, 6.0, 8.0] {
                println!("{far} m, {t} s: left {:.1}, right {:.1}, over 1500 Hz {:.1}", at(&sound[0], t), at(&sound[1], t), over(&sound[0][((t - 0.25) * RATE as f32) as usize..((t + 0.25) * RATE as f32) as usize], 1500.0));
            }
            println!("{far} m: peak {:.2}", sound.iter().flatten().fold(0f32, |a, v| a.max(v.abs())));
            keep(&format!("past-{far}{}", if boost { "-burner" } else { "" }), &sound);
        }
        for (name, inside) in [("seat", true), ("outside", false)] {
            let sound = heard(20.0, |t, b| b.ship(&dives(t, inside), 1.0));
            println!("dive {name}: peak {:.2}", sound.iter().flatten().fold(0f32, |a, v| a.max(v.abs())));
            keep(&format!("dive-{name}"), &sound);
        }
    }

    #[test]
    fn boarding_leaves_no_hole_and_no_bang() {
        let [l, r] = heard(9.0, |t, b| b.ship(&Engine { inside: false, ..flies(0.5, (3.0..6.0).contains(&t), false) }, 1.0));
        let tenths: Vec<f32> = l.chunks(RATE / 5).map(level).collect();
        let usual = tenths[12..15].iter().sum::<f32>() / 3.0;
        assert!(tenths[15..45].iter().all(|d| (usual - 9.0..usual + 9.0).contains(d)), "{usual}: {tenths:.0?}");
        // No step from one sample to the next that the sound itself does not have.
        let step = |d: &[f32]| d.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step(&r[RATE * 29 / 10..RATE * 7]) < 3.0 * step(&r[RATE * 2..RATE * 29 / 10]));
    }

    #[test]
    fn what_is_no_number_breaks_nothing() {
        heard(0.5, |_, b| {
            b.forge(f32::NAN, [f32::NAN; 3]);
            b.happens("anvil", f32::INFINITY, AHEAD, f64::NAN);
            b.swing(f32::NAN, f32::NAN, f32::NAN);
            b.ship(&Engine { power: 0.5, burn: f32::NAN, speed: f32::NAN, near: f32::NAN, way: [f32::NAN; 3], ..Default::default() }, f32::NAN);
        });
    }

    #[test]
    fn a_drink_a_charge_and_a_bolt_that_passes() {
        for (what, least, most) in [("slurp", 0.9, 1.7), ("robot_charge", 0.3, 0.6), ("bolt_passes", 0.12, 0.5)] {
            let [l, r] = heard(2.5, |t, desk| {
                if (t - 0.2).abs() < 0.004 {
                    assert!(desk.happens(what, 1.0, [0.0, 0.0, -1.0], t as f64));
                }
            });
            let parts: Vec<f32> = l.chunks(RATE / 100).zip(r.chunks(RATE / 100)).map(|(l, r)| level(l).max(level(r))).collect();
            let top = parts.iter().copied().fold(f32::MIN, f32::max);
            let loud: Vec<usize> = (0..parts.len()).filter(|n| parts[*n] > top - 20.0).collect();
            let long = (loud[loud.len() - 1] - loud[0]) as f32 / 100.0;
            // How often it goes through nought says how high it is.
            let high = |n: usize| l[n * RATE / 100..(n + 6) * RATE / 100].windows(2).filter(|w| w[0] * w[1] < 0.0).count() as f32 / 0.12;
            let (first, last) = (high(loud[0]), high(loud[loud.len() - 1].saturating_sub(6)));
            let peak = l.iter().chain(&r).fold(0f32, |a, v| a.max(v.abs()));
            println!("{what}: {long:.2} s, loudest {top:.1} dB, peak {peak:.2}, about {first:.0} Hz at first, {last:.0} at last");
            assert!((least..=most).contains(&long), "{what} lasts {long} s");
            assert!((-45.0..-10.0).contains(&top) && peak < 0.95, "{what}: {top} dB, peak {peak}");
            match what {
                "robot_charge" => assert!(last > first * 1.3, "it climbs: {first} to {last}"),
                "bolt_passes" => assert!(last < first, "it falls as it is past: {first} to {last}"),
                _ => {}
            }
        }
    }

    /// Note 150: each spell has weight when it leaves the hand and when it strikes, and the row of spikes is one long run and not seven blows.
    #[test]
    fn spells_have_weight() {
        // How loud by the ear in the busiest tenth, how much of it lies under 250 Hz, the peak, and how it is after two seconds and a half.
        let of = |what: &'static str, times: usize, apart: f32| {
            let [l, r] = heard(3.6, |t, desk| {
                for i in 0..times {
                    if (t - 0.2 - (i as f32 * apart * 100.0).round() / 100.0).abs() < 0.004 {
                        assert!(desk.happens(what, 0.5 + 0.08 * i as f32, [0.0, -0.5, -2.0 - 0.9 * i as f32], t as f64), "{what}");
                    }
                }
            });
            let top = l.chunks(RATE / 10).map(by_ear).fold(f32::MIN, f32::max);
            let k = 1.0 - (-std::f32::consts::TAU * 250.0 / RATE as f32).exp();
            let (mut a, mut b) = (0.0, 0.0);
            let low: Vec<f32> = l.iter().map(|v| { a += (v - a) * k; b += (a - b) * k; b }).collect();
            let peak = l.iter().chain(&r).fold(0f32, |a, v| a.max(v.abs()));
            (top, level(&low) - level(&l), peak, level(&l[RATE * 33 / 10..]) - level(&l))
        };
        let mut all = std::collections::HashMap::new();
        for (what, times) in [("break_barrel", 1), ("earth_spike", 7), ("earth_wall", 1), ("earth_sinks", 1), ("earth_dull", 1), ("fire_cast", 1), ("fire_burst", 1), ("ice_cast", 3), ("ice_hits", 1), ("gust_cast", 1), ("gust_hits", 1), ("page_turns", 1), ("wheel_rises", 1), ("wheel_fire", 1), ("wheel_ice", 1), ("wheel_wind", 1), ("wheel_earth", 1), ("wheel_taken", 1)] {
            let (top, low, peak, after) = of(what, times, if what == "ice_cast" { 0.10 } else { 0.055 });
            println!("{what:12} {top:6.1} dB by ear, under 250 Hz {low:5.1} dB of it, peak {peak:.2}, at the end {after:.0} dB");
            assert!(peak < 1.0 && after < -20.0, "{what}: peak {peak}, {after} dB at the end");
            all.insert(what, (top, low));
        }
        let barrel = all["break_barrel"].0;
        for what in ["earth_spike", "earth_wall", "fire_cast", "fire_burst", "gust_cast"] {
            assert!(all[what].1 > -6.0 && (-10.0..10.0).contains(&(all[what].0 - barrel)), "{what}: {:?}, a barrel {barrel}", all[what]);
        }
        // One turns the ring often: its notes are small beside what is cast, none stands out, and the paper is heard no louder than a page.
        for what in ["wheel_fire", "wheel_ice", "wheel_wind", "wheel_earth"] {
            assert!((all["wheel_fire"].0 - all[what].0).abs() < 5.0 && all[what].0 < all["fire_cast"].0 - 6.0, "{what}: {:?}", ["wheel_fire", "wheel_ice", "wheel_wind", "wheel_earth", "fire_cast", "page_turns", "wheel_rises"].map(|w| (w, all[w].0)));
        }
        assert!((all["wheel_rises"].0 - all["page_turns"].0).abs() < 6.0);
        assert!(all["fire_burst"].0 > all["fire_cast"].0 && all["earth_wall"].0 > all["earth_sinks"].0 + 4.0 && all["earth_wall"].0 > all["earth_dull"].0 + 4.0);
    }

    /// Note 124: the menu as the whole game plays it, volume, hush and limit, over the rain and the surf at the dock.
    #[test]
    fn the_menu_is_heard_over_the_rain() {
        let render = |rain: f32, sea: f32, kind: Option<Click>| {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 2, RATE as f32), 11);
            s.nature(Takes { rain: true, sea: true, wind: true, ..Default::default() });
            s.benched(true);
            s.at(0.0);
            s.air(Air { facing: AHEAD, rain, sea, sea_way: AHEAD, wave_due: f32::INFINITY, ..Default::default() });
            s.hush(true);
            s.up_at_once();
            if let Some(kind) = kind {
                s.click(kind);
            }
            let all = s.ctx.start_rendering_sync();
            all.get_channel_data(0).to_vec()
        };
        // The loudest hundredth of a second of it, all that is over 1200 Hz; and of all that is over 250.
        let part = |d: &[f32], from: f32| {
            let k = 1.0 - (-std::f32::consts::TAU * from / RATE as f32).exp();
            let mut slow = [0.0f32; 2];
            let high: Vec<f32> = d.iter().map(|v| slow.iter_mut().fold(*v, |x, s| { *s += (x - *s) * k; x - *s })).collect();
            let mut parts: Vec<f32> = high.chunks(RATE / 100).map(level).collect();
            parts.sort_by(f32::total_cmp);
            (parts[parts.len() - 1], parts[parts.len() / 2])
        };
        // Not `Shut`: the game says `Back` with it, which is heard.
        let kinds = [Click::Hover, Click::Choose, Click::Back, Click::Slide(0.5), Click::No, Click::Open];
        for (place, rain, sea) in [("quiet", 0.0, 0.0), ("surf", 0.0, 0.5), ("rain", 1.0, 0.5)] {
            let without = render(rain, sea, None);
            for kind in kinds {
                // The same rain, drop by drop, with the click in it and without: what is left is the click as it got through the limit.
                let mut alone = render(rain, sea, Some(kind));
                let peak = alone.iter().fold(0f32, |a, v| a.max(v.abs()));
                alone.iter_mut().zip(&without).for_each(|(a, b)| *a -= b);
                let [bright, all] = [1200.0, 250.0].map(|from| part(&alone, from).0 - part(&without[RATE..], from).1);
                println!("{place:6} {kind:?}: {bright:.1} dB over the rest where it is bright, {all:.1} in all, peak {peak:.2}");
                assert!(bright.max(all) > 3.0 && peak < 0.9, "{place}, {kind:?}: {bright} and {all}, peak {peak}");
            }
        }
    }

    /// It never comes in the way of the others: switched on and off while all goes on.
    #[test]
    fn it_comes_and_goes_through_our_graph() {
        let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 2, RATE as f32), 7);
        s.at(0.0);
        s.air(Air { facing: AHEAD, wave_due: f32::INFINITY, ..Default::default() });
        for on in [true, false, true] {
            s.benched(on);
            s.hum("forge", 0.8, AHEAD);
            s.happens("anvil", 0.6, [0.4, -0.7, -1.2], (0.6, AHEAD));
            s.swing(0.8, 0.5);
            s.tick(0.0);
        }
        let all = s.ctx.start_rendering_sync();
        let d = all.get_channel_data(0);
        assert!(d.iter().all(|v| v.is_finite()) && level(&d[RATE / 2..]) > -60.0, "{}", level(d));
    }

    /// `SIDE_BY_SIDE=<folder> cargo test beside_those_of_before -- --ignored --nocapture`: raw stereo f32 at 48000, and how loud each is.
    /// Those of before go through the whole graph; the bench's come from its player, with the graph's volume but not its limit.
    #[test]
    #[ignore]
    fn beside_those_of_before() {
        let way = [0.28, -0.48, -0.83];
        for (scene, weight, long, gain) in [("anvil", 0.0, 0.0, 0.58), ("forge", 0.0, 0.0, 0.8), ("bellows", 0.0, 0.0, 0.8), ("sword", 0.0, 0.26, 0.38), ("axe", 0.5, 0.36, 0.46), ("hammer", 1.0, 0.45, 0.57), ("ship-in", 0.0, 0.0, 0.6), ("ship-out", 0.0, 0.0, 0.6), ("ship-far", 0.0, 0.0, 0.6)] {
            let flight = Engine { power: gain, speed: 15.0, near: if scene == "ship-far" { 0.2 } else { 1.0 }, way: AHEAD, aboard: scene == "ship-in", inside: scene == "ship-in", ..Default::default() };
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 9, RATE as f32), 11);
            s.nature(Takes { things: true, ..Default::default() });
            s.at(0.0);
            s.air(Air { facing: AHEAD, wave_due: f32::INFINITY, ..Default::default() });
            s.up_at_once();
            match scene {
                "anvil" => s.happens("anvil", 0.6, [0.4, -0.7, -1.2], (gain, way)),
                "forge" | "bellows" => s.hum("forge", gain, way),
                _ if scene.starts_with("ship") => s.engine(flight),
                _ => {
                    s.at(1.0);
                    s.play("whoosh", gain, AHEAD);
                }
            }
            (0..200).for_each(|n| s.tick(n as f64 * 0.04));
            let all = s.ctx.start_rendering_sync();
            let from = if matches!(scene, "forge" | "bellows") || scene.starts_with("ship") { RATE * 3 } else { 0 };
            write(scene, "before", [&all.get_channel_data(0)[from..], &all.get_channel_data(1)[from..]]);

            let lasts = matches!(scene, "forge" | "bellows") || scene.starts_with("ship");
            let mut new = heard(9.0, |t, b| match scene {
                "anvil" if t == 0.0 => _ = b.happens("anvil", 0.6, [0.4, -0.7, -1.2], 0.0),
                "forge" | "bellows" => {
                    b.forge(gain, way);
                    if scene == "bellows" && (t == 4.0 || t == 6.5) {
                        b.happens("bellows", 0.6, way, t as f64);
                    }
                }
                _ if scene.starts_with("ship") => b.ship(&flight, 1.0),
                "sword" | "axe" | "hammer" => b.swing(if (1.0..1.0 + long).contains(&t) { ((t - 1.0) / long * std::f32::consts::PI).sin().powi(2) } else { 0.0 }, weight, 1.0),
                _ => {}
            });
            new.iter_mut().flatten().for_each(|x| *x *= 0.7 * 0.7);
            let from = if lasts { RATE * 3 } else { 0 };
            write(scene, "bench ", [&new[0][from..], &new[1][from..]]);
        }
    }

    /// How loud it is, for comparing; and the sound itself into the folder SIDE_BY_SIDE, if there is one.
    fn write(scene: &str, whose: &str, [l, r]: [&[f32]; 2]) {
        let loudest = l.chunks(RATE / 20).map(level).fold(-120.0, f32::max);
        println!("{scene:8} {whose} mean {:6.1} loudest 50 ms {loudest:6.1} peak {:5.2}", level(l), l.iter().fold(0f32, |a, x| a.max(x.abs())));
        if let Ok(folder) = std::env::var("SIDE_BY_SIDE") {
            let bytes: Vec<u8> = l.iter().zip(r).flat_map(|(l, r)| [*l, *r]).flat_map(f32::to_le_bytes).collect();
            std::fs::write(format!("{folder}/{scene}-{}.f32", whose.trim()), bytes).unwrap();
        }
    }

    /// Each shot beside the one of before, as loud as it reaches the ear: `cargo test guns_beside -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn guns_beside_those_of_before() {
        for (what, ..) in GUNS.into_iter().take_while(|g| !g.0.starts_with("ship")) {
            // At the muzzle, or eight metres off, as `of_a_gun` is told.
            let (hard, off, old) = match what {
                "portal_open" => (1.0, [0.0, 0.0, -8.0], 0.8),
                "portal_no" => (0.8, [0.0, 0.0, -8.0], 0.64),
                "portal_through" => (0.6, [0.0, -0.3, 0.0], 0.6),
                "laser" => (0.7, [0.15, -0.15, -0.9], 0.7),
                _ => (0.55, [0.15, -0.15, -0.6], 0.55),
            };
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 5, RATE as f32), 11);
            s.at(0.0);
            s.air(Air { facing: AHEAD, wave_due: f32::INFINITY, ..Default::default() });
            s.up_at_once();
            s.play(what, old, if off[2] < -2.0 { AHEAD } else { [0.0; 3] });
            let all = s.ctx.start_rendering_sync();
            write(what, "before", [all.get_channel_data(0), all.get_channel_data(1)]);
            let mut new = heard(5.0, |t, b| _ = t == 0.0 && b.happens(what, hard, off, 0.0));
            new.iter_mut().flatten().for_each(|x| *x *= 0.7 * 0.7);
            write(what, "bench ", [&new[0], &new[1]]);
        }
    }

    /// From the seat: struck twice, a pod coughs, the alarm for five seconds, faster and faster, and the end of her; then both from afar.
    const HARM: [(f32, &str, f32, [f32; 3]); 17] = [
        (0.5, "ship_hit", 0.6, [0.5, -0.5, -1.0]),
        (3.0, "ship_cough", 1.0, [2.0, 0.4, 1.5]),
        (4.6, "ship_cough", 1.0, [2.0, 0.4, 1.5]),
        (6.0, "ship_hit", 1.0, [-0.5, -0.5, -1.0]),
        (7.3, "ship_cough", 1.0, [2.0, 0.4, 1.5]),
        (8.0, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (9.0, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (9.9, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (10.6, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (11.2, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (11.7, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (12.1, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (12.4, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (12.7, "ship_alarm", 1.0, [0.0, -0.4, -0.7]),
        (13.0, "ship_blast", 1.0, [0.0, 0.0, -12.0]),
        (20.0, "ship_hit", 0.6, [0.0, 0.0, -25.0]),
        (22.0, "ship_blast", 1.0, [40.0, 0.0, -80.0]),
    ];

    #[test]
    fn the_end_of_her_is_the_loudest_and_the_alarm_does_not_hurt() {
        let of = |what: &str, off: [f32; 3]| {
            let [l, _] = heard(6.0, |t, b| {
                if t == 0.0 {
                    assert!(b.happens(what, 1.0, off, 0.0));
                }
            });
            assert!(l.iter().all(|v| v.abs() <= 1.0), "{what}");
            let it = (l.chunks(RATE / 20).map(level).fold(-120.0, f32::max), level(&l[RATE * 5..]));
            println!("{what:10} loudest 50 ms {:6.1}, five seconds later {:6.1}", it.0, it.1);
            it
        };
        let near = [0.0, 0.0, -1.0];
        let (hit, cough, alarm) = (of("ship_hit", near), of("ship_cough", near), of("ship_alarm", near));
        let (blast, far) = (of("ship_blast", [0.0, 0.0, -12.0]), of("ship_blast", [0.0, 0.0, -90.0]));
        assert!(blast.0 > hit.0 && hit.0 > cough.0 && cough.0 > -45.0, "{blast:?} {hit:?} {cough:?}");
        assert!(alarm.0 > -45.0 && alarm.0 < hit.0 - 3.0, "{alarm:?} beside {hit:?}");
        assert!(far.0 < blast.0 - 6.0 && far.0 > -50.0, "{far:?}");
        assert!([hit, cough, alarm].iter().all(|s| s.1 < -80.0), "they end");
    }

    /// `cargo test her_end_for_ears -- --ignored --nocapture`, printed as the flight below.
    #[test]
    #[ignore]
    fn her_end_for_ears() {
        let mut next = 0;
        let sound = heard(26.0, |t, b| {
            b.ship(&flies(if t < 13.0 { 0.6 } else { 0.0 }, true, false), 1.0);
            while let Some((_, what, hard, off)) = HARM.get(next).filter(|h| h.0 <= t) {
                b.happens(what, *hard, *off, t as f64);
                next += 1;
            }
        });
        let hex: String = sound[0].iter().zip(&sound[1]).flat_map(|(l, r)| [*l, *r]).map(|v| format!("{:04x}", ((v.clamp(-1.0, 1.0) * 32767.0) as i16) as u16)).collect();
        println!("\nHEX harm {hex}");
    }

    /// A flight of 21 seconds for ears, idle, throttle, boost, letting go: `cargo test a_flight_for_ears -- --ignored --nocapture`. It is
    /// printed, a line of hexadecimal 16-bit stereo, for it may run on a machine from which no files come back.
    #[test]
    #[ignore]
    fn a_flight_for_ears() {
        for (name, aboard) in [("seat", true), ("behind", false)] {
            // When, power, speed, boost; between them, straight.
            let plan: [(f32, f32, f32, bool); 13] = [(0.0, 0.25, 0.0, false), (3.0, 0.25, 0.0, false), (6.0, 0.75, 25.0, false), (8.0, 0.75, 32.0, true), (8.5, 1.0, 38.0, true), (9.5, 1.0, 61.0, true), (12.0, 1.0, 61.0, false), (12.3, 0.75, 61.0, false), (15.0, 0.75, 34.0, true), (16.5, 1.0, 61.0, false), (16.8, 0.7, 61.0, false), (18.5, 0.25, 15.0, false), (21.0, 0.0, 0.0, false)];
            let sound = heard(21.0, |t, b| {
                let n = plan.iter().rposition(|p| p.0 <= t).unwrap();
                let (p, q) = (plan[n], plan[(n + 1).min(12)]);
                let f = if q.0 > p.0 { (t - p.0) / (q.0 - p.0) } else { 0.0 };
                b.ship(&Engine { speed: p.2 + (q.2 - p.2) * f, near: if aboard { 1.0 } else { 0.72 }, inside: aboard, ..flies(p.1 + (q.1 - p.1) * f, true, p.3) }, 1.0);
            });
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 21, RATE as f32), 11);
            s.nature(Takes { sea: true, wind: true, ..Default::default() });
            s.at(0.0);
            s.air(Air { facing: AHEAD, sea: 0.05, sea_way: [1.0, 0.0, 0.0], wind: 0.25, wave_due: f32::INFINITY, ..Default::default() });
            s.up_at_once();
            s.also(sound.to_vec());
            let all = s.ctx.start_rendering_sync();
            let hex: String = all.get_channel_data(0).iter().zip(all.get_channel_data(1)).flat_map(|(l, r)| [*l, *r]).map(|v| format!("{:04x}", ((v.clamp(-1.0, 1.0) * 32767.0) as i16) as u16)).collect();
            println!("\nHEX {name} {hex}");
        }
    }

    /// Twenty seconds at the smithy and twenty in the ship, for ears: `cargo test twenty_seconds -- --ignored`, into `target/ears`. As the
    /// game makes them: its own blows with their own speed, its own nodes, volume and limit, the sea and the wind round about.
    #[test]
    #[ignore]
    fn twenty_seconds() {
        use crate::world::swing::{AXE, HAMMER, Heft, SWORD, Swing, Told};
        std::fs::create_dir_all("target/ears").unwrap();
        // When, with what, how long it is held down, and what it strikes.
        let blows: [(f32, &Heft, f32, f32, f32, &str); 9] = [
            (1.5, &SWORD, 0.05, 0.0, 35.0, "anvil"), (3.0, &SWORD, 0.05, 0.0, 35.0, "anvil"), (4.6, &HAMMER, 0.05, 1.0, 17.0, "anvil"),
            (7.5, &HAMMER, 0.05, 1.0, 17.0, "bellows"), (11.0, &SWORD, 0.05, 0.0, 35.0, ""), (12.0, &SWORD, 0.05, 0.0, 35.0, ""), (13.4, &SWORD, 0.45, 0.0, 35.0, ""),
            (15.4, &AXE, 0.05, 0.5, 18.0, ""), (17.2, &HAMMER, 0.85, 1.0, 17.0, ""),
        ];
        let (mut swing, mut tip, mut struck) = (Swing::default(), None::<bevy::math::Vec3>, [false; 9]);
        let smithy = heard(20.0, |t, b| {
            // From four steps off the forge, up to it.
            let far = (4.0 - t).max(1.6);
            b.forge(0.8 / (1.0 + (far / 3.0).powi(2)), [0.5, -0.3, -0.8]);
            let (n, blow) = blows.iter().enumerate().rfind(|(_, b)| t >= b.0 - 0.005).unwrap_or((0, &blows[0]));
            let (at, heft, held, weight, fastest, what) = *blow;
            let since = t - at;
            swing.step(heft, Told { pressed: since.abs() < 0.006, held: (0.0..held).contains(&since), block: false }, 0.01);
            if !what.is_empty() && !struck[n] && swing.stretched(heft) {
                struck[n] = true;
                b.happens(what, (0.6 * heft.hard).min(1.0), [0.4, -0.7, -1.2], t as f64);
                swing.stop();
            }
            let now = swing.pose().along(heft.long * 0.95);
            let fast = tip.replace(now).map_or(0.0, |was| was.distance(now) / 0.01 / fastest).min(1.0);
            b.swing(if fast < 0.03 { 0.0 } else { fast }, weight, 1.0);
        });
        assert!(struck[..4].iter().all(|s| *s), "all four blows landed: {struck:?}");
        // She wakes, takes off, is pushed at nine and at fourteen, and sinks to rest.
        let ship = heard(20.0, |t, b| {
            let boost = (9.0..11.0).contains(&t) || (14.0..15.0).contains(&t);
            let power = if t < 1.0 { 0.0 } else if t < 17.0 { ((t - 1.0) / 5.0).min(1.0) * 0.6 + if boost { 0.3 } else { 0.0 } + 0.1 } else { 0.7 * (1.0 - (t - 17.0) / 2.0).max(0.0) };
            b.ship(&Engine { speed: ((t - 3.0) * 3.0).clamp(0.0, 30.0), ..flies(power, true, boost) }, 1.0);
        });
        // Both portals are shot, one listens to the nearer, goes through it, and tries the rifle; one shot at what holds no portal.
        let shots = [(1.0, "portal_blue", 0.55, 0.6), (1.25, "portal_open", 1.0, 8.0), (3.2, "portal_orange", 0.55, 0.6), (3.45, "portal_open", 1.0, 5.0), (9.5, "portal_through", 0.6, 0.3), (12.0, "portal_blue", 0.55, 0.6), (12.25, "portal_no", 0.8, 6.0), (14.0, "laser", 0.7, 0.9), (15.6, "laser", 0.7, 0.9), (16.6, "laser", 0.7, 0.9)];
        let mut gone = 0;
        let guns = heard(20.0, |t, b| {
            while let Some(&(at, what, hard, far)) = shots.get(gone).filter(|s| t >= s.0) {
                gone += 1;
                assert!(b.happens(what, hard, [0.15, -0.15, -far], at as f64));
            }
            let far = if t < 3.45 { 99.0 } else { (5.0 - (t - 4.5).max(0.0)).abs().max(0.3) };
            b.bench.gate(&mut b.engine, 1.0 / (1.0 + (far / 1.8f32).powi(2)), AHEAD, None);
        });
        for (name, sound, sea) in [("smithy", smithy, 0.12), ("ship", ship, 0.05), ("guns", guns, 0.05)] {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 20, RATE as f32), 11);
            s.nature(Takes { sea: true, wind: true, ..Default::default() });
            s.at(0.0);
            s.air(Air { facing: AHEAD, sea, sea_way: [1.0, 0.0, 0.0], wind: 0.25, wave_due: f32::INFINITY, ..Default::default() });
            s.up_at_once();
            s.also(sound.to_vec());
            let all = s.ctx.start_rendering_sync();
            let (l, r) = (all.get_channel_data(0), all.get_channel_data(1));
            println!("{name}: mean {:.1} dB, highest {:.2}", level(l), l.iter().chain(r).fold(0f32, |a, x| a.max(x.abs())));
            let bytes: Vec<u8> = l.iter().zip(r).flat_map(|(l, r)| [*l, *r]).flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
            let mut file = Vec::new();
            for part in [&b"RIFF"[..], &(36 + bytes.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &(RATE as u32).to_le_bytes(), &(RATE as u32 * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &(bytes.len() as u32).to_le_bytes(), &bytes] {
                file.extend_from_slice(part);
            }
            std::fs::write(format!("target/ears/{name}.wav"), file).unwrap();
        }
    }

    /// The sound to a film of lightning, which has none of its own. `LIGHTNING=file cargo test lightning_for_a_film -- --ignored`: the file
    /// holds what the log said of every strike, `[[seed, [top], [foot]], ..]`. Each thunder alone from its flash on, and the storm without it.
    #[test]
    #[ignore]
    fn lightning_for_a_film() {
        let Ok(file) = std::env::var("LIGHTNING") else { return };
        let strikes: Vec<(u32, [f32; 3], [f32; 3])> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        std::fs::create_dir_all("target/ears").unwrap();
        for n in 0..=strikes.len() {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 24, RATE as f32), 11);
            s.nature(Takes { sea: true, wind: true, rain: true, ..Default::default() });
            s.at(0.0);
            let quiet = Air { facing: AHEAD, wave_due: f32::INFINITY, ..Default::default() };
            match n.checked_sub(1).map(|n| strikes[n]) {
                Some((seed, top, foot)) => {
                    s.air(quiet);
                    s.up_at_once();
                    s.thunder(seed, top, foot);
                }
                None => {
                    s.air(Air { rain: 1.0, sea: 0.5, sea_way: [-1.0, 0.0, 0.0], wind: 0.8, ..quiet });
                    s.up_at_once();
                }
            }
            let all = s.ctx.start_rendering_sync();
            let (l, r) = (all.get_channel_data(0), all.get_channel_data(1));
            println!("LIGHTNING {n}: loudest tenth {:.1} dB, highest {:.2}", l.chunks(RATE / 10).map(level).fold(f32::MIN, f32::max), l.iter().chain(r).fold(0f32, |a, x| a.max(x.abs())));
            let bytes: Vec<u8> = l.iter().zip(r).flat_map(|(l, r)| [*l, *r]).flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
            let mut file = Vec::new();
            for part in [&b"RIFF"[..], &(36 + bytes.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &(RATE as u32).to_le_bytes(), &(RATE as u32 * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &(bytes.len() as u32).to_le_bytes(), &bytes] {
                file.extend_from_slice(part);
            }
            std::fs::write(format!("target/ears/lightning-{n}.wav"), file).unwrap();
        }
    }

    #[test]
    fn a_strike_near_by_is_not_cut_off_at_full_volume() {
        // Rain, a gale, a high sea and thunder at once: above 1 the sound card cuts it off, and that rasps.
        for (seed, far) in [(1u32, 60.0f32), (2, 60.0), (120295, 300.0)] {
            let mut s = Synth::new(OfflineAudioContext::new(2, RATE * 5, RATE as f32), 11);
            s.nature(Takes { sea: true, wind: true, rain: true, ..Default::default() });
            s.at(0.0);
            s.set_volume(1.0);
            s.air(Air { facing: AHEAD, wave_due: 1.0, rain: 1.0, sea: 1.0, sea_way: [-1.0, 0.0, 0.0], wind: 1.0, ..Default::default() });
            s.up_at_once();
            s.thunder(seed, [far * 0.3, 850.0, -far], [0.0, -4.0, -far]);
            let all = s.ctx.start_rendering_sync();
            let both = [all.get_channel_data(0), all.get_channel_data(1)];
            let most = both.iter().flat_map(|d| d.iter()).fold(0f32, |a, x| a.max(x.abs()));
            let over = both.iter().flat_map(|d| d.iter()).filter(|x| x.abs() > 1.0).count();
            println!("THUNDER {far} m, all at once: highest {most:.2}, {over} samples over 1, loudest tenth {:.1} dB", both[0].chunks(RATE / 10).map(level).fold(f32::MIN, f32::max));
            assert!(most > 0.2, "nothing is heard");
            assert!(most <= 1.0, "{far} m: {most}");
        }
    }

    /// `cargo test --release what_it_costs -- --ignored --nocapture`: of the 2.67 ms there are for a block of 128.
    #[test]
    #[ignore]
    fn what_it_costs() {
        let began = Instant::now();
        let (mut desk, mut mixer) = desk();
        println!("made in {:.0} ms", began.elapsed().as_secs_f64() * 1e3);
        for (what, forge, blade, struck) in [("nothing", false, false, false), ("forge", true, false, false), ("gate", false, false, false), ("blade", false, true, false), ("anvil", false, false, true), ("all", true, true, true), ("ship", false, false, false), ("ashore", false, false, false), ("dives", false, false, false), ("too much", true, true, true)] {
            let mut took = Vec::new();
            for block in 0..RATE * 10 / 128 {
                let t = block as f64 * 128.0 / RATE as f64;
                desk.bench.tick(&mut desk.engine, t);
                desk.ship(&Engine { under: what == "dives", ..flies(if matches!(what, "ship" | "ashore" | "dives" | "too much") { 0.7 } else { 0.0 }, what != "ashore", t % 4.0 > 2.0) }, 1.0);
                desk.forge(if forge { 0.8 } else { 0.0 }, AHEAD);
                desk.bench.gate(&mut desk.engine, if what == "gate" { 0.8 } else { 0.0 }, AHEAD, None);
                desk.swing(if blade { 0.7 } else { 0.0 }, 0.0, 1.0);
                if struck && block % 200 == 0 {
                    desk.happens("anvil", 0.6, AHEAD, t);
                }
                // The ship with her burner, things breaking, the wolf and the guns, over and over.
                if what == "too much" && block % 100 == 0 {
                    for (what, ..) in GUNS {
                        desk.happens(what, 1.0, AHEAD, t);
                    }
                }
                desk.engine.update();
                let mut both = [0.0; 256];
                let from = Instant::now();
                mixer.render(&mut both);
                took.push(from.elapsed().as_secs_f64() * 1e3);
            }
            took.sort_by(f64::total_cmp);
            let mean = took.iter().sum::<f64>() / took.len() as f64;
            println!("{what:8} mean {mean:.4} ms, {:.2} % of a core; 99 of 100 {:.4}, worst {:.4}", mean / 2.667 * 100.0, took[took.len() * 99 / 100], took[took.len() - 1]);
        }
    }
}
