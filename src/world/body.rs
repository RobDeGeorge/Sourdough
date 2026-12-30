//! One's own body: whoever was made on the character page stands in the world as well, from the neck down for one's own eye and
//! with their head in the shadow. Look down, and there are chest, legs and feet.
//!
//! `ui/desktop/whole.rs` says who it is (`Figure`), `gait.rs` how they stand and go; here it is hung on bones, given the
//! light of the world, and told what the ground is like. Nothing here moves the view or the player. Switch `own_body`.

use avian3d::prelude::*;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;

pub use super::gait::{BONES, HEAD, Places};
use super::gait::{HANDS, NECK};
use super::boat::{Aboard, Boat, Grips};
use super::cave::Hollow;
use super::gait::{Gait, LEGS, Moment};
use super::gloves::{Wears, Wrists};
use super::lights::{OTHERS, OWN_EYE, SHADOW_ONLY};
use super::painted::{Painted, dressed};
use super::postures::{self, Blend, Ladder};
use super::seats::Sitting;
use super::ship::{Cabin, PILOT};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::motion::{HALF_HEIGHT, LOOSE, Motion};
use crate::player::moves::Moves;
use super::water::Sea;
use crate::player::swim::Swim;
use crate::player::{CameraSystems, MoveMode, Outlook, Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::Switches;

/// The ground is looked for from this far above the soles to that far below.
const OVER: f32 = 0.55;
const UNDER: f32 = 0.75;

/// A hand that is there only at times: 0 left, 1 right, and when.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Hand(pub usize, pub u8);
/// It hangs, or lies on something.
pub const OPEN: u8 = 1;
/// Closed round an oar, a rung, the ship's stick.
pub const CLOSED: u8 = 2;
/// The other one wears a glove and holds something.
pub const GLOVED: u8 = 4;

/// A piece of somebody, with its weights for `BONES`.
#[derive(Clone)]
pub struct Piece {
    pub mesh: Mesh,
    pub paint: StandardMaterial,
    pub skin: bool,
    /// One's own eye does not see it, the sun does.
    pub head: bool,
    /// Eyes and lashes: the sun does not see them either, only who looks one in the face.
    pub fine: bool,
    pub hand: Option<Hand>,
}

/// Who one is, from head to foot, as they were shaped. Put there by the interface, whenever somebody else is chosen.
#[derive(Resource)]
pub struct Figure {
    pub pieces: Vec<Piece>,
    /// Where the bones begin while nothing is bent.
    pub joints: Places,
    pub eyes: Vec3,
}

#[derive(Component)]
struct Bone(usize);

/// A piece of the body as it stands in the world.
#[derive(Component)]
struct Flesh;

/// What one wears until the new body can be drawn.
#[derive(Component)]
struct Old;

/// Whether one's body is there to be seen.
#[derive(Resource, Default)]
pub struct Shown {
    /// The card can draw all of it (`ui/desktop/whole.rs` says so): before that nothing of it is seen, or hair would hang in the air alone.
    pub whole: bool,
    /// One's own arms are there now.
    pub arms: bool,
}

/// Until all of it can be drawn it stands so far under the ground: only what is drawn is made ready to be drawn.
const AWAY: f32 = 60.0;

#[derive(Resource, Default)]
struct Own {
    gait: Gait,
    blend: Blend,
    /// The water: how far through a stroke, how flat one lies.
    stroke: f32,
    along: f32,
}

/// The ship's ladder in her own space: `petrel.py`.
const LADDER: Ladder = Ladder { foot: Vec3::new(-1.51, -1.03, -1.45), knee: Vec3::new(-1.21, 0.80, -1.45), top: Vec3::new(-0.70, 1.17, -1.45), rung: 0.262 };
/// Where the ankles are of whoever rows, and of the pilot.
const IN_BOAT: Vec3 = Vec3::new(0.14, 0.24, -0.30);
const IN_SHIP: Vec3 = Vec3::new(0.17, 0.46, -1.36);

/// Further behind oneself than this one sees all of oneself: in the ship, with V.
const BEHIND: f32 = 0.6;

pub struct BodyPlugin;

impl Plugin for BodyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Own>().init_resource::<Shown>().add_systems(
            Update,
            (hang.run_if(resource_exists_and_changed::<Figure>.or_else(arrived)), shed, stand.after(CameraSystems).after(Wears), eye_sees, in_the_dark).chain().run_if(in_state(AppState::Playing).and_then(resource_exists::<Figure>)),
        );
        #[cfg(feature = "autotest")]
        app.add_systems(Update, (tests::from_outside, tests::redress.run_if(resource_exists::<Figure>)).after(stand).run_if(in_state(AppState::Playing)));
    }
}

