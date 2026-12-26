//! Behind the loading screen everything is drawn once, wherever it stands. The
//! graphics card gets each kind of surface ready the first time it is drawn, and
//! the game stands still meanwhile: better there than on the first look round.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bevy::camera::visibility::{VisibilityClass, VisibilitySystems, VisibleEntities};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp};

use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;

/// Things are still put together in the first pictures: `merge.rs`, `lights.rs`.
const PICTURES: u8 = 5;

#[derive(Resource, Default)]
struct Left(u8);

/// Everything has been drawn: what the card has to get ready now comes late.
static WARM: AtomicBool = AtomicBool::new(false);
/// Surfaces the card is still getting ready. What they cover is not drawn meanwhile, except
/// in the browser, where everything waits instead.
static UNREADY: AtomicUsize = AtomicUsize::new(0);

#[cfg_attr(not(feature = "autotest"), allow(dead_code))]
pub fn all_ready() -> bool {
    WARM.load(Ordering::Relaxed) && UNREADY.load(Ordering::Relaxed) == 0
}

pub struct WarmPlugin;

impl Plugin for WarmPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Left>()
            .add_systems(OnEnter(AppState::Playing), |mut left: ResMut<Left>| left.0 = PICTURES)
            .add_systems(
                PostUpdate,
                show_all
                    .after(VisibilitySystems::CheckVisibility)
                    .before(VisibilitySystems::MarkNewlyHiddenEntitiesInvisible)
                    .run_if(in_state(AppState::Playing).and_then(|left: Res<Left>| left.0 > 0)),
            );
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_late);
        }
    }
}

fn show_all(
    mut left: ResMut<Left>,
    area: Res<CurrentArea>,
    mut ui: MessageWriter<ToUi>,
    mut eyes: Query<&mut VisibleEntities, With<PlayerCamera>>,
    mut things: Query<(Entity, &mut ViewVisibility, &VisibilityClass), With<Mesh3d>>,
) {
    left.0 -= 1;
    WARM.store(left.0 == 0, Ordering::Relaxed);
    if left.0 == 0 {
        // This picture is as it should be, and the page may show it.
        ui.write(ToUi::Ready { area: area.id.clone(), name: area.def.name.clone() });
        return;
    }
    let Ok(mut eye) = eyes.single_mut() else { return };
    let seen: HashSet<Entity> = eye.entities.values().flatten().copied().collect();
    for (thing, mut shown, classes) in &mut things {
        if seen.contains(&thing) {
            continue;
        }
        *shown = ViewVisibility::VISIBLE;
        for class in classes.iter() {
            eye.push(thing, *class);
        }
    }
}

fn count_late(cache: Res<PipelineCache>, mut known: Local<usize>) {
    UNREADY.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
    let now = cache.pipelines().count();
    if WARM.load(Ordering::Relaxed) && *known > 0 && now > *known {
        info!("late: {} more to get ready, {now} in all", now - *known);
    }
    *known = now;
}
