//! A machine with room to spare draws the world finer than its window and averages it down.
//! Needles, blades and ripples smaller than a point of the screen flicker while one flies:
//! now this one falls on the point, now its neighbour. With four looks for every point they
//! share it, and the picture stays quiet. The interface is drawn afterwards, as sharp as ever.
//!
//! Smooth comes first: how many pictures a second must be left goes by what the screen shows (the owner's
//! shows 240, and 96 of them at twice the size were too few). The game waits for the screen, so while it
//! keeps up nobody knows how much room there is: then the next size is tried, and taken back if it costs
//! too much. On the page "graphics" in the menu that is "by itself"; anything else there is done as it says.
//!
//! `MINDTIDE_FINER=2` (or 1.5, or 1) says how much finer and stays there, for pictures.
//! `MINDTIDE_LEVEL=high` takes all of a level (`graphics.rs`), also where speeds are measured.
//! `MINDTIDE_FINER=auto` lets a test build choose as a player's does, on a screen nobody sees, and tells every five seconds how fast it is.
use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;
use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::camera::{CameraUpdateSystems, RenderTarget};
use bevy::light::SimulationLightSystems;
use bevy::light::cluster::Clusters;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::{Monitor, OnMonitor, PrimaryWindow};

use super::keep::Kept;
use crate::player::PlayerCamera;
use crate::world::offscreen::Picture;
use crate::world::soft::Further;

/// So many times as many points each way.
const SIZES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
/// How much further details are seen, `Further` in soft.rs. What room there is goes into this first.
const FARS: [f32; 4] = [1.0, 1.5, 2.0, 2.5];
/// What the next of them costs, about.
const DEARER: f32 = 1.15;
/// The largest that is chosen by itself.
const LARGEST: usize = 2;
/// Of the pictures the screen shows, so many must be left after a step up, and with fewer than that a size was too much.
const LEFT: f32 = 0.83;
const TOO_FEW: f32 = 0.66;
/// So few that it does not wait for a quiet moment; and if none comes, it waits no longer than this, in seconds.
const AT_ONCE: f32 = 0.5;
const PATIENCE: f32 = 8.0;
/// It keeps up with the screen.
const ALL: f32 = 0.97;
/// If the screen does not say.
const PICTURES: f32 = 144.0;
/// What is looked at before each decision, in seconds. The first pictures after a change do not count.
const LOOK: f32 = 3.0;
const SETTLE: f32 = 1.5;
/// The size changes only when the eye has been still for so long, or one would see it.
const STILL: f32 = 0.4;
/// After a step down nothing larger is tried for so long, and twice as long each time a try has failed.
const AGAIN: f32 = 60.0;
/// More points than this are not asked of any card.
const MOST: f32 = 15.0e6;

/// Pictures a second that the screen shows.
#[derive(Resource)]
pub struct Screen(pub f32);

/// What was tried, and what came of it.
#[derive(Resource, Debug, PartialEq)]
struct Finer {
    /// Pictures a second that the screen shows.
    screen: f32,
    /// Which of `SIZES`; the first draws just what the window shows.
    step: usize,
    /// Which of `FARS`.
    wide: usize,
    /// Asked for from outside: nothing is tried.
    settled: bool,
    /// Whether the size and the distance are chosen here, or by the player.
    sizes: bool,
    fars: bool,
    /// The size the player has chosen; 0 if it is chosen here.
    fixed: f32,
    waited: f32,
    pictures: u32,
    /// Seconds a picture took in the slowest look since the size last changed or was thought about.
    slowest: f32,
    /// How long the eye has been still.
    still: f32,
    /// The size is new and has to show that enough pictures are left.
    trying: bool,
    /// How many tries have failed.
    failed: i32,
    /// So many seconds until something larger may be tried.
    rest: f32,
    /// For how long it has been known that the size is too much.
    strained: f32,
    /// On a screen nobody sees, where no window ever has the keyboard.
    unseen: bool,
}

impl Default for Finer {
    fn default() -> Self {
        Self { screen: PICTURES, step: 0, wide: 0, settled: false, sizes: true, fars: true, fixed: 0.0, waited: 0.0, pictures: 0, slowest: 0.0, still: 0.0, trying: false, failed: 0, rest: 0.0, strained: 0.0, unseen: false }
    }
}

impl Finer {
    /// So many pictures a second, as a share of what the screen shows. A slow screen can spare fewer.
    fn share(&self, of: f32, slow: f32) -> f32 {
        (self.screen * of).max(self.screen.min(100.0) * slow)
    }

