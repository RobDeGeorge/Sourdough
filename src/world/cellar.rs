//! The cellar under the lighthouse (the owner's note 92). The round flag in the middle of the tower's floor has a ring in it:
//! E lifts it and slides it aside, and a ladder goes down into a room cut in the rock, with a lamp, somebody's stores, and
//! the werewolf, who lies up there by day: `Den`, which `werewolf.rs` asks. No words come on the screen.
//!
//! The model is made by models/cellar (`build.py`, `furnish.py`). Its middle is the tower's, on its floor; -z is where the
//! ladder is. The scene's floor and the land under it are whole: their triangles over the shaft are left out here, and only
//! of what is drawn, for nobody falls down: the way is led, like the one into the ship.
//!
//! What lies in `BOX` is dark: no sky and no window reaches it, `in_cellar` in air.wesl. Only the lamp's light comes back
//! off the walls a little.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::hearing::heard;
use super::lamps::StandingLamp;
use super::lights::FIRELIT;
use super::loose::{Aabb3, Grasp, Hands, let_go};
use super::origin::Origin;
use super::painted::Painted;
use super::postures::Ladder;
use super::{camp, pseudo_rand, yard};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::interaction::{Claimed, Noticing};
use crate::messages::ToUi;
use crate::player::motion::{HALF_HEIGHT, Motion};
use crate::player::{CameraSystems, EYE_HEIGHT, IntentSystems, MoveMode, MoveSystems, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const MODEL: &str = "things/cellar.glb";
const LANTERN: &str = "things/lantern.glb";
/// Its lamp, among those that burn by day too: `EVER` in lamps.rs.
pub const LAMP: &str = "cellar_lantern";
/// The floor down there, below the tower's.
const FLOOR: f32 = -3.65;
/// All of it, seen from the middle of the tower's floor. The same numbers are in `in_cellar`, air.wesl.
const BOX: (Vec3, Vec3) = (Vec3::new(-5.0, -4.3, -3.0), Vec3::new(5.8, -0.10, 12.4));
/// Over the rock everywhere but at the shaft.
const ROOF: f32 = -0.50;
/// Above the first of these the rock lies only between the others, x and z: beside that the open land comes down to -0.87.
const LOW: f32 = -1.0;
const HIGH: (Vec2, Vec2) = (Vec2::new(-2.1, -1.2), Vec2::new(4.7, 8.2));
/// The hole in the flags, and what is taken out of the land and the slate under them.
const HOLE: f32 = 0.405;
const WIDER: f32 = 0.56;
const LAND: f32 = 1.2;
/// Just under the collar round the lid, whose lowest is at -0.084, and under the lid.
const UNDER: f32 = -0.095;

/// Where the stone comes to lie, off the hole.
const ASIDE: Vec3 = Vec3::new(0.86, 0.112, 0.34);
const SLIDES: f32 = 2.1;
/// The ladder, from its foot; one stands south of it, at +z.
const LADDER_AT: f32 = -0.33;
const RUNGS: Ladder = Ladder { foot: Vec3::new(0.0, FLOOR + 0.28, 0.0), knee: Vec3::new(0.0, -0.60, 0.0), top: Vec3::new(0.0, -0.18, 0.0), rung: 0.28 };
/// Where one's eye goes, down and up, and when. The first is wherever one stands.
const DOWN: [(f32, Vec3); 5] = [
    (0.0, Vec3::ZERO),
    (1.0, Vec3::new(0.0, EYE_HEIGHT - 0.03, 0.12)),
    (2.3, Vec3::new(0.0, -0.10, 0.12)),
    (4.7, Vec3::new(0.0, FLOOR + EYE_HEIGHT + 0.20, 0.12)),
    (5.3, Vec3::new(0.0, FLOOR + EYE_HEIGHT + 0.03, 0.42)),
];
const UP: [(f32, Vec3); 5] = [
    (0.0, Vec3::ZERO),
    (0.6, Vec3::new(0.0, FLOOR + EYE_HEIGHT + 0.25, 0.12)),
    (3.2, Vec3::new(0.0, -0.20, 0.12)),
    (4.7, Vec3::new(0.0, EYE_HEIGHT - 0.02, 0.0)),
    (5.6, Vec3::new(0.0, EYE_HEIGHT, -0.95)),
];

/// The lamp's own shadows, and what throws them: nobody's eye sees this layer. The light is on `FIRELIT` too, or no eye would see it.
const LAMPLIT: RenderLayers = RenderLayers::layer(12);
/// The floor is uneven, and lower than `FLOOR` where they stand.
const SUNK: f32 = -0.035;

/// Where the middle of somebody who crawls through the cleft may be: z, the least x and the most, and the floor above `BOTTOM`.
/// The rock there has ledges at the height of a step, and whoever got up on one was wedged below the roof and never came out
/// again (note 111). So what one touches in there is smooth, and lies within the rock one sees.
const CLEFT: [[f32; 4]; 12] = [
    [8.10, -0.72, 0.10, 0.0],
    [8.45, -0.64, -0.20, 0.0],
    [8.80, -0.66, -0.30, 0.08],
    [9.05, -0.78, -0.42, 0.14],
    [9.30, -0.96, -0.52, 0.20],
    [9.55, -1.14, -0.58, 0.24],
    [9.80, -1.42, -0.78, 0.16],
    [10.10, -1.80, -1.05, 0.04],
    [10.35, -2.60, -1.32, 0.0],
    [10.60, -3.15, -1.46, 0.0],
    [10.80, -3.15, -1.70, 0.0],
    [10.98, -2.65, -2.12, 0.0],
];
const BOTTOM: f32 = -3.64;
/// Room for who crouches, none to stand up.
const OVERHEAD: f32 = 1.32;
/// From here on the rock itself is only seen.
const SMOOTH: f32 = 8.45;
/// The lamp stands on the first.
const BARRELS: [(&str, Vec3, f32, bool); 6] = [
    ("Porch_Barrel", Vec3::new(-1.45, SUNK, 0.96), 0.4, false),
    ("Dock_Barrel_1", Vec3::new(-1.20, SUNK, 1.98), 2.1, false),
    ("Dock_Barrel_2", Vec3::new(-1.11, SUNK, 2.87), 0.9, true),
    ("Prop_crate1_0", Vec3::new(-1.56, SUNK, 3.77), 0.12, false),
    ("Prop_crate2_1", Vec3::new(-1.06, SUNK, 4.40), -0.30, false),
    ("Prop_crate3_2", Vec3::new(-0.70, SUNK, 3.68), 0.75, false),
];

/// All that is down there, drawn only from within or with the hatch open.
#[derive(Component)]
struct Deep;
/// A part of a loose thing that began down there: hidden like the rest, for as long as the thing is there.
#[derive(Component)]
struct FromBelow;
#[derive(Component)]
struct Hatch;
#[derive(Component)]
pub(super) struct Cellar;

/// Whether somebody's middle, seen from the cellar's, is in its rooms: there the ground overhead is where it belongs, and at the
/// foot of the ladder no rock hides it. Whoever only sank through the ground is higher up: on the land's sheet, or on the roof.
pub(super) fn rooms(at: Vec3) -> bool {
    at.cmpge(BOX.0).all() && at.xz().cmple(BOX.1.xz()).all() && at.y < -1.5
}

#[derive(Resource)]
struct Coming(Handle<Gltf>, Handle<Gltf>);

/// The hatch and the way through it.
#[derive(Resource, Default)]
struct Way {
    /// How far the stone is off the hole, 0 to 1, and whether it is meant to be.
    open: f32,
    wanted: bool,
    /// Under way: up or not, for how long, and from where.
    goes: Option<(bool, f32, Vec3)>,
    rungs: u32,
    /// Seconds one has leant against the ladder.
    leans: f32,
}

/// Whether E has to do with the cellar just now: a lantern in the hand lets it go first (`lamps.rs`).
#[derive(Resource, Default)]
pub(super) struct Meant(pub bool);

/// A ladder somebody is on, for `body.rs`: where it is, what it is like, and how much one still stands on the floor beside it.
#[derive(Resource, Default)]
pub(super) struct OnLadder(pub Option<(Transform, Ladder, f32)>);

/// For whoever lives there.
#[derive(Resource, Default)]
pub(super) struct Den {
    /// Its middle, while there is one, and whether somebody is in it or looks in.
    pub at: Option<Vec3>,
    pub visited: bool,
    pub looked_into: bool,
}

/// For the shaders, `house_up.w` in air.wesl: 0 while nobody looks into it, else 1, how many thirds the hatch is open, and behind the
/// point how bright the lamp burns. And the tent's hall, dark like it: `hall` in air.wesl.
#[derive(Resource, Default, PartialEq)]
pub(super) struct Bounce(pub f32, pub [Vec4; 2]);

impl Den {
    /// How much rock is all round somebody there, 0 to 1: one goes down into it on the ladder.
    pub(super) fn rock(&self, ear: Vec3) -> f32 {
        self.at.filter(|_| self.visited).map_or(0.0, |middle| ((middle.y + 0.4 - ear.y) / 1.6).clamp(0.0, 1.0))
    }
}

/// Whether a place, seen from the middle of the tower's floor, is down there.
pub(super) fn holds(at: Vec3) -> bool {
    at.cmpge(BOX.0).all() && at.cmple(BOX.1).all() && (at.y < LOW || at.xz().cmpge(HIGH.0).all() && at.xz().cmple(HIGH.1).all())
}

pub struct CellarPlugin;

impl Plugin for CellarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Way>()
            .init_resource::<Meant>()
            .init_resource::<OnLadder>()
            .init_resource::<Den>()
            .init_resource::<Bounce>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands, mut way: ResMut<Way>, mut den: ResMut<Den>, mut on: ResMut<OnLadder>, mut meant: ResMut<Meant>, mut bounce: ResMut<Bounce>| {
                commands.remove_resource::<Coming>();
                (*way, *den, *on, *meant, *bounce) = default();
            })
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(
                Update,
                (
                    set_down.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>).and_then(its_turn)),
                    tend.after(super::seats::Choosing).before(Noticing).in_set(crate::state::Playing),
                    climb.after(MoveSystems).after(IntentSystems).before(CameraSystems).in_set(crate::state::Playing),
                    (slide, show, show_floor.after(show), show_things.after(show), glow.after(show), drips).in_set(crate::state::Playing),
                ),
            );
    }
}

