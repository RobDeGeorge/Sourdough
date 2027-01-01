//! Things placed by hand while the game runs, or by a file: a model and a few words each (note: build mode, #115).
//! What stands is one list, name by name. It comes from kora with the news (`src/ui/desktop/build.rs`), which also keeps the
//! last good one beside the game; where nobody has built yet, from `assets/things/placed/<id>.json`. How to place them: `placing.rs`.
//!
//! Nothing in the list can stop the game. What makes no sense is left out by itself, one whose model will not come keeps
//! standing as it was, and `Placed::faults` says why.
//!
//! Models: `assets/things/kit/<name>.glb` (scripts/pieces.py), or what kora handed out (`made://`). The game paints them by the
//! names of their materials. `X_Far` is drawn from some way off instead of `X`, `X_Farther` from further still.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::collision;
use super::day::Now;
use super::lights::{FarShade, SHADOW_ONLY};
use super::origin::Origin;
use super::painted::{Painted, PaintedLight};
use super::tiles::Firm;
use super::tiles::brush::{Moved, Stroke};
use super::yard;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea, SolidDef};
use crate::messages::{ToGame, ToUi};
use crate::player::Player;
use crate::player::motion::{BODY_RADIUS, Motion};
use crate::recipes::{Recipe, read};
use crate::state::AppState;
use crate::switches::assets_folder;

/// More than this in one area is a slip of the pen. As in build.py.
const MOST: usize = 500;
/// A lantern's flame, as the one in the yard.
const LUMENS: f32 = 30_000.0;

/// One of them, as it stands in the file. Anything left out is as here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    /// Its file, without `.glb`.
    pub model: String,
    /// North and east in the world, in metres, as P shows them.
    pub at: [f32; 2],
    /// How high its foot is. Left out: on the ground there.
    pub high: Option<f32>,
    /// Degrees, clockwise from above.
    pub turn: f32,
    pub size: f32,
    pub solid: Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Solid {
    /// One walks through it.
    No,
    /// A smooth shell round each part of it.
    Roughly,
    /// Just as it looks; leaves stop nobody.
    Exactly,
}

impl Default for Thing {
    fn default() -> Self {
        Self { model: String::new(), at: [0.0; 2], high: None, turn: 0.0, size: 1.0, solid: Solid::Exactly }
    }
}

impl Recipe for Thing {
    const NAME: &'static str = "thing";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![(&mut self.turn, -360.0, 360.0), (&mut self.size, 0.05, 20.0)];
        all.extend(self.at.iter_mut().map(|v| (v, -3000.0, 3000.0)));
        all.extend(self.high.iter_mut().map(|v| (v, -200.0, 1000.0)));
        all
    }
}

impl Thing {
    fn pose(&self, foot: f32, origin: &Origin) -> Transform {
        let off = origin.here(IVec2::ZERO);
        Transform::from_xyz(self.at[0] + off.x, foot, self.at[1] + off.y).with_rotation(Quat::from_rotation_y(-self.turn.to_radians())).with_scale(Vec3::splat(self.size))
    }
}

/// Names become file paths.
pub fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Whatever makes sense of a list, and what is wrong with the rest of it.
fn sense(list: &HashMap<String, Value>) -> (HashMap<String, Thing>, HashMap<String, String>) {
    let (mut good, mut faults) = (HashMap::default(), HashMap::default());
    let mut names: Vec<&String> = list.keys().filter(|n| !n.starts_with('_')).collect();
    names.sort();
    for (i, name) in names.into_iter().enumerate() {
        if i >= MOST {
            faults.insert(name.clone(), format!("more than {MOST} things are too many"));
            continue;
        }
        let words = &list[name];
        let (thing, wrong) = read::<Thing>(words);
        // Somewhere it was not meant to be is worse than nowhere.
        let placed = words.get("at").is_some() && !wrong.iter().any(|f| f.starts_with("at "));
        let why = if !plain(name) {
            "a name takes small letters, digits and _".into()
        } else if !placed {
            "nobody says where it stands".into()
        } else if !plain(&thing.model) {
            format!("there can be no model called {:?}", thing.model)
        } else {
            if !wrong.is_empty() {
                faults.insert(name.clone(), wrong.join("; "));
            }
            good.insert(name.clone(), thing);
            continue;
        };
        faults.insert(name.clone(), why);
    }
    (good, faults)
}

