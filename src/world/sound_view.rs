//! Sound that can be seen: `sound see`. A sound sends out sparks to all sides, so slow that one can follow them; they bounce off
//! what really stands there, fade by what each wall swallows, and the ways that reach the ear light up. They ask the
//! same question of the same walls as the ear does: `Walls` in `real_space.rs`, the rest in the engine (`nature_sound::rays`).
//! `sound room` is an empty place high over the sea with three walls, to try it out: rock, wood and glass.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use nature_sound::rays::{AIR, Heard, Source, Spark, Tracer, World as _};

use super::real_space::{Sounded, Walls};
use crate::world::layers::Layer;
use crate::area::InArea;
use crate::messages::{SoundView, ToGame, ToUi, Waves};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// So many times slower than it is.
const SLOW: f32 = 40.0;
/// A wave is followed for so many seconds of its own time.
const LONG: f32 = 0.24;
/// And so many waves at once.
const MOST: usize = 4;
/// Seconds of its own time that a spark's tail is long, and that a wall glows where it was met.
const TAIL: f32 = 0.0020;
const GLOWS: f32 = 0.007;
/// And that the ear flashes.
const FLASH: f32 = 0.012;

struct Wave {
    id: u64,
    what: &'static str,
    at: Vec3,
    loud: f32,
    /// Seconds of its own time.
    time: f32,
    sparks: Vec<Spark>,
    /// Which three stand side by side, and how far apart neighbours are a metre off.
    skin: Vec<[usize; 3]>,
    apart: f32,
}

#[derive(Resource)]
struct View {
    on: bool,
    only: Option<String>,
    /// Where it is listened from, when not from one's own ears.
    ear: Option<Vec3>,
    waves: Vec<Wave>,
    next: u64,
    tracer: Tracer,
    /// The room with three walls: where its floor's middle is, and how long until it claps again.
    /// What claps again and again: where, and in how many seconds next.
    beat: Option<(Vec3, f32)>,
    room: Option<Vec3>,
    there: bool,
    clap: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { on: false, only: None, ear: None, waves: Vec::new(), next: 0, tracer: Tracer::new(5), beat: None, room: None, there: false, clap: 0.0 }
    }
}

#[derive(Component)]
struct Shown;
#[derive(Component)]
struct Room;

/// When the console's questions about sound are answered.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Asked;

pub struct SoundViewPlugin;

