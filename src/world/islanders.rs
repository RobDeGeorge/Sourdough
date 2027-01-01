//! Mara, the sailor and the fisherman on the new bones (`new_bones`), where `people.rs` and `fisherman.rs` have today's stiff
//! figures: they stand, hold and sit by the same arithmetic as one's own body, their eyes go first and the head comes after,
//! they blink, and now and then somebody who is looked at smiles. Whoever is to be one gets an [`Islander`]; until everything of
//! theirs is there, and without the switch, the old figure stays.

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;

use super::body::{Figure, OPEN};
use super::bones::{Bare, Hold, WHOSE, Widths, drawn};
use super::faces::{FEELINGS, Face, Shapes, babble};
use super::bearing::Bearing;
use super::gait::{Gait, LEGS, Manner, Moment, NECK, TILTS, smooth};
use super::lights::{FIRELIT, SHADOW_ONLY};
use super::moods::{Mood, STARTS, feeling, start, swoop};
use super::painted::{Painted, dressed, made_of};
use super::ship::Ship;
use super::{Blow, By, postures, pseudo_rand};
use crate::area::CurrentArea;
use crate::messages::ToGame;
use crate::player::PlayerCamera;

/// Notices company this near, and has lost interest this far away.
const NOTICE: f32 = 6.5;
const FORGET: f32 = 8.5;
/// So near one has to be for the console's `face`.
const HEARS: f32 = 9.0;
/// Nobody sees from here on whether they breathe.
const STILL: f32 = 45.0;
/// From here on nobody is drawn.
const GONE: f32 = 260.0;
/// So far the head goes for somebody who keeps their hands on their work, less than what turns the hips too; and up and down.
const TURN: f32 = 0.78;
const UP: f32 = 0.55;
const DOWN: f32 = 0.75;
/// With only a mug in the hands one turns on one's feet, mug and all, but not until the elbows are over the desk.
const TURN_WITH_MUG: f32 = 1.75;
/// So much further round somebody is still noticed: out of the corner of the eye.
const CORNER: f32 = 0.47;
/// Eyes do this much of the way by themselves.
const EYES: f32 = 0.30;

/// What somebody does all day. Wrists left and right, in their own frame: feet at zero, ahead is -z.
#[derive(Clone, Copy, Debug)]
pub enum Does {
    /// Stands about and turns to whoever comes.
    Stands,
    /// Stands and has both hands on something.
    Holds([Vec3; 2]),
    /// Stands with a warm mug between both hands.
    Warms([Vec3; 2]),
    /// Sits so high, bent over what the hands hold.
    Sits(f32, [Vec3; 2]),
}

/// Somebody feels something that can be heard: a voice without words. For the sounds (claude-5).
#[derive(Message, Debug, Clone, Copy)]
pub struct Uttered {
    /// The entity with the [`Mouth`] that is to move with it.
    pub by: Entity,
    /// 0 Mara, 1 the sailor, 2 the old man; and one of `FEELINGS`, how strongly, 0 to 1.
    pub who: usize,
    pub what: &'static str,
    pub much: f32,
    pub seed: u32,
    /// Where the head is.
    pub at: Vec3,
}

/// Open and round, 0 to 1 each, set anew in every picture by whoever makes the sound; `None` when it is over.
#[derive(Component, Default)]
pub struct Mouth(pub Option<Vec2>);

/// Put on an entity that stands where they stand.
#[derive(Component)]
pub struct Islander {
    /// The name of the head on the page: `WHOSE`.
    pub who: &'static str,
    pub does: Does,
    /// The old figure: not seen once the new one is.
    pub instead: Vec<Entity>,
}

/// Those who are to be, as the character page would make them. `ui/desktop/whole.rs` fills in the figures, `bones.rs` the bodies.
#[derive(Resource, Default)]
pub struct Folk {
    pub wanted: [bool; 3],
    pub figures: [Option<Figure>; 3],
    pub bare: [Option<Bare>; 3],
    /// Somebody stands here as the stiff figure of old whose new body is still on the way.
    pub waits: bool,
}

/// So far somebody steps back who is free to, and so far the head goes back and down for a moment.
const BACKS: f32 = 0.24;
const DUCKS: Vec2 = Vec2::new(0.09, 0.035);
/// Seconds until they come back.
const DARES: f32 = 3.5;

/// A start: head and shoulders go back at once and come again, and before something grave one takes a step back as well.
#[derive(Clone, Copy)]
struct Start {
    since: f32,
    much: f32,
    /// Level, in their own frame: away from it.
    away: Vec3,
    steps: bool,
    /// Where the feet are to be: goes there, and back again.
    feet: Vec3,
}

impl Default for Start {
    fn default() -> Self {
        Self { since: 100.0, much: 0.0, away: Vec3::Z, steps: false, feet: Vec3::ZERO }
    }
}

impl Start {
    fn begin(&mut self, from: Vec3, much: f32, steps: bool) {
        (self.since, self.much, self.steps) = (0.0, much, steps);
        self.away = (-from.with_y(0.0)).normalize_or(Vec3::Z);
    }

    fn step(&mut self, dt: f32) {
        self.since += dt;
        let to = if self.steps && self.since < DARES { self.away * BACKS } else { Vec3::ZERO };
        // Back is quicker than home again.
        let fast = if to == Vec3::ZERO { 0.35 } else { 1.1 };
        self.feet += (to - self.feet).clamp_length_max(fast * dt);
    }

    /// How much of the start is still in the body, 0 to 1.
    fn left(&self) -> f32 {
        self.much * smooth(0.0, 0.13, self.since) * (1.0 - smooth(0.3, 1.4, self.since))
    }

    fn head(&self) -> Vec3 {
        (self.away * DUCKS.x + Vec3::NEG_Y * DUCKS.y) * self.left()
    }
}

#[derive(Component)]
struct Alive {
    whose: usize,
    joints: Vec<Entity>,
    mug: Option<Entity>,
    gait: Gait,
    bearing: Bearing,
    face: Face,
    /// Where the head looks: left and up.
    look: Vec2,
    watching: bool,
    mood: Mood,
    /// Something happened there, in the world, and holds their eye for so many seconds.
    minds: (Vec3, f32),
    start: Start,
    /// How long they still speak.
    says: f32,
    clock: f32,
    hidden: Option<Hidden>,
    /// They came up just now: every joint is set, however far off one stands.
    fresh: bool,
    /// Seconds since their pose was last worked out.
    owed: f32,
}

/// So many seconds may lie between two poses of somebody; `None`: they need none. `to`: from the eye to the middle of them.
/// Minds, clocks and where they look go on in every picture and cost next to nothing. So whoever comes into view has the pose of
/// now in that same picture, and nothing jumps. `through`: a portal is open, and may show them from anywhere.
fn pause(to: Vec3, ahead: Vec3, through: bool) -> Option<f32> {
    let far = to.length();
    // 78 degrees to every side, which is more than the widest view has, and all they can reach besides.
    if through || to.dot(ahead) + 1.6 > 0.2 * far {
        // Over 20 m a head goes less than half a dot in that time.
        return Some(if far < 20.0 { 0.0 } else { 0.066 });
    }
    // Their shadow may lie before one's feet, and a looking glass is not far.
    (far < 12.0).then_some(0.125)
}

/// Nobody is seen before the card can draw all of them, or a shaved man would sit there and grow his beard. Until then they are far
/// down, with every one of their shapes, near and far: only what is drawn is made ready to be drawn. The figure of old stays meanwhile.
#[derive(Default)]
struct Hidden {
    /// Pictures in a row in which the card waited for nothing, and how many seconds they took.
    quiet: (u32, f32),
    /// The same since the beginning.
    since: (u32, f32),
}

