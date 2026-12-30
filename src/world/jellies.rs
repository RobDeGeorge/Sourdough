//! Moon jellyfish, after `reference/jellyfish`: they hang in still water, draw together, rise a hand's breadth
//! and sink again. Nobody steers them: where one is follows from the clock alone; only a swimmer who comes
//! close pushes them aside. The model is `assets/things/jellyfish`; `jelly.wesl` makes it pulse.

use std::f32::consts::TAU;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use super::origin::{Origin, Shifted};
use super::pseudo_rand;
use super::surf::Surf;
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Where they gather: x and z of the middle, how far round it, how many.
fn swarms(area: &str) -> &'static [(Vec2, f32, usize)] {
    // The cove is a part of the island; the lagoon is not a part of the cove.
    const ALL: [(Vec2, f32, usize); 2] = [(Vec2::new(-8.0, -25.0), 4.0, 5), (Vec2::new(164.0, 164.0), 4.5, 9)];
    match area {
        "twinmoon_cove" => &ALL[..1],
        "island_cove" => &ALL,
        _ => &[],
    }
}

const SEEN: f32 = 28.0;
const CLOSE: f32 = 5.0;
/// Room they need over the bed and under the surface, at full size.
const OVER: f32 = 0.34;
const UNDER: f32 = 0.16;

#[derive(Component, Debug, Clone)]
struct Jelly {
    /// Middle of its swarm in the world, and how far round that it drifts.
    home: Vec2,
    wide: f32,
    seed: u32,
    size: f32,
    /// Where a swimmer has pushed it.
    pushed: Vec3,
}

impl Jelly {
    fn new(home: Vec2, wide: f32, seed: u32) -> Self {
        Self { home, wide, seed, size: 0.5 + 0.7 * pseudo_rand(seed + 1), pushed: Vec3::ZERO }
    }

    fn own(&self, n: u32) -> f32 {
        pseudo_rand(self.seed + 10 + n)
    }

    /// Beats so far.
    fn beats(&self, t: f32) -> f32 {
        t * (0.52 - 0.16 * self.size) + self.own(0) * 2.0
    }

    /// Where it drifts, x and z in the world: a long loop that takes minutes.
    fn over(&self, t: f32) -> Vec2 {
        let (a, b) = (self.own(1) * TAU, self.own(2) * TAU);
        let far = 0.25 + 0.75 * self.own(3).sqrt();
        let slow = TAU / (150.0 + 90.0 * self.own(4));
        let at = Vec2::new((t * slow + a).cos() + 0.3 * (t * slow * 2.7 + b).sin(), (t * slow * 0.8 + b).sin() + 0.3 * (t * slow * 3.1 + a).cos());
        self.home + at * far * self.wide / 1.3
    }

    /// How high, between the bed and the surface; `None` where there is not room.
    fn high(&self, t: f32, bed: f32, top: f32) -> Option<f32> {
        let (low, high) = (bed + OVER * self.size, top - UNDER * self.size - 0.05);
        // Up with a beat, and slowly down again.
        let n = self.beats(t).fract();
        let bob = (smooth(n / 0.3) - n) * 0.05 * self.size;
        let slow = 0.5 + 0.42 * (t * TAU / (50.0 + 40.0 * self.own(5)) + self.own(6) * TAU).sin();
        (high > low + 0.1).then(|| (low + (high - low) * slow + bob).clamp(low, high))
    }

    /// For the shader: the beat, two of them round, and the way it is carried.
    fn tag(&self, t: f32) -> u32 {
        let bits = |v: f32, many: u32| (v.clamp(0.0, 1.0) * ((1u32 << many) - 1) as f32).round() as u32;
        let goes = (self.over(t + 0.5) - self.over(t - 0.5)) * 6.0;
        bits((self.beats(t) * 0.5).fract(), 12) | bits(goes.x * 0.5 + 0.5, 6) << 12 | bits(goes.y * 0.5 + 0.5, 6) << 18 | bits(self.own(7), 8) << 24
    }

