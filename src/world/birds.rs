//! Gulls. They glide in wide turns, beat their wings to climb back, settle on
//! posts and sand, and leave when somebody walks up. They look ahead and steer
//! round whatever is there (`airspace.rs`), and are never let into anything.
//! The whole flock is one mesh, posed afresh each frame. Modelled on
//! reference/gull.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::airspace::Airspace;
use super::day::Now;
use super::hearing::heard;
use super::merge::moves;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use super::tide::Tide;
use super::wind::wind_at;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;

const SPEED: f32 = 7.5;
/// Nearer than this, a sitting bird leaves.
const TOO_NEAR: f32 = 4.5;
const BEATS: f32 = 2.9;
/// The room they like on every side, and the least they ever have. A wing is 0.72.
const ROOM: f32 = 3.2;
const LEAST: f32 = 1.7;
/// How far ahead they look.
const AHEAD: f32 = 24.0;
/// Radians a second: in an easy turn, and when something is in the way.
const EASY: f32 = 0.55;
const SHARP: f32 = 1.5;
/// How far out from its perch a bird lines up to land, and how high.
const LINE_UP: Vec2 = Vec2::new(5.5, 2.4);

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Fly,
    /// On its way to where it lines up.
    Near(usize, Vec3),
    Land(usize),
    Sit(usize),
    /// Off a perch, along a way that was looked over, to where there is room.
    Rise(Vec3),
}

struct Gull {
    mood: Mood,
    at: Vec3,
    vel: Vec3,
    /// Which way it faces when sitting, radians about up.
    yaw: f32,
    bank: f32,
    /// 0 wings out, 1 folded and standing.
    fold: f32,
    beat: f32,
    effort: f32,
    /// Seconds more of beating, then of doing the same thing.
    work: f32,
    bored: f32,
    head: f32,
    /// Which circle it flies: how far its middle is from the flock's, how wide,
    /// how high, which way round, and seconds until it picks another.
    off: Vec2,
    ring: f32,
    height: f32,
    way: f32,
    stay: f32,
    turn: f32,
    speed: f32,
    /// A way round something, and how long to hold to it.
    round: Option<Vec3>,
    hold: f32,
}

impl Gull {
    fn new(mood: Mood, at: Vec3) -> Self {
        Self {
            mood, at, vel: Vec3::ZERO, yaw: 0.0, bank: 0.0, fold: 0.0, beat: 0.0, effort: 0.0, work: 0.0, bored: 0.0, head: 0.0,
            off: Vec2::ZERO, ring: 20.0, height: 4.0, way: 1.0, stay: 0.0, turn: 0.0, speed: SPEED, round: None, hold: 0.0,
        }
    }

    fn pick_circle(&mut self, luck: [f32; 6]) {
        self.off = Vec2::new((luck[0] - 0.5) * 56.0, (luck[1] - 0.5) * 34.0);
        self.ring = 9.0 + 19.0 * luck[2];
        self.height = 11.0 * luck[3] * luck[3];
        self.way = if luck[4] < 0.6 { 1.0 } else { -1.0 };
        self.stay = 22.0 + 50.0 * luck[5];
    }

