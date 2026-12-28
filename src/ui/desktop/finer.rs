//! A machine with room to spare draws the world finer than its window and averages it down.
//! Needles, blades and ripples smaller than a point of the screen flicker while one flies:
//! now this one falls on the point, now its neighbour. With four looks for every point they
//! share it, and the picture stays quiet. The interface is drawn afterwards, as sharp as ever.
//!
//! The game waits for the screen, so only a screen of 144 pictures a second or more shows that
//! there is room: `AIM` says how much of it is left to be smooth. "Finer Picture" in the settings turns it off.
//!
//! `MINDTIDE_FINER=2` (or 1.5, or 1) says how much finer and stays there, for pictures.
//! `MINDTIDE_FINER=auto` lets a test build choose as a player's does, on a screen nobody sees, and tells every five seconds how fast it is.
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PrimaryWindow;

use super::keep::Kept;
use crate::state::AppState;
use crate::world::offscreen::Picture;

/// So many times as many points each way.
const SIZES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
/// What a picture may take, in seconds: 120 a second. All that a machine has left over goes into finer ones.
const AIM: f32 = 1.0 / 120.0;
/// Quicker than this, and the next size is tried; slower than that, and it was too much. Between the two
/// it stays, and the first lets a screen of 144 pictures a second try as well.
const ROOM: f32 = AIM * 0.87;
const TOO_MUCH: f32 = AIM * 1.1;
/// So slow that it does not wait for a quiet moment.
const AT_ONCE: f32 = 1.0 / 70.0;
/// What is looked at before each decision, in seconds. The first pictures after a change do not count.
const LOOK: f32 = 3.0;
const SETTLE: f32 = 1.5;
/// The size changes only when the eye has been still for so long, or one would see it.
const STILL: f32 = 0.4;
/// A size that was too much is not tried again for so long: by then one may be somewhere else.
const AGAIN: f32 = 300.0;
/// More points than this are not asked of any card.
const MOST: f32 = 15.0e6;

/// What was tried, and what came of it.
#[derive(Resource, Debug, PartialEq, Default)]
struct Finer {
    /// Which of `SIZES`; the first draws just what the window shows.
    step: usize,
    /// Asked for from outside: nothing is tried.
    settled: bool,
    waited: f32,
    pictures: u32,
    /// Seconds a picture took in the slowest look since the size last changed or was thought about.
    slowest: f32,
    /// How long the eye has been still.
    still: f32,
    /// What was too much, and for how many seconds that still counts.
    not: Option<(usize, f32)>,
    /// On a screen nobody sees, where no window ever has the keyboard.
    unseen: bool,
}

impl Finer {
    fn asked(by: &str) -> Self {
        let step = by.parse().ok().and_then(|f: f32| SIZES.iter().position(|s| *s == f)).unwrap_or(0);
        Self { step, settled: true, ..default() }
    }

    /// Another picture took `dt` seconds. Says what a picture takes whenever it changes the size for it.
    fn went(&mut self, dt: f32, moving: bool) -> Option<f32> {
        // Somebody moved the window, or the game stood still: that says nothing.
        if self.settled || dt > 0.25 {
            return None;
        }
        self.still = if moving { 0.0 } else { self.still + dt };
        self.not = self.not.map(|(step, left)| (step, left - dt)).filter(|(_, left)| *left > 0.0);
        self.waited += dt;
        if self.waited >= SETTLE {
            self.pictures += 1;
        }
        if self.waited >= SETTLE + LOOK {
            self.slowest = self.slowest.max(LOOK / self.pictures as f32);
            // The next look begins at once: only a change needs time to settle.
            (self.waited, self.pictures) = (SETTLE, 0);
        }
        let each = self.slowest;
        if each == 0.0 || self.still < STILL && !(each > AT_ONCE && self.step > 0) {
            return None;
        }
        self.slowest = 0.0;
        let step = if each > TOO_MUCH && self.step > 0 {
            self.not = Some((self.step, AGAIN));
            self.step - 1
        } else if each < ROOM && self.step + 1 < SIZES.len() && self.not.is_none_or(|(step, _)| self.step + 1 < step) {
            self.step + 1
        } else {
            return None;
        };
        self.step = step;
        (self.waited, self.pictures) = (0.0, 0);
        Some(each)
    }

