//! The bottom of fresh water as a picture, made at the start: `bed_parts` in bed.wesl, number for number.
//! Worked out for each dot of the screen it took 3 of the 5 ms of a stream, 4 of the 6 of a pond.

use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::painted::corner;

pub const BED: Handle<Image> = uuid_handle!("0f6a3c1e-52b7-4d0e-9a44-7c1b2e6d9f35");
/// Dots each way, for 12 m: 6 mm each.
const SIDE: usize = 2048;

pub struct BedPlugin;

impl Plugin for BedPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, |mut images: ResMut<Assets<Image>>| {
            let begun = std::time::Instant::now();
            _ = images.insert(BED.id(), picture(SIDE));
            info!("the bed of fresh water: {} ms", begun.elapsed().as_millis());
        });
    }
}

fn at_corner(p: Vec2) -> f32 {
    corner(p.x as i32, p.y as i32)
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `again` 0: it never comes again.
fn some(p: Vec2, again: i32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let one = |x: f32, y: f32| {
        let c = i + Vec2::new(x, y);
        at_corner(if again == 0 { c } else { within(c, again) })
    };
    mix(mix(one(0.0, 0.0), one(1.0, 0.0), u.x), mix(one(0.0, 1.0), one(1.0, 1.0), u.x), u.y)
}

fn within(c: Vec2, again: i32) -> Vec2 {
    let n = again as f32;
    c - (c / n).floor() * n
}

fn pebble(at: Vec2, again: i32, share: f32) -> Vec3 {
    let cell = at.floor();
    let mut best = Vec3::ZERO;
    for i in -1..=1 {
        for j in -1..=1 {
            let c = cell + Vec2::new(i as f32, j as f32);
            let k = within(c, again);
            if at_corner(k + 307.0) > share {
                continue;
            }
            let (a, b) = (at_corner(k + 101.0), at_corner(k + 211.0));
            let off = at - c - 0.2 - 0.6 * Vec2::new(a, b);
            let size = 0.24 + 0.30 * at_corner(k + 401.0);
            if off.length() * 0.6 > size * 1.9 {
                continue;
            }
            let turn = Vec2::from_angle(a * 6.3);
            let own = Vec2::new(off.dot(turn), off.dot(turn.perp()) * (1.15 + 0.6 * b));
            let flat = own.abs();
            let plain = mix(own.length(), flat.x.max(flat.y).max((flat.x + flat.y) * 0.74), 0.25 + 0.7 * a) / size;
            if plain * 0.71 >= 1.28 {
                continue;
            }
            let noise = |p: Vec2| some(p, 0) * 2.0 - 1.0;
            let r = plain * (1.0 + 0.20 * noise(off / size * 1.3 + k * 7.0) + 0.09 * noise(off / size * 3.7 + k * 5.0));
            let there = 1.0 - smooth(0.86, 1.0, r);
            if there > best.z {
                let light = (0.45 + 0.85 * b) * (1.0 - 0.28 * r * r * r - 0.18 * (off.x + off.y) / size) * (0.80 + 0.40 * some(off * 4.7 + k * 3.0, 0));
                best = Vec3::new(light, best.y, there);
            }
            best.y = best.y.max((1.0 - smooth(0.9, 1.28, r)) * (1.0 - there));
        }
    }
    best
}

fn parts(q: Vec2) -> Vec4 {
    let fine = some(q * 108.0, 108) * 0.5 + some(q * 276.0, 276) * 0.5;
    let many = smooth(0.30, 0.72, some(q * 10.0, 10));
    let push = Vec2::new(some(q * 48.0, 48), some(q * 48.0 + 19.0, 48)) * 0.5 - 0.25;
    let large = pebble(q * 37.0 + push, 37, 0.25 + 0.65 * many);
    let small = pebble(q * 100.0, 100, 0.25 + 0.70 * many);
    let shade = 1.0 - 0.36 * large.y;
    let silt = (1.0 - 0.30 * small.y) * (1.0 - small.z) * shade * (1.0 - large.z);
    let stone = mix(small.x * small.z * shade, large.x * (0.7 + 0.6 * fine), large.z);
    let lies = 0.55 * smooth(0.35, 0.8, some(q * 20.0 + 13.0, 20) * 0.6 + fine * 0.4);
    Vec4::new(mix(silt / 1.15, 1.0, lies), stone * (1.0 - lies) * 0.5, fine, many)
}

/// With all its smaller copies, so that it does not flicker far off.
fn picture(side: usize) -> Image {
    let mut dots = vec![0u8; side * side * 4];
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rows = side.div_ceil(hands);
    std::thread::scope(|s| {
        for (n, part) in dots.chunks_mut(rows * side * 4).enumerate() {
            s.spawn(move || {
                for (i, dot) in part.chunks_exact_mut(4).enumerate() {
                    let at = Vec2::new((i % side) as f32 + 0.5, (n * rows + i / side) as f32 + 0.5) / side as f32;
                    dot.copy_from_slice(&parts(at).to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
                }
            });
        }
    });
    let (mut from, mut wide, mut levels) = (0, side, 1);
    while wide > 1 {
        let half = wide / 2;
        let next = dots.len();
        for z in 0..half {
            for x in 0..half {
                for k in 0..4 {
                    let one = |dx: usize, dz: usize| dots[from + ((z * 2 + dz) * wide + x * 2 + dx) * 4 + k] as u32;
                    let mean = (one(0, 0) + one(1, 0) + one(0, 1) + one(1, 1) + 2) / 4;
                    dots.push(mean as u8);
                }
            }
        }
        (from, wide, levels) = (next, half, levels + 1);
    }
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 };
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(dots);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bed_comes_again_without_a_seam() {
        for i in 0..200 {
            let along = i as f32 / 200.0;
            for (a, b) in [(Vec2::new(0.0, along), Vec2::new(1.0, along)), (Vec2::new(along, 0.0), Vec2::new(along, 1.0))] {
                assert!((parts(a + 1e-5) - parts(b + 1e-5)).abs().max_element() < 0.05, "{along}");
            }
        }
    }

    #[test]
    fn it_has_all_its_smaller_copies() {
        let image = picture(64);
        assert_eq!(image.texture_descriptor.mip_level_count, 7);
        assert_eq!(image.data.unwrap().len(), (0..7).map(|n| (64usize >> n).pow(2) * 4).sum::<usize>());
    }
}