impl Hidden {
    fn over(&mut self, dt: f32, lacks: bool) -> bool {
        self.quiet = if lacks { (0, 0.0) } else { (self.quiet.0 + 1, self.quiet.1 + dt) };
        self.since = (self.since.0 + 1, self.since.1 + dt);
        // A card needs a few pictures to say what it lacks. Not for ever, for land that comes meanwhile keeps it busy too; but where a
        // picture takes seconds, 30 of them are ten pictures: on 31 December a beard hung in the air alone.
        self.quiet.0 > 4 && self.quiet.1 > 0.2 || self.since.1 > 30.0 && self.since.0 > 1800
    }
}

/// How far down.
const AWAY: Vec3 = Vec3::new(0.0, -60.0, 0.0);

/// From where to where this piece is seen once they are.
#[derive(Component)]
struct Later(VisibilityRange);

/// Seen from everywhere, and by a program of the same kind: one that fades is another than one that does not.
fn everywhere(later: &VisibilityRange) -> VisibilityRange {
    if later.is_abrupt() { VisibilityRange::abrupt(0.0, 1.0e6) } else { VisibilityRange { start_margin: 0.0..0.0, end_margin: 1.0e6..1.1e6, use_aabb: false } }
}

fn waiting(later: VisibilityRange) -> (VisibilityRange, Later, NoFrustumCulling) {
    (everywhere(&later), Later(later), NoFrustumCulling)
}

/// Whether the card still waits for a program: `ui/desktop/whole.rs` says so.
#[derive(Resource, Default)]
pub struct Lacks(pub bool);

pub struct IslandersPlugin;

impl Plugin for IslandersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Folk>().init_resource::<Lacks>().add_message::<Uttered>().add_systems(Update, send_early).add_systems(Update, (come, appear, live).chain().in_set(crate::state::Playing));
    }
}

/// They are read while the world is still being built, not only once it stands.
fn send_early(switches: Res<crate::switches::Switches>, mut folk: ResMut<Folk>) {
    if !folk.wanted[0] && switches.on("new_bones") {
        folk.wanted = [true; 3];
    }
}

fn come(
    mut commands: Commands,
    switches: Res<crate::switches::Switches>,
    mut folk: ResMut<Folk>,
    area: Res<CurrentArea>,
    (who, there): (Query<(Entity, &Islander), Without<Alive>>, Query<&Alive>),
    (mut meshes, mut painted, mut binds): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>, ResMut<Assets<SkinnedMeshInverseBindposes>>),
) {
    let waits = (!who.is_empty() || there.iter().any(|one| one.hidden.is_some())) && switches.on("new_bones");
    if folk.waits != waits {
        folk.waits = waits;
    }
    if !waits {
        return;
    }
    for (one, islander) in &who {
        let Some(whose) = WHOSE.iter().position(|w| w.0 == islander.who) else { continue };
        let (Some(figure), Some(bare)) = (&folk.figures[whose], &folk.bare[whose]) else { continue };
        let joints: Vec<Entity> = bare.frame.names.iter().map(|name| commands.spawn((Name::new(format!("{}_{name}", islander.who)), Transform::default(), ChildOf(one))).id()).collect();
        let bind = binds.add(bare.frame.binds());
        let begins: Vec<f32> = std::iter::once(0.0).chain(bare.far.iter().map(|f| f.0)).collect();
        for far in 0..begins.len() {
            let mut seen = drawn(&begins, far);
            if far + 1 == begins.len() {
                seen.end_margin = GONE..GONE + 10.0;
            }
            for piece in bare.worn(figure, far).into_iter().filter(|p| p.hand.is_none_or(|h| h.1 & OPEN != 0)) {
                let mesh = meshes.add(piece.mesh.clone());
                let widths = Widths::of(&piece.mesh, &mesh, &mut meshes);
                let paint = painted.add(dressed(made_of(piece.skin, &piece.paint), piece.paint.clone(), &area));
                let body = |seen: VisibilityRange| {
                    let skin = SkinnedMesh { inverse_bindposes: bind.clone(), joints: joints.clone() };
                    (Name::new("Islander_Piece"), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), skin, Transform::from_xyz(0.0, 0.9, 0.0), NoAutoAabb, room(), waiting(seen), ChildOf(one))
                };
                if far == 0 || !piece.only_shade() {
                    let mut piece = commands.spawn((body(seen.clone()), FIRELIT.with(0), NotShadowCaster));
                    if let Some(widths) = widths {
                        piece.insert(widths);
                    }
                }
                // The first of the lighter shapes throws the shadow for all of them.
                if !piece.fine && (far == 1 || begins.len() == 1) {
                    commands.spawn((body(VisibilityRange::abrupt(0.0, GONE)), SHADOW_ONLY));
                }
            }
        }
        if let Does::Sits(high, _) = islander.does {
            let paint = painted.add(dressed("PaintCloth", StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.25, ..default() }, &area));
            commands.spawn((Name::new("Islander_Box"), Mesh3d(meshes.add(crate_of(high))), MeshMaterial3d(paint), Transform::from_translation(AWAY), FIRELIT.with(0), waiting(VisibilityRange::abrupt(0.0, GONE)), ChildOf(one)));
        }
        let mug = matches!(islander.does, Does::Warms(_)).then(|| {
            let paint = painted.add(dressed("PaintWet", StandardMaterial { perceptual_roughness: 0.30, reflectance: 0.45, ..default() }, &area));
            commands.spawn((Name::new("Islander_Mug"), Mesh3d(meshes.add(mug())), MeshMaterial3d(paint), Transform::from_translation(MUG + AWAY), FIRELIT.with(0), waiting(VisibilityRange::abrupt(0.0, 40.0)), ChildOf(one))).id()
        });
        let mut face = Face::new(11 + 40 * whose as u32);
        face.whose = whose;
        commands.entity(one).insert((Mouth::default(), Alive { whose, joints, mug, gait: Gait::of(if islander.who == "fisher" { Manner::OLD } else { Manner::USUAL }), bearing: Bearing::of(whose, islander.who == "fisher"), face, look: Vec2::ZERO, watching: false, mood: Mood::default(), minds: (Vec3::ZERO, 0.0), start: Start::default(), says: 0.0, clock: 13.0 * whose as f32, hidden: Some(Hidden::default()), fresh: true, owed: 0.0 }));
    }
}

/// All of somebody can be drawn: up with them, and off with the figure of old, in the same picture.
fn appear(
    mut commands: Commands,
    time: Res<Time<Real>>,
    lacks: Res<Lacks>,
    mut people: Query<(Entity, &Islander, &mut Alive)>,
    children: Query<&Children>,
    mut pieces: Query<(Entity, &Later, &ChildOf, &mut Transform)>,
) {
    for (entity, islander, mut one) in &mut people {
        if !one.hidden.as_mut().is_some_and(|hidden| hidden.over(time.delta_secs(), lacks.0)) {
            continue;
        }
        (one.hidden, one.fresh) = (None, true);
        for (piece, later, _, mut at) in pieces.iter_mut().filter(|p| p.2.parent() == entity) {
            commands.entity(piece).insert(later.0.clone()).remove::<(Later, NoFrustumCulling)>();
            // The box goes with nobody's bones; where the cup is, `live` says.
            if at.translation == AWAY {
                at.translation = Vec3::ZERO;
            }
        }
        // The stiff figure has nothing left to show: hidden alone, its lids would still come out to blink. What one bumps into stays.
        for part in islander.instead.iter().flat_map(|old| std::iter::once(*old).chain(children.iter_descendants(*old))) {
            commands.entity(part).try_remove::<Mesh3d>();
        }
        info!("{} is there on the new bones", islander.who);
    }
}

