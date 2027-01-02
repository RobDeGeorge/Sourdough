//! Everything the game and its interface say to each other.
//!
//! The browser page and the desktop UI both speak these two types, so neither
//! needs to know how the game works inside. `web/index.html` holds the other
//! end of the JSON form: change both together.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::world::tune::{Shift, Tune};

/// Interface -> game.
#[derive(Message, Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToGame {
    /// A panel opened or closed.
    Panel { open: bool },
    /// This into the hand, of what one carries: "Sword", "Axe", "Hammer", "Portal_Gun", "Laser_Rifle", "Spell_Book" or "Hop_Glass". Nothing: empty hands.
    InHand { what: Option<String> },
    /// This was carried when the game was left: it is on one again as soon as it is there. Said once, also when it was nothing.
    Carry { what: Vec<String> },
    /// Which lamps somebody put out or lit on an earlier visit.
    Lamps { set: std::collections::BTreeMap<String, bool> },
    /// The best time over the course on an earlier visit, in seconds.
    CourseBest { secs: Option<f32> },
    /// What is nearest first, and only that is painted; or as before. For comparing: painted_depth.wesl.
    DepthFirst { on: bool },
    /// `pos` is where the eye goes. Flying there, unless `walk`.
    Teleport {
        pos: [f32; 3],
        target: [f32; 3],
        #[serde(default)]
        walk: bool,
    },
    /// Stand on the ground at a spot, wherever that is. `look`: which way to face.
    Stand {
        x: f32,
        z: f32,
        #[serde(default)]
        look: Option<[f32; 3]>,
    },
    /// What one's own face shows: a feeling, `say` for a while, or `rest`.
    Face { shows: String, much: f32 },
    ReturnToSpawn,
    /// Go to another area, or back to the start of this one.
    Travel {
        area: String,
        #[serde(default)]
        spawn: Option<String>,
    },
    ToggleMode,
    /// Fly, or walk.
    Mode { fly: bool },
    /// How many times faster than usual to walk and fly.
    Pace { times: f32 },
    /// Put the nearest loose thing of this name in front of the player.
    Bring { what: String },
    /// Every loose thing back where it began.
    TidyUp,
    /// Everything broken is whole again.
    Mend,
    /// For the walks: so many shots out of the cannon, one after the other, all ways and with all kinds of powder; whoever
    /// sits in it goes first, by the fuse. Then it says how they came down.
    Shots { many: u32 },
    /// All robots shoot, or only one that was struck.
    Robots { fight: bool },
    /// Whatever is so near and can break does: for the walks and for trying it out.
    Break {
        within: f32,
        /// How hard, in newton seconds; if nothing is said, hard enough for anything.
        #[serde(default)]
        push: Option<f32>,
    },
    /// How many pieces lie about, whether they lie still, and whether any fell through the ground.
    Pieces,
    /// Trees so near that can break fall, away from whoever asks; and how many are down, and whether they lie still.
    Fell { within: f32 },
    Tops,
    /// For the walks: loose barrels are dropped on the trunks that lie, and lean on them.
    LoadTops,
    /// The ship back where she was built.
    ShipHome,
    /// The wireframes, as on the Dev page: 0 off, 1 over the picture, 2 alone. For pictures of them.
    Wires { how: u8 },
    /// Switches turned while playing, over what the file and the server say, until the game ends: `switches.rs`.
    Switch { names: Vec<String>, on: bool },
    /// The sound made visible: `sound_view.rs`.
    #[serde(skip)]
    Sound(SoundView),
    /// Everything that differs from how it was built: see `tune.rs`.
    Tune {
        #[serde(default)]
        numbers: Tune,
        #[serde(default)]
        objects: HashMap<String, Shift>,
        /// Features turned on or off: `switches.rs`.
        #[serde(default)]
        switches: bevy::platform::collections::HashMap<String, bool>,
    },
    /// Everything that was placed by hand, area by area, and where the models lie that kora handed out: `things.rs`.
    Things {
        #[serde(default)]
        areas: bevy::platform::collections::HashMap<String, bevy::platform::collections::HashMap<String, serde_json::Value>>,
        #[serde(default)]
        made: bevy::platform::collections::HashMap<String, String>,
    },
    /// Build mode on, or off again: `placing.rs`.
    Placing,
    /// Kora asks where the player is and what they look at.
    Point { ask: u64 },
    /// Leave out dear things, 0 to 3: see `Ease` in `state.rs`.
    Ease { level: u8 },
    Bookmark,
    /// Turn the world to an hour, 0 to 24; and how many real minutes a day
    /// lasts, 0 to hold it still.
    Clock {
        #[serde(default)]
        hour: Option<f32>,
        #[serde(default)]
        minutes: Option<f32>,
        /// Midnights since the first dusk: where the moons are.
        #[serde(default)]
        day: Option<i32>,
    },
    /// `clear`, `clouds`, `wind`, `fog` or `rain`; nothing leaves it to the hour.
    Weather {
        #[serde(default)]
        kind: Option<crate::world::weather::Kind>,
    },
    /// Lightning, now: near by, or a kilometre out at sea.
    Strike { near: bool },
    /// Whether lightning only swells softly, for eyes that cannot bear flashes.
    Flashes { soft: bool },
    Settings {
        sensitivity: Option<f32>,
        fov_deg: Option<f32>,
        /// How much the view goes along with what the body does, 0 to 100.
        sways: Option<f32>,
    },
    /// Where notes were left that nobody has settled: see `marks.rs`.
    Marks { at: Vec<Mark> },
    /// Other games in the same world: `world/guests.rs`.
    Company { ask: Meet },
}

