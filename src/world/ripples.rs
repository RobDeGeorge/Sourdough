//! Water that answers. A square of the sea around the player is a real wave
//! simulation: things push it, waves spread, bounce off posts and rocks, cross
//! each other and die away. `water.rs` lays the result over the open sea.

use avian3d::collision::collider::contact_query;
use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use std::time::Duration;

use super::origin::Shifted;
use super::brook::Body;
use super::water::Sea;
use super::tiles::{Heights, SMALLEST};
use super::{Drips, Splash, Spray, Stir, pseudo_rand};
use crate::area::CurrentArea;
use crate::player::motion::Motion;
use crate::player::{MoveMode, Player};
use crate::state::AppState;
use crate::switches::Switches;

/// Points along each side, and how far apart they are in metres.
const N: usize = 160;
const CELL: f32 = 0.16;
/// How fast ripples travel. Must stay under CELL / STEP / 1.42.
const SPEED: f32 = 1.7;
const STEP: f32 = 1.0 / 30.0;
/// Cells looked at in one picture, for things standing in the water. All of them at once, after a
/// jump to another place, held the world up for 35 to 65 ms. Walking asks for some 320 now and then.
const LOOKS: usize = 700;
/// And no longer than this in one picture: over a large land, between trees, one cell can cost
/// forty times what it does in the cove.
const LONG_ENOUGH: Duration = Duration::from_millis(2);

/// Metres above the water from which no ripple can be made out.
const TOO_HIGH: f32 = 20.0;

/// Narrow rings that spread at one time, `ring_wave` in sea_life.wesl.
pub const RINGS: usize = 16;
/// Seconds until nothing is left of one.
const RING_LASTS: f32 = 6.5;
/// Seconds between two, from legs or a bow. Together they make its wake.
const RING_EVERY: f32 = 0.24;

/// A plop, and what it became: its middle, seconds since, and how hard; 1 is a stone thrown in.
#[derive(Clone, Copy)]
struct Ring {
    at: Vec2,
    age: f32,
    hard: f32,
}

/// Metres over the water from which one feels for the ground.
const HIGH: f32 = 500.0;

/// Whether something stands in the water, or the ground comes up through it.
struct Feeler {
    probe: Collider,
    things: SpatialQueryFilter,
}

impl Feeler {
    fn new(grounds: &Query<Entity, With<Heights>>) -> Self {
        let loose = crate::player::motion::LOOSE | crate::player::motion::MOVABLE | super::boat::BOAT;
        Self { probe: Collider::sphere(CELL * 0.55), things: SpatialQueryFilter::from_mask(!loose).with_excluded_entities(grounds) }
    }

    fn solid(&self, at: Vec3, space: &SpatialQuery, grounds: &Query<Entity, With<Heights>>) -> bool {
        let ground = || {
            let reach = HIGH + CELL * 0.55;
            space.cast_ray_predicate(at + Vec3::Y * HIGH, Dir3::NEG_Y, reach, true, &default(), &|e| grounds.contains(e)).is_some()
        };
        !grounds.is_empty() && ground() || !space.shape_intersections(&self.probe, at, Quat::IDENTITY, &self.things).is_empty()
    }
}

/// Everything solid, and where it is.
type Solids<'w, 's> = Query<'w, 's, (&'static ColliderAabb, Option<&'static CollisionLayers>, &'static Position, &'static Rotation, &'static Collider)>;

/// What comes up to the water anywhere in the square, found with one question to the physics. Each cell then asks only what lies over
/// it. Asked cell by cell, through everything there is in the world, it was the dearest single thing of a walk: 1.25 ms in every
/// picture (1 January 2027). The answers are the same.
struct Nearby<'a> {
    grounds: Vec<Solid<'a>>,
    things: Vec<Solid<'a>>,
}

type Solid<'a> = (ColliderAabb, &'a Position, &'a Rotation, &'a Collider);

impl Feeler {
    fn nearby<'a>(&self, pool: &Pool, space: &SpatialQuery, solids: &'a Solids, grounds: &Query<Entity, With<Heights>>) -> Nearby<'a> {
        let from = (pool.corner.as_vec2() - 1.0) * CELL;
        let to = from + (N + 2) as f32 * CELL;
        let (low, high) = (pool.level - CELL, pool.level + CELL);
        let mut near = Nearby { grounds: vec![], things: vec![] };
        // Land may stand as high over the water as it likes, and is solid there; of other things only what touches the surface.
        space.aabb_intersections_with_aabb_callback(ColliderAabb::from_min_max(Vec3::new(from.x, low, from.y), Vec3::new(to.x, pool.level + HIGH, to.y)), |entity| {
            if let Ok((around, layers, at, turn, shape)) = solids.get(entity) {
                let found = (*around, at, turn, shape);
                if grounds.contains(entity) {
                    near.grounds.push(found);
                } else if around.min.y <= high && self.things.test(entity, layers.copied().unwrap_or_default()) {
                    near.things.push(found);
                }
            }
            true
        });
        near
    }

    /// As `solid`, from what is near.
    fn solid_here(&self, at: Vec3, near: &Nearby) -> bool {
        let wide = CELL * 0.55;
        let over = |all: &ColliderAabb, by: f32| all.min.x <= at.x + by && all.max.x >= at.x - by && all.min.z <= at.z + by && all.max.z >= at.z - by;
        near.grounds.iter().any(|(all, p, turn, shape)| over(all, 0.0) && shape.cast_ray(p.0, **turn, at + Vec3::Y * HIGH, Vec3::NEG_Y, HIGH + wide, true).is_some())
            || near.things.iter().any(|(all, p, turn, shape)| {
                over(all, wide) && all.min.y <= at.y + wide && all.max.y >= at.y - wide && touches(shape, p, turn, &self.probe, at, wide)
            })
    }
}

/// Whether the ball there touches it. Asked of a mesh, the engine looks for the nearest point of all of it, however far; here only the
/// faces about the ball are asked.
fn touches(shape: &Collider, p: &Position, turn: &Rotation, probe: &Collider, at: Vec3, wide: f32) -> bool {
    use avian3d::parry::query::PointQuery;
    #[cfg(feature = "measure")]
    if crate::trial::only_near()
        && let Some(mesh) = shape.shape_scaled().as_trimesh()
    {
        let here = turn.0.inverse() * (at - p.0);
        let about = avian3d::parry::bounding_volume::Aabb::from_half_extents(here, Vec3::splat(wide));
        return mesh.bvh().intersect_aabb(&about).any(|face| mesh.triangle(face).distance_to_local_point(here, true) <= wide);
    }
    contact_query::intersection_test(shape, p.0, *turn, probe, at, Quat::IDENTITY).unwrap_or(false)
}

