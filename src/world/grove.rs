//! Trees, bushes and rocks on land in tiles: draws what `strewn.rs` says stands
//! there, with the shapes in `tiles/growing.glb` (blender/gather_growth.py).
//!
//! Near by each is a thing of its own, whole or thinned out. Further off a
//! whole square of them is one mesh of clumps, and far off of specks.
//!
//! How far the finer shapes reach is in `assets/recipes/trees.json`, read again while one plays, and goes with "Details
//! Seen From" (`Further`; switch `trees_go_further`). Where details go further, the change is a soft one like everybody's
//! (`soft.rs`): both shapes stand there for a stretch, and the next is put up a second before one gets there (note 100).

use std::sync::{Arc, LazyLock};

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::camera::{primitives::{Aabb, MeshAabb}, visibility::{NoAutoAabb, NoFrustumCulling, VisibilityRange}};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::tasks::{Task, TaskPool, futures::check_ready};

use super::collision;
use super::lights::{FarShade, SHADOW_ONLY};
use super::origin::Origin;
use super::soft::{Fades, Further, TREES};
use super::roots;
use super::painted::{Kind, Painted, PaintedLight, dressed};
use super::timber::Timber;
use super::strewn::{Rule, Stands, strewn};
use super::through::Through;
use super::waiting::Waiting;
use super::tiles::{Behind, EARLY_HANDS, Kept, Land, MORE_UNSEEN, Plan, Raw, Square, eye};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::player::PlayerCamera;
use crate::player::motion::{BOUGH, Motion, TRUNK};
use crate::feel::Feel;
use crate::recipes::Recipe;
use crate::state::AppState;
use crate::switches::Switches;

const FAR: i32 = 128;
/// Metres within which there are clumps.
/// Nothing counts as larger than this in choosing its level, metres.
const TALL: f32 = 14.0;
const CLUMPS: f32 = 230.0;
/// Metres within which they can be walked into.
const SOLID: f32 = 36.0;
/// The same for their boughs, along the ground: no crown that one can climb is wider than half of it.
const CROWNS: f32 = 16.0;
/// The browser has one thread: there they are made between two pictures, for so many seconds.
const PER_FRAME: f32 = 0.002;
/// MINDTIDE_ONETHREAD does the same elsewhere, to measure one against the other.
pub(super) static ONE_THREAD: LazyLock<bool> = LazyLock::new(|| cfg!(target_arch = "wasm32") || super::survey::asked("onethread").is_some());
/// Elsewhere they grow beside the pictures, so many lots at a time.
const AT_ONCE: usize = 8;
/// Who grows them: see `hands` in tiles.rs.
static HANDS: LazyLock<TaskPool> = LazyLock::new(|| super::tiles::hands("Trees"));
/// Points handed to the graphics card in one picture; a lot that has more goes alone.
pub(super) const HANDED: usize = 60_000;

/// `assets/recipes/trees.json`. Metres at which one shape gives way to the next: so many for all, and so many more for each
/// metre a thing is large.
#[derive(Resource, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TreesRecipe {
    pub fine: f32,
    pub fine_large: f32,
    pub middle: f32,
    pub middle_large: f32,
    /// Within which each is a thing of its own.
    pub each: f32,
    /// Shapes are ready for where one will be in so many seconds.
    pub ahead: f32,
}

impl Default for TreesRecipe {
    fn default() -> Self {
        Self { fine: 5.0, fine_large: 1.5, middle: 16.0, middle_large: 5.5, each: 64.0, ahead: 1.5 }
    }
}

impl TreesRecipe {
    /// Those that are sliders on the Dev page too.
    fn sliders(&mut self) -> [(&'static str, &mut f32); 6] {
        [("trees.fine", &mut self.fine), ("trees.fine_large", &mut self.fine_large), ("trees.middle", &mut self.middle), ("trees.middle_large", &mut self.middle_large), ("trees.each", &mut self.each), ("trees.ahead", &mut self.ahead)]
    }
}

impl Recipe for TreesRecipe {
    const NAME: &'static str = "trees";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        vec![
            (&mut self.fine, 0.0, 60.0),
            (&mut self.fine_large, 0.0, 10.0),
            (&mut self.middle, 0.0, 150.0),
            (&mut self.middle_large, 0.0, 20.0),
            (&mut self.each, 32.0, 160.0),
            (&mut self.ahead, 0.0, 4.0),
        ]
    }
}

/// How far everything reaches now.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
struct Reach {
    recipe: TreesRecipe,
    further: Further,
    /// Where `further` is on its way to: lines move like somebody walking, not by 15 m from one picture to the next (`LINES_MOVE`).
    goal: Further,
    /// `trees_go_further`: on every machine shapes stand there before they are seen, and change softly.
    ready: bool,
}

impl Reach {
    /// Where the first two shapes of something so large end, before details go further.
    fn ends(&self, large: f32) -> [f32; 2] {
        // A redwood is no finer for being high: what you see close by is its foot.
        let (large, r) = (large.min(TALL), &self.recipe);
        // Past `each` a tall tree's line would lie where trees stand in heaps, and 32 m of wood would change at once.
        let most = if self.ready { r.each } else { f32::MAX };
        // In steps, or every tree has a stretch of its own: the engine keeps each there ever was, and has room for 65,535.
        let step = |at: f32| (at * 2.0).round() / 2.0;
        let fine = step((r.fine + large * r.fine_large).min(most));
        [fine, step((r.middle + large * r.middle_large).min(most)).max(fine)]
    }

    fn each(&self) -> f32 {
        // While lines move, by the larger of the two and in few steps, or all squares would be asked for anew with every picture.
        let each = Further((self.further.0.max(self.goal.0) * 2.0).ceil() / 2.0).at(self.recipe.each);
        // The stretch in which the last line fades, and a little to be ready in.
        if self.ready { each * 1.1 + 6.0 } else { each }
    }
}

/// Lines move in steps of so much, three quarters of a metre at the most: as far as one goes until a tree is looked at again.
const LINE_STEP: f32 = 0.025;

/// By which lines a tree is drawn: by those it has, as long as it lies on the same side of them as of those there are now, from the
/// nearest to the furthest one will be from it. So only the few trees a line is just passing change with it, and not all of them
/// with every picture: that was 7 of 18 ms (kora, full HD, 1 January).
fn its_lines(has: Option<Further>, now: Further, ends: [f32; 2], near: f32, far: f32) -> Further {
    let now = Further((now.0 / LINE_STEP).round() * LINE_STEP);
    let Some(has) = has else { return now };
    let apart = |end: f32| {
        let (a, b) = (has.at(end), now.at(end));
        let (least, most) = (a.min(b), a.max(b));
        // The stretch in which it changes, and what line and eye go until it is looked at again.
        far < least * (1.0 - TREES) - 3.0 || near > most * (1.0 + TREES) + 3.0
    };
    if ends.into_iter().all(apart) { has } else { now }
}

/// So much `Further` changes in a second: a line at 60 m then moves 6 m a second, and trees change softly as it passes them.
const LINES_MOVE: f32 = 0.2;

/// Where the eye is, and where it will be soon.
#[derive(Resource, Clone, Copy, Debug, Default)]
struct Way {
    at: Vec3,
    soon: Vec3,
    /// Metres a second, evened out: of the body, not of the camera. That one swings many metres round the ship's stern when
    /// somebody only looks about, and all would come and go at its side.
    vel: Vec3,
    body: Vec3,
    /// For how long the body has been where it is: it moves by its own beat, not with each picture.
    still: f32,
}

impl Way {
    fn go(&mut self, at: Vec3, body: Vec3, secs: f32, ahead: f32) {
        self.still += secs;
        if body != self.body || self.still > 0.1 {
            let now = (body - self.body) / self.still;
            self.vel = if now.length() > JUMPED { Vec3::ZERO } else { self.vel.lerp(now, 1.0 - (-self.still * 6.0).exp()) };
            (self.body, self.still) = (body, 0.0);
        }
        self.at = at;
        self.soon = at + self.vel * ahead;
    }

