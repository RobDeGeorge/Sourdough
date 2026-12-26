//! Everything in an area that is not the player.

mod air;
mod airspace;
mod beam;
mod boat;
mod burning;
mod contact;
pub mod day;
mod collision;
mod edges;
mod fire;
pub mod flight;
mod footprints;
mod geometry;
mod grass;
mod grove;
mod herbs;
mod hearing;
mod indoors;
mod lights;
pub mod loose;
#[cfg(not(target_arch = "wasm32"))]
pub mod offscreen;
mod orders;
pub mod origin;
mod merge;
pub mod moons;
mod painted;
mod birds;
pub mod hand_lamp;
mod hanging;
mod people;
mod ripples;
mod sea_life;
mod seats;
pub mod ship;
mod ship_lights;
mod sky;
mod smoke;
mod stones;
mod surf;
pub mod tide;
pub mod strewn;
mod survey;
pub mod tiles;
pub mod tune;
mod water;
mod wind;

use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drips>().add_message::<Spray>().add_message::<Splash>().add_message::<Stir>().add_message::<Dust>().add_plugins((day::DayPlugin, indoors::IndoorsPlugin)).add_plugins((
            beam::BeamPlugin,
            fire::FirePlugin,
            footprints::FootprintsPlugin,
            geometry::GeometryPlugin,
            grass::GrassPlugin,
            hearing::HearingPlugin,
            lights::LightsPlugin,
            loose::LoosePlugin,
            merge::MergePlugin,
            painted::PaintedPlugin,
            ripples::RipplesPlugin,
            sky::SkyPlugin,
            smoke::SmokePlugin,
            stones::StonesPlugin,
            water::WaterPlugin,
        ));
        app.add_plugins((edges::EdgesPlugin, birds::BirdsPlugin, people::PeoplePlugin, hanging::HangingPlugin, boat::BoatPlugin, hand_lamp::HandLampPlugin, burning::BurningPlugin, contact::ContactPlugin, seats::SeatsPlugin, orders::OrdersPlugin, tide::TidePlugin, ship::ShipPlugin, ship_lights::ShipLightsPlugin, tune::TunePlugin, sea_life::SeaLifePlugin));
        // Land too large to load whole.
        app.add_plugins((tiles::TilesPlugin, grove::GrovePlugin, origin::OriginPlugin, survey::SurveyPlugin));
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
