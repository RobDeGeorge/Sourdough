//! What is thin, bright and see-through (rain; sparks, spray, fireflies and smoke) and so has no way of its own to tell to the
//! smoothing over time (`over_time.rs`): that took it for flicker and wiped it out. While the picture is smoothed like that, it
//! is drawn after it, at the full size of the window. All of it is on the engine's list of see-through things as ever; it is only
//! passed over there and drawn from here. In every other picture, and without smoothing over time, nothing is different.

use bevy::anti_alias::taa::temporal_anti_alias;
use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::core_3d::{CORE_3D_DEPTH_FORMAT, Transparent3d};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::ecs::entity::EntityHashSet;
use bevy::prelude::*;
use bevy::render::camera::{ExtractedCamera, TemporalJitter};
use bevy::render::render_phase::{DrawFunctions, PhaseItem, ViewSortedRenderPhases};
use bevy::render::render_resource::binding_types::{texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use bevy_framegen::FrameGenSystems;

use super::by_ear::ByEar;
use super::over_time::OverTime;

/// On whatever is drawn after the smoothing.
#[derive(Component, Default)]
pub struct Afterwards;

pub struct AfterwardsPlugin;

impl Plugin for AfterwardsPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Who>()
                .add_systems(RenderStartup, set_up)
                .add_systems(ExtractSchedule, who)
                .add_systems(Render, (whole_depths.in_set(RenderSystems::PrepareResources), hold_back.in_set(RenderSystems::PrepareBindGroups)))
                .add_systems(Core3d, draw.after(temporal_anti_alias).after(FrameGenSystems::Upscale).before(Core3dSystems::PostProcess));
        }
    }
}

#[derive(Resource, Default)]
struct Who(EntityHashSet);

fn who(mut who: ResMut<Who>, all: Extract<Query<Entity, With<Afterwards>>>) {
    who.0.clear();
    who.0.extend(&all);
}

/// What was passed over in this view's list.
#[derive(Component, Default)]
struct Held(Vec<Transparent3d>);

/// How far off everything is, as large as the window: only where the world is drawn smaller.
#[derive(Component)]
struct WholeDepth(CachedTexture);

/// Once the list is laid together: what is ours goes out of it, and an empty span is passed over.
fn hold_back(mut commands: Commands, who: Res<Who>, mut lists: ResMut<ViewSortedRenderPhases<Transparent3d>>, mut views: Query<(Entity, &ExtractedView, Option<&mut Held>, Option<&OverTime>, Has<ByEar>)>) {
    for (view, how, held, smoothed, by_ear) in &mut views {
        let mut ours = Vec::new();
        // Whoever sees by ear has none of it before the eyes: that picture is laid over all this.
        if smoothed.is_some_and(|s| s.smooths) && !by_ear && let Some(list) = lists.get_mut(&how.retained_view_entity) {
            let mut i = 0;
            while i < list.items.len() {
                // As the engine goes through it: one that has a span speaks for as many as are in it.
                let one = &list.items[i];
                let many = one.batch_range.len().max(1);
                if !one.batch_range.is_empty() && who.0.contains(&*one.main_entity()) {
                    ours.push(Transparent3d {
                        sorting_info: one.sorting_info,
                        distance: one.distance,
                        pipeline: one.pipeline,
                        entity: one.entity,
                        draw_function: one.draw_function,
                        batch_range: one.batch_range.clone(),
                        extra_index: one.extra_index.clone(),
                        indexed: one.indexed,
                    });
                    for k in i..(i + many).min(list.items.len()) {
                        list.items[k].batch_range = 0..0;
                    }
                }
                i += many;
            }
        }
        match held {
            Some(mut held) => held.0 = ours,
            None if !ours.is_empty() => _ = commands.entity(view).insert(Held(ours)),
            None => {}
        }
    }
}

fn whole_depths(mut commands: Commands, mut kept: ResMut<TextureCache>, device: Res<RenderDevice>, views: Query<(Entity, &ViewTarget, Has<MainPassResolutionOverride>, Has<WholeDepth>), With<OverTime>>) {
    for (view, target, smaller, has) in &views {
        if smaller {
            let texture = kept.get(
                &device,
                TextureDescriptor {
                    label: Some("whole_depth"),
                    size: target.main_texture().size(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: CORE_3D_DEPTH_FORMAT,
                    usage: TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
            );
            commands.entity(view).insert(WholeDepth(texture));
        } else if has {
            commands.entity(view).remove::<WholeDepth>();
        }
    }
}

#[derive(Resource)]
struct Stretch {
    layout: BindGroupLayoutDescriptor,
    program: CachedRenderPipelineId,
}

fn set_up(mut commands: Commands, assets: Res<AssetServer>, whole: Res<FullscreenShader>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new("stretched_depth", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texture_depth_2d(), uniform_buffer::<Vec4>(false))));
    let program = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("stretched_depth".into()),
        layout: vec![layout.clone()],
        vertex: whole.to_vertex_state(),
        fragment: Some(FragmentState { shader: assets.load("shaders/stretched_depth.wesl"), targets: vec![], ..default() }),
        depth_stencil: Some(DepthStencilState {
            format: CORE_3D_DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Always),
            stencil: default(),
            bias: default(),
        }),
        ..default()
    });
    commands.insert_resource(Stretch { layout, program });
}

