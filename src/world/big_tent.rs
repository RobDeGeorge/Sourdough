//! The tent that is larger within than without (note 132). A little way inside its opening the tent ends, and a hall begins that
//! lies straight below it in the ground: whoever creeps past that line is let down by so many metres, turned by nothing, slowed
//! by nothing, and on the way out lifted again. In the opening hangs a sheet with the picture of an eye that stands as much lower as
//! the hall does; seen from within, one with the picture from above. Both are as sharp as the world, so no line shows.
//! Switch `big_tent`. Nothing of it is drawn while neither opening is in view.

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Frustum;
use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::camera::{CameraProjection, CameraUpdateSystems, Exposure, Hdr, RenderTarget, SubCameraView, Viewport};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, SimulationLightSystems};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, ScreenSpaceTransmission};
use bevy::prelude::*;
use bevy::render::camera::TemporalJitter;
use bevy::render::render_resource::{AsBindGroup, Extent3d, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureDimension, TextureFormat};
use bevy::render::view::NoIndirectDrawing;
use bevy::shader::ShaderRef;
use bevy::shape::{HalfSpace, ViewFrustum};
use bevy::transform::TransformSystems;

use super::cellar::Bounce;
use super::glass::GlassMaterial;
use super::in_hand::{Carried, Place};
use super::layers::Layer;
use super::loose::{Hands, Loose};
use super::origin::{Origin, Shifted};
use super::painted::{Painted, corner, dressed};
use super::portal::Portal;
use super::see_through::{cut_by, whole_dots};
use super::stones::Stone;
use crate::area::{CurrentArea, InArea};
use crate::player::outside::EyeStands;
use crate::player::{CameraSystems, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// The tent's end and the hall's beginning, from the middle of the tent towards its opening.
pub(super) const DOOR: f32 = 1.18;
/// Half as wide as the cloth is at the ground, and how high: `Tent_Shell` in blender/camp.py.
const WIDE: f32 = 1.2;
const HIGH: f32 = 1.85;
/// The hall: half its width, how far it goes back from the opening, its walls and its ridge.
const HALF: f32 = 5.0;
const BACK: f32 = 9.0;
const EAVES: f32 = 2.2;
const RIDGE: f32 = 3.4;
/// Half the longer way through it: nothing of the land may hang down so near its middle.
pub(super) const HALF_ROOM: f32 = if HALF > BACK * 0.5 { HALF } else { BACK * 0.5 };
/// From the middle of the tent to the middle of the hall, along z.
pub(super) const MIDDLE: f32 = DOOR - BACK * 0.5;
/// So much earth stays above its roof. Behind the tent the land falls from 7.4 to 4 m, and no hall of 14 by 4.6 m found room there.
const EARTH: f32 = 0.45;
/// The sheet has sides so deep, or the eye would look past it in the moment it goes through.
const DEEP: f32 = 0.2;
/// The cloth sags on its ropes, and half as wide as here it is at such a height, on the line and `DEEP` within it: measured on `Tent_Lining`.
/// The sheet as the plain triangle stood out of it by up to 20 cm (note 153).
const SAGS: [[f32; 3]; 10] = [
    [0.0, 1.150, 1.120], [0.10, 1.044, 0.990], [0.18, 0.967, 0.899], [0.28, 0.888, 0.809], [0.42, 0.790, 0.700],
    [0.60, 0.667, 0.574], [0.80, 0.536, 0.445], [1.00, 0.406, 0.329], [1.20, 0.280, 0.227], [1.55, 0.093, 0.081],
];
/// So far within the cloth the sheet ends: what the cloth sags between those two.
const CLEAR: f32 = 0.015;
/// So high the sheet in the tent begins: as the groundsheet lies that one sees in it. At 0 its foot lay in the land, which is a centimetre
/// higher here and lower there, and the two flickered (note 189).
const SILL: f32 = 0.024;
/// So much narrower than the tent's cloth at the line the hall's opening is. As a plain triangle it was up to 13 cm wider, and aslant one
/// looked past the tent's cloth into the open (note 190).
const CUT: f32 = 0.035;
/// So far over the line the hall's light still counts: as far as the cloth in the opening reaches, and the groundsheet. painted.wesl knows it.
const PAST: f32 = 0.25;
/// Whoever stands right on the line is not to go up and down.
const SURE: f32 = 0.02;
/// Further off the opening is a few dots, and the tent dark within.
const SEEN: f32 = 40.0;

/// The layer of what is in the hall. The eye that looks in from outside sees nothing else: it stands under the land, and drew the
/// whole island a second time, 1200 things for some sixty, with the sun's shadows. That took 3 ms of a picture (31 December).
const HALLS: usize = 21;

/// Where the tent stands, and how far below it the hall is.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Doorway(pub Option<(Vec3, f32)>);

/// Half as wide as the tent's cloth is on the line, so high up.
fn sags(y: f32) -> f32 {
    let top = [1.80, 0.0, 0.0];
    let rows = || SAGS.iter().chain([&top]);
    rows().zip(rows().skip(1)).find(|(_, b)| y <= b[0]).map_or(0.0, |(a, b)| a[1] + (b[1] - a[1]) * ((y - a[0]) / (b[0] - a[0])).max(0.0))
}

/// And the hall's opening there.
fn opening(y: f32) -> f32 {
    (sags(y) - CUT).max(0.0)
}

/// Within the cloth, seen from the middle of the tent, and that much wider.
fn under_cloth(p: Vec3, spare: f32) -> bool {
    p.y > -0.6 && p.x.abs() < WIDE * (1.0 - p.y.max(0.0) / HIGH) + spare
}

impl Doorway {
    /// How far whoever is here is moved: down into the hall, up into the tent, or not at all.
    pub fn takes(&self, at: Vec3) -> Vec3 {
        let Some((tent, down)) = self.0 else { return Vec3::ZERO };
        let p = at - tent;
        if under_cloth(p, 0.1) && p.z > -1.4 && p.z < DOOR - SURE {
            return Vec3::NEG_Y * down;
        }
        let p = p + Vec3::Y * down;
        if under_cloth(p, 0.4) && p.z > DOOR + SURE && p.z < DOOR + 1.5 {
            return Vec3::Y * down;
        }
        Vec3::ZERO
    }

    /// How far what somebody carries is moved: it goes where the eye of its carrier is, and not before, though it hangs a metre ahead. Else it
    /// went down through the line alone, and out of the hand.
    fn takes_along(&self, eye: Vec3, at: Vec3) -> Vec3 {
        let Some((tent, down)) = self.0 else { return Vec3::ZERO };
        let near = |p: Vec3| (p - tent).xz().length() < BACK + 3.0;
        // Halfway between the two floors. No hand reaches from one to the other.
        let below = |p: Vec3| p.y < tent.y - down * 0.4;
        if !near(eye) || !near(at) || below(eye) == below(at) || !(self.holds(eye) || self.holds(at)) {
            return Vec3::ZERO;
        }
        if below(eye) { Vec3::NEG_Y * down } else { Vec3::Y * down }
    }

    /// Whether this is in the hall, or in its opening.
    pub fn holds(&self, at: Vec3) -> bool {
        self.0.is_some_and(|(tent, down)| {
            let p = at - tent + Vec3::Y * down;
            p.x.abs() < HALF + 0.3 && p.y > -1.0 && p.y < RIDGE + 0.3 && p.z < DOOR + 1.5 && p.z > DOOR - BACK - 0.3
        })
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct DoorMaterial {
    #[texture(0)]
    #[sampler(1)]
    seen: Handle<Image>,
}

impl Material for DoorMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/doorway.wesl".into()
    }

    // After all that is solid, as the portals: then nothing is made ready for it beforehand.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    // Of the sheet's sides nothing is seen from without.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

/// The sheet in the tent, or the one in the hall.
#[derive(Component, Clone, Copy, PartialEq)]
enum Sheet {
    In,
    Out,
}

#[derive(Component)]
struct Eye;

/// All that is in the hall.
#[derive(Component)]
struct Hall;

/// One thing in it, or that has been in it: the eye outside sees it.
#[derive(Component)]
struct InHall;

/// Whether one is so near that something is seen in the opening, or within: the hall lies straight under the tent. It is asked
/// after the eye has moved, so whoever is put before the tent sees into it at once. What is new there and still shows has to be
/// hidden first, however far off one is.
#[allow(clippy::type_complexity)]
fn near(
    door: Res<Doorway>,
    eye: Option<Single<&Transform, With<PlayerCamera>>>,
    shows: Query<&Visibility, Or<(With<Sheet>, With<Hall>)>>,
    mut awake: Local<crate::state::Awake>,
) -> bool {
    let off = door.0.zip(eye).map(|((tent, _), eye)| eye.translation.xz().distance(tent.xz()));
    awake.while_(off.is_some_and(|off| off < SEEN + 20.0) || shows.iter().any(|seen| *seen != Visibility::Hidden))
}

pub struct BigTentPlugin;

impl Plugin for BigTentPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<DoorMaterial>::default())
            .init_resource::<Doorway>()
            .add_systems(OnEnter(AppState::Loading), |mut door: ResMut<Doorway>, mut bounce: ResMut<Bounce>| {
                *door = default();
                bounce.1 = default();
            })
            // Before the body takes its next step.
            .add_systems(PreUpdate, move_along)
            .add_systems(FixedUpdate, things_go_through.in_set(crate::state::Playing))
            .add_systems(Update, (set_up.run_if(resource_exists::<CurrentArea>), furnished, stays_seen))
            // As soon as the eye has gone through, and before it is asked whether the thing is still within reach: else it is let go.
            .add_systems(Update, comes_along.after(CameraSystems).before(super::loose::reach_out).in_set(crate::state::Playing))
            .add_systems(PostUpdate, (
                look.in_set(EyeStands).before(CameraUpdateSystems),
                whole_lens.after(CameraUpdateSystems).before(VisibilitySystems::UpdateFrusta).before(SimulationLightSystems::UpdateDirectionalLightCascades),
                only_what_is_seen.after(VisibilitySystems::UpdateFrusta).before(VisibilitySystems::CheckVisibility),
                twins.after(look).after(TransformSystems::Propagate).before(VisibilitySystems::CheckVisibility).run_if(in_state(AppState::Playing)),
            ).run_if(near));
    }
}

