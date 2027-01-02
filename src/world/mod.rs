//! Everything in an area that is not the player.

mod rubs;
mod air;
mod airspace;
mod beam;
mod banks;
mod fern;
mod reed;
mod birds;
pub mod by_ear;
#[cfg(not(target_arch = "wasm32"))]
pub mod blocks;
mod boat;
pub mod body;
#[allow(dead_code)]
mod anatomy;
pub mod big_tent;
pub mod bones;
pub mod hollows;
pub(crate) mod clearance;
pub(crate) mod gait;
mod strides;
pub(crate) mod postures;
mod fisherman;
pub mod islanders;
pub mod glow_worms;
#[cfg(not(target_arch = "wasm32"))]
mod guests;
mod fishing_boat;
mod brook;
pub mod bracken;
pub mod breaking;
mod broken;
mod takes;
mod tree_cries;
mod uses;
mod utters;
mod held_cries;
pub mod felling;
mod snap;
mod burning;
mod camp;
mod collision;
mod contact;
pub mod day;
mod doors;
mod edges;
mod fire;
mod bed;
mod fire_view;
mod faces;
mod lamplit;
pub mod layers;
mod wires;
pub mod flight;
mod footprints;
mod geometry;
mod glass;
mod ice;
mod glow;
pub mod grass;
mod grove;
pub mod hand_lamp;
mod hanging;
pub mod prowl;
mod songbirds;
pub mod real_space;
pub mod sound_view;
mod hearing;
pub mod herbs;
pub(crate) mod apart;
mod gloves;
pub mod draw;
mod carry;
pub mod in_hand;
pub mod portal;
mod portal_gun;
mod rifle;
pub mod shots;
mod gusts;
mod spells;
pub mod see_through;
mod indoors;
mod lab;
mod cellar;
pub mod lamps;
mod lightning;
pub mod lights;
pub mod loose;
#[cfg(not(target_arch = "wasm32"))]
pub mod offscreen;
#[cfg(not(target_arch = "wasm32"))]
pub mod rounds;
mod marks;
mod moods;
mod merge;
mod mirror;
pub mod needles;
pub mod moons;
pub mod hawthorn;
pub mod flowers;
pub mod heather;
pub mod heath;
pub mod mullein;
mod order;
mod orders;
pub mod origin;
#[cfg(not(target_arch = "wasm32"))]
mod afterwards;
pub mod over_time;
pub mod painted;
pub use painted::Unspared;
mod people;
mod ripples;
mod roots;
mod sea_life;
pub mod robots;
mod hooks;
mod smithy;
mod seats;
mod shadow_view;
pub mod ship;
pub mod ships;
mod spent_lights;
mod ship_arm;
pub mod ship_lights;
mod skim;
pub(crate) mod skimmer;
mod skimmer_cries;
mod skimmer_model;
mod ship_shape;
mod ship_cries;
mod ship_wreck;
pub mod wreck;
mod sky;
mod slates;
mod small;
mod smoke;
mod underfoot;
pub mod splinters;
pub mod soft;
mod stones;
mod surf;
mod tables;
pub mod tide;
pub mod strewn;
#[allow(dead_code)] // dolphins, jellyfish and the mermaid are not joined to the game yet
mod animals;
pub mod beasts;
mod bearing;
pub mod anemones;
pub mod crabs;
pub mod dolphins;
mod doze;
pub mod mermaid;
pub mod werewolf;
pub mod jellies;
pub mod fishes;
pub mod shoal;
mod survey;
pub(crate) mod swing;
pub mod things;
pub mod placing;
pub mod through;
pub mod tiles;
mod timber;
pub mod quake;
mod rain;
pub mod tune;
pub mod weather;
mod waiting;
mod wash;
pub mod water;
mod well;
pub(crate) mod cinema;
mod wind;
pub mod cave;
mod cannon;
mod dangers;
mod milkshakes;
pub mod places;
pub mod wood;
mod yard;
mod climbs;
pub mod course;
mod course_lap;
mod course_time;
mod crystal;
pub(crate) mod hop;
pub mod holds;
mod holster;
pub mod worn_lamp;

pub use faces::FEELINGS;
pub use collision::physics;

use bevy::prelude::*;