/// What the console asks about company.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meet {
    /// Others may come into this game; on the usual port if none is said.
    Host { port: Option<u16> },
    /// Into the game that hosts there: a name or an address, with or without a port.
    Join { at: String },
    Leave,
    /// Who is here, and how far off.
    Who,
}

/// What the console asks of the visible sound.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundView {
    /// The world lit by what sounds in it, so many times slower than it is.
    Sight { slow: f32 },
    /// The same, on if it was off and off if it was on: the key J.
    Turn,
    /// The rays of every sound, or only of those of this name.
    See { only: Option<String> },
    Off,
    /// Listened to from here, whoever walks about; or from one's own ears again.
    Ear { here: bool },
    /// One clap, here.
    Clap,
    /// Something that claps again and again where one stands now; or it is quiet again.
    Beat { here: bool },
    /// The empty place with three walls, its floor's middle here.
    Room { at: [f32; 3] },
}

/// How the Skimmer sounds, each 0 to 1: how fast her fan turns (silent at 0), how hard it pulls, how far she leans, how deep she is pressed
/// on her springs, how fast the air goes by, and how much water she throws up. `off` points from the ear to her engine, in metres.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Skims {
    pub spin: f32,
    pub push: f32,
    pub lean: f32,
    pub press: f32,
    pub fast: f32,
    pub spray: f32,
    pub off: [f32; 3],
    pub aboard: bool,
}

/// From `world/real_space.rs` to `ui/nature.rs`.
#[derive(Clone, Debug)]
pub struct Ways {
    pub ways: Vec<WayTo>,
    pub room: nature_sound::rays::Room,
}

#[derive(Clone, Copy, Debug)]
pub struct WayTo {
    /// `real_space::FIRE` and so on; what sounded once has a number that nobody else knows, and is found by its place.
    pub id: u64,
    /// From the ear to it.
    pub off: [f32; 3],
    pub paths: nature_sound::Paths,
}