    /// Is there room for the next size, at so many pictures a second?
    fn room(&self, rate: f32) -> bool {
        let dearer = (SIZES[self.step + 1] / SIZES[self.step]).powi(2);
        // More than the screen shows: then it does not wait for it, and the cost can be reckoned.
        if rate > self.screen * 1.03 { rate / dearer >= self.share(LEFT, 0.95) } else { rate >= self.screen * ALL }
    }

    fn asked(by: &str) -> Self {
        let step = by.parse().ok().and_then(|f: f32| SIZES.iter().position(|s| *s == f)).unwrap_or(0);
        // Coarser than the window, as on the level "low".
        let fixed = by.parse().ok().filter(|f| (0.5..1.0).contains(f)).unwrap_or(0.0);
        Self { step, fixed, settled: true, ..default() }
    }

    /// Another picture took `dt` seconds. Says what a picture takes whenever it changes the size for it.
    fn went(&mut self, dt: f32, moving: bool) -> Option<f32> {
        // Somebody moved the window, or the game stood still: that says nothing.
        if self.settled || dt > 0.25 {
            return None;
        }
        self.still = if moving { 0.0 } else { self.still + dt };
        self.rest = (self.rest - dt).max(0.0);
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
        if each == 0.0 {
            return None;
        }
        let rate = 1.0 / each;
        let (enough, few, very_few) = (self.share(LEFT, 0.95), self.share(TOO_FEW, 0.9), self.share(AT_ONCE, 0.75));
        // The size is the first to go. Of the distance it takes more to be too much.
        let least = match (self.step > 0, self.trying) {
            (true, true) => enough,
            (true, false) | (false, true) => few,
            (false, false) => very_few,
        };
        let too_much = (self.step > 0 || self.fars && self.wide > 0) && rate < least;
        self.strained = if too_much && rate < few { self.strained + dt } else { 0.0 };
        let grows = !too_much && self.rest <= 0.0;
        let further = grows && self.fars && self.wide + 1 < FARS.len();
        // Another size shows, so it waits for a quiet moment; details come and go softly.
        let quiet = self.still >= STILL || if too_much { self.step == 0 || self.strained > PATIENCE || rate < very_few } else { further };
        if !quiet {
            return None;
        }
        self.slowest = 0.0;
        if too_much {
            self.failed += i32::from(self.trying);
            self.rest = AGAIN * 2f32.powi((self.failed - 1).clamp(0, 5));
            self.trying = false;
            if self.step > 0 { self.step -= 1 } else { self.wide -= 1 }
        } else {
            self.trying = false;
            if further && (rate >= self.screen * ALL || rate / DEARER >= few) {
                self.wide += 1;
            } else if grows && !further && self.sizes && self.step < LARGEST && self.room(rate) {
                self.step += 1;
            } else {
                return None;
            }
            self.trying = true;
        }
        self.strained = 0.0;
        (self.waited, self.pictures) = (0.0, 0);
        Some(each)
    }

    /// Fewer points than the window has.
    fn coarser(&self) -> bool {
        self.fixed > 0.0 && self.fixed < 1.0
    }

    fn times(&self, window: Vec2) -> f32 {
        let fits = |s: &f32| (window * s).element_product() <= MOST && (window * s).max_element() <= 8192.0;
        if self.fixed > 0.0 {
            return SIZES.iter().rev().copied().filter(|s| *s <= self.fixed).find(fits).unwrap_or(self.fixed.min(1.0));
        }
        SIZES[..=self.step].iter().rev().copied().find(fits).unwrap_or(1.0)
    }
}

/// How many times as many points each way the world is drawn with now.
#[derive(Resource, Default, PartialEq)]
pub struct Drawn(pub f32);

/// Draws the large picture into the window, and the interface over it.
#[derive(Component)]
struct Front;

/// So many pictures are drawn before the world may stand still, and again before it goes back into the window: by then shadows,
/// grass and whatever sleeps while nobody looks are as they should be.
const FRESH: u32 = 8;

/// The layers of the pages' own rooms: studio.rs, figure.rs and bag.rs.
const ROOMS: [usize; 3] = [13, 14, 15];

/// While the character page covers the world, the world's last picture stays standing behind it and nothing of it is drawn:
/// that was nine tenths of what the page cost the graphics card. Time, sounds and people go on. In the very picture in which the
/// page is gone the world is drawn again. Switch `page_rests`.
#[derive(Resource, Default)]
pub struct Rests {
    wanted: bool,
    /// The world has a picture of its own, and the interface is drawn over that. Until it is woken and fresh again.
    apart: bool,
    /// How many pictures of it have been drawn since something was new.
    drawn: u32,
    /// Whose eyes are shut meanwhile: the player's, and those of mirrors and openings.
    shut: Vec<Entity>,
}

