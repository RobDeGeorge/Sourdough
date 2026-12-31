//! The course as a run: the clock starts between the first two posts and stops at the bell. It counts for whoever has been over,
//! under and between everything. The last and the best time stand on two boards, one at the start and one at the bell.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::course_lap;
use super::origin::Origin;
use super::painted::{Painted, dressed};
use crate::area::CurrentArea;
use crate::messages::{ToGame, ToUi};
use crate::rings::Touch;
use crate::player::motion::Motion;
use crate::player::{MoveMode, Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// Between these two it starts: x and z, as everything here.
const START: [Vec2; 2] = [Vec2::new(-63.72, 61.52), Vec2::new(-64.28, 58.48)];
const BELL: Vec2 = Vec2::new(-120.08, 70.20);
/// So near the bell's post the shoulder strikes it.
const STRIKES: f32 = 0.85;
/// By this number the engine knows it: no entity has it.
const BELL_ID: u64 = u64::MAX - 60;
/// A line to be crossed the runner's way, from its left end to its right, with the feet between two heights.
#[derive(Debug, Clone, Copy)]
pub(super) struct Gate {
    pub from: Vec2,
    pub to: Vec2,
    pub feet: [f32; 2],
}

const fn gate(from: [f32; 2], to: [f32; 2], least: f32) -> Gate {
    Gate { from: Vec2::from_array(from), to: Vec2::from_array(to), feet: [least, 1000.0] }
}

/// What has to be crossed in between, from post to post, and how high the feet must be at least.
const GATES: [Gate; 6] = [
    gate([-68.63, 62.47], [-69.21, 59.32], 0.0),
    gate([-72.57, 63.18], [-73.14, 60.04], 0.0),
    gate([-81.00, 64.87], [-81.00, 61.31], 0.0),
    gate([-90.26, 66.50], [-90.87, 63.16], 14.6),
    gate([-97.40, 67.80], [-98.00, 64.45], 14.2),
    gate([-113.82, 71.10], [-114.54, 67.16], 0.0),
];

/// The way there is: today's, or the whole lap of note 151 (switch `course_lap`).
#[derive(Resource, Debug)]
pub(super) struct Track {
    gates: Vec<Gate>,
    pub bell: Vec2,
    /// Where the boards stand, and which way whoever reads them comes.
    boards: [(Vec3, Vec3); 2],
    /// Nobody is faster than this, in seconds: a best time below it is from the shorter way.
    least: f32,
}

impl Track {
    pub fn new(lap: bool) -> Self {
        if lap {
            let gates = GATES.into_iter().chain(course_lap::gates()).collect();
            return Self { gates, bell: course_lap::BELL.xz(), boards: [(BOARDS[0], WAY), (course_lap::BOARD, course_lap::HOME.way())], least: 28.0 };
        }
        Self { gates: GATES.to_vec(), bell: BELL, boards: BOARDS.map(|b| (b, WAY)), least: 0.0 }
    }
}

/// Who goes further than this in one picture was put there, in metres; and after so many seconds nobody runs any more.
const PUT: f32 = 4.0;
const LONGEST: f32 = 300.0;

/// Where in the way from `a` to `b` the line is crossed, going the runner's way.
fn crosses(a: Vec2, b: Vec2, (from, to): (Vec2, Vec2)) -> Option<f32> {
    let (go, line) = (b - a, to - from);
    let across = go.perp_dot(line);
    if across < 1e-6 {
        return None;
    }
    let (at, on) = ((from - a).perp_dot(line) / across, (from - a).perp_dot(go) / across);
    (at > 0.0 && at <= 1.0 && (0.0..=1.0).contains(&on)).then_some(at)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Ends {
    /// At the bell, after so many seconds.
    Whole(f32),
    /// At the bell too, but something was left out.
    Short,
}

/// A run while it goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lap {
    secs: f32,
    /// One bit for each gate.
    done: u32,
}

/// One picture further: from `a` to `b`, x, height of the feet and z, in `dt` seconds.
fn goes(track: &Track, lap: &mut Option<Lap>, a: Vec3, b: Vec3, dt: f32) -> Option<Ends> {
    if a.distance(b) > PUT {
        *lap = None;
        return None;
    }
    let (from, to) = (a.xz(), b.xz());
    if let Some(at) = crosses(from, to, (START[0], START[1])) {
        *lap = Some(Lap { secs: dt * (1.0 - at), done: 0 });
        return None;
    }
    let run = lap.as_mut()?;
    for (i, gate) in track.gates.iter().enumerate() {
        let through = crosses(from, to, (gate.from, gate.to)).is_some_and(|at| (gate.feet[0]..=gate.feet[1]).contains(&a.lerp(b, at).y));
        run.done |= (through as u32) << i;
    }
    if let Some(at) = strikes(track.bell, from, to) {
        let secs = run.secs + dt * at;
        let whole = run.done.count_ones() as usize == track.gates.len();
        *lap = None;
        return Some(if whole { Ends::Whole(secs) } else { Ends::Short });
    }
    run.secs += dt;
    if run.secs > LONGEST {
        *lap = None;
    }
    None
}

/// Where in the way from `a` to `b` the bell is reached.
fn strikes(bell: Vec2, a: Vec2, b: Vec2) -> Option<f32> {
    let (was, is) = (a.distance(bell), b.distance(bell));
    (was > STRIKES && is <= STRIKES).then(|| (was - STRIKES) / (was - is))
}

/// Minutes, seconds and hundredths.
fn clock(secs: f32) -> String {
    let all = (secs * 100.0).round() as u32;
    format!("{}:{:02}.{:02}", all / 6000, all / 100 % 60, all % 100)
}

/// The best time so far, and the last run.
#[derive(Resource, Default)]
struct Times {
    lap: Option<Lap>,
    was: Option<Vec3>,
    last: Option<Ends>,
    best: Option<f32>,
    /// The last run was better than all before.
    record: bool,
}

/// What hangs at the end and swings when it is struck.
#[derive(Component)]
pub(super) struct Swings {
    pub hangs: Quat,
    age: f32,
    /// How hard it was struck in this picture, 0 to 1.
    blow: f32,
}

impl Swings {
    pub fn new(hangs: Quat) -> Self {
        Self { hangs, age: f32::MAX, blow: 0.0 }
    }
}

/// How far it has swung out so long after a blow, in radians.
fn swung(age: f32) -> f32 {
    if age > 6.0 { 0.0 } else { 0.55 * (-0.8 * age).exp() * (7.0 * age).sin() }
}

const COLUMNS: usize = 16;
const ROWS: usize = 4;
/// In dots from the top, and how many times as large: its name, the clock, the last time and the best.
const LAID: [(usize, usize); ROWS] = [(1, 1), (12, 2), (30, 1), (39, 1)];
const DEEP: usize = 47;
/// Dots of the picture to a dot of a letter, and dots of a letter's place.
const DOT: usize = 3;
const PLACE: usize = 6;
const RIM: usize = 9;
const SIZE: [usize; 2] = [COLUMNS * PLACE * DOT + 2 * RIM, DEEP * DOT + 2 * RIM];
/// The board itself, in metres, and how high its middle is over the ground.
const WIDE: f32 = 1.08;
const HIGH: f32 = WIDE * SIZE[1] as f32 / SIZE[0] as f32;
const STANDS: f32 = 1.50;
/// Its iron rim, how deep that is, and how far from the middle the posts stand: as in blender/course.py.
const EDGE: f32 = 0.03;
const DEPTH: f32 = 0.05;
const POSTS: f32 = 0.655;
/// Where they stand, and the ground there. Both look towards whoever comes running.
const BOARDS: [Vec3; 2] = [Vec3::new(-65.6, 12.30, 57.4), Vec3::new(-121.9, 7.45, 72.0)];
/// The runner's way.
const WAY: Vec3 = Vec3::new(-0.9839, 0.0, 0.1789);
/// Further off nobody reads it, in metres.
const READ: f32 = 45.0;

/// Seven rows of five dots, the highest bit left.
fn letter(c: char) -> [u8; 7] {
    match c {
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        ':' => [0, 4, 4, 0, 4, 4, 0],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [28, 18, 17, 17, 17, 18, 28],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 17, 25, 21, 19, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'Y' => [17, 17, 17, 10, 4, 4, 4],
        _ => [0; 7],
    }
}

/// Dark glass, gray-green, that glows a little of itself.
const PAPER: [u8; 3] = [22, 36, 33];
const BRIGHT: [u8; 3] = [238, 255, 248];
const PALE: [u8; 3] = [186, 214, 208];
const DIM: [u8; 3] = [156, 204, 194];
const GOLD: [u8; 3] = [246, 194, 96];

type Line = (String, [u8; 3]);

/// What stands on the board. Large is the clock while one runs, and then what one has run.
fn says(times: &Times) -> [Line; ROWS] {
    let row = |what: &str, time: String| format!("{what:<6}{time:>10}");
    let none = || "-:--.--".to_string();
    let last = if let Some(Ends::Whole(secs)) = times.last { clock(secs) } else { none() };
    let (title, large) = match (times.lap, times.last) {
        (Some(lap), _) => (("> COURSE", DIM), (clock(lap.secs), BRIGHT)),
        (None, Some(Ends::Whole(_))) => (if times.record { ("> NEW BEST", GOLD) } else { ("> COURSE", DIM) }, (last.clone(), if times.record { GOLD } else { PALE })),
        (None, Some(Ends::Short)) => (("> LEFT SOME OUT", GOLD), (none(), DIM)),
        (None, None) => (("> COURSE", DIM), (none(), DIM)),
    };
    [(title.0.into(), title.1), large, (row("LAST", last), PALE), (row("BEST", times.best.map_or_else(none, clock)), GOLD)]
}

fn picture(lines: &[Line; ROWS]) -> Vec<u8> {
    let mut dots = PAPER.iter().copied().chain([255]).collect::<Vec<u8>>().repeat(SIZE[0] * SIZE[1]);
    for ((text, colour), (top, size)) in lines.iter().zip(LAID) {
        let (most, wide) = (COLUMNS / size, PLACE * size * DOT);
        // What is large stands in the middle.
        let left = RIM + if size > 1 { (most - text.chars().count().min(most)) * wide / 2 } else { 0 };
        for (column, c) in text.chars().take(most).enumerate() {
            for (down, bits) in letter(c).into_iter().enumerate() {
                for right in (0..5).filter(|r| bits >> (4 - r) & 1 == 1) {
                    let (dot, at) = (DOT * size, [left + column * wide + right * DOT * size, RIM + top * DOT + down * DOT * size]);
                    for (x, y) in (0..dot * dot).map(|i| (at[0] + i % dot, at[1] + i / dot)) {
                        let i = (y * SIZE[0] + x) * 4;
                        dots[i..i + 3].copy_from_slice(colour);
                    }
                }
            }
        }
    }
    dots
}

#[derive(Resource)]
struct Board {
    picture: Handle<Image>,
    look: Handle<StandardMaterial>,
    says: [Line; ROWS],
}

/// Where the frame of each stands: the piece `Course_Board` of the model, two posts with bars between them.
pub(super) fn frames(track: &Track) -> [Transform; 2] {
    track.boards.map(|(foot, way)| Transform::from_translation(foot).with_rotation(Quat::from_rotation_arc(Vec3::X, way.normalize())))
}

/// The screens in both frames, and what is solid of them.
pub(super) fn stand(commands: &mut Commands, track: Track, whole: Entity, area: &CurrentArea, meshes: &mut Assets<Mesh>, looks: &mut Assets<StandardMaterial>, painted: &mut Assets<Painted>, images: &mut Assets<Image>) {
    use avian3d::prelude::{Collider, RigidBody};
    let says = says(&Times::default());
    let size = Extent3d { width: SIZE[0] as u32, height: SIZE[1] as u32, depth_or_array_layers: 1 };
    let picture = images.add(Image::new(size, TextureDimension::D2, picture(&says), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()));
    let look = looks.add(StandardMaterial { base_color_texture: Some(picture.clone()), unlit: true, fog_enabled: false, ..default() });
    let iron = painted.add(dressed("Course_Case", StandardMaterial { base_color: Color::linear_rgb(0.045, 0.050, 0.050), perceptual_roughness: 0.55, ..default() }, area));
    let glass = painted.add(dressed("Glass_Clear", StandardMaterial::default(), area));
    let face = meshes.add(Rectangle::new(WIDE, HIGH));
    let (across, down) = (meshes.add(Cuboid::new(WIDE + 2.0 * EDGE, EDGE, DEPTH)), meshes.add(Cuboid::new(EDGE, HIGH, DEPTH)));
    let back = meshes.add(Cuboid::new(WIDE + 2.0 * EDGE, HIGH + 2.0 * EDGE, 0.02));
    for (foot, way) in track.boards {
        let middle = Transform::from_translation(foot + Vec3::Y * STANDS).looking_to(way, Vec3::Y);
        let near = || (NotShadowCaster, VisibilityRange::abrupt(0.0, READ));
        // It lies a finger deep in its rim, with a pane before it.
        commands.spawn((Name::new("Course_Board_Face"), Mesh3d(face.clone()), MeshMaterial3d(look.clone()), middle * Transform::from_xyz(0.0, 0.0, 0.004), near(), ChildOf(whole)));
        commands.spawn((Name::new("Course_Board_Pane"), GltfMaterialName("Glass_Clear".into()), Mesh3d(face.clone()), MeshMaterial3d(glass.clone()), middle * Transform::from_xyz(0.0, 0.0, 0.012), near(), ChildOf(whole)));
        let solid = Collider::cuboid(WIDE + 0.36, HIGH + 0.24, 0.10);
        commands.spawn((Name::new("Course_Board"), Mesh3d(back.clone()), MeshMaterial3d(iron.clone()), middle * Transform::from_xyz(0.0, 0.0, -0.012), RigidBody::Static, solid, ChildOf(whole)));
        for side in [1.0, -1.0] {
            let up = middle * Transform::from_xyz(0.0, side * (HIGH + EDGE) / 2.0, 0.006);
            let on = middle * Transform::from_xyz(side * (WIDE + EDGE) / 2.0, 0.0, 0.006);
            commands.spawn((Name::new("Course_Board_Rim"), Mesh3d(across.clone()), MeshMaterial3d(iron.clone()), up, ChildOf(whole)));
            commands.spawn((Name::new("Course_Board_Rim"), Mesh3d(down.clone()), MeshMaterial3d(iron.clone()), on, ChildOf(whole)));
            let post = Transform::from_translation(foot + Vec3::Y * 0.85 + middle.rotation * Vec3::X * side * POSTS);
            commands.spawn((Name::new("Course_Board_Post"), post, RigidBody::Static, Collider::cylinder(0.065, 2.4), ChildOf(whole)));
        }
    }
    commands.insert_resource(Board { picture, look, says });
    commands.insert_resource(track);
}

/// From further off nobody reads the board.
const ABOUT: f32 = 60.0;

/// Whether somebody runs, is near the start or the bell, or the bell still swings.
fn matters(track: Res<Track>, origin: Res<Origin>, times: Res<Times>, player: Option<Single<&Motion, With<Player>>>, bells: Query<&Swings>, mut awake: Local<crate::state::Awake>) -> bool {
    let off = origin.here(IVec2::ZERO);
    let near = player.is_some_and(|body| [track.bell, START[0]].iter().any(|at| (body.pos.xz() - off).distance(*at) < ABOUT));
    awake.while_(near || times.lap.is_some() || bells.iter().any(|bell| bell.age <= 7.0))
}

pub struct CourseTimePlugin;

impl Plugin for CourseTimePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Times>()
            .add_systems(Update, remember)
            .add_systems(Update, (run, write, swing).chain().in_set(crate::state::Playing).run_if(resource_exists::<Board>.and_then(resource_exists::<Track>).and_then(matters)))
            .add_systems(OnExit(AppState::Playing), |mut commands: Commands, mut times: ResMut<Times>| {
                (times.lap, times.was) = (None, None);
                commands.remove_resource::<Board>();
                commands.remove_resource::<Track>();
            });
    }
}

