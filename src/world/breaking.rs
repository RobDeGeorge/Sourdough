//! Barrels, crates, buckets and glass floats break (note 110). A light knock only moves them; a hard one takes them apart into
//! what they are built of: staves, hoops, boards. They are modelled board by board, so nothing has to be cut but glass and
//! pottery. All that is worked out while the place is loaded; the moment itself only sets the pieces free. The switch is `things_break`.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::burning::Burning;
use super::glass::GlassMaterial;
use super::layers::Layer;
use super::loose::{Aabb3, Hands, Loose, let_go};
use super::merge::Share;
use super::painted::Painted;
use super::seats::Shifted;
use super::ship::Ship;
use super::splinters::{self, Landed, Slab, Splinter};
use super::{Blow, By, pseudo_rand};
use crate::area::InArea;
use crate::interaction::Somebody;
use crate::messages::{ToGame, ToUi};
use crate::player::PlayerCamera;
use crate::player::motion::LOOSE;
use crate::state::AppState;
use crate::switches::Switches;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuff {
    Wood,
    Glass,
    Ware,
}

/// One kind of thing that breaks.
#[derive(Debug)]
struct Kind {
    /// How the names of such things begin in the scene.
    names: &'static [&'static str],
    stuff: Stuff,
    /// How hard a blow it takes, in newton seconds. A quick cut with the sword gives 9, one with the hammer 20, a heavy one twice as much.
    holds: f32,
    /// Metres a second it may lose at once, falling or thrown against something.
    falls: f32,
    /// Into how many shards its largest part goes: glass and pottery only.
    shards: usize,
    /// What is heard: for `Broke`.
    sound: &'static str,
    /// What was in it. Nothing yet.
    #[allow(dead_code)]
    holds_in: &'static [&'static str],
}

const CHAIRS: [&str; 5] = ["House_desk_chair", "House_friend_chair", "House_kitchen_chair", "House_mara_window_chair", "House_visitor_chair"];
/// Kilograms in a cubic metre of the box round a chair: it is mostly air.
const AIRY: f32 = 45.0;
/// How much of what turns a chair is left to it: the air and the floor take the rest away quickly, see `AngularDamping` in `loose.rs`.
const TIPS: f32 = 1.0;
/// This share of what it holds moves a chair from its place.
const BUDGES: f32 = 0.2;

const KINDS: [Kind; 10] = [
    // Fixed until something hits them: `Stands`. The two stuffed ones hold.
    Kind { names: &CHAIRS, stuff: Stuff::Wood, holds: 18.0, falls: 6.5, shards: 0, sound: "break_chair", holds_in: &[] },
    Kind { names: &["Dock_Barrel", "Porch_Barrel"], stuff: Stuff::Wood, holds: 26.0, falls: 7.5, shards: 0, sound: "break_barrel", holds_in: &[] },
    Kind { names: &["Prop_crate", "Prop_workshop_crate"], stuff: Stuff::Wood, holds: 17.0, falls: 5.5, shards: 0, sound: "break_crate", holds_in: &[] },
    Kind { names: &["Prop_bucket", "Prop_workshop_bucket"], stuff: Stuff::Wood, holds: 14.0, falls: 8.0, shards: 0, sound: "break_bucket", holds_in: &[] },
    Kind { names: &["Prop_stool"], stuff: Stuff::Wood, holds: 18.0, falls: 8.5, shards: 0, sound: "break_chair", holds_in: &[] },
    Kind {
        names: &["Prop_amber", "Prop_blue", "Prop_green", "Prop_workshop_amber", "Prop_workshop_blue", "Prop_workshop_green"],
        stuff: Stuff::Glass,
        holds: 5.0,
        falls: 5.0,
        shards: 12,
        sound: "break_float",
        holds_in: &[],
    },
    Kind { names: &["Milkshake"], stuff: Stuff::Glass, holds: 3.0, falls: 3.4, shards: 9, sound: "break_bottle", holds_in: &[] },
    Kind { names: &["Kerosene_Bottle"], stuff: Stuff::Glass, holds: 3.0, falls: 3.4, shards: 8, sound: "break_bottle", holds_in: &[] },
    Kind { names: &["House_mug", "House_teapot"], stuff: Stuff::Ware, holds: 3.0, falls: 3.4, shards: 6, sound: "break_ware", holds_in: &[] },
    Kind { names: &["House_jar", "Kerosene_Jug"], stuff: Stuff::Ware, holds: 5.0, falls: 3.4, shards: 9, sound: "break_ware", holds_in: &[] },
];

/// Seconds the pieces lie about; then they go, once nobody looks.
const LIES: f32 = 120.0;
/// So many at once in all. For new ones the oldest go that nobody sees; when that is not enough, a thing leaves only its largest pieces.
const MOST: usize = 60;
const AT_LEAST: usize = 8;
/// And so many of one thing: the largest.
const MOST_OF_ONE: usize = 34;
/// So many of one thing, the largest, are bodies like any loose thing, to be kicked and picked up; and so many in all. The rest are
/// `splinters.rs`: they fall by themselves and then lie.
const BODIES_OF_ONE: usize = 2;
const BODIES: usize = 8;
/// What stands upright all round opens like a flower: the spin that takes its head outward. `long` is which way it is long.
pub(super) fn opens(long: Vec3, out: Vec3) -> Vec3 {
    Vec3::Y.cross(out.with_y(0.0)) * 3.0 * long.y * long.y
}

/// Nails and splinters shorter than this are nobody's loss.
const CRUMB: f32 = 0.03;
/// Thinner than this it is a mere face, drawn from one side only.
const FLAT: f32 = 0.004;
/// A blow weaker than this share of what a thing holds does it no harm; what is harder adds up.
/// Of a barrel's 26 a quick cut with the sword is 9 and a robot's bolt 5: the first counts, the second does not (note 149).
const FELT: f32 = 0.3;
/// Thrown by hand at least so fast it breaks more easily, at a blow of this share of how fast it left the hand: nobody can throw a
/// full barrel at the 7.5 m/s at which it breaks of itself. One that is only let go of falls as before.
const HURLED: f32 = 3.5;
const HURLED_BREAKS: f32 = 0.6;
/// Seconds a throw lasts.
const FLIES: f32 = 2.5;
/// What a blast gives a thing the size of a crate, of all it has.
const CATCHES: f32 = 0.002;
/// And of the ship running into something beside it. What she touches herself is told by the physics.
const SHAKES: f32 = 0.006;
/// Hoops are solid discs to the physics, with staves inside them: they meet everything but the other pieces. They are on this layer
/// alone, for one that two things share is enough for them to meet; so a hoop cannot be picked up.
const HOOPS: LayerMask = LayerMask(1 << 9);

/// No part of the ship is further from her middle, with room for the largest barrel.
const REACHES: f32 = 7.0;

/// Something broke, for the sounds (claude-5).
#[derive(Message, Debug, Clone, Copy)]
pub struct Broke {
    pub at: Vec3,
    pub stuff: Stuff,
    pub sound: &'static str,
    /// Kilograms, and 0 to 1 how hard the blow was for it.
    pub mass: f32,
    pub force: f32,
}

/// A piece as it is made ready: which of the thing's parts it belongs to, by number, for that has the paint.
#[derive(Clone)]
struct Ready {
    part: usize,
    mesh: Handle<Mesh>,
    shape: Collider,
    bounds: Aabb3,
    /// Its middle, in the space of the thing.
    middle: Vec3,
    slab: Slab,
    hoop: bool,
}

/// This can break, and into that.
#[derive(Component)]
pub(super) struct Breaks {
    kind: &'static Kind,
    pieces: Vec<Ready>,
    parts: Vec<Entity>,
    /// Newton seconds it has taken already.
    worn: f32,
    /// How fast and where it was in the last tick, and how long since a hand held it.
    was: Option<(Vec3, Vec3)>,
    free: f32,
    /// How fast it left the hand, while it flies.
    hurled: f32,
    /// What struck it while it still stood fixed, to be passed on once it is loose.
    owed: Vec3,
}

/// Drawn as one with its neighbours and part of the house, so that it costs nothing, until something hits it.
#[derive(Component)]
pub struct Stands;

pub fn stands(name: &str) -> bool {
    CHAIRS.iter().any(|c| name.starts_with(c))
}

/// It falls apart where it stands, without a blow: burnt through (`burning.rs`).
#[derive(Component)]
pub(super) struct Crumbles;

/// It was on fire when it went to pieces: the tide brings another, after so many seconds and when nobody looks.
#[derive(Component)]
struct Burnt(f32);

/// Looked at; it does not break.
#[derive(Component)]
struct Keeps;

/// It is in pieces: kept out of sight until everything is mended.
#[derive(Component)]
struct Broken(Loose);

/// A stave, a hoop, a shard lying about.
#[derive(Component)]
pub struct Piece {
    left: f32,
    /// Seconds since it came off.
    age: f32,
    /// Where its middle was a tick ago; at first that of the whole thing, which stood above the ground.
    was: Vec3,
}