/// How much more than others each of them smiles: under a beard as thick as the old man's nobody saw it.
const SMILES: [f32; 3] = [1.0, 1.0, 1.64];
/// Where the mug's foot is, and where the wrists are for it.
const MUG: Vec3 = Vec3::new(0.0, 1.13, -0.27);
/// Where the fingers of her right hand point.
const FINGERS: Vec3 = Vec3::new(-0.1598, 0.3693, -0.9155);
pub const ROUND_A_MUG: [Vec3; 2] = [Vec3::new(-0.0707, 1.1455, -0.1872), Vec3::new(0.0707, 1.1455, -0.1872)];
/// Palms on the mug, the fingers side by side and their ends round it: found by `the_best_hold_on_a_mug`, as are the three above.
const CUPPED: Hold = Hold { bound: 1.0, grip: 0.02, flat: 0.971, close: 0.807, wrap: 0.516 };

/// Where it is while its holder has turned so far.
fn mug_at(turned: f32) -> Transform {
    let turn = Quat::from_rotation_y(turned);
    Transform { translation: turn * MUG, rotation: turn, ..default() }
}

/// White enamel with a blue rim, something dark in it: the one Mara always had.
fn mug() -> Mesh {
    const ROUND: u32 = 28;
    let (white, blue, tea) = ([0.52, 0.50, 0.45, 1.0], [0.010, 0.026, 0.085, 1.0], [0.070, 0.022, 0.006, 1.0]);
    // Radius, height, which way it faces (out, up), colour. Where the way changes sharply, twice.
    let rings: [(f32, f32, [f32; 2], [f32; 4]); 12] = [
        (0.0, 0.0, [0.0, -1.0], white), (0.040, 0.0, [0.0, -1.0], white), (0.040, 0.0, [1.0, -0.3], white), (0.042, 0.003, [1.0, 0.0], white),
        (0.042, 0.090, [1.0, 0.0], white), (0.042, 0.090, [1.0, 0.0], blue), (0.0425, 0.0945, [1.0, 0.6], blue), (0.0402, 0.096, [0.0, 1.0], blue),
        (0.0380, 0.0935, [-1.0, 0.3], blue), (0.0378, 0.078, [-1.0, 0.0], white), (0.0378, 0.078, [0.0, 1.0], tea), (0.0, 0.078, [0.0, 1.0], tea),
    ];
    let (mut at, mut faces, mut colours, mut uvs, mut corners) = (vec![], vec![], vec![], vec![], vec![]);
    for (i, (wide, high, [out, up], colour)) in rings.into_iter().enumerate() {
        for k in 0..=ROUND {
            let (sin, cos) = (k as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
            at.push([wide * cos, high, wide * sin]);
            faces.push(Vec3::new(out * cos, up, out * sin).normalize().to_array());
            colours.push(colour);
            uvs.push([k as f32 / ROUND as f32, i as f32 / 11.0]);
            if i > 0 && k > 0 {
                let (here, below) = (i as u32 * (ROUND + 1) + k, (i as u32 - 1) * (ROUND + 1) + k);
                corners.extend([below - 1, here - 1, here, below - 1, here, below]);
            }
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, faces)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(bevy::mesh::Indices::U32(corners))
}

/// A fish box turned over, to sit on: four boards on top, two rows round it, and gaps between.
fn crate_of(high: f32) -> Mesh {
    let boards = (0..4)
        .map(|i| (Vec3::new(0.0, high - 0.015, -0.137 + 0.0925 * i as f32), Vec3::new(0.41, 0.016, 0.088)))
        .chain([0.304, 0.186, 0.068].into_iter().flat_map(|y| {
            let y = high - 0.433 + y + 0.0545;
            [(Vec3::new(0.0, y, -0.171), Vec3::new(0.40, 0.109, 0.016)), (Vec3::new(0.0, y, 0.179), Vec3::new(0.40, 0.109, 0.016)), (Vec3::new(-0.190, y, 0.004), Vec3::new(0.018, 0.109, 0.334)), (Vec3::new(0.190, y, 0.004), Vec3::new(0.018, 0.109, 0.334))]
        }));
    let mut all: Option<Mesh> = None;
    for (i, (at, size)) in boards.enumerate() {
        let mut board = Mesh::from(Cuboid::from_size(size)).translated_by(at);
        // Worn by salt and sun, no two alike.
        let tint = 0.72 + 0.40 * pseudo_rand(i as u32 * 7 + 3);
        board.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.28 * tint, 0.172 * tint, 0.098 * tint, 1.0]; board.count_vertices()]);
        match &mut all {
            Some(all) => all.merge(&board).expect("made alike"),
            None => all = Some(board),
        }
    }
    all.expect("a box has boards")
}

/// What somebody can reach from the middle of the body, whatever they do.
fn room() -> Aabb {
    Aabb::from_min_max(Vec3::splat(-1.2), Vec3::splat(1.2))
}

/// How far the head goes to either side, body and all.
fn round(does: Does) -> f32 {
    match does {
        Does::Stands => std::f32::consts::PI,
        Does::Warms(_) => TURN_WITH_MUG,
        Does::Holds(_) | Does::Sits(..) => TURN,
    }
}

/// Where they look when nobody is near. Whoever works looks at their hands, now and then at the sea.
fn idles(does: Does, clock: f32) -> Vec2 {
    let r = |i: u32| pseudo_rand((clock / 4.7) as u32 * 11 + i);
    match does {
        Does::Stands | Does::Warms(_) => Vec2::new((r(1) - 0.5) * 1.1, (r(2) - 0.5) * 0.22),
        _ if r(0) < 0.22 => Vec2::new((r(1) - 0.5) * 1.4, 0.02),
        _ => Vec2::new((r(1) - 0.5) * 0.24, -0.62 - 0.12 * r(2)),
    }
}

/// Left and up to `to`, seen from the eyes at `from`.
fn towards(from: Vec3, to: Vec3) -> Vec2 {
    let to = to - from;
    Vec2::new((-to.x).atan2(-to.z), to.y.atan2(to.xz().length().max(0.2)))
}

/// The bones of somebody who does this and looks there. `eyes`: how high they are when one stands.
#[cfg(test)]
fn posed(bare: &Bare, does: Does, gait: &mut Gait, look: Vec2, dt: f32) -> super::gait::Pose {
    startled(bare, does, gait, look, &Start::default(), dt)
}