impl Rests {
    fn ask(&mut self, wanted: bool) {
        if self.wanted != wanted {
            (self.wanted, self.drawn) = (wanted, 0);
            self.apart |= wanted;
        }
    }
}

/// Never while the loader is up: then the world's programs would not be made.
fn ask(panel: Res<super::Panel>, switches: Res<crate::switches::Switches>, unseen: Option<Res<crate::ready::Unseen>>, mut rests: ResMut<Rests>) {
    let covered = matches!(*panel, super::Panel::Person) && super::maker::on(&switches) && switches.on("page_rests");
    rests.ask(covered && !unseen.is_some_and(|u| u.0));
}

/// Shuts the eyes that see the world, and opens them again. The pages' own rooms are on layers of their own.
fn rest(kept: Res<Kept>, mut rests: ResMut<Rests>, mut eyes: Query<(Entity, &mut Camera, Option<&RenderLayers>), With<Camera3d>>, mut was: Local<Option<crate::graphics::Graphics>>) {
    // Other settings: once more, as they say.
    if was.replace(kept.graphics).is_some_and(|was| was != kept.graphics) {
        rests.drawn = 0;
    }
    if !rests.apart {
        return;
    }
    let rests = &mut *rests;
    if rests.wanted && rests.drawn >= FRESH {
        // Mirrors open theirs by themselves, in every picture.
        for (eye, mut camera, layers) in &mut eyes {
            if camera.is_active && !layers.is_some_and(|l| l.intersects(&RenderLayers::from_layers(&ROOMS))) {
                camera.is_active = false;
                if !rests.shut.contains(&eye) {
                    rests.shut.push(eye);
                }
            }
        }
        return;
    }
    for eye in rests.shut.drain(..) {
        if let Ok((_, mut camera, _)) = eyes.get_mut(eye) {
            camera.is_active = true;
        }
    }
    rests.drawn += 1;
    if !rests.wanted && rests.drawn > FRESH {
        rests.apart = false;
    }
}

/// How far off the last lamp is that an eye sees the engine learns from the card, some pictures late, and it divides the view by that.
/// Of an eye that is shut it notes 0 (bevy_light 0.20.1, src/cluster/assign.rs, line 813): opened again, lamps shone five metres far for
/// three or four pictures. So what was last true is put back. Mirrors and portals open and shut theirs too.
fn lamps_reach(mut eyes: Query<(Entity, &mut Clusters)>, mut last: Local<bevy::ecs::entity::EntityHashMap<f32>>) {
    last.retain(|eye, _| eyes.contains(*eye));
    for (eye, mut clusters) in &mut eyes {
        match clusters.last_frame_farthest_z {
            Some(far) if far > 0.0 => _ = last.insert(eye, far),
            _ => {
                if let Some(far) = last.get(&eye) {
                    clusters.bypass_change_detection().last_frame_farthest_z = Some(*far);
                }
            }
        }
    }
}

pub struct FinerPlugin;

impl Plugin for FinerPlugin {
    fn build(&self, app: &mut App) {
        // Where speed is measured every picture is drawn as it always was.
        let offscreen = crate::world::offscreen::asked();
        let measured = std::env::var("MINDTIDE_SURVEY").is_ok() || crate::world::rounds::asked();
        let level = crate::graphics::asked();
        let finer = match std::env::var("MINDTIDE_FINER") {
            _ if let Some(level) = level => Finer { fixed: level.sharp, settled: true, ..default() },
            Ok(by) if by == "auto" && !measured => Finer { unseen: true, ..default() },
            // What a coarser picture saves can be measured too.
            Ok(by) if !measured || Finer::asked(&by).coarser() => Finer { unseen: offscreen, ..Finer::asked(&by) },
            _ if measured || offscreen || cfg!(feature = "autotest") => Finer::asked("1"),
            _ => Finer::default(),
        };
        if !finer.settled || finer.unseen {
            app.add_systems(Update, (switched, notice.in_set(crate::state::Playing), go_further.run_if(|| std::env::var_os("MINDTIDE_FAR").is_none())).chain().before(fit));
        }
        app.add_systems(PostUpdate, lamps_reach.before(SimulationLightSystems::AssignLightsToClusters));
        app.insert_resource(Screen(PICTURES)).init_resource::<Drawn>().init_resource::<Rests>().insert_resource(finer).add_systems(PostUpdate, rest.before(CameraUpdateSystems).before(VisibilitySystems::CheckVisibility)).add_systems(Update, ask.after(super::Pages).before(fit).before(fit_offscreen)).add_systems(Update, (crisp, fit, fit_offscreen.run_if(resource_exists::<Picture>))).add_systems(PostUpdate, look_again.before(CameraUpdateSystems));
    }
}

