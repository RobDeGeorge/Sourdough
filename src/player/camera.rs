//! The view from the player's eyes.

use bevy::anti_alias::fxaa::Fxaa;
use bevy::camera::Hdr;
#[cfg(not(target_arch = "wasm32"))]
use bevy::camera::CameraProjection;
#[cfg(not(target_arch = "wasm32"))]
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::cluster::{ClusterConfig, ClusterZConfig};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

use super::motion::{HALF_HEIGHT, Motion};
use super::moves::Moves;
use super::{MoveMode, Player, PlayerIntent};
use crate::area::InArea;
use crate::messages::ToGame;
use crate::state::AppState;
use crate::world::Unspared;
use crate::world::tiles::VIEW;

/// Eyes above the soles.
pub const EYE_HEIGHT: f32 = 1.62;
/// The same, crouching.
const LOW_EYE: f32 = 0.92;
/// The view leans so far in a slide, in radians.
const SLIDE_TIPS: f32 = 0.07;
/// So much lower than crouching the eye is in a slide, in metres, and so much wider one sees at 12 m/s, in radians.
const SLIDE_LOWER: f32 = 0.20;
const SLIDE_WIDER: f32 = 0.16;
/// The same for speed as such, from a run up to this many metres a second more (switch `speed_widens`); and what a slide has of it at least.
const WIDER: (f32, f32) = (0.12, 4.6);
const SLIDE_LEAST: f32 = 0.07;
/// After a leap the eye goes down by so much for each metre a second one fell faster than a step, and never further than that.
const DIPS: f32 = 0.016;
const DIPS_MOST: f32 = 0.14;
const STEP_FALLS: f32 = 2.5;
/// How quickly the knees give and stretch: deepest after 1 / this, in seconds.
const KNEES: f32 = 13.0;
/// 5 degrees along a wall.
const WALL_TIPS: f32 = 0.087;
const DEFAULT_FOV_DEG: f32 = 60.0;

/// How much the view goes along with what the body does: its roll, its width, its dips and steps. 1 is as the numbers here say it, which
/// is 60 % on the page of settings; 0 is a view that stays level and as wide as it is.
#[derive(Resource, Clone, Copy)]
pub struct Sways(pub f32);

impl Default for Sways {
    fn default() -> Self {
        Self(1.0)
    }
}

impl Sways {
    fn of(percent: f32) -> Self {
        Self(percent.clamp(0.0, 100.0) / 60.0)
    }
}

/// How much wider one sees at that speed, in radians: nothing up to a run, or every step would change the picture.
fn widens(speed: f32, run: f32, slides: bool) -> f32 {
    let by = WIDER.0 * ((speed - run) / WIDER.1).clamp(0.0, 1.0);
    if slides { by.max(SLIDE_LEAST) } else { by }
}

#[derive(Component, Default)]
pub struct PlayerCamera {
    /// Eases the eye over steps instead of jolting up them.
    lag: f32,
    last_eye_y: Option<f32>,
    stride: f32,
    bob: f32,
    /// How far down a crouch has brought the eye.
    down: f32,
    /// How far a slide tips the view, in radians.
    tip: f32,
    /// How much wider one sees for the speed, in radians.
    rush: f32,
    /// How far the knees give after a leap, and how fast; and how fast one falls.
    dip: (f32, f32),
    falls: f32,
    /// How much something close by shakes the view now, and for how long there has been any.
    jarred: (f32, f32),
}

/// Something heavy happens there: whoever is near feels it in the view, for a moment. 1 is a slab of rock at one's feet.
#[derive(Message, Clone, Copy)]
pub struct Jar {
    pub at: Vec3,
    pub much: f32,
    /// Metres off at which half of it is left.
    pub reach: f32,
}

impl Jar {
    fn felt(&self, eye: Vec3) -> f32 {
        self.much / (1.0 + (self.at.distance(eye) / self.reach).powi(2))
    }
}

/// Of a shake of 1: metres the eye is moved, and radians the horizon tips. Never where one looks: that would spoil the aim.
const JAR: (f32, f32) = (0.014, 0.007);
/// Several at once are no more than this.
const JAR_MOST: f32 = 1.5;

