//! The rules of "Last Light", without the engine: five nights at the lighthouse. What time does, what oil does,
//! which ships come, what a keeper learns, how it ends. `mod.rs` tells it what the player did and shows what it says.

pub const NIGHTS: u8 = 5;
/// Real minutes from one dawn to the next: the engine's own clock runs at this pace, so sky and rules agree.
pub const DAY_MINUTES: f32 = 6.5;
pub const DAWN: f32 = 6.5;
pub const DUSK: f32 = 19.5;
/// Seconds of daylight and of night.
pub const DAY: f32 = DAY_MINUTES * 60.0 * (DUSK - DAWN) / 24.0;
pub const NIGHT: f32 = DAY_MINUTES * 60.0 - DAY;

pub const TANK: f32 = 60.0;
pub const FLASK: f32 = 18.0;
pub const PAGES: u8 = 5;
/// So many ships lost, and the keeper is relieved of the post.
pub const LOST: u8 = 3;
/// Seconds a ship is among the rocks, and somebody washed ashore holds out.
pub const CROSSING: f32 = 45.0;
pub const HOLDS_OUT: f32 = 80.0;
const HEALTH: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Relieved,
    Dismissed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Title,
    /// Dawn: something useful has washed ashore, and one of three may be kept.
    Choose,
    Day,
    Night,
    /// The last morning: the relief boat lies at the dock.
    Leaving,
    Over(End),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perk {
    Satchel,
    SeaLegs,
    Oilskin,
    WhaleOil,
    StormGlass,
    KeenEdge,
    BrightWick,
    WolfBell,
}

