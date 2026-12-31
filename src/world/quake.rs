//! The earth spell of the book (`spells.rs`; the owner's note 150). A click: a row of spikes of rock runs over the ground away from one,
//! throws up earth, lifts and breaks what stands there, and sinks back after a while. Held: a slab of rock rises, to stand behind and
//! to climb on. Both need ground under them: from water, boards and the like there comes a dull thud and no more.
//!
//! They are drawn with the paint of the land itself and carry in their corners what the ground is made of there (as `tiles.rs` has it:
//! sand, turf, rock, the open sky), so at the foot they have its colour and above it that of the rock.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::{SystemParam, SystemParamValidationError};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;

use super::day::Now;
use super::gusts::Shoved;
use super::hearing::{GroundMap, happens};
use super::layers::Layer;
use super::loose::Loose;
use super::painted::Painted;
use super::shots::{FALLS, Lit, Sort};
use super::spells::OCHRE;
use super::tiles::{Firm, Land};
use super::water::Sea;
use super::{Blow, By, Dust, Splash, Struck, pseudo_rand};
use crate::area::InArea;
use crate::feel::Feel;
use crate::health::{Harm, Health, Kind};
use crate::messages::ToUi;
use crate::player::motion::Motion;
use crate::player::{Jar, Player, PlayerCamera};
use crate::state::AppState;

/// Cast at least so strong it is the slab, else the row. A click is 1, a second of holding 2.
pub const SLAB: f32 = 1.3;
/// How many spikes there are to a row, metres and seconds from one to the next, and how far off the first is.
const MANY: u32 = 7;
const APART: f32 = 0.78;
const NEXT: f32 = 0.055;
const FIRST: f32 = 1.85;
/// Metres round a spike in which it hits.
const WIDE: f32 = 0.8;
/// How hard a spike hits what can break, in newton seconds: more than a barrel holds.
const PUSH: f32 = 34.0;
/// Kilograms it throws up at full speed.
const LIGHT: f32 = 60.0;
/// How near and how far the slab may come, from one's feet.
const NEAR: f32 = 1.8;
const FAR: f32 = 6.0;
/// So many stand at once; for one more the oldest goes.
const SLABS: usize = 3;
/// How far each goes on below the ground, in parts of its height.
const ROOT: f32 = 0.6;
/// And up to which part of its height the ground it broke through clings to it.
const SOILED: f32 = 0.06;
/// Corners to a ring.
const CORNERS: usize = 7;

/// Rise here: from these feet, seen from the eye along `look`, so many times as strong as a click.
#[derive(Message, Clone, Copy)]
pub struct Quake {
    pub feet: Vec3,
    pub eye: Vec3,
    pub look: Dir3,
    pub much: f32,
}

/// What the ground is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Earth {
    Sand,
    Soil,
    Rock,
}

impl Earth {
    const ALL: [Self; 3] = [Self::Sand, Self::Soil, Self::Rock];

    fn of(sand: f32, rock: f32) -> Self {
        if sand > 0.5 {
            Self::Sand
        } else if rock > 0.5 {
            Self::Rock
        } else {
            Self::Soil
        }
    }

    /// Sand, turf and rock of a corner that is so high, 0 at the ground and 1 at the top. What is left over is bare earth.
    fn amounts(self, high: f32) -> [f32; 3] {
        // Only a hand's breadth of the ground comes up with it: sand and earth on an upright face are drawn out into planks.
        let rock = (high / SOILED).clamp(0.0, 1.0);
        match self {
            Self::Sand => [1.0 - rock, 0.0, rock],
            Self::Soil => [0.0, 0.0, rock],
            Self::Rock => [0.0, 0.0, 1.0],
        }
    }
}

type Tri = [Vec3; 3];

/// The sides between rings of corners, from below upwards, and the lid. Each ring goes from +X over +Z.
fn skin(rings: &[Vec<Vec3>]) -> Vec<Tri> {
    let mut all = vec![];
    for two in rings.windows(2) {
        let many = two[0].len();
        for i in 0..many {
            let j = (i + 1) % many;
            all.extend([[two[0][i], two[1][i], two[0][j]], [two[0][j], two[1][i], two[1][j]]]);
        }
    }
    if let Some(top) = rings.last() {
        let middle = top.iter().sum::<Vec3>() / top.len() as f32;
        all.extend((0..top.len()).map(|i| [middle, top[(i + 1) % top.len()], top[i]]));
    }
    all
}

/// Corners round a place, none as far out as the next. In the rings of one seed each corner stays over the one below, or the sides
/// between them would be twisted; `rough` is how far each still goes its own way, in the `nth` ring another than in the last.
fn ring(high: f32, out: f32, seed: u32, nth: u32, rough: f32) -> Vec<Vec3> {
    (0..CORNERS as u32)
        .map(|i| {
            let r = |k: u32| pseudo_rand(seed.wrapping_mul(613).wrapping_add(i * 17 + k));
            let turn = (i as f32 + 0.55 * (r(0) - 0.5)) / CORNERS as f32 * std::f32::consts::TAU;
            let out = out * (0.80 + 0.40 * r(1)) * (1.0 + rough * (pseudo_rand(seed * 97 + nth * 131 + i * 29 + 7) - 0.5));
            let up = rough * 0.22 * (pseudo_rand(seed * 89 + nth * 57 + i * 41) - 0.5);
            Vec3::new(turn.cos() * out, high + up, turn.sin() * out)
        })
        .collect()
}