    /// How near one comes to a place on the way, and how far from it one is at most.
    fn off(&self, place: Vec3) -> (f32, f32) {
        let along = self.soon - self.at;
        let t = if along.length_squared() > 0.01 { ((place - self.at).dot(along) / along.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
        ((self.at + along * t).distance(place), self.at.distance(place).max(self.soon.distance(place)))
    }
}

/// Faster than anything flies: one was put somewhere else.
const JUMPED: f32 = 150.0;
/// Further in one picture than one goes by oneself in the eight until a tree is looked at again.
const LEAP: f32 = 4.0;
/// Where nobody sees what is only tried, and near enough to be drawn.
const DEEP: f32 = -300.0;

fn look_ahead(time: Res<Time>, reach: Res<Reach>, area: Option<Res<CurrentArea>>, player: Query<&Motion>, camera: Query<&GlobalTransform, With<PlayerCamera>>, mut way: ResMut<Way>) {
    let Some(area) = area else { return };
    let body = eye(&area, &player);
    let at = camera.iter().next().map_or(body, |c| c.translation());
    way.go(at, body, time.delta_secs().max(0.001), if reach.ready { reach.recipe.ahead } else { 0.0 });
}

/// Once a second whether the file says something else now, and what "Details Seen From" says.
fn read_again(time: Res<Time<Real>>, further: Res<Further>, (switches, feel, state): (Res<Switches>, Option<Res<Feel>>, Option<Res<State<AppState>>>), mut reach: ResMut<Reach>, mut last: Local<(f32, Option<std::time::SystemTime>, TreesRecipe)>) {
    #[cfg(not(target_arch = "wasm32"))]
    if last.1.is_none() || time.elapsed_secs() - last.0 > 1.0 {
        last.0 = time.elapsed_secs();
        let file = crate::switches::assets_folder().join("recipes/trees.json");
        let when = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if when.is_some() && when != last.1 {
            last.1 = when;
            // Half written, it is read again a second later.
            match std::fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()) {
                Some(said) => {
                    let (recipe, faults) = crate::recipes::read::<TreesRecipe>(&said);
                    faults.iter().for_each(|fault| warn!("recipe trees: {fault}"));
                    last.2 = recipe;
                }
                None => warn!("recipe trees: no file that can be read"),
            }
        }
    }
    let ready = switches.on("trees_go_further");
    let goal = if ready { *further } else { default() };
    // At once as long as nobody sees it.
    let most = if super::tiles::unseen(&state) || !reach.ready { f32::MAX } else { LINES_MOVE * time.delta_secs().min(0.1) };
    let further = Further(reach.further.0 + (goal.0 - reach.further.0).clamp(-most, most));
    let mut recipe = last.2;
    if let Some(feel) = feel {
        // Moved on the Dev page, a number counts over the one in the file.
        for (name, number) in recipe.sliders() {
            *number = feel.over(name, *number);
        }
    }
    reach.set_if_neq(Reach { recipe, further, goal, ready });
}

/// One shape, at each of its levels: mesh, and what it is painted with.
struct Model {
    levels: [Vec<(Handle<Mesh>, Handle<Painted>)>; 4],
    /// The last two, for putting many together.
    far: [Option<Plain>; 2],
    solid: Option<Collider>,
    /// The corners of its lowest wood, three to a face, for those that stand on a slope; and the ends of its roots.
    low: Arc<Vec<Vec3>>,
    tips: Vec<Vec3>,
    /// It has no roots, and `tips` are the lower end of its trunk, which nobody may see.
    ends_below: bool,
    /// The upper side of its roots, for the list of note 144; with `roots_under` all low bark further out than one should see any.
    #[cfg_attr(not(feature = "autotest"), allow(dead_code))]
    tops: Vec<Vec3>,
    /// Its thick wood, for the ship.
    wood: Timber,
    /// From where it stands to its furthest point.
    reach: f32,
    paint: Handle<Painted>,
    /// Grows upright; what does not lies as the ground does.
    upright: bool,
    /// Which of its meshes are bark, and whether it has needles.
    bark: Vec<AssetId<Mesh>>,
    needles: bool,
}

struct Plain {
    at: Vec<Vec3>,
    up: Vec<Vec3>,
    color: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

/// A square of the world with everything on it, one way or another.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Lot {
    square: Square,
    how: How,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum How {
    Each,
    Clumps,
    /// And whether the fine ground had come when it was made.
    Specks(bool),
}

struct One {
    /// Its place in the world, the same however its square is cut: `name_of`.
    name: IVec2,
    model: (usize, usize),
    at: Transform,
    /// How the ground lies round it: `roots::pack`.
    roots: u32,
    level: usize,
    /// Which shapes stand there, a bit for each, where they fade into one another.
    shapes: u8,
    /// Which of them are at a line now, and fade.
    fades: u8,
    /// Where its lines lie: `Further`, and how many times nearer through a scope.
    lines: (Further, f32),
    parts: Vec<(u8, Entity)>,
    solid: Option<Entity>,
    /// What holds one up there, while one is near: `Timber::crown`.
    crown: Option<Entity>,
}

#[derive(Default)]
struct Made {
    drawn: Vec<Entity>,
    ones: Vec<One>,
}

impl Made {
    fn clear(&mut self, commands: &mut Commands) {
        self.drawn.drain(..).for_each(|e| commands.entity(e).despawn());
        self.ones.drain(..).flat_map(|o| o.parts.into_iter().map(|p| p.1).chain(o.solid).chain(o.crown)).for_each(|e| commands.entity(e).despawn());
    }
}

#[derive(Resource)]
pub(super) struct Growing {
    file: Handle<Gltf>,
    /// For each rule, the shapes of its kind. Empty until the file has come.
    models: Arc<Vec<Vec<Model>>>,
    lots: HashMap<Lot, Made>,
    /// Where the ground was changed by hand: they stay until the new ones are there.
    old: HashMap<Lot, Made>,
    /// What another thread is at.
    coming: HashMap<Lot, Coming>,
    /// What of them is grown and does not stand yet.
    waiting: Waiting,
    /// What it needs to know, the same for every lot. None until the plan has come.
    ways: Option<Arc<Ways>>,
    /// Solid shapes that are being laid on their slopes.
    bending: Vec<(Entity, Task<Collider>)>,
    /// Whether trees break (`trees_break`); those that gave way to the ship, and those of them that are down already: they
    /// grow nowhere any more, neither alone nor in heaps.
    pub(super) breaks: bool,
    gave_way: HashSet<IVec2>,
    felled: Arc<HashSet<IVec2>>,
    /// The trees that came with the scene, by names no grown one has.
    own: HashMap<IVec2, Own>,
    /// All that was wanted stood when `stand` last looked, and nothing else: from here. None while anything is on its way.
    rest: Option<Rest>,
    /// `felling::scene` has yet to look at every tree of the scene, or found one that was not whole.
    pub(super) unsure: bool,
}

/// What decides which lots there should be.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rest {
    at: Vec3,
    soon: Vec3,
    each: f32,
    origin: Origin,
    touches: u32,
    tiles: usize,
}

impl Rest {
    /// Whether it can stay as it is. A square of 32 m may come a metre later than it could: shapes stand ready long before.
    fn holds(&self, now: &Rest) -> bool {
        self.at.distance(now.at) < 1.0 && self.soon.distance(now.soon) < 1.0 && Rest { at: now.at, soon: now.soon, ..*self } == *now
    }
}

enum Coming {
    Growing(Task<Grown>),
    Ready(Grown),
}

struct Ways {
    rules: Vec<Rule>,
    plan: Plan,
    own_ground: Option<f32>,
    /// The switch `roots_follow`.
    roots: bool,
    /// The switch `roots_under`.
    #[cfg_attr(not(feature = "autotest"), allow(dead_code))]
    under: bool,
}

/// What stands on one lot, counted from its corner, before anything of it is in the world.
#[derive(Default)]
struct Grown {
    ones: Vec<(IVec2, (usize, usize), Transform, u32)>,
    heaps: Vec<(Handle<Painted>, Mesh, Option<Aabb>)>,
    points: usize,
    /// Of the heaps, as they wait.
    bytes: usize,
    /// Seconds of work.
    took: f32,
    /// When it was done.
    done: Option<Instant>,
}

/// Until all of them stand for the first time: when it began, lots, seconds of work, the longest, and how long finished ones waited.
#[derive(Default)]
struct Tally {
    began: Option<Instant>,
    lots: usize,
    work: f32,
    longest: f32,
    waited: f32,
    told: bool,
}

pub struct GrovePlugin;

impl Plugin for GrovePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Growing>())
            .add_systems(OnEnter(AppState::Building), begin)
            .init_resource::<Reach>()
            .init_resource::<Way>()
            .add_systems(Update, (read_again, look_ahead).chain().before(step))
            .add_systems(
                Update,
                (gather, try_all.after(gather).after(read_again), (move_along, lift, stand, step).chain().after(super::tiles::fall_behind)).run_if(resource_exists::<Growing>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)),
            );
    }
}

fn begin(mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>) {
    if area.def.tiles && !area.def.strewn.is_empty() {
        commands.insert_resource(Growing { file: assets.load(format!("areas/{}/tiles/growing.glb", area.id)), models: default(), lots: default(), old: default(), coming: default(), waiting: default(), ways: None, bending: vec![], breaks: false, gave_way: default(), felled: default(), own: default(), rest: None, unsure: true });
    }
}

/// Sort out the shapes, once their file is here.
/// One of each paint and shape, twice: as it is drawn mostly, and as it fades.
#[derive(Component)]
struct Trial;

/// Each paint wants another program of the graphics card for fading, and until that is made one sees no tree but its black
/// outline: its depth is drawn already, its colour is not (30 December, a film). So behind the curtain, which waits for all
/// programs, all of them are asked for, far below the ground.
fn try_all(mut commands: Commands, growing: Res<Growing>, reach: Res<Reach>, state: Option<Res<State<AppState>>>, trials: Query<Entity, With<Trial>>, mut tried: Local<bool>) {
    let unseen = super::tiles::unseen(&state);
    if !unseen || growing.models.is_empty() {
        *tried = false;
        trials.iter().for_each(|trial| commands.entity(trial).despawn());
        return;
    }
    if *tried || !reach.ready {
        return;
    }
    *tried = true;
    let mut had = HashSet::new();
    for (level, (mesh, paint)) in growing.models.iter().flatten().flat_map(|m| m.levels.iter().enumerate()).flat_map(|(k, parts)| parts.iter().map(move |part| (k, part))) {
        if !had.insert((level, paint.id())) {
            continue;
        }
        for fades in [false, true] {
            let mut trial = commands.spawn(((InArea, Trial, NoFrustumCulling), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), Transform::from_xyz(0.0, DEEP, 0.0), Visibility::default(), VisibilityRange::abrupt(0.0, 4000.0), Fades { now: fades, ..default() }));
            if level == 0 {
                trial.insert(NotShadowCaster);
            }
        }
    }
}

