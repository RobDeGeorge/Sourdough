//! Scans of three old boards, for the grain of wood: how it leans, how rough it is, how bright beside its mean. The colours stay
//! ours. Made by blender/scans.py; where they are from: assets/things/scans/SOURCES.md.

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

pub(super) const BOARDS: Handle<Image> = uuid_handle!("7e1c6b52-90a4-4d0e-8a35-0c1f5b2d7a05");
const FILE: &str = "things/scans/boards.png";
/// One below the other in the file.
const MANY: usize = 3;

pub struct ScansPlugin;

impl Plugin for ScansPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, send_for).add_systems(Update, lay_out.run_if(resource_exists::<Coming>));
    }
}

/// As it comes from its file. What wears it is drawn from when it is on the card.
#[derive(Resource)]
struct Coming(Handle<Image>);

fn send_for(mut commands: Commands, assets: Option<Res<AssetServer>>) {
    let Some(assets) = assets else { return };
    commands.insert_resource(Coming(assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| (s.is_srgb, s.asset_usage) = (false, RenderAssetUsages::MAIN_WORLD)).load(FILE)));
}

fn lay_out(mut commands: Commands, coming: Res<Coming>, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let ready = match images.get(&coming.0) {
        Some(read) => with_smaller(read),
        None if assets.load_state(&coming.0).is_failed() => None,
        None => return,
    };
    if ready.is_none() {
        warn!("{FILE} cannot be read: wood at the smithy stays smooth");
    }
    _ = images.insert(BOARDS.id(), ready.unwrap_or_else(|| laid(1, 1, [128, 128, 220, 128].repeat(MANY))));
    commands.remove_resource::<Coming>();
}

/// Each board with smaller ones for afar.
fn with_smaller(from: &Image) -> Option<Image> {
    let size = from.width() as usize;
    let one = size * size * 4;
    let data = from.data.as_ref().filter(|d| size.is_power_of_two() && from.height() as usize == size * MANY && d.len() == one * MANY)?;
    let mut all = Vec::with_capacity(data.len() * 4 / 3 + 64);
    for board in data.chunks_exact(one) {
        let (mut start, mut wide) = (all.len(), size);
        all.extend_from_slice(board);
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
            wide = half;
        }
    }
    Some(laid(size as u32, size.ilog2() + 1, all))
}

/// Over and over on all sides, and sharp along boards seen from the side.
fn laid(size: u32, smaller: u32, data: Vec<u8>) -> Image {
    let mut image = Image::new_uninit(Extent3d { width: size, height: size, depth_or_array_layers: MANY as u32 }, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = smaller;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_board_gets_smaller_ones_down_to_a_dot_with_its_own_mean() {
        let dots: Vec<u8> = (0..8 * 8 * MANY).flat_map(|i| [if i % 2 == 0 { 100 } else { 156 }, 128, 200, 60 + (i / 64) as u8]).collect();
        let from = Image::new(Extent3d { width: 8, height: 24, depth_or_array_layers: 1 }, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::MAIN_WORLD);
        let to = with_smaller(&from).unwrap();
        let one = (64 + 16 + 4 + 1) * 4;
        let data = to.data.as_ref().unwrap();
        assert_eq!((to.texture_descriptor.mip_level_count, data.len()), (4, one * MANY));
        for (i, board) in data.chunks_exact(one).enumerate() {
            assert_eq!(board[one - 4..], [128, 128, 200, 60 + i as u8]);
        }
    }

    #[test]
    fn the_boards_are_there_with_their_sources() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let file = image::image_dimensions(folder.join(FILE)).unwrap();
        assert_eq!(file.1, file.0 * MANY as u32);
        let sources = std::fs::read_to_string(folder.join("things/scans/SOURCES.md")).unwrap();
        assert_eq!(sources.matches("| `boards.png`").count(), MANY);
    }
}
