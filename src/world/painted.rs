//! Our own lighting on everything in a scene. Blender materials keep their
//! colours and textures; this decides how light and air fall on them.
//!
//! A material named "Land" is coloured from the amounts the land tool painted.
//! Names starting "Leaf" move in the wind.

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::gltf::GltfMaterialName;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline, MeshPipelineKey};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, BlendState, Extent3d, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::world_serialization::WorldInstanceReady;

use super::ripples::RINGS;
use super::air::Air;
use super::indoors::TowerPane;
use super::lights::SHADOW_ONLY;
use super::needles::solid;
use super::slates;
use crate::area::CurrentArea;
use crate::state::AppState;
use crate::switches::Switches;

pub type Painted = ExtendedMaterial<StandardMaterial, PaintedLight>;

/// Numbers for `kind.w` that painted.wesl and this file must agree on: each only once. The laboratory had the
/// number of what bends for one evening, and seal and dolphins shone white.
const BENDS: f32 = 10.0;
const BENDS_SKIN: f32 = 11.0;
const LAB: f32 = 12.0;
/// The werewolf: by night the moon draws a thin edge round him.
const EDGED: f32 = 13.0;
/// One's own clothes: no rim, in painted.wesl.
const WORN: f32 = 15.0;
/// Locks of hair whose picture runs from root to tip.
const HAIR: f32 = 16.0;
/// Lashes, each a band that the shader turns to the eye and keeps a dot wide (`bones::apart`).
const LASHES: f32 = 17.0;
/// Panes before a room that is there: clear from near by (`real_windows`).
const CLEAR: f32 = 1.0;
/// The same in the lighthouse, and its painted panes too: from near by those look like the bare stair behind them.
const CLEAR_TOWER: f32 = 2.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Variant)]
pub struct PaintedLight {
    #[uniform(100)]
    pub air: Air,
    #[uniform(101)]
    pub surface: Surface,
    #[texture(102)]
    pub lamp_map: Handle<Image>,
    /// `Pool::slopes`: what stirred water does to the light on the sea bed. Only the land has it.
    #[texture(103)]
    pub ripples: Option<Handle<Image>>,
    /// How far the ground under it has moved since it grew: `tiles/lifted.rs`. Only plants under the ground brush have it.
    #[texture(104, sample_type = "float", filterable = false, visibility(vertex))]
    pub lifted: Option<Handle<Image>>,
    /// Whether lamps whose shadows move light it. Ground in tiles goes without while none is in sight: `lamplit.rs`.
    pub lamps: bool,
    /// Leaves that were drawn beforehand write no depth when they are painted: `leaves_first`.
    pub first: bool,
    /// `corners`: what the noise of all paint is made of.
    #[texture(105, visibility(fragment))]
    pub corners: Handle<Image>,
    /// What lies close by, the same for all paint: `contact.rs` writes into it, and no surface has to be told.
    #[texture(106, sample_type = "float", filterable = false, visibility(fragment))]
    pub nearby: Handle<Image>,
    /// A scan of what it is made of, if there is one: `scans.rs`.
    #[texture(107, visibility(fragment))]
    #[sampler(108, visibility(fragment))]
    pub scan: Option<Handle<Image>>,
}

/// The one picture of `corners`, for all paint.
const CORNERS: Handle<Image> = uuid_handle!("5b0d5a7e-6f2c-4c39-9d5b-6d1e0c5f2a80");
/// The one picture of what lies close by: a dot for each of `NEAR` things, its middle and how big it is.
pub(super) const NEARBY: Handle<Image> = uuid_handle!("c1f0a3d4-2b7e-4a56-8f19-3e7d5b9a6c02");
/// Squares of noise until it repeats, each way. `noise2` in air.wesl has it less one, to cut off by. So large that all
/// that decides where a path or the turf ends is what it was everywhere on the island: with 256 grass grew over a path.
const AGAIN: i32 = 2048;

/// The number at a corner of the noise: `corner` in air.wesl, for land in tiles.
pub(super) fn corner(x: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}