/// How the newest sound that is seen comes to the ear. Times in ms of its own time, loudness in dB against the sound itself one metre off.
#[derive(Serialize, Clone, Debug)]
pub struct Waves {
    pub what: &'static str,
    pub far: f32,
    pub now: f32,
    pub slow: f32,
    /// Off what, when, how loud. The first to come is first.
    pub rows: Vec<(&'static str, f32, f32)>,
    /// Seconds the tail lasts, low, middle and high, and how loud it is.
    pub decay: [f32; 3],
    pub tail: f32,
    /// The share of all directions that lead outside.
    pub open: f32,
}

/// A note: where the eye was, and what it looked at.
#[derive(Debug, Clone, Deserialize)]
pub struct Mark {
    pub id: u32,
    pub pos: [f32; 3],
    pub target: [f32; 3],
}

/// So many songbirds at most are heard at once.
pub const PERCHES: usize = 8;

/// A bird in its tree: `kind` is the engine's songbird of that number, one past them the owl. `off` points from the ear to it.
#[derive(Serialize, Clone, Copy, Debug)]
pub struct Perch {
    pub key: u32,
    pub kind: u8,
    pub off: [f32; 3],
    /// How much it sings, 0..1, and how much keeps it silent.
    pub eager: f32,
    pub hush: f32,
}

/// What one hears of a menu, whichever page it is and whether by keys or by mouse (note 113). Nowhere in the world: no place, no echo.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// Another line, or a button under the mouse. Said as often as you like: the sound keeps to twelve a second.
    Hover,
    Choose,
    Back,
    /// A slider stands so high now, 0 to 1.
    Slide(f32),
    /// That cannot be done.
    No,
    Open,
    Shut,
}

/// The one way in: `ui.write(ui_sound(Click::Choose))`. Silent when "Menu Sounds" is off.
pub fn ui_sound(kind: Click) -> ToUi {
    ToUi::Click(kind)
}

/// Which part of a step is heard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Part {
    /// All of it at once: heel, roll and toe.
    #[default]
    Whole,
    /// The heel, and then its toes.
    Heel,
    Toe,
    /// The toes first, as in a run, and then the heel.
    Ball,
    Settle,
}

impl Part {
    /// What touches now, when `before` is what touched last of this foot in the same step: whether it was the toes.
    pub fn next(toe: bool, before: Option<bool>) -> Self {
        match (before, toe) {
            (Some(false), true) => Self::Toe,
            (Some(true), false) => Self::Settle,
            (_, false) => Self::Heel,
            (_, true) => Self::Ball,
        }
    }

    /// Whether the step begins with it.
    pub fn first(self) -> bool {
        !matches!(self, Self::Toe | Self::Settle)
    }
}