/// What should stand here, and how that is going.
#[derive(Resource, Default)]
pub struct Placed {
    /// From kora, for every area somebody has built in.
    areas: HashMap<String, HashMap<String, Value>>,
    /// Where models lie that kora handed out.
    made: HashMap<String, String>,
    /// As it all should be now.
    pub wanted: HashMap<String, Thing>,
    /// Being carried about: it is where the hand is, whatever the list says.
    pub carried: Option<(String, Thing)>,
    /// Changed here a moment ago, and kora does not know yet: what comes from there is older.
    pub busy: Option<String>,
    /// By name, what is wrong.
    pub faults: HashMap<String, String>,
    coming: Vec<Coming>,
    stale: bool,
}

struct Coming {
    name: String,
    path: String,
    file: Handle<Gltf>,
}

impl Placed {
    /// How it should be, the hand before the list.
    pub fn one(&self, name: &str) -> Option<&Thing> {
        self.carried.as_ref().filter(|(n, _)| n == name).map(|(_, t)| t).or_else(|| self.wanted.get(name))
    }

    pub fn coming(&self, name: &str) -> bool {
        self.stale || self.coming.iter().any(|c| c.name == name)
    }

    /// The list is changed here first, so that nobody waits for kora to see it.
    pub fn put(&mut self, name: &str, thing: Option<Thing>) {
        match thing {
            Some(thing) => _ = self.wanted.insert(name.into(), thing),
            None => _ = self.wanted.remove(name),
        }
        self.look_again();
    }

    pub fn look_again(&mut self) {
        self.stale = true;
    }

    /// The file of a model, if there is one.
    pub fn path(&self, model: &str) -> Option<String> {
        if let Some(path) = self.made.get(model) {
            return Some(path.clone());
        }
        let path = format!("things/kit/{model}.glb");
        (plain(model) && assets_folder().join(&path).is_file()).then_some(path)
    }

    /// Everything one can place, by name.
    pub fn kinds(&self) -> Vec<String> {
        let kit = std::fs::read_dir(assets_folder().join("things/kit")).into_iter().flatten().flatten();
        let mut all: Vec<String> = kit.filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".glb")?.to_string())).filter(|n| plain(n)).chain(self.made.keys().cloned()).collect();
        all.sort();
        all.dedup();
        all
    }
}

/// One that stands in the world.
#[derive(Component)]
pub struct Put {
    pub name: String,
    pub thing: Thing,
    path: String,
    /// How high its foot is; nobody knows before the ground there has come.
    foot: Option<f32>,
    /// How far the ground took it along since the hand began.
    raised: f32,
    /// What stops people, as the model has it, and where that is in it.
    shapes: Vec<(Collider, Transform)>,
    /// The same in the world, once nobody is in the way.
    shells: Vec<Entity>,
    /// Triangles, when it is drawn at its finest.
    pub weight: usize,
    /// The box round it, from its foot, at size 1.
    pub reach: [Vec3; 2],
}

impl Put {
    /// How far it reaches from its foot, at size 1: what the grove goes by too.
    fn large(&self) -> f32 {
        self.reach[0].abs().max(self.reach[1].abs()).max_element()
    }

    pub fn solid_now(&self) -> bool {
        !self.shells.is_empty()
    }
}

/// Stops people for the thing it belongs to.
#[derive(Component)]
pub struct Shell(pub Entity);

#[derive(Component)]
struct Flame;

pub struct ThingsPlugin;