impl Plugin for SoundViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<View>()
            .add_systems(PreUpdate, move_along)
            .add_systems(OnEnter(AppState::Building), |mut view: ResMut<View>| *view = default())
            .add_systems(Update, (asked.in_set(Asked).before(super::real_space::Follows), begin.after(super::real_space::Follows), go_on).chain().after(super::hearing::HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

/// The middle of the numbers has moved, and all this stays where it is in the land.
fn move_along(mut view: ResMut<View>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        view.waves.clear();
        view.tracer.forget();
        let view = &mut *view;
        view.ear.iter_mut().chain(&mut view.room).chain(view.beat.iter_mut().map(|b| &mut b.0)).for_each(|at| *at -= off);
    }
}

/// The empty room stands so high over whoever asks for it, where nothing else is; and from there one sees all of it.
pub const HIGH: f32 = 240.0;
pub const LOOK_FROM: Vec3 = Vec3::new(-7.6, 4.2, -1.2);
pub const LOOK_AT: Vec3 = Vec3::new(3.0, 1.35, 1.5);
const FLOOR: Vec3 = Vec3::new(17.0, 0.2, 12.0);
const WALL: f32 = 5.0;

fn asked(
    time: Res<Time>,
    mut commands: Commands,
    mut asks: MessageReader<ToGame>,
    mut sounds: MessageWriter<Sounded>,
    mut view: ResMut<View>,
    (switches, sight): (Res<Switches>, Res<super::by_ear::Sight>),
    eye: Single<&Transform, With<PlayerCamera>>,
    shown: Query<(), With<Shown>>,
    rooms: Query<Entity, With<Room>>,
    walls: Walls,
    (mut meshes, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    // Slower where it is watched, for a wave takes its time.
    let pause = if view.on { LONG * SLOW + 1.0 } else { 1.5 };
    if let Some((at, wait)) = &mut view.beat {
        *wait -= time.delta_secs();
        if *wait <= 0.0 {
            *wait = pause;
            sounds.write(Sounded { what: "clap", at: *at, loud: 1.0 });
        }
    }
    if let Some(room) = view.room.filter(|_| view.on) {
        view.there |= eye.translation.distance(room) < 30.0;
        // Whoever asked is on the way there; and whoever has been there and left needs it no more.
        if view.there && eye.translation.distance(room) > 60.0 {
            (view.room, view.ear) = (None, None);
        } else {
            view.clap -= time.delta_secs();
            if view.clap <= 0.0 {
                view.clap = LONG * SLOW + 1.5;
                sounds.write(Sounded { what: "clap", at: room + Vec3::new(1.2, 1.5, -2.4), loud: 1.0 });
            }
        }
    }
    for ask in asks.read() {
        let ToGame::Sound(how) = ask else { continue };
        if !switches.on("sound_see") {
            continue;
        }
        match how {
            SoundView::See { only } => (view.on, view.only) = (true, only.clone()),
            // `by_ear.rs`
            SoundView::Sight { .. } | SoundView::Turn => (view.on, view.room, view.ear) = (false, None, None),
            SoundView::Off => {
                let next = view.next;
                *view = View { next, ..default() };
            }
            SoundView::Ear { here } => view.ear = here.then_some(eye.translation),
            SoundView::Beat { here } => view.beat = here.then(|| (eye.translation + eye.forward() * 0.5, 0.3)),
            SoundView::Clap => {
                view.on |= !sight.on;
                // At arm's length in front, short of any wall.
                let ahead = eye.forward();
                let far = walls.ray(eye.translation.to_array(), ahead.to_array(), 1.0).map_or(0.7, |h| (h.distance - 0.2).clamp(0.05, 0.7));
                sounds.write(Sounded { what: "clap", at: eye.translation + ahead * far, loud: 1.0 });
            }
            SoundView::Room { at } => {
                let middle = Vec3::from(*at);
                rooms.iter().for_each(|old| commands.entity(old).despawn());
                build(&mut commands, &mut meshes, &mut paints, middle);
                view.on = true;
                (view.room, view.there) = (Some(middle), false);
                view.ear = Some(middle + Vec3::new(-2.5, 1.6, 2.6));
                view.clap = 2.0;
                view.waves.clear();
                view.tracer.forget();
            }
        }
    }
    if view.on && shown.is_empty() {
        let paint = paints.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, double_sided: true, fog_enabled: false, ..default() });
        let mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
        commands.spawn(((InArea, Layer::Things), Shown, Name::new("Sound_Seen"), Mesh3d(mesh), MeshMaterial3d(paint), Transform::default(), NotShadowCaster, NoFrustumCulling));
    }
}

fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, paints: &mut Assets<StandardMaterial>, middle: Vec3) {
    let mut slab = |name: &'static str, size: Vec3, at: Vec3, colour: Color| {
        let clear = colour.alpha() < 1.0;
        let paint = StandardMaterial { base_color: colour, perceptual_roughness: 0.9, reflectance: 0.2, unlit: true, alpha_mode: if clear { AlphaMode::Blend } else { AlphaMode::Opaque }, fog_enabled: false, ..default() };
        commands.spawn(((InArea, Layer::Things), Room, Name::new(name), Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(paints.add(paint)), Transform::from_translation(middle + at), RigidBody::Static, Collider::cuboid(size.x, size.y, size.z)));
    };
    let (x, z) = (FLOOR.x * 0.5, FLOOR.z * 0.5);
    slab("Test_Stone_Floor", FLOOR, Vec3::Y * -0.1, Color::linear_rgb(0.006, 0.0075, 0.010));
    slab("Test_Stone", Vec3::new(0.3, WALL, FLOOR.z), Vec3::new(x, WALL * 0.5, 0.0), Color::linear_rgb(0.026, 0.028, 0.035));
    slab("Test_Wood", Vec3::new(FLOOR.x, WALL, 0.3), Vec3::new(0.0, WALL * 0.5, -z), Color::linear_rgb(0.050, 0.024, 0.010));
    slab("Test_Glass", Vec3::new(FLOOR.x, WALL, 0.3), Vec3::new(0.0, WALL * 0.5, z), Color::linear_rgba(0.008, 0.045, 0.058, 0.55));
}

