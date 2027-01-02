//! Oneself seen from behind or from the front, on foot (note 146): V, and the page Dev.
//!
//! Some ninety systems take the camera for the player's head: what one reaches, which door opens, where a shot goes, what is
//! heard. So the camera is at the head all the while, and stands off only while the picture is drawn: `step_out` moves it last of
//! all, `step_in` puts it back first. What looks at its `GlobalTransform` (how fine a thing is drawn) sees it where it stands.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::camera::{CameraSystems, PlayerCamera};
use super::motion::{BOUGH, LOOSE};
use super::{MoveMode, Player, PlayerIntent};
use crate::state::Eye;
use crate::world::water::Sea;

/// Metres to the right of the head, up and back: from behind, over the shoulder.
const BEHIND: Vec3 = Vec3::new(0.45, 0.12, 2.9);
/// The same before the face.
const BEFORE: Vec3 = Vec3::new(0.0, 0.0, 2.3);
/// The eye is a ball of this size, so that no wall is cut open.
const BALL: f32 = 0.2;
/// Nearer than this the body would be seen from inside: then rather out of one's own eyes.
const NEAREST: f32 = 0.6;
/// How far away the dot still points at something.
const FAR: f32 = 300.0;

#[derive(Resource, Default)]
pub struct Outside {
    /// Metres from the head to the eye, as it is now.
    pub off: f32,
    /// The head, while the eye is somewhere else.
    head: Option<Transform>,
    /// Which way one looks, before the head was turned to what the dot points at.
    look: Quat,
    /// What the dot points at.
    at: Option<Vec3>,
    /// From the front: how far round the head the eye has gone, for there was something in its way.
    round: f32,
}

/// Where the eye looks for room before the face, in this order, in radians round the head.
const ROUND: [f32; 7] = [0.0, 0.6, -0.6, 1.2, -1.2, 1.8, -1.8];
/// So much room is enough, in metres.
const ROOM: f32 = 1.3;

/// How far round the eye goes: straight before the face if there is all the room, else where it is as long as there is enough,
/// else to the first place that has enough, else to the best.
fn goes_round(now: f32, most: f32, free: impl Fn(f32) -> f32) -> f32 {
    if free(0.0) >= most - 0.01 || now == 0.0 && free(0.0) >= ROOM {
        return 0.0;
    }
    if now != 0.0 && free(now) >= ROOM {
        return now;
    }
    ROUND.into_iter().find(|r| free(*r) >= ROOM).unwrap_or_else(|| ROUND.into_iter().fold(0.0, |best, r| if free(r) > free(best) { r } else { best }))
}

/// The eye leaves the head. Whoever wants to know where the head is comes before it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct StepsOut;

/// From here on the eye stands where this picture is drawn from. Whoever makes a picture for it (the tent's opening, a portal, a
/// mirror), or turns something towards it, asks here. Asked at any time they had the head now and then, and what was to be
/// seen in the tent from behind oneself was what the head saw, three metres nearer (note 182).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct EyeStands;

/// Seen more times nearer than this, one is behind the scope; raising it to the eye goes up to 1.5.
const SCOPE: f32 = 1.6;

impl Outside {
    /// Which way one looks, for compass and map: straight ahead, whatever the dot lies on.
    pub fn looks(&self, camera: &Transform) -> Quat {
        if self.off > 0.0 { self.look } else { camera.rotation }
    }

    /// For a film from somewhere else altogether: where the head is. The eye is put back there before the next picture is thought
    /// about, or nobody would be near the door they stand at.
    #[cfg(feature = "autotest")]
    pub fn lends(&mut self, camera: &Transform) -> Transform {
        *self.head.get_or_insert(*camera)
    }
}

pub struct OutsidePlugin;

impl Plugin for OutsidePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Outside>()
            .insert_resource(asked())
            .configure_sets(PostUpdate, EyeStands.after(StepsOut).before(TransformSystems::Propagate))
            .add_systems(First, step_in)
            .add_systems(Update, (change.before(CameraSystems), aim.after(super::camera::follow_player).in_set(CameraSystems)).in_set(crate::state::Playing))
            .add_systems(PostUpdate, step_out.in_set(StepsOut).in_set(crate::state::Playing).before(TransformSystems::Propagate));
    }
}

/// For the pictures of a walk: `MINDTIDE_EYE=behind` or `front`.
fn asked() -> Eye {
    #[cfg(feature = "autotest")]
    match std::env::var("MINDTIDE_EYE").as_deref() {
        Ok("behind") => return Eye::Behind,
        Ok("front") => return Eye::Front,
        _ => {}
    }
    Eye::Own
}

/// V, but not aboard: there it is the ship's.
fn change(mut intent: ResMut<PlayerIntent>, mode: Single<&MoveMode, With<Player>>, mut eye: ResMut<Eye>) {
    if **mode != MoveMode::Ride && std::mem::take(&mut intent.change_view) {
        *eye = eye.next();
    }
}

fn step_in(mut outside: ResMut<Outside>, camera: Option<Single<&mut Transform, With<PlayerCamera>>>) {
    if let (Some(head), Some(mut camera)) = (outside.head.take(), camera) {
        **camera = head;
    }
}

