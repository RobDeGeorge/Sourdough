//! Animals and boats that nobody can see live on a few times a second instead of at every picture. Whoever dozes wakes at
//! once when they may come into sight, when the middle of the numbers has moved, and lives through the time they slept.

use bevy::camera::primitives::{Frustum, Sphere};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::origin::Shifted;
use crate::player::PlayerCamera;

/// Further off than this one doesn't see that a boat moves in eighths of a second, with an eye that sees so wide.
const ROCKS: f32 = 90.0;
const USUAL: f32 = 60.0 * std::f32::consts::PI / 180.0;
/// Whoever is so near a boat may step into her.
const BY_THE_BOAT: f32 = 15.0;
/// A boat that nobody sees rocking moves at every so-manieth step of the physics.
const EACH: u32 = 8;

/// Closer than this nobody dozes, wherever one looks: one hears them, treads on them, sees their shadow.
const BESIDE: f32 = 6.0;
/// How much wider than the view counts as in sight, for each metre away: the view is that of the picture before.
const WIDER: f32 = 0.25;
/// The longest step an animal may live at once, and the most it lives through on waking.
const PIECE: f32 = 0.05;
const MOST: f32 = 0.25;

/// What anybody sees just now: with their own eyes, through a portal or in a mirror.
#[derive(SystemParam)]
pub(super) struct Eyes<'w, 's> {
    own: Query<'w, 's, (&'static Transform, &'static Projection), With<PlayerCamera>>,
    views: Query<'w, 's, (&'static Frustum, &'static Camera), With<Camera3d>>,
}

impl Eyes<'_, '_> {
    /// Whether something so wide round `at`, that is drawn as far as `seen`, may be in sight or is right beside one.
    pub fn may_see(&self, at: Vec3, wide: f32, seen: f32) -> bool {
        // With no eye there is nothing to go by.
        let Ok((eye, _)) = self.own.single() else { return true };
        let far = eye.translation.distance(at);
        far < wide + BESIDE || far < wide + seen && self.views.iter().any(|(view, camera)| camera.is_active && in_view(view, at, wide + far * WIDER))
    }

    pub fn far(&self, at: Vec3) -> f32 {
        self.own.single().map_or(0.0, |(eye, _)| eye.translation.distance(at))
    }

    /// Whether a boat there is worth moving at every step: somebody near may be in her or about to be, or sees her rock.
    pub fn sees_rocking(&self, at: Vec3, wide: f32) -> bool {
        // Through a glass that brings things nearer one sees it from further off.
        let nearer = match self.own.single() {
            Ok((_, Projection::Perspective(lens))) => ((USUAL * 0.5).tan() / (lens.fov * 0.5).tan().max(1e-3)).max(1.0),
            _ => 1.0,
        };
        self.far(at) < wide + BY_THE_BOAT || self.may_see(at, wide, ROCKS * nearer)
    }
}

fn in_view(view: &Frustum, at: Vec3, wide: f32) -> bool {
    view.intersects_sphere(&Sphere { center: at.into(), radius: wide }, false)
}

/// Says when it is time again. For a condition; each has its own.
#[derive(SystemParam)]
pub(super) struct Doze<'w, 's> {
    time: Res<'w, Time<Real>>,
    shifted: MessageReader<'w, 's, Shifted>,
    slept: Local<'s, f32>,
}

impl Doze<'_, '_> {
    /// `every`: seconds from one time to the next while they doze. Not the same for all, or they would all wake in one picture.
    pub fn over(&mut self, awake: bool, every: f32) -> bool {
        // Read in any case: whoever keeps places of their own must hear of each move.
        let moved = self.shifted.read().count() > 0;
        *self.slept += self.time.delta_secs();
        let over = awake || moved || *self.slept >= every;
        if over {
            *self.slept = 0.0;
        }
        over
    }
}

/// How long the step of a boat is now, `n` being her number: none if it isn't her turn. All together still make up the whole time.
pub(super) fn rocks(seen: bool, step: u32, n: usize, dt: f32) -> Option<f32> {
    if seen { Some(dt) } else { (step.wrapping_add(n as u32) % EACH == 0).then_some(dt * EACH as f32) }
}

/// How long ago a system ran last, for one that dozes. In a `Local`.
#[derive(Default)]
pub(super) struct Since(Option<f64>);

impl Since {
    pub fn last(&mut self, time: &Time) -> f32 {
        let now = time.elapsed_secs_f64();
        let since = self.0.replace(now).map_or(0.0, |before| (now - before) as f32);
        since.max(time.delta_secs())
    }
}