/// A new sound sets out.
fn begin(mut sounds: MessageReader<Sounded>, mut own: Local<Vec<Sounded>>, mut view: ResMut<View>, ear: Single<&Transform, With<PlayerCamera>>, mut ui: MessageWriter<ToUi>) {
    own.extend(sounds.read().copied());
    for s in own.iter().filter(|s| s.what == "clap") {
        let (gain, way) = super::hearing::heard(&ear, s.at, 7.0);
        ui.write(ToUi::Knock { stone: false, mass: 1.2, force: 0.9, off: (s.at - ear.translation).to_array(), old: ("knock_light", gain, way) });
    }
    if !view.on {
        own.clear();
        return;
    }
    for s in own.drain(..) {
        if view.only.as_ref().is_some_and(|only| !s.what.contains(only.as_str())) {
            continue;
        }
        // Small ones wait until there is room; a clap makes it.
        if view.waves.len() >= MOST {
            if s.what != "clap" {
                continue;
            }
            view.waves.remove(0);
        }
        // They set out from the corners of a ball of triangles, so each has its neighbours for the skin between them.
        let fine = if s.what == "clap" { 16 } else { 4 + (4.0 * s.loud) as u32 };
        let Ok(ball) = Sphere::new(1.0).mesh().ico(fine) else { continue };
        let Some(ways) = ball.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) else { continue };
        let corners: Vec<usize> = ball.indices().map(|i| i.iter().collect()).unwrap_or_default();
        view.next += 1;
        let id = view.next;
        let sparks = ways.iter().enumerate().map(|(i, way)| Spark::toward(s.at.to_array(), *way, i as u32)).collect();
        view.waves.push(Wave { id, what: s.what, at: s.at, loud: s.loud.clamp(0.05, 1.0), time: 0.0, sparks, skin: corners.as_chunks::<3>().0.to_vec(), apart: (14.5 / ways.len() as f32).sqrt() });
    }
}

/// From loud to soft: nearly white, amber, red, violet, deep blue. `db` is against the sound itself one metre off.
fn colour(db: f32) -> Vec3 {
    const STEPS: [(f32, Vec3); 6] = [
        (0.0, Vec3::new(1.0, 0.90, 0.66)),
        (-14.0, Vec3::new(1.0, 0.52, 0.11)),
        (-24.0, Vec3::new(0.95, 0.17, 0.09)),
        (-33.0, Vec3::new(0.55, 0.09, 0.55)),
        (-44.0, Vec3::new(0.09, 0.14, 0.60)),
        (-62.0, Vec3::new(0.0, 0.01, 0.05)),
    ];
    let next = STEPS.iter().position(|s| db >= s.0).unwrap_or(STEPS.len());
    match next {
        0 => STEPS[0].1,
        n if n == STEPS.len() => STEPS[n - 1].1,
        n => STEPS[n].1.lerp(STEPS[n - 1].1, (db - STEPS[n].0) / (STEPS[n - 1].0 - STEPS[n].0)),
    }
}

fn db(energy: f32, far: f32) -> f32 {
    10.0 * energy.max(1e-9).log10() - 20.0 * far.max(1.0).log10()
}

/// What is drawn: all in one mesh, made anew for every picture.
#[derive(Default)]
struct Lines {
    points: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
    corners: Vec<u32>,
    eye: Vec3,
}

/// A spark at the front of its wave: where, which way it goes, how bright, how often it has turned and off what way of wall.
struct Front {
    at: Vec3,
    way: Vec3,
    colour: Vec3,
    after: usize,
    off: Vec3,
}

/// A letter's strokes on a field two wide and four high: from x y to x y.
fn strokes(letter: char) -> &'static str {
    match letter {
        'A' => "0003 0314 1423 2320 0222",
        'C' => "2414 1403 0301 0110 1020",
        'D' => "0004 0414 1423 2321 2110 1000",
        'G' => "2414 1403 0301 0110 1020 2022 2212",
        'K' => "0004 0224 0220",
        'L' => "0400 0020",
        'O' => "0103 0314 1423 2321 2110 1001",
        'R' => "0004 0414 1423 2312 1202 1220",
        'S' => "2414 1403 0321 2110 1000",
        'W' => "0400 0012 1220 2024",
        _ => "",
    }
}

