//! The sky: gradient dome, the twin moons, the dust along their path, and stars.

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::image::ImageLoaderSettings;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use super::moons::{self, Moon};
use super::pseudo_rand;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::player::outside::EyeStands;
use crate::state::AppState;

/// Stands behind a moon, so no star shines through its dark side.
#[derive(Component)]
struct HidesStars {
    vesper: bool,
}

#[derive(Component)]
struct Stars {
    /// Those of the Milky Way, only in the richer sky.
    milky: bool,
}

/// Stays centred on the viewer, so the horizon never gets closer.
#[derive(Component)]
struct SkyFollower;

/// Matches `Sky` in assets/shaders/sky.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Sky {
    /// How much, how fast; last, how much there usually is.
    clouds: Vec4,
    /// Where each moon is, in world radii from the middle of the world, and
    /// how big it is.
    luma: Vec4,
    vesper: Vec4,
    /// Square to the path the dust lies along, then how bright the dust is.
    dust: Vec4,
    /// How bright the moons are to an eye used to this hour; how much fog there is.
    eye: Vec4,
    /// Lightning: `Flash`.
    flash: Vec4,
    /// The Milky Way: the pole of its circle and how bright its glow is; then its heart.
    band: Vec4,
    heart: Vec4,
}

/// One flash of lightning in the clouds. `at` is a place as things are drawn, `strength` 0 to 1; at 0 it costs nothing. Whoever makes the
/// weather writes it, as often as wanted within one strike; only the sky is lit by it.
#[derive(Resource, Clone, Copy, PartialEq, Default, Debug)]
pub struct Flash {
    pub at: Vec3,
    pub strength: f32,
}

fn strike(flash: Res<Flash>, domes: Query<&MeshMaterial3d<SkyMaterial>>, mut skies: ResMut<Assets<SkyMaterial>>) {
    let now = flash.at.extend(flash.strength.clamp(0.0, 1.0));
    for dome in &domes {
        // Asking for it in order to change it already sends it to the card.
        if skies.get(&dome.0).is_some_and(|s| s.sky.flash != now && (s.sky.flash.w > 0.0 || now.w > 0.0))
            && let Some(mut sky) = skies.get_mut(&dome.0)
        {
            sky.sky.flash = now;
        }
    }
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
        self.sky.dust.w = now.stars * now.stars;
        self.sky.band.w = now.stars * now.stars;
        self.wheel(&now.luma, &now.vesper, now.turned);
        self.sky.eye.x = (0.4 + 2.2 * now.stars) * now.weather.moon_seen();
        self.sky.eye.y = now.weather.fog;
        self.sky.heart.w = 0.5 * ring_round_the_sun(now.day) + if rainbow(now.day, &now.weather) { 1.0 } else { 0.0 };
        self.sky.clouds.x = now.weather.clouds(self.sky.clouds.w);
    }

    /// Only what goes round: the moons, the dust along their path, the Milky Way.
    fn wheel(&mut self, luma: &Moon, vesper: &Moon, turned: Quat) {
        self.sky.luma = luma.at.extend(luma.body);
        self.sky.vesper = vesper.at.extend(vesper.body);
        self.sky.dust = luma.square.extend(self.sky.dust.w);
        self.sky.band = (turned * band_leans() * Vec3::Y).extend(self.sky.band.w);
        self.sky.heart = (turned * band_leans() * Vec3::X).extend(self.sky.heart.w);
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
    /// w how much they twinkle.
    color: Vec4,
    clouds: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct StarMaterial {
    #[uniform(0)]
    star: Star,
}

impl Material for StarMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/star.wesl".into()
    }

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
        app.add_plugins((crate::ready::PaintPlugin::<SkyMaterial>::default(), crate::ready::PaintPlugin::<StarMaterial>::default()))
            .init_resource::<Flash>()
            .add_systems(OnEnter(AppState::Building), setup_sky)
            .add_systems(PostUpdate, strike)
            .add_systems(PostUpdate, follow_camera.in_set(EyeStands))
            .add_systems(PostUpdate, wheel_sky.before(TransformSystems::Propagate).before(AssetEventSystems).run_if(resource_exists::<Now>))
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
    let clouds = Vec4::new(area.def.look.clouds, 0.0025, 0.0, area.def.look.clouds);
    let (luma, vesper) = moons::at(0.0);
    let relief = |name: &str| asset_server.load_builder().with_settings(|s: &mut ImageLoaderSettings| s.is_srgb = false).load(format!("textures/{name}_normal.png"));
    let dome = domes.add(SkyMaterial {
        sky: Sky {
            clouds,
            luma: luma.at.extend(luma.body),
            vesper: vesper.at.extend(vesper.body),
            dust: Vec4::Y.with_w(0.0),
            eye: Vec4::ONE,
            flash: Vec4::ZERO,
            band: Vec4::Y.with_w(0.0),
            heart: Vec4::X.with_w(0.0),
        },
        luma: asset_server.load("textures/luma_albedo.png"),
        luma_relief: relief("luma"),
        vesper: asset_server.load("textures/vesper_albedo.png"),
        vesper_relief: relief("vesper"),
        air: Air::of(&area),
    });
    commands.spawn((
        (InArea, Layer::Sky),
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
            (InArea, Layer::Sky),
            HidesStars { vesper },
            NotShadowCaster,
            NoFrustumCulling,
            Mesh3d(ball.clone()),
            MeshMaterial3d(dome.clone()),
            Transform::default(),
        ));
    }

    // The stars turn with the night, and the brightest show first at dusk. The Milky Way is as many again, faint.
    for (mesh, milky) in [(star_mesh(900, scattered), false), (star_mesh(MILKY, in_the_band), true)] {
        let mut stars = commands.spawn((
            (InArea, Layer::Sky),
            Stars { milky },
            SkyFollower,
            NotShadowCaster,
            NoFrustumCulling,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StarMaterial { star: Star { color: Vec4::ZERO, clouds } })),
            Transform::default(),
        ));
        if milky {
            stars.insert(Visibility::Hidden);
        }
    }
}

