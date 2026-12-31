//! `sound see`: the world as one hears it. It is black, and wherever a sound passes over ground, wall or tree, that shows for a
//! moment and fades. An echo is a wave of its own, weaker, from the wall it came off; what lies behind a wall stays dark until
//! one of them gets there. Rain draws everything.
//!
//! One pass over the finished picture (`by_ear.wesl`): how far away everything is says where it is, and so when the last sounds
//! came by. What sound cannot reach is found with rays, the same that the ear uses (`real_space.rs`): 32 x 32 ways round each.

use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use std::collections::VecDeque;
use bevy::post_process::bloom::bloom;
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::binding_types::{storage_buffer_read_only_sized, texture_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget, prepare_view_targets};
use bevy::render::{GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems};
use nature_sound::rays::World as _;

use super::day::Now;
use super::over_time::OverTime;
use super::rain::Rain;
use super::real_space::{FIRE, Lasting, Sounded, Walls};
use super::water::Sea;
use crate::messages::{SoundView, ToGame, ToUi};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

const WAVES: usize = 32;
const MAPS: usize = 16;
/// What never stops: a fall, and a stream in four places.
const STEADY: usize = 5;
const SIDE: usize = 32;
/// Rays for each picture. A map is whole after ten of them, long before a slowed sound has got far.
const RAYS: usize = 110;
const FAR: f32 = 160.0;
const AIR: f32 = 340.0;
/// A wave of thunder comes from outside the world: it has no map of what it cannot reach, and no wall holds it up.
const THUNDER: u32 = u32::MAX;
/// How far past one it goes on, in metres: over the whole island. And so many of them at once.
const SWEEPS: f32 = 420.0;
const ROLLS: usize = 3;
/// Shown so many times slower than it is, if nobody says otherwise: at its own speed it is everywhere at once.
pub const SLOW: f32 = 10.0;

#[derive(ShaderType, Clone, Copy, Default, Debug)]
struct Wave {
    at: Vec4,
    how: Vec4,
}

/// The same as `Told` in by_ear.wesl.
#[derive(ShaderType, Clone, Default, Debug)]
struct Told {
    world_from_clip: Mat4,
    eye: Vec4,
    sea: Vec4,
    rain: Vec4,
    drawn: Vec4,
    waves: [Wave; WAVES],
    steady: [Wave; STEADY],
}

/// What the card is told, for every picture anew while it is on.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
struct Heard {
    told: Told,
    maps: Vec<f32>,
    cover: Vec<f32>,
}

/// On the camera that sees like this.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
pub(super) struct ByEar;

/// How far it is from one place to the first thing on every side.
struct Map {
    at: Vec3,
    first: Vec<f32>,
    /// How many ways are known; and for the echoes what each met: how much it throws back, and which way it faces.
    known: usize,
    met: Vec<(usize, f32, Vec3)>,
    /// How loud whatever waits for its echoes was, and when it set out.
    waits: Vec<(f32, f32)>,
    used: f32,
}

#[derive(Resource, Default)]
pub struct Sight {
    pub on: bool,
    /// How much of it one sees, for it comes and goes softly.
    shown: f32,
    slow: f32,
    time: f32,
    waves: VecDeque<(Wave, u32)>,
    maps: Vec<Map>,
    fire: f32,
    cost: (f32, u32),
}

/// Seconds it takes to come and to go.
const FADES: f32 = 0.33;

pub struct ByEarPlugin;