fn gather(mut growing: ResMut<Growing>, area: Res<CurrentArea>, files: Res<Assets<Gltf>>, shapes: Res<Assets<GltfMesh>>, mut meshes: ResMut<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>, switches: Res<Switches>) {
    if !growing.models.is_empty() {
        return;
    }
    let Some(file) = files.get(&growing.file) else { return };
    let mut paints: HashMap<String, Handle<Painted>> = default();
    let mut all = vec![];
    let mut digging = std::time::Duration::ZERO;
    let under = switches.on("roots_under");
    for rule in &area.def.strewn {
        let mut kind = vec![];
        for number in 1.. {
            let start = format!("{}_{number}.", rule.kind);
            let mut names: Vec<&str> = file.named_meshes.keys().map(|n| &**n).filter(|n| n.starts_with(&start)).collect();
            if names.is_empty() {
                break;
            }
            names.sort();
            let mut model = Model { levels: default(), far: default(), solid: None, low: default(), tips: vec![], ends_below: false, tops: vec![], wood: default(), reach: 0.0, paint: default(), upright: true, bark: vec![], needles: false };
            // Its nearest bark comes first, and says where the foot is for all its shapes.
            let mut foot = None;
            for name in names {
                let Some((material, level)) = name[start.len()..].rsplit_once('.').and_then(|(m, l)| Some((m, l.parse::<usize>().ok().filter(|l| *l < 4)?))) else { continue };
                // All of the file, or none of it.
                let Some(handle) = shapes.get(&file.named_meshes[name]).and_then(|m| m.primitives.first()).map(|p| p.mesh.clone()) else { return };
                let since = std::time::Instant::now();
                if under && material == "Bark" && level == 0 {
                    foot = meshes.get(&handle).and_then(roots::foot);
                }
                let dug = match &foot {
                    Some(foot) => meshes.get(&handle).and_then(|mesh| roots::sunk(mesh, foot, material == "Bark" && level == 1)),
                    None => (!under && material == "Bark" && level < 2 && switches.on("roots_follow")).then(|| meshes.get(&handle).and_then(roots::dug_out)).flatten(),
                };
                let bare = foot.as_ref().filter(|_| material == "Bark" && level == 0).and_then(|_| meshes.get(&handle)).and_then(roots::bare);
                digging += since.elapsed();
                let handle = dug.map_or(handle, |dug| meshes.add(dug));
                if level >= 2 && meshes.get(&handle).is_some_and(bark_among_leaves) && let Some(mut far) = meshes.get_mut(&handle) {
                    far.remove_attribute(Mesh::ATTRIBUTE_UV_0);
                }
                let Some(mesh) = meshes.get(&handle) else { return };
                let paint = paints
                    .entry(material.to_string())
                    .or_insert_with(|| {
                        // As in a scene: "Leaf_Pine" has holes between its needles, "Leaf_Needles" has none.
                        let mut paint = dressed(material, StandardMaterial::default(), &area);
                        if material == "Rock" {
                            // Dark where the tide reaches, as the ground they lie on.
                            paint.extension = PaintedLight::tidal(&area, Kind::Rock);
                        }
                        painted.add(paint)
                    })
                    .clone();
                if material == "Bark" {
                    model.bark.push(handle.id());
                }
                model.needles |= matches!(material, "Leaf_Pine" | "Leaf_Needles" | "Leaf_Redwood");
                if level == 0 {
                    let shape = match material {
                        "Bark" => Some(SolidDef::Trunk { radius: 0.2, height: 4.0 }),
                        "Rock" => Some(SolidDef::Hull),
                        _ => None,
                    };
                    let solid = bare.as_ref().unwrap_or(mesh);
                    if shape.is_some() {
                        model.solid = collision::collider(shape, solid);
                    }
                    if material == "Bark" {
                        model.wood = Timber::with_crown(solid);
                        let lowest = |mesh: &Mesh| -> Vec<Vec3> { mesh.triangles().into_iter().flatten().filter(|t| t.vertices.iter().any(|p| p.y < collision::TRUNK_TOP)).flat_map(|t| t.vertices).collect() };
                        let corners = lowest(mesh);
                        model.ends_below = foot.is_some();
                        model.tips = foot.as_ref().map_or_else(|| roots::tips(&corners), |foot| roots::rim(&corners, foot));
                        model.tops = if under {
                            let far = roots::limit(&corners);
                            roots::along_edges(&corners).filter(|p| p.y < 0.25 && p.xz().length() > far).collect()
                        } else {
                            roots::tops(&corners)
                        };
                        model.low = Arc::new(if model.tips.is_empty() { vec![] } else { lowest(solid) });
                    }
                    model.upright &= material != "Rock";
                }
                if level >= 2 {
                    let Some(plain) = Plain::of(mesh) else {
                        error!("{name} is not made as it should be");
                        continue;
                    };
                    model.reach = plain.at.iter().map(|p| p.length()).fold(model.reach, f32::max);
                    model.far[level - 2] = Some(plain);
                    model.paint = paint.clone();
                }
                model.levels[level].push((handle, paint));
            }
            kind.push(model);
        }
        if kind.is_empty() {
            error!("nothing in growing.glb is called {}", rule.kind);
        }
        all.push(kind);
    }
    info!("the roots of all shapes laid in {:.0} ms", digging.as_secs_f32() * 1000.0);
    growing.models = Arc::new(all);
}

/// From afar a trunk is in the mesh of the leaves, and in some kinds it still says where on the bark each point is: metres
/// around and up. The paint of leaves takes that for the petals of a flower, and the redwoods stood there nearly black (31
/// December). Without it they are painted as in a heap, which never had it.
fn bark_among_leaves(mesh: &Mesh) -> bool {
    matches!(mesh.attribute(Mesh::ATTRIBUTE_UV_0), Some(VertexAttributeValues::Float32x2(uv)) if uv.iter().any(|uv| uv[0] < 18.0 && uv[1] > 1.9))
}

impl Plain {
    fn of(mesh: &Mesh) -> Option<Self> {
        let list = |a| Some(mesh.attribute(a)?.as_float3()?.iter().map(|v| Vec3::from(*v)).collect::<Vec<_>>());
        let color = match mesh.attribute(Mesh::ATTRIBUTE_COLOR)? {
            VertexAttributeValues::Float32x4(c) => c.clone(),
            VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| c.map(|v| v as f32 / 65535.0)).collect(),
            VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| c.map(|v| v as f32 / 255.0)).collect(),
            _ => return None,
        };
        Some(Self { at: list(Mesh::ATTRIBUTE_POSITION)?, up: list(Mesh::ATTRIBUTE_NORMAL)?, color, faces: mesh.indices()?.iter().map(|i| i as u32).collect() })
    }
}

/// Which level is right this far off, for something so large.
fn level(away: f32, ends: [f32; 2], was: Option<usize>) -> usize {
    // It changes a little later than it would have been made, or it flickers.
    let slack = |k: usize| match was {
        Some(l) if l <= k => 1.12,
        Some(_) => 0.95,
        None => 1.0,
    };
    (0..2).find(|&k| away < ends[k] * slack(k)).unwrap_or(2)
}

/// Which shapes must stand there, a bit for each, for one who comes as near as `near` and gets as far off as `far`. They fade
/// over a short stretch on either side of the line (`TREES` in soft.rs); what stands goes later than it came.
fn shapes(near: f32, far: f32, ends: [f32; 2], was: u8) -> u8 {
    let room = |k: usize| if was & (1 << k) != 0 { 0.25 } else { 0.15 };
    let until = |k: usize, end: f32| near < end * (1.0 + room(k));
    let from = |k: usize, start: f32| far > start * (1.0 - room(k));
    until(0, ends[0]) as u8 | ((until(1, ends[1]) && from(1, ends[0])) as u8) << 1 | (from(2, ends[1]) as u8) << 2
}

/// Which shapes have a line close by, a bit for each: they fade, and no others, for what can fade costs more all of the time.
/// `moves` is how far one gets until it is looked at again.
fn fading(away: f32, moves: f32, ends: [f32; 2]) -> u8 {
    let close = |end: f32| (away - end).abs() < end * (super::soft::TREES + 0.01) + 0.5 + moves;
    close(ends[0]) as u8 * 0b011 | close(ends[1]) as u8 * 0b110
}

/// How far off something of this size can still be made out.
fn lost(large: f32) -> f32 {
    large * 260.0
}

/// Where a thing is, from the corner of its square.
fn place(rule: &Rule, model: &Model, s: &Stands) -> Transform {
    let turn = Quat::from_rotation_y(s.turn);
    let lie = if model.upright { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Y, s.up) };
    let deep = rule.sunk * s.size;
    Transform { translation: s.at - Vec3::Y * deep, rotation: lie * turn, scale: Vec3::splat(s.size) }
}

/// Which lots there should be, seen from here.
fn lots(land: &Land, plan: &Plan, raws: &Assets<Raw>, [at, soon]: [Vec3; 2], each: f32, origin: Origin, through: &Through) -> Vec<Lot> {
    let from = |at: Vec3, s: Square| s.away(at, origin).hypot((at.y - 30.0).max(0.0));
    let away = |s: Square| from(at, s).min(from(soon, s));
    // Through a scope the trees of its cone are things of their own as well, as far out as they look near.
    let scoped = |s: Square| {
        let half = s.wide as f32 * 0.5;
        through.looks() && through.holds_ground(origin.here(s.least()) + half, half * 1.42) && through.seems(away(s), true) < each
    };
    let half = plan.size / 2 / FAR;
    let mut all = vec![];
    for x in -half..half {
        for y in -half..half {
            let square = Square { wide: FAR, x, y };
            let fine = land.points(plan, raws, square).is_some();
            if !fine || away(square) > CLUMPS && !scoped(square) {
                all.push(Lot { square, how: How::Specks(fine) });
                continue;
            }
            for part in square.quarters().into_iter().flat_map(|q| q.quarters()) {
                all.push(Lot { square: part, how: if away(part) < each || scoped(part) { How::Each } else { How::Clumps } });
            }
        }
    }
    all.sort_by(|a, b| away(a.square).total_cmp(&away(b.square)));
    all
}

/// Everything on one lot. Knows nothing of the world as it is now, so any thread can do it.
/// What a thing on a square is called: its place in the world, in steps in which `strewn` counts exactly.
fn name_of(least: IVec2, at: Vec3) -> IVec2 {
    least * 256 + (at.xz() * 256.0).round().as_ivec2()
}

/// The ground round it. Past the rim of what is known here it goes on as it lies under the tree.
fn lies(points: &super::tiles::Points, offset: Vec2, wide: f32, steps: usize, s: &Stands) -> u32 {
    let up = s.up.y.max(0.2);
    roots::pack(|by| {
        let p = s.at.xz() + offset + by;
        match p.min_element() >= 0.0 && p.max_element() <= wide {
            true => points.spot(p, wide, steps).high - s.at.y,
            false => -s.up.xz().dot(by) / up,
        }
    })
}