/// The same for somebody who may just have had a start.
fn startled(bare: &Bare, does: Does, gait: &mut Gait, look: Vec2, start: &Start, dt: f32) -> super::gait::Pose {
    let (rest, eyes) = (&bare.frame.places, bare.frame.eyes);
    let hands = match does {
        // Nothing holds a mug but the hands: it goes round with whoever turns.
        Does::Warms(at) => at.map(|at| Some(Quat::from_rotation_y(gait.shoulders(look.x)) * at + start.feet + start.head())),
        Does::Holds(at) | Does::Sits(_, at) => at.map(Some),
        Does::Stands => [None; 2],
    };
    if let Does::Sits(seat, _) = does {
        let on = Vec3::new(0.0, seat, 0.0);
        let mut plan = postures::sits(on, Vec3::NEG_Z, 1.0, rest[LEGS[0][4]].y, &|_| Some(0.0));
        (plan.lean, plan.hands) = ([0.02, 0.16, 0.16], hands);
        // The body hangs from the eye: that has to be where the hips come to lie on the seat. Breath lifts it by a hair.
        gait.breath = (gait.breath + dt * 0.25).fract();
        let breath = (gait.breath * std::f32::consts::TAU).sin();
        plan.lean[2] -= gait.air_in.map_or(0.008 * breath, |air| TILTS * (air - 0.4)) + 0.09 * start.left();
        // The weight goes to one half and back: the hips over a little, the back after them and a little ahead; hands and feet stay.
        let over = if gait.air_in.is_some() { gait.sits(dt.min(0.25)) } else { 0.0 };
        plan.turn *= Quat::from_rotation_y(-0.10 * over) * Quat::from_rotation_z(-0.085 * over);
        plan.lean[1] += 0.08 * over.abs();
        let on = on + Vec3::X * 0.035 * over;
        let first = postures::lay(&plan, Vec3::Y, (look.x, look.y), rest, eyes);
        let hips = (first.at[LEGS[0][1]] + first.at[LEGS[1][1]]) * 0.5;
        let eye = Vec3::Y + on + Vec3::Y * 0.085 - hips;
        return super::gait::Pose { air: gait.air_in.unwrap_or(0.0), ..postures::lay(&plan, eye, (look.x, look.y), rest, eyes) };
    }
    // A head turns on its neck: the eyes go round, and the hips stay where they are. Without this the body swings under the eyes.
    let ahead = (eyes - rest[NECK]).with_y(0.0);
    let round = if gait.chest.is_some() { Quat::from_rotation_y(look.x) * ahead - ahead } else { Vec3::ZERO };
    let moment = Moment { eye: Vec3::Y * eyes.y + round + start.feet + start.head(), feet: start.feet, yaw: look.x, pitch: look.y, holds: hands, vel: Vec3::ZERO, ground: true, low: false, sliding: false, dt };
    let mut pose = gait.step(&moment, rest, eyes, &|_| (0.0, Vec3::Y));
    if let Does::Warms(_) = does {
        let turn = Quat::from_rotation_y(gait.shoulders(look.x));
        cup(bare, &mut pose, turn, FINGERS);
    }
    pose
}

/// Both palms to the mug and the thumbs up. `fingers`: where those of the right hand point.
fn cup(bare: &Bare, pose: &mut super::gait::Pose, turn: Quat, fingers: Vec3) {
    for (side, hand) in super::gait::HANDS.into_iter().enumerate() {
        let to = if side == 0 { fingers * Vec3::new(-1.0, 1.0, 1.0) } else { fingers };
        pose.turn[hand] = turn * bare.frame.hand_to(side, to, Vec3::Y);
    }
}

