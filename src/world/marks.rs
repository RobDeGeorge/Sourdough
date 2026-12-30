//! Where the owner left a note, a stake of driftwood stands with a strip of old
//! sailcloth tied to it, until the note is settled. The page knows the notes and
//! says where they are; it also shows the words to whoever comes close.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use super::water::Sea;
use super::wind::wind_at;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::messages::{Mark, ToGame};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;

/// Ahead of where the writer stood, so nobody lands on it who goes back there.
const AHEAD: f32 = 1.0;
const TALL: f32 = 0.82;
/// Cloth further off than this hangs still: each that stirs is built anew.
const STIRS: f32 = 14.0;
/// So many stir in one picture; where more are in sight they take turns.
const AT_ONCE: usize = 2;
const FOLDS: usize = 9;

#[derive(Resource, Default)]
struct Wanted(Option<Vec<Mark>>);

#[derive(Component)]
struct Stake;

/// The end of the strip that is tied, and what makes each hang its own way.
#[derive(Component)]
struct Strip {
    knot: Vec3,
    seed: u32,
}

pub struct MarksPlugin;

impl Plugin for MarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wanted>().add_systems(Update, (listen, (plant, flutter).chain().run_if(in_state(AppState::Playing))).chain());
    }
}

fn listen(mut requests: MessageReader<ToGame>, mut wanted: ResMut<Wanted>) {
    for request in requests.read() {
        if let ToGame::Marks { at } = request {
            wanted.0 = Some(at.clone());
        }
    }
}

fn plant(
    mut commands: Commands,
    mut wanted: ResMut<Wanted>,
    old: Query<Entity, With<Stake>>,
    player: Query<Entity, With<Player>>,
    space: SpatialQuery,
    area: Res<CurrentArea>,
    water: Sea,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    if wanted.0.is_none() {
        return;
    }
    let marks = wanted.0.take().unwrap_or_default();
    old.iter().for_each(|e| commands.entity(e).despawn());
    if marks.is_empty() {
        return;
    }
    let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities(player.iter());
    let wood = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, ..default() },
        extension: PaintedLight::new(&area, Kind::Drift),
    });
    let cloth = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, base_color: Color::linear_rgb(0.30, 0.060, 0.040), perceptual_roughness: 0.95, reflectance: 0.15, cull_mode: None, double_sided: true, ..default() },
        extension: PaintedLight::new(&area, Kind::Plain),
    });
    for mark in marks {
        let eye = Vec3::from(mark.pos);
        let way = (Vec3::from(mark.target) - eye).with_y(0.0).normalize_or(Vec3::X);
        // Short of whatever stands in front.
        let ahead = Dir3::new(way).ok().and_then(|d| space.cast_ray(eye, d, AHEAD + 0.3, true, &filter)).map_or(AHEAD, |h| (h.distance - 0.3).max(0.0));
        let from = eye + way * ahead;
        let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, 60.0, true, &filter) else { continue };
        let foot = from - Vec3::Y * hit.distance;
        // Written over deep water: there is nothing to stand it in.
        if water.here(foot).is_some_and(|(_, level)| foot.y < level - 0.4) {
            continue;
        }
        let r = |i: u32| pseudo_rand(mark.id.wrapping_mul(73).wrapping_add(i));
        let lean = Quat::from_euler(EulerRot::YXZ, r(0) * std::f32::consts::TAU, 0.05 + 0.10 * r(1), 0.0);
        let shape = stake(mark.id);
        let knot = foot + lean * shape.1;
        commands.spawn(((InArea, Layer::Things), Stake, Mesh3d(meshes.add(shape.0)), MeshMaterial3d(wood.clone()), Transform::from_translation(foot).with_rotation(lean)));
        commands.spawn((
            (InArea, Layer::Things),
            Stake,
            Strip { knot, seed: mark.id },
            NotShadowCaster,
            Mesh3d(meshes.add(strip(knot, mark.id, 0.0))),
            MeshMaterial3d(cloth.clone()),
            Transform::from_translation(knot),
        ));
    }
}

fn flutter(
    time: Res<Time>,
    eye: Query<&Transform, With<PlayerCamera>>,
    strips: Query<(&Strip, &Mesh3d, &ViewVisibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut turn: Local<usize>,
) {
    let Ok(eye) = eye.single() else { return };
    let stir: Vec<_> = strips.iter().filter(|(s, _, seen)| seen.get() && s.knot.distance_squared(eye.translation) < STIRS * STIRS).collect();
    for i in 0..stir.len().min(AT_ONCE) {
        let (s, mesh, _) = stir[(*turn + i) % stir.len()];
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            *mesh = strip(s.knot, s.seed, time.elapsed_secs_wrapped());
        }
    }
    *turn = turn.wrapping_add(AT_ONCE);
}

