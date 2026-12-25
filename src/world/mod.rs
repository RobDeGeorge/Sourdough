//! Everything in an area that is not the player.

mod air;
mod beam;
mod boat;
mod burning;
mod contact;
pub mod day;
mod collision;
mod fire;
mod footprints;
mod geometry;
mod grass;
mod herbs;
mod hearing;
mod lights;
pub mod loose;
mod orders;
mod merge;
mod painted;
mod birds;
pub mod hand_lamp;
mod hanging;
mod people;
mod ripples;
mod seats;
mod sky;
mod smoke;
mod stones;
pub mod tide;
mod water;
mod wind;

use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Splash>().add_message::<Stir>().add_plugins(day::DayPlugin).add_plugins((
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
        app.add_plugins((birds::BirdsPlugin, people::PeoplePlugin, hanging::HangingPlugin, boat::BoatPlugin, hand_lamp::HandLampPlugin, burning::BurningPlugin, contact::ContactPlugin, seats::SeatsPlugin, orders::OrdersPlugin, tide::TidePlugin));
    }
}

/// Something hit the water. 1 is a stone thrown in.
#[derive(Message, Debug, Clone, Copy)]
pub struct Splash {
    pub at: Vec3,
    pub strength: f32,
}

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

/// Repeatable scatter in 0..1.
fn pseudo_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277803737);
    x = (x >> 22) ^ x;
    (x as f32) / (u32::MAX as f32)
}