impl Piece {
    /// Its first fall is in the sound of the breaking already. Later, kicked or thrown, it knocks like anything else.
    pub fn hushed(&self) -> bool {
        self.age < 2.5
    }
}

pub struct BreakingPlugin;

impl Plugin for BreakingPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Broke>().add_message::<Landed>()
            .add_systems(Update, make_ready.run_if(in_state(AppState::Building).or_else(in_state(AppState::Playing))))
            .add_systems(Update, (mend, smash, count, vanish, tide, splinters::fall).in_set(crate::state::Playing))
            .add_systems(FixedUpdate, (suffer, touched, stay_above).chain().in_set(crate::state::Playing));
    }
}

/// Whether a loose thing of that name can break.
#[cfg(test)]
pub(super) fn breaks(name: &str) -> bool {
    kind_of(name).is_some()
}

fn kind_of(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.names.iter().any(|n| name.starts_with(n)))
}

/// What hangs together in a mesh, as lists of corners. Corners in the same place are one, whatever their normals.
pub(super) fn boards(places: &[Vec3], corners: &[u32]) -> Vec<Vec<u32>> {
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut same: HashMap<IVec3, usize> = default();
    let spot: Vec<usize> = places.iter().enumerate().map(|(i, p)| *same.entry((*p * 8192.0).round().as_ivec3()).or_insert(i)).collect();
    let mut of: Vec<usize> = (0..places.len()).collect();
    for t in corners.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| root(&mut of, spot[t[k] as usize]));
        let least = a.min(b).min(c);
        (of[a], of[b], of[c]) = (least, least, least);
    }
    let mut number: HashMap<usize, usize> = default();
    let mut all: Vec<Vec<u32>> = vec![];
    for t in corners.chunks_exact(3) {
        let which = root(&mut of, spot[t[0] as usize]);
        let next = all.len();
        let n = *number.entry(which).or_insert(next);
        if n == next {
            all.push(vec![]);
        }
        all[n].extend(t);
    }
    all
}

/// Shards: every triangle goes to the nearest of `many` spots strewn over the shell.
fn shatter(places: &[Vec3], corners: &[u32], many: usize) -> Vec<Vec<u32>> {
    let middle = |t: &[u32]| t.iter().map(|i| places[*i as usize]).sum::<Vec3>() / 3.0;
    let count = corners.len() / 3;
    let spots: Vec<Vec3> = (0..many as u32).map(|i| (pseudo_rand(i * 7 + 3) * count as f32) as usize % count.max(1)).filter_map(|t| corners.get(t * 3..t * 3 + 3)).map(middle).collect();
    let mut all = vec![vec![]; spots.len()];
    for t in corners.chunks_exact(3) {
        let at = middle(t);
        if let Some(n) = (0..spots.len()).min_by(|a, b| spots[*a].distance_squared(at).total_cmp(&spots[*b].distance_squared(at))) {
            all[n].extend(t);
        }
    }
    all.retain(|s| !s.is_empty());
    all
}

/// These triangles alone, round their own middle. `both`: to be seen from behind as well.
fn only(mesh: &Mesh, corners: &[u32], middle: Vec3, both: bool) -> Option<Mesh> {
    let one = mesh.clone().with_inserted_indices(Indices::U32(corners.to_vec())).with_duplicated_vertices().translated_by(-middle);
    if !both {
        return Some(one);
    }
    // Without indices every three corners are a triangle: the last two change places.
    let turned: Vec<u32> = corners.chunks_exact(3).flat_map(|t| [t[0], t[2], t[1]]).collect();
    let mut back = mesh.clone().with_inserted_indices(Indices::U32(turned)).with_duplicated_vertices().translated_by(-middle);
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(normals)) = back.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        normals.iter_mut().flatten().for_each(|n| *n = -*n);
    }
    let mut whole = one;
    whole.merge(&back).ok()?;
    Some(whole)
}

/// Everything one part of a thing goes into.
fn pieces_of(mesh: &Mesh, part: usize, kind: &Kind, paint: &str, meshes: &mut Vec<Mesh>) -> Vec<(usize, Ready)> {
    // What only the graphics card has cannot be asked.
    if !mesh.asset_usage.contains(RenderAssetUsages::MAIN_WORLD) {
        return vec![];
    }
    let Some(places) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()) else { return vec![] };
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return vec![];
    }
    let places: Vec<Vec3> = places.iter().map(|p| Vec3::from(*p)).collect();
    let corners: Vec<u32> = mesh.indices().map_or_else(|| (0..places.len() as u32).collect(), |i| i.iter().map(|i| i as u32).collect());
    let brittle = kind.stuff != Stuff::Wood;
    // A net stays one net, and a hoop's rivets are not worth a body.
    let mut lots = if paint.starts_with("Rope") { vec![corners] } else { boards(&places, &corners) };
    // Glass and glaze; a cork stays whole, and so does the cosy on the teapot.
    let shell = brittle && ["Glass", "Glaze", "Stoneware"].iter().any(|s| paint.contains(s));
    if shell && let Some(largest) = (0..lots.len()).max_by_key(|i| lots[*i].len()) {
        let whole = lots.swap_remove(largest);
        lots.extend(shatter(&places, &whole, kind.shards));
    }
    lots.into_iter()
        .filter_map(|lot| {
            let of: Vec<Vec3> = lot.iter().map(|i| places[*i as usize]).collect();
            let (lo, hi) = of.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let (size, middle) = (hi - lo, (lo + hi) * 0.5);
            if size.max_element() < CRUMB {
                return None;
            }
            // The boards of a lid are faces without a thickness: give the physics some.
            let face = (of[1] - of[0]).cross(of[2] - of[0]).normalize_or(Vec3::Y);
            let flat = of.iter().all(|p| (*p - of[0]).dot(face).abs() < FLAT);
            let thick = if flat || brittle { face * 0.004 } else { Vec3::ZERO };
            let points: Vec<Vec3> = of.iter().flat_map(|p| [*p - middle + thick, *p - middle - thick]).collect();
            let shape = Collider::convex_hull(&points)?;
            let slab = Slab::round(&of.iter().map(|p| *p - middle).collect::<Vec<_>>());
            let bounds = points.iter().fold(Aabb3 { min: Vec3::MAX, max: Vec3::MIN }, |b, p| Aabb3 { min: b.min.min(*p), max: b.max.max(*p) });
            meshes.push(only(mesh, &lot, middle, flat || shell)?);
            let hoop = !brittle && !["Planks", "Timber", "Paint", "Cloth", "Log"].iter().any(|s| paint.contains(s));
            Some((meshes.len() - 1, Ready { part, mesh: default(), shape, bounds, middle, slab, hoop }))
        })
        .collect()
}

type Known = HashMap<Vec<AssetId<Mesh>>, Vec<Ready>>;