    fn turned(&self, t: f32) -> Quat {
        let goes = (self.over(t + 0.5) - self.over(t - 0.5)) * 2.5;
        // The crown leads a little, and none hangs quite straight.
        let lean = Vec3::new(goes.x + 0.16 * (t * 0.21 + self.own(8) * TAU).sin(), 1.0, goes.y + 0.16 * (t * 0.17 + self.own(9) * TAU).sin());
        Quat::from_rotation_arc(Vec3::Y, lean.normalize()) * Quat::from_rotation_y(self.own(10) * TAU + t * 0.02)
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct JellyMaterial {
    /// The level of the water.
    #[uniform(0)]
    sea: Vec4,
    #[texture(1)]
    #[sampler(2)]
    skin: Handle<Image>,
    #[uniform(100)]
    air: Air,
}

impl Material for JellyMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/jelly.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/jelly.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // One looks through all of its layers; the file has them in order from the inside out.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct JelliesPlugin;

impl Plugin for JelliesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Afloat>()
            .add_plugins(MaterialPlugin::<JellyMaterial>::default())
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Jellies>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, (live, light).chain().run_if(resource_exists::<Jellies>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing))));
    }
}

/// Where each of them is, for whoever wants to look at it; and where a film wants them all:
/// x, z, how far round, and the second of their long loops that it is there.
#[derive(Resource, Default)]
pub struct Afloat(pub Vec<Vec3>, pub Option<[f32; 4]>);

#[derive(Resource)]
struct Jellies {
    /// Close by, then far off.
    shapes: [Handle<Mesh>; 2],
    paint: Handle<JellyMaterial>,
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>, mut paints: ResMut<Assets<JellyMaterial>>, mut afloat: ResMut<Afloat>) {
    afloat.0.clear();
    let swarms = swarms(&area.id);
    if area.def.water_level_y.is_none() || swarms.is_empty() || !switches.on("jellyfish") {
        return;
    }
    let file = "things/jellyfish/jellyfish.glb";
    let shape = |mesh| assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(file));
    let paint = paints.add(JellyMaterial { sea: Vec4::ZERO, skin: assets.load(GltfAssetLabel::Texture(0).from_asset(file)), air: Air::of(&area) });
    let shapes = [shape(1), shape(0)];
    for (n, &(home, wide, many)) in swarms.iter().enumerate() {
        for i in 0..many {
            let jelly = Jelly::new(home, wide, 4000 + n as u32 * 700 + i as u32 * 31);
            // Bent out of its box by the shader.
            commands.spawn((InArea, jelly, NotShadowCaster, NoFrustumCulling, Mesh3d(shapes[1].clone()), MeshMaterial3d(paint.clone()), MeshTag::new(0), Transform::default(), Visibility::Hidden));
        }
    }
    commands.insert_resource(Jellies { shapes, paint });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn live(
    jellies: Res<Jellies>,
    sea: Sea,
    surf: Res<Surf>,
    (land, plans, raws): (Option<Res<Land>>, Option<Res<Assets<Plan>>>, Option<Res<Assets<Raw>>>),
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    time: Res<Time>,
    eye: Single<&Transform, With<PlayerCamera>>,
    mut shifts: MessageReader<Shifted>,
    mut afloat: ResMut<Afloat>,
    mut all: Query<(&mut Jelly, &mut Transform, &mut MeshTag, &mut Mesh3d, &mut Visibility), Without<PlayerCamera>>,
) {
    // Where they are is reckoned in the world, so a shift of what is drawn needs nothing here.
    shifts.clear();
    let (Some(level), Some(middle)) = (sea.level(), area.def.water_level_y) else { return };
    let land = land.as_deref().and_then(|l| Some((l, plans.as_deref()?.get(&l.plan)?, raws.as_deref()?)));
    let bed = |p: Vec2| surf.spot(p).map(|s| middle - s.deep).or_else(|| land.and_then(|(land, plan, raws)| Some(land.spot(plan, raws, p)?.high)));
    let (t, dt, off) = (afloat.1.map_or(time.elapsed_secs(), |a| a[3]), time.delta_secs().min(0.05), origin.patterns());
    afloat.0.clear();
    for (mut jelly, mut at, mut tag, mut shape, mut shown) in &mut all {
        let mut over = jelly.over(t) + jelly.pushed.xz();
        if let Some([x, z, wide, _]) = afloat.1 {
            over = Vec2::new(x, z) + (over - jelly.home) * wide / jelly.wide;
        }
        let drawn = over - off;
        let far = drawn.distance(eye.translation.xz());
        let high = (far < SEEN).then(|| bed(over)).flatten().and_then(|bed| jelly.high(t, bed, level));
        let Some(high) = high else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        let place = Vec3::new(drawn.x, high, drawn.y);
        afloat.0.push(place);
        // Water that somebody pushes before them takes it along; it drifts back in its own time.
        let away = place - eye.translation;
        let push = (1.0 - away.length() / 1.1).max(0.0);
        let to = away.with_y(0.0).normalize_or_zero() * push * 0.9;
        let back = jelly.pushed * 0.04;
        jelly.pushed = (jelly.pushed + (to - back) * dt).clamp_length_max(2.0);
        *at = Transform::from_translation(place).with_rotation(jelly.turned(t)).with_scale(Vec3::splat(jelly.size));
        tag.value = jelly.tag(t);
        shown.set_if_neq(Visibility::Inherited);
        // A little slack, or one at the edge would flicker between the two.
        let close = shape.0 == jellies.shapes[0];
        let wanted = place.distance(eye.translation) < if close { CLOSE + 0.4 } else { CLOSE };
        if wanted != close {
            shape.0 = jellies.shapes[usize::from(!wanted)].clone();
        }
    }
}