    /// A step of flight towards `want`, round what is in the way. `high` is
    /// where it likes to be, if it minds. `hurry` allows sharper turns.
    fn fly(&mut self, air: &Air, want: Vec3, high: Option<f32>, hurry: bool, wind: Vec3, dt: f32) {
        let heading = self.vel.with_y(0.0).normalize_or(Vec3::X);
        let here = air.gap(self.at);
        // In a tight place, less room will do, or nothing would be free.
        let room = ROOM.min(here * 0.85).max(LEAST);
        self.hold -= dt;
        if self.hold < 0.0 {
            self.hold = 0.12;
            let now = self.vel.normalize_or(heading);
            let wished = want.with_y(want.y.clamp(-0.4, 0.4)).normalize_or(now);
            let open = |way: Vec3| air.free(self.at, way, room, AHEAD);
            // Whatever is wanted, what counts is what it is flying at.
            if open(now) >= AHEAD && open(wished) >= AHEAD * 0.6 {
                self.round = None;
            } else {
                let mut best = (f32::MIN, now);
                for aside in [0.0, 0.3, -0.3, 0.65, -0.65, 1.05, -1.05, 1.6, -1.6, 2.4, -2.4] {
                    for up in [0.0, 0.3, -0.25] {
                        let way = (Quat::from_rotation_y(aside) * heading + Vec3::Y * up).normalize();
                        // Hold to the way chosen before, or it dithers.
                        let same = self.round.map_or(0.0, |r| r.dot(way) * 0.5);
                        let score = open(way) / AHEAD * 2.4 + wished.dot(way) * 0.7 + same - f32::abs(aside) * 0.12;
                        if score > best.0 {
                            best = (score, way);
                        }
                    }
                }
                self.round = Some(best.1);
            }
        }
        let aim = self.round.unwrap_or(want);
        let flat = aim.with_y(0.0).normalize_or(heading);
        let off = heading.cross(flat).y.atan2(heading.dot(flat));
        let most = if hurry || self.round.is_some() { SHARP } else { EASY };
        // It rolls into a turn and out again; the bank is what that turn needs.
        let turn = (off * 1.6).clamp(-most, most);
        self.turn += (turn - self.turn) * (1.0 - (-3.5 * dt).exp());
        let heading = Quat::from_rotation_y(self.turn * dt) * heading;
        self.bank = -(self.speed * self.turn / 9.8).atan();

        // Glides sink; beating climbs.
        if high.is_some_and(|h| self.at.y < h - 1.5) && self.work < 0.0 {
            self.work = 1.6 + 2.6 * (self.beat * 0.159).fract();
        }
        let mut climb = if self.work > 0.0 { 1.5 } else { -0.45 };
        if let Some(h) = high.filter(|h| self.at.y > h + 7.0) {
            climb = -(0.45 + (self.at.y - h - 7.0) * 0.12).min(1.8);
        }
        if high.is_none() || self.round.is_some_and(|r| r.y.abs() > 0.1) {
            climb = (aim.y * self.speed).clamp(-2.2, 2.4);
            if climb > 0.2 {
                self.work = self.work.max(0.4);
            }
        }
        let rise = self.vel.y + (climb - self.vel.y) * (1.0 - (-1.8 * dt).exp());
        // Down is fast, up is slow.
        let speed = if hurry { SPEED * 0.72 } else { (SPEED - rise * 0.9).clamp(6.0, 10.0) };
        self.speed += (speed - self.speed) * (1.0 - (-0.9 * dt).exp());
        self.vel = heading * self.speed + Vec3::Y * rise;
        self.go(air, self.vel + wind, dt);
    }

    /// Moves, but never nearer to anything than `LEAST`; from a tighter place
    /// than that, only outwards.
    fn go(&mut self, air: &Air, vel: Vec3, dt: f32) {
        let here = air.gap(self.at);
        let mut to = self.at + vel * dt;
        let least = LEAST.min(here);
        if air.gap(to) < least {
            let out = air.outward(self.at);
            let into = vel.dot(out).min(0.0);
            // Slide along it, and a little away.
            to = self.at + (vel - out * into + out * 0.6) * dt;
            self.vel -= out * self.vel.dot(out).min(0.0) * (1.0 - (-6.0 * dt).exp());
            if air.gap(to) < least - 0.002 {
                to = self.at + out * dt * 2.0;
                if air.gap(to) < here {
                    to = self.at;
                }
            }
        }
        self.at = to;
    }
}

/// The room there is, and the sea under it, which rises and falls.
struct Air<'a> {
    space: &'a Airspace,
    sea: f32,
}

impl Air<'_> {
    fn gap(&self, p: Vec3) -> f32 {
        self.space.gap(p).min(p.y - self.sea)
    }

    fn outward(&self, p: Vec3) -> Vec3 {
        if p.y - self.sea < self.space.gap(p) { Vec3::Y } else { self.space.outward(p) }
    }

    fn free(&self, from: Vec3, way: Vec3, room: f32, most: f32) -> f32 {
        let dry = if way.y < -1e-3 { ((from.y - self.sea - room) / -way.y).max(0.0) } else { most };
        self.space.free(from, way, room, most).min(dry)
    }
}

#[derive(Resource, Default)]
struct Flock {
    gulls: Vec<Gull>,
    over: Vec3,
    perches: Vec<Vec3>,
    settled: bool,
    room: Airspace,
    mesh: Handle<Mesh>,
    luck: u32,
    next_cry: f32,
}

impl Flock {
    fn roll(&mut self) -> f32 {
        self.luck = self.luck.wrapping_add(1);
        pseudo_rand(self.luck.wrapping_mul(131))
    }
}

pub struct BirdsPlugin;

impl Plugin for BirdsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Flock>()
            .add_systems(OnEnter(AppState::Building), hatch)
            .add_systems(OnExit(AppState::Building), survey)
            .add_systems(Update, (live, draw).chain().run_if(in_state(AppState::Playing)));
    }
}

