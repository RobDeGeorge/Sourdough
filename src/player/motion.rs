//! How a walking body moves through solid geometry.
//!
//! No input, camera or world rules here: given what is solid and where the body
//! wants to go, work out where it ends up. The tests at the bottom are the
//! definition of "you can walk on that".

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::platform::time::Instant;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

/// How often somebody at a trunk looked for a way round it, and the longest that took, in microseconds: a walk tells both at its end.
pub static SEARCHES: AtomicU32 = AtomicU32::new(0);
pub static LONGEST_SEARCH: AtomicU32 = AtomicU32::new(0);

pub const BODY_HEIGHT: f32 = 1.75;
pub const BODY_RADIUS: f32 = 0.30;
/// From the centre of the body down to the soles.
pub const HALF_HEIGHT: f32 = BODY_HEIGHT / 2.0;

/// The same for a body that crouches. It is as wide as ever.
pub const LOW_HALF: f32 = 0.55;

const MAX_SLOPE_DEG: f32 = 48.0;
const STEP_HEIGHT: f32 = 0.42;
const SKIN: f32 = 0.015;
/// Loose things up to this high are walked over; higher ones are pushed.
const WALKED_OVER: f32 = 0.25;
/// How close below the soles counts as standing on it.
const GROUND_REACH: f32 = 0.06;

/// Collision layer for things too light to stand in anybody's way.
pub const LOOSE: LayerMask = LayerMask(1 << 1);

/// Things that stand in the way but give when pushed.
pub const MOVABLE: LayerMask = LayerMask(1 << 2);
/// Trees that stand: what one goes round and does not stop at. They are solid like everything else besides.
pub const TRUNK: LayerMask = LayerMask(1 << 10);
/// The crowns of the trees near one: trunk and thick boughs above where a head reaches (`timber.rs`). Who walks or climbs is stopped
/// by them, and what is thrown; the camera, the ship, whoever finds a way and the rain ask without.
pub const BOUGH: LayerMask = LayerMask(1 << 11);
/// So far to the side at most, and with so much room ahead there, one goes round a trunk.
const WIDEST: f32 = 1.2;
const PAST: f32 = 0.9;

/// All that a blow, a shot or a bolt meets: whatever somebody walks against, and what lies about as well. Everybody who
/// strikes or shoots asks here. They once named the layers they knew, and went through the ship and the boats.
pub fn met_by_blows(me: Entity) -> SpatialQueryFilter {
    SpatialQueryFilter::from_excluded_entities([me])
}

pub fn body_collider() -> Collider {
    Collider::capsule(BODY_RADIUS, BODY_HEIGHT - 2.0 * BODY_RADIUS)
}

pub fn low_collider() -> Collider {
    Collider::capsule(BODY_RADIUS, 2.0 * (LOW_HALF - BODY_RADIUS))
}

/// What a body is like to move: metres, seconds, metres a second. From `assets/recipes/moves.json`; without a file, as here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limbs {
    pub walk: f32,
    pub run: f32,
    pub crouched: f32,
    pub jump: f32,
    pub gravity: f32,
    /// This share of it pulls near the top of a leap: while one goes up or down slower than `hangs_under`.
    pub hangs: f32,
    pub hangs_under: f32,
    pub falls_most: f32,
    /// How quickly speed and way change, on the ground, in the air, and out of a portal.
    pub grips: f32,
    pub steers: f32,
    pub flung: f32,
    /// In the air: a head that strikes something no further than this beside its edge slips past it. 0: it does not.
    /// Feet need nothing of the kind: the body is round below, and gets on to a top 1.18 m high with a jump of 0.97.
    pub head_rounds: f32,
    /// Whoever walks straight at a trunk goes round it, if there is room beside it (switch `rounds_trunks`).
    pub trunk_rounds: bool,
}

/// On the way round a trunk: to which side, and how far that way at most.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    side: Vec3,
    left: f32,
    /// It did not go on there: so long one stands still, and tries no other side meanwhile, or it might go to and fro.
    rests: f32,
}

impl Default for Limbs {
    fn default() -> Self {
        Self { walk: 4.6, run: 8.4, crouched: 2.0, jump: 5.4, gravity: 14.5, hangs: 1.0, hangs_under: 1.0, falls_most: 40.0, grips: 45.0, steers: 9.0, flung: 3.0, head_rounds: 0.0, trunk_rounds: false }
    }
}

impl Limbs {
    /// What pulls at one who goes up at `rise`.
    fn pull(&self, rise: f32) -> f32 {
        if rise.abs() < self.hangs_under { self.gravity * self.hangs } else { self.gravity }
    }
}

/// The moving state of a walking body. `pos` is the centre of the capsule.
#[derive(Component, Debug, Clone, Copy)]
pub struct Motion {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Up from the surface underfoot; `None` in the air.
    pub ground: Option<Vec3>,
    /// Crouching: the body is lower, and so is its middle.
    pub low: bool,
    /// Thrown out of a portal: until one stands again the air hardly slows one down.
    pub flung: bool,
    pub round: Option<Round>,
    pub limbs: Limbs,
}

impl Motion {
    pub fn standing_at(feet: Vec3) -> Self {
        Self {
            pos: feet + Vec3::Y * (HALF_HEIGHT + SKIN),
            vel: Vec3::ZERO,
            ground: None,
            low: false,
            flung: false,
            round: None,
            limbs: Limbs::default(),
        }
    }

    /// Standing still there, and as low as before: whoever crouches may do so because something hangs over them.
    pub fn put(&self, feet: Vec3) -> Self {
        let mut there = Self::standing_at(feet);
        if self.low {
            there.crouch();
        }
        there
    }

    /// From the middle down to the soles.
    pub fn half(&self) -> f32 {
        if self.low { LOW_HALF } else { HALF_HEIGHT }
    }

    /// Down, feet where they are.
    pub fn crouch(&mut self) {
        if !self.low {
            self.pos.y -= HALF_HEIGHT - LOW_HALF;
            self.low = true;
        }
    }

    /// Up again, if there is room overhead.
    pub fn rise(&mut self, solids: &Solids) -> bool {
        let more = 2.0 * (HALF_HEIGHT - LOW_HALF);
        if self.low && solids.clearance(self.pos, Vec3::Y, more) > more - 0.01 {
            self.up();
        }
        !self.low
    }

    /// Whatever is overhead.
    pub fn up(&mut self) {
        if self.low {
            self.pos.y += HALF_HEIGHT - LOW_HALF;
            self.low = false;
        }
    }

    pub fn feet(&self) -> Vec3 {
        self.pos - Vec3::Y * self.half()
    }
}

/// Whether the boughs hold this body just now. Whoever walks on the ground goes under them, and bumps no head where the ground rises
/// towards one or the tree is small; who is in the air or stands on one has them. Who is in one already, as after a jump from right
/// below it, goes on through: so nobody is ever held fast between two. Close over the ground it counts for nothing that one is in the air
/// for a moment: on the foot of a trunk, where nobody stands, a bough before the chest stopped whoever ran there for good.
pub fn boughs_hold(space: &SpatialQuery, m: &Motion) -> bool {
    const INSIDE: f32 = 0.03;
    const NEAR_GROUND: f32 = 0.5;
    let only = SpatialQueryFilter::from_mask(BOUGH);
    let long = if m.low { 2.0 * LOW_HALF } else { BODY_HEIGHT } - 2.0 * BODY_RADIUS;
    let on_one = || {
        let how = ShapeCastConfig::from_max_distance(0.3);
        space.cast_shape(&Collider::sphere(BODY_RADIUS * 0.9), (m.feet() + Vec3::Y * (BODY_RADIUS + 0.05)).real(), Quat::IDENTITY, Dir3::NEG_Y, &how, &only).is_some()
    };
    let in_one = || !space.shape_intersections(&Collider::capsule(BODY_RADIUS - INSIDE, long), m.pos.real(), Quat::IDENTITY, &only).is_empty();
    let high_up = || space.cast_ray((m.feet() - Vec3::Y * 0.02).real(), Dir3::NEG_Y, NEAR_GROUND.real(), true, &SpatialQueryFilter::from_mask(LayerMask::DEFAULT)).is_none();
    (if m.ground.is_none() { high_up() } else { on_one() }) && !in_one()
}

/// The solid world as seen by one body.
pub struct Solids<'a, 'w, 's> {
    pub query: &'a MoveAndSlide<'w, 's>,
    pub shape: &'a Collider,
    pub filter: &'a SpatialQueryFilter,
}

pub(super) fn walkable(normal: Vec3) -> bool {
    normal.y >= MAX_SLOPE_DEG.to_radians().cos()
}

