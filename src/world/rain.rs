//! Rain round whoever stands in it: single drops close by, thinner ones behind them, whole
//! strands further off, and splashes where they land. `rain.wesl` moves them; all there is to do
//! here is to feel out, with rays from above, what each spot has over it, so that none falls
//! through a roof. How hard it rains is `weather.rs`; what lies dry, `Shelter` below.

use std::sync::RwLock;

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use super::loose::Loose;
use super::origin::Shifted;
use super::pseudo_rand;
use super::tide::Tide;
use super::wind::wind_at;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;

/// Spots to a side, and metres to a spot. The same numbers stand in rain.wesl.
const SPOTS: i32 = 32;
const SPOT: f32 = 0.5;
const PLACES: usize = (SPOTS * SPOTS) as usize;
/// The same once more, coarser, for what falls further off.
const FAR_SPOT: f32 = 1.75;
/// All the boxes that the drops go round in fit into this so many times: 6, 16 and 48 m.
const BOX: f32 = 48.0;
/// The graphics card is told anew this often, and not at every frame.
const TELL: f32 = 0.12;
/// Drops within three metres, within eight, and strands of them within twenty-four; then splashes.
const MANY: [u32; 4] = [900, 5200, 3000, 1300];
/// Rays to a frame. All of it is known half a second after it starts.
const RAYS: usize = 72;
/// Over whatever is not known yet: no rain there.
const UNKNOWN: f32 = 1000.0;

/// The same as `Falling` in rain.wesl.
#[derive(ShaderType, Debug, Clone)]
struct Falling {
    /// Which way the wind carries it, in metres a second; the sea; how much there is.
    falls: Vec4,
    /// How far it had been carried, and when that was.
    blown: Vec4,
    /// The camp's fire, which is not among the lamps of the air: where its light hangs, and how strong.
    fire: Vec4,
    /// How high the first thing under the sky stands, spot by spot. Numbers and not
    /// a picture: that would be a new one for the graphics card at every few steps.
    cover: [Vec4; PLACES / 2],
}

impl Falling {
    /// The wind changes to `wind` at `t`, and no drop jumps for it.
    fn turn(&mut self, wind: Vec2, t: f32) {
        // The clock starts again every hour.
        let since = (t - self.blown.z).max(0.0);
        let at = (self.blown.xy() + self.falls.xy() * since).map(|v| v.rem_euclid(BOX));
        self.blown = Vec4::new(at.x, at.y, t, 0.0);
        (self.falls.x, self.falls.y) = (wind.x, wind.y);
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct RainMaterial {
    #[uniform(0)]
    rain: Falling,
    #[uniform(100)]
    air: Air,
}

impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/rain.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/rain.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
pub(super) struct Rain {
    /// Which spot of the world each place in the picture stands for.
    spots: Vec<Option<IVec2>>,
    next: usize,
    heights: Vec<f32>,
}

impl Rain {
    /// How high the first thing under the sky stands: near by, then coarser. As `cover` in rain.wesl.
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }
}

pub struct RainPlugin;

impl Plugin for RainPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<RainMaterial>::default())
            .add_systems(OnEnter(AppState::Building), gather)
            .add_systems(Update, note_shelters)
            .add_systems(Update, fall.run_if(in_state(AppState::Playing).and_then(resource_exists::<Now>)));
    }
}

