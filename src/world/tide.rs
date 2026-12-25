//! The tide. Both moons pull the sea up on their own side of the world and on
//! the far side too, so it stands high twice a day: when they are overhead,
//! near midnight, and when they are underfoot, near noon.
//!
//! The land, and where shingle and moss lie on it, belongs to the middle level
//! (`water_level_y`). Whatever asks where the water is now asks `Tide`.

use bevy::prelude::*;

use super::day::{Clock, Now};
use crate::area::CurrentArea;

/// Metres of water for a moon's full pull.
const PULL: f32 = 0.52;
/// The smaller moon's share.
const VESPER: f32 = 0.45;
/// Takes the average over a day to nothing.
const REST: f32 = 0.25;
/// Metres an hour that wet sand dries out downwards as the sea leaves it.
const DRIES: f32 = 0.10;

#[derive(Resource, Default, Clone, Copy)]
pub struct Tide {
    /// Metres above the middle level, or below it.
    pub height: f32,
}

impl Tide {
    /// Where the sea stands now, if there is one.
    pub fn level(&self, area: &CurrentArea) -> Option<f32> {
        area.def.water_level_y.map(|middle| middle + self.height)
    }
}

/// How hard a moon this high in the sky pulls: 1 overhead or underfoot, -0.5
/// on the horizon.
fn pull(up: f32) -> f32 {
    1.5 * up * up - 0.5
}

/// Metres above the middle level, from how high the two moons stand.
fn height(luma: f32, vesper: f32) -> f32 {
    PULL * (pull(luma) + VESPER * pull(vesper) - REST)
}

pub fn at(hour: f32, area: &CurrentArea) -> f32 {
    let (luma, vesper) = Now::moons(hour, area);
    height(luma.y, vesper.y)
}

/// How far up the sand is still wet, in metres above the middle level.
pub fn wet_to(hour: f32, area: &CurrentArea) -> f32 {
    (0..=8).map(|i| i as f32 * 0.5).map(|ago| at(hour - ago, area) - ago * DRIES).fold(f32::MIN, f32::max)
}

pub struct TidePlugin;

impl Plugin for TidePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tide>()
            .add_systems(First, |clock: Res<Clock>, area: Option<Res<CurrentArea>>, mut tide: ResMut<Tide>| {
                let height = area.map_or(0.0, |area| at(clock.hour, &area));
                if tide.height != height {
                    tide.height = height;
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_overhead_and_underfoot_low_at_the_horizon() {
        let (over, under, level) = (height(0.92, 0.94), height(-0.92, -0.94), height(0.0, 0.0));
        assert!((over - under).abs() < 1e-5);
        assert!(over > 0.35 && over < 0.60, "{over}");
        assert!(level < -0.35 && level > -0.60, "{level}");
    }
}