fn remember(mut asks: MessageReader<ToGame>, mut times: ResMut<Times>) {
    for ask in asks.read() {
        if let ToGame::CourseBest { secs } = ask {
            times.best = secs.filter(|s| s.is_finite() && *s > 0.0);
        }
    }
}

fn run(
    time: Res<Time>,
    (switches, origin, track): (Res<Switches>, Res<Origin>, Res<Track>),
    mut times: ResMut<Times>,
    player: Single<(&Motion, &MoveMode), With<Player>>,
    mut bells: Query<&mut Swings>,
    mut ui: MessageWriter<ToUi>,
) {
    let (body, mode) = *player;
    let off = origin.here(IVec2::ZERO);
    let here = body.feet() - Vec3::new(off.x, 0.0, off.y);
    let before = times.was.replace(here);
    let Some(before) = before.filter(|_| *mode == MoveMode::Walk && switches.on("course_time")) else {
        times.lap = None;
        return;
    };
    // Far from it all there is nothing to do.
    if times.lap.is_none() && here.xz().distance(track.bell) > 5.0 && here.xz().distance(START[0]) > 8.0 {
        return;
    }
    if before.distance(here) < PUT && strikes(track.bell, before.xz(), here.xz()).is_some() {
        bells.iter_mut().for_each(|mut b| (b.age, b.blow) = (0.0, (body.vel.length() / 8.0).clamp(0.3, 1.0)));
    }
    // The best time of the shorter way is none here.
    if times.best.is_some_and(|best| best < track.least) {
        times.best = None;
    }
    let mut lap = times.lap;
    let ends = goes(&track, &mut lap, before, here, time.delta_secs());
    times.lap = lap;
    if let Some(ends) = ends {
        times.record = false;
        if let Ends::Whole(secs) = ends && times.best.is_none_or(|best| secs < best) {
            (times.best, times.record) = (Some(secs), true);
            ui.write(ToUi::CourseBest { secs });
        }
        times.last = Some(ends);
        info!("course: {ends:?}, best {:?}", times.best);
    }
}