/// `MINDTIDE_LATE_CELLAR=1`, only in a build for tests: the cellar waits until the land is in squares, the order of note 115.
fn its_turn(_land: Query<(), With<super::edges::Shaped>>) -> bool {
    #[cfg(feature = "autotest")]
    if std::env::var("MINDTIDE_LATE_CELLAR").is_ok() {
        return !_land.is_empty();
    }
    true
}

/// Whether there is a cellar here.
fn dug(area: &CurrentArea, switches: &Switches) -> bool {
    area.id == "island_cove" && switches.on("cellar") && area.def.house.as_ref().is_some_and(|h| h.tower.is_some())
}

/// Whether this triangle of the land, seen from the middle of the tower's floor, lies over the shaft.
fn over_shaft(t: [Vec3; 3]) -> bool {
    nearest(t) < LAND && t.iter().any(|p| p.y.abs() < 0.6)
}

/// The land with the shaft open, if there is a cellar and it was still shut. `edges.rs` asks before it cuts the land into
/// squares: these go to the card at once, and whichever of the two came first, the hole has to be in them (note 115).
pub fn opened(land: &Mesh, from: &GlobalTransform, area: &CurrentArea, switches: &Switches, origin: &Origin) -> Option<Mesh> {
    if !dug(area, switches) {
        return None;
    }
    let tower = area.def.house.as_ref()?.tower.as_ref()?;
    let (from, off) = (from.affine(), origin.here(IVec2::ZERO));
    let middle = Vec3::new(tower.middle[0] + off.x, tower.floor, tower.middle[1] + off.y);
    holed(land, |t| over_shaft(t.map(|p| from.transform_point3(p) - middle)))
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    if dug(&area, &switches) {
        commands.insert_resource(Coming(assets.load(MODEL), assets.load(LANTERN)));
    }
}

/// The mesh without what lies over a round hole: triangles of which `gone` says so by their corners, seen from the middle.
fn holed(mesh: &Mesh, gone: impl Fn([Vec3; 3]) -> bool) -> Option<Mesh> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let all: Vec<usize> = mesh.indices()?.iter().collect();
    let kept: Vec<u32> = all.chunks_exact(3).filter(|t| !gone([t[0], t[1], t[2]].map(|i| points[i].into()))).flatten().map(|&i| i as u32).collect();
    (kept.len() < all.len()).then(|| {
        let mut less = mesh.clone();
        less.insert_indices(Indices::U32(kept));
        less
    })
}

/// Whatever reaches down into the cellar's room, drawn up to over its roof.
fn raised(mesh: &Mesh, from: &bevy::math::Affine3A, middle: Vec3) -> Option<Mesh> {
    let mut points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.to_vec();
    let back = from.inverse();
    let mut any = false;
    for p in &mut points {
        let at = from.transform_point3(Vec3::from(*p)) - middle;
        if at.y < ROOF && at.y > BOX.0.y && at.x > BOX.0.x && at.x < BOX.1.x && at.z > BOX.0.z && at.z < BOX.1.z {
            *p = back.transform_point3(at.with_y(ROOF) + middle).into();
            any = true;
        }
    }
    any.then(|| mesh.clone().with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points))
}

/// The plain rock a hand's breadth behind the fine one, or it shades that in patches.
fn behind(mesh: &Mesh) -> Mesh {
    let mut mesh = mesh.clone();
    let off: Vec<Vec3> = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).and_then(|n| n.as_float3()).unwrap_or_default().iter().map(|n| Vec3::from(*n) * 0.09).collect();
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for (p, off) in points.iter_mut().zip(off) {
            *p = (Vec3::from(*p) - off).into();
        }
    }
    mesh
}