/// Those numbers, ready made: at each point the four corners of the square that begins there, so that the shader reads
/// once where it worked out four. In its middle, half as many squares each way, they are what they were before.
fn corners() -> Image {
    let near = |k: i32| (k + AGAIN / 2).rem_euclid(AGAIN) - AGAIN / 2;
    let ones: Vec<u8> = (0..AGAIN).flat_map(|z| (0..AGAIN).map(move |x| (corner(near(x), near(z)) * 255.0).round() as u8)).collect();
    let one = |x: i32, z: i32| ones[((z % AGAIN) * AGAIN + x % AGAIN) as usize];
    let mut dots = Vec::with_capacity(ones.len() * 4);
    for z in 0..AGAIN {
        for x in 0..AGAIN {
            dots.extend([one(x, z), one(x + 1, z), one(x, z + 1), one(x + 1, z + 1)]);
        }
    }
    let size = Extent3d { width: AGAIN as u32, height: AGAIN as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

/// Nothing lies anywhere yet.
fn nothing_near() -> Image {
    let size = Extent3d { width: NEAR as u32, height: 1, depth_or_array_layers: 1 };
    Image::new_fill(size, TextureDimension::D2, &[0; 16], TextureFormat::Rgba32Float, RenderAssetUsages::RENDER_WORLD)
}

/// What needs a pipeline of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Variant {
    /// Weed is blended with the sea before it, but must hide the weed behind it.
    hides: bool,
    /// Its lines in the shader are for it alone: in the shader of all, all surfaces pay.
    mullein: bool,
    /// All other leaves, and bark: the woods are made of them, so what only others need is left out.
    leaves: bool,
    bark: bool,
    /// The ground alone shows the light that rings and wakes throw on the sea bed.
    bed: bool,
    /// So are those of the stones in fresh water.
    wet: bool,
    /// So are those of the lighthouse: its lens, its walls, and the lit panes, which look out from inside.
    tower: bool,
    /// Land without tiles, as the cove is: the lines for a large one (places far from the
    /// middle of the numbers, haze from high up, birches) are left out of every surface.
    small: bool,
    /// It goes up and down with the ground.
    lifted: bool,
    /// Its spine is bent in the vertex shader.
    bends: bool,
    /// People's skin: skin.wesl.
    skin: bool,
    /// And their hair: hair.wesl.
    hair: bool,
    /// What it is, for those that have no word of their own above: the card takes longer for a long shader, also where it
    /// runs only a few lines of it, so each kind is told beforehand which it is (`sort` in painted.wesl).
    kind: u8,
    /// Nothing special about it: `special` in painted.wesl.
    usual: bool,
    /// Lit by lamps whose shadows move: `lamplit.rs`.
    lamps: bool,
    /// Leaves that painted_depth.wesl draws beforehand, by `known` there, and that are to leave the depth as it is.
    first: bool,
    /// Its finest part comes from a scan.
    scanned: bool,
}

/// Whether leaves have been drawn beforehand just as they are painted, holes and all. What is cut out is cut in both, also while it
/// fades. Whole leaves have no program there that could cut, so those that may fade are left to the paint.
fn known_first(first: bool, key: MeshPipelineKey) -> bool {
    first && key.contains(MeshPipelineKey::DEPTH_PREPASS) && (key.contains(MeshPipelineKey::MAY_DISCARD) || !key.contains(MeshPipelineKey::VISIBILITY_RANGE_DITHER))
}

/// Leaves and bark have a word of their own in `Variant`; and the rare ones share a shader.
const TOLD: u8 = 98;
const RARE: u8 = 99;

/// Only what fills the picture has a shader to itself: 34 seconds until one could walk became 37 when every kind had one.
fn shader_of(kind: f32) -> u8 {
    match kind as u8 {
        its @ (0 | 1 | 3 | 4 | 13) => its,
        2 | 9 => TOLD,
        _ => RARE,
    }
}

impl From<&PaintedLight> for Variant {
    fn from(paint: &PaintedLight) -> Self {
        let kind = paint.surface.kind;
        #[allow(clippy::let_and_return)]
        let new = Self { scanned: paint.scan.is_some(), lifted: paint.lifted.is_some(), hides: kind.x == 16.0, mullein: kind.x == 2.0 && kind.w == 4.0, leaves: kind.x == 2.0 && kind.w != 4.0, bark: kind.x == 9.0, bed: kind.x == 1.0, wet: kind.x == 4.0 && matches!(kind.w, 6.0 | 8.0), tower: matches!(kind.x, 5.0 | 8.0) || kind.x == 0.0 && matches!(kind.w, 2.0 | 4.0), small: paint.air.origin.w == 0.0, skin: paint.surface.is_skin(), hair: paint.surface.is_hair(), bends: kind.x == 0.0 && matches!(kind.w, BENDS | BENDS_SKIN), kind: shader_of(kind.x), usual: kind.w == 0.0 && shader_of(kind.x) < TOLD, lamps: paint.lamps, first: paint.first && kind.x == 2.0 && !matches!(kind.w, 4.0 | 9.0) && paint.lifted.is_none() };
        #[cfg(feature = "measure")]
        let new = if crate::measure::old_kinds() { Self { kind: TOLD, usual: false, lamps: true, ..new } } else { new };
        new
    }
}

/// Footprints the ground can show at once.
pub const PRINTS: usize = 24;

/// Loose things that can shade what they stand on.
pub const NEAR: usize = 12;

/// What the ground of this area is painted with: that of its scene, and that of its tiles.
/// What is told to the ground, such as footprints, is told to all of them.
#[derive(Resource, Default)]
pub struct LandPaint(pub Vec<Handle<Painted>>);

/// Matches `Surface` in assets/shaders/painted.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Surface {
    kind: Vec4,
    sand: Vec4,
    wet: Vec4,
    grass: Vec4,
    grass_dry: Vec4,
    rock: Vec4,
    rock_dark: Vec4,
    path: Vec4,
    /// x and z, then which way the foot pointed.
    pub prints: [Vec4; PRINTS],
    /// `Pool::place`: where the stirred water is, and whether it moves.
    pub pool: Vec4,
    /// `Pool::rings`.
    pub rings: [Vec4; RINGS],
    /// An open shed: its middle, and half its size along x and z; 0 is none.
    roof: Vec4,
    /// The dense wood: x, z and how far it reaches; 0 is none.
    wood: Vec4,
    /// The same for the floor under the redwoods.
    grove: Vec4,
    /// Six prints each, one after the other: the middle, and how far from it the last one reaches, squared.
    trails: [Vec4; PRINTS / 6],
}