/// The simulated square.
#[derive(Resource)]
pub struct Pool {
    height: Vec<f32>,
    speed: Vec<f32>,
    /// White water, 0 to 1: it spreads a little and is gone in seconds.
    foam: Vec<f32>,
    /// What stands in the water. Until somebody has looked, a cell counts as solid: no wave goes there.
    solid: Vec<bool>,
    seen: Vec<bool>,
    unseen: usize,
    /// World cell of the first corner.
    corner: IVec2,
    /// Which water this is now, and how high it stands.
    pub body: Body,
    level: f32,
    left_over: f32,
    last_player: Vec3,
    fresh: bool,
    /// The player is too high up to see it: nothing stirs it, and what still moves dies away.
    away: bool,
    /// The next cell to look at again for things standing in the water, and
    /// how high the sea stood when the last round began.
    again: usize,
    looked_at: f32,
    /// Slope of the surface, x and z, then foam, then how it is curved: below zero
    /// on a crest, which gathers light like a lens, above it in a trough. For the shaders.
    pub slopes: Handle<Image>,
    /// The oldest first.
    rings: Vec<Ring>,
    /// Anything moving at all? A still pool costs nothing.
    pub stirring: bool,
    /// Whether the square itself moves. Rings alone leave it at rest: a dolphin far off makes some every few seconds, and
    /// for each of them 25,600 cells were reckoned and handed over for as long as it lived.
    waves: bool,
    /// The picture for the shaders holds nothing but still water.
    flat: bool,
    /// Moved since the shader was last told.
    changed: bool,
}

impl Pool {
    /// Still water with one ring in it.
    #[cfg(test)]
    pub fn with_ring(at: Vec2) -> Self {
        let mut pool = tests::still();
        pool.ring(at, 1.0);
        pool
    }

    /// Corner and width in metres, for the shader, and whether there is anything to be seen in it.
    pub fn place(&self, seen: bool) -> Vec4 {
        let c = self.corner.as_vec2() * CELL;
        Vec4::new(c.x, c.y, N as f32 * CELL, if seen { 1.0 } else { 0.0 })
    }

    /// Whether the square round the player moves: that is always near enough to be seen.
    pub fn moves(&self) -> bool {
        self.waves
    }

    /// From now on it is another water: that lies still, and nobody has looked at it yet.
    fn become_water(&mut self, body: Body, level: f32) {
        // A stream leaves a pond and enters a pool at their own height, and rings go over from one to the other.
        let same = self.body != Body::Sea && body != Body::Sea && (level - self.level).abs() < 0.5;
        (self.body, self.level, self.looked_at, self.again) = (body, level, level, 0);
        for still in [&mut self.height, &mut self.speed, &mut self.foam] {
            still.fill(0.0);
        }
        if !same {
            self.rings.clear();
        }
        self.fresh = true;
        // For one more step, so that every shader hears of it.
        (self.stirring, self.waves) = (true, true);
    }

    /// Whether something at this height is at the surface of this water, and not of another above or below it.
    fn at_surface(&self, y: f32) -> bool {
        (y - self.level).abs() < 1.5
    }

    /// For the shaders: middle, g t^2 / 4, and how high in metres. After the last one all are zero. Only those that
    /// `sees` says yes to, for a middle and how far it goes round it.
    pub fn rings(&self, sees: impl Fn(Vec3, f32) -> bool) -> [Vec4; RINGS] {
        let mut out = [Vec4::ZERO; RINGS];
        // Never quite at rest while it lives, for the first zero ends the list.
        // Past the last, longest wave: x = 0.06 in `ring_wave`, at 11 to the metre.
        let round = |r: &Ring| (9.81 * 0.25 * r.age * r.age / (0.06 * 11.0)).sqrt() + 0.5;
        let seen = self.rings.iter().filter(|r| sees(Vec3::new(r.at.x, self.level, r.at.y), round(r)));
        for (to, ring) in out.iter_mut().zip(seen) {
            let left = 1.0 - ring.age / RING_LASTS;
            *to = ring.at.extend(9.81 * 0.25 * ring.age * ring.age).extend((0.012 * ring.hard * left * left).max(1e-6));
        }
        out
    }

    fn ring(&mut self, at: Vec2, hard: f32) {
        if self.away {
            return;
        }
        if self.rings.len() == RINGS {
            self.rings.remove(0);
        }
        self.rings.push(Ring { at, age: 0.0, hard: hard.min(2.2) });
        self.stirring = true;
    }

    /// Running water takes its rings along, each as fast as it goes there. So the ones that legs make one after
    /// the other lie in a row downstream.
    fn carry(&mut self, dt: f32, flow: impl Fn(Vec3) -> Vec3) {
        let level = self.level;
        self.rings.iter_mut().for_each(|r| r.at += flow(Vec3::new(r.at.x, level, r.at.y)).xz() * dt);
    }

    /// Whether the shaders' picture would be another one now. Still water that has only moved along with the player is the same.
    fn has_news(&mut self) -> bool {
        !std::mem::replace(&mut self.flat, !self.waves) || self.waves
    }

    /// Time passes for them; from high up, faster, as for the rest of the pool.
    fn spread(&mut self, dt: f32) {
        let dt = if self.away { dt * 8.0 } else { dt };
        self.rings.iter_mut().for_each(|r| r.age += dt);
        self.rings.retain(|r| r.age < RING_LASTS);
    }

    /// Move the square so that its first corner is at `want`. Water that stays in it goes on as it
    /// was; what is new to it is still, and nobody has looked there yet.
    fn shift(&mut self, want: IVec2) {
        let shift = want - self.corner;
        let all_new = self.fresh || shift.abs().max_element() >= N as i32;
        let old = (self.height.clone(), self.speed.clone(), self.foam.clone(), self.solid.clone(), self.seen.clone());
        self.unseen = 0;
        for y in 0..N as i32 {
            for x in 0..N as i32 {
                let to = (y * N as i32 + x) as usize;
                let from = IVec2::new(x, y) + if all_new { IVec2::ZERO } else { shift };
                (self.height[to], self.speed[to], self.foam[to], self.solid[to], self.seen[to]) = if !all_new && from.min_element() >= 0 && from.max_element() < N as i32 {
                    let from = (from.y * N as i32 + from.x) as usize;
                    (old.0[from], old.1[from], old.2[from], old.3[from], old.4[from])
                } else {
                    (0.0, 0.0, 0.0, true, false)
                };
                self.unseen += !self.seen[to] as usize;
            }
        }
        self.corner = want;
        self.fresh = false;
        self.changed = true;
    }

