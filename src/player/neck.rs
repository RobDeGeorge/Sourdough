//! How far one turns the head: with one's own eyes, sitting, no further than a neck and a back go, and nowhere into one's own
//! collar (the owner's note 162). Switch `head_limits`; the numbers are `neck.…` in `assets/feel.json`.
//!
//! The eye goes round the neck and does not turn on the spot, or whoever looks over the shoulder has their neck before them.
//! `world/body.rs` says where the collar is and which way the seat looks, `camera.rs` moves the eye, and here the gaze is held.

use bevy::prelude::*;

use super::camera::PlayerCamera;
use super::input::{MAX_PITCH, PlayerIntent};
use crate::feel::Feel;
use crate::switches::Switches;
use crate::world::gait::wrap;

/// Half as wide as the opening for the neck in what one wears, metres.
const RIM: f32 = 0.08;
/// Every gaze may go so far down. Little, for it is the lower edge of the picture that counts: in a wide one it is far below the middle.
const ALWAYS: f32 = 0.25;
/// The last of the way down in which it gets stiffer, radians.
const SOFT: f32 = 0.25;

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Neck {
    /// One looks with one's own eyes.
    pub own: bool,
    /// Which way the seat looks, as soon as one sits in it altogether.
    pub seat: Option<f32>,
    /// Which way the chest looks.
    pub chest: f32,
    /// The middle of the collar, from the eye: as if the seat stood level.
    pub lid: Vec3,
    /// From the neck to between the eyes, of somebody who looks to -z.
    pub eyes: Vec3,
    /// How far the eye has gone round the neck.
    pub swung: Vec3,
}

impl Neck {
    /// Where the eye goes as one looks aside from a seat.
    pub fn swings(&self, yaw: f32, most: f32) -> Vec3 {
        let Some(seat) = self.seat.filter(|_| self.own) else { return Vec3::ZERO };
        let aside = wrap(yaw - seat).clamp(-most, most);
        (Quat::from_rotation_y(seat + aside) - Quat::from_rotation_y(seat)) * self.eyes
    }

    /// How far down one can look without the collar in the picture, which shows `half` to below its middle. Straight ahead its middle
    /// stays out, aside all of it. Without a seat the chest comes along, only later, so that counts as ahead; and who looks back over the
    /// shoulder, from a ladder or an edge, turns all of themselves and sees where they would come down.
    pub fn lowest(&self, yaw: f32, half: f32) -> f32 {
        let (down, ahead) = (-self.lid.y, self.lid.dot(Quat::from_rotation_y(yaw) * Vec3::NEG_Z));
        // Lying, hanging: it is not below.
        if down < 0.05 {
            return -MAX_PITCH;
        }
        let off = wrap(yaw - self.chest).abs();
        let aside = ((off - if self.seat.is_some() { 0.35 } else { 0.70 }) / 0.65).clamp(0.0, 1.0);
        let (middle, rim) = (down.atan2(ahead) - 0.05, down.atan2(ahead + RIM));
        let angle = middle + (rim - middle) * aside * aside * (3.0 - 2.0 * aside);
        let held = (angle - half).clamp(ALWAYS, MAX_PITCH);
        let back = if self.seat.is_some() { 0.0 } else { ((off - 1.5) / 0.6).clamp(0.0, 1.0) };
        -(held + (MAX_PITCH - held) * back * back * (3.0 - 2.0 * back))
    }
}

/// How far one turns aside from a seat, radians: with the head, and with chest and shoulders besides.
pub fn turns(feel: Option<&Feel>) -> (f32, f32) {
    let of = |name, usual: f32| feel.map_or(usual, |f| f.get(name, usual)).to_radians();
    (of("neck.head", 75.0), of("neck.chest", 35.0))
}

/// Turned by `by` from `at`: as it is up to `from`, then ever less, and never past `most`. Back again it goes as it is.
fn stiff(at: f32, by: f32, from: f32, most: f32) -> f32 {
    let side = if by < 0.0 { -1.0 } else { 1.0 };
    let (at, by) = (at * side, by.abs());
    let free = (from - at).clamp(0.0, by);
    let (near, left) = (at + free, by - free);
    side * if left > 0.0 && near < most { most - (most - near) * (-left / (most - from).max(0.01)).exp() } else { near }
}

/// The gaze before keys and mouse were read.
#[derive(Resource, Default)]
pub(super) struct Before(Vec2);

pub(super) fn note(intent: Res<PlayerIntent>, mut before: ResMut<Before>) {
    before.0 = Vec2::new(intent.yaw, intent.pitch);
}

pub(super) fn hold(
    time: Res<Time<Real>>,
    (neck, before): (Res<Neck>, Res<Before>),
    (switches, feel): (Option<Res<Switches>>, Option<Res<Feel>>),
    camera: Query<&Projection, With<PlayerCamera>>,
    mut intent: ResMut<PlayerIntent>,
) {
    if !neck.own || !switches.is_some_and(|s| s.on("head_limits")) {
        return;
    }
    let half = camera.iter().find_map(|p| if let Projection::Perspective(p) = p { Some(p.fov * 0.5) } else { None }).unwrap_or(0.52);
    let (head, chest) = turns(feel.as_deref());
    let softly = feel.as_deref().map_or(25.0, |f| f.get("neck.stiff", 25.0)).to_radians();
    let now = held(&neck, before.0, Vec2::new(intent.yaw, intent.pitch), (head + chest, softly), half, time.delta_secs().min(0.05));
    if now != Vec2::new(intent.yaw, intent.pitch) {
        (intent.yaw, intent.pitch) = (now.x, now.y);
    }
}