/// One thing in a frame, so that nobody feels it; things of the same shape share their pieces.
fn make_ready(
    mut commands: Commands,
    switches: Res<Switches>,
    fresh: Query<(Entity, &Name, &Children), (Or<(With<Loose>, With<Stands>)>, Without<Breaks>, Without<Keeps>, Without<Piece>)>,
    parts: Query<(AnyOf<(&Mesh3d, &Share)>, Option<&bevy::gltf::GltfMaterialName>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut known: Local<Known>,
) {
    if !switches.on("things_break") {
        return;
    }
    let Some((thing, name, children)) = fresh.iter().next() else { return };
    let Some(kind) = kind_of(name) else {
        commands.entity(thing).insert(Keeps);
        return;
    };
    let drawn: Vec<Entity> = children.iter().filter(|c| parts.contains(*c)).collect();
    let same: Vec<AssetId<Mesh>> = drawn.iter().filter_map(|p| parts.get(*p).ok()).filter_map(|p| shape_of(p.0)).map(|m| m.id()).collect();
    if !known.contains_key(&same) {
        let (mut made, mut all) = (vec![], vec![]);
        for (n, part) in drawn.iter().enumerate() {
            let Ok((mesh, paint)) = parts.get(*part) else { continue };
            // Not here yet: another time.
            let Some(mesh) = shape_of(mesh).and_then(|m| meshes.get(m)) else { return };
            all.extend(pieces_of(mesh, n, kind, paint.map_or("", |p| p.0.as_str()), &mut made));
        }
        all.sort_by(|a, b| b.1.bounds.size().length().total_cmp(&a.1.bounds.size().length()));
        all.truncate(MOST_OF_ONE);
        let mut handles: Vec<Option<Mesh>> = made.into_iter().map(Some).collect();
        let ready = all.into_iter().filter_map(|(n, piece)| Some(Ready { mesh: meshes.add(handles[n].take()?), ..piece })).collect();
        known.insert(same.clone(), ready);
    }
    let pieces = known[&same].clone();
    if pieces.is_empty() {
        commands.entity(thing).insert(Keeps);
        return;
    }
    debug!("{name} breaks into {}", pieces.len());
    commands.entity(thing).insert(Breaks { kind, pieces, parts: drawn, worn: 0.0, was: None, free: 1.0, hurled: 0.0, owed: Vec3::ZERO });
}

/// By itself, or in what it is drawn with.
fn shape_of<'a>((own, share): (Option<&'a Mesh3d>, Option<&'a Share>)) -> Option<&'a Handle<Mesh>> {
    own.map(|m| &m.0).or(share.map(|s| &s.mesh))
}

/// How much of a blow a thing feels whose middle is so far off and which is so large, in newton seconds.
fn felt(blow: &Blow, me: Entity, middle: Vec3, half: f32) -> Vec3 {
    // Where the ship runs into a wall, what stands beside it feels it too.
    match blow.on {
        Some(on) if on == me => return blow.push,
        Some(_) if blow.by != By::Ship => return Vec3::ZERO,
        _ => {}
    }
    let far = (middle - blow.at).length();
    let gap = (far - half).max(0.0);
    if gap >= blow.wide {
        return Vec3::ZERO;
    }
    let left = (1.0 - gap / blow.wide).powi(2);
    match blow.by {
        By::Blast => return (middle - blow.at + Vec3::Y * 0.5).normalize_or(Vec3::Y) * blow.push.length() * CATCHES * left,
        By::Ship => return blow.push * SHAKES * left,
        _ => {}
    }
    blow.push
}

/// How many metres a second it lost or gained at one blow, if it was not a hand that did it, nor somebody setting it down elsewhere.
fn jolt(was: (Vec3, Vec3), now: (Vec3, Vec3), dt: f32, free: f32, falls: f32) -> f32 {
    let (before, after) = (was.0.length(), now.0.length());
    if free < 0.3 || now.1.distance(was.1) > before.max(after) * dt * 2.0 + 0.2 {
        return 0.0;
    }
    // Swept along by something heavy is as bad as falling, but a push or a kick is not yet that.
    if after > before { if after - before > falls * 2.0 { after - before } else { 0.0 } } else { before - after }
}

/// At how many metres a second lost at once it breaks: less if it was thrown, and that fast.
fn hurts(kind: &Kind, hurled: f32) -> f32 {
    if hurled > 0.0 { kind.falls.min(hurled * HURLED_BREAKS) } else { kind.falls }
}

type Things<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Loose, &'static mut Breaks, &'static Transform, &'static LinearVelocity, &'static AngularVelocity, &'static Mass, Has<Sleeping>, Has<Crumbles>),
    Without<RigidBodyDisabled>,
>;
type Look<'w, 's> = Query<'w, 's, (Option<&'static MeshMaterial3d<Painted>>, Option<&'static MeshMaterial3d<GlassMaterial>>, Option<&'static RenderLayers>)>;

fn suffer(
    mut commands: Commands,
    time: Res<Time>,
    switches: Res<Switches>,
    hands: Res<Hands>,
    mut blows: MessageReader<Blow>,
    mut things: Things,
    looks: Look,
    lying: Query<(Entity, &Piece, &Transform, Has<Splinter>)>,
    asleep: Query<(Entity, &Transform), (With<Loose>, With<Sleeping>)>,
    camera: Single<&Transform, With<PlayerCamera>>,
    (mut broke, mut ui): (MessageWriter<Broke>, MessageWriter<ToUi>),
    (ships, touching, owners): (Query<(Entity, &Ship)>, Collisions, Query<&ColliderOf>),
) {
    let _watch = super::survey::watch("breaking");
    if !switches.on("things_break") {
        blows.clear();
        return;
    }
    let dt = time.delta_secs();
    let dealt: Vec<Blow> = blows.read().copied().collect();
    let mut lie = lying.iter().len();
    let mut bodies = lying.iter().filter(|p| !p.3).count();
    let mut spare: Vec<(f32, Entity)> = vec![];
    if !dealt.is_empty() || lie > 0 {
        spare = lying.iter().filter(|(e, _, at, _)| hands.0 != Some(*e) && unseen(&camera, at.translation)).map(|(e, p, ..)| (p.left, e)).collect();
        // The oldest last, for they are taken from there.
        spare.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    for (thing, loose, mut breaks, at, speed, spin, mass, asleep_now, crumbles) in &mut things {
        let held = hands.0 == Some(thing);
        // Slower than this she only pushes it aside.
        let ram = ships.iter().find(|(_, s)| s.craft.vel.length() > breaks.kind.falls && s.craft.pos.distance(at.translation) < REACHES);
        if asleep_now && dealt.is_empty() && ram.is_none() && !crumbles {
            continue;
        }
        let kind = breaks.kind;
        let middle = at.transform_point(loose.middle());
        if held || breaks.free > FLIES {
            breaks.hurled = 0.0;
        } else if breaks.free == 0.0 && speed.length() > HURLED {
            breaks.hurled = speed.length();
        }
        breaks.free = if held { 0.0 } else { breaks.free + dt };
        let falls = hurts(kind, breaks.hurled);
        let now = (speed.0, at.translation);
        let hit = breaks.was.replace(now).map_or(0.0, |was| jolt(was, now, dt, breaks.free, kind.falls));
        let mut push = std::mem::take(&mut breaks.owed);
        if let Some((her, ship)) = ram
            && breaks.parts.iter().any(|p| touching.entities_colliding_with(*p).any(|e| e == her || owners.get(e).is_ok_and(|o| o.body == her)))
        {
            breaks.worn += kind.holds;
            push += ship.craft.vel * mass.0;
        }
        for blow in &dealt {
            let one = felt(blow, thing, middle, loose.half().length());
            if one.length() > kind.holds * FELT {
                breaks.worn += one.length();
                push += one;
            }
        }
        if hit < falls && breaks.worn < kind.holds && !crumbles {
            continue;
        }
        let force = (hit / falls).max(push.length() / kind.holds).clamp(1.0, 3.0) / 3.0;
        while lie + breaks.pieces.len() > MOST
            && let Some((_, old)) = spare.pop()
        {
            commands.entity(old).despawn();
            lie -= 1;
        }
        let many = MOST.saturating_sub(lie).max(AT_LEAST).min(breaks.pieces.len());
        lie += many;
        // Its own way, and a little apart: a hard blow does not make it explode.
        let share = (push / mass.0.max(1.0) * 0.6).clamp_length_max(7.0);
        let mut solid = 0;
        for (i, piece) in breaks.pieces.iter().take(many).enumerate() {
            let chance = |k: u32| pseudo_rand(thing.index_u32().wrapping_mul(31).wrapping_add(i as u32 * 5 + k));
            let place = at.transform_point(piece.middle);
            let out = (place - middle).normalize_or(Vec3::Y);
            let go = speed.0 + share * (0.5 + chance(0)) + out * (0.5 + 1.3 * chance(1)) * (0.6 + force) + Vec3::Y * 0.7 * chance(2);
            let turns = spin.0 + (Vec3::new(chance(3), chance(4), chance(5)) - 0.5) * 7.0 + opens(at.rotation * piece.slab.turn * Vec3::X, out);
            let set = Transform { translation: place, rotation: at.rotation, scale: Vec3::ONE };
            let part = commands.spawn((Mesh3d(piece.mesh.clone()), Transform::default())).id();
            if let Some(Ok((paint, glass, layers))) = breaks.parts.get(piece.part).map(|p| looks.get(*p)) {
                if let Some(paint) = paint {
                    commands.entity(part).insert(paint.clone());
                }
                if let Some(glass) = glass {
                    commands.entity(part).insert((glass.clone(), bevy::light::NotShadowCaster));
                }
                if let Some(layers) = layers {
                    commands.entity(part).insert(layers.clone());
                }
            }
            let body = commands
                .spawn(((InArea, Layer::Things), Name::new("Broken_Piece"), Piece { left: LIES + 10.0 * chance(6), age: 0.0, was: middle }, set, Visibility::default()))
                .add_child(part)
                .id();
            if piece.hoop || kind.stuff != Stuff::Wood || solid == BODIES_OF_ONE || bodies >= BODIES {
                commands.entity(body).insert(Splinter::new(piece.slab, go, turns, (kind.stuff, piece.hoop), middle - place));
                continue;
            }
            (solid, bodies) = (solid + 1, bodies + 1);
            let weighs = match (kind.stuff, piece.hoop) {
                (Stuff::Wood, true) => 300.0,
                (Stuff::Wood, false) => 420.0,
                _ => 800.0,
            };
            let_go(&mut commands, body, set, vec![(part, piece.shape.clone(), piece.bounds)], weighs);
            commands.entity(body).insert((LinearVelocity(go), AngularVelocity(turns)));
            commands.entity(part).insert(meets(piece.hoop));
        }
        // What stood on it or leaned against it falls.
        let near = loose.half().length() + 1.2;
        for (other, there) in &asleep {
            if other != thing && there.translation.distance(middle) < near {
                commands.entity(other).remove::<Sleeping>();
            }
        }
        broke.write(Broke { at: middle, stuff: kind.stuff, sound: kind.sound, mass: mass.0, force });
        // The bench has a sound for it (`broken.rs`), as long as it is on.
        let off = middle - camera.translation;
        let gain = (1.0 / (1.0 + off.length() / 7.0)).min(1.0);
        if !super::broken::bench(&switches) {
            ui.write(ToUi::Knock { stone: kind.stuff != Stuff::Wood, mass: mass.0, force: 0.6 + 0.4 * force, off: off.to_array(), old: ("knock_heavy", gain, off.normalize_or_zero().to_array()) });
        }
        commands.queue(move |world: &mut World| away(world, thing));
    }
}

/// Ground is a shell. A board is thinner than what presses on it in a heap, and once its middle is below, the shell pushes it down
/// instead of up: so whatever passes with its middle through something fixed is put back, and goes no further that way.
fn stay_above(
    space: SpatialQuery,
    hands: Res<Hands>,
    fixed: Query<&RigidBody>,
    owners: Query<&ColliderOf>,
    mut lying: Query<(Entity, &mut Piece, &Loose, &mut Transform, &mut LinearVelocity), Without<Sleeping>>,
) {
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    for (piece, mut lies, loose, mut at, mut speed) in &mut lying {
        let middle = at.transform_point(loose.middle());
        let was = std::mem::replace(&mut lies.was, middle);
        let Ok((way, far)) = Dir3::new_and_length(middle - was) else { continue };
        if hands.0 == Some(piece) {
            continue;
        }
        let still = |e: Entity| fixed.get(owners.get(e).map_or(e, |o| o.body)).is_ok_and(|b| b.is_static());
        let Some(hit) = space.cast_ray_predicate(was, way, far, true, &solid, &still) else { continue };
        // Begun inside something: that is for the physics to push it out of.
        if hit.distance <= 0.0 {
            continue;
        }
        let up = if hit.normal.dot(*way) > 0.0 { -hit.normal } else { hit.normal };
        let to = was + *way * hit.distance + up * loose.half().min_element().clamp(0.004, 0.03);
        at.translation += to - middle;
        lies.was = to;
        let into = speed.0.dot(up).min(0.0);
        speed.0 -= up * into;
    }
}

/// The first blow sets a chair free; whether it breaks as well `suffer` decides in the next tick.
fn touched(
    mut commands: Commands,
    switches: Res<Switches>,
    mut blows: MessageReader<Blow>,
    standing: Query<(Entity, &Breaks, &Transform), With<Stands>>,
    people: Query<&GlobalTransform, With<Somebody>>,
) {
    if !switches.on("things_break") {
        blows.clear();
        return;
    }
    let dealt: Vec<Blow> = blows.read().copied().collect();
    if dealt.is_empty() {
        return;
    }
    for (chair, breaks, at) in &standing {
        let bounds = around(&breaks.pieces);
        let middle = at.transform_point((bounds.min + bounds.max) * 0.5);
        let (mut worn, mut push, mut turn) = (0.0, Vec3::ZERO, Vec3::ZERO);
        for blow in &dealt {
            // Fixed, each of its parts is a body of its own.
            let me = blow.on.filter(|on| breaks.parts.contains(on)).unwrap_or(chair);
            let one = felt(blow, me, middle, bounds.size().length() * 0.5);
            if one.length() > breaks.kind.holds * BUDGES {
                push += one;
                // Where it is hit counts: at the top it goes over, at the seat it slides.
                let there = at.compute_affine().inverse().transform_point3(blow.at).clamp(bounds.min, bounds.max);
                turn += (at.transform_point(there) - middle).cross(one);
                worn += if one.length() > breaks.kind.holds * FELT { one.length() } else { 0.0 };
            }
        }
        // Not from under somebody.
        if push == Vec3::ZERO || people.iter().any(|p| p.translation().xz().distance(middle.xz()) < 0.6) {
            continue;
        }
        commands.queue(move |world: &mut World| loosen(world, chair, push, turn, worn));
    }
}

/// The box round all of these.
fn around<'a>(pieces: impl IntoIterator<Item = &'a Ready>) -> Aabb3 {
    pieces.into_iter().fold(Aabb3 { min: Vec3::MAX, max: Vec3::MIN }, |b, p| Aabb3 { min: b.min.min(p.middle + p.bounds.min), max: b.max.max(p.middle + p.bounds.max) })
}

/// What a chair was before it came loose, part by part: its shape, its place in the common mesh and its corners there.
#[derive(Component)]
struct Once(Transform, Vec<(Entity, Collider, Option<(Share, Vec<[f32; 3]>)>)>);

/// Out of the common mesh, and a loose thing until it is mended.
fn loosen(world: &mut World, chair: Entity, push: Vec3, turn: Vec3, worn: f32) {
    let Ok(mut it) = world.get_entity_mut(chair) else { return };
    let (Some(at), Some(mut breaks)) = (it.get::<Transform>().copied(), it.take::<Breaks>()) else { return };
    it.remove::<Stands>();
    it.remove_with_requires::<NoTransformEasing>();
    let (mut shells, mut once) = (vec![], vec![]);
    for (n, part) in breaks.parts.iter().enumerate() {
        let Ok(mut one) = world.get_entity_mut(*part) else { continue };
        let shape = one.take::<Collider>();
        one.remove::<RigidBody>();
        let mut shared = None;
        if let Some(share) = one.take::<Share>() {
            one.insert((Mesh3d(share.mesh.clone()), MeshMaterial3d(share.paint.clone())));
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            let many = meshes.get(&share.mesh).map_or(0, |m| m.count_vertices());
            let were = meshes.get_mut(&share.whole).map_or(vec![], |mut whole| share.leave(&mut whole, many));
            shared = Some((share, were));
        }
        if let Some(shape) = &shape {
            once.push((*part, shape.clone(), shared));
        }
        let own: Vec<&Ready> = breaks.pieces.iter().filter(|p| p.part == n).collect();
        if let Some(shape) = shape
            && !own.is_empty()
        {
            shells.push((*part, shape, around(own)));
        }
    }
    if shells.is_empty() {
        return;
    }
    let_go(&mut world.commands(), chair, at, shells, AIRY);
    world.flush();
    (breaks.owed, breaks.worn) = (push, worn);
    let Ok(mut it) = world.get_entity_mut(chair) else { return };
    // Its home is here, not where it is thrown.
    if let Some(mut loose) = it.get_mut::<Loose>() {
        loose.taken();
    }
    let mass = it.get::<Mass>().map_or(6.0, |m| m.0);
    let go = (push / mass).clamp_length_max(4.0);
    // Its legs stand on the floor and hold it back below: so it turns about them, and not about its middle, which takes three times as much.
    let size = around(&breaks.pieces).size();
    let spin = (turn * 12.0 / (mass * size.length_squared().max(0.1)) * TIPS).clamp_length_max(6.0);
    it.insert((breaks, Once(at, once), Shifted(at.translation), LinearVelocity(go), AngularVelocity(spin)));
}

/// Part of the house again, where it stood, as if nothing had happened.
fn stand(world: &mut World, chair: Entity) {
    let Ok(mut it) = world.get_entity_mut(chair) else { return };
    let Some(Once(at, parts)) = it.take::<Once>() else { return };
    it.remove::<(Loose, Broken, Shifted, RigidBody, RigidBodyDisabled, Sleeping, Mass, AngularInertia, CenterOfMass, SweptCcd)>();
    it.remove::<(NoAutoMass, NoAutoAngularInertia, NoAutoCenterOfMass, LinearDamping, AngularDamping, SleepThreshold, LinearVelocity, AngularVelocity, Position, Rotation)>();
    // Between two ticks nothing is drawn: 0.06 blended with 0.06 is not always 0.06, and it would never be quite still. Taking `TransformInterpolation`
    // away is no use, what it brought along would go on and put back the last place it was drawn at.
    it.insert((at, Visibility::Inherited, Stands, NoTransformEasing));
    if let Some(mut breaks) = it.get_mut::<Breaks>() {
        (breaks.worn, breaks.was, breaks.owed) = (0.0, None, Vec3::ZERO);
    }
    for (part, shape, shared) in parts {
        let Ok(mut one) = world.get_entity_mut(part) else { continue };
        one.remove::<(Collider, ColliderDisabled, CollisionLayers, Friction, Restitution, Position, Rotation)>();
        let there = at.mul_transform(one.get::<Transform>().copied().unwrap_or_default());
        one.insert((RigidBody::Static, shape, Position(there.translation), Rotation(there.rotation)));
        if let Some((share, were)) = shared {
            one.remove::<(Mesh3d, MeshMaterial3d<Painted>)>();
            if let Some(mut whole) = world.resource_mut::<Assets<Mesh>>().get_mut(&share.whole) {
                share.join(&mut whole, &were);
            }
            if let Ok(mut one) = world.get_entity_mut(part) {
                one.insert(share);
            }
        }
    }
    if let Some(mut hands) = world.get_resource_mut::<Hands>()
        && hands.0 == Some(chair)
    {
        hands.0 = None;
    }
}

/// Not other pieces, nor small things: they come into the world inside each other.
fn meets(hoop: bool) -> CollisionLayers {
    CollisionLayers::new(if hoop { HOOPS } else { LOOSE }, LayerMask(!(HOOPS.0 | LOOSE.0)))
}

/// Far off, or behind whoever looks.
fn unseen(eye: &Transform, at: Vec3) -> bool {
    let way = at - eye.translation;
    way.length() > 45.0 || way.normalize_or_zero().dot(*eye.forward()) < 0.2
}

/// Out of sight and out of everybody's way, but not gone. Without its `Loose` nothing that looks after loose things finds it.
fn away(world: &mut World, thing: Entity) {
    let Ok(mut it) = world.get_entity_mut(thing) else { return };
    let Some(loose) = it.take::<Loose>() else { return };
    it.insert((Broken(loose), RigidBodyDisabled, Visibility::Hidden));
    it.remove::<Crumbles>();
    // What is in pieces no longer burns as a whole: else its flames would stand there for ever.
    let looks = it.take::<Burning>().map(Burning::looks);
    if looks.is_some() {
        it.insert(Burnt(LIES + 10.0));
    }
    let parts: Vec<Entity> = it.get::<Children>().map_or(vec![], |c| c.iter().collect());
    for part in parts {
        if let Ok(mut part) = world.get_entity_mut(part)
            && part.contains::<Collider>()
        {
            part.insert(ColliderDisabled);
        }
    }
    // Whole again it will not be black.
    for (part, look) in looks.into_iter().flatten() {
        if let Ok(mut part) = world.get_entity_mut(part) {
            part.insert(MeshMaterial3d(look));
        }
    }
    if let Some(mut hands) = world.get_resource_mut::<Hands>()
        && hands.0 == Some(thing)
    {
        hands.0 = None;
    }
}

/// Whole again, and where it belongs.
fn back(world: &mut World, thing: Entity) {
    let Ok(mut it) = world.get_entity_mut(thing) else { return };
    let Some(Broken(loose)) = it.take::<Broken>() else { return };
    let home = loose.home;
    it.remove::<(RigidBodyDisabled, Sleeping, Burnt)>();
    it.insert((loose, home, Position(home.translation), Rotation(home.rotation), LinearVelocity::ZERO, AngularVelocity::ZERO, Visibility::Inherited));
    if let Some(mut breaks) = it.get_mut::<Breaks>() {
        (breaks.worn, breaks.was) = (0.0, None);
    }
    let parts: Vec<Entity> = it.get::<Children>().map_or(vec![], |c| c.iter().collect());
    for part in parts {
        if let Ok(mut part) = world.get_entity_mut(part) {
            part.remove::<ColliderDisabled>();
        }
    }
}

/// What was only hit stays in pieces until it is mended; wood for the fire there must always be.
fn tide(mut commands: Commands, time: Res<Time>, camera: Single<&Transform, With<PlayerCamera>>, mut burnt: Query<(Entity, &mut Burnt, &Broken, Has<Once>)>) {
    for (thing, mut burnt, Broken(loose), chair) in &mut burnt {
        burnt.0 -= time.delta_secs();
        if burnt.0 <= 0.0 && unseen(&camera, loose.home.translation) {
            commands.entity(thing).remove::<Burnt>();
            commands.queue(move |world: &mut World| if chair { stand(world, thing) } else { back(world, thing) });
        }
    }
}

fn mend(mut commands: Commands, mut asked: MessageReader<ToGame>, broken: Query<(Entity, Has<Once>), Or<(With<Broken>, With<Once>)>>, lying: Query<Entity, With<Piece>>, mut ui: MessageWriter<ToUi>) {
    if !asked.read().any(|a| matches!(a, ToGame::Mend)) {
        return;
    }
    lying.iter().for_each(|piece| commands.entity(piece).despawn());
    let mut many = 0;
    for (thing, chair) in &broken {
        commands.queue(move |world: &mut World| if chair { stand(world, thing) } else { back(world, thing) });
        many += 1;
    }
    let text = match many {
        0 => "Nothing is broken.".to_string(),
        1 => "One thing is whole again.".to_string(),
        _ => format!("{many} things are whole again."),
    };
    ui.write(ToUi::Answer { text, ok: true });
}

fn smash(mut asked: MessageReader<ToGame>, camera: Single<&Transform, With<PlayerCamera>>, mut blows: MessageWriter<Blow>) {
    for ask in asked.read() {
        if let ToGame::Break { within, push } = ask {
            blows.write(Blow { at: camera.translation, push: camera.forward() * push.unwrap_or(60.0), wide: *within, by: By::Hammer, on: None });
        }
    }
}

/// Why those that are left are still there: seconds left, whether unseen, whether held.
fn stays(all: impl Iterator<Item = (f32, bool, bool)>) -> String {
    let (mut early, mut last, mut seen, mut held, mut stuck) = (0, 0.0f32, 0, 0, 0);
    for (left, unseen, in_hand) in all {
        match (left > 0.0, in_hand, unseen) {
            (true, ..) => (early, last) = (early + 1, last.max(left)),
            (_, true, _) => held += 1,
            (.., false) => seen += 1,
            _ => stuck += 1,
        }
    }
    format!("Not yet due {early}, the last in {last:.0} s; due but looked at {seen}, held {held}, for no reason {stuck}.")
}

/// For the walks: a piece with ground above it is through the ground. Whether there is some below it says nothing: under the cove's own
/// ground lies that of the island, a metre deeper, and pieces lay on it for all to be well.
fn count(
    mut asked: MessageReader<ToGame>,
    space: SpatialQuery,
    lying: Query<(&Transform, Option<&LinearVelocity>, Has<Sleeping>, Option<&Splinter>, Entity), With<Piece>>,
    (camera, due): (Single<&Transform, With<PlayerCamera>>, Query<(Entity, &Piece, &Transform)>),
    hands: Res<Hands>,
    (names, parents): (Query<&Name>, Query<&ChildOf>),
    broken: Query<(), With<Broken>>,
    mut ui: MessageWriter<ToUi>,
) {
    if !asked.read().any(|a| matches!(a, ToGame::Pieces)) {
        return;
    }
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    let ground = |e: Entity| names.get(e).is_ok_and(|n| n.as_str() == "Ground") || parents.get(e).is_ok_and(|p| names.get(p.parent()).is_ok_and(|n| n.as_str() == "Ground"));
    let moving: Vec<(f32, Vec3)> = lying
        .iter()
        .filter(|(_, _, asleep, light, _)| !light.map_or(*asleep, |l| l.lies()))
        .map(|(at, speed, _, light, _)| (light.map_or(speed.map_or(0.0, |s| s.length()), |l| l.speed()), at.translation))
        .collect();
    // They bed into the sand a little.
    let under: Vec<(Vec3, f32, bool, Entity)> = lying
        .iter()
        .filter_map(|(at, _, _, light, piece)| {
            let hit = space.cast_ray_predicate(at.translation + Vec3::Y * 60.0, Dir3::NEG_Y, 60.0 - 0.05, true, &solid, &ground)?;
            Some((at.translation, 60.0 - hit.distance, light.is_some(), piece))
        })
        .collect();
    let through = under.len();
    // The lowest of all is seldom the one that is meant: so each is named, and the ground below it, if there is any.
    for (at, deep, light, piece) in &under {
        let below = space.cast_ray_predicate(*at, Dir3::NEG_Y, 20.0, true, &solid, &ground).map(|hit| hit.distance);
        let around = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(|to| space.cast_ray_predicate(*at + to * 0.3 + Vec3::Y * 60.0, Dir3::NEG_Y, 80.0, true, &solid, &ground).map(|hit| at.y + 60.0 - hit.distance));
        warn!("through the ground: {:?}, {} at {at:.2}, {deep:.3} m deep, ground below it after {below:?} m, ground 30 cm beside it at {around:.2?}", names.get(*piece).map(|n| n.as_str()), if *light { "a light piece" } else { "a solid one" });
    }
    let still = moving.iter().max_by(|a, b| a.0.total_cmp(&b.0)).map_or("all lie still".to_string(), |(speed, at)| format!("{} still move, the fastest {speed:.3} m/s at {at:.2}", moving.len()));
    let (all, moving) = (lying.iter().len(), moving.len());
    let lowest = lying.iter().map(|(at, ..)| at.translation).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_default();
    let held = if through == 0 { "none fell through".to_string() } else { format!("{through} fell through") };
    let text = if all == 0 { format!("No pieces of {} broken things.", broken.iter().len()) } else { format!("{all} pieces of {} broken things, {still}, {held}, the lowest at {lowest:.2}. {}", broken.iter().len(), stays(due.iter().map(|(piece, lies, at)| (lies.left, unseen(&camera, at.translation), hands.0 == Some(piece))))) };
    ui.write(ToUi::Answer { text, ok: moving + through == 0 });
}

fn vanish(mut commands: Commands, time: Res<Time>, hands: Res<Hands>, camera: Single<&Transform, With<PlayerCamera>>, mut lying: Query<(Entity, &mut Piece, &Transform)>) {
    for (piece, mut lies, at) in &mut lying {
        lies.left -= time.delta_secs();
        lies.age += time.delta_secs();
        if lies.left > 0.0 || hands.0 == Some(piece) {
            continue;
        }
        if unseen(&camera, at.translation) {
            commands.entity(piece).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(size: Vec3, at: Vec3) -> Mesh {
        Mesh::from(Cuboid::from_size(size)).translated_by(at)
    }

    /// Four boards and a nail, in one mesh.
    fn boarded() -> Mesh {
        let mut all = block(Vec3::new(0.6, 0.1, 0.02), Vec3::ZERO);
        for i in 1..4 {
            all.merge(&block(Vec3::new(0.6, 0.1, 0.02), Vec3::Y * 0.12 * i as f32)).unwrap();
        }
        all.merge(&block(Vec3::splat(0.01), Vec3::Z * 0.3)).unwrap();
        all
    }

    #[test]
    fn a_thing_comes_apart_into_its_boards_and_the_nail_is_forgotten() {
        let mut made = vec![];
        let pieces = pieces_of(&boarded(), 0, &KINDS[2], "PBR_DockPlanks", &mut made);
        assert_eq!((pieces.len(), made.len()), (4, 4));
        for (n, (_, piece)) in pieces.iter().enumerate() {
            let size = piece.bounds.size();
            assert!((size - Vec3::new(0.6, 0.1, 0.02)).abs().max_element() < 0.001, "{size}");
            assert!((piece.middle.y - 0.12 * n as f32).abs() < 0.001 && !piece.hoop);
            assert_eq!(made[n].count_vertices(), 36);
        }
    }

    /// A name the sound bench does not know would be silent.
    #[test]
    fn whatever_breaks_has_a_sound() {
        for kind in KINDS.iter() {
            assert!(crate::ui::bench::of_the_guns(kind.sound), "{} is not in the bench", kind.sound);
        }
    }

    #[test]
    fn glass_goes_into_shards_and_none_of_it_is_lost() {
        let ball = Mesh::from(Sphere::new(0.15));
        let before = ball.indices().unwrap().len();
        let mut made = vec![];
        let pieces = pieces_of(&ball, 0, &KINDS[5], "Glass_Amber", &mut made);
        assert!((6..=12).contains(&pieces.len()), "{}", pieces.len());
        // Each is there twice, for the inside.
        assert_eq!(made.iter().map(Mesh::count_vertices).sum::<usize>(), before * 2);
    }

    /// Note 149. Every barrel and crate in the cove's scene, by name: loose, and of a kind that breaks. (Those in the cellar: `cellar.rs`.)
    #[test]
    fn every_barrel_and_crate_of_the_scene_can_break() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/areas/twinmoon_cove/");
        let raw = std::fs::read(format!("{folder}scene.glb")).unwrap();
        let long = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
        let scene: serde_json::Value = serde_json::from_slice(&raw[20..20 + long]).unwrap();
        let layout: crate::area::Layout = serde_json::from_str(&std::fs::read_to_string(format!("{folder}layout.json")).unwrap()).unwrap();
        let names = scene["nodes"].as_array().unwrap().iter().filter(|n| n.get("mesh").is_some()).filter_map(|n| n["name"].as_str());
        let all: Vec<&str> = names.filter(|n| ["barrel", "crate"].iter().any(|w| n.to_lowercase().contains(w))).collect();
        assert!(all.len() >= 8, "{all:?}");
        let whole: Vec<&&str> = all.iter().filter(|n| kind_of(n).is_none() || !matches!(layout.solids.get(**n), Some(crate::area::SolidDef::Loose { .. }))).collect();
        assert!(whole.is_empty(), "these cannot break: {whole:?}");
    }

    /// Note 149: with whatever one has in the hand, in so many blows.
    #[test]
    fn a_barrel_and_a_crate_break_under_every_weapon() {
        use super::super::shots::{SHOTS, What};
        let me = Entity::from_raw_u32(1).unwrap();
        for kind in [&KINDS[1], &KINDS[2]] {
            let blows = |push: Vec3, by: By, far: f32, wide: f32| {
                let on = (by != By::Blast).then_some(me);
                let one = felt(&Blow { at: Vec3::ZERO, push, wide, by, on }, me, Vec3::X * far, 0.55).length();
                if one > kind.holds * FELT { (kind.holds / one).ceil() as u32 } else { u32::MAX }
            };
            let shot = |what: What| SHOTS.iter().find(|s| s.what == what).unwrap();
            let (fire, ice, bolt) = (shot(What::Fireball), shot(What::IceSpike), shot(What::RobotBolt));
            let burst = |far: f32| blows(Vec3::Y * fire.push, By::Blast, far, fire.bursts);
            assert_eq!(burst(0.5), 1, "{:?}: hit by it", kind.names);
            assert!(burst(1.5) <= 2, "{:?}: at one's feet, {}", kind.names, burst(1.5));
            assert!(blows(Vec3::X * ice.push, ice.by, 0.0, 0.1) <= 2, "{:?}: ice", kind.names);
            assert!(blows(Vec3::X * 13.5, By::Shot, 0.0, 0.15) <= 2, "{:?}: rifle", kind.names);
            assert!(blows(Vec3::X * 9.0, By::Sword, 0.0, 0.15) <= 3, "{:?}: a quick cut", kind.names);
            assert!(bolt.push < KINDS[1].holds * FELT, "no robot shoots a barrel to pieces");
        }
        // 37 and 14 kg, as fast as `loose.rs` throws them against a wall; and set down from the hand they stay whole.
        assert!(hurts(&KINDS[1], 4.7) < 3.5 && hurts(&KINDS[2], 7.8) < 5.0);
        assert!(hurts(&KINDS[1], 0.0) > 4.5 && hurts(&KINDS[2], 0.0) > 4.5);
    }

    #[test]
    fn a_push_or_a_throw_breaks_nothing_but_a_wall_does() {
        let (still, fast) = (Vec3::ZERO, Vec3::X * 9.0);
        let (here, dt) = (Vec3::ZERO, 1.0 / 60.0);
        assert_eq!(jolt((still, here), (fast, here), dt, 0.0, 5.5), 0.0, "just thrown");
        assert_eq!(jolt((still, here), (Vec3::X * 4.0, here), dt, 5.0, 5.5), 0.0, "pushed");
        assert!(jolt((fast, here), (still, here + Vec3::X * 0.1), dt, 5.0, 5.5) > 5.5, "against a wall");
        assert!(jolt((still, here), (Vec3::X * 20.0, here), dt, 5.0, 5.5) > 5.5, "the ship");
        assert_eq!(jolt((fast, here), (still, Vec3::X * 30.0), dt, 5.0, 5.5), 0.0, "tidied up");
    }

    /// Hit too lightly, then hard enough, then mended: whole, in pieces that come to lie on the floor, and whole again.
    #[test]
    fn a_crate_goes_to_pieces_and_is_mended() {
        let mut app = crate::player::motion::tests::world([]);
        app.init_resource::<Hands>()
            .insert_resource(Switches::with(&["things_break"]))
            .add_message::<Blow>()
            .add_message::<Broke>().add_message::<Landed>()
            .add_message::<ToGame>()
            .add_message::<ToUi>()
            .add_systems(Update, (make_ready, mend, vanish))
            .add_systems(FixedUpdate, suffer);
        app.world_mut().spawn((PlayerCamera::default(), Transform::from_xyz(0.0, 1.6, 5.0)));
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(boarded());
        let half = Vec3::new(0.3, 0.23, 0.15);
        let at = Transform::from_xyz(0.0, 0.1, 0.0);
        let thing = app.world_mut().spawn((Name::new("Prop_crate1_0"), at, Visibility::default())).id();
        let part = app.world_mut().spawn((Mesh3d(mesh), Transform::default(), ChildOf(thing))).id();
        let shape = Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0);
        let_go(&mut app.world_mut().commands(), thing, at, vec![(part, shape, Aabb3 { min: -half, max: half })], 190.0);
        app.world_mut().flush();
        let run = |app: &mut App, ticks: usize| (0..ticks).for_each(|_| app.update());
        run(&mut app, 90);
        let pieces = |app: &mut App| app.world_mut().query_filtered::<&Transform, With<Piece>>().iter(app.world()).copied().collect::<Vec<_>>();
        let hit = |app: &mut App, hard: f32| _ = app.world_mut().write_message(Blow { at: Vec3::ZERO, push: Vec3::X * hard, wide: 0.15, by: By::Hammer, on: Some(thing) });
        assert!(app.world().get::<Breaks>(thing).is_some());
        hit(&mut app, 6.0);
        run(&mut app, 5);
        assert!(pieces(&mut app).is_empty() && app.world().get::<Loose>(thing).is_some());
        hit(&mut app, 20.0);
        run(&mut app, 200);
        let lie = pieces(&mut app);
        assert_eq!(lie.len(), 4);
        assert!(lie.iter().all(|t| t.translation.y > -0.05 && t.translation.length() < 6.0), "{lie:?}");
        assert!(app.world().get::<Loose>(thing).is_none() && app.world().get::<ColliderDisabled>(part).is_some());
        app.world_mut().write_message(ToGame::Mend);
        run(&mut app, 30);
        assert!(pieces(&mut app).is_empty() && app.world().get::<ColliderDisabled>(part).is_none());
        assert!(app.world().get::<Loose>(thing).is_some() && app.world().get::<Transform>(thing).unwrap().translation.length() < 0.6);

        // Burnt through it falls into its boards, which are black; and no fire is left on what is not there, and whole again it is as before.
        const WHOLE: Handle<Painted> = bevy::asset::uuid_handle!("0e8d1c52-7a43-4b0e-9a57-3f1f0c6b2d01");
        const BLACK: Handle<Painted> = bevy::asset::uuid_handle!("0e8d1c52-7a43-4b0e-9a57-3f1f0c6b2d02");
        app.init_resource::<super::super::Blaze>().add_message::<super::super::Burst>().add_systems(Update, super::super::burning::burn);
        app.world_mut().entity_mut(part).insert(MeshMaterial3d(BLACK));
        app.world_mut().entity_mut(thing).insert(Burning::nearly_out(vec![(part, WHOLE)]));
        run(&mut app, 30);
        assert!(pieces(&mut app).is_empty(), "it still burns");
        run(&mut app, 60);
        assert_eq!(pieces(&mut app).len(), 4);
        let black = app.world_mut().query::<&MeshMaterial3d<Painted>>().iter(app.world()).filter(|m| m.0 == BLACK).count();
        assert_eq!(black, 4, "all boards are charred");
        assert!(app.world().get::<Burning>(thing).is_none() && app.world().get::<Crumbles>(thing).is_none());
        assert!(app.world().get::<MeshMaterial3d<Painted>>(part).unwrap().0 == WHOLE);

        // The tide brings another, but not before somebody's eyes.
        app.add_systems(Update, tide);
        app.world_mut().get_mut::<Burnt>(thing).unwrap().0 = 0.5;
        run(&mut app, 90);
        assert!(app.world().get::<Loose>(thing).is_none(), "one looks at the place");
        app.world_mut().query_filtered::<&mut Transform, With<PlayerCamera>>().single_mut(app.world_mut()).unwrap().rotate_y(std::f32::consts::PI);
        run(&mut app, 30);
        assert!(app.world().get::<Loose>(thing).is_some() && app.world().get::<Burnt>(thing).is_none());
        assert!(app.world().get::<ColliderDisabled>(part).is_none() && app.world().get::<Visibility>(thing) == Some(&Visibility::Inherited));
    }

    /// A chair is part of the house until it is hit: lightly it moves, hard it breaks, and mended it stands where it stood.
    #[test]
    fn a_chair_stands_fixed_until_it_is_hit() {
        let mut app = crate::player::motion::tests::world([]);
        app.init_resource::<Hands>()
            .insert_resource(Switches::with(&["things_break"]))
            .add_message::<Blow>()
            .add_message::<Broke>().add_message::<Landed>()
            .add_message::<ToGame>()
            .add_message::<ToUi>()
            .add_systems(Update, (make_ready, mend, vanish))
            .add_systems(FixedUpdate, (suffer, touched).chain());
        app.world_mut().spawn((PlayerCamera::default(), Transform::from_xyz(0.0, 1.6, 5.0)));
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(boarded());
        let shape = Collider::convex_hull_from_mesh(&boarded()).unwrap();
        let at = Transform::from_xyz(0.0, 0.06, 0.0);
        let chair = app.world_mut().spawn((Name::new("House_desk_chair"), Stands, at, Visibility::default())).id();
        let part = app.world_mut().spawn((Mesh3d(mesh), RigidBody::Static, shape, Transform::default(), ChildOf(chair))).id();
        let run = |app: &mut App, ticks: usize| (0..ticks).for_each(|_| app.update());
        let hit = |app: &mut App, hard: f32| _ = app.world_mut().write_message(Blow { at: Vec3::ZERO, push: Vec3::X * hard, wide: 0.15, by: By::Hammer, on: Some(part) });
        let place = |app: &App| app.world().get::<Transform>(chair).unwrap().translation;
        run(&mut app, 30);
        assert!(app.world().get::<Breaks>(chair).is_some() && app.world().get::<Loose>(chair).is_none());
        hit(&mut app, 2.0);
        run(&mut app, 30);
        assert!(app.world().get::<Loose>(chair).is_none() && place(&app) == at.translation, "too light");
        hit(&mut app, 5.0);
        run(&mut app, 200);
        let there = place(&app);
        assert!(app.world().get::<Loose>(chair).is_some() && app.world().get::<RigidBody>(part).is_none());
        assert!(there.x > 0.05 && there.x < 5.0 && there.y > -0.2, "{there}");
        app.world_mut().write_message(Blow { at: there, push: Vec3::X * 25.0, wide: 0.15, by: By::Hammer, on: Some(chair) });
        run(&mut app, 10);
        assert_eq!(app.world_mut().query::<&Piece>().iter(app.world()).count(), 4);
        app.world_mut().write_message(ToGame::Mend);
        run(&mut app, 60);
        assert_eq!(place(&app), at.translation, "it stands where it stood");
        assert!(app.world().get::<Loose>(chair).is_none(), "it is still loose");
        assert!(app.world().get::<Stands>(chair).is_some(), "it does not stand");
        assert_eq!(app.world().get::<RigidBody>(part), Some(&RigidBody::Static));
        assert!(app.world().get::<Position>(part).unwrap().0.distance(at.translation) < 0.001 && app.world().get::<ColliderDisabled>(part).is_none());
        // And a second time.
        hit(&mut app, 25.0);
        run(&mut app, 10);
        assert_eq!(app.world_mut().query::<&Piece>().iter(app.world()).count(), 4);
    }

    /// Fourteen staves in a ring and two lids of four boards.
    fn barrel() -> Mesh {
        let mut all = block(Vec3::new(0.02, 0.8, 0.12), Vec3::X * 0.28);
        for i in 1..14 {
            all.merge(&block(Vec3::new(0.02, 0.8, 0.12), Vec3::X * 0.28).rotated_by(Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 14.0))).unwrap();
        }
        for (i, y) in (0..8).map(|i| (i % 4, if i < 4 { -0.37 } else { 0.37 })) {
            all.merge(&block(Vec3::new(0.45, 0.02, 0.11), Vec3::new(0.0, y, i as f32 * 0.115 - 0.1725))).unwrap();
        }
        all
    }

    /// Heaps of eleven barrels on ground that is a shell, with more ground a metre below, all broken at once: how many pieces end below the shell, of how many.
    fn sunk(heaps: usize) -> (usize, usize) {
        let high = |x: f32, z: f32| 1.0 + 0.12 * (x * 0.9).sin() + 0.10 * (z * 1.3).cos() + 0.1 * z;
        const SIDE: u32 = 40;
        let at = |i: u32, k: u32| (i as f32 * 0.5 - 10.0, k as f32 * 0.5 - 10.0);
        let points: Vec<Vec3> = (0..=SIDE).flat_map(|i| (0..=SIDE).map(move |k| at(i, k))).map(|(x, z)| Vec3::new(x, high(x, z), z)).collect();
        let faces: Vec<[u32; 3]> = (0..SIDE).flat_map(|i| (0..SIDE).map(move |k| i * (SIDE + 1) + k)).flat_map(|a| [[a, a + 1, a + SIDE + 2], [a, a + SIDE + 2, a + SIDE + 1]]).collect();
        let mut app = crate::player::motion::tests::world([(Collider::trimesh(points, faces), Transform::default())]);
        app.init_resource::<Hands>()
            .insert_resource(Switches::with(&["things_break"]))
            .add_message::<Blow>()
            .add_message::<Broke>().add_message::<Landed>()
            .add_message::<ToGame>()
            .add_message::<ToUi>()
            .add_systems(Update, make_ready)
            .add_systems(Update, splinters::fall)
            .add_systems(FixedUpdate, (suffer, stay_above).chain());
        app.world_mut().spawn((PlayerCamera::default(), Transform::from_xyz(0.0, 3.0, 4.0)));
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(barrel());
        let half = Vec3::new(0.29, 0.4, 0.29);
        let (mut below, mut all) = (0, 0);
        let mut took: Vec<f32> = vec![];
        for heap in 0..heaps {
            for i in 0..11 {
                let chance = |k: u32| pseudo_rand(heap as u32 * 97 + i * 7 + k) - 0.5;
                let at = Transform::from_xyz(chance(0) * 1.4, 1.7 + i as f32 * 0.45, chance(1) * 1.4).with_rotation(Quat::from_euler(EulerRot::XYZ, chance(2), chance(3) * 6.0, chance(4) * 3.0));
                let thing = app.world_mut().spawn((Name::new("Dock_Barrel_1"), at, Visibility::default())).id();
                let part = app.world_mut().spawn((Mesh3d(mesh.clone()), Transform::default(), ChildOf(thing))).id();
                let shape = Collider::cylinder(half.x, half.y * 2.0);
                let_go(&mut app.world_mut().commands(), thing, at, vec![(part, shape, Aabb3 { min: -half, max: half })], 210.0);
            }
            app.world_mut().flush();
            (0..150).for_each(|_| app.update());
            // Whole, and thick, they have to stay above by themselves.
            for at in app.world_mut().query_filtered::<&Transform, With<Breaks>>().iter(app.world()) {
                let p = at.translation;
                assert!(p.x.abs() > 9.9 || p.z.abs() > 9.9 || p.y > high(p.x, p.z), "a whole barrel went through: {p}");
            }
            app.world_mut().write_message(Blow { at: Vec3::new(0.0, 2.7, 3.0), push: Vec3::new(0.0, -5.0, -60.0), wide: 9.0, by: By::Hammer, on: None });
            for tick in 0..300 {
                let began = std::time::Instant::now();
                app.update();
                if tick < 90 {
                    took.push(began.elapsed().as_secs_f32() * 1000.0);
                }
            }
            for at in app.world_mut().query_filtered::<&Transform, With<Piece>>().iter(app.world()) {
                let p = at.translation;
                all += 1;
                below += usize::from(p.x.abs() < 9.9 && p.z.abs() < 9.9 && p.y < high(p.x, p.z) - 0.05);
            }
            let gone: Vec<Entity> = app.world_mut().query_filtered::<Entity, Or<(With<Piece>, With<Breaks>)>>().iter(app.world()).collect();
            gone.into_iter().for_each(|e| _ = app.world_mut().despawn(e));
            app.update();
        }
        took.sort_by(f32::total_cmp);
        println!("a tick in the first second and a half after the blow: mean {:.2} ms, one in a hundred {:.2}, longest {:.2}", took.iter().sum::<f32>() / took.len() as f32, took[took.len() * 99 / 100], took[took.len() - 1]);
        (below, all)
    }

    #[test]
    fn thirty_heaps_and_nothing_goes_through_the_ground() {
        let (below, all) = sunk(30);
        println!("kept above: {below} of {all}");
        assert!(all > 1500 && below == 0, "{below} of {all}");
    }

    /// Two boards for a seat, four legs, a high back.
    fn chair() -> Mesh {
        let mut all = block(Vec3::new(0.42, 0.03, 0.21), Vec3::new(0.0, 0.44, -0.105));
        all.merge(&block(Vec3::new(0.42, 0.03, 0.20), Vec3::new(0.0, 0.44, 0.105))).unwrap();
        for (x, z) in [(-0.19, -0.19), (-0.19, 0.19), (0.19, -0.19), (0.19, 0.19)] {
            all.merge(&block(Vec3::new(0.035, 0.42, 0.035), Vec3::new(x, 0.21, z))).unwrap();
        }
        for z in [-0.19, 0.19] {
            all.merge(&block(Vec3::new(0.035, 0.45, 0.035), Vec3::new(-0.19, 0.69, z))).unwrap();
        }
        all.merge(&block(Vec3::new(0.02, 0.12, 0.33), Vec3::new(-0.19, 0.85, 0.0))).unwrap();
        all
    }

    /// Hit from behind so high up and so hard, of the 18 it holds: where its own up points two seconds later.
    fn hit_at(high: f32, hard: f32) -> Vec3 {
        let mut app = crate::player::motion::tests::world([]);
        app.init_resource::<Hands>()
            .insert_resource(Switches::with(&["things_break"]))
            .add_message::<Blow>()
            .add_message::<Broke>().add_message::<Landed>()
            .add_message::<ToGame>()
            .add_message::<ToUi>()
            .add_systems(Update, make_ready)
            .add_systems(FixedUpdate, (suffer, touched, stay_above).chain());
        app.world_mut().spawn((PlayerCamera::default(), Transform::from_xyz(0.0, 1.6, 5.0)));
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(chair());
        let thing = app.world_mut().spawn((Name::new("House_kitchen_chair"), Stands, Transform::from_xyz(0.0, 0.01, 0.0), Visibility::default())).id();
        let part = app.world_mut().spawn((Mesh3d(mesh), RigidBody::Static, Collider::convex_hull_from_mesh(&chair()).unwrap(), Transform::default(), ChildOf(thing))).id();
        (0..30).for_each(|_| app.update());
        app.world_mut().write_message(Blow { at: Vec3::new(-0.3, high, 0.0), push: Vec3::X * hard, wide: 0.15, by: By::Hammer, on: Some(part) });
        (0..130).for_each(|_| app.update());
        assert!(app.world().get::<Loose>(thing).is_some(), "it broke, or never came loose");
        *app.world().get::<Transform>(thing).unwrap().up()
    }

    #[test]
    fn a_chair_hit_at_the_top_goes_over_and_a_nudge_at_the_seat_moves_it() {
        // Hard at the seat it trips over its own legs, as a real one does.
        let all = [(0.85, 12.0), (0.85, 7.0), (0.44, 7.0), (0.44, 5.0)].map(|(high, hard)| hit_at(high, hard));
        println!("up after 12 and 7 at the top, 7 and 5 at the seat: {all:.2?}");
        assert!(all[0].y < 0.4 && all[3].y > 0.95, "{all:?}");
    }

    #[test]
    fn it_is_said_why_a_piece_is_still_there() {
        let all = [(12.4, true, false), (3.0, false, false), (-5.0, false, false), (-5.0, true, true), (-0.1, true, false)];
        assert_eq!(stays(all.into_iter()), "Not yet due 2, the last in 12 s; due but looked at 1, held 1, for no reason 1.");
        // Whoever looks at the sky sees nothing of what lies about, wherever they stand among it.
        let eye = Transform::from_xyz(-4.0, 3.6, 12.0).looking_at(Vec3::new(-4.0, 30.0, 8.0), Vec3::Y);
        assert!([Vec3::new(-2.62, 1.14, 9.76), Vec3::new(-4.0, 2.0, 5.0), Vec3::new(-4.0, 2.0, 16.0)].iter().all(|p| unseen(&eye, *p)));
        assert!(!unseen(&Transform::from_xyz(-4.0, 3.6, 12.0).looking_at(Vec3::new(-4.0, 2.5, 0.0), Vec3::Y), Vec3::new(-2.62, 1.14, 9.76)));
    }

    #[test]
    fn pieces_do_not_throw_each_other_apart() {
        let (hoop, stave, ground) = (meets(true), meets(false), CollisionLayers::default());
        let heavy = CollisionLayers::new(crate::player::motion::MOVABLE, LayerMask::ALL);
        assert!(!hoop.interacts_with(stave) && !stave.interacts_with(stave) && !hoop.interacts_with(hoop));
        for solid in [ground, heavy] {
            assert!(hoop.interacts_with(solid) && stave.interacts_with(solid));
        }
    }

    #[test]
    fn only_what_is_hit_feels_it_and_a_blast_fades() {
        let (me, other) = (Entity::from_raw_u32(1).unwrap(), Entity::from_raw_u32(2).unwrap());
        let cut = Blow { at: Vec3::ZERO, push: Vec3::X * 9.0, wide: 0.15, by: By::Sword, on: Some(me) };
        assert_eq!((felt(&cut, me, Vec3::ZERO, 0.5), felt(&cut, other, Vec3::ZERO, 0.5)), (cut.push, Vec3::ZERO));
        let blast = Blow { at: Vec3::ZERO, push: Vec3::Y * 60_000.0, wide: 9.0, by: By::Blast, on: None };
        let at = |far: f32| felt(&blast, me, Vec3::X * far, 0.5).length();
        // She lands beside it at 2 m/s, and flies into the wall beside it at 30.
        let ship = |fast: f32| felt(&Blow { at: Vec3::ZERO, push: Vec3::X * fast * 2500.0, wide: 1.5, by: By::Ship, on: Some(other) }, me, Vec3::X * 1.1, 0.5).length();
        assert!(ship(2.0) < KINDS[2].holds && ship(30.0) > KINDS[1].holds, "{} {}", ship(2.0), ship(30.0));
        assert!(at(2.0) > KINDS[1].holds && at(8.0) < KINDS[2].holds && at(12.0) == 0.0);
    }
}