/// How much deeper a trunk without roots has to stand, so that its lower end is under the ground all round, and under what lies a
/// step further out: at the edge of a rock it looked out below. Not more than `DEEPEST`, for there are trees above a cliff.
fn deeper(points: &super::tiles::Points, offset: Vec2, wide: f32, steps: usize, place: &Transform, model: &Model, tag: u32) -> f32 {
    const DEEPEST: f32 = 0.9;
    let out = |tip: &Vec3| {
        let at = place.transform_point(*tip);
        let end = at.y + roots::lift(at - place.translation, tag);
        let away = (at.xz() - place.translation.xz()).normalize_or_zero();
        [0.0, 0.3, 0.6].map(|step| at.xz() + away * step + offset).into_iter().filter(|p| p.min_element() >= 0.0 && p.max_element() <= wide).map(|p| end + 0.15 - points.spot(p, wide, steps).high).fold(0.0, f32::max)
    };
    model.tips.iter().map(out).fold(0.0, f32::max).min(DEEPEST)
}

/// For the list of note 144: whose roots end in the air, as they were made and as they lie now, and how many places of their upper
/// side can be seen; also those of which less than half can. With `under` (note 167) none of those places should be seen at all.
#[cfg(feature = "autotest")]
fn clear_of_the_ground(points: &super::tiles::Points, offset: Vec2, over: Square, steps: usize, least: IVec2, place: &Transform, model: &Model, tag: u32, kind: &str, under: bool) {
    let (mut before, mut after, mut seen) = (f32::MIN, f32::MIN, [0, 0]);
    for (tip, top) in model.tips.iter().map(|t| (t, false)).chain(model.tops.iter().map(|t| (t, true))) {
        let at = place.transform_point(*tip);
        let p = at.xz() + offset;
        if p.min_element() >= 0.0 && p.max_element() <= over.wide as f32 {
            let clear = at.y - points.spot(p, over.wide as f32, steps).high;
            let now = clear + roots::lift(at - place.translation, tag);
            if top {
                // Its upper side should be out of the ground, and it is thicker than 15 cm: what is higher hangs in the air.
                seen = [seen[0] + (now > 0.0) as u32, seen[1] + 1];
                after = after.max(if under { now } else { now - 0.15 });
            } else {
                before = before.max(clear);
                after = after.max(now);
            }
        }
    }
    // Of these every tree is named, for it has to be all of them.
    if under || before.max(after) > 0.05 || seen[0] * 2 < seen[1] {
        println!("ROOTS {kind} {:.1} {:.1} before {before:.2} after {after:.2} seen {} of {}", least.x as f32 + place.translation.x, least.y as f32 + place.translation.z, seen[0], seen[1]);
    }
}

/// For the list of low boughs (note 183): how high the lowest one of 8 cm hangs over the ground right under it, as the tree stands and
/// turned by each eighth; and where that is.
#[cfg(feature = "autotest")]
fn boughs_over_the_ground(points: &super::tiles::Points, offset: Vec2, over: Square, steps: usize, least: IVec2, place: &Transform, model: &Model, kind: &str) {
    let size = place.scale.x;
    let boughs = loop {
        // Nobody draws from this thread, and the others are done in a second or two.
        match model.wood.low_boughs(size, 6.0) {
            Some(boughs) => break boughs,
            None => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    };
    let lowest = |eighth: u32| {
        let turned = Transform { rotation: place.rotation * Quat::from_rotation_y(eighth as f32 * std::f32::consts::FRAC_PI_4), ..*place };
        let over_it = |b: &Vec4| {
            let at = turned.transform_point(b.truncate());
            let p = at.xz() + offset;
            (p.min_element() >= 0.0 && p.max_element() <= over.wide as f32).then(|| (at.y - b.w * size - points.spot(p, over.wide as f32, steps).high, at.xz()))
        };
        boughs.iter().filter_map(over_it).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((99.0, place.translation.xz()))
    };
    let all: Vec<(f32, Vec2)> = (0..8).map(lowest).collect();
    let (at, bough, turns) = (least.as_vec2() + place.translation.xz(), least.as_vec2() + all[0].1, all.iter().map(|a| format!("{:.2}", a.0)).collect::<Vec<_>>().join(" "));
    println!("BOUGH {kind} {:.1} {:.1} size {size:.2} at {:.1} {:.1} turns {turns}", at.x, at.y, bough.x, bough.y);
}

fn grow(lot: Lot, over: Square, land: &Kept, models: &[Vec<Model>], ways: &Ways, felled: &HashSet<IVec2>) -> Grown {
    let began = Instant::now();
    let points = land.points();
    let least = lot.square.least();
    let offset = (least - over.least()).as_vec2();
    let here = strewn(&ways.rules, least, lot.square.wide, |p| {
        let mut spot = points.spot(p + offset, over.wide as f32, ways.plan.patch);
        if ways.plan.kept_free(least.as_vec2() + p) {
            spot.high = f32::MIN;
        }
        // A step off the edge, or a crown would hang into what stands there.
        if ways.own_ground.is_some_and(|half| (least.as_vec2() + p).abs().max_element() < half + 1.0) {
            spot.high = f32::MIN;
        }
        spot
    });
    let mut grown = Grown::default();
    // First which stand where, then the lists in one go at their full size: left to double they stand half empty.
    let mut heaps: HashMap<Handle<Painted>, Vec<(&Plain, Transform, f32)>> = default();
    for s in &here {
        let Some(kind) = models.get(s.rule).filter(|k| !k.is_empty()) else { continue };
        let which = s.own as usize % kind.len();
        let model = &kind[which];
        let name = name_of(least, s.at);
        if felled.contains(&name) {
            continue;
        }
        // Dry rocks do not stand in a stream: `banks.rs` lays wet ones there.
        if !model.upright && ways.plan.streams.iter().any(|w| w.runs(least.as_vec2() + s.at.xz(), 0.5)) {
            continue;
        }
        let mut place = place(&ways.rules[s.rule], model, s);
        let tag = if ways.roots && !model.tips.is_empty() && (lot.how == How::Each || model.ends_below) { lies(&points, offset, over.wide as f32, ways.plan.patch, s) } else { 0 };
        if model.ends_below {
            // Near and far alike, or it would sink when its shape changes.
            place.translation.y -= deeper(&points, offset, over.wide as f32, ways.plan.patch, &place, model, tag);
        }
        if lot.how == How::Each {
            #[cfg(feature = "autotest")]
            if std::env::var("MINDTIDE_ROOTS").is_ok() && !model.tips.is_empty() {
                clear_of_the_ground(&points, offset, over, ways.plan.patch, least, &place, model, tag, &ways.rules[s.rule].kind, ways.under);
            }
            #[cfg(feature = "autotest")]
            if std::env::var("MINDTIDE_BOUGHS").is_ok() && !model.bark.is_empty() {
                boughs_over_the_ground(&points, offset, over, ways.plan.patch, least, &place, model, &ways.rules[s.rule].kind);
            }
            grown.ones.push((name, (s.rule, which), place, tag));
            continue;
        }
        // By the square and not by the thing, so that none goes while you look.
        let least_far = if lot.how == How::Clumps { TreesRecipe::default().each } else { CLUMPS };
        if lost(model.reach * s.size) < least_far {
            continue;
        }
        let Some(shape) = &model.far[(lot.how != How::Clumps) as usize] else { continue };
        // No two quite the same green.
        let shade = if model.upright { 0.82 + (s.own % 1024) as f32 / 1024.0 * 0.36 } else { 1.0 };
        heaps.entry(model.paint.clone()).or_default().push((shape, place, shade));
    }
    for (paint, all) in heaps {
        let (points, faces) = all.iter().fold((0, 0), |(p, f), (shape, ..)| (p + shape.at.len(), f + shape.faces.len()));
        let mut heap = Plain { at: Vec::with_capacity(points), up: Vec::with_capacity(points), color: Vec::with_capacity(points), faces: Vec::with_capacity(faces) };
        for (shape, place, shade) in all {
            let first = heap.at.len() as u32;
            heap.at.extend(shape.at.iter().map(|p| place.transform_point(*p)));
            heap.up.extend(shape.up.iter().map(|n| place.rotation * *n));
            heap.color.extend(shape.color.iter().map(|c| [c[0] * shade, c[1] * shade, c[2] * shade, c[3]]));
            heap.faces.extend(shape.faces.iter().map(|f| f + first));
        }
        grown.points += heap.at.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, heap.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, heap.up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, heap.color)
            .with_inserted_indices(Indices::U32(heap.faces));
        let size = mesh.get_aabb();
        grown.bytes += super::waiting::bytes(&mesh);
        grown.heaps.push((paint, mesh, size));
    }
    (grown.took, grown.done) = (began.elapsed().as_secs_f32(), Some(Instant::now()));
    grown
}

/// The things near by know where they are; before any new ones are put up, or those would be moved twice.
fn move_along(mut growing: ResMut<Growing>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        let growing = &mut *growing;
        growing.lots.values_mut().chain(growing.old.values_mut()).flat_map(|m| &mut m.ones).for_each(|one| one.at.translation -= off);
    }
}

/// The ground rises or sinks under them by hand: they go along until they are grown anew.
fn lift(mut growing: ResMut<Growing>, origin: Res<Origin>, mut moved: MessageReader<super::tiles::brush::Moved>, mut drawn: Query<&mut Transform>) {
    let off = origin.here(IVec2::ZERO);
    for m in moved.read() {
        let growing = &mut *growing;
        for one in growing.lots.values_mut().chain(growing.old.values_mut()).flat_map(|m| &mut m.ones) {
            let Some((by, _)) = m.at(one.at.translation.xz() - off) else { continue };
            one.at.translation.y += by;
            for part in one.parts.iter().map(|p| &p.1).chain(&one.solid).chain(&one.crown) {
                if let Ok(mut at) = drawn.get_mut(*part) {
                    at.translation.y += by;
                }
            }
        }
    }
}