/// Where the eye is thrown, so long after the first: to all sides, and quicker than one can follow.
fn jars(t: f32) -> Vec3 {
    Vec3::new((t * 71.0).sin() * 0.7, (t * 93.0 + 1.0).sin(), (t * 57.0 + 2.0).sin() * 0.5)
}

/// How whatever carries the player changes the view. All zero on foot.
#[derive(Resource, Default)]
pub struct Outlook {
    /// Metres back from the eye, and up.
    pub behind: f32,
    pub above: f32,
    /// Radians the horizon tips, left side down.
    pub lean: f32,
    /// Metres off, right now.
    pub shake: Vec3,
    /// Radians one sees wider.
    pub wide: f32,
}

/// How far one bends at the knees for something low, in metres the eye goes down: `loose.rs` says how far, the view follows.
#[derive(Resource, Default)]
pub struct Stoop {
    pub to: f32,
    pub now: f32,
    /// Metres a second, down.
    speed: f32,
}

impl Stoop {
    /// Half a second down to the ground, gently off and gently there, and a little sooner up again.
    fn goes(&mut self, to: f32, dt: f32) -> f32 {
        let firm = if to > self.now { 7.5 } else { 9.5 };
        // In small steps, or a long frame would throw it past.
        let steps = (dt / 0.01).ceil().clamp(1.0, 20.0);
        for _ in 0..steps as u32 {
            let dt = (dt / steps).min(0.01);
            self.speed += (firm * firm * (to - self.now) - 2.0 * firm * self.speed) * dt;
            self.now += self.speed * dt;
        }
        self.now
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CameraSystems;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Outlook>().init_resource::<Stoop>().init_resource::<Sways>().add_message::<Jar>().add_systems(OnEnter(AppState::Building), spawn_camera).add_systems(
            Update,
            (follow_player.in_set(crate::state::Playing), apply_fov).in_set(CameraSystems),
        );
        #[cfg(not(target_arch = "wasm32"))]
        depth_goes_first(app);
    }
}

/// How the view is divided up to decide which lights reach which pixels.
///
/// WebGL2 has 16384 slots for the answers, and every light may need one in
/// every cell; past that, lights drop out. 960 cells always leave room for 17
/// lights in view. An area with more needs fewer cells, or fewer lights.
pub fn light_grid() -> ClusterConfig {
    if cfg!(target_arch = "wasm32") {
        ClusterConfig::FixedZ {
            total: 960,
            z_slices: 12,
            z_config: ClusterZConfig::default(),
            dynamic_resizing: true,
        }
    } else {
        ClusterConfig::default()
    }
}

fn spawn_camera(
    mut commands: Commands,
    area: Res<crate::area::CurrentArea>,
    #[cfg(not(target_arch = "wasm32"))] switches: Res<crate::switches::Switches>,
) {
    let camera = commands.spawn((
        InArea,
        PlayerCamera::default(),
        Camera3d::default(),
        Hdr,
        Msaa::Off,
        Fxaa::default(),
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.15,
            low_frequency_boost: 0.45,
            low_frequency_boost_curvature: 0.9,
            high_pass_frequency: 0.85,
            ..Bloom::NATURAL
        },
        Projection::Perspective(PerspectiveProjection {
            fov: DEFAULT_FOV_DEG.to_radians(),
            near: 0.1,
            far: if area.def.tiles { VIEW } else { 650.0 },
            ..default()
        }),
    )).id();
    commands.entity(camera).insert(light_grid());
    // Still water is handed the picture of what stands in it: `behind` in brook.wesl.
    #[cfg(not(target_arch = "wasm32"))]
    if switches.on("pond_sees") {
        commands.entity(camera).insert(bevy::pbr::ScreenSpaceTransmission::default());
    }
    // The processor writes the draw lists, not the card: `world/blocks.rs`.
    #[cfg(not(target_arch = "wasm32"))]
    if crate::world::blocks::lists(&switches) {
        commands.entity(camera).insert(bevy::render::view::NoIndirectDrawing);
        // With a camera beside it that draws nothing, or the sizes for the lamps' shadows are not noted down.
        commands.spawn((InArea, Camera { is_active: false, order: -1, ..default() }));
    }
}