/// A spike one metre high, and its root: broken all over, and not straight.
fn spike(seed: u32) -> Vec<Tri> {
    const RINGS: [(f32, f32); 9] = [(-ROOT, 0.30), (0.0, 0.285), (SOILED, 0.275), (0.22, 0.25), (0.40, 0.195), (0.58, 0.165), (0.76, 0.10), (0.90, 0.062), (1.0, 0.018)];
    let rings: Vec<Vec<Vec3>> = (0u32..)
        .zip(RINGS)
        .map(|(k, (high, out))| {
            let above = high > SOILED;
            let off = Vec3::new(pseudo_rand(seed * 7 + k) - 0.5, 0.0, pseudo_rand(seed * 11 + k) - 0.5) * if above { 0.075 } else { 0.03 };
            ring(high, out, seed, k, if above { 0.34 } else { 0.0 }).into_iter().map(|p| p + off).collect()
        })
        .collect();
    skin(&rings)
}

const COLUMNS: u32 = 5;

/// The columns of a slab, one wide (x) and one high, each its rings. They lean, stand before and behind each other and break off at
/// different heights, but never so that one could not stand up there, and they reach into each other: no light comes through.
fn columns() -> Vec<Vec<Vec<Vec3>>> {
    const RINGS: [(f32, f32); 9] = [(-ROOT, 1.0), (0.0, 1.0), (SOILED, 0.98), (0.24, 1.0), (0.46, 0.93), (0.68, 0.95), (0.86, 0.90), (0.95, 0.82), (1.0, 0.64)];
    (0..COLUMNS)
        .map(|c| {
            let r = |k: u32| pseudo_rand(c * 71 + k + 900);
            let middle = (c as f32 + 0.5) / COLUMNS as f32 - 0.5;
            let high = 1.0 - 0.20 * (2.0 * middle).powi(2) - 0.16 * r(0);
            let leans = Vec3::new(0.03 * (r(2) - 0.5), 0.0, 0.16 * (r(3) - 0.5));
            let stands = Vec3::new(middle, 0.0, 0.13 * (r(1) - 0.5));
            (0u32..)
                .zip(RINGS)
                .map(|(k, (up, thin))| {
                    let one = ring(if up > 0.0 { up * high } else { up }, 1.0, c * 5 + 40, k, if up > SOILED { 0.26 } else { 0.0 });
                    one.into_iter().map(|p| Vec3::new(p.x * 0.165 * thin, p.y, p.z * 0.15 * thin) + stands + leans * up.max(0.0)).collect()
                })
                .collect()
        })
        .collect()
}

/// What one bumps into of a slab so wide and so high.
pub fn slab(size: Vec3) -> Collider {
    let hulls = columns().iter().filter_map(|c| Collider::convex_hull(&c.iter().flatten().map(|p| *p * size).collect::<Vec<_>>())).map(|c| (Vec3::ZERO, Quat::IDENTITY, c)).collect::<Vec<_>>();
    Collider::compound(hulls)
}

/// How large it is, for so strong a spell: as deep as it is wide counts, for its depth is a part of that.
pub fn large(much: f32) -> Vec3 {
    let grown = much - 1.0;
    let wide = 1.7 + 1.1 * grown;
    Vec3::new(wide, 1.15 + 0.40 * grown, wide)
}

/// A clod of earth, one across.
fn clod(seed: u32) -> Vec<Tri> {
    let rings = [ring(-0.35, 0.28, seed, 0, 0.0), ring(-0.05, 0.5, seed, 0, 0.0), ring(0.30, 0.30, seed, 0, 0.0)];
    let mut all = skin(&rings);
    let low = &rings[0];
    let middle = low.iter().sum::<Vec3>() / low.len() as f32;
    all.extend((0..low.len()).map(|i| [middle, low[i], low[(i + 1) % low.len()]]));
    all
}

/// The ground it has torn open: clods that lie round a spike one metre high.
fn heap(seed: u32) -> Vec<Tri> {
    const LUMPS: u32 = 12;
    (0..LUMPS)
        .flat_map(|i| {
            let r = |k: u32| pseudo_rand(seed * 311 + i * 19 + k);
            let turn = (i as f32 + 0.8 * (r(0) - 0.5)) / LUMPS as f32 * std::f32::consts::TAU;
            let (out, size) = (0.29 + 0.22 * r(1), 0.13 + 0.22 * r(2).powf(1.5));
            let at = Vec3::new(turn.cos() * out, 0.01 + 0.04 * r(3), turn.sin() * out);
            clod(i + seed * 3).into_iter().map(move |t| t.map(|p| p * Vec3::new(size, size * 0.7, size) + at))
        })
        .collect()
}

/// The same along a slab one wide.
fn long_heap() -> Vec<Tri> {
    (0..COLUMNS)
        .flat_map(|c| {
            let at = Vec3::X * ((c as f32 + 0.5) / COLUMNS as f32 - 0.5);
            heap(c + 1).into_iter().map(move |t| t.map(|p| p * Vec3::new(0.40, 0.55, 0.52) + at))
        })
        .collect()
}

