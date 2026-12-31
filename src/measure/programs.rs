//! Which programs of the graphics card the start waits for, and which of them anything is drawn with once the loader has
//! gone (#312). `MEASURE_PROGRAMS=<file>`: written ten seconds after the loader opens, and every ten seconds after that.
//! One line a program: number, second asked for, second ready, second the loader opened, second something was first drawn
//! with it after that (- never), in how many pictures since, which pass, whose things wear it, file, name and settings.
//! What the engine draws by itself (sky, light, haze, letters, sums) is in no list of things: such a line says "own".

use std::fmt::Write;
use std::sync::Mutex;

use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Opaque3dBatchSetKey, Transparent3d};
use bevy::core_pipeline::prepass::{AlphaMask3dPrepass, Opaque3dPrepass, OpaqueNoLightmap3dBatchSetKey};
use bevy::pbr::{Shadow, ShadowBatchSetKey, SpecializedMaterialPipelineCache, SpecializedPrepassMaterialPipelineCache, SpecializedShadowMaterialPipelineCache, Transmissive3d};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_phase::{BinnedPhaseItem, CachedRenderPipelinePhaseItem, SortedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::render_resource::{CachedPipelineState, CachedRenderPipelineId, PipelineCache};
use bevy::render::{Render, RenderApp, RenderSystems};

/// A thing that is tried out unseen stands for this one.
#[derive(Component)]
pub struct StandsFor(pub Entity);

/// So many wearers are named for one program.
const WEARERS: usize = 4;
/// Seconds from one writing to the next.
const APART: f32 = 10.0;
/// What was tried out is still in the lists for a moment after the loader has gone.
const CLEARED: f32 = 0.5;

/// Who wears a program: as the other world numbers them, and then by name.
static WHO: Mutex<Vec<(usize, Entity)>> = Mutex::new(Vec::new());
static NAMES: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

#[derive(Default, Clone)]
struct Program {
    asked: f32,
    ready: Option<f32>,
    drawn: Option<f32>,
    pictures: u32,
    pass: &'static str,
    wearers: Vec<Entity>,
}

#[derive(Resource)]
struct Programs {
    file: String,
    began: std::time::Instant,
    opened: Option<f32>,
    written: f32,
    all: Vec<Program>,
    names: HashMap<usize, Vec<String>>,
}

pub fn build(app: &mut App) {
    let Ok(file) = std::env::var("MEASURE_PROGRAMS") else { return };
    app.add_systems(Last, name_wearers);
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.insert_resource(Programs { file, began: std::time::Instant::now(), opened: None, written: 0.0, all: Vec::new(), names: HashMap::default() });
    render.add_systems(
        Render,
        (
            asked,
            wearers,
            in_bins::<Opaque3dPrepass>,
            in_bins::<AlphaMask3dPrepass>,
            in_bins::<Shadow>,
            in_bins::<Opaque3d>,
            in_bins::<AlphaMask3d>,
            in_line::<Transparent3d>,
            in_line::<Transmissive3d>,
            write,
        )
            .chain()
            .in_set(RenderSystems::Cleanup),
    );
}

/// The key of a heap of things names the program they are drawn with.
trait By {
    fn by(&self) -> CachedRenderPipelineId;
}
impl By for Opaque3dBatchSetKey {
    fn by(&self) -> CachedRenderPipelineId {
        self.pipeline
    }
}
impl By for OpaqueNoLightmap3dBatchSetKey {
    fn by(&self) -> CachedRenderPipelineId {
        self.pipeline
    }
}
impl By for ShadowBatchSetKey {
    fn by(&self) -> CachedRenderPipelineId {
        self.pipeline
    }
}

fn asked(cache: Res<PipelineCache>, mut programs: ResMut<Programs>) {
    let now = programs.began.elapsed().as_secs_f32();
    if programs.opened.is_none() && !crate::ready::hidden() && cache.pipelines().count() > 0 && programs.all.iter().any(|p| p.ready.is_some()) {
        programs.opened = Some(now);
    } else if crate::ready::hidden() {
        programs.opened = None;
    }
    for (n, made) in cache.pipelines().enumerate() {
        if programs.all.len() <= n {
            programs.all.push(Program { asked: now, ..default() });
        }
        if programs.all[n].ready.is_none() && matches!(made.state, CachedPipelineState::Ok(_)) {
            programs.all[n].ready = Some(now);
        }
    }
}

fn wearers(looks: Res<SpecializedMaterialPipelineCache>, depths: Res<SpecializedPrepassMaterialPipelineCache>, shadows: Res<SpecializedShadowMaterialPipelineCache>, mut programs: ResMut<Programs>, mut pictures: Local<u32>) {
    // It goes through everything there is: once in a while is enough.
    *pictures += 1;
    if !pictures.is_multiple_of(20) {
        return;
    }
    let looks = looks.values().flat_map(|view| view.iter().map(|(e, by)| (*e, *by)));
    let depths = depths.values().flat_map(|view| view.iter().map(|(e, by)| (*e, by.1)));
    let shadows = shadows.values().flat_map(|view| view.iter().map(|(e, by)| (*e, by.0)));
    let mut who = WHO.lock().unwrap();
    for (thing, by) in looks.chain(depths).chain(shadows) {
        let Some(program) = programs.all.get_mut(by.id()) else { continue };
        let thing: Entity = thing.id();
        if program.wearers.len() < WEARERS && !program.wearers.contains(&thing) {
            program.wearers.push(thing);
            who.push((by.id(), thing));
        }
    }
}

fn name_wearers(stands: Query<&StandsFor>, names: Query<&Name>, parents: Query<&ChildOf>) {
    let who = std::mem::take(&mut *WHO.lock().unwrap());
    let named = who.into_iter().map(|(by, thing)| {
        let of = stands.get(thing).map_or(thing, |s| s.0);
        // The thing itself, and the last two above it that have a name.
        let line: Vec<&str> = std::iter::once(of).chain(parents.iter_ancestors(of)).filter_map(|e| names.get(e).ok()).map(|n| n.as_str()).take(3).collect();
        (by, if line.is_empty() { "?".into() } else { line.join("<") })
    });
    NAMES.lock().unwrap().extend(named);
}

fn drawn(programs: &mut Programs, by: CachedRenderPipelineId, pass: &'static str) {
    let now = programs.began.elapsed().as_secs_f32();
    if programs.opened.is_none_or(|opened| now < opened + CLEARED) {
        // Still behind the loader: only which pass it belongs to.
        if let Some(p) = programs.all.get_mut(by.id()) {
            p.pass = pass;
        }
        return;
    }
    if let Some(p) = programs.all.get_mut(by.id()) {
        p.drawn.get_or_insert(now);
        p.pictures += 1;
        p.pass = pass;
    }
}

fn pass_of<T>() -> &'static str {
    std::any::type_name::<T>().rsplit("::").next().unwrap_or("")
}