/// Game -> interface.
#[derive(Message, Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToUi {
    /// What is to be read beside the visible sound; none when it is no longer shown.
    Waves(Option<Waves>),
    /// The world is seen by ear: `by_ear.rs`. Map, compass and card make way.
    ByEar(bool),
    /// Which ways all sounds near here take to the ear, twenty times a second; none when that is switched off.
    #[serde(skip)]
    Ways(Option<Ways>),
    /// Leaving wherever this was and loading `area`.
    Arriving { area: String },
    /// The world is ready to walk in.
    Ready { area: String, name: String },
    /// Loading cannot continue.
    Failed { message: String },
    /// Degrees clockwise from north, every frame that it changes: the compass
    /// slides by it.
    Facing { turn: f32 },
    /// Where one is, x and z, which way one looks and where the ship is and points, both from north to
    /// east in radians: whenever any of it changes, for the map.
    Chart { at: [f32; 2], turn: f32, ship: Option<[f32; 3]> },
    /// How well one is, 1 to 0, and how dark the picture, 0 to 1: whenever it changes.
    Health { left: f32, dark: f32 },
    /// Something has just hurt whoever plays: how much of all they can have, and from which side, -1 left to 1 right.
    Hurt { much: f32, side: f32 },
    /// One's own heart beats, so loud, 0 to 1.
    Heart { loud: f32 },
    /// Sent about ten times a second.
    Hud {
        mode: &'static str,
        pos: [f32; 3],
        target: [f32; 3],
        /// How high the feet are.
        feet: f32,
        grounded: bool,
        nearby_id: Option<String>,
        /// The name of what one carries.
        hand: Option<String>,
    },
    /// All that one carries, in the hand or not, and what is in the hand: whenever it changes, named as in `InHand`.
    Carries { what: Vec<String>, hand: Option<String> },
    /// Something made a noise. `web/sound.js` knows the names.
    /// `way` points to it from the player's head, in the world.
    Sound { what: &'static str, gain: f32, way: [f32; 3] },
    /// A foot of the player comes down on something, `step_sand`, or scrapes along it, `slide_sand`: `speed` in metres a second, `wet` 0..1.
    Foot { what: &'static str, gain: f32, way: [f32; 3], speed: f32, landed: bool, wet: f32, part: Part },
    /// What the air is full of here, each 0..1. Sent twenty times a second.
    /// `facing` is the way the player looks; `sea_wide` how far round them the surf is, 0..1,
    /// and `brook_wide` the same of running water. `fall` is water that comes down.
    /// The next `wave` has its crest at the nearest shore in `wave_due` seconds; 1 is an ordinary one. `gale`: how rough the sea is.
    Air { facing: [f32; 3], sea: f32, sea_way: [f32; 3], sea_wide: f32, fall: f32, fall_way: [f32; 3], brook: f32, brook_way: [f32; 3], brook_wide: f32, fire: f32, fire_way: [f32; 3], pan: f32, wind: f32, grass: f32, crickets: f32, indoors: f32, rain: f32, roof: f32, wave_due: f32, wave: f32, gale: f32 },
    /// A lasting sound of one place, twenty times a second while it is to be heard, and once with `gain` 0 when it is not
    /// any more: `forge`, `hull`, `lab`, `portal`, `coals`, `crystal`. `hollow` is no sound: it says how much rock answers all others.
    Hum { what: &'static str, gain: f32, way: [f32; 3] },
    /// The ears are `deep` metres under the water that is drawn, waves and all; above it 0. Said as they go in and come out, and ten times
    /// a second while they are in. `pull`: one's arms just began to pull so hard; `swims`: one swims there and sits in no ship.
    Under { deep: f32, pull: Option<f32>, swims: bool },
    /// Something falls into water. `off` points from the ear to it.
    Splash { strength: f32, off: [f32; 3] },
    /// Something struck something. `off` points from the ear to it; `old` is how the sounds of before are asked for it.
    Knock { stone: bool, mass: f32, force: f32, off: [f32; 3], old: (&'static str, f32, [f32; 3]) },
    /// A loose thing is struck, dragged or rolls, in every picture while it does: `world/rubs.rs`.
    Touch(crate::rings::Touch),
    /// A piece of something broken lands: `world/broken.rs`.
    Shard(crate::rings::Shard),
    /// How fast the tip of what one holds goes through the air, against its fastest, in every picture while it moves and once with 0;
    /// `weight`: 0 a sword, 0.5 an axe, 1 a hammer.
    Swing { fast: f32, weight: f32 },
    /// A small switch by one's own ear: `lamp_click`, `relay_click`, `lantern_wheel`, on or off.
    Switched { what: &'static str, on: bool },
    /// The menu and whatever is like one: made by `ui_sound`.
    Click(Click),
    /// Something sounded once at a place: a door, a timber, a drop. `loud` is how loud close by, `off` points from the ear to it;
    /// `old` is how loud and from where the sounds of before are asked for it.
    Happens { what: &'static str, loud: f32, off: [f32; 3], old: (f32, [f32; 3]) },
    /// Lightning, this very moment: `crate::bolt` with that seed, its two ends in metres from the ear. Its thunder comes when it comes.
    Thunder { seed: u32, top: [f32; 3], foot: [f32; 3] },
    /// One of the islanders (0 Mara, 1 the sailor, 2 the old man) is heard, without words; `off` metres from the ear. The same `seed` moves their mouth.
    Utters { who: usize, says: crate::voice::Says, much: f32, seed: u32, off: [f32; 3] },
    /// Something of the bench's that needs telling more than how hard. What comes into the hand or goes, `hold_sword` and its like: how firmly,
    /// whether it comes, how slowly. A tree: `tree_crack`, `tree_falls`, `tree_lands`, `off` metres from the ear. How hard, how large it is, how long it falls (one second to four), each 0..1;
    /// for one that lands the third is 1 if no other is still falling.
    Tree { what: &'static str, turns: [f32; 3], off: [f32; 3] },
    /// All songbirds there are round about, some ten times a second; who is missing has stopped.
    Songs { birds: [Option<Perch>; PERCHES] },
    /// `within_reach`, `carrying`, or nothing to pick up.
    Hands { state: Option<&'static str> },
    /// `near` a boat, rowing `afloat`, rowing beside a `landing`, or none.
    Boat { state: Option<&'static str> },
    /// `ladder` or `beside` the ship, `climbing`, and at the stick: `parked`,
    /// `hemmed` in, `adrift`, `flying`, over ground too `steep`, at the `edge`.
    Ship { state: Option<&'static str> },
    /// The ship's engines, ten times a second while they run. `power`, `burn`
    /// (the long flame) and `near` are 0..1; `way` points to her from the player's head. `boost`: the long flame is asked for; that is told at once.
    /// `throttle`, -1..1: what the pilot asks ahead. `roll`, -1..1: how fast she rolls, left to right. `under`: she dives.
    Engine { power: f32, burn: f32, speed: f32, high: f32, near: f32, way: [f32; 3], aboard: bool, inside: bool, boost: bool, louder: f32, deep: f32, throttle: f32, roll: f32, under: bool },
    /// The Skimmer, twenty times a second while her fan turns, and once when it stands.
    Skims(Skims),
    /// A `seat` within reach, `seated`, or none.
    Seat { state: Option<&'static str> },
    /// A door within reach that is `shut` or `open`, the lever of the robots (`robots_rest`, `robots_fight`), or none.
    Door { state: Option<&'static str> },
    /// A lamp one looks at within reach, `lit` or `out`, or none; the great light is `beaming` or `dark`.
    Lamp { state: Option<&'static str> },
    /// The course was run faster than ever: to be remembered.
    CourseBest { secs: f32 },
    /// Which lamps the player has put out or lit, by name: to be remembered.
    Lamps { set: std::collections::BTreeMap<String, bool> },
    /// `dark` round whoever has not yet switched on the lamp they wear, or none.
    Worn { state: Option<&'static str> },
    /// `low` when crouching; in the water `swimming`, `under`, or at a `ledge` to climb.
    Body { state: Option<&'static str> },
    /// The hour, 0 to 24. Sent twice a second.
    Clock { hour: f32, day: i32 },
    Bookmark { pos: [f32; 3], target: [f32; 3] },
    /// What the console can bring here. Sent on arriving.
    Things { names: Vec<&'static str> },
    /// The answer to `Point`.
    Pointed { ask: u64, here: serde_json::Value },
    /// Changed by hand in build mode: whole things by name, none for one that was taken away.
    Placed { area: String, set: HashMap<String, Option<crate::world::things::Thing>> },
    /// The same as it goes to kora: a stroke of the ground brush, and what went along with the ground.
    Shaped { area: String, set: HashMap<String, serde_json::Value> },
    /// Z: the last thing done here since the game began; and with Shift, what Z took back.
    UndoPlaced,
    RedoPlaced,
    SavePlaced,
    /// Build mode as it is now, whenever that changes; none when it is off.
    Placing { now: Option<crate::world::placing::Shown> },
    /// What came of something asked in the console.
    Answer { text: String, ok: bool },
}

pub struct MessagesPlugin;

impl Plugin for MessagesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ToGame>().add_message::<ToUi>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_heel_then_toes_or_toes_then_heel() {
        assert_eq!([Part::next(false, None), Part::next(true, Some(false))], [Part::Heel, Part::Toe]);
        assert_eq!([Part::next(true, None), Part::next(false, Some(true))], [Part::Ball, Part::Settle]);
        // The heel twice: a new step whose toes never came.
        assert!(Part::next(false, Some(false)).first() && Part::next(true, Some(true)).first());
    }
}
