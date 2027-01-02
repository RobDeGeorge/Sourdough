//! Painted cloth for what is worn on the character page: one gray picture for each garment, the chosen colour goes over it.
//! Only what somebody wears is on the card, and only once, however many wear it, here and in the world.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::skin::from_afar;

/// Which piece of the wardrobe wears which picture (`page/cloth/<name>.png`), and how much brighter than the picture the cloth is:
/// white in it is the brightest thread, and all of it together is to be as bright as the cloth was without a picture.
const CLOTHS: &[(&str, &str, f32)] = &[
    ("Top_Shirt", "shirt", 1.244),
    ("Top_Shirt_Under", "shirt", 1.244),
    ("Top_Waistcoat", "waistcoat", 1.229),
    ("Top_Oilskin", "oilskin_jacket", 1.317),
    ("Bottom_Work", "work_trousers", 1.307),
    ("Bottom_Work_Under", "work_trousers", 1.307),
    ("Bottom_Work_Tucked", "work_trousers", 1.307),
    ("Bottom_Work_Cuffs", "work_trousers", 1.307),
    ("Bottom_Oilskin", "oilskin_trousers", 1.247),
    ("Bottom_Oilskin_Under", "oilskin_trousers", 1.247),
    ("Top_Gansey", "sweater", 1.556),
    ("Feet_Laced", "laced_boots", 2.035),
    ("Feet_Laced_Under", "laced_boots", 2.035),
    ("Feet_SeaBoot", "sea_boots", 1.368),
    ("Feet_SeaBoot_Under", "sea_boots", 1.368),
];

pub(super) fn cloth_of(piece: &str) -> Option<(&'static str, f32)> {
    CLOTHS.iter().find(|c| c.0 == piece).map(|c| (c.1, c.2))
}

/// What a piece is made of, by its number in cloth.wesl, and how many metres its picture is wide on it.
pub(super) fn stuff_of(piece: &str) -> Option<[f32; 2]> {
    let (picture, _) = cloth_of(piece)?;
    Some(match picture {
        "waistcoat" => [1.0, 1.45],
        "shirt" => [2.0, 1.30],
        "work_trousers" => [3.0, 1.37],
        "laced_boots" | "sea_boots" => [4.0, 0.63],
        "oilskin_jacket" | "oilskin_trousers" => [5.0, 1.35],
        _ => [6.0, 1.28],
    })
}

/// A picture as it comes from its file, until it has come, and as the card has it. Where that lies is known before it is there.
struct Cloth {
    file: Option<Handle<Image>>,
    card: Handle<Image>,
}

#[derive(Resource, Default)]
pub(super) struct Cloths(HashMap<&'static str, Cloth>);

impl Cloths {
    /// The cloth of a piece, fetched if nobody wears it yet.
    pub(super) fn of(&mut self, piece: &str, assets: &AssetServer, images: &Assets<Image>) -> Option<Handle<Image>> {
        let (name, _) = cloth_of(piece)?;
        let cloth = self.0.entry(name).or_insert_with(|| {
            let file = assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| s.asset_usage = RenderAssetUsages::MAIN_WORLD).load(format!("things/people/page/cloth/{name}.png"));
            Cloth { file: Some(file), card: images.reserve_handle() }
        });
        Some(cloth.card.clone())
    }
}

/// What has come gets smaller pictures of itself and goes to the card; what nobody wears any more goes.
pub(super) fn weave(assets: Res<AssetServer>, mut cloths: ResMut<Cloths>, mut images: ResMut<Assets<Image>>) {
    for (name, cloth) in &mut cloths.bypass_change_detection().0 {
        let Some(file) = &cloth.file else { continue };
        let ready = match images.get(file) {
            Some(read) => from_afar(read),
            None if assets.load_state(file).is_failed() => None,
            None => continue,
        };
        if ready.is_none() {
            warn!("the cloth {name}.png cannot be read: it stays plain");
        }
        // Gray, as the mean of the others is, or the plain one would be brighter than they are.
        let plain = || {
            let by = CLOTHS.iter().find(|c| c.1 == *name).map_or(1.0, |c| c.2);
            let gray = Color::linear_rgb(1.0 / by, 1.0 / by, 1.0 / by).to_srgba().to_u8_array();
            Image::new_fill(Extent3d::default(), TextureDimension::D2, &gray, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
        };
        _ = images.insert(cloth.card.id(), ready.unwrap_or_else(plain));
        cloth.file = None;
    }
    cloths.bypass_change_detection().0.retain(|_, cloth| cloth.file.is_some() || !matches!(&cloth.card, Handle::Strong(all) if std::sync::Arc::strong_count(all) == 1));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever has a picture is in the wardrobe, says where on it each of its points looks, and its picture is there, square and not too large.
    #[test]
    fn every_cloth_has_its_picture_and_its_places() {
        let people = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people/page");
        let glb = std::fs::read(people.join("wardrobe.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let told: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        for mesh in told["meshes"].as_array().unwrap() {
            let (name, has) = (mesh["name"].as_str().unwrap(), mesh["primitives"][0]["attributes"].get("TEXCOORD_1").is_some());
            assert_eq!(cloth_of(name).is_some(), has, "{name}");
        }
        for (piece, name, by) in CLOTHS {
            assert!(told["meshes"].as_array().unwrap().iter().any(|m| m["name"] == *piece), "{piece} is not in the wardrobe");
            let png = std::fs::read(people.join(format!("cloth/{name}.png"))).unwrap();
            let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
            assert!(side(16) == side(20) && side(16) <= 1024 && side(16).is_power_of_two(), "{name}: {} by {}", side(16), side(20));
            assert!((1.0..6.0).contains(by), "{name}: {by}");
        }
    }
}