    fn times(&self, window: Vec2) -> f32 {
        SIZES[..=self.step].iter().rev().copied().find(|s| (window * s).element_product() <= MOST && (window * s).max_element() <= 8192.0).unwrap_or(1.0)
    }
}

/// Draws the large picture into the window, and the interface over it.
#[derive(Component)]
struct Front;

pub struct FinerPlugin;

impl Plugin for FinerPlugin {
    fn build(&self, app: &mut App) {
        // Where speed is measured every picture is drawn as it always was.
        let offscreen = crate::world::offscreen::asked();
        let measured = std::env::var("MINDTIDE_SURVEY").is_ok() || crate::world::rounds::asked();
        let finer = match std::env::var("MINDTIDE_FINER") {
            Ok(by) if by == "auto" && !measured => Finer { unseen: true, ..default() },
            Ok(by) if !measured => Finer { unseen: offscreen, ..Finer::asked(&by) },
            _ if measured || offscreen || cfg!(feature = "autotest") => Finer::asked("1"),
            _ => Finer::default(),
        };
        if !finer.settled || finer.unseen {
            app.add_systems(Update, (switched, notice.run_if(in_state(AppState::Playing))).chain().before(fit));
        }
        app.insert_resource(finer).add_systems(Update, (fit, fit_offscreen.run_if(resource_exists::<Picture>)));
    }
}

/// Turned off or on in the settings: from the beginning again.
fn switched(kept: Res<Kept>, mut finer: ResMut<Finer>, mut was: Local<Option<bool>>) {
    if was.replace(kept.finer).unwrap_or(true) != kept.finer {
        *finer = if kept.finer { Finer::default() } else { Finer::asked("1") };
    }
}

fn notice(
    time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    eye: Option<Single<&GlobalTransform, With<Camera3d>>>,
    mut finer: ResMut<Finer>,
    mut last: Local<Option<(Vec3, Quat)>>,
    mut told: Local<(f32, u32, f32)>,
) {
    // Behind other windows a game may be drawn seldom.
    let Some(eye) = eye.filter(|_| finer.unseen || windows.iter().any(|w| w.focused)) else { return };
    let (dt, now) = (time.delta_secs(), (eye.translation(), eye.rotation()));
    if finer.unseen {
        *told = (told.0 + dt, told.1 + 1, told.2.max(dt));
        if told.0 >= 5.0 {
            println!("finer at {:.0} s: {:.0} pictures a second, the longest {:.1} ms, {} times", time.elapsed_secs(), told.1 as f32 / told.0, told.2 * 1000.0, SIZES[finer.step]);
            *told = default();
        }
    }
    // Breathing and the swell move the eye a little too.
    let moving = last.replace(now).is_none_or(|was| was.0.distance(now.0) > 0.25 * dt || was.1.angle_between(now.1) > 0.06 * dt + 0.0005);
    let was = finer.step;
    if let Some(each) = finer.bypass_change_detection().went(dt, moving) {
        if finer.unseen {
            println!("finer at {:.0} s: CHANGES, {:.0} a second at {} times, now {}", time.elapsed_secs(), 1.0 / each, SIZES[was], SIZES[finer.step]);
        }
        info!("finer: {:.0} pictures a second at {} times the window, now {} times", 1.0 / each, SIZES[was], SIZES[finer.step]);
    }
}

/// Without a window: just the large picture, to measure what it costs. Averaging it down is not in that.
fn fit_offscreen(finer: Res<Finer>, world: Option<Single<Entity, With<Camera3d>>>, mut now: Local<Option<(Entity, UVec2)>>, mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    let Some(world) = world else { return };
    let size = crate::world::offscreen::size().as_vec2();
    let size = (size * finer.times(size)).round().as_uvec2();
    if now.replace((*world, size)).is_none_or(|was| was != (*world, size)) {
        let picture = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None));
        commands.entity(*world).insert(RenderTarget::Image(picture.clone().into()));
        commands.insert_resource(Picture(picture));
    }
}