impl Plugin for ByEarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sight>()
            .init_resource::<Heard>()
            .add_plugins((ExtractResourcePlugin::<Heard>::default(), ExtractComponentPlugin::<ByEar>::default()))
            .add_systems(OnEnter(AppState::Building), |mut sight: ResMut<Sight>, mut ui: MessageWriter<ToUi>| {
                *sight = default();
                ui.write(ToUi::ByEar(false));
            })
            .add_systems(PreUpdate, move_along)
            .add_systems(Update, (asked.before(super::sound_view::Asked), go_on).chain().after(super::hearing::HearingSystems).run_if(in_state(AppState::Playing)));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Buffers>()
                .init_gpu_resource::<SpecializedRenderPipelines<Pass>>()
                .add_systems(RenderStartup, begin)
                .add_systems(Render, (readable.in_set(RenderSystems::PrepareViews).after(prepare_view_targets).ambiguous_with_all(), pipelines.in_set(RenderSystems::Prepare)))
                .add_systems(Core3d, draw::<false>.before(bloom).in_set(Core3dSystems::PostProcess))
                // Its lines are smoothed over time along with all else, and are as fine as the window then.
                .add_systems(Core3d, draw::<true>.after(Core3dSystems::MainPass).before(Core3dSystems::EarlyPostProcess));
        }
    }
}

/// The middle of the numbers has moved.
fn move_along(mut sight: ResMut<Sight>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        sight.waves.iter_mut().for_each(|w| w.0.at -= off.extend(0.0));
        sight.maps.iter_mut().for_each(|m| m.at -= off);
    }
}

fn asked(mut commands: Commands, time: Res<Time<Real>>, mut asks: MessageReader<ToGame>, switches: Res<Switches>, mut sight: ResMut<Sight>, camera: Query<(Entity, Has<ByEar>), With<PlayerCamera>>, mut ui: MessageWriter<ToUi>) {
    for ask in asks.read() {
        match ask {
            ToGame::Sound(SoundView::Sight { slow }) if switches.on("sound_see") => {
                *sight = Sight { on: true, shown: sight.shown, slow: slow.clamp(1.0, 100.0), ..default() };
                ui.write(ToUi::ByEar(true));
            }
            ToGame::Sound(SoundView::Turn) if switches.on("sound_see") => {
                if sight.on {
                    sight.on = false;
                } else {
                    *sight = Sight { on: true, shown: sight.shown, slow: SLOW, ..default() };
                }
                ui.write(ToUi::ByEar(sight.on));
            }
            ToGame::Sound(SoundView::Off | SoundView::See { .. } | SoundView::Room { .. }) if sight.on => {
                sight.on = false;
                ui.write(ToUi::ByEar(false));
            }
            _ => {}
        }
    }
    let step = time.delta_secs() / FADES;
    if sight.on && sight.shown < 1.0 || !sight.on && sight.shown > 0.0 {
        sight.shown = (sight.shown + if sight.on { step } else { -step }).clamp(0.0, 1.0);
        if !sight.on && sight.shown == 0.0 {
            *sight = default();
        }
    }
    let seen = sight.on || sight.shown > 0.0;
    for (camera, has) in &camera {
        if seen && !has {
            commands.entity(camera).insert(ByEar);
        } else if !seen && has {
            commands.entity(camera).remove::<ByEar>();
        }
    }
}

/// The way a place in the map stands for: a ball unfolded onto a square, up in the middle.
fn way_of(cell: usize) -> Vec3 {
    let on = (Vec2::new((cell % SIDE) as f32, (cell / SIDE) as f32) + 0.5) / SIDE as f32 * 2.0 - 1.0;
    let y = 1.0 - on.x.abs() - on.y.abs();
    let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
    let flat = if y >= 0.0 { on } else { Vec2::new((1.0 - on.y.abs()) * sign(on.x), (1.0 - on.x.abs()) * sign(on.y)) };
    Vec3::new(flat.x, y, flat.y).normalize()
}

/// The next way to ask, so that the first few already lie all round.
fn next_way(known: usize) -> usize {
    known * 389 % (SIDE * SIDE)
}

fn reach(loud: f32) -> f32 {
    // A clap reaches the tower from the landing stage, a step a dozen metres.
    5.0 + 20.0 * loud + 135.0 * loud.powi(3)
}

