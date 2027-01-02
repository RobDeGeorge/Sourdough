//! An area is one place in the world: a folder in `assets/areas`.
//!
//! `area.json` and `places.json` are written by hand; `layout.json` and
//! `scene.glb` come out of Blender. docs/areas.md is the guide. This module
//! loads all four and moves the player from one area to another.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy::prelude::*;
use half::f16;
use serde::Deserialize;
use std::collections::HashMap;
use std::marker::PhantomData;

use crate::messages::{ToGame, ToUi};
use crate::recipes::{RecipeFile, RecipeHandles, Recipes};
use crate::state::{AppState, NotYet};
use crate::switches::Switches;
use crate::world::tune::{Tune, Tuned};

const FIRST_AREA: &str = "twinmoon_cove";
/// The island the cove lies in. With the switch `island` on, whoever goes to the cove comes here.
#[cfg(not(target_arch = "wasm32"))]
const ISLAND: &str = "island_cove";
pub const FIRST_SPAWN: &str = "start";
/// Shaders that others import. Nothing is drawn before these are here: a shader
/// that cannot find its import complains, and what it paints comes late.
const SHARED_SHADERS: [&str; 8] = ["shaders/air.wesl", "shaders/bed.wesl", "shaders/cloth.wesl", "shaders/cloud.wesl", "shaders/hair.wesl", "shaders/metal.wesl", "shaders/sea_life.wesl", "shaders/skin.wesl"];

/// `area.json`: what the place is called and how it feels.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
pub struct AreaDef {
    pub name: String,
    /// `null` for a place with no sea.
    pub water_level_y: Option<f32>,
    /// How far short of the edge of the ground the player is stopped.
    #[serde(default = "default_edge_margin")]
    pub edge_margin: f32,
    #[serde(default)]
    pub look: Look,
    /// Its land is too large to load whole: `world/tiles.rs`.
    #[serde(default)]
    pub tiles: bool,
    /// The scene has ground of its own, set into the middle of that land: metres
    /// from its middle to its edges. Made by `blender/set_in.py`.
    #[serde(default)]
    pub own_ground: Option<f32>,
    /// The place that was set into it, by its own name. It lies there with the same coordinates, so
    /// what was left in that place is found here too: `is_here`.
    #[serde(default)]
    pub holds: Option<String>,
    /// What stands on that land, and where it likes to: `world/strewn.rs`.
    #[serde(default)]
    pub strewn: Vec<crate::world::strewn::Rule>,
    /// Where trees stand so close that needles lie there and no grass grows: `world/wood.rs`.
    #[serde(default)]
    pub wood: Option<crate::world::wood::Wood>,
    /// The floor under the redwoods: their litter, sorrel and fern instead of turf.
    #[serde(default)]
    pub grove: Option<crate::world::wood::Wood>,
    /// Whether thorn trees and heather grow on that land: `world/heath.rs`.
    #[serde(default)]
    pub heaths: Option<crate::world::heath::HeathRule>,
    pub gulls: Option<GullsDef>,
    #[serde(default)]
    pub fireflies: Option<FirefliesDef>,
    /// Whatever stands in the light of a window: middle, then how far it
    /// reaches sideways and up. At most four; each shades like an egg.
    #[serde(default)]
    pub window_screens: Vec<[f32; 5]>,
    /// A house to walk about in: `src/world/indoors.rs`.
    #[serde(default)]
    pub house: Option<HouseDef>,
    /// Where the ship stands: `src/world/ship.rs`.
    #[serde(default)]
    pub ship: Option<ShipDef>,
}

impl AreaDef {
    /// Is this place, called `id`, `area` itself, or was that one set into it?
    pub fn has(&self, id: &str, area: &str) -> bool {
        id == area || self.holds.as_deref() == Some(area)
    }

    /// The place set into this one, if there is one.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn held(&self) -> Option<Held> {
        Some(Held { area: self.holds.clone()?, half: self.own_ground? })
    }
}