/// With its cut faces, and the same kinds of numbers to a corner as the land has: so the card draws both alike.
fn mesh(tris: &[Tri], paint: impl Fn(f32) -> [f32; 3]) -> Mesh {
    let normals = tris.iter().flat_map(|t| [(t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y).to_array(); 3]).collect::<Vec<_>>();
    let points = tris.iter().flatten().map(|p| p.to_array()).collect::<Vec<_>>();
    // Darker at the foot, where less of the sky is seen.
    let colours = tris.iter().flatten().map(|p| { let [a, b, c] = paint(p.y); [a, b, c, 0.55 + 0.40 * p.y.clamp(0.0, 1.0)] }).collect::<Vec<[f32; 4]>>();
    let order = Indices::U16((0..points.len() as u16).collect());
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(order)
}

const SHAPES: u32 = 3;

/// All it is drawn with, made once: for each kind of ground three spikes, a slab, what they tear open, and a clod.
#[derive(Resource)]
pub struct Rocks {
    spikes: Vec<[Handle<Mesh>; SHAPES as usize]>,
    slabs: Vec<Handle<Mesh>>,
    heaps: Vec<[Handle<Mesh>; SHAPES as usize]>,
    long_heaps: Vec<Handle<Mesh>>,
    pub clods: Vec<Handle<Mesh>>,
    pub paint: Handle<Painted>,
}

fn prepare(mut commands: Commands, land: Res<Land>, mut meshes: ResMut<Assets<Mesh>>) {
    let slab: Vec<Tri> = columns().iter().flat_map(|c| skin(c)).collect();
    let (mut spikes, mut slabs, mut heaps, mut long_heaps, mut clods) = (vec![], vec![], vec![], vec![], vec![]);
    for earth in Earth::ALL {
        spikes.push(std::array::from_fn(|k| meshes.add(mesh(&spike(k as u32 + 1), |high| earth.amounts(high)))));
        slabs.push(meshes.add(mesh(&slab, |high| earth.amounts(high))));
        clods.push(meshes.add(mesh(&clod(5), |_| earth.amounts(0.0))));
        heaps.push(std::array::from_fn(|k| meshes.add(mesh(&heap(k as u32 + 1), |_| earth.amounts(0.0)))));
        long_heaps.push(meshes.add(mesh(&long_heap(), |_| earth.amounts(0.0))));
    }
    commands.insert_resource(Rocks { spikes, slabs, heaps, long_heaps, clods, paint: land.paint.clone() });
}

/// Rock that has come up: how long ago, how far it still is below its place, and what one bumps into meanwhile.
#[derive(Component)]
struct Risen {
    t: f32,
    /// Seconds it takes to come and to go, and those between.
    rises: f32,
    stays: f32,
    sinks: f32,
    up: Vec3,
    deep: f32,
    /// Metres it is below its place now.
    low: f32,
    solid: Option<Entity>,
    slab: bool,
}

impl Risen {
    /// How much of it is out of the ground: a little too much at first, as whatever comes quickly.
    fn out(&self) -> f32 {
        let gone = self.t - self.rises - self.stays;
        if self.t < self.rises {
            let k = 1.0 - self.t / self.rises;
            1.06 - 1.06 * k * k * k
        } else if gone < 0.0 {
            1.0 + 0.06 * (1.0 - ((self.t - self.rises) / 0.12).min(1.0))
        } else {
            1.0 - (gone / self.sinks).min(1.0).powf(1.6)
        }
    }

    fn sinks_now(&self) -> bool {
        self.t >= self.rises + self.stays
    }
}

/// The part of it one bumps into: there at once and at its full height, for so quick a thing one would else be inside.
#[derive(Component)]
struct Solid;

fn stand(
    mut commands: Commands,
    (time, camera): (Res<Time>, Single<&Transform, (With<PlayerCamera>, Without<Risen>)>),
    mut risen: Query<(Entity, &mut Risen, &mut Transform)>,
    asleep: Query<(Entity, &Transform), (With<Loose>, With<Sleeping>, Without<Risen>, Without<PlayerCamera>)>,
    mut ui: MessageWriter<ToUi>,
) {
    let mut said = false;
    for (one, mut it, mut at) in &mut risen {
        it.t += time.delta_secs();
        let low = it.deep * (1.0 - it.out());
        if low != it.low {
            // By the difference: its place may have moved with the middle of the numbers.
            at.translation += it.up * (it.low - low);
            it.low = low;
        }
        if !it.sinks_now() {
            continue;
        }
        if let Some(solid) = it.solid.take() {
            commands.entity(solid).despawn();
            for (thing, there) in &asleep {
                if there.translation.distance(at.translation) < it.deep + 1.0 {
                    commands.entity(thing).remove::<Sleeping>();
                }
            }
            if !std::mem::replace(&mut said, true) {
                ui.write(happens(&camera, "earth_sinks", at.translation, if it.slab { 0.8 } else { 0.4 }, 18.0));
            }
        }
        if it.t > it.rises + it.stays + it.sinks {
            commands.entity(one).despawn();
        }
    }
}

/// Earth thrown up: it flies, lies a moment and is gone.
#[derive(Component)]
struct Clod {
    vel: Vec3,
    spin: Vec3,
    floor: f32,
    lies: f32,
}