fn live(
    time: Res<Time>,
    (folk, shapes, switches): (Res<Folk>, Option<Res<Shapes>>, Res<crate::switches::Switches>),
    eye: Single<&GlobalTransform, With<PlayerCamera>>,
    mut people: Query<(Entity, &Islander, &mut Alive, &GlobalTransform, &Mouth)>,
    mut uttered: MessageWriter<Uttered>,
    mut asked: MessageReader<ToGame>,
    (mut blows, ships): (MessageReader<Blow>, Query<&Ship>),
    (mut joints, open): (Query<&mut Transform>, Res<super::see_through::Portals>),
    mut waits: Local<Option<(String, f32, f32)>>,
) {
    let dt = time.delta_secs().min(0.05);
    let lively = switches.on("lively_eyes");
    let bears = switches.on("bearing");
    let dealt: Vec<Blow> = blows.read().copied().collect();
    // A film asks before whoever is meant has all of a body: there it holds until somebody can do it, 20 seconds at most.
    *waits = waits.take().map(|(shows, much, left)| (shows, much, left - dt)).filter(|w| w.2 > 0.0);
    if let Some((shows, much)) = asked.read().filter_map(|ask| if let ToGame::Face { shows, much } = ask { Some((shows.clone(), *much)) } else { None }).last() {
        *waits = Some((shows, much, if super::rounds::asked() { 20.0 } else { 0.0 }));
    }
    let told = waits.as_ref().map(|(shows, much, _)| (shows.clone(), *much));
    // Whoever one looks at, of those near enough to see it.
    let spoken_to = told.as_ref().and_then(|_| {
        let ahead = |at: &GlobalTransform| (at.translation() + Vec3::Y * 1.4 - eye.translation()).normalize_or_zero().dot(*eye.forward());
        let near = people.iter().filter(|(_, _, _, at, _)| at.translation().distance(eye.translation()) < HEARS && ahead(at) > 0.6);
        near.max_by(|a, b| ahead(a.3).total_cmp(&ahead(b.3))).map(|(entity, ..)| entity)
    });
    for (entity, islander, mut one, at, mouth) in &mut people {
        let one = &mut *one;
        let Some(bare) = &folk.bare[one.whose] else { continue };
        let there = at.affine().inverse().transform_point3(eye.translation());
        // The first picture counts from wherever one looks: before it they stand as they were made.
        if there.length() > STILL && one.clock > 0.0 && one.gait.breath > 0.0 && !one.fresh {
            continue;
        }
        one.clock += dt;
        one.owed += dt;
        let down = if one.hidden.is_some() { AWAY } else { Vec3::ZERO };
        let high = match islander.does {
            Does::Sits(seat, _) => seat + 0.75,
            _ => bare.frame.eyes.y,
        };
        let far = there.with_y(0.0).length();
        let seen = towards(Vec3::Y * high, there);
        let head = at.transform_point(Vec3::Y * high);
        one.minds.1 -= dt;
        // The worst of what happens now: where, how much, and whether one fears for oneself.
        let hers = ships.iter().map(|s| (s.craft.pos, swoop(s.craft.pos - head, s.craft.vel))).map(|(place, much)| (place, much, much >= STARTS));
        let worst = dealt.iter().map(|b| (b.at, start(b, head), matches!(b.by, By::Blast | By::Ship))).chain(hers).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((place, much, grave)) = worst.filter(|w| w.1 > 0.0) {
            // A little sound does not take the eye off what matters.
            if much >= STARTS || one.minds.1 < 0.5 {
                one.minds = (place, 0.5 + 2.0 * much);
            }
            if one.mood.jolt(much, grave) {
                one.face.flinch();
                // Whoever has their hands full stays where they are. Mara has the desk of the visitors' book right behind her: 24 cm.
                let free = matches!(islander.does, Does::Stands);
                one.start.begin(at.affine().inverse().transform_point3(place), much, grave && free);
            }
        }
        one.start.step(dt);
        let round = round(islander.does);
        let was = one.watching;
        // Whoever has their hands full does not look over their shoulder.
        one.watching = far < if was { FORGET } else { NOTICE } && seen.x.abs() <= round + CORNER;
        let minds = one.minds.1 > 0.0;
        let want = if minds {
            towards(Vec3::Y * high, at.affine().inverse().transform_point3(one.minds.0))
        } else if one.watching && !one.mood.averts() { seen } else { idles(islander.does, one.clock) };
        let held = Vec2::new(want.x.clamp(-round, round), want.y.clamp(-DOWN, UP));
        // Turning round goes the short way, but never through what is behind somebody who cannot turn all the way.
        let mut way = held - one.look;
        if matches!(islander.does, Does::Stands) {
            way.x = (way.x + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        }
        let quick = if minds { 7.0 } else if one.watching { 3.4 } else { 1.8 };
        if bears {
            // Such a spring gets as far in the same time when it is about twice as quick.
            one.bearing.looks(&mut one.look, way, quick * 1.9, dt);
        } else {
            one.look += way * (1.0 - (-quick * dt).exp());
        }
        let (chest, air) = (one.bearing.chest(one.look.x, dt), one.bearing.breathes(dt));
        (one.gait.chest, one.gait.air_in) = if bears { (Some(chest), Some(air)) } else { (None, None) };
        // Eyes are there at once, and give back what the head makes good.
        let left = Vec2::new((want.x - one.look.x + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI, want.y - one.look.y);
        one.face.look = left.clamp(Vec2::splat(-EYES * 1.6), Vec2::splat(EYES * 1.6));
        // By the whole time gone: after one slow picture somebody walking seemed to come running.
        let mut felt = one.mood.step(there.distance(Vec3::Y * high), one.watching, one.watching && !was, time.delta_secs());
        if let Some(Some((what, much))) = &mut felt
            && Some(*what) == feeling("smile")
        {
            *much = (*much * SMILES[one.whose]).min(1.0);
        }
        if let Some((shows, much)) = told.as_ref().filter(|_| spoken_to == Some(entity)) {
            *waits = None;
            one.says = if shows == "say" { 6.0 } else { 0.0 };
            one.face.held = (shows == "shut").then_some(*much);
            if shows != "say" {
                felt = Some(one.mood.told(feeling(shows), *much));
            }
        }
        if let Some(Some((what, much))) = felt
            && one.mood.heard
        {
            let seed = (one.clock * 997.0) as u32 ^ (one.whose as u32) << 24;
            uttered.write(Uttered { by: entity, who: one.whose, what: FEELINGS[what], much, seed, at: head });
        }
        if let Some(felt) = felt {
            one.face.feel(felt.map(|f| f.0), felt.map_or(0.0, |f| f.1));
        }
        one.says = (one.says - dt).max(0.0);
        one.face.voice = if one.says > 0.0 { babble(one.says) } else { Vec2::ZERO };
        one.face.mouths = mouth.0;
        one.face.lively = lively;
        one.face.step(dt);
        // Far down, waiting to be drawn, one pose will do.
        let pause = if one.hidden.is_some() { None } else { pause(at.transform_point(Vec3::Y) - eye.translation(), *eye.forward(), open.0.iter().any(|p| p.is_some())) };
        if !one.fresh && pause.is_none_or(|pause| one.owed < pause) {
            continue;
        }
        let owed = std::mem::take(&mut one.owed).min(0.25);
        one.fresh = false;
        if let Some(mut mug) = one.mug.and_then(|mug| joints.get_mut(mug).ok()) {
            *mug = mug_at(one.gait.shoulders(one.look.x));
            mug.translation += one.start.feet + one.start.head() + down;
        }
        let pose = startled(bare, islander.does, &mut one.gait, one.look, &one.start, owed);
        let hand = match islander.does {
            Does::Stands => Hold::default(),
            Does::Warms(_) => CUPPED,
            _ => Hold { bound: 1.0, grip: 0.55, ..default() },
        };
        let face = bare.frame.skull().zip(shapes.as_deref()).map(|(skull, shapes)| one.face.bones(shapes, skull));
        for (joint, now) in one.joints.iter().zip(bare.frame.carry(&pose, [hand; 2], face.as_ref())) {
            if let Ok(mut at) = joints.get_mut(*joint) {
                *at = now;
                at.translation += down;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::bones::Frame;
    use crate::world::gait::{ARMS, HEAD, Places};

    #[test]
    fn nobody_is_seen_before_all_of_them_can_be_drawn() {
        let mut hidden = Hidden::default();
        assert!((0..300).all(|_| !hidden.over(0.016, true)), "seen while a program is missing");
        assert!((0..12).all(|_| !hidden.over(0.016, false)), "the card had no time to ask");
        assert!(hidden.over(0.016, false));
        // Without a card a picture takes three seconds: a few that lack nothing will do, and time alone brings nobody up.
        let mut slow = Hidden::default();
        assert!((0..200).all(|_| !slow.over(3.0, true)), "in parts, because the picture was slow");
        assert!((0..4).all(|_| !slow.over(3.0, false)) && slow.over(3.0, false));
        assert!(Hidden { since: (1800, 29.99), ..default() }.over(0.016, true), "gone for ever");
        // Waiting, a piece is drawn from anywhere, by the kind of program it needs later.
        for later in [VisibilityRange::abrupt(0.0, 40.0), drawn(&[0.0, 3.0, 9.0], 0), drawn(&[0.0, 3.0, 9.0], 1)] {
            let now = everywhere(&later);
            assert!(now.is_abrupt() == later.is_abrupt() && now.is_visible_at_all(0.5) && now.is_visible_at_all(900.0));
        }
    }

    #[test]
    fn whoever_is_out_of_sight_rests_and_wakes_at_once() {
        let ahead = Vec3::NEG_Z;
        let at = |far: f32, off: f32| Quat::from_rotation_y(off.to_radians()) * ahead * far;
        // In sight every picture, to the edge of the widest view and beyond it: 95 degrees high on a screen of 16 to 9 is 63 to a side.
        for far in [0.3, 1.0, 3.0, 12.0, 19.0] {
            assert!((0..=70).all(|off| pause(at(far, off as f32), ahead, false) == Some(0.0) && pause(at(far, -off as f32), ahead, false) == Some(0.0)), "{far} m");
        }
        assert!(pause(at(30.0, 60.0), ahead, false).is_some_and(|p| p > 0.0 && p < 0.1));
        // Behind one's back: now and then near by, for the shadow, else never. A portal may show them.
        assert!(pause(at(5.0, 180.0), ahead, false) == Some(0.125) && pause(at(15.0, 180.0), ahead, false).is_none());
        assert!(pause(at(15.0, 180.0), ahead, true) == Some(0.0));
        // One turns round: the next pose is due in that picture, whatever was owed.
        assert!(pause(at(15.0, 180.0), at(1.0, 180.0), false) == Some(0.0));
    }

    /// Somebody who bears themselves as `bearing.rs` says, for `seconds`, looking now here, now there: each picture's bones.
    fn borne(whose: usize, does: Does, seconds: f32, mut each: impl FnMut(&Bare, &crate::world::gait::Pose, &[Transform], f32)) {
        let like: Places = crate::world::bones::tests::like();
        let bare = Bare::bones_only(whose, Frame::new(WHOSE[whose].2, &like).unwrap());
        let (mut gait, mut bearing, mut look, dt) = (Gait::of(if whose == 2 { Manner::OLD } else { Manner::USUAL }), Bearing::of(whose, whose == 2), Vec2::ZERO, 1.0 / 60.0);
        for i in 0..(seconds / dt) as usize {
            let clock = i as f32 * dt;
            let want = idles(does, clock);
            let rest = want - look;
            bearing.looks(&mut look, rest, 3.4, dt);
            (gait.chest, gait.air_in) = (Some(bearing.chest(look.x, dt)), Some(bearing.breathes(dt)));
            let pose = posed(&bare, does, &mut gait, look, dt);
            let hold = if let Does::Warms(_) = does { CUPPED } else { Hold { bound: 1.0, grip: 0.55, ..default() } };
            let now = bare.frame.carry(&pose, [hold; 2], None);
            // Whoever has just come takes a moment to have their hands at what they hold.
            if clock > 2.0 {
                each(&bare, &pose, &now, gait.shoulders(look.x));
            }
        }
    }

    const ALL: [(usize, Does); 3] = [(0, Does::Warms(ROUND_A_MUG)), (1, Does::Holds([Vec3::new(-0.125, 1.010, -0.165), Vec3::new(0.115, 1.130, -0.165)])), (2, Does::Sits(0.44, [Vec3::new(-0.110, 0.625, -0.235), Vec3::new(0.135, 0.675, -0.215)]))];

    /// Two minutes of bearing: no joint jerks, feet and hands stay where they belong, and one sees that they breathe and shift.
    #[test]
    fn they_bear_themselves_without_a_jerk() {
        for (whose, does) in ALL {
            let (mut was, mut fastest, mut low, mut high): (Vec<Transform>, _, _, _) = (vec![], (0.0f32, String::new(), 0), Vec3::INFINITY, Vec3::NEG_INFINITY);
            let mut picture = 0;
            borne(whose, does, 120.0, |bare, pose, now, _| {
                picture += 1;
                for ((a, b), name) in was.iter().zip(now).zip(&bare.frame.names) {
                    let far = a.translation.distance(b.translation);
                    if far > fastest.0 {
                        fastest = (far, name.to_string(), picture);
                    }
                }
                was = now.to_vec();
                (low, high) = (low.min(pose.at[LEGS[0][1]]), high.max(pose.at[LEGS[0][1]]));
                let ankle = bare.frame.places[LEGS[0][4]].y;
                for leg in LEGS {
                    // Lifted a little only by somebody who sets a foot anew.
                    assert!((-0.012..0.09).contains(&(pose.at[leg[4]].y - ankle)), "{whose}: ankle at {}", pose.at[leg[4]].y - ankle);
                }
                if let Does::Holds(at) | Does::Sits(_, at) = does {
                    for arm in 0..2 {
                        assert!(now[bare.frame.hand(arm)].translation.distance(at[arm]) < 0.02, "{whose}: hand {arm} at {}, not {}", now[bare.frame.hand(arm)].translation, at[arm]);
                    }
                }
                if let Does::Sits(seat, _) = does {
                    let hips = (pose.at[LEGS[0][1]] + pose.at[LEGS[1][1]]) * 0.5;
                    assert!((hips.y - seat - 0.085).abs() < 0.03, "hips at {hips}");
                }
            });
            println!("{whose}: fastest {fastest:?}, hips go {:.1} mm", (high - low) * 1000.0);
            // Measured on people who wait, hips go 9 to 10 cm to either side: docs/people-facts.md 6.
            assert!(fastest.0 < 0.05 && (0.02..0.20).contains(&(high - low).x), "{whose}: {fastest:?}, hips {}", high - low);
        }
    }

    /// The mug stays in the hands of somebody who breathes and turns.
    #[test]
    fn whoever_breathes_does_not_let_go_of_the_mug() {
        borne(0, Does::Warms(ROUND_A_MUG), 40.0, |bare, _, now, turned| {
            for arm in 0..2 {
                let gaps = gaps(bare, now, arm, mug_at(turned).translation);
                assert!(gaps[gaps.len() - 1].abs() < 0.015 && gaps.iter().copied().fold(1.0, f32::min) > -0.008, "hand {arm}: {gaps:?}");
            }
        });
    }

    /// They rested while one looked away, and looked elsewhere meanwhile: the first pose in sight and the next lie close together.
    #[test]
    fn nobody_jumps_who_wakes() {
        let like: Places = crate::world::bones::tests::like();
        for (whose, does) in [(0, Does::Warms(ROUND_A_MUG)), (1, Does::Stands), (2, Does::Sits(0.44, [Vec3::new(-0.110, 0.625, -0.235), Vec3::new(0.135, 0.675, -0.215)]))] {
            let bare = Bare::bones_only(whose, Frame::new(WHOSE[whose].2, &like).unwrap());
            let mut gait = Gait::real();
            let mut now = |look: Vec2, dt: f32| bare.frame.carry(&posed(&bare, does, &mut gait, look, dt), [Hold::default(); 2], None);
            (0..120).for_each(|_| _ = now(Vec2::ZERO, 1.0 / 60.0));
            let mut was = now(Vec2::new(0.6, -0.2), 0.25);
            for picture in 0..60 {
                let next = now(Vec2::new(0.6, -0.2), 1.0 / 60.0);
                let far = was.iter().zip(&next).map(|(a, b)| a.translation.distance(b.translation)).fold(0.0, f32::max);
                // 3 m a second: a foot that is set over.
                assert!(far < 0.05, "{whose}, picture {picture}: {far} m");
                was = next;
            }
        }
    }

    /// What a person costs, by parts. By hand: `cargo test --release what_a_person_costs -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn what_a_person_costs() {
        let like: Places = crate::world::bones::tests::like();
        let shapes = Shapes::read().unwrap();
        let many = 20000;
        let clock = |what: &str, mut work: Box<dyn FnMut() + '_>| {
            let since = std::time::Instant::now();
            (0..many).for_each(|_| work());
            println!("{what}: {:.3} thousandths of a millisecond", since.elapsed().as_secs_f64() * 1.0e9 / many as f64 / 1000.0);
        };
        for (whose, does) in [(0, Does::Warms(ROUND_A_MUG)), (1, Does::Stands), (2, Does::Sits(0.44, [Vec3::new(-0.110, 0.625, -0.235), Vec3::new(0.135, 0.675, -0.215)]))] {
            for (head, file) in [("old", WHOSE[whose].2.to_string()), ("new", crate::world::bones::tests::anew(whose))] {
                let bare = Bare::bones_only(whose, Frame::new(&file, &like).unwrap());
                println!("{whose}, the {head} head");
                for lively in [false, true] {
                    let mut face = Face::new(3);
                    face.lively = lively;
                    clock(&format!("{whose} minds of the face, lively {lively}"), Box::new(move || face.step(std::hint::black_box(1.0 / 60.0))));
                }
                let face = Face::new(3);
                if let Some(skull) = bare.frame.skull() {
                    clock(&format!("{whose} shapes of the face"), Box::new(|| _ = std::hint::black_box(face.bones(&shapes, skull))));
                }
                let mut gait = Gait::real();
                clock(&format!("{whose} pose"), Box::new(|| _ = std::hint::black_box(posed(&bare, does, &mut gait, Vec2::ZERO, 1.0 / 60.0))));
                let (mut gait, mut bearing, mut look) = (Gait::real(), Bearing::of(whose, whose == 2), Vec2::ZERO);
                clock(&format!("{whose} pose, bearing themselves"), Box::new(|| {
                    let way = std::hint::black_box(Vec2::new(0.4, 0.1)) - look;
                    bearing.looks(&mut look, way, 3.4, 1.0 / 60.0);
                    (gait.chest, gait.air_in) = (Some(bearing.chest(look.x, 1.0 / 60.0)), Some(bearing.breathes(1.0 / 60.0)));
                    std::hint::black_box(posed(&bare, does, &mut gait, look, 1.0 / 60.0));
                }));
                let pose = posed(&bare, does, &mut Gait::real(), Vec2::ZERO, 1.0 / 60.0);
                clock(&format!("{whose} all bones, {}", bare.frame.names.len()), Box::new(|| _ = std::hint::black_box(bare.frame.carry(&pose, [Hold::default(); 2], None))));
            }
        }
    }

    /// Every side of the mug faces the way its corners say.
    #[test]
    fn the_mug_is_not_inside_out() {
        let mug = mug();
        let read = |id: bevy::mesh::MeshVertexAttribute| mug.attribute(id).and_then(|a| a.as_float3()).unwrap().iter().map(|v| Vec3::from(*v)).collect::<Vec<_>>();
        let (at, faces) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
        let corners: Vec<usize> = mug.indices().unwrap().iter().collect();
        for c in corners.chunks(3) {
            let way = (at[c[1]] - at[c[0]]).cross(at[c[2]] - at[c[0]]);
            assert!(way.length() < 1e-9 || way.normalize().dot(faces[c[0]] + faces[c[1]] + faces[c[2]]) > 0.0, "{c:?}");
        }
    }

    /// How far a finger's skin is from the mug, all along it: joints, halfway between, and tips. Below nothing it is inside.
    fn gaps(bare: &Bare, now: &[Transform], arm: usize, mug: Vec3) -> Vec<f32> {
        let side = if arm == 0 { "l" } else { "r" };
        let find = |finger: usize, k: usize| now[bare.frame.names.iter().position(|n| *n == format!("f{finger}_{k}_{side}")).unwrap()].translation;
        let mut all = vec![];
        for finger in 1..=5 {
            let [a, b, c] = [1, 2, 3].map(|k| find(finger, k));
            let tip = c + (c - b) * 0.85;
            let thick = if finger == 1 { 0.0095 } else { 0.0080 };
            for p in [b, (b + c) * 0.5, c, (c + tip) * 0.5, tip].into_iter().chain((finger > 1).then_some((a + b) * 0.5)) {
                all.push((p - mug).xz().length() - 0.042 - thick + (mug.y + 0.004 - p.y).max(0.0) * 0.5 + (p.y - mug.y - 0.092).max(0.0) * 0.5);
            }
        }
        // And the palm, under the knuckles of the middle and the ring finger.
        let palm = (find(3, 1) + find(4, 1)) * 0.5;
        all.push((palm - mug).xz().length() - 0.042 - 0.013);
        all
    }

    /// Looks for the best hold on the mug: `cargo test the_best_hold -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_best_hold_on_a_mug() {
        let like: Places = crate::world::bones::tests::like();
        let bare = Bare::bones_only(0, Frame::new(WHOSE[0].2, &like).unwrap());
        let mut seed = 1u32;
        let mut dice = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        let mut gait = Gait::real();
        let mut settled = posed(&bare, Does::Warms(ROUND_A_MUG), &mut gait, Vec2::ZERO, 1.0 / 60.0);
        (0..120).for_each(|_| settled = posed(&bare, Does::Warms(ROUND_A_MUG), &mut gait, Vec2::ZERO, 1.0 / 60.0));
        // Wrist right, up from the mug's foot, ahead of the mug's middle; fingers' way: yaw and pitch; grip, flat.
        let judge = |p: &[f32; 9]| {
            let mug = Vec3::new(0.0, 1.13, -0.27);
            let wrist = mug + Vec3::new(p[0], p[1], p[2]);
            let fingers = Vec3::new(-p[3].sin() * p[4].cos(), p[4].sin(), -p[3].cos() * p[4].cos());
            let mut pose = settled.clone();
            (pose.at[super::super::gait::HANDS[0]], pose.at[super::super::gait::HANDS[1]]) = (wrist * Vec3::new(-1.0, 1.0, 1.0), wrist);
            cup(&bare, &mut pose, Quat::IDENTITY, fingers);
            let now = bare.frame.carry(&pose, [Hold { bound: 1.0, grip: p[5], flat: p[6], close: p[7], wrap: p[8] }; 2], None);
            let all = gaps(&bare, &now, 1, mug);
            let low = all.iter().copied().fold(f32::MAX, f32::min);
            // The two hands may not go through each other either: each keeps to its own side.
            let over = (1..=5).flat_map(|f| (1..=3).map(move |k| (f, k))).map(|(f, k)| now[bare.frame.names.iter().position(|n| *n == format!("f{f}_{k}_r")).unwrap()].translation.x).fold(f32::MAX, f32::min);
            let tall = (1..=5).map(|f| now[bare.frame.names.iter().position(|n| *n == format!("f{f}_2_r")).unwrap()].translation.y - mug.y).fold((f32::MAX, f32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
            let mean = all.iter().map(|g| g.abs().min(0.05)).sum::<f32>() / all.len() as f32;
            // The palm counts as much as a whole hand of fingers: that is what a warm mug is held with.
            let mean = mean + all[all.len() - 1].abs().min(0.05) * 0.5;
            // Four fingers on the wall of the mug, its rim to be seen.
            let cost = mean + 8.0 * (-0.001 - low).max(0.0) + 2.0 * (0.008 - over).max(0.0) + (0.012 - tall.0).max(0.0) + (tall.1 - 0.088).max(0.0);
            (cost, low, mean, over, tall)
        };
        let mut best = ([0.0707, 0.0155, 0.0828, 0.1728, 0.3783, 0.02, 0.971, 0.807, 0.516], f32::MAX);
        for round in 0..24 {
            let wide = 0.88f32.powi(round);
            let from = best.0;
            for _ in 0..500 {
                let mut p = from;
                for (x, by) in p.iter_mut().zip([0.03, 0.03, 0.05, 0.6, 0.4, 0.4, 0.5, 0.2, 0.4]) {
                    *x += dice() * by * wide;
                }
                (p[5], p[6], p[7], p[8]) = (p[5].clamp(0.0, 1.0), p[6].clamp(0.0, 1.0), p[7].clamp(0.75, 1.0), p[8].clamp(0.0, 1.0));
                let cost = judge(&p).0;
                if cost < best.1 {
                    best = (p, cost);
                }
            }
        }
        println!("BEST {:?} {:?}", best.0, judge(&best.0));
    }

    /// How the old man's bones lie while he sits, for whatever is laid on him (`blender/people/bones/drape.py`):
    /// `cargo test the_seat_of -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_seat_of_the_old_man() {
        let like: Places = crate::world::bones::tests::like();
        let bare = Bare::bones_only(2, Frame::new(WHOSE[2].2, &like).unwrap());
        let does = crate::world::fisherman::OLD_MAN;
        let mut gait = Gait::of(Manner::OLD);
        let mut pose = posed(&bare, does, &mut gait, Vec2::new(0.0, -0.6), 1.0 / 60.0);
        (0..120).for_each(|_| pose = posed(&bare, does, &mut gait, Vec2::new(0.0, -0.6), 1.0 / 60.0));
        let now = bare.frame.carry(&pose, [Hold { bound: 1.0, grip: 0.55, ..default() }; 2], None);
        for (at, bind) in now.iter().zip(bare.frame.binds()) {
            println!("BONE {:?}", (at.to_matrix() * bind).to_cols_array());
        }
    }

    /// No finger goes into the mug, and none of the two hands is far from it.
    #[test]
    fn the_mug_is_held_and_not_gripped_through() {
        let like: Places = crate::world::bones::tests::like();
        let bare = Bare::bones_only(0, Frame::new(WHOSE[0].2, &like).unwrap());
        let mut gait = Gait::real();
        for _ in 0..120 {
            posed(&bare, Does::Warms(ROUND_A_MUG), &mut gait, Vec2::ZERO, 1.0 / 60.0);
        }
        for look in [0.0, 0.7, -0.7, 1.45, -1.45, TURN_WITH_MUG, -TURN_WITH_MUG] {
            let mut pose = posed(&bare, Does::Warms(ROUND_A_MUG), &mut gait, Vec2::new(look, 0.0), 1.0 / 60.0);
            (0..120).for_each(|_| pose = posed(&bare, Does::Warms(ROUND_A_MUG), &mut gait, Vec2::new(look, 0.0), 1.0 / 60.0));
            let now = bare.frame.carry(&pose, [CUPPED; 2], None);
            for arm in 0..2 {
                let gaps = gaps(&bare, &now, arm, mug_at(gait.shoulders(look)).translation);
                let (deepest, near) = (gaps.iter().copied().fold(1.0, f32::min), gaps.iter().filter(|g| **g < 0.012).count());
                assert!(deepest > -0.005 && near > 8, "looking {look}, hand {arm}: {deepest} deep, {near} near");
                assert!(gaps[gaps.len() - 1].abs() < 0.012, "looking {look}, hand {arm}: the palm is {} m off the mug", gaps[gaps.len() - 1]);
            }
        }
    }

    /// On the porch one comes up beside Mara, 83 degrees round from where she looks: she turns to whoever does.
    #[test]
    fn mara_turns_to_whoever_comes_up_the_porch() {
        let seen = 1.45;
        assert!(seen < round(Does::Warms(ROUND_A_MUG)) && seen > round(Does::Holds(ROUND_A_MUG)) + CORNER * 0.5);
        let like: Places = crate::world::bones::tests::like();
        let bare = Bare::bones_only(0, Frame::new(WHOSE[0].2, &like).unwrap());
        let mut gait = Gait::real();
        let mut pose = posed(&bare, Does::Warms(ROUND_A_MUG), &mut gait, Vec2::ZERO, 1.0 / 60.0);
        (0..240).for_each(|_| pose = posed(&bare, Does::Warms(ROUND_A_MUG), &mut gait, Vec2::new(seen, 0.0), 1.0 / 60.0));
        let faces = pose.turn[HEAD] * Vec3::NEG_Z;
        assert!(faces.with_y(0.0).normalize().dot(Quat::from_rotation_y(seen) * Vec3::NEG_Z) > 0.95, "{faces}");
        for leg in LEGS {
            assert!(pose.at[leg[4]].with_y(0.0).length() < 0.25, "she turns where she stands: {}", pose.at[leg[4]]);
        }
    }

    /// Whoever sits has the hips on the seat and the soles on the deck, and hands are where the work is.
    #[test]
    fn they_sit_and_hold_where_they_should() {
        for (whose, does) in [(0, Does::Warms(ROUND_A_MUG)), (2, Does::Sits(0.44, [Vec3::new(-0.110, 0.625, -0.235), Vec3::new(0.135, 0.675, -0.215)])), (1, Does::Holds([Vec3::new(-0.125, 1.010, -0.165), Vec3::new(0.115, 1.130, -0.165)])), (0, Does::Stands)] {
            let like: Places = crate::world::bones::tests::like();
            let bare = Bare::bones_only(whose, Frame::new(WHOSE[whose].2, &like).unwrap());
            let mut gait = Gait::real();
            for look in [Vec2::ZERO, Vec2::new(0.7, 0.4), Vec2::new(-0.7, -0.7)] {
                let mut pose = posed(&bare, does, &mut gait, look, 1.0 / 60.0);
                (0..120).for_each(|_| pose = posed(&bare, does, &mut gait, look, 1.0 / 60.0));
                let (high, ankle) = (pose.at[HEAD].y, bare.frame.places[LEGS[0][4]].y);
                for leg in LEGS {
                    assert!((pose.at[leg[4]].y - ankle).abs() < 0.03, "{whose} {look}: ankle at {}", pose.at[leg[4]]);
                }
                // A mug goes round with its holder, and has a test of its own.
                if let Does::Holds(at) | Does::Sits(_, at) = does {
                    let now = bare.frame.carry(&pose, [Hold { bound: 1.0, grip: 0.55, ..default() }; 2], None);
                    for arm in 0..2 {
                        let hand = now[bare.frame.hand(arm)].translation;
                        assert!(hand.distance(at[arm]) < 0.02 && pose.at[ARMS[arm][4]].distance(at[arm]) < 0.02, "{whose} {look}: hand at {hand}, not {}", at[arm]);
                    }
                }
                if let Does::Sits(seat, _) = does {
                    assert!((pose.at[LEGS[0][1]].y - seat - 0.085).abs() < 0.02 && (1.0..1.3).contains(&high), "hips at {}, head at {high}", pose.at[LEGS[0][1]]);
                }
            }
        }
    }

    /// Back a step and home again, the mug still between the hands, and no bone goes faster than a body can.
    #[test]
    fn whoever_is_frightened_steps_back_and_comes_again_with_the_mug() {
        let like: Places = crate::world::bones::tests::like();
        let sits = Does::Sits(0.44, [Vec3::new(-0.110, 0.625, -0.235), Vec3::new(0.135, 0.675, -0.215)]);
        for (whose, does, steps) in [(0, Does::Warms(ROUND_A_MUG), true), (2, sits, false)] {
            let bare = Bare::bones_only(whose, Frame::new(WHOSE[whose].2, &like).unwrap());
            let (mut gait, mut start, dt) = (Gait::real(), Start::default(), 1.0 / 60.0);
            let mut pose = posed(&bare, does, &mut gait, Vec2::ZERO, dt);
            (0..120).for_each(|_| pose = posed(&bare, does, &mut gait, Vec2::ZERO, dt));
            let stood = pose.at;
            start.begin(Vec3::NEG_Z * 5.0, 1.0, steps);
            let (mut furthest, mut fastest) = (0f32, 0f32);
            for i in 0..60 * 8 {
                start.step(dt);
                let now = startled(&bare, does, &mut gait, Vec2::ZERO, &start, dt);
                fastest = now.at.iter().zip(&pose.at).map(|(a, b)| a.distance(*b) / dt).fold(fastest, f32::max);
                furthest = furthest.max(now.at[HEAD].z - stood[HEAD].z);
                pose = now;
                if i == 150 && steps {
                    for leg in LEGS {
                        assert!((pose.at[leg[4]].z - stood[leg[4]].z - BACKS).abs() < 0.18, "the feet went too: {}", pose.at[leg[4]]);
                    }
                    let now = bare.frame.carry(&pose, [CUPPED; 2], None);
                    let mug = mug_at(gait.shoulders(0.0)).translation + start.feet + start.head();
                    for arm in 0..2 {
                        let deepest = gaps(&bare, &now, arm, mug).into_iter().fold(1.0, f32::min);
                        assert!(deepest > -0.008 && deepest < 0.02, "hand {arm}: {deepest}");
                    }
                }
            }
            println!("{whose}: head {furthest:.2} m back, fastest bone {fastest:.1} m/s");
            assert!(furthest > if steps { BACKS } else { 0.015 } && furthest < 0.45 && fastest < 4.5, "{whose}: {furthest} {fastest}");
            let off = pose.at.iter().zip(&stood).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(off < 0.19, "{whose} is {off} from where they stood");
        }
    }

    #[test]
    fn the_box_stands_on_the_deck_and_carries_him() {
        let points = crate_of(0.44);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = points.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
        assert!((0.0..0.1).contains(&low) && (high - 0.433).abs() < 0.001, "{low} to {high}");
    }

    #[test]
    fn whoever_works_looks_at_their_hands_most_of_the_time() {
        let down = (0..2000).filter(|i| idles(Does::Sits(0.4, [Vec3::ZERO; 2]), *i as f32 * 4.7).y < -0.5).count();
        assert!((1300..1750).contains(&down), "{down} of 2000");
        assert!(towards(Vec3::Y * 1.6, Vec3::new(-1.0, 1.6, -1.0)).x > 0.7, "left is a positive turn");
    }
}