/// In another area what stood in the last one is gone.
fn arrived(bones: Query<(), With<Bone>>) -> bool {
    bones.is_empty()
}

fn hang(
    mut commands: Commands,
    figure: Res<Figure>,
    mut shown: ResMut<Shown>,
    switches: Res<Switches>,
    area: Res<CurrentArea>,
    was: Query<(Entity, Has<Old>), Or<(With<Bone>, With<Flesh>)>>,
    (mut meshes, mut painted, mut binds): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>, ResMut<Assets<SkinnedMeshInverseBindposes>>),
) {
    let on = switches.on("own_body");
    for (e, old) in &was {
        // What could be seen until now stays until the new one can: of the last two, one. What never was goes at once.
        if !on || old == shown.whole {
            commands.entity(e).despawn();
        } else if !old {
            commands.entity(e).insert(Old);
        }
    }
    *shown = Shown { whole: false, arms: on && shown.arms };
    if !on {
        return;
    }
    let joints: Vec<Entity> = BONES.iter().enumerate().map(|(i, name)| commands.spawn(((InArea, Layer::People), Bone(i), Name::new(format!("Body_{name}")), Transform::from_translation(figure.joints[i]))).id()).collect();
    // Bones are only told how far they turn from how they were made, so all of them rest unturned.
    let bind = binds.add(figure.joints.iter().map(|at| Mat4::from_translation(-*at)).collect::<Vec<_>>());
    for piece in &figure.pieces {
        let paint = dressed(if piece.skin { "PaintSkin" } else { "PaintCloth" }, piece.paint.clone(), &area);
        let mut worn = paint.clone();
        if !piece.skin && !piece.head {
            // Where cloth folds in an armpit one sees its inside: lit as if it looked up to the sky, that was a pale face.
            (worn.base.double_sided, worn.base.cull_mode) = (false, None);
            worn.extension.worn();
        }
        let (paint, worn) = (painted.add(paint), painted.add(worn));
        // Twice: whole for the sun and for whoever looks from elsewhere, and for one's own eye without head and collar.
        for own in [false, true] {
            if own && piece.head {
                continue;
            }
            let mesh = if own { without_collar(&piece.mesh, figure.joints[NECK]) } else { piece.mesh.clone() };
            let mut flesh = commands.spawn((
                (InArea, Layer::People),
                Flesh,
                Name::new("Body_Piece"),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(if own { worn.clone() } else { paint.clone() }),
                SkinnedMesh { inverse_bindposes: bind.clone(), joints: joints.clone() },
                // Its box is where it was made, not where it is.
                NoFrustumCulling,
                Transform::default(),
                Visibility::Hidden,
            ));
            if let Some(hand) = piece.hand {
                flesh.insert(hand);
            }
            if own {
                flesh.insert((RenderLayers::layer(OWN_EYE), NotShadowCaster));
            } else if piece.fine {
                flesh.insert((RenderLayers::layer(OTHERS), NotShadowCaster));
            } else {
                flesh.insert(SHADOW_ONLY.with(OTHERS));
            }
        }
    }
}

/// No sky comes into the cave. In sixteenths: what a body is painted with goes to the card anew each time.
fn in_the_dark(caves: Query<&Transform, With<Hollow>>, eye: Single<&Transform, (With<PlayerCamera>, Without<Hollow>)>, flesh: Query<Ref<MeshMaterial3d<Painted>>, With<Flesh>>, mut painted: ResMut<Assets<Painted>>, mut told: Local<f32>) {
    let dark = shut_in(caves.iter().map(|at| Hollow::inside(eye.translation - at.translation)).fold(0.0, f32::max));
    for paint in &flesh {
        // A body put on anew has not been told yet.
        if (dark != *told || paint.is_added() && dark > 0.0) && let Some(mut paint) = painted.get_mut(&paint.0) {
            paint.extension.shut_in(dark);
        }
    }
    *told = dark;
}

/// So much of the sky's light a body keeps where the rock lets none in. With nothing, and with a fifth, one stood before the rock
/// like a hole; with this it is about as bright as the rock beside it, at the mouth, inside and deep in.
const LEFT_IN_THERE: f32 = 0.6;

