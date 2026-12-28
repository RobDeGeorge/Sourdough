//! A machine with room to spare draws the world finer than its window and averages it down.
//! Needles, blades and ripples smaller than a point of the screen flicker while one flies:
//! now this one falls on the point, now its neighbour. With four looks for every point they
//! share it, and the picture stays quiet. The interface is drawn afterwards, as sharp as ever.
//!
//! The game waits for the screen, so only a screen of 144 pictures a second or more shows that
//! there is room. "Finer Picture" in the settings turns it off.
//!
//! `MINDTIDE_FINER=2` (or 1.5, or 1) says how much finer and stays there, for pictures.
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PrimaryWindow;

use super::keep::Kept;
use crate::state::AppState;

/// So many times as many points each way, the best first.
const STEPS: [f32; 3] = [2.0, 1.5, 1.0];
/// Who draws faster than this has room to spare, in seconds a picture.
const ROOM: f32 = 1.0 / 140.0;
/// Slower than this, and it was too much; and so it is when more than a third of the pictures a second
/// are gone: who flies at 240 would feel 100 more than the flicker.
const TOO_MUCH: f32 = 1.0 / 100.0;
const DEARER: f32 = 1.5;
/// What is looked at before each decision, in seconds. The first pictures after a change do not count.
const LOOK: f32 = 4.0;
const SETTLE: f32 = 2.0;
/// More points than this are not asked of any card.
const MOST: f32 = 15.0e6;

/// What was tried, and what came of it.
#[derive(Resource, Debug, PartialEq)]
struct Finer {
    /// Which of `STEPS`; the last draws just what the window shows.
    step: usize,
    /// Nothing is tried any more: asked for from outside, or found out.
    settled: bool,
    waited: f32,
    pictures: u32,
    /// Seconds a picture took before it was drawn finer: as fast as the screen, or the card.
    plain: f32,
}

impl Default for Finer {
    fn default() -> Self {
        Self { step: STEPS.len() - 1, settled: false, waited: 0.0, pictures: 0, plain: 0.0 }
    }
}

impl Finer {
    fn asked(by: &str) -> Self {
        let step = by.parse().ok().and_then(|f: f32| STEPS.iter().position(|s| *s == f)).unwrap_or(STEPS.len() - 1);
        Self { step, settled: true, ..default() }
    }

    /// Another picture took `dt` seconds. Gives back what a picture takes, whenever it has looked long enough.
    fn went(&mut self, dt: f32) -> Option<f32> {
        // Somebody moved the window, or the game stood still: that says nothing.
        if self.settled || dt > 0.25 {
            return None;
        }
        self.waited += dt;
        if self.waited < SETTLE {
            return None;
        }
        self.pictures += 1;
        if self.waited < SETTLE + LOOK {
            return None;
        }
        let each = LOOK / self.pictures as f32;
        let plain = self.step == STEPS.len() - 1;
        match plain {
            true if each < ROOM => (self.step, self.plain) = (0, each),
            false if each > TOO_MUCH.min(self.plain * DEARER) => {
                self.step += 1;
                // Tried and too slow: it is not tried again, or the picture would change back and forth.
                self.settled = self.step == STEPS.len() - 1;
            }
            _ => {}
        }
        (self.waited, self.pictures) = (0.0, 0);
        Some(each)
    }

    fn times(&self, window: Vec2) -> f32 {
        STEPS[self.step..].iter().copied().find(|s| (window * s).element_product() <= MOST && (window * s).max_element() <= 8192.0).unwrap_or(1.0)
    }
}

/// Draws the large picture into the window, and the interface over it.
#[derive(Component)]
struct Front;

pub struct FinerPlugin;