impl Perk {
    pub const ALL: [Self; 8] = [Self::Satchel, Self::SeaLegs, Self::Oilskin, Self::WhaleOil, Self::StormGlass, Self::KeenEdge, Self::BrightWick, Self::WolfBell];

    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Satchel => ("A mail satchel", "Carry two more flasks"),
            Self::SeaLegs => ("Good boots", "Move an eighth faster"),
            Self::Oilskin => ("A thick oilskin", "Bites take a third less"),
            Self::WhaleOil => ("A keg of clean oil", "The great light burns a fifth less"),
            Self::StormGlass => ("Storm glass", "Half of all gusts leave the light burning"),
            Self::KeenEdge => ("A whetstone", "The wolf gives up one blow sooner"),
            Self::BrightWick => ("A braided wick", "Ships need the light for less of their way"),
            Self::WolfBell => ("An iron bell", "The wolf stays away twice as long"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Due {
    Ship,
    Gust,
    Castaway,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Crossing {
    pub number: u32,
    pub gone: f32,
    pub lit: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Dusk,
    Dawn,
    ShipComes(u32),
    ShipSaved(u32),
    ShipLost(u32),
    /// A gust puts out the great light.
    Gust,
    /// The storm glass held.
    Held,
    Castaway,
    CastawayLost,
    /// The tank has run dry.
    Dry,
    OilLow,
    Over(End),
}

#[derive(Clone, Debug)]
pub struct Run {
    seed: u32,
    dice: u32,
    pub phase: Phase,
    /// 1 to `NIGHTS`.
    pub night: u8,
    /// Seconds into this day or night.
    pub into: f32,
    pub oil: f32,
    pub flasks: u8,
    pub health: f32,
    pub saved: u8,
    pub lost: u8,
    pub rescued: u8,
    pub pages: u8,
    pub falls: u8,
    pub perks: Vec<Perk>,
    pub offers: Vec<Perk>,
    due: Vec<(f32, Due)>,
    pub crossings: Vec<Crossing>,
    /// Seconds somebody on the shore still holds out.
    pub castaway: Option<f32>,
    ships: u32,
    low: bool,
}

impl Run {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            dice: 0,
            phase: Phase::Title,
            night: 1,
            into: 0.0,
            oil: 20.0,
            flasks: 0,
            health: HEALTH,
            saved: 0,
            lost: 0,
            rescued: 0,
            pages: 0,
            falls: 0,
            perks: vec![],
            offers: vec![],
            due: vec![],
            crossings: vec![],
            castaway: None,
            ships: 0,
            low: false,
        }
    }

    /// 0 to 1, the same for the same seed.
    pub fn luck(&mut self) -> f32 {
        self.dice = self.dice.wrapping_add(1);
        let mut x = self.seed.wrapping_mul(0x9e37_79b9) ^ self.dice.wrapping_mul(0x85eb_ca6b);
        x = (x ^ x >> 15).wrapping_mul(0x2c1b_3c6d);
        x = (x ^ x >> 12).wrapping_mul(0x297a_2d39);
        ((x ^ x >> 15) >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn has(&self, perk: Perk) -> bool {
        self.perks.contains(&perk)
    }

    pub fn begin(&mut self) {
        if self.phase == Phase::Title {
            (self.phase, self.into) = (Phase::Day, 0.0);
        }
    }

    pub fn choose(&mut self, which: usize) -> Option<Perk> {
        let perk = *self.offers.get(which).filter(|_| self.phase == Phase::Choose)?;
        self.perks.push(perk);
        self.offers.clear();
        (self.phase, self.into) = (Phase::Day, 0.0);
        Some(perk)
    }

    pub fn carries(&self) -> u8 {
        if self.has(Perk::Satchel) { 5 } else { 3 }
    }

    pub fn pace(&self) -> f32 {
        if self.has(Perk::SeaLegs) { 1.125 } else { 1.0 }
    }

    /// Oil a second. It goes faster every night, as the nights get rougher.
    pub fn burns(&self) -> f32 {
        (0.42 + 0.06 * (self.night - 1) as f32) * if self.has(Perk::WhaleOil) { 0.8 } else { 1.0 }
    }

    /// The share of its way for which a ship has to see the light.
    pub fn needs(&self) -> f32 {
        if self.has(Perk::BrightWick) { 0.35 } else { 0.5 }
    }

    pub fn blows(&self) -> u8 {
        if self.has(Perk::KeenEdge) { 2 } else { 3 }
    }

    /// Seconds the wolf stays away once driven off.
    pub fn respite(&self) -> f32 {
        (50.0 - 5.0 * self.night as f32) * if self.has(Perk::WolfBell) { 2.0 } else { 1.0 }
    }

    /// The first night he only watches.
    pub fn hunted(&self) -> bool {
        self.phase == Phase::Night && self.night > 1 && self.into > 15.0
    }

    pub fn take_flask(&mut self) -> bool {
        let room = self.flasks < self.carries();
        self.flasks += room as u8;
        room
    }

    /// At the oil room: as many as the tank has room for. What is over stays in the bag.
    pub fn pour(&mut self) -> u8 {
        let mut poured = 0;
        while self.flasks > 0 && self.oil + FLASK * 0.5 <= TANK {
            self.oil = (self.oil + FLASK).min(TANK);
            self.flasks -= 1;
            poured += 1;
        }
        self.low &= self.oil < 15.0;
        poured
    }

    pub fn read_page(&mut self) -> u8 {
        self.pages = (self.pages + 1).min(PAGES);
        self.pages
    }

    pub fn rescue(&mut self) -> bool {
        let there = self.castaway.take().is_some();
        if there {
            self.rescued += 1;
            self.health = (self.health + 30.0).min(HEALTH);
        }
        there
    }

    pub fn rest(&mut self, dt: f32) {
        self.health = (self.health + 6.0 * dt).min(HEALTH);
    }

    /// Whether that was too much: then one wakes by the fire with nothing in the bag.
    pub fn bitten(&mut self) -> bool {
        self.health -= if self.has(Perk::Oilskin) { 16.0 } else { 24.0 };
        if self.health > 0.0 {
            return false;
        }
        self.health = HEALTH * 0.6;
        self.flasks = 0;
        self.falls += 1;
        true
    }

    /// At the dock on the last morning.
    pub fn leave(&mut self) -> bool {
        let goes = self.phase == Phase::Leaving;
        if goes {
            self.phase = Phase::Over(End::Relieved);
        }
        goes
    }

    pub fn left(&self) -> f32 {
        match self.phase {
            Phase::Day => DAY - self.into,
            Phase::Night => NIGHT - self.into,
            _ => 0.0,
        }
    }

    fn plan(&mut self) {
        let ships = [1, 2, 2, 3, 4][self.night as usize - 1];
        let gusts = [0, 1, 1, 2, 2][self.night as usize - 1];
        self.due.clear();
        // Spread over the night, the last early enough to be through by dawn.
        let room = NIGHT - CROSSING - 12.0 - 18.0;
        for i in 0..ships {
            let at = 18.0 + room * (i as f32 + 0.2 + 0.6 * self.luck()) / ships as f32;
            self.due.push((at, Due::Ship));
        }
        for i in 0..gusts {
            // Never two on the way of one ship: whoever is quick up the stair loses none to the dice.
            let at = 30.0 + (NIGHT - 60.0) * (i as f32 + self.luck() * if gusts > 1 { 0.2 } else { 1.0 }) / gusts as f32;
            self.due.push((at, Due::Gust));
        }
        if self.night > 1 {
            let at = 20.0 + (NIGHT - HOLDS_OUT - 30.0) * self.luck();
            self.due.push((at, Due::Castaway));
        }
        self.due.sort_by(|a, b| b.0.total_cmp(&a.0));
    }

    fn offer(&mut self) {
        let mut left: Vec<Perk> = Perk::ALL.into_iter().filter(|p| !self.has(*p)).collect();
        self.offers = (0..3).map(|_| {
            let i = (self.luck() * left.len() as f32) as usize;
            left.swap_remove(i.min(left.len() - 1))
        }).collect();
    }

    /// `dt` seconds go by. `lit`: whether the great light burns.
    pub fn step(&mut self, dt: f32, lit: bool) -> Vec<Event> {
        let mut said = vec![];
        if !matches!(self.phase, Phase::Day | Phase::Night) {
            return said;
        }
        self.into += dt;
        let burning = lit && self.oil > 0.0;
        if burning {
            self.oil = (self.oil - self.burns() * dt).max(0.0);
            if self.oil == 0.0 {
                said.push(Event::Dry);
            } else if self.oil < 15.0 && !self.low && self.phase == Phase::Night {
                self.low = true;
                said.push(Event::OilLow);
            }
        }
        if self.phase == Phase::Day {
            if self.into >= DAY {
                (self.phase, self.into, self.low) = (Phase::Night, 0.0, false);
                self.plan();
                said.push(Event::Dusk);
            }
            return said;
        }
        while self.due.last().is_some_and(|d| d.0 <= self.into) {
            match self.due.pop().map(|d| d.1) {
                Some(Due::Ship) => {
                    self.ships += 1;
                    self.crossings.push(Crossing { number: self.ships, gone: 0.0, lit: 0.0 });
                    said.push(Event::ShipComes(self.ships));
                }
                Some(Due::Gust) if burning => {
                    let holds = self.has(Perk::StormGlass) && self.luck() < 0.5;
                    said.push(if holds { Event::Held } else { Event::Gust });
                }
                Some(Due::Castaway) => {
                    self.castaway = Some(HOLDS_OUT);
                    said.push(Event::Castaway);
                }
                _ => {}
            }
        }
        if let Some(left) = &mut self.castaway {
            *left -= dt;
            if *left <= 0.0 {
                self.castaway = None;
                said.push(Event::CastawayLost);
            }
        }
        let needs = self.needs();
        for ship in &mut self.crossings {
            ship.gone += dt;
            ship.lit += if burning { dt } else { 0.0 };
        }
        for ship in self.crossings.extract_if(.., |s| s.gone >= CROSSING) {
            if ship.lit >= needs * CROSSING {
                self.saved += 1;
                said.push(Event::ShipSaved(ship.number));
            } else {
                self.lost += 1;
                said.push(Event::ShipLost(ship.number));
            }
        }
        if self.lost >= LOST {
            self.phase = Phase::Over(End::Dismissed);
            said.push(Event::Over(End::Dismissed));
        } else if self.into >= NIGHT {
            self.castaway = None;
            self.crossings.clear();
            self.into = 0.0;
            said.push(Event::Dawn);
            if self.night == NIGHTS {
                self.phase = Phase::Leaving;
            } else {
                self.night += 1;
                self.offer();
                self.phase = Phase::Choose;
            }
        }
        said
    }

    pub fn score(&self) -> u32 {
        let kept = self.saved as u32 * 100 + self.rescued as u32 * 75 + self.pages as u32 * 50;
        let end = if self.phase == Phase::Over(End::Relieved) { 250 } else { 0 };
        (kept + end).saturating_sub(self.falls as u32 * 40 + self.lost as u32 * 60)
    }

    pub fn rank(&self) -> &'static str {
        match self.score() {
            1700.. => "Keeper of the Last Light",
            1300.. => "First Keeper",
            900.. => "Second Keeper",
            400.. => "Lamp Hand",
            _ => "Relief Keeper",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.1;

    /// Plays a whole week. `flasks`: how many are brought in a day; `quick`: seconds until a blown out light burns again.
    fn play(seed: u32, flasks: u8, quick: f32) -> (Run, f32) {
        let mut run = Run::new(seed);
        run.begin();
        let (mut all, mut out) = (0.0, 0.0f32);
        let mut stock = 0;
        while !matches!(run.phase, Phase::Leaving | Phase::Over(_)) {
            match run.phase {
                Phase::Choose => {
                    assert_eq!(run.offers.len(), 3);
                    run.choose(0).unwrap();
                }
                phase => {
                    if phase == Phase::Day && run.into == 0.0 {
                        stock += flasks;
                    }
                    while stock > 0 && run.oil + FLASK <= TANK && run.take_flask() {
                        stock -= 1;
                        run.pour();
                    }
                    out = (out - DT).max(0.0);
                    if run.step(DT, phase == Phase::Night && out == 0.0).contains(&Event::Gust) {
                        out = quick;
                    }
                    all += DT;
                }
            }
        }
        (run, all)
    }

    #[test]
    fn a_week_lasts_over_half_an_hour_and_a_good_keeper_sees_it_through() {
        for seed in 0..200 {
            let (mut run, seconds) = play(seed, 7, 20.0);
            assert!(seconds > 30.0 * 60.0, "seed {seed}: {seconds} s");
            assert_eq!((run.phase, run.lost, run.saved), (Phase::Leaving, 0, 12), "seed {seed}");
            assert!(run.leave() && run.phase == Phase::Over(End::Relieved));
        }
    }

    #[test]
    fn whoever_brings_no_oil_is_dismissed() {
        for seed in 0..200 {
            let (run, _) = play(seed, 0, 20.0);
            assert_eq!(run.phase, Phase::Over(End::Dismissed), "seed {seed}");
        }
    }

    #[test]
    fn too_little_oil_is_felt() {
        let lost: u32 = (0..100).map(|seed| play(seed, 3, 20.0).0.lost as u32).sum();
        assert!(lost > 100, "{lost} ships in a hundred weeks");
    }

    #[test]
    fn the_same_seed_is_the_same_week_and_no_perk_comes_twice() {
        let (a, b) = (play(7, 7, 20.0).0, play(7, 7, 20.0).0);
        assert_eq!(a.perks, b.perks);
        for seed in 0..100 {
            let perks = play(seed, 7, 20.0).0.perks;
            assert!(perks.iter().enumerate().all(|(i, p)| !perks[..i].contains(p)), "{perks:?}");
        }
    }

    #[test]
    fn a_full_tank_leaves_the_rest_in_the_bag() {
        let mut run = Run::new(1);
        run.oil = 50.0;
        run.flasks = 3;
        assert_eq!((run.pour(), run.flasks, run.oil), (1, 2, TANK));
        assert_eq!(run.pour(), 0);
    }

    #[test]
    fn a_fall_costs_the_bag_and_not_the_week() {
        let mut run = Run::new(1);
        run.flasks = 2;
        let bites = (1..).find(|_| run.bitten()).unwrap();
        assert_eq!((bites, run.flasks, run.falls), (5, 0, 1));
        assert!(run.health > 0.0);
    }
}