impl Surface {
    fn is_skin(&self) -> bool {
        self.kind.x == 0.0 && matches!(self.kind.w, 6.0 | BENDS_SKIN)
    }

    fn is_hair(&self) -> bool {
        self.kind.x == 0.0 && self.kind.w == HAIR
    }

    /// It glows by what it is told, not by the nearest of the area's lamps.
    pub fn by_itself(&mut self) {
        self.kind.w = 0.0;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Plain,
    Land,
    Leaf,
    Grass,
    Rock,
    /// Whitewashed walls: big courses under many coats of paint.
    Whitewash,
    /// Small laid stones: trim, steps, plinths, the fire ring.
    Laid,
    /// Weathered boards.
    Wood,
    /// A lamplit room seen through a window.
    Room,
    /// Plated bark on a living tree. Sways with it.
    Bark,
    /// Wood in a fire: black, with fire in the cracks.
    Char,
    /// The bed under it.
    Coals,
    /// Wood the sea has had: grey, split along the grain.
    Drift,
    /// Low plants and straw: `herbs.rs`.
    Herb,
    /// Slates above, bare boards underneath.
    Roof,
    /// Glass you can see through, from a house you can walk into.
    Pane,
    /// Weed in the sea, drawn after it: `sea_life.rs`.
    SeaPlant,
    /// Shells and what the tide left.
    Shore,
}

fn press(prints: &mut [Vec4; PRINTS], trails: &mut [Vec4; PRINTS / 6], count: usize, print: Vec4) {
    let k = count % PRINTS;
    prints[k] = print;
    let six = &prints[k / 6 * 6..][..6];
    let there = || six.iter().filter(|p| p.zw().length_squared() > 0.5).map(|p| p.xy());
    let middle = there().sum::<Vec2>() / there().count().max(1) as f32;
    // A print is 0.3 m long at most, as the shader looks.
    let reach = there().map(|p| p.distance(middle)).fold(0.0, f32::max) + 0.3;
    trails[k / 6] = Vec4::new(middle.x, middle.y, reach * reach, 0.0);
}

impl Surface {
    /// One more footprint, in place of the oldest.
    pub fn tread(&mut self, count: usize, print: Vec4) {
        press(&mut self.prints, &mut self.trails, count, print);
    }
}

impl PaintedLight {
    /// Leaves with felt on them, that the sun shines through.
    pub fn mullein(area: &CurrentArea) -> Self {
        let mut light = Self::new(area, Kind::Leaf);
        light.surface.kind.w = 4.0;
        light
    }

    /// Grass and herbs have no sand or rock on them, so their recipes' colours go
    /// there: `kind.x` 3 and 13 in painted.wesl.
    pub fn tinted(area: &CurrentArea, kind: Kind, colours: [[f32; 3]; 4]) -> Self {
        let mut light = Self::new(area, kind);
        let [a, b, c, d] = colours.map(|c| Vec3::from(c).extend(1.0));
        (light.surface.sand, light.surface.wet, light.surface.rock, light.surface.path) = (a, b, c, d);
        light
    }

    /// Stone in fresh water, wet and mossy as its own colours say.
    pub fn wet_stone(area: &CurrentArea) -> Self {
        let mut stone = Self::new(area, Kind::Rock);
        stone.surface.kind.w = 6.0;
        stone
    }

    /// Single leaves, seen from close by, that glow with the sun behind them.
    pub fn thin_leaf(area: &CurrentArea) -> Self {
        let mut leaf = Self::new(area, Kind::Leaf);
        leaf.surface.kind.w = 9.0;
        leaf
    }

    /// Ground and loose stones of land in tiles: dark between high and low water, with green weed on the ground's rock.
    pub fn tidal(area: &CurrentArea, kind: Kind) -> Self {
        let mut land = Self::new(area, kind);
        land.surface.kind.w = 7.0;
        land
    }

    /// The same, but all of it grey, as the bare rock of the hill.
    pub fn grey_stone(area: &CurrentArea) -> Self {
        let mut stone = Self::wet_stone(area);
        stone.surface.kind.w = 8.0;
        stone
    }

    /// Bark in colours of its own, dark, light and moss, with no red in it: `kind.x` 9 in painted.wesl.
    pub fn thorn(area: &CurrentArea, [dark, light, moss]: [[f32; 3]; 3]) -> Self {
        let mut bark = Self::tinted(area, Kind::Bark, [dark, light, moss, light]);
        bark.surface.kind.w = 5.0;
        bark
    }