impl Plugin for FinerPlugin {
    fn build(&self, app: &mut App) {
        // Where speed is measured every picture is drawn as it always was.
        let measured = ["MINDTIDE_OFFSCREEN", "MINDTIDE_SURVEY"].iter().any(|v| std::env::var(v).is_ok()) || crate::world::rounds::asked();
        let finer = match std::env::var("MINDTIDE_FINER") {
            Ok(by) if !measured => Finer::asked(&by),
            _ if measured || cfg!(feature = "autotest") => Finer::asked("1"),
            _ => Finer::default(),
        };
        if !finer.settled {
            app.add_systems(Update, (switched, notice.run_if(in_state(AppState::Playing))).chain().before(fit));
        }
        app.insert_resource(finer).add_systems(Update, fit);
    }
}

/// Turned off or on in the settings: from the beginning again.
fn switched(kept: Res<Kept>, mut finer: ResMut<Finer>, mut was: Local<Option<bool>>) {
    if was.replace(kept.finer).unwrap_or(true) != kept.finer {
        *finer = if kept.finer { Finer::default() } else { Finer::asked("1") };
    }
}

fn notice(time: Res<Time<Real>>, window: Option<Single<&Window, With<PrimaryWindow>>>, mut finer: ResMut<Finer>) {
    // Behind other windows a game may be drawn seldom.
    if window.is_none_or(|w| !w.focused) {
        return;
    }
    let was = finer.step;
    let looked = finer.bypass_change_detection().went(time.delta_secs());
    if let Some(each) = looked && finer.step != was {
        info!("finer: {:.0} pictures a second at {} times the window, now {} times", 1.0 / each, STEPS[was], STEPS[finer.step]);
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

    fn play(finer: &mut Finer, each: f32, seconds: f32) {
        for _ in 0..(seconds / each) as u32 {
            finer.went(each);
        }
    }

    #[test]
    fn who_has_room_draws_finer_and_kora_never() {
        let mut f = Finer::default();
        play(&mut f, 1.0 / 60.0, 60.0);
        assert_eq!(STEPS[f.step], 1.0);
        play(&mut f, 1.0 / 240.0, 7.0);
        assert_eq!(STEPS[f.step], 2.0);
        play(&mut f, 1.0 / 170.0, 60.0);
        assert_eq!(STEPS[f.step], 2.0, "still quick: it stays");
        play(&mut f, 1.0 / 120.0, 7.0);
        assert_eq!(STEPS[f.step], 1.5, "too slow: one step back");
    }

    #[test]
    fn a_slower_screen_keeps_what_it_can_show() {
        let mut f = Finer::default();
        play(&mut f, 1.0 / 144.0, 7.0);
        play(&mut f, 1.0 / 105.0, 60.0);
        assert_eq!(STEPS[f.step], 2.0);
        play(&mut f, 1.0 / 95.0, 7.0);
        assert_eq!(STEPS[f.step], 1.5);
    }

    #[test]
    fn too_slow_goes_back_and_does_not_try_again() {
        let mut f = Finer::default();
        play(&mut f, 1.0 / 200.0, 7.0);
        play(&mut f, 1.0 / 50.0, 7.0);
        assert_eq!(STEPS[f.step], 1.5);
        play(&mut f, 1.0 / 60.0, 7.0);
        assert_eq!(STEPS[f.step], 1.0);
        play(&mut f, 1.0 / 240.0, 60.0);
        assert_eq!(STEPS[f.step], 1.0);
    }

    #[test]
    fn the_setting_turns_it_off_and_on() {
        let mut app = App::new();
        app.insert_resource(Kept { finer: false, ..default() }).insert_resource(Finer { step: 0, ..default() }).add_systems(Update, switched);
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
            f.went(0.5);
        }
        assert_eq!(f, Finer::default());
        let f = Finer::asked("2");
        assert_eq!(f.times(Vec2::new(2560.0, 1440.0)), 2.0);
        assert_eq!(f.times(Vec2::new(3840.0, 2160.0)), 1.0);
        assert_eq!(Finer::asked("7").times(Vec2::new(800.0, 600.0)), 1.0);
    }
}
