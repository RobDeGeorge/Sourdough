//! Every program of the graphics card is made while the loader hides the world. The engine asks for one only when something is
//! drawn that needs it, and leaves that thing out until it is there: a tree is black, a wreck has no skin (30 December, films
//! after an update). So whatever there is in the world, hidden or far away, is looked at while nobody sees it, and one of each
//! kind is drawn once, far below the ground and too small to be seen. The curtain waits for the programs that asks for.
//!
//! Nobody keeps a list. What a program hangs on is the paint's own key, how the points of the shape are laid out, and whether
//! it fades, bends or throws a shadow: `Kind`. What is made up only while one plays (a spark, a shard) must be in the world
//! once before that, hidden, to be seen here. What is missed all the same is named in the log: "late:".
//!
//! To join: `PaintPlugin::<Mine>::default()` where the engine's own `MaterialPlugin` would stand; a test looks for those.

use std::hash::Hash;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use bevy::asset::{LoadState, VisitAssetDependencies};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::mesh::morph::MeshMorphWeights;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::mesh::RenderMesh;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{PipelineCache, PipelineDescriptor};
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::area::InArea;
use crate::state::AppState;
use crate::switches::Switches;

/// Nobody sees the world yet, or not for the moment: the loader is before it.
#[derive(Resource)]
pub struct Unseen(pub bool);

/// Of a kind, and there only to have its program made.
#[derive(Component)]
pub struct Trial;

/// Below all ground and all water, and drawn all the same.
const DEEP: f32 = -300.0;
const TINY: f32 = 0.001;
/// So many late ones are named in one run. More would only fill the log.
const NAMED: usize = 60;

/// The shapes the card has so far, by how their points are laid out. They come from the other world.
#[derive(Resource, Clone, Default)]
struct Shapes(Arc<Mutex<HashMap<AssetId<Mesh>, Shape>>>);

/// The layout, and what the engine says of the shape besides: triangles or lines, bent or not.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Shape(MeshVertexBufferLayoutRef, u64);

