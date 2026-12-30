//! Where the time goes, for whoever makes the game faster. Only in a build with the feature `measure`; players never have it.
//! At every spot of a measuring round (`world/rounds.rs`): what each pass takes on the card, how many triangles come through and
//! how many pixels are painted; and how many separate things are drawn, in how many goes. The processor's side is Bevy's own
//! trace: `TRACE_CHROME=<file>` and `RUST_LOG=info`. What asks for memory: `_RJEM_MALLOC_CONF=prof:true,lg_prof_interval:33`.

use std::sync::Mutex;

use bevy::camera::visibility::ViewVisibility;
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d};
use bevy::core_pipeline::prepass::{AlphaMask3dPrepass, Opaque3dPrepass};
use bevy::diagnostic::DiagnosticsStore;
use bevy::pbr::Shadow;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::{Render, RenderApp, RenderSystems};

/// The spot that is being counted just now.
pub static COUNTS: Mutex<Option<String>> = Mutex::new(None);

pub struct MeasurePlugin;

impl Plugin for MeasurePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(RenderDiagnosticsPlugin).add_systems(Last, card);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(
                Render,
                (goes::<Opaque3dPrepass>, goes::<AlphaMask3dPrepass>, goes::<Shadow>, goes::<Opaque3d>, goes::<AlphaMask3d>, sorted).in_set(RenderSystems::Cleanup),
            );
        }
    }
}

fn card(store: Res<DiagnosticsStore>, mut was: Local<Option<String>>, things: Query<(&Mesh3d, &ViewVisibility)>, all: Query<Entity>) {
    let now = COUNTS.lock().unwrap().clone();
    if *was == now {
        return;
    }
    // As the counting ends: the means of the last pictures.
    if let Some(spot) = was.as_ref().filter(|_| now.is_none()) {
        for d in store.iter().filter(|d| d.path().as_str().starts_with("render/")) {
            if let Some(mean) = d.average() {
                println!("CARD {spot} {} {mean:.3}{}", d.path(), d.suffix);
            }
        }
        let seen: Vec<_> = things.iter().filter(|t| t.1.get()).map(|t| t.0.id()).collect();
        println!("THINGS {spot} entities {} meshes {} seen {} shapes {}", all.iter().count(), things.iter().count(), seen.len(), seen.iter().collect::<HashSet<_>>().len());
    }
    *was = now;
}

/// Said once for every spot.
fn fresh(was: &mut Option<String>) -> Option<String> {
    let now = COUNTS.lock().unwrap().clone();
    let new = now.clone().filter(|_| *was != now);
    *was = now;
    new
}

fn goes<T: BinnedPhaseItem>(phases: Option<Res<ViewBinnedRenderPhases<T>>>, mut was: Local<Option<String>>) {
    let (Some(spot), Some(phases)) = (fresh(&mut was), phases) else { return };
    let name = std::any::type_name::<T>().rsplit("::").next().unwrap_or("");
    for (n, phase) in phases.values().enumerate() {
        let together: usize = phase.batchable_meshes.values().map(|b| b.entities().len()).sum();
        let single: usize = phase.unbatchable_meshes.values().map(|b| b.entities.len()).sum();
        println!("GOES {spot} {name} view {n}: {} goes for {together} things, {single} singly, {} sets by the card, {} else", phase.batchable_meshes.len(), phase.multidrawable_meshes.len(), phase.non_mesh_items.len());
    }
}

fn sorted(phases: Option<Res<ViewSortedRenderPhases<Transparent3d>>>, mut was: Local<Option<String>>) {
    let (Some(spot), Some(phases)) = (fresh(&mut was), phases) else { return };
    for (n, phase) in phases.values().enumerate() {
        println!("GOES {spot} Transparent3d view {n}: {} things", phase.items.len());
    }
}