/// How fast the eye must start down for the fall one lands from.
fn lands(fell: f32) -> f32 {
    ((fell - STEP_FALLS) * DIPS).clamp(0.0, DIPS_MOST) * KNEES * std::f32::consts::E
}

/// A spring that goes home without swinging over, right for any length of a picture.
fn settles((x, v): (f32, f32), dt: f32) -> (f32, f32) {
    let j = v + x * KNEES;
    let e = (-KNEES * dt).exp();
    (e * (x + j * dt), e * (v - j * KNEES * dt))
}

/// Movement runs at a fixed rate; draw the body partway between the last two
/// ticks so motion is smooth at any frame rate.
pub(super) fn follow_player(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    intent: Res<PlayerIntent>,
    outlook: Res<Outlook>,
    switches: Res<crate::switches::Switches>,
    player: Single<(&Player, &Motion, &MoveMode, &Moves)>,
    camera: Single<(&mut PlayerCamera, &mut Transform)>,
    (mut jarrings, feel, stoop, sways, neck): (MessageReader<Jar>, Option<Res<crate::feel::Feel>>, Option<ResMut<Stoop>>, Option<Res<Sways>>, Option<ResMut<super::neck::Neck>>),
) {
    let (player, motion, mode, moves) = *player;
    let (mut camera, mut transform) = camera.into_inner();
    let dt = time.delta_secs();
    let sways = sways.map_or(1.0, |s| s.0);

    // `previous` is kept at the height of whoever stands: `mod.rs`.
    let body = player.drawn_body(motion, fixed.overstep_fraction());
    let mut eye = body + Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT);

    let walking = *mode == MoveMode::Walk && motion.ground.is_some();
    let rise = camera.last_eye_y.map_or(0.0, |last| eye.y - last);
    camera.last_eye_y = Some(eye.y);
    let speed = motion.vel.with_y(0.0).length();
    // Only soften small, sudden changes: a step, not a hill or a teleport.
    if walking && rise.abs() > speed * dt * 1.2 + 0.01 && rise.abs() < 0.5 {
        camera.lag -= rise;
    }
    camera.lag *= (-14.0 * dt).exp();

    // A leap ends in the knees, and the eye goes with them: the body hangs under it.
    if motion.ground.is_none() && *mode == MoveMode::Walk && moves.edge().is_none() && moves.climbing().is_none() {
        camera.falls = -motion.vel.y;
    } else {
        let fell = std::mem::take(&mut camera.falls);
        if walking && !moves.sliding() && switches.on("landing_dips") {
            camera.dip.1 += lands(fell);
        }
    }
    camera.dip = settles(camera.dip, dt);

    let sway = if walking && speed > 0.5 && !moves.sliding() { 0.038 } else { 0.0 };
    camera.bob = camera.bob.lerp(sway, (8.0 * dt).min(1.0));
    camera.stride += dt * (3.2 + speed);
    let down = if moves.sliding() { EYE_HEIGHT - LOW_EYE + SLIDE_LOWER } else if motion.low { EYE_HEIGHT - LOW_EYE } else { 0.0 };
    let rush = match switches.on("speed_widens") {
        true if *mode == MoveMode::Walk => widens(speed, motion.limbs.run, moves.sliding()),
        false if moves.sliding() => SLIDE_WIDER * (speed / 12.0).min(1.3),
        _ => 0.0,
    } * sways;
    camera.rush += (rush - camera.rush) * (1.0 - (-if rush > camera.rush { 9.0 } else { 5.0 } * dt).exp());
    let ago = (1.0 - fixed.overstep_fraction()) * fixed.timestep().as_secs_f32();
    if let Some(done) = moves.pulled(ago) {
        camera.down = camera.down.max(down * bends(done));
    } else {
        camera.down += (down - camera.down) * (1.0 - (-11.0 * dt).exp());
    }
    // Whoever crouches already bends no further for it than they are down.
    let stoop = stoop.map_or(0.0, |mut s| {
        let to = if walking { s.to } else { 0.0 };
        s.goes(to, dt)
    });
    eye.y += camera.lag - camera.down.max(stoop) - (camera.dip.0.min(DIPS_MOST) - camera.stride.sin() * camera.bob) * sways;

    // Looking aside from a seat the eye goes round the neck.
    if let Some(mut neck) = neck {
        let (head, chest) = super::neck::turns(feel.as_deref());
        let to = if switches.on("head_limits") { neck.swings(intent.yaw, head + chest) } else { Vec3::ZERO };
        if neck.swung != to {
            let left = neck.swung + (to - neck.swung) * (1.0 - (-25.0 * dt).exp());
            neck.swung = if left.distance(to) < 1e-4 { to } else { left };
        }
        eye += neck.swung;
    }

    let tip = if moves.sliding() { SLIDE_TIPS } else { 0.0 };
    // Along a wall one leans away from it.
    let tip = tip - moves.wall().map_or(0.0, |out| out.dot(Quat::from_rotation_y(intent.yaw) * Vec3::X) * WALL_TIPS);
    camera.tip += (tip - camera.tip) * (1.0 - (-9.0 * dt).exp());

    // It dies away as a blow does: most of it is over in a fifth of a second.
    let more: f32 = jarrings.read().map(|j| j.felt(transform.translation)).sum();
    let left = (camera.jarred.0 * (-9.0 * dt).exp() + more).min(JAR_MOST);
    camera.jarred = if left < 0.01 { (0.0, 0.0) } else { (left, camera.jarred.1 + dt) };
    let jar = jars(camera.jarred.1) * left * feel.map_or(1.0, |f| f.get("view.shake", 1.0));
    let look = intent.look();
    transform.rotation = look * Quat::from_rotation_z(outlook.lean + camera.tip * sways + jar.x * JAR.1);
    transform.translation = eye + look * (Vec3::Z * outlook.behind + outlook.shake + jar * JAR.0) + Vec3::Y * outlook.above;
}

