//! A flight round a large land, for measuring: `?flight=60` in the address, or
//! `MINDTIDE_FLIGHT=60` outside the browser, is metres a second. It says how
//! long frames took and how often the land was not ready in time.

use bevy::prelude::*;

use super::tiles::{Behind, CEILING};
use crate::area::CurrentArea;
use crate::player::motion::Motion;
use crate::player::{IntentSystems, MoveMode, PlayerIntent};
use crate::state::AppState;

/// Round the middle, as a share of half the land: along the coast, back over the hills.
const ROUND: [Vec2; 6] = [Vec2::new(0.8, -0.1), Vec2::new(0.8, 0.7), Vec2::new(0.0, 0.8), Vec2::new(-0.8, 0.7), Vec2::new(-0.8, -0.1), Vec2::new(0.0, 0.0)];
/// Seconds to let everything come before the clock starts.
const WAIT: f32 = 8.0;

#[derive(Resource)]
struct Flight {
    speed: f32,
    high: f32,
    leg: usize,
    waited: f32,
    frames: Vec<f32>,
    behind: f32,
}

pub struct FlightPlugin;

/// `name` from the address of the page, or MINDTIDE_NAME.
fn asked(name: &str) -> Option<f32> {
    #[cfg(target_arch = "wasm32")]
    let text = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| web_sys::UrlSearchParams::new_with_str(&q).ok())
        .and_then(|q| q.get(name));
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::env::var(format!("MINDTIDE_{}", name.to_uppercase())).ok();
    text?.parse().ok()
}

impl Plugin for FlightPlugin {
    fn build(&self, app: &mut App) {
        let Some(speed) = asked("flight").filter(|s| (1.0..=500.0).contains(s)) else { return };
        app.insert_resource(Flight { speed, high: asked("high").unwrap_or(90.0).clamp(2.0, CEILING), leg: 0, waited: 0.0, frames: vec![], behind: 0.0 })
            .add_systems(PreUpdate, steer.after(IntentSystems).run_if(in_state(AppState::Playing)));
    }
}

fn steer(
    time: Res<Time<Real>>,
    area: Res<CurrentArea>,
    behind: Res<Behind>,
    mut flight: ResMut<Flight>,
    mut intent: ResMut<PlayerIntent>,
    mut player: Single<(&mut Motion, &mut MoveMode)>,
) {
    if flight.leg > ROUND.len() {
        return;
    }
    let (motion, mode) = &mut *player;
    **mode = MoveMode::Fly;
    let dt = time.delta_secs();
    if flight.waited < WAIT {
        if flight.waited == 0.0 {
            motion.pos.y = flight.high;
        }
        flight.waited += dt;
        intent.travel = Vec3::ZERO;
        return;
    }
    let half = area.layout.bounds.max_x;
    let to = ROUND[flight.leg % ROUND.len()] * half;
    let gap = to - motion.pos.xz();
    if gap.length() < flight.speed * 0.5 + 4.0 {
        flight.leg += 1;
        // The first leg only leads to where the round begins.
        if flight.leg == 1 {
            flight.frames.clear();
            flight.behind = 0.0;
        } else if flight.leg > ROUND.len() {
            report(&mut flight);
            intent.travel = Vec3::ZERO;
            return;
        }
    }
    flight.frames.push(dt * 1000.0);
    if behind.0 {
        flight.behind += dt;
    }
    let way = Vec3::new(gap.x, (flight.high - motion.pos.y).clamp(-20.0, 20.0), gap.y);
    intent.look_along(way);
    intent.travel = Vec3::Z;
    intent.sprint = false;
    // Flying is 10.5 metres a second: `FLY_SPEED`.
    intent.pace = flight.speed / 10.5;
}

fn report(flight: &mut Flight) {
    let mut frames = std::mem::take(&mut flight.frames);
    frames.sort_by(f32::total_cmp);
    let total: f32 = frames.iter().sum();
    let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
    let late = frames.iter().filter(|f| **f > 33.4).count();
    // An error only so that it is heard wherever the game runs.
    error!(
        "FLIGHT {} m/s at {} m: mean {:.1} ms, half under {:.1}, 99 in 100 under {:.1}, worst {:.1}; {late} of {} frames over 33 ms; land behind {:.0}% of {:.0} s",
        flight.speed, flight.high, total / frames.len() as f32, at(0.5), at(0.99), at(1.0), frames.len(), flight.behind * 100_000.0 / total, total / 1000.0,
    );
}
