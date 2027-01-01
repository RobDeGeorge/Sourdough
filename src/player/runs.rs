//! A tap on Shift, and one runs on without holding it: the hands are free for what comes next. Note 157, switch `run_stays`.

use bevy::prelude::*;

use super::input::PlayerIntent;
use super::motion::Motion;
use super::movement::Movement;
use super::moves::Moves;
use super::swim::Swim;
use super::{MoveMode, Player};
use crate::health::Down;
use crate::state::PanelOpen;
use crate::switches::Switches;

/// Held no longer than this it was a tap, in seconds.
const TAP: f32 = 0.3;
/// So long the keys may all be up before the run is over: to turn round one lets go of one before the other is down.
const GRACE: f32 = 0.2;
/// So long a tap counts before one sets off.
const WAITS: f32 = 2.0;

/// What Shift did since the picture before.
#[derive(Clone, Copy, Default)]
struct Shift {
    went_down: bool,
    held: bool,
    went_up: bool,
}

/// What the body is at.
#[derive(Clone, Copy, PartialEq)]
enum Body {
    /// Flying, swimming, on a seat, at a helm: there Shift is only held.
    Elsewhere,
    /// Low by one's own wish.
    Crouched,
    /// In the air, in a slide, on a wall, over an edge: whatever the keys do, one comes out of it running.
    Busy,
    OnFoot,
}

#[derive(Default)]
pub(super) struct Runs {
    on: bool,
    /// For how long Shift has been down.
    down: Option<f32>,
    /// For how long no key to walk has been.
    still: f32,
    /// Whether one has set off since the tap.
    goes: bool,
}

impl Runs {
    fn step(&mut self, dt: f32, shift: Shift, walks: bool, body: Body) -> bool {
        if body == Body::Elsewhere {
            *self = Self::default();
            return false;
        }
        if shift.went_down {
            self.down = Some(0.0);
        } else if let Some(down) = &mut self.down {
            *down += dt;
        }
        if shift.went_up && let Some(down) = self.down {
            // The second tap ends it, and so does holding it for a while and letting go.
            (self.on, self.still, self.goes) = (down <= TAP && !self.on, 0.0, false);
        }
        if !shift.held {
            self.down = None;
        }
        match body {
            Body::Crouched => self.on = false,
            _ if walks => (self.still, self.goes) = (0.0, true),
            Body::OnFoot => self.still += dt,
            _ => {}
        }
        if self.still > if self.goes { GRACE } else { WAITS } {
            self.on = false;
        }
        self.on
    }
}