    pub fn new(area: &CurrentArea, kind: Kind) -> Self {
        let look = &area.def.look;
        let (code, sway) = match kind {
            Kind::Plain => (0.0, 0.0),
            Kind::Land => (1.0, 0.0),
            Kind::Leaf => (2.0, look.wind),
            Kind::Grass => (3.0, look.wind),
            Kind::Rock => (4.0, 0.0),
            Kind::Whitewash => (5.0, 0.0),
            Kind::Laid => (6.0, 0.0),
            Kind::Wood => (7.0, 0.0),
            Kind::Room => (8.0, 0.0),
            Kind::Bark => (9.0, look.wind),
            Kind::Char => (10.0, 0.0),
            Kind::Coals => (11.0, 0.0),
            Kind::Drift => (12.0, 0.0),
            Kind::Herb => (13.0, look.wind),
            Kind::Roof => (14.0, 0.0),
            Kind::Pane => (15.0, 0.0),
            Kind::SeaPlant => (16.0, 0.0),
            Kind::Shore => (17.0, 0.0),
        };
        let c = |v: [f32; 3]| Vec3::from(v).extend(1.0);
        Self {
            lamp_map: area.lamp_map.clone(),
            ripples: None,
            lifted: None,
            lamps: true,
            first: true,
            corners: CORNERS,
            nearby: NEARBY,
            scan: None,
            air: Air::of(area),
            surface: Surface {
                kind: Vec4::new(code, sway, area.def.water_level_y.unwrap_or(-1000.0), 0.0),
                sand: c(look.sand),
                wet: c(look.wet_sand),
                grass: c(look.grass),
                grass_dry: c(look.grass_dry),
                rock: c(look.rock),
                rock_dark: c(look.rock_dark),
                path: c(look.path),
                prints: [Vec4::ZERO; PRINTS],
                pool: Vec4::ZERO,
                rings: [Vec4::ZERO; RINGS],
                roof: Vec4::ZERO,
                wood: area.def.wood.map_or(Vec4::ZERO, |w| Vec4::new(w.at.x, w.at.y, w.wide, 0.0)),
                grove: area.def.grove.map_or(Vec4::ZERO, |w| Vec4::new(w.at.x, w.at.y, w.wide, 0.0)),
                trails: [Vec4::ZERO; PRINTS / 6],
            },
        }
    }
}

impl PaintedLight {
    /// What is under the roof of an open shed is not lit by the blue above it. Places in the world.
    pub fn under_roof(&mut self, middle: Vec2, half: Vec2) {
        self.surface.roof = Vec4::new(middle.x, middle.y, half.x, half.y);
    }

    /// Its glow comes and goes with the lamps.
    pub fn lit_at_dusk(&mut self) {
        self.surface.kind.w = 1.0;
    }

    /// One's own clothes, looked down on: without the bright rim other things have.
    pub fn worn(&mut self) {
        self.surface.kind.w = WORN;
    }

    /// What it is woven or cut from, `Stuff` in cloth.wesl: its number, and how many metres its picture is wide. `color` is what the
    /// picture is multiplied with. `fabric`: whether that is painted, and whether from a scan; rain goes by the number all the same.
    /// In places of the footprints, which only the ground shows.
    pub fn is_of(&mut self, stuff: [f32; 2], color: LinearRgba, fabric: [bool; 2]) {
        self.surface.prints[4] = Vec4::new(stuff[0], 1.0 / (color.red + color.green + color.blue).max(0.001), if fabric[0] { stuff[1] } else { 0.0 }, 0.0);
        if let (true, true, Some((scan, wide))) = (fabric[0], fabric[1], super::scans::of(stuff[0])) {
            (self.scan, self.surface.prints[4].w) = (Some(scan), wide);
        }
    }

    /// Boards and posts painted finer, `board` in cloth.wesl, or from a scan. So far only those of the smithy's shed: a sample.
    pub fn finer_wood(&mut self, scanned: bool) {
        if self.surface.kind.x == 7.0 {
            self.is_of([7.0, 1.0], LinearRgba::WHITE, [true, scanned]);
        }
    }

    /// The glass of a lamp somebody carries, which burns by day as well.
    pub fn keep_lit(&mut self) {
        self.surface.kind.w = 0.0;
    }

    /// Never under water, however low it lies: a boat. The sway says so, below zero.
    pub fn keep_dry(&mut self) {
        self.surface.kind.y = -1.0;
    }

    /// An animal whose spine the shader bends: `beasts.rs`.
    pub fn bends(&mut self) {
        // With the skin of people or without.
        self.surface.kind.w = if self.surface.kind.w == 6.0 { BENDS_SKIN } else { BENDS };
    }

    /// How it runs now. In the places of the footprints, which only the ground shows.
    pub fn spine(&mut self, runs: [Vec4; 3]) {
        self.surface.prints[..3].copy_from_slice(&runs);
    }