/// Something else in the settings: from the beginning again.
fn switched(kept: Res<Kept>, mut finer: ResMut<Finer>, mut was: Local<Option<(f32, f32)>>) {
    let now = (kept.graphics.sharp, kept.graphics.far);
    if was.replace(now).unwrap_or((0.0, 0.0)) != now {
        let (sizes, fars) = (now.0 == 0.0, now.1 == 0.0);
        *finer = Finer { sizes, fars, fixed: now.0, settled: !sizes && !fars, unseen: finer.unseen, screen: finer.screen, ..default() };
    }
}

fn go_further(kept: Res<Kept>, finer: Res<Finer>, mut further: ResMut<Further>) {
    further.set_if_neq(Further(if kept.graphics.far > 0.0 { kept.graphics.far } else { FARS[finer.wide] }));
}

fn notice(
    time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    screens: Query<&Monitor>,
    on: Query<&OnMonitor, With<PrimaryWindow>>,
    eye: Option<Single<&GlobalTransform, With<PlayerCamera>>>,
    (kept, rests): (Res<Kept>, Res<Rests>),
    mut screen: ResMut<Screen>,
    mut finer: ResMut<Finer>,
    mut last: Local<Option<(Vec3, Quat)>>,
    mut told: Local<(f32, u32, f32)>,
) {
    // Without the world a picture is quick, and says nothing of how much room there is with it: the look begins anew.
    if rests.apart {
        let finer = finer.bypass_change_detection();
        (finer.waited, finer.pictures, finer.slowest) = (0.0, 0, 0.0);
        return;
    }
    // Behind other windows a game may be drawn seldom.
    let Some(eye) = eye.filter(|_| finer.unseen || windows.iter().any(|w| w.focused)) else { return };
    if let Some(shows) = on.single().ok().and_then(|on| screens.get(on.0).ok()).and_then(|s| s.refresh_rate_millihertz) {
        screen.0 = shows as f32 / 1000.0;
        // Who wants no more than sixty has room to spare long before the screen's two hundred and forty.
        finer.bypass_change_detection().screen = kept.graphics.limit(screen.0).unwrap_or(screen.0).min(screen.0);
    }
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
    let was = (finer.step, finer.wide);
    if let Some(each) = finer.bypass_change_detection().went(dt, moving) {
        if finer.unseen {
            println!("finer at {:.0} s: CHANGES, {:.0} a second at {} times and {} as far, now {} and {}", time.elapsed_secs(), 1.0 / each, SIZES[was.0], FARS[was.1], SIZES[finer.step], FARS[finer.wide]);
        }
        info!("finer: {:.0} pictures a second at {} times the window and details {} times as far, now {} and {}", 1.0 / each, SIZES[was.0], FARS[was.1], SIZES[finer.step], FARS[finer.wide]);
    }
}

/// A coarser picture is stretched to the window and softer for it: its edges are drawn out before that. So is one smoothed over time.
fn crisp(finer: Res<Finer>, switches: Res<crate::switches::Switches>, eye: Option<Single<(Entity, Option<&ContrastAdaptiveSharpening>, Option<&crate::world::over_time::OverTime>), With<PlayerCamera>>>, mut commands: Commands) {
    let Some((eye, is, over_time)) = eye.map(|e| *e) else { return };
    let usual = ContrastAdaptiveSharpening::default();
    let much = if finer.coarser() { Some(usual.sharpening_strength) } else { over_time.filter(|o| o.smooths).and_then(|_| crate::world::over_time::sharpened()) };
    // Smoothed over time without it, the grass would be softer than it has ever been: there it always belongs to it.
    if let Some(sharpening_strength) = much.filter(|_| switches.on("crisp") || !finer.coarser()) {
        if is.is_none_or(|is| is.sharpening_strength != sharpening_strength) {
            commands.entity(eye).insert(ContrastAdaptiveSharpening { sharpening_strength, ..usual });
        }
    } else if is.is_some() {
        commands.entity(eye).remove::<ContrastAdaptiveSharpening>();
    }
}