    /// Whether the player is far above it. It then comes to rest within a second, not at once, or
    /// the white water would vanish before their eyes, and begins anew when they come down.
    fn rests(&mut self, high: bool) -> bool {
        self.away = high;
        if high && !self.stirring {
            self.fresh = true;
        }
        high
    }

    /// Look at cells nobody has looked at, at most `LOOKS` and until it is `enough`, those nearest the middle first.
    fn look(&mut self, nearest: &[u32], enough: impl Fn() -> bool, solid: impl Fn(IVec2) -> bool) {
        let mut looks = LOOKS;
        for &i in nearest {
            let i = i as usize;
            if self.unseen == 0 || looks == 0 {
                break;
            }
            if !self.seen[i] {
                self.solid[i] = solid(self.corner + IVec2::new((i % N) as i32, (i / N) as i32));
                self.seen[i] = true;
                self.unseen -= 1;
                looks -= 1;
                if enough() {
                    break;
                }
            }
        }
        self.changed = true;
    }

    fn push(&mut self, at: Vec2, radius: f32, amount: impl Fn(Vec2) -> f32) {
        if self.away || self.body == Body::Runs {
            return;
        }
        let middle = at / CELL - self.corner.as_vec2();
        let reach = radius / CELL;
        for y in (middle.y - reach).floor().max(1.0) as usize..=(middle.y + reach).ceil().clamp(1.0, N as f32 - 2.0) as usize {
            for x in (middle.x - reach).floor().max(1.0) as usize..=(middle.x + reach).ceil().clamp(1.0, N as f32 - 2.0) as usize {
                let off = Vec2::new(x as f32, y as f32) - middle;
                let near = 1.0 - off.length() / reach;
                if near > 0.0 && !self.solid[y * N + x] {
                    self.speed[y * N + x] += amount(off / reach) * near * near * (3.0 - 2.0 * near);
                    (self.stirring, self.waves) = (true, true);
                }
            }
        }
    }

    fn whiten(&mut self, at: Vec2, radius: f32, amount: f32) {
        if self.away || self.body == Body::Runs {
            return;
        }
        let middle = at / CELL - self.corner.as_vec2();
        let reach = radius / CELL;
        let span = |m: f32| (m - reach).floor().clamp(1.0, N as f32 - 1.0) as usize..(m + reach).ceil().clamp(1.0, N as f32 - 1.0) as usize;
        for y in span(middle.y) {
            for x in span(middle.x) {
                let near = 1.0 - Vec2::new(x as f32, y as f32).distance(middle) / reach;
                if near > 0.0 && !self.solid[y * N + x] {
                    let foam = &mut self.foam[y * N + x];
                    *foam = (*foam + amount * near).min(1.2);
                    (self.stirring, self.waves) = (true, true);
                }
            }
        }
    }

    /// Waves on the coast hardly ever stop, so this runs all the time there:
    /// whole rows at once, to spare the checks on every single cell.
    fn step(&mut self) {
        if self.waves {
            self.wave();
        }
        if !self.waves && self.rings.is_empty() {
            self.stirring = false;
        }
    }

    fn wave(&mut self) {
        let k = (SPEED / CELL).powi(2) * STEP;
        let row = |y: usize| y * N..(y + 1) * N;
        for y in 1..N - 1 {
            let (up, here, down) = (&self.height[row(y - 1)], &self.height[row(y)], &self.height[row(y + 1)]);
            let (wall_up, wall, wall_down) = (&self.solid[row(y - 1)], &self.solid[row(y)], &self.solid[row(y + 1)]);
            let speed = &mut self.speed[row(y)];
            for x in 1..N - 1 {
                if wall[x] {
                    continue;
                }
                let h = here[x];
                // A wall sends the wave back: it reads as the same height.
                let side = |wall: bool, height: f32| if wall { 0.0 } else { height - h };
                speed[x] += k * (side(wall[x - 1], here[x - 1]) + side(wall[x + 1], here[x + 1]) + side(wall_up[x], up[x]) + side(wall_down[x], down[x]));
            }
        }
        let mut most = 0.0f32;
        let stays = if self.away { 0.85 } else { 1.0 };
        for y in 1..N - 1 {
            let (height, speed, foam) = (&mut self.height[row(y)], &mut self.speed[row(y)], &mut self.foam[row(y)]);
            let edge = y.min(N - 1 - y);
            for x in 1..N - 1 {
                // Waves leave by the edges rather than bouncing off them.
                let rim = edge.min(x).min(N - 1 - x);
                let keep = if rim >= 12 { 0.991 } else { 0.991 - 0.19 * (1.0 - rim as f32 / 12.0) };
                speed[x] *= keep * stays;
                height[x] = (height[x] + speed[x] * STEP) * 0.9980 * stays;
                if foam[x] > 0.0 {
                    // Bubbles burst, the last ones slowest.
                    foam[x] = (foam[x] * 0.9831 * stays - 0.0008).max(0.0);
                    most = most.max(foam[x] * 0.01);
                }
                most = most.max(height[x].abs()).max(speed[x].abs() * 0.1);
            }
        }
        self.changed = true;
        if most < 0.00015 {
            self.waves = false;
            self.height.fill(0.0);
            self.speed.fill(0.0);
            self.foam.fill(0.0);
        }
    }
}

pub struct RipplesPlugin;

impl Plugin for RipplesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Building), fill_pool)
            .add_systems(Update, (move_along, choose, follow, look_again, disturb, lap, run, publish).chain().in_set(crate::state::Playing));
    }
}

fn fill_pool(mut commands: Commands, area: Res<CurrentArea>, mut images: ResMut<Assets<Image>>) {
    let Some(level) = area.def.water_level_y else {
        commands.remove_resource::<Pool>();
        return;
    };
    let mut slopes = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0; N * N * 8],
        TextureFormat::Rgba16Float,
        RenderAssetUsages::default(),
    );
    slopes.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    commands.insert_resource(Pool {
        height: vec![0.0; N * N],
        speed: vec![0.0; N * N],
        foam: vec![0.0; N * N],
        solid: vec![true; N * N],
        seen: vec![false; N * N],
        unseen: N * N,
        corner: IVec2::splat(i32::MIN / 2),
        body: Body::Sea,
        level,
        again: 0,
        looked_at: level,
        left_over: 0.0,
        last_player: Vec3::ZERO,
        fresh: true,
        away: false,
        slopes: images.add(slopes),
        rings: vec![],
        stirring: false,
        waves: false,
        flat: false,
        changed: false,
    });
}