pub use indoors::TOWER;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drips>()
            .add_message::<Dust>()
            .add_message::<Splash>()
            .add_message::<Spray>()
            .add_message::<wash::Foam>()
            .add_message::<wash::Veil>()
            .init_resource::<wash::Wash>()
            .add_message::<Bubbles>()
            .add_message::<Fumes>()
            .add_message::<ShipNews>()
            .add_message::<Stir>()
            .add_message::<Struck>()
            .add_message::<Blow>();
        // One to a line and in this order, so that two branches that each add one merge by themselves.
        app.add_plugins(beam::BeamPlugin);
        app.add_plugins(birds::BirdsPlugin);
        app.add_plugins(boat::BoatPlugin);
        app.add_plugins((brook::BrookPlugin, banks::BanksPlugin, reed::ReedPlugin));
        app.add_plugins((bracken::BrackenPlugin, hawthorn::HawthornPlugin, heath::HeathPlugin, heather::HeatherPlugin));
        app.add_plugins(breaking::BreakingPlugin);
        app.add_plugins(felling::FellingPlugin);
        app.add_plugins(burning::BurningPlugin);
        app.add_plugins(contact::ContactPlugin);
        app.add_plugins(day::DayPlugin);
        app.add_plugins(doors::DoorsPlugin);
        app.add_plugins(edges::EdgesPlugin);
        app.add_plugins(fire::FirePlugin);
        app.add_plugins(bed::BedPlugin);
        app.add_plugins(lamplit::LamplitPlugin);
        app.add_plugins(fire_view::FireViewPlugin);
        app.add_plugins(footprints::FootprintsPlugin);
        app.add_plugins(geometry::GeometryPlugin);
        app.add_plugins(glass::GlassPlugin);
        app.add_plugins(ice::IcePlugin);
        app.add_plugins(glow::GlowPlugin);
        app.add_plugins(lightning::LightningPlugin);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins((over_time::OverTimePlugin, afterwards::AfterwardsPlugin));
        app.add_plugins(grass::GrassPlugin);
        app.add_plugins(grove::GrovePlugin);
        app.add_plugins(hand_lamp::HandLampPlugin);
        app.add_plugins(hanging::HangingPlugin);
        app.add_plugins((hearing::HearingPlugin, prowl::ProwlPlugin, songbirds::SongbirdsPlugin, real_space::RealSpacePlugin, sound_view::SoundViewPlugin, by_ear::ByEarPlugin));
        app.add_plugins(rain::RainPlugin);
        app.add_plugins(through::ThroughPlugin);
        app.add_plugins(indoors::IndoorsPlugin);
        app.add_plugins(lights::LightsPlugin);
        app.add_plugins(lamps::LampsPlugin);
        app.add_plugins(layers::LayersPlugin);
        app.add_plugins(wires::WiresPlugin);
        app.add_plugins(loose::LoosePlugin);
        app.add_plugins(marks::MarksPlugin);
        app.add_plugins(merge::MergePlugin);
        app.add_plugins((see_through::SeeThroughPlugin, mirror::MirrorPlugin, portal_gun::PortalGunPlugin, rifle::RiflePlugin, gloves::GlovesPlugin, ship_cries::ShipCriesPlugin, broken::BrokenPlugin, tree_cries::TreeCriesPlugin, utters::UttersPlugin, held_cries::HeldCriesPlugin));
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(blocks::BlocksPlugin);
        app.add_plugins(order::OrderPlugin);
        app.add_plugins(orders::OrdersPlugin);
        app.add_plugins(origin::OriginPlugin);
        app.add_plugins(painted::PaintedPlugin);
        app.add_plugins(people::PeoplePlugin);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(guests::GuestsPlugin);
        app.add_plugins(ripples::RipplesPlugin);
        app.add_plugins(sea_life::SeaLifePlugin);
        app.add_plugins((shoal::ShoalPlugin, fishes::FishesPlugin, worn_lamp::WornLampPlugin));
        app.add_plugins((crabs::CrabsPlugin, beasts::BeastsPlugin, jellies::JelliesPlugin, dolphins::DolphinsPlugin, mermaid::MermaidPlugin, werewolf::WerewolfPlugin, anemones::AnemonesPlugin, body::BodyPlugin, islanders::IslandersPlugin)).add_plugins(bones::BonesPlugin);
        app.add_plugins(seats::SeatsPlugin);
        app.add_plugins(shadow_view::ShadowViewPlugin);
        app.add_plugins(spent_lights::SpentLightsPlugin);
        app.add_plugins((ship::ShipPlugin, ships::ShipsPlugin));
        app.add_plugins(ship_lights::ShipLightsPlugin);
        app.add_plugins((skimmer::SkimmerPlugin, skimmer_model::SkimmerModelPlugin, skimmer_cries::SkimmerCriesPlugin));
        app.add_plugins(sky::SkyPlugin);
        app.add_plugins(slates::SlatesPlugin);
        app.add_plugins(smoke::SmokePlugin);
        app.add_plugins(underfoot::UnderfootPlugin);
        app.add_plugins(soft::SoftPlugin);
        app.add_plugins(stones::StonesPlugin);
        app.add_plugins(survey::SurveyPlugin);
        app.add_plugins(tables::TablesPlugin);
        app.add_plugins(tide::TidePlugin);
        app.add_plugins((things::ThingsPlugin, placing::PlacingPlugin));
        app.add_plugins(tiles::TilesPlugin);
        app.add_plugins(tune::TunePlugin);
        app.add_plugins(water::WaterPlugin);
        app.add_plugins((wood::WoodPlugin, places::PlacesPlugin, cave::CavePlugin, glow_worms::GlowWormsPlugin));
        app.add_plugins((yard::YardPlugin, in_hand::InHandPlugin, carry::CarryPlugin, camp::CampPlugin, small::SmallPlugin, (course::CoursePlugin, climbs::ClimbsPlugin, course_time::CourseTimePlugin, (hop::HopPlugin, holster::HolsterPlugin), crystal::CrystalPlugin), well::WellPlugin, fishing_boat::FishingBoatPlugin, fisherman::FishermanPlugin, robots::RobotsPlugin, lab::LabPlugin, cinema::CinemaPlugin, cellar::CellarPlugin, smithy::SmithyPlugin, hooks::HooksPlugin));
        app.add_plugins((cannon::CannonPlugin, dangers::DangersPlugin, milkshakes::MilkshakesPlugin));
        app.add_plugins((shots::ShotsPlugin, spells::SpellsPlugin, gusts::GustsPlugin, quake::QuakePlugin));
        app.add_plugins(big_tent::BigTentPlugin);
    }
}