fn hatch(
    mut commands: Commands,
    mut flock: ResMut<Flock>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
) {
    *flock = Flock { luck: 11, next_cry: 4.0, ..default() };
    let Some(def) = &area.def.gulls else { return };
    flock.over = def.over.into();
    flock.perches = def.perches.iter().map(|p| Vec3::from(*p)).collect();
    for i in 0..def.count {
        let r: [f32; 6] = std::array::from_fn(|_| flock.roll());
        let circle: [f32; 6] = std::array::from_fn(|_| flock.roll());
        // About a third begin at rest.
        let sits = i % 3 == 0 && i / 3 < flock.perches.len();
        let mut g = Gull::new(if sits { Mood::Sit(i / 3) } else { Mood::Fly }, Vec3::ZERO);
        g.pick_circle(circle);
        let turn = r[0] * std::f32::consts::TAU;
        g.at = if sits { flock.perches[i / 3] } else { flock.over + Vec3::new(g.off.x + turn.cos() * g.ring, g.height, g.off.y + turn.sin() * g.ring) };
        g.vel = Vec3::new(-turn.sin(), 0.0, turn.cos()) * SPEED * g.way;
        g.yaw = r[4] * std::f32::consts::TAU;
        g.fold = if sits { 1.0 } else { 0.0 };
        g.beat = r[5] * 6.0;
        g.bored = 15.0 + 50.0 * r[4];
        flock.gulls.push(g);
    }
    flock.mesh = meshes.add(posed(&[]));
    commands.spawn((
        (InArea, Layer::Animals),
        (NoFrustumCulling, NoAutoAabb),
        Mesh3d(flock.mesh.clone()),
        MeshMaterial3d(painted.add(Painted {
            base: StandardMaterial {
                fog_enabled: false,
                cull_mode: None,
                double_sided: true,
                perceptual_roughness: 0.85,
                reflectance: 0.2,
                ..default()
            },
            extension: PaintedLight::new(&area, Kind::Plain),
        })),
        Transform::default(),
    ));
}

/// Everything that is drawn and stays put, leaves and glass as well as rock.
fn survey(
    mut flock: ResMut<Flock>,
    area: Res<CurrentArea>,
    drawn: Query<(&Mesh3d, &GlobalTransform, Option<&ChildOf>), With<MeshMaterial3d<Painted>>>,
    names: Query<&Name>,
    meshes: Res<Assets<Mesh>>,
) {
    if flock.gulls.is_empty() {
        return;
    }
    let began = bevy::platform::time::Instant::now();
    let over = flock.over.with_y(0.0);
    let mut room = Airspace::new(over + Vec3::new(-70.0, -4.0, -70.0), over + Vec3::new(70.0, 52.0, 70.0));
    let mut ground = false;
    for (mesh, at, parent) in &drawn {
        if parent.and_then(|p| names.get(p.parent()).ok()).is_some_and(|n| moves(&area, n)) {
            continue;
        }
        let Some(triangles) = meshes.get(&mesh.0).and_then(|m| m.triangles().ok()) else { continue };
        ground |= parent.and_then(|p| names.get(p.parent()).ok()).is_some_and(|n| n.as_str() == "Ground");
        for t in triangles {
            room.mark_triangle(t.vertices.map(|p| at.transform_point(p)));
        }
    }
    // Only its unseen copy, the one that throws shadows, still has its triangles: `edges.rs`.
    if !ground {
        warn!("the gulls did not find the ground, and may fly through it");
    }
    room.finish();
    for g in &mut flock.gulls {
        // Whoever begins inside something begins above it.
        while g.mood == Mood::Fly && room.gap(g.at) < ROOM && g.at.y < 45.0 {
            g.at.y += 1.0;
        }
    }
    flock.room = room;
    info!("gulls looked round in {} ms", began.elapsed().as_millis());
}

/// Twelve ways round, the one against the wind first.
fn compass(wind: Vec3) -> impl Iterator<Item = Vec3> {
    let start = (-wind.with_y(0.0)).normalize_or(Vec3::X);
    (0..12).map(move |i| Quat::from_rotation_y(((i + 1) / 2) as f32 * if i % 2 == 0 { 0.5236 } else { -0.5236 }) * start)
}