/// How many things wait to be tried out, by paint: for their shape or for the pictures on their paint.
#[derive(Resource, Default)]
pub struct Untried(HashMap<&'static str, usize>);

impl Untried {
    pub fn all(&self) -> usize {
        self.0.values().sum()
    }
}

/// Told to the other world: whether the loader is before it.
static HIDDEN: AtomicBool = AtomicBool::new(false);

/// What a program hangs on.
#[derive(PartialEq, Eq, Hash)]
struct Kind<K> {
    paint: K,
    see_through: std::mem::Discriminant<AlphaMode>,
    shape: Shape,
    fades: bool,
    shadow: bool,
    skinned: bool,
    /// By which eyes it is seen: some look only at a room of their own.
    layers: Vec<usize>,
}

/// A paint, all programs of which are made before the loader goes.
pub struct PaintPlugin<M>(PhantomData<M>);

impl<M> Default for PaintPlugin<M> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<M: Material> Plugin for PaintPlugin<M>
where
    M::Data: PartialEq + Eq + Hash + Clone,
{
    fn build(&self, app: &mut App) {
        if trial::left_out(std::any::type_name::<M>()) {
            // Its paints can still be mixed, but nothing wears them, and the engine never hears of the kind.
            app.init_asset::<M>().add_observer(|on: On<Add<MeshMaterial3d<M>>>, mut commands: Commands| {
                commands.entity(on.entity).try_remove::<(Mesh3d, MeshMaterial3d<M>)>();
            });
            return;
        }
        app.add_plugins(MaterialPlugin::<M>::default());
        try_all_of::<M>(app);
    }
}

fn try_all_of<M: Material>(app: &mut App)
where
    M::Data: PartialEq + Eq + Hash + Clone,
{
    app.add_systems(PostUpdate, try_out::<M>.run_if(|unseen: Option<Res<Unseen>>, switches: Option<Res<Switches>>| unseen.is_some_and(|u| u.0) && switches.is_some_and(|switches| switches.on("all_programs"))));
}

/// TRIAL ONLY, never for a draft: what one kind of paint costs, by the same program started in four ways.
/// `MINDTIDE_KINDS`: nothing, all as it is; "A" without the three newest; "B" without all that are rare; "C" all, and twelve
/// more that nothing wears. C draws the same picture, so what it costs more is the price of twelve kinds and of nothing else.
mod trial {
    use bevy::prelude::*;
    use bevy::render::render_resource::AsBindGroup;

    const NEWEST: [&str; 3] = ["StoneMaterial", "DoorMaterial", "Ice"];
    const RARE: [&str; 10] =
        ["BeamMaterial", "JellyMaterial", "MirrorMaterial", "PortalMaterial", "JetMaterial", "ShineMaterial", "FishMaterial", "RainMaterial", "DryMaterial", "Flesh"];

    fn way() -> String {
        std::env::var("MINDTIDE_KINDS").unwrap_or_default()
    }

    pub fn left_out(name: &str) -> bool {
        let name = name.rsplit("::").next().unwrap_or(name);
        let out = match way().as_str() {
            "A" => NEWEST.contains(&name),
            "B" => NEWEST.contains(&name) || RARE.contains(&name),
            _ => false,
        };
        info!("kinds: {name} {}", if out { "LEFT OUT" } else { "in" });
        out
    }

    macro_rules! empty {
        ($($name:ident)*) => {
            $(
                #[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
                struct $name {
                    #[uniform(0)]
                    nothing: Vec4,
                }
                impl Material for $name {}
            )*
            pub fn more(app: &mut App) {
                if way() == "C" {
                    $(app.add_plugins(super::PaintPlugin::<$name>::default());)*
                }
            }
        };
    }
    empty!(Empty1 Empty2 Empty3 Empty4 Empty5 Empty6 Empty7 Empty8 Empty9 Empty10 Empty11 Empty12);
}

pub struct ReadyPlugin;

impl Plugin for ReadyPlugin {
    fn build(&self, app: &mut App) {
        let shapes = Shapes::default();
        // Where nobody waits before a loader there is nothing to make ready for: a walk, a measurement.
        app.insert_resource(Unseen(!crate::ui::unattended())).insert_resource(shapes.clone()).init_resource::<Untried>();
        try_all_of::<StandardMaterial>(app);
        trial::more(app);
        app.add_systems(OnEnter(AppState::Building), |mut unseen: ResMut<Unseen>| unseen.0 = !crate::ui::unattended())
            .add_systems(Last, clear_away.run_if(resource_changed::<Unseen>));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(shapes).add_systems(Render, (tell_shapes.in_set(RenderSystems::Cleanup), name_the_late.in_set(RenderSystems::Cleanup)));
        }
    }
}

fn clear_away(mut commands: Commands, unseen: Res<Unseen>, mut untried: ResMut<Untried>, trials: Query<Entity, With<Trial>>, shapes: Res<Shapes>) {
    HIDDEN.store(unseen.0, Relaxed);
    if !unseen.0 {
        for (paint, many) in untried.0.drain().filter(|(_, many)| *many > 0) {
            info!("start: {many} things never came to be tried out: {paint}");
        }
        trials.iter().for_each(|trial| commands.entity(trial).despawn());
        if let Ok(mut shapes) = shapes.0.lock() {
            if !trials.is_empty() {
                info!("start: {} kinds of thing were tried out unseen", trials.iter().count());
            }
            *shapes = default();
        }
    }
}

fn tell_shapes(meshes: Res<RenderAssets<RenderMesh>>, shapes: Res<Shapes>) {
    if !HIDDEN.load(Relaxed) {
        return;
    }
    let Ok(mut known) = shapes.0.lock() else { return };
    for (id, mesh) in meshes.iter() {
        known.entry(id).or_insert_with(|| Shape(mesh.layout.clone(), mesh.key_bits.bits()));
    }
}