    /// How much of the sky is shut out where a body stands, 0 to 1. In a place of the footprints too, after those of `spine`.
    pub fn shut_in(&mut self, dark: f32) {
        self.surface.prints[3].x = dark;
    }

    /// What it is, by the numbers of painted.wesl.
    #[cfg(feature = "measure")]
    pub fn number(&self) -> f32 {
        self.surface.kind.x
    }

    /// Burning: black, with fire in the cracks, which goes out after `until` on the clock of the shaders. Told once, in a place of
    /// the footprints; one more than it is, for 0 is what never goes out.
    pub fn char_it(&mut self, until: f32) {
        self.surface.kind.x = 10.0;
        self.surface.prints[3].z = until.rem_euclid(3600.0) + 1.0;
    }
}

impl MaterialExtension for PaintedLight {
    fn vertex_shader() -> ShaderRef {
        "shaders/painted.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/painted.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/painted_depth.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "shaders/painted_depth.wesl".into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.wet && let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("WET".into());
        }
        for (wanted, name) in [(key.bind_group_data.mullein, "MULLEIN"), (key.bind_group_data.bed, "SEA_BED")] {
            if !wanted {
                continue;
            }
            descriptor.vertex.shader_defs.push(name.into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push(name.into());
            }
        }
        for (wanted, name) in [(key.bind_group_data.leaves, "LEAVES"), (key.bind_group_data.bark, "BARK"), (key.bind_group_data.scanned, "SCANNED")] {
            if wanted && let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push(name.into());
            }
        }
        if let Some(fragment) = &mut descriptor.fragment {
            // Burning wood was something else before: `char_it`.
            match key.bind_group_data.kind {
                RARE => fragment.shader_defs.push("RARE".into()),
                TOLD => {}
                kind => fragment.shader_defs.push(format!("KIND_{kind}").into()),
            }
            if key.bind_group_data.usual {
                fragment.shader_defs.push("USUAL".into());
            }
            if key.bind_group_data.lamps {
                fragment.shader_defs.push("LAMPS".into());
            }
        }
        #[cfg(feature = "measure")]
        if std::env::var("MEASURE_PLAIN").is_ok() && let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("PLAIN".into());
        }
        if key.bind_group_data.lifted {
            descriptor.vertex.shader_defs.push("LIFTED".into());
        }
        if key.bind_group_data.bends {
            descriptor.vertex.shader_defs.push("BENDS".into());
        }
        if key.bind_group_data.small {
            descriptor.vertex.shader_defs.push("SMALL".into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push("SMALL".into());
            }
        } else if let Some(fragment) = &mut descriptor.fragment {
            // Said the other way too: air.wesl is shared by shaders that say neither.
            fragment.shader_defs.push("LARGE".into());
            fragment.shader_defs.push("CORNER_MAP".into());
        }
        if key.bind_group_data.skin
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("SKIN".into());
        }
        if key.bind_group_data.hair
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("HAIR".into());
        }
        // What hangs on bones and is blended is the soft second copy of hair (bones.rs): only its fringe is worth its paint.
        if let Some(fragment) = &mut descriptor.fragment
            && fragment.targets.iter().flatten().any(|t| t.blend == Some(BlendState::ALPHA_BLENDING))
            && descriptor.vertex.shader_defs.iter().any(|d| *d == "SKINNED".into())
        {
            fragment.shader_defs.push("FRINGE".into());
        }
        if key.bind_group_data.tower
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("TOWER".into());
        }
        if key.bind_group_data.hides
            && let Some(depth) = &mut descriptor.depth_stencil
        {
            depth.depth_write_enabled = Some(true);
        }
        if known_first(key.bind_group_data.first, key.mesh_key) {
            if descriptor.vertex.shader_defs.iter().any(|d| *d == "PREPASS_PIPELINE".into()) {
                // Its fragments ask for nothing new: who is cut out is so there already.
                descriptor.vertex.shader_defs.push("FADES_TOO".into());
            } else if let Some(depth) = &mut descriptor.depth_stencil {
                // A program that may throw a pixel away and writes depth is run before the card knows whether the pixel is hidden.
                depth.depth_write_enabled = Some(false);
            }
        }
        Ok(())
    }
}

/// What is hidden is painted all the same, though the camera is ready to spare it: `depth off` in the console.
#[derive(Resource, Default, PartialEq)]
pub struct Unspared(pub bool);

/// Whether turf seen from afar has tussocks: `far_tussocks` in assets/switches.json, told to every surface with its air.
#[derive(Resource, Default, PartialEq)]
pub struct Tussocks(pub bool);

/// Whether twilight has all its colours, `rich_sky` in assets/switches.json; whether what is low has frost, `low_frost`; whether rain
/// wets each thing in its own way, `rain_by_kind`. Told like `Tussocks`.
#[derive(Resource, Default, PartialEq)]
pub struct RichSky(pub bool, pub bool, pub bool);

