//! An area is one place in the world. This loads its description, and later
//! systems spawn what the description asks for.

use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::marker::PhantomData;

use crate::messages::ToUi;
use crate::state::AppState;

/// The one area that exists so far.
const START_AREA: &str = "twinmoon_cove";

#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
pub struct AreaDef {
    pub name: String,
    #[serde(default)]
    pub water_level_y: f32,
    /// Only the extent is used: ground height comes from the real geometry.
    #[serde(rename = "heightmap")]
    pub bounds: Bounds,
    pub spawn: SpawnDef,
    #[serde(default)]
    pub lanterns: Vec<LanternDef>,
    #[serde(default)]
    pub lighthouse_beacon: Option<BeaconDef>,
    #[serde(default)]
    pub interactables: Vec<InteractableDef>,
    pub moons: MoonsDef,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Bounds {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpawnDef {
    pub pos: [f32; 3],
    pub look_at: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct LanternDef {
    pub name: String,
    pub pos: [f32; 3],
    pub color: [f32; 3],
    /// Blender watts.
    pub intensity: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BeaconDef {
    pub pos: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct InteractableDef {
    pub id: String,
    pub name: String,
    pub pos: [f32; 3],
    pub radius: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MoonsDef {
    pub luma_dir: [f32; 3],
    pub vesper_dir: [f32; 3],
}

/// What people and things in an area say. The browser page reads the same file.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct Lore {
    #[serde(default)]
    pub interactables: HashMap<String, LoreEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct LoreEntry {
    pub speaker: String,
    pub prompt: String,
    #[serde(default)]
    pub lines: Vec<String>,
}

/// The loaded description of the area the player is in.
#[derive(Resource, Deref)]
pub struct CurrentArea(pub AreaDef);

#[derive(Resource)]
pub struct AreaHandles {
    pub def: Handle<AreaDef>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub lore: Handle<Lore>,
    pub scene: Handle<WorldAsset>,
}

pub struct AreaPlugin;

impl Plugin for AreaPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<AreaDef>()
            .init_asset::<Lore>()
            .register_asset_loader(JsonLoader::<AreaDef>::default())
            .register_asset_loader(JsonLoader::<Lore>::default())
            .add_systems(Startup, request_area)
            .add_systems(
                Update,
                (
                    begin_area.run_if(in_state(AppState::Loading)),
                    report_failure.run_if(not(in_state(AppState::Playing))),
                ),
            );
    }
}

fn request_area(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(AreaHandles {
        def: assets.load(format!("biomes/{START_AREA}_meta.json")),
        lore: assets.load(format!("lore/{START_AREA}.json")),
        scene: assets
            .load(GltfAssetLabel::Scene(0).from_asset(format!("biomes/{START_AREA}.glb"))),
    });
}

fn begin_area(
    mut commands: Commands,
    handles: Res<AreaHandles>,
    defs: Res<Assets<AreaDef>>,
    mut next: ResMut<NextState<AppState>>,
) {
    if let Some(def) = defs.get(&handles.def) {
        info!("entering {}", def.name);
        commands.insert_resource(CurrentArea(def.clone()));
        next.set(AppState::Building);
    }
}

/// A file that will not load would otherwise look like loading forever.
fn report_failure(
    handles: Res<AreaHandles>,
    assets: Res<AssetServer>,
    mut ui: MessageWriter<ToUi>,
    mut reported: Local<bool>,
) {
    let states = [
        ("area description", assets.load_state(&handles.def)),
        ("area geometry", assets.load_state(&handles.scene)),
    ];
    for (what, state) in states {
        if state.is_failed() && !*reported {
            *reported = true;
            error!("the {what} failed to load: {state:?}");
            ui.write(ToUi::Failed {
                message: format!("The {what} could not be loaded."),
            });
        }
    }
}

#[derive(TypePath)]
struct JsonLoader<T: TypePath>(PhantomData<fn() -> T>);

impl<T: TypePath> Default for JsonLoader<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

#[derive(Debug, thiserror::Error)]
enum JsonError {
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