impl Sight {
    /// The map of what can be reached from there, a new one if there is none.
    fn map_at(&mut self, at: Vec3, time: f32) -> Option<usize> {
        let map = match self.maps.iter().position(|m| m.at.distance_squared(at) < 0.04) {
            Some(i) => i,
            None => {
                let new = Map { at, first: vec![0.0; SIDE * SIDE], known: 0, met: Vec::new(), waits: Vec::new(), used: time };
                if self.maps.len() < MAPS {
                    self.maps.push(new);
                    self.maps.len() - 1
                } else {
                    let oldest = (0..MAPS).min_by(|a, b| self.maps[*a].used.total_cmp(&self.maps[*b].used))?;
                    self.waves.retain(|w| w.1 != oldest as u32);
                    self.maps[oldest] = new;
                    oldest
                }
            }
        };
        self.maps[map].used = self.maps[map].used.max(time);
        Some(map)
    }

    /// A sound sets out. What it cannot reach is worked out while it is on its way.
    fn sounds(&mut self, at: Vec3, loud: f32, time: f32, echo: f32) {
        if self.waves.len() >= WAVES {
            // The one that has the least left to show goes.
            let least = |w: &(Wave, u32)| if w.1 == THUNDER { f32::MAX } else { w.0.how.x * (-(time - w.0.at.w).max(0.0)).exp() };
            let Some(i) = (0..self.waves.len()).min_by(|a, b| least(&self.waves[*a]).total_cmp(&least(&self.waves[*b]))) else { return };
            self.waves.remove(i);
        }
        let Some(map) = self.map_at(at, time) else { return };
        if echo == 0.0 && loud > 0.55 {
            self.maps[map].waits.push((loud, time));
        }
        self.waves.push_back((Wave { at: at.extend(time), how: Vec4::new(loud, reach(loud), map as f32, echo) }, map as u32));
    }

    /// One great wave over the whole island (note 133). It is shown slower than sound is, as they all are, and set out so long ago that it
    /// passes one's eyes just when the thunder is heard.
    fn thunders(&mut self, at: Vec3, far: f32, time: f32) {
        while self.waves.iter().filter(|w| w.1 == THUNDER).count() >= ROLLS {
            let oldest = self.waves.iter().position(|w| w.1 == THUNDER);
            oldest.map(|i| self.waves.remove(i));
        }
        if self.waves.len() >= WAVES {
            self.waves.pop_front();
        }
        let out = time + far / AIR - far * self.slow / AIR;
        let loud = (1.25 / (1.0 + far / 2500.0)).max(0.35);
        // It hardly grows weaker on its way across.
        self.waves.push_back((Wave { at: at.extend(out), how: Vec4::new(loud, 3.0 * (far + SWEEPS), -1.0, 0.0) }, THUNDER));
    }

    /// Whether there is still something to see of it.
    fn goes_on(&self, (wave, map): &(Wave, u32), time: f32) -> bool {
        let far = if *map == THUNDER { wave.how.y / 3.0 } else { wave.how.y };
        time - wave.at.w < far * self.slow / AIR + if wave.how.x > 0.55 { 6.0 } else { 3.2 }
    }

    /// The walls that answer loudest, no two on the same side: where, after how many metres, how much of it.
    fn echoes(map: &Map) -> Vec<(Vec3, f32, f32)> {
        let mut found: Vec<(Vec3, Vec3, f32, f32)> = map
            .met
            .iter()
            .filter_map(|(cell, kept, faces)| {
                let (way, far) = (way_of(*cell), map.first[*cell]);
                // The ground answers everywhere and shows nothing new.
                let square = -way.dot(*faces);
                (far > 1.5 && far < 45.0 && faces.y < 0.7 && square > 0.6).then(|| (way, map.at + way * (far - 0.15) + *faces * 0.1, far, kept * square / (1.0 + far * 0.09)))
            })
            .collect();
        found.sort_by(|a, b| b.3.total_cmp(&a.3));
        let mut taken: Vec<(Vec3, Vec3, f32, f32)> = Vec::new();
        for f in found {
            if taken.len() < 4 && taken.iter().all(|t| t.0.dot(f.0) < 0.35) {
                taken.push(f);
            }
        }
        taken.into_iter().map(|(_, at, far, much)| (at, far, much)).collect()
    }
}

