//! The arithmetic of two portals (the owner's note 56): where one comes out who goes in, which way and how fast,
//! when somebody goes through, and where a portal fits on a wall. Nothing is drawn or moved here.

use bevy::prelude::*;

/// Half as wide and half as high as a portal is.
pub const HALF: Vec2 = Vec2::new(0.55, 1.05);
/// Nobody leaves slower than this from a portal in the floor, or one would fall back in for ever.
const LEAST_OUT: f32 = 3.2;
/// Nor faster than this: what goes round and round between floor and ceiling gathers speed.
const MOST: f32 = 32.0;

/// One of the two, flat on a wall: its middle, and turned so that -Z looks out of the wall and +Y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portal {
    pub at: Vec3,
    pub turn: Quat,
}

impl Portal {
    /// On a surface that faces `out`. On a wall it stands upright; in floor or ceiling its top points the way one looks.
    pub fn on(at: Vec3, out: Vec3, look: Vec3) -> Self {
        let out = out.normalize_or(Vec3::Y);
        let up = if out.y.abs() < 0.7 { Vec3::Y } else { look.with_y(0.0).normalize_or(Vec3::X) };
        Self { at, turn: Transform::default().looking_to(out, up).rotation }
    }

    pub fn out(&self) -> Vec3 {
        self.turn * Vec3::NEG_Z
    }

    /// A place as the portal sees it: x to the side, y up, z how far behind the wall (in front of it is negative).
    pub fn seen(&self, p: Vec3) -> Vec3 {
        self.turn.inverse() * (p - self.at)
    }

    /// Whether this lies in the opening, `spare` metres from its rim. It is an oval.
    pub fn holds(&self, p: Vec3, spare: f32) -> bool {
        let p = self.seen(p).xy() / (HALF - spare).max(Vec2::splat(0.01));
        p.length_squared() < 1.0
    }

    /// Where on the way from `a` to `b` one goes in from the front, 0 to 1.
    pub fn crossed(&self, a: Vec3, b: Vec3) -> Option<f32> {
        let (from, to) = (self.seen(a).z, self.seen(b).z);
        if !(from < 0.0 && to >= 0.0) {
            return None;
        }
        let k = from / (from - to);
        self.holds(a.lerp(b, k), 0.0).then_some(k)
    }
}

/// From one portal to the other.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub from: Portal,
    pub to: Portal,
}

impl Way {
    /// How everything is turned that goes through: into the one is out of the other.
    pub fn turns(&self) -> Quat {
        self.to.turn * Quat::from_rotation_y(std::f32::consts::PI) * self.from.turn.inverse()
    }

    pub fn place(&self, p: Vec3) -> Vec3 {
        self.to.at + self.turns() * (p - self.from.at)
    }

    /// As fast as one went in, the other way out.
    pub fn speed(&self, v: Vec3) -> Vec3 {
        let v = self.turns() * v;
        let out = self.to.out();
        let least = LEAST_OUT * smooth((out.y - 0.5) / 0.4);
        let v = v + out * (least - v.dot(out)).max(0.0);
        v.clamp_length_max(MOST)
    }

    /// A ray that goes in, no further than `far`: after how many metres, and where and which way it goes on, clear of the wall.
    pub fn ray(&self, from: Vec3, way: Vec3, far: f32) -> Option<(f32, Vec3, Vec3)> {
        let k = self.from.crossed(from, from + way * far)?;
        let on = self.look(way);
        Some((k * far, self.place(from + way * k * far) + self.to.out() * 0.06, on))
    }

    /// The eye behind the other portal that sees what is to be seen in this one.
    pub fn eye(&self, eye: Transform) -> Transform {
        Transform { translation: self.place(eye.translation), rotation: self.turns() * eye.rotation, scale: Vec3::ONE }
    }

    /// Which way one looks after it. The body stands upright again, so of the turn only yaw and pitch are kept.
    pub fn look(&self, look: Vec3) -> Vec3 {
        self.turns() * look
    }

    /// The middle of a body `half` as high that went through at `p`: clear of the wall it came out of.
    pub fn sets_down(&self, p: Vec3, half: f32, radius: f32) -> Vec3 {
        let (p, out) = (self.place(p), self.to.out());
        // How far an upright body reaches towards the wall.
        let reach = radius + (half - radius).max(0.0) * out.y.abs() + 0.02;
        p + out * (reach - (p - self.to.at).dot(out)).max(0.0)
    }
}

