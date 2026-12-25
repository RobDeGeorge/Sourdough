//! The sky: gradient dome, the twin moons, their stardust ring, and stars.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::air::Air;
use super::beam::BeamMaterial;
use super::day::Now;
use super::pseudo_rand;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;

#[derive(Component)]
struct StardustRing {
    speed: f32,
}

#[derive(Component)]
struct Moons;

#[derive(Component)]
struct Stars;

/// Stays centred on the viewer, so the horizon never gets closer.
#[derive(Component)]
struct SkyFollower;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyMaterial {
    #[uniform(0)]
    clouds: Vec4,
    #[uniform(100)]
    pub air: Air,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }

    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
            .add_systems(OnEnter(AppState::Building), setup_sky)
            .add_systems(PostUpdate, follow_camera.before(TransformSystems::Propagate))
            .add_systems(Update, (turn_stardust, turn_heavens.run_if(resource_exists::<Now>)));
    }
}

fn setup_sky(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut domes: ResMut<Assets<SkyMaterial>>,
    mut halos: ResMut<Assets<BeamMaterial>>,
    area: Res<CurrentArea>,
) {
    // 1. Realistic twilight atmospheric sky dome (warm sunset amber-apricot over open sea -> dusk violet -> midnight blue)
    commands.spawn((
        InArea,
        NotShadowCaster,
        Mesh3d(meshes.add(Sphere::new(340.0).mesh().uv(48, 24).scaled_by(Vec3::splat(-1.0)))),
        MeshMaterial3d(domes.add(SkyMaterial {
            clouds: Vec4::new(area.def.look.clouds, 0.0025, 0.0, 0.0),
            air: Air::of(&area),
        })),
        Transform::default(),
        SkyFollower,
    ));

    // 2. Photorealistic Cratered Luma & Vesper + Wispy Translucent Stardust Veil
    let luma_dir = Vec3::from_array(area.def.moons.luma_dir).normalize_or(Vec3::new(0.38, 0.34, -0.86));
    let vesper_dir = Vec3::from_array(area.def.moons.vesper_dir).normalize_or(Vec3::new(0.26, 0.47, -0.84));

    let moon_dist = 240.0;
    let luma_pos = luma_dir * moon_dist;
    let vesper_pos = vesper_dir * moon_dist;
    let mid_pos = (luma_pos + vesper_pos) * 0.5;
    let sep = luma_pos.distance(vesper_pos);

    let sky_anchor = commands
        .spawn((InArea, Moons, Transform::default(), Visibility::default(), SkyFollower))
        .id();

    let moon_sphere = meshes.add(Sphere::new(1.0).mesh().uv(48, 32));
    let luma_albedo: Handle<Image> = asset_server.load("textures/luma_albedo.png");
    let luma_normal: Handle<Image> = asset_server.load("textures/luma_normal.png");
    let vesper_albedo: Handle<Image> = asset_server.load("textures/vesper_albedo.png");
    let vesper_normal: Handle<Image> = asset_server.load("textures/vesper_normal.png");
    let stardust_tex: Handle<Image> = asset_server
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::ClampToEdge,
                ..default()
            });
        })
        .load("textures/stardust_veil.png");

    // Cratered Luma (lit with realistic oblique twilight sun so craters & maria pop, subtle soft pearl emission)
    let luma_mat = materials.add(StandardMaterial {
        fog_enabled: false,
        base_color: Color::srgb(0.96, 0.92, 0.85),
        base_color_texture: Some(luma_albedo.clone()),
        normal_map_texture: Some(luma_normal),
        emissive: LinearRgba::new(3.2, 2.9, 2.5, 1.0),
        emissive_texture: Some(luma_albedo),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });
    let luma_halo = halos.add(BeamMaterial::halo(LinearRgba::new(1.0, 0.88, 0.70, 0.34)));

    // Cratered Vesper (cool pale silver-pearl with crisp crater normal map)
    let vesper_mat = materials.add(StandardMaterial {
        fog_enabled: false,
        base_color: Color::srgb(0.88, 0.92, 1.0),
        base_color_texture: Some(vesper_albedo.clone()),
        normal_map_texture: Some(vesper_normal),
        emissive: LinearRgba::new(1.7, 2.1, 2.9, 1.0),
        emissive_texture: Some(vesper_albedo),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });
    let vesper_halo = halos.add(BeamMaterial::halo(LinearRgba::new(0.66, 0.80, 1.0, 0.30)));

    commands.entity(sky_anchor).with_children(|parent| {
        // Luma & delicate atmospheric limb glow
        parent.spawn((
            NotShadowCaster,
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(luma_mat),
            Transform::from_translation(luma_pos)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.8, 0.25, 0.1))
                .with_scale(Vec3::splat(13.0)),
        ));
        parent.spawn((
            NotShadowCaster,
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(luma_halo),
            Transform::from_translation(luma_pos).with_scale(Vec3::splat(30.0)),
        ));

        // Vesper & delicate atmospheric limb glow
        parent.spawn((
            NotShadowCaster,
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(vesper_mat),
            Transform::from_translation(vesper_pos)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, -1.1, -0.3, 0.2))
                .with_scale(Vec3::splat(7.8)),
        ));
        parent.spawn((
            NotShadowCaster,
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(vesper_halo),
            Transform::from_translation(vesper_pos).with_scale(Vec3::splat(19.0)),
        ));

        // Wispy translucent cosmic stardust ribbon wrapping gracefully around Luma & Vesper
        let axis_dir = (vesper_pos - luma_pos).normalize_or(Vec3::X);
        let to_viewer = (-mid_pos).normalize_or(Vec3::Z);
        let ring_normal = axis_dir.cross(to_viewer).normalize_or(Vec3::Y);
        let ring_rot = Quat::from_rotation_arc(Vec3::Y, (ring_normal + to_viewer * 0.75).normalize());

        let major_a = (sep * 0.72).max(24.0);
        let major_b = major_a * 0.42;
        let ribbon_mesh = meshes.add(build_stardust_ribbon(major_a, major_b, 8.5, 96));
        let ribbon_mat = materials.add(StandardMaterial {
            fog_enabled: false,
            base_color: Color::srgba(0.92, 0.91, 0.96, 0.62),
            base_color_texture: Some(stardust_tex.clone()),
            emissive: LinearRgba::new(0.85, 0.82, 0.92, 1.0),
            emissive_texture: Some(stardust_tex),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            cull_mode: None,
            ..default()
        });

        parent.spawn((
            NotShadowCaster,
            Mesh3d(ribbon_mesh),
            MeshMaterial3d(ribbon_mat),
            Transform::from_translation(mid_pos).with_rotation(ring_rot),
            StardustRing { speed: 0.018 },
        ));
    });

    // The stars turn with the night, and the brightest show first at dusk.
    // One mesh: a thousand separate stars would cost more than the whole cove.
    let mut stars: Option<Mesh> = None;
    for i in 0..900u32 {
        let theta = pseudo_rand(i * 53 + 19) * std::f32::consts::TAU;
        let up = pseudo_rand(i * 71 + 5) * 2.0 - 1.0;
        let flat = (1.0 - up * up).sqrt();
        // Many faint, few bright.
        let size = 0.16 + 0.42 * pseudo_rand(i * 97 + 13).powi(5);
        let star = Sphere::new(size).mesh().ico(0).unwrap().translated_by(Vec3::new(theta.cos() * flat, up, theta.sin() * flat) * 305.0);
        match &mut stars {
            Some(all) => all.merge(&star).expect("stars are all alike"),
            None => stars = Some(star),
        }
    }
    commands.spawn((
        InArea,
        Stars,
        SkyFollower,
        NotShadowCaster,
        NoFrustumCulling,
        Mesh3d(meshes.add(stars.unwrap())),
        MeshMaterial3d(materials.add(StandardMaterial {
            fog_enabled: false,
            base_color: Color::BLACK,
            alpha_mode: AlphaMode::Add,
            unlit: true,
            ..default()
        })),
        Transform::default(),
    ));
}