/// Have grown what is missing, nearest first, put it up when it is ready, and take away what it replaces.
fn stand(
    mut commands: Commands,
    mut growing: ResMut<Growing>,
    origin: Res<Origin>,
    land: Res<Land>,
    (area, through, state, reach, way, switches): (Res<CurrentArea>, Res<Through>, Option<Res<State<AppState>>>, Res<Reach>, Res<Way>, Res<Switches>),
    player: Query<&Motion>,
    plans: Res<Assets<Plan>>,
    raws: Res<Assets<Raw>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut behind: ResMut<Behind>,
    mut tally: Local<Tally>,
    mut touched: Local<(u32, Option<Instant>)>,
    mut came: MessageReader<AssetEvent<Raw>>,
) {
    let _watch = super::survey::watch("stand");
    // Ground that has come, was changed or is gone.
    let came = came.read().count() > 0;
    let Some(plan) = plans.get(&land.plan) else { return };
    let growing = &mut *growing;
    if growing.models.is_empty() {
        behind.0 = true;
        return;
    }
    let at = eye(&area, &player);
    let now = Rest { at, soon: at + (way.soon - way.at), each: reach.each(), origin: *origin, touches: land.touches, tiles: land.tiles_known() };
    if !came && !through.looks() && growing.rest.is_some_and(|rest| rest.holds(&now)) {
        return;
    }
    let ways = growing.ways.get_or_insert_with(|| Arc::new(Ways { rules: area.def.strewn.clone(), plan: plan.clone(), own_ground: area.def.own_ground, roots: switches.on("roots_follow"), under: switches.on("roots_under") })).clone();
    let wanted = lots(&land, plan, &raws, [at, now.soon], now.each, *origin, &through);
    if touched.0 != land.touches {
        *touched = (land.touches, (land.touches > 0).then(Instant::now));
        let under = |lot: &Lot| land.touched.iter().any(|s| s.overlaps(lot.square));
        growing.coming.retain(|lot, _| !under(lot));
        for (lot, made) in growing.lots.extract_if(|lot, _| under(lot)) {
            // Changed twice before the first was done: the older ones still stand.
            if let Some(mut twice) = growing.old.insert(lot, made) {
                twice.clear(&mut commands);
            }
        }
    }
    let began = Instant::now();
    if growing.lots.is_empty() && growing.coming.is_empty() {
        *tally = Tally { began: Some(began), ..default() };
    }
    let one_thread = *ONE_THREAD;
    let unseen = super::tiles::unseen(&state);
    let (at_once, most) = if unseen { (AT_ONCE * MORE_UNSEEN, HANDED * MORE_UNSEEN) } else { (AT_ONCE, HANDED) };
    let mut handed = 0;
    // All of these are wanted, and go to the card one after the other: it is enough to begin no more than there is room for.
    let held = growing.coming.values().map(|c| if let Coming::Ready(grown) = c { grown.bytes } else { 0 }).sum();
    growing.waiting.count(held, growing.coming.values().filter(|c| matches!(c, Coming::Growing(_))).count());
    growing.waiting.tell("trees");
    let mut late: Vec<Lot> = vec![];
    for lot in &wanted {
        if growing.lots.contains_key(lot) {
            continue;
        }
        let ready = match growing.coming.remove(lot) {
            Some(Coming::Ready(grown)) => Some(grown),
            Some(Coming::Growing(mut task)) => {
                let grown = check_ready(&mut task);
                if grown.is_none() {
                    growing.coming.insert(*lot, Coming::Growing(task));
                }
                grown
            }
            None if if one_thread { began.elapsed().as_secs_f32() > PER_FRAME } else { growing.coming.len() >= at_once || !growing.waiting.room() } => None,
            None => {
                // Far off the ground is only known roughly, by larger squares.
                let from = [lot.square.wide, FAR, FAR * 2].into_iter().find_map(|wide| {
                    let over = lot.square.under(wide);
                    Some((over, land.keep(plan, &raws, over)?))
                });
                from.and_then(|(over, kept)| {
                    if one_thread {
                        return Some(grow(*lot, over, &kept, &growing.models, &ways, &growing.felled));
                    }
                    let (lot, models, ways, felled) = (*lot, growing.models.clone(), ways.clone(), growing.felled.clone());
                    let task = if unseen { &*EARLY_HANDS } else { &*HANDS }.spawn(async move { grow(lot, over, &kept, &models, &ways, &felled) });
                    growing.coming.insert(lot, Coming::Growing(task));
                    growing.waiting.coming += 1;
                    None
                })
            }
        };
        let Some(grown) = ready else {
            late.push(*lot);
            continue;
        };
        growing.waiting.came(grown.bytes);
        if !one_thread && handed > 0 && handed + grown.points > most {
            growing.coming.insert(*lot, Coming::Ready(grown));
            late.push(*lot);
            continue;
        }
        handed += grown.points;
        tally.lots += 1;
        tally.work += grown.took;
        tally.longest = tally.longest.max(grown.took);
        tally.waited = tally.waited.max(grown.done.map_or(0.0, |d| d.elapsed().as_secs_f32()));
        let corner = origin.here(lot.square.least());
        let corner = Vec3::new(corner.x, 0.0, corner.y);
        let ones = grown.ones.into_iter().map(|(name, model, place, roots)| One { name, model, at: place.with_translation(place.translation + corner), roots, level: usize::MAX, shapes: 0, fades: 0, lines: (Further(1.0), 1.0), parts: vec![], solid: None, crown: None });
        let mut made = Made { drawn: vec![], ones: ones.collect() };
        for (paint, mesh, size) in grown.heaps {
            let part = commands.spawn(((InArea, Layer::Trees), Name::new("Grove"), FarShade, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_translation(corner), Visibility::default())).id();
            // Or Bevy measures it, twice, while everybody waits.
            if let Some(size) = size {
                commands.entity(part).insert((size, NoAutoAabb));
            }
            made.drawn.push(part);
        }
        growing.lots.insert(*lot, made);
        if let Some(mut old) = growing.old.remove(lot) {
            old.clear(&mut commands);
        }
    }
    if late.is_empty() && !tally.told {
        tally.told = true;
        info!("grove: {} lots stand after {:.1} s; {:.1} s of work, the longest {:.2} s, finished ones waited {:.2} s at most", tally.lots, tally.began.map_or(0.0, |b| b.elapsed().as_secs_f32()), tally.work, tally.longest, tally.waited);
    }
    let keep: HashSet<Lot> = wanted.iter().copied().collect();
    if let Some(bare) = late.iter().filter(|l| !growing.lots.keys().any(|k| k.square.overlaps(l.square))).map(|l| l.square.away(at, *origin)).min_by(f32::total_cmp) {
        super::survey::bare(bare);
        behind.0 = true;
    }
    // Nobody waits for these any more.
    growing.coming.retain(|lot, _| keep.contains(lot));
    growing.lots.retain(|lot, made| {
        // What it gives way to may not be there yet.
        let stays = keep.contains(lot) || late.iter().any(|l| l.square.overlaps(lot.square));
        if !stays {
            made.clear(&mut commands);
        }
        stays
    });
    growing.old.retain(|lot, made| {
        let stays = keep.contains(lot);
        if !stays {
            made.clear(&mut commands);
        }
        stays
    });
    if growing.old.is_empty()
        && let Some(since) = touched.1.take()
    {
        info!("ground brush: trees stood {:.2} s after", since.elapsed().as_secs_f32());
    }
    behind.0 |= late.iter().any(|l| l.square.away(at, *origin) < CLUMPS);
    // What a scope asks for goes when it is put away.
    growing.rest = (late.is_empty() && growing.coming.is_empty() && growing.old.is_empty() && !through.looks()).then_some(now);
}

/// A tree of the scene: it has one shape for all distances, and is hidden instead of made anew.
pub(super) struct Own {
    pub at: Transform,
    pub wood: Timber,
    /// Mesh, paint, and whether that is bark.
    pub parts: Vec<(Entity, Handle<Mesh>, Handle<Painted>, bool)>,
    pub solid: Entity,
    down: bool,
}

/// A level for all distances.
pub(super) const ALL: usize = 9;

impl Own {
    fn gives(&self) -> bool {
        self.wood.foot().is_some_and(|foot| foot * self.at.scale.x < super::felling::STANDS)
    }
}

impl Growing {
    #[cfg(test)]
    pub(super) fn nothing(breaks: bool) -> Self {
        Self { file: default(), models: default(), lots: default(), old: default(), coming: default(), waiting: default(), ways: None, bending: vec![], breaks, gave_way: default(), felled: default(), own: default(), rest: None, unsure: true }
    }

    fn name_of(solid: Entity) -> IVec2 {
        IVec2::new(i32::MAX, solid.index_u32() as i32)
    }

    /// A tree of the scene stands there. False if it is new and more has to be said of it.
    pub(super) fn stands_at(&mut self, solid: Entity, at: Transform) -> bool {
        self.own.get_mut(&Self::name_of(solid)).filter(|o| o.solid == solid).map(|o| o.at = at).is_some()
    }

    pub(super) fn knows(&mut self, solid: Entity, at: Transform, wood: Timber, parts: Vec<(Entity, Handle<Mesh>, Handle<Painted>, bool)>) {
        self.own.insert(Self::name_of(solid), Own { at, wood, parts, solid, down: false });
    }

    /// The finest leaves and the bark of every kind of tree that can break.
    pub(super) fn leaves(&self) -> Vec<(Handle<Mesh>, Handle<Painted>)> {
        let kinds = self.models.iter().flatten().filter(|m| m.wood.foot().is_some());
        kinds.flat_map(|m| m.levels.iter().take(2).flatten().cloned()).collect()
    }

    /// Whether this tree of the scene can break: then `wood` and `trunks` have it.
    pub(super) fn has(&self, solid: Entity) -> bool {
        self.breaks && self.own.get(&Self::name_of(solid)).is_some_and(|o| o.solid == solid && o.gives())
    }

