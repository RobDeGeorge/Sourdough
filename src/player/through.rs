//! Going through a portal (note 56). The wall stays solid: whoever touches it inside the opening and wants in is put down
//! before the other one, as fast as they came. So it works also where wall and floor are one piece.

use bevy::prelude::*;

use super::motion::{BODY_RADIUS, Motion};
use crate::world::portal::{HALF, Portal, Way};

/// So near the wall counts as touching it.
const TOUCHES: f32 = 0.06;
/// Slower than this towards the wall nobody wants in.
const WANTS: f32 = 0.3;

/// After a tick: `came` is the speed before it, for the wall has taken that away by now, and `wish` where one walks.
pub fn pass(two: &[Option<Portal>; 2], m: &mut Motion, came: Vec3, wish: Vec3) -> Option<Way> {
    let [Some(a), Some(b)] = *two else { return None };
    let way = [Way { from: a, to: b }, Way { from: b, to: a }].into_iter().find(|w| goes_in(&w.from, m, came, wish))?;
    let out = way.from.out();
    let fast = if came.dot(out) < wish.dot(out) { came } else { wish };
    let mut pos = way.sets_down(m.pos, m.half(), BODY_RADIUS);
    let to = way.to;
    if to.out().y.abs() < 0.7 {
        // Wholly in the opening, or one would come out in the floor or in the next wall.
        let mut p = to.seen(pos);
        let (wide, high) = (HALF.x - BODY_RADIUS, HALF.y - m.half());
        (p.x, p.y) = (p.x.clamp(-wide, wide), p.y.clamp(-high, high));
        pos = to.at + to.turn * p;
    }
    (m.pos, m.vel, m.ground, m.flung) = (pos, way.speed(fast), None, true);
    Some(way)
}

fn goes_in(from: &Portal, m: &Motion, came: Vec3, wish: Vec3) -> bool {
    let out = from.out();
    let reach = BODY_RADIUS + (m.half() - BODY_RADIUS) * out.y.abs();
    let far = -from.seen(m.pos).z;
    // On a floor one simply falls in.
    let wants = out.y > 0.7 || came.dot(out).min(wish.dot(out)) < -WANTS;
    wants && far > 0.0 && far < reach + TOUCHES && from.holds(m.pos, 0.08)
}

#[cfg(test)]
mod tests {
    use super::super::motion::tests::{TICK, block, world};
    use super::super::motion::{Solids, advance, body_collider};
    use super::*;
    use avian3d::prelude::*;
    use bevy::ecs::system::RunSystemOnce;

    /// Two walls that face each other, at x = -6 and x = 14, and a floor.
    fn go(two: [Portal; 2], start: Vec3, wish: Vec3, seconds: f32) -> Vec<(Motion, bool)> {
        let mut app = world([block(Vec3::new(1.0, 12.0, 20.0), Vec3::new(-6.5, 6.0, 0.0)), block(Vec3::new(1.0, 12.0, 20.0), Vec3::new(14.5, 6.0, 0.0))]);
        app.world_mut()
            .run_system_once(move |query: MoveAndSlide| {
                let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                let solids = Solids { query: &query, shape: &shape, filter: &filter };
                let mut m = Motion::standing_at(start);
                (0..(seconds / TICK.as_secs_f32()) as usize)
                    .map(|_| {
                        let came = m.vel;
                        advance(&mut m, &solids, wish, false, TICK);
                        let gone = pass(&two.map(Some), &mut m, came, wish).is_some();
                        (m, gone)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    fn walls() -> [Portal; 2] {
        [Portal::on(Vec3::new(-6.0, 1.25, 0.0), Vec3::X, Vec3::X), Portal::on(Vec3::new(14.0, 1.25, 3.0), Vec3::NEG_X, Vec3::X)]
    }

    #[test]
    fn one_walks_in_here_and_out_there() {
        let way = go(walls(), Vec3::new(-4.0, 0.0, 0.0), Vec3::NEG_X * 4.6, 1.5);
        assert_eq!(way.iter().filter(|(_, gone)| *gone).count(), 1, "once, and not back again");
        let (end, _) = way.last().unwrap();
        assert!(end.pos.x > 5.0 && end.pos.x < 13.0 && (end.pos.z - 3.0).abs() < 0.3, "{end:?}");
        assert!(end.ground.is_some() && end.feet().y.abs() < 0.05, "on the floor there: {end:?}");
    }

    #[test]
    fn beside_the_opening_the_wall_is_a_wall() {
        let way = go(walls(), Vec3::new(-4.0, 0.0, 1.2), Vec3::NEG_X * 4.6, 1.5);
        assert!(way.iter().all(|(m, gone)| !gone && m.pos.x > -6.0));
        let way = go(walls(), Vec3::new(-5.65, 0.0, 0.0), Vec3::ZERO, 1.0);
        assert!(way.iter().all(|(_, gone)| !gone), "whoever only stands there stays");
    }

    #[test]
    fn who_falls_in_flies_out() {
        let floor = Portal::on(Vec3::ZERO, Vec3::Y, Vec3::X);
        let high = Portal::on(Vec3::new(-6.0, 5.0, 0.0), Vec3::X, Vec3::X);
        let way = go([floor, high], Vec3::new(0.0, 8.0, 0.0), Vec3::ZERO, 1.8);
        let at = way.iter().position(|(_, gone)| *gone).expect("through");
        let (fell, out) = (way[at - 1].0.vel.y, way[at].0.vel);
        assert!(fell < -10.0 && (out.x + fell).abs() < 0.5, "as fast as it fell: {fell} and {out}");
        // With no key held it still carries far across the room.
        let far = way[at..].iter().map(|(m, _)| m.pos.x).fold(f32::MIN, f32::max);
        assert!(far > 3.0, "{far}");
    }

    #[test]
    fn one_floor_to_another_does_not_swallow_one_for_ever() {
        let two = [Portal::on(Vec3::ZERO, Vec3::Y, Vec3::X), Portal::on(Vec3::new(6.0, 0.0, 0.0), Vec3::Y, Vec3::X)];
        let way = go(two, Vec3::new(0.0, 0.5, 0.0), Vec3::X * 4.6, 3.0);
        assert!(way.last().unwrap().0.ground.is_some(), "one gets out by walking");
    }
}