/// The sides of the flags round the hole were never seen before: hardly any sky gets there. Says how much their tops see.
fn edged(mesh: &mut Mesh, from: &bevy::math::Affine3A, middle: Vec3) -> Option<f32> {
    use bevy::mesh::VertexAttributeValues::{Float32x4, Unorm16x4};
    let points: Vec<Vec3> = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter().map(|p| from.transform_point3(Vec3::from(*p)) - middle).collect();
    let ups: Vec<f32> = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?.iter().map(|n| n[1]).collect();
    let near = |i: usize, wide: f32| points[i].xz().length() < wide && points[i].y.abs() < 0.3;
    let sides = |i: usize| near(i, HOLE + 0.05) && ups[i] < 0.6;
    let tops = |i: usize| near(i, 1.0) && ups[i] > 0.9;
    let (mut sum, mut count) = (0.0, 0.0);
    match mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)? {
        Float32x4(all) => all.iter_mut().enumerate().for_each(|(i, c)| {
            if tops(i) {
                (sum, count) = (sum + c[3], count + 1.0);
            } else if sides(i) {
                c[3] = 0.05;
            }
        }),
        Unorm16x4(all) => all.iter_mut().enumerate().for_each(|(i, c)| {
            if tops(i) {
                (sum, count) = (sum + c[3] as f32 / 65535.0, count + 1.0);
            } else if sides(i) {
                c[3] = 3300;
            }
        }),
        _ => return None,
    }
    (count > 0.0).then(|| sum / count)
}

/// How near a triangle comes to the upright through the middle.
fn nearest(t: [Vec3; 3]) -> f32 {
    let p = t.map(|c| c.xz());
    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(-a);
    let s = [side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0])];
    if s.iter().all(|s| *s >= 0.0) || s.iter().all(|s| *s <= 0.0) {
        return 0.0;
    }
    let to = |a: Vec2, b: Vec2| (a + (b - a) * (-a.dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0)).length();
    to(p[0], p[1]).min(to(p[1], p[2])).min(to(p[2], p[0]))
}

/// A flat ring, looking up: what is left of the slates under the flags.
fn ring(inner: f32, outer: f32) -> Mesh {
    const N: u32 = 48;
    let at = |r: f32, i: u32| {
        let (sin, cos) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
        [r * cos, 0.0, r * sin]
    };
    let points: Vec<[f32; 3]> = (0..=N).flat_map(|i| [at(inner, i), at(outer, i)]).collect();
    let uvs: Vec<[f32; 2]> = points.iter().map(|p| [p[0], p[2]]).collect();
    let tris = (0..N).flat_map(|i| [2 * i, 2 * i + 2, 2 * i + 1, 2 * i + 1, 2 * i + 2, 2 * i + 3]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32, 1.0, 1.0, 0.03]; points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(tris))
}

/// The same, looking down.
fn ceiling(ring: Mesh) -> Mesh {
    let all = ring.count_vertices();
    // As open as the rock it closes, or none of the lamp's light that wanders about down there would reach it.
    let mut ring = ring.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, -1.0, 0.0]; all]).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; all]);
    if let Some(Indices::U32(tris)) = ring.indices_mut() {
        tris.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    }
    ring
}

/// Kilograms to a cubic metre, as those they are copies of have it in the cove's layout.json.
const BARREL_WEIGHS: f32 = 210.0;
const CRATE_WEIGHS: f32 = 190.0;
const LANTERN_WEIGHS: f32 = 190.0;

fn around(points: &[Vec3]) -> Aabb3 {
    points.iter().fold(Aabb3 { min: Vec3::MAX, max: Vec3::MIN }, |b, p| Aabb3 { min: b.min.min(*p), max: b.max.max(*p) })
}

