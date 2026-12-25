use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::meta::BiomeMeta;
use crate::water::{OceanMaterial, OceanUniforms};

#[derive(Component)]
pub struct StardustRing {
    pub speed: f32,
}

#[derive(Component)]
pub struct FloatingEmber {
    pub origin: Vec3,
    pub phase: f32,
    pub radius: f32,
    pub height: f32,
}

#[derive(Component)]
pub struct OceanSurface;

#[derive(Component)]
pub struct SkyFollower;

pub fn setup_sky_and_ocean(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ocean_materials: ResMut<Assets<OceanMaterial>>,
    meta: Res<BiomeMeta>,
) {
    // 1. Realistic twilight atmospheric sky dome (warm sunset amber-apricot over open sea -> dusk violet -> midnight blue)
    let sky_mesh = build_twilight_dome(340.0, 56, 32);
    commands.spawn((
        Mesh3d(meshes.add(sky_mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        SkyFollower,
    ));

    // 2. Photorealistic Cratered Luma & Vesper + Wispy Translucent Stardust Veil
    let luma_dir = Vec3::from_array(meta.moons.luma_dir).normalize_or(Vec3::new(0.38, 0.34, -0.86));
    let vesper_dir = Vec3::from_array(meta.moons.vesper_dir).normalize_or(Vec3::new(0.26, 0.47, -0.84));

    let moon_dist = 240.0;
    let luma_pos = luma_dir * moon_dist;
    let vesper_pos = vesper_dir * moon_dist;
    let mid_pos = (luma_pos + vesper_pos) * 0.5;
    let sep = luma_pos.distance(vesper_pos);

    let sky_anchor = commands
        .spawn((Transform::default(), Visibility::default(), SkyFollower))
        .id();

    let moon_sphere = meshes.add(Sphere::new(1.0).mesh().uv(48, 32));
    let luma_albedo: Handle<Image> = asset_server.load("textures/luma_albedo.png");
    let luma_normal: Handle<Image> = asset_server.load("textures/luma_normal.png");
    let vesper_albedo: Handle<Image> = asset_server.load("textures/vesper_albedo.png");
    let vesper_normal: Handle<Image> = asset_server.load("textures/vesper_normal.png");
    let stardust_tex: Handle<Image> = asset_server.load_with_settings(
        "textures/stardust_veil.png",
        |s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::ClampToEdge,
                ..default()
            });
        },
    );

    // Cratered Luma (lit with realistic oblique twilight sun so craters & maria pop, subtle soft pearl emission)
    let luma_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.92, 0.85),
        base_color_texture: Some(luma_albedo.clone()),
        normal_map_texture: Some(luma_normal),
        emissive: LinearRgba::new(0.75, 0.68, 0.58, 1.0),
        emissive_texture: Some(luma_albedo),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });
    let luma_halo = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.90, 0.76, 0.055),
        emissive: LinearRgba::new(0.45, 0.38, 0.28, 1.0),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        cull_mode: None,
        ..default()
    });

    // Cratered Vesper (cool pale silver-pearl with crisp crater normal map)
    let vesper_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.92, 1.0),
        base_color_texture: Some(vesper_albedo.clone()),
        normal_map_texture: Some(vesper_normal),
        emissive: LinearRgba::new(0.62, 0.70, 0.88, 1.0),
        emissive_texture: Some(vesper_albedo),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });
    let vesper_halo = materials.add(StandardMaterial {
        base_color: Color::srgba(0.78, 0.88, 1.0, 0.05),
        emissive: LinearRgba::new(0.32, 0.42, 0.62, 1.0),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        cull_mode: None,
        ..default()
    });

    commands.entity(sky_anchor).with_children(|parent| {
        // Luma & delicate atmospheric limb glow
        parent.spawn((
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(luma_mat),
            Transform::from_translation(luma_pos)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.8, 0.25, 0.1))
                .with_scale(Vec3::splat(13.0)),
        ));
        parent.spawn((
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(luma_halo),
            Transform::from_translation(luma_pos).with_scale(Vec3::splat(17.5)),
        ));

        // Vesper & delicate atmospheric limb glow
        parent.spawn((
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(vesper_mat),
            Transform::from_translation(vesper_pos)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, -1.1, -0.3, 0.2))
                .with_scale(Vec3::splat(7.8)),
        ));
        parent.spawn((
            Mesh3d(moon_sphere.clone()),
            MeshMaterial3d(vesper_halo),
            Transform::from_translation(vesper_pos).with_scale(Vec3::splat(11.0)),
        ));

        // Wispy translucent cosmic stardust ribbon wrapping gracefully around Luma & Vesper
        let axis_dir = (vesper_pos - luma_pos).normalize_or(Vec3::X);
        let to_viewer = (-mid_pos).normalize_or(Vec3::Z);
        let ring_normal = axis_dir.cross(to_viewer).normalize_or(Vec3::Y);
        let ring_rot = Quat::from_rotation_arc(Vec3::Y, (ring_normal + to_viewer * 0.22).normalize());

        let major_a = (sep * 0.72).max(24.0);
        let major_b = major_a * 0.42;
        let ribbon_mesh = meshes.add(build_stardust_ribbon(major_a, major_b, 8.5, 96));
        let ribbon_mat = materials.add(StandardMaterial {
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
            Mesh3d(ribbon_mesh),
            MeshMaterial3d(ribbon_mat),
            Transform::from_translation(mid_pos).with_rotation(ring_rot),
            StardustRing { speed: 0.018 },
        ));

        // Crisp, subtle pinpoint twilight stars in upper sky (much finer than V1)
        let star_mesh = meshes.add(Sphere::new(0.24).mesh().ico(0).unwrap());
        let star_mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.95, 0.96, 1.0, 0.65),
            emissive: LinearRgba::new(1.15, 1.2, 1.38, 1.0),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            ..default()
        });
        for i in 0..220u32 {
            let theta = pseudo_rand(i * 53 + 19) * std::f32::consts::TAU;
            let elev = 0.28 + pseudo_rand(i * 71 + 5) * 1.22;
            let dist = 305.0;
            let pos = Vec3::new(
                theta.cos() * elev.cos() * dist,
                elev.sin() * dist,
                theta.sin() * elev.cos() * dist,
            );
            let s = 0.35 + pseudo_rand(i * 97 + 13) * 0.75;
            parent.spawn((
                Mesh3d(star_mesh.clone()),
                MeshMaterial3d(star_mat.clone()),
                Transform::from_translation(pos).with_scale(Vec3::splat(s)),
            ));
        }
    });

    // 3. Realistic Animated WGSL Fresnel Ocean Surface
    let water_normal: Handle<Image> = asset_server.load_with_settings(
        "textures/water_normal.png",
        |s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..default()
            });
        },
    );

    let beacon_p = meta
        .lighthouse_beacon
        .as_ref()
        .map(|b| Vec3::from_array(b.pos))
        .unwrap_or(Vec3::new(14.0, 19.4, 14.0));

    let ocean_mat = ocean_materials.add(OceanMaterial {
        uniforms: OceanUniforms {
            deep_color: Vec4::new(0.008, 0.018, 0.042, 1.0),
            shallow_color: Vec4::new(0.018, 0.042, 0.065, 1.0),
            sky_horizon: Vec4::new(0.56, 0.31, 0.25, 1.0),
            sky_zenith: Vec4::new(0.03, 0.05, 0.13, 1.0),
            luma_dir: luma_dir.extend(1.0),
            vesper_dir: vesper_dir.extend(1.0),
            beacon_pos: beacon_p.extend(1.0),
            params: Vec4::new(1.25, 1.0, 0.72, 34.0),
        },
        normal_texture: water_normal,
    });

    let water_mesh = meshes.add(Plane3d::default().mesh().size(760.0, 760.0).subdivisions(24));
    commands.spawn((
        Mesh3d(water_mesh),
        MeshMaterial3d(ocean_mat),
        Transform::from_xyz(0.0, 0.0, 0.0),
        OceanSurface,
    ));

    // Dark seabed under shallow cove water
    let seabed_mesh = meshes.add(Plane3d::default().mesh().size(780.0, 780.0));
    let seabed_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.015, 0.025, 0.04),
        perceptual_roughness: 0.98,
        ..default()
    });
    commands.spawn((
        Mesh3d(seabed_mesh),
        MeshMaterial3d(seabed_mat),
        Transform::from_xyz(0.0, -4.5, 0.0),
    ));

    // 4. Subtle warm rising campfire/lantern ember motes
    let mote_mesh = meshes.add(Sphere::new(0.026).mesh().ico(0).unwrap());
    let mote_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.78, 0.40, 0.8),
        emissive: LinearRgba::new(2.8, 1.6, 0.5, 1.0),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    for (idx, lantern) in meta.lanterns.iter().enumerate() {
        let origin = Vec3::from_array(lantern.pos);
        for j in 0..2u32 {
            let seed = (idx as u32) * 13 + j * 29 + 1;
            commands.spawn((
                Mesh3d(mote_mesh.clone()),
                MeshMaterial3d(mote_mat.clone()),
                Transform::from_translation(origin),
                FloatingEmber {
                    origin,
                    phase: pseudo_rand(seed) * std::f32::consts::TAU,
                    radius: 0.28 + pseudo_rand(seed + 5) * 0.55,
                    height: 0.75 + pseudo_rand(seed + 9) * 1.0,
                },
            ));
        }
    }
}