fn shut_in(inside: f32) -> f32 {
    (inside * 16.0).round() / 16.0 * (1.0 - LEFT_IN_THERE)
}

/// One's own eye has its own body before it, and an eye that is somewhere else the whole of it.
fn eye_sees(outlook: Res<Outlook>, camera: Single<(Entity, Option<&RenderLayers>), With<PlayerCamera>>, mut commands: Commands) {
    let (eye, layers) = *camera;
    let (sees, not) = if outlook.behind > BEHIND || asked().is_some_and(|a| a[0] > 0.0) { (OTHERS, OWN_EYE) } else { (OWN_EYE, OTHERS) };
    let now = layers.cloned().unwrap_or_default();
    if !now.intersects(&RenderLayers::layer(sees)) || now.intersects(&RenderLayers::layer(not)) {
        commands.entity(eye).insert(now.with(sees).without(not));
    }
}

/// For one's own eye there is no collar to look into: whatever stands up round the neck is drawn in to its middle, and so
/// closes the clothes there like a lid.
fn without_collar(mesh: &Mesh, neck: Vec3) -> Mesh {
    let mut mesh = mesh.clone();
    let mut lid = vec![];
    if let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for (i, p) in points.iter_mut().enumerate() {
            if p[1] > neck.y + 0.005 && (p[0] - neck.x).abs() < 0.13 {
                *p = [neck.x, neck.y + 0.005, neck.z];
                lid.push(i);
            }
        }
    }
    if let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        lid.iter().for_each(|i| normals[*i] = [0.0, 1.0, 0.0]);
    }
    mesh
}

/// For pictures only: `MINDTIDE_OUTSIDE`, see `from_outside`.
#[cfg(feature = "autotest")]
fn asked() -> Option<[f32; 4]> {
    static ASKED: std::sync::OnceLock<Option<[f32; 4]>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var("MINDTIDE_OUTSIDE").ok()?.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<f32>>().try_into().ok())
}

#[cfg(not(feature = "autotest"))]
fn asked() -> Option<[f32; 4]> {
    None
}

/// How flat one lies in the water at such a speed, of which so much goes the way one looks.
fn lies_flat(speed: f32, ahead: f32) -> f32 {
    ((speed - 0.25) / 1.2).clamp(0.0, 1.0) * (0.25 + 0.75 * (ahead / speed.max(0.1)).clamp(0.0, 1.0))
}

/// The new body can be drawn: off with the old one, in the same picture.
fn shed(mut commands: Commands, shown: Res<Shown>, old: Query<Entity, With<Old>>) {
    if shown.whole {
        old.iter().for_each(|e| commands.entity(e).despawn());
    }
}

/// Where the ground is that a foot can stand on: within a step of the soles, else as high as the soles are.
fn ground(space: &SpatialQuery, not: &SpatialQueryFilter, soles: f32, at: Vec3) -> (f32, Vec3) {
    let from = at.with_y(soles + OVER);
    match space.cast_ray(from, Dir3::NEG_Y, OVER + UNDER, true, not) {
        Some(hit) if hit.normal.y > 0.5 && hit.distance > 0.0 => (from.y - hit.distance, hit.normal),
        _ => (soles, Vec3::Y),
    }
}