impl Lines {
    fn four(&mut self, corners: [Vec3; 4], a: Vec3, b: Vec3) {
        let n = self.points.len() as u32;
        self.points.extend(corners.map(|c| c.to_array()));
        self.colours.extend([a, a, b, b].map(|c| c.extend(1.0).to_array()));
        self.corners.extend([n, n + 1, n + 2, n + 2, n + 1, n + 3]);
    }

    /// From dim to bright, always broad side on, never thinner than one can see nor a beam before one's nose.
    fn line(&mut self, from: Vec3, to: Vec3, a: Vec3, b: Vec3, thick: f32) {
        let wide = |p: Vec3| { let d = p.distance(self.eye); thick.min(d * 0.006).max(d * 0.0012) };
        let across = (to - from).cross(self.eye - to).normalize_or_zero();
        let (u, v) = (across * wide(from) * 0.5, across * wide(to));
        self.four([from - u, from + u, to - v, to + v], a, b);
    }

    /// A patch flat on a wall.
    fn patch(&mut self, at: Vec3, out: Vec3, half: f32, colour: Vec3) {
        let (u, v) = out.normalize_or(Vec3::Y).any_orthonormal_pair();
        let at = at + out * 0.012;
        self.four([at - u * half, at - v * half, at + v * half, at + u * half], colour, colour);
    }

