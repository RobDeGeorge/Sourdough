//! Where the time goes, for whoever makes the game faster. Only in a build with the feature `measure`; players never have it.
//! At every spot of a measuring round (`world/rounds.rs`): what each pass takes on the card, how many triangles come through and
//! how many pixels are painted; and how many separate things are drawn, in how many goes. The processor's side is Bevy's own
//! trace: `TRACE_CHROME=<file>` and `RUST_LOG=info`. What asks for memory: `_RJEM_MALLOC_CONF=prof:true,lg_prof_interval:33`.

pub mod programs;

use std::sync::Mutex;

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{RenderLayers, ViewVisibility, VisibleEntities};
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d};
use bevy::core_pipeline::prepass::{AlphaMask3dPrepass, Opaque3dPrepass};
use bevy::diagnostic::DiagnosticsStore;
use bevy::pbr::Shadow;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::mesh::{RenderMesh, RenderMeshBufferInfo};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::player::PlayerCamera;
use crate::world::painted::Painted;

/// What is left out at the spot one stands at: ground, leaves, grass, rock, bark, people (all other paint), other (what has no
/// such paint: water, sky, smoke, glass), shadows.
pub static WITHOUT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The spot that is being counted just now.
pub static COUNTS: Mutex<Option<String>> = Mutex::new(None);

pub struct MeasurePlugin;

impl Plugin for MeasurePlugin {
    fn build(&self, app: &mut App) {
        programs::build(app);
        app.add_plugins(RenderDiagnosticsPlugin).add_systems(Last, (card, whose, late)).add_systems(PostUpdate, leave_out.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, corners.in_set(RenderSystems::Cleanup));
            render.add_systems(
                Render,
                (goes::<Opaque3dPrepass>, goes::<AlphaMask3dPrepass>, goes::<Shadow>, goes::<Opaque3d>, goes::<AlphaMask3d>, sorted).in_set(RenderSystems::Cleanup),
            );
        }
    }
}

/// Whether all paint is sorted as it was before each kind had a shader of its own: `MEASURE_OLD_KINDS`, with the old shaders.
pub fn old_kinds() -> bool {
    static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OLD.get_or_init(|| std::env::var_os("MEASURE_OLD_KINDS").is_some())
}

/// Every ten seconds from the start on: how many pictures there were, how many came later than 33 ms, and the longest.
fn late(time: Res<Time<Real>>, mut so_far: Local<(u32, u32, f32, u32)>) {
    let took = time.delta_secs() * 1000.0;
    let (all, late, longest, tens) = &mut *so_far;
    *all += 1;
    *late += u32::from(took > 33.3);
    *longest = longest.max(took);
    let now = (time.elapsed_secs() / 10.0) as u32;
    if now > *tens {
        println!("LATE to {} s: {late} of {all} pictures over 33 ms, longest {longest:.0}", now * 10);
        (*all, *late, *longest, *tens) = (0, 0, 0.0, now);
    }
}

/// What the eye sees at a spot: its shape, how many metres off its nearest side is, and whose it is.
static SEEN: Mutex<Vec<(AssetId<Mesh>, f32, String)>> = Mutex::new(Vec::new());