impl Solids<'_, '_, '_> {
    /// Free distance along `dir`, up to `max`.
    pub(super) fn clearance(&self, from: Vec3, dir: Vec3, max: f32) -> f32 {
        self.query
            .cast_move(self.shape, from.real(), Quat::IDENTITY, dir * max, SKIN, self.filter)
            .map_or(max, |hit| hit.distance.min(max))
    }

    /// How far it is to a trunk that way, or to anything that belongs to one; `max` if there is none.
    fn trunk_ahead(&self, from: Vec3, way: Vec3, max: f32) -> f32 {
        let only = self.filter.clone().with_mask(TRUNK);
        let trunks = Solids { filter: &only, ..*self };
        trunks.clearance(from, way, max)
    }

    /// One step from here over the ground, as `walk` would take it: where one then is. None if something stands there, or if it goes
    /// down or up by more than a step.
    fn strides(&self, from: Vec3, step: Vec3) -> Option<Vec3> {
        let lift = self.clearance(from, Vec3::Y, STEP_HEIGHT);
        let over = from + Vec3::Y * lift;
        if self.clearance(over, step.normalize_or_zero(), step.length()) < step.length() - 0.01 {
            return None;
        }
        let (drop, _) = self.ground_below(over + step, lift + STEP_HEIGHT)?;
        Some(over + step - Vec3::Y * drop)
    }

    /// Past the trunk one stands against, on the side where that is shorter; the side one already goes to counts for a little.
    /// Nothing if there is none, if it is too wide, or if there is no room or no ground beside it, there and a step past it:
    /// nobody is led over an edge who did not turn that way. Then one stands still, as at a wall.
    fn way_round(&self, from: Vec3, way: Vec3, vel: Vec3) -> Option<Round> {
        const STRIDE: f32 = 0.2;
        const REST: f32 = 0.5;
        if self.trunk_ahead(from, way, 0.12) >= 0.12 {
            return None;
        }
        let holds = |at: Vec3, way: Vec3| {
            // Something solid there is no edge.
            let lift = Vec3::Y * self.clearance(at, Vec3::Y, STEP_HEIGHT);
            self.clearance(at + lift, way, 0.4) < 0.39 || self.strides(at, way * 0.4).is_some()
        };
        let across = Vec3::new(-way.z, 0.0, way.x);
        let beside = |start: Vec3, side: Vec3, back: f32| {
            let (mut at, mut off) = (start, 0.0);
            while off < WIDEST {
                at = self.strides(at, side * STRIDE)?;
                off += STRIDE;
                if self.trunk_ahead(at, way, PAST + back) >= PAST + back {
                    return (holds(at, side) && holds(at, way)).then_some(off);
                }
            }
            None
        };
        // Out of the corner between two roots it goes back first, by as much as they reach out.
        let backs: Vec<Vec3> = std::iter::successors(Some(from), |at| self.strides(*at, way * -STRIDE)).take(6).collect();
        [across, -across]
            .into_iter()
            .filter_map(|side| {
                let (back, off) = backs.iter().enumerate().map(|(k, at)| (k as f32 * STRIDE, *at)).find_map(|(back, at)| Some((back, beside(at, side, back)?)))?;
                Some((off + back - if vel.dot(side) > 0.2 { 0.25 } else { 0.0 }, Round { side, left: off + 0.4, rests: 0.0 }))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, round)| round)
            // No way. That is not to be asked again in every tick for as long as somebody pushes.
            .or(Some(Round { side: across, left: 1.0, rests: REST }))
    }

    /// The nearest place beside there with room for the body, from where one falls or stands, and with nothing solid on the way to it.
    pub(super) fn way_out(&self, from: Vec3, half: f32) -> Option<Vec3> {
        const ROUND: usize = 12;
        let free = |to: Vec3| {
            let way = to - from;
            let dir = Dir3::new(way).ok()?;
            let none = self.query.spatial_query.shape_intersections(self.shape, to.real(), Quat::IDENTITY, self.filter).is_empty();
            // At the knees, the middle and the head: one goes neither through a gap between two boards nor under a rail. What a ray begins in
            // does not hold one back, or nobody would get out of it; whatever comes behind that does.
            let clear = none && [0.0, 0.6, -0.6].into_iter().all(|up| {
                let (from, mut met) = (from + Vec3::Y * up * half, false);
                self.query.spatial_query.ray_hits_callback(from.real(), dir, way.length().real(), true, self.filter, |h| {
                    met |= h.distance > 0.0;
                    !met
                });
                !met
            });
            (clear && (self.clearance(to, Vec3::NEG_Y, 0.4) > 0.3 || self.ground_below(to, GROUND_REACH).is_some())).then_some(to)
        };
        [0.08, 0.16, 0.25, 0.35, 0.5, 0.7, 0.9, 1.2].into_iter().find_map(|far: f32| {
            [0.0, -0.25, 0.25].into_iter().find_map(|high| {
                (0..ROUND).find_map(|i| free(from + Quat::from_rotation_y(i as f32 / ROUND as f32 * std::f32::consts::TAU) * Vec3::X * far + Vec3::Y * high * far.min(1.0)))
            })
        })
    }

    /// Ground within `reach` below: how far down, and which way is up from it.
    pub(super) fn ground_below(&self, from: Vec3, reach: f32) -> Option<(f32, Vec3)> {
        let hit = self.query.cast_move(
            self.shape,
            from.real(),
            Quat::IDENTITY,
            Vec3::NEG_Y * reach,
            SKIN,
            self.filter,
        )?;
        if walkable(hit.normal1) {
            return Some((hit.distance, hit.normal1));
        }
        // A round body resting on the edge of a step reports a slanted contact.
        // Look at the tread just past the edge to see what is really there.
        let point = hit.point1.f32();
        let outward = (point - from).with_y(0.0).normalize_or_zero() * 0.03;
        let ray = self.query.spatial_query.cast_ray(
            (point + outward + Vec3::Y * 0.12).real(),
            Dir3::NEG_Y,
            0.2,
            true,
            self.filter,
        )?;
        walkable(ray.normal).then_some((hit.distance, ray.normal))
    }

    /// The bough within `reach` below the soles, if it is the first thing there and one is rather on it than beside it: how far down, and
    /// which way is up from it. Only the feet ask: the head may be in the next one, which holds nobody (`boughs_hold`).
    fn bough_below(&self, from: Vec3, half: f32, reach: f32) -> Option<(f32, Vec3)> {
        let only = self.filter.clone().with_mask(BOUGH);
        let feet = (from - Vec3::Y * (half - BODY_RADIUS)).real();
        if !self.query.spatial_query.shape_intersections(&Collider::sphere(BODY_RADIUS - 0.03), feet, Quat::IDENTITY, &only).is_empty() {
            return None;
        }
        let hit = self.query.cast_move(&Collider::sphere(BODY_RADIUS), feet, Quat::IDENTITY, Vec3::NEG_Y * reach, SKIN, &only)?;
        // 63 degrees: where it touches, which is a skin nearer than it stands. Further out `boughs_hold` lets go of it.
        (hit.normal1.y > 0.45 && self.clearance(from, Vec3::NEG_Y, reach) > hit.distance - 0.005).then_some((hit.distance, hit.normal1))
    }

    /// How high the edge or the floor is that a body put down here comes to rest on. Being round below it
    /// rests on an edge with its soles lower than that.
    fn rests_at(&self, from: Vec3, reach: f32) -> Option<f32> {
        let hit = self.query.cast_move(self.shape, from.real(), Quat::IDENTITY, Vec3::NEG_Y * reach, SKIN, self.filter)?;
        // The touch is told a little below the edge now and then, on the face of the wall, and whoever keeps pushing
        // gets such a one in the end. So look down on the tread just past it.
        let point = hit.point1.f32();
        let outward = (point - from).with_y(0.0).normalize_or_zero() * 0.03;
        let above = point + outward + Vec3::Y * 0.3;
        let tread = self.query.spatial_query.cast_ray(above.real(), Dir3::NEG_Y, 0.3, true, self.filter);
        Some(tread.map_or(point.y, |ray| above.y - ray.distance as f32))
    }

    /// Is what is underfoot here something to push rather than to climb? It can
    /// still be jumped on.
    fn gives_way(&self, from: Vec3, reach: f32) -> bool {
        let filter = self.filter.clone().with_mask(MOVABLE);
        self.query
            .cast_move(self.shape, from.real(), Quat::IDENTITY, Vec3::NEG_Y * reach, SKIN, &filter)
            .is_some()
    }

    /// Things near by that give when pushed and are higher above the soles than one walks over: a
    /// barrel or a crate, not driftwood, nor what one has jumped on. A thin one is a way up if one
    /// end of it is down here, like a plank against a rock; a tray that lies on a crate is not.
    fn to_push(&self, from: Vec3) -> Vec<Entity> {
        let me = self.shape.aabb(from.real(), Quat::IDENTITY, 0.5);
        let soles = me.min.y as f32 + 0.5;
        let mut near = self.query.spatial_query.aabb_intersections_with_aabb(me);
        near.retain(|thing| {
            self.query.colliders.get(*thing).is_ok_and(|(shape, at, turn, layers)| {
                let now = shape.aabb(at.0, *turn, 0.0);
                let thick = shape.aabb(RVector::ZERO, Quat::IDENTITY, 0.0).size().min_element() as f32 > WALKED_OVER;
                layers.is_some_and(|l| l.memberships.has_all(MOVABLE))
                    && !self.filter.excluded_entities.contains(thing)
                    && now.max.y as f32 > soles + WALKED_OVER
                    && (thick || now.min.y as f32 > soles + 0.1)
            })
        });
        near
    }

    /// Is one of these things here? Avian says only which one it met first, not whose the
    /// other faces are that it slides along.
    fn belongs_to(&self, things: &[Entity], point: RVector) -> bool {
        things.iter().any(|t| self.query.colliders.get(*t).is_ok_and(|(shape, at, turn, _)| shape.distance_to_point(at.0, *turn, point, true) < 0.04))
    }

    /// Slide along whatever is in the way. With `wall_steep`, slopes too steep
    /// to walk act as upright walls, so pushing at one does not climb it.
    pub(crate) fn slide(&self, from: Vec3, vel: Vec3, dt: Duration, wall_steep: bool) -> (Vec3, Vec3) {
        self.slide_past(&[], from, vel, dt, wall_steep)
    }

    /// The same, where any slope of these things is a wall too: a barrel that tips over is not a ramp.
    fn slide_past(&self, things: &[Entity], from: Vec3, vel: Vec3, dt: Duration, wall_steep: bool) -> (Vec3, Vec3) {
        let out = self.query.move_and_slide(
            self.shape,
            from.real(),
            Quat::IDENTITY,
            vel,
            dt,
            &MoveAndSlideConfig { skin_width: SKIN, ..default() },
            self.filter,
            |hit| {
                let normal = **hit.normal;
                if wall_steep
                    && normal.y > 0.01
                    && (!walkable(normal) || normal.y < 0.97 && self.belongs_to(things, hit.point))
                    && let Ok(upright) = Dir3::new(normal.with_y(0.0))
                {
                    *hit.normal = upright;
                }
                MoveAndSlideHitResponse::Accept
            },
        );
        (out.position.f32(), out.projected_velocity)
    }
}