/// Moons and stars go round once a day, together.
fn turn_heavens(
    now: Res<Now>,
    fresh: Query<(), Added<Stars>>,
    mut moons: Query<(&mut Transform, &mut Visibility), (With<Moons>, Without<Stars>)>,
    mut stars: Query<(&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), With<Stars>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !now.is_changed() && fresh.is_empty() {
        return;
    }
    let shown = |yes| if yes { Visibility::Inherited } else { Visibility::Hidden };
    for (mut at, mut seen) in &mut moons {
        at.rotation = now.turned;
        seen.set_if_neq(shown(now.luma.y.max(now.vesper.y) > -0.12));
    }
    for (mut at, mut seen, look) in &mut stars {
        at.rotation = now.turned;
        seen.set_if_neq(shown(now.stars > 0.01));
        if let Some(mut m) = materials.get_mut(&look.0) {
            let k = now.stars * now.stars;
            m.base_color = Color::linear_rgb(6.0 * k, 6.3 * k, 7.2 * k);
        }
    }
}

fn follow_camera(
    camera: Query<&Transform, (With<PlayerCamera>, Without<SkyFollower>)>,
    mut sky: Query<&mut Transform, With<SkyFollower>>,
) {
    if let Ok(camera) = camera.single() {
        for mut transform in &mut sky {
            transform.translation.x = camera.translation.x;
            transform.translation.z = camera.translation.z;
        }
    }
}

fn turn_stardust(time: Res<Time>, mut rings: Query<(&mut Transform, &StardustRing)>) {
    for (mut transform, ring) in &mut rings {
        transform.rotate_local_y(ring.speed * time.delta_secs());
    }
}

/// Elliptical translucent ribbon mesh wrapping gracefully around Luma & Vesper.
fn build_stardust_ribbon(rx: f32, rz: f32, half_width: f32, segs: usize) -> Mesh {
    let mut positions = Vec::with_capacity((segs + 1) * 2);
    let mut normals = Vec::with_capacity((segs + 1) * 2);
    let mut uvs = Vec::with_capacity((segs + 1) * 2);
    let mut indices = Vec::with_capacity(segs * 6);

    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let a = u * std::f32::consts::TAU;
        let ca = a.cos();
        let sa = a.sin();
        let inner_x = ca * (rx - half_width);
        let inner_z = sa * (rz - half_width * 0.65);
        let outer_x = ca * (rx + half_width);
        let outer_z = sa * (rz + half_width * 0.65);
        let wave_y = (a * 2.0).sin() * 1.4;

        positions.push([inner_x, wave_y, inner_z]);
        positions.push([outer_x, -wave_y * 0.5, outer_z]);
        normals.push([0.0, 1.0, 0.0]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push([u * 2.0, 0.0]);
        uvs.push([u * 2.0, 1.0]);
    }

    for i in 0..segs as u32 {
        let i0 = i * 2;
        let i1 = i0 + 1;
        let i2 = i0 + 2;
        let i3 = i0 + 3;
        indices.extend_from_slice(&[i0, i1, i2, i2, i1, i3]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