impl Plugin for ThingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Placed>()
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, (listen, (go_along.after(super::tiles::brush::paint), sort_out, arrive, settle, harden).chain().in_set(crate::state::Playing)).chain())
            .add_systems(Update, burn.in_set(crate::state::Playing).run_if(resource_exists::<Now>).run_if(any_with_component::<Flame>));
    }
}

/// What the game was shipped with. A file that cannot be read is told of, and nothing stands.
pub(super) fn shipped(area: &str) -> HashMap<String, Value> {
    let path = assets_folder().join("things/placed").join(format!("{area}.json"));
    let Ok(text) = std::fs::read(&path) else { return default() };
    serde_json::from_slice(&text).unwrap_or_else(|err| {
        error!("{}: {err}. Nothing of it stands", path.display());
        default()
    })
}

fn begin(mut all: ResMut<Placed>, area: Res<CurrentArea>) {
    (all.carried, all.coming, all.busy) = (None, vec![], None);
    take(&mut all, &area.id);
}

fn take(all: &mut Placed, area: &str) {
    let (mut good, faults) = match all.areas.get(area) {
        Some(list) => sense(list),
        None => sense(&shipped(area)),
    };
    for (name, why) in &faults {
        warn!("thing {name}: {why}");
    }
    if let Some((name, thing)) = all.busy.as_ref().and_then(|n| all.wanted.get_key_value(n)) {
        good.insert(name.clone(), thing.clone());
    }
    (all.wanted, all.faults, all.stale) = (good, faults, true);
}

fn listen(mut messages: MessageReader<ToGame>, mut all: ResMut<Placed>, area: Option<Res<CurrentArea>>) {
    // Only the last counts: each is the whole.
    let Some(ToGame::Things { areas, made }) = messages.read().filter(|m| matches!(m, ToGame::Things { .. })).last() else { return };
    let here = area.map(|a| a.id.clone()).unwrap_or_default();
    let same = all.areas.get(&here) == areas.get(&here) && all.made == *made;
    (all.areas, all.made) = (areas.clone(), made.clone());
    if !same || all.wanted != sense(all.areas.get(&here).unwrap_or(&default())).0 {
        take(&mut all, &here);
    }
}

/// What stands on land that rises or sinks goes along. When the hand lets go, the new heights go to kora with the stroke, so that
/// one undo takes back both.
fn go_along(
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    mut all: ResMut<Placed>,
    (mut moved, mut strokes): (MessageReader<Moved>, MessageReader<Stroke>),
    mut things: Query<(&mut Put, &mut Transform)>,
    mut shells: Query<&mut Transform, (With<Shell>, Without<Put>)>,
    mut ui: MessageWriter<ToUi>,
) {
    let off = origin.here(IVec2::ZERO);
    for m in moved.read() {
        for (mut put, mut at) in &mut things {
            // By the list: that tells the heights of those that have one.
            if !m.hand && put.thing.high.is_some() {
                continue;
            }
            let (Some(foot), Some((by, now))) = (put.foot, m.at(at.translation.xz() - off)) else { continue };
            // What lies deep under it is in a cave.
            if foot < now - by - 1.5 * put.thing.size.max(1.0) {
                continue;
            }
            // Not a change of the thing itself.
            let put = put.bypass_change_detection();
            (put.foot, put.raised) = (Some(foot + by), put.raised + by);
            at.translation.y = foot + by;
            for shell in &put.shells {
                if let Ok(mut shell) = shells.get_mut(*shell) {
                    shell.translation.y += by;
                }
            }
        }
    }
    for Stroke(name, words) in strokes.read() {
        let mut set = HashMap::from([(name.clone(), words.clone())]);
        for (mut put, _) in &mut things {
            let put = put.bypass_change_detection();
            let raised = std::mem::take(&mut put.raised);
            let Some(high) = put.thing.high.filter(|_| raised.abs() > 0.0005) else { continue };
            put.thing.high = Some(((high + raised) * 1000.0).round() / 1000.0);
            put.foot = put.thing.high;
            if let Some(thing) = all.wanted.get_mut(&put.name) {
                thing.high = put.thing.high;
                set.insert(put.name.clone(), serde_json::to_value(&*thing).unwrap_or_default());
            }
        }
        all.look_again();
        ui.write(ToUi::Shaped { area: area.id.clone(), set: set.into_iter().collect() });
    }
}

