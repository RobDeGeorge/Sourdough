//! Dust under one's own feet: where a run, a landing or a slide meets dry sand or earth.

use bevy::prelude::*;

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};

use super::Dust;
use super::body::Touch;
use super::day::Now;
use super::hearing::GroundMap;
use crate::player::Player;
use crate::player::motion::{LOOSE, Motion};
use crate::player::moves::Moves;
use crate::state::AppState;
use crate::switches::Switches;

/// Slower than this, in metres a second, no foot raises any.
const RUNS: f32 = 5.0;
/// Seconds from one puff of a slide to the next.
const SLIDES: f32 = 0.07;

pub struct UnderfootPlugin;

impl Plugin for UnderfootPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, raise.run_if(in_state(AppState::Playing)));
    }
}

/// How many puffs a foot raises on ground of which so much is loose.
fn puffs(loose: f32, pace: f32, hard: f32, landed: bool) -> u32 {
    if loose < 0.35 {
        0
    } else if landed {
        1 + (hard * loose * 2.5) as u32
    } else {
        u32::from(pace > RUNS && loose > 0.5)
    }
}

/// Of sand, turf, rock and the rest, which is earth: what is loose. Sand all of it, earth half.
fn loose(ground: Vec4) -> f32 {
    ground.x + 0.6 * (1.0 - ground.x - ground.y - ground.z).max(0.0)
}

#[allow(clippy::too_many_arguments)]
fn raise(
    time: Res<Time>,
    switches: Res<Switches>,
    mut touches: MessageReader<Touch>,
    mut dusts: MessageWriter<Dust>,
    (map, now): (Option<Res<GroundMap>>, Option<Res<Now>>),
    player: Single<(Entity, &Motion, &Moves), With<Player>>,
    space: SpatialQuery,
    (parents, names): (Query<&ChildOf>, Query<&Name>),
    mut since: Local<f32>,
) {
    let (me, body, moves) = *player;
    let slides = moves.sliding() && body.ground.is_some();
    *since = if slides { *since + time.delta_secs() } else { SLIDES };
    if touches.is_empty() && !(slides && *since >= SLIDES) {
        return;
    }
    let dry = now.is_none_or(|n| n.weather.wet < 0.15);
    let Some(map) = map.filter(|_| dry && switches.on("dust_underfoot")) else {
        touches.clear();
        return;
    };
    // The map knows the land; whether one stands on that or on a deck over it, only a ray does.
    let on_land = |at: Vec3| {
        let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(!LOOSE);
        let under = space.cast_ray(at + Vec3::Y * 0.3, Dir3::NEG_Y, 0.8, true, &filter);
        under.and_then(|h| parents.get(h.entity).ok()).and_then(|p| names.get(p.parent()).ok()).is_some_and(|n| n.as_str() == "Ground")
    };
    let going = body.vel.with_y(0.0);
    for touch in touches.read() {
        // Of a foot the toes push off; out of a leap one of the two is enough.
        let many = if touch.toe { puffs(map.at(touch.at).map_or(0.0, loose), touch.pace, touch.hard, touch.landed) } else { 0 };
        if many > 0 && on_land(touch.at) {
            let push = if touch.landed { Vec3::Y * 0.35 } else { Vec3::Y * 0.30 - going * 0.06 };
            dusts.write(Dust { at: touch.at + Vec3::Y * 0.03, push, wide: if touch.landed { 0.45 } else { 0.15 }, puffs: many });
        }
    }
    if slides && *since >= SLIDES {
        *since = 0.0;
        let at = body.feet();
        if map.at(at).map_or(0.0, loose) > 0.35 && on_land(at) {
            dusts.write(Dust { at: at + Vec3::Y * 0.05, push: going * 0.18 + Vec3::Y * 0.35, wide: 0.35, puffs: 1 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_dusts_and_turf_and_rock_do_not() {
        let (sand, turf, rock, earth) = (loose(Vec4::X), loose(Vec4::Y), loose(Vec4::Z), loose(Vec4::ZERO));
        assert!(puffs(sand, 8.0, 0.8, false) == 1 && puffs(earth, 8.0, 0.8, false) == 1);
        assert!(puffs(sand, 1.4, 0.3, false) == 0, "nobody walks in a cloud");
        assert!([turf, rock].iter().all(|l| puffs(*l, 8.0, 1.0, true) == 0));
        assert!(puffs(sand, 0.0, 1.0, true) > puffs(sand, 0.0, 0.2, true));
    }
}