/// Advance one tick. `wish` is the wanted horizontal velocity.
pub fn advance(m: &mut Motion, solids: &Solids, wish: Vec3, jump: bool, dt: Duration) {
    let secs = dt.as_secs_f32();

    m.flung &= m.ground.is_none();
    let accel = if m.ground.is_some() { m.limbs.grips } else if m.flung { m.limbs.flung } else { m.limbs.steers };
    let flat = m.vel.with_y(0.0).move_towards(wish.with_y(0.0), accel * secs);

    if !jump && wish.with_y(0.0) == Vec3::ZERO && stays_on_a_bough(m, solids, flat, dt) {
        return;
    }
    if let (Some(up), false) = (m.ground, jump) {
        walk(m, solids, flat, wish.with_y(0.0), up, dt);
    } else {
        let rise = if m.ground.is_some() { m.limbs.jump } else { m.vel.y };
        fly_through_air(m, solids, flat, (rise - m.limbs.pull(rise) * secs).max(-m.limbs.falls_most), dt);
    }
}

/// Who presses nothing stays on a bough, on its round side too, where the ground elsewhere would be too steep: and the feet go to the top
/// of it, a little each tick. So too with the head in another bough, where none holds any more: from there too one only falls by going.
/// Whoever walks gets off as from anything else, to every side.
fn stays_on_a_bough(m: &mut Motion, solids: &Solids, flat: Vec3, dt: Duration) -> bool {
    const SLOW: f32 = 0.5;
    const TO_THE_TOP: f32 = 0.5;
    const LIFT: f32 = 0.05;
    if m.vel.y > 0.0 || flat.length() > SLOW {
        return false;
    }
    let secs = dt.as_secs_f32();
    // Before one touches it, for from its side a fall glides off.
    let Some((drop, mut up)) = solids.bough_below(m.pos, m.half(), GROUND_REACH.max(SKIN - m.vel.y * secs)) else { return false };
    let mut at = m.pos - Vec3::Y * drop;
    let only = solids.filter.clone().with_mask(BOUGH);
    let over_it = solids.query.spatial_query.cast_ray(at.real(), Dir3::NEG_Y, (m.half() + 0.35).real(), true, &only).is_some();
    let way = -up.with_y(0.0).normalize_or_zero();
    if !over_it && way != Vec3::ZERO {
        let lifted = at + Vec3::Y * solids.clearance(at, Vec3::Y, LIFT);
        let over = lifted + way * solids.clearance(lifted, way, TO_THE_TOP * secs);
        if let Some((drop, there)) = solids.bough_below(over, m.half(), LIFT + GROUND_REACH) {
            (at, up) = (over - Vec3::Y * drop, there);
        }
    }
    (m.pos, m.vel, m.ground) = (at, Vec3::ZERO, Some(up));
    true
}

fn walk(m: &mut Motion, solids: &Solids, flat: Vec3, wish: Vec3, up: Vec3, dt: Duration) {
    let secs = dt.as_secs_f32();
    let start = m.pos;

    // What gives when pushed is no ground to walk on. Where it comes up against the body it
    // lifts it, a little each time: so ask for the ground without it.
    let mut things = solids.to_push(start);
    let mut firm = solids.filter.clone();
    firm.excluded_entities.extend(things.iter().copied());
    let firm = Solids { filter: &firm, ..*solids };
    // Unless one has jumped on it: with nothing firm under the soles it is what one stands on.
    let on_it = !things.is_empty() && firm.ground_below(start, 2.0 * GROUND_REACH).is_none();
    let ground = if on_it { solids } else { &firm };
    if on_it {
        things.clear();
    }
    let half = m.half();
    let go = |flat: Vec3| {
        // Follow the slope, so walking downhill does not become a series of hops.
        let along = flat.with_y(-(up.x * flat.x + up.z * flat.z) / up.y);
        let (mut pos, mut vel) = solids.slide_past(&things, start, along, dt, true);

        // Blocked? See whether stepping up gets further.
        let wanted = flat.length() * secs;
        let progress = |p: Vec3| (p - start).with_y(0.0).dot(flat.normalize_or_zero());
        if wanted > 1e-4 && progress(pos) < wanted * 0.9 {
            let lift = solids.clearance(start, Vec3::Y, STEP_HEIGHT);
            let (over, over_vel) = solids.slide_past(&things, start + Vec3::Y * lift, flat, dt, true);
            if progress(over) > progress(pos) + wanted * 0.05
                && let Some((drop, _)) = firm.ground_below(over, lift + GROUND_REACH)
                // Or it gets up a stool in two halves, and from there on to the bench (28 December, in the laboratory).
                && firm.rests_at(over, lift + GROUND_REACH).is_none_or(|top| top < start.y - half + STEP_HEIGHT + 0.05)
                // A step is ground that lies higher there. Beside a barrel it does not.
                && (on_it || things.is_empty() || over.y - drop > start.y + 0.01)
                // Well past where the soles would come to rest: a slanted face is met later than a flat one.
                && !solids.gives_way(over, drop + 0.1)
            {
                pos = over - Vec3::Y * drop;
                vel = over_vel;
            }
        }
        (pos, vel)
    };
    let (mut pos, mut vel) = go(flat);
    if m.limbs.trunk_rounds {
        let way = wish.normalize_or_zero();
        let moved = |p: Vec3, way: Vec3| (p - start).with_y(0.0).dot(way);
        // Another way now, or nothing in the way any more.
        if let Some(round) = &mut m.round
            && round.rests > 0.0
        {
            round.rests -= secs;
            round.left = if round.rests > 0.0 { round.left } else { 0.0 };
        }
        if m.round.is_some_and(|r| r.left <= 0.0 || r.side.dot(way).abs() > 0.5 || solids.trunk_ahead(start, way, PAST) >= PAST) {
            m.round = None;
        }
        if m.round.is_none() && way != Vec3::ZERO && moved(pos, way) < flat.length().max(0.5) * secs * 0.35 {
            let since = Instant::now();
            m.round = solids.way_round(start, way, m.vel);
            let took = since.elapsed().as_micros() as u32;
            if m.round.is_some() {
                SEARCHES.fetch_add(1, Relaxed);
                LONGEST_SEARCH.fetch_max(took, Relaxed);
            }
        }
        if let Some(round) = m.round.as_mut().filter(|r| r.rests <= 0.0) {
            let speed = (m.vel.with_y(0.0).length() + m.limbs.grips * secs).min(wish.length() * 0.9);
            // As much ahead as goes: past a root one may have to come back a little first.
            let step = [45f32, 70.0, 90.0, 115.0, 140.0].into_iter().find_map(|turn| {
                let (sin, cos) = turn.to_radians().sin_cos();
                let to = way * cos + round.side * sin;
                let (p, v) = go(to * speed);
                (moved(p, to) > speed * secs * 0.6 && moved(p, round.side) > speed * secs * 0.4).then_some((p, v))
            });
            if let Some(step) = step {
                (pos, vel) = step;
                round.left -= moved(pos, round.side);
            } else {
                round.rests = 0.5;
            }
        }
    }

    // Stay on the ground over crests and down steps; past that, fall.
    match ground.ground_below(pos, STEP_HEIGHT) {
        Some((drop, normal)) => {
            m.pos = pos - Vec3::Y * drop;
            m.vel = vel.with_y(0.0);
            m.ground = Some(normal);
        }
        None => {
            m.pos = pos;
            m.vel = vel.with_y(vel.y.min(0.0));
            m.ground = None;
        }
    }
}

