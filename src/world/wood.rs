//! The dense part of the pine wood. Trees stand there closer than anywhere else (the rules in
//! `area.json` with `within`), brown needles lie under them, and no turf grows. Where it is, is
//! said once in `area.json` as `wood`: a place in the world and how far it reaches.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use serde::Deserialize;

use super::timber::Timber;
use super::bracken::{self, Piece};
use super::collision;
use super::grove::HANDED;
use super::lights::SHADOW_ONLY;
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::seats::Seat;
use super::tiles::{Land, Plan, Raw};
use super::yard;
use crate::world::layers::Layer;
use crate::area::{AreaDef, CurrentArea, InArea, SolidDef};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

/// A round with a ragged edge.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Wood {
    /// x and z in the world.
    pub at: Vec2,
    pub wide: f32,
}

impl Wood {
    /// How much of the ground there is under needles: `needles_at` in painted.wesl is the same sum.
    pub fn needles(&self, p: Vec2) -> f32 {
        let from = p.distance(self.at) - self.wide;
        if from > 5.0 {
            return 0.0;
        }
        let ragged = 1.8 * (p.x * 0.31 + 1.3 * (p.y * 0.23).sin()).sin() + 1.1 * (p.y * 0.47 + p.x * 0.19 + 2.0).sin() + 0.5 * (p.x * 1.3 + p.y * 0.9).sin();
        let t = ((from + ragged + 1.2) / 2.4).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    pub fn holds(&self, p: Vec2) -> bool {
        self.needles(p) > 0.5
    }
}

/// Where the ground is a wood's and no turf grows: under the pines, under the redwoods, under the giant.
#[derive(Clone, Copy)]
pub(super) struct Floors([Option<Wood>; 2]);

impl Floors {
    pub fn of(def: &AreaDef) -> Self {
        Self([def.wood, def.grove])
    }

