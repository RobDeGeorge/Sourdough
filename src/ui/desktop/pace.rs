//! What was chosen on the page "graphics" goes out to the world from here, and here the game waits
//! if it is to draw no more than so many pictures a second.

use bevy::prelude::*;
use bevy::window::{PresentMode, PrimaryWindow};
use std::time::{Duration, Instant};

use super::finer::Screen;
use super::keep::Kept;
use super::unattended;
use crate::graphics::Graphics;
use crate::world::lights::ShadowReach;

/// Pictures a second, over the last half second.
#[derive(Resource, Default)]
pub struct Pace(pub f32);

pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pace>().insert_resource(crate::graphics::at_first()).add_systems(Update, count);
        // Where walks, pictures and speeds are taken, everything is as whoever asked for them says.
        if !unattended() {
            app.add_systems(Update, hand_on.run_if(resource_exists_and_changed::<Kept>)).add_systems(Last, wait);
        }
    }
}

fn hand_on(kept: Res<Kept>, mut graphics: ResMut<Graphics>, mut reach: ResMut<ShadowReach>, window: Option<Single<&mut Window, With<PrimaryWindow>>>) {
    let new = kept.graphics;
    graphics.set_if_neq(new);
    if std::env::var_os("MINDTIDE_SHADOWS").is_none() {
        reach.set_if_neq(ShadowReach(new.shadows));
    }
    let Some(mut window) = window else { return };
    // `AutoVsync` would tear when a picture is late.
    let mode = if new.sync { PresentMode::Fifo } else { PresentMode::AutoNoVsync };
    if window.present_mode != mode {
        window.present_mode = mode;
    }
}

fn count(time: Res<Time<Real>>, mut pace: ResMut<Pace>, mut seen: Local<(f32, u32)>) {
    *seen = (seen.0 + time.delta_secs(), seen.1 + 1);
    if seen.0 >= 0.5 {
        pace.0 = seen.1 as f32 / seen.0;
        *seen = (0.0, 0);
    }
}

/// When the next picture is due, and how long that is from `now`. One that came late does not make the
/// next ones hurry.
fn due(last: Instant, now: Instant, each: Duration) -> (Instant, Duration) {
    let next = last + each;
    if next + each < now { (now, Duration::ZERO) } else { (next, next.saturating_duration_since(now)) }
}

fn wait(graphics: Res<Graphics>, screen: Res<Screen>, mut last: Local<Option<Instant>>) {
    // The screen itself holds it back, if it may.
    let Some(most) = graphics.limit(screen.0).filter(|most| !graphics.sync || *most < screen.0 * 0.98) else {
        *last = None;
        return;
    };
    let now = Instant::now();
    let (next, left) = due(last.unwrap_or(now), now, Duration::from_secs_f32(1.0 / most.max(20.0)));
    // A thread is woken a little late, so the last bit is waited for awake.
    const LATE: Duration = Duration::from_micros(300);
    if left > LATE {
        std::thread::sleep(left - LATE);
    }
    while Instant::now() < next {
        std::hint::spin_loop();
    }
    *last = Some(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_for_what_is_left_and_never_catches_up() {
        let ms = Duration::from_millis;
        let start = Instant::now();
        assert_eq!(due(start, start + ms(4), ms(16)), (start + ms(16), ms(12)));
        assert_eq!(due(start, start + ms(20), ms(16)), (start + ms(16), ms(0)), "a little late: the next one is on time again");
        assert_eq!(due(start, start + ms(500), ms(16)), (start + ms(500), ms(0)), "very late: from now on");
    }
}