fn go_on(
    time: Res<Time>,
    now: Res<Now>,
    sea: Sea,
    walls: Walls,
    eye: Single<&Transform, With<PlayerCamera>>,
    lasting: Res<Lasting>,
    (rain, brooks): (Query<&Rain>, Query<(&super::brook::Voice, &Transform), Without<PlayerCamera>>),
    mut sight: ResMut<Sight>,
    mut heard: ResMut<Heard>,
    (mut sounds, mut said): (MessageReader<Sounded>, MessageReader<ToUi>),
) {
    if !sight.on && sight.shown == 0.0 {
        sounds.clear();
        said.clear();
        return;
    }
    let began = std::time::Instant::now();
    let sight = &mut *sight;
    sight.time += time.delta_secs().min(0.1);
    let (t, speed) = (sight.time, AIR / sight.slow);
    for s in sounds.read() {
        // A step is heard at the sole and seen from a little higher, or the ground would hide itself.
        let (up, loud) = match s.what {
            "step" => (0.6, 0.34 + 0.4 * s.loud),
            "clap" => (0.0, 1.0),
            // A drop in a cave: small, and yet the only thing there.
            "drip" => (0.3, 0.26 + 0.14 * s.loud),
            _ => (0.3, 0.12 + 0.6 * s.loud),
        };
        sight.sounds(s.at + Vec3::Y * up, loud, t, 0.0);
    }
    for s in said.read() {
        if let ToUi::Thunder { top, foot, .. } = s {
            // The nearest of it is heard first.
            let (top, way) = (Vec3::from(*top), Vec3::from(*foot) - Vec3::from(*top));
            let near = top + way * (-top.dot(way) / way.length_squared().max(1.0)).clamp(0.0, 1.0);
            sight.thunders(eye.translation + near, near.length(), t);
        }
    }
    // The fire crackles.
    sight.fire -= time.delta_secs();
    if sight.fire <= 0.0
        && let Some(at) = lasting.at(FIRE).filter(|at| at.distance(eye.translation) < 60.0)
    {
        let luck = (t * 91.7).sin() * 0.5 + 0.5;
        sight.fire = 0.22 + 0.5 * luck;
        sight.sounds(at + Vec3::Y * 0.4, 0.28 + 0.14 * (1.0 - luck), t, 0.0);
    }
    // Falling and running water never stops.
    let mut steady = [Wave::default(); STEADY];
    let mut flows = 0;
    for (voice, at) in &brooks {
        let (fall, runs) = voice.shown(eye.translation - at.translation);
        if let Some((foot, high)) = fall.filter(|_| flows < STEADY) {
            // Always the same place: at a new one it would be dark until all ways from there are known.
            let foot = foot + at.translation + Vec3::Y * 1.2;
            if let Some(map) = sight.map_at(foot, t) {
                steady[flows] = Wave { at: foot.extend(1.1 * (high / 8.0).clamp(0.0, 1.0).sqrt()), how: Vec4::new(7.0, high * 0.8, map as f32, 1.0) };
                flows += 1;
            }
        }
        for (run, strong) in runs {
            if flows < STEADY {
                steady[flows] = Wave { at: (run + at.translation + Vec3::Y * 0.2).extend(0.55 * strong), how: Vec4::new(1.8, 0.0, -1.0, 0.0) };
                flows += 1;
            }
        }
    }

    let mut left = RAYS;
    let mut new = Vec::new();
    for map in &mut sight.maps {
        while left > 0 && map.known < SIDE * SIDE {
            let cell = next_way(map.known);
            let way = way_of(cell);
            let hit = walls.ray(map.at.to_array(), way.to_array(), FAR);
            map.first[cell] = hit.as_ref().map_or(FAR * 2.0, |h| h.distance);
            if let Some(h) = hit.filter(|h| h.onward.is_none()) {
                map.met.push((cell, 1.0 - h.material.swallows[1], h.normal.into()));
            }
            map.known += 1;
            left -= 1;
        }
        if map.known == SIDE * SIDE && !map.waits.is_empty() {
            let walls = Sight::echoes(map);
            for (loud, when) in map.waits.drain(..) {
                new.extend(walls.iter().map(|(at, far, much)| (*at, loud * much * 0.75, when + far / speed)).filter(|n| n.1 > 0.06));
            }
        }
    }
    for (at, loud, when) in new {
        sight.sounds(at, loud, when, 1.0);
    }
    let waves = std::mem::take(&mut sight.waves);
    sight.waves = waves.into_iter().filter(|w| sight.goes_on(w, t)).collect();

    let told = &mut heard.told;
    told.eye = eye.translation.extend(t);
    // Whoever is under water has no sea before the eyes.
    let level = sea.level().filter(|l| eye.translation.y > *l).unwrap_or(-1e6);
    told.sea = Vec4::new(level, 0.8, speed, sight.waves.len() as f32);
    told.rain = Vec4::new(now.weather.rain, 0.35 + 0.65 * now.weather.wind, flows as f32, sight.shown * sight.shown * (3.0 - 2.0 * sight.shown));
    told.steady = steady;
    for (to, (wave, _)) in told.waves.iter_mut().zip(&sight.waves) {
        *to = *wave;
    }
    heard.maps.resize(MAPS * SIDE * SIDE, 0.0);
    for (to, map) in heard.maps.chunks_exact_mut(SIDE * SIDE).zip(&sight.maps) {
        to.copy_from_slice(&map.first);
    }
    let cover = rain.iter().next().map_or(&[][..], |r| r.heights());
    heard.cover.clear();
    heard.cover.extend_from_slice(cover);
    heard.cover.resize(2048, 1000.0);

    sight.cost.0 += began.elapsed().as_secs_f32() * 1000.0;
    sight.cost.1 += 1;
    if sight.cost.1 == 120 {
        debug!("by ear: {:.2} ms a picture, {} waves, {} maps", sight.cost.0 / 120.0, sight.waves.len(), sight.maps.len());
        sight.cost = (0.0, 0);
    }
}