fn scatter(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Clod, &mut Transform)>) {
    let dt = time.delta_secs();
    for (one, mut clod, mut at) in &mut all {
        if clod.lies > 0.0 {
            clod.lies -= dt;
            if clod.lies <= 0.0 {
                commands.entity(one).despawn();
            } else if clod.lies < 0.5 {
                at.translation.y -= 0.12 * dt;
            }
            continue;
        }
        clod.vel.y -= FALLS * dt;
        at.translation += clod.vel * dt;
        at.rotate(Quat::from_scaled_axis(clod.spin * dt));
        if clod.vel.y < 0.0 && at.translation.y <= clod.floor {
            at.translation.y = clod.floor;
            clod.lies = 1.6;
        }
    }
}

/// What breaks out glows for a moment: by night one saw neither spikes nor slab come. It is the lamp there is for a flash (`shots.rs`),
/// so nothing is added to what is drawn; only the last one glows, and the light runs along with the row.
#[derive(Component)]
struct Glows {
    t: f32,
    lumens: f32,
}

/// Seconds until it is dark again.
const GLOWS: f32 = 1.1;

impl Glows {
    fn now(&self) -> f32 {
        self.lumens * (1.0 - self.t / GLOWS).clamp(0.0, 1.0).powi(2)
    }
}

/// The one that glows now, and how dark it is.
#[derive(SystemParam)]
struct Glowing<'w, 's> {
    before: Query<'w, 's, Entity, With<Glows>>,
    now: Res<'w, Now>,
}

/// By day a breath of it, by night so much that one sees what has risen. It moves on with the row: were each new, the lamp (`shots.rs`)
/// would always be a picture behind, with one that is gone.
fn glow(commands: &mut Commands, glowing: &Glowing, at: Vec3, much: f32) {
    let lumens = much * (0.5 + 2.5 * glowing.now.dark());
    let shines = (Glows { t: 0.0, lumens }, Lit { sort: Sort::Muzzle, colour: OCHRE, lumens }, Transform::from_translation(at));
    match glowing.before.iter().next() {
        Some(old) => _ = commands.entity(old).try_insert(shines),
        None => _ = commands.spawn((InArea, Name::new("Earth_Glow"), shines, Visibility::default())),
    }
}

fn fade(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Glows, &mut Lit)>) {
    for (one, mut glows, mut lit) in &mut all {
        glows.t += time.delta_secs();
        lit.lumens = glows.now();
        if glows.t >= GLOWS {
            commands.entity(one).try_despawn();
        }
    }
}

/// A row under way.
struct Row {
    at: Vec3,
    way: Vec3,
    much: f32,
    nth: u32,
    next: f32,
    /// Whom and what it has hit: nothing twice.
    hit: HashSet<Entity>,
}

/// To find the ground, and what stands on it.
#[derive(SystemParam)]
struct Around<'w, 's> {
    space: SpatialQuery<'w, 's>,
    firm: Firm<'w, 's>,
    map: Res<'w, GroundMap>,
    sea: Result<Sea<'w>, SystemParamValidationError>,
    names: Query<'w, 's, &'static Name>,
    parents: Query<'w, 's, &'static ChildOf>,
    owners: Query<'w, 's, &'static ColliderOf>,
    kinds: Query<'w, 's, &'static RigidBody>,
    mine: Query<'w, 's, (), With<Solid>>,
}

/// Floors of stone it breaks through as well: the laboratory's, the cave's and the cellar's.
fn stony(name: &str) -> bool {
    ["Lab_Hall", "Lab_White_Room", "Cave", "Cellar_Shell"].iter().any(|n| name.starts_with(n))
}

impl Around<'_, '_> {
    fn body(&self, part: Entity) -> Entity {
        self.owners.get(part).map_or(part, |o| o.body)
    }

    /// What stands fast there and is not rock of ours.
    fn fast(&self, part: Entity) -> bool {
        !self.mine.contains(part) && self.kinds.get(self.body(part)).is_ok_and(|k| k.is_static())
    }

    /// The ground below that place, no further down than this, if rock can come out of it.
    fn ground(&self, from: Vec3, down: f32) -> Result<(Vec3, Earth), Vec3> {
        let filter = SpatialQueryFilter::default();
        let Some(hit) = self.space.cast_ray_predicate(from, Dir3::NEG_Y, down, true, &filter, &|part| self.fast(part)) else { return Err(from - Vec3::Y * down) };
        let at = from - Vec3::Y * hit.distance;
        if hit.distance <= 0.0 || hit.normal.y < 0.5 || self.sea.as_ref().ok().and_then(|sea| sea.surface(at)).is_some_and(|top| top > at.y + 0.12) {
            return Err(at);
        }
        if self.firm.ground(at)(hit.entity) {
            let made = self.firm.cover(at).or_else(|| self.map.at(at).map(|c| [c.x, c.y, c.z]));
            return Ok((at, made.map_or(Earth::Soil, |[sand, _, rock]| Earth::of(sand, rock))));
        }
        let name = |e: Entity| self.names.get(e).is_ok_and(|n| stony(n));
        if name(hit.entity) || self.parents.get(hit.entity).is_ok_and(|p| name(p.parent())) { Ok((at, Earth::Rock)) } else { Err(at) }
    }

    /// Whether a wall stands between the two.
    fn walled(&self, from: Vec3, to: Vec3) -> bool {
        Dir3::new_and_length(to - from).is_ok_and(|(way, far)| self.space.cast_ray_predicate(from, way, far, true, &SpatialQueryFilter::default(), &|part| self.fast(part)).is_some())
    }
}