fn whose(
    mut was: Local<Option<String>>,
    paints: Res<Assets<Painted>>,
    eye: Query<(&VisibleEntities, &GlobalTransform), With<PlayerCamera>>,
    things: Query<(&Mesh3d, &GlobalTransform, Option<&Aabb>, Option<&MeshMaterial3d<Painted>>)>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    lights: Query<(&PointLight, Option<&Name>, &GlobalTransform)>,
) {
    let (Some(_), Ok((sees, eye))) = (fresh(&mut was), eye.single()) else { return };
    // Each of these has what stands round it drawn six times over.
    for (light, name, at) in lights.iter().filter(|l| l.0.shadow_maps_enabled) {
        println!("SHADOWS from {} at {:.1}, {:.0} lumens, {:.1} m away", name.map_or("a light", |n| n.as_str()), at.translation(), light.intensity, at.translation().distance(eye.translation()));
    }
    let mut seen = Vec::new();
    for &e in sees.get(std::any::TypeId::of::<Mesh3d>()) {
        let Ok((mesh, at, bounds, paint)) = things.get(e) else { continue };
        let far = bounds.map_or(0.0, |b| {
            let own = at.affine().inverse().transform_point3(eye.translation()) - Vec3::from(b.center);
            let nearest = own.clamp(-Vec3::from(b.half_extents), Vec3::from(b.half_extents));
            at.affine().transform_vector3(own - nearest).length()
        });
        let sort = paint.map_or("other", |p| paints.get(&p.0).map_or("?", |p| sort_of(p.extension.number())));
        let name = names.get(e).ok().or_else(|| parents.iter_ancestors(e).find_map(|p| names.get(p).ok())).map_or("-", |n| n.as_str());
        let name: String = name.chars().take_while(|c| !c.is_ascii_digit()).collect();
        seen.push((mesh.id(), far, format!("{sort}/{}", name.trim_end_matches(['_', '.', ' ']))));
    }
    *SEEN.lock().unwrap() = seen;
}

fn corners(meshes: Res<RenderAssets<RenderMesh>>) {
    let seen = std::mem::take(&mut *SEEN.lock().unwrap());
    if seen.is_empty() {
        return;
    }
    let spot = COUNTS.lock().unwrap().clone().unwrap_or_default();
    let mut sums = std::collections::BTreeMap::<String, [u32; 4]>::new();
    for (mesh, far, whose) in seen {
        let Some(mesh) = meshes.get(mesh) else { continue };
        let count = match mesh.buffer_info {
            RenderMeshBufferInfo::Indexed { count, .. } => count,
            _ => mesh.vertex_count,
        } / 3;
        let sum = sums.entry(whose).or_default();
        sum[[15.0, 60.0].iter().filter(|&&m| far > m).count()] += count;
        sum[3] += 1;
    }
    for (whose, [near, middle, far, things]) in sums {
        println!("WHOSE {spot} {near} {middle} {far} {things} {whose}");
    }
}

#[derive(Component)]
struct LeftOut(Option<RenderLayers>);

fn sort_of(number: f32) -> &'static str {
    match number as i32 {
        1 => "ground",
        2 => "leaves",
        3 => "grass",
        4..=7 => "rock",
        9 => "bark",
        _ => "people",
    }
}

fn leave_out(
    mut commands: Commands,
    paints: Res<Assets<Painted>>,
    things: Query<(Entity, Option<&MeshMaterial3d<Painted>>, Option<&RenderLayers>, Option<&LeftOut>), With<Mesh3d>>,
    mut suns: Query<&mut DirectionalLight>,
    mut lamps: Query<&mut PointLight>,
    mut lit: Local<Option<Vec<bool>>>,
) {
    let without = WITHOUT.lock().unwrap().clone();
    for (thing, paint, layers, left) in &things {
        let sort = paint.map_or("other", |p| paints.get(&p.0).map_or("people", |p| sort_of(p.extension.number())));
        match (without.iter().any(|w| w == sort), left) {
            (true, None) => {
                commands.entity(thing).insert((LeftOut(layers.cloned()), RenderLayers::none()));
            }
            (false, Some(LeftOut(was))) => {
                let mut thing = commands.entity(thing);
                thing.remove::<LeftOut>();
                match was {
                    Some(was) => thing.insert(was.clone()),
                    None => thing.remove::<RenderLayers>(),
                };
            }
            _ => {}
        }
    }
    let dark = without.iter().any(|w| w == "shadows");
    if dark {
        lit.get_or_insert_with(|| suns.iter().map(|s| s.shadow_maps_enabled).collect());
        suns.iter_mut().for_each(|mut s| s.shadow_maps_enabled = false);
        lamps.iter_mut().for_each(|mut l| l.shadow_maps_enabled = false);
    } else if let Some(were) = lit.take() {
        suns.iter_mut().zip(were).for_each(|(mut s, was)| s.shadow_maps_enabled = was);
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