/// A place that lies within a larger one, at the same coordinates. What is left on its ground is
/// written down under its own name, so it is found from there and from here, whichever one opens.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub area: String,
    /// Metres from the middle to the edges of its ground. Past that it had other land.
    half: f32,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl Held {
    #[cfg(test)]
    pub fn new(area: &str, half: f32) -> Self {
        Self { area: area.into(), half }
    }

    fn ground(&self, at: [f32; 3]) -> bool {
        at[0].abs().max(at[2].abs()) <= self.half
    }

    /// The name to write beside something left `at` a spot of the place `id`.
    pub fn name<'a>(held: Option<&'a Self>, id: &'a str, at: [f32; 3]) -> &'a str {
        held.filter(|h| h.ground(at)).map_or(id, |h| &h.area)
    }

    /// Does something with the name `area` beside it, left `at` a spot, belong to the place `id`?
    pub fn is_here(held: Option<&Self>, id: &str, area: &str, at: [f32; 3]) -> bool {
        area == id || held.is_some_and(|h| h.area == area && h.ground(at))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShipDef {
    /// x and z.
    pub at: [f32; 2],
    /// Where her bow points, in degrees: 0 is north, 90 east.
    pub facing: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HouseDef {
    /// Its middle, x and z.
    pub middle: [f32; 2],
    /// Degrees it is turned anticlockwise, seen from above.
    pub turn: f32,
    /// Outside, east to west and south to north before turning.
    pub size: [f32; 2],
    pub floor: f32,
    pub ceiling: f32,
    /// West, east, south and north side of each room, from the south-west
    /// corner of the house, to the middle of the walls between them.
    pub rooms: Vec<[f32; 4]>,
    /// Where the smoke of a fire indoors comes out.
    #[serde(default)]
    pub chimney: Option<[f32; 3]>,
    #[serde(default)]
    pub tower: Option<TowerDef>,
}

/// A round tower with a room in front of it, and the way through its wall. All
/// of it is one room, the last of `MAX_ROOMS`. `blender/lib/tower_inside.py`.
#[derive(Debug, Clone, Deserialize)]
pub struct TowerDef {
    pub middle: [f32; 2],
    pub floor: f32,
    pub ceiling: f32,
    /// Of the well inside.
    pub radius: f32,
    /// Degrees from +x towards -z that the door looks.
    pub faces: f32,
    /// How far out the room in front begins and ends, half its width, its top.
    pub front: [f32; 4],
    /// Half the width of the way through, and its height.
    pub way: [f32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct GullsDef {
    pub count: usize,
    /// The middle of their circling, and the lowest they like to be.
    pub over: [f32; 3],
    /// Roughly where they settle; they stand on whatever is just below.
    pub perches: Vec<[f32; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FirefliesDef {
    pub count: usize,
    /// Patches they keep to: x, z and how far out.
    pub around: Vec<[f32; 3]>,
}

fn default_edge_margin() -> f32 {
    2.0
}

/// The colours and air of a place. Anything left out of `area.json` is the
/// usual painted dusk. Colours are linear, 0 to 1.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub horizon: [f32; 3],
    pub low_sky: [f32; 3],
    pub mid_sky: [f32; 3],
    pub zenith: [f32; 3],
    /// Added low in the sky where the sun went down.
    pub sunset: [f32; 3],
    pub clouds: f32,
    pub moonlight: [f32; 3],
    /// Strength of the moon as a light, in lux.
    pub moon_lux: f32,
    /// How much the sky itself lights things: what keeps shadows from going black.
    pub sky_light: f32,
    /// Light thrown back up by the ground.
    pub bounce: [f32; 3],
    pub haze: f32,
    pub sea_mist: f32,
    pub sea_mist_height: f32,
    /// How strongly lamps light the air around them.
    pub lamp_glow: f32,
    /// How bright lit windows are on what they shine on.
    pub window_light: f32,
    /// How far leaves are pushed, in metres.
    pub wind: f32,
    pub sand: [f32; 3],
    pub wet_sand: [f32; 3],
    pub grass: [f32; 3],
    pub grass_dry: [f32; 3],
    pub rock: [f32; 3],
    pub rock_dark: [f32; 3],
    pub path: [f32; 3],
    pub deep_water: [f32; 3],
    pub shallow_water: [f32; 3],
    pub foam: [f32; 3],
}

impl Default for Look {
    fn default() -> Self {
        Self {
            horizon: [0.62, 0.27, 0.17],
            low_sky: [0.25, 0.125, 0.21],
            mid_sky: [0.060, 0.070, 0.165],
            zenith: [0.016, 0.026, 0.080],
            sunset: [0.40, 0.14, 0.035],
            clouds: 1.0,
            moonlight: [1.0, 0.90, 0.80],
            moon_lux: 2700.0,
            sky_light: 0.95,
            bounce: [0.075, 0.055, 0.075],
            haze: 0.0024,
            sea_mist: 0.0035,
            sea_mist_height: 5.0,
            lamp_glow: 0.011,
            window_light: 17.0,
            wind: 0.16,
            sand: [0.44, 0.31, 0.215],
            wet_sand: [0.125, 0.092, 0.070],
            grass: [0.062, 0.100, 0.058],
            grass_dry: [0.165, 0.145, 0.062],
            rock: [0.235, 0.207, 0.192],
            rock_dark: [0.085, 0.077, 0.086],
            path: [0.30, 0.205, 0.145],
            deep_water: [0.010, 0.030, 0.060],
            shallow_water: [0.030, 0.085, 0.095],
            foam: [0.95, 0.88, 0.86],
        }
    }
}

/// `layout.json`: where things are, exported from Blender.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
pub struct Layout {
    pub bounds: Bounds,
    pub spawns: HashMap<String, SpawnDef>,
    pub lights: Vec<LightDef>,
    pub beacons: Vec<BeaconDef>,
    #[serde(default)]
    pub windows: Vec<WindowDef>,
    /// Names of things that swing from their origin.
    #[serde(default)]
    pub hangs: Vec<String>,
    pub interactables: Vec<InteractableDef>,
    #[serde(default)]
    pub seats: Vec<SeatDef>,
    /// Objects that are not simply solid as drawn, by name.
    pub solids: HashMap<String, SolidDef>,
    /// Plain shapes for things that look worn: every stave and board that sticks out
    /// would have to be walked and tumbled over. One piece for each material it had.
    #[serde(default)]
    pub shells: HashMap<String, Vec<Shell>>,
    /// Which object is solid as which of them.
    #[serde(default)]
    pub solid_as: HashMap<String, String>,
    /// How far each lamp's light gets, every way: blender/lib/reach.py.
    #[serde(default)]
    pub reach: String,
}

/// A plain shape to be solid as, instead of what is drawn.
#[derive(Debug, Clone, Deserialize)]
pub struct Shell {
    pub points: Vec<[f32; 3]>,
    pub faces: Vec<[u32; 3]>,
}

impl Shell {
    pub fn mesh(&self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points.clone())
            .with_inserted_indices(Indices::U32(self.faces.as_flattened().to_vec()))
    }
}

impl Layout {
    /// The pieces this object is solid as, if that is not what is drawn.
    pub fn shell_of(&self, name: &str) -> Option<&[Shell]> {
        self.shells.get(self.solid_as.get(name)?).map(Vec::as_slice)
    }

    /// The fire whose shadows move. Only one can.
    pub fn first_fire(&self) -> Option<usize> {
        self.lights.iter().position(|l| l.is_fire())
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Bounds {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SpawnDef {
    pub pos: [f32; 3],
    pub facing: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct LightDef {
    pub name: String,
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub watts: f32,
    /// Sparks rising from it.
    pub embers: u32,
    /// 0 is steady, 1 is a lantern flame.
    pub flicker: f32,
    /// It is part of the place, so its shadows are in `Layout::reach`.
    #[serde(default)]
    pub fixed: bool,
    /// It hangs, and moves in the wind.
    #[serde(default)]
    pub swings: bool,
}

/// Blender lamp watts to lumens, matched by eye.
const WATTS_TO_LUMENS: f32 = 480.0;

impl LightDef {
    pub fn is_fire(&self) -> bool {
        self.embers > 0
    }

    pub fn lumens(&self) -> f32 {
        self.watts * WATTS_TO_LUMENS * if self.is_fire() { 2.3 } else { 1.0 }
    }

    /// Between how the colours read on screen and as light: neither alone
    /// looks like flame on sand.
    pub fn tint(&self) -> Vec3 {
        Vec3::from(self.color.map(|c| c.powf(1.5)))
    }

    pub fn range(&self) -> f32 {
        if self.watts > 140.0 { 15.0 } else { 13.5 }
    }
}

/// Somewhere to sit: the middle of the seat, which way it looks, how long it is.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SeatDef {
    pub pos: [f32; 3],
    pub facing: [f32; 3],
    pub wide: f32,
}

/// A lit window, which throws light out over whatever is in front of it.
#[derive(Debug, Clone, Deserialize)]
pub struct WindowDef {
    pub pos: [f32; 3],
    pub out: [f32; 3],
    /// Width, then height.
    pub size: [f32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct BeaconDef {
    pub pos: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct InteractableDef {
    pub id: String,
    pub pos: [f32; 3],
    pub radius: f32,
    /// A door: the area it leads to, and the spawn there.
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum SolidDef {
    /// Walk straight through it.
    None,
    /// A smooth shell around it: cheaper, and nothing to snag on.
    Hull,
    /// Only an upright post at its origin is solid.
    Trunk { radius: f32, height: f32 },
    /// Not fixed down. Below 1000 kg per cubic metre it floats.
    Loose { density: f32 },
    /// Moored: rides the swell where it is.
    Boat,
}

/// `places.json`: named spots.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct Places {
    /// Named spots, for `tp` in the console and "near the porch" on a note.
    #[serde(default)]
    pub places: std::collections::BTreeMap<String, Spot>,
}

/// Where the eye is, and what it looks at.
#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct Spot {
    pub pos: [f32; 3],
    pub target: [f32; 3],
    #[serde(default)]
    pub flying: bool,
}

/// Where the player is, or is on the way to.
#[derive(Resource, Debug, Clone)]
pub struct Destination {
    pub area: String,
    pub spawn: String,
}

/// The loaded area.
#[derive(Resource)]
pub struct CurrentArea {
    pub id: String,
    pub def: AreaDef,
    pub layout: Layout,
    pub spawn: SpawnDef,
    /// How it differs from that while somebody is trying things out.
    pub tune: Tune,
    /// What grows here is made after these: `assets/recipes`.
    pub recipes: Recipes,
    /// `Layout::reach` as a picture, for the shaders.
    pub lamp_map: Handle<Image>,
}

/// Directions to a side of one lamp's square, and squares to a row.
pub const LAMP_SIDE: usize = 96;
pub const LAMPS_WIDE: usize = 4;
pub const LAMPS_TALL: usize = 6;

/// Metres that a full 16 bits of it stand for: `FARTHEST` in reach.py.
pub const FARTHEST: f32 = 40.0;
/// Bytes to a direction in the picture: four distances.
const BY_FOURS: usize = 8;

/// One lamp's square as the shader wants it, from its distances, two bytes each: at every direction, in metres, those of itself, the
/// next, the one below and the one below the next. `reaches` in painted.wesl asks for these four at once, and so reads once.
pub fn by_fours(found: &[u8]) -> Vec<u8> {
    let last = LAMP_SIDE - 1;
    let far = |x: usize, y: usize| {
        let at = (y.min(last) * LAMP_SIDE + x.min(last)) * 2;
        found.get(at..at + 2).map_or(FARTHEST, |two| u16::from_be_bytes([two[0], two[1]]) as f32 / 65535.0 * FARTHEST)
    };
    (0..LAMP_SIDE * LAMP_SIDE)
        .map(|k| (k % LAMP_SIDE, k / LAMP_SIDE))
        .flat_map(|(x, y)| [far(x, y), far(x + 1, y), far(x, y + 1), far(x + 1, y + 1)])
        .flat_map(|metres| f16::from_f32(metres).to_le_bytes())
        .collect()
}

/// Which bytes of the picture are line `y` of a lamp's square.
fn line_of(lamp: usize, y: usize) -> std::ops::Range<usize> {
    let (across, down) = (lamp % LAMPS_WIDE * LAMP_SIDE, lamp / LAMPS_WIDE * LAMP_SIDE);
    let start = ((down + y) * LAMP_SIDE * LAMPS_WIDE + across) * BY_FOURS;
    start..start + LAMP_SIDE * BY_FOURS
}

/// Whether the picture has just this for a lamp already.
pub fn has_square(dots: &[u8], lamp: usize, square: &[u8]) -> bool {
    square.chunks_exact(LAMP_SIDE * BY_FOURS).enumerate().all(|(y, row)| dots.get(line_of(lamp, y)) == Some(row))
}

pub fn lay_square(dots: &mut [u8], lamp: usize, square: &[u8]) {
    for (y, row) in square.chunks_exact(LAMP_SIDE * BY_FOURS).enumerate() {
        if let Some(place) = dots.get_mut(line_of(lamp, y)) {
            place.copy_from_slice(row);
        }
    }
}

fn lamp_map(reach: &str) -> Image {
    let bytes = unpack_base64(reach);
    let side = LAMP_SIDE * LAMPS_WIDE;
    let tall = LAMP_SIDE * LAMPS_TALL;
    // Where nothing is known, light gets all the way.
    let mut dots = f16::from_f32(FARTHEST).to_le_bytes().repeat(side * tall * 4);
    for (lamp, found) in bytes.chunks_exact(LAMP_SIDE * LAMP_SIDE * 2).enumerate().take(LAMPS_WIDE * LAMPS_TALL) {
        lay_square(&mut dots, lamp, &by_fours(found));
    }
    let size = Extent3d { width: side as u32, height: tall as u32, depth_or_array_layers: 1 };
    // Kept in memory too: `hand_lamp.rs` writes the square of a lamp that moved.
    Image::new(size, TextureDimension::D2, dots, TextureFormat::Rgba16Float, RenderAssetUsages::all())
}

fn unpack_base64(text: &str) -> Vec<u8> {
    let (mut held, mut bits) = (0u32, 0);
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for c in text.bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        held = held << 6 | six as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lamps_distances_lie_by_fours() {
        // Told by where it is: x + 100 y, of 65535.
        let found: Vec<u8> = (0..LAMP_SIDE * LAMP_SIDE).flat_map(|k| ((k % LAMP_SIDE + k / LAMP_SIDE * 100) as u16).to_be_bytes()).collect();
        let square = by_fours(&found);
        let mut dots = vec![0; LAMP_SIDE * LAMPS_WIDE * LAMP_SIDE * LAMPS_TALL * BY_FOURS];
        assert!(!has_square(&dots, 6, &square));
        lay_square(&mut dots, 6, &square);
        assert!(has_square(&dots, 6, &square) && !has_square(&dots, 5, &square) && !has_square(&dots, 7, &square));
        let read = |x: usize, y: usize| {
            // Where the shader looks: lamp 6 is the third of the second row.
            let at = ((LAMP_SIDE + y) * LAMP_SIDE * LAMPS_WIDE + 2 * LAMP_SIDE + x) * BY_FOURS;
            [0, 2, 4, 6].map(|i| f16::from_le_bytes([dots[at + i], dots[at + i + 1]]).to_f32())
        };
        let want = |x: usize, y: usize| (x + y * 100) as f32 / 65535.0 * FARTHEST;
        for (x, y, four) in [(3, 5, [(3, 5), (4, 5), (3, 6), (4, 6)]), (95, 95, [(95, 95); 4]), (95, 0, [(95, 0), (95, 0), (95, 1), (95, 1)])] {
            for (got, (x, y)) in read(x, y).into_iter().zip(four) {
                assert!((got - want(x, y)).abs() < 0.01, "{got} at {x} {y}, not {}", want(x, y));
            }
        }
    }

    #[test]
    fn what_was_left_in_the_cove_is_found_on_the_island() {
        let held = island().held();
        let here = |area: &str, x: f32| Held::is_here(held.as_ref(), "island_cove", area, [x, 5.0, -20.0]);
        assert!(here("twinmoon_cove", 12.0) && here("island_cove", 180.0));
        assert!(!here("twinmoon_cove", 90.0), "there is other land now");
        assert!(!here("workshop", 12.0));
    }

    fn island() -> AreaDef {
        serde_json::from_str(r#"{"name": "The Island", "own_ground": 60.0, "holds": "twinmoon_cove"}"#).unwrap()
    }

    /// Where the owner's 27 notes were left, until 27 December: x, height, z.
    const NOTES: [[f32; 3]; 27] = [
        [-8.0, 4.6, 16.4], [-19.3, 5.4, 14.6], [-10.0, 2.3, -2.7], [-1.7, 3.4, 7.9], [21.5, 8.2, 34.0], [16.3, 8.1, 26.9], [5.2, 4.8, 8.3],
        [-14.0, 8.0, 3.4], [0.4, 8.0, 46.9], [0.6, 11.0, 38.8], [-10.2, 26.2, 4.8], [27.2, 13.1, 29.9], [-27.1, 6.5, -38.5], [10.7, 8.2, 12.2],
        [12.3, 7.7, 10.2], [-13.2, 4.0, 9.2], [-1.3, 2.9, 3.3], [-0.3, 3.0, 2.9], [-8.7, 3.7, 9.4], [-5.5, 5.6, 7.2], [2.3, 3.9, 4.7],
        [-2.0, 2.7, -15.1], [9.5, 8.2, 13.6], [-29.8, 10.3, 8.9], [-31.9, 63.0, -22.8], [-1.4, 18.2, 15.1], [0.2, 74.6, 42.2],
    ];

    /// The island's middle is the cove's own ground, point for point: `ground` in blender/set_in.py.
    #[test]
    fn every_note_so_far_lies_on_ground_that_is_the_same() {
        let held = island().held();
        for at in NOTES {
            assert!(Held::is_here(held.as_ref(), "island_cove", "twinmoon_cove", at), "{at:?}");
        }
    }

    /// Going over to the island and back again loses nothing that was left on the cove's ground.
    #[test]
    fn what_is_left_on_the_island_is_found_in_the_cove() {
        let held = island().held();
        let name = |at| Held::name(held.as_ref(), "island_cove", at);
        for at in NOTES {
            assert!(Held::is_here(None, "twinmoon_cove", name(at), at));
        }
        let far = [150.0, 8.0, -20.0];
        assert_eq!(name(far), "island_cove");
        assert!(!Held::is_here(None, "twinmoon_cove", name(far), far) && Held::is_here(held.as_ref(), "island_cove", name(far), far));
        assert_eq!(Held::name(None, "workshop", [0.0; 3]), "workshop");
    }

    #[test]
    fn one_switch_leads_to_the_island_and_back() {
        let fits = || Ok(());
        assert_eq!(arrives("twinmoon_cove", false, fits), "twinmoon_cove");
        assert_eq!(arrives("twinmoon_cove", true, fits), "island_cove");
        assert_eq!(arrives("far_shore", true, fits), "far_shore");
        assert_eq!((arrives("workshop", true, fits), arrives("workshop", false, fits)), ("island_cove", "twinmoon_cove"), "it is gone");
        assert_eq!(arrives("island_cove", false, fits), "island_cove", "asked for by its own name");
        assert!(other_land("island_cove", "twinmoon_cove", true), "a measurement stops");
        assert!(!other_land("island_cove", "twinmoon_cove", false), "a player still gets in");
        assert!(!other_land("island_cove", "island_cove", true) && !other_land("twinmoon_cove", "twinmoon_cove", true));
        for (area, island) in [("twinmoon_cove", true), ("island_cove", false)] {
            assert_eq!(arrives(area, island, || Err("no".into())), "twinmoon_cove");
        }
    }

    #[test]
    fn an_island_made_with_another_cove_does_not_open() {
        let areas = std::env::temp_dir().join(format!("mindtide-fits-{}", std::process::id()));
        let cove = areas.join("twinmoon_cove/scene.glb");
        std::fs::create_dir_all(cove.parent().unwrap()).unwrap();
        std::fs::create_dir_all(areas.join("island_cove/tiles")).unwrap();
        std::fs::write(&cove, b"the cove's scene").unwrap();
        for file in ["layout.json", "places.json", "scene.glb", "tiles/tiles.json"] {
            std::fs::write(areas.join("island_cove").join(file), "{}").unwrap();
        }
        let says = |text: &str| std::fs::write(areas.join("island_cove/area.json"), text).unwrap();
        let open = || arrives("twinmoon_cove", true, || island_fits(&areas)).to_string();

        assert_eq!(open(), "twinmoon_cove", "a file is missing");
        says("{}");
        assert_eq!(open(), "twinmoon_cove", "it does not say what it was made with");
        // As blender/set_in.py reckons it.
        says(r#"{"made_with": "95c19f8d79c6c1f9"}"#);
        assert_eq!(island_fits(&areas), Ok(()));
        assert_eq!(open(), "island_cove");
        for other in ["the cove's scenf", "the cove's scene ", "the cove's scen", "ehe cove's scent", "e's scenethe cov"] {
            std::fs::write(&cove, other).unwrap();
            assert_eq!(open(), "twinmoon_cove", "{other}");
        }
        std::fs::remove_file(&cove).unwrap();
        assert_eq!(open(), "twinmoon_cove", "no scene to take from");
        std::fs::remove_dir_all(&areas).unwrap();
        assert_eq!(number(b""), 0);
        assert_eq!(number(b"more than eight"), 0x62c5ad56a1a1d0c6);
    }

    #[test]
    fn base64_comes_back() {
        assert_eq!(super::unpack_base64("AP8QgA=="), [0, 255, 16, 128]);
        assert!(super::unpack_base64("").is_empty());
    }
}

#[derive(Resource)]
pub struct AreaHandles {
    def: Handle<AreaDef>,
    layout: Handle<Layout>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub places: Handle<Places>,
    pub scene: Handle<WorldAsset>,
    shaders: [Handle<Shader>; SHARED_SHADERS.len()],
    recipes: RecipeHandles,
}

/// On everything that belongs to one area and goes when the player leaves it.
/// Children go with their parent, so only top-level entities need it.
#[derive(Component)]
pub struct InArea;

pub struct AreaPlugin;

impl Plugin for AreaPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<AreaDef>()
            .init_asset::<Layout>()
            .init_asset::<Places>()
            .init_asset::<RecipeFile>()
            .register_asset_loader(JsonLoader::<AreaDef>::default())
            .register_asset_loader(JsonLoader::<Layout>::default())
            .register_asset_loader(JsonLoader::<Places>::default())
            .register_asset_loader(JsonLoader::<RecipeFile>::default())
            .insert_resource(Destination {
                area: first_area(),
                spawn: FIRST_SPAWN.into(),
            })
            .add_systems(OnEnter(AppState::Loading), (clear_area, request_area).chain())
            .add_systems(
                Update,
                (
                    begin_area.run_if(in_state(AppState::Loading).and_then(|wait: Res<NotYet>| !wait.0)),
                    report_failure.run_if(not(in_state(AppState::Playing))),
                    travel,
                ),
            );
    }
}

/// `?area=far_shore` in the address, or `MINDTIDE_AREA` on the desktop.
fn first_area() -> String {
    #[cfg(target_arch = "wasm32")]
    let asked = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| web_sys::UrlSearchParams::new_with_str(&q).ok())
        .and_then(|q| q.get("area"));
    #[cfg(not(target_arch = "wasm32"))]
    let asked = std::env::var("MINDTIDE_AREA").ok();
    asked.filter(|a| is_area_id(a)).unwrap_or_else(|| FIRST_AREA.into())
}

/// Area names become file paths, so keep them plain.
fn is_area_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn travel(
    mut requests: MessageReader<ToGame>,
    mut destination: ResMut<Destination>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    for request in requests.read() {
        let ToGame::Travel { area, spawn } = request else { continue };
        if !is_area_id(area) || *state.get() == AppState::Building {
            warn!("cannot travel to {area:?} right now");
            continue;
        }
        *destination = Destination {
            area: area.clone(),
            spawn: spawn.clone().unwrap_or_else(|| FIRST_SPAWN.into()),
        };
        next.set(AppState::Loading);
    }
}

fn clear_area(mut commands: Commands, old: Query<Entity, With<InArea>>) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<CurrentArea>();
}

/// A number for all the bytes of a file, the same as `number` in blender/set_in.py. One byte changed,
/// added or lost gives another.
#[cfg(not(target_arch = "wasm32"))]
fn number(bytes: &[u8]) -> u64 {
    let mut sum = bytes.len() as u64;
    let mut times = 1u64;
    for eight in bytes.chunks(8) {
        let mut word = [0; 8];
        word[..eight.len()].copy_from_slice(eight);
        sum = sum.wrapping_add(u64::from_le_bytes(word).wrapping_mul(times));
        times = times.wrapping_add(2);
    }
    sum
}

/// Is the island whole, and was it made with the very cove that lies beside it? Its scene takes nearly
/// all its numbers out of the cove's file, by place: out of any other it would take garbage.
#[cfg(not(target_arch = "wasm32"))]
fn island_fits(areas: &std::path::Path) -> Result<(), String> {
    let island = areas.join(ISLAND);
    for file in ["area.json", "layout.json", "places.json", "scene.glb", "tiles/tiles.json"] {
        if !island.join(file).is_file() {
            return Err(format!("{file} is missing"));
        }
    }
    let read = |file: std::path::PathBuf| std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()));
    let about: serde_json::Value = serde_json::from_slice(&read(island.join("area.json"))?).map_err(|e| format!("area.json: {e}"))?;
    let made_with = about["made_with"].as_str().ok_or("it does not say which cove it was made with")?;
    let here = format!("{:016x}", number(&read(areas.join(FIRST_AREA).join("scene.glb"))?));
    if made_with != here {
        return Err(format!("it was made with the cove {made_with}, and this is {here}"));
    }
    Ok(())
}

/// Where somebody bound for `area` arrives. If the island does not fit, the cove itself still opens.
#[cfg(not(target_arch = "wasm32"))]
fn arrives(area: &str, island: bool, fits: impl Fn() -> Result<(), String>) -> &str {
    // The old workshop is gone (note 74): whoever is still bound for it begins at the beginning.
    let area = if area == "workshop" { FIRST_AREA } else { area };
    if area != ISLAND && !(area == FIRST_AREA && island) {
        return area;
    }
    if let Err(why) = fits() {
        error!("the island cannot open, so the cove does: {why}");
        return FIRST_AREA;
    }
    ISLAND
}

/// Whether a run that nobody watches would draw or measure the cove though it asked for the island by name. It said so in one line
/// of its log, and three times in two days a number was believed that came from there.
#[cfg(not(target_arch = "wasm32"))]
fn other_land(asked: &str, got: &str, unattended: bool) -> bool {
    unattended && asked == ISLAND && got != ISLAND
}

fn request_area(
    mut commands: Commands,
    assets: Res<AssetServer>,
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut, unused_variables))] mut to: ResMut<Destination>,
    #[cfg(not(target_arch = "wasm32"))] switches: Res<Switches>,
    mut ui: MessageWriter<ToUi>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let area = arrives(&to.area, switches.on("island"), || island_fits(&crate::switches::assets_folder().join("areas"))).to_string();
        if other_land(&to.area, &area, crate::ui::unattended()) {
            error!("{} was asked for and is not here (scripts/made.py put <folder> <commit>): no pictures or speeds of other land", to.area);
            std::process::exit(3);
        }
        to.area = area;
    }
    ui.write(ToUi::Arriving { area: to.area.clone() });
    let file = |name: &str| format!("areas/{}/{name}", to.area);
    commands.insert_resource(AreaHandles {
        def: assets.load(file("area.json")),
        layout: assets.load(file("layout.json")),
        places: assets.load(file("places.json")),
        scene: assets.load(GltfAssetLabel::Scene(0).from_asset(file("scene.glb"))),
        shaders: SHARED_SHADERS.map(|s| assets.load(s)),
        recipes: RecipeHandles::ask(&assets),
    });
}

fn begin_area(
    mut commands: Commands,
    handles: Res<AreaHandles>,
    defs: Res<Assets<AreaDef>>,
    layouts: Res<Assets<Layout>>,
    recipes: Res<Assets<RecipeFile>>,
    assets: Res<AssetServer>,
    to: Res<Destination>,
    tuned: Res<Tuned>,
    mut switches: ResMut<Switches>,
    mut images: ResMut<Assets<Image>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let (Some(def), Some(layout)) = (defs.get(&handles.def), layouts.get(&handles.layout)) else {
        return;
    };
    if !switches.ready() || !handles.shaders.iter().all(|s| assets.is_loaded(s)) {
        return;
    }
    let Some(recipes) = handles.recipes.here(&assets, &recipes) else { return };
    let spawn = layout.spawns.get(&to.spawn).or_else(|| {
        warn!("{} has no spawn {:?}; using the usual one", to.area, to.spawn);
        layout.spawns.get(FIRST_SPAWN)
    });
    let Some(&spawn) = spawn else {
        error!("{} has no spawn at all", to.area);
        return;
    };
    info!("entering {}", def.name);
    switches.enter();
    commands.insert_resource(CurrentArea {
        id: to.area.clone(),
        def: def.clone(),
        layout: layout.clone(),
        spawn,
        tune: tuned.tune.clone(),
        recipes,
        lamp_map: images.add(lamp_map(&layout.reach)),
    });
    next.set(AppState::Building);
}

/// A file that will not load would otherwise look like loading forever.
fn report_failure(
    handles: Option<Res<AreaHandles>>,
    assets: Res<AssetServer>,
    mut ui: MessageWriter<ToUi>,
    mut reported: Local<Option<AssetId<Layout>>>,
) {
    let Some(handles) = handles else { return };
    // Whatever `begin_area` waits for belongs here, or the loader stays for ever and says nothing.
    // A recipe need not: without its file it is as the code has it.
    let files = [
        ("description".to_string(), assets.load_state(&handles.def)),
        ("layout".to_string(), assets.load_state(&handles.layout)),
        ("scenery".to_string(), assets.load_state(&handles.scene)),
    ];
    let shaders = SHARED_SHADERS.iter().zip(&handles.shaders).map(|(file, handle)| (format!("light ({file})"), assets.load_state(handle)));
    for (what, state) in files.into_iter().chain(shaders) {
        if state.is_failed() && *reported != Some(handles.layout.id()) {
            *reported = Some(handles.layout.id());
            error!("the {what} failed to load: {state:?}");
            ui.write(ToUi::Failed { message: format!("This place's {what} could not be loaded.") });
        }
    }
}

#[derive(TypePath)]
pub struct JsonLoader<T: TypePath>(PhantomData<fn() -> T>);

impl<T: TypePath> Default for JsonLoader<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum JsonError {
    #[error("could not read the file: {0}")]
    Io(#[from] std::io::Error),
    #[error("not valid: {0}")]
    Json(#[from] serde_json::Error),
}

impl<T: Asset + for<'de> Deserialize<'de>> AssetLoader for JsonLoader<T> {
    type Asset = T;
    type Settings = ();
    type Error = JsonError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        _: &mut LoadContext<'_>,
    ) -> Result<T, JsonError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &["json"]
    }
}