/// Which way there is room to go on up, for a head that has struck something: no further than so far.
fn beside_an_edge(from: Vec3, solids: &Solids, flat: Vec3, far: f32) -> Option<Vec3> {
    let ahead = flat.try_normalize().unwrap_or(Vec3::X);
    let right = ahead.cross(Vec3::Y);
    [ahead, right, -right, -ahead].into_iter().find(|way| solids.clearance(from, *way, far) > far - 0.01 && solids.clearance(from + way * far, Vec3::Y, 0.35) > 0.34)
}

fn fly_through_air(m: &mut Motion, solids: &Solids, flat: Vec3, rise: f32, dt: Duration) {
    let secs = dt.as_secs_f32();
    let (mut pos, mut vel) = solids.slide(m.pos, flat.with_y(rise), dt, false);
    if rise > 0.5
        && m.limbs.head_rounds > 0.0
        // Gliding round an edge costs speed as well as striking it, so before any is lost.
        && (vel.y < 0.97 * rise || pos.y - m.pos.y < 0.9 * rise * secs)
        && let Some(aside) = beside_an_edge(m.pos, solids, flat, m.limbs.head_rounds)
    {
        // A little each tick, still going up as fast as before.
        (pos, _) = solids.slide(m.pos + aside * solids.clearance(m.pos, aside, 0.06), flat.with_y(rise), dt, false);
        vel = flat.with_y(rise);
    }
    m.pos = pos;
    // Sliding along a steep face must not turn forward speed into height.
    m.vel = vel.with_y(vel.y.min(rise));
    m.ground = None;
    if rise <= 0.0
        && let Some((drop, normal)) = solids.ground_below(pos, GROUND_REACH)
    {
        m.pos -= Vec3::Y * drop;
        m.vel.y = 0.0;
        m.ground = Some(normal);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::mesh::MeshPlugin;
    use bevy::time::TimeUpdateStrategy;

    use crate::world::loose::SHOVE;

    pub const TICK: Duration = Duration::from_micros(15_625);

    /// How high one jumps, and for how long one is in the air.
    fn leaps(limbs: Limbs) -> (f32, f32) {
        let mut app = world([]);
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let mut m = Motion { limbs, ..Motion::standing_at(Vec3::ZERO) };
                (0..20).for_each(|_| advance(&mut m, &solids, Vec3::ZERO, false, TICK));
                let (mut high, mut ticks) = (0.0f32, 0);
                advance(&mut m, &solids, Vec3::ZERO, true, TICK);
                while m.ground.is_none() && ticks < 300 {
                    (high, ticks) = (high.max(m.feet().y), ticks + 1);
                    advance(&mut m, &solids, Vec3::ZERO, false, TICK);
                }
                (high, ticks as f32 * TICK.as_secs_f32())
            })
            .unwrap()
    }

    /// Off the ground at (-1.2, 0) towards +X at a run, past what stands there; every tick.
    fn leaps_at(solid: (Collider, Transform), from: Vec3, way: Vec3, limbs: Limbs) -> Vec<Motion> {
        let mut app = world([solid]);
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let mut m = Motion { limbs, ..Motion::standing_at(from) };
                (0..10).for_each(|_| advance(&mut m, &solids, Vec3::ZERO, false, TICK));
                m.vel = way;
                (0..90).map(|i| { advance(&mut m, &solids, way, i == 0, TICK); m }).collect::<Vec<_>>()
            })
            .unwrap()
    }

    /// From (-2, 0) for three seconds towards +X past what stands there: where one ends, with the switch on or off.
    fn walks_at(solids: Vec<(Collider, Transform)>, trunks: bool, z: f32, on: bool) -> Vec3 {
        walks_on([], solids, trunks, z, on).0
    }

    /// The same up on some ground of its own; how often one changed the side, and how often one began to rest: no way found, or none that went on.
    fn walks_on<const N: usize>(ground: [(Collider, Transform); N], solids: Vec<(Collider, Transform)>, trunks: bool, z: f32, on: bool) -> (Vec3, usize, usize) {
        let mut app = world(ground);
        for (shape, at) in solids {
            let layers = if trunks { LayerMask::DEFAULT | TRUNK } else { LayerMask::DEFAULT };
            app.world_mut().spawn((RigidBody::Static, shape, at, CollisionLayers::new(layers, LayerMask::ALL)));
        }
        (0..3).for_each(|_| app.update());
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let mut m = Motion { limbs: Limbs { trunk_rounds: on, ..default() }, ..Motion::standing_at(Vec3::new(-2.0, 0.0, z)) };
                let (mut last, mut turns, mut rests, mut rested) = (None, 0, 0, 0.0);
                for _ in 0..192 {
                    advance(&mut m, &solids, Vec3::X * 4.6, false, TICK);
                    let rest = m.round.map_or(0.0, |r| r.rests);
                    rests += usize::from(rest > rested);
                    rested = rest;
                    if let Some(side) = m.round.filter(|r| r.rests <= 0.0).map(|r| r.side.z > 0.0) {
                        turns += usize::from(last.is_some_and(|l| l != side));
                        last = Some(side);
                    }
                }
                (m.feet(), turns, rests)
            })
            .unwrap()
    }

    #[test]
    fn whoever_walks_at_a_trunk_goes_round_it_and_stops_at_a_wall_or_a_barrel() {
        let trunk = |z: f32| (Collider::cylinder(0.35, 4.0), Transform::from_xyz(0.0, 2.0, z));
        // Two steep roots towards whoever comes, and the corner between them.
        let root = |turn: f32| {
            let way = Quat::from_rotation_y(turn);
            (Collider::cuboid(0.9, 1.4, 0.16), Transform::from_translation(way * Vec3::new(-0.55, 0.7, 0.0)).with_rotation(way))
        };
        let rooted = || vec![trunk(0.0), root(0.6), root(-0.6)];
        assert!(walks_at(vec![trunk(0.0)], true, 0.0, false).x < 0.0, "straight at its middle one stood still");
        for z in [0.0, 0.05, -0.2] {
            assert!(walks_at(vec![trunk(0.0)], true, z, true).x > 3.0, "{z}");
            let feet = walks_at(rooted(), true, z, true);
            assert!(feet.x > 3.0 && feet.z.abs() < 1.6 && feet.y.abs() < 0.05, "roots, {z}: {feet}");
        }
        assert!(walks_at(rooted(), true, 0.0, false).x < 0.0);
        assert!(walks_on([], rooted(), true, 0.0, true).1 <= 1, "to and fro in the corner");
        // Neighbours that leave no room on one side, and on neither.
        let one = walks_at(vec![trunk(0.0), trunk(0.8)], true, 0.0, true);
        assert!(one.x > 3.0 && one.z < 0.0, "{one}");
        let (shut, _, searches) = walks_on([], (-3..=3).map(|k| trunk(k as f32 * 0.8)).collect(), true, 0.0, true);
        assert!(shut.x < 0.0);
        // Three seconds of pushing where there is no way: that search is the dearest, so twice a second and no more.
        assert!((1..=6).contains(&searches), "looked for a way {searches} times");
        // The same shape, but no tree; and a wall.
        assert!(walks_at(vec![trunk(0.0)], false, 0.0, true).x < 0.0);
        let wall = walks_at(vec![(Collider::cuboid(0.4, 3.0, 1.0), Transform::from_xyz(0.0, 1.5, 0.0))], false, 0.0, true);
        assert!(wall.x < 0.0 && wall.z.abs() < 0.05, "{wall}");
    }

    #[test]
    fn nobody_is_led_over_an_edge_round_a_trunk() {
        // Two metres up: a ledge as wide as it says to each side of the trunk.
        let trunk = || vec![(Collider::cylinder(0.35, 4.0), Transform::from_xyz(0.0, 2.0, 0.0))];
        let ledge = |left: f32, right: f32| block(Vec3::new(14.0, 1.0, left + right), Vec3::new(0.0, -0.5, (right - left) * 0.5));
        // What every test has for a floor would hold them: so all of it stands on a table, two metres above that.
        let up = |(c, t): (Collider, Transform)| (c, t.with_translation(t.translation + Vec3::Y * 2.0));
        let goes = |left: f32, right: f32| {
            let mut app = world([up(ledge(left, right))]);
            for (shape, at) in trunk().into_iter().map(up) {
                app.world_mut().spawn((RigidBody::Static, shape, at, CollisionLayers::new(LayerMask::DEFAULT | TRUNK, LayerMask::ALL)));
            }
            (0..3).for_each(|_| app.update());
            app.world_mut()
                .run_system_once(move |query: MoveAndSlide| {
                    let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                    let solids = Solids { query: &query, shape: &shape, filter: &filter };
                    let mut m = Motion { limbs: Limbs { trunk_rounds: true, ..default() }, ..Motion::standing_at(Vec3::new(-2.0, 2.0, 0.0)) };
                    (0..100).for_each(|_| advance(&mut m, &solids, Vec3::X * 4.6, false, TICK));
                    m.feet()
                })
                .unwrap()
        };
        let one = goes(0.5, 5.0);
        assert!(one.x > 2.0 && one.z > 0.3 && one.y > 1.9, "a drop on one side: {one}");
        let other = goes(5.0, 0.5);
        assert!(other.x > 2.0 && other.z < -0.3 && other.y > 1.9, "{other}");
        let both = goes(0.5, 0.5);
        assert!(both.x < 0.0 && both.y > 1.9 && both.z.abs() < 0.1, "a drop on both: {both}");
    }

    #[test]
    fn a_head_just_beside_an_edge_slips_past_it_and_one_well_under_does_not() {
        let round = Limbs { head_rounds: 0.16, ..default() };
        // A board overhead that ends at z = 0; the body is 0.3 thick to each side.
        let board = || block(Vec3::new(6.0, 0.2, 2.0), Vec3::new(0.0, 2.2, 1.0));
        let high = |z: f32, limbs: Limbs| leaps_at(board(), Vec3::Z * z, Vec3::ZERO, limbs).iter().fold(0.0f32, |h, m| h.max(m.feet().y));
        assert!(high(-0.18, round) > 0.85, "{}", high(-0.18, round));
        assert!(high(-0.18, default()) < 0.75);
        assert!(high(0.3, round) < 0.45, "{}", high(0.3, round));
        // Never sideways by more than it needs.
        assert!(leaps_at(board(), Vec3::Z * -0.18, Vec3::ZERO, round).iter().all(|m| m.pos.z > -0.40));
    }

    #[test]
    fn the_numbers_of_a_leap_do_what_they_say() {
        let (high, long) = leaps(Limbs::default());
        assert!((high - 0.97).abs() < 0.06 && (long - 0.74).abs() < 0.05, "{high} m in {long} s");
        let (soft, longer) = leaps(Limbs { hangs: 0.5, ..default() });
        assert!(soft > high && soft < high + 0.08 && longer > long + 0.05, "{soft} m in {longer} s");
        assert!(leaps(Limbs { jump: 7.0, ..default() }).0 > 1.5);
    }

    /// A world holding a 40 m floor (top at y = 0) and whatever else is given.
    pub fn world(solids: impl IntoIterator<Item = (Collider, Transform)>) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            MeshPlugin,
            PhysicsPlugins::default(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(TICK));
        let floor = (Collider::cuboid(40.0, 1.0, 40.0), Transform::from_xyz(0.0, -0.5, 0.0));
        for solid in std::iter::once(floor).chain(solids) {
            app.world_mut().spawn((RigidBody::Static, solid));
        }
        app.finish();
        app.cleanup();
        for _ in 0..5 {
            app.update();
        }
        app
    }

    pub fn block(size: Vec3, centre: Vec3) -> (Collider, Transform) {
        (Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(centre))
    }

    /// A ramp rising towards +X from the origin.
    pub fn ramp(degrees: f32) -> (Collider, Transform) {
        let turn = Quat::from_rotation_z(degrees.to_radians());
        (
            Collider::cuboid(12.0, 1.0, 6.0),
            Transform::from_translation(turn * Vec3::new(6.0, -0.5, 0.0)).with_rotation(turn),
        )
    }

    fn walk_for(app: &mut App, feet: Vec3, wish: Vec3, seconds: f32, jump: bool) -> Vec<Motion> {
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let shape = body_collider();
                let filter = SpatialQueryFilter::default();
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let mut m = Motion::standing_at(feet);
                // settle before measuring
                for _ in 0..10 {
                    advance(&mut m, &solids, Vec3::ZERO, false, TICK);
                }
                (0..(seconds / TICK.as_secs_f32()) as usize)
                    .map(|i| {
                        advance(&mut m, &solids, wish, jump && i == 0, TICK);
                        m
                    })
                    .collect::<Vec<Motion>>()
            })
            .unwrap()
    }

    /// A barrel caught while it tips away from you, 35 degrees to climb.
    fn tipping(layer: LayerMask) -> App {
        let turn = Quat::from_rotation_z(35f32.to_radians());
        let mut app = world([]);
        let solid = (Collider::cuboid(2.0, 0.6, 3.0), Transform::from_translation(Vec3::X * 1.5 + turn * Vec3::new(1.0, -0.3, 0.0)).with_rotation(turn));
        app.world_mut().spawn((RigidBody::Static, solid, CollisionLayers::new(layer, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        app
    }

    /// Whatever kind of thing stops somebody walking, a blade does not go through it: the ship, the boats, a crate, a wall.
    #[test]
    fn a_blow_meets_all_that_one_walks_against() {
        let mut world = World::new();
        let [me, thing] = [world.spawn_empty().id(), world.spawn_empty().id()];
        let (walks, blow) = (SpatialQueryFilter::from_excluded_entities([me]), met_by_blows(me));
        for bit in 0..32 {
            let layers = CollisionLayers::new(LayerMask(1 << bit), LayerMask::ALL);
            assert_eq!(walks.test(thing, layers), blow.test(thing, layers), "layer {bit}");
            assert!(blow.test(thing, layers), "layer {bit}");
        }
        assert!(!blow.test(me, CollisionLayers::default()), "nobody strikes themselves");
    }

    /// A bough ten centimetres thick, along z and rising by so many degrees, three metres up.
    fn bough(rises: f32) -> App {
        let mut app = world([]);
        let turn = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - rises.to_radians());
        app.world_mut().spawn((RigidBody::Static, Collider::cylinder(0.05, 4.0), Transform::from_xyz(0.0, 3.0, 0.0).with_rotation(turn), CollisionLayers::new(BOUGH, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        app
    }

    /// Where the feet are when one has come down on it so far beside its middle.
    fn beside(off: f32) -> Vec3 {
        Vec3::new(off, 3.0 + (0.365f32.powi(2) - off * off).sqrt() - BODY_RADIUS + 0.02, 0.0)
    }

    #[test]
    fn who_presses_nothing_stays_on_a_bough_and_comes_to_stand_on_top() {
        for off in [-0.30, -0.25, -0.15, 0.0, 0.1, 0.2, 0.27, 0.30] {
            let path = walk_for(&mut bough(0.0), beside(off), Vec3::ZERO, 5.0, false);
            let trace: Vec<Vec3> = path.iter().step_by(16).map(|m| m.feet()).collect();
            let end = path.last().unwrap();
            assert!(end.ground.is_some() && end.feet().y > 3.0 && end.feet().x.abs() < 0.08 && end.feet().z.abs() < 0.02, "from {off}: {trace:.3?}");
            assert!(path.windows(2).all(|w| w[0].pos.distance(w[1].pos) < 0.03), "without a jolt, from {off}");
        }
        for rises in [20.0, 40.0] {
            let path = walk_for(&mut bough(rises), Vec3::Y * 3.2, Vec3::ZERO, 5.0, false);
            assert!(path.last().unwrap().feet().y > 2.8 && path.last().unwrap().pos.distance(path[64].pos) < 0.02, "on one that rises by {rises}: {:?}", path.last().unwrap().feet());
        }
    }

    /// As the game asks for them: whoever is in a bough has none (`boughs_hold`).
    #[test]
    fn with_the_head_in_another_bough_one_stays_too_and_is_not_held_fast() {
        let mut app = bough(0.0);
        let turn = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        app.world_mut().spawn((RigidBody::Static, Collider::cylinder(0.05, 4.0), Transform::from_xyz(0.1, 4.5, 0.0).with_rotation(turn), CollisionLayers::new(BOUGH, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        let (stood, went) = app
            .world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let shape = body_collider();
                let mut m = Motion::standing_at(beside(0.2));
                let mut go = |wish: Vec3, ticks: usize| {
                    for _ in 0..ticks {
                        let filter = SpatialQueryFilter::from_mask(if boughs_hold(&query.spatial_query, &m) { LayerMask::ALL } else { !BOUGH });
                        advance(&mut m, &Solids { query: &query, shape: &shape, filter: &filter }, wish, false, TICK);
                    }
                    (m, boughs_hold(&query.spatial_query, &m))
                };
                (go(Vec3::ZERO, 320), go(Vec3::X * 1.9, 128))
            })
            .unwrap();
        assert!(!stood.1 && stood.0.ground.is_some() && stood.0.feet().y > 3.0, "stands with the head in it: {:?}, {}", stood.0.feet(), stood.1);
        assert!(went.0.feet().y < 0.1, "and goes: {:?}", went.0.feet());
    }

    #[test]
    fn whoever_walks_gets_off_a_bough_to_every_side() {
        for off in [-0.2, 0.0, 0.2] {
            for turn in [30.0f32, 60.0, 90.0, 120.0, 150.0, 210.0, 240.0, 270.0, 300.0, 330.0] {
                let wish = Quat::from_rotation_y(turn.to_radians()) * Vec3::Z * 1.9;
                let end = *walk_for(&mut bough(0.0), beside(off), wish, 3.0, false).last().unwrap();
                assert!(end.feet().y < 0.1, "from {off} at {turn}: {:?}", end.feet());
            }
        }
    }

    /// Note 183: a bough over the head is no gate to whoever walks below it, holds whoever comes down on it, and keeps nobody in it.
    #[test]
    fn boughs_hold_in_the_air_and_let_walkers_under_them() {
        let mut app = world([]);
        app.world_mut().spawn((RigidBody::Static, Collider::cuboid(0.2, 0.2, 4.0), Transform::from_xyz(0.0, 1.6, 0.0), CollisionLayers::new(BOUGH, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        let mut asks = |feet: Vec3, ground: Option<Vec3>| {
            let m = Motion { ground, ..Motion::standing_at(feet) };
            app.world_mut().run_system_once(move |space: SpatialQuery| boughs_hold(&space, &m)).unwrap()
        };
        assert!(!asks(Vec3::X * -0.5, Some(Vec3::Y)), "right before it, on the ground");
        assert!(!asks(Vec3::ZERO, Some(Vec3::Y)) && !asks(Vec3::Y * 0.4, None), "in it, and jumping through it");
        assert!(asks(Vec3::Y * 2.5, None), "falling on to it");
        assert!(asks(Vec3::Y * 1.72, Some(Vec3::Y)), "standing on it");
        assert!(!asks(Vec3::new(-0.5, 0.15, 0.0), None), "off the ground by a hand, on the foot of a trunk");
        assert!(asks(Vec3::new(-0.5, 0.8, 0.0), None), "and in a jump");
    }

    #[test]
    fn a_thing_that_tips_over_is_not_a_ramp() {
        let highest = |layer| walk_for(&mut tipping(layer), Vec3::ZERO, Vec3::X * 4.0, 1.5, false).iter().fold(0.0f32, |most, m| most.max(m.feet().y));
        let (fixed, movable) = (highest(LayerMask::DEFAULT), highest(MOVABLE));
        assert!(fixed > 0.5, "a slab that stays put can be walked up: {fixed}");
        assert!(movable < 0.05, "went up it: {movable}");
    }

    /// As `shove` in loose.rs does it: lean on the barrel, a little above its middle.
    fn lean(way: Vec3) -> impl FnMut(Single<&Motion>, Query<(&Mass, Forces)>) {
        move |player, mut things| {
            for (mass, mut barrel) in &mut things {
                let middle = barrel.position().f32();
                let off = (middle - player.pos).with_y(0.0);
                if off.length() < 0.75 && off.dot(way) > 0.0 && middle.y > player.feet().y - 0.3 {
                    let short = (2.6 - barrel.linear_velocity().dot(way)).max(0.0);
                    let hold = middle + Vec3::Y * 0.12_f32.min(player.pos.y - middle.y).max(0.0);
                    barrel.apply_linear_impulse_at_point(way * (SHOVE * TICK.as_secs_f32()).min(short * mass.0 * 0.5), hold.real());
                }
            }
        }
    }

    /// A real barrel that slides, tips and rolls, met a little off its middle each time.
    #[test]
    fn nobody_climbs_a_barrel_by_pushing_it() {
        let mut highest = Vec::new();
        // Walking and running, in the open and where the barrel comes up against a wall.
        for i in 0..60 {
            let aside = ((i % 15) as f32 - 7.0) * 0.045;
            let pace = if i / 15 % 2 == 0 { 4.6 } else { 8.4 };
            let walled = i >= 30;
            let mut app = world(walled.then(|| block(Vec3::new(0.4, 3.0, 20.0), Vec3::new(1.6, 1.5, 0.0))));
            app.world_mut().spawn((
                RigidBody::Dynamic,
                (Collider::cylinder(0.28, 0.80), Transform::from_xyz(0.0, 0.40, 0.0)),
                (Mass(38.0), AngularInertia::new(Vec3::new(3.2, 2.1, 3.2)), NoAutoMass, NoAutoAngularInertia),
                (LinearDamping(0.25), AngularDamping(3.5), Friction::new(0.6), Restitution::new(0.12)),
                CollisionLayers::new(MOVABLE, LayerMask::ALL),
            ));
            let motion = Motion::standing_at(Vec3::new(-1.2, 0.0, aside));
            let me = app.world_mut().spawn((motion, Transform::from_translation(motion.pos), body_collider(), RigidBody::Kinematic, CustomPositionIntegration)).id();
            for _ in 0..5 {
                app.update();
            }
            let (mut most, mut walked) = (0.0f32, 0.0f32);
            for _ in 0..(3.0 / TICK.as_secs_f32()) as usize {
                app.world_mut()
                    .run_system_once(move |query: MoveAndSlide, player: Single<&Motion>| {
                        let (shape, filter) = (body_collider(), SpatialQueryFilter::from_excluded_entities([me]));
                        let mut m = **player;
                        advance(&mut m, &Solids { query: &query, shape: &shape, filter: &filter }, Vec3::X * pace, false, TICK);
                        m
                    })
                    .map(|m| {
                        app.world_mut().entity_mut(me).insert((m, Transform::from_translation(m.pos)));
                        (most, walked) = (most.max(m.feet().y), m.pos.x);
                    })
                    .unwrap();
                app.world_mut().run_system_once(lean(Vec3::X)).unwrap();
                app.update();
            }
            highest.push((aside, most, walked, pace, walled));
        }
        assert!(highest.iter().all(|h| h.1 < 0.08), "aside, highest, walked to, pace, wall: {highest:.2?}");
        assert!(highest.iter().all(|h| h.2 > if h.4 { 0.0 } else { 0.5 }), "the barrel stops them: {highest:.2?}");
    }

    /// Jumped onto the slanted side of a crate, high or low above the floor: one stands there, tick
    /// after tick, and Space counts in every one of them.
    #[test]
    fn whoever_is_on_a_slanted_thing_stands_and_can_jump() {
        let turn = Quat::from_rotation_z(25f32.to_radians());
        for lift in [0.0, 0.8] {
            let mut app = world([]);
            let crate_ = (Collider::cuboid(1.6, 0.5, 1.6), Transform::from_xyz(0.0, 0.6 + lift, 0.0).with_rotation(turn));
            app.world_mut().spawn((RigidBody::Static, crate_, CollisionLayers::new(MOVABLE, LayerMask::ALL)));
            for _ in 0..5 {
                app.update();
            }
            let landing = Vec3::new(-0.2, 1.0 + lift, 0.0);
            let still = walk_for(&mut app, landing, Vec3::ZERO, 1.0, false);
            let after = &still[30..];
            assert!(after.iter().all(|m| m.ground.is_some()), "{lift}: in the air {} of {} ticks", after.iter().filter(|m| m.ground.is_none()).count(), after.len());
            assert!(after.iter().all(|m| m.feet().y > 0.5 + lift), "{lift}: fell off it: {:?}", after.last());
            // Down the slant and off it: onto the floor, never through the crate.
            let off = walk_for(&mut app, landing, Vec3::NEG_X * 2.0, 1.5, false);
            assert!(off.last().unwrap().feet().y < 0.05 && off.last().unwrap().pos.x < -0.9, "{lift}: {:?}", off.last());
            for wait in 40..46 {
                let highest = app
                    .world_mut()
                    .run_system_once(move |query: MoveAndSlide| {
                        let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                        let solids = Solids { query: &query, shape: &shape, filter: &filter };
                        let mut m = Motion::standing_at(landing);
                        (0..wait).for_each(|_| advance(&mut m, &solids, Vec3::ZERO, false, TICK));
                        let from = m.feet().y;
                        advance(&mut m, &solids, Vec3::ZERO, true, TICK);
                        (0..20).fold(0.0f32, |most, _| {
                            advance(&mut m, &solids, Vec3::ZERO, false, TICK);
                            most.max(m.feet().y - from)
                        })
                    })
                    .unwrap();
                assert!(highest > 0.8, "{lift}: a jump in tick {wait} goes {highest} m high");
            }
        }
    }

    /// Between two walls, with a crate that cannot give way, crouching or not: one stays on the floor and gets out again.
    #[test]
    fn a_wedged_crate_neither_lifts_nor_holds() {
        let walls = [-0.65, 0.65].map(|z| block(Vec3::new(8.0, 3.0, 0.4), Vec3::new(0.0, 1.5, z)));
        for low in [false, true] {
            let mut app = world(walls.clone());
            let turn = Quat::from_rotation_z(20f32.to_radians());
            let crate_ = (Collider::cuboid(0.7, 0.6, 0.8), Transform::from_xyz(1.2, 0.36, 0.0).with_rotation(turn));
            app.world_mut().spawn((RigidBody::Static, crate_, CollisionLayers::new(MOVABLE, LayerMask::ALL)));
            for _ in 0..5 {
                app.update();
            }
            let (highest, out) = app
                .world_mut()
                .run_system_once(move |query: MoveAndSlide| {
                    let (tall, short, filter) = (body_collider(), low_collider(), SpatialQueryFilter::default());
                    let solids = Solids { query: &query, shape: if low { &short } else { &tall }, filter: &filter };
                    let mut m = Motion::standing_at(Vec3::ZERO);
                    if low {
                        m.crouch();
                    }
                    let mut most = 0.0f32;
                    for _ in 0..100 {
                        advance(&mut m, &solids, Vec3::X * 2.0, false, TICK);
                        most = most.max(m.feet().y);
                    }
                    (0..60).for_each(|_| advance(&mut m, &solids, Vec3::NEG_X * 2.0, false, TICK));
                    (most, m.pos.x)
                })
                .unwrap();
            assert!(highest < 0.05 && out < -0.8, "low {low}: highest {highest}, got out to {out}");
        }
    }

    /// The end of the dock as it is: behind the barrel two crates, a flat one across them and a glass float on top.
    /// What the barrel knocks about is no staircase either (27 December: stood 0.46 m above the planks).
    #[test]
    fn nobody_climbs_what_the_barrel_knocks_over() {
        pushed_down_the_dock(|| world([]), 0.0);
    }

    /// The same on planks with gaps between them, as on the dock: a gap under the soles is no reason to fall onto the barrel
    /// (28 December: in one walk out of five one stood on it, 0.36 m up).
    #[test]
    fn nor_on_planks_with_gaps() {
        pushed_down_the_dock(|| world((-24..24).map(|n| block(Vec3::new(0.19, 0.06, 4.0), Vec3::new(n as f32 * 0.21, 0.97, 0.0)))), 1.0);
    }

    fn pushed_down_the_dock(place: impl Fn() -> App, floor: f32) {
        let mut climbed = Vec::new();
        for i in 0..216 {
            let (aside, pace) = (((i % 27) as f32 - 13.0) * 0.015, if i / 27 % 2 == 0 { 4.6 } else { 8.4 });
            let turned = (i / 54) as f32 * 0.35;
            let mut app = place();
            let things = [
                ("barrel", Collider::cylinder(0.28, 0.82), Vec3::new(0.0, 0.41, 0.0), 0.4 + turned, 38.0),
                ("crate 1", Collider::cuboid(0.44, 0.36, 0.62), Vec3::new(0.90, 0.18, 0.07), 0.24, 18.7),
                ("crate 2", Collider::cuboid(0.42, 0.33, 0.56), Vec3::new(1.60, 0.165, -0.03), -0.12, 14.7),
                ("tray", Collider::cuboid(0.40, 0.16, 0.60), Vec3::new(1.17, 0.45, 0.04), 0.6, 7.3),
                ("float", Collider::sphere(0.17), Vec3::new(1.17, 0.71, 0.04), 0.0, 3.9),
            ];
            let names = things.each_ref().map(|t| t.0);
            let all = things.map(|(_, shape, at, turn, mass)| {
                let size = shape.aabb(RVector::ZERO, Quat::IDENTITY, 0.0).size().f32();
                let inertia = Vec3::new(size.y * size.y + size.z * size.z, size.x * size.x + size.z * size.z, size.x * size.x + size.y * size.y) * mass / 12.0;
                app.world_mut()
                    .spawn((
                        RigidBody::Dynamic,
                        (shape, Transform::from_translation(at + Vec3::Y * floor).with_rotation(Quat::from_rotation_y(turn))),
                        (Mass(mass), AngularInertia::new(inertia), NoAutoMass, NoAutoAngularInertia),
                        (LinearDamping(0.25), AngularDamping(3.5), Friction::new(0.6), Restitution::new(0.12)),
                        CollisionLayers::new(MOVABLE, LayerMask::ALL),
                    ))
                    .id()
            });
            for _ in 0..30 {
                app.update();
            }
            let motion = Motion::standing_at(Vec3::new(-1.55, floor, aside));
            let me = app.world_mut().spawn((motion, Transform::from_translation(motion.pos), body_collider(), RigidBody::Kinematic, CustomPositionIntegration)).id();
            app.update();
            let mut told = String::new();
            let mut most = 0.0f32;
            for t in 0..(3.0 / TICK.as_secs_f32()) as usize {
                let m = app
                    .world_mut()
                    .run_system_once(move |query: MoveAndSlide, player: Single<&Motion>| {
                        let (shape, filter) = (body_collider(), SpatialQueryFilter::from_excluded_entities([me]));
                        let mut m = **player;
                        advance(&mut m, &Solids { query: &query, shape: &shape, filter: &filter }, Vec3::X * pace, false, TICK);
                        m
                    })
                    .unwrap();
                app.world_mut().entity_mut(me).insert((m, Transform::from_translation(m.pos)));
                app.world_mut().run_system_once(lean(Vec3::X)).unwrap();
                app.update();
                if most < 0.26 && m.feet().y - floor >= 0.26 {
                    told = format!("case {i}, aside {aside:.2}, pace {pace}, tick {t}: feet {:.2?}", m.feet());
                    for (name, thing) in names.iter().zip(all) {
                        let at = app.world().get::<Transform>(thing).unwrap();
                        told += &format!("; {name} at {:.2?}, its up {:.2?}", at.translation, at.rotation * Vec3::Y);
                    }
                }
                most = most.max(m.feet().y - floor);
            }
            if most >= 0.26 {
                climbed.push(format!("{told}; highest {most:.2}"));
            }
        }
        assert!(climbed.is_empty(), "climbed in {} of 216:\n{}", climbed.len(), climbed.join("\n"));
    }

    /// A plank against a rock, one of the things that give: thin, so it is a way up.
    #[test]
    fn a_leaning_plank_is_still_a_ramp() {
        let mut app = world([]);
        let turn = Quat::from_rotation_z(20f32.to_radians());
        let plank = (Collider::cuboid(4.0, 0.06, 1.2), Transform::from_translation(turn * Vec3::new(2.0, 0.0, 0.0) + Vec3::X * 0.5).with_rotation(turn));
        app.world_mut().spawn((RigidBody::Static, plank, CollisionLayers::new(MOVABLE, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        let end = *walk_for(&mut app, Vec3::ZERO, Vec3::X * 3.0, 0.9, false).last().unwrap();
        assert!(end.feet().y > 0.4, "{end:?}");
        // Up onto a crate, that itself is none.
        let crate_ = (Collider::cuboid(0.8, 0.7, 1.2), Transform::from_xyz(2.75, 0.35, 0.0));
        app.world_mut().spawn((RigidBody::Static, crate_, CollisionLayers::new(MOVABLE, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        let end = *walk_for(&mut app, Vec3::ZERO, Vec3::X * 3.0, 0.9, false).last().unwrap();
        assert!(end.feet().y > 0.4, "with a crate under it: {end:?}");
    }

    /// Lying about, solid but light: a branch, one 8 cm high and 20 wide.
    #[test]
    fn driftwood_is_walked_over() {
        let mut app = world([]);
        let branch = (Collider::capsule(0.04, 2.0), Transform::from_xyz(1.0, 0.04, 0.0).with_rotation(Quat::from_rotation_x(90f32.to_radians())));
        app.world_mut().spawn((RigidBody::Static, branch, CollisionLayers::new(MOVABLE, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        let end = *walk_for(&mut app, Vec3::ZERO, Vec3::X * 3.0, 1.0, false).last().unwrap();
        assert!(end.pos.x > 2.0, "{end:?}");
    }

    /// Between a barrel that will not budge and a wall: in, and out again.
    #[test]
    fn nobody_is_caught_between_a_thing_and_a_wall() {
        let mut app = world([block(Vec3::new(0.2, 3.0, 20.0), Vec3::new(0.0, 1.5, 0.0))]);
        app.world_mut().spawn((RigidBody::Static, Collider::cylinder(0.29, 0.82), Transform::from_xyz(1.0, 0.41, 0.0), CollisionLayers::new(MOVABLE, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        let inside = Vec3::new(0.42, 0.0, 0.45);
        for (way, far) in [(Vec3::Z, 1.0), (Vec3::new(1.0, 0.0, 1.0).normalize(), 1.0)] {
            let end = *walk_for(&mut app, inside, way * 3.0, 0.8, false).last().unwrap();
            assert!(end.pos.z > inside.z + far, "{way}: {end:?}");
        }
        // And pressed into the gap, it goes neither up nor through.
        let end = *walk_for(&mut app, Vec3::new(0.42, 0.0, 1.5), Vec3::NEG_Z * 3.0, 1.0, false).last().unwrap();
        assert!(end.feet().y < 0.05, "{end:?}");
    }

    #[test]
    fn a_thing_to_push_can_still_be_stood_and_walked_on() {
        let mut app = world([]);
        app.world_mut().spawn((RigidBody::Static, block(Vec3::new(4.0, 0.8, 4.0), Vec3::new(0.0, 0.4, 0.0)), CollisionLayers::new(MOVABLE, LayerMask::ALL)));
        for _ in 0..5 {
            app.update();
        }
        let path = walk_for(&mut app, Vec3::Y * 0.8, Vec3::X * 2.0, 0.6, false);
        assert!(path.iter().all(|m| (m.feet().y - 0.8).abs() < 0.03), "{:?}", path.last());
        assert!(path.last().unwrap().pos.x > 0.9, "{:?}", path.last());
    }

    #[test]
    fn walks_on_flat_ground_at_full_speed() {
        let path = walk_for(&mut world([]), Vec3::ZERO, Vec3::X * 4.0, 2.0, false);
        let end = path.last().unwrap();
        assert!((7.5..8.1).contains(&end.pos.x), "{end:?}");
        assert!(path.iter().all(|m| m.ground.is_some() && m.feet().y.abs() < 0.03));
    }

    #[test]
    fn a_wall_stops_you_and_a_glancing_wall_does_not() {
        let mut app = world([block(Vec3::new(0.2, 3.0, 20.0), Vec3::new(2.0, 1.5, 0.0))]);
        let end = *walk_for(&mut app, Vec3::ZERO, Vec3::X * 8.0, 2.0, false).last().unwrap();
        assert!((1.4..1.62).contains(&end.pos.x), "{end:?}");
        let end = *walk_for(&mut app, Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0), 2.0, false)
            .last()
            .unwrap();
        assert!(end.pos.x < 1.62 && end.pos.z > 6.0, "{end:?}");
    }

    #[test]
    fn climbs_stairs_and_comes_back_down_them() {
        let stairs = |i: i32| {
            let top = 0.2 * (i + 1) as f32;
            block(Vec3::new(0.35, top, 4.0), Vec3::new(1.175 + 0.35 * i as f32, top / 2.0, 0.0))
        };
        let mut steps: Vec<_> = (0..10).map(stairs).collect();
        steps.push(block(Vec3::new(4.0, 2.0, 4.0), Vec3::new(6.5, 1.0, 0.0)));
        let mut app = world(steps);

        let up = *walk_for(&mut app, Vec3::ZERO, Vec3::X * 3.0, 2.0, false).last().unwrap();
        assert!((up.feet().y - 2.0).abs() < 0.05, "{up:?}");

        let down = walk_for(&mut app, Vec3::new(5.5, 2.05, 0.0), Vec3::X * -3.0, 2.0, false);
        assert!(down.last().unwrap().feet().y < 0.05, "{:?}", down.last());
        assert!(down.iter().all(|m| m.ground.is_some()), "left the stairs on the way down");
    }

    #[test]
    fn a_ledge_above_step_height_blocks_but_a_jump_clears_it() {
        let mut app = world([block(Vec3::new(6.0, 0.8, 6.0), Vec3::new(4.0, 0.4, 0.0))]);
        let end = *walk_for(&mut app, Vec3::ZERO, Vec3::X * 4.0, 1.5, false).last().unwrap();
        assert!(end.pos.x < 0.75 && end.feet().y < 0.05, "{end:?}");
        let end = *walk_for(&mut app, Vec3::X * 0.2, Vec3::X * 4.0, 1.2, true).last().unwrap();
        assert!((end.feet().y - 0.8).abs() < 0.05, "{end:?}");
    }

    /// How high an edge may be that one walks over: the same for a wall, a rail as thin as a hand, one that leans out,
    /// and at any angle.
    #[test]
    fn no_edge_much_higher_than_a_step_is_walked_over() {
        let mut out = String::new();
        for (what, wide, leans) in [("wall", 3.0f32, 0.0f32), ("rail", 0.12, 0.0), ("leaning rail", 0.12, 0.2), ("leaning in", 0.12, -0.2)] {
            for speed in [1.5f32, 4.6, 8.4] {
                for aside in [0.0f32, 0.5, 1.0] {
                    let (mut most, mut at_there) = (0.0, Vec3::ZERO);
                    for i in 30..90 {
                        let high = i as f32 * 0.01;
                        let (body, mut at) = block(Vec3::new(wide, 3.0, 120.0), Vec3::ZERO);
                        // Its near upper edge is at x 1, so high.
                        let turn = Quat::from_rotation_z(-leans);
                        at.rotation = turn;
                        at.translation = Vec3::new(1.0, high, 0.0) - turn * Vec3::new(-wide * 0.5, 1.5, 0.0);
                        let wish = Vec3::new(1.0, 0.0, aside).normalize() * speed;
                        let path = walk_for(&mut world([(body, at)]), Vec3::ZERO, wish, 3.0, false);
                        if let Some(m) = path.iter().find(|m| m.pos.x > 1.1) {
                            (most, at_there) = (high, m.feet());
                        }
                    }
                    if most > 0.48 {
                        out += &format!("{what}, {speed} m/s, {aside} aside: {most:.2} m, feet {at_there:.2}\n");
                    }
                }
            }
        }
        assert!(out.is_empty(), "\n{out}");
    }

    #[test]
    fn walks_up_a_gentle_slope_but_not_a_steep_one() {
        let wish = Vec3::X * 4.0;
        let from = Vec3::X * -1.0;
        let gentle = *walk_for(&mut world([ramp(35.0)]), from, wish, 1.5, false).last().unwrap();
        assert!(gentle.feet().y > 2.0, "{gentle:?}");
        let steep = *walk_for(&mut world([ramp(60.0)]), from, wish, 1.5, false).last().unwrap();
        assert!(steep.feet().y < 0.5, "{steep:?}");
    }

    #[test]
    fn stands_still_on_a_slope() {
        let feet = Vec3::new(4.0, 4.0 * 35f32.to_radians().tan() + 0.3, 0.0);
        let path = walk_for(&mut world([ramp(35.0)]), feet, Vec3::ZERO, 3.0, false);
        // the drop onto the ramp may still be finishing in the first moments
        let drift = path.last().unwrap().pos.distance(path[40].pos);
        assert!(drift < 0.02, "slid {drift} m");
    }

    #[test]
    fn walks_underneath_a_floor_it_can_also_stand_on() {
        let deck = || [block(Vec3::new(8.0, 0.2, 8.0), Vec3::new(0.0, 2.6, 0.0))];
        let below = *walk_for(&mut world(deck()), Vec3::X * -6.0, Vec3::X * 4.0, 1.5, false)
            .last()
            .unwrap();
        assert!(below.pos.x > -1.0 && below.feet().y < 0.05, "{below:?}");
        let above = *walk_for(&mut world(deck()), Vec3::Y * 2.75, Vec3::X * 1.0, 1.0, false)
            .last()
            .unwrap();
        assert!((above.feet().y - 2.7).abs() < 0.05, "{above:?}");
    }

    #[test]
    fn does_not_pass_through_a_thin_wall_at_a_run() {
        let mut app = world([block(Vec3::new(0.02, 3.0, 20.0), Vec3::new(3.0, 1.5, 0.0))]);
        let path = walk_for(&mut app, Vec3::ZERO, Vec3::X * 30.0, 2.0, false);
        assert!(path.iter().all(|m| m.pos.x < 3.0));
    }
}