/// Another barrel or crate like the one of that name, and as loose: it breaks, burns and is carried like that one (note 149: they were
/// part of the rock). `breaking.rs` goes by how its name begins, and by the names of its paints what is wood and what a hoop.
fn another(commands: &mut Commands, name: &str, at: Transform, its: Vec<(Handle<Mesh>, Handle<Painted>, GltfMaterialName)>, points: &[Vec3]) -> Option<Entity> {
    let shape = Collider::convex_hull(points)?;
    let thing = commands.spawn(((InArea, Layer::Things), Name::new(format!("{name}_Cellar")), at, Visibility::default())).id();
    let parts: Vec<Entity> = its.into_iter().map(|(mesh, paint, kind)| commands.spawn((FromBelow, kind, Mesh3d(mesh), MeshMaterial3d(paint), LAMPLIT.with(0), Transform::default(), ChildOf(thing))).id()).collect();
    let weighs = if name.contains("arrel") { BARREL_WEIGHS } else { CRATE_WEIGHS };
    let_go(commands, thing, at, vec![(*parts.first()?, shape, around(points))], weighs);
    Some(thing)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn set_down(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    (area, origin): (Res<CurrentArea>, Res<Origin>),
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    (mut meshes, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>),
    (names, children): (Query<&Name>, Query<(Entity, &Name, &Children)>),
    mut parts: Query<(Entity, &ChildOf, &GltfMaterialName, &mut Mesh3d, &MeshMaterial3d<Painted>, &GlobalTransform)>,
    mut den: ResMut<Den>,
) {
    if [&coming.0, &coming.1].into_iter().any(|f| !assets.is_loaded_with_dependencies(f)) {
        return;
    }
    let (Some(gltf), Some(lantern)) = (gltfs.get(&coming.0), gltfs.get(&coming.1)) else { return };
    let Some(tower) = area.def.house.as_ref().and_then(|h| h.tower.as_ref()) else { return };
    // The tower has to be there, and painted.
    if !parts.iter().any(|(_, of, kind, ..)| kind.0 == "PBR_StoneSlates" && names.get(of.parent()).is_ok_and(|n| n.as_str() == "Station_Well_Floor")) {
        return;
    }
    commands.remove_resource::<Coming>();
    let off = origin.here(IVec2::ZERO);
    let middle = Vec3::new(tower.middle[0] + off.x, tower.floor, tower.middle[1] + off.y);
    // ---- the hole in what is drawn of the floor and of the land
    let mut slate = None;
    // How much sky the flags see there; the stone lies among them.
    let mut sky = 0.3;
    for (_, of, kind, mut mesh, paint, at) in &mut parts {
        let Ok(name) = names.get(of.parent()) else { continue };
        let reach = match (name.as_str(), kind.0.as_str()) {
            ("Station_Well_Floor", "PBR_StoneSlates") => HOLE,
            ("Station_Well_Floor", "Indoor_Slate") => WIDER,
            ("Ground", _) => LAND,
            // Its foundations would stand in the middle of the cellar: they end above the rock there.
            ("Station_Tower_Stone", _) => {
                if let Some(less) = meshes.get(&mesh.0).and_then(|m| raised(m, &at.affine(), middle)) {
                    mesh.0 = meshes.add(less);
                }
                continue;
            }
            _ => continue,
        };
        let from = at.affine();
        let gone = |t: [Vec3; 3]| {
            let t = t.map(|p| from.transform_point3(p) - middle);
            if reach == LAND {
                return over_shaft(t);
            }
            // The flag itself lies whole in its hole; its neighbours come up to the edge of it.
            let near = if reach == HOLE { t.iter().all(|p| p.xz().length() < HOLE + 0.004) } else { nearest(t) < reach };
            near && t.iter().any(|p| p.y.abs() < 0.6)
        };
        if let Some(mut less) = meshes.get(&mesh.0).and_then(|m| holed(m, gone)) {
            if reach == HOLE
                && let Some(seen) = edged(&mut less, &from, middle)
            {
                sky = seen;
            }
            mesh.0 = meshes.add(less);
            if reach == WIDER {
                slate = Some(paint.0.clone());
            }
        }
    }
    let whole = commands.spawn(((InArea, Layer::Buildings), Cellar, Name::new("Cellar"), super::rain::Shelter(BOX.0, BOX.1.with_y(LOW)), Switch::new("cellar"), Transform::from_translation(middle), Visibility::default())).id();
    if let Some(slate) = slate {
        // The lid does not close to a hair, and with the cellar hidden there would be sky in the crack.
        let dark = ring(0.0, 0.52);
        let all = dark.count_vertices();
        let dark = dark.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.03f32, 0.028, 0.025, 0.0]; all]);
        commands.spawn((Name::new("Cellar_Shut"), Mesh3d(meshes.add(dark)), MeshMaterial3d(slate.clone()), Transform::from_xyz(0.0, UNDER, 0.0), NotShadowCaster, (InFloor, Shut), ChildOf(whole)));
        commands.spawn((Name::new("Cellar_Slates"), Mesh3d(meshes.add(ring(0.47, 1.97))), MeshMaterial3d(slate), Transform::from_xyz(0.0, -0.035, 0.0), NotShadowCaster, InFloor, ChildOf(whole)));
    }
    let deep = commands.spawn((Deep, Name::new("Cellar_Deep"), Transform::default(), Visibility::Hidden, ChildOf(whole))).id();
    let hatch = commands.spawn((Hatch, Name::new("Cellar_Hatch"), Transform::default(), Visibility::default(), RigidBody::Kinematic, Collider::cylinder(0.39, 0.10), ChildOf(whole))).id();
    // ---- the model
    let paints = yard::paints(MODEL, gltf, &assets, &looks, &mut painted, &area);
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        let name = node.name.as_str();
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            if name == "Cellar_Shell" {
                if let Some(shell) = meshes.get(&part.mesh).and_then(rock) {
                    commands.spawn((Name::new("Cellar_Shell"), RigidBody::Static, shell, node.transform, ChildOf(whole)));
                    commands.spawn((Name::new("Cellar_Cleft"), RigidBody::Static, cleft(), Transform::default(), ChildOf(whole)));
                }
                // It alone stands in the lamp's light, for all of the rock.
                if let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) {
                    let shade = meshes.get(&part.mesh).map(behind).unwrap_or_else(|| Mesh::from(Cuboid::default()));
                    // The collar round the lid has no light on its under side, a black ring from below: there the rock closes in under it.
                    commands.spawn((Name::new("Cellar_Lip"), Mesh3d(meshes.add(ceiling(ring(HOLE, 0.60)))), MeshMaterial3d(paint.clone()), Transform::from_xyz(0.0, UNDER, 0.0), NotShadowCaster, ChildOf(deep)));
                    commands.spawn((Name::new("Cellar_Shade"), Mesh3d(meshes.add(shade)), MeshMaterial3d(paint.clone()), node.transform, LAMPLIT, ChildOf(deep)));
                }
                continue;
            }
            let Some((kind, paint)) = part.material.as_ref().and_then(|m| Some((gltf.named_materials.iter().find(|(_, its)| *its == m)?.0, paints.get(&m.id())?))) else { continue };
            let on = if name.starts_with("Cellar_Hatch") { hatch } else { deep };
            // What lies in the tower sees as much of the sky as its floor.
            let shape = if matches!(name, "Cellar_Hatch" | "Cellar_Hatch_Ring" | "Cellar_Collar")
                && let Some(shape) = meshes.get(&part.mesh).cloned()
            {
                // Not washed out by the light in the tower, nor black: painted.wesl makes the flags themselves brighter.
                let much = if name == "Cellar_Collar" { 0.3 * sky } else { sky.max(0.28) };
                let all = shape.count_vertices();
                meshes.add(shape.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.7f32, 1.65, 1.55, much]; all]))
            } else {
                part.mesh.clone()
            };
            let mut piece = commands.spawn((Name::new(name.to_owned()), GltfMaterialName(kind.to_string()), Mesh3d(shape), MeshMaterial3d(paint.clone()), node.transform, ChildOf(on)));
            if name.starts_with("Cellar_Hatch") {
                piece.insert(InFloor);
            }
            match name {
                "Cellar_Ladder" | "Cellar_Sail" => piece.insert(LAMPLIT.with(0)),
                _ => piece.insert(NotShadowCaster),
            };
        }
    }
    // ---- barrels and crates: those of the dock and the porch over again
    let mut top = FLOOR + 0.9;
    for (i, (name, place, turn, lies)) in BARRELS.into_iter().enumerate() {
        let Some((_, _, own)) = children.iter().find(|(_, n, _)| n.as_str() == name) else {
            warn!("cellar: there is no {name} to have another of");
            continue;
        };
        let its: Vec<_> = own.iter().filter_map(|c| parts.get(c).ok()).map(|(_, _, kind, mesh, paint, _)| (mesh.0.clone(), paint.0.clone(), kind.clone())).collect();
        // They stand on what is lowest of them.
        let (mut low, mut high, mut wide) = (f32::MAX, f32::MIN, 0.0f32);
        for p in its.iter().filter_map(|(m, ..)| meshes.get(m)?.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()).flatten() {
            (low, high, wide) = (low.min(p[1]), high.max(p[1]), wide.max(p[0].hypot(p[2])));
        }
        if low > high {
            continue;
        }
        let turn = Quat::from_rotation_y(turn) * if lies { Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
        let up = if lies { wide } else { -low };
        let at = Transform::from_translation(middle + place + Vec3::Y * (FLOOR + up - 0.01) - if lies { turn * Vec3::Y * (low + high) * 0.5 } else { Vec3::ZERO }).with_rotation(turn);
        if i == 0 {
            top = FLOOR + SUNK - low + high - 0.01;
        }
        let points: Vec<Vec3> = its.iter().filter_map(|(m, ..)| meshes.get(m)?.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()).flatten().map(|p| Vec3::from(*p)).collect();
        another(&mut commands, name, at, its, &points);
    }
    // ---- the lamp on the first of them: it falls when that breaks, and its light with it
    let glass = yard::paints(LANTERN, lantern, &assets, &looks, &mut painted, &area);
    let stands = Transform::from_translation(middle + BARRELS[0].1.with_y(top + 0.277)).with_rotation(Quat::from_rotation_y(0.7));
    let lamp = commands.spawn(((InArea, Layer::Things), Name::new("Cellar_Lantern"), stands, Visibility::default(), Grasp { hangs: true, ..default() })).id();
    let mut points = vec![];
    for node in lantern.nodes.iter().filter_map(|n| nodes.get(n)).filter(|n| !n.name.ends_with("_Far")) {
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            points.extend(meshes.get(&part.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()).into_iter().flatten().map(|p| node.transform.transform_point(Vec3::from(*p))));
            if let Some(paint) = part.material.as_ref().and_then(|m| glass.get(&m.id())) {
                commands.spawn((FromBelow, Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), node.transform, NotShadowCaster, ChildOf(lamp)));
            }
        }
    }
    if let Some(shape) = Collider::convex_hull(&points) {
        let body = commands.spawn((Name::new("Cellar_Lantern_Shape"), Transform::default(), ChildOf(lamp))).id();
        let_go(&mut commands, lamp, stands, vec![(body, shape, around(&points))], LANTERN_WEIGHS);
        // Oil in the tank: it stands up.
        commands.entity(lamp).insert(CenterOfMass(Vec3::Y * -0.225));
    } else {
        warn!("cellar: its lantern has no shape and hangs where it is");
    }
    let pane = lantern.named_materials.get("Lantern_Glass").and_then(|m| glass.get(&m.id())).cloned();
    let light = camp::light_as(&mut commands, &mut painted, lamp, LAMP, Vec3::new(0.0, -0.18, 0.0), [None, pane], (camp::LUMENS * 5.0, 9.0));
    commands.entity(light).insert((FromBelow, LAMPLIT.union(&FIRELIT)));
    // The cleft is open: 0.8 m wide and 1.3 high at its narrowest, so whoever crouches gets in after him (note 111).
    den.at = Some(middle);
    info!("cellar: the floor sees {sky:.2} of the sky");
    info!("cellar: under {middle:.2}, its lamp {:.2} above the tower's floor", top + 0.1);
}