fn gather(
    mut commands: Commands,
    area: Res<CurrentArea>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut rains: ResMut<Assets<RainMaterial>>,
) {
    let (mut seeds, mut corners, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let sorts = MANY.iter().enumerate().flat_map(|(sort, many)| (0..*many).map(move |_| sort as f32 * 10.0));
    for (n, sort) in (0u32..).zip(sorts) {
        let seed = [0, 1, 2].map(|k| pseudo_rand(n * 3 + k + 11));
        let first = seeds.len() as u32;
        for corner in [[-1.0, sort], [1.0, sort], [1.0, sort + 1.0], [-1.0, sort + 1.0]] {
            seeds.push(seed);
            corners.push(corner);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    let normals = vec![[0.0, 1.0, 0.0]; seeds.len()];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, seeds)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
        .with_inserted_indices(Indices::U32(indices));
    let rain = Falling { falls: Vec4::ZERO, blown: Vec4::ZERO, fire: Vec4::ZERO, cover: [Vec4::splat(UNKNOWN); PLACES / 2] };
    commands.spawn((
        (InArea, Layer::Weather),
        NotShadowCaster,
        (NoFrustumCulling, super::afterwards::Afterwards),
        Rain { spots: vec![None; PLACES * 2], heights: vec![UNKNOWN; PLACES * 2], next: 0 },
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(rains.add(RainMaterial { rain, air: Air::of(&area) })),
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// The spots round the middle, each at its own place in the picture: as you
/// walk, only those at the edge change.
fn spot_at(place: usize, middle: IVec2) -> IVec2 {
    let (x, z) = (place as i32 % SPOTS, place as i32 / SPOTS);
    let round = |v: i32, m: i32| m - SPOTS / 2 + (v - (m - SPOTS / 2)).rem_euclid(SPOTS);
    IVec2::new(round(x, middle.x), round(z, middle.y))
}

fn fall(
    now: Res<Now>,
    time: Res<Time>,
    area: Res<CurrentArea>,
    tide: Res<Tide>,
    space: SpatialQuery,
    eye: Single<&Transform, With<PlayerCamera>>,
    not_these: Query<Entity, Or<(With<Player>, With<Loose>)>>,
    mut rain: Query<(&mut Rain, &mut Visibility, &MeshMaterial3d<RainMaterial>)>,
    mut rains: ResMut<Assets<RainMaterial>>,
    mut shifts: MessageReader<Shifted>,
    (mut wait, mut since, mut told): (Local<f32>, Local<f32>, Local<f32>),
) {
    let shifted = shifts.read().count() > 0;
    for (mut rain, mut seen, paint) in &mut rain {
        if shifted {
            // Every spot has other numbers now.
            rain.spots.fill(None);
            rain.heights.fill(UNKNOWN);
        }
        let much = now.weather.rain;
        seen.set_if_neq(if much > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        if much <= 0.01 {
            continue;
        }
        let rain = &mut *rain;
        let eye = eye.translation;
        let filter = SpatialQueryFilter::from_excluded_entities(&not_these).with_mask(!crate::player::motion::BOUGH);
        // From over the highest roof and the hill above the cave.
        let from = eye.y + 90.0;
        let mut left = RAYS;
        for _ in 0..rain.spots.len() {
            let place = rain.next;
            rain.next = (rain.next + 1) % rain.spots.len();
            let wide = if place < PLACES { SPOT } else { FAR_SPOT };
            let spot = spot_at(place % PLACES, (eye.xz() / wide).floor().as_ivec2());
            if rain.spots[place] == Some(spot) {
                continue;
            }
            let over = (spot.as_vec2() + 0.5) * wide;
            let hit = space.cast_ray(Vec3::new(over.x, from, over.y), Dir3::NEG_Y, 190.0, true, &filter);
            rain.heights[place] = hit.map_or(-1000.0, |h| from - h.distance);
            rain.spots[place] = Some(spot);
            left -= 1;
            if left == 0 {
                break;
            }
        }
        *wait -= time.delta_secs();
        let t = time.elapsed_secs_wrapped();
        // Not after the clock has started again: the shader reckons from when it was told.
        *since += time.delta_secs();
        if *wait > 0.0 && t > *told && !now.is_changed() {
            continue;
        }
        *wait = TELL;
        *told = t;
        let Some(mut paint) = rains.get_mut(&paint.0) else { continue };
        let blown = wind_at(eye + Vec3::Y * 6.0, t * 0.2) * 1.5;
        // Turned slowly, or every streak would swing at once.
        let k = 1.0 - (-std::mem::take(&mut *since) * 0.6).exp();
        let was = paint.rain.falls.xy();
        paint.rain.turn(was.lerp(blown.xz(), k), t);
        (paint.rain.falls.z, paint.rain.falls.w) = (tide.height, much);
        let fire = area.layout.lights.iter().skip(super::air::MAX_LAMPS - area.layout.beacons.len()).find(|l| l.is_fire());
        paint.rain.fire = fire.map_or(Vec4::ZERO, |l| Vec3::from(l.pos).extend(Air::gives(l).x * now.camp_fire()));
        for (to, four) in paint.rain.cover.iter_mut().zip(rain.heights.chunks_exact(4)) {
            *to = Vec4::from_slice(four);
        }
        if now.is_changed() {
            paint.air.turn_to(&Air::at(&area, &now));
        }
    }
}

/// A roof that is no room of the house: what stands under it stays dry. It goes where its parent goes,
/// and these are its corners in the parent's own metres.
#[derive(Component, Clone, Copy)]
pub struct Shelter(pub Vec3, pub Vec3);

/// How many the shaders know of: `dry` in air.wesl.
pub const SHELTERS: usize = 6;

impl Shelter {
    /// Middle and half its size on the map; then floor, ceiling, and which way it is turned.
    fn told(&self, at: &GlobalTransform) -> [Vec4; 2] {
        let middle = at.transform_point((self.0 + self.1) * 0.5);
        let half = (self.1 - self.0).abs() * 0.5;
        let along = at.affine().transform_vector3(Vec3::X).normalize_or(Vec3::X);
        [Vec4::new(middle.x, middle.z, half.x, half.z), Vec4::new(middle.y - half.y, middle.y + half.y, along.x, along.z)]
    }
}

static DRY: RwLock<[Vec4; SHELTERS * 2]> = RwLock::new([Vec4::ZERO; SHELTERS * 2]);

/// For `Air`: all the shelters there are.
pub fn dry() -> [Vec4; SHELTERS * 2] {
    DRY.read().map_or([Vec4::ZERO; SHELTERS * 2], |d| *d)
}

fn note_shelters(all: Query<(&Shelter, &GlobalTransform)>, new: Query<(), (With<Shelter>, Changed<GlobalTransform>)>, mut gone: RemovedComponents<Shelter>) {
    if gone.read().count() == 0 && new.is_empty() {
        return;
    }
    let mut dry = [Vec4::ZERO; SHELTERS * 2];
    for (to, (shelter, at)) in dry.chunks_exact_mut(2).zip(&all) {
        to.copy_from_slice(&shelter.told(at));
    }
    if let Ok(mut known) = DRY.write() {
        *known = dry;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_drop_jumps_when_the_wind_turns() {
        let mut rain = Falling { falls: Vec4::ZERO, blown: Vec4::ZERO, fire: Vec4::ZERO, cover: [Vec4::ZERO; PLACES / 2] };
        let carried = |r: &Falling, t: f32| r.blown.xy() + r.falls.xy() * (t - r.blown.z);
        rain.turn(Vec2::new(3.0, -2.0), 1800.0);
        for step in 1..200 {
            let t = 1800.0 + step as f32 * 0.12;
            let before = carried(&rain, t);
            rain.turn(Vec2::new(3.0 + (step as f32 * 0.3).sin(), -2.0), t);
            let off = carried(&rain, t) - before;
            // Once round the box is the same place.
            let off = off.map(|v| v - (v / BOX).round() * BOX);
            assert!(off.length() < 1e-3, "{off}");
        }
        // Nor when the clock starts again.
        rain.turn(Vec2::ONE, 0.01);
        assert_eq!(rain.blown.z, 0.01);
    }

    #[test]
    fn every_place_stands_for_one_spot_near_by() {
        for middle in [IVec2::new(0, 0), IVec2::new(-37, 113)] {
            for place in 0..(SPOTS * SPOTS) as usize {
                let spot = spot_at(place, middle);
                let off = spot - middle;
                assert!((-SPOTS / 2..SPOTS / 2).contains(&off.x) && (-SPOTS / 2..SPOTS / 2).contains(&off.y));
                // The shader finds it again the same way.
                assert_eq!(spot.x.rem_euclid(SPOTS) + spot.y.rem_euclid(SPOTS) * SPOTS, place as i32);
            }
        }
    }
}
