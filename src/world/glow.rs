//! Lamps and lit windows light up the mist. For all that is solid this is laid over the picture in one go, between the
//! solid things and those one sees through: once for every point there is, by how far off it is. `assets/shaders/glow.wesl`
//! does it, with the sums of air.wesl. What one sees through, and the sky, work it out for themselves.

use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_resource::binding_types::{texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::camera::ExtractedCamera;
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::ShaderDefVal;

use super::air::Air;
use super::cellar::Bounce;
use super::day::{Now, air_now};
use super::origin::Origin;
use super::painted::{RichSky, Tussocks, Unspared};
use super::soft::Further;
use crate::area::CurrentArea;

/// The air as it is now, for the whole picture.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Glow(pub Air);

pub struct GlowPlugin;

impl Plugin for GlowPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractResourcePlugin::<Glow>::default())
            .add_systems(Update, tell.run_if(resource_exists::<CurrentArea>).run_if(resource_exists::<Now>))
            .add_systems(PostUpdate, let_it_be_read);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .add_systems(RenderStartup, set_up)
                .add_systems(Render, make_ready.in_set(RenderSystems::Prepare).run_if(resource_exists::<Glow>))
                .add_systems(Core3d, lay_over.after(main_opaque_pass_3d).before(bevy::pbr::main_transmissive_pass_3d).before(main_transparent_pass_3d).in_set(Core3dSystems::MainPass));
        }
    }
}

fn tell(mut commands: Commands, area: Res<CurrentArea>, now: Res<Now>, (origin, further, unspared, (tussocks, rich), cellar): (Res<Origin>, Res<Further>, Res<Unspared>, (Res<Tussocks>, Res<RichSky>), Res<Bounce>), glow: Option<ResMut<Glow>>, mut whose: Local<String>) {
    if !now.is_changed() && !area.is_changed() && !origin.is_changed() && !cellar.is_changed() && glow.is_some() {
        return;
    }
    let air = air_now(&area, &now, &origin, &further, &unspared, (&tussocks, &rich), &cellar);
    match glow {
        // Lamps that somebody carries or has put down stay as they were told, as long as the place is the same one:
        // `tell_the_air` in hand_lamp.rs speaks up only when one moves.
        Some(mut glow) if *whose == area.id => glow.0.turn_to(&air),
        Some(mut glow) => glow.0 = air,
        None => commands.insert_resource(Glow(air)),
    }
    if *whose != area.id {
        whose.clone_from(&area.id);
    }
}

/// How far off everything is may be read, not only written, in each view this is laid over.
fn let_it_be_read(mut cameras: Query<(&mut Camera3d, &Msaa), Added<Camera3d>>) {
    for (mut camera, msaa) in &mut cameras {
        if *msaa == Msaa::Off {
            camera.depth_texture_usages = (TextureUsages::from(camera.depth_texture_usages) | TextureUsages::TEXTURE_BINDING).into();
        }
    }
}

#[derive(Resource)]
struct Pass {
    seen_from: BindGroupLayoutDescriptor,
    seen: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
    whole: FullscreenShader,
    programs: HashMap<TextureFormat, CachedRenderPipelineId>,
    air: Option<UniformBuffer<Air>>,
    lit: bool,
}

fn set_up(mut commands: Commands, assets: Res<AssetServer>, whole: Res<FullscreenShader>) {
    commands.insert_resource(Pass {
        // The numbers that mesh_view_bindings.wesl gives them.
        seen_from: BindGroupLayoutDescriptor::new("glow, seen from", &BindGroupLayoutEntries::with_indices(ShaderStages::FRAGMENT, ((0, uniform_buffer::<ViewUniform>(true)), (11, uniform_buffer::<GlobalsUniform>(false))))),
        seen: BindGroupLayoutDescriptor::new("glow, seen", &BindGroupLayoutEntries::with_indices(ShaderStages::FRAGMENT, ((0, texture_depth_2d()), (100, uniform_buffer::<Air>(false))))),
        shader: assets.load("shaders/glow.wesl"),
        whole: whole.clone(),
        programs: HashMap::default(),
        air: None,
        lit: false,
    });
}

fn make_ready(mut pass: ResMut<Pass>, glow: Res<Glow>, views: Query<(&ExtractedView, &Msaa)>, cache: Res<PipelineCache>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let pass = &mut *pass;
    for (view, msaa) in &views {
        if *msaa != Msaa::Off {
            continue;
        }
        pass.programs.entry(view.target_format).or_insert_with(|| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("glow".into()),
                layout: vec![pass.seen_from.clone(), pass.seen.clone()],
                vertex: pass.whole.to_vertex_state(),
                fragment: Some(FragmentState {
                    shader: pass.shader.clone(),
                    shader_defs: vec![ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 1)],
                    targets: vec![Some(ColorTargetState {
                        format: view.target_format,
                        blend: Some(BlendState {
                            color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                            alpha: BlendComponent::REPLACE,
                        }),
                        // Not the last one: solid things leave word there how far off they are, for `behind` in brook.wesl.
                        write_mask: ColorWrites::COLOR,
                    })],
                    ..default()
                }),
                ..default()
            })
        });
    }
    let air = &glow.0;
    // By day there is nothing to lay over.
    pass.lit = air.lamps.iter().any(|l| l.w > 0.0) || air.window_faces.iter().any(|f| f.w > 0.0);
    if glow.is_changed() || pass.air.is_none() {
        let told = pass.air.get_or_insert_with(|| UniformBuffer::from(*air));
        told.set(*air);
        told.write_buffer(&device, &queue);
    }
}

fn lay_over(view: ViewQuery<(&ExtractedView, &ViewTarget, &ViewDepthStencilTexture, &ViewUniformOffset, &Msaa, &ExtractedCamera)>, pass: Res<Pass>, cache: Res<PipelineCache>, views: Res<ViewUniforms>, globals: Res<GlobalsBuffer>, mut ctx: RenderContext) {
    let (seen, target, depth, offset, msaa, camera) = view.into_inner();
    if !pass.lit || *msaa != Msaa::Off || !depth.texture().usage().contains(TextureUsages::TEXTURE_BINDING) {
        return;
    }
    let Some(program) = pass.programs.get(&seen.target_format).and_then(|p| cache.get_render_pipeline(*p)) else { return };
    let (Some(from), Some(clock), Some(air)) = (views.uniforms.binding(), globals.buffer.binding(), pass.air.as_ref().and_then(|a| a.binding())) else { return };
    let Some(far) = depth.attachment.depth_stencil_views().depth_only_view() else { return };
    let device = ctx.render_device();
    let seen_from = device.create_bind_group("glow, seen from", &cache.get_bind_group_layout(&pass.seen_from), &BindGroupEntries::with_indices(((0, from), (11, clock))));
    let things = device.create_bind_group("glow, seen", &cache.get_bind_group_layout(&pass.seen), &BindGroupEntries::with_indices(((0, far), (100, air))));
    let mut over = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("glow"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    // An eye behind a portal draws only a piece of its picture.
    if let Some(piece) = &camera.viewport {
        over.set_camera_viewport(piece);
    }
    over.set_render_pipeline(program);
    over.set_bind_group(0, &seen_from, &[offset.offset]);
    over.set_bind_group(1, &things, &[]);
    over.draw(0..3, 0..1);
}