fn light(jellies: Res<Jellies>, area: Res<CurrentArea>, now: Option<Res<Now>>, sea: Sea, origin: Res<Origin>, mut paints: ResMut<Assets<JellyMaterial>>, mut last: Local<f32>, fresh: Query<(), Added<Jelly>>) {
    let (Some(now), Some(level)) = (now, sea.level()) else { return };
    if !now.is_changed() && !origin.is_changed() && fresh.is_empty() && (level - *last).abs() < 0.003 {
        return;
    }
    let Some(mut paint) = paints.get_mut(&jellies.paint) else { return };
    *last = level;
    paint.air = Air::at(&area, &now);
    let off = origin.patterns();
    (paint.air.origin.x, paint.air.origin.z) = (off.x, off.y);
    paint.sea.x = level;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_stay_in_the_water_near_home_and_never_jump() {
        for seed in 0..12 {
            let jelly = Jelly::new(Vec2::new(164.0, 164.0), 4.5, 4000 + seed * 31);
            let mut before: Option<Vec3> = None;
            for i in 0..12_000 {
                let t = i as f32 / 20.0;
                let over = jelly.over(t);
                let at = Vec3::new(over.x, jelly.high(t, -1.2, 0.0).unwrap(), over.y);
                assert!(over.distance(jelly.home) < 6.5 && at.y < -0.1 && at.y > -1.05, "{at}");
                if let Some(b) = before {
                    assert!(at.distance(b) * 20.0 < 0.45, "it darts from {b} to {at}");
                }
                before = Some(at);
            }
        }
    }

    #[test]
    fn at_low_water_there_is_no_room_for_a_large_one() {
        let mut jelly = Jelly::new(Vec2::ZERO, 4.0, 1);
        jelly.size = 1.2;
        assert!(jelly.high(3.0, -0.5, 0.0).is_none() && jelly.high(3.0, -1.2, 0.0).is_some());
    }
}