    /// The trunks of the scene's trees that can break and have not.
    fn own_trunks(&self, place: Vec3, reach: f32) -> impl Iterator<Item = (IVec2, Vec4)> + '_ {
        let ones = self.own.iter().filter(move |(name, o)| self.breaks && !self.gave_way.contains(*name) && o.at.translation.distance(place) < reach + 30.0 && o.gives());
        ones.flat_map(move |(name, o)| o.wood.near_trunk(&o.at, place, reach).map(|b| (*name, b)))
    }

    fn near(&self, place: Vec3, reach: f32) -> impl Iterator<Item = (&Model, &One)> + '_ {
        let ones = self.lots.values().flat_map(|m| &m.ones);
        ones.map(|o| (&self.models[o.model.0][o.model.1], o))
            .filter(move |(m, o)| o.at.translation.distance(place) < reach + m.reach * o.at.scale.x && !self.gave_way.contains(&o.name))
    }

    /// The thick wood of what grows round a place, in the world. Where trees break, the boughs of those that can give way.
    pub(super) fn wood(&self, place: Vec3, reach: f32) -> impl Iterator<Item = Vec4> + '_ {
        self.near(place, reach).flat_map(move |(m, o)| {
            let gives = self.breaks && m.gives(o);
            let (all, trunk) = (!gives).then(|| m.wood.near(&o.at, place, reach)).map_or((None, Some(m.wood.near_trunk(&o.at, place, reach))), |all| (Some(all), None));
            all.into_iter().flatten().chain(trunk.into_iter().flatten())
        })
        .chain(self.own_trunks(place, reach).map(|t| t.1))
    }

    /// The trunks round a place that can break, and whose they are.
    pub(super) fn trunks(&self, place: Vec3, reach: f32) -> Vec<(IVec2, Vec4, f32)> {
        let grown = self.near(place, reach).filter(|(m, o)| m.gives(o)).flat_map(|(m, o)| {
            let foot = m.wood.foot().unwrap_or(0.0) * o.at.scale.x;
            m.wood.near_trunk(&o.at, place, reach).map(move |b| (o.name, b, foot))
        });
        let own = self.own_trunks(place, reach).map(|(name, b)| (name, b, self.own.get(&name).and_then(|o| Some(o.wood.foot()? * o.at.scale.x)).unwrap_or(0.0)));
        grown.chain(own).collect()
    }

    /// For the journal: what stands there, how thick, and whether it can break.
    pub(super) fn about(&self, place: Vec3, reach: f32) -> Vec<(Vec3, Option<f32>, bool, usize)> {
        let grown = self.near(place, reach).map(|(m, o)| (o.at.translation, m.wood.foot().map(|f| f * o.at.scale.x), m.gives(o), m.wood.near_trunk(&o.at, place, reach).count()));
        let own = self.own.iter().filter(|(n, o)| !self.gave_way.contains(*n) && o.at.translation.distance(place) < 14.0);
        grown.chain(own.map(|(_, o)| (o.at.translation, o.wood.foot().map(|f| f * o.at.scale.x), o.gives(), o.wood.near_trunk(&o.at, place, reach).count()))).collect()
    }

    pub(super) fn give_way(&mut self, name: IVec2) {
        self.gave_way.insert(name);
    }

    pub(super) fn gave_way(&self, name: IVec2) -> bool {
        self.gave_way.contains(&name)
    }

    pub(super) fn stands_again(&mut self, name: IVec2) {
        self.gave_way.remove(&name);
    }

    /// What is solid of trees that gave way and are not down yet: the ship is not to be held up by it.
    pub(super) fn solid_of_broken(&self) -> impl Iterator<Item = Entity> + '_ {
        // The cove's own never come among `felled`.
        let any = self.gave_way.len() > self.felled.len() + self.own.values().filter(|o| o.down).count();
        let own = self.own.iter().filter(|(name, o)| !o.down && self.gave_way.contains(*name)).map(|(_, o)| o.solid);
        self.lots.values().filter(move |_| any).flat_map(|m| &m.ones).filter(|o| self.gave_way.contains(&o.name)).filter_map(|o| o.solid).chain(own)
    }

    /// Where it stands, its two finest levels (level, mesh, paint, whether that is bark), and whether it has needles.
    pub(super) fn shapes_of(&self, name: IVec2) -> Option<(Transform, Vec<(usize, Handle<Mesh>, Handle<Painted>, bool)>, bool)> {
        if let Some(own) = self.own.get(&name) {
            return Some((own.at, own.parts.iter().map(|(_, mesh, paint, bark)| (ALL, mesh.clone(), paint.clone(), *bark)).collect(), true));
        }
        let one = self.lots.values().flat_map(|m| &m.ones).find(|o| o.name == name)?;
        let model = &self.models[one.model.0][one.model.1];
        let parts = (0..2).flat_map(|k| model.levels[k].iter().map(move |(mesh, paint)| (k, mesh.clone(), paint.clone(), model.bark.contains(&mesh.id())))).collect();
        Some((one.at, parts, model.needles))
    }

    /// How the ground lies round it, for what is left of it.
    pub(super) fn roots_of(&self, name: IVec2) -> u32 {
        self.lots.values().flat_map(|m| &m.ones).find(|o| o.name == name).map_or(0, |o| o.roots)
    }

    /// It is gone from its square at once, and from every square that is made from now on; nothing else is made anew.
    pub(super) fn fell(&mut self, name: IVec2, commands: &mut Commands) {
        self.gave_way.insert(name);
        if let Some(own) = self.own.get_mut(&name) {
            own.down = true;
            own.parts.iter().for_each(|p| _ = commands.entity(p.0).insert(Visibility::Hidden));
            commands.entity(own.solid).insert(ColliderDisabled);
            return;
        }
        Arc::make_mut(&mut self.felled).insert(name);
        self.rest = None;
        // What another thread is at may have it still.
        self.coming.retain(|lot, _| !lot.holds(name));
        for made in self.lots.values_mut().chain(self.old.values_mut()) {
            for one in made.ones.extract_if(.., |o| o.name == name) {
                one.parts.into_iter().map(|p| p.1).chain(one.solid).chain(one.crown).for_each(|e| commands.entity(e).despawn());
            }
        }
    }

    /// All of them stand again. Their squares are grown anew, and stay as they are until then. Says how many were down.
    pub(super) fn grow_again(&mut self, commands: &mut Commands) -> usize {
        let felled = std::mem::take(&mut self.felled);
        self.gave_way.clear();
        self.rest = None;
        let had = |lot: &Lot| felled.iter().any(|name| lot.holds(*name));
        self.coming.retain(|lot, _| !had(lot));
        for (lot, made) in self.lots.extract_if(|lot, _| had(lot)) {
            if let Some(mut twice) = self.old.insert(lot, made) {
                twice.clear(commands);
            }
        }
        let mut own = 0;
        for tree in self.own.values_mut().filter(|o| o.down) {
            tree.down = false;
            own += 1;
            tree.parts.iter().for_each(|p| _ = commands.entity(p.0).insert(Visibility::Inherited));
            commands.entity(tree.solid).remove::<ColliderDisabled>();
        }
        felled.len() + own
    }
}

impl Lot {
    fn holds(&self, name: IVec2) -> bool {
        let (least, wide) = (self.square.least() * 256, self.square.wide * 256);
        (name - least).min_element() >= 0 && (name - least).max_element() <= wide
    }
}

impl Model {
    /// Thin enough at its foot to break.
    fn gives(&self, one: &One) -> bool {
        self.wood.foot().is_some_and(|foot| foot * one.at.scale.x < super::felling::STANDS)
    }
}

