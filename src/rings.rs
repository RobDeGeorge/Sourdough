//! What things sound like when they are struck, dragged or rolled: each rings with tones of its own, by what it is made of and how
//! large it is (Kees van den Doel, Paul Kry, Dinesh Pai, "FoleyAutomatic", 2001; James O'Brien and others, "Synthesizing sounds from
//! rigid-body simulations", 2002). Which touch is which is found in `world/rubs.rs`; `ui/rings.rs` makes them heard.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Stuff {
    /// Boards round a hollow: barrel, crate, bucket.
    Cask,
    /// Solid wood: a stick, a stool, a chair.
    Wood,
    Glass,
    Ware,
    Iron,
    /// Thin sheet: a can, a funnel, a kettle, a lantern.
    Tin,
    /// Books.
    Paper,
    /// A small bell of bronze. No thing is called that by itself: whoever hangs one says so, with `Touch::bell`.
    Bell,
}

impl Stuff {
    pub const ALL: [Self; 8] = [Self::Cask, Self::Wood, Self::Glass, Self::Ware, Self::Iron, Self::Tin, Self::Paper, Self::Bell];

    /// By what it is called in the scene.
    pub fn of(name: &str) -> Self {
        let name = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        match () {
            _ if has(&["book", "scroll", "map"]) => Self::Paper,
            _ if has(&["can_", "funnel", "kettle", "lantern", "helm", "tin"]) => Self::Tin,
            _ if has(&["anvil", "iron", "hoop", "sword", "hammer", "chain"]) => Self::Iron,
            _ if has(&["bottle", "flask", "amber", "blue", "green", "milkshake", "glass"]) => Self::Glass,
            _ if has(&["mug", "teapot", "jar", "jug", "plate", "bowl"]) => Self::Ware,
            _ if has(&["barrel", "crate", "bucket", "chest", "box"]) => Self::Cask,
            _ => Self::Wood,
        }
    }

    /// Hz of the lowest tone of one whose largest half is 0.1 m, and how that falls with its size; seconds until that tone is 60 dB down;
    /// how much sooner the higher ones are; and the tones, against the lowest.
    fn made(self) -> (f32, f32, f32, f32, [f32; TONES]) {
        match self {
            Self::Cask => (270.0, 0.8, 0.30, 0.9, [1.0, 1.47, 2.09, 2.56, 3.39, 4.08, 5.17, 6.2, 7.7, 9.3]),
            // A bar that lies free: 1, 2.76, 5.40, 8.93; and what a real one has between them.
            Self::Wood => (980.0, 1.0, 0.16, 0.8, [1.0, 1.31, 2.76, 3.1, 4.2, 5.4, 6.4, 7.3, 8.93, 11.2]),
            Self::Glass => (2100.0, 0.9, 0.55, 0.5, [1.0, 1.58, 2.32, 2.98, 4.25, 5.1, 6.63, 7.4, 8.6, 9.38]),
            Self::Ware => (1500.0, 0.9, 0.17, 0.7, [1.0, 1.52, 2.32, 3.04, 4.1, 4.9, 6.4, 7.2, 8.4, 9.6]),
            Self::Iron => (1150.0, 0.9, 2.2, 0.6, [1.0, 1.51, 2.41, 2.76, 3.63, 4.9, 5.4, 6.7, 7.9, 8.93]),
            Self::Tin => (430.0, 0.8, 0.45, 0.4, [1.0, 1.34, 1.86, 2.31, 2.97, 3.72, 4.51, 5.8, 7.3, 9.1]),
            Self::Paper => (170.0, 0.6, 0.06, 1.0, [1.0, 1.7, 2.3, 3.2, 4.4, 5.3, 6.1, 7.5, 9.0, 11.0]),
            // No bell is quite round, so each of its low tones is two, close together, that beat (Thomas Rossing, "Science of Percussion
            // Instruments", 2000). The third over the first is a little flat, as in one that was cast and never tuned.
            Self::Bell => (710.0, 1.0, 3.9, 0.75, [1.0, 1.0021, 2.03, 2.38, 2.3852, 3.0, 4.13, 5.41, 6.78, 8.24]),
        }
    }

    /// How long a blow against it lasts, in seconds: the softer it is, the longer, and the duller it sounds.
    pub fn soft(self) -> f32 {
        match self {
            Self::Cask => 0.0022,
            Self::Wood => 0.0014,
            Self::Glass => 0.00025,
            // Its clapper is iron.
            Self::Bell => 0.0002,
            Self::Ware => 0.0004,
            Self::Iron => 0.0003,
            Self::Tin => 0.0005,
            Self::Paper => 0.006,
        }
    }

    /// How loud a blow makes it: what rings for long is loud enough with less, and thin glass is heard though it is small.
    pub fn strong(self) -> f32 {
        match self {
            Self::Iron | Self::Bell => 0.4,
            Self::Tin => 0.6,
            Self::Glass => 1.6,
            _ => 1.0,
        }
    }