/// What is no longer wanted goes, what changed is changed, and what is new is sent for.
fn sort_out(mut commands: Commands, mut all: ResMut<Placed>, assets: Res<AssetServer>, mut standing: Query<(Entity, &mut Put)>) {
    if !all.stale {
        return;
    }
    let all = &mut *all;
    all.stale = false;
    let mut there = HashSet::<String>::default();
    for (entity, mut put) in &mut standing {
        let Some(thing) = all.one(&put.name).cloned() else {
            clear(&mut commands, &mut put);
            commands.entity(entity).despawn();
            continue;
        };
        let same = all.path(&thing.model).is_none_or(|path| path == put.path) && thing.solid == put.thing.solid;
        if same {
            there.insert(put.name.clone());
        }
        if put.thing != thing {
            clear(&mut commands, &mut put);
            // Another model takes its place when it has come; until then the old one does what the new one is told.
            (put.foot, put.thing, put.raised) = (thing.high, thing, 0.0);
        }
    }
    let mut names: Vec<String> = all.wanted.keys().cloned().chain(all.carried.iter().map(|c| c.0.clone())).filter(|n| !there.contains(n)).collect();
    names.sort();
    names.dedup();
    // Held until the end of this, or what is half read would begin anew.
    let _old = std::mem::take(&mut all.coming);
    for name in names {
        let Some(model) = all.one(&name).map(|t| t.model.clone()) else { continue };
        match all.path(&model) {
            Some(path) => {
                let file = assets.load(path.clone());
                all.coming.push(Coming { name, path, file });
            }
            None => _ = all.faults.insert(name, format!("there is no model called {model}")),
        }
    }
}

/// It stops nobody any more.
fn clear(commands: &mut Commands, put: &mut Put) {
    for shell in put.shells.drain(..) {
        commands.entity(shell).despawn();
    }
}

/// Which of the shapes this is, 0 the finest, and whether there is none after it.
fn which(name: &str, all: &HashSet<&str>) -> Shape {
    let (plain, nth) = name.strip_suffix("_Farther").map(|n| (n, 2)).or(name.strip_suffix("_Far").map(|n| (n, 1))).unwrap_or((name, 0));
    let last = nth == 2 || !all.contains(format!("{plain}{}", ["_Far", "_Farther"][nth]).as_str());
    Shape { nth, last, shade: false }
}

/// The paints and the shapes to walk into of every file, kept: the second boulder costs next to nothing.
#[derive(Default)]
struct Ready {
    area: String,
    files: HashMap<String, Handle<Gltf>>,
    paints: HashMap<String, HashMap<AssetId<GltfMaterial>, Handle<Painted>>>,
    shapes: HashMap<(AssetId<Mesh>, bool, bool), Option<Collider>>,
}