type Tells<'w> = (MessageWriter<'w, Harm>, MessageWriter<'w, Blow>, MessageWriter<'w, Struck>, MessageWriter<'w, Shoved>, MessageWriter<'w, Dust>, MessageWriter<'w, Splash>, MessageWriter<'w, ToUi>, MessageWriter<'w, Jar>);

fn rise(
    mut commands: Commands,
    (time, feel, rocks): (Res<Time>, Res<Feel>, Res<Rocks>),
    mut asked: MessageReader<Quake>,
    around: Around,
    player: Single<(Entity, &Motion), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    living: Query<(Entity, &GlobalTransform), With<Health>>,
    mut things: Query<(&ComputedMass, &mut LinearVelocity, &mut AngularVelocity), Without<RigidBodyDisabled>>,
    mut risen: Query<&mut Risen>,
    mut rows: Local<Vec<Row>>,
    glowing: Glowing,
    (mut harms, mut blows, mut struck, mut shoved, mut dusts, mut wet, mut ui, mut jars): Tells,
) {
    let (me, motion) = *player;
    // All that is hit about there, once each.
    let mut hits = |commands: &mut Commands, at: Vec3, wide: f32, way: Vec3, much: f32, hit: &mut HashSet<Entity>| {
        let middle = at + Vec3::Y * 0.5;
        for (one, place) in &living {
            if one != me && place.translation().distance(middle) < wide + 0.5 && hit.insert(one) {
                harms.write(Harm { on: one, much: feel.get("spells.earth_harm", 18.0) * much, kind: Kind::Blast, from: Some(at) });
            }
        }
        let mut near: Option<(f32, Entity)> = None;
        for part in around.space.shape_intersections(&Collider::sphere(wide), middle, Quat::IDENTITY, &SpatialQueryFilter::from_excluded_entities([me])) {
            let body = around.body(part);
            if body == me || around.mine.contains(body) || living.contains(body) || !hit.insert(body) {
                continue;
            }
            let push = (Vec3::Y * 0.8 + way * 0.6) * PUSH * much;
            blows.write(Blow { at, push, wide: 0.1, by: By::Hammer, on: Some(body) });
            let kind = around.kinds.get(body).copied().unwrap_or(RigidBody::Static);
            if kind.is_dynamic()
                && let Ok((mass, mut speed, mut spin)) = things.get_mut(body)
            {
                let goes = feel.get("spells.earth_lift", 5.0) * much * (LIGHT / mass.value().max(0.1)).min(1.0);
                speed.0 += Vec3::Y * goes + way * goes * 0.35;
                spin.0 += way.cross(Vec3::Y) * -0.5 * goes;
                commands.entity(body).remove::<Sleeping>();
            } else if kind.is_kinematic() {
                shoved.write(Shoved { body, push: way * 1.3 * much });
                let far = around.space.project_point_predicate(middle, true, &SpatialQueryFilter::default(), &|p| p == part).map_or(f32::MAX, |p| p.point.distance(middle));
                if near.is_none_or(|n| far < n.0) {
                    near = Some((far, body));
                }
            }
        }
        // A robot is many bodies: only the nearest feels the rock itself, the others the shove.
        if let Some((_, body)) = near {
            struck.write(Struck { body, at: middle, push: (way * 0.8 + Vec3::Y * 0.6) * 2.2 * much });
        }
    };

    for quake in asked.read() {
        let look = *quake.look;
        let way = look.with_y(0.0).try_normalize().unwrap_or((camera.rotation * Vec3::Y).with_y(0.0).normalize_or(Vec3::X));
        if quake.much < SLAB {
            rows.push(Row { at: quake.feet + way * (FIRST - APART), way, much: quake.much, nth: 0, next: 0.0, hit: default() });
            continue;
        }
        let far = around.space.cast_ray(quake.eye, quake.look, 9.0, true, &SpatialQueryFilter::from_excluded_entities([me])).map_or(NEAR + 1.0, |h| (h.distance * look.with_y(0.0).length()).clamp(NEAR, FAR));
        let there = quake.feet + way * far + Vec3::Y * 1.6;
        let Vec3 { x: wide, y: high, .. } = large(quake.much);
        let (at, earth) = match around.ground(there, 4.0) {
            Ok(found) if !around.walled(quake.feet + Vec3::Y * 0.9, found.0 + Vec3::Y * 0.9) => found,
            Ok((at, _)) | Err(at) => {
                dull(at, &around, &camera, (&mut dusts, &mut wet, &mut ui));
                continue;
            }
        };
        let side = way.cross(Vec3::Y);
        // On a slope it stands as low as its lower end.
        let low = [-0.4, 0.4].into_iter().filter_map(|k| around.ground(at + side * wide * k + Vec3::Y * 0.9, 1.8).ok()).map(|g| g.0.y).fold(at.y, f32::min);
        let stands = Transform::from_translation(at.with_y(low)).with_rotation(Quat::from_mat3(&Mat3::from_cols(side, Vec3::Y, side.cross(Vec3::Y)))).with_scale(Vec3::new(wide, high + (at.y - low) * 0.5, wide));
        let mut slabs: Vec<Mut<Risen>> = risen.iter_mut().filter(|r| r.slab && !r.sinks_now()).collect();
        slabs.sort_by(|a, b| b.t.total_cmp(&a.t));
        let over = (slabs.len() + 1).saturating_sub(SLABS);
        slabs.into_iter().take(over).for_each(|mut old| old.t = old.rises + old.stays);
        let solid = commands.spawn(((InArea, Layer::Things), Solid, Name::new("Earth_Slab"), RigidBody::Static, slab(stands.scale), stands.with_scale(Vec3::ONE))).id();
        let times = (0.22, feel.get("spells.earth_wall", 10.0), 1.3);
        show(&mut commands, &rocks, rocks.slabs[earth as usize].clone(), stands, Vec3::Y, times, Some(solid), true, 1.0);
        // The torn ground goes with it, and lies as high for a tall slab as for a low one.
        let torn = stands.with_translation(at.with_y(at.y.min(low + 0.12))).with_scale(Vec3::new(wide, 1.3, wide));
        show(&mut commands, &rocks, rocks.long_heaps[earth as usize].clone(), torn, Vec3::Y, times, None, false, 0.3);
        hits(&mut commands, at, wide * 0.5, way, 0.8, &mut default());
        for k in 0..6u32 {
            clods(&mut commands, &rocks, at + side * wide * (k as f32 / 5.0 - 0.5), way, earth, 1, motion.pos.x.to_bits().wrapping_add(k * 31));
        }
        dusts.write(Dust { at, push: Vec3::Y * 1.0, wide, puffs: 9 });
        jars.write(Jar { at, much: 0.55 * quake.much, reach: 6.0 });
        glow(&mut commands, &glowing, at - way * 1.6 + Vec3::Y * 1.3, 50_000.0);
        ui.write(happens(&camera, "earth_wall", before(at, way), 0.5 * quake.much, 18.0));
    }

    rows.retain_mut(|row| {
        row.next -= time.delta_secs();
        while row.next <= 0.0 {
            row.next += NEXT;
            let own = (row.at.x.to_bits() ^ row.at.z.to_bits()).wrapping_add(row.nth * 101);
            let r = |k: u32| pseudo_rand(own.wrapping_add(k));
            let side = row.way.cross(Vec3::Y);
            let on = row.at + row.way * APART;
            let aside = side * 0.30 * (r(0) - 0.5);
            let found = around.ground(on + aside + Vec3::Y * 1.2, 2.8);
            let (at, earth) = match found {
                Ok(found) if !around.walled(row.at + Vec3::Y * 0.5, found.0 + Vec3::Y * 0.5) => found,
                Ok((at, _)) | Err(at) => {
                    if row.nth == 0 {
                        dull(at, &around, &camera, (&mut dusts, &mut wet, &mut ui));
                    }
                    return false;
                }
            };
            row.at = on.with_y(at.y);
            let k = row.nth as f32 / (MANY - 1) as f32;
            let size = (0.55 + 0.75 * k) * (0.88 + 0.24 * r(1)) * row.much.sqrt();
            // They lean the way the row runs, and a little to all sides.
            let lean = Quat::from_scaled_axis(Vec3::Y.cross(row.way) * (0.38 + 0.16 * r(2)) + row.way * 0.5 * (r(3) - 0.5));
            let turn = lean * Quat::from_rotation_y(r(4) * 6.3);
            let stands = Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::new(size.max(0.75), size, size.max(0.75)));
            let shape = (row.nth % SHAPES) as usize;
            // Not into whoever has run after it or fallen on it.
            let clear = motion.pos.xz().distance(at.xz()) > 0.75;
            let hull = clear.then(|| Collider::convex_hull(&spike(shape as u32 + 1).iter().flatten().map(|p| *p * stands.scale).collect::<Vec<_>>())).flatten();
            let solid = hull.map(|hull| commands.spawn(((InArea, Layer::Things), Solid, Name::new("Earth_Spike"), RigidBody::Static, hull, stands.with_scale(Vec3::ONE))).id());
            // The first to come is the first to go.
            let times = (0.13, feel.get("spells.earth_stays", 3.0), 0.8);
            show(&mut commands, &rocks, rocks.spikes[earth as usize][shape].clone(), stands, turn * Vec3::Y, times, solid, false, 1.0);
            let torn = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(r(5) * 6.3)).with_scale(Vec3::splat(stands.scale.x));
            show(&mut commands, &rocks, rocks.heaps[earth as usize][shape].clone(), torn, Vec3::Y, times, None, false, 0.3);
            hits(&mut commands, at, WIDE, row.way, row.much, &mut row.hit);
            clods(&mut commands, &rocks, at, row.way, earth, 3, at.x.to_bits().wrapping_add(row.nth * 57));
            dusts.write(Dust { at: at + Vec3::Y * 0.1, push: Vec3::Y * 1.3 + row.way * 0.8, wide: 0.5, puffs: 3 });
            // Seven of them, so each only a little: together they are felt as the ground that breaks open.
            jars.write(Jar { at, much: 0.22 + 0.10 * k, reach: 4.0 });
            // From above and beside the row, on the side of whoever casts it: behind those before it, it lit only their backs.
            glow(&mut commands, &glowing, at - row.way * 0.9 + row.way.cross(Vec3::Y) * 1.1 + Vec3::Y * 1.5, 40_000.0);
            ui.write(happens(&camera, "earth_spike", over(at, size), 0.4 + 0.5 * k, 25.0));
            row.nth += 1;
            if row.nth >= MANY {
                return false;
            }
        }
        true
    });
}

