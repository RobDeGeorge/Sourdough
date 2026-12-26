//! The sky: gradient dome, the twin moons, the dust along their path, and stars.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use super::moons::{self, Moon};
use super::pseudo_rand;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;

/// Stands behind a moon, so no star shines through its dark side.
#[derive(Component)]
struct HidesStars {
    vesper: bool,
}

#[derive(Component)]
struct Stars;

/// Stays centred on the viewer, so the horizon never gets closer.
#[derive(Component)]
struct SkyFollower;

/// Matches `Sky` in assets/shaders/sky.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Sky {
    /// How much, how fast.
    clouds: Vec4,
    /// Where each moon is, in world radii from the middle of the world, and
    /// how big it is.
    luma: Vec4,
    vesper: Vec4,
    /// Square to the path the dust lies along, then how bright the dust is.
    dust: Vec4,
    /// How bright the moons are to an eye used to this hour.
    eye: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyMaterial {
    #[uniform(0)]
    sky: Sky,
    #[texture(1)]
    #[sampler(2)]
    luma: Handle<Image>,
    #[texture(3)]
    luma_relief: Handle<Image>,
    #[texture(4)]
    vesper: Handle<Image>,
    #[texture(5)]
    vesper_relief: Handle<Image>,
    #[uniform(100)]
    pub air: Air,
}

impl SkyMaterial {
    pub fn turn_to(&mut self, now: &Now) {
        let place = |m: &Moon| m.at.extend(m.body);
        self.sky.luma = place(&now.luma);
        self.sky.vesper = place(&now.vesper);
        self.sky.dust = now.luma.square.extend(now.stars * now.stars);
        self.sky.eye.x = 0.4 + 2.2 * now.stars;
    }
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

/// Matches `Star` in assets/shaders/star.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Star {
    color: Vec4,
    clouds: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct StarMaterial {
    #[uniform(0)]
    star: Star,
}

impl Material for StarMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/star.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MaterialPlugin::<SkyMaterial>::default(), MaterialPlugin::<StarMaterial>::default()))
            .add_systems(OnEnter(AppState::Building), setup_sky)
            .add_systems(PostUpdate, follow_camera.before(TransformSystems::Propagate))
            .add_systems(Update, turn_heavens.run_if(resource_exists::<Now>.and_then(resource_exists::<CurrentArea>)));
    }
}

fn setup_sky(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StarMaterial>>,
    mut domes: ResMut<Assets<SkyMaterial>>,
    area: Res<CurrentArea>,
) {
    // 1. Realistic twilight atmospheric sky dome (warm sunset amber-apricot over open sea -> dusk violet -> midnight blue)
    let clouds = Vec4::new(area.def.look.clouds, 0.0025, 0.0, 0.0);
    let (luma, vesper) = moons::at(0.0);
    let relief = |name: &str| asset_server.load_builder().with_settings(|s: &mut ImageLoaderSettings| s.is_srgb = false).load(format!("textures/{name}_normal.png"));
    let dome = domes.add(SkyMaterial {
        sky: Sky {
            clouds,
            luma: luma.at.extend(luma.body),
            vesper: vesper.at.extend(vesper.body),
            dust: Vec4::Y.with_w(0.0),
            eye: Vec4::ONE,
        },
        luma: asset_server.load("textures/luma_albedo.png"),
        luma_relief: relief("luma"),
        vesper: asset_server.load("textures/vesper_albedo.png"),
        vesper_relief: relief("vesper"),
        air: Air::of(&area),
    });
    commands.spawn((
        InArea,
        NotShadowCaster,
        Mesh3d(meshes.add(Sphere::new(340.0).mesh().uv(48, 24).scaled_by(Vec3::splat(-1.0)))),
        MeshMaterial3d(dome.clone()),
        Transform::default(),
        SkyFollower,
    ));

    // 2. The moons are drawn by the dome itself, behind its clouds. All they
    // need here is something in front of the stars, painted as the same sky.
    let ball = meshes.add(Sphere::new(1.0).mesh().uv(32, 16));
    for vesper in [false, true] {
        commands.spawn((
            InArea,
            HidesStars { vesper },
            NotShadowCaster,
            NoFrustumCulling,
            Mesh3d(ball.clone()),
            MeshMaterial3d(dome.clone()),
            Transform::default(),
        ));
    }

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
        MeshMaterial3d(materials.add(StarMaterial { star: Star { color: Vec4::ZERO, clouds } })),
        Transform::default(),
    ));
}

/// The stars go round once a day, the way the sun does.
fn turn_heavens(
    now: Res<Now>,
    area: Res<CurrentArea>,
    fresh: Query<(), Added<Stars>>,
    mut stars: Query<(&mut Transform, &mut Visibility, &MeshMaterial3d<StarMaterial>), With<Stars>>,
    mut materials: ResMut<Assets<StarMaterial>>,
) {
    if !now.is_changed() && fresh.is_empty() {
        return;
    }
    let shown = |yes| if yes { Visibility::Inherited } else { Visibility::Hidden };
    for (mut at, mut seen, look) in &mut stars {
        at.rotation = now.turned;
        seen.set_if_neq(shown(now.stars > 0.01));
        if let Some(mut m) = materials.get_mut(&look.0) {
            let k = now.stars * now.stars * area.tune.stars;
            m.star.color = Vec4::new(6.0 * k, 6.3 * k, 7.2 * k, 0.0);
        }
    }
}

fn follow_camera(
    now: Option<Res<Now>>,
    camera: Query<&Transform, (With<PlayerCamera>, Without<SkyFollower>, Without<HidesStars>)>,
    mut sky: Query<&mut Transform, With<SkyFollower>>,
    mut hiders: Query<(&mut Transform, &HidesStars), Without<SkyFollower>>,
) {
    if let Ok(camera) = camera.single() {
        if let Some(now) = now {
            for (mut at, which) in &mut hiders {
                let moon = if which.vesper { &now.vesper } else { &now.luma };
                at.translation = camera.translation + moon.way * 240.0;
                // A hair small, so its corners never show.
                at.scale = Vec3::splat(240.0 * moon.wide().sin() * 0.985);
            }
        }
        for mut transform in &mut sky {
            transform.translation.x = camera.translation.x;
            transform.translation.z = camera.translation.z;
        }
    }
}