/// Set one up once all of it has come: one a frame, so that nobody feels it.
fn arrive(
    mut commands: Commands,
    mut all: ResMut<Placed>,
    mut ready: Local<Ready>,
    (assets, area): (Res<AssetServer>, Res<CurrentArea>),
    standing: Query<(Entity, &Put)>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (meshes, looks, mut painted): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>, ResMut<Assets<Painted>>),
) {
    if all.coming.is_empty() {
        return;
    }
    let lost = |h: &Handle<Gltf>| assets.recursive_dependency_load_state(h).is_failed();
    let Some(i) = all.coming.iter().position(|c| lost(&c.file) || assets.is_loaded_with_dependencies(&c.file)) else { return };
    let Coming { name, path, file } = all.coming.swap_remove(i);
    let Some(thing) = all.one(&name).cloned() else { return };
    let Some(gltf) = gltfs.get(&file).filter(|_| !lost(&file)) else {
        warn!("thing {name}: {path} cannot be read");
        all.faults.insert(name, format!("the model {} cannot be read", thing.model));
        return;
    };
    if ready.area != area.id {
        *ready = Ready { area: area.id.clone(), ..default() };
    }
    ready.files.insert(path.clone(), file.clone());
    let paints = ready.paints.entry(path.clone()).or_insert_with(|| {
        let mut paints = yard::paints(&path, gltf, &assets, &looks, &mut painted, &area);
        // Its colours are no colours: they say where it is wet and mossy. As in places.rs, away from the sea.
        if let Some(paint) = gltf.named_materials.get("Rock_Wet").and_then(|m| paints.get_mut(&m.id())) {
            *paint = painted.add(Painted { base: StandardMaterial { fog_enabled: false, perceptual_roughness: 0.92, ..default() }, extension: PaintedLight::grey_stone(&area) });
        }
        paints
    }).clone();
    let root = commands.spawn(((InArea, Layer::Things), Name::new(format!("Thing_{name}")), Transform::default(), Visibility::Hidden)).id();
    let mut put = Put { name: name.clone(), foot: thing.high, thing, path, raised: 0.0, shapes: vec![], shells: vec![], weight: 0, reach: [Vec3::INFINITY, Vec3::NEG_INFINITY] };
    let names: HashSet<&str> = gltf.nodes.iter().filter_map(|n| nodes.get(n)).map(|n| n.name.as_str()).collect();
    let (mut lit, mut pieces) = (None, 0);
    for (node, place) in all_nodes(gltf, &nodes) {
        let Some(shape) = node.mesh.as_ref().and_then(|m| shapes.get(m)) else { continue };
        let shape_is = which(&node.name, &names);
        for part in &shape.primitives {
            let kind = part.material.as_ref().and_then(|m| gltf.named_materials.iter().find(|(_, its)| *its == m)).map_or("", |(k, _)| k);
            // Whatever came without a paint of ours is plain grey, and not missing.
            let paint = part.material.as_ref().and_then(|m| paints.get(&m.id())).cloned().unwrap_or_else(|| painted.add(super::painted::dressed("", StandardMaterial::default(), &area)));
            // The finest throw the shadow of the next: nobody counts the leaves of a shadow.
            if shape_is.nth == 1 {
                commands.spawn((Shape { shade: true, ..shape_is }, Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), place, SHADOW_ONLY, ChildOf(root)));
            }
            let mut piece = commands.spawn((shape_is, Name::new(node.name.clone()), Mesh3d(part.mesh.clone()), MeshMaterial3d(paint), place, ChildOf(root)));
            match shape_is.nth {
                0 if !shape_is.last => _ = piece.insert(NotShadowCaster),
                2 => _ = piece.insert(FarShade),
                _ => {}
            }
            pieces += 1;
            let Some(mesh) = meshes.get(&part.mesh) else { continue };
            if shape_is.nth > 0 {
                continue;
            }
            put.weight += mesh.indices().map_or(0, |i| i.len() / 3);
            if let Some(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) {
                for p in points {
                    let p = place.transform_point(Vec3::from(*p));
                    put.reach = [put.reach[0].min(p), put.reach[1].max(p)];
                }
            }
            if kind == "Lantern_Glass" {
                lit = Some(place.translation);
            }
            let rough = put.thing.solid == Solid::Roughly;
            if put.thing.solid != Solid::No && !kind.starts_with("Leaf") {
                let shape = ready.shapes.entry((part.mesh.id(), rough, collision::firmly())).or_insert_with(|| collision::collider(rough.then_some(SolidDef::Hull), mesh));
                put.shapes.extend(shape.clone().map(|s| (s, place)));
            }
        }
    }
    if pieces == 0 {
        commands.entity(root).despawn();
        all.faults.insert(name, format!("there is nothing in the model {}", put.thing.model));
        return;
    }
    if let Some(at) = lit {
        commands.spawn((Flame, PointLight { color: Color::linear_rgb(1.0, 0.62, 0.28), intensity: 0.0, range: 14.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at + Vec3::Y * 0.12), ChildOf(root)));
    }
    for (old, _) in standing.iter().filter(|(_, p)| p.name == name) {
        commands.entity(old).queue(|mut old: EntityWorldMut| {
            let shells = old.get_mut::<Put>().map(|mut p| std::mem::take(&mut p.shells)).unwrap_or_default();
            old.world_scope(|world| shells.into_iter().for_each(|s| _ = world.despawn(s)));
            old.despawn();
        });
    }
    all.faults.remove(&name);
    commands.entity(root).insert(put);
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
struct Shape {
    nth: usize,
    last: bool,
    /// Only throws the shadow, for the finest.
    shade: bool,
}