// What follows happens on the side that draws.

#[derive(Resource)]
struct Pass {
    layout: BindGroupLayoutDescriptor,
    whole: FullscreenShader,
    shader: Handle<Shader>,
}

#[derive(Resource, Default)]
struct Buffers {
    told: UniformBuffer<Told>,
    maps: StorageBuffer<Vec<f32>>,
    cover: StorageBuffer<Vec<f32>>,
}

#[derive(Component)]
struct PassId(CachedRenderPipelineId);

fn begin(mut commands: Commands, whole: Res<FullscreenShader>, assets: Res<AssetServer>) {
    let entries = BindGroupLayoutEntries::sequential(
        ShaderStages::FRAGMENT,
        (
            texture_2d(TextureSampleType::Float { filterable: false }),
            uniform_buffer::<Told>(false),
            storage_buffer_read_only_sized(false, None),
            storage_buffer_read_only_sized(false, None),
            texture_2d(TextureSampleType::Float { filterable: false }),
        ),
    );
    commands.insert_resource(Pass { layout: BindGroupLayoutDescriptor::new("by_ear", &entries), whole: whole.clone(), shader: assets.load("shaders/by_ear.wesl") });
}

impl SpecializedRenderPipeline for Pass {
    type Key = TextureFormat;

    fn specialize(&self, format: TextureFormat) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("by_ear".into()),
            layout: vec![self.layout.clone()],
            vertex: self.whole.to_vertex_state(),
            fragment: Some(FragmentState { shader: self.shader.clone(), targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })], ..default() }),
            ..default()
        }
    }
}

/// The picture of depths has to be one that can be read.
fn readable(mut cameras: Query<&mut Camera3d, With<ByEar>>) {
    for mut camera in &mut cameras {
        camera.depth_texture_usages.0 |= TextureUsages::TEXTURE_BINDING.bits();
    }
}