/// The boards, ten times a second while the clock runs and otherwise only when something else is to be read there.
fn write(time: Res<Time>, times: Res<Times>, mut board: ResMut<Board>, mut images: ResMut<Assets<Image>>, mut looks: ResMut<Assets<StandardMaterial>>, mut since: Local<f32>) {
    *since += time.delta_secs();
    if times.lap.is_some() && *since < 0.1 || !times.is_changed() {
        return;
    }
    let now = says(&times);
    if now == board.says {
        return;
    }
    *since = 0.0;
    if let Some(mut image) = images.get_mut(&board.picture) {
        image.data = Some(picture(&now));
    }
    // It is shown the new picture only when it is touched itself.
    _ = looks.get_mut(&board.look);
    board.says = now;
}

fn swing(time: Res<Time>, ear: Single<&Transform, (With<PlayerCamera>, Without<Swings>)>, mut bells: Query<(&mut Swings, &mut Transform, &GlobalTransform)>, mut ui: MessageWriter<ToUi>) {
    for (mut bell, mut at, there) in &mut bells {
        if bell.age > 7.0 {
            continue;
        }
        // Told as long as it rings, so that the sound stays where it hangs.
        ui.write(ToUi::Touch(Touch::bell(BELL_ID, (there.translation() - ear.translation).to_array(), std::mem::take(&mut bell.blow))));
        bell.age += time.delta_secs();
        at.rotation = Quat::from_axis_angle((bell.hangs * Vec3::X).cross(Vec3::Y), -swung(bell.age)) * bell.hangs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs through these places at 8 m/s, so many pictures a second.
    fn runs(places: &[[f32; 3]], rate: f32) -> (Vec<Ends>, Option<Lap>) {
        on(&Track::new(false), places, rate)
    }

    fn on(track: &Track, places: &[[f32; 3]], rate: f32) -> (Vec<Ends>, Option<Lap>) {
        let (mut lap, mut ends) = (None, vec![]);
        let mut at = Vec3::from_array(places[0]);
        for to in &places[1..] {
            let to = Vec3::from_array(*to);
            while at.distance(to) > 1e-3 {
                let next = at.move_towards(to, 8.0 / rate);
                ends.extend(goes(track, &mut lap, at, next, 1.0 / rate));
                at = next;
            }
        }
        (ends, lap)
    }

    const ALL: [[f32; 3]; 7] = [[-60.0, 12.3, 59.3], [-69.0, 12.9, 60.9], [-81.0, 12.3, 63.1], [-90.5, 14.81, 64.8], [-97.7, 14.41, 66.1], [-114.2, 8.0, 69.2], [-121.0, 7.6, 70.4]];

    #[test]
    fn whoever_does_it_all_gets_the_same_time_at_any_rate() {
        let times: Vec<f32> = [30.0, 60.0, 144.0]
            .map(|rate| match runs(&ALL, rate).0[..] {
                [Ends::Whole(secs)] => secs,
                ref other => panic!("{other:?} at {rate}"),
            })
            .to_vec();
        assert!((times[0] - 7.2).abs() < 0.4, "{times:?}");
        assert!(times.iter().all(|t| (t - times[0]).abs() < 0.09), "{times:?}");
    }

    #[test]
    fn beside_it_or_under_the_decks_does_not_count() {
        let mut low = ALL;
        (low[3][1], low[4][1]) = (12.2, 11.5);
        assert_eq!(runs(&low, 60.0).0, [Ends::Short]);
        let beside = [ALL[0], [-66.0, 12.3, 60.4], [-69.0, 12.3, 55.0], [-81.0, 12.3, 55.0], [-114.0, 8.0, 60.0], ALL[6]];
        assert_eq!(runs(&beside, 60.0).0, [Ends::Short]);
    }

    /// The lap of note 151, with the feet as high at each place as one is there.
    const LAP: [[f32; 3]; 25] = [
        [-114.2, 8.0, 69.2], [-122.0, 7.3, 71.3], [-128.0, 7.1, 72.0], [-134.5, 6.4, 70.5], [-141.0, 6.3, 70.0], [-146.5, 6.7, 75.0], [-144.6, 7.5, 81.2],
        [-142.12, 7.9, 82.88], [-139.6, 8.3, 84.6], [-133.5, 13.0, 92.0], [-129.4, 12.7, 93.4], [-117.0, 12.7, 95.0], [-105.5, 13.5, 102.3], [-101.0, 12.35, 98.3],
        [-99.6, 12.3, 98.6], [-97.3, 12.5, 98.36], [-93.2, 14.1, 97.45], [-85.29, 14.9, 95.72], [-81.39, 13.6, 94.86], [-78.0, 12.2, 90.8], [-69.6, 13.2, 89.45],
        [-64.0, 14.81, 86.9], [-67.5, 12.2, 83.0], [-72.5, 13.13, 83.0], [-76.4, 13.31, 83.0],
    ];
    const HOME: [[f32; 3]; 5] = [[-83.0, 12.2, 83.0], [-84.6, 12.2, 81.0], [-81.38, 14.81, 79.18], [-78.0, 12.2, 77.27], [-66.3, 12.2, 70.67]];

    #[test]
    fn the_lap_counts_for_whoever_goes_all_the_way_round() {
        let track = Track::new(true);
        let whole: Vec<[f32; 3]> = ALL[..6].iter().chain(&LAP).chain(&HOME).copied().collect();
        let (ends, lap) = on(&track, &whole, 60.0);
        let [Ends::Whole(secs)] = ends[..] else { panic!("{ends:?}, {lap:?}") };
        assert!((25.0..40.0).contains(&secs), "{secs} s at 8 m/s without a stop");
        // Over the hollow trunk instead of through it.
        let mut over = whole.clone();
        over.iter_mut().filter(|p| p[0] == -142.12).for_each(|p| p[1] = 9.6);
        assert_eq!(on(&track, &over, 60.0).0, [Ends::Short]);
        // Under the gap, on the ground.
        let mut under = whole.clone();
        under.iter_mut().filter(|p| p[0] == -85.29).for_each(|p| p[1] = 11.7);
        assert_eq!(on(&track, &under, 60.0).0, [Ends::Short]);
        // The first part alone and straight across to the bell is no lap.
        let short: Vec<[f32; 3]> = ALL[..4].iter().chain(&HOME[3..]).copied().collect();
        assert_eq!(on(&track, &short, 60.0).0, [Ends::Short]);
    }

    #[test]
    fn nothing_starts_backwards_and_whoever_is_put_away_does_not_run() {
        assert_eq!(runs(&[ALL[1], ALL[0]], 60.0), (vec![], None));
        let mut lap = Some(Lap { secs: 3.0, done: 63 });
        assert_eq!(goes(&Track::new(false), &mut lap, Vec3::ZERO, Vec3::X * 50.0, 0.016), None);
        assert_eq!(lap, None);
    }

    #[test]
    fn the_board_can_be_read() {
        assert_eq!((clock(23.414), clock(59.999), clock(61.5)), ("0:23.41".into(), "1:00.00".into(), "1:01.50".into()));
        let times = Times { last: Some(Ends::Whole(23.4)), best: Some(23.4), record: true, ..default() };
        let short = Times { last: Some(Ends::Short), ..default() };
        for (text, _) in says(&times).iter().chain(&says(&short)) {
            assert!(text.len() <= COLUMNS, "{text}");
        }
        // The large ones fit as well, up to an hour; and nothing lies over the next line or over the rim.
        assert!(clock(3599.0).len() * LAID[1].1 <= COLUMNS);
        assert!(LAID.windows(2).all(|l| l[0].0 + 7 * l[0].1 < l[1].0) && LAID[3].0 + 7 < DEEP);
        for (text, _) in says(&times).iter().chain(&says(&short)) {
            assert!(text.chars().all(|c| c == ' ' || letter(c) != [0; 7]), "a letter is missing in {text}");
        }
        let dots = picture(&says(&times));
        assert_eq!(dots.len(), SIZE[0] * SIZE[1] * 4);
        assert!(dots.chunks(4).filter(|d| d[..3] == GOLD).count() > 500);
    }

    #[test]
    fn a_struck_bell_comes_to_rest() {
        assert!(swung(0.2) > 0.3 && swung(5.9).abs() < 0.01 && swung(100.0) == 0.0);
    }
}
