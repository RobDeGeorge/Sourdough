//! An area is one place in the world: a folder in `assets/areas`.
//!
//! `area.json` and `lore.json` are written by hand; `layout.json` and
//! `scene.glb` come out of Blender. docs/areas.md is the guide. This module
//! loads all four and moves the player from one area to another.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::marker::PhantomData;

use crate::messages::{ToGame, ToUi};
use crate::recipes::{RecipeFile, RecipeHandles, Recipes};
use crate::state::{AppState, NotYet};
use crate::switches::Switches;
use crate::world::tune::{Tune, Tuned};

const FIRST_AREA: &str = "twinmoon_cove";
pub const FIRST_SPAWN: &str = "start";
/// Shaders that others import. Nothing is drawn before these are here: a shader
/// that cannot find its import complains, and what it paints comes late.
const SHARED_SHADERS: [&str; 3] = ["shaders/air.wesl", "shaders/cloud.wesl", "shaders/sea_life.wesl"];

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
    /// What stands on that land, and where it likes to: `world/strewn.rs`.
    #[serde(default)]
    pub strewn: Vec<crate::world::strewn::Rule>,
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

/// `lore.json`: what people and things say. The browser page reads it too.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct Lore {
    pub interactables: HashMap<String, LoreEntry>,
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

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct LoreEntry {
    pub speaker: String,
    pub prompt: String,
    #[serde(default)]
    pub lines: Vec<String>,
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

fn lamp_map(reach: &str) -> Image {
    let bytes = unpack_base64(reach);
    let side = LAMP_SIDE * LAMPS_WIDE;
    let tall = LAMP_SIDE * LAMPS_TALL;
    let mut dots = vec![255u8; side * tall * 2];
    let row = LAMP_SIDE * 2;
    for (i, line) in bytes.chunks_exact(row).enumerate().take(LAMP_SIDE * LAMPS_WIDE * LAMPS_TALL) {
        let (lamp, y) = (i / LAMP_SIDE, i % LAMP_SIDE);
        let at = ((lamp / LAMPS_WIDE * LAMP_SIDE + y) * side + lamp % LAMPS_WIDE * LAMP_SIDE) * 2;
        dots[at..at + row].copy_from_slice(line);
    }
    let size = Extent3d { width: side as u32, height: tall as u32, depth_or_array_layers: 1 };
    // Kept in memory too: `hand_lamp.rs` writes the square of a lamp that moved.
    Image::new(size, TextureDimension::D2, dots, TextureFormat::Rg8Unorm, RenderAssetUsages::all())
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
    #[test]
    fn base64_comes_back() {
        assert_eq!(super::unpack_base64("AP8QgA=="), [0, 255, 16, 128]);
        assert!(super::unpack_base64("").is_empty());
    }

    #[test]
    fn a_worn_thing_is_solid_as_its_plain_shape() {
        use avian3d::prelude::SimpleCollider;
        let text = r#"{"bounds":{"min_x":0,"max_x":1,"min_z":0,"max_z":1,"water_level_y":0},"spawns":{},"lights":[],"beacons":[],"interactables":[],"solids":{},
            "solid_as":{"Barrel":"Plain"},"shells":{"Plain":[{"points":[[0,0,0],[1,0,0],[0,2,0],[0,0,1]],"faces":[[0,1,2],[0,2,3],[0,3,1],[1,3,2]]}]}}"#;
        let layout: super::Layout = serde_json::from_str(text).unwrap();
        assert!(layout.shell_of("Rock").is_none());
        let mesh = layout.shell_of("Barrel").unwrap()[0].mesh();
        for solid in [None, Some(super::SolidDef::Loose { density: 210.0 })] {
            let size = crate::world::collision::collider(solid, &mesh).unwrap().aabb(super::Vec3::ZERO, super::Quat::IDENTITY).size();
            assert!((size - super::Vec3::new(1.0, 2.0, 1.0)).length() < 0.1, "{size}");
        }
    }
}

#[derive(Resource)]
pub struct AreaHandles {
    def: Handle<AreaDef>,
    layout: Handle<Layout>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub lore: Handle<Lore>,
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
            .init_asset::<Lore>()
            .init_asset::<RecipeFile>()
            .register_asset_loader(JsonLoader::<AreaDef>::default())
            .register_asset_loader(JsonLoader::<Layout>::default())
            .register_asset_loader(JsonLoader::<Lore>::default())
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

/// `?area=workshop` in the address, or `MINDTIDE_AREA` on the desktop.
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

fn request_area(
    mut commands: Commands,
    assets: Res<AssetServer>,
    to: Res<Destination>,
    mut ui: MessageWriter<ToUi>,
) {
    ui.write(ToUi::Arriving { area: to.area.clone() });
    let file = |name: &str| format!("areas/{}/{name}", to.area);
    commands.insert_resource(AreaHandles {
        def: assets.load(file("area.json")),
        layout: assets.load(file("layout.json")),
        lore: assets.load(file("lore.json")),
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
    let states = [
        ("description", assets.load_state(&handles.def)),
        ("layout", assets.load_state(&handles.layout)),
        ("scenery", assets.load_state(&handles.scene)),
        ("light", assets.load_state(&handles.shaders[0])),
        ("sky", assets.load_state(&handles.shaders[1])),
    ];
    for (what, state) in states {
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