/// How far one is bent, 0 to 1, pulling oneself up by the hands. It goes with the way up: at once, the eye fell by 20 cm before it rose.
fn bends(done: f32) -> f32 {
    let t = (done / 0.8).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How wide one sees with everything so many times nearer.
fn zoomed(fov: f32, times: f32) -> f32 {
    2.0 * ((fov / 2.0).tan() / times.max(1.0)).atan()
}

fn apply_fov(
    mut requests: MessageReader<ToGame>,
    (intent, outlook, mut sway): (Res<PlayerIntent>, Res<Outlook>, ResMut<Sways>),
    mut wide: Local<Option<f32>>,
    mut projections: Query<(&mut Projection, &PlayerCamera)>,
) {
    for request in requests.read() {
        if let ToGame::Settings { fov_deg: Some(fov), .. } = request {
            *wide = Some(fov.clamp(45.0, 95.0).to_radians());
        }
        if let ToGame::Settings { sways: Some(percent), .. } = request {
            *sway = Sways::of(*percent);
        }
    }
    for (mut projection, camera) in &mut projections {
        // Next to nothing left of it is nothing, or the picture would be told a new width for seconds.
        let rush = if camera.rush.abs() < 0.0005 { 0.0 } else { camera.rush };
        let fov = zoomed(wide.unwrap_or(DEFAULT_FOV_DEG.to_radians()) + outlook.wide + rush, intent.zoom);
        if matches!(&*projection, Projection::Perspective(p) if (p.fov - fov).abs() > 1e-5)
            && let Projection::Perspective(p) = &mut *projection
        {
            p.fov = fov;
        }
    }
}

/// A window as wide as high is seen as if it were wider by so much: less than two dots in a thousand.
#[cfg(not(target_arch = "wasm32"))]
const UNSQUARE: f32 = 0.002;

/// As soon as the camera knows the shape of its picture, and before anything is drawn with it. Asked any
/// earlier, its very first picture goes without, and that one picture had 28 programs made that nothing uses (#312).
#[cfg(not(target_arch = "wasm32"))]
fn depth_goes_first(app: &mut App) {
    app.add_systems(PostUpdate, depth_first.after(bevy::camera::CameraUpdateSystems));
}

/// What is nearest first, then the paint, and only for that: the switch `depth_first`, until somebody says otherwise in the console.
#[cfg(not(target_arch = "wasm32"))]
fn depth_first(
    mut commands: Commands,
    mut requests: MessageReader<ToGame>,
    switches: Res<crate::switches::Switches>,
    mut said: Local<Option<bool>>,
    mut unspared: ResMut<Unspared>,
    mut cameras: Query<(Entity, &mut Camera, &Projection, Has<DepthPrepass>), With<PlayerCamera>>,
) {
    for request in requests.read() {
        if let ToGame::DepthFirst { on } = request {
            *said = Some(*on);
        }
    }
    for (id, mut camera, projection, has) in &mut cameras {
        let on = said.unwrap_or(switches.on("depth_first"));
        if on && !has {
            commands.entity(id).insert(DepthPrepass);
        }
        // painted_depth.wesl tells the eye from a lamp by this: a lamp's picture is square. The eye's never quite is, or in a window
        // as wide as high everything was black until the programs for that were made, some ten seconds.
        if let Projection::Perspective(lens) = projection
            && (lens.aspect_ratio - 1.0).abs() < UNSQUARE
        {
            let lens = PerspectiveProjection { aspect_ratio: 1.0 + UNSQUARE, ..lens.clone() };
            camera.bypass_change_detection().computed.clip_from_view = lens.get_clip_from_view();
        }
        // Switched off it stays, and nothing is drawn in it: without it the card would have to make all its programs
        // anew, and ground and sky were black for 18 seconds (claude-5, 29 December).
        unspared.set_if_neq(Unspared(!on));
    }
}

#[cfg(test)]
mod depth_tests {
    use super::*;

    #[test]
    fn not_even_the_first_picture_goes_without_its_depth() {
        use bevy::camera::CameraUpdateSystems;
        use bevy::render::{camera::camera_system, texture::ManualTextureViews};
        use bevy::window::{PrimaryWindow, WindowCreated, WindowResized, WindowResolution, WindowScaleFactorChanged};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Image>().init_resource::<ManualTextureViews>();
        app.add_message::<WindowCreated>().add_message::<WindowResized>().add_message::<WindowScaleFactorChanged>();
        app.add_message::<ToGame>().init_resource::<Unspared>().insert_resource(crate::switches::Switches::with(&["depth_first"]));
        app.add_systems(PostUpdate, camera_system.in_set(CameraUpdateSystems));
        depth_goes_first(&mut app);
        app.world_mut().spawn((Window { resolution: WindowResolution::new(1280, 720), ..Default::default() }, PrimaryWindow));
        let camera = app.world_mut().spawn((PlayerCamera::default(), Camera3d::default(), Projection::Perspective(PerspectiveProjection::default()))).id();
        app.update();
        assert!(app.world().get::<DepthPrepass>(camera).is_some());
    }

    #[test]
    fn depth_goes_by_the_switch_until_it_is_said_and_no_eye_is_quite_square() {
        let mut app = App::new();
        app.add_message::<ToGame>().init_resource::<Unspared>().insert_resource(crate::switches::Switches::with(&["depth_first"])).add_systems(Update, depth_first);
        let eye = |aspect_ratio| (PlayerCamera::default(), Camera::default(), Projection::Perspective(PerspectiveProjection { aspect_ratio, ..default() }));
        let (wide, square) = (app.world_mut().spawn(eye(16.0 / 9.0)).id(), app.world_mut().spawn(eye(1.0)).id());
        let has = |app: &App, camera| app.world().get::<DepthPrepass>(camera).is_some();
        app.update();
        assert!(has(&app, wide) && has(&app, square));
        // By this painted_depth.wesl knows a lamp.
        let clip = app.world().get::<Camera>(square).unwrap().computed.clip_from_view;
        assert!(clip.x_axis.x != clip.y_axis.y && (clip.x_axis.x / clip.y_axis.y - 1.0).abs() < 0.003, "{clip}");
        for on in [false, true] {
            app.world_mut().write_message(ToGame::DepthFirst { on });
            app.update();
            app.update();
            assert_eq!((has(&app, wide), has(&app, square), app.world().resource::<Unspared>().0), (true, true, !on));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Down to a crate takes as long as it takes people, at every frame rate, and never goes past.
    #[test]
    fn one_bends_in_half_a_second() {
        for fps in [30.0, 60.0, 240.0] {
            let mut stoop = Stoop::default();
            let way: Vec<f32> = (0..(1.2 * fps) as usize).map(|_| stoop.goes(0.70, 1.0 / fps)).collect();
            let after = |t: f32| way[(t * fps) as usize - 1];
            assert!(after(0.10) < 0.18 && after(0.25) < 0.45, "too fast at {fps}: {} {}", after(0.10), after(0.25));
            assert!(after(0.60) > 0.60 && after(1.1) > 0.69, "too slow at {fps}: {} {}", after(0.60), after(1.1));
            assert!(way.iter().all(|d| *d < 0.705));
        }
    }

    #[test]
    fn who_stands_still_sees_from_one_place_to_the_last_digit() {
        let at = Vec3::new(17.16, 13.28, 34.1);
        assert!((0..1000).all(|k| crate::player::between(at, at, k as f32 / 1000.0) == at));
        assert_eq!(crate::player::between(Vec3::ZERO, Vec3::X, 0.25), Vec3::X * 0.25);
    }

    #[test]
    fn the_view_widens_only_past_a_run_and_never_by_much() {
        assert_eq!((widens(0.0, 8.4, false), widens(8.4, 8.4, false)), (0.0, 0.0));
        assert!(widens(10.0, 8.4, true) >= SLIDE_LEAST && widens(5.0, 8.4, true) >= SLIDE_LEAST);
        assert!(widens(30.0, 8.4, true) == WIDER.0 && WIDER.0.to_degrees() < 7.0 && WALL_TIPS.to_degrees() < 5.0);
        assert_eq!((Sways::of(0.0).0, Sways::of(60.0).0, Sways::default().0), (0.0, 1.0, 1.0));
    }

    #[test]
    fn the_eye_dips_after_a_leap_and_comes_back_the_same_at_any_rate() {
        for (fell, wanted) in [(2.0, 0.0), (5.4, 0.046), (9.0, 0.104), (30.0, DIPS_MOST)] {
            for rate in [30.0, 60.0, 144.0] {
                let (mut dip, mut most) = ((0.0, lands(fell)), 0.0f32);
                for _ in 0..rate as usize {
                    dip = settles(dip, 1.0 / rate);
                    most = most.max(dip.0);
                    assert!(dip.0 > -1e-4, "it swings over");
                }
                assert!((most - wanted).abs() < 0.006, "{most} for {wanted} at {rate}");
                assert!(dip.0 < 1e-3);
            }
        }
    }

    /// In ticks, and drawn between two of them as in the game: with the bend taken from the last tick the eye shook on quick screens.
    #[test]
    fn pulling_oneself_up_the_eye_never_falls() {
        const TICK: f32 = 1.0 / 64.0;
        for (high, takes, rate) in [1.31, 2.1].into_iter().flat_map(|h| [0.45, 0.6].into_iter().flat_map(move |t| [30.0, 60.0, 144.0, 165.0].map(|r| (h, t, r)))) {
            // The feet go as in `Doing::Over`: up to the edge from so far below it, and on a little.
            let feet = |k: f32| {
                let (a, b) = (high * k, high + 0.15 * k);
                a + (b - a) * k
            };
            let at = |tick: f32| (tick * TICK / takes).min(1.0);
            let mut last = 0.0;
            for i in 1..(takes * rate) as usize {
                let ticks = i as f32 / rate / TICK;
                let (now, share) = (ticks.ceil(), 1.0 - (ticks.ceil() - ticks));
                let moves = Moves::pulling(high, at(now), takes);
                let body = feet(at(now - 1.0)).lerp(feet(at(now)), share);
                let eye = body - (EYE_HEIGHT - LOW_EYE) * bends(moves.pulled((1.0 - share) * TICK).unwrap());
                assert!(eye >= last - 5e-4, "{high} m in {takes} s at {rate}: {last} then {eye}, picture {i}");
                last = eye;
            }
        }
        assert!(bends(0.0) == 0.0 && bends(1.0) == 1.0);
    }
}
