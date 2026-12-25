//! The sea around an area, and the bed beneath it.

use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::area::CurrentArea;
use crate::state::AppState;

/// Matches `OceanUniforms` in assets/shaders/ocean.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
struct OceanUniforms {
    deep_color: Vec4,
    shallow_color: Vec4,
    sky_horizon: Vec4,
    sky_zenith: Vec4,
    luma_dir: Vec4,
    vesper_dir: Vec4,
    /// x = ripple scale, y = speed, z = ripple strength, w = shore radius
    params: Vec4,
    /// xyz = position, w = brightness on the water; zero when unused.
    glints: [Vec4; MAX_GLINTS],
}

const MAX_GLINTS: usize = 6;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct OceanMaterial {
    #[uniform(0)]
    uniforms: OceanUniforms,
    #[texture(1)]
    #[sampler(2)]
    normal_texture: Handle<Image>,
}

impl Material for OceanMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/ocean.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Component)]
struct OceanSurface {
    level: f32,
}

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<OceanMaterial>::default())
            .add_systems(OnEnter(AppState::Building), setup_ocean)
            .add_systems(Update, swell);
    }
}

/// The lights that glitter on the sea: the beacon, then the lanterns nearest
/// the waterline. Taken from the area, so moving a lantern moves its glint.
fn glints(area: &CurrentArea) -> [Vec4; MAX_GLINTS] {
    let mut near_water: Vec<_> = area
        .lanterns
        .iter()
        .map(|l| Vec3::from(l.pos).extend(l.intensity * 0.35))
        .filter(|l| l.y < area.water_level_y + 5.0)
        .collect();
    near_water.sort_by(|a, b| a.y.total_cmp(&b.y));

    let beacon = area.lighthouse_beacon.iter().map(|b| Vec3::from(b.pos).extend(120.0));
    let mut out = [Vec4::ZERO; MAX_GLINTS];
    for (slot, light) in out.iter_mut().zip(beacon.chain(near_water)) {
        *slot = light;
    }
    out
}

fn setup_ocean(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ocean_materials: ResMut<Assets<OceanMaterial>>,
    area: Res<CurrentArea>,
) {
    // 3. Realistic Animated WGSL Fresnel Ocean Surface
    let water_normal: Handle<Image> = asset_server
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..default()
            });
        })
        .load("textures/water_normal.png");

    let direction = |d: [f32; 3]| Vec3::from(d).normalize_or(Vec3::Y).extend(1.0);
    let ocean_mat = ocean_materials.add(OceanMaterial {
        uniforms: OceanUniforms {
            deep_color: Vec4::new(0.008, 0.018, 0.042, 1.0),
            shallow_color: Vec4::new(0.018, 0.042, 0.065, 1.0),
            sky_horizon: Vec4::new(0.56, 0.31, 0.25, 1.0),
            sky_zenith: Vec4::new(0.03, 0.05, 0.13, 1.0),
            luma_dir: direction(area.moons.luma_dir),
            vesper_dir: direction(area.moons.vesper_dir),
            params: Vec4::new(1.25, 1.0, 0.72, 34.0),
            glints: glints(&area),
        },
        normal_texture: water_normal,
    });

    let water_mesh = meshes.add(Plane3d::default().mesh().size(760.0, 760.0).subdivisions(24));
    commands.spawn((
        NotShadowCaster,
        Mesh3d(water_mesh),
        MeshMaterial3d(ocean_mat),
        Transform::from_xyz(0.0, area.water_level_y, 0.0),
        OceanSurface { level: area.water_level_y },
    ));

    // Dark seabed under shallow cove water
    let seabed_mesh = meshes.add(Plane3d::default().mesh().size(780.0, 780.0));
    let seabed_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.015, 0.025, 0.04),
        perceptual_roughness: 0.98,
        ..default()
    });
    commands.spawn((
        NotShadowCaster,
        Mesh3d(seabed_mesh),
        MeshMaterial3d(seabed_mat),
        Transform::from_xyz(0.0, area.water_level_y - 4.5, 0.0),
    ));
}

fn swell(time: Res<Time>, mut surfaces: Query<(&mut Transform, &OceanSurface)>) {
    let rise = (time.elapsed_secs() * 0.65).sin() * 0.035;
    for (mut transform, ocean) in &mut surfaces {
        transform.translation.y = ocean.level + rise;
    }
}