/// A branch the sea has had: crooked, thicker at the foot, snapped off at the
/// top. Also where the cloth is tied.
fn stake(seed: u32) -> (Mesh, Vec3) {
    let r = |i: u32| pseudo_rand(seed.wrapping_mul(131).wrapping_add(i));
    const RINGS: usize = 13;
    const SIDES: usize = 9;
    let tall = TALL * (0.88 + 0.24 * r(1));
    let middle = |t: f32| {
        let bend = |a: f32, b: f32| (t * 3.1 + a * 6.3).sin() * 0.018 + (t * 7.3 + b * 6.3).sin() * 0.007 - (a * 6.3).sin() * 0.018 - (b * 6.3).sin() * 0.007;
        Vec3::new(bend(r(2), r(3)), t * tall, bend(r(4), r(5)))
    };
    let (mut at, mut colors, mut indices) = (Vec::<Vec3>::new(), Vec::new(), Vec::new());
    for i in 0..RINGS {
        // Some of it is under the ground.
        let t = -0.12 + 1.12 * i as f32 / (RINGS - 1) as f32;
        // A knot swells it where a twig once grew.
        let knot = (-((t - 0.35 - 0.3 * r(6)) / 0.05).powi(2)).exp();
        let thick = 0.023 - 0.009 * t.max(0.0) + 0.005 * knot;
        for k in 0..SIDES {
            let turn = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            let lumpy = 1.0 + 0.16 * (turn * 2.0 + r(7) * 6.0 + t * 2.0).sin() + 0.10 * (turn * 3.0 + r(8) * 6.0 - t * 5.0).sin();
            let across = Vec2::from_angle(turn) * thick * lumpy;
            // Snapped, not sawn: the top is all splinters.
            let torn = if i == RINGS - 1 { (r(20 + k as u32) - 0.35) * 0.07 } else { 0.0 };
            at.push(middle(t) + Vec3::new(across.x, torn, across.y));
            colors.push([across.x + 0.5, across.y + 0.5, (t + 0.2 + r(9)) * tall / 8.0, 1.0]);
        }
    }
    for i in 0..RINGS - 1 {
        for k in 0..SIDES {
            let [a, b] = [k, (k + 1) % SIDES].map(|k| (i * SIDES + k) as u32);
            let up = SIDES as u32;
            indices.extend([a, a + up, b, b, a + up, b + up]);
        }
    }
    at.push(middle(0.96));
    colors.push([0.5, 0.5, 0.1, 1.0]);
    let (top, heart) = (((RINGS - 1) * SIDES) as u32, at.len() as u32 - 1);
    (0..SIDES as u32).for_each(|k| indices.extend([top + k, heart, top + (k + 1) % SIDES as u32]));
    (mesh_of(at, Some(colors), indices), middle(0.84))
}

/// Tied round the wood, then hanging, and lifted by the wind.
fn strip(knot: Vec3, seed: u32, t: f32) -> Mesh {
    let r = |i: u32| pseudo_rand(seed.wrapping_mul(57).wrapping_add(i));
    let (mut at, mut indices) = (Vec::new(), Vec::new());
    // Two turns of it round the stake.
    const ROUND: usize = 12;
    for i in 0..=ROUND * 2 {
        let turn = i as f32 / ROUND as f32 * std::f32::consts::TAU;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * (0.019 + 0.0025 * (turn * 1.7).sin().abs());
        let y = -0.010 + 0.010 * i as f32 / ROUND as f32;
        at.extend([out + Vec3::Y * (y - 0.011), out * 1.06 + Vec3::Y * (y + 0.011)]);
    }
    ribbon(&mut indices, 0, ROUND * 2);
    // Two loose ends, one longer.
    for (end, long) in [(0u32, 0.40 + 0.12 * r(1)), (1, 0.24 + 0.09 * r(2))] {
        let wind = wind_at(knot, t);
        let blown = wind.with_y(0.0);
        let side = blown.cross(Vec3::Y).normalize_or(Vec3::Z);
        let (first, piece) = (at.len(), long / FOLDS as f32);
        let mut p = blown.normalize_or(Vec3::X) * 0.021 + side * (end as f32 - 0.5) * 0.012;
        for i in 0..=FOLDS {
            let k = i as f32 / FOLDS as f32;
            // Ripples run down it, wider towards the free end.
            let wave = (k * 7.0 - t * (5.0 + 2.0 * r(3 + end)) + r(5 + end) * 6.0).sin() * k;
            let hang = Vec3::NEG_Y + blown * (0.9 + 0.25 * wave) + side * wave * 0.45;
            // Frayed and narrower at the end, never quite straight.
            let wide = 0.027 * (1.0 - 0.18 * k) * (0.85 + 0.3 * r(10 + i as u32 + end * 20));
            // It twists as it hangs, so it is never seen edge on all the way down.
            let twist = Quat::from_axis_angle(hang.normalize_or(Vec3::NEG_Y), k * (1.1 + r(7 + end)) + 0.4 * wave);
            let across = twist * side * wide;
            at.extend([p - across, p + across]);
            p += hang.normalize_or(Vec3::NEG_Y) * piece;
        }
        ribbon(&mut indices, first, FOLDS);
    }
    mesh_of(at, None, indices)
}

fn ribbon(indices: &mut Vec<u32>, first: usize, pieces: usize) {
    for i in 0..pieces {
        let a = (first + i * 2) as u32;
        indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
}

fn mesh_of(at: Vec<Vec3>, colors: Option<Vec<[f32; 4]>>, indices: Vec<u32>) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at.iter().map(|p| p.to_array()).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(indices));
    if let Some(colors) = colors {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
    mesh.compute_smooth_normals();
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stakes_and_cloth_are_whole_and_face_outwards() {
        for seed in 0..40 {
            let (wood, knot) = stake(seed);
            assert!(knot.y > 0.5 && knot.xz().length() < 0.08, "{knot}");
            let at = wood.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let up = wood.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
            // A ring half way: its normals point away from its middle.
            let ring = 9 * 6..9 * 7;
            let heart = ring.clone().map(|i| Vec3::from(at[i])).sum::<Vec3>() / 9.0;
            assert!(ring.clone().all(|i| (Vec3::from(at[i]) - heart).dot(up[i].into()) > 0.0), "stake {seed} is inside out");
            for t in [0.0, 3.3, 71.0] {
                let cloth = strip(Vec3::new(seed as f32, 2.0, 1.0), seed, t);
                let at = cloth.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                assert!(at.iter().all(|p| Vec3::from(*p).is_finite() && Vec3::from(*p).length() < 0.65));
            }
        }
    }
}