/// How far the picture has to be moved back, in dots of the window: the engine moves it the other way (`jitter_projection`).
fn back(trembles: Vec2, whole: Vec2, drawn: Vec2) -> Vec2 {
    trembles * whole / drawn
}

fn draw(
    world: &World,
    view: ViewQuery<(&Held, &ExtractedCamera, &ExtractedView, &ViewTarget, &ViewDepthStencilTexture, Option<&WholeDepth>, Option<&MainPassResolutionOverride>, Option<&TemporalJitter>)>,
    (stretch, cache): (Res<Stretch>, Res<PipelineCache>),
    mut ctx: RenderContext,
) {
    let id = view.entity();
    let (held, camera, how, target, depth, larger, smaller, trembles) = view.into_inner();
    if held.0.is_empty() {
        return;
    }
    let whole = how.viewport.zw().as_vec2();
    let drawn = smaller.map_or(whole, |s| s.0.as_vec2());
    let depths = match larger.filter(|_| smaller.is_some()) {
        None => depth.get_attachment(StoreOp::Store),
        Some(larger) => {
            let (Some(program), Some(small)) = (cache.get_render_pipeline(stretch.program), depth.attachment.depth_stencil_views().depth_only_view()) else { return };
            let part = (drawn / whole).extend(0.0).extend(0.0).to_array().map(f32::to_le_bytes).concat();
            let part = ctx.render_device().create_buffer_with_data(&BufferInitDescriptor { label: Some("stretched_depth"), contents: &part, usage: BufferUsages::UNIFORM });
            let group = ctx.render_device().create_bind_group("stretched_depth", &cache.get_bind_group_layout(&stretch.layout), &BindGroupEntries::sequential((small, part.as_entire_binding())));
            let to = |load| RenderPassDepthStencilAttachment { view: &larger.0.default_view, depth_ops: Some(Operations { load, store: StoreOp::Store }), stencil_ops: None };
            {
                let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor { label: Some("stretched_depth"), depth_stencil_attachment: Some(to(LoadOp::Clear(0.0))), ..default() });
                pass.set_viewport(0.0, 0.0, whole.x, whole.y, 0.0, 1.0);
                pass.set_render_pipeline(program);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
            to(LoadOp::Load)
        }
    };
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("afterwards"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depths),
        ..default()
    });
    let corner = camera.viewport.as_ref().map_or(Vec2::ZERO, |v| v.physical_position.as_vec2());
    // What is not smoothed must not tremble.
    let at = corner + trembles.map_or(Vec2::ZERO, |t| back(t.offset, whole, drawn));
    pass.set_viewport(at.x, at.y, whole.x, whole.y, 0.0, 1.0);
    let ways = world.resource::<DrawFunctions<Transparent3d>>();
    let mut ways = ways.write();
    ways.prepare(world);
    for one in &held.0 {
        if let Some(way) = ways.get_mut(one.draw_function)
            && let Err(why) = way.draw(world, &mut pass, id, one)
        {
            error!("drawn afterwards: {why:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    #[test]
    fn what_trembles_is_put_back() {
        let (whole, drawn) = (Vec2::new(1920.0, 1080.0), Vec2::new(1280.0, 720.0));
        let lens = PerspectiveProjection { aspect_ratio: 16.0 / 9.0, ..default() };
        let still = lens.get_clip_from_view();
        let trembles = TemporalJitter { offset: Vec2::new(0.4, -0.3) };
        let mut shaken = still;
        trembles.jitter_projection(&mut shaken, drawn);
        let dot = |clip: Mat4| {
            let p = clip * Vec4::new(0.7, -0.4, -6.0, 1.0);
            (p.xy() / p.w * Vec2::new(0.5, -0.5) + 0.5) * whole
        };
        assert!(dot(still).distance(dot(shaken)) > 0.3);
        assert!(dot(still).distance(dot(shaken) + back(trembles.offset, whole, drawn)) < 0.01);
    }
}