    fn ring(&mut self, at: Vec3, half: f32, colour: Vec3) {
        let (u, v) = (self.eye - at).normalize_or(Vec3::Y).any_orthonormal_pair();
        let on = |i: usize| at + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0).x * u * half + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0).y * v * half;
        for i in 0..24 {
            self.line(on(i), on(i + 1), colour, colour, 0.004);
        }
    }

    /// The skin of a wave: between neighbours that still go side by side, brightest where one looks along it, as on a soap
    /// bubble. A wall that scatters sound tears it, a smooth one throws it back whole.
    fn skin(&mut self, front: &[Option<Front>], corners: &[[usize; 3]], widest: f32) {
        let mut whole = vec![0.0f32; front.len()];
        let mut torn = vec![false; front.len()];
        let holds = |t: &[usize; 3]| {
            let [Some(a), Some(b), Some(c)] = t.map(|i| front[i].as_ref()) else { return 0.0 };
            if a.after != b.after || a.after != c.after || a.off.dot(b.off).min(a.off.dot(c.off)) < 0.9 {
                return 0.0;
            }
            let far = a.at.distance(b.at).max(b.at.distance(c.at)).max(c.at.distance(a.at));
            ((1.0 - far / widest) * 2.0).clamp(0.0, 1.0)
        };
        let kept: Vec<f32> = corners.iter().map(holds).collect();
        for (t, k) in corners.iter().zip(&kept) {
            for i in *t {
                torn[i] |= *k <= 0.0;
                whole[i] = whole[i].max(*k);
            }
        }
        let first = self.points.len() as u32;
        for (i, f) in front.iter().enumerate() {
            let (at, colour) = f.as_ref().map_or((Vec3::ZERO, Vec3::ZERO), |f| {
                let along = 1.0 - f.way.dot((self.eye - f.at).normalize_or_zero()).abs();
                (f.at, f.colour * whole[i] * if torn[i] { 0.3 } else { 1.0 } * (0.035 + 0.55 * along.powi(3)))
            });
            self.points.push(at.to_array());
            self.colours.push(colour.extend(1.0).to_array());
        }
        for (t, _) in corners.iter().zip(&kept).filter(|(_, k)| **k > 0.0) {
            self.corners.extend(t.map(|i| first + i as u32));
        }
    }

    /// Words of strokes, as a plotter writes them: from `at`, `along` to the right, so high.
    fn write(&mut self, words: &str, at: Vec3, along: Vec3, high: f32, colour: Vec3) {
        for (n, letter) in words.chars().enumerate() {
            for s in strokes(letter).split_whitespace().map(str::as_bytes) {
                let on = |x: u8, y: u8| at + (along * ((x - b'0') as f32 + n as f32 * 3.1) + Vec3::Y * (y - b'0') as f32) * high * 0.25;
                self.line(on(s[0], s[1]), on(s[2], s[3]), colour, colour, high * 0.05);
            }
        }
    }

    /// The walls of the room, drawn as what they are: boards, joints between stones, panes.
    fn walls(&mut self, room: Vec3) {
        let (x, z) = (FLOOR.x * 0.5 - 0.17, FLOOR.z * 0.5 - 0.17);
        let (stone, wood, glass) = (Vec3::new(0.10, 0.11, 0.14), Vec3::new(0.17, 0.08, 0.03), Vec3::new(0.02, 0.12, 0.15));
        for i in 1..10 {
            let y = i as f32 * WALL / 10.0;
            self.line(room + Vec3::new(-x, y, -z), room + Vec3::new(x, y, -z), wood, wood, 0.01);
            for k in 0..5 {
                let to = -x + ((k as f32 + (i * 37 % 10) as f32 * 0.1) / 5.0) * 2.0 * x;
                self.line(room + Vec3::new(to, y, -z), room + Vec3::new(to, y + WALL / 10.0, -z), wood, wood, 0.01);
            }
        }
        // Stones: courses of uneven height, joints where they please.
        let mut low = 0.0;
        for i in 0..7 {
            let high = (low + 0.55 + (i * 29 % 7) as f32 * 0.06).min(WALL);
            self.line(room + Vec3::new(x, high, -z), room + Vec3::new(x, high, z), stone, stone, 0.01);
            let mut to = -z + 0.4 + (i * 13 % 5) as f32 * 0.2;
            let mut k = i;
            while to < z {
                self.line(room + Vec3::new(x, low, to), room + Vec3::new(x, high, to + 0.06 * (k % 3) as f32 - 0.06), stone, stone, 0.01);
                k += 1;
                to += 0.9 + (k * 17 % 9) as f32 * 0.12;
            }
            low = high;
        }
        for i in 0..=6 {
            let to = -x + i as f32 * 2.0 * x / 6.0;
            self.line(room + Vec3::new(to, 0.0, z), room + Vec3::new(to, WALL, z), glass, glass, 0.03);
            if i < 6 {
                for k in 0..3 {
                    let from = room + Vec3::new(to + 0.7 + k as f32 * 0.22, 3.3, z);
                    self.line(from, from + Vec3::new(0.8, 0.9, 0.0) * (1.0 - k as f32 * 0.2), glass * 0.6, glass * 0.6, 0.01);
                }
            }
        }
        self.write("ROCK", room + Vec3::new(x - 0.05, 3.6, -1.2), Vec3::Z, 0.8, stone * 5.0);
        self.write("WOOD", room + Vec3::new(1.5, 3.6, 0.05 - z), Vec3::X, 0.8, wood * 5.0);
        self.write("GLASS", room + Vec3::new(4.6, 3.6, z - 0.05), Vec3::NEG_X, 0.8, glass * 5.0);
    }

    fn into_mesh(self, mesh: &mut Mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.points);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colours);
        mesh.insert_indices(Indices::U32(self.corners));
    }
}

/// The ways on which the ear hears it: what it bounced off, its energy, and the corners of the way.
fn ways(heard: &Heard, from: Vec3, ear: Vec3) -> Vec<(&'static str, f32, f32, Vec<Vec3>)> {
    let straight = if heard.bent { "round the corner" } else { "straight" };
    let first = (heard.direct.gain[1] > 1e-5).then(|| (straight, heard.direct));
    first
        .into_iter()
        .chain(heard.echoes.iter().map(|(a, name)| (*name, *a)))
        .map(|(name, a)| {
            let way = if name == "straight" { vec![from, ear] } else { vec![from, a.over.into(), ear] };
            (name, a.delay, 20.0 * a.gain[1].max(1e-6).log10(), way)
        })
        .collect()
}