fn fit(
    finer: Res<Finer>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    world: Option<Single<Entity, With<Camera3d>>>,
    front: Query<Entity, With<Front>>,
    mut now: Local<Option<(Entity, UVec2)>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let (Some(window), Some(world)) = (window, world) else { return };
    let size = window.physical_size();
    let times = finer.times(size.as_vec2());
    if times <= 1.0 || size.min_element() == 0 {
        if now.take().is_some_and(|(camera, _)| camera == *world) {
            commands.entity(*world).insert((RenderTarget::default(), bevy::ui::IsDefaultUiCamera));
        }
        for old in &front {
            commands.entity(old).despawn();
        }
        return;
    }
    let size = (size.as_vec2() * times).round().as_uvec2();
    if *now == Some((*world, size)) {
        return;
    }
    *now = Some((*world, size));
    let picture = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None));
    commands.entity(*world).insert(RenderTarget::Image(picture.clone().into())).remove::<bevy::ui::IsDefaultUiCamera>();
    for old in &front {
        commands.entity(old).despawn();
    }
    // As many samples as the loader's camera (`stopgap` in `hud.rs`): on one window they share a
    // depth picture, and with any other number the graphics card refuses and the game ends.
    let camera = commands.spawn((Front, Camera2d, Camera { order: 5, ..default() }, bevy::ui::IsDefaultUiCamera)).id();
    commands.spawn((
        Front,
        UiTargetCamera(camera),
        ImageNode::new(picture),
        GlobalZIndex(i32::MIN),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a machine that takes so long for the plain picture, half of it by the number of points.
    fn play(finer: &mut Finer, screen: f32, plain: f32, seconds: f32, moving: bool) -> usize {
        let (mut gone, mut changes) = (0.0, 0);
        while gone < seconds {
            let dt = (plain * (0.5 + 0.5 * SIZES[finer.step].powi(2))).max(1.0 / screen);
            changes += usize::from(finer.went(dt, moving).is_some());
            gone += dt;
        }
        changes
    }

    #[test]
    fn it_takes_what_is_left_above_120_and_then_stays() {
        for (screen, plain, size) in [(240.0, 0.002, 2.0), (240.0, 0.0042, 1.75), (144.0, 0.003, 2.0), (60.0, 0.002, 1.0), (240.0, 0.0103, 1.0)] {
            let mut f = Finer::default();
            play(&mut f, screen, plain, 60.0, false);
            assert_eq!(SIZES[f.step], size, "{screen} {plain}");
            assert_eq!(play(&mut f, screen, plain, 200.0, false), 0, "{screen} {plain}: it holds still");
        }
    }

    #[test]
    fn nothing_changes_in_flight_unless_it_must() {
        let mut f = Finer::default();
        assert_eq!(play(&mut f, 240.0, 0.002, 60.0, true), 0);
        play(&mut f, 240.0, 0.002, 60.0, false);
        assert_eq!(SIZES[f.step], 2.0);
        // Dearer country: it waits for a quiet moment.
        assert_eq!(play(&mut f, 240.0, 0.0045, 30.0, true), 0);
        assert_eq!(play(&mut f, 240.0, 0.0045, 0.5, false), 1);
        // Much too dear: at once.
        assert!(play(&mut f, 240.0, 0.009, 6.0, true) > 0);
    }

    #[test]
    fn the_setting_turns_it_off_and_on() {
        let mut app = App::new();
        app.insert_resource(Kept { finer: false, ..default() }).insert_resource(Finer { step: 4, ..default() }).add_systems(Update, switched);
        app.update();
        assert_eq!(*app.world().resource::<Finer>(), Finer::asked("1"));
        app.world_mut().resource_mut::<Kept>().finer = true;
        app.update();
        assert_eq!(*app.world().resource::<Finer>(), Finer::default());
    }

    #[test]
    fn a_hitch_says_nothing_and_a_huge_window_gets_less() {
        let mut f = Finer::default();
        for _ in 0..100 {
            f.went(0.5, false);
        }
        assert_eq!(f, Finer::default());
        let f = Finer::asked("2");
        assert_eq!(f.times(Vec2::new(2560.0, 1440.0)), 2.0);
        assert_eq!(f.times(Vec2::new(3840.0, 2160.0)), 1.25);
        assert_eq!(f.times(Vec2::new(5120.0, 2880.0)), 1.0);
        assert_eq!(Finer::asked("7").times(Vec2::new(800.0, 600.0)), 1.0);
    }
}
