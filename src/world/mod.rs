//! Everything in an area that is not the player.

mod air;
mod beam;
mod collision;
mod fire;
mod geometry;
mod grass;
mod lights;
mod painted;
mod sky;
mod water;

use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            beam::BeamPlugin,
            fire::FirePlugin,
            geometry::GeometryPlugin,
            grass::GrassPlugin,
            lights::LightsPlugin,
            painted::PaintedPlugin,
            sky::SkyPlugin,
            water::WaterPlugin,
        ));
    }
}

/// Repeatable scatter in 0..1.
fn pseudo_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277803737);
    x = (x >> 22) ^ x;
    (x as f32) / (u32::MAX as f32)
}