fn go_on(
    time: Res<Time>,
    walls: Walls,
    mut view: ResMut<View>,
    eye: Single<&Transform, With<PlayerCamera>>,
    shown: Query<&Mesh3d, With<Shown>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut was, mut cost): (Local<bool>, Local<(f32, u32)>),
    mut ui: MessageWriter<ToUi>,
) {
    if !view.on {
        if std::mem::take(&mut *was) {
            ui.write(ToUi::Waves(None));
            for mesh in &shown {
                if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
                    Lines::default().into_mesh(&mut mesh);
                }
            }
        }
        return;
    }
    *was = true;
    let began = std::time::Instant::now();
    let dt = time.delta_secs().min(0.05);
    let view = &mut *view;
    let ear = view.ear.unwrap_or(eye.translation);
    let sources: Vec<Source> = view.waves.iter().map(|w| Source { id: w.id, at: w.at.to_array() }).collect();
    view.tracer.listen(&walls, ear.to_array(), &sources, 200, dt);

    let mut lines = Lines { eye: eye.translation, ..default() };
    for wave in &mut view.waves {
        wave.time += dt / SLOW;
        let now = wave.time;
        // It is let out gently, and goes gently.
        let fade = ((LONG - now) / 0.02).clamp(0.0, 1.0);
        let mut front = Vec::with_capacity(wave.sparks.len());
        for spark in &mut wave.sparks {
            spark.follow(&walls, now);
            let after = spark.turns.partition_point(|t| t.time < now).max(1);
            let mut head = None;
            for (from, to, left) in spark.between(now - TAIL, now) {
                let c = colour(db(left[1], now * AIR)) * fade * (0.35 + 0.65 * wave.loud);
                let (from, to) = (Vec3::from(from), Vec3::from(to));
                lines.line(from, to, c * 0.1, c * 1.7, 0.012);
                if to != from {
                    let off = spark.turns[after - 1].met.map_or(Vec3::Y, |m| m.1.into());
                    head = Some(Front { at: to, way: (to - from).normalize_or(Vec3::Y), colour: c, after, off });
                }
            }
            front.push(head.filter(|_| spark.turns.last().is_some_and(|t| t.time >= now)));
            // The wall glows where it was met: more, the more of it stays there.
            for (i, turn) in spark.turns.iter().enumerate().skip(1).rev().take(3) {
                let (Some((_, out)), age) = (turn.met, now - turn.time) else { continue };
                if !(0.0..GLOWS).contains(&age) {
                    continue;
                }
                let came = spark.turns[i - 1].left[1];
                // Big and bright where the wall throws most of it back, small where it keeps it.
                let back = (turn.left[1] / came.max(1e-6)).clamp(0.0, 1.0);
                let old = age / GLOWS;
                let c = colour(db(came, turn.time * AIR)) * (1.0 - old).powi(2) * (0.15 + 0.85 * back * back) * fade * (0.35 + 0.65 * wave.loud);
                lines.patch(turn.at.into(), out.into(), (0.05 + 0.13 * back * back) * (0.6 + old), c);
            }
        }
        lines.skin(&front, &wave.skin, 0.05 + now * AIR * wave.apart * 2.4);
        // The ways to the ear: a thin thread as far as it has come, and a flash when it is there.
        let Some(heard) = view.tracer.heard(wave.id) else { continue };
        // One's own clap is right before one's nose: only what comes back is drawn.
        let own = wave.at.distance(eye.translation) < 2.5;
        for (name, delay, loud, way) in ways(heard, wave.at, ear) {
            if own && name == "straight" {
                continue;
            }
            let c = colour(loud + 14.0) * fade;
            let since = now - delay;
            let glow = if since > 0.0 { (0.18 + 0.82 * (1.0 - since / 0.02).max(0.0)).max(0.0) } else { 0.22 };
            let mut gone = now * AIR;
            for w in way.windows(2) {
                let far = w[0].distance(w[1]);
                let part = (gone / far.max(1e-3)).clamp(0.0, 1.0);
                if part > 0.0 {
                    lines.line(w[0], w[0].lerp(w[1], part), c * glow, c * glow, 0.007);
                }
                // What will reach the ear runs along it, brighter than all the rest.
                if part > 0.0 && part < 1.0 {
                    let head = w[0].lerp(w[1], part);
                    lines.line(head - (w[1] - w[0]) / far * far.min(0.7) * part.min(1.0), head, Vec3::ZERO, Vec3::new(3.0, 2.8, 2.2) * fade, 0.045);
                }
                gone -= far;
            }
            // It is there: the ear flashes in the moment its bar lights up in the window.
            if (0.0..FLASH).contains(&since) && view.ear.is_some() {
                let (old, bright) = (since / FLASH, (1.0 - since / FLASH).powi(2) * fade);
                let white = Vec3::new(1.0, 0.92, 0.75) * bright * 3.0;
                lines.ring(ear, 0.16 + 0.7 * old, white);
                let (u, v) = (eye.translation - ear).normalize_or(Vec3::Y).any_orthonormal_pair();
                for i in 0..12 {
                    let on = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.0);
                    let ray = u * on.x + v * on.y;
                    lines.line(ear + ray * (0.2 + 0.7 * old), ear + ray * (0.45 + 0.75 * old), white, white * 0.2, 0.012);
                }
            }
        }
        if !own {
            lines.ring(wave.at, 0.05, Vec3::new(1.0, 0.8, 0.5) * fade);
        }
    }
    if view.ear.is_some() {
        lines.ring(ear, 0.13, Vec3::new(0.25, 0.75, 0.85));
        lines.ring(ear, 0.05, Vec3::new(0.25, 0.75, 0.85));
    }
    // A thin net on the floor of the empty room says how far a metre is.
    if let Some(room) = view.room {
        let (x, z) = (FLOOR.x as i32 / 2, FLOOR.z as i32 / 2);
        let dim = Vec3::new(0.030, 0.052, 0.062);
        for i in -x..=x {
            let at = room + Vec3::new(i as f32, 0.01, 0.0);
            lines.line(at - Vec3::Z * z as f32, at + Vec3::Z * z as f32, dim, dim, 0.004);
        }
        for i in -z..=z {
            let at = room + Vec3::new(0.0, 0.01, i as f32);
            lines.line(at - Vec3::X * FLOOR.x * 0.5, at + Vec3::X * FLOOR.x * 0.5, dim, dim, 0.004);
        }
        lines.walls(room);
        // The upper edges of the three walls.
        let (x, z, up) = (FLOOR.x * 0.5 - 0.15, FLOOR.z * 0.5 - 0.15, WALL);
        let edge = dim * 4.0;
        for (a, b) in [((-x, -z), (x, -z)), ((x, -z), (x, z)), ((x, z), (-x, z))] {
            for y in [0.02, up] {
                lines.line(room + Vec3::new(a.0, y, a.1), room + Vec3::new(b.0, y, b.1), edge, edge, 0.012);
            }
        }
        for (x, z) in [(-x, -z), (x, -z), (x, z), (-x, z)] {
            lines.line(room + Vec3::new(x, 0.0, z), room + Vec3::new(x, up, z), edge, edge, 0.012);
        }
    }
    for mesh in &shown {
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            std::mem::take(&mut lines).into_mesh(&mut mesh);
        }
    }

    // The window beside it follows the newest one.
    let tail = view.tracer.room();
    if let Some((wave, heard)) = view.waves.last().and_then(|w| Some((w, view.tracer.heard(w.id)?))) {
        let mut rows: Vec<_> = ways(heard, wave.at, ear).into_iter().map(|(name, delay, loud, _)| (name, delay * 1000.0, loud)).collect();
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        ui.write(ToUi::Waves(Some(Waves { what: wave.what, far: wave.at.distance(ear), now: wave.time * 1000.0, slow: SLOW, rows, decay: tail.decay, tail: 20.0 * tail.level[1].max(1e-5).log10(), open: tail.open })));
    }
    view.waves.retain(|w| w.time < LONG);
    cost.0 += began.elapsed().as_secs_f32() * 1000.0;
    cost.1 += 1;
    if cost.1 == 120 {
        debug!("sound see: {:.2} ms a picture, {} waves", cost.0 / 120.0, view.waves.len());
        *cost = (0.0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Neighbours share their sparks: a ball without a seam has as many corners as this, and its skin no holes.
    #[test]
    fn the_skin_has_no_seams() {
        let ball = Sphere::new(1.0).mesh().ico(16).unwrap();
        let points = ball.count_vertices();
        let faces = ball.indices().unwrap().len() / 3;
        assert_eq!(points, faces / 2 + 2);
    }

    #[test]
    fn softer_is_darker() {
        let bright = |db: f32| colour(db).element_sum();
        assert!((0..60).all(|i| bright(4.0 - i as f32) >= bright(3.0 - i as f32)), "every step down must be darker");
        assert!(bright(-80.0) < 0.1);
    }
}