/// Stars of the Milky Way. All stay far under a pixel: together they are a soft band, not dots.
const MILKY: u32 = 8400;
/// From this one on they are the faintest, close to its middle line.
const FAINT: u32 = 5200;

/// A star: where, how wide it looks at 305 m, and how warm, -1 blue to 1 amber.
type OneStar = (Vec3, f32, f32);

/// Anywhere; many faint, few bright. Most are white, some lean to amber, some to blue.
fn scattered(i: u32) -> OneStar {
    let theta = pseudo_rand(i * 53 + 19) * std::f32::consts::TAU;
    let up = pseudo_rand(i * 71 + 5) * 2.0 - 1.0;
    let flat = (1.0 - up * up).sqrt();
    let bright = pseudo_rand(i * 97 + 13).powi(5);
    // Most are white; the brightest show their colour, as Betelgeuse and Rigel do.
    let hue = pseudo_rand(i * 31 + 7) * 2.0 - 1.0;
    let hue = hue.signum() * hue.abs().powf(3.0 - 2.4 * (bright * 2.5).min(1.0));
    (Vec3::new(theta.cos() * flat, up, theta.sin() * flat), 0.16 + 0.42 * bright, hue)
}

/// Not after every shower: on one day in three. Or when somebody asked for it, for by itself it is never so wet without a drop falling.
fn rainbow(day: i32, weather: &super::weather::Weather) -> bool {
    pseudo_rand(day.unsigned_abs() * 53 + 8) < 0.34 || weather.rain == 0.0 && weather.wet > 0.97
}

/// On one day in four there is ice high up, and a ring round the sun: how much of one.
fn ring_round_the_sun(day: i32) -> f32 {
    let luck = pseudo_rand(day.unsigned_abs() * 37 + 3);
    ((luck - 0.75) * 6.0).clamp(0.0, 1.0)
}

/// How the band of the Milky Way leans among the stars: its middle at +x, its pole at +y.
fn band_leans() -> Quat {
    Quat::from_rotation_x(0.62) * Quat::from_rotation_z(1.05)
}

/// Along a great circle that is leant over, thick in its middle line and thinner outwards without an end, warmer and wider towards
/// its heart, with a dark lane down it. Few are bright and very many hardly there: `band` in sky.wesl is the glow of the rest.
fn in_the_band(i: u32) -> OneStar {
    let r = |k: u32| pseudo_rand(i * 67 + k * 7919 + 101);
    // Thicker here and thinner there, but never folded back: where it was, the stars lay in thin rows across the band.
    let along = (r(1) + 0.010 * (r(1) * 41.0).sin() + 0.0015 * (r(1) * 97.0).sin()) * std::f32::consts::TAU;
    let heart = (0.5 + 0.5 * along.cos()).powi(3);
    // A true bell: the sum of a few numbers has an edge, and it showed.
    let off = (-2.0 * r(2).max(1e-4).ln()).sqrt() * (r(3) * std::f32::consts::TAU).cos() * (0.10 + 0.07 * heart) * if i < FAINT { 1.0 } else { 0.7 };
    let lane = 0.02 + 0.015 * (along * 5.0).sin();
    let dark = 1.0 - 0.6 * (-((off - lane) / 0.022).powi(2)).exp();
    let at = band_leans() * Vec3::new(along.cos() * off.cos(), off.sin(), along.sin() * off.cos());
    // Ten times as many of each fainter kind.
    let wide = if i < FAINT { 0.042 * (r(4) + 0.012).powf(-0.40) } else { 0.040 + 0.016 * r(4) };
    // The eye sees colour in the bright ones only.
    let hue = (r(6) * 2.0 - 1.0) * ((wide - 0.06) / 0.10).clamp(0.0, 1.0);
    (at, wide * dark, (heart * 0.35 - 0.12 + hue).clamp(-1.0, 1.0))
}