/// Without a window: just the large picture, to measure what it costs. Averaging it down is not in that.
fn fit_offscreen(finer: Res<Finer>, world: Option<Single<Entity, With<PlayerCamera>>>, mut now: Local<Option<(Entity, UVec2, bool)>>, mut images: ResMut<Assets<Image>>, mut commands: Commands, (mut rests, shown, front): (ResMut<Rests>, Res<Picture>, Query<Entity, With<Front>>)) {
    let Some(world) = world else { return };
    let size = crate::world::offscreen::size().as_vec2();
    let size = (size * finer.times(size)).round().as_uvec2();
    let was = now.replace((*world, size, rests.apart));
    if was == *now {
        return;
    }
    let mut another = || images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None));
    let picture = if was.is_some_and(|was| was.1 == size) { shown.0.clone() } else { another() };
    front.iter().for_each(|old| commands.entity(old).despawn());
    if rests.apart {
        let behind = another();
        commands.entity(*world).insert(RenderTarget::Image(behind.clone().into())).remove::<bevy::ui::IsDefaultUiCamera>();
        before(&mut commands, RenderTarget::Image(picture.clone().into()), behind);
        rests.drawn = 0;
    } else {
        commands.entity(*world).insert(RenderTarget::Image(picture.clone().into()));
        if was.is_some_and(|was| was.2) {
            commands.entity(*world).insert(bevy::ui::IsDefaultUiCamera);
        }
    }
    commands.insert_resource(Picture(picture));
}

/// A camera that is given something else to draw into goes on with the size and the scale of what it had: the engine looks again
/// only when a window or a picture changes, or how the camera sees. Back from a picture twice as large as the window, the whole
/// interface was half as large, and a click fell beside what was drawn (the owner's note 101).
fn look_again(mut cameras: Query<&mut Projection, Changed<RenderTarget>>) {
    cameras.iter_mut().for_each(|mut how| how.set_changed());
}

fn fit(
    finer: Res<Finer>,
    mut drawn: ResMut<Drawn>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    world: Option<Single<Entity, With<PlayerCamera>>>,
    front: Query<Entity, With<Front>>,
    mut now: Local<Option<(Entity, UVec2)>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
    mut rests: ResMut<Rests>,
) {
    let (Some(window), Some(world)) = (window, world) else { return };
    let size = window.physical_size();
    let times = finer.times(size.as_vec2());
    drawn.set_if_neq(Drawn(times));
    if times == 1.0 && !rests.apart || size.min_element() == 0 {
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
    // It is empty yet.
    rests.drawn = 0;
    let picture = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None));
    commands.entity(*world).insert(RenderTarget::Image(picture.clone().into())).remove::<bevy::ui::IsDefaultUiCamera>();
    for old in &front {
        commands.entity(old).despawn();
    }
    before(&mut commands, RenderTarget::default(), picture);
}