/// From where one looked to where one wants to look, yaw and pitch: where one looks.
fn held(neck: &Neck, was: Vec2, wants: Vec2, (most, softly): (f32, f32), half: f32, dt: f32) -> Vec2 {
    // Somebody else may have turned it too far, as a ship does under one: it comes back, and not at a blow.
    let back = 1.0 - (-7.0 * dt).exp();
    let mut now = wants;
    if let Some(seat) = neck.seat {
        let at = wrap(was.x - seat);
        let mut to = stiff(at, wants.x - was.x, most - softly, most);
        to += (to.clamp(-most, most) - to) * back;
        now.x = was.x + to - at;
    }
    let lowest = neck.lowest(now.x, half);
    if lowest > -MAX_PITCH + 0.01 {
        if wants.y < was.y {
            now.y = -stiff(-was.y, was.y - wants.y, -lowest - SOFT, -lowest);
        }
        now.y += (now.y.max(lowest) - now.y) * back;
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOST: (f32, f32) = (1.92, 0.44);
    const DT: f32 = 1.0 / 60.0;

    fn sat(seat: f32) -> Neck {
        Neck { own: true, seat: Some(seat), chest: seat, lid: Vec3::new(0.0, -0.20, 0.0) + Quat::from_rotation_y(seat) * Vec3::Z * 0.085, eyes: Vec3::new(0.0, 0.20, -0.085), swung: Vec3::ZERO }
    }

    #[test]
    fn it_gets_stiffer_and_never_goes_past() {
        for side in [-1.0, 1.0] {
            let (mut at, mut last) = (0.0f32, 1.0f32);
            for _ in 0..200 {
                let to = stiff(at, 0.05 * side, 1.48, 1.92);
                let step = (to - at) * side;
                assert!(step >= 0.0 && step <= last + 1e-5 && to * side <= 1.92, "{at} {to}");
                (at, last) = (to, step);
            }
            assert!(at * side > 1.90);
            assert!((stiff(at, -0.05 * side, 1.48, 1.92) - (at - 0.05 * side)).abs() < 1e-5, "back at once");
            // In one go or in many, it comes to the same.
            let many = (0..30).fold(1.2, |at, _| stiff(at, 0.02, 1.48, 1.92));
            assert!((many - stiff(1.2, 0.6, 1.48, 1.92)).abs() < 1e-4);
        }
    }

    #[test]
    fn a_hard_pull_at_the_mouse_stays_in_the_neck() {
        for seat in [0.0, 3.0, -3.1, 40.0] {
            let neck = sat(seat);
            let mut look = Vec2::new(seat, 0.0);
            for n in 0..400 {
                let pull = Vec2::new(if n < 200 { 0.4 } else { -0.4 }, -0.1);
                look = held(&neck, look, look + pull, MOST, 0.52, DT);
                assert!(wrap(look.x - seat).abs() <= MOST.0 + 1e-3, "{look}");
            }
            assert!(wrap(look.x - seat) < -1.8 && look.y >= neck.lowest(look.x, 0.52) - 0.02, "{look}");
        }
    }

    #[test]
    fn turned_too_far_by_something_else_it_comes_back_softly() {
        let neck = sat(0.0);
        let mut look = Vec2::new(2.8, 0.0);
        for _ in 0..120 {
            let to = held(&neck, look, look, MOST, 0.52, DT);
            assert!((to - look).length() < 0.12);
            look = to;
        }
        assert!((look.x - MOST.0).abs() < 0.01);
    }

    #[test]
    fn from_a_ladder_one_sees_where_one_would_come_down() {
        let free = Neck { seat: None, ..sat(0.0) };
        for side in [-1.0, 1.0] {
            for off in [130f32, 150.0, 180.0] {
                let lowest = free.lowest(side * off.to_radians(), 0.52);
                assert!((lowest + MAX_PITCH).abs() < 1e-3, "{off}: {lowest}");
            }
            // Standing, the chest is half a turn of the head behind.
            let (ahead, late) = (free.lowest(0.0, 0.52), free.lowest(side * 34f32.to_radians(), 0.52));
            assert!((ahead - late).abs() < 0.10, "{ahead} {late}");
            // Just over the shoulder the collar stays out, and nothing jumps on the way there.
            assert!(free.lowest(side * 1.45, 0.52) > -0.75, "{}", free.lowest(side * 1.45, 0.52));
            for n in 0..180 {
                let at = |n: i32| free.lowest(side * (n as f32).to_radians(), 0.52);
                assert!((at(n + 1) - at(n)).abs() < 0.06, "{n}");
            }
        }
    }

    #[test]
    fn on_foot_and_from_outside_nothing_is_held() {
        let free = Neck { seat: None, ..sat(0.0) };
        let wants = Vec2::new(2.9, -1.0);
        assert_eq!(held(&free, Vec2::new(2.8, -0.9), wants, MOST, 0.52, DT).x, wants.x);
        let ahead = held(&Neck { chest: 2.9, lid: Vec3::new(0.0, -0.2, 0.0) - Quat::from_rotation_y(2.9) * Vec3::NEG_Z * 0.085, ..free }, Vec2::new(2.9, -1.0), Vec2::new(2.9, -MAX_PITCH), MOST, 0.52, DT);
        assert_eq!(ahead, Vec2::new(2.9, -MAX_PITCH), "one's own feet are still there");
        assert_eq!(Neck { own: false, ..sat(0.0) }.swings(1.0, 1.9), Vec3::ZERO);
    }
}