/// The middle of the numbers moves by whole cells, so every wave stays where it is.
fn cells(off: Vec3) -> IVec2 {
    (off.xz() / CELL).round().as_ivec2()
}

fn move_along(pool: Option<ResMut<Pool>>, mut shifts: MessageReader<Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    let Some(mut pool) = pool else { return };
    if off != Vec3::ZERO && !pool.fresh {
        pool.corner -= cells(off);
        // Or the player would seem to have waded half a kilometre in one step.
        pool.last_player -= off;
        pool.rings.iter_mut().for_each(|r| r.at -= off.xz());
    }
}

/// The sea, or the pond one comes to.
fn choose(pool: Option<ResMut<Pool>>, player: Query<&Transform, With<Player>>, sea: Sea) {
    let (Some(mut pool), Ok(player)) = (pool, player.single()) else { return };
    let Some((body, level)) = sea.around(player.translation) else { return };
    if body != pool.body {
        pool.become_water(body, level);
    }
    if body == Body::Runs {
        // It goes downhill, and we with it.
        pool.level = level;
    }
}

/// Keep the square around the player, moving it by whole cells so waves stay
/// put. Newly covered water is still, and is checked for things standing in it.
fn follow(
    pool: Option<ResMut<Pool>>,
    player: Query<&Transform, With<Player>>,
    space: SpatialQuery,
    (grounds, solids, switches): (Query<Entity, With<Heights>>, Solids, Option<Res<Switches>>),
    mut nearest: Local<Vec<u32>>,
) {
    #[cfg(feature = "measure")]
    {
        crate::trial::rings(5, 1.0);
        if crate::trial::no_rings() {
            return;
        }
    }
    let _watch = super::survey::watch("water: follow");
    let (Some(mut pool), Ok(player)) = (pool, player.single()) else { return };
    let high = (player.translation.y - pool.level).abs() > TOO_HIGH;
    // Running water has its rings and no waves of its own here: they would have to go downhill.
    if pool.rests(high) || pool.body == Body::Runs {
        return;
    }
    let want = (player.translation.xz() / CELL).round().as_ivec2() - IVec2::splat(N as i32 / 2);
    // Often, so that the checks come in small batches: a big one is a hitch.
    if pool.fresh || (want - pool.corner).abs().max_element() >= 2 {
        #[cfg(feature = "measure")]
        let t = Instant::now();
        pool.shift(want);
        #[cfg(feature = "measure")]
        crate::trial::rings(0, t.elapsed().as_secs_f64() * 1e6);
    }
    if pool.unseen == 0 {
        return;
    }
    if nearest.is_empty() {
        *nearest = from_the_middle();
    }
    let feeler = Feeler::new(&grounds);
    let level = pool.level;
    #[cfg(feature = "measure")]
    let t = Instant::now();
    let near = once(switches).then(|| feeler.nearby(&pool, &space, &solids, &grounds));
    #[cfg(feature = "measure")]
    {
        crate::trial::rings(1, t.elapsed().as_secs_f64() * 1e6);
        crate::trial::rings(4, near.as_ref().map_or(0, |n| n.grounds.len() + n.things.len()) as f64);
    }
    #[cfg(feature = "measure")]
    let before = pool.unseen;
    let begun = Instant::now();
    pool.look(&nearest, || begun.elapsed() > LONG_ENOUGH, |cell| {
        let at = cell.as_vec2() * CELL;
        // The player is not something the water has to go round.
        let here = Vec3::new(at.x, level, at.y);
        at.distance(player.translation.xz()) > 0.7 && near.as_ref().map_or_else(|| feeler.solid(here, &space, &grounds), |near| feeler.solid_here(here, near))
    });
    #[cfg(feature = "measure")]
    {
        crate::trial::rings(2, begun.elapsed().as_secs_f64() * 1e6);
        crate::trial::rings(3, (before - pool.unseen) as f64);
    }
}

/// Switch `rings_ask_once`.
fn once(switches: Option<Res<Switches>>) -> bool {
    switches.is_none_or(|switches| switches.on("rings_ask_once"))
}

/// Every cell of the square, the middle ones first.
fn from_the_middle() -> Vec<u32> {
    let mut cells: Vec<u32> = (0..(N * N) as u32).collect();
    let far = |i: u32| (IVec2::new((i as usize % N) as i32, (i as usize / N) as i32) - IVec2::splat(N as i32 / 2)).length_squared();
    cells.sort_by_key(|i| far(*i));
    cells
}

/// The tide covers some things and bares others: go over the square again, a
/// few cells a frame, whenever it has moved a hand's breadth.
fn look_again(
    pool: Option<ResMut<Pool>>,
    sea: Sea,
    player: Query<&Transform, With<Player>>,
    space: SpatialQuery,
    (grounds, solids, switches): (Query<Entity, With<Heights>>, Solids, Option<Res<Switches>>),
    late: Query<&Transform, (Added<Heights>, Without<Player>)>,
) {
    let _watch = super::survey::watch("water: look again");
    let (Some(mut pool), Ok(player)) = (pool, player.single()) else { return };
    // A pond knows no tide.
    let Some(level) = (if pool.body == Body::Sea { sea.level() } else { Some(pool.level) }) else { return };
    pool.level = level;
    // After a jump the ground under the square is set down piece by piece, and what was looked at
    // before it came counts as open water. While one walks it lies there long before.
    let reach = SMALLEST as f32 / 2.0 + N as f32 / 2.0 * CELL;
    if late.iter().any(|at| (at.translation - player.translation).xz().abs().max_element() < reach) {
        (pool.again, pool.looked_at) = (0, f32::MIN);
    }
    if pool.away || pool.fresh || pool.unseen > 0 || pool.body == Body::Runs {
        return;
    }
    if pool.again == 0 {
        if (pool.looked_at - level).abs() < 0.05 {
            return;
        }
        pool.looked_at = level;
    }
    let feeler = Feeler::new(&grounds);
    let near = once(switches).then(|| feeler.nearby(&pool, &space, &solids, &grounds));
    let begun = Instant::now();
    for _ in 0..2 * N {
        let i = pool.again;
        let at = (pool.corner + IVec2::new((i % N) as i32, (i / N) as i32)).as_vec2() * CELL;
        let at = Vec3::new(at.x, level, at.y);
        let solid = at.xz().distance(player.translation.xz()) > 0.7 && near.as_ref().map_or_else(|| feeler.solid(at, &space, &grounds), |near| feeler.solid_here(at, near));
        if solid != pool.solid[i] {
            (pool.solid[i], pool.height[i], pool.speed[i]) = (solid, 0.0, 0.0);
        }
        pool.again = (i + 1) % (N * N);
        if pool.again == 0 || begun.elapsed() > LONG_ENOUGH {
            break;
        }
    }
}

