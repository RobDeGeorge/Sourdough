//! Scans of real cloth, leather and wood, for the finest part of a surface: how it leans, how rough it is, how bright beside its
//! mean. The colours stay ours. Made by blender/scans.py; where they are from: assets/things/scans/SOURCES.md.

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// The name of each, its handle, for which number of `cloths::stuff_of` it is, 7 being wood, and how many metres it
/// is wide here. Cloth is woven up to twice as coarse as it was: as it was, its threads are finer than a dot from a metre off.
const SCANS: [(&str, Handle<Image>, f32, f32); 5] = [
    ("wool", uuid_handle!("7e1c6b52-90a4-4d0e-8a35-0c1f5b2d7a01"), 1.0, 0.55),
    ("linen", uuid_handle!("7e1c6b52-90a4-4d0e-8a35-0c1f5b2d7a02"), 2.0, 0.40),
    ("twill", uuid_handle!("7e1c6b52-90a4-4d0e-8a35-0c1f5b2d7a03"), 3.0, 0.40),
    ("leather", uuid_handle!("7e1c6b52-90a4-4d0e-8a35-0c1f5b2d7a04"), 4.0, 0.40),
    ("beam", uuid_handle!("7e1c6b52-90a4-4d0e-8a35-0c1f5b2d7a05"), 7.0, 0.80),
];

/// The scan for something, and how many metres it is wide.
pub(super) fn of(stuff: f32) -> Option<(Handle<Image>, f32)> {
    SCANS.iter().find(|s| s.2 == stuff).map(|s| (s.1.clone(), s.3))
}

pub struct ScansPlugin;

impl Plugin for ScansPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, send_for).add_systems(Update, lay_out.run_if(resource_exists::<Coming>));
    }
}

/// As they come from their files. What wears one is drawn from when it is on the card.
#[derive(Resource)]
struct Coming(Vec<(usize, Handle<Image>)>);

fn send_for(mut commands: Commands, assets: Option<Res<AssetServer>>) {
    let Some(assets) = assets else { return };
    let file = |name| assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| (s.is_srgb, s.asset_usage) = (false, RenderAssetUsages::MAIN_WORLD)).load(format!("things/scans/{name}.png"));
    commands.insert_resource(Coming(SCANS.iter().enumerate().map(|(i, s)| (i, file(s.0))).collect()));
}

fn lay_out(mut commands: Commands, mut coming: ResMut<Coming>, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    coming.0.retain(|(i, file)| {
        let ready = match images.get(file) {
            Some(read) => with_smaller(read),
            None if assets.load_state(file).is_failed() => None,
            None => return true,
        };
        if ready.is_none() {
            warn!("the scan {} cannot be read: what wears it stays smooth", SCANS[*i].0);
        }
        let smooth = || Image::new_fill(Extent3d::default(), TextureDimension::D2, &[128, 128, 220, 128], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
        _ = images.insert(SCANS[*i].1.id(), ready.unwrap_or_else(smooth));
        false
    });
    if coming.0.is_empty() {
        commands.remove_resource::<Coming>();
    }
}

/// The same with smaller ones for afar, over and over on all sides, and sharp along boards seen from the side.
fn with_smaller(from: &Image) -> Option<Image> {
    let size = from.width() as usize;
    let mut all = from.data.clone().filter(|d| size.is_power_of_two() && from.height() as usize == size && d.len() == size * size * 4)?;
    let (mut start, mut wide, mut many) = (0, size, 1);
    while wide > 1 {
        let half = wide / 2;
        let at = |x: usize, y: usize, k: usize| start + (y * wide + x) * 4 + k;
        let less: Vec<u8> = (0..half * half * 4)
            .map(|i| {
                let (x, y, k) = (i / 4 % half * 2, i / 4 / half * 2, i % 4);
                let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| u32::from(all[at(x + a, y + b, k)])).sum();
                ((sum + 2) / 4) as u8
            })
            .collect();
        start += wide * wide * 4;
        all.extend(less);
        (wide, many) = (half, many + 1);
    }
    let mut image = Image::new_uninit(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = many;
    image.data = Some(all);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_gets_smaller_ones_down_to_a_dot_with_the_same_mean() {
        let dots: Vec<u8> = (0..8 * 8).flat_map(|i| [if i % 2 == 0 { 100 } else { 156 }, 128, 200, 60]).collect();
        let from = Image::new(Extent3d { width: 8, height: 8, depth_or_array_layers: 1 }, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::MAIN_WORLD);
        let to = with_smaller(&from).unwrap();
        let data = to.data.as_ref().unwrap();
        assert_eq!((to.texture_descriptor.mip_level_count, data.len()), (4, (64 + 16 + 4 + 1) * 4));
        assert_eq!(data[data.len() - 4..], [128, 128, 200, 60]);
    }

    #[test]
    fn every_scan_is_there_and_named_with_its_source() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/scans");
        let sources = std::fs::read_to_string(folder.join("SOURCES.md")).unwrap();
        for (name, _, stuff, _) in &SCANS {
            assert!(folder.join(format!("{name}.png")).is_file() && sources.contains(&format!("`{name}.png`")), "{name}");
            assert!(of(*stuff).is_some());
        }
        assert!(of(5.0).is_none(), "oilskin is painted");
    }
}
