//! Smoothing over time: each picture is laid together from those before it, so that leaves and grass are calm. The line
//! "Smoothing" on the page "graphics" (`graphics.rs`); AMD's FSR 3.1 does it, by the package bevy_framegen.
//!
//! For that it must know of every dot where it was in the picture before, or things drag a trail. What is drawn beforehand
//! says so itself (`painted_depth.wesl`). For all other solid things `fill_in` takes it that only the eye has moved
//! (`left_out.wesl`). What one sees through has no word in this: water, fire and
//! portals are smoothed all the same; rain, sparks, spray and smoke are drawn after it (`afterwards.rs`).
//!
//! `MINDTIDE_UPSCALE=67` draws two thirds as many dots each way and has the rest worked out: for measuring only. So are
//! `motion` (only what is drawn beforehand says where it was, and the picture is smoothed as ever) and `filled` (that and `fill_in`).
//! `MINDTIDE_UPSCALE=own` takes the engine's own smoothing instead of AMD's, always at full size.

use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::prepass::{MotionVectorPrepass, PreviousViewData, PreviousViewUniformOffset, PreviousViewUniforms, ViewPrepassTextures};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::core_pipeline::FullscreenShader;
use bevy::prelude::*;
use bevy::render::camera::{ExtractedCamera, MipBias, TemporalJitter};
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::binding_types::{texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::view::{ViewDepthStencilTexture, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
pub use bevy_framegen::FrameGenPlugin as Maker;
use bevy_framegen::{FrameGenSupport, Technique, Upscaling, UpscalingQuality};

use super::origin::Shifted;
use crate::graphics::{Graphics, Smoothing};
use crate::player::PlayerCamera;

/// NVIDIA's part of the package brings one more name, and two of the same name cannot be told apart: then this does not build.
/// "render_creation is ambiguous" means that somebody has switched on "dlss". Its licence is the owner's to accept; take it out.
mod without_nvidia {
    mod ours {
        #[allow(non_upper_case_globals)]
        pub const render_creation: () = ();
    }
    #[allow(unused_imports)]
    use bevy_framegen::*;
    use ours::*;
    const _: () = render_creation;
}

/// On the camera that smooths over time.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct OverTime {
    fills: bool,
    /// Not when only the work before it is measured.
    pub smooths: bool,
}

pub struct OverTimePlugin;

impl Plugin for OverTimePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<OverTime>::default()).add_systems(PostUpdate, choose).add_systems(Last, forget);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .add_systems(RenderStartup, set_up)
                .add_systems(Render, (note_depth.in_set(RenderSystems::CreateViews), tell_depth.after(RenderSystems::PrepareViews).before(RenderSystems::PrepareResources)))
                .add_systems(Core3d, fill_in.after(main_opaque_pass_3d).before(bevy::pbr::main_transmissive_pass_3d).before(main_transparent_pass_3d).in_set(Core3dSystems::MainPass));
        }
    }
}

/// How much the engine's own is sharpened after it, 0 to 1; `crisp` in finer.rs does it. With 0.6 hills and trees far off are as
/// clear as with the simple one, and a third of the glitter is gone (30 December). `MINDTIDE_CRISP` sets another, for measuring.
pub(crate) fn sharpened() -> Option<f32> {
    static HOW: std::sync::LazyLock<Option<f32>> = std::sync::LazyLock::new(|| {
        let by = std::env::var("MINDTIDE_CRISP").ok().and_then(|by| by.parse().ok()).unwrap_or(if own() { 0.6 } else { 0.0 });
        Some(by).filter(|by| *by > 0.0)
    });
    *HOW
}

/// The engine's own does it; AMD's only where `MINDTIDE_UPSCALE` asks for it, for measuring.
fn own() -> bool {
    !matches!(std::env::var("MINDTIDE_UPSCALE").as_deref(), Ok("67" | "native"))
}

fn quality() -> UpscalingQuality {
    match std::env::var("MINDTIDE_UPSCALE").as_deref() {
        Ok("67") => UpscalingQuality::Quality,
        _ => UpscalingQuality::NativeAa,
    }
}

/// Only the work before it, to see what that costs: whether `fill_in` belongs to it.
fn only_part() -> Option<bool> {
    match std::env::var("MINDTIDE_UPSCALE").as_deref() {
        Ok("motion") => Some(false),
        Ok("filled") => Some(true),
        _ => None,
    }
}

