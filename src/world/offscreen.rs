//! Measuring outside the browser, on a machine without a screen of its own:
//! `MINDTIDE_OFFSCREEN=1`. A virtual screen takes every frame by way of the
//! processor, and that would be what is measured. Here frames go into a picture
//! that stays on the graphics card, and there is no window at all.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{PollType, TextureFormat};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Render, RenderApp, RenderSystems};

/// As large as the page in the browser's own test.
const SIZE: (u32, u32) = (1280, 720);
/// Frames the card may be behind, as with a window. Without this the processor
/// would run ahead, and only its share would be measured.
const AHEAD: u32 = 2;

pub fn asked() -> bool {
    std::env::var("MINDTIDE_OFFSCREEN").is_ok()
}

pub struct OffscreenPlugin;

impl Plugin for OffscreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(Duration::ZERO)).add_observer(aim);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, wait_for_the_card.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Where the frames go.
#[derive(Resource)]
pub struct Picture(pub Handle<Image>);

fn aim(camera: On<Add<Camera3d>>, mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let picture = images.add(Image::new_target_texture(SIZE.0, SIZE.1, TextureFormat::Bgra8UnormSrgb, None));
    commands.insert_resource(Picture(picture.clone()));
    commands.entity(camera.entity).insert(RenderTarget::Image(picture.into()));
}

fn wait_for_the_card(device: Res<RenderDevice>, queue: Res<RenderQueue>, behind: Local<Arc<AtomicU32>>) {
    behind.fetch_add(1, Relaxed);
    let done = Arc::clone(&behind);
    queue.on_submitted_work_done(move || _ = done.fetch_sub(1, Relaxed));
    loop {
        _ = device.poll(PollType::Poll);
        if behind.load(Relaxed) <= AHEAD {
            break;
        }
        std::thread::sleep(Duration::from_micros(100));
    }
}