/// Where waves can break: water with something steep standing behind it.
#[derive(Default)]
struct Breakers {
    found: Vec<Breaker>,
    next: Vec<Breaker>,
    row: usize,
    wait: f32,
    count: u32,
    /// The square and the level being searched, and whether that is finished:
    /// rocks stay where they are.
    of: (IVec2, f32),
    done: bool,
}

#[derive(Clone, Copy)]
struct Breaker {
    at: Vec2,
    depth: f32,
    /// 0 a thin post, 1 a boulder.
    bulk: f32,
}

/// Rows searched for breakers in a frame: the whole square in under a second.
const ROWS: usize = 4;

/// Waves come in and break on whatever stands in them. Big rocks throw them
/// up in spray; round a post they only slap.
fn lap(pool: Option<ResMut<Pool>>, time: Res<Time>, space: SpatialQuery, mut known: Local<Breakers>, mut sprays: MessageWriter<Spray>, mut shifts: MessageReader<Shifted>) {
    let _watch = super::survey::watch("water: lap");
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        known.of.0 -= cells(off);
        let known = &mut *known;
        known.found.iter_mut().chain(&mut known.next).for_each(|b| b.at -= off.xz());
    }
    let Some(mut pool) = pool else { return };
    // No surf on a pond.
    if pool.away || pool.body != Body::Sea {
        return;
    }
    let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
    if known.done && (known.of.0 != pool.corner || (known.of.1 - pool.level).abs() > 0.03) {
        known.done = false;
    }
    // Where nobody has looked yet counts as solid, and would be taken for a rock.
    for _ in 0..if known.done || pool.unseen > 0 { 0 } else { ROWS } {
        if known.row == 0 {
            known.of = (pool.corner, pool.level);
        }
        let y = known.row.clamp(4, N - 8);
        for x in 4..N - 4 {
            // Waves run landwards, towards +z.
            if pool.solid[y * N + x] || !pool.solid[(y + 1) * N + x] {
                continue;
            }
            let at = (pool.corner + IVec2::new(x as i32, y as i32)).as_vec2() * CELL;
            let top = Vec3::new(at.x, pool.level + 0.02, at.y);
            // Nothing below at all means this is under the land, not on the sea.
            let Some(bed) = space.cast_ray(top, Dir3::NEG_Y, 12.0, false, &filter) else { continue };
            let behind = Vec3::new(at.x, pool.level + 1.5, at.y + 0.45);
            let rises = space.cast_ray(behind, Dir3::NEG_Y, 1.5, true, &filter).map_or(0.0, |h| 1.5 - h.distance + bed.distance);
            // A beach rises too, but a wave only runs up it.
            if bed.distance < 0.10 || rises < 0.30 {
                continue;
            }
            let solid = (0..5).flat_map(|dy| (-3i32..=3).map(move |dx| (dx, dy))).filter(|(dx, dy)| pool.solid[(y + dy) * N + (x as i32 + dx) as usize]);
            let bulk = (solid.count() as f32 / 20.0).min(1.0);
            known.next.push(Breaker { at, depth: bed.distance, bulk });
        }
        known.row = y + 1;
        if known.row > N - 8 {
            known.row = 0;
            known.found = std::mem::take(&mut known.next);
            known.done = true;
            break;
        }
    }
    known.wait -= time.delta_secs();
    if known.wait > 0.0 || known.found.is_empty() {
        return;
    }
    known.wait = 0.06;
    let t = time.elapsed_secs_wrapped();
    for _ in 0..4 {
        known.count = known.count.wrapping_add(1);
        let seed = known.count.wrapping_mul(131);
        let r = |i: u32| pseudo_rand(seed.wrapping_add(i));
        let Breaker { at, depth, bulk } = known.found[(r(0) * known.found.len() as f32) as usize % known.found.len()];
        // Sets of waves: every so often a place gets a big one.
        let wave = (t * 1.1 - at.y * 0.35 + at.x * 0.12).sin() * 0.65 + (t * 0.23 + at.x * 0.07).sin() * 0.35;
        if wave < 0.35 {
            continue;
        }
        let force = (wave - 0.15) * bulk * (0.35 + depth).min(1.0) * (0.5 + 0.8 * r(2));
        pool.push(at, 0.5, |_| 0.9 * (0.25 + force));
        pool.whiten(at, 0.35 + 0.9 * force, 0.25 + 0.8 * force);
        if force > 0.12 {
            sprays.write(Spray {
                at: Vec3::new(at.x, pool.level + 0.05, at.y),
                push: Vec3::new((r(3) - 0.5) * 0.8, 1.6 + 3.4 * force, -0.5 - 0.6 * r(4)),
                drops: (10.0 + 70.0 * force) as u32,
                wide: 0.25 + 0.6 * force,
                mist: force.min(1.0),
            });
        }
        known.wait = 0.08 + 0.22 * r(5);
        return;
    }
}