fn pipelines(mut commands: Commands, cache: Res<PipelineCache>, mut made: ResMut<SpecializedRenderPipelines<Pass>>, pass: Res<Pass>, views: Query<(Entity, &ExtractedView), With<ByEar>>) {
    for (view, how) in &views {
        commands.entity(view).insert(PassId(made.specialize(&cache, &pass, how.target_format)));
    }
}

fn draw<const SMOOTHED: bool>(
    view: ViewQuery<(&ExtractedView, &ViewTarget, &PassId, &ViewDepthStencilTexture, Option<&MainPassResolutionOverride>, Option<&OverTime>), With<ByEar>>,
    (pass, cache, heard): (Res<Pass>, Res<PipelineCache>, Res<Heard>),
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    mut buffers: ResMut<Buffers>,
    mut ctx: RenderContext,
) {
    let (how, target, id, depth, smaller, over_time) = view.into_inner();
    if over_time.is_some_and(|o| o.smooths) != SMOOTHED {
        return;
    }
    let whole = how.viewport.zw().as_vec2().max(Vec2::ONE);
    let drawn = smaller.map_or(Vec2::ONE, |s| s.0.as_vec2() / whole);
    let (Some(pipeline), Some(depth)) = (cache.get_render_pipeline(id.0), depth.attachment.depth_stencil_views().depth_only_view()) else { return };
    let step = if SMOOTHED { Vec2::ONE } else { drawn };
    if heard.maps.is_empty() {
        return;
    }
    let buffers = &mut *buffers;
    let world_from_clip = how.world_from_view.to_matrix() * how.clip_from_view.inverse();
    buffers.told.set(Told { world_from_clip, eye: how.world_from_view.translation().extend(heard.told.eye.w), drawn: drawn.extend(step.x).extend(step.y), ..heard.told.clone() });
    buffers.told.write_buffer(&device, &queue);
    for (to, from) in [(&mut buffers.maps, &heard.maps), (&mut buffers.cover, &heard.cover)] {
        to.set(from.clone());
        to.write_buffer(&device, &queue);
    }
    let (Some(told), Some(maps), Some(cover)) = (buffers.told.binding(), buffers.maps.binding(), buffers.cover.binding()) else { return };
    let small = whole * drawn;
    let to = target.post_process_write();
    let group = device.create_bind_group("by_ear", &cache.get_bind_group_layout(&pass.layout), &BindGroupEntries::sequential((depth, told, maps, cover, to.source)));
    let mut drawn = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("by_ear"),
        color_attachments: &[Some(RenderPassColorAttachment { view: to.destination, depth_slice: None, resolve_target: None, ops: Operations::default() })],
        ..default()
    });
    if SMOOTHED {
        drawn.set_viewport(0.0, 0.0, small.x, small.y, 0.0, 1.0);
    }
    drawn.set_render_pipeline(pipeline);
    drawn.set_bind_group(0, &group, &[]);
    drawn.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `on_map` in by_ear.wesl.
    fn on_map(way: Vec3) -> Vec2 {
        let n = way / (way.x.abs() + way.y.abs() + way.z.abs());
        let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
        let flat = if n.y >= 0.0 { Vec2::new(n.x, n.z) } else { Vec2::new((1.0 - n.z.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.z)) };
        flat * 0.5 + 0.5
    }

    #[test]
    fn every_way_has_its_place_and_all_are_asked() {
        let mut asked = vec![false; SIDE * SIDE];
        for i in 0..SIDE * SIDE {
            asked[next_way(i)] = true;
            let at = on_map(way_of(i)) * SIDE as f32 - 0.5;
            assert!((at - Vec2::new((i % SIDE) as f32, (i / SIDE) as f32)).length() < 0.01, "{i}: {at}");
        }
        assert!(asked.iter().all(|a| *a));
    }

    #[test]
    fn it_comes_and_goes_softly_and_keeps_in_step_with_the_console() {
        let mut app = App::new();
        app.add_message::<ToGame>().add_message::<ToUi>().init_resource::<Time<Real>>().insert_resource(Switches::with(&["sound_see"])).init_resource::<Sight>().add_systems(Update, asked);
        let camera = app.world_mut().spawn(PlayerCamera::default()).id();
        let mut say = |app: &mut App, how: Option<SoundView>, pictures: u32| {
            how.map(|h| app.world_mut().write_message(ToGame::Sound(h)));
            for _ in 0..pictures {
                app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(10));
                app.update();
            }
            let sight = app.world().resource::<Sight>();
            (sight.on, sight.shown, app.world().entity(camera).contains::<ByEar>())
        };
        let half = say(&mut app, Some(SoundView::Turn), 16);
        assert!(half.0 && half.2 && half.1 > 0.3 && half.1 < 0.7, "{half:?}");
        assert_eq!(say(&mut app, None, 30), (true, 1.0, true));
        // Off by the console, half way, and on again by the key: from where it was.
        let going = say(&mut app, Some(SoundView::Off), 16);
        assert!(!going.0 && going.2 && going.1 > 0.3 && going.1 < 0.7, "{going:?}");
        assert!(say(&mut app, Some(SoundView::Turn), 1).1 > 0.3);
        // On by the console, off by the key.
        say(&mut app, Some(SoundView::Sight { slow: 1.0 }), 40);
        assert_eq!(say(&mut app, Some(SoundView::Turn), 40), (false, 0.0, false));
    }

    #[test]
    fn walls_answer_and_the_ground_does_not() {
        let mut map = Map { at: Vec3::Y, first: vec![5.0; SIDE * SIDE], known: SIDE * SIDE, met: Vec::new(), waits: Vec::new(), used: 0.0 };
        map.met = (0..SIDE * SIDE).filter(|c| way_of(*c).y < -0.8).map(|c| (c, 0.9, Vec3::Y)).collect();
        assert!(Sight::echoes(&map).is_empty());
        map.met.extend((0..SIDE * SIDE).filter(|c| way_of(*c).x.abs() > 0.9).map(|c| (c, 0.9, Vec3::X * -way_of(c).x.signum())));
        assert_eq!(Sight::echoes(&map).len(), 2);
    }

    #[test]
    fn thunder_passes_when_it_is_heard_and_nothing_drives_it_out() {
        let mut sight = Sight { on: true, slow: 10.0, ..default() };
        sight.thunders(Vec3::new(0.0, 0.0, -1000.0), 1000.0, 50.0);
        let wave = sight.waves[0];
        assert_eq!(wave.0.how.z, -1.0, "no map");
        // Where it is when the thunder is heard, and that it is still there when it has crossed the island.
        let (heard, speed) = (50.0 + 1000.0 / AIR, AIR / sight.slow);
        assert!(((heard - wave.0.at.w) * speed - 1000.0).abs() < 1.0);
        assert!(sight.goes_on(&wave, heard + SWEEPS / speed) && !sight.goes_on(&wave, heard + SWEEPS / speed + 7.0));
        for i in 0..100 {
            sight.sounds(Vec3::X * i as f32, 0.5, 51.0, 0.0);
        }
        assert!(sight.waves.iter().any(|w| w.1 == THUNDER) && sight.waves.len() <= WAVES);
        for _ in 0..9 {
            sight.thunders(Vec3::ZERO, 300.0, 52.0);
        }
        assert_eq!(sight.waves.iter().filter(|w| w.1 == THUNDER).count(), ROLLS);
    }

    #[test]
    fn never_more_waves_than_the_card_knows_of() {
        let mut sight = Sight { on: true, slow: 10.0, ..default() };
        for i in 0..100 {
            sight.sounds(Vec3::X * i as f32, 0.5, i as f32 * 0.01, 0.0);
        }
        assert!(sight.waves.len() <= WAVES && sight.maps.len() <= MAPS);
        assert!(sight.waves.iter().all(|w| sight.maps[w.1 as usize].at.distance(w.0.at.truncate()) < 0.2));
    }
}