fn choose(
    mut commands: Commands,
    graphics: Res<Graphics>,
    support: Option<Res<FrameGenSupport>>,
    mut cameras: Query<(Entity, &Projection, Has<OverTime>, Option<&mut Fxaa>), With<PlayerCamera>>,
    mut began: Local<Option<bool>>,
) {
    if cameras.is_empty() {
        return;
    }
    // Every surface has programs of its own for it on the graphics card. Changed while one plays, ground, sky and trees were
    // gone for two seconds; at the start they are made behind the loader. So it comes and goes with the next start.
    let began = *began.get_or_insert(graphics.smoothing() == Smoothing::OverTime);
    for (camera, projection, has, simple) in &mut cameras {
        // `depth_first` in camera.rs: in a square picture nothing is drawn beforehand.
        let square = matches!(projection, Projection::Perspective(p) if (p.aspect_ratio - 1.0).abs() < 1e-3);
        let asked = match graphics.smoothing() {
            _ if began => Smoothing::OverTime,
            Smoothing::OverTime => Smoothing::Simple,
            other => other,
        };
        let can = (own() || support.as_ref().is_some_and(|s| s.fsr)) && !square;
        let over_time = asked == Smoothing::OverTime && can;
        if let Some(mut simple) = simple {
            let on = asked != Smoothing::Off && (!over_time || only_part().is_some());
            if simple.enabled != on {
                simple.enabled = on;
            }
        }
        if let (true, false, Some(fills)) = (over_time, has, only_part()) {
            info!("smoothing over time: only what it needs, filled in: {fills}");
            commands.entity(camera).insert((OverTime { fills, smooths: false }, MotionVectorPrepass));
        } else if over_time && !has && own() {
            info!("smoothing over time: the engine's own");
            commands.entity(camera).insert((OverTime { fills: true, smooths: true }, TemporalAntiAliasing::default()));
        } else if over_time && !has {
            info!("smoothing over time: {:?}", quality());
            commands.entity(camera).insert((OverTime { fills: true, smooths: true }, Upscaling { technique: Technique::Fsr, quality: quality(), sharpness: 0.0, reset: true }));
        } else if !over_time && has {
            // Not all that came with it: the camera has its light and its depths for itself, and says in `MipBias` how deep it is
            // under water (`so_deep` in water.rs).
            commands.entity(camera).remove::<(OverTime, Upscaling, TemporalAntiAliasing, TemporalJitter, MotionVectorPrepass)>();
        } else if asked == Smoothing::OverTime && !can && !square {
            warn_once!("smoothing over time cannot be had on this graphics card: simple instead");
        }
    }
}

/// The pictures before are worth nothing once the eye is somewhere else at a stroke.
fn forget(mut cameras: Query<(&Transform, &Camera, Option<&mut Upscaling>, Option<&mut TemporalAntiAliasing>), With<PlayerCamera>>, mut shifts: MessageReader<Shifted>, mut last: Local<Option<(Vec3, Quat)>>, mut saw: Local<bool>) {
    let moved = shifts.read().count() > 0;
    for (at, camera, amd, own) in &mut cameras {
        // Its eye was shut: grass and clouds have moved on.
        let woke = camera.is_active && !std::mem::replace(&mut *saw, camera.is_active);
        let here = (at.translation, at.rotation);
        let cut = last.replace(here).is_some_and(|(p, r)| p.distance(here.0) > 8.0 || r.angle_between(here.1) > 1.0);
        if cut || moved || woke {
            if let Some(mut amd) = amd {
                amd.reset = true;
            }
            if let Some(mut own) = own {
                own.reset = true;
            }
        }
    }
}

// What follows happens on the side that draws.

/// How deep the eye is under water stands in a number that sharpens textures (`so_deep` in water.rs). The package puts one of its
/// own there, for every picture, and whoever dived was not under water any more. Ours is kept, and put back.
#[derive(Component)]
struct Deep(MipBias);

fn note_depth(mut commands: Commands, views: Query<(Entity, &MipBias), With<OverTime>>) {
    for (view, bias) in &views {
        commands.entity(view).insert(Deep(bias.clone()));
    }
}

fn tell_depth(mut views: Query<(&Deep, &mut MipBias), With<OverTime>>) {
    for (deep, mut bias) in &mut views {
        bias.0 = deep.0.0;
    }
}

#[derive(Resource)]
struct Pass {
    layout: BindGroupLayoutDescriptor,
    program: CachedRenderPipelineId,
}

fn set_up(mut commands: Commands, assets: Res<AssetServer>, whole: Res<FullscreenShader>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "left_out",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (uniform_buffer::<ViewUniform>(true), uniform_buffer::<PreviousViewData>(true), texture_depth_2d(), texture_depth_2d())),
    );
    let program = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("left_out".into()),
        layout: vec![layout.clone()],
        vertex: whole.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: assets.load("shaders/left_out.wesl"),
            targets: vec![Some(ColorTargetState { format: bevy::core_pipeline::prepass::MOTION_VECTOR_PREPASS_FORMAT, blend: None, write_mask: ColorWrites::ALL })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(Pass { layout, program });
}

fn fill_in(
    view: ViewQuery<(&ExtractedCamera, &ViewDepthStencilTexture, &ViewPrepassTextures, &ViewUniformOffset, &PreviousViewUniformOffset, &OverTime)>,
    (pass, cache): (Res<Pass>, Res<PipelineCache>),
    (views, before): (Res<ViewUniforms>, Res<PreviousViewUniforms>),
    mut ctx: RenderContext,
) {
    let (camera, depth, early, offset, offset_before, how) = view.into_inner();
    if !how.fills || !depth.texture().usage().contains(TextureUsages::TEXTURE_BINDING) {
        return;
    }
    let Some(program) = cache.get_render_pipeline(pass.program) else { return };
    let (Some(now), Some(then)) = (views.uniforms.binding(), before.uniforms.binding()) else { return };
    let (Some(all), Some(some), Some(motion), Some(kept)) = (depth.attachment.depth_stencil_views().depth_only_view(), early.depth_only_view(), early.motion_vectors_view(), &early.depth) else { return };
    let group = ctx.render_device().create_bind_group("left_out", &cache.get_bind_group_layout(&pass.layout), &BindGroupEntries::sequential((now, then, all, some)));
    {
        let mut drawn = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("left_out"),
            color_attachments: &[Some(RenderPassColorAttachment { view: motion, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Load, store: StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(piece) = &camera.viewport {
            drawn.set_camera_viewport(piece);
        }
        drawn.set_render_pipeline(program);
        drawn.set_bind_group(0, &group, &[offset.offset, offset_before.offset]);
        drawn.draw(0..3, 0..1);
    }
    // And how far off all of it is, for the same reason.
    ctx.command_encoder().copy_texture_to_texture(depth.texture().as_image_copy(), kept.texture.texture.as_image_copy(), early.size);
}