fn in_bins<T: BinnedPhaseItem>(phases: Option<Res<ViewBinnedRenderPhases<T>>>, mut programs: ResMut<Programs>)
where
    T::BatchSetKey: By,
{
    let Some(phases) = phases else { return };
    let mut now: Vec<usize> = Vec::new();
    for phase in phases.values() {
        let keys = phase.multidrawable_meshes.keys().chain(phase.batchable_meshes.keys().map(|k| &k.0)).chain(phase.unbatchable_meshes.keys().map(|k| &k.0));
        now.extend(keys.map(|k| k.by().id()));
    }
    now.sort_unstable();
    now.dedup();
    now.into_iter().for_each(|by| drawn(&mut programs, CachedRenderPipelineId::new(by), pass_of::<T>()));
}

fn in_line<T: SortedPhaseItem + CachedRenderPipelinePhaseItem>(phases: Option<Res<ViewSortedRenderPhases<T>>>, mut programs: ResMut<Programs>) {
    let Some(phases) = phases else { return };
    let mut now: Vec<usize> = phases.values().flat_map(|phase| phase.items.values()).map(|item| item.cached_pipeline().id()).collect();
    now.sort_unstable();
    now.dedup();
    now.into_iter().for_each(|by| drawn(&mut programs, CachedRenderPipelineId::new(by), pass_of::<T>()));
}

fn write(cache: Res<PipelineCache>, mut programs: ResMut<Programs>) {
    for (by, name) in std::mem::take(&mut *NAMES.lock().unwrap()) {
        let names = programs.names.entry(by).or_default();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let now = programs.began.elapsed().as_secs_f32();
    let Some(opened) = programs.opened else { return };
    if now < programs.written.max(opened) + APART {
        return;
    }
    programs.written = now;
    let second = |s: Option<f32>| s.map_or("-".to_string(), |s| format!("{s:.2}"));
    let mut out = String::new();
    for (n, (program, made)) in programs.all.iter().zip(cache.pipelines()).enumerate() {
        let pass = if program.pass.is_empty() { "own" } else { program.pass };
        let who = programs.names.get(&n).map(|names| names.join("; ")).unwrap_or_default();
        let _ = writeln!(
            out,
            "{n}\t{:.2}\t{}\t{opened:.2}\t{}\t{}\t{pass}\t{who}\t{}",
            program.asked,
            second(program.ready),
            second(program.drawn),
            program.pictures,
            crate::ready::named_as(&made.descriptor)
        );
    }
    if let Err(why) = std::fs::write(&programs.file, out) {
        error!("the list of programs: {why}");
    }
}