/// Something hit the water. 1 is a stone thrown in.
#[derive(Message, Debug, Clone, Copy)]
pub struct Splash {
    pub at: Vec3,
    pub strength: f32,
}

/// Water thrown up without a sound of its own: legs, a bow, a wave on a rock.
#[derive(Message, Debug, Clone, Copy)]
pub struct Spray {
    pub at: Vec3,
    /// Metres a second, on the whole.
    pub push: Vec3,
    pub drops: u32,
    /// Metres it starts spread over.
    pub wide: f32,
    /// 0 clean drops, 1 a white cloud of them.
    pub mist: f32,
}

/// Air let go under water: it climbs, and is gone at the surface.
#[derive(Message, Debug, Clone, Copy)]
pub struct Bubbles {
    pub at: Vec3,
    /// Metres a second.
    pub push: Vec3,
    pub count: u32,
    /// Metres it starts spread over.
    pub wide: f32,
}

/// Thick smoke or flames from something that burns and is no fireplace.
#[derive(Message, Debug, Clone, Copy)]
pub struct Fumes {
    pub at: Vec3,
    /// Metres a second.
    pub push: Vec3,
    pub count: u32,
    /// Metres it starts spread over, and how large each puff is.
    pub wide: f32,
    pub size: f32,
    /// Flames, or the black smoke over them.
    pub fire: bool,
}

/// What has just befallen the ship, for whoever makes the sounds.
#[derive(Message, Debug, Clone, Copy)]
pub struct ShipNews {
    pub at: Vec3,
    pub what: wreck::Told,
}

/// Drops falling back into the sea, this frame.
#[derive(Resource, Default)]
pub struct Drips(pub Vec<Vec3>);

/// How much more than usual the camp fire is burning; 0 when nobody feeds it.
#[derive(Resource, Default)]
pub struct Blaze(pub f32);

/// A shower of sparks.
#[derive(Message, Debug, Clone, Copy)]
pub struct Burst {
    pub at: Vec3,
    pub sparks: u32,
}

/// Fire was laid to this: dry wood catches (`burning.rs`), anything else does not mind.
#[derive(Message, Debug, Clone, Copy)]
pub struct Ignite(pub Entity);

/// Something was struck by what somebody holds.
#[derive(Message, Debug, Clone, Copy)]
pub struct Struck {
    pub body: Entity,
    pub at: Vec3,
    /// Which way, and as long as it was hard: 1 is a quick cut with a sword.
    pub push: Vec3,
}

impl Struck {
    /// What a quick cut with a sword gives, in newton seconds: some 1.1 kg at 8 m/s.
    const CUT: f32 = 9.0;

    /// The same, said to whatever may break.
    pub fn blow(&self, by: By) -> Blow {
        Blow { at: self.at, push: self.push * Self::CUT, wide: 0.15, by, on: Some(self.body) }
    }
}

/// Who deals a `Blow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Ship,
    Sword,
    Hammer,
    Shot,
    Robot,
    Thrown,
    Fall,
    /// A blast close by.
    Blast,
}

/// Something is hit so hard that it may break. Whoever strikes only says so; whoever can suffer reads it and decides alone.
#[derive(Message, Debug, Clone, Copy)]
pub struct Blow {
    pub at: Vec3,
    /// Which way, and as long as it is hard, in newton seconds.
    pub push: Vec3,
    /// Metres round the place that feel it.
    pub wide: f32,
    pub by: By,
    /// What was hit, if whoever strikes knows it.
    pub on: Option<Entity>,
}

/// Something moving through the water shoves it along.
#[derive(Message, Debug, Clone, Copy)]
pub struct Stir {
    pub at: Vec3,
    pub radius: f32,
    pub push: Vec3,
}

/// Dry sand or earth blown up.
#[derive(Message, Debug, Clone, Copy)]
pub struct Dust {
    pub at: Vec3,
    /// Metres a second.
    pub push: Vec3,
    /// Metres it starts spread over.
    pub wide: f32,
    pub puffs: u32,
}

/// Repeatable scatter in 0..1.
fn pseudo_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277803737);
    x = (x >> 22) ^ x;
    (x as f32) / (u32::MAX as f32)
}