pub struct PaintedPlugin;

impl Plugin for PaintedPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<Painted>::default())
            .init_resource::<LandPaint>()
            .init_resource::<Unspared>()
            .init_resource::<Tussocks>()
            .init_resource::<RichSky>()
            .add_systems(PreStartup, |mut images: ResMut<Assets<Image>>| {
                _ = images.insert(CORNERS.id(), corners());
                _ = images.insert(NEARBY.id(), nothing_near());
            })
            .add_systems(OnEnter(AppState::Loading), |mut lands: ResMut<LandPaint>| lands.0.clear())
            .add_systems(Update, (light_skin, leaves_first, |switches: Res<Switches>, mut tussocks: ResMut<Tussocks>, mut rich: ResMut<RichSky>| {
                tussocks.set_if_neq(Tussocks(switches.on("far_tussocks")));
                rich.set_if_neq(RichSky(switches.on("rich_sky"), switches.on("low_frost"), switches.on("rain_by_kind")));
            }))
            .add_observer(paint_scene);
    }
}

/// Skin with a sun of its own or without, `new_skin` in assets/switches.json: told to every skin there is and every one that comes.
/// Hair the same way: `new_hair`.
fn light_skin(switches: Res<Switches>, mut came: MessageReader<AssetEvent<Painted>>, mut painted: ResMut<Assets<Painted>>, mut was: Local<Option<(bool, bool)>>) {
    let on = (switches.on("new_skin"), switches.on("new_hair"));
    let new: Vec<AssetId<Painted>> = came.read().filter_map(|e| if let AssetEvent::Added { id } = e { Some(*id) } else { None }).collect();
    let which = if *was == Some(on) { new } else { painted.ids().collect() };
    *was = Some(on);
    for id in which {
        let of = |s: &Surface| if s.is_skin() { Some(f32::from(on.0)) } else { s.is_hair().then_some(f32::from(on.1)) };
        let Some(says) = painted.get(id).and_then(|p| of(&p.extension.surface)) else { continue };
        // Looked at first: whatever is taken to be changed goes to the card again.
        if painted.get(id).is_some_and(|p| p.extension.surface.prints[3].y != says)
            && let Some(mut paint) = painted.get_mut(id)
        {
            paint.extension.surface.prints[3].y = says;
        }
    }
}

/// Leaves drawn beforehand write no depth a second time, `leaves_first` in assets/switches.json; they do again with `depth off`
/// in the console, for then nothing is drawn beforehand. Every leaf there is and every one that comes is told.
fn leaves_first(switches: Res<Switches>, unspared: Res<Unspared>, mut came: MessageReader<AssetEvent<Painted>>, mut painted: ResMut<Assets<Painted>>, mut was: Local<Option<bool>>) {
    let on = switches.on("leaves_first") && !unspared.0;
    let new: Vec<AssetId<Painted>> = came.read().filter_map(|e| if let AssetEvent::Added { id } = e { Some(*id) } else { None }).collect();
    let which = if *was == Some(on) { new } else { painted.ids().collect() };
    *was = Some(on);
    for id in which {
        // Looked at first, as in `light_skin`.
        if painted.get(id).is_some_and(|p| p.extension.surface.kind.x == 2.0 && p.extension.first != on)
            && let Some(mut paint) = painted.get_mut(id)
        {
            paint.extension.first = on;
        }
    }
}

/// What a piece of somebody is made of, by the names of `dressed`. Only hair is cut out of a picture, and only lashes are seen through without one.
pub(super) fn made_of(skin: bool, paint: &StandardMaterial) -> &'static str {
    match paint.alpha_mode {
        _ if skin => "PaintSkin",
        AlphaMode::Mask(_) | AlphaMode::Blend | AlphaMode::AlphaToCoverage if paint.base_color_texture.is_some() => "PaintHair",
        AlphaMode::Blend => "PaintLashes",
        _ => "PaintCloth",
    }
}