/// After the keys were read, before anything moves.
#[allow(clippy::type_complexity)]
pub(super) fn keeps_running(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    panel: Res<PanelOpen>,
    switches: Res<Switches>,
    movement: Res<Movement>,
    player: Option<Single<(Entity, &MoveMode, &Swim, &Moves, &Motion), With<Player>>>,
    mut downs: MessageReader<Down>,
    mut intent: ResMut<PlayerIntent>,
    mut runs: Local<Runs>,
) {
    use KeyCode::*;
    let fell = downs.read().map(|d| d.0).collect::<Vec<_>>();
    let body = match player.map(Single::into_inner) {
        Some((me, mode, swim, moves, motion)) if *mode == MoveMode::Walk && *swim == Swim::No && !fell.contains(&me) => {
            if motion.ground.is_none() || moves.busy() {
                Body::Busy
            } else if motion.low && !moves.bent() {
                Body::Crouched
            } else {
                Body::OnFoot
            }
        }
        _ => Body::Elsewhere,
    };
    let body = if panel.0 || movement.holds || !switches.on("run_stays") { Body::Elsewhere } else { body };
    let both = [ShiftLeft, ShiftRight];
    let shift = Shift { went_down: keys.any_just_pressed(both), held: keys.any_pressed(both), went_up: keys.any_just_released(both) };
    let on = runs.step(time.delta_secs(), shift, keys.any_pressed([KeyW, KeyA, KeyS, KeyD]), body);
    if intent.runs != on {
        intent.runs = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const DT: f32 = 1.0 / 60.0;

    /// Shift goes down, stays so long and comes up again; then so many seconds more.
    fn press(r: &mut Runs, secs: f32, walks: bool, body: Body) -> bool {
        r.step(DT, Shift { went_down: true, held: true, went_up: false }, walks, body);
        pass(r, secs, true, walks, body);
        r.step(DT, Shift { went_up: true, ..default() }, walks, body)
    }

    fn pass(r: &mut Runs, secs: f32, held: bool, walks: bool, body: Body) -> bool {
        (0..(secs / DT).round() as usize).for_each(|_| _ = r.step(DT, Shift { held, ..default() }, walks, body));
        r.on
    }

    #[test]
    fn a_tap_runs_on_and_the_second_ends_it() {
        let mut r = Runs::default();
        assert!(press(&mut r, 0.1, true, Body::OnFoot) && pass(&mut r, 60.0, false, true, Body::OnFoot));
        assert!(!press(&mut r, 0.1, true, Body::OnFoot) && !pass(&mut r, 1.0, false, true, Body::OnFoot));
        // Down and up again within one picture.
        assert!(r.step(DT, Shift { went_down: true, held: false, went_up: true }, true, Body::OnFoot));
    }

    #[test]
    fn holding_it_is_as_ever() {
        let mut r = Runs::default();
        assert!(!press(&mut r, 1.0, true, Body::OnFoot));
        // And whoever runs on and then holds it stops with letting go.
        press(&mut r, 0.1, true, Body::OnFoot);
        assert!(!press(&mut r, 1.0, true, Body::OnFoot));
    }

    #[test]
    fn letting_go_of_the_keys_ends_it_but_not_turning_round() {
        let mut r = Runs::default();
        press(&mut r, 0.1, true, Body::OnFoot);
        assert!(pass(&mut r, 0.15, false, false, Body::OnFoot) && pass(&mut r, 1.0, false, true, Body::OnFoot));
        assert!(pass(&mut r, 0.15, false, false, Body::OnFoot));
        assert!(!pass(&mut r, 0.1, false, false, Body::OnFoot) && !pass(&mut r, 1.0, false, true, Body::OnFoot));
    }

    #[test]
    fn a_tap_before_one_sets_off_counts_for_a_moment() {
        let mut r = Runs::default();
        press(&mut r, 0.1, false, Body::OnFoot);
        assert!(pass(&mut r, 1.5, false, false, Body::OnFoot) && pass(&mut r, 1.0, false, true, Body::OnFoot));
        assert!(!pass(&mut r, 0.3, false, false, Body::OnFoot));
        press(&mut r, 0.1, false, Body::OnFoot);
        assert!(!pass(&mut r, 2.5, false, false, Body::OnFoot));
    }

    #[test]
    fn out_of_a_slide_one_comes_running_and_crouching_ends_it() {
        let mut r = Runs::default();
        press(&mut r, 0.1, true, Body::OnFoot);
        assert!(pass(&mut r, 3.0, false, false, Body::Busy) && pass(&mut r, 1.0, false, true, Body::OnFoot));
        assert!(!pass(&mut r, DT, false, true, Body::Crouched) && !pass(&mut r, 1.0, false, true, Body::OnFoot));
        press(&mut r, 0.1, true, Body::OnFoot);
        assert!(!pass(&mut r, DT, false, true, Body::Elsewhere) && !pass(&mut r, 1.0, false, true, Body::OnFoot));
    }

    /// The whole of it with real keys, a body, a menu and a fall.
    #[test]
    fn keys_body_menu_and_fall() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<PanelOpen>()
            .init_resource::<PlayerIntent>()
            .init_resource::<Movement>()
            .insert_resource(Switches::with(&["run_stays"]))
            .add_message::<Down>()
            .add_systems(Update, keeps_running);
        let mut motion = Motion::standing_at(Vec3::ZERO);
        motion.ground = Some(Vec3::Y);
        let me = app.world_mut().spawn((Player::default(), MoveMode::Walk, Swim::No, Moves::default(), motion)).id();
        fn go(app: &mut App, pictures: usize) -> bool {
            for _ in 0..pictures {
                app.world_mut().resource_mut::<Time<Real>>().advance_by(Duration::from_millis(16));
                app.update();
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
            }
            app.world().resource::<PlayerIntent>().hurries()
        }
        fn tap(app: &mut App) -> bool {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ShiftLeft);
            go(app, 5);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::ShiftLeft);
            go(app, 1)
        }
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        assert!(!go(&mut app, 5) && tap(&mut app) && go(&mut app, 200));
        // Through a move, with the key let go, and out of it.
        app.world_mut().entity_mut(me).insert(Moves::on_a_cable());
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyW);
        assert!(go(&mut app, 100));
        app.world_mut().entity_mut(me).insert(Moves::default());
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        assert!(go(&mut app, 100));
        // A menu, and it does not come back with the menu gone.
        app.world_mut().resource_mut::<PanelOpen>().0 = true;
        assert!(!go(&mut app, 1));
        app.world_mut().resource_mut::<PanelOpen>().0 = false;
        assert!(!go(&mut app, 5) && tap(&mut app));
        app.world_mut().write_message(Down(me));
        assert!(!go(&mut app, 1) && !go(&mut app, 5));
        // Flying, and turned off on the page.
        assert!(tap(&mut app));
        app.world_mut().entity_mut(me).insert(MoveMode::Fly);
        assert!(!go(&mut app, 1) && !tap(&mut app));
        app.world_mut().entity_mut(me).insert(MoveMode::Walk);
        app.world_mut().resource_mut::<Movement>().holds = true;
        assert!(!tap(&mut app));
    }
}