fn move_along(mut door: ResMut<Doorway>, mut shifts: MessageReader<Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO
        && let Some((tent, _)) = &mut door.0
    {
        *tent -= off;
    }
}

/// Cloth, wood and rope in one mesh each. `tint` is its colour, and in its last number how open it is to all light: OPEN is wholly.
#[derive(Default)]
struct Cloth {
    at: Vec<[f32; 3]>,
    up: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    tint: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

/// From here on painted.wesl counts nothing as hollow (`open.x * 1.4`).
const OPEN: f32 = 0.72;

impl Cloth {
    fn point(&mut self, at: Vec3, up: Vec3, uv: Vec2, tint: Vec4) {
        self.at.push(at.to_array());
        self.up.push(up.to_array());
        self.uv.push(uv.to_array());
        self.tint.push(tint.to_array());
    }

    /// A flat piece with its corners in a row, seen from the side `out` looks to.
    fn piece(&mut self, corners: &[Vec3], out: Vec3) {
        let first = self.at.len() as u32;
        let turned = (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(out) < 0.0;
        for p in corners {
            self.point(*p, out.normalize_or(Vec3::Y), Vec2::ZERO, Vec4::ONE);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.faces.extend(if turned { [first, first + k + 1, first + k] } else { [first, first + k, first + k + 1] });
        }
    }

    /// A piece with folds: `at` says for both ways across it, 0 to 1, where it is and how open. `uv` in metres goes by the place.
    fn folds(&mut self, many: [usize; 2], out: Vec3, uv: impl Fn(Vec3) -> Vec2, at: impl Fn(f32, f32) -> (Vec3, f32)) {
        const STEP: f32 = 0.004;
        let first = self.at.len() as u32;
        let out = out.normalize_or(Vec3::Y);
        let slope = |u: f32, v: f32| {
            let (a, b) = ((u - STEP).max(0.0), (u + STEP).min(1.0));
            let (c, d) = ((v - STEP).max(0.0), (v + STEP).min(1.0));
            (at(b, v).0 - at(a, v).0).cross(at(u, d).0 - at(u, c).0)
        };
        let turned = slope(0.5, 0.5).dot(out) < 0.0;
        for k in 0..=many[1] {
            for i in 0..=many[0] {
                let (u, v) = (i as f32 / many[0] as f32, k as f32 / many[1] as f32);
                let (p, open) = at(u, v);
                let up = slope(u, v).normalize_or(if turned { -out } else { out });
                self.point(p, if turned { -up } else { up }, uv(p), Vec4::new(1.0, 1.0, 1.0, OPEN * open));
            }
        }
        let row = many[0] as u32 + 1;
        for k in 0..many[1] as u32 {
            for i in 0..many[0] as u32 {
                let a = first + k * row + i;
                let [b, c, d] = [a + 1, a + row + 1, a + row];
                self.faces.extend(if turned { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
            }
        }
    }

    /// Round wood or rope from one place to another.
    fn rod(&mut self, from: Vec3, to: Vec3, thick: [f32; 2], tint: Vec3) {
        const SIDES: u32 = 10;
        let along = (to - from).normalize_or(Vec3::Y);
        let (a, b) = along.any_orthonormal_pair();
        let first = self.at.len() as u32;
        for i in 0..=SIDES {
            let (sin, cos) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let up = a * cos + b * sin;
            for (p, r) in [(from, thick[0]), (to, thick[1])] {
                self.point(p + up * r, up, Vec2::ZERO, tint.extend(OPEN));
            }
        }
        for i in 0..SIDES {
            let k = first + i * 2;
            // `a`, `b` and `along` are right-handed.
            self.faces.extend([k, k + 2, k + 3, k, k + 3, k + 1]);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.tint)
            .with_inserted_indices(Indices::U32(self.faces))
    }
}

/// Metres from one pair of poles to the next.
const BAY: f32 = 3.0;
/// The flames of the hall's lanterns, from the floor at the middle of its front: `HALL_LAMPS` in painted.wesl are the same.
const LAMPS: [Vec3; 4] = [Vec3::new(0.0, 2.35, -1.7), Vec3::new(2.5, 2.05, -3.0), Vec3::new(-2.5, 1.95, -6.0), Vec3::new(0.0, 2.3, -7.6)];

/// What stands in the hall: blender/tent_hall.py makes it, and where it stands is said there too.
pub(super) const THINGS: &str = "things/tent_hall.glb";

/// What of it one bumps into, by its name in the file: its middle (aside, and back from the front), half its size, and how high.
/// The floor and the rugs are dark under it. Cushions, fleece, basket and what lies on a table are only seen.
const FURNITURE: [(&str, Vec2, Vec2, f32); 10] = [
    ("Hall_House_mara_bed", Vec2::new(-3.75, 7.72), Vec2::new(0.72, 1.03), 0.52),
    ("Hall_House_mara_bed_head", Vec2::new(-3.75, 8.70), Vec2::new(0.72, 0.06), 1.12),
    ("Hall_House_mara_trunk", Vec2::new(-3.75, 6.35), Vec2::new(0.50, 0.25), 0.43),
    ("Hall_House_side_table", Vec2::new(-2.72, 8.48), Vec2::new(0.25, 0.25), 0.56),
    ("Hall_House_mara_chair", Vec2::new(1.75, 7.55), Vec2::new(0.46, 0.46), 0.95),
    ("Hall_House_bookcase", Vec2::new(4.60, 5.20), Vec2::new(0.17, 0.57), 1.70),
    ("Hall_House_woodbox", Vec2::new(4.42, 7.35), Vec2::new(0.23, 0.57), 0.42),
    ("Hall_Stove", Vec2::new(3.35, 7.42), Vec2::new(0.30, 0.30), 0.85),
    ("Hall_Table", Vec2::new(2.75, 3.60), Vec2::new(0.64, 0.44), 0.38),
    ("Hall_Stand", Vec2::new(-4.05, 1.75), Vec2::new(0.28, 0.28), 1.75),
];

/// How much light comes down to the floor there, `at` aside and back from the front: less beneath and close to what stands on it.
fn under(at: Vec2) -> f32 {
    FURNITURE.iter().map(|(_, middle, half, _)| {
        let off = (at - *middle).abs() - *half;
        let far = off.max(Vec2::ZERO).length() + off.max_element().min(0.0);
        0.20 + 0.80 * smooth(-0.06, 0.32, far)
    }).fold(1.0, f32::min)
}

/// From the flame up to the ring it hangs by.
const HANDLE: f32 = 0.17;

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Soft noise, 0 to 1, that comes again after `again` squares.
fn some(p: Vec2, again: i32) -> f32 {
    let (cell, t) = (p.floor(), p - p.floor());
    let t = t * t * (3.0 - 2.0 * t);
    let one = |x: i32, y: i32| corner((cell.x as i32 + x).rem_euclid(again), (cell.y as i32 + y).rem_euclid(again));
    let (low, high) = (one(0, 0) + (one(1, 0) - one(0, 0)) * t.x, one(0, 1) + (one(1, 1) - one(0, 1)) * t.x);
    low + (high - low) * t.y
}

/// How far hanging cloth stands out into the hall, `along` metres along its wall, and how open it is there. Its folds hang straight
/// down whatever its edges do; it is held at both of these, so many metres off, and at its upper edge (`up` 1).
fn hangs(along: f32, edges: [f32; 2], up: f32, seed: f32) -> (f32, f32) {
    let held = smooth(0.0, 0.35, edges[0]) * smooth(0.0, 0.35, edges[1]) * (1.0 - up.powi(3));
    let wave = 0.5 + 0.5 * (std::f32::consts::TAU * along / 0.56 + 1.6 * (along * 1.3 + seed).sin() + 0.5 * up).sin();
    let belly = some(Vec2::new(along * 0.7 + seed * 3.0, up * 1.5), 64);
    (held * (0.055 * wave + 0.10 * belly), 1.0 - held * 0.38 * (1.0 - wave))
}

/// A picture that comes again, `side` dots each way, with all its smaller copies.
fn woven(side: usize, colour: impl Fn(Vec2) -> Vec3) -> Image {
    let mut dots = Vec::with_capacity(side * side * 6);
    for y in 0..side {
        for x in 0..side {
            let c = colour((Vec2::new(x as f32, y as f32) + 0.5) / side as f32);
            dots.extend(Color::linear_rgb(c.x, c.y, c.z).to_srgba().to_u8_array());
        }
    }
    let (mut from, mut wide, mut levels) = (0, side, 1);
    while wide > 1 {
        let (half, next) = (wide / 2, dots.len());
        for y in 0..half {
            for x in 0..half {
                for k in 0..4 {
                    let one = |dx: usize, dy: usize| dots[from + ((y * 2 + dy) * wide + x * 2 + dx) * 4 + k] as u32;
                    dots.push(((one(0, 0) + one(1, 0) + one(0, 1) + one(1, 1) + 2) / 4) as u8);
                }
            }
        }
        (from, wide, levels) = (next, half, levels + 1);
    }
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 };
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(dots);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// One breadth of canvas, a metre each way, sewn to the next along its left edge: threads, stains, a felled seam with two rows of stitches.
fn canvas(at: Vec2) -> Vec3 {
    let threads = 0.5 * some(at * Vec2::new(256.0, 64.0), 256) + 0.5 * some(at * Vec2::new(64.0, 256.0) + 9.0, 256);
    let stains = 0.6 * some(at * 4.0, 4) + 0.4 * some(at * 11.0 + 5.0, 11);
    let mut c = Vec3::new(0.40, 0.325, 0.205) * (0.72 + 0.34 * threads) * (0.80 + 0.36 * stains);
    let off = (at.x - (at.x + 0.5).floor()).abs();
    c *= 1.0 - 0.34 * smooth(0.020, 0.012, off) - 0.22 * smooth(0.005, 0.0, (off - 0.017).abs());
    let stitch = smooth(0.0028, 0.0012, (off - 0.010).abs()) * if (at.y * 80.0).fract() < 0.6 { 1.0 } else { 0.0 };
    c.lerp(Vec3::new(0.50, 0.43, 0.30), 0.7 * stitch)
}

/// Eight old boards on a metre and a quarter, with their grain and dark joints.
fn boards(at: Vec2) -> Vec3 {
    let (board, across) = ((at.x * 8.0).floor(), (at.x * 8.0).fract());
    let own = corner(board as i32 + 40, 7);
    let grain = 0.6 * some(Vec2::new(at.x * 128.0, (at.y + own).fract() * 5.0), 128) + 0.4 * some(at * Vec2::new(256.0, 16.0), 256);
    let worn = some(at * 5.0 + 3.0, 5);
    let end = 0.5 - ((at.y + own).fract() - 0.5).abs();
    let joint = smooth(0.0, 0.05, across.min(1.0 - across)) * smooth(0.0, 0.0035, end);
    Vec3::new(0.150, 0.098, 0.060) * (0.70 + 0.55 * own) * (0.55 + 0.75 * grain) * (0.80 + 0.35 * worn) * (0.16 + 0.84 * joint)
}

/// A knotted rug: a border in a border, and three lozenges.
fn rug(at: Vec2) -> Vec3 {
    let (red, blue, ochre, pale) = (Vec3::new(0.230, 0.035, 0.026), Vec3::new(0.030, 0.045, 0.095), Vec3::new(0.330, 0.170, 0.050), Vec3::new(0.430, 0.350, 0.230));
    // In knots, as it was made: 96 by 144 of them.
    let knot = (at * Vec2::new(96.0, 144.0)).floor() + 0.5;
    let edge = knot.x.min(96.0 - knot.x).min(knot.y.min(144.0 - knot.y));
    let zigzag = ((knot.x + knot.y) * 0.125).fract() < 0.5;
    let from = Vec2::new((knot.x - 48.0).abs(), ((knot.y - 24.0).rem_euclid(32.0) - 16.0).abs());
    let ring = from.x * 0.55 + from.y * 1.2;
    let c = match edge {
        e if e < 2.0 => pale,
        e if e < 4.0 => blue,
        e if e < 10.0 => if zigzag { ochre } else { red * 0.8 },
        e if e < 12.0 => blue,
        e if e < 13.0 => pale,
        _ if ring < 4.0 => pale,
        _ if ring < 8.0 => blue,
        _ if ring < 10.0 => ochre,
        _ if ring < 15.0 => red * 1.15,
        _ if ring < 16.5 => blue,
        _ => red,
    };
    let wool = some(at * Vec2::new(192.0, 288.0), 288);
    c * (0.70 + 0.50 * wool) * (0.72 + 0.45 * some(at * 6.0, 6))
}

/// The hall's end beside the opening, on one side; both together leave the cloth's triangle free.
fn beside(side: f32) -> [Vec3; 6] {
    let p = |x: f32, y: f32| Vec3::new(x * side, y, DOOR);
    [p(HALF, 0.0), p(WIDE, 0.0), p(0.0, HIGH), p(0.0, RIDGE), p(HALF, EAVES), p(HALF, EAVES * 0.5)]
}

/// The sheet in the tent: as the cloth hangs there, set back by `DEEP`, and the sides that lead to it. Only who stands before it sees
/// it, and of its sides only who is between them.
fn sheet_in() -> Mesh {
    let ring = |which: usize, z: f32| -> Vec<Vec3> {
        let foot = SAGS[0][which] + (SAGS[1][which] - SAGS[0][which]) * SILL / SAGS[1][0];
        let side = |s: f32| SAGS.iter().enumerate().map(move |(k, row)| Vec3::new(s * (if k == 0 { foot } else { row[which] } - CLEAR), row[0].max(SILL), z));
        side(-1.0).chain([Vec3::new(0.0, 1.80, z)]).chain(side(1.0).rev()).collect()
    };
    bag(&ring(1, 0.0), &ring(2, -DEEP), Vec3::Z)
}

/// A sheet with sides, open in front, whose back looks that way. Both rings go from the left foot over the top to the right one.
fn bag(front: &[Vec3], back: &[Vec3], looks: Vec3) -> Mesh {
    let mut cloth = Cloth::default();
    // It is hollow at its sides, so it is made of bands from left to right and not of one piece.
    let many = back.len();
    for k in 0..many / 2 {
        let (a, b, c, d) = (back[k], back[many - 1 - k], back[many - 2 - k], back[k + 1]);
        if k + 1 == many / 2 {
            cloth.piece(&[a, b, d], looks);
        } else {
            cloth.piece(&[a, b, c, d], looks);
        }
    }
    for k in 0..many {
        let n = (k + 1) % many;
        let middle = (front[k] + front[n] + back[k] + back[n]) * 0.25;
        cloth.piece(&[front[k], front[n], back[n], back[k]], Vec3::new(0.0, 0.7, middle.z) - middle);
    }
    cloth.mesh()
}

/// Heights from the floor to the top of the opening, every 10 cm as the folds of the hall's end have them: so no crack shows.
const ROWS: usize = 18;

/// The sheet in the hall: the opening set back by `DEEP`, and its sides, a centimetre behind the cloth of `jamb`.
fn sheet_out() -> Mesh {
    let ring = |z: f32| -> Vec<Vec3> {
        let side = |s: f32| (0..ROWS).map(move |k| Vec3::new(s * (opening(k as f32 * 0.1) + 0.01), k as f32 * 0.1, z));
        side(-1.0).chain([Vec3::new(0.0, 1.82, z)]).chain(side(1.0).rev()).collect()
    };
    bag(&ring(0.004), &ring(DEEP), Vec3::NEG_Z)
}

/// From the rim of the hall's opening its cloth goes on to the sheet: so no edge of that is ever free, and one sees lit canvas there, and
/// not the tent's own from a side that no light reaches.
fn jamb() -> Cloth {
    let mut cloth = Cloth::default();
    for side in [-1.0f32, 1.0] {
        cloth.folds([4, ROWS], Vec3::new(-side, -0.5, 0.0), |p| Vec2::new(p.z - DOOR + HALF, p.y), |u, v| {
            let y = v * ROWS as f32 * 0.1;
            (Vec3::new(side * opening(y), y, DOOR + u * DEEP), 0.75 - 0.35 * u)
        });
    }
    cloth
}

/// How far down the hall must lie so that the land covers it, and above the highest tide (half a metre). None until the land there is known, or where the sea is too near.
pub(super) fn depth(tent: Vec2, high: f32, sea: f32, ground: impl Fn(Vec2) -> Option<f32>) -> Option<Option<f32>> {
    let mut floor = high - EARTH - RIDGE;
    for i in -8..=8 {
        for z in 0..=16 {
            let x = i as f32 * 0.125 * (HALF + 0.3);
            let land = ground(tent + Vec2::new(x, DOOR - z as f32 * 0.0625 * (BACK + 0.3)))?;
            // Under its eaves it needs less than under its ridge.
            floor = floor.min(land - EARTH - RIDGE + (RIDGE - EAVES) * (x.abs() / HALF).min(1.0));
        }
    }
    Some((floor > sea + 0.6).then_some(high - floor))
}

/// Walls and roof. Between the poles the roof sags, and the walls hang in folds.
fn cloth() -> Cloth {
    let far = DOOR - BACK;
    let mut walls = Cloth::default();
    let slope = Vec2::new(HALF, RIDGE - EAVES).length();
    for side in [-1.0f32, 1.0] {
        walls.folds([108, 14], Vec3::NEG_X * side, |p| Vec2::new(DOOR - p.z, p.y), |u, v| {
            let along = u * BACK;
            let (out, open) = hangs(along, [along, BACK - along], v, side);
            // It hangs behind its poles, not over them.
            let pole = (along / BAY - (along / BAY).round()).abs() * BAY;
            let out = out * (0.25 + 0.75 * smooth(0.10, 0.60, pole));
            (Vec3::new(side * (HALF - out), v * EAVES, DOOR - u * BACK), open * (0.70 + 0.30 * smooth(0.0, 0.25, v)) * (0.72 + 0.28 * smooth(1.0, 0.85, v)))
        });
        walls.folds([90, 30], Vec3::new(-side * (RIDGE - EAVES), -HALF, 0.0), |p| Vec2::new(DOOR - p.z, p.x.abs() / HALF * slope), |u, v| {
            let along = u * BACK;
            let between = (std::f32::consts::PI * along / BAY).sin().abs();
            let held = (std::f32::consts::PI * v).sin().max(0.0);
            // Lines of pull run from the poles into the sag.
            let pull = 0.012 * (along * 9.0 + 3.0 * v).sin() * between * held;
            let down = 0.17 * between.powf(1.5) * held + 0.05 * held * some(Vec2::new(along * 0.9 + 20.0 * side + 40.0, v * 3.0), 128) * between + pull;
            (Vec3::new(side * HALF * v, RIDGE - (RIDGE - EAVES) * v - down, DOOR - along), (0.66 + 0.34 * smooth(0.0, 0.14, v)) * (0.72 + 0.28 * smooth(1.0, 0.9, v)) * (0.70 + 0.30 * smooth(0.0, 0.10, between)))
        });
    }
    // Both ends. Before the opening the cloth leaves that free, and hangs still at its rim.
    for (z, into, in_front, side) in [(DOOR, -1.0, true, -1.0f32), (DOOR, -1.0, true, 1.0), (far, 1.0, false, -1.0), (far, 1.0, false, 1.0)] {
        walls.folds([48, 34], Vec3::Z * into, |p| Vec2::new(p.x, p.y), |u, v| {
            let y = v * RIDGE;
            let inner = if in_front { opening(y) } else { 0.0 };
            let outer = HALF * ((RIDGE - y) / (RIDGE - EAVES)).min(1.0);
            let x = inner + (outer - inner) * u;
            // In the middle of the far end the two halves meet, so there they must agree: only a rim holds still.
            let (out, open) = hangs(x, [x - inner, outer - x], (y / (EAVES + (RIDGE - EAVES) * (1.0 - x / HALF))).min(1.0), 5.0 + side + z);
            (Vec3::new(side * x, y, z + into * out), open * (0.70 + 0.30 * smooth(0.0, 0.5, y)) * (0.75 + 0.25 * smooth(0.0, 0.3, outer - x)))
        });
    }
    walls
}

fn floor_of() -> Cloth {
    let mut ground = Cloth::default();
    ground.folds([80, 72], Vec3::Y, |p| Vec2::new(p.x, p.z) / 1.25, |u, v| {
        let (x, z) = ((u * 2.0 - 1.0) * HALF, v * BACK);
        let wall = (HALF - x.abs()).min(z).min(BACK - z);
        (Vec3::new(x, 0.0, DOOR - z), (0.55 + 0.45 * smooth(0.0, 0.9, wall)) * under(Vec2::new(x, z)))
    });
    ground
}

/// Three rugs: from the front how far, how much aside, how large and how turned, and what the years made of its colours.
fn rugs() -> Cloth {
    const THICK: f32 = 0.014;
    let mut all = Cloth::default();
    for (x, z, size, turn, tint) in [
        (0.05, 4.5, Vec2::new(1.75, 2.6), 0.03f32, Vec3::ONE),
        (-2.9, 6.6, Vec2::new(1.9, 2.9), 0.22, Vec3::new(0.72, 0.90, 1.0)),
        (2.75, 3.6, Vec2::new(1.6, 2.4), -0.16, Vec3::new(1.05, 0.80, 0.70)),
    ] {
        let (sin, cos) = turn.sin_cos();
        let to = |u: f32, v: f32, y: f32| {
            let p = Vec2::new((u - 0.5) * size.x + 0.018 * (v * 11.0 + x).sin(), (v - 0.5) * size.y + 0.015 * (u * 9.0 + z).sin());
            Vec3::new(x + p.x * cos - p.y * sin, y, DOOR - z + p.x * sin + p.y * cos)
        };
        let first = all.at.len() as u32;
        // Its rim bends down to the boards, so it needs no sides.
        let many = 24u32;
        for k in 0..=many {
            for i in 0..=many {
                let (u, v) = (i as f32 / many as f32, k as f32 / many as f32);
                let rim = i == 0 || k == 0 || i == many || k == many;
                let wave = 0.006 * (u * 5.0 + v * 3.0 + z).sin().max(0.0);
                let p = to(u, v, if rim { 0.001 } else { THICK + wave });
                all.point(p, Vec3::Y, Vec2::new(u, v), tint.extend(OPEN * if rim { 0.6 } else { 1.0 } * under(Vec2::new(p.x, DOOR - p.z))));
            }
        }
        for k in 0..many {
            for i in 0..many {
                let a = first + k * (many + 1) + i;
                let [b, c, d] = [a + 1, a + many + 2, a + many + 1];
                two(&mut all.faces, [a, d, c, b]);
            }
        }
    }
    all
}

fn two(faces: &mut Vec<u32>, [a, b, c, d]: [u32; 4]) {
    faces.extend([a, b, c, a, c, d]);
}

/// The ridge pole, its posts, a pair of rafters every three metres with their uprights, and the ropes that hold it all.
fn poles() -> Cloth {
    let (ash, rope) = (Vec3::new(0.185, 0.120, 0.068), Vec3::new(0.300, 0.225, 0.130));
    let mut all = Cloth::default();
    let far = DOOR - BACK;
    let top = RIDGE - 0.07;
    all.rod(Vec3::new(0.0, top, DOOR - 0.02), Vec3::new(0.0, top, far + 0.02), [0.050, 0.045], ash);
    for k in 0..=3 {
        // At both ends they stand a little within the cloth.
        let z = (DOOR - k as f32 * BAY).clamp(far + 0.09, DOOR - 0.09);
        let shade = ash * (0.82 + 0.36 * corner(k, 3));
        for side in [-1.0f32, 1.0] {
            let eave = Vec3::new(side * (HALF - 0.09), EAVES - 0.075, z);
            all.rod(Vec3::new(0.0, top + 0.01, z), eave, [0.036, 0.040], shade);
            all.rod(Vec3::new(eave.x, 0.0, z), eave + Vec3::Y * 0.03, [0.042, 0.036], shade * 0.92);
            all.rod(eave - Vec3::Y * 0.07, eave + Vec3::Y * 0.02, [0.050, 0.050], rope);
            // A rope from each upright across to its rafter.
            let on = Vec3::new(0.0, top, z).lerp(eave, 0.80) - Vec3::Y * 0.03;
            all.rod(eave - Vec3::Y * 0.62, on, [0.007, 0.007], rope);
        }
        let ridge = Vec3::new(0.0, top, z);
        all.rod(ridge - Vec3::Z * 0.05, ridge + Vec3::Z * 0.05, [0.060, 0.060], rope);
        if k == 1 || k == 2 {
            all.rod(Vec3::new(0.0, 0.0, z), ridge, [0.062, 0.050], shade);
            for y in [top - 0.16, 1.92] {
                all.rod(Vec3::new(0.0, y, z), Vec3::new(0.0, y + 0.09, z), [0.066, 0.066], rope);
            }
            for along in [-1.0, 1.0] {
                all.rod(Vec3::new(0.0, 1.97, z), Vec3::new(0.0, top, z + along * 0.95), [0.008, 0.008], rope);
            }
        }
    }
    for lamp in LAMPS {
        // From its handle up to the wood above it: the ridge pole, or a rafter.
        let above = top - (RIDGE - EAVES) * lamp.x.abs() / HALF;
        all.rod(lamp + Vec3::new(0.0, HANDLE, DOOR), Vec3::new(lamp.x, above, lamp.z + DOOR), [0.006, 0.006], rope);
    }
    all
}

/// The lantern that hangs in the hall four times: the camp's own, its flame, and which of its paints is glass.
pub(super) struct Lantern {
    pub parts: Vec<(Handle<Mesh>, Handle<Painted>)>,
    pub glass: Option<Handle<Painted>>,
    pub flame: Vec3,
}

/// The hall, on `inside`, whose place is the tent's, only lower; `tent` stands above it.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, painted: &mut Assets<Painted>, lantern: Lantern, area: &CurrentArea, door: &mut Doorway, bounce: &mut Bounce, origin: &Origin, things: Vec<(Handle<Mesh>, Handle<Painted>)>, inside: Entity, tent: Vec3, down: f32) {
    door.0 = Some((tent, down));
    let land = origin.here(IVec2::ZERO);
    let floor = tent - Vec3::Y * down - Vec3::new(land.x, 0.0, land.y);
    bounce.1 = [
        Vec3::new(floor.x - HALF - 0.1, floor.y - 0.3, floor.z + DOOR - BACK - 0.1).extend(1.0),
        Vec3::new(floor.x + HALF + 0.1, floor.y + RIDGE + 0.1, floor.z + DOOR + PAST).extend(0.0),
    ];
    let far = DOOR - BACK;
    commands.entity(inside).insert(Hall);
    let mut paint = |name: &str, picture: Option<Image>| {
        let base = StandardMaterial { base_color_texture: picture.map(|p| images.add(p)), perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() };
        painted.add(dressed(name, base, area))
    };
    let paints = [paint("Hall_Canvas", Some(woven(512, canvas))), paint("Hall_Floor", Some(woven(512, boards))), paint("Hall_Rug", Some(woven(512, rug))), paint("Hall_Poles", None)];
    let rim = (jamb(), paints[0].clone());
    for (mesh, paint) in [cloth(), floor_of(), rugs(), poles()].into_iter().zip(paints).chain([rim]) {
        commands.spawn((Mesh3d(meshes.add(mesh.mesh())), MeshMaterial3d(paint), Transform::default(), super::lights::FIRELIT.with(0), NotShadowCaster, ChildOf(inside)));
    }
    for (shape, paint) in things {
        commands.spawn((Mesh3d(shape), MeshMaterial3d(paint), Transform::default(), super::lights::FIRELIT.with(0), NotShadowCaster, ChildOf(inside)));
    }
    // Its lanterns, as the one by the bed; theirs are always lit. What light they give is in painted.wesl.
    let glows = lantern.glass.as_ref().and_then(|g| painted.get(g)).cloned().map(|mut glass| {
        glass.base.emissive = LinearRgba::rgb(1.0, 0.55, 0.18) * 2400.0;
        painted.add(glass)
    });
    for lamp in LAMPS {
        for (shape, paint) in &lantern.parts {
            let paint = if lantern.glass.as_ref() == Some(paint) { glows.clone().unwrap_or(paint.clone()) } else { paint.clone() };
            commands.spawn((Mesh3d(shape.clone()), MeshMaterial3d(paint), Transform::from_translation(lamp + Vec3::Z * DOOR - lantern.flame), super::lights::FIRELIT.with(0), NotShadowCaster, ChildOf(inside)));
        }
    }
    // What holds one: the floor goes on under the opening, where one still stands while one is lifted.
    let slab = |a: Vec3, b: Vec3| (Collider::cuboid((b - a).x, (b - a).y, (b - a).z), Transform::from_translation((a + b) * 0.5));
    let mut solid = vec![
        slab(Vec3::new(-HALF, -0.4, far), Vec3::new(HALF, 0.0, DOOR + 1.0)),
        slab(Vec3::new(-HALF - 0.3, 0.0, far), Vec3::new(-HALF, EAVES, DOOR)),
        slab(Vec3::new(HALF, 0.0, far), Vec3::new(HALF + 0.3, EAVES, DOOR)),
        // The flap that hangs shut, as in the tent: `Tent_Shell`.
        slab(Vec3::new(-1.25, 0.0, 1.38), Vec3::new(-0.42, 1.0, 1.43)),
        // The two posts under the ridge.
        slab(Vec3::new(-0.06, 0.0, DOOR - BAY - 0.06), Vec3::new(0.06, RIDGE, DOOR - BAY + 0.06)),
        slab(Vec3::new(-0.06, 0.0, DOOR - 2.0 * BAY - 0.06), Vec3::new(0.06, RIDGE, DOOR - 2.0 * BAY + 0.06)),
    ];
    solid.extend(FURNITURE.iter().map(|(_, at, half, high)| slab(Vec3::new(at.x - half.x, 0.0, DOOR - at.y - half.y), Vec3::new(at.x + half.x, *high, DOOR - at.y + half.y))));
    // The roof is solid along its slopes: flat over the ridge it would stick out of the ground above, unseen, where the land falls.
    let mut hull = |corners: &[Vec3], thick: Vec3| {
        let corners: Vec<_> = corners.iter().flat_map(|p| [*p, *p + thick]).map(|p| p.real()).collect();
        solid.extend(Collider::convex_hull(&corners).map(|c| (c, Transform::default())));
    };
    hull(&[Vec3::new(-HALF, 0.0, far), Vec3::new(HALF, 0.0, far), Vec3::new(HALF, EAVES, far), Vec3::new(0.0, RIDGE, far), Vec3::new(-HALF, EAVES, far)], Vec3::NEG_Z * 0.3);
    for side in [-1.0, 1.0] {
        hull(&beside(side), Vec3::Z * 0.1);
        let (low, top) = (Vec3::new(side * HALF, EAVES, far), Vec3::new(0.0, RIDGE, far));
        let along = Vec3::Z * BACK;
        hull(&[low, top, low + along, top + along], Vec3::Y * 0.2);
    }
    for (shape, at) in solid {
        commands.spawn((RigidBody::Static, shape, Name::new("Tent_Hall"), at, ChildOf(inside)));
    }
    info!("the tent's hall lies {down:.2} m below it, its floor {:.2} m up", floor.y);
}

/// Everything the hall was built with is on its layer.
fn furnished(mut commands: Commands, halls: Query<Entity, Added<Hall>>, below: Query<&Children>, seen: Query<Option<&RenderLayers>, Or<(With<Mesh3d>, With<PointLight>)>>) {
    for hall in &halls {
        let_in(&mut commands, hall, &below, &seen);
    }
}

fn let_in(commands: &mut Commands, thing: Entity, below: &Query<&Children>, seen: &Query<Option<&RenderLayers>, Or<(With<Mesh3d>, With<PointLight>)>>) {
    for part in std::iter::once(thing).chain(below.iter_descendants(thing)) {
        if let Ok(layers) = seen.get(part) {
            commands.entity(part).insert((InHall, layers.cloned().unwrap_or_default().with(HALLS)));
        }
    }
}

/// Others put things on layers of their own, such as what lies round a fire (`gather_round` in lights.rs), and take them off this one.
fn stays_seen(mut things: Query<&mut RenderLayers, (With<InHall>, Changed<RenderLayers>)>) {
    for mut layers in &mut things {
        if !layers.intersects(&RenderLayers::layer(HALLS)) {
            *layers = layers.clone().with(HALLS);
        }
    }
}

/// What the eye behind a sheet has to see.
fn sees_only(which: Sheet) -> RenderLayers {
    match which {
        Sheet::In => RenderLayers::layer(HALLS),
        Sheet::Out => RenderLayers::from_layers(&[0, super::lights::OTHERS]),
    }
}

/// The eye and the two sheets, once there is a hall.
fn set_up(
    mut commands: Commands,
    door: Res<Doorway>,
    switches: Res<Switches>,
    there: Query<(), With<Sheet>>,
    player: Option<Single<(&Projection, Option<&Exposure>, Has<DepthPrepass>, Has<MotionVectorPrepass>, Option<&ScreenSpaceTransmission>), With<PlayerCamera>>>,
    (mut meshes, mut images, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<DoorMaterial>>),
) {
    let (Some(player), Some((tent, down))) = (player, door.0) else { return };
    if !there.is_empty() {
        return;
    }
    let (lens, light, depth, motion, behind) = *player;
    let seen = images.add(picture(UVec2::new(1280, 720)));
    // As the portals' eyes are made: `set_up` in see_through.rs says why.
    let mut eye = commands.spawn((
        (InArea, Layer::Things),
        Eye,
        Camera3d::default(),
        Camera { order: -8, is_active: false, ..default() },
        RenderTarget::Image(seen.clone().into()),
        (Hdr, Tonemapping::None, Msaa::Off),
        light.copied().unwrap_or_default(),
        lens.clone(),
        crate::player::light_grid(),
        sees_only(Sheet::In),
        // Dry on both sides of the line, wherever it stands. It said nothing, was taken for an eye at the surface, and half of
        // what one saw in the opening was blue.
        super::water::so_deep(-10.0),
    ));
    if depth {
        eye.insert(DepthPrepass);
    }
    if motion {
        eye.insert((MotionVectorPrepass, TemporalJitter::default()));
    }
    if let Some(behind) = behind {
        eye.insert(behind.clone());
    }
    if super::blocks::lists(&switches) {
        eye.insert(NoIndirectDrawing);
    }
    let paint = paints.add(DoorMaterial { seen });
    for (which, shape, at) in [(Sheet::In, sheet_in(), tent), (Sheet::Out, sheet_out(), tent - Vec3::Y * down)] {
        commands.spawn(((InArea, Layer::Things), which, Mesh3d(meshes.add(shape)), MeshMaterial3d(paint.clone()), NotShadowCaster, Transform::from_translation(at + Vec3::Z * DOOR), Visibility::Hidden));
    }
}

/// The six corners of a sheet: the opening's triangle, and the same set back.
fn corners(stands: Vec3, deep: f32) -> [Vec3; 6] {
    let [a, b, c] = [Vec3::new(-WIDE, 0.0, 0.0), Vec3::new(WIDE, 0.0, 0.0), Vec3::new(0.0, HIGH, 0.0)].map(|p| stands + p);
    let back = Vec3::Z * deep;
    [a, b, c, a + back, b + back, c + back]
}

/// The piece of the picture that a sheet covers with its sides, however close one stands; nothing if one looks past it. It was the
/// whole picture from 2.5 m on, and from within often one that nobody saw: that took 2 and 4 ms (31 December).
fn covers(clip: &Mat4, sheet: [Vec3; 6], picture: UVec2) -> Option<(UVec2, UVec2)> {
    /// Nearer than the lens itself sees.
    const NEAR: f32 = 0.02;
    const EDGES: [(usize, usize); 9] = [(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (0, 3), (1, 4), (2, 5)];
    let at = sheet.map(|p| *clip * p.extend(1.0));
    let (mut least, mut most) = (Vec2::MAX, Vec2::MIN);
    let mut takes = |p: Vec4| {
        let dot = (p.xy() / p.w * Vec2::new(0.5, -0.5) + 0.5) * picture.as_vec2();
        (least, most) = (least.min(dot), most.max(dot));
    };
    at.iter().filter(|p| p.w >= NEAR).for_each(|p| takes(*p));
    // Where an edge goes past the eye, it ends.
    for (a, b) in EDGES.map(|(a, b)| (at[a], at[b])) {
        if (a.w < NEAR) != (b.w < NEAR) {
            takes(a.lerp(b, (NEAR - a.w) / (b.w - a.w)).with_w(NEAR));
        }
    }
    if least.x > most.x {
        return None;
    }
    whole_dots(least, most, picture)
}

fn picture(size: UVec2) -> Image {
    Image::new_target_texture(size.x.max(1), size.y.max(1), TextureFormat::Rgba16Float, None)
}

/// What is to be seen from here: which sheet, and where its eye stands.
fn sees(door: &Doorway, eye: Vec3) -> Option<(Sheet, Vec3)> {
    let (tent, down) = door.0?;
    if door.holds(eye) {
        return Some((Sheet::Out, Vec3::Y * down));
    }
    let p = eye - tent;
    (p.z > DOOR - DEEP && p.length() < SEEN).then_some((Sheet::In, Vec3::NEG_Y * down))
}

/// Every frame: the sheet that can be seen, the eye behind it, and whether the hall is there at all.
fn look(
    door: Res<Doorway>,
    player: Option<Single<(&Transform, &Projection, &Camera), With<PlayerCamera>>>,
    mut sheets: Query<(&Sheet, &mut Transform, &mut Visibility, &MeshMaterial3d<DoorMaterial>), (Without<PlayerCamera>, Without<Eye>, Without<Hall>)>,
    mut eyes: Query<(&mut Transform, &mut Projection, &mut Camera, &mut RenderLayers), (With<Eye>, Without<PlayerCamera>)>,
    mut halls: Query<&mut Visibility, (With<Hall>, Without<Sheet>)>,
    (mut images, mut paints): (ResMut<Assets<Image>>, ResMut<Assets<DoorMaterial>>),
) {
    let (Some(player), Ok((mut place, mut glass, mut draws, mut layers)), Some((tent, down))) = (player, eyes.single_mut(), door.0) else { return };
    let (eye, lens, camera) = *player;
    let Projection::Perspective(lens) = lens else { return };
    let within = door.holds(eye.translation);
    let now = sees(&door, eye.translation);
    let mut drawn = false;
    for (which, mut at, mut shown, paint) in &mut sheets {
        let stands = tent + Vec3::Z * DOOR - if *which == Sheet::Out { Vec3::Y * down } else { Vec3::ZERO };
        at.set_if_neq(Transform::from_translation(stands));
        let off = now.filter(|n| n.0 == *which).map(|n| n.1);
        shown.set_if_neq(if off.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let (Some(off), Some(size)) = (off, camera.physical_target_size()) else { continue };
        let clip = lens.get_clip_from_view() * eye.to_matrix().inverse();
        let deep = if *which == Sheet::In { -DEEP } else { DEEP };
        let Some((corner, wide)) = covers(&clip, corners(stands, deep), size) else { continue };
        if let Some(seen) = paints.get(&paint.0).map(|p| p.seen.clone())
            && images.get(&seen).is_some_and(|now| now.size() != size)
        {
            _ = images.insert(&seen, picture(size));
            // Or the sheet keeps the picture that is gone. Asking for the paint is not enough, it must be written to: the opening stayed black.
            if let Some(mut paint) = paints.get_mut(&paint.0) {
                paint.seen = seen;
            }
        }
        *place = Transform { translation: eye.translation + off, ..*eye };
        // The line itself, as that eye sees it: what is on this side of it is not drawn.
        let out = if *which == Sheet::In { Vec3::NEG_Z } else { Vec3::Z };
        let line = Portal::on(stands + off, out, Vec3::X);
        let past = (place.translation - line.at).dot(out) > -0.01;
        *glass = Projection::Perspective(if past { lens.clone() } else { PerspectiveProjection { near_clip_plane: cut_by(&line, &place, 0.0), ..lens.clone() } });
        draws.viewport = Some(Viewport { physical_position: corner, physical_size: wide, ..default() });
        draws.sub_camera_view = Some(SubCameraView { full_size: size, offset: corner.as_vec2(), size: wide });
        layers.set_if_neq(sees_only(*which));
        drawn = true;
    }
    if draws.is_active != drawn {
        draws.is_active = drawn;
    }
    for mut hall in &mut halls {
        hall.set_if_neq(if within || drawn { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// As in see_through.rs: the engine makes a lens as wide as the piece it draws, and the sun's shadows go by the lens.
fn whole_lens(player: Option<Single<&Projection, With<PlayerCamera>>>, mut eyes: Query<(&mut Projection, &Camera), (With<Eye>, Without<PlayerCamera>)>) {
    let Some(Projection::Perspective(own)) = player.map(|p| p.into_inner()) else { return };
    for (mut lens, camera) in &mut eyes {
        if camera.is_active && let Projection::Perspective(lens) = &mut *lens {
            lens.aspect_ratio = own.aspect_ratio;
        }
    }
}

/// What cannot be seen need not go to the card: of the eye behind a sheet, all beside the opening; of one's own in the hall, all that lies
/// beyond its walls. The island was drawn behind the canvas, 1200 things.
fn only_what_is_seen(
    door: Res<Doorway>,
    mut own: Query<(&mut Frustum, &GlobalTransform), (With<PlayerCamera>, Without<Eye>)>,
    mut eyes: Query<(&mut Frustum, &GlobalTransform, &Projection, &Camera), With<Eye>>,
) {
    for (mut sees, at, lens, camera) in &mut eyes {
        if camera.is_active && camera.sub_camera_view.is_some() {
            let clip = camera.clip_from_view() * at.affine().inverse();
            *sees = Frustum(ViewFrustum::from_clip_from_world_custom_far(&clip, &at.translation(), &at.back(), lens.far()));
        }
    }
    let Some((tent, down)) = door.0 else { return };
    for (mut sees, at) in &mut own {
        if door.holds(at.translation()) {
            // The engine leaves nothing out for being too far. For being too near it does, and what is behind one the sides leave out already.
            sees.half_spaces[ViewFrustum::NEAR_PLANE_IDX] = ends(tent - Vec3::Y * down, at.forward().into());
        }
    }
}

/// All of the hall, whose middle of the tent is here, lies on the near side of this; it looks back at whoever looks this way.
fn ends(tent: Vec3, way: Vec3) -> HalfSpace {
    let corner = |x: f32, y: f32, z: f32| tent + Vec3::new(x * (HALF + 0.3), y, z);
    let far = [-1.0, 1.0].into_iter()
        .flat_map(|x| [-0.5, RIDGE + 0.3].map(|y| (x, y)))
        .flat_map(|(x, y)| [DOOR - BACK - 0.3, DOOR + 1.5].map(|z| corner(x, y, z).dot(way)))
        .fold(f32::MIN, f32::max);
    HalfSpace::new((-way).extend(far))
}

/// What is in the hand goes through with the eye.
fn comes_along(mut commands: Commands, door: Res<Doorway>, hands: Res<Hands>, eye: Single<&Transform, With<PlayerCamera>>, mut things: Query<&mut Position, With<Loose>>, below: Query<&Children>, seen: Query<Option<&RenderLayers>, Or<(With<Mesh3d>, With<PointLight>)>>) {
    if let Some(thing) = hands.0
        && let Ok(mut at) = things.get_mut(thing)
    {
        let by = door.takes_along(eye.translation, at.f32());
        if by != Vec3::ZERO {
            at.0 = (at.f32() + by).real();
            info!("carried through the tent's opening, {:.2} m", by.y);
            if by.y < 0.0 {
                let_in(&mut commands, thing, &below, &seen);
            }
        }
    }
}

/// A second one of a thing in the hand, a part each, on the other side of the line: the sheet hides what reaches over it, and only the eye
/// behind the sheet sees this one, from the line on. Together they are the whole thing.
#[derive(Component)]
struct Twin(Entity);

/// No hand reaches further over the line than this.
const REACHES: f32 = 3.0;

/// How far off the twins are, and who sees them; none while one is not at the line.
fn beyond(door: &Doorway, eye: Vec3) -> Option<(Vec3, RenderLayers)> {
    let (tent, down) = door.0?;
    let (which, off) = sees(door, eye)?;
    let line = tent + Vec3::Z * DOOR - if which == Sheet::Out { Vec3::Y * down } else { Vec3::ZERO };
    (eye.distance(line) < REACHES).then(|| (off, sees_only(which)))
}

#[allow(clippy::type_complexity)]
fn twins(
    mut commands: Commands,
    door: Res<Doorway>,
    (hands, carried): (Res<Hands>, Query<(Entity, &Carried)>),
    eye: Option<Single<&GlobalTransform, (With<PlayerCamera>, Without<Twin>)>>,
    below: Query<&Children>,
    parts: Query<(&Mesh3d, Option<&MeshMaterial3d<Painted>>, Option<&MeshMaterial3d<StandardMaterial>>, Option<&MeshMaterial3d<GlassMaterial>>, &GlobalTransform, &InheritedVisibility), Without<Twin>>,
    mut there: Query<(Entity, &Twin, &mut Transform, &mut GlobalTransform, &mut RenderLayers)>,
) {
    let beyond = eye.and_then(|eye| beyond(&door, eye.translation()));
    if beyond.is_none() && there.is_empty() {
        return;
    }
    let held: Vec<Entity> = if beyond.is_none() { vec![] } else {
        let held = hands.0.into_iter().chain(carried.iter().filter(|(_, c)| c.place == Place::Hand).map(|(e, _)| e));
        held.flat_map(|thing| std::iter::once(thing).chain(below.iter_descendants(thing))).filter(|part| parts.get(*part).is_ok_and(|p| p.5.get())).collect()
    };
    let (off, layers) = beyond.unwrap_or_default();
    let mut has = vec![];
    for (twin, of, mut at, mut place, mut seen) in &mut there {
        let Some((.., now, _)) = parts.get(of.0).ok().filter(|_| held.contains(&of.0)) else {
            commands.entity(twin).try_despawn();
            continue;
        };
        *at = Transform::from_matrix(Mat4::from_translation(off) * now.to_matrix());
        *place = GlobalTransform::from(*at);
        seen.set_if_neq(layers.clone());
        has.push(of.0);
    }
    for part in held.into_iter().filter(|part| !has.contains(part)) {
        let Ok((mesh, painted, plain, glass, now, _)) = parts.get(part) else { continue };
        let at = Transform::from_matrix(Mat4::from_translation(off) * now.to_matrix());
        let mut twin = commands.spawn(((InArea, Layer::Things), Twin(part), mesh.clone(), NotShadowCaster, layers.clone(), at, GlobalTransform::from(at)));
        if let Some(paint) = painted {
            twin.insert(paint.clone());
        }
        if let Some(paint) = plain {
            twin.insert(paint.clone());
        }
        if let Some(paint) = glass {
            twin.insert(paint.clone());
        }
    }
}

/// Whatever is thrown or pushed in goes through as well.
#[allow(clippy::type_complexity)]
fn things_go_through(mut commands: Commands, door: Res<Doorway>, hands: Res<Hands>, mut things: Query<(Entity, &mut Position), Or<(With<Loose>, With<Stone>)>>, below: Query<&Children>, seen: Query<Option<&RenderLayers>, Or<(With<Mesh3d>, With<PointLight>)>>) {
    if door.0.is_none() {
        return;
    }
    for (thing, mut at) in things.iter_mut().filter(|(thing, _)| hands.0 != Some(*thing)) {
        let by = door.takes(at.f32());
        if by != Vec3::ZERO {
            info!("something went through the tent's opening, {:.2} m", by.y);
            at.0 = (at.f32() + by).real();
            if by.y < 0.0 {
                let_in(&mut commands, thing, &below, &seen);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_goes_in_and_out_over_the_same_line_and_not_to_and_fro() {
        let door = Doorway(Some((Vec3::new(10.0, 8.0, 20.0), 6.0)));
        let creeps = |z: f32| Vec3::new(10.1, 8.55, 20.0 + z);
        assert_eq!(door.takes(creeps(DOOR + 0.1)), Vec3::ZERO, "before the line");
        let by = door.takes(creeps(DOOR - 0.05));
        assert_eq!(by, Vec3::NEG_Y * 6.0);
        let there = creeps(DOOR - 0.05) + by;
        assert!(door.takes(there) == Vec3::ZERO && door.holds(there), "in the hall, and stays there");
        let out = creeps(DOOR + 0.05) - Vec3::Y * 6.0;
        assert_eq!(door.takes(out), Vec3::Y * 6.0);
        assert_eq!(door.takes(out + Vec3::Y * 6.0), Vec3::ZERO, "outside again, once");
        for p in [creeps(-1.6), creeps(0.0) + Vec3::X * 1.4, creeps(0.0) + Vec3::Y * 2.0] {
            assert_eq!(door.takes(p), Vec3::ZERO, "beside, behind and above the tent it is only a tent: {p}");
        }
        assert_eq!(Doorway::default().takes(creeps(0.0)), Vec3::ZERO);
    }

    #[test]
    fn what_one_carries_goes_through_with_the_eye_and_not_before() {
        let tent = Vec3::new(10.0, 8.0, 20.0);
        let door = Doorway(Some((tent, 6.0)));
        let ahead = |eye: Vec3| eye - Vec3::Z * 1.4 - Vec3::Y * 0.3;
        let outside = tent + Vec3::new(0.0, 1.0, DOOR + 0.5);
        assert_eq!(door.takes_along(outside, ahead(outside)), Vec3::ZERO, "it hangs over the line already");
        let within = tent + Vec3::new(0.0, 1.0 - 6.0, DOOR - 0.1);
        assert_eq!(door.takes_along(within, ahead(within) + Vec3::Y * 6.0), Vec3::NEG_Y * 6.0);
        assert_eq!(door.takes_along(within, ahead(within)), Vec3::ZERO);
        assert_eq!(door.takes_along(outside, ahead(outside) - Vec3::Y * 6.0), Vec3::Y * 6.0, "backward out again");
        let far = tent + Vec3::X * 40.0;
        assert_eq!(door.takes_along(far, far - Vec3::Y * 5.0), Vec3::ZERO);
        assert_eq!(Doorway::default().takes_along(within, outside), Vec3::ZERO);
    }

    /// A crate in the hand at the line has a twin in the hall, seen by the eye there alone; within, one outside; let go or further off, none.
    #[test]
    fn what_reaches_over_the_line_is_seen_on_both_sides() {
        let tent = Vec3::new(10.0, 8.0, 20.0);
        let mut app = App::new();
        app.insert_resource(Doorway(Some((tent, 6.0)))).init_resource::<Hands>().add_systems(Update, twins);
        let outside = tent + Vec3::new(0.0, 1.0, DOOR + 0.3);
        let world = app.world_mut();
        let eye = world.spawn((PlayerCamera::default(), GlobalTransform::from_translation(outside))).id();
        let thing = world.spawn_empty().id();
        let held = outside - Vec3::Z * 0.8;
        world.spawn((Mesh3d::default(), MeshMaterial3d::<Painted>::default(), GlobalTransform::from_translation(held), InheritedVisibility::VISIBLE, ChildOf(thing)));
        let twins = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            world.query_filtered::<(&GlobalTransform, &RenderLayers, Has<MeshMaterial3d<Painted>>), With<Twin>>().iter(world).map(|t| (t.0.translation(), t.1.clone(), t.2)).collect::<Vec<_>>()
        };
        assert!(twins(&mut app).is_empty(), "nothing in the hand");
        app.world_mut().resource_mut::<Hands>().0 = Some(thing);
        for _ in 0..3 {
            let seen = twins(&mut app);
            assert_eq!(seen.len(), 1);
            assert!(seen[0].0.distance(held - Vec3::Y * 6.0) < 1e-4 && seen[0].1 == sees_only(Sheet::In) && seen[0].2, "{seen:?}");
        }
        assert!(!sees_only(Sheet::In).intersects(&RenderLayers::default()), "one's own eye does not see it");
        // Within, and looking out: the thing still hangs where it did, and its twin goes to the other side.
        *app.world_mut().get_mut::<GlobalTransform>(eye).unwrap() = GlobalTransform::from_translation(tent + Vec3::new(0.0, -5.0, DOOR - 0.2));
        let seen = twins(&mut app);
        assert!(seen.len() == 1 && seen[0].0.distance(held + Vec3::Y * 6.0) < 1e-4 && seen[0].1 == sees_only(Sheet::Out), "{seen:?}");
        *app.world_mut().get_mut::<GlobalTransform>(eye).unwrap() = GlobalTransform::from_translation(outside);
        app.world_mut().resource_mut::<Hands>().0 = None;
        twins(&mut app);
        assert!(twins(&mut app).is_empty(), "let go");
        app.world_mut().resource_mut::<Hands>().0 = Some(thing);
        *app.world_mut().get_mut::<GlobalTransform>(eye).unwrap() = GlobalTransform::from_translation(outside + Vec3::Z * 5.0);
        assert!(twins(&mut app).is_empty(), "too far off to reach over it");
    }

    /// Note 153: a brown strip down the canvas.
    #[test]
    fn the_sheet_stays_within_the_cloth_and_shows_only_its_inner_side() {
        for (mesh, out) in [(sheet_in(), Vec3::Z), (sheet_out(), Vec3::NEG_Z)] {
            let at: Vec<Vec3> = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect();
            let faces: Vec<usize> = mesh.indices().unwrap().iter().collect();
            // Between its sides, as high as whoever creeps through. From higher up the cloth itself hides the lowest.
            for eye in [Vec3::new(0.0, 0.4, -0.1 * out.z), Vec3::new(0.0, 0.5, -0.05 * out.z)] {
                for f in faces.chunks(3) {
                    let [a, b, c] = [at[f[0]], at[f[1]], at[f[2]]];
                    let turned = (b - a).cross(c - a);
                    assert!(turned.length() < 1e-6 || turned.dot(eye - a) > 0.0, "{a} {b} {c} is not seen from {eye}");
                }
            }
        }
        let mesh = sheet_in();
        for p in mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap() {
            let row = SAGS.windows(2).find(|w| p[1] <= w[1][0]);
            let hangs = row.map_or(0.05, |w| {
                let k = (p[1] - w[0][0]) / (w[1][0] - w[0][0]);
                let at = |which: usize| w[0][which] + (w[1][which] - w[0][which]) * k;
                at(1) + (at(2) - at(1)) * (-p[2] / DEEP)
            });
            assert!(p[0].abs() <= hangs - CLEAR + 1e-4, "{p:?} of {hangs}");
        }
    }

    #[test]
    fn the_eye_outside_sees_the_hall_and_nothing_else() {
        use super::super::lights::FIRELIT;
        let mut app = App::new();
        app.add_systems(Update, (furnished, stays_seen).chain());
        let world = app.world_mut();
        let hall = world.spawn(Hall).id();
        let (bed, lamp) = (world.spawn((Mesh3d::default(), FIRELIT.with(0), ChildOf(hall))).id(), world.spawn((PointLight::default(), ChildOf(hall))).id());
        let (tree, sun) = (world.spawn((Mesh3d::default(), RenderLayers::layer(0))).id(), RenderLayers::layer(0).union(&super::super::lights::SHADOW_ONLY));
        app.update();
        let sees = |app: &App, thing| app.world().get::<RenderLayers>(thing).unwrap().intersects(&sees_only(Sheet::In));
        assert!(sees(&app, bed) && sees(&app, lamp) && !sees(&app, tree) && !sees_only(Sheet::In).intersects(&sun));
        assert!(app.world().get::<RenderLayers>(bed).unwrap().intersects(&FIRELIT), "the fire's light still falls on it");
        // Gathered round the fire, as `gather_round` does it.
        app.world_mut().entity_mut(bed).insert(FIRELIT.with(0));
        app.update();
        assert!(sees(&app, bed));
        assert!(sees_only(Sheet::Out).intersects(app.world().get::<RenderLayers>(tree).unwrap()));
    }

    #[test]
    fn only_the_piece_that_the_opening_covers_is_drawn() {
        let size = UVec2::new(1280, 720);
        let lens = PerspectiveProjection { fov: 1.05, aspect_ratio: 16.0 / 9.0, near: 0.1, far: 650.0, ..default() };
        let sees = |from: Vec3, to: Vec3, deep: f32| covers(&(lens.get_clip_from_view() * Transform::from_translation(from).looking_at(to, Vec3::Y).to_matrix().inverse()), corners(Vec3::ZERO, deep), size);
        let part = |seen: Option<(UVec2, UVec2)>| seen.map_or(0.0, |(_, wide)| wide.as_vec2().element_product() / size.as_vec2().element_product());
        let middle = Vec3::Y * 0.9;
        let (far, close) = (part(sees(Vec3::new(0.0, 1.6, 5.0), middle, -DEEP)), part(sees(Vec3::new(0.0, 1.6, 2.4), middle, -DEEP)));
        assert!(far > 0.05 && far < close && close < 0.65, "{far} {close}");
        // On the line itself all of it, whichever way one looks into it.
        assert_eq!(part(sees(Vec3::new(0.0, 0.6, 0.02), Vec3::new(0.0, 0.6, -3.0), -DEEP)), 1.0);
        // In the hall with one's back to the opening: nothing, also half a metre from it, where the price was taken.
        for from in [Vec3::new(0.45, 1.6, -0.5), Vec3::new(0.0, 0.6, -4.0)] {
            assert_eq!(sees(from, from + Vec3::new(-0.6, -0.8, -6.5), DEEP), None, "{from}");
        }
        assert!(sees(Vec3::new(0.0, 1.6, -4.0), middle, DEEP).is_some());
        // No dot of the sheet lies outside its piece, from anywhere near.
        let (eye, to) = (Vec3::new(0.9, 1.4, 1.1), Vec3::new(-0.4, 0.5, 0.0));
        let clip = lens.get_clip_from_view() * Transform::from_translation(eye).looking_at(to, Vec3::Y).to_matrix().inverse();
        let (corner, wide) = covers(&clip, corners(Vec3::ZERO, -DEEP), size).unwrap();
        for k in 0..=400 {
            let (i, j) = ((k % 21) as f32 / 20.0, (k / 21) as f32 / 20.0);
            let p = clip * Vec3::new((i * 2.0 - 1.0) * WIDE * (1.0 - j), HIGH * j, 0.0).extend(1.0);
            let dot = (p.xy() / p.w * Vec2::new(0.5, -0.5) + 0.5) * size.as_vec2();
            if p.w > 0.1 && dot.cmpge(Vec2::ZERO).all() && dot.cmplt(size.as_vec2()).all() {
                assert!(dot.cmpge(corner.as_vec2()).all() && dot.cmple((corner + wide).as_vec2()).all(), "{dot} {corner} {wide}");
            }
        }
    }

    #[test]
    fn from_within_all_of_the_hall_is_seen_and_the_island_is_not() {
        let tent = Vec3::new(126.1, 0.88, 217.4);
        for way in [Vec3::NEG_Z, Vec3::Z, Vec3::X, Vec3::new(0.6, -0.4, -0.7).normalize(), Vec3::Y] {
            let end = ends(tent, way);
            let inside = |p: Vec3| end.normal_d().dot(p.extend(1.0)) > 0.0;
            assert!(LAMPS.iter().all(|l| inside(tent + *l + Vec3::Z * DOOR)) && inside(tent + Vec3::Z * (DOOR + DEEP)));
            assert!(FURNITURE.iter().all(|f| inside(tent + Vec3::new(f.1.x, 0.0, DOOR - f.1.y))));
            assert!(!inside(tent + way * 20.0), "{way}");
        }
    }

    #[test]
    fn the_hall_lies_wholly_in_the_ground_or_there_is_none() {
        assert_eq!(depth(Vec2::ZERO, 8.0, 0.0, |_| None), None, "the land has not come");
        let sloping = |p: Vec2| Some(8.0 + p.y * 0.05);
        let down = depth(Vec2::ZERO, 8.0, 0.0, sloping).unwrap().unwrap();
        assert!(8.0 - down + RIDGE + 0.2 < 8.0 - 0.05 * (BACK - DOOR), "{down}");
        // The camp's own land (31 December): every two metres back from the opening, at 6 and 3 m to either side and in the middle.
        const CAMP: [[f32; 5]; 6] = [
            [7.33, 7.40, 7.40, 7.41, 7.33],
            [7.00, 7.40, 7.40, 7.40, 6.86],
            [6.19, 7.27, 7.34, 7.23, 5.88],
            [5.43, 6.24, 6.54, 6.23, 4.89],
            [5.08, 5.15, 5.28, 5.10, 4.44],
            [4.72, 4.63, 4.57, 4.53, 4.12],
        ];
        let camp = |p: Vec2| {
            let (x, z) = (p.x / 3.0 + 2.0, (DOOR - p.y) / 2.0);
            let (i, k) = ((x as usize).min(3), (z as usize).min(4));
            let row = |k: usize| CAMP[k][i] + (CAMP[k][i + 1] - CAMP[k][i]) * (x - i as f32);
            Some(row(k) + (row(k + 1) - row(k)) * (z - k as f32))
        };
        let down = depth(Vec2::ZERO, 7.4, 0.0, camp).unwrap().unwrap();
        assert!((6.3..6.8).contains(&down), "{down}");
        assert_eq!(depth(Vec2::ZERO, 8.0, 4.0, sloping), Some(None), "the sea would come in");
    }

    #[test]
    fn the_cloth_stays_within_the_hall_and_clear_of_the_opening() {
        for (what, cloth) in [("cloth", cloth()), ("floor", floor_of()), ("rugs", rugs()), ("poles", poles())] {
            assert!(cloth.at.iter().flatten().chain(cloth.up.iter().flatten()).all(|n| n.is_finite()), "{what}");
            for (p, up) in cloth.at.iter().zip(&cloth.up) {
                assert!((Vec3::from(*up).length() - 1.0).abs() < 1e-3, "{what} {p:?}");
                assert!(p[0].abs() < HALF + 1e-3 && p[1] > -1e-3 && p[1] < RIDGE + 1e-3 && p[2] < DOOR + 1e-3 && p[2] > DOOR - BACK - 1e-3, "{what} {p:?}");
            }
            // What is seen is the side its light comes from.
            for face in cloth.faces.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(cloth.at[face[k] as usize]));
                let across = (b - a).cross(c - a);
                let up: Vec3 = face.iter().map(|k| Vec3::from(cloth.up[*k as usize])).sum();
                assert!(across.length() < 1e-5 || across.dot(up) > 0.0, "{what} {a} {b} {c}");
            }
        }
        for p in cloth().at.iter().filter(|p| p[0].abs() > HALF - 0.4 && p[1] < EAVES * 0.9) {
            let along = DOOR - p[2];
            let pole = (along / BAY - (along / BAY).round()).abs() * BAY;
            assert!(pole > 0.05 || along < 0.4 || along > BACK - 0.4 || HALF - p[0].abs() < 0.05, "over its pole: {p:?}");
        }
        for p in cloth().at.iter().filter(|p| p[2] > DOOR - 0.3) {
            assert!(p[1] > 1.8 || p[0].abs() > opening(p[1]) - 1e-3, "in the opening: {p:?}");
        }
    }

    /// Notes 189 and 190: the land flickered through the foot of the sheet, and beside the opening one saw a strip of the open.
    #[test]
    fn the_opening_is_clean_from_either_side() {
        let points = |mesh: &Mesh| -> Vec<Vec3> { mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect() };
        // The land there is up to 8 mm higher than where the tent stands.
        assert!(points(&sheet_in()).iter().all(|p| p.y > 0.02));
        for k in 0..=180 {
            let y = k as f32 * 0.01;
            let plain = WIDE * (1.0 - y / HIGH);
            assert!(opening(y) <= (sags(y) - 0.03).max(0.0) && opening(y) < plain, "{y}");
        }
        assert!(opening(0.42) > 0.7 && opening(1.0) > 0.35, "one has to get through");
        // From every place in the hall the rim's cloth is met before the sheet's own sides, and it reaches to the sheet's back.
        let (rim, sheet) = (jamb(), points(&sheet_out()));
        for p in &rim.at {
            let row = (p[1] / 0.1).round() as usize;
            if row < ROWS {
                let side = sheet.iter().filter(|s| (s.y - p[1]).abs() < 1e-3 && s.x * p[0] > 0.0).map(|s| s.x.abs()).fold(f32::MAX, f32::min);
                assert!(p[0].abs() < side - 0.005, "{p:?} {side}");
            }
        }
        let far = rim.at.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        assert!((far - DOOR - DEEP).abs() < 1e-4);
        // And the light of the hall reaches so far.
        let wesl = include_str!("../../assets/shaders/painted.wesl");
        assert!(DEEP < PAST && wesl.contains(&format!("air.tent[1].z - {PAST:?})")));
    }

    #[test]
    fn what_stands_in_the_hall_is_solid_where_it_is_seen_and_leaves_the_middle_free() {
        let file = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(THINGS)).unwrap();
        let long = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        let says: serde_json::Value = serde_json::from_slice(&file[20..20 + long]).unwrap();
        // The corners of a thing, up to the height at which it is solid.
        let bounds = |name: &str| {
            let node = says["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("{name}"));
            let mesh = &says["meshes"][node["mesh"].as_u64().unwrap() as usize];
            mesh["primitives"].as_array().unwrap().iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| {
                let a = &says["accessors"][p["attributes"]["POSITION"].as_u64().unwrap() as usize];
                let of = |k: &str| Vec3::from([0, 1, 2].map(|i| a[k][i].as_f64().unwrap() as f32));
                (low.min(of("min")), high.max(of("max")))
            })
        };
        for (name, at, half, high) in FURNITURE {
            let (low, top) = bounds(name);
            let off = (Vec2::new((low.x + top.x) * 0.5, DOOR - (low.z + top.z) * 0.5) - at).abs();
            assert!(off.max_element() < 0.12, "{name} stands elsewhere: {off}");
            assert!(top.y > high - 0.12 && low.y > -0.02, "{name}: {low} {top}");
            assert!(((top.x - low.x) * 0.5 - half.x).abs() < 0.16 && ((top.z - low.z) * 0.5 - half.y).abs() < 0.16, "{name}: {low} {top}");
            assert!(at.x.abs() + half.x < HALF - 0.1 && at.y + half.y < BACK - 0.1, "{name} is in the cloth");
            assert!(at.x.abs() - half.x > 0.9, "{name} is in the way");
        }
        assert!(under(FURNITURE[0].1) < 0.25 && under(Vec2::new(0.0, 4.5)) == 1.0);
    }

    #[test]
    fn the_shader_knows_where_the_lanterns_hang() {
        let wesl = include_str!("../../assets/shaders/painted.wesl");
        for (k, at) in LAMPS.iter().enumerate() {
            let line = format!("const HALL_LAMP_{k}: vec3<f32> = vec3<f32>({:?}, {:?}, {:?});", at.x, at.y, at.z);
            assert!(wesl.contains(&line), "{line}");
        }
        // Its stove glows where it stands, on the side its door looks to.
        let stove = FURNITURE.iter().find(|f| f.0 == "Hall_Stove").unwrap().1;
        let of = |name: &str| -> Vec3 {
            let line = wesl.lines().find(|l| l.starts_with(&format!("const {name}:"))).unwrap_or_else(|| panic!("{name}"));
            let n: Vec<f32> = line.rsplit('(').next().unwrap().trim_end_matches(");").split(',').map(|n| n.trim().parse().unwrap()).collect();
            Vec3::new(n[0], n[1], n[2])
        };
        let (at, looks) = (of("HALL_STOVE"), of("HALL_STOVE_LOOKS"));
        let off = Vec3::new(at.x - stove.x, 0.0, at.z + stove.y);
        assert!((0.3..0.55).contains(&off.length()) && off.normalize().dot(looks) > 0.98, "{off} {looks}");
    }

    #[test]
    fn the_end_of_the_hall_leaves_the_opening_free() {
        for side in [-1.0, 1.0] {
            let end = beside(side);
            // Convex, or its solid shape would lie across the opening.
            for k in 0..6 {
                let (a, b, c) = (end[k], end[(k + 1) % 6], end[(k + 2) % 6]);
                assert!((b - a).cross(c - b).z * side < 1e-4, "{side} {k}");
            }
        }
    }

    /// Far off it sleeps, but not before what was just made is hidden; it is awake in the picture in which one stands before it.
    #[test]
    fn it_sleeps_until_one_comes_near() {
        #[derive(Resource, Default)]
        struct Ran(u32);
        let mut app = App::new();
        app.insert_resource(Doorway(Some((Vec3::ZERO, 30.0)))).init_resource::<Ran>().add_systems(Update, (|mut ran: ResMut<Ran>| ran.0 += 1).run_if(near));
        let eye = app.world_mut().spawn((PlayerCamera::default(), Transform::from_xyz(300.0, 0.0, 0.0))).id();
        let hall = app.world_mut().spawn((Hall, Visibility::Inherited)).id();
        let ran = |app: &mut App, pictures: u32| {
            app.world_mut().resource_mut::<Ran>().0 = 0;
            (0..pictures).for_each(|_| app.update());
            app.world().resource::<Ran>().0
        };
        assert_eq!(ran(&mut app, 20), 20);
        app.world_mut().entity_mut(hall).insert(Visibility::Hidden);
        ran(&mut app, 5);
        assert_eq!(ran(&mut app, 20), 0);
        app.world_mut().entity_mut(eye).insert(Transform::from_xyz(0.0, 0.0, 30.0));
        assert_eq!(ran(&mut app, 1), 1);
        app.world_mut().entity_mut(eye).insert(Transform::from_xyz(0.0, -30.0, 0.0));
        assert_eq!(ran(&mut app, 20), 20, "within, the hall lies far under the tent");
    }
}