fn disturb(
    pool: Option<ResMut<Pool>>,
    time: Res<Time>,
    player: Query<(&Transform, &MoveMode, &Motion), With<Player>>,
    mut splashes: ParamSet<(MessageReader<Splash>, MessageWriter<Splash>)>,
    mut sprays: MessageWriter<Spray>,
    drips: Res<Drips>,
    mut step: Local<bool>,
    mut quiet: Local<f32>,
    mut stirs: MessageReader<Stir>,
    sea: Sea,
) {
    let (Some(mut pool), Ok((player, mode, motion))) = (pool, player.single()) else { return };
    let dt = time.delta_secs().clamp(0.001, 0.05);
    let at = player.translation;
    let moved = at - pool.last_player;
    pool.last_player = at;
    let level = pool.level;
    // On the bank of a stream the feet can be lower than its water, and still dry.
    let runs = pool.body == Body::Runs;
    let deep = if runs && sea.here(at).is_none_or(|(body, _)| body != Body::Runs) { 0.0 } else { level - (at.y - motion.half()) };
    let pace = moved.xz().length() / dt;
    let flow = if pool.body == Body::Sea { Vec2::ZERO } else { sea.flow(at).xz() };
    pool.carry(dt, |p| sea.flow(p));
    *quiet += dt;
    // Swimming at the surface, or wading: a ring for every stroke or step.
    let wet = *mode == MoveMode::Walk && deep > 0.0 && at.y + motion.half() > level - 0.1;
    // Who stands still in a stream has the water going past, and that makes rings as well.
    let past = (moved.xz() / dt - flow).length();
    if wet && past > 0.4 && pace < 15.0 && *quiet > RING_EVERY {
        *quiet = 0.0;
        pool.ring(at.xz(), (0.22 + 0.10 * past).min(0.7) * (deep / 0.2).clamp(0.2, 1.0));
    }
    // Wading: water heaps up in front of the legs and drops away behind.
    if *mode == MoveMode::Walk && deep > 0.0 && deep < 2.0 && pace > 0.2 && pace < 15.0 {
        let way = moved.xz().normalize();
        // Two legs, taking turns.
        let stride = (time.elapsed_secs() * 7.0).sin();
        let foot = at.xz() + way.perp() * 0.14 * stride.signum();
        let strength = pace.min(6.0) * 13.0 * dt * (0.5 + 0.5 * stride.abs());
        pool.push(foot, 0.42, |off| off.dot(way) * strength);
        // Each leg kicks up its own as it comes down; running does it best.
        let down = stride > 0.0;
        if down != *step && pace > 1.5 && deep < 1.1 {
            *step = down;
            let hard = (pace / 5.0).min(1.7) * (deep / 0.15).min(1.0);
            sprays.write(Spray {
                at: Vec3::new(foot.x, level + 0.02, foot.y) + Vec3::new(way.x, 0.0, way.y) * 0.18,
                push: Vec3::new(way.x, 0.0, way.y) * pace * 0.45 + Vec3::Y * (0.7 + 0.9 * hard),
                drops: (5.0 + 15.0 * hard) as u32,
                wide: 0.22,
                mist: if hard > 1.0 { 0.25 } else { 0.0 },
            });
            pool.whiten(foot, 0.35, 0.30 * hard);
        }
    }
    // Jumping in.
    let feet_were = deep + moved.y;
    if *mode == MoveMode::Walk && deep > 0.05 && feet_were <= 0.05 && motion.vel.y < -1.8 && pace < 15.0 {
        let strength = (-motion.vel.y * 0.26).min(2.2);
        splashes.p1().write(Splash { at: at.with_y(level), strength });
    }
    for at in drips.0.iter().filter(|at| pool.at_surface(at.y)).copied().collect::<Vec<_>>() {
        pool.push(at.xz(), 0.20, |_| -0.22);
    }
    for stir in stirs.read() {
        if pool.body != Body::Sea && !pool.at_surface(stir.at.y) {
            continue;
        }
        let push = stir.push.xz();
        pool.push(stir.at.xz(), stir.radius, |off| off.dot(push));
        let hard = push.length() / dt;
        if hard > 0.7 && *quiet > RING_EVERY {
            *quiet = 0.0;
            pool.ring(stir.at.xz(), (hard * 0.12).min(0.6));
        }
        if hard > 4.5 {
            pool.whiten(stir.at.xz(), stir.radius * 0.7, ((hard - 4.5) * 0.35 * dt).min(0.08));
        }
    }
    for hit in splashes.p0().read() {
        if !pool.at_surface(hit.at.y) {
            continue;
        }
        let s = hit.strength;
        pool.ring(hit.at.xz(), s);
        pool.push(hit.at.xz(), 0.25 + 0.15 * s.min(2.0), |_| -2.6 * s);
        pool.whiten(hit.at.xz(), 0.25 + 0.42 * s, 0.35 + 0.5 * s);
    }
}

fn run(pool: Option<ResMut<Pool>>, time: Res<Time>) {
    let Some(mut pool) = pool else { return };
    if !pool.stirring {
        return;
    }
    pool.spread(time.delta_secs());
    pool.left_over = (pool.left_over + time.delta_secs()).min(STEP * 2.0);
    while pool.left_over >= STEP {
        pool.left_over -= STEP;
        pool.step();
    }
}

/// The shader's half-size numbers. Rounded down, and nothing past 65000 comes.
fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let size = (bits & 0x7fff_ffff) >> 13;
    let sign = (bits >> 16 & 0x8000) as u16;
    // Under 0.00006 counts as nothing.
    if size < 113 << 10 { sign } else { sign | (size - (112 << 10)) as u16 }
}