/// Where a spike and a slab are heard from. Rock lets no sound through, and the ground they break is inside them as soon as they stand:
/// heard from there they are silent. So a spike sounds from over its tip, where those before it are not in the way, and a slab from
/// the side of whoever raises it.
fn over(at: Vec3, size: f32) -> Vec3 {
    at + Vec3::Y * (size + 0.35)
}

fn before(at: Vec3, way: Vec3) -> Vec3 {
    at - way * 0.9 + Vec3::Y * 0.9
}

/// Nothing comes: it is heard, and a little dust or water jumps.
fn dull(at: Vec3, around: &Around, camera: &Transform, (dusts, wet, ui): (&mut MessageWriter<Dust>, &mut MessageWriter<Splash>, &mut MessageWriter<ToUi>)) {
    match around.sea.as_ref().ok().and_then(|sea| sea.surface(at)).filter(|top| *top > at.y) {
        Some(top) => _ = wet.write(Splash { at: at.with_y(top), strength: 0.35 }),
        None => _ = dusts.write(Dust { at: at + Vec3::Y * 0.05, push: Vec3::Y * 0.5, wide: 0.5, puffs: 3 }),
    }
    ui.write(happens(camera, "earth_dull", at, 0.6, 18.0));
}

/// `high`: how much of a metre there is of it before it is made larger or smaller, so that it begins just below the ground.
#[allow(clippy::too_many_arguments)]
fn show(commands: &mut Commands, rocks: &Rocks, shape: Handle<Mesh>, stands: Transform, up: Vec3, (rises, stays, sinks): (f32, f32, f32), solid: Option<Entity>, slab: bool, high: f32) {
    let deep = stands.scale.y * high * 1.06;
    let low = stands.with_translation(stands.translation - up * deep);
    commands.spawn(((InArea, Layer::Things), Name::new("Earth_Rock"), Risen { t: 0.0, rises, stays, sinks, up, deep, low: deep, solid, slab }, Mesh3d(shape), MeshMaterial3d(rocks.paint.clone()), low));
}

