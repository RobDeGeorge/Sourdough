//! Gulls. They glide in wide turns, beat their wings to climb back, settle on
//! posts and sand, and leave when somebody walks up. The whole flock is one
//! mesh, posed afresh each frame. Modelled on reference/gull.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::day::Now;
use super::hearing::heard;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use super::wind::wind_at;
use crate::area::{CurrentArea, InArea};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;

const SPEED: f32 = 7.5;
/// Nearer than this, a sitting bird leaves.
const TOO_NEAR: f32 = 4.5;
const BEATS: f32 = 2.9;

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Fly,
    Land(usize),
    Sit(usize),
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
    ring: f32,
    height: f32,
    way: f32,
}

#[derive(Resource, Default)]
struct Flock {
    gulls: Vec<Gull>,
    over: Vec3,
    perches: Vec<Vec3>,
    settled: bool,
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
        let turn = r[0] * std::f32::consts::TAU;
        let ring = 12.0 + 16.0 * r[1];
        let height = r[2] * 9.0;
        // About a third begin at rest.
        let sits = i % 3 == 0 && i / 3 < flock.perches.len();
        let way = if r[3] < 0.7 { 1.0 } else { -1.0 };
        let at = if sits { flock.perches[i / 3] } else { flock.over + Vec3::new(turn.cos() * ring, height, turn.sin() * ring) };
        flock.gulls.push(Gull {
            mood: if sits { Mood::Sit(i / 3) } else { Mood::Fly },
            at,
            vel: Vec3::new(-turn.sin(), 0.0, turn.cos()) * SPEED * way,
            yaw: r[4] * std::f32::consts::TAU,
            bank: 0.0,
            fold: if sits { 1.0 } else { 0.0 },
            beat: r[5] * 6.0,
            effort: 0.0,
            work: 0.0,
            bored: 15.0 + 50.0 * r[4],
            head: 0.0,
            ring,
            height,
            way,
        });
    }
    flock.mesh = meshes.add(posed(&[]));
    commands.spawn((
        InArea,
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

fn live(
    time: Res<Time>,
    mut flock: ResMut<Flock>,
    eye: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    now: Option<Res<Now>>,
    mut ui: MessageWriter<ToUi>,
) {
    let dark = now.map_or(0.0, |n| n.dark());
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs().min(0.05));
    let flock = &mut *flock;
    if flock.gulls.is_empty() {
        return;
    }
    if !flock.settled {
        // Perches are given roughly; stand on whatever is really there.
        flock.settled = true;
        for i in 0..flock.perches.len() {
            let from = flock.perches[i] + Vec3::Y * 1.0;
            if let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, 6.0, true, &SpatialQueryFilter::from_mask(LayerMask::DEFAULT)) {
                flock.perches[i] = from - Vec3::Y * hit.distance;
            }
        }
        for g in &mut flock.gulls {
            if let Mood::Sit(p) = g.mood {
                g.at = flock.perches[p];
            }
        }
    }

    let taken: Vec<usize> = flock.gulls.iter().filter_map(|g| match g.mood {
        Mood::Sit(p) | Mood::Land(p) => Some(p),
        Mood::Fly => None,
    }).collect();
    let places: Vec<Vec3> = flock.gulls.iter().map(|g| g.at).collect();
    // The middle of their circle wanders too.
    let over = flock.over + Vec3::new((t * 0.031).sin() * 7.0, 0.0, (t * 0.023).cos() * 7.0);
    let mut cry = None;
    let mut promised = taken;

    for i in 0..flock.gulls.len() {
        let luck: [f32; 3] = std::array::from_fn(|_| flock.roll());
        let perches = &flock.perches;
        let g = &mut flock.gulls[i];
        g.bored -= dt;
        g.work -= dt;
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
                    let away = (g.at - eye.translation).with_y(0.0).normalize_or(Vec3::X);
                    g.vel = (away + Vec3::Y * 0.7) * 4.0;
                    g.mood = Mood::Fly;
                    g.work = 3.5;
                    g.bored = 30.0 + 60.0 * luck[1];
                    if scared {
                        cry = Some(i);
                    }
                }
            }
            Mood::Land(p) => {
                let gap = perches[p] - g.at;
                let flat = gap.with_y(0.0).length();
                // Come in from above, slower and slower.
                let aim = gap + Vec3::Y * (flat * 0.30).min(3.0);
                let want = aim.normalize_or_zero() * (gap.length() * 0.9).clamp(0.9, SPEED);
                g.vel += (want - g.vel) * (1.0 - (-2.2 * dt).exp());
                if flat < 7.0 {
                    g.work = 0.3;
                }
                if gap.length() < 0.12 {
                    g.at = perches[p];
                    g.yaw = g.vel.x.atan2(g.vel.z);
                    g.mood = Mood::Sit(p);
                    g.bored = 25.0 + 70.0 * luck[0];
                    g.head = 0.0;
                } else if eye.translation.distance(perches[p]) < TOO_NEAR + 2.0 || g.bored < -40.0 {
                    g.mood = Mood::Fly;
                    g.bored = 20.0;
                }
            }
            Mood::Fly => {
                let out = (g.at - over).with_y(0.0);
                let round = Vec3::new(-out.z, 0.0, out.x).normalize_or(Vec3::X) * g.way;
                let mut want = round - out.normalize_or_zero() * ((out.length() - g.ring) * 0.09).clamp(-0.9, 0.9);
                for (j, other) in places.iter().enumerate() {
                    let gap = g.at - *other;
                    if j != i && gap.length_squared() < 12.0 {
                        want += gap.normalize_or(Vec3::X) * 0.8;
                    }
                }
                let heading = g.vel.with_y(0.0).normalize_or(Vec3::X);
                let want = want.with_y(0.0).normalize_or(heading);
                let off = heading.cross(want).y.atan2(heading.dot(want));
                let turn = off.clamp(-0.65, 0.65);
                let heading = Quat::from_rotation_y(turn * dt) * heading;
                g.bank += (-turn * 0.95 - g.bank) * (1.0 - (-2.5 * dt).exp());
                // Glides sink; beating climbs; and the wind lifts a little.
                let low = over.y + g.height;
                if g.at.y < low - 1.5 && g.work < 0.0 {
                    g.work = 1.6 + 2.6 * luck[0];
                }
                let climb = if g.work > 0.0 { 1.5 } else { -0.45 };
                let rise = g.vel.y + (climb - g.vel.y) * (1.0 - (-1.3 * dt).exp());
                g.vel = heading * SPEED + Vec3::Y * rise;
                if g.bored < 0.0 {
                    g.bored = 12.0 + 30.0 * luck[1];
                    let free = (0..perches.len()).map(|k| (k + i) % perches.len().max(1)).find(|k| {
                        !promised.contains(k) && eye.translation.distance(perches[*k]) > TOO_NEAR + 5.0
                    });
                    if let Some(p) = free {
                        promised.push(p);
                        g.mood = Mood::Land(p);
                        g.bored = 0.0;
                    }
                }
            }
        }
        if !matches!(g.mood, Mood::Sit(_)) {
            g.at += (g.vel + wind_at(g.at, t) * 0.35) * dt;
            g.yaw = g.vel.x.atan2(g.vel.z);
            g.head *= (-3.0 * dt).exp();
        }
        let near_perch = match g.mood {
            Mood::Sit(_) => 1.0,
            Mood::Land(p) => (1.0 - g.at.distance(perches[p]) / 0.8).clamp(0.0, 0.6),
            Mood::Fly => 0.0,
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