    /// How rough its skin is, 0 to 1.
    pub fn rough(self) -> f32 {
        match self {
            Self::Glass | Self::Bell => 0.25,
            Self::Ware | Self::Iron => 0.45,
            Self::Tin => 0.5,
            Self::Paper => 0.6,
            Self::Cask | Self::Wood => 1.0,
        }
    }

    /// Bumps in one turn as it rolls: a barrel has staves, a crate its edges, a bottle hardly any.
    pub fn bumps(self) -> f32 {
        match self {
            Self::Cask => 9.0,
            Self::Wood => 4.0,
            Self::Glass | Self::Ware => 2.0,
            Self::Iron | Self::Tin | Self::Bell => 3.0,
            Self::Paper => 1.0,
        }
    }
}

pub const TONES: usize = 10;

/// One of its tones.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone {
    pub hz: f32,
    /// Seconds until it is 60 dB down.
    pub dies: f32,
    pub loud: f32,
}

/// All its tones. `size`: half its longest side in metres. `who` makes no two of a kind quite the same.
pub fn tones(stuff: Stuff, size: f32, who: u64) -> [Tone; TONES] {
    let (first, falls, dies, sooner, over) = stuff.made();
    let size = size.clamp(0.01, 2.0);
    let first = (first * (0.1 / size).powf(falls)).clamp(45.0, 9000.0);
    let mut dice = (who as u32 ^ (who >> 32) as u32).wrapping_mul(2_654_435_761) | 1;
    let mut stray = || {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        (dice >> 8) as f32 / 8_388_608.0 - 1.0
    };
    // A bell's tones stand where they were cast, else its pairs would no longer beat.
    let strays = if stuff == Stuff::Bell { 0.0 } else { 0.025 };
    let whole = 1.0 + 2.0 * strays * stray();
    // Large things ring longer.
    let long = dies * (size / 0.1).clamp(0.2, 6.0).powf(0.35);
    std::array::from_fn(|n| Tone {
        hz: first * whole * over[n] * (1.0 + strays * stray()),
        dies: long / over[n].powf(sooner),
        loud: (0.75 + 0.25 * stray()) / (1.0 + n as f32 * 0.22),
    })
}

/// How something is touched just now.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Touch {
    /// Which thing.
    pub id: u64,
    pub stuff: Stuff,
    /// Half its longest side, in metres.
    pub size: f32,
    /// From the ear to it.
    pub off: [f32; 3],
    /// How hard it was struck this moment, 0 to 1; 0 if it was not.
    pub blow: f32,
    /// Metres a second at which it slips over what it lies on, and at which it rolls there; turns a second as it does.
    pub slips: f32,
    pub rolls: f32,
    pub turns: f32,
    /// How hard it is pressed on, 1 being by its own weight.
    pub press: f32,
    /// What lies under it swallows: 0 boards and rock, 1 dry sand.
    pub deaf: f32,
}

impl Touch {
    /// A small bell of bronze is struck, `blow` 0 to 1. Say it again with 0 while it rings and it stays where it hangs as one runs on.
    pub fn bell(id: u64, off: [f32; 3], blow: f32) -> Self {
        Self { id, stuff: Stuff::Bell, size: 0.06, off, blow, slips: 0.0, rolls: 0.0, turns: 0.0, press: 1.0, deaf: 0.0 }
    }
}

/// A piece of something broken knocks against something, once.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Shard {
    pub stuff: Stuff,
    /// Half its longest side, in metres.
    pub size: f32,
    /// 0 to 1.
    pub blow: f32,
    /// No two alike, but this one always the same.
    pub who: u32,
    /// From the ear to it.
    pub off: [f32; 3],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_thing_is_called_says_what_it_is() {
        for (name, stuff) in [("Dock_Barrel", Stuff::Cask), ("Prop_crate1", Stuff::Cask), ("Kerosene_Bottle_Tall", Stuff::Glass), ("Kerosene_Can_Green", Stuff::Tin), ("House_mug_mara", Stuff::Ware), ("stick_3", Stuff::Wood), ("House_book_mara", Stuff::Paper), ("Prop_green", Stuff::Glass), ("House_kettle", Stuff::Tin), ("Prop_stool_house", Stuff::Wood), ("House_desk_chair", Stuff::Wood)] {
            assert_eq!(Stuff::of(name), stuff, "{name}");
        }
    }

    #[test]
    fn half_as_large_is_about_twice_as_high_and_no_two_are_alike() {
        for stuff in Stuff::ALL {
            let (large, small) = (tones(stuff, 0.2, 5)[0], tones(stuff, 0.1, 5)[0]);
            assert!((1.4..2.1).contains(&(small.hz / large.hz)), "{stuff:?}: {} and {}", large.hz, small.hz);
            assert!(large.dies > small.dies);
            assert_ne!(tones(stuff, 0.2, 5), tones(stuff, 0.2, 6));
            assert!(tones(stuff, f32::MIN_POSITIVE, 9).iter().chain(&tones(stuff, 50.0, 9)).all(|t| t.hz.is_finite() && t.hz > 40.0 && t.dies > 0.0));
        }
    }
}