fn clods(commands: &mut Commands, rocks: &Rocks, at: Vec3, way: Vec3, earth: Earth, many: u32, seed: u32) {
    for i in 0..many {
        let r = |k: u32| pseudo_rand(seed.wrapping_mul(389).wrapping_add(i * 23 + k));
        let out = Vec3::new(r(0) - 0.5, 0.0, r(1) - 0.5);
        let size = 0.05 + 0.10 * r(2) * r(2);
        let flies = Clod { vel: out * 3.4 + way * 0.9 + Vec3::Y * (2.2 + 2.4 * r(3)), spin: Vec3::new(r(4), r(5), r(6)) * 14.0 - 7.0, floor: at.y + size * 0.15, lies: 0.0 };
        let stands = Transform::from_translation(at + out * 0.4 + Vec3::Y * 0.05).with_rotation(Quat::from_rotation_y(r(7) * 6.3)).with_scale(Vec3::splat(size));
        commands.spawn(((InArea, Layer::Things), Name::new("Earth_Clod"), flies, Mesh3d(rocks.clods[earth as usize].clone()), MeshMaterial3d(rocks.paint.clone()), stands, bevy::light::NotShadowCaster));
    }
}

/// The pebble in the hand is of bare rock.
impl Rocks {
    pub fn pebble(&self) -> Handle<Mesh> {
        self.clods[Earth::Rock as usize].clone()
    }
}

pub struct QuakePlugin;