/// The near ones: how finely each is drawn, and whether it is solid.
fn step(mut commands: Commands, mut growing: ResMut<Growing>, area: Res<CurrentArea>, player: Query<&Motion>, through: Res<Through>, (reach, way, state, switches): (Res<Reach>, Res<Way>, Option<Res<State<AppState>>>, Option<Res<Switches>>), mut turn: Local<usize>, (mut made_for, mut stood): (Local<Option<(bool, TreesRecipe)>>, Local<Vec3>)) {
    let _watch = super::survey::watch("step");
    let boughs = switches.is_some_and(|s| s.on("boughs_hold"));
    let at = eye(&area, &player);
    // Before anybody sees it all of them fade: so the shader for that is there when the first tree needs it.
    let unseen = super::tiles::unseen(&state);
    let Growing { models, lots, bending, .. } = &mut *growing;
    bending.retain_mut(|(solid, task)| match check_ready(task) {
        Some(shape) => {
            // It may be gone since.
            if let Ok(mut solid) = commands.get_entity(*solid) {
                solid.try_insert(shape);
            }
            false
        }
        None => true,
    });
    *turn = turn.wrapping_add(1);
    // One looks through a scope or came out of a portal: none can wait for its turn.
    let at_once = through.is_changed() || stood.distance(way.at) > LEAP;
    *stood = way.at;
    // Details going further by themselves moves the lines and no more: what stands there stays.
    let anew = made_for.replace((reach.ready, reach.recipe)) != Some((reach.ready, reach.recipe));
    for (k, one) in lots.values_mut().flat_map(|m| &mut m.ones).enumerate() {
        // Newly made ones now, the rest by turns.
        if anew {
            one.parts.drain(..).for_each(|p| commands.entity(p.1).despawn());
            (one.level, one.shapes, one.fades) = (usize::MAX, 0, 0);
        }
        if one.level != usize::MAX && !(k + *turn).is_multiple_of(8) && !at_once {
            continue;
        }
        let model = &models[one.model.0][one.model.1];
        let large = model.reach * one.at.scale.x;
        let away = one.at.translation.distance(at);
        let was = (one.level != usize::MAX).then_some(one.level);
        let held = through.holds(one.at.translation + Vec3::Y * large * 0.5, large * 0.6);
        let ends = reach.ends(large);
        // For the measuring flight: a finer shape that comes when its line is long crossed.
        let seen_from = way.at.distance(one.at.translation);
        let late = |new: u8, lines: [f32; 2]| (0..2).filter(|k| new & (1 << k) != 0 && seen_from < lines[*k]).for_each(|k| super::survey::late(lines[k] - seen_from));
        if reach.ready {
            let (near, far) = way.off(one.at.translation);
            let (near, far) = (through.seems(near, held), through.seems(far, held));
            // Newly made, it has none yet.
            let further = its_lines((one.level != usize::MAX).then_some(one.lines.0), reach.further, ends, near, far);
            let real = ends.map(|end| further.at(end));
            let now = shapes(near, far, real, one.shapes);
            let made = now != one.shapes;
            let lines = (further, 1.0 / through.seems(1.0, held));
            let moved = lines != one.lines;
            one.lines = lines;
            let fade = |now: bool| Fades { now, further: lines.0, nearer: lines.1 };
            if made {
                late(now & !one.shapes, real);
                one.parts.retain(|(k, part)| {
                    let stays = now & (1 << k) != 0;
                    if !stays {
                        commands.entity(*part).despawn();
                    }
                    stays
                });
                let lines = [0.0, ends[0], ends[1], 10_000.0];
                for k in (0..3).filter(|k| now & !one.shapes & (1 << k) != 0) {
                    // `soft.rs` makes a stretch of each line, and moves it as far out as details go.
                    let seen = VisibilityRange::abrupt(lines[k], lines[k + 1]);
                    for (mesh, paint) in &model.levels[k] {
                        let mut part = commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), MeshTag::new(one.roots), one.at, Visibility::default(), seen.clone(), fade(false)));
                        match k {
                            0 => _ = part.insert(NotShadowCaster),
                            1 => (),
                            _ => _ = part.insert(FarShade),
                        }
                        one.parts.push((k as u8, part.id()));
                    }
                    if k == 0 {
                        for (mesh, paint) in &model.levels[1] {
                            one.parts.push((0, commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), MeshTag::new(one.roots), one.at, seen.clone(), fade(false), SHADOW_ONLY)).id()));
                        }
                    }
                }
                one.shapes = now;
            }
            // It is looked at every eighth picture.
            let slides = if reach.further != reach.goal { LINES_MOVE * 3.0 } else { 0.0 };
            let fades = fading(seen_from, way.vel.length() * 0.1 + slides, real);
            let fades = if held || unseen { 0b111 } else { fades };
            if made || moved || fades != one.fades {
                for (k, part) in one.parts.iter().filter(|(k, _)| made || moved || (fades ^ one.fades) & (1 << k) != 0) {
                    commands.entity(*part).insert(fade(fades & (1 << k) != 0));
                }
                one.fades = fades;
            }
            one.level = 0;
        }
        let now = if reach.ready { one.level } else { level(through.seems(away, held), ends, was) };
        // Its shadow is as far off as ever.
        let far_shade = now < 2 && level(away, ends, None) == 2;
        if now != one.level {
            late(if now < 2 && !reach.ready { 1 << now } else { 0 }, ends.map(|end| end.min(reach.recipe.each)));
            one.parts.drain(..).for_each(|p| commands.entity(p.1).despawn());
            for (mesh, paint) in &model.levels[now] {
                let mut part = commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), MeshTag::new(one.roots), one.at, Visibility::default()));
                match now {
                    0 => _ = part.insert(NotShadowCaster),
                    1 if !far_shade => (),
                    _ => _ = part.insert(FarShade),
                }
                one.parts.push((now as u8, part.id()));
            }
            // The finest throw the shadow of the next: it is drawn once more for that,
            // and nobody counts the leaves of a shadow.
            if now == 0 && !far_shade {
                for (mesh, paint) in &model.levels[1] {
                    one.parts.push((0, commands.spawn(((InArea, Layer::Trees), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), MeshTag::new(one.roots), one.at, SHADOW_ONLY)).id()));
                }
            }
            one.level = now;
        }
        // By the ground plan: on top of a redwood its foot is forty metres off.
        let beside = (one.at.translation - at).xz().length();
        if one.crown.is_none() && beside < CROWNS && large > 0.3 && boughs && let Some(shape) = model.wood.crown() {
            // Blows, shots and what is thrown meet it as well; whoever asks for DEFAULT alone does not know of it.
            let layers = CollisionLayers::new(BOUGH, LayerMask::ALL);
            one.crown = Some(commands.spawn(((InArea, Layer::Trees), Name::new("Boughs"), RigidBody::Static, layers, shape.clone(), one.at)).id());
        } else if (beside > CROWNS * 1.3 || !boughs) && let Some(crown) = one.crown.take() {
            commands.entity(crown).despawn();
        }
        // What you would step over is not in the way.
        if away < SOLID && one.solid.is_none() && large > 0.3 {
            one.solid = model.solid.clone().map(|c| commands.spawn(((InArea, Layer::Trees), RigidBody::Static, CollisionLayers::new(LayerMask::DEFAULT | TRUNK, LayerMask::ALL), c, one.at)).id());
            // On a slope its own shape follows; until that is worked out, elsewhere, the one for level ground stands there.
            if let Some(solid) = one.solid.filter(|_| roots::leans(one.roots)) {
                let (low, at, tag) = (model.low.clone(), one.at, one.roots);
                bending.push((solid, HANDS.spawn(async move {
                    let faces = (0..low.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
                    Collider::trimesh(roots::bent(&low, &at, tag), faces)
                })));
            }
        } else if away > SOLID * 1.3
            && let Some(solid) = one.solid.take()
        {
            commands.entity(solid).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The programs for both ways to draw a tree are asked for while nobody sees it, once for each paint and shape.
    #[test]
    fn a_trunk_among_leaves_is_told_from_leaves() {
        let with = |uv: Vec<[f32; 2]>| Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        // A redwood's trunk goes up to 45 m; needles on cards lie beyond 18; a birch says nothing at all.
        assert!(bark_among_leaves(&with(vec![[0.0, -1.3], [4.0, 45.0]])));
        assert!(!bark_among_leaves(&with(vec![[20.0, 0.5], [120.0, 2.5]])));
        assert!(!bark_among_leaves(&with(vec![[0.0, 0.0]; 3])));
        assert!(!bark_among_leaves(&Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())));
    }

    #[test]
    fn all_paints_are_tried_behind_the_curtain_and_gone_when_it_opens() {
        let (painted, meshes) = (Assets::<Painted>::default(), Assets::<Mesh>::default());
        let (bark, leaf) = (painted.reserve_handle(), painted.reserve_handle());
        let part = |paint: &Handle<Painted>| (meshes.reserve_handle(), paint.clone());
        let model = |levels| Model { levels, far: default(), solid: None, low: default(), tips: vec![], ends_below: false, tops: vec![], wood: default(), reach: 1.0, paint: default(), upright: true, bark: vec![], needles: false };
        let models = vec![vec![model([vec![part(&bark), part(&leaf)], vec![part(&bark)], vec![], vec![]]), model([vec![part(&bark)], vec![], vec![], vec![]])]];
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin)).insert_state(AppState::Building);
        app.insert_resource(Reach { ready: true, ..default() });
        app.insert_resource(Growing { file: default(), models: Arc::new(models), lots: default(), old: default(), coming: default(), waiting: default(), ways: None, bending: vec![], breaks: false, gave_way: default(), felled: default(), own: default(), rest: None, unsure: true });
        app.add_systems(Update, try_all);
        let count = |app: &mut App, fades: bool| app.world_mut().query_filtered::<&Fades, With<Trial>>().iter(app.world()).filter(|f| f.now == fades).count();
        app.update();
        app.update();
        assert_eq!((count(&mut app, false), count(&mut app, true)), (3, 3));
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();
        app.update();
        assert_eq!((count(&mut app, false), count(&mut app, true)), (0, 0));
    }

    /// Whoever stands still asks for no lots, and nothing that would change them is slept through.
    #[test]
    fn the_grove_wakes_for_whatever_changes_it() {
        let rest = Rest { at: Vec3::new(3.0, 9.0, 4.0), soon: Vec3::new(3.0, 9.0, 4.0), each: 64.0, origin: Origin(IVec2::ZERO), touches: 2, tiles: 7 };
        let near = Vec3::new(0.4, 0.3, 0.4);
        assert!(rest.holds(&rest) && rest.holds(&Rest { at: rest.at + near, soon: rest.soon + near, ..rest }));
        for other in [
            Rest { at: rest.at + Vec3::X * 1.1, ..rest },
            Rest { at: rest.at + Vec3::Y * 1.1, ..rest },
            // Standing still and off again at once.
            Rest { soon: rest.soon + Vec3::Z * 1.1, ..rest },
            Rest { each: 80.0, ..rest },
            Rest { origin: Origin(IVec2::new(1, 0)), ..rest },
            Rest { touches: 3, ..rest },
            Rest { tiles: 8, ..rest },
        ] {
            assert!(!rest.holds(&other), "{other:?}");
        }
    }

    /// A felled tree is gone from its square and from no other, and stands again when all is mended.
    #[test]
    fn one_tree_goes_and_the_rest_of_its_square_stays() {
        let square = Square { wide: 32, x: -2, y: 1 };
        let least = square.least();
        let names = [Vec3::new(3.25, 5.0, 7.5), Vec3::new(20.0, 5.0, 1.0)].map(|at| name_of(least, at));
        // The same place, seen from the larger square round it.
        let large = square.under(FAR).least();
        assert_eq!(name_of(large, Vec3::new(3.25, 5.0, 7.5) + (least - large).as_vec2().extend(0.0).xzy()), names[0]);
        let one = |name| One { name, model: (0, 0), at: Transform::default(), roots: 0, level: 0, shapes: 0, fades: 0, lines: (Further(1.0), 1.0), parts: vec![], solid: None, crown: None };
        let lot = Lot { square, how: How::Each };
        let beside = Lot { square: Square { wide: 32, x: -1, y: 1 }, how: How::Each };
        let made = Made { drawn: vec![], ones: names.map(one).into() };
        let mut growing = Growing { file: default(), models: default(), lots: [(lot, made), (beside, Made::default())].into_iter().collect(), old: default(), coming: default(), waiting: default(), ways: None, bending: vec![], breaks: true, gave_way: default(), felled: default(), own: default(), rest: None, unsure: true };
        let mut world = World::new();
        let rest = Some(Rest { at: Vec3::ZERO, soon: Vec3::ZERO, each: 64.0, origin: default(), touches: 0, tiles: 4 });
        growing.rest = rest;
        growing.fell(names[0], &mut world.commands());
        assert!(growing.rest.is_none());
        growing.rest = rest;
        assert_eq!(growing.lots[&lot].ones.iter().map(|o| o.name).collect::<Vec<_>>(), [names[1]]);
        assert!(growing.felled.contains(&names[0]) && growing.gave_way(names[0]) && growing.lots.len() == 2);
        assert_eq!(growing.grow_again(&mut world.commands()), 1);
        assert!(growing.rest.is_none(), "nobody would grow them");
        // The square waits among the old ones until it is grown anew; the one beside it is left alone.
        assert!(growing.lots.contains_key(&beside) && !growing.lots.contains_key(&lot) && growing.old.contains_key(&lot) && growing.felled.is_empty());
    }

    #[test]
    fn on_every_machine_a_line_is_soft_when_it_is_crossed() {
        for further in [1.0, 2.5] {
            let reach = Reach { further: Further(further), ready: true, ..default() };
            for large in [0.4, 4.0, 7.0, 40.0] {
                let ends = reach.ends(large).map(|e| reach.further.at(e));
                // Wherever two shapes are drawn, both fade; and there it is a thing of its own.
                for away in (0..2000).map(|i| i as f32 * 0.1) {
                    let now = fading(away, 0.0, ends);
                    for k in 0..2 {
                        assert!((away - ends[k]).abs() > ends[k] * crate::world::soft::TREES || now >> k & 0b11 == 0b11, "{large} m large, {away} m off");
                    }
                }
                assert!(ends[1] * 1.1 < reach.each());
            }
        }
        let tall = Reach { ready: true, ..default() };
        assert_eq!((tall.ends(4.0), tall.ends(40.0)), ([11.0, 38.0], [26.0, 64.0]));
    }

    #[test]
    fn only_who_moves_looks_ahead() {
        // Round the ship's stern in 0.8 s, 12 m from her, and she hangs still.
        let mut way = Way::default();
        for i in 0..200 {
            let at = Vec3::new((i as f32 * 0.031).cos(), 0.2, (i as f32 * 0.031).sin()) * 12.0;
            way.go(at, Vec3::ZERO, 0.004, 1.5);
            assert_eq!(way.soon, at);
        }
        // At 60 m a second, moved 64 times a second and drawn 250 times: no still picture and no leap in it.
        let mut way = Way::default();
        for i in 0..500 {
            let body = Vec3::X * 60.0 * ((i as f32 * 0.004 * 64.0).floor() / 64.0);
            way.go(body, body, 0.004, 1.5);
            assert!(i < 250 || (way.vel.x - 60.0).abs() < 6.0, "{i}: {}", way.vel);
        }
        // Put somewhere else, nobody flies there.
        way.go(Vec3::Y * 900.0, Vec3::Y * 900.0, 0.016, 1.5);
        assert_eq!(way.vel, Vec3::ZERO);
    }

    #[test]
    fn a_shape_is_there_before_it_is_seen_and_there_is_never_none() {
        let reach = Reach { further: Further(2.5), ..default() };
        for large in [0.4, 4.0, 7.0, 40.0] {
            let ends = reach.ends(large).map(|e| reach.further.at(e));
            let mut was = 0;
            for away in (0..2400).map(|i| 240.0 - i as f32 * 0.1).chain((0..2400).map(|i| i as f32 * 0.1)) {
                was = shapes(away, away, ends, was);
                // Drawn from here to there, with the soft stretch at either end.
                let drawn = [(0.0, ends[0] * 1.1), (ends[0] * 0.9, ends[1] * 1.1), (ends[1] * 0.9, 1e6)];
                for (k, (from, to)) in drawn.into_iter().enumerate() {
                    assert!(!(from..to).contains(&away) || was & (1 << k) != 0, "{large} m large, {away} m off: shape {k} is missing, there are {was:b}");
                }
            }
        }
        // At 60 m a second towards it, the fine shape stands a second and more ahead.
        let way = Way { at: Vec3::ZERO, soon: Vec3::X * 90.0, vel: Vec3::X * 60.0, ..default() };
        let (near, far) = way.off(Vec3::new(110.0, 0.0, 5.0));
        assert!(near < 21.0 && far > 109.0);
        assert!(shapes(near, far, reach.ends(7.0).map(|e| reach.further.at(e)), 0) & 1 != 0);
    }

    /// Note 160: trees went out and came back when the distances changed by themselves, when the rifle went up and when one
    /// came out of a portal. Whatever happens, in every picture each tree has a shape where the eye is.
    #[test]
    fn no_tree_is_ever_without_a_shape() {
        fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
            let path = format!("{}/assets/areas/twinmoon_cove/{name}", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        }
        let (def, layout): (_, crate::area::Layout) = (read("area.json"), read("layout.json"));
        let spawn = *layout.spawns.values().next().unwrap();
        let area = CurrentArea { id: "twinmoon_cove".into(), def, layout, spawn, tune: default(), recipes: default(), lamp_map: default() };
        let (painted, meshes) = (Assets::<Painted>::default(), Assets::<Mesh>::default());
        let part = || vec![(meshes.reserve_handle(), painted.reserve_handle())];
        let model = |reach| Model { levels: [part(), part(), part(), vec![]], far: default(), solid: None, low: default(), tips: vec![], ends_below: false, tops: vec![], wood: default(), reach, paint: default(), upright: true, bark: vec![], needles: false };
        let mut growing = Growing::nothing(false);
        growing.models = Arc::new(vec![vec![model(2.0), model(7.0), model(20.0)]]);
        // A fan of them, as far as single trees go at the widest, and some as far as a scope brings near.
        let mut ones = vec![];
        for (n, off) in (1..60).map(|i| i as f32 * 2.3).chain((1..30).map(|i| 140.0 + i as f32 * 25.0)).enumerate() {
            for side in -9..=9 {
                let way = Quat::from_rotation_y(side as f32 * 0.035) * Vec3::NEG_Z;
                let at = Transform::from_translation(way * off);
                ones.push(One { name: IVec2::new(n as i32, side), model: (0, (n + side.unsigned_abs() as usize) % 3), at, roots: 0, level: usize::MAX, shapes: 0, fades: 0, lines: (Further(1.0), 1.0), parts: vec![], solid: None, crown: None });
            }
        }
        growing.lots.insert(Lot { square: Square { wide: 32, x: 0, y: 0 }, how: How::Each }, Made { drawn: vec![], ones });

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, bevy::state::app::StatesPlugin)).insert_state(AppState::Playing);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(9)));
        app.add_plugins((crate::world::soft::SoftPlugin, crate::world::through::ThroughPlugin));
        app.insert_resource(Switches::with(&["trees_go_further", "fine_through_scope"])).init_resource::<crate::player::PlayerIntent>();
        app.insert_resource(area).insert_resource(growing).init_resource::<Reach>().init_resource::<Way>().insert_resource(Further(2.5));
        app.add_systems(Update, (read_again, look_ahead, step).chain());
        let me = app.world_mut().spawn(Motion::standing_at(Vec3::ZERO)).id();

        // How many trees at most changed their lines in one picture.
        let most = std::cell::Cell::new(0);
        let lines = |app: &App| app.world().resource::<Growing>().lots.values().flat_map(|m| &m.ones).map(|o| o.lines.0).collect::<Vec<_>>();
        let look = |app: &mut App, pictures: usize, what: &str| {
            for n in 0..pictures {
                let had = lines(app);
                app.update();
                most.set(most.get().max(had.iter().zip(lines(app)).filter(|(a, b)| **a != *b).count()));
                let at = app.world().get::<Motion>(me).unwrap().pos;
                let world = app.world();
                for one in world.resource::<Growing>().lots.values().flat_map(|m| &m.ones) {
                    let off = one.at.translation.distance(at);
                    let there = one.parts.iter().filter(|(_, part)| world.get::<bevy::camera::visibility::RenderLayers>(*part).is_none());
                    let seen = there.filter(|(_, part)| world.get::<VisibilityRange>(*part).is_none_or(|r| r.start_margin.start <= off && off < r.end_margin.end)).count();
                    assert!(seen > 0, "{what}, picture {n}: a tree {off:.0} m off has no shape; there are {:b}", one.shapes);
                }
            }
        };
        look(&mut app, 30, "standing");
        for further in [2.0, 1.0, 2.5] {
            most.set(0);
            app.insert_resource(Further(further));
            look(&mut app, 900, "details go another way");
            // Only those a line is just passing, of 1691.
            assert!((1..80).contains(&most.get()), "{} trees changed in one picture", most.get());
        }
        // However often, and wherever the lines were: few stretches, for the engine keeps each for good.
        assert!(lines(&app).iter().all(|l| ((l.0 / LINE_STEP).round() * LINE_STEP - l.0).abs() < 1e-4));
        app.world_mut().resource_mut::<crate::player::PlayerIntent>().zoom = 1.5;
        look(&mut app, 20, "the rifle goes up");
        for _ in 0..60 {
            app.world_mut().resource_mut::<crate::player::PlayerIntent>().yaw += 0.006;
            look(&mut app, 1, "turning behind the scope");
        }
        app.world_mut().resource_mut::<crate::player::PlayerIntent>().zoom = 1.0;
        look(&mut app, 200, "the rifle goes down");
        *app.world_mut().get_mut::<Motion>(me).unwrap() = Motion::standing_at(Vec3::new(4.0, 0.0, -70.0));
        look(&mut app, 20, "out of a portal");
    }

    #[test]
    fn on_a_slow_machine_nothing_changes() {
        let slow = Reach::default();
        assert!(!slow.ready && slow.each() == 64.0 && slow.ends(4.0) == [11.0, 38.0] && slow.ends(40.0) == [26.0, 93.0]);
        assert_eq!(crate::recipes::from_file::<TreesRecipe>(), TreesRecipe::default());
        let feel = Feel::of_the_file();
        TreesRecipe::default().sliders().iter().for_each(|(name, number)| assert_eq!(feel.came_as(name), Some(**number), "{name} in feel.json"));
    }

    #[test]
    fn levels_do_not_flicker() {
        // At the very edge, whichever it is now it stays.
        let ends = Reach::default().ends(4.0);
        let edge = ends[0];
        assert_eq!(level(edge + 0.5, ends, Some(0)), 0);
        assert_eq!(level(edge - 0.5, ends, Some(1)), 1);
        assert_eq!(level(edge - 0.5, ends, None), 0);
        assert_eq!(level(500.0, ends, Some(0)), 2);
    }

    #[test]
    fn a_small_square_knows_the_large_one_over_it() {
        for (x, y) in [(5, -3), (-1, -1), (0, 7)] {
            let s = Square { wide: 32, x, y };
            let over = s.under(128);
            assert!(over.overlaps(s));
            let from = s.least() - over.least();
            assert!(from.min_element() >= 0 && from.max_element() <= 96, "{from}");
        }
    }
}
