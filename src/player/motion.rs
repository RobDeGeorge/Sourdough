//! How a walking body moves through solid geometry.
//!
//! No input, camera or world rules here: given what is solid and where the body
//! wants to go, work out where it ends up. The tests at the bottom are the
//! definition of "you can walk on that".

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::prelude::*;
use std::time::Duration;

pub const BODY_HEIGHT: f32 = 1.75;
pub const BODY_RADIUS: f32 = 0.30;
/// From the centre of the body down to the soles.
pub const HALF_HEIGHT: f32 = BODY_HEIGHT / 2.0;

/// The same for a body that crouches. It is as wide as ever.
pub const LOW_HALF: f32 = 0.55;

const MAX_SLOPE_DEG: f32 = 48.0;
const STEP_HEIGHT: f32 = 0.42;
const GRAVITY: f32 = 14.5;
const JUMP_SPEED: f32 = 5.4;
const TERMINAL_SPEED: f32 = 40.0;
const GROUND_ACCEL: f32 = 45.0;
const AIR_ACCEL: f32 = 9.0;
const SKIN: f32 = 0.015;
/// Loose things up to this high are walked over; higher ones are pushed.
const WALKED_OVER: f32 = 0.25;
/// How close below the soles counts as standing on it.
const GROUND_REACH: f32 = 0.06;

/// Collision layer for things too light to stand in anybody's way.
pub const LOOSE: LayerMask = LayerMask(1 << 1);

/// Things that stand in the way but give when pushed.
pub const MOVABLE: LayerMask = LayerMask(1 << 2);

pub fn body_collider() -> Collider {
    Collider::capsule(BODY_RADIUS, BODY_HEIGHT - 2.0 * BODY_RADIUS)
}

pub fn low_collider() -> Collider {
    Collider::capsule(BODY_RADIUS, 2.0 * (LOW_HALF - BODY_RADIUS))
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
}

impl Motion {
    pub fn standing_at(feet: Vec3) -> Self {
        Self {
            pos: feet + Vec3::Y * (HALF_HEIGHT + SKIN),
            vel: Vec3::ZERO,
            ground: None,
            low: false,
        }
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

    /// Is what is underfoot here something to push rather than to climb? It can
    /// still be jumped on.
    fn gives_way(&self, from: Vec3, reach: f32) -> bool {
        let filter = self.filter.clone().with_mask(MOVABLE);
        self.query
            .cast_move(self.shape, from.real(), Quat::IDENTITY, Vec3::NEG_Y * reach, SKIN, &filter)
            .is_some()
    }

    /// Something that gives when pushed, and stands higher above the soles than one walks over:
    /// a barrel or a crate, not driftwood.
    fn to_push(&self, thing: Entity, soles: f32) -> bool {
        self.query.colliders.get(thing).is_ok_and(|(shape, at, turn, layers)| {
            layers.is_some_and(|l| l.memberships.has_all(MOVABLE)) && shape.aabb(at.0, *turn, 0.0).max.y as f32 > soles + WALKED_OVER
        })
    }

    /// The same, if it is underfoot.
    fn stands_on_one(&self, from: Vec3, soles: f32) -> bool {
        let filter = self.filter.clone().with_mask(MOVABLE);
        self.query
            .cast_move(self.shape, from.real(), Quat::IDENTITY, Vec3::NEG_Y * GROUND_REACH, SKIN, &filter)
            .is_some_and(|hit| self.to_push(hit.entity, soles))
    }

    /// Slide along whatever is in the way. With `wall_steep`, slopes too steep
    /// to walk act as upright walls, so pushing at one does not climb it. So does
    /// any slope of a thing to push: a barrel that tips over is not a ramp.
    pub(super) fn slide(&self, from: Vec3, vel: Vec3, dt: Duration, wall_steep: bool) -> (Vec3, Vec3) {
        let soles = from.y + self.shape.aabb(Vec3::ZERO.real(), Quat::IDENTITY, 0.0).min.y as f32;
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
                    && (!walkable(normal) || normal.y < 0.97 && self.to_push(hit.entity, soles))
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

    let accel = if m.ground.is_some() { GROUND_ACCEL } else { AIR_ACCEL };
    let flat = m.vel.with_y(0.0).move_towards(wish.with_y(0.0), accel * secs);

    if let (Some(up), false) = (m.ground, jump) {
        walk(m, solids, flat, up, dt);
    } else {
        let rise = if m.ground.is_some() { JUMP_SPEED } else { m.vel.y };
        fly_through_air(m, solids, flat, (rise - GRAVITY * secs).max(-TERMINAL_SPEED), dt);
    }
}

fn walk(m: &mut Motion, solids: &Solids, flat: Vec3, up: Vec3, dt: Duration) {
    let secs = dt.as_secs_f32();
    let start = m.pos;

    // The side of a thing that tips over is no way up, though the soles touch it.
    let up = if up.y < 0.97 && solids.stands_on_one(start, m.feet().y) { Vec3::Y } else { up };
    // Follow the slope, so walking downhill does not become a series of hops.
    let along = flat.with_y(-(up.x * flat.x + up.z * flat.z) / up.y);
    let (mut pos, mut vel) = solids.slide(start, along, dt, true);

    // Blocked? See whether stepping up gets further.
    let wanted = flat.length() * secs;
    let progress = |p: Vec3| (p - start).with_y(0.0).dot(flat.normalize_or_zero());
    if wanted > 1e-4 && progress(pos) < wanted * 0.9 {
        let lift = solids.clearance(start, Vec3::Y, STEP_HEIGHT);
        let (over, over_vel) = solids.slide(start + Vec3::Y * lift, flat, dt, true);
        if progress(over) > progress(pos) + wanted * 0.05
            && let Some((drop, _)) = solids.ground_below(over, lift + GROUND_REACH)
            && !solids.gives_way(over, drop + 0.02)
        {
            pos = over - Vec3::Y * drop;
            vel = over_vel;
        }
    }

    // Stay on the ground over crests and down steps; past that, fall.
    match solids.ground_below(pos, STEP_HEIGHT) {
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

fn fly_through_air(m: &mut Motion, solids: &Solids, flat: Vec3, rise: f32, dt: Duration) {
    let (pos, vel) = solids.slide(m.pos, flat.with_y(rise), dt, false);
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
pub(super) mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::mesh::MeshPlugin;
    use bevy::time::TimeUpdateStrategy;

    pub const TICK: Duration = Duration::from_micros(15_625);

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

    #[test]
    fn a_thing_that_tips_over_is_not_a_ramp() {
        let highest = |layer| walk_for(&mut tipping(layer), Vec3::ZERO, Vec3::X * 4.0, 1.5, false).iter().fold(0.0f32, |most, m| most.max(m.feet().y));
        let (fixed, movable) = (highest(LayerMask::DEFAULT), highest(MOVABLE));
        assert!(fixed > 0.5, "a slab that stays put can be walked up: {fixed}");
        assert!(movable < 0.05, "went up it: {movable}");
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