fn live(
    time: Res<Time>,
    mut flock: ResMut<Flock>,
    eye: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    tide: Res<Tide>,
    now: Option<Res<Now>>,
    mut ui: MessageWriter<ToUi>,
) {
    let dark = now.map_or(0.0, |n| n.dark());
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs().min(0.05));
    let flock = &mut *flock;
    if flock.gulls.is_empty() {
        return;
    }
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    if !flock.settled {
        // Perches are given roughly; stand on whatever is really there.
        flock.settled = true;
        for i in 0..flock.perches.len() {
            let from = flock.perches[i] + Vec3::Y * 1.0;
            if let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, 6.0, true, &solid) {
                flock.perches[i] = from - Vec3::Y * hit.distance;
            }
        }
        for g in &mut flock.gulls {
            if let Mood::Sit(p) = g.mood {
                g.at = flock.perches[p];
            }
        }
    }

    let mut promised: Vec<usize> = flock.gulls.iter().filter_map(|g| match g.mood {
        Mood::Sit(p) | Mood::Land(p) | Mood::Near(p, _) => Some(p),
        Mood::Fly | Mood::Rise(_) => None,
    }).collect();
    let places: Vec<Vec3> = flock.gulls.iter().map(|g| g.at).collect();
    // The middle of their circles wanders too.
    let over = flock.over + Vec3::new((t * 0.031).sin() * 7.0, 0.0, (t * 0.023).cos() * 7.0);
    let mut cry = None;
    // From just over a perch to the air beside it, with nothing between.
    let clear = |from: Vec3, to: Vec3| {
        Dir3::new(to - from).is_ok_and(|way| space.cast_ray(from, way, from.distance(to), true, &solid).is_none())
    };

    // The best way off a perch: open air beyond, and away from whoever came.
    let way_off = |air: &Air, at: Vec3, away: Vec3| {
        let from = at + Vec3::Y * 0.35;
        // With no good way out, straight up, as far as that is open.
        let up = [4.0, 3.0, 2.0, 1.2].into_iter().find(|h| clear(from, at + Vec3::Y * (h + 0.4))).unwrap_or(0.6);
        let side = |way: Vec3| Vec3::new(-way.z, 0.0, way.x) * 0.6;
        compass(wind_at(at, t))
            .map(|way| (way, from + way * LINE_UP.x + Vec3::Y * LINE_UP.y))
            // Room for both wings as well.
            .filter(|(way, out)| air.gap(*out) > LEAST && clear(from, *out) && clear(from + side(*way), *out + side(*way)) && clear(from - side(*way), *out - side(*way)))
            .map(|(way, out)| (air.free(out, way, LEAST, 14.0) / 7.0 + way.dot(away) * 1.2, out))
            .fold((f32::MIN, at + Vec3::Y * up), |a, b| if b.0 > a.0 { b } else { a })
            .1
    };

    for i in 0..flock.gulls.len() {
        let luck: [f32; 6] = std::array::from_fn(|_| flock.roll());
        let perches = &flock.perches;
        let air = Air { space: &flock.room, sea: tide.height };
        let g = &mut flock.gulls[i];
        let wind = wind_at(g.at, t) * 0.35;
        g.bored -= dt;
        g.work -= dt;
        g.stay -= dt;
        // Nobody likes a face in the way, or another gull's wing.
        let mut shy = Vec3::ZERO;
        for (j, other) in places.iter().enumerate() {
            let gap = g.at - *other;
            if j != i && gap.length_squared() < 12.0 {
                shy += gap.normalize_or(Vec3::X) * 0.8;
            }
        }
        let gap = g.at - eye.translation;
        if gap.length_squared() < 36.0 {
            shy += gap.normalize_or(Vec3::Y) * 1.6;
        }
        match g.mood {
            Mood::Sit(_) => {
                g.vel = Vec3::ZERO;
                g.bank = 0.0;
                g.work = 0.0;
                // Looks about in quick turns, then holds still.
                if luck[0] < dt * 0.6 {
                    g.head = (luck[1] - 0.5) * 2.2;
                }
                if luck[2] < dt * 0.05 {
                    g.yaw += (luck[1] - 0.5) * 1.6;
                }
                let scared = eye.translation.distance(g.at) < TOO_NEAR;
                if scared || g.bored < 0.0 {
                    let away = if scared { (g.at - eye.translation).with_y(0.0).normalize_or(Vec3::X) } else { Vec3::ZERO };
                    g.mood = Mood::Rise(way_off(&air, g.at, away));
                    g.speed = 1.0;
                    g.turn = 0.0;
                    g.round = None;
                    g.work = 3.5;
                    g.bored = 30.0 + 60.0 * luck[1];
                    if scared {
                        cry = Some(i);
                    }
                }
            }
            Mood::Near(p, line_up) => {
                let gap = line_up - g.at;
                if gap.length() < 3.2 {
                    g.mood = Mood::Land(p);
                    g.bored = 0.0;
                } else if g.bored < -30.0 || eye.translation.distance(perches[p]) < TOO_NEAR + 2.0 {
                    g.mood = Mood::Fly;
                    g.bored = 20.0;
                }
                g.fly(&air, gap.normalize_or_zero() + shy, None, gap.length() < 22.0, wind, dt);
            }
            Mood::Land(p) => {
                let gap = perches[p] - g.at;
                let flat = gap.with_y(0.0).length();
                // Come in from above, slower and slower.
                let aim = gap + Vec3::Y * (flat * 0.30).min(3.0);
                let want = aim.normalize_or_zero() * (gap.length() * 0.9).clamp(0.9, SPEED);
                g.vel += (want - g.vel) * (1.0 - (-2.2 * dt).exp());
                g.speed = g.vel.length();
                g.turn = 0.0;
                g.round = None;
                g.bank *= (-3.0 * dt).exp();
                if flat < 7.0 {
                    g.work = 0.3;
                }
                // The way in was looked over from the perch; this is for what has moved since.
                let blocked = gap.length() > 0.9 && !clear(g.at + Vec3::Y * 0.1, g.at + Vec3::Y * 0.1 + g.vel.normalize_or(Vec3::Y) * 0.8);
                if gap.length() < 0.12 {
                    g.at = perches[p];
                    g.yaw = g.vel.x.atan2(g.vel.z);
                    g.mood = Mood::Sit(p);
                    g.bored = 25.0 + 70.0 * luck[0];
                    g.head = 0.0;
                } else if blocked || eye.translation.distance(perches[p]) < TOO_NEAR + 2.0 || g.bored < -12.0 {
                    g.mood = Mood::Rise(way_off(&air, g.at, Vec3::ZERO));
                    g.work = 2.5;
                    g.bored = 20.0;
                } else {
                    g.at += g.vel * dt;
                }
            }
            Mood::Rise(to) => {
                let gap = to - g.at;
                g.work = g.work.max(1.5);
                g.speed = (g.speed + 5.0 * dt).min(SPEED * 0.8);
                // Bends into the line quickly, or it would stray from what was looked over.
                let want = gap.normalize_or(Vec3::Y) * g.speed;
                g.vel = want + (g.vel - want) * (-9.0 * dt).exp();
                if gap.length() < 0.4 || g.at.distance(to) > 9.0 {
                    g.mood = Mood::Fly;
                } else {
                    g.at += g.vel * dt;
                }
            }
            Mood::Fly => {
                if g.stay < 0.0 {
                    g.pick_circle(luck);
                }
                let out = (g.at - over).with_y(0.0) - Vec3::new(g.off.x, 0.0, g.off.y);
                let round = Vec3::new(-out.z, 0.0, out.x).normalize_or(Vec3::X) * g.way;
                let want = round - out.normalize_or_zero() * ((out.length() - g.ring) * 0.09).clamp(-1.6, 1.6);
                g.fly(&air, want + shy, Some(over.y + g.height), false, wind, dt);
                if g.bored < 0.0 {
                    g.bored = 12.0 + 30.0 * luck[1];
                    let free = (0..perches.len()).map(|k| (k + i) % perches.len()).find_map(|k| {
                        if promised.contains(&k) || eye.translation.distance(perches[k]) < TOO_NEAR + 5.0 {
                            return None;
                        }
                        let from = perches[k] + Vec3::Y * 0.35;
                        // It lands against the wind, if there is a way in from there.
                        compass(-wind).map(|way| from + way * LINE_UP.x + Vec3::Y * LINE_UP.y).find(|p| air.gap(*p) > LEAST + 0.3 && clear(from, *p)).map(|p| (k, p))
                    });
                    if let Some((k, line_up)) = free {
                        promised.push(k);
                        g.mood = Mood::Near(k, line_up);
                        g.bored = 0.0;
                    }
                }
            }
        }
        if !matches!(g.mood, Mood::Sit(_)) {
            g.yaw = g.vel.x.atan2(g.vel.z);
            g.head *= (-3.0 * dt).exp();
        }
        let near_perch = match g.mood {
            Mood::Sit(_) => 1.0,
            Mood::Land(p) => (1.0 - g.at.distance(perches[p]) / 0.8).clamp(0.0, 0.6),
            _ => 0.0,
        };
        g.fold += (near_perch - g.fold) * (1.0 - (-5.0 * dt).exp());
        let trying = if g.work > 0.0 { 1.0 } else { 0.0 };
        g.effort += (trying - g.effort) * (1.0 - (-3.0 * dt).exp());
        g.beat = (g.beat + dt * BEATS * std::f32::consts::TAU * (0.25 + 0.75 * g.effort)) % std::f32::consts::TAU;
    }

    flock.next_cry -= dt;
    if flock.next_cry < 0.0 {
        flock.next_cry = (5.0 + 16.0 * flock.roll()) * (1.0 + 5.0 * dark);
        let pick = (flock.roll() * flock.gulls.len() as f32) as usize;
        cry = cry.or(Some(pick.min(flock.gulls.len() - 1)));
    }
    if let Some(g) = cry.map(|i| &flock.gulls[i]) {
        let (gain, way) = heard(&eye, g.at, 16.0);
        // By night only now and then, and sleepily.
        ui.write(ToUi::Sound { what: "gull", gain: gain * (0.8 - 0.6 * dark), way });
    }
}