impl Shape {
    /// From where to where it is drawn, for something so large: as the grove does it, and nothing that is too small to be seen.
    fn drawn(self, large: f32) -> [f32; 2] {
        let l = large.min(14.0);
        let ends = [0.0, 5.0 + l * 1.5, 16.0 + l * 5.5];
        let nth = if self.shade { 0 } else { self.nth };
        let gone = (large * 260.0).max(ends[2]);
        [ends[nth], if self.last && !self.shade { gone } else { ends[nth + 1] }]
    }

    fn range(self, large: f32) -> VisibilityRange {
        let [from, to] = self.drawn(large);
        VisibilityRange::abrupt(from, to)
    }
}

/// All that a file holds, and where each part is in it.
fn all_nodes<'a>(gltf: &Gltf, nodes: &'a Assets<GltfNode>) -> Vec<(&'a GltfNode, Transform)> {
    let held: HashSet<AssetId<GltfNode>> = gltf.nodes.iter().filter_map(|n| nodes.get(n)).flat_map(|n| &n.children).map(|c| c.id()).collect();
    let mut todo: Vec<(&GltfNode, Transform)> = gltf.nodes.iter().filter(|n| !held.contains(&n.id())).filter_map(|n| nodes.get(n)).map(|n| (n, n.transform)).collect();
    let mut out = vec![];
    while let Some((node, place)) = todo.pop() {
        todo.extend(node.children.iter().filter_map(|c| nodes.get(c)).map(|c| (c, place * c.transform)));
        out.push((node, place));
    }
    out
}

/// The land itself, not what lies or stands on it.
pub fn is_land(e: Entity, names: &Query<&Name>, parents: &Query<&ChildOf>) -> bool {
    let is = |e: Entity| names.get(e).is_ok_and(|n| n.as_str() == "Ground");
    is(e) || parents.get(e).is_ok_and(|p| is(p.parent()))
}

/// The ground there, and not what lies on it: `None` while nobody knows.
fn ground(at: Vec3, firm: &Firm, space: &SpatialQuery, names: &Query<&Name>, parents: &Query<&ChildOf>) -> Option<f32> {
    if !firm.at(at) {
        return None;
    }
    let from = at.with_y(300.0);
    let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    let land = |e: Entity| is_land(e, names, parents);
    space.cast_ray_predicate(from, Dir3::NEG_Y, 600.0, true, &filter, &land).or_else(|| space.cast_ray(from, Dir3::NEG_Y, 600.0, true, &filter)).map(|h| from.y - h.distance)
}