/// One mesh: a thousand separate stars would cost more than the whole cove.
/// Every corner of a star's card is at the star itself; the shader spreads them.
/// UV: which corner. Second UV: how wide it looks, and a number of its own.
fn star_mesh(many: u32, star: impl Fn(u32) -> OneStar) -> Mesh {
    let (mut points, mut corners, mut own, mut tints, mut faces) = (vec![], vec![], vec![], vec![], vec![]);
    for i in 0..many {
        let (at, size, warm) = star(i);
        let tint = [1.0 + 0.30 * warm, 1.0 - 0.10 * warm.abs(), 1.0 - 0.50 * warm.max(0.0) - 0.16 * warm.min(0.0), 1.0];
        let first = points.len() as u32;
        for corner in [[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            points.push((at * 305.0).to_array());
            corners.push(corner);
            own.push([size / 305.0, pseudo_rand(i * 11 + 3)]);
            tints.push(tint);
        }
        faces.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, own)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, tints)
        .with_inserted_indices(Indices::U32(faces))
}

/// How far a moon goes, in world radii, before the sky hears of it: a thirtieth of a pixel. At 240 pictures a second it is told
/// on every second.
const HEARS: f32 = 6e-5;

/// Sun, moons and stars go round without a stop, on every picture; `Now` comes in steps of a fifth of a second, and then they hop.
/// After whoever painted the sky from `Now` in this picture.
fn wheel_sky(
    clock: Res<super::day::Clock>,
    domes: Query<&MeshMaterial3d<SkyMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut stars: Query<&mut Transform, With<Stars>>,
) {
    let t = moons::exactly(clock.day, clock.hour);
    let ((luma, vesper), turned) = (moons::at(t), moons::stars(t));
    for mut at in &mut stars {
        if at.rotation != turned {
            at.rotation = turned;
        }
    }
    for dome in &domes {
        // Asking for it in order to change it already sends it to the card.
        if skies.get(&dome.0).is_some_and(|s| s.sky.luma.truncate().distance(luma.at) > HEARS)
            && let Some(mut sky) = skies.get_mut(&dome.0)
        {
            sky.wheel(&luma, &vesper, turned);
            let (sun, light) = (moons::sun(clock.hour), super::day::light_from(clock.day, clock.hour));
            sky.air.sun = sun.extend(sky.air.sun.w);
            sky.air.moon = light.extend(sky.air.moon.w);
        }
    }
}

/// How bright the stars are; `wheel_sky` turns them.
fn turn_heavens(
    now: Res<Now>,
    area: Res<CurrentArea>,
    rich: Res<super::painted::RichSky>,
    fresh: Query<(), Added<Stars>>,
    mut stars: Query<(&mut Visibility, &MeshMaterial3d<StarMaterial>, &Stars)>,
    mut materials: ResMut<Assets<StarMaterial>>,
) {
    if !now.is_changed() && !rich.is_changed() && fresh.is_empty() {
        return;
    }
    let shown = |yes| if yes { Visibility::Inherited } else { Visibility::Hidden };
    for (mut seen, look, which) in &mut stars {
        seen.set_if_neq(shown(now.stars > 0.01 && (rich.0 || !which.milky)));
        if let Some(mut m) = materials.get_mut(&look.0) {
            let k = now.stars * now.stars * area.tune.stars;
            m.star.color = Vec4::new(6.0 * k, 6.3 * k, 7.2 * k, area.tune.twinkle * if rich.0 { 10.0 } else { 1.0 });
            m.star.clouds.x = now.weather.clouds(area.def.look.clouds);
        }
    }
}

/// The sky stands behind all land there is to see: this much larger over land in tiles.
const WIDER: f32 = 5.0;

fn follow_camera(
    area: Option<Res<CurrentArea>>,
    clock: Res<super::day::Clock>,
    camera: Query<&Transform, (With<PlayerCamera>, Without<SkyFollower>, Without<HidesStars>)>,
    mut sky: Query<&mut Transform, With<SkyFollower>>,
    mut hiders: Query<(&mut Transform, &HidesStars), Without<SkyFollower>>,
) {
    if let Ok(camera) = camera.single() {
        let large = area.is_some_and(|a| a.def.tiles);
        let wider = if large { WIDER } else { 1.0 };
        let (luma, vesper) = moons::at(moons::exactly(clock.day, clock.hour));
        for (mut at, which) in &mut hiders {
            let moon = if which.vesper { &vesper } else { &luma };
            at.translation = camera.translation + moon.way * 240.0 * wider;
            // A hair small, so its corners never show.
            at.scale = Vec3::splat(240.0 * wider * moon.wide().sin() * 0.985);
        }
        for mut transform in &mut sky {
            transform.translation.x = camera.translation.x;
            transform.translation.z = camera.translation.z;
            if large {
                transform.translation.y = camera.translation.y;
            }
            transform.scale = Vec3::splat(wider);
        }
    }
}