fn draw(flock: Res<Flock>, mut meshes: ResMut<Assets<Mesh>>) {
    let _watch = super::survey::watch("birds");
    if flock.gulls.is_empty() {
        return;
    }
    if let Some(mut mesh) = meshes.get_mut(&flock.mesh) {
        *mesh = posed(&flock.gulls);
    }
}

const WHITE: Vec3 = Vec3::new(0.66, 0.645, 0.63);
const GREY: Vec3 = Vec3::new(0.235, 0.245, 0.27);
const BLACK: Vec3 = Vec3::new(0.018, 0.018, 0.020);
const BILL: Vec3 = Vec3::new(0.62, 0.33, 0.025);
const SPOT: Vec3 = Vec3::new(0.55, 0.06, 0.02);
const LEG: Vec3 = Vec3::new(0.46, 0.23, 0.20);

/// Rings from tail to face: forward, up, half width, half height. Flying about
/// the middle of the body, then standing with the feet at zero.
const BODY: [[[f32; 4]; 2]; 9] = [
    [[-0.205, 0.004, 0.022, 0.012], [-0.215, 0.105, 0.022, 0.014]],
    [[-0.150, 0.000, 0.046, 0.034], [-0.160, 0.122, 0.046, 0.036]],
    [[-0.070, -0.006, 0.066, 0.058], [-0.080, 0.142, 0.068, 0.062]],
    [[0.020, -0.010, 0.072, 0.068], [0.010, 0.162, 0.077, 0.074]],
    [[0.100, -0.004, 0.062, 0.062], [0.075, 0.200, 0.066, 0.070]],
    [[0.158, 0.008, 0.045, 0.046], [0.108, 0.262, 0.044, 0.050]],
    [[0.200, 0.018, 0.041, 0.041], [0.126, 0.314, 0.041, 0.042]],
    [[0.238, 0.020, 0.034, 0.034], [0.160, 0.326, 0.034, 0.034]],
    [[0.262, 0.014, 0.014, 0.014], [0.188, 0.316, 0.014, 0.014]],
];
const SIDES: usize = 8;

