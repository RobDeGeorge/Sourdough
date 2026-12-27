//! Footprints. The last few steps are pressed into the sand by the ground's
//! own shader; the tide and the wind take them away again.

use bevy::prelude::*;

use super::painted::{LandPaint, PRINTS, Painted};
use crate::player::Player;
use crate::player::motion::Motion;
use crate::state::AppState;

const STRIDE: f32 = 0.74;

#[derive(Resource, Default)]
struct Steps {
    last: Vec3,
    count: usize,
}

pub struct FootprintsPlugin;

impl Plugin for FootprintsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Steps>()
            .add_systems(Update, tread.run_if(in_state(AppState::Playing)));
    }
}

fn tread(
    mut steps: ResMut<Steps>,
    player: Query<&Motion, With<Player>>,
    land: Res<LandPaint>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let Ok(body) = player.single() else { return };
    let feet = body.feet();
    let moved = (feet - steps.last).xz();
    if body.ground.is_none() || moved.length() < STRIDE {
        return;
    }
    let teleported = moved.length() > STRIDE * 3.0;
    steps.last = feet;
    if teleported {
        return;
    }
    let way = moved.normalize();
    let side = if steps.count % 2 == 0 { 0.11 } else { -0.11 };
    let at = feet.xz() + way.perp() * side;
    for land in &land.0 {
        if let Some(mut paint) = painted.get_mut(land) {
            paint.extension.surface.prints[steps.count % PRINTS] = Vec4::new(at.x, at.y, way.x, way.y);
        }
    }
    steps.count += 1;
}