#[allow(clippy::type_complexity)]
fn stand(
    (time, fixed): (Res<Time>, Res<Time<Fixed>>),
    figure: Res<Figure>,
    (intent, outlook): (Res<PlayerIntent>, Res<Outlook>),
    (space, sea): (SpatialQuery, Sea),
    player: Single<(Entity, &Motion, &MoveMode, &Moves, &Swim, &Player)>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Bone>)>,
    (mut own, mut shown, wrists): (ResMut<Own>, ResMut<Shown>, Res<Wrists>),
    (sitting, aboard, grips, cabin, ladder, boats): (Res<Sitting>, Res<Aboard>, Res<Grips>, Res<Cabin>, Res<super::cellar::OnLadder>, Query<&Transform, (With<Boat>, Without<Bone>)>),
    mut bones: Query<(&Bone, &mut Transform, Has<Old>)>,
    (mut flesh, old): (Query<(&mut Visibility, Option<&Hand>, Has<Old>), With<Flesh>>, Query<(), (With<Flesh>, With<Old>)>),
) {
    let (body, motion, mode, moves, swim, player) = *player;
    let boat = aboard.0.and_then(|b| boats.get(b).ok());
    let seen = match mode {
        MoveMode::Walk | MoveMode::Sit | MoveMode::Ride => true,
        MoveMode::Row => boat.is_some(),
        MoveMode::Fly => false,
    };
    let there = !flesh.is_empty();
    // One does not work with one glove.
    let gloved = matches!(wrists.0, [None, Some(_)]);
    let hands = [0, 1].map(|side| match mode {
        MoveMode::Row if grips.0[side].is_some() => CLOSED,
        MoveMode::Ride => CLOSED,
        _ if gloved && side == 0 => GLOVED,
        _ => OPEN,
    });
    for (mut v, hand, old) in &mut flesh {
        // Until it can all be drawn both of the new ones are, far down, to be made ready.
        v.set_if_neq(if seen && (!shown.whole && !old || hand.is_none_or(|h| h.1 & hands[h.0] != 0)) { Visibility::Inherited } else { Visibility::Hidden });
    }
    let arms = seen && there && (shown.whole || !old.is_empty());
    if shown.arms != arms {
        shown.arms = arms;
    }
    if !seen {
        *own = Own::default();
        return;
    }
    let own = &mut *own;
    let dt = time.delta_secs().min(0.05);
    let not = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([body]);
    let feet = player.drawn_feet(motion, fixed.overstep_fraction());
    let pitch = asked().filter(|a| a[0] == 0.0).map_or(intent.pitch, |a| a[2].to_radians());
    let (rest, eyes, look) = (&figure.joints, figure.eyes, (intent.yaw, pitch));
    let high = rest[LEGS[0][4]].y;
    let eye = camera.translation;
    let mirrored = |p: Vec3| [Vec3::new(-p.x, p.y, p.z), p];
    let (manner, eye, plan) = match (mode, swim) {
        (MoveMode::Sit, _) => {
            let (on, out) = (sitting.on(), sitting.out);
            let floor = |at: Vec3| space.cast_ray(at - Vec3::Y * 0.02, Dir3::NEG_Y, 0.72, true, &not).filter(|h| h.normal.y > 0.4 && h.distance > 0.0).map(|h| at.y - 0.02 - h.distance);
            (1, eye, Some(postures::sits(on, out, sitting.down, high, &floor)))
        }
        (MoveMode::Row, _) => {
            let frame = boat.copied().unwrap_or_default();
            // The hand is before the wrist, and lies over the oar.
            let hands = grips.0.map(|g| g.map(|(g, _)| frame.transform_point(g + Vec3::new(0.0, 0.035, 0.085))));
            let mut plan = postures::aboard(frame, mirrored(IN_BOAT), hands, 1.0, eye);
            plan.handles = grips.0.map(|g| g.map(|(at, thumb)| (frame.transform_point(at), frame.rotation * thumb)));
            (2, eye, Some(plan))
        }
        (MoveMode::Ride, _) if let Some((frame, ladder)) = &ladder.0 => (7, eye, Some(postures::climbs(*frame, ladder, eye, high))),
        (MoveMode::Ride, _) if cabin.climbs => (3, eye, Some(postures::climbs(cabin.frame, &LADDER, eye, high))),
        (MoveMode::Ride, _) => {
            let eye = if outlook.behind > 0.0 { cabin.frame.transform_point(PILOT) } else { eye };
            let hands = cabin.hands.map(|h| Some(cabin.frame.transform_point(h + Vec3::new(0.0, 0.03, 0.085))));
            let mut plan = postures::aboard(cabin.frame, mirrored(IN_SHIP), hands, 0.3, eye);
            plan.handles = cabin.hands.map(|h| Some((cabin.frame.transform_point(h), cabin.frame.rotation * Vec3::Y)));
            (4, eye, Some(plan))
        }
        (_, Swim::Yes { .. }) => {
            let ahead = Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z;
            let speed = motion.vel.length();
            let flat = lies_flat(speed, motion.vel.dot(ahead + Vec3::Y * pitch.sin()));
            own.along += (flat - own.along) * (1.0 - (-2.5 * dt).exp());
            own.stroke += dt * (0.42 + 0.17 * speed);
            (5, eye, Some(postures::swims(intent.yaw, pitch.clamp(-1.2, 0.9), own.along, own.stroke, eye, &|at| sea.surface(at))))
        }
        (_, Swim::Climbing { to, done, .. }) => {
            let ahead = Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z;
            let edge = (*to - ahead * 0.28).with_y(to.y - HALF_HEIGHT);
            (6, eye, Some(postures::pulls_out(intent.yaw, edge, eye, *done)))
        }
        _ => (0, eye, None),
    };
    let pose = if let Some(mut plan) = plan {
        own.gait = Gait::default();
        // What one holds one goes on holding.
        for (hand, holds) in plan.hands.iter_mut().zip(wrists.0) {
            *hand = holds.or(*hand);
        }
        for (handle, holds) in plan.handles.iter_mut().zip(wrists.0) {
            *handle = handle.filter(|_| holds.is_none());
        }
        postures::lay(&plan, eye, look, rest, eyes)
    } else {
        let moment = Moment { eye, feet, yaw: intent.yaw, pitch, holds: wrists.0, vel: motion.vel, ground: motion.ground.is_some(), low: motion.low, sliding: moves.sliding(), dt: time.delta_secs() };
        own.gait.step(&moment, rest, eyes, &|at| ground(&space, &not, feet.y, at))
    };
    let pose = own.blend.step(manner, pose, eye, dt);
    for (bone, mut at, old) in &mut bones {
        // Arms were made hanging: along them is up and down.
        let mut scale = Vec3::new(1.0, pose.long[bone.0], 1.0);
        // A glove that holds something is the hand then.
        if HANDS.iter().zip(wrists.0).any(|(hand, holds)| *hand == bone.0 && holds.is_some()) {
            scale = Vec3::splat(0.001);
        }
        *at = Transform { translation: pose.at[bone.0] - if shown.whole || old { Vec3::ZERO } else { Vec3::Y * AWAY }, rotation: pose.turn[bone.0], scale };
    }
}