/// Along the wing, spread: out, leading edge, chord. Folded: the upper edge
/// (forward, up, out), then the lower one.
const WING: [([f32; 3], [f32; 3], [f32; 3]); 5] = [
    ([0.045, 0.095, 0.190], [0.095, 0.232, 0.040], [0.080, 0.165, 0.074]),
    ([0.190, 0.140, 0.180], [0.010, 0.238, 0.034], [0.000, 0.140, 0.082]),
    ([0.340, 0.155, 0.150], [-0.090, 0.206, 0.030], [-0.100, 0.118, 0.068]),
    ([0.540, 0.080, 0.105], [-0.200, 0.158, 0.018], [-0.200, 0.108, 0.040]),
    ([0.720, -0.060, 0.012], [-0.335, 0.120, 0.006], [-0.330, 0.106, 0.012]),
];

fn posed(gulls: &[Gull]) -> Mesh {
    let (mut at, mut colors, mut indices): (Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>) = default();
    for g in gulls {
        let nose_up = if g.fold > 0.5 { 0.0 } else { (g.vel.y / SPEED).atan() * 0.6 };
        let turn = Quat::from_rotation_y(g.yaw) * Quat::from_rotation_x(-nose_up) * Quat::from_rotation_z(g.bank * (1.0 - g.fold));
        // Local axes: x to the left wing, y up, z ahead.
        let bob = -g.beat.sin() * 0.022 * g.effort * (1.0 - g.fold);
        let mut put = |p: Vec3, c: Vec3| {
            at.push((g.at + turn * (p + Vec3::Y * bob)).to_array());
            colors.push(c.extend(1.0).to_array());
            at.len() as u32 - 1
        };
        let mix = |pair: &[[f32; 4]; 2]| Vec4::from(pair[0]).lerp(Vec4::from(pair[1]), g.fold);

        let neck = mix(&BODY[5]);
        let neck = Vec3::new(0.0, neck.y, neck.x);
        let look = Quat::from_rotation_y(g.head * g.fold);
        let mut last: Option<u32> = None;
        for (i, pair) in BODY.iter().enumerate() {
            let s = mix(pair);
            let before = mix(&BODY[i.max(1) - 1]);
            let after = mix(&BODY[(i + 1).min(BODY.len() - 1)]);
            let along = Vec3::new(0.0, after.y - before.y, after.x - before.x).normalize_or(Vec3::Z);
            let up = along.cross(Vec3::X).normalize_or(Vec3::Y);
            let first = {
                let mut first = 0;
                for k in 0..SIDES {
                    let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
                    let mut p = Vec3::new(a.cos() * s.z, s.y, s.x) + up * a.sin() * s.w;
                    if i > 5 {
                        p = neck + look * (p - neck);
                    }
                    // Light comes back up off the sea on to a flying bird.
                    let lit = 1.0 + 0.7 * (-a.sin()).max(0.0) * (1.0 - g.fold);
                    let n = put(p, if i == BODY.len() - 1 { BILL } else { WHITE * lit });
                    if k == 0 {
                        first = n;
                    }
                }
                first
            };
            if let Some(last) = last {
                for k in 0..SIDES as u32 {
                    let n = (k + 1) % SIDES as u32;
                    indices.extend([last + k, first + k, last + n, last + n, first + k, first + n]);
                }
            }
            last = Some(first);
        }
        // Bill: a wedge with the red spot under its tip.
        let face = mix(&BODY[8]);
        let bill = |up: f32, ahead: f32, side: f32| neck + look * (Vec3::new(side, face.y + up, face.x + ahead) - neck);
        let ring = last.unwrap_or(0);
        let hook = put(bill(-0.010, 0.050, 0.0), BILL);
        let spot = put(bill(-0.013, 0.030, 0.0), SPOT);
        for k in 0..SIDES as u32 {
            let tip = if (5..7).contains(&k) { spot } else { hook };
            indices.extend([ring + k, tip, ring + (k + 1) % SIDES as u32]);
        }
        indices.extend([ring + 5, hook, spot, spot, hook, ring + 7]);
        // Eyes: small dark beads.
        let brow = mix(&BODY[7]);
        for side in [-1.0, 1.0] {
            let c = Vec3::new(side * (brow.z + 0.001), brow.y + 0.010, brow.x + 0.002);
            let bead = [(0.0, 0.006), (0.006, 0.0), (0.0, -0.006), (-0.006, 0.0)].map(|(y, z)| put(neck + look * (c + Vec3::new(0.0, y, z) - neck), BLACK));
            indices.extend([bead[0], bead[1], bead[2], bead[0], bead[2], bead[3]]);
        }
        // Tail: a fan, narrower when folded.
        let root = mix(&BODY[0]);
        let wide = 0.075 - 0.045 * g.fold;
        let tail = [
            put(Vec3::new(-0.022, root.y, root.x + 0.03), WHITE),
            put(Vec3::new(0.022, root.y, root.x + 0.03), WHITE),
            put(Vec3::new(wide, root.y - 0.006, root.x - 0.095), WHITE),
            put(Vec3::new(0.0, root.y - 0.002, root.x - 0.110), WHITE),
            put(Vec3::new(-wide, root.y - 0.006, root.x - 0.095), WHITE),
        ];
        indices.extend([tail[0], tail[1], tail[3], tail[1], tail[2], tail[3], tail[0], tail[3], tail[4]]);

        // Wings: the arm rises first, and the hand follows through.
        let amp = 0.10 + 0.90 * g.effort;
        let arm = 0.20 + 0.52 * amp * g.beat.sin() * (0.15 + 0.85 * g.effort);
        let hand = -0.34 + 0.55 * amp * (g.beat - 1.0).sin() * (0.15 + 0.85 * g.effort);
        for side in [-1.0, 1.0] {
            let mut rows = [[0u32; 4]; 5];
            for (k, (spread, upper, lower)) in WING.iter().enumerate() {
                let bent = |reach: f32| {
                    let elbow = 0.32;
                    let inner = reach.min(elbow);
                    let outer = (reach - elbow).max(0.0);
                    (inner * arm.cos() + outer * (arm + hand).cos(), inner * arm.sin() + outer * (arm + hand).sin())
                };
                let (x, y) = bent(spread[0]);
                let lead = Vec3::new(x * side, y + 0.030, spread[1]);
                let trail = Vec3::new(x * side, y + 0.018, spread[1] - spread[2]);
                let fold = |p: &[f32; 3]| Vec3::new(p[2] * side, p[1], p[0]);
                let lead = lead.lerp(fold(upper), g.fold);
                let trail = trail.lerp(fold(lower), g.fold);
                let top = match k {
                    0..=2 => GREY,
                    3 => GREY * 0.45,
                    _ => BLACK,
                };
                // A white hem along the back edge, and a white belly to the wing.
                let hem = if k < 3 { WHITE * 0.85 } else { top };
                let under = if k < 4 { WHITE * 1.5 } else { BLACK };
                let gap = Vec3::Y * -0.007 * (1.0 - g.fold);
                rows[k] = [
                    put(lead, top),
                    // Folded, the wing wraps round the side of the body.
                    put(lead.lerp(trail, 0.86 - 0.36 * g.fold) + Vec3::X * side * [0.024, 0.030, 0.024, 0.008, 0.0][k] * g.fold, top),
                    put(trail, hem),
                    put(lead.lerp(trail, 0.5) + gap * 2.0 - Vec3::X * side * 0.02 * g.fold, under),
                ];
            }
            for pair in rows.windows(2) {
                let [a, b] = [pair[0], pair[1]];
                for (p, q) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
                    let quad = [a[p], b[p], a[q], a[q], b[p], b[q]];
                    if side > 0.0 {
                        indices.extend(quad);
                    } else {
                        indices.extend([quad[0], quad[2], quad[1], quad[3], quad[5], quad[4]]);
                    }
                }
            }
        }
        if g.fold > 0.15 {
            for side in [-1.0f32, 1.0] {
                let x = side * 0.026;
                let hip = 0.115;
                for (a, b, w) in [
                    (Vec3::new(x, hip, 0.005), Vec3::new(x, 0.004, 0.012), 0.006),
                    (Vec3::new(x, 0.006, 0.0), Vec3::new(x * 1.2, 0.004, 0.060), 0.016),
                ] {
                    let across = if w > 0.01 { Vec3::X } else { Vec3::new(1.0, 0.0, 1.0).normalize() };
                    let other = if w > 0.01 { Vec3::X } else { Vec3::new(1.0, 0.0, -1.0).normalize() };
                    for way in [across, other] {
                        let q = [put(a - way * w * 0.7, LEG), put(a + way * w * 0.7, LEG), put(b + way * w, LEG), put(b - way * w, LEG)];
                        indices.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
                    }
                }
            }
        }
    }
    if at.is_empty() {
        at = vec![[0.0, -500.0, 0.0], [0.0, -500.1, 0.0], [0.1, -500.0, 0.0]];
        colors = vec![[0.0; 4]; 3];
        indices = vec![0, 1, 2];
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shore with a cliff, a tower taller than they like to fly, and trees.
    /// Twenty minutes of nine gulls: none may ever touch anything.
    #[test]
    fn they_never_fly_into_anything() {
        let tower = |p: Vec3| if p.y < 31.0 { p.xz().distance(Vec2::new(14.0, 12.0)) - 3.2 } else { p.distance(Vec3::new(14.0, 31.0, 12.0)) - 3.2 };
        let cliff = |p: Vec3| {
            let q = (p - Vec3::new(-25.0, 4.0, 14.0)).abs() - Vec3::new(16.0, 14.0, 10.0);
            q.max(Vec3::ZERO).length() + q.max_element().min(0.0)
        };
        let trees: Vec<Vec3> = (0..24).map(|i| Vec3::new(pseudo_rand(i) * 100.0 - 50.0, 3.0 + 14.0 * pseudo_rand(i + 50), pseudo_rand(i + 90) * 60.0 - 40.0)).collect();
        let ground = |p: Vec3| p.y - (p.z + 5.0).max(0.0) * 0.15;
        let near = |p: Vec3| trees.iter().map(|t| p.distance(*t) - 2.5).fold(tower(p).min(cliff(p)).min(ground(p)), f32::min);
        let over = Vec3::new(0.0, 13.0, -16.0);
        let mut room = Airspace::new(over + Vec3::new(-70.0, -17.0, -70.0), over + Vec3::new(70.0, 39.0, 70.0));
        for x in 0..280 {
            for y in 0..112 {
                for z in 0..280 {
                    let p = over + Vec3::new(x as f32 * 0.5 - 70.0, y as f32 * 0.5 - 17.0, z as f32 * 0.5 - 70.0);
                    if near(p).abs() < 0.3 {
                        room.mark(p);
                    }
                }
            }
        }
        room.finish();
        let air = Air { space: &room, sea: 0.0 };
        let mut luck = 1;
        let mut roll = || std::array::from_fn(|_| { luck += 1; pseudo_rand(luck * 131) });
        let (mut least, mut way, mut quick) = (f32::MAX, 0.0, 0.0f32);
        let dt = 1.0 / 60.0;
        for i in 0..9 {
            let mut g = Gull::new(Mood::Fly, over + Vec3::new(i as f32 * 5.0 - 20.0, 9.0, -14.0));
            g.vel = Vec3::X * SPEED;
            for _ in 0..20 * 60 * 60 {
                g.stay -= dt;
                g.work -= dt;
                if g.stay < 0.0 {
                    g.pick_circle(roll());
                }
                let out = (g.at - over).with_y(0.0) - Vec3::new(g.off.x, 0.0, g.off.y);
                let round = Vec3::new(-out.z, 0.0, out.x).normalize_or(Vec3::X) * g.way;
                let want = round - out.normalize_or_zero() * ((out.length() - g.ring) * 0.09).clamp(-1.6, 1.6);
                let was = g.at;
                g.fly(&air, want, Some(over.y + g.height), false, Vec3::new(0.3, 0.0, 0.1), dt);
                least = least.min(near(g.at)).min(g.at.y);
                way += g.at.distance(was);
                quick = quick.max(g.at.distance(was) / dt);
            }
        }
        let speed = way / (9.0 * 20.0 * 60.0);
        println!("nearest {least:.2} m, mean speed {speed:.2}, fastest {quick:.2}");
        assert!(least > 0.72, "a wing touched something: {least}");
        assert!(speed > 6.0, "they hang in the air: {speed}");
        assert!(quick < 12.0, "one jumped: {quick}");
    }
}