impl Plugin for QuakePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Quake>()
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Rocks>())
            .add_systems(Update, prepare.run_if(resource_exists::<Land>.and_then(not(resource_exists::<Rocks>))))
            .add_systems(Update, (rise.run_if(resource_exists::<Rocks>), stand, scatter, fade).chain().in_set(crate::state::Playing));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward(tris: &[Tri], of: impl Fn(Vec3) -> Vec3) -> usize {
        tris.iter().filter(|t| { let middle = (t[0] + t[1] + t[2]) / 3.0; (t[1] - t[0]).cross(t[2] - t[0]).dot(middle - of(middle)) > 0.0 }).count()
    }

    #[test]
    fn the_glow_goes_out_by_itself() {
        let now = |t: f32| Glows { t, lumens: 40_000.0 }.now();
        assert!(now(0.0) == 40_000.0 && now(0.55) < 15_000.0 && now(GLOWS) == 0.0 && now(5.0) == 0.0);
    }

    #[test]
    fn its_faces_look_outward_and_it_is_as_high_as_it_says() {
        for seed in 1..=SHAPES {
            let all = spike(seed);
            // Seen from a little below the middle of its axis, for the sides lean inward.
            let good = outward(&all, |p| Vec3::new(0.0, p.y - 0.3, 0.0));
            assert!(good * 100 >= all.len() * 95, "{good} of {}", all.len());
            let top = all.iter().flatten().map(|p| p.y).fold(f32::MIN, f32::max);
            assert!((0.95..1.05).contains(&top), "{top}");
        }
        for column in columns() {
            let all = skin(&column);
            let middle = column.iter().flatten().sum::<Vec3>() / (column.len() * CORNERS) as f32;
            assert!(outward(&all, |p| middle.with_y(p.y - 0.05)) * 100 >= all.len() * 95);
        }
        assert_eq!(outward(&clod(5), |_| Vec3::ZERO), clod(5).len());
        assert!(heap(1).len() < 700 && long_heap().iter().flatten().all(|p| p.y < 0.3 && p.x.abs() < 0.8));
    }

    /// In the first recording both rose in silence: they sounded from the ground inside them, and rock is tight.
    #[test]
    fn neither_sounds_from_inside_the_rock() {
        let (at, way, turn) = (Vec3::new(3.0, 1.0, -2.0), Vec3::X, Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::Y, Vec3::Z.cross(Vec3::Y))));
        let ear = Vec3::new(0.8, 2.6, -2.0);
        // Whether anything stands between the ear and that.
        let hidden = |hull: &Collider, turn: Quat, there: Vec3| {
            let to = there - ear;
            hull.cast_ray(at, turn, ear, to.normalize(), to.length(), true).is_some()
        };
        for seed in 1..=SHAPES {
            for size in [0.5_f32, 0.9, 1.4] {
                let scale = Vec3::new(size.max(0.75), size, size.max(0.75));
                let hull = Collider::convex_hull(&spike(seed).iter().flatten().map(|p| *p * scale).collect::<Vec<_>>()).unwrap();
                let lean = Quat::from_scaled_axis(Vec3::Y.cross(way) * 0.46);
                assert!(hidden(&hull, lean, at + Vec3::Y * 0.02), "the ground under it is hidden, or this test says nothing");
                assert!(!hidden(&hull, lean, over(at, size)), "spike {seed}, {size} m");
            }
        }
        for much in [SLAB, 2.0] {
            let hull = slab(large(much));
            assert!(hidden(&hull, turn, at + Vec3::Y * 0.02) && !hidden(&hull, turn, before(at, way)), "slab {much}");
        }
    }

    /// Without a gap a hand would go through, and flat enough to stand on.
    #[test]
    fn a_slab_is_closed_and_one_can_stand_on_it() {
        let spans: Vec<(f32, f32, f32)> = columns().iter().map(|c| {
            let of = |f: fn(f32, f32) -> f32, from: f32, k: fn(&Vec3) -> f32| c.iter().flatten().map(k).fold(from, f);
            (of(f32::min, f32::MAX, |p| p.x), of(f32::max, f32::MIN, |p| p.x), of(f32::max, f32::MIN, |p| p.y))
        }).collect();
        for two in spans.windows(2) {
            assert!(two[1].0 < two[0].1, "a gap between {two:?}");
            assert!((two[1].2 - two[0].2).abs() < 0.2, "a step between {two:?}");
        }
        assert!(spans[0].0 > -0.65 && spans[COLUMNS as usize - 1].1 < 0.65);
    }

    #[test]
    fn it_takes_the_colour_of_the_ground_and_is_rock_above() {
        for earth in Earth::ALL {
            assert_eq!(earth.amounts(1.0), [0.0, 0.0, 1.0]);
            assert!(earth.amounts(0.0).iter().sum::<f32>() <= 1.0);
        }
        assert_eq!((Earth::Sand.amounts(0.0), Earth::Soil.amounts(0.0)), ([1.0, 0.0, 0.0], [0.0; 3]));
        assert_eq!((Earth::of(0.9, 0.0), Earth::of(0.1, 0.8), Earth::of(0.2, 0.1)), (Earth::Sand, Earth::Rock, Earth::Soil));
    }

    /// The same kinds of numbers as the land's own mesh, or the card would have to learn it anew in the middle of the game.
    #[test]
    fn it_is_drawn_like_the_land() {
        use bevy::mesh::VertexAttributeValues;
        let mesh = mesh(&spike(1), |h| Earth::Soil.amounts(h));
        assert_eq!(mesh.attributes().count(), 3);
        assert!(matches!(mesh.attribute(Mesh::ATTRIBUTE_COLOR), Some(VertexAttributeValues::Float32x4(_))));
        assert!(matches!(mesh.indices(), Some(Indices::U16(_))));
    }

    #[test]
    fn it_comes_up_quickly_stays_and_goes_back() {
        let mut it = Risen { t: 0.0, rises: 0.13, stays: 3.0, sinks: 0.8, up: Vec3::Y, deep: 1.0, low: 1.0, solid: None, slab: false };
        let mut at = |t: f32| { it.t = t; (it.out(), it.sinks_now()) };
        assert!(at(0.0).0.abs() < 1e-5 && at(0.07).0 > 0.8);
        assert!((at(1.0).0 - 1.0).abs() < 1e-5 && !at(3.1).1);
        assert!(at(3.2).1 && at(3.5).0 < 0.9 && at(4.0).0 < 0.01);
    }

    #[test]
    fn boards_are_no_ground() {
        assert!(stony("Lab_Hall") && stony("Cellar_Shell"));
        assert!(["Dock_3", "Station_Porch", "Rowboat", "Lab_Gear", "Tent_Shell"].iter().all(|n| !stony(n)));
    }

    #[test]
    fn it_is_not_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(rise).initialize(&mut world);
        _ = IntoSystem::into_system(stand).initialize(&mut world);
        _ = IntoSystem::into_system(scatter).initialize(&mut world);
        _ = IntoSystem::into_system(fade).initialize(&mut world);
    }
}