/// Whether one looks at a place within reach.
fn meant(eye: Vec3, ahead: Vec3, at: Vec3, reach: f32, by: f32) -> Option<f32> {
    let to = at - eye;
    let straight = to.normalize_or(Vec3::Y).dot(ahead);
    (to.length() < reach && straight > by).then_some(straight)
}

/// E at the stone, at the hole and at the ladder's foot. Whoever walks on over the hole goes down, whoever walks against the ladder up.
fn tend(
    time: Res<Time>,
    mut intent: ResMut<PlayerIntent>,
    mut way: ResMut<Way>,
    (mut claimed, mut said, mut hands, mut commands): (ResMut<Claimed>, ResMut<Meant>, ResMut<Hands>, Commands),
    (switches, den): (Res<Switches>, Res<Den>),
    player: Single<(&mut Motion, &mut MoveMode)>,
    eye: Single<&Transform, With<PlayerCamera>>,
    mut ui: MessageWriter<ToUi>,
) {
    let (mut motion, mut mode) = player.into_inner();
    let before = std::mem::take(&mut said.0);
    let Some(middle) = den.at.filter(|_| switches.on("cellar") && *mode == MoveMode::Walk) else { return };
    // A lantern in the hand has had its turn before this, unless it heard that the key is wanted here.
    let (at, ahead, feet) = (eye.translation - middle, *eye.forward(), motion.feet() - middle);
    let mut goes = None;
    if holds(at) {
        let off = Vec2::new(feet.x, feet.z - LADDER_AT).length();
        let facing = Vec2::new(ahead.x, ahead.z).normalize_or_zero().dot(Vec2::NEG_Y) > 0.6;
        if off < 1.25 && facing {
            said.0 = true;
            way.leans = if off < 0.62 && intent.travel.z > 0.5 { way.leans + time.delta_secs() } else { 0.0 };
            if intent.interact && !claimed.0 || way.leans > 0.35 {
                goes = Some(true);
                // Shut, the stone is pushed off from below.
                way.wanted = true;
            }
            claimed.0 = true;
        }
    } else if at.y > 0.0 && at.y < 2.6 && at.xz().length() < 2.4 {
        let hole = meant(at, ahead, Vec3::ZERO, 2.2, 0.90);
        let stone = meant(at, ahead, ASIDE, 2.2, 0.93).filter(|_| way.wanted);
        let shuts = stone > hole;
        if hole.is_some() || stone.is_some() {
            said.0 = true;
            if intent.interact && (before || !claimed.0) {
                if way.wanted && !shuts && way.open > 0.95 {
                    goes = Some(false);
                } else {
                    way.wanted = !way.wanted || !shuts && way.open < 0.95;
                    ui.write(ToUi::Sound { what: "knock_stone", gain: 0.7, way: [0.0, -1.0, 0.0] });
                }
                intent.interact = false;
            }
            claimed.0 = true;
        }
        // Over the edge.
        if way.open > 0.95 && way.wanted && feet.xz().length() < 0.34 && feet.y.abs() < 0.35 {
            goes = Some(false);
        }
    }
    if let Some(up) = goes {
        (way.goes, way.rungs, way.leans) = (Some((up, 0.0, eye.translation)), 0, 0.0);
        super::loose::lets_go(&mut commands, &mut hands);
        *mode = MoveMode::Ride;
        motion.vel = Vec3::ZERO;
        motion.ground = None;
    }
}

/// Through all places of a way without stopping at any of them.
fn along(points: &[(f32, Vec3); 5], start: Vec3, t: f32) -> Vec3 {
    let place = |i: usize| if i == 0 { start } else { points[i].1 };
    let i = (0..4).find(|i| t < points[i + 1].0).unwrap_or(3);
    let span = |i: usize| points[i + 1].0 - points[i].0;
    let k = ((t - points[i].0) / span(i)).clamp(0.0, 1.0);
    // As fast through a place as the two stretches beside it ask on the whole: they do not last equally long.
    let pace = |i: usize| if i == 0 || i == 4 { Vec3::ZERO } else { (place(i + 1) - place(i - 1)) / (span(i - 1) + span(i)) };
    let (a, b, into, out) = (place(i), place(i + 1), pace(i) * span(i), pace(i + 1) * span(i));
    let (k2, k3) = (k * k, k * k * k);
    a * (2.0 * k3 - 3.0 * k2 + 1.0) + into * (k3 - 2.0 * k2 + k) + b * (3.0 * k2 - 2.0 * k3) + out * (k3 - k2)
}

fn climb(time: Res<Time>, mut way: ResMut<Way>, den: Res<Den>, mut on: ResMut<OnLadder>, mut intent: ResMut<PlayerIntent>, player: Single<(&mut Motion, &mut MoveMode)>, mut ui: MessageWriter<ToUi>) {
    let (mut motion, mut mode) = player.into_inner();
    let (Some((up, t, from)), Some(middle)) = (way.goes, den.at) else { return };
    // Flown off, or fetched away.
    if *mode != MoveMode::Ride {
        way.goes = None;
        on.0 = None;
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let points = if up { &UP } else { &DOWN };
    let mut t = t + dt;
    // Under a stone that is still on its way one waits.
    if up && way.open < 0.95 {
        t = t.min(points[2].0 - 0.55);
    }
    let mut eye = along(points, from - middle, t);
    let rungs = if up { points[0].0..points[3].0 } else { points[1].0..points[4].0 };
    if rungs.contains(&t) {
        // Hand over hand.
        eye.x += (t * 6.0).sin() * 0.018;
        let rung = (eye.y / RUNGS.rung).floor().abs() as u32;
        if rung != way.rungs {
            way.rungs = rung;
            ui.write(ToUi::Sound { what: "rung", gain: 0.9, way: [0.0, -1.0, 0.0] });
        }
    }
    // Look at the ladder, and at the end ahead or, down there, round into the room. Whoever moves the mouse adds to it.
    let want = match (up, t) {
        (true, t) if t < points[2].0 => Vec2::new(0.0, 0.45),
        (true, _) => Vec2::new(0.0, -0.10),
        (false, t) if t < points[1].0 => Vec2::new(0.0, -0.95),
        (false, t) if t < points[3].0 => Vec2::new(0.0, -0.25),
        _ => Vec2::new(0.0, -0.05),
    };
    let e = 1.0 - (-2.6 * dt).exp();
    intent.yaw += super::flight::between(intent.yaw, want.x) * e;
    intent.pitch += (want.y - intent.pitch) * e;
    motion.pos = middle + eye - Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT);
    motion.vel = Vec3::ZERO;
    let frame = Transform::from_translation(middle + Vec3::Z * LADDER_AT).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    // From the first step to the last: without it one sat there as in a pilot's seat. Over the hole nobody stands on the upper floor.
    let beside = super::gait::smooth(0.28, 0.55, eye.xz().length());
    let stood = (super::postures::stood(eye.y, 0.0) * beside).max(super::postures::stood(eye.y, FLOOR));
    on.0 = Some((frame, RUNGS, stood));
    if t >= points[4].0 {
        *mode = MoveMode::Walk;
        *motion = Motion::standing_at(middle + points[4].1.with_y(if up { 0.03 } else { FLOOR + 0.06 }));
        way.goes = None;
        on.0 = None;
    } else {
        way.goes = Some((up, t, from));
    }
}