/// What Blender calls `name` as the game paints it; `base` is what the file has for it.
pub(super) fn dressed(name: &str, mut base: StandardMaterial, area: &CurrentArea) -> Painted {
    base.fog_enabled = false;
    let kind = match name {
        // The laboratory brings the turf of its roof along.
        "Land" | "Lab_Turf" => Kind::Land,
        "Rock" => Kind::Rock,
        "Bark" => Kind::Bark,
        "Charred_Log" => Kind::Char,
        "Coals" => Kind::Coals,
        "Drift" => Kind::Drift,
        n if n.starts_with("Leaf") => Kind::Leaf,
        "PBR_LighthouseStucco" => Kind::Whitewash,
        "PBR_StoneSlates" => Kind::Laid,
        "Roof_SlateShingle" => Kind::Roof,
        "PBR_DockPlanks" | "PBR_DarkTimber" => Kind::Wood,
        "Emissive_WindowInterior" | "Emissive_WindowFar" => Kind::Room,
        "Glass_HouseLit" | "Glass_House" => Kind::Pane,
        _ => Kind::Plain,
    };
    if kind != Kind::Plain && kind != Kind::Wood {
        // Coloured by the shader or the vertices, not by Blender's default.
        base.base_color = Color::WHITE;
        base.base_color_texture = None;
        base.normal_map_texture = None;
        base.metallic_roughness_texture = None;
        base.perceptual_roughness = 0.92;
        base.alpha_mode = AlphaMode::Opaque;
    }
    if kind == Kind::Leaf {
        base.cull_mode = None;
        if matches!(name, "Leaf_Pine" | "Leaf_Redwood" | "Leaf_Rowan" | "Leaf_Oak" | "Leaf_Alder") {
            // Only needles are drawn; the shader throws away what is between them.
            // Nothing goes by alpha, which says how much a leaf moves: hence 0.
            base.alpha_mode = AlphaMode::Mask(0.0);
        }
    }
    if kind == Kind::Pane {
        // Seen from inside it is not there at all.
        base.alpha_mode = AlphaMode::Blend;
        base.cull_mode = Some(Face::Back);
        base.double_sided = false;
    }
    if kind == Kind::Wood {
        let dark = name == "PBR_DarkTimber";
        let [r, g, b] = if dark { [0.115, 0.080, 0.056] } else { [0.225, 0.170, 0.122] };
        base.base_color = Color::linear_rgb(r, g, b);
        base.base_color_texture = None;
        base.normal_map_texture = None;
        base.metallic_roughness_texture = None;
        base.metallic = 0.0;
        base.perceptual_roughness = 0.88;
    }
    if name.starts_with("PaintSkin") && base.metallic_roughness_texture.is_some() {
        // No metal: the blue of that picture is how strong skin shines, and skin.wesl takes it from here.
        base.metallic = 1.0;
    }
    let mut extension = PaintedLight::new(area, kind);
    extension.surface.kind.w = match name {
        "Lantern_Glass" => 1.0,
        "Emissive_Fresnel" => 2.0,
        "Glass_LanternRoom" => 3.0,
        "Indoor_Limewash" => 4.0,
        // Hands and such, and the faces, each with a picture of its own: "PaintSkin_Mara".
        n if n.starts_with("PaintSkin") => 6.0,
        "PaintHair" => HAIR,
        "PaintLashes" => LASHES,
        // Its vertex colours are light: `LAB_LIGHT` in painted.wesl. What glows by itself or is glass has none.
        n if n.starts_with("Lab_") && !["Lab_Glow", "Lab_Screen", "Lab_Pane", "Lab_Turf"].iter().any(|its| n.starts_with(its)) => LAB,
        n if n.starts_with("Wolf_") => EDGED,
        _ => 0.0,
    };
    Painted { base, extension }
}