/// So many steps, and how long each is, to live through `since`. At every picture that is one step, as ever.
pub(super) fn steps(since: f32) -> (usize, f32) {
    if since <= PIECE {
        return (usize::from(since > 0.0), since);
    }
    let since = since.min(MOST);
    let many = (since / PIECE - 0.001).ceil();
    (many as usize, since / many)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct Saw {
        ran: usize,
        moved: Vec3,
        lived: f32,
    }

    #[derive(Resource)]
    struct Lives(Vec3);

    fn awake(eyes: Eyes, lives: Res<Lives>, mut doze: Doze) -> bool {
        let near = eyes.may_see(lives.0, 1.0, 40.0);
        doze.over(near, 0.1)
    }

    fn live(mut saw: ResMut<Saw>, time: Res<Time>, mut since: Local<Since>, mut shifts: MessageReader<Shifted>) {
        saw.ran += 1;
        saw.moved += shifts.read().map(|s| s.0).sum::<Vec3>();
        let (many, dt) = steps(since.last(&time));
        saw.lived += many as f32 * dt;
    }

    /// An eye at the middle that looks along -Z, a hundred pictures a second.
    fn world(lives: Vec3) -> App {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<Time<Real>>().init_resource::<Saw>().insert_resource(Lives(lives)).add_message::<Shifted>();
        let lens = PerspectiveProjection::default();
        let view = lens.compute_frustum(&GlobalTransform::IDENTITY);
        app.world_mut().spawn((PlayerCamera::default(), Camera3d::default(), Camera::default(), Transform::default(), view));
        app.add_systems(Update, live.run_if(awake));
        app
    }

    fn pictures(app: &mut App, many: usize) {
        for _ in 0..many {
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(10));
            let begun = app.world().resource::<Time<Real>>().elapsed();
            // The real clock is told by hand too.
            *app.world_mut().resource_mut::<Time<Real>>() = {
                let mut real = Time::<Real>::default();
                real.advance_by(begun);
                real.advance_by(Duration::from_millis(10));
                real
            };
            app.update();
        }
    }

    #[test]
    fn in_sight_they_live_at_every_picture_and_behind_ones_back_now_and_then() {
        for (lives, least, most) in [(Vec3::NEG_Z * 20.0, 100, 100), (Vec3::Z * 20.0, 8, 11), (Vec3::Z * 5.0, 100, 100), (Vec3::NEG_Z * 200.0, 8, 11)] {
            let mut app = world(lives);
            pictures(&mut app, 100);
            let saw = app.world().resource::<Saw>();
            assert!((least..=most).contains(&saw.ran), "{lives}: {} times", saw.ran);
            // No time is lost, but for the last nap.
            assert!((0.85..1.001).contains(&saw.lived), "{lives}: lived {}", saw.lived);
        }
    }

    #[test]
    fn they_wake_in_the_picture_in_which_they_may_be_seen() {
        let mut app = world(Vec3::Z * 20.0);
        pictures(&mut app, 23);
        let before = app.world().resource::<Saw>().ran;
        app.world_mut().resource_mut::<Lives>().0 = Vec3::NEG_Z * 20.0;
        pictures(&mut app, 1);
        assert_eq!(app.world().resource::<Saw>().ran, before + 1);
    }

    #[test]
    fn asleep_they_hear_of_every_move_of_the_middle_once() {
        let mut app = world(Vec3::Z * 20.0);
        for _ in 0..40 {
            app.world_mut().write_message(Shifted(Vec3::X * 512.0));
            pictures(&mut app, 7);
        }
        assert_eq!(app.world().resource::<Saw>().moved, Vec3::X * 512.0 * 40.0);
    }

    #[test]
    fn a_boat_nobody_sees_moves_seldom_but_as_long() {
        for n in 0..3 {
            let lived: Vec<f32> = (0..800).filter_map(|step| rocks(false, step, n, 0.015)).collect();
            assert!(lived.len() == 100 && (lived.iter().sum::<f32>() - 12.0).abs() < 1e-3);
        }
        assert_eq!(rocks(true, 3, 0, 0.015), Some(0.015));
    }

    #[test]
    fn a_picture_is_one_step_and_a_nap_is_lived_through_in_short_ones() {
        assert_eq!(steps(0.0), (0, 0.0));
        assert_eq!(steps(0.01), (1, 0.01));
        assert_eq!(steps(0.05), (1, 0.05));
        let (many, dt) = steps(0.1);
        assert!(many == 2 && (dt - 0.05).abs() < 1e-6);
        let (many, dt) = steps(9.0);
        assert!(many == 5 && dt <= PIECE + 1e-6, "whoever was away for long doesn't live through all of it");
    }
}