/// Where the stone is: up out of its hole first, then aside, turning a little, then down on the flags.
fn stone(open: f32) -> Transform {
    let ease = |a: f32, b: f32| {
        let t = ((open - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let lift = 0.135 * ease(0.0, 0.32) - (0.135 - ASIDE.y) * ease(0.90, 1.0);
    let gone = ease(0.24, 0.92);
    Transform::from_xyz(ASIDE.x * gone, lift, ASIDE.z * gone).with_rotation(Quat::from_rotation_y(-0.5 * gone) * Quat::from_rotation_z(0.05 * (std::f32::consts::PI * open).sin()))
}

fn slide(time: Res<Time>, mut way: ResMut<Way>, ear: Single<&Transform, (With<PlayerCamera>, Without<Hatch>)>, den: Res<Den>, mut hatch: Query<&mut Transform, With<Hatch>>, mut ui: MessageWriter<ToUi>) {
    let Some(middle) = den.at else { return };
    let goal = f32::from(way.wanted);
    if way.open == goal {
        return;
    }
    let step = time.delta_secs().min(0.05) / SLIDES;
    let was = way.open;
    way.open += (goal - way.open).clamp(-step, step);
    for mut at in &mut hatch {
        *at = stone(way.open);
    }
    let mut say = |what: &'static str, loud: f32| {
        let (gain, way) = heard(&ear, middle, 5.0);
        ui.write(ToUi::Sound { what, gain: gain * loud, way });
    };
    // Stone over stone, and down it comes.
    for at in [0.30, 0.48, 0.66] {
        if (was < at) != (way.open < at) {
            say("slide_stone", 2.4);
        }
    }
    if way.open == goal {
        say("knock_stone", 1.6);
        say("knock_heavy", 0.35);
    }
}

/// What the cellar has put into the tower's floor: from outside the walls hide it, as they hide that floor.
#[derive(Component)]
struct InFloor;

/// The dark under the lid, as long as nobody looks into the cellar.
#[derive(Component)]
struct Shut;

fn show_floor(area: Res<CurrentArea>, den: Res<Den>, ajar: Res<super::doors::Ajar>, eye: Single<&Transform, With<PlayerCamera>>, mut pieces: Query<(&mut Visibility, Has<Shut>), With<InFloor>>, switches: Res<Switches>) {
    let Some(tower) = area.def.house.as_ref().and_then(|h| h.tower.as_ref()) else { return };
    let seen = den.looked_into || tower.shows(super::indoors::Within::Well, eye.translation, ajar.0) || switches.on("real_windows") && tower.through_window(eye.translation);
    for (mut piece, shut) in &mut pieces {
        piece.set_if_neq(if seen && !(shut && den.looked_into) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn show((way, portals): (Res<Way>, Res<super::see_through::Portals>), mut den: ResMut<Den>, whole: Query<&Transform, (With<Cellar>, Without<PlayerCamera>)>, switches: Res<Switches>, area: Res<CurrentArea>, eye: Single<(&Transform, &mut Projection), With<PlayerCamera>>, mut deep: Query<&mut Visibility, With<Deep>>, mut far: Local<Option<f32>>) {
    let (eye, mut lens) = eye.into_inner();
    if let (Ok(whole), Some(at)) = (whole.single(), &den.at)
        && *at != whole.translation
    {
        den.at = Some(whole.translation);
    }
    // With one down there and one elsewhere, each place is seen from the other.
    let through = portals.0.iter().all(Option::is_some) && den.at.is_some_and(|middle| portals.0.iter().flatten().any(|p| holds(p.at - middle)));
    let (visited, looked_into) = match den.at.filter(|_| switches.on("cellar")) {
        Some(middle) => {
            let at = eye.translation - middle;
            // On the ladder one is between the two.
            let under = holds(at) || at.y < 0.0 && at.y > BOX.0.y && at.xz().length() < 0.6;
            (under, under || through || way.open > 0.0 && (-0.2..12.0).contains(&at.y) && area.room_at(eye.translation) == Some(super::TOWER))
        }
        None => (false, false),
    };
    if (den.visited, den.looked_into) != (visited, looked_into) {
        (den.visited, den.looked_into) = (visited, looked_into);
    }
    for mut seen in &mut deep {
        seen.set_if_neq(if looked_into { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Rock all round: nothing further off than the tower's top can be seen, so nothing further is drawn.
    let near = visited && !through;
    if near != far.is_some()
        && let Projection::Perspective(lens) = &mut *lens
    {
        if near {
            *far = Some(lens.far);
            lens.far = 34.0;
        } else if let Some(was) = far.take() {
            lens.far = was;
        }
    }
}

/// What has been carried out of the cellar is seen like anything else.
fn show_things(den: Res<Den>, things: Query<&Transform, Without<FromBelow>>, mut parts: Query<(&mut Visibility, &ChildOf), With<FromBelow>>) {
    for (mut part, of) in &mut parts {
        let below = den.at.is_some_and(|middle| things.get(of.parent()).is_ok_and(|at| holds(at.translation - middle)));
        part.set_if_neq(if below && !den.looked_into { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// The rock gives back what the lamp there has.
fn glow(den: Res<Den>, way: Res<Way>, switches: Res<Switches>, lamps: Query<(&StandingLamp, &GlobalTransform)>, mut bounce: ResMut<Bounce>) {
    // Nobody asks about a cellar that nobody sees.
    let there = den.looked_into && switches.on("cellar");
    // Carried off, it lights other walls.
    let lit = lamps.iter().find(|(l, at)| l.name() == LAMP && den.at.is_some_and(|middle| holds(at.translation() - middle))).map_or(0.0, |(l, _)| l.lit);
    // In steps: all paints are told of each.
    let hall = bounce.1;
    bounce.set_if_neq(Bounce(if there { 1.0 + (way.open * 3.0).round() + (lit * 4.0).round() / 4.0 * 0.99 } else { 0.0 }, hall));
}

/// Now and then a drop falls from the roof.
fn drips(time: Res<Time>, den: Res<Den>, ear: Single<&Transform, With<PlayerCamera>>, mut wait: Local<f32>, mut dice: Local<u32>, mut ui: MessageWriter<ToUi>) {
    let (true, Some(middle)) = (den.visited, den.at) else { return };
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    let mut roll = || {
        *dice = dice.wrapping_add(1);
        pseudo_rand(dice.wrapping_mul(4099))
    };
    *wait = 1.6 + 6.0 * roll();
    let at = middle + Vec3::new(4.0 * roll() - 1.0, FLOOR, 1.0 + 7.0 * roll());
    ui.write(super::hearing::happens(&ear, "drip", at, 0.8, 4.0));
}

/// The rock one can touch: all but the cleft.
fn rock(mesh: &Mesh) -> Option<Collider> {
    let points: Vec<Vec3> = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter().map(|p| Vec3::from(*p)).collect();
    let all: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
    let faces = all.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).filter(|t| t.iter().any(|&i| points[i as usize].z <= SMOOTH)).collect();
    Some(Collider::trimesh(points, faces))
}

/// The cleft and the hollow behind it, as smooth as a pipe: floor, sides, roof and the end.
fn cleft() -> Collider {
    let wide = crate::player::motion::BODY_RADIUS + 0.02;
    let mut points = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    let last = CLEFT[CLEFT.len() - 1];
    let end = [last[0] + wide, last[1], last[2], last[3]];
    for [z, least, most, up] in CLEFT.into_iter().chain([end]) {
        let (a, b, low) = (least - wide, most + wide, BOTTOM + up);
        points.extend([Vec3::new(a, low, z), Vec3::new(b, low, z), Vec3::new(b, low + OVERHEAD, z), Vec3::new(a, low + OVERHEAD, z)]);
    }
    let rings = points.len() as u32 / 4;
    for ring in 0..rings - 1 {
        for side in 0..4 {
            let (a, b) = (ring * 4 + side, ring * 4 + (side + 1) % 4);
            faces.extend([[a, b, b + 4], [a, b + 4, a + 4]]);
        }
    }
    let shut = (rings - 1) * 4;
    faces.extend([[shut, shut + 1, shut + 2], [shut, shut + 2, shut + 3]]);
    Collider::trimesh(points, faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rock of the model as the game reads it.
    fn shell() -> Mesh {
        let raw = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(MODEL)).unwrap();
        let long = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
        let told: serde_json::Value = serde_json::from_slice(&raw[20..20 + long]).unwrap();
        let bytes = &raw[28 + long..];
        let number = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
        let node = told["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Cellar_Shell").unwrap();
        assert!(["translation", "rotation", "scale", "matrix"].iter().all(|k| node.get(k).is_none()), "it stands as it is drawn");
        let part = &told["meshes"][number(&node["mesh"])]["primitives"][0];
        let read = |which: &serde_json::Value| {
            let of = &told["accessors"][number(which)];
            let view = &told["bufferViews"][number(&of["bufferView"])];
            (number(&view["byteOffset"]) + number(&of["byteOffset"]), number(&of["count"]), number(&of["componentType"]), number(&view["byteStride"]))
        };
        let (from, count, _, stride) = read(&part["attributes"]["POSITION"]);
        let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let points: Vec<[f32; 3]> = (0..count).map(|i| [0, 4, 8].map(|k| float(from + i * stride.max(12) + k))).collect();
        let (from, count, kind, _) = read(&part["indices"]);
        let wide = if kind == 5123 { 2 } else { 4 };
        let order = (0..count).map(|i| (0..wide).map(|k| (bytes[from + i * wide + k] as u32) << (8 * k)).sum()).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_indices(Indices::U32(order))
    }

    #[test]
    fn who_stands_or_crouches_in_the_cellar_is_in_it_and_who_sank_through_the_ground_is_not() {
        let middle = |feet: f32, tall: f32| Vec3::new(0.0, feet + tall * 0.5, 0.5);
        assert!(rooms(middle(FLOOR, 1.8)) && rooms(middle(FLOOR, 1.0)));
        for sheet in [-0.10, ROOF, -0.87, -1.1] {
            assert!(!rooms(middle(sheet, 1.8)), "{sheet}");
        }
        assert!(!rooms(Vec3::new(9.0, FLOOR + 0.9, 0.0)));
    }

    /// Note 111: whoever crouches gets in and always out again, from wherever they are, slowly and fast.
    #[test]
    fn nobody_is_shut_in_the_cleft() {
        use crate::player::motion::{Solids, advance, low_collider, tests::world};
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;
        let set = |shape: Collider| (shape, Transform::from_xyz(0.0, 10.0, 0.0));
        let mut app = world([set(rock(&shell()).unwrap()), set(cleft())]);
        let go = move |query: MoveAndSlide| {
            let (shape, filter) = (low_collider(), SpatialQueryFilter::default());
            let solids = Solids { query: &query, shape: &shape, filter: &filter };
            let into = [Vec2::new(-0.60, 7.82), Vec2::new(-0.45, 8.6), Vec2::new(-0.85, 9.4), Vec2::new(-1.45, 10.1), Vec2::new(-2.2, 10.6)];
            let out: Vec<Vec2> = into.iter().rev().skip(1).copied().chain([Vec2::new(-0.17, 7.1)]).collect();
            let mut ways = Vec::new();
            for from in [Vec2::new(-0.17, 7.0), Vec2::new(-1.1, 6.6), Vec2::new(0.8, 6.8)] {
                ways.push((from, into.to_vec()));
            }
            // From each corner of the hollow and of the passage.
            for [z, least, most, _] in CLEFT {
                for x in [least + 0.02, (least + most) / 2.0, most - 0.02] {
                    let on: Vec<Vec2> = out.iter().copied().filter(|p| p.y < z - 0.1).collect();
                    ways.push((Vec2::new(x, z), on));
                }
            }
            let mut wrong = Vec::new();
            for (from, way) in &ways {
                for (pace, rate) in [(1.0, 60.0), (2.2, 60.0), (2.2, 200.0), (4.6, 15.0)] {
                    let floor = 10.0 + BOTTOM + 0.3;
                    let mut m = Motion::standing_at(Vec3::new(from.x, floor, from.y));
                    m.crouch();
                    let tick = Duration::from_secs_f32(1.0 / rate);
                    for (i, to) in way.iter().enumerate() {
                        let mut left = (8.0 * rate) as usize;
                        while m.pos.xz().distance(*to) > 0.25 && left > 0 {
                            let wish = (*to - m.pos.xz()).normalize() * pace;
                            advance(&mut m, &solids, Vec3::new(wish.x, 0.0, wish.y), false, tick);
                            left -= 1;
                        }
                        if left == 0 {
                            wrong.push(format!("from {from:.2} at {pace} m/s, {rate} a second: before {i} of {}, {to:.2}, feet at {:.2}", way.len(), m.feet() - Vec3::Y * 10.0));
                            break;
                        }
                    }
                }
            }
            (ways.len() * 4, wrong)
        };
        let (all, wrong) = app.world_mut().run_system_once(go).unwrap();
        assert!(wrong.is_empty(), "{} of {all} stuck:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn the_way_down_ends_on_the_floor_and_the_way_up_beside_the_hole() {
        for (points, start) in [(&DOWN, Vec3::new(0.9, EYE_HEIGHT, 1.2)), (&UP, Vec3::new(0.2, FLOOR + EYE_HEIGHT, 0.5))] {
            let mut last = along(points, start, 0.0);
            assert!(last.distance(start) < 1e-4);
            for i in 1..=600 {
                let eye = along(points, start, i as f32 / 600.0 * points[4].0);
                assert!(eye.distance(last) < 0.035, "jumps to {eye} from {last}");
                // Through the flags one goes only where the hole is.
                if (last.y - EYE_HEIGHT).max(eye.y - EYE_HEIGHT) < -0.12 && eye.y > -0.1 {
                    assert!(eye.xz().length() + 0.2 < HOLE, "{eye}");
                }
                last = eye;
            }
            assert!(last.distance(points[4].1) < 1e-3);
        }
        // Open ground beside the tower, in the hollows there.
        assert!(!holds(Vec3::new(-3.8, -0.8, 9.0)) && !holds(Vec3::new(5.0, -0.8, 4.0)));
        assert!(holds(DOWN[4].1) && !holds(UP[4].1) && !holds(Vec3::new(0.0, 0.2, 0.0)));
    }

    /// Note 149: they looked like those on the dock and were part of the rock.
    #[test]
    fn its_barrels_and_crates_are_loose_and_can_break() {
        let mut app = crate::player::motion::tests::world([]);
        let points = [Vec3::new(-0.3, -0.4, -0.3), Vec3::new(0.3, 0.4, 0.3), Vec3::new(0.3, -0.4, 0.3), Vec3::new(-0.3, 0.4, 0.3), Vec3::new(-0.3, 0.4, -0.3)];
        for (name, place, ..) in BARRELS {
            assert!(super::super::breaking::breaks(&format!("{name}_Cellar")), "{name}");
            let its = vec![(default(), default(), GltfMaterialName("PBR_DockPlanks".into()))];
            let thing = another(&mut app.world_mut().commands(), name, Transform::from_translation(place), its, &points).unwrap();
            app.world_mut().flush();
            assert!(app.world().get::<super::super::loose::Loose>(thing).is_some(), "{name}");
            assert!(matches!(app.world().get::<RigidBody>(thing), Some(RigidBody::Dynamic)), "{name}");
            let part = app.world().get::<Children>(thing).unwrap()[0];
            assert!(app.world().get::<Collider>(part).is_some() && app.world().get::<Mesh3d>(part).is_some(), "{name}");
        }
    }

    #[test]
    fn the_stone_never_lies_in_the_floor() {
        for i in 0..=100 {
            let at = stone(i as f32 / 100.0);
            // Still over its hole's edge it has to be up already.
            assert!(at.translation.xz().length() < 0.006 || at.translation.y > 0.075, "{i}: {}", at.translation);
        }
        assert_eq!(stone(0.0).translation, Vec3::ZERO);
        assert!(stone(1.0).translation.distance(ASIDE) < 1e-4);
        // Aside, it leaves the hole free, and does not lie where one gets out.
        assert!(ASIDE.xz().length() > HOLE + 0.40 && (ASIDE.xz() - UP[4].1.xz()).length() > 0.40 + 0.3);
    }

    #[test]
    fn a_hole_is_cut_where_the_ground_covers_it() {
        let land = Mesh::from(Plane3d::new(Vec3::Y, Vec2::splat(3.0)).mesh().subdivisions(11));
        let less = holed(&land, |t| nearest(t) < 0.5).unwrap();
        let points = less.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let left: Vec<usize> = less.indices().unwrap().iter().collect();
        assert!(left.len() > 100 && left.chunks_exact(3).all(|t| nearest([t[0], t[1], t[2]].map(|i| points[i].into())) >= 0.5));
        // One large triangle right over it counts, though all its corners are far.
        assert_eq!(nearest([Vec3::new(-9.0, 0.0, -9.0), Vec3::new(9.0, 0.0, -9.0), Vec3::new(0.0, 0.0, 9.0)]), 0.0);
    }

    /// Note 115: when the land was cut into squares before the cellar had loaded, the hole never came into them, and whoever
    /// stood below looked up at gravel. Here the cellar never comes at all.
    #[test]
    fn the_shaft_is_open_in_every_square_of_the_land() {
        use super::super::edges::EdgesPlugin;
        use super::super::painted::{Kind, PaintedLight};
        // The cove's own files: the island's are made from them, and are not in git.
        fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
            let path = format!("{}/assets/areas/twinmoon_cove/{name}", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        }
        let (def, layout): (_, crate::area::Layout) = (read("area.json"), read("layout.json"));
        let spawn = *layout.spawns.values().next().unwrap();
        let area = CurrentArea { id: "island_cove".into(), def, layout, spawn, tune: default(), recipes: default(), lamp_map: default() };
        let (at, floor) = area.def.house.as_ref().and_then(|h| h.tower.as_ref()).map(|t| (t.middle, t.floor)).unwrap();
        let middle = Vec3::new(at[0], floor, at[1]);
        let land = Mesh::from(Plane3d::new(Vec3::Y, Vec2::splat(60.0)).mesh().subdivisions(239)).translated_by(Vec3::Y * (floor - 0.1));
        let land = land.clone().with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32, 1.0, 0.0, 1.0]; land.count_vertices()]);
        let over = |m: &Mesh| {
            let points = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let all: Vec<usize> = m.indices().unwrap().iter().collect();
            all.chunks_exact(3).filter(|t| nearest([t[0], t[1], t[2]].map(|i| Vec3::from(points[i]) - middle)) < WIDER).count()
        };
        assert!(over(&land) > 0);
        for (switches, open) in [(Switches::with(&["cellar"]), true), (Switches::default(), false)] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::state::app::StatesPlugin)).init_asset::<Mesh>().init_asset::<Painted>();
            app.insert_state(AppState::Building).init_resource::<Origin>().insert_resource(switches).add_plugins(EdgesPlugin);
            let paint = Painted { base: default(), extension: PaintedLight::new(&area, Kind::Land) };
            let paint = app.world_mut().resource_mut::<Assets<Painted>>().add(paint);
            let came = app.world_mut().resource_mut::<Assets<Mesh>>().add(land.clone());
            app.insert_resource(CurrentArea { id: area.id.clone(), def: read("area.json"), layout: read("layout.json"), spawn, tune: default(), recipes: default(), lamp_map: default() });
            let ground = app.world_mut().spawn(Name::new("Ground")).id();
            app.world_mut().spawn((Mesh3d(came), MeshMaterial3d(paint), Transform::default(), ChildOf(ground)));
            app.update();
            let world = app.world_mut();
            let drawn: Vec<_> = world.query::<&Mesh3d>().iter(world).map(|m| m.0.clone()).collect();
            assert!(drawn.len() > 4, "{} squares", drawn.len());
            let shut: usize = drawn.iter().map(|m| over(world.resource::<Assets<Mesh>>().get(m).unwrap())).sum();
            assert_eq!(shut == 0, open, "{shut} triangles over the shaft");
        }
    }

    #[test]
    fn the_shader_knows_the_same_room() {
        let air = include_str!("../../assets/shaders/air.wesl");
        let (low, high) = BOX;
        let line = format!("const CELLAR: array<vec3<f32>, 2> = array<vec3<f32>, 2>(vec3<f32>({:?}, {:?}, {:?}), vec3<f32>({:?}, {:?}, {:?}));", low.x, low.y, low.z, high.x, high.y, high.z);
        assert!(air.contains(&line), "{line}");
    }
}