    pub fn bare(&self, p: Vec2) -> f32 {
        let giant = if self.0[1].is_some() { under_giant(p) } else { 0.0 };
        self.0.iter().flatten().map(|w| w.needles(p)).fold(giant, f32::max)
    }
}

const PINE: &str = "things/fallen-pine.glb";
const STUMPS: &str = "things/stumps.glb";
const REDWOOD: &str = "things/fallen-redwood.glb";
const LOG: &str = "things/fallen-log.glb";
const GIANTS: &str = "things/giants.glb";
const DRIFT: &str = "things/driftwood.glb";
const FAR: &str = "_Far";
const FILES: [&str; 6] = [PINE, STUMPS, REDWOOD, LOG, GIANTS, DRIFT];

/// Something that lies or stands in the wood. No tree grows there if the land's recipe says so:
/// `KEPT` in blender/land/island.py.
struct Thing {
    file: &'static str,
    /// Every object in the file whose name begins so.
    name: &'static str,
    /// Where in the world, x and z.
    at: Vec2,
    /// Which way its own x points, in degrees from north towards east.
    turn: f32,
    /// How long it is that way: it lies on the ground at both ends. 0 stands upright.
    long: f32,
    /// How far it is let into the ground.
    sunk: f32,
    /// Against the model.
    size: f32,
}

const fn thing(file: &'static str, name: &'static str, at: [f32; 2], turn: f32, long: f32, sunk: f32) -> Thing {
    Thing { file, name, at: Vec2::new(at[0], at[1]), turn, long, sunk, size: 1.0 }
}

/// One of the towering boulders on the slope to the south-west, or a block that came down with them.
const fn boulder(name: &'static str, at: [f32; 2], turn: f32, size: f32, sunk: f32) -> Thing {
    Thing { size, ..thing(GIANTS, name, at, turn, 0.0, sunk) }
}

/// The fallen giant in the heart of the redwoods, hollow from its broken end. Level ground, no tree nearer
/// than 2.6 m; its floor lies 5 cm over the highest ground in it.
const GIANT: Thing = thing(REDWOOD, "Fallen_Redwood", [-91.0, -13.0], 210.0, 17.0, 0.0);

/// How much of the ground the giant lies on: no grass comes up through its floor.
fn under_giant(p: Vec2) -> f32 {
    let from = p - GIANT.at;
    let along = from.dot(Vec2::from_angle(GIANT.turn.to_radians())).clamp(0.5, 16.2);
    let aside = p.distance(GIANT.at + Vec2::from_angle(GIANT.turn.to_radians()) * along);
    1.0 - ((aside - 1.5) / 0.5).clamp(0.0, 1.0)
}

/// A log to sit on, at the edge of the trees, with the open sea before it.
const BENCH: Thing = thing(LOG, "Fallen_Log", [16.0, 68.0], 45.0, 0.0, 0.03);

const THINGS: [Thing; 45] = [
    GIANT,
    BENCH,
    // And one by the camp fire, which it looks at, with the eastern sea behind: CAMP in blender/land/island.py.
    thing(LOG, "Fallen_Log", [124.1, 221.9], 120.0, 0.0, 0.03),
    // And one at the edge of the clearing, under the birches, which it looks across: plan 2.
    thing(LOG, "Fallen_Log", [-64.25, 66.0], 240.0, 0.0, 0.03),
    // The roots towards the path from the clearing, the crown in the thick of the wood.
    thing(PINE, "Fallen_Pine", [-92.0, 40.5], -90.0, 8.0, 0.05),
    thing(STUMPS, "Stump_Snapped", [-101.5, 39.5], 40.0, 0.0, 0.06),
    thing(STUMPS, "Stump_Shell", [-108.0, 17.0], 200.0, 0.0, 0.06),
    thing(STUMPS, "Stump_Sawn", [-90.5, 63.0], 110.0, 0.0, 0.06),
    thing(STUMPS, "Branch_1", [-96.5, 34.0], 160.0, 2.0, 0.05),
    thing(STUMPS, "Branch_2", [-101.0, 25.0], 60.0, 1.3, 0.04),
    thing(STUMPS, "Branch_3", [-90.0, 30.0], 250.0, 0.8, 0.03),
    thing(STUMPS, "Branch_4", [-110.0, 38.5], 20.0, 0.4, 0.02),
    // Under the redwoods.
    thing(STUMPS, "Branch_1", [-103.5, -13.0], 75.0, 2.0, 0.05),
    thing(STUMPS, "Branch_2", [-111.5, -29.5], 200.0, 1.3, 0.04),
    thing(STUMPS, "Branch_3", [-88.5, -22.0], 320.0, 0.8, 0.03),
    // What high water left on the sand: below the log to sit on, under the giants, and further along.
    thing(DRIFT, "Drift_Trunk", [36.2, 48.4], 231.0, 6.8, 0.06),
    thing(DRIFT, "Drift_Bough", [43.7, 57.1], 188.0, 2.4, 0.02),
    thing(DRIFT, "Drift_Stick_1", [33.2, 44.4], 286.0, 0.8, 0.02),
    thing(DRIFT, "Drift_Stick_3", [38.9, 51.9], 283.0, 0.0, 0.02),
    thing(DRIFT, "Drift_Stick_2", [43.9, 53.9], 211.0, 0.5, 0.02),
    thing(DRIFT, "Drift_Stump", [-161.6, 177.7], 93.0, 1.9, 0.08),
    thing(DRIFT, "Drift_Bough", [-165.3, 170.9], 77.0, 2.4, 0.02),
    thing(DRIFT, "Drift_Stick_1", [-158.6, 182.7], 47.0, 0.8, 0.02),
    thing(DRIFT, "Drift_Stick_4", [-163.8, 174.1], 122.0, 0.0, 0.02),
    thing(DRIFT, "Drift_Stump", [78.0, 60.0], 104.0, 1.9, 0.08),
    thing(DRIFT, "Drift_Stick_2", [79.0, 60.5], 193.0, 0.5, 0.02),
    thing(DRIFT, "Drift_Stick_5", [75.4, 58.3], 269.0, 0.0, 0.02),
    // Fallen from the ledges, note 45: tower and split block, the pile with a hollow by the shore, one alone over the path.
    boulder("Giant_Tower", [-139.0, 163.0], 200.0, 1.0, 0.5),
    boulder("Giant_Split", [-146.0, 149.0], 60.0, 1.0, 0.4),
    boulder("Giant_Wedge", [-148.0, 161.0], 20.0, 1.2, 0.3),
    boulder("Giant_Lump", [-152.0, 155.0], 100.0, 1.1, 0.3),
    boulder("Giant_Slab", [-156.0, 145.0], 250.0, 1.1, 0.2),
    boulder("Giant_Lump", [-157.0, 167.0], 10.0, 0.7, 0.2),
    boulder("Giant_Slab", [-143.0, 171.0], 140.0, 0.9, 0.3),
    boulder("Giant_Pile", [-145.0, 181.0], 205.0, 1.0, 0.2),
    boulder("Giant_Wedge", [-152.0, 173.0], 330.0, 1.0, 0.3),
    boulder("Giant_Slab", [-139.0, 191.0], 70.0, 1.2, 0.3),
    boulder("Giant_Lump", [-154.0, 184.0], 45.0, 0.8, 0.2),
    boulder("Giant_Monolith", [-119.0, 128.0], 30.0, 1.0, 0.5),
    boulder("Giant_Slab", [-124.0, 134.0], 200.0, 0.8, 0.2),
    boulder("Giant_Lump", [-121.0, 119.0], 10.0, 0.8, 0.2),
    // Broken stones on the bare tongues between them, by the heights of the ground there: they do not turn.
    boulder("Scree_A", [-128.5, 166.5], 0.0, 1.0, 0.0),
    boulder("Scree_B", [-149.0, 159.5], 0.0, 1.0, 0.0),
    boulder("Scree_C", [-151.5, 177.5], 0.0, 1.0, 0.0),
    boulder("Scree_D", [-124.0, 124.5], 0.0, 1.0, 0.0),
];

/// Where the old trunks and stumps lie, x and z, and how far round that.
pub fn built() -> impl Iterator<Item = (Vec2, f32)> {
    THINGS.iter().flat_map(|t| {
        let way = Vec2::from_angle(t.turn.to_radians());
        (0..=(t.long / 2.0) as usize).map(move |k| (t.at + way * k as f32 * 2.0, 2.0))
    })
}

pub struct WoodPlugin;

impl Plugin for WoodPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| {
                commands.remove_resource::<Coming>();
                commands.remove_resource::<Fern>();
            })
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(Update, fern.run_if(resource_exists::<Fern>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)))
            .add_systems(Update, set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

/// The models, and which of `THINGS` have no ground under them yet.
#[derive(Resource)]
struct Coming {
    files: [(&'static str, Handle<Gltf>); 6],
    left: Vec<usize>,
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if area.def.tiles && area.def.wood.is_some() && switches.on("fallen_pine") {
        commands.insert_resource(Coming { files: FILES.map(|f| (f, assets.load(f))), left: (0..THINGS.len()).collect() });
    }
    if area.def.tiles && area.def.wood.is_some() && switches.on("wood_fern") {
        commands.insert_resource(Fern::Waits);
    }
}

/// Fern grows once all the ground of the wood has come: where it stands is found out at once,
/// its shapes are made on another thread, and a few a frame are handed over.
#[derive(Resource)]
enum Fern {
    Waits,
    Grows(Task<Vec<Piece>>),
    Comes(Vec<Piece>, Handle<Painted>),
}

fn fern(
    mut commands: Commands,
    mut fern: ResMut<Fern>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    area: Res<CurrentArea>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let (Some(wood), Some(plan)) = (area.def.wood, plans.get(&land.plan)) else { return };
    match &mut *fern {
        Fern::Waits => {
            let corners = [Vec2::NEG_ONE, Vec2::ONE, Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0)];
            let woods: Vec<(Wood, bracken::BrackenRecipe)> = [(Some(wood), false), (area.def.grove, true)]
                .into_iter()
                .filter_map(|(w, red)| {
                    let mut recipe = area.recipes.bracken.clone();
                    // Last year's fronds lie on brown needles here, not on dark mould: black, they looked like wire.
                    (recipe.litter_dark, recipe.litter_light) = ([0.075, 0.046, 0.026], [0.130, 0.078, 0.040]);
                    recipe.litter = [14.0, 6.0, 0.0];
                    if red {
                        // Sword fern keeps its green, in stands with open floor between.
                        (recipe.brown_share, recipe.yellow_share) = (0.02, 0.04);
                        recipe.plants *= 0.6;
                    }
                    Some((w?, recipe))
                })
                .collect();
            if woods.iter().any(|(w, _)| corners.iter().any(|c| land.spot(plan, &raws, w.at + c * (w.wide + 4.0)).is_none())) {
                return;
            }
            let mut stands = vec![];
            for (wood, recipe) in woods {
                let sown = bracken::sown(wood.at, wood.wide + 4.0, &recipe, |p| {
                    let spot = land.spot(plan, &raws, p)?;
                    let clear = THINGS.iter().any(|t| {
                        let way = Vec2::from_angle(t.turn.to_radians());
                        let along = (p - t.at).dot(way).clamp(0.0, t.long);
                        p.distance(t.at + way * along) < if t.name.starts_with("Stump_") || t.name == GIANT.name { 2.2 } else { 0.9 }
                    });
                    let grows = wood.needles(p) > 0.3 && spot.cover[1] > 0.9 && spot.up.y > 0.75 && plan.ways.iter().all(|w| w.distance_squared(p) > 1.7 * 1.7) && !clear;
                    grows.then_some((Vec3::new(p.x, spot.high, p.y), spot.up))
                });
                stands.extend(sown.into_iter().map(|s| (s, recipe.clone())));
            }
            info!("wood: {} ferns in {} stands", stands.iter().map(|s| s.0.len()).sum::<usize>(), stands.len());
            let task = AsyncComputeTaskPool::get().spawn(async move { stands.iter().flat_map(|(s, recipe)| bracken::pieces(s, recipe)).collect() });
            *fern = Fern::Grows(task);
        }
        Fern::Grows(task) => {
            let Some(pieces) = check_ready(task) else { return };
            let paint = painted.add(Painted {
                base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: 0.75, reflectance: 0.2, ..default() },
                extension: PaintedLight::new(&area, Kind::Leaf),
            });
            *fern = Fern::Comes(pieces, paint);
        }
        Fern::Comes(left, paint) => {
            let off = origin.here(IVec2::ZERO);
            let mut handed = 0;
            while handed < HANDED {
                let Some(piece) = left.pop() else {
                    commands.remove_resource::<Fern>();
                    return;
                };
                handed += piece.mesh.count_vertices();
                let mut part = commands.spawn((
                    (InArea, Layer::Trees),
                    Switch::new("wood_fern"),
                    Mesh3d(meshes.add(piece.mesh)),
                    MeshMaterial3d(paint.clone()),
                    Transform::from_translation(piece.middle + Vec3::new(off.x, 0.0, off.y)),
                    VisibilityRange::abrupt(piece.seen[0], piece.seen[1]),
                ));
                if piece.shade {
                    part.insert(SHADOW_ONLY);
                } else {
                    part.insert(NotShadowCaster);
                }
            }
        }
    }
}

/// How a thing lies: its own x runs from the ground at one end to the ground at the other.
fn lies(turn: f32, long: f32, rise: f32) -> Quat {
    let turn = Quat::from_rotation_y(-turn.to_radians());
    if long > 0.0 { turn * Quat::from_rotation_z((rise / long).atan()) } else { turn }
}

/// What it is to walk into.
fn shell(name: &str, paint: Option<&str>, mesh: &Mesh) -> Option<Collider> {
    match (name, paint) {
        // One climbs over the trunk; roots, moss and twigs stop nobody.
        // One walks into the redwood too.
        ("Fallen_Pine" | "Fallen_Redwood" | "Fallen_Log", Some("Bark")) => collision::collider(None, mesh),
        ("Fallen_Pine_Earth" | "Fallen_Redwood_Earth", _) => collision::collider(Some(SolidDef::Hull), mesh),
        // Round them, through the gap and under the lid.
        (n, _) if n.starts_with("Giant_") => collision::collider(None, mesh),
        ("Drift_Trunk" | "Drift_Bough", _) => collision::collider(None, mesh),
        ("Drift_Stump", _) => collision::collider(Some(SolidDef::Hull), mesh),
        (n, _) if n.starts_with("Stump_") => collision::collider(Some(SolidDef::Hull), mesh),
        _ => None,
    }
}

/// The land comes in tiles, so each is set down when the ground under it is there. One a frame.
fn set_down(
    mut commands: Commands,
    mut coming: ResMut<Coming>,
    assets: Res<AssetServer>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (meshes, looks): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
    mut paints: Local<Option<[bevy::platform::collections::HashMap<AssetId<bevy::gltf::GltfMaterial>, Handle<Painted>>; 6]>>,
) {
    if coming.is_added() {
        *paints = None;
    }
    if coming.left.is_empty() {
        commands.remove_resource::<Coming>();
        return;
    }
    if !coming.files.iter().all(|(_, f)| assets.is_loaded_with_dependencies(f)) {
        return;
    }
    let Some(plan) = plans.get(&land.plan) else { return };
    let ready = coming.left.iter().enumerate().find_map(|(k, &n)| {
        let t = &THINGS[n];
        let way = Vec2::from_angle(t.turn.to_radians());
        let (a, b) = (land.spot(plan, &raws, t.at)?, land.spot(plan, &raws, t.at + way * t.long)?);
        Some((k, t, a.high, b.high - a.high))
    });
    let Some((k, t, high, rise)) = ready else { return };
    coming.left.swap_remove(k);
    let paints = paints.get_or_insert_with(|| {
        [0, 1, 2, 3, 4, 5].map(|i| gltfs.get(&coming.files[i].1).map(|g| yard::paints(coming.files[i].0, g, &assets, &looks, &mut painted, &area)).unwrap_or_default())
    });
    let file = FILES.iter().position(|f| *f == t.file).expect("one of the files");
    let Some(gltf) = gltfs.get(&coming.files[file].1) else { return };
    let here = origin.here(IVec2::ZERO) + t.at;
    let place = Transform::from_xyz(here.x, high - t.sunk, here.y).with_rotation(lies(t.turn, t.long, rise)).with_scale(Vec3::splat(t.size));
    let whole = commands.spawn(((InArea, Layer::Trees), Name::new(t.name), if t.file == GIANTS { Switch::new("giants") } else { Switch::new("fallen_pine") }, place, Visibility::default())).id();
    if t.name == BENCH.name {
        // Where the bark is worn off. It looks along its own -z.
        commands.spawn((Seat { wide: 1.1, reach: super::seats::REACH }, Transform::from_xyz(0.15, 0.42, 0.0), ChildOf(whole)));
    }
    let mut count = 0;
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)).filter(|n| n.name.starts_with(t.name)) {
        // Some have a light shape for further off, named like themselves with `_Far` behind it.
        let far = node.name.ends_with(FAR);
        let light = !far && gltf.named_nodes.contains_key(format!("{}{FAR}", node.name).as_str());
        // In its file each stands beside the others; here at its own place.
        let object = commands.spawn((Name::new(node.name.clone()), node.transform.with_translation(Vec3::ZERO), Visibility::default(), ChildOf(whole))).id();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let Some(paint) = part.material.as_ref().and_then(|m| paints[file].get(&m.id())) else { continue };
            let named = gltf.named_materials.iter().find(|(_, m)| Some(*m) == part.material.as_ref()).map(|(name, _)| &**name);
            let piece = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), ChildOf(object))).id();
            let edge = if t.file == GIANTS { 85.0 } else { 38.0 };
            if t.name.starts_with("Scree_") {
                // Small stones: no shadows, and from the sea nobody misses them.
                commands.entity(piece).insert((NotShadowCaster, VisibilityRange::abrupt(0.0, 110.0)));
            } else if far {
                commands.entity(piece).insert(VisibilityRange::abrupt(edge, 4000.0));
            } else if light {
                commands.entity(piece).insert(VisibilityRange::abrupt(0.0, edge));
            }
            if !far && let Some((mesh, shell)) = meshes.get(&part.mesh).and_then(|mesh| Some((mesh, shell(&node.name, named, mesh)?))) {
                commands.entity(piece).insert((RigidBody::Static, shell));
                if named == Some("Bark") {
                    // The ship finds its thick branches too.
                    commands.entity(piece).insert(Timber::of(mesh));
                }
            }
            count += 1;
        }
    }
    info!("wood: {} lies at {:.1}, in {count} parts", t.name, place.translation);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_name_the_same_wood() {
        let area: AreaDef = serde_json::from_str(include_str!("../../assets/areas/island/area.json")).unwrap();
        let wood = area.wood.expect("the island has a pine wood");
        // Each wood keeps out what grows everywhere, or birches would stand among its trees.
        let common = |r: &&crate::world::strewn::Rule| r.within.is_none() && ["pine", "birch", "bush"].contains(&r.kind.as_str());
        let redwoods = area.strewn.iter().find(|r| r.kind == "redwood").and_then(|r| r.within).expect("a grove of redwoods");
        assert!(area.strewn.iter().any(|r| r.kind == "pine" && r.within == Some(wood)));
        assert_eq!(area.strewn.iter().filter(common).count(), 3);
        assert!(area.strewn.iter().filter(common).all(|r| r.without.contains(&wood) && r.without.contains(&redwoods)));
        assert!(wood.at.distance(redwoods.at) >= wood.wide + redwoods.wide, "the two woods run into each other");
    }

    #[test]
    fn the_giant_lies_among_the_redwoods_and_bare_ground_under_it_only() {
        let area: AreaDef = serde_json::from_str(include_str!("../../assets/areas/island/area.json")).unwrap();
        let grove = area.strewn.iter().find(|r| r.kind == "redwood").and_then(|r| r.within).unwrap();
        let along = |t: f32| GIANT.at + Vec2::from_angle(GIANT.turn.to_radians()) * t;
        assert!(grove.holds(along(8.0)));
        assert_eq!(under_giant(along(8.0)), 1.0);
        assert_eq!(under_giant(along(19.0)), 0.0);
        assert_eq!(under_giant(along(8.0) + Vec2::from_angle(GIANT.turn.to_radians()).perp() * 2.1), 0.0);
    }

    #[test]
    fn needles_end_at_its_edge() {
        let wood = Wood { at: Vec2::new(-112.0, 26.0), wide: 19.0 };
        for k in 0..64 {
            let way = Vec2::from_angle(k as f32 * 0.0982);
            assert_eq!(wood.needles(wood.at + way * 14.0), 1.0);
            assert_eq!(wood.needles(wood.at + way * 24.1), 0.0);
        }
    }

    #[test]
    fn a_trunk_lies_on_the_ground_at_both_ends() {
        let tip = lies(-90.0, 8.0, -0.8) * Vec3::X * 8.0;
        assert!((tip.y + 0.8).abs() < 0.01 && tip.z < -7.9 && tip.x.abs() < 0.01, "{tip}");
        let north = lies(0.0, 2.0, 0.0) * Vec3::X;
        assert!(north.distance(Vec3::X) < 1e-5);
    }
}