/// Moves a portal so that it lies wholly on the wall, no more than `most` metres. `free` says whether a place on the
/// wall, `x` to the side and `y` up from the middle of `wish`, is good wall.
pub fn fits(wish: Portal, most: f32, free: impl Fn(Vec3) -> bool) -> Option<Portal> {
    const ROUND: usize = 12;
    let lies = |p: &Portal| {
        (0..ROUND).all(|i| {
            let (s, c) = (i as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
            free(p.at + p.turn * (Vec2::new(c, s) * (HALF + 0.03)).extend(0.0))
        }) && free(p.at)
    };
    // Outwards in rings: the nearest that is good.
    (0..=(most / 0.1) as usize).find_map(|ring| {
        let far = ring as f32 * 0.1;
        let many = if ring == 0 { 1 } else { 8 + ring * 2 };
        (0..many).find_map(|i| {
            let (s, c) = (i as f32 / many as f32 * std::f32::consts::TAU).sin_cos();
            let p = Portal { at: wish.at + wish.turn * Vec3::new(c, s, 0.0) * far, ..wish };
            lies(&p).then_some(p)
        })
    })
}

/// Two portals on one wall may not lie in each other.
pub fn apart(a: &Portal, b: &Portal) -> bool {
    let d = a.seen(b.at);
    a.out().dot(b.out()) < 0.9 || d.z.abs() > 0.2 || (d.xy() / (HALF * 2.0)).length_squared() > 1.0
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-3
    }

    /// Two walls that face each other, as in the laboratory.
    fn facing() -> Way {
        Way { from: Portal::on(Vec3::new(0.0, 1.25, 0.0), Vec3::X, Vec3::X), to: Portal::on(Vec3::new(8.0, 1.25, 3.0), Vec3::NEG_X, Vec3::X) }
    }

    #[test]
    fn what_goes_in_comes_out_as_fast() {
        let w = facing();
        // Into the wall that faces +x one goes along -x, and out of the one that faces -x along -x too.
        assert!(near(w.speed(Vec3::new(-5.0, 1.0, 0.5)), Vec3::new(-5.0, 1.0, 0.5)));
        assert!(near(w.place(Vec3::new(0.0, 1.0, 0.2)), Vec3::new(8.0, 1.0, 3.2)));
        // Out of the floor into a wall: falling becomes flying forward.
        let floor = Portal::on(Vec3::ZERO, Vec3::Y, Vec3::X);
        let out = Way { from: floor, to: w.to }.speed(Vec3::NEG_Y * 12.0);
        assert!(near(out, Vec3::NEG_X * 12.0), "{out}");
    }

    #[test]
    fn there_and_back_is_where_one_was() {
        let w = Way { from: Portal::on(Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.3, 0.1, -1.0), Vec3::X), to: Portal::on(Vec3::new(-4.0, 0.0, 9.0), Vec3::Y, Vec3::Z) };
        let back = Way { from: w.to, to: w.from };
        let p = Vec3::new(1.4, 2.3, 2.0);
        assert!(near(back.place(w.place(p)), p));
        assert!((back.turns() * w.turns()).angle_between(Quat::IDENTITY) < 1e-3);
    }

    #[test]
    fn one_goes_in_only_from_the_front_and_through_the_opening() {
        let p = facing().from;
        assert_eq!(p.crossed(Vec3::new(1.0, 1.2, 0.0), Vec3::new(-1.0, 1.2, 0.0)), Some(0.5));
        assert_eq!(p.crossed(Vec3::new(-1.0, 1.2, 0.0), Vec3::new(1.0, 1.2, 0.0)), None, "from behind");
        assert_eq!(p.crossed(Vec3::new(1.0, 1.2, 0.8), Vec3::new(-1.0, 1.2, 0.8)), None, "beside it");
        assert_eq!(p.crossed(Vec3::new(1.0, 1.2, 0.0), Vec3::new(0.5, 1.2, 0.0)), None, "not there yet");
    }

    #[test]
    fn nobody_stays_in_the_wall_or_falls_back_in() {
        let w = Way { from: facing().from, to: Portal::on(Vec3::new(4.0, 0.0, 4.0), Vec3::Y, Vec3::X) };
        let p = w.sets_down(Vec3::new(0.0, 1.0, 0.0), 0.875, 0.30);
        assert!(p.y >= 0.875, "its feet are over the floor: {p}");
        assert!(w.speed(Vec3::new(-0.5, 0.0, 0.0)).y >= LEAST_OUT - 1e-3);
        // And round and round it does not grow without end.
        assert!(w.speed(Vec3::NEG_X * 500.0).length() <= MOST + 1e-3);
    }

    #[test]
    fn the_eye_behind_the_other_one_sees_out_of_it() {
        let w = facing();
        let eye = Transform::from_xyz(3.0, 1.6, 0.4).looking_at(w.from.at, Vec3::Y);
        let there = w.eye(eye);
        // As far behind the other as the real one is before this, looking through its middle.
        assert!((there.translation.distance(w.to.at) - eye.translation.distance(w.from.at)).abs() < 1e-3);
        assert!(w.to.seen(there.translation).z > 0.0);
        assert!(near(there.forward().as_vec3(), (w.to.at - there.translation).normalize()));
    }

    #[test]
    fn it_slides_onto_the_wall_or_does_not_open() {
        // A wall 4 m wide and 2.65 high, from the floor up.
        let wall = |p: Vec3| p.z.abs() < 2.0 && (0.0..2.65).contains(&p.y);
        let wish = |y, z| Portal::on(Vec3::new(0.0, y, z), Vec3::X, Vec3::X);
        assert_eq!(fits(wish(1.3, 0.0), 0.8, wall), Some(wish(1.3, 0.0)));
        let low = fits(wish(0.6, 0.0), 0.8, wall).expect("it moves up");
        assert!(low.at.y > 1.0 && low.at.z.abs() < 0.4, "{low:?}");
        assert_eq!(fits(wish(1.3, 0.0), 0.8, |p| wall(p) && p.z.abs() < 0.4), None, "too narrow");
        assert!(!apart(&wish(1.3, 0.0), &wish(1.3, 0.6)) && apart(&wish(1.3, 0.0), &wish(1.3, 1.3)));
    }
}
