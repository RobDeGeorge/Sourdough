use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HeightmapData {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
    pub cols: usize,
    pub rows: usize,
    pub heights: Vec<f32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WalkableSurface {
    pub name: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub top_y: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SpawnData {
    pub pos: [f32; 3],
    pub look_at: [f32; 3],
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LanternMeta {
    pub pos: [f32; 3],
    #[serde(default = "default_lantern_color")]
    pub color: [f32; 3],
    #[serde(default = "default_lantern_intensity")]
    pub intensity: f32,
    #[serde(default)]
    pub kind: String,
}

fn default_lantern_color() -> [f32; 3] {
    [1.0, 0.72, 0.36]
}
fn default_lantern_intensity() -> f32 {
    24000.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BeaconMeta {
    pub pos: [f32; 3],
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InteractableMeta {
    pub id: String,
    pub name: String,
    pub pos: [f32; 3],
    #[serde(default = "default_radius")]
    pub radius: f32,
    #[serde(default)]
    pub kind: String,
}

fn default_radius() -> f32 {
    3.5
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MoonsMeta {
    pub luma_dir: [f32; 3],
    pub vesper_dir: [f32; 3],
}

#[derive(Debug, Clone, Deserialize, Serialize, Resource)]
pub struct BiomeMeta {
    #[serde(default = "default_biome")]
    pub biome: String,
    #[serde(default)]
    pub heightmap: Option<HeightmapData>,
    #[serde(default)]
    pub walkable_surfaces: Vec<WalkableSurface>,
    #[serde(default = "default_spawn")]
    pub spawn: SpawnData,
    #[serde(default)]
    pub lanterns: Vec<LanternMeta>,
    #[serde(default)]
    pub lighthouse_beacon: Option<BeaconMeta>,
    #[serde(default)]
    pub interactables: Vec<InteractableMeta>,
    #[serde(default = "default_moons")]
    pub moons: MoonsMeta,
}

fn default_biome() -> String {
    "twinmoon_cove".to_string()
}

fn default_spawn() -> SpawnData {
    SpawnData {
        pos: [-2.0, 1.05, -13.0],
        look_at: [14.0, 10.0, 14.0],
    }
}

fn default_moons() -> MoonsMeta {
    MoonsMeta {
        luma_dir: [-0.12, 0.36, -0.92],
        vesper_dir: [0.06, 0.46, -0.88],
    }
}

impl Default for BiomeMeta {
    fn default() -> Self {
        Self {
            biome: default_biome(),
            heightmap: None,
            walkable_surfaces: vec![WalkableSurface {
                name: "lantern_dock".to_string(),
                min: [-4.2, 0.0, -16.5],
                max: [0.2, 2.0, -1.5],
                top_y: 1.05,
            }],
            spawn: default_spawn(),
            lanterns: Vec::new(),
            lighthouse_beacon: Some(BeaconMeta {
                pos: [14.0, 19.5, 14.0],
            }),
            interactables: Vec::new(),
            moons: default_moons(),
        }
    }
}

impl BiomeMeta {
    /// Sample smooth terrain + elevated dock/porch surface height at Bevy (x, z).
    pub fn sample_ground_y(&self, x: f32, z: f32) -> f32 {
        let mut h = self.sample_terrain_only(x, z);
        for surf in &self.walkable_surfaces {
            if x >= surf.min[0] && x <= surf.max[0] && z >= surf.min[2] && z <= surf.max[2] {
                if surf.top_y > h {
                    h = surf.top_y;
                }
            }
        }
        h
    }

    pub fn sample_terrain_only(&self, x: f32, z: f32) -> f32 {
        let Some(hm) = &self.heightmap else {
            return 0.5;
        };
        if hm.cols < 2 || hm.rows < 2 || hm.heights.len() < hm.cols * hm.rows {
            return 0.5;
        }
        let u = ((x - hm.min_x) / (hm.max_x - hm.min_x)).clamp(0.0, 1.0) * (hm.cols - 1) as f32;
        let v = ((z - hm.min_z) / (hm.max_z - hm.min_z)).clamp(0.0, 1.0) * (hm.rows - 1) as f32;

        let c0 = (u.floor() as usize).min(hm.cols - 1);
        let r0 = (v.floor() as usize).min(hm.rows - 1);
        let c1 = (c0 + 1).min(hm.cols - 1);
        let r1 = (r0 + 1).min(hm.rows - 1);

        let fu = u - c0 as f32;
        let fv = v - r0 as f32;

        let h00 = hm.heights[r0 * hm.cols + c0];
        let h10 = hm.heights[r0 * hm.cols + c1];
        let h01 = hm.heights[r1 * hm.cols + c0];
        let h11 = hm.heights[r1 * hm.cols + c1];

        let hx0 = h00 + (h10 - h00) * fu;
        let hx1 = h01 + (h11 - h01) * fu;
        hx0 + (hx1 - hx0) * fv
    }

    pub fn is_on_walkable_deck(&self, x: f32, z: f32) -> bool {
        for surf in &self.walkable_surfaces {
            if x >= surf.min[0] && x <= surf.max[0] && z >= surf.min[2] && z <= surf.max[2] {
                return true;
            }
        }
        false
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load_meta_from_bridge() -> BiomeMeta {
    let Some(win) = web_sys::window() else {
        return BiomeMeta::default();
    };
    let val = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__MINDTIDE_META_JSON__"));
    if let Ok(js_val) = val {
        if let Some(json_str) = js_val.as_string() {
            match serde_json::from_str::<BiomeMeta>(&json_str) {
                Ok(meta) => return meta,
                Err(err) => {
                    bevy::log::warn!("Failed to parse __MINDTIDE_META_JSON__: {err}");
                }
            }
        }
    }
    BiomeMeta::default()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_meta_from_bridge() -> BiomeMeta {
    if let Ok(text) = std::fs::read_to_string("assets/biomes/twinmoon_cove_meta.json") {
        if let Ok(meta) = serde_json::from_str::<BiomeMeta>(&text) {
            return meta;
        }
    }
    BiomeMeta::default()
}