/// All that wears this paint and has not been looked at, as soon as the card has its shape.
#[allow(clippy::type_complexity)]
fn try_out<M: Material>(
    mut commands: Commands,
    shapes: Res<Shapes>,
    paints: Res<Assets<M>>,
    (server, mut untried): (Res<AssetServer>, ResMut<Untried>),
    new: Query<Entity, (Or<(Changed<MeshMaterial3d<M>>, Changed<Mesh3d>)>, With<MeshMaterial3d<M>>, Without<Trial>)>,
    all: Query<(&MeshMaterial3d<M>, &Mesh3d, Option<&VisibilityRange>, Has<NotShadowCaster>, Option<&SkinnedMesh>, Option<&MeshMorphWeights>, Option<&RenderLayers>)>,
    mut waits: Local<Vec<Entity>>,
    mut had: Local<HashSet<Kind<M::Data>>>,
) where
    M::Data: PartialEq + Eq + Hash + Clone,
{
    waits.extend(&new);
    if waits.is_empty() {
        return;
    }
    let Ok(shapes) = shapes.0.lock() else { return };
    waits.retain(|entity| {
        // Gone again before anybody saw it.
        let Ok((wears, mesh, range, no_shadow, skin, bent, layers)) = all.get(*entity) else { return false };
        let (Some(paint), Some(shape)) = (paints.get(&wears.0), shapes.get(&mesh.0.id())) else { return true };
        // Without its pictures a paint is not ready for the card, and nothing asks for a program.
        let mut whole = true;
        paint.visit_dependencies(&mut |on| whole &= !matches!(server.get_load_state(on), Some(LoadState::NotLoaded | LoadState::Loading)));
        if !whole {
            return true;
        }
        // What has a line where it gives way to another shape may be drawn hard, and may fade.
        for fades in [false, true].into_iter().filter(|fades| !fades || range.is_some()) {
            let kind = Kind {
                paint: paint.bind_group_data(),
                see_through: std::mem::discriminant(&paint.alpha_mode()),
                shape: shape.clone(),
                fades,
                shadow: !no_shadow,
                skinned: skin.is_some(),
                layers: layers.map_or(vec![0], |l| l.iter().collect()),
            };
            if had.contains(&kind) {
                continue;
            }
            let at = Transform::from_xyz(0.0, DEEP, 0.0).with_scale(Vec3::splat(TINY));
            let mut trial = commands.spawn(((InArea, Trial, NoFrustumCulling), Mesh3d(mesh.0.clone()), MeshMaterial3d(wears.0.clone()), at, layers.cloned().unwrap_or_default()));
            if fades {
                trial.insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: 5000.0..6000.0, use_aabb: false });
            }
            if no_shadow {
                trial.insert(NotShadowCaster);
            }
            if let Some(skin) = skin {
                trial.insert(skin.clone());
            }
            if let Some(bent) = bent {
                trial.insert(bent.clone());
            }
            had.insert(kind);
        }
        false
    });
    untried.0.insert(std::any::type_name::<M>(), waits.len());
}

/// What was asked for only once one saw the world: it came late, and something was missing until then.
fn name_the_late(cache: Res<PipelineCache>, mut known: Local<Option<usize>>, mut named: Local<usize>) {
    let many = cache.pipelines().count();
    let before = known.replace(many);
    if HIDDEN.load(Relaxed) || crate::ui::unattended() || before.is_none_or(|before| before >= many) || *named >= NAMED {
        return;
    }
    for made in cache.pipelines().skip(before.unwrap_or(many)) {
        *named += 1;
        info!("late: {}", named_as(&made.descriptor));
    }
}

fn named_as(of: &PipelineDescriptor) -> String {
    let of = match of {
        PipelineDescriptor::RenderPipelineDescriptor(of) => of,
        PipelineDescriptor::ComputePipelineDescriptor(of) => return format!("a calculation, {:?}", of.label),
        _ => return "something of another sort".into(),
    };
    let file = of.fragment.as_ref().and_then(|f| f.shader.path()).or_else(|| of.vertex.shader.path()).map(|p| p.to_string());
    let defs = of.fragment.as_ref().map_or(&of.vertex.shader_defs, |f| &f.shader_defs);
    format!("{} ({:?}) {}", file.unwrap_or_default(), of.label, defs.iter().map(|d| format!("{d:?}")).collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    /// A paint added past `PaintPlugin` is one whose things are missing for a moment when they are first seen.
    #[test]
    fn every_paint_is_made_ready_behind_the_loader() {
        fn look(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    look(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("src/ready.rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    // For 2D and the interface there are plugins of other names.
                    let lines = text.lines().enumerate().filter(|(_, l)| l.replace("UiMaterialPlugin", "").contains("MaterialPlugin::<"));
                    found.extend(lines.map(|(i, l)| format!("{}:{}: {}", path.display(), i + 1, l.trim())));
                }
            }
        }
        let mut found = Vec::new();
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        assert!(found.is_empty(), "say PaintPlugin (src/ready.rs) instead:\n{}", found.join("\n"));
    }
}