/// A camera for the interface, with the world's picture behind it.
fn before(commands: &mut Commands, into: RenderTarget, picture: Handle<Image>) {
    // As many samples as the loader's camera (`stopgap` in `hud.rs`): on one window they share a
    // depth picture, and with any other number the graphics card refuses and the game ends.
    let camera = commands.spawn((Front, Camera2d, Camera { order: 5, ..default() }, into, bevy::ui::IsDefaultUiCamera)).id();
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
    use crate::graphics::Graphics;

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

    fn on(screen: f32) -> Finer {
        Finer { screen, fars: false, ..default() }
    }

    /// As `play`, where every further step of the distance costs so much more.
    fn walk(finer: &mut Finer, plain: f32, dearer: f32, seconds: f32) {
        let mut gone = 0.0;
        while gone < seconds {
            let dt = (plain * dearer.powi(finer.wide as i32) * (0.5 + 0.5 * SIZES[finer.step].powi(2))).max(1.0 / finer.screen);
            finer.went(dt, true);
            gone += dt;
        }
    }

    #[test]
    fn room_goes_into_the_distance_first() {
        // In flight too. Then the size, once it is quiet.
        let mut f = Finer { screen: 240.0, ..default() };
        walk(&mut f, 0.002, 1.1, 60.0);
        assert_eq!((FARS[f.wide], SIZES[f.step]), (2.5, 1.0));
        play(&mut f, 240.0, 0.002, 30.0, false);
        assert_eq!((FARS[f.wide], SIZES[f.step]), (2.5, 1.5));
        // The owner's 204 a second leaves room for some of it; a slow machine gets none.
        let mut f = Finer { screen: 240.0, ..default() };
        walk(&mut f, 1.0 / 204.0, 1.1, 60.0);
        assert_eq!((FARS[f.wide], SIZES[f.step]), (2.0, 1.0));
        let mut f = Finer { screen: 60.0, ..default() };
        walk(&mut f, 1.0 / 52.0, 1.1, 60.0);
        assert_eq!((FARS[f.wide], SIZES[f.step]), (1.0, 1.0));
        // Dearer country: the size goes first, and only then the distance.
        let mut f = Finer { screen: 240.0, wide: 3, step: 1, ..default() };
        walk(&mut f, 1.0 / 130.0, 1.0, 20.0);
        assert_eq!((FARS[f.wide], SIZES[f.step]), (2.5, 1.0));
        walk(&mut f, 1.0 / 90.0, 1.0, 10.0);
        assert!(f.wide < 3);
    }

    #[test]
    fn it_takes_what_is_left_and_then_holds_still() {
        // The screen, what a plain picture takes, the size it ends with.
        for (screen, plain, size) in [(240.0, 0.002, 1.5), (240.0, 0.0036, 1.25), (240.0, 0.0049, 1.0), (144.0, 0.003, 1.5), (60.0, 0.006, 1.5), (60.0, 0.0165, 1.0)] {
            let mut f = on(screen);
            play(&mut f, screen, plain, 55.0, false);
            assert_eq!(SIZES[f.step], size, "{screen} {plain}");
            let (step, mut least) = (f.step, f32::MAX);
            for _ in 0..40 {
                play(&mut f, screen, plain, 30.0, false);
                least = least.min(SIZES[f.step]);
            }
            assert!(least >= SIZES[step], "{screen} {plain}: it falls back no further");
            assert!(play(&mut f, screen, plain, 300.0, false) <= 2, "{screen} {plain}: it tries again seldom");
        }
    }

    #[test]
    fn a_screen_that_nobody_waits_for_is_reckoned_beforehand() {
        // 260 a second, more than the screen shows: a quarter finer would leave 166, so it is not tried.
        let mut f = on(240.0);
        assert_eq!(play(&mut f, 1000.0, 1.0 / 260.0, 200.0, false), 0);
        assert_eq!(play(&mut f, 1000.0, 1.0 / 330.0, 20.0, false), 1);
    }

    #[test]
    fn what_the_owner_had_would_not_happen_again() {
        // 204 at the plain size: nothing larger. 146 at 1.5: smaller. 96: at once, in flight too.
        let mut f = on(240.0);
        assert_eq!(play(&mut f, 240.0, 1.0 / 204.0, 100.0, false), 0);
        let slow = |rate: f32, moving| {
            let mut f = Finer { step: 2, ..on(240.0) };
            let mut gone = 0.0;
            while f.step == 2 && gone < 30.0 {
                f.went(1.0 / rate, moving);
                gone += 1.0 / rate;
            }
            gone
        };
        assert!(slow(146.0, false) < 5.0 && slow(96.0, true) < 5.0);
        // In flight, too few but not very few: it waits a little for a quiet moment, not for ever.
        let gone = slow(146.0, true);
        assert!(gone > 8.0 && gone < 15.0, "{gone}");
        assert_eq!(slow(170.0, false), slow(170.0, true), "170 is enough to stay");
    }

    /// Through every level and back, on every screen: what is drawn is as large as it was, and a click falls on it.
    #[test]
    fn the_interface_keeps_its_size_and_its_place_whatever_level_is_chosen() {
        use bevy::render::{RenderPlugin, settings::{RenderCreation, WgpuSettings}};
        use bevy::ui::ComputedNode;
        use bevy::window::WindowResolution;
        use crate::graphics::Level;

        #[derive(Component)]
        struct Corner;
        #[derive(Component)]
        struct Letters;

        for (wide, high) in [(1920, 1080), (2560, 1440), (3840, 2160), (1920, 1034)] {
            for dots in [1.0, 1.5, 2.0] {
                let mut app = App::new();
                let nothing_drawn = WgpuSettings { backends: None, ..default() };
                let window = Window { resolution: WindowResolution::new(wide, high).with_scale_factor_override(dots), ..default() };
                app.add_plugins(
                    DefaultPlugins
                        .build()
                        .disable::<bevy::winit::WinitPlugin>()
                        .disable::<bevy::log::LogPlugin>()
                        .set(WindowPlugin { primary_window: Some(window), ..default() })
                        .set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(nothing_drawn)), ..default() }),
                )
                .init_resource::<Kept>()
                .init_resource::<Drawn>()
                .init_resource::<Finer>()
                .init_resource::<Rests>()
                .init_resource::<super::super::look::SheetScale>()
                .init_resource::<super::super::look::Theme>()
                .insert_resource(super::super::Panel::None)
                .add_systems(Startup, |mut commands: Commands| {
                    commands.spawn((PlayerCamera::default(), Camera3d::default(), bevy::ui::IsDefaultUiCamera));
                    commands.spawn((Corner, Node { position_type: PositionType::Absolute, right: px(20), bottom: px(10), width: px(60), height: px(40), ..default() }));
                    commands.spawn((Letters, Text::new("The 8 and the e, side by side"), super::super::look::font(13.0)));
                })
                .add_systems(PreUpdate, super::super::grow)
                .add_systems(Update, (switched, fit).chain())
                .add_systems(PostUpdate, look_again.before(CameraUpdateSystems));
                app.finish();
                app.cleanup();

                // Every size there is, by hand; and those that are tried by themselves, up and down again: note 108 was one of them.
                let by_hand = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0].map(|sharp| Graphics { level: Level::Custom, sharp, ..default() });
                let (medium, itself) = (Graphics::of(Level::Medium), Graphics::of(Level::Automatic));
                let mut ways: Vec<(Graphics, usize)> = vec![(medium, 0)];
                Level::ALL.map(Graphics::of).iter().chain(&by_hand).for_each(|one| ways.extend([(*one, 0), (itself, 0), (*one, 0), (medium, 0)]));
                ways.extend([0, 1, 2, 1, 0, 2, 0].map(|step| (itself, step)));
                ways.push((medium, 0));
                let (mut first, mut sizes) = (None, vec![]);
                for (graphics, step) in ways {
                    if app.world().resource::<Kept>().graphics != graphics {
                        app.world_mut().resource_mut::<Kept>().graphics = graphics;
                        app.update();
                    }
                    if graphics == itself {
                        app.world_mut().resource_mut::<Finer>().step = step;
                    }
                    (0..4).for_each(|_| app.update());
                    let world = app.world_mut();
                    sizes.push(world.resource::<Drawn>().0);
                    let letters = world.resource::<UiScale>().0 * dots;
                    let (node, place) = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Corner>>().single(world).unwrap();
                    // The mouse is told in the window's own dots.
                    let mouse = Vec2::new(wide as f32 - 50.0 * letters, high as f32 - 30.0 * letters);
                    let case = format!("{wide}x{high} at {dots}, {:?} {} step {step}", graphics.level, graphics.sharp);
                    assert!((node.size - Vec2::new(60.0, 40.0) * letters).abs().max_element() < 1.5, "{case}: {} instead of {}", node.size, Vec2::new(60.0, 40.0) * letters);
                    assert!(node.contains_point(*place, mouse), "{case}: a click at {mouse} falls beside, it is at {}", place.translation);
                    let size = node.size;
                    // Every letter as large and in the same place, dot for dot.
                    let text = world.query_filtered::<&bevy::text::TextLayoutInfo, With<Letters>>().single(world).unwrap();
                    let drawn: Vec<_> = text.glyphs.iter().map(|g| (g.position.to_array(), g.atlas_info.rect.size().to_array())).collect();
                    assert!(!drawn.is_empty(), "{case}: no letters");
                    let now = (size, drawn);
                    assert!(*first.get_or_insert_with(|| now.clone()) == now, "{case}: the letters are others than on Medium");
                    // They are drawn into the window itself, never into the world's picture.
                    let over: Vec<_> = world.query_filtered::<&RenderTarget, With<bevy::ui::IsDefaultUiCamera>>().iter(world).collect();
                    assert!(matches!(over[..], [RenderTarget::Window(_)]), "{case}: {over:?}");
                }
                assert!(sizes.contains(&1.25) && sizes.contains(&0.75), "{wide}x{high}: {sizes:?}");
            }
        }
    }

    #[test]
    fn an_eye_that_opens_again_knows_how_far_lamps_reach() {
        let mut app = App::new();
        app.add_systems(Update, lamps_reach);
        let [eye, new] = [0; 2].map(|_| app.world_mut().spawn(Clusters::default()).id());
        let far = |app: &App, eye: Entity| app.world().get::<Clusters>(eye).unwrap().last_frame_farthest_z;
        for (told, then) in [(Some(260.0), Some(260.0)), (Some(0.0), Some(260.0)), (None, Some(260.0)), (Some(90.0), Some(90.0)), (Some(0.0), Some(90.0))] {
            app.world_mut().get_mut::<Clusters>(eye).unwrap().last_frame_farthest_z = told;
            app.update();
            assert_eq!(far(&app, eye), then);
        }
        // Who never saw a lamp is left as it is.
        assert_eq!(far(&app, new), None);
    }

    /// Behind the page the world stands still, wakes for another window, and is drawn again in the very picture in which the page is gone.
    #[test]
    fn behind_the_page_the_world_rests_and_wakes_as_it_leaves() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Image>();
        app.init_resource::<Kept>().init_resource::<Drawn>().init_resource::<Finer>().init_resource::<Rests>();
        app.add_systems(Update, fit).add_systems(PostUpdate, rest);
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        let eye = app.world_mut().spawn((PlayerCamera::default(), Camera3d::default(), bevy::ui::IsDefaultUiCamera)).id();
        let mirror = app.world_mut().spawn(Camera3d::default()).id();
        let room = app.world_mut().spawn((Camera3d::default(), RenderLayers::layer(ROOMS[1]))).id();
        let asleep = app.world_mut().spawn((Camera3d::default(), Camera { is_active: false, ..default() })).id();
        let sees = |app: &App, who: Entity| app.world().get::<Camera>(who).unwrap().is_active;
        let own = |app: &App| matches!(app.world().get::<RenderTarget>(eye), Some(RenderTarget::Image(_)));
        let go = |app: &mut App, many: u32| (0..many).for_each(|_| app.update());
        go(&mut app, 30);
        assert!(sees(&app, eye) && !own(&app));

        app.world_mut().resource_mut::<Rests>().ask(true);
        go(&mut app, FRESH);
        assert!(sees(&app, eye) && own(&app), "first its picture is drawn");
        go(&mut app, 2);
        assert!(!sees(&app, eye) && !sees(&app, mirror) && sees(&app, room));

        // Another size: an empty picture is filled, and then it rests again.
        app.world_mut().get_mut::<Window>(window).unwrap().resolution.set(900.0, 700.0);
        app.update();
        assert!(sees(&app, eye) && sees(&app, mirror));
        go(&mut app, FRESH + 2);
        assert!(!sees(&app, eye));

        app.world_mut().resource_mut::<Rests>().ask(false);
        for i in 0..FRESH {
            app.update();
            assert!(sees(&app, eye) && sees(&app, mirror) && own(&app), "picture {i}");
        }
        go(&mut app, 2);
        assert!(!app.world().resource::<Rests>().apart && !own(&app));
        assert!(sees(&app, eye) && sees(&app, mirror) && !sees(&app, asleep));
        assert_eq!(app.world_mut().query::<&Front>().iter(app.world()).count(), 0);

        // Opened and shut at once: it never rested, and nothing stays behind.
        app.world_mut().resource_mut::<Rests>().ask(true);
        app.update();
        app.world_mut().resource_mut::<Rests>().ask(false);
        go(&mut app, FRESH + 3);
        assert!(sees(&app, eye) && !own(&app) && !app.world().resource::<Rests>().apart);
    }

    #[test]
    fn nothing_grows_in_flight() {
        let mut f = on(240.0);
        assert_eq!(play(&mut f, 240.0, 0.002, 60.0, true), 0);
        play(&mut f, 240.0, 0.002, 60.0, false);
        assert_eq!(SIZES[f.step], 1.5);
    }

    #[test]
    fn the_settings_turn_it_off_and_on() {
        let mut app = App::new();
        app.insert_resource(Kept { graphics: Graphics { sharp: 1.0, ..default() }, ..default() }).insert_resource(Finer { step: 2, wide: 1, ..default() }).init_resource::<Further>();
        app.add_systems(Update, (switched, go_further).chain());
        let says = |app: &App| {
            let f = app.world().resource::<Finer>();
            (f.step, f.sizes, f.fars, f.settled, app.world().resource::<Further>().0)
        };
        app.update();
        assert_eq!(says(&app), (0, false, true, false, 1.0));
        app.world_mut().resource_mut::<Kept>().graphics.far = 3.0;
        app.update();
        assert_eq!(says(&app), (0, false, false, true, 3.0));
        *app.world_mut().resource_mut::<Kept>() = Kept::default();
        app.world_mut().resource_mut::<Finer>().wide = 2;
        app.update();
        assert_eq!(says(&app), (0, true, true, false, 1.0));
        app.world_mut().resource_mut::<Finer>().wide = 2;
        app.update();
        assert_eq!(says(&app).4, 2.0);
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
        let chosen = |fixed| Finer { fixed, ..default() }.times(Vec2::new(2560.0, 1440.0));
        assert_eq!((chosen(0.75), chosen(1.0), chosen(1.25), chosen(2.0)), (0.75, 1.0, 1.25, 2.0));
        assert_eq!(Finer { fixed: 2.0, ..default() }.times(Vec2::new(3840.0, 2160.0)), 1.25);
        assert_eq!(Finer::asked("0.75").times(Vec2::new(800.0, 600.0)), 0.75);
        assert_eq!(Finer::asked("7").times(Vec2::new(800.0, 600.0)), 1.0);
    }
}