/// Each to its place.
fn settle(
    origin: Res<Origin>,
    firm: Firm,
    space: SpatialQuery,
    (names, parents): (Query<&Name>, Query<&ChildOf>),
    mut commands: Commands,
    mut things: Query<(&mut Put, &mut Transform, &mut Visibility, &Children)>,
    shapes: Query<&Shape>,
) {
    // Most frames nothing was changed, and then this is one look at each that has no ground yet.
    for (mut put, mut at, mut shown, parts) in &mut things {
        let fresh = put.is_changed();
        if put.foot.is_none() {
            let here = put.thing.pose(0.0, &origin).translation;
            let Some(foot) = ground(here, &firm, &space, &names, &parents) else { continue };
            put.foot = Some(foot);
        } else if !fresh {
            continue;
        }
        let to = put.thing.pose(put.foot.unwrap_or(0.0), &origin);
        if at.scale != to.scale || *shown == Visibility::Hidden {
            let large = put.large() * put.thing.size;
            for part in parts {
                if let Ok(shape) = shapes.get(*part) {
                    commands.entity(*part).insert(shape.range(large));
                }
            }
        }
        at.set_if_neq(to);
        shown.set_if_neq(Visibility::Inherited);
    }
}

/// Is somebody whose middle is here in the way of it? In it, or so near its walls that they would be caught.
fn in_the_way(shape: &Collider, at: &Transform, body: Vec3) -> bool {
    let mut shape = shape.clone();
    shape.set_scale(at.scale, 8);
    [-0.5, 0.0, 0.5].into_iter().any(|up| {
        let p = body + Vec3::Y * up;
        let near = shape.distance_to_point(at.translation, at.rotation, p, true) < BODY_RADIUS + 0.06;
        // Walls on every side: inside, even if none is near.
        near || [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y].into_iter().all(|way| shape.cast_ray(at.translation, at.rotation, p, way, 100.0, true).is_some())
    })
}

/// It stops people from now on, but not before they are out of it: nobody gets stuck in what was put round them.
fn harden(mut commands: Commands, all: Res<Placed>, player: Query<&Motion, With<Player>>, mut things: Query<(Entity, &mut Put, &Transform)>) {
    let body = player.single().ok().map(|m| m.pos);
    let mut some = 12;
    for (entity, mut put, at) in &mut things {
        let carried = all.carried.as_ref().is_some_and(|(n, _)| *n == put.name);
        if some == 0 || !put.shells.is_empty() || put.shapes.is_empty() || put.foot.is_none() || carried {
            continue;
        }
        if at.translation.y != put.foot.unwrap_or(f32::NAN) {
            continue;
        }
        let places: Vec<Transform> = put.shapes.iter().map(|(_, p)| *at * *p).collect();
        if body.is_some_and(|b| b.distance(at.translation) < 80.0 && put.shapes.iter().zip(&places).any(|((s, _), at)| in_the_way(s, at, b))) {
            continue;
        }
        some -= 1;
        let shells = put.shapes.iter().zip(places).map(|((shape, _), at)| commands.spawn(((InArea, Layer::Things), Shell(entity), Name::new("Thing_Shell"), RigidBody::Static, shape.clone(), at)).id()).collect();
        // Not a change of the thing itself.
        put.bypass_change_detection().shells = shells;
    }
}