#[cfg(feature = "autotest")]
mod tests {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};

    use super::*;

    /// `MINDTIDE_REDRESS=3`: every so many seconds one is given a body anew, as after "Done" on the character page. Says
    /// how many pictures had none.
    pub fn redress(time: Res<Time>, mut figure: ResMut<Figure>, shown: Res<Shown>, old: Query<(), With<Old>>, mut every: Local<Option<f32>>, mut run: Local<(f32, u32, u32)>) {
        let every = *every.get_or_insert_with(|| std::env::var("MINDTIDE_REDRESS").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0));
        if every == 0.0 {
            return;
        }
        run.0 += time.delta_secs();
        if shown.whole {
            run.2 = run.2.max(1);
        }
        if run.2 > 0 && !shown.whole && old.is_empty() {
            run.1 += 1;
        }
        if run.0 > every && shown.whole {
            println!("      redressed {} times, {} pictures without a body", run.2, run.1);
            (run.0, run.2) = (0.0, run.2 + 1);
            figure.set_changed();
        }
    }

    /// `MINDTIDE_OUTSIDE=2.6,40,-5,0.1`: the view stands so many metres off, so many degrees round to the right of straight
    /// ahead and so many up, and looks at the body; with 0 metres it stays in the eye and looks so many degrees up instead.
    /// Every so many seconds a picture goes to `MINDTIDE_SHOTS`. For pictures only; walks go as ever.
    #[allow(clippy::type_complexity)]
    pub fn from_outside(
        mut commands: Commands,
        time: Res<Time>,
        picture: Option<Res<crate::world::offscreen::Picture>>,
        mut taken: Local<(u32, f32)>,
        intent: Res<PlayerIntent>,
        mut camera: Single<&mut Transform, With<PlayerCamera>>,
    ) {
        let Some([far, round, up, every]) = asked() else { return };
        let turn = Quat::from_rotation_y(intent.yaw - round.to_radians()) * Quat::from_rotation_x(up.to_radians());
        if far > 0.0 {
            let middle = camera.translation - Vec3::Y * 0.75;
            **camera = Transform::from_translation(middle + turn * Vec3::NEG_Z * far).looking_at(middle, Vec3::Y);
        } else {
            camera.rotation = turn;
        }
        taken.1 += time.delta_secs();
        if taken.1 > every && taken.0 < 400 && let Ok(dir) = std::env::var("MINDTIDE_SHOTS") {
            let shot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
            commands.spawn(shot).observe(save_to_disk(format!("{dir}/film-{:03}.png", taken.0)));
            *taken = (taken.0 + 1, 0.0);
        }
    }
}