pub fn sync_sky_to_camera(
    cam_q: Query<&Transform, (With<Camera3d>, Without<SkyFollower>)>,
    mut sky_q: Query<&mut Transform, (With<SkyFollower>, Without<Camera3d>)>,
) {
    if let Ok(cam_tf) = cam_q.get_single() {
        for mut sky_tf in &mut sky_q {
            sky_tf.translation.x = cam_tf.translation.x;
            sky_tf.translation.z = cam_tf.translation.z;
        }
    }
}

pub fn animate_stardust_ring(
    time: Res<Time>,
    mut ring_q: Query<(&mut Transform, &StardustRing)>,
) {
    for (mut tf, ring) in &mut ring_q {
        tf.rotate_local_y(ring.speed * time.delta_secs());
    }
}

pub fn animate_floating_embers(
    time: Res<Time>,
    mut ember_q: Query<(&mut Transform, &FloatingEmber)>,
) {
    let t = time.elapsed_secs();
    for (mut tf, ember) in &mut ember_q {
        let a = t * 0.55 + ember.phase;
        let lift = ((t * 0.26 + ember.phase * 0.3) % 1.0) * ember.height;
        tf.translation = Vec3::new(
            ember.origin.x + a.cos() * ember.radius,
            ember.origin.y - 0.08 + lift,
            ember.origin.z + a.sin() * ember.radius,
        );
        let fade = (lift / ember.height * std::f32::consts::PI).sin().max(0.12);
        tf.scale = Vec3::splat(fade);
    }
}