/// The eye stands beside the head, so what the dot lies on is not straight before the head. It is turned there, or shots would
/// go past on the left.
fn aim(mut outside: ResMut<Outside>, eye: Res<Eye>, camera: Single<&mut Transform, With<PlayerCamera>>) {
    let mut head = camera.into_inner();
    outside.look = head.rotation;
    if *eye != Eye::Behind || outside.off == 0.0 {
        return;
    }
    let ahead = *head.forward();
    let Some(way) = outside.at.and_then(|at| (at - head.translation).try_normalize()) else { return };
    // A thing that has just come between, or a quick turn: what was pointed at a picture ago is no good.
    if way.dot(ahead) > 0.8 {
        head.rotation = Quat::from_rotation_arc(ahead, way) * head.rotation;
    }
}

fn step_out(
    time: Res<Time>,
    (eye, intent): (Res<Eye>, Res<PlayerIntent>),
    mut outside: ResMut<Outside>,
    player: Single<(Entity, &MoveMode), With<Player>>,
    camera: Single<&mut Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    sea: Sea,
) {
    let (body, mode) = *player;
    // Through a scope one looks with one's own eye, wherever the other one stands.
    if *eye == Eye::Own || intent.zoom > SCOPE || matches!(mode, MoveMode::Ride | MoveMode::Fly) {
        (outside.off, outside.at) = (0.0, None);
        return;
    }
    let mut camera = camera.into_inner();
    let head = *camera;
    let front = *eye == Eye::Front;
    // Whoever looks one in the face looks up where one looks down.
    // A bough behind one does not bring the eye nearer: it would jump at every one of them.
    let filter = SpatialQueryFilter::from_mask(!(LOOSE | BOUGH)).with_excluded_entities([body]);
    let ball = Collider::sphere(BALL);
    let cast = |to: Vec3| {
        let way = Dir3::new(to).ok()?;
        space.cast_shape(&ball, head.translation, Quat::IDENTITY, way, &ShapeCastConfig::from_max_distance(to.length()), &filter).map(|hit| hit.distance)
    };
    let face = outside.look * Quat::from_rotation_y(std::f32::consts::PI);
    let round = if front { goes_round(outside.round, BEFORE.length(), |r| cast(Quat::from_rotation_y(r) * face * BEFORE).unwrap_or(BEFORE.length())) } else { 0.0 };
    if round != outside.round {
        // It is there at once: on the way there it would be in what it goes round.
        (outside.round, outside.off) = (round, 0.0);
    }
    let look = if front { Quat::from_rotation_y(round) * face } else { outside.look };
    let to = look * if front { BEFORE } else { BEHIND };
    let Ok(way) = Dir3::new(to) else { return };
    let free = cast(to);
    let off = comes(outside.off, to.length(), free, time.delta_secs());
    outside.off = if off < NEAREST { 0.0 } else { off };
    let mut place = head.translation + way * outside.off;
    // The surface is not to go through the eye: with the head over it the eye is over it, too.
    if outside.off > 0.0 && let Some(surface) = sea.surface(place) {
        place.y = if head.translation.y > surface { place.y.max(surface + 0.25) } else { place.y.min(surface - 0.25) };
    }
    outside.at = (!front && outside.off > 0.0).then(|| {
        // From where the head is on, or what stands between eye and body would be hit.
        let from = place + look * Vec3::NEG_Z * outside.off;
        let ahead = Dir3::new(look * Vec3::NEG_Z).unwrap_or(Dir3::NEG_Z);
        from + ahead * space.cast_ray(from, ahead, FAR, true, &filter).map_or(FAR, |hit| hit.distance.max(1.5))
    });
    if outside.off > 0.0 {
        outside.head = Some(head);
        *camera = Transform { translation: place, rotation: look, ..head };
    }
}

/// How far off the eye is next: closer quickly, and never behind what is in the way; away again slowly.
fn comes(off: f32, most: f32, hit: Option<f32>, dt: f32) -> f32 {
    let want = hit.unwrap_or(most).min(most);
    if want < off {
        (off + (want - off) * (1.0 - (-14.0 * dt).exp())).min(want + 0.5 * BALL)
    } else {
        // From one's own eyes it starts where the body can be seen from.
        let off = if want >= NEAREST { off.max(NEAREST) } else { off };
        off + (want - off) * (1.0 - (-5.0 * dt).exp())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn before_the_face_it_goes_round_what_stands_there() {
        let trunk = |r: f32| if r.abs() < 0.4 { 0.3 } else { 2.3 };
        assert_eq!(goes_round(0.0, 2.3, trunk), 0.6);
        assert_eq!(goes_round(-0.6, 2.3, trunk), -0.6, "and stays there");
        assert_eq!(goes_round(0.6, 2.3, |_| 2.3), 0.0);
        assert_eq!(goes_round(0.0, 2.3, |_| 1.5), 0.0, "a wall further off is no reason");
        assert_eq!(goes_round(0.0, 2.3, |r| if r > 1.0 { 0.9 } else { 0.2 }), 1.2);
    }

    #[test]
    fn the_eye_goes_out_and_never_stays_behind_a_wall() {
        let dt = 1.0 / 60.0;
        let mut off = 0.0;
        (0..120).for_each(|_| off = comes(off, 2.9, None, dt));
        assert!(off > 2.8, "{off}");
        off = comes(off, 2.9, Some(1.0), dt);
        assert!(off <= 1.0 + BALL, "{off}");
        (0..60).for_each(|_| off = comes(off, 2.9, Some(0.2), dt));
        assert!(off < NEAREST, "{off}");
        // In a corner it does not jump out and in.
        assert!(comes(0.0, 2.9, Some(0.3), dt) < NEAREST);
    }

    #[test]
    fn v_goes_round() {
        assert_eq!((Eye::Own.next(), Eye::Behind.next(), Eye::Front.next()), (Eye::Behind, Eye::Front, Eye::Own));
    }
}