fn publish(pool: Option<ResMut<Pool>>, mut images: ResMut<Assets<Image>>) {
    let _watch = super::survey::watch("water: publish");
    let Some(mut pool) = pool else { return };
    if !pool.changed {
        return;
    }
    pool.changed = false;
    if !pool.has_news() {
        return;
    }
    let Some(mut image) = images.get_mut(&pool.slopes) else { return };
    let Some(data) = image.data.as_mut() else { return };
    for y in 1..N - 1 {
        for x in 1..N - 1 {
            let i = y * N + x;
            let side = |j: usize| if pool.solid[j] { pool.height[i] } else { pool.height[j] };
            let dx = (side(i + 1) - side(i - 1)) / (2.0 * CELL);
            let dz = (side(i + N) - side(i - N)) / (2.0 * CELL);
            // With the corners, or a round ring draws a square one. A post holds no water to be curved.
            let next = side(i + 1) + side(i - 1) + side(i + N) + side(i - N);
            let corners = side(i + N + 1) + side(i + N - 1) + side(i - N + 1) + side(i - N - 1);
            let curved = if pool.solid[i] { 0.0 } else { (4.0 * next + corners - 20.0 * pool.height[i]) / (6.0 * CELL * CELL) };
            for (k, value) in [dx, dz, pool.foam[i], curved].into_iter().enumerate() {
                data[i * 8 + k * 2..i * 8 + k * 2 + 2].copy_from_slice(&half(value).to_le_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// Hills that come up out of the water, posts, leaning beams and rocks over, in and under the surface, and a
    /// barrel that counts as nothing: one question for the whole square says of every cell what a question for each says.
    #[test]
    fn asked_once_the_answers_are_the_same() {
        let r = |i: u32| pseudo_rand(i.wrapping_mul(97).wrapping_add(13));
        let mut solids = vec![];
        for i in 0..60 {
            let n = i * 9;
            let shape = match i % 3 {
                0 => Collider::cuboid(0.2 + r(n), 0.2 + 2.0 * r(n + 1), 0.2 + r(n + 2)),
                1 => Collider::sphere(0.1 + 0.8 * r(n)),
                _ => Collider::cylinder(0.1 + 0.3 * r(n), 1.0 + 2.0 * r(n + 1)),
            };
            let turn = Quat::from_euler(EulerRot::XYZ, r(n + 3) * 3.0, r(n + 4) * 3.0, r(n + 5) * 3.0);
            solids.push((shape, Transform::from_xyz(r(n + 6) * 26.0, -41.0 + 2.5 * r(n + 7), r(n + 8) * 26.0).with_rotation(turn)));
        }
        let mut app = crate::player::motion::tests::world(solids);
        // Well under the world's own floor, which reaches no further down than a metre or so.
        let level = -40.0;
        let heights: Vec<Vec<f32>> = (0..17).map(|x| (0..17).map(|z| (x as f32 * 0.9).sin() * 1.5 + (z as f32 * 0.7).cos() * 1.5).collect()).collect();
        app.world_mut().spawn((Heights, RigidBody::Static, Collider::heightfield(heights, Vec3::new(16.0, 1.0, 16.0)), Transform::from_xyz(8.0, level, 8.0)));
        app.world_mut().spawn((Collider::sphere(1.0), RigidBody::Static, CollisionLayers::new(crate::player::motion::LOOSE, LayerMask::ALL), Transform::from_xyz(20.0, level, 20.0)));
        for _ in 0..3 {
            app.update();
        }
        let (wrong, solid, asked) = app
            .world_mut()
            .run_system_once(move |space: SpatialQuery, solids: Solids, grounds: Query<Entity, With<Heights>>| {
                let pool = Pool { level, ..still() };
                let feeler = Feeler::new(&grounds);
                let near = feeler.nearby(&pool, &space, &solids, &grounds);
                assert!(near.grounds.len() == 1 && near.things.len() > 5, "{} and {}", near.grounds.len(), near.things.len());
                let all: Vec<_> = (0..N * N).map(|i| Vec3::new((i % N) as f32 * CELL, level, (i / N) as f32 * CELL)).map(|at| (at, feeler.solid(at, &space, &grounds), feeler.solid_here(at, &near))).collect();
                (all.iter().filter(|a| a.1 != a.2).map(|a| a.0).collect::<Vec<_>>(), all.iter().filter(|a| a.1).count(), all.len())
            })
            .unwrap();
        assert!(wrong.is_empty(), "{} of {asked} are not the same, the first at {}", wrong.len(), wrong[0]);
        assert!(solid > asked / 20 && solid < asked * 3 / 4, "{solid} of {asked} are solid: that tries nothing");
    }

    pub(super) fn still() -> Pool {
        Pool {
            height: vec![0.0; N * N],
            speed: vec![0.0; N * N],
            foam: vec![0.0; N * N],
            solid: vec![false; N * N],
            seen: vec![true; N * N],
            unseen: 0,
            corner: IVec2::ZERO,
            body: Body::Sea,
            level: 0.0,
            again: 0,
            looked_at: 0.0,
            left_over: 0.0,
            last_player: Vec3::ZERO,
            fresh: false,
            away: false,
            slopes: Handle::default(),
            rings: vec![],
            stirring: false,
            waves: false,
            flat: false,
            changed: false,
        }
    }

    /// A post at one cell of the world, found wherever the square is.
    fn post(cell: IVec2) -> bool {
        cell == IVec2::new(500 + 80, 500 + 90)
    }

    #[test]
    fn rings_alone_leave_the_square_at_rest_and_a_push_wakes_it() {
        let mut pool = still();
        assert!(pool.has_news() && !pool.has_news(), "still water is handed over once");
        pool.ring(Vec2::new(300.0, 0.0), 1.0);
        for _ in 0..30 {
            pool.spread(STEP);
            pool.step();
        }
        assert!(pool.stirring && !pool.waves && !pool.changed && pool.rings(|_, _| true)[0].w > 0.0);
        assert!(pool.rings(|at, _| at.x < 200.0) == [Vec4::ZERO; RINGS]);
        pool.push(Vec2::splat(N as f32 * 0.5 * CELL), 0.4, |_| -2.0);
        pool.step();
        assert!(pool.waves && pool.changed && pool.has_news() && pool.has_news());
        for _ in 0..3000 {
            pool.spread(STEP);
            pool.step();
        }
        // Once more, or the last of it would stay in the picture.
        assert!(!pool.waves && !pool.stirring && pool.has_news() && !pool.has_news());
        pool.become_water(Body::Still(0), 3.0);
        assert!(pool.waves && pool.has_news());
    }

    #[test]
    fn rings_live_a_while_the_newest_are_kept_and_then_the_water_is_still() {
        let mut pool = still();
        for n in 0..RINGS + 3 {
            pool.ring(Vec2::new(n as f32, 0.0), 1.0);
            pool.spread(0.1);
        }
        let told = pool.rings(|_, _| true);
        assert!(told.iter().all(|r| r.w > 0.0) && told[0].x == 3.0 && told[0].z > told[RINGS - 1].z);
        pool.step();
        assert!(pool.stirring);
        pool.spread(RING_LASTS);
        assert!(pool.rings(|_, _| true) == [Vec4::ZERO; RINGS]);
        pool.step();
        assert!(!pool.stirring);
    }

    #[test]
    fn after_a_jump_it_looks_a_little_at_a_time_and_near_the_feet_first() {
        let (mut pool, nearest) = (still(), from_the_middle());
        pool.shift(IVec2::splat(500));
        assert_eq!(pool.unseen, N * N);
        pool.look(&nearest, || false, post);
        assert_eq!(pool.unseen, N * N - LOOKS);
        // Four metres of water round the feet are not there yet, two are; the post is among them.
        assert!((0..N * N).filter(|i| pool.seen[*i]).all(|i| Vec2::new((i % N) as f32 - 80.0, (i / N) as f32 - 80.0).length() < 16.0));
        assert!(pool.solid[90 * N + 80] && !pool.solid[80 * N + 80] && pool.solid[10 * N + 10]);
        let mut pictures = 1;
        while pool.unseen > 0 {
            pool.look(&nearest, || false, post);
            pictures += 1;
        }
        assert_eq!(pictures, (N * N).div_ceil(LOOKS));
        assert_eq!(pool.solid.iter().filter(|s| **s).count(), 1);
    }

    #[test]
    fn where_looking_is_dear_it_stops_sooner_and_still_gets_there() {
        let (mut pool, nearest) = (still(), from_the_middle());
        pool.shift(IVec2::splat(500));
        pool.look(&nearest, || true, post);
        assert_eq!((pool.unseen, pool.seen[80 * N + 80]), (N * N - 1, true));
        while pool.unseen > 0 {
            pool.look(&nearest, || true, post);
        }
        assert_eq!(pool.solid.iter().filter(|s| **s).count(), 1);
    }

    #[test]
    fn walking_on_keeps_the_waves_and_looks_at_the_new_rows_at_once() {
        let (mut pool, nearest) = (still(), from_the_middle());
        pool.shift(IVec2::splat(500));
        while pool.unseen > 0 {
            pool.look(&nearest, || false, post);
        }
        pool.height[70 * N + 60] = 0.3;
        pool.shift(IVec2::new(502, 499));
        assert_eq!((pool.unseen, pool.height[71 * N + 58]), (N * N - (N - 2) * (N - 1), 0.3));
        pool.look(&nearest, || false, post);
        assert_eq!(pool.unseen, 0);
        assert!(pool.solid[91 * N + 78]);
        assert_eq!(pool.solid.iter().filter(|s| **s).count(), 1);
    }

    #[test]
    fn from_high_up_it_comes_to_rest_and_nothing_wakes_it() {
        let mut pool = still();
        let at = Vec2::splat(N as f32 * 0.5 * CELL);
        pool.whiten(at, 1.0, 1.0);
        pool.push(at, 1.0, |_| 2.0);
        assert!(!pool.rests(false) && pool.stirring && !pool.fresh);
        let foam = |p: &Pool| p.foam.iter().copied().fold(0.0, f32::max);
        let before = foam(&pool);
        let mut steps = 0;
        while pool.stirring {
            // The rocks on the shore go on asking.
            assert!(pool.rests(true) && !pool.fresh);
            pool.whiten(at, 1.0, 1.0);
            pool.push(at, 1.0, |_| 2.0);
            pool.step();
            steps += 1;
            assert!(steps > 5 || foam(&pool) > before * 0.2, "gone at once");
            assert!(steps as f32 * STEP < 2.0, "still moving after two seconds");
        }
        pool.whiten(at, 1.0, 1.0);
        assert!(pool.rests(true) && pool.fresh && !pool.stirring && foam(&pool) == 0.0);
        // Down again it is awake.
        assert!(!pool.rests(false));
        pool.shift(IVec2::ZERO);
        pool.look(&from_the_middle(), || false, |_| false);
        pool.whiten(at, 0.5, 1.0);
        assert!(pool.stirring && foam(&pool) > 0.0);
    }

    #[test]
    fn coming_down_from_above_begins_anew_even_at_the_same_place() {
        let (mut pool, nearest) = (still(), from_the_middle());
        (pool.solid[5], pool.height[7]) = (true, 0.3);
        assert!(pool.rests(true) && !pool.rests(false));
        pool.shift(IVec2::ZERO);
        assert_eq!((pool.unseen, pool.fresh, pool.height[7]), (N * N, false, 0.0));
        while pool.unseen > 0 {
            pool.look(&nearest, || false, post);
        }
        assert!(pool.solid.iter().all(|s| !s));
    }

    fn after(pool: &mut Pool, steps: usize) -> f32 {
        let mut most = 0.0f32;
        for _ in 0..steps {
            pool.step();
            most = most.max(pool.height.iter().fold(0.0, |m, h| m.max(h.abs())));
        }
        most
    }

    #[test]
    fn a_stream_takes_its_rings_along() {
        let mut pool = still();
        pool.become_water(Body::Runs, 39.2);
        pool.push(Vec2::splat(12.0), 0.6, |_| -2.0);
        assert!(pool.speed.iter().all(|s| *s == 0.0));
        pool.ring(Vec2::new(5.0, 2.0), 1.0);
        for _ in 0..60 {
            pool.carry(1.0 / 60.0, |p| if p.y == 39.2 { Vec3::new(0.8, -0.2, 0.0) } else { Vec3::ZERO });
        }
        assert!(pool.rings[0].at.distance(Vec2::new(5.8, 2.0)) < 0.001, "{}", pool.rings[0].at);
        // Into the pool below with them, but not into the sea.
        pool.become_water(Body::Still(0), 39.0);
        assert_eq!(pool.rings.len(), 1);
        pool.become_water(Body::Sea, 0.0);
        assert!(pool.rings.is_empty());
    }

    #[test]
    fn coming_to_a_pond_the_sea_is_forgotten() {
        let mut pool = still();
        pool.push(Vec2::splat(12.0), 0.6, |_| -2.0);
        pool.ring(Vec2::splat(12.0), 1.0);
        pool.step();
        pool.become_water(Body::Still(1), 39.2);
        assert!(pool.rings.is_empty() && pool.height.iter().chain(&pool.speed).all(|h| *h == 0.0));
        assert!(pool.stirring && pool.at_surface(39.0) && !pool.at_surface(0.2));
        // Looked at anew, and then as still as any.
        pool.shift(IVec2::new(-600, 1000));
        assert_eq!(pool.unseen, N * N);
        pool.step();
        assert!(!pool.stirring);
    }

    #[test]
    fn a_splash_spreads_and_then_the_water_is_still_again() {
        let mut pool = still();
        pool.push(Vec2::splat(N as f32 * CELL / 2.0), 0.4, |_| -1.0);
        let highest = after(&mut pool, 30);
        assert!(highest > 0.001 && highest < 0.5, "{highest}");
        let ring = pool.height[(N / 2) * N + N / 2 + 9].abs();
        assert!(ring > 0.0001, "nothing reached 1.4 m out: {ring}");
        after(&mut pool, 1500);
        assert!(!pool.stirring);
    }

    #[test]
    fn waves_stay_where_they_are_when_the_middle_moves() {
        let off = Vec3::new(super::super::origin::STEP as f32, 0.0, -3.0 * super::super::origin::STEP as f32);
        assert_eq!(cells(off).as_vec2() * CELL, off.xz());
        let mut world = World::new();
        world.init_resource::<Messages<Shifted>>();
        let mut pool = still();
        pool.corner = IVec2::new(2500, -300);
        pool.last_player = Vec3::new(412.8, 0.0, -35.2);
        let away = pool.place(true).xy() - pool.last_player.xz();
        world.insert_resource(pool);
        world.write_message(Shifted(off));
        world.run_system_cached(move_along).unwrap();
        let pool = world.resource::<Pool>();
        assert_eq!(pool.last_player, Vec3::new(412.8, 0.0, -35.2) - off);
        assert!((pool.place(true).xy() - pool.last_player.xz() - away).length() < 0.001);
    }

    #[test]
    fn half_numbers_are_the_real_ones() {
        for value in [0.0, 0.25, -0.25, 1.0, -3.7, 0.001, 0.13, 40.0] {
            let back = half::f16::from_bits(super::half(value)).to_f32();
            assert!((back - value).abs() <= value.abs() * 0.001 + 0.0001, "{value} became {back}");
        }
    }

    #[test]
    fn walls_stop_waves() {
        let mut pool = still();
        for y in 0..N {
            pool.solid[y * N + 80] = true;
        }
        pool.push(Vec2::new(70.0, 64.0) * CELL, 0.4, |_| -1.0);
        after(&mut pool, 100);
        assert!((0..N).all(|y| pool.height[y * N + 81] == 0.0));
    }
}