pub fn animate_ocean(
    time: Res<Time>,
    mut water_q: Query<&mut Transform, With<OceanSurface>>,
) {
    let t = time.elapsed_secs();
    if let Ok(mut water_tf) = water_q.get_single_mut() {
        water_tf.translation.y = (t * 0.65).sin() * 0.035;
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

fn build_twilight_dome(radius: f32, sectors: usize, stacks: usize) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        let elev = -0.15 + v * (std::f32::consts::FRAC_PI_2 + 0.15);
        let y = elev.sin() * radius;
        let r = elev.cos() * radius;
        let h_norm = ((elev + 0.03) / std::f32::consts::FRAC_PI_2).clamp(0.0, 1.0);

        for j in 0..=sectors {
            let u = j as f32 / sectors as f32;
            let az = u * std::f32::consts::TAU;
            let x = az.cos() * r;
            let z = az.sin() * r;

            // Natural golden sunset afterglow toward the open sea (-Z)
            let north_warmth = ((-z / radius).clamp(0.0, 1.0)).powf(1.8) * (1.0 - h_norm).powf(3.0);

            let col = twilight_gradient(h_norm, north_warmth);
            positions.push([x, y, z]);
            let n = Vec3::new(-x, -y, -z).normalize_or(Vec3::Y);
            normals.push(n.to_array());
            colors.push(col);
        }
    }

    let stride = (sectors + 1) as u32;
    for i in 0..stacks as u32 {
        for j in 0..sectors as u32 {
            let a = i * stride + j;
            let b = a + 1;
            let c = (i + 1) * stride + j;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn twilight_gradient(h: f32, north_warmth: f32) -> [f32; 4] {
    // Grounded, realistic post-sunset twilight palette matching aarfontein_dusk
    let c0 = Vec3::new(0.54, 0.28, 0.19); // low amber-terracotta dusk horizon
    let c1 = Vec3::new(0.24, 0.15, 0.23); // soft twilight mauve
    let c2 = Vec3::new(0.06, 0.08, 0.17); // deep marine blue hour
    let c3 = Vec3::new(0.018, 0.026, 0.075); // crisp starry zenith

    let base = if h < 0.11 {
        c0.lerp(c1, h / 0.11)
    } else if h < 0.38 {
        c1.lerp(c2, (h - 0.11) / 0.27)
    } else {
        c2.lerp(c3, (h - 0.38) / 0.62)
    };
    let warm = base + Vec3::new(0.28, 0.14, 0.05) * north_warmth;
    [warm.x.min(1.0), warm.y.min(1.0), warm.z.min(1.0), 1.0]
}

fn pseudo_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277803737);
    x = (x >> 22) ^ x;
    (x as f32) / (u32::MAX as f32)
}
