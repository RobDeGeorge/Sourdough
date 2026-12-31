//! Footprints. The last few steps are pressed into the sand by the ground's
//! own shader; the tide and the wind take them away again.

use bevy::prelude::*;

use super::painted::{LandPaint, Painted};
use crate::player::Player;
use crate::player::motion::Motion;
use super::body::Trod;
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
    trod: Option<Res<Trod>>,
    mut seen: Local<u32>,
    land: Res<LandPaint>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let Ok(body) = player.single() else { return };
    let feet = body.feet();
    let moved = (feet - steps.last).xz();
    let trod = trod.as_deref().filter(|t| t.counts);
    let due = trod.map_or(moved.length() >= STRIDE, |t| std::mem::replace(&mut *seen, t.steps) != t.steps);
    if body.ground.is_none() || !due {
        return;
    }
    let teleported = moved.length() > STRIDE * if trod.is_some() { 5.0 } else { 3.0 };
    steps.last = feet;
    if teleported {
        return;
    }
    let way = moved.normalize_or(Vec2::Y);
    let side = if steps.count % 2 == 0 { 0.11 } else { -0.11 };
    let at = trod.map_or(feet.xz() + way.perp() * side, |t| t.at.xz());
    for land in &land.0 {
        if let Some(mut paint) = painted.get_mut(land) {
            paint.extension.surface.tread(steps.count, Vec4::new(at.x, at.y, way.x, way.y));
        }
    }
    steps.count += 1;
}