fn paint_scene(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    parts: Query<(&MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>, &Mesh3d)>,
    shapes: Query<&ChildOf>,
    names: Query<&Name>,
    standard: Res<Assets<StandardMaterial>>,
    mut painted: ResMut<Assets<Painted>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lands: ResMut<LandPaint>,
    (area, switches): (Res<CurrentArea>, Res<Switches>),
) {
    let clear = switches.on("real_windows");
    let mut done: HashMap<AssetId<StandardMaterial>, Handle<Painted>> = HashMap::default();
    let mut land = None;
    let mut whole = None;
    let mut glass: Option<Handle<Painted>> = None;
    let mut strokes: HashMap<AssetId<Mesh>, Handle<Mesh>> = HashMap::default();
    for part in children.iter_descendants(ready.entity) {
        let Ok((material, name, mesh)) = parts.get(part) else { continue };
        if name.is_some_and(|n| n.0 == "Sea") {
            continue;
        }
        let handle = done.entry(material.0.id()).or_insert_with(|| {
            let name = name.map_or("", |n| n.0.as_str());
            let mut paint = dressed(name, standard.get(&material.0).cloned().unwrap_or_default(), &area);
            if clear && name.starts_with("Glass_House") {
                paint.extension.surface.kind.w = CLEAR;
            }
            if clear && name == "Emissive_WindowFar" {
                paint.extension.surface.kind.w = CLEAR_TOWER;
            }
            let paint = painted.add(paint);
            if name == "Land" {
                land = Some(paint.clone());
            }
            paint
        });
        commands
            .entity(part)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(MeshMaterial3d(handle.clone()));
        // The windows of the tower, with its real inside behind them: `TowerPane` in indoors.rs shows one or the other.
        if clear
            && name.is_some_and(|n| n.0 == "Emissive_WindowFar")
            && let Ok(object) = shapes.get(part)
            && names.get(object.parent()).is_ok_and(|n| n.as_str().starts_with("Station_Tower_Sashes"))
        {
            let glass = glass.get_or_insert_with(|| {
                let mut paint = dressed("Glass_House", standard.get(&material.0).cloned().unwrap_or_default(), &area);
                paint.extension.surface.kind.w = CLEAR_TOWER;
                painted.add(paint)
            });
            commands.entity(part).insert(TowerPane::Painted);
            commands.spawn((Mesh3d(mesh.0.clone()), MeshMaterial3d(glass.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, TowerPane::Clear, ChildOf(object.parent())));
        }
        if name.is_some_and(|n| n.0 == "Leaf_Far" || n.0.starts_with("Glass_House")) {
            // Further off than any shadow is drawn; or glass, which has none.
            commands.entity(part).insert(NotShadowCaster);
        }
        if name.is_some_and(|n| n.0 == "Leaf_Pine") {
            let needles = &area.recipes.needles;
            // The pines at the edge of the woods are the near ones over again: one mesh, many trees.
            let solid = match strokes.get(&mesh.0.id()) {
                Some(made) => Mesh3d(made.clone()),
                None => {
                    let Some(made) = meshes.get(&mesh.0).and_then(|m| solid(m, needles)) else {
                        warn!("needles without cards to make them from");
                        continue;
                    };
                    let made = meshes.add(made);
                    strokes.insert(mesh.0.id(), made.clone());
                    Mesh3d(made)
                }
            };
            let paint = whole.get_or_insert_with(|| {
                let mut paint = painted.get(&*handle).expect("just made").clone();
                paint.base.alpha_mode = AlphaMode::Opaque;
                // Lit as part of their tuft, whichever side of a stroke this is.
                paint.base.double_sided = false;
                painted.add(paint)
            });
            let paint = MeshMaterial3d(paint.clone());
            let range = |from, to| VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) };
            commands.entity(part).insert((NotShadowCaster, range(0.0, needles.needles_to)));
            commands.spawn((ChildOf(part), solid.clone(), paint.clone(), NotShadowCaster, range(needles.needles_to, 10_000.0)));
            // A shadow does not show single needles: the strokes throw it, unseen.
            if needles.shadow {
                commands.spawn((ChildOf(part), solid, paint, SHADOW_ONLY));
            }
        }
        if let Ok(object) = shapes.get(part)
            && names.get(object.parent()).is_ok_and(|n| n.starts_with("Slates_"))
        {
            slates::lay(&mut commands, &mut meshes, part, &mesh.0, &handle);
        }
    }
    if let Some(land) = land {
        lands.0.push(land);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_leaves_that_are_cut_alike_twice_leave_the_depth_alone() {
        let (first, cut, fades) = (MeshPipelineKey::DEPTH_PREPASS, MeshPipelineKey::MAY_DISCARD, MeshPipelineKey::VISIBILITY_RANGE_DITHER);
        assert!(known_first(true, first) && known_first(true, first | cut) && known_first(true, first | cut | fades));
        // Whole leaves that may fade; an eye for which nothing is drawn beforehand; switched off.
        assert!(!known_first(true, first | fades) && !known_first(true, cut) && !known_first(false, first | cut));
    }

    #[test]
    fn no_footprint_lies_outside_its_six() {
        let mut prints = [Vec4::ZERO; PRINTS];
        let mut trails = [Vec4::ZERO; PRINTS / 6];
        for step in 0..PRINTS * 2 + 5 {
            let turn = step as f32 * 0.4;
            let print = Vec4::new(300.0 + step as f32 * 0.5, -80.0 + turn.sin() * 3.0, turn.cos(), turn.sin());
            press(&mut prints, &mut trails, step, print);
            for (k, print) in prints.iter().enumerate().filter(|(_, p)| p.zw().length_squared() > 0.5) {
                let six = trails[k / 6];
                assert!(print.xy().distance(six.xy()) + 0.299 <= six.z.sqrt() + 0.001, "print {k} after step {step}");
            }
        }
        // The six that are being trodden over hold the oldest steps and the newest, and reach as far as the whole trail.
        assert!(trails.iter().filter(|six| six.z > 25.0).count() <= 1, "the others lie close together");
    }

    #[test]
    fn the_noise_runs_on_without_a_seam() {
        let dots = corners().data.unwrap();
        let side = AGAIN as usize;
        let at = |x: usize, z: usize| &dots[((z % side) * side + x % side) * 4..][..4];
        for (x, z) in [(0, 0), (5, 9), (side / 2 - 1, 40), (side / 2, side / 2), (200, side / 2 - 1), (side - 1, 3), (17, side - 1), (side - 1, side - 1)] {
            assert_eq!((at(x, z)[1], at(x, z)[2], at(x, z)[3]), (at(x + 1, z)[0], at(x, z + 1)[0], at(x + 1, z + 1)[0]), "at {x} {z}");
        }
        // The very numbers that the shader works out, on both sides of the middle.
        assert_eq!(at(3, 7)[0], (corner(3, 7) * 255.0).round() as u8);
        assert_eq!(at(side - 3, side - 7)[0], (corner(-3, -7) * 255.0).round() as u8);
        // And no patch of it lighter than another.
        let mean = dots.iter().map(|d| *d as f64).sum::<f64>() / dots.len() as f64;
        assert!((mean - 127.5).abs() < 1.0, "{mean}");
    }
}