fn burn(now: Res<Now>, mut flames: Query<&mut PointLight, With<Flame>>) {
    for mut flame in &mut flames {
        let to = LUMENS * now.camp_fire();
        if (flame.intensity - to).abs() > 50.0 || to == 0.0 && flame.intensity != 0.0 {
            flame.intensity = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> HashMap<String, Value> {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn nonsense_is_left_out_and_the_rest_stands() {
        let (good, faults) = sense(&list(
            r#"{"_about": "words", "a": {"model": "boulder", "at": [1, 2], "size": 1.5}, "b": {"model": "boulder"}, "c": {"model": "../x", "at": [1, 2]},
                "d": {"model": "pine", "at": [1, "far"]}, "e": 7, "f": {"model": "pine", "at": [3, 4], "size": 900, "colour": "red"}, "No Name": {"model": "pine", "at": [1, 2]}}"#,
        ));
        let mut names: Vec<_> = good.keys().map(String::as_str).collect();
        names.sort();
        assert_eq!(names, ["a", "f"]);
        assert_eq!((good["a"].size, good["a"].high, good["a"].solid), (1.5, None, Solid::Exactly));
        assert_eq!(good["f"].size, 20.0, "at the bound");
        assert_eq!(faults.len(), 6);
    }

    #[test]
    fn what_is_written_is_what_is_read() {
        let thing = Thing { model: "log".into(), at: [-12.25, 90.5], high: Some(3.5), turn: 45.0, size: 0.5, solid: Solid::Roughly };
        let text = serde_json::to_string(&HashMap::from([("log_1".to_string(), thing.clone())])).unwrap();
        let (good, faults) = sense(&list(&text));
        assert!(good["log_1"] == thing && faults.is_empty(), "{faults:?}");
    }

    #[test]
    fn a_list_that_cannot_be_read_stops_nothing() {
        assert!(shipped("nowhere_at_all").is_empty());
        let (good, faults) = sense(&default());
        assert!(good.is_empty() && faults.is_empty());
    }

    #[test]
    fn every_piece_of_the_kit_can_be_placed() {
        let kinds = Placed::default().kinds();
        assert!(kinds.len() >= 25 && ["boulder", "pine", "redwood", "bench", "lantern", "crate"].iter().all(|k| kinds.iter().any(|n| n == k)), "{kinds:?}");
        assert!(kinds.iter().all(|k| Placed::default().path(k).is_some()));
        assert_eq!(Placed::default().path("no_such_thing"), None);
        assert_eq!(Placed::default().path("../area"), None);
    }

    #[test]
    fn the_hand_goes_before_the_list() {
        let mut all = Placed::default();
        let at = |x: f32| Thing { model: "log".into(), at: [x, 0.0], ..default() };
        all.put("log_1", Some(at(1.0)));
        all.carried = Some(("log_1".into(), at(5.0)));
        assert_eq!(all.one("log_1").unwrap().at[0], 5.0);
        all.carried = None;
        assert_eq!(all.one("log_1").unwrap().at[0], 1.0);
        all.put("log_1", None);
        assert!(all.one("log_1").is_none());
    }

    #[test]
    fn far_shapes_take_over_from_near_ones() {
        let names: HashSet<&str> = ["pine", "pine_Far", "pine_Farther", "log", "log_Far", "crate"].into_iter().collect();
        let ways = |n: &str, large: f32| which(n, &names).drawn(large);
        let [near, far, farther] = ["pine", "pine_Far", "pine_Farther"].map(|n| ways(n, 8.0));
        assert_eq!((near, far[0], farther[0]), ([0.0, 17.0], near[1], far[1]));
        assert_eq!((ways("log", 2.0)[1], ways("log_Far", 2.0)), (8.0, [8.0, 520.0]));
        assert_eq!(ways("crate", 0.5), [0.0, 130.0]);
        assert_eq!(Shape { shade: true, ..which("pine_Far", &names) }.drawn(8.0), near, "its shadow while the fine one is drawn");
    }

    #[test]
    fn nobody_is_walled_in() {
        let mesh = Mesh::from(Cuboid::from_length(1.0));
        let shape = Collider::trimesh_from_mesh(&mesh).unwrap();
        let at = Transform::from_xyz(10.0, 1.0, 0.0).with_scale(Vec3::splat(4.0));
        assert!(in_the_way(&shape, &at, Vec3::new(10.0, 1.0, 0.0)), "in the middle of it");
        assert!(in_the_way(&shape, &at, Vec3::new(12.2, 1.0, 0.0)), "it would touch");
        assert!(!in_the_way(&shape, &at, Vec3::new(12.6, 1.0, 0.0)));
    }

    #[test]
    fn it_stands_as_the_compass_counts() {
        let thing = Thing { at: [100.0, -20.0], turn: 90.0, size: 2.0, ..default() };
        let pose = thing.pose(5.0, &Origin(IVec2::new(512, 0)));
        assert_eq!(pose.translation, Vec3::new(-412.0, 5.0, -20.0));
        // From north to east.
        assert!((pose.rotation * Vec3::X - Vec3::Z).length() < 1e-5);
    }
}
