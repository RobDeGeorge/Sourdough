//! One's own body: whoever was made on the character page stands in the world as well, from the neck down for one's own eye and
//! with their head in the shadow. Look down, and there are chest, legs and feet.
//!
//! `ui/desktop/whole.rs` says who it is (`Figure`), `gait.rs` how they stand and go; here it is hung on bones, given the
//! light of the world, and told what the ground is like. Nothing here moves the view or the player. Switch `own_body`.

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling, RenderLayers};
use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;

pub use super::gait::{BONES, HEAD, Places};
use super::gait::{ARMS, CHEST, HANDS, HIPS, NECK, wrap};
use super::holds::Trunk;
use super::boat::{Aboard, Boat, Grips};
use super::bones::{Bare, Hold, drawn};
use super::contact::Soles;
use super::clearance::{Bulk, Kept};
use super::faces::{FEELINGS, Face, Shapes, babble};
use super::cave::Hollow;
use super::gait::{Gait, LEGS, Moment, Pose, side};
use super::gloves::{Wears, Wrists};
use super::lights::{OTHERS, OWN_EYE, SHADOW_ONLY};
use super::painted::{Painted, dressed, made_of};
use super::postures::{self, Blend, Palm, Ladder};
use super::seats::Sitting;
use super::takes::Lives;
use super::uses::Uses;
use super::ship::Cabin;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::messages::ToGame;
use crate::player::motion::{HALF_HEIGHT, LOOSE, Motion};
use crate::player::moves::Moves;
use super::water::Sea;
use crate::player::outside::Outside;
use crate::player::swim::Swim;
use crate::player::neck::{Neck, turns};
use crate::player::{CameraSystems, MoveMode, Outlook, Player, Stoop, PlayerCamera, PlayerIntent};
use crate::state::{AppState, Eye};
use crate::switches::Switches;

/// How far whatever is worn stands out before the middle of the thigh, a third of the way from the knee to the hip: there the hand of
/// whoever squats rests. As it was made, standing; the mean of both legs.
pub fn lap(pieces: &[Piece], made: &Places) -> f32 {
    let mut front = [0.0f32; 2];
    for piece in pieces.iter().filter(|p| p.hand.is_none() && !p.head) {
        let Some(points) = piece.mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) else { continue };
        for (leg, front) in front.iter_mut().enumerate() {
            let (hip, knee) = (made[LEGS[leg][1]], made[LEGS[leg][3]]);
            for p in points {
                let up = (p[1] - knee.y) / (hip.y - knee.y);
                let axis = knee.lerp(hip, up);
                if (0.22..0.40).contains(&up) && (p[0] - axis.x).abs() < 0.03 {
                    *front = front.max(axis.z - p[2]);
                }
            }
        }
    }
    let lap = (front[0] + front[1]) * 0.5;
    // Nobody's thigh is thinner or thicker than that: then the mesh is not one.
    if (0.04..0.16).contains(&lap) { lap } else { 0.08 }
}

/// So far up the arm from the wrist a band sits: over the end of a sleeve, or on the bare arm.
pub const BAND: f32 = 0.03;

/// How the left arm turns what is worn on it: its x is towards the body, its z up the arm.
pub fn worn_on(elbow: Vec3, wrist: Vec3, turn: Quat) -> Quat {
    let up = (elbow - wrist).normalize_or(Vec3::Y);
    let inward = (turn * Vec3::X).reject_from_normalized(up).normalize_or(up.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(inward, up.cross(inward), up))
}

/// The points of a piece that hang on one of these bones more than on any other.
fn goes_with(mesh: &Mesh, bones: &[u16]) -> Vec<Vec3> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3());
    let (Some(points), Some(VertexAttributeValues::Uint16x4(on)), Some(VertexAttributeValues::Float32x4(much))) = (points, mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)) else { return vec![] };
    let most = |much: &[f32; 4]| (0..4).max_by(|a, b| much[*a].total_cmp(&much[*b])).unwrap_or(0);
    points.iter().zip(on).zip(much).filter(|((_, on), much)| bones.contains(&on[most(much)])).map(|((p, _), _)| Vec3::from(*p)).collect()
}

/// How thick the left arm is there with all that is worn, as it was made: the middle beside the bones, and half across, in `worn_on`.
fn cuff(points: impl Iterator<Item = Vec3>, elbow: Vec3, wrist: Vec3) -> Option<(Vec2, Vec2)> {
    let back = worn_on(elbow, wrist, Quat::IDENTITY).inverse();
    let there = points.map(|p| back * (p - wrist)).filter(|p| (p.z - BAND).abs() < 0.012 && p.xy().length() < 0.07);
    let (least, most, many) = there.fold((Vec2::MAX, Vec2::MIN, 0), |(least, most, n), p| (least.min(p.xy()), most.max(p.xy()), n + 1));
    let half = (most - least) * 0.5;
    // Nobody's arm is thinner or thicker than that: then it was not one.
    (many > 7 && half.min_element() > 0.018 && half.max_element() < 0.065).then_some(((most + least) * 0.5, half))
}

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
/// Round a ball in its palm.
pub const BALL: u8 = 8;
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

impl Piece {
    /// Of a lighter shape: the closed hair that is there for its shadow only, for strands are drawn in its place.
    pub fn only_shade(&self) -> bool {
        self.head && !self.fine
    }
}

/// Who one is, from head to foot, as they were shaped. Put there by the interface, whenever somebody else is chosen.
#[derive(Resource)]
pub struct Figure {
    /// Whose head it is, by its name on the page.
    pub head: String,
    pub pieces: Vec<Piece>,
    /// Where the bones begin while nothing is bent.
    pub joints: Places,
    /// How thick they are, dressed: the arms keep off that.
    pub bulk: Bulk,
    pub eyes: Vec3,
    /// The skin of a bare hand in this one's tone, and its relief: for the hands of `bones.rs`, whose places it was painted for.
    pub hand: Option<[Handle<Image>; 2]>,
    /// Its own right hand as it is closed round a ball; none in gloves.
    pub palm: Option<Palm>,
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
    /// How thick the thigh is where a hand rests, trousers and all.
    pub lap: f32,
    /// The left arm where a band sits: the middle beside the bones, and half across (`cuff`).
    pub cuff: Option<(Vec2, Vec2)>,
}

/// Until all of it can be drawn it stands so far under the ground: only what is drawn is made ready to be drawn.
const AWAY: f32 = 60.0;

/// Seconds for an empty hand to sink to one's side.
const SINKS: f32 = 0.22;

/// When the body is in its pose.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Stands;

/// The manner, for `Blend`, of who lives by the takes.
const LIVES: u8 = 16;

#[derive(Resource, Default)]
struct Own {
    /// Set up when it is first wanted.
    lives: Option<Lives>,
    coming: Option<std::thread::JoinHandle<Lives>>,
    gait: Gait,
    /// How far the arms are kept off the body.
    kept: Kept,
    /// How far each elbow has gone round for a wall.
    round: [f32; 2],
    blend: Blend,
    /// The water: how far through a stroke, how flat one lies.
    stroke: f32,
    along: f32,
    /// How far through a stride on a wall, and through one on hands and knees.
    wall: f32,
    crawl: f32,
    /// How far one looks aside from a seat, seen from outside too: nobody's head springs round from one shoulder to the other.
    aside: f32,
    /// Seconds since there was last a roof close over somebody who crouches.
    roofed: Option<f32>,
    /// The edge one hangs from, how far along it one has gone to the right, and how fast one goes.
    hangs: Option<(Vec3, f32, f32)>,
    /// How far the arms are out, on something narrow; and which way the legs go in the next vault.
    balance: f32,
    vaults_left: bool,
    /// The edge one goes up over, and which way: kept while the hands have already let go.
    pulls: Option<(Vec3, Vec3)>,
    vaults: Option<(Vec3, Vec3)>,
    /// Not over anything now: the next vault is a new one.
    vaulted: bool,
    /// Which way one slips down, over a while: the rock falls another way at every facet.
    slips: Vec3,
    /// What each hand does: bound to what it holds or lies on, closed, flat.
    held: [Hold; 2],
    /// Where the right wrist was last when it held something, as somebody sees it who looks level, and how far it has sunk since.
    last_hand: Option<(Vec3, f32)>,
    face: Option<Face>,
    /// For so many seconds more the mouth moves as if one spoke: there are no voices yet.
    says: f32,
}

/// The ship's ladder in her own space: `petrel.py`.
const LADDER: Ladder = Ladder { foot: Vec3::new(-1.51, -1.03, -1.45), knee: Vec3::new(-1.21, 0.80, -1.45), top: Vec3::new(-0.70, 1.17, -1.45), rung: 0.262 };
/// Where the ankles are of whoever rows, and of the pilot.
const IN_BOAT: Vec3 = Vec3::new(0.14, 0.24, -0.30);
const IN_SHIP: Vec3 = super::ship::PEDALS;

/// Further behind oneself than this one sees all of oneself: in the ship, with V.
const BEHIND: f32 = 0.6;

/// The last foot that touched the ground as one goes: what is heard and what is pressed into the sand follow it.
#[derive(Resource, Default)]
pub struct Trod {
    /// Whether steps are counted here at all: only as real people go, and only on one's feet. Else by the metre, as ever.
    pub counts: bool,
    pub steps: u32,
    /// Left 0, right 1.
    pub foot: usize,
    pub at: Vec3,
    /// How far through a stroke a swimmer is, in whole ones: the arms pull from a fifth of it to three quarters.
    pub stroke: f32,
}

/// Where the ends of one's own body are, as it is drawn in this picture; nothing while there is none, or only the old one.
#[derive(Resource, Default)]
pub struct Ends(pub Option<End>);

#[derive(Clone, Copy, Debug)]
pub struct End {
    /// Left, right.
    pub soles: [Vec3; 2],
    /// The left elbow and wrist, and how the lower arm is turned; not while a glove stands for that hand.
    pub wrist: Option<(Vec3, Vec3, Quat)>,
}

impl End {
    /// Of the body everybody has. Its bones were made hanging and unturned, feet flat on the ground.
    fn of(pose: &Pose, rest: &Places, bare_hand: bool) -> Self {
        let under = |bone: usize| pose.at[bone] - pose.turn[bone] * Vec3::Y * (rest[bone].y - 0.03);
        let [.., fore, hand] = ARMS[0];
        Self { soles: LEGS.map(|[.., foot, toe]| (under(foot) + under(toe)) * 0.5), wrist: bare_hand.then(|| (pose.at[fore], pose.at[hand], pose.turn[fore])) }
    }
}

/// Heel or toes of one's own foot have come down, in the picture in which they are drawn there. `hearing.rs` may sound it.
#[derive(Message, Clone, Copy, Debug)]
pub struct Touch {
    /// Left 0, right 1.
    pub foot: usize,
    /// Else the heel.
    pub toe: bool,
    /// Under the ankle, on the ground.
    pub at: Vec3,
    /// 0 to 1: by the pace, and out of a leap by how fast one fell.
    pub hard: f32,
    /// It comes out of a leap: both feet at once, or whoever runs on, the first that touches.
    pub landed: bool,
    pub pace: f32,
}

pub struct BodyPlugin;

impl Plugin for BodyPlugin {
    fn build(&self, app: &mut App) {
        if let Some(shapes) = Shapes::read() {
            app.insert_resource(shapes);
        }
        app.add_message::<Touch>().init_resource::<Own>().init_resource::<Shown>().init_resource::<Trod>().init_resource::<Ends>().add_systems(
            Update,
            (hang.run_if(resource_exists_and_changed::<Figure>.or_else(arrived)), shed, stand.in_set(Stands).after(CameraSystems).after(Wears), (eye_sees, is_where_the_hips_are), in_the_dark).chain().run_if(in_state(AppState::Playing).and_then(resource_exists::<Figure>)),
        );
        #[cfg(feature = "autotest")]
        app.add_systems(Update, tests::redress.run_if(resource_exists::<Figure>).after(stand).in_set(crate::state::Playing)).add_systems(
            PostUpdate,
            tests::from_outside.after(crate::player::outside::StepsOut).before(crate::player::outside::EyeStands).in_set(crate::state::Playing),
        );
    }
}

/// In another area what stood in the last one is gone.
fn arrived(bones: Query<(), With<Bone>>) -> bool {
    bones.is_empty()
}

fn hang(
    mut commands: Commands,
    (figure, bare): (Res<Figure>, Option<Res<Bare>>),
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
    *shown = Shown { whole: false, arms: on && shown.arms, lap: shown.lap, cuff: shown.cuff };
    if !on {
        return;
    }
    let names: Vec<&str> = bare.as_ref().map_or_else(|| BONES.to_vec(), |b| b.frame.names.iter().map(String::as_str).collect());
    let joints: Vec<Entity> = names.iter().enumerate().map(|(i, name)| commands.spawn(((InArea, Layer::People), Bone(i), Name::new(format!("Body_{name}")), Transform::default())).id()).collect();
    // Bones are only told how far they turn from how they were made, so all of them rest unturned.
    let bind = binds.add(bare.as_ref().map_or_else(|| figure.joints.iter().map(|at| Mat4::from_translation(-*at)).collect::<Vec<_>>(), |b| b.frame.binds()));
    let neck = bare.as_ref().map_or(figure.joints[NECK], |b| b.frame.neck_made());
    let worn = bare.as_ref().map(|b| b.worn(&figure, 0));
    let made = bare.as_ref().map_or(&figure.joints, |b| &b.frame.places);
    shown.lap = lap(worn.as_ref().unwrap_or(&figure.pieces), made);
    let all = worn.as_ref().unwrap_or(&figure.pieces).iter().filter(|p| !p.head && p.hand.is_none_or(|h| h.0 == 0 && h.1 & OPEN != 0));
    // Only what goes with the arm: beside it hang the hem and the hip.
    let arm = ARMS[0].map(|b| bare.as_ref().map_or(b, |bare| bare.frame.bone(b)) as u16);
    let all = all.flat_map(|p| goes_with(&p.mesh, &arm));
    shown.cuff = cuff(all, made[ARMS[0][3]], made[ARMS[0][4]]);
    debug!("the left sleeve at its end: {:?}", shown.cuff);
    debug!("the thigh with trousers is {:.1} cm thick to the front", shown.lap * 100.0);
    let begins: Vec<f32> = std::iter::once(0.0).chain(bare.iter().flat_map(|b| b.far.iter().map(|f| f.0))).collect();
    for piece in worn.as_ref().unwrap_or(&figure.pieces) {
        let paint = dressed(made_of(piece.skin, &piece.paint), piece.paint.clone(), &area);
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
            let mesh = if own { without_collar(&piece.mesh, neck) } else { piece.mesh.clone() };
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
            } else if begins.len() > 1 {
                // A lighter shape throws the shadow.
                flesh.insert((RenderLayers::layer(OTHERS), NotShadowCaster));
            } else {
                flesh.insert(SHADOW_ONLY.with(OTHERS));
            }
            if !own && bare.is_some() {
                // Out of sight it is not drawn, once it has been made ready. One's own arms are always in sight.
                flesh.insert((NoAutoAabb, room()));
            }
            if !own && begins.len() > 1 {
                flesh.insert(drawn(&begins, 0));
            }
        }
    }
    let Some(bare) = bare else { return };
    for far in 1..begins.len() {
        for piece in bare.worn(&figure, far) {
            let mesh = meshes.add(piece.mesh.clone());
            let paint = painted.add(dressed(made_of(piece.skin, &piece.paint), piece.paint.clone(), &area));
            let body = || (InArea, Flesh, Name::new("Body_Lighter"), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), SkinnedMesh { inverse_bindposes: bind.clone(), joints: joints.clone() }, NoAutoAabb, room(), NoFrustumCulling, Transform::default(), Visibility::Hidden);
            if !piece.only_shade() {
                commands.spawn((body(), RenderLayers::layer(OTHERS), NotShadowCaster, drawn(&begins, far)));
            }
            if far == 1 && !piece.fine {
                commands.spawn((body(), SHADOW_ONLY));
            }
        }
    }
}

/// What a body can reach from its hips, whichever way it lies: arms up it is 1.3 m.
fn room() -> Aabb {
    Aabb::from_min_max(Vec3::splat(-1.4), Vec3::splat(1.4))
}

/// Bones move the body, not its entity. How far off it is, and so which shape is drawn, is asked of that. Those who are about to
/// go have hips of their own: the new ones wait far down until they can be drawn, and are drawn there, seen or not, to be made ready.
#[allow(clippy::type_complexity)]
fn is_where_the_hips_are(
    mut commands: Commands,
    shown: Res<Shown>,
    bones: Query<(&Bone, &Transform, Has<Old>), Without<Flesh>>,
    mut flesh: Query<(Entity, &mut Transform, Has<Old>, Has<NoFrustumCulling>), (With<Flesh>, With<NoAutoAabb>)>,
) {
    let hips = |whose: bool| bones.iter().find(|(bone, _, old)| bone.0 == HIPS && *old == whose).map(|(_, at, _)| at.translation);
    let hips = [hips(false), hips(true)];
    for (piece, mut at, old, always) in &mut flesh {
        if let Some(hips) = hips[usize::from(old)] {
            at.translation = hips;
        }
        if shown.whole && !old && always {
            commands.entity(piece).remove::<NoFrustumCulling>();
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
fn eye_sees(outlook: Res<Outlook>, outside: Res<Outside>, camera: Single<(Entity, Option<&RenderLayers>), With<PlayerCamera>>, mut commands: Commands) {
    let (eye, layers) = *camera;
    let (sees, not) = if outlook.behind.max(outside.off) >= BEHIND || asked().is_some_and(|a| a[0] > 0.0) { (OTHERS, OWN_EYE) } else { (OWN_EYE, OTHERS) };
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

/// The same as `MINDTIDE_OUTSIDE` for one spot of a list: `rounds.rs`.
#[cfg(feature = "autotest")]
pub static OUTSIDE: std::sync::Mutex<Option<[f32; 4]>> = std::sync::Mutex::new(None);

/// Or where it stands still, and where it looks.
#[cfg(feature = "autotest")]
pub static FIXED: std::sync::Mutex<Option<[Vec3; 2]>> = std::sync::Mutex::new(None);

/// For pictures only: `MINDTIDE_OUTSIDE`, see `from_outside`.
#[cfg(feature = "autotest")]
fn asked() -> Option<[f32; 4]> {
    if let Some(outside) = OUTSIDE.lock().ok().and_then(|o| *o) {
        return Some(outside);
    }
    static ASKED: std::sync::OnceLock<Option<[f32; 4]>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var("MINDTIDE_OUTSIDE").ok()?.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<f32>>().try_into().ok())
}

#[cfg(not(feature = "autotest"))]
fn asked() -> Option<[f32; 4]> {
    None
}

fn smoothly(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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

/// So much of it the shoulders turn while the hands are at oars, stick or bar.
const AT_WORK: f32 = 0.43;

/// Where the ground is that a foot can stand on: within a step of the soles, else as high as the soles are, and facing nowhere.
fn ground(space: &SpatialQuery, not: &SpatialQueryFilter, soles: f32, at: Vec3) -> (f32, Vec3) {
    let from = at.with_y(soles + OVER);
    match space.cast_ray(from, Dir3::NEG_Y, OVER + UNDER, true, not) {
        Some(hit) if hit.normal.y > 0.5 && hit.distance > 0.0 => (from.y - hit.distance, hit.normal),
        _ => (soles, Vec3::ZERO),
    }
}

/// The wall close by that way, a point on it and where it faces: as high as a knee and a good deal higher, so no stair is one.
fn wall(space: &SpatialQuery, not: &SpatialQueryFilter, feet: Vec3, way: Vec3) -> Option<(Vec3, Vec3)> {
    let way = Dir3::new(way).ok()?;
    let at = |high: f32, far: f32| space.cast_ray(feet + Vec3::Y * high, way, far, true, not).filter(|hit| hit.distance > 0.0 && hit.normal.y.abs() < 0.35);
    let low = at(0.45, super::takes::WALL_FROM)?;
    at(0.75, low.distance + 0.15).filter(|high| low.distance - high.distance < 0.15)?;
    let out = low.normal.with_y(0.0).normalize_or_zero();
    (out.dot(*way) < -0.2).then_some((feet + *way * low.distance, out))
}

#[allow(clippy::type_complexity)]
fn stand(
    (time, fixed): (Res<Time>, Res<Time<Fixed>>),
    (figure, bare, switches): (Res<Figure>, Option<Res<Bare>>, Res<Switches>),
    (intent, outlook, seen_by): (Res<PlayerIntent>, Res<Outlook>, Res<Eye>),
    (space, sea): (SpatialQuery, Sea),
    player: Single<(Entity, &Motion, &MoveMode, &Moves, &Swim, &Player)>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Bone>)>,
    (mut own, mut shown, wrists, mut trod, uses, mut head, mut neck, feel, area): (ResMut<Own>, ResMut<Shown>, Res<Wrists>, ResMut<Trod>, Res<Uses>, ResMut<super::loose::Head>, ResMut<Neck>, Option<Res<crate::feel::Feel>>, Option<Res<CurrentArea>>),
    (sitting, aboard, grips, cabin, ladder, boats, stoop, mut on): (Res<Sitting>, Res<Aboard>, Res<Grips>, Res<Cabin>, Res<super::cellar::OnLadder>, Query<&Transform, (With<Boat>, Without<Bone>)>, Res<Stoop>, ResMut<super::holster::OnBody>),
    (shapes, mut told, mut soles, mut touches, mut ends): (Option<Res<Shapes>>, MessageReader<ToGame>, ResMut<Soles>, MessageWriter<Touch>, ResMut<Ends>),
    mut bones: Query<(&Bone, &mut Transform, Has<Old>)>,
    (mut flesh, old): (Query<(&mut Visibility, Option<&Hand>, Has<Old>), With<Flesh>>, Query<(), (With<Flesh>, With<Old>)>),
) {
    let (body, motion, mode, moves, swim, player) = *player;
    ends.0 = None;
    let boat = aboard.0.and_then(|b| boats.get(b).ok());
    let seen = match mode {
        MoveMode::Walk | MoveMode::Sit | MoveMode::Ride => true,
        MoveMode::Row => boat.is_some(),
        MoveMode::Fly | MoveMode::Barrel => false,
    };
    let there = !flesh.is_empty();
    on.reaches = false;
    on.packed = !seen || !there || *mode == MoveMode::Ride && cabin.sits > 0.0;
    // A ball lies in the palm: where the wrist is for that, the hand itself says.
    // Last: whether it is the shape `BALL`, for a hand without fingers of its own.
    let ball: Option<(Vec3, Quat, bool)> = wrists.2.filter(|_| wrists.1[1]).and_then(|ball| {
        let (fingers, thumb) = (ball.rotation * Vec3::NEG_Z, ball.rotation * Vec3::Y);
        Some(match &bare {
            Some(bare) => (bare.frame.under_ball(1, ball.translation, fingers, thumb), bare.frame.hand_to(1, fingers, thumb), false),
            None => {
                let (wrist, turn) = figure.palm?.round(ball.translation, fingers, thumb);
                (wrist, turn, true)
            }
        })
    });
    let wrists = Wrists([wrists.0[0], ball.map_or(wrists.0[1], |b| Some(b.0))], wrists.1, wrists.2);
    // A hand that has just let go of something sinks to one's side, and is not there at once.
    let mut wrists = wrists;
    let level = Quat::from_rotation_y(intent.yaw);
    match (wrists.0[1], &mut own.last_hand) {
        (Some(at), last) => *last = Some((level.inverse() * (at - camera.translation), 0.0)),
        (None, Some((at, since))) if *since < 1.0 && *mode == MoveMode::Walk && moves.climbing().is_none() && moves.gliding().is_none() && !moves.hanging() && switches.on("things_on_body") => {
            *since += time.delta_secs() / SINKS;
            let k = since.min(1.0);
            (wrists.0[1], wrists.1[1]) = (Some(camera.translation + level * at.lerp(super::in_hand::HANGS, k * k * (3.0 - 2.0 * k))), true);
        }
        (None, last) => *last = None,
    }
    // One does not work with one glove.
    let gloved = wrists.0[1].is_some() && !wrists.1[1] && (wrists.0[0].is_none() || wrists.1[0]);
    let used = if *mode == MoveMode::Walk { uses.wrists(camera.translation, intent.yaw) } else { [None; 2] };
    let hands = [0, 1].map(|side| match mode {
        MoveMode::Row if grips.0[side].is_some() => CLOSED,
        MoveMode::Ride => CLOSED,
        MoveMode::Walk if (moves.climbing().is_some() || moves.gliding().is_some()) && switches.on("moves_body") && wrists.0[side].is_none() => CLOSED,
        _ if side == 1 && ball.is_some_and(|b| b.2) => BALL,
        _ if gloved && side == 0 => GLOVED,
        _ if wrists.1[side] || used[side].is_some_and(|u| u.1 > 0.5) => CLOSED,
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
        neck.own = false;
        neck.seat = None;
        // Nobody's shoes stay on the ground, and nobody's steps are waited for.
        soles.0.clear();
        trod.counts = false;
        return;
    }
    let own = &mut *own;
    let dt = time.delta_secs().min(0.05);
    let not = SpatialQueryFilter::from_mask(!LOOSE).with_excluded_entities([body]);
    let feet = player.drawn_feet(motion, fixed.overstep_fraction());
    let pitch = asked().filter(|a| a[0] == 0.0).map_or(intent.pitch, |a| a[2].to_radians());
    let (rest, eyes) = bare.as_ref().map_or((&figure.joints, figure.eyes), |b| (&b.frame.places, b.frame.eyes));
    let mut look = (intent.yaw, pitch);
    let high = rest[LEGS[0][4]].y;
    let eye = camera.translation;
    let from_outside = *seen_by != Eye::Own || asked().is_some_and(|a| a[0] > 0.0);
    let mirrored = |p: Vec3| [Vec3::new(-p.x, p.y, p.z), p];
    // Under a low roof one goes on hands and knees, and for a moment after it: a gap between two beams is no reason to get up.
    let body_moves = switches.on("moves_body");
    let low = body_moves && *mode == MoveMode::Walk && motion.low && motion.ground.is_some() && !moves.sliding() && moves.over().is_none();
    let roof = low && space.cast_ray(eye, Dir3::Y, 0.42, true, &not).is_some();
    own.roofed = if roof { Some(0.0) } else { own.roofed.map(|t| t + dt).filter(|t| low && *t < 0.35) };
    // On something narrow, a trunk or the top of a wall, with nothing on either side: the arms go out.
    let narrow = body_moves && *mode == MoveMode::Walk && motion.ground.is_some() && !motion.low && [-1.0, 1.0].iter().all(|s| {
        let beside = feet + Quat::from_rotation_y(intent.yaw) * Vec3::X * (s * 0.48) + Vec3::Y * 0.6;
        space.cast_ray(beside, Dir3::NEG_Y, 1.1, true, &not).is_none()
    });
    own.balance = (own.balance + if narrow { dt * 3.5 } else { -dt * 2.5 }).clamp(0.0, 1.0);
    // Where a foot stands on the way to a ladder.
    let sand = |at: Vec3| ground(&space, &not, feet.y, at).0;
    own.vaults = match (moves.over(), moves.edge()) {
        (Some((_, true)), edge) if body_moves => {
            if own.vaults.is_none() && edge.is_some() && switches.on("lives_over") {
                own.vaults_left = !own.vaults_left;
            }
            edge.or(own.vaults)
        }
        _ => None,
    };
    own.pulls = match (moves.over(), moves.edge()) {
        (Some((_, false)), edge) if body_moves && switches.on("gets_up") => {
            if own.pulls.is_none() {
                own.vaults_left = !own.vaults_left;
            }
            edge.or(own.pulls)
        }
        _ => None,
    };
    // Seen from outside one lives by what a real person did; in one's own eyes as before.
    let whole = from_outside && switches.on("lives_over");
    let vaults = whole && body_moves && moves.over().is_some_and(|(_, past)| past);
    own.blend.quick = moves.quick() || vaults;
    let mut seat_turn = None;
    if moves.slips().is_none() {
        own.slips = Vec3::ZERO;
    }
    let (manner, eye, plan) = match (mode, swim) {
        (MoveMode::Sit, _) => {
            let (on, out) = (sitting.on(), sitting.out);
            let floor = |at: Vec3| space.cast_ray(at - Vec3::Y * 0.02, Dir3::NEG_Y, 0.72, true, &not).filter(|h| h.normal.y > 0.4 && h.distance > 0.0).map(|h| at.y - 0.02 - h.distance);
            let plan = postures::sits(on, out, sitting.down, high, &floor);
            (1, eye, Some(if sitting.slowly { plan } else { postures::quickly(plan, sitting.down) }))
        }
        (MoveMode::Row, _) => {
            let frame = boat.copied().unwrap_or_default();
            // The hand is before the wrist, and lies over the oar.
            let hands = grips.0.map(|g| g.map(|(g, _)| frame.transform_point(g + Vec3::new(0.0, 0.035, 0.085))));
            let mut plan = postures::aboard(frame, mirrored(IN_BOAT), hands, 1.0, eye);
            plan.handles = grips.0.map(|g| g.map(|(at, thumb)| (frame.transform_point(at), frame.rotation * thumb)));
            (2, eye, Some(plan))
        }
        (MoveMode::Ride, _) if let Some((frame, ladder, stood)) = &ladder.0 => (7, eye, Some(postures::climbs(*frame, ladder, eye, high, *stood, &sand))),
        (MoveMode::Ride, _) if cabin.slides => (3, eye, Some(postures::slides_down(cabin.frame, eye, high, &sand))),
        (MoveMode::Ride, _) if cabin.climbs => {
            // Straight down from the eye: `sand` says the soles where there is nothing within a step of them, and high up that is nobody's floor.
            let under = space.cast_ray(eye - Vec3::Y * 0.3, Dir3::NEG_Y, 2.5, true, &not).filter(|h| h.distance > 0.0);
            let stood = under.map_or(0.0, |h| postures::stood(eye.y, eye.y - 0.3 - h.distance));
            (3, eye, Some(postures::climbs(cabin.frame, &LADDER, eye, high, stood, &sand)))
        }
        (MoveMode::Ride, _) => {
            let eye = if outlook.behind > 0.0 { cabin.frame.transform_point(cabin.head) } else { eye };
            let turn = cabin.frame.rotation * Quat::from_rotation_y(cabin.turned.unwrap_or(0.0));
            // Over the rim one keeps the hands before one, and reaches for lever and stick on the way down.
            let hands = [0, 1].map(|i| {
                let before = Vec3::new(side(i) * 0.34, -0.56, -0.32);
                // Beside something with a bar, too far off to reach it, they hang: getting off they went on holding what was not there.
                let off = if cabin.bar.is_some() { smoothly((cabin.head.x.abs() - 0.45) / 0.45) } else { 0.0 };
                let free = eye + turn * before.lerp(Vec3::new(side(i) * 0.29, -0.79, -0.03), off);
                Some(free.lerp(cabin.frame.transform_point(cabin.hands[i] + Vec3::new(0.0, 0.03, 0.085)), cabin.sits))
            });
            let mut plan = postures::aboard(cabin.frame, cabin.feet.unwrap_or(mirrored(IN_SHIP)), hands, 0.3, eye);
            if let Some(steer) = cabin.bar {
                plan = plan.at_the_bar(steer, cabin.sits, from_outside, eye, rest, eyes).astride(cabin.sits);
            }
            if cabin.sits < 1.0 {
                if cabin.turned.is_some() {
                    let fresh = postures::Plan::new(turn);
                    (plan.turn, plan.head, plan.knees, plan.elbows) = (fresh.turn, fresh.head, fresh.knees, fresh.elbows);
                    // As long as they reach it the hands hold on: one at the hoop of her screen, one on the rim.
                    for i in 0..2 {
                        let shoulder = eye + turn * Vec3::new(side(i) * 0.17, -0.26, 0.08);
                        let rim = cabin.frame.transform_point(cabin.rim[i]);
                        // A little too far off the hand is already on its way there.
                        let leans = (1.0 - ((shoulder.distance(rim) - 0.64) / 0.30).clamp(0.0, 1.0)) * (1.0 - cabin.sits);
                        let rim = shoulder + (rim - shoulder).clamp_length_max(0.60);
                        let hoop = cabin.rim[i].y > 1.4;
                        // The other hand lets go of the rim as one turns to her bow, or the arm would be bent behind the back.
                        let faces = if hoop { 1.0 } else { ((cabin.turned.map_or(0.0, f32::abs) - 0.6) / 0.6).clamp(0.0, 1.0) };
                        let leans = leans * leans * (3.0 - 2.0 * leans) * faces;
                        plan.hands[i] = plan.hands[i].map(|free| free.lerp(rim, leans));
                        let inwards = cabin.frame.rotation * Vec3::new(-cabin.rim[i].x.signum(), 0.0, 0.0);
                        if hoop {
                            // Round the tube with the thumb up along it; from there, or not yet there, to the lever or the stick.
                            let other = Vec3::new(-cabin.rim[i].x.signum(), 1.0, 1.0);
                            let [off, up] = super::ship::HOOP.map(|p| cabin.frame.rotation * (p * other));
                            let free = eye + turn * Vec3::new(side(i) * 0.30, -0.56, -0.40);
                            let own = free.lerp(cabin.frame.transform_point(cabin.hands[i]), cabin.sits);
                            let to = shoulder + (cabin.frame.transform_point(cabin.rim[i]) + off - shoulder).clamp_length_max(0.69);
                            let thumb = (cabin.frame.rotation * cabin.thumbs[i]).lerp(up, leans);
                            plan.handles[i] = Some((own.lerp(to, leans), thumb));
                        } else {
                            plan.palms[i] = (inwards, Vec3::NEG_Y, leans);
                        }
                    }
                    // A foot as high as the hips goes over with the knee above it, and the shin hangs.
                    for leg in 0..2 {
                        let lifts = ((plan.ankles[leg].y - (eye.y - 0.735) + 0.50) / 0.35).clamp(0.0, 1.0);
                        plan.knees[leg] = plan.knees[leg].lerp(turn * Vec3::new(side(leg) * 0.5, 1.3, -0.5), lifts * lifts * (3.0 - 2.0 * lifts));
                    }
                    // On her floor the feet lie flat, and only on the pedals do the toes come up.
                    plan.soles = [turn * Quat::from_rotation_x(0.35 * cabin.sits); 2];
                }
                (8, eye, Some(plan))
            } else {
                plan.handles = [0, 1].map(|i| Some((cabin.frame.transform_point(cabin.hands[i]), cabin.frame.rotation * cabin.thumbs[i])));
                (4, eye, Some(plan))
            }
        }
        (_, Swim::Yes { .. }) => {
            let ahead = Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z;
            let speed = motion.vel.length();
            let flat = lies_flat(speed, motion.vel.dot(ahead + Vec3::Y * pitch.sin()));
            own.along += (flat - own.along) * (1.0 - (-2.5 * dt).exp());
            own.stroke += dt * (0.42 + 0.17 * speed);
            trod.stroke = own.stroke;
            (5, eye, Some(postures::swims(intent.yaw, pitch.clamp(-1.2, 0.9), own.along, own.stroke, eye, &|at| sea.surface(at))))
        }
        (_, Swim::Climbing { to, done, .. }) => {
            let ahead = Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z;
            let edge = (*to - ahead * 0.28).with_y(to.y - HALF_HEIGHT);
            (6, eye, Some(postures::pulls_out(intent.yaw, edge, eye, *done)))
        }
        _ if let Some(out) = moves.wall().filter(|_| body_moves) => {
            let flat = motion.vel.with_y(0.0);
            let way = (flat - out * flat.dot(out)).try_normalize().unwrap_or(Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z);
            own.wall += dt * flat.length() / postures::ON_WALL;
            let gap = Dir3::new(-out).ok().and_then(|to| space.cast_ray(eye - Vec3::Y * 0.6, to, 0.9, true, &not)).map_or(0.36, |h| h.distance.clamp(0.28, 0.60));
            (9, eye, Some(postures::runs_along(way, out, gap, own.wall, eye, high)))
        }
        _ if let Some((edge, into)) = moves.edge().filter(|_| moves.hanging() && body_moves) => {
            let right = Quat::from_rotation_y((-into.x).atan2(-into.z)) * Vec3::X;
            let (was, along, fast) = own.hangs.unwrap_or((edge, 0.0, 0.0));
            let step = (edge - was).dot(right).clamp(-0.3, 0.3);
            let fast = fast + (step / dt.max(1e-3) - fast) * (1.0 - (-8.0 * dt).exp());
            own.hangs = Some((edge, along + step, fast));
            // Feet find a wall, or hang.
            let wall = Dir3::new(into).is_ok_and(|to| space.cast_ray(eye - Vec3::Y * 1.2, to, 0.7, true, &not).is_some());
            let eye = eye + Vec3::Y * 0.10;
            (11, eye, Some(postures::hangs(edge, into, along + step, (fast.abs() / 0.4).min(1.0), fast, wall, eye, high)))
        }
        _ if let Some((on, fast)) = moves.gliding().filter(|_| body_moves) => {
            let [a, b] = on.0;
            (15, eye, Some(postures::glides(postures::bar(a, b, fast, eye), fast, on.along().dot(eye - a), eye)))
        }
        _ if let Some((at, into)) = moves.scaling().filter(|_| body_moves) => {
            (18, eye, Some(postures::scales(at, into, eye, high)))
        }
        _ if let Some((on, out)) = moves.climbing().filter(|_| body_moves) => {
            let frame = Transform::from_translation(on.foot).with_rotation(Quat::from_rotation_y(out.z.atan2(-out.x)));
            let top = frame.rotation.inverse() * (on.top - on.foot);
            let ladder = Ladder { foot: Vec3::ZERO, knee: top * 0.5, top, rung: on.rung };
            if on.rope() {
                (13, eye, Some(postures::on_rope(frame, &ladder, eye, high)))
            } else {
                let under = space.cast_ray(eye - Vec3::Y * 0.3, Dir3::NEG_Y, 2.5, true, &not).filter(|h| h.distance > 0.0);
                let stood = under.map_or(0.0, |h| postures::stood(eye.y, eye.y - 0.3 - h.distance));
                (7, eye, Some(postures::climbs(frame, &ladder, eye, high, stood, &sand)))
            }
        }
        _ if let (Some((edge, into)), Some((done, _))) = (own.pulls, moves.over()) => (14, eye, Some(postures::gets_up(edge, into, done, own.vaults_left, (whole, own.hangs.is_some()), eye, rest, eyes))),
        _ if let (true, Some((edge, into)), Some((done, _))) = (vaults, own.vaults, moves.over()) => (17, eye, Some(postures::vaults(edge, into, done, own.vaults_left, eye, rest, eyes))),
        _ if let Some(slip) = moves.slips().filter(|_| body_moves && *mode == MoveMode::Walk && switches.on("slips_body")) => {
            let since = (slip.since, crate::player::slips::SEEKS);
            // In a crease one goes another way than the stone under the foot falls: once one moves, the way one moves.
            let goes = motion.vel.with_y(0.0);
            let way = slip.way.with_y(0.0).normalize_or_zero().lerp(goes.normalize_or_zero(), smoothly((goes.length() - 0.2) / 0.6));
            own.slips = if own.slips != Vec3::ZERO { own.slips.lerp(way, 1.0 - (-dt / 0.15).exp()) } else { way };
            (19, eye, Some(postures::slips(intent.yaw, own.slips, slip.speed, since, whole, feet, eye, high, &|at| ground(&space, &not, feet.y, at))))
        }
        _ if own.roofed.is_some() => {
            own.crawl += dt * motion.vel.xz().dot((Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z).xz()) / postures::CRAWLS;
            let floor = ground(&space, &not, feet.y, eye.with_y(feet.y)).0;
            (10, eye, Some(postures::crawls(intent.yaw, own.crawl, eye, floor, high, rest, eyes)))
        }
        _ => (0, eye, None),
    };
    // Pulling oneself up from there it still counts: the hands stay where they are (`gets_up`).
    if !moves.hanging() && moves.over().is_none() {
        own.hangs = None;
    }
    let edge = moves.edge().filter(|_| plan.is_none() && switches.on("hands_climb"));
    // Whoever swims has a plan too, and nothing in their hands.
    for (side, (held, holds)) in own.held.iter_mut().zip(wrists.0).enumerate() {
        let is = |yes: bool| if yes { 1.0 } else { 0.0 };
        let round = plan.as_ref().is_some_and(|p| p.handles[side].is_some());
        // Pulling oneself up at an edge or swimming the hand is flat, on a thigh nearly.
        let to = Hold { bound: is(holds.is_some() || used[side].is_some() || edge.is_some() || plan.is_some() && !matches!(manner, 5 | 19)), grip: is(round || wrists.1[side]).max(used[side].map_or(0.0, |u| u.1)), flat: is(matches!(manner, 5 | 6 | 10 | 14 | 17 | 18) || manner == 9 && plan.as_ref().is_some_and(|p| p.palms[side].2 > 0.0) || edge.is_some() && holds.is_none()).max(0.6 * is(manner == 1)).max(0.85 * is(manner == 11)), wrap: 0.45 * is(manner == 11), ball: is(side == 1 && ball.is_some()), ..default() };
        held.towards(to, 1.0 - (-10.0 * dt).exp());
    }
    let holds: [Option<Vec3>; 2] = std::array::from_fn(|arm| wrists.0[arm].or(used[arm].map(|u| u.0)).or(edge.map(|(at, way)| {
        // Flat on it, a little apart; the wrist is behind the hand.
        at + Quat::from_rotation_y((-way.x).atan2(-way.z)) * Vec3::X * side(arm) * 0.22 - way * 0.04 + Vec3::Y * 0.05
    })).or_else(|| {
        // Arms out, one up as the other goes down.
        let s = side(arm);
        let out = own.balance * own.balance * (3.0 - 2.0 * own.balance);
        (out > 0.0).then(|| {
            let sways = 0.07 * (time.elapsed_secs_wrapped() * 2.1).sin() + 0.04 * (time.elapsed_secs_wrapped() * 3.4).sin();
            let turn = Quat::from_rotation_y(intent.yaw);
            eye + turn * Vec3::new(s * (0.32 + 0.34 * out), -0.80 + (0.42 + s * sways) * out, -0.02 - 0.06 * out)
        })
    }));
    let mut fixed = holds.map(|h| h.is_some());
    let mut manner = manner;
    let mut pose = if let Some(mut plan) = plan {
        own.gait = Gait::default();
        own.lives.iter_mut().for_each(Lives::rests);
        trod.counts = false;
        head.goes_to(eye.y, time.delta_secs());
        match &bare {
            Some(bare) => plan.fist = bare.frame.fist,
            // Today's body swims as it did.
            None => plan.kicks = None,
        }
        // Whoever sits looks aside with the head, and brings the shoulders along as far as what they hold allows.
        if outlook.behind == 0.0 {
            plan.shift -= neck.swung;
        }
        let ahead = plan.turn * Vec3::NEG_Z;
        let sits = match mode {
            MoveMode::Sit => Some(sitting.down),
            MoveMode::Row => Some(1.0),
            MoveMode::Ride if ladder.0.is_none() && !cabin.slides && !cabin.climbs => Some(cabin.sits),
            _ => None,
        }
        .filter(|_| switches.on("head_limits"));
        if let Some(much) = sits {
            // Nose down there is no left and right of it: then as it was.
            let seat = if ahead.xz().length() > 0.35 { (-ahead.x).atan2(-ahead.z) } else { neck.seat.unwrap_or(intent.yaw) };
            let (turns, back) = turns(feel.as_deref());
            let most = turns + back;
            let to = wrap(intent.yaw - seat).clamp(-most, most);
            own.aside += (to - own.aside) * (1.0 - (-12.0 * dt).exp());
            let holds = [0, 1].iter().any(|i| plan.handles[*i].is_some() || plan.hands[*i].is_some());
            plan.glance = own.aside / most.max(0.1) * if holds { back * AT_WORK } else { back } * much;
            look.0 = seat + own.aside;
            neck.seat = (much >= 1.0).then_some(seat);
            seat_turn = Some(plan.turn);
        } else {
            (own.aside, neck.seat) = (0.0, None);
        }
        // What one holds one goes on holding.
        for (hand, holds) in plan.hands.iter_mut().zip(wrists.0) {
            *hand = holds.or(*hand);
        }
        for (handle, holds) in plan.handles.iter_mut().zip(wrists.0) {
            *handle = handle.filter(|_| holds.is_none());
        }
        fixed = std::array::from_fn(|arm| plan.hands[arm].is_some() || plan.handles[arm].is_some());
        postures::lay(&plan, eye, look, rest, eyes)
    } else {
        (own.aside, neck.seat) = (0.0, None);
        let moment = Moment { eye, feet, yaw: intent.yaw, pitch, holds, vel: motion.vel, ground: motion.ground.is_some(), low: motion.low || stoop.now > 0.25, sliding: moves.sliding(), dt: time.delta_secs() };
        own.gait.real = switches.on("real_walk");
        own.gait.lap = shown.lap;
        own.gait.short = !switches.on("long_steps");
        own.gait.runs_on = switches.on("lands_running");
        // The second jump: knees up, and down again before one lands. Over a thing one puts a hand on, the legs swing past it, now on this side, now on that.
        let bump = |t: f32, up: f32, holds: f32, down: f32| smoothly(t / up) * (1.0 - smoothly((t - holds) / (down - holds)));
        let over = moves.over().filter(|_| body_moves);
        if let Some((_, true)) = over && own.vaulted {
            own.vaulted = false;
            if !switches.on("lives_over") {
                own.vaults_left = !own.vaults_left;
            }
        }
        own.vaulted |= over.is_none();
        (own.gait.curl, own.gait.aside) = match over {
            Some((done, past)) => (bump(done, 0.3, 0.75, 1.0) * if past { 1.0 } else { 0.7 }, match (past, own.vaults_left) {
                (false, _) => 0.0,
                (true, true) => -1.0,
                (true, false) => 1.0,
            }),
            None => (moves.second().filter(|_| body_moves).map_or(0.0, |t| bump(t, 0.14, 0.30, 0.65)), 0.0),
        };
        own.gait.aims(if from_outside { on.turned } else { 0.0 }, dt);
        let pose = own.gait.step(&moment, rest, eyes, &|at| {
            let (high, up) = ground(&space, &not, feet.y, at);
            (high, if up == Vec3::ZERO { Vec3::Y } else { up })
        });
        on.reaches = own.gait.reaches();
        head.goes_to(eye.y - if motion.ground.is_some() { own.gait.sunk() } else { 0.0 }, time.delta_secs());
        // Read once, beside the game, as soon as somebody has this body.
        if switches.on("lives_by_takes") && own.lives.as_ref().is_none_or(|l| !l.fits(rest)) {
            let rest = *rest;
            let coming = own.coming.get_or_insert_with(|| std::thread::spawn(move || Lives::new(&rest)));
            if coming.is_finished() {
                own.lives = own.coming.take().and_then(|c| c.join().ok());
            }
        }
        let pose = if switches.on("lives_by_takes")
            && (from_outside || switches.on("lives_in_own_eyes"))
            && !((moment.low || moment.sliding) && !switches.on("lives_low") || own.gait.curl >= 0.01)
            && let Some(lives) = own.lives.as_mut().filter(|l| l.fits(rest))
        {
            manner = LIVES;
            lives.lively = area.as_ref().map_or(1.0, |area| area.recipes.moves.slide_lively);
            lives.ease = if switches.on("lives_at_ease") { 1.0 } else { 0.0 };
            lives.footing = switches.on("feet_find_footing");
            lives.clear = switches.on("legs_keep_clear");
            lives.walls = if moment.sliding { [None; 2] } else { [1.0, -1.0].map(|way| wall(&space, &not, feet, Quat::from_rotation_y(intent.yaw) * Vec3::NEG_Z * way)) };
            Pose { air: pose.air, ..lives.step(&moment, rest, (!from_outside).then_some(pose.at[NECK]), &|at| ground(&space, &not, feet.y, at)) }
        } else {
            own.lives.iter_mut().for_each(Lives::rests);
            pose
        };
        trod.counts = own.gait.real;
        // Heard and pressed into the sand is what is drawn.
        let lives = own.lives.as_ref().filter(|_| manner == LIVES);
        let (touched, landed, stepped) = lives.map_or((own.gait.touched, own.gait.landed, own.gait.trod), |l| (l.touched, l.landed, l.trod));
        for (foot, parts) in touched.iter().enumerate() {
            for (part, hard) in parts.iter().enumerate() {
                if let Some(hard) = *hard {
                    touches.write(Touch { foot, toe: part == 1, at: lives.map_or(own.gait.under(foot), |l| l.under(foot)), hard, landed, pace: motion.vel.xz().length() });
                }
            }
        }
        if let Some((foot, at)) = stepped {
            (trod.steps, trod.foot, trod.at) = (trod.steps.wrapping_add(1), foot, at);
        }
        pose
    };
    if bare.is_none() && switches.on("arms_clear") {
        let gear = if switches.on("arms_clear_gear") && switches.on("things_on_body") { on.gear(&Trunk::of(&pose, rest, eyes)) } else { vec![] };
        figure.bulk.keep_off_softly(&mut pose, fixed, &gear, &mut own.kept, dt);
    }
    // A wall has the last word about hands, and the body about elbows. Beside one it only matters to the arms.
    match own.lives.as_ref().filter(|_| manner == LIVES && bare.is_none() && !moment.sliding && switches.on("hands_draw_in")) {
        Some(lives) => {
            let [ahead, behind] = lives.walls;
            let [left, right] = [-1.0, 1.0].map(|way| wall(&space, &not, feet, Quat::from_rotation_y(intent.yaw) * Vec3::X * way));
            super::takes::off_walls(&mut pose, rest, &figure.bulk, &[ahead, behind, left, right], fixed.map(|f| !f), &mut own.round, dt);
        }
        None => own.round = [0.0; 2],
    }
    // The elbow of the hand that goes to hip and back goes round whoever is stout.
    if bare.is_some() && wrists.0[1].is_some() && switches.on("things_on_body") {
        figure.bulk.keep_right_off(&mut pose);
    }
    let mut pose = own.blend.step(manner, pose, rest, eye, dt);
    // Where one's own collar is, for the gaze that is not to fall into it: `player/neck.rs`.
    neck.own = !from_outside && outlook.behind == 0.0;
    neck.eyes = eyes - rest[NECK];
    let (chest, lid) = (pose.turn[CHEST] * Vec3::NEG_Z, pose.at[NECK] - eye);
    neck.chest = if chest.xz().length() > 0.35 { (-chest.x).atan2(-chest.z) } else { intent.yaw };
    // A ship that banks takes one's body and not one's view along.
    neck.lid = neck.seat.zip(seat_turn).map_or(lid, |(seat, turn)| Quat::from_rotation_y(seat) * (turn.inverse() * lid));
    if let Some((_, turn, _)) = ball {
        pose.turn[HANDS[1]] = turn;
    }
    if bare.is_none() {
        on.sinks(from_outside, switches.on("glass_close"), &pose, rest, eyes, &camera, dt);
        on.tell(Trunk::of(&pose, rest, eyes), &pose, &camera, dt);
        on.settles(camera.rotation);
    }
    if let Some(bare) = &bare {
        let own = &mut *own;
        let face = bare.frame.skull().zip(shapes.as_ref()).map(|(skull, shapes)| {
            let face = own.face.get_or_insert_with(|| Face::new(7));
            for told in told.read() {
                let ToGame::Face { shows, much } = told else { continue };
                own.says = if shows == "say" { 6.0 } else { 0.0 };
                if shows != "say" {
                    face.feel(FEELINGS.iter().position(|f| f == shows), *much);
                }
            }
            own.says = (own.says - dt).max(0.0);
            face.voice = if own.says > 0.0 { babble(own.says) } else { Vec2::ZERO };
            face.whose = bare.whose;
            face.step(dt);
            face.bones(shapes, skull)
        });
        let carried = bare.frame.carry(&pose, own.held, face.as_ref());
        on.tell(Trunk::drawn(&carried[bare.frame.bone(CHEST)], &carried[bare.frame.bone(HIPS)], &pose, rest, eyes), &pose, &camera, dt);
        if shown.whole {
            let [heel_l, toe_l, heel_r, toe_r] = bare.frame.soles(&carried).map(|s| s.truncate());
            let [fore, hand] = [ARMS[0][3], ARMS[0][4]].map(|b| carried[bare.frame.bone(b)]);
            let bare_hand = wrists.0[0].is_none() || wrists.1[0];
            ends.0 = Some(End { soles: [(heel_l + toe_l) * 0.5, (heel_r + toe_r) * 0.5], wrist: bare_hand.then_some((fore.translation, hand.translation, fore.rotation)) });
        }
        soles.0.clear();
        // One's own shoes are only seen when one looks down.
        if shown.whole && trod.counts && intent.pitch < -0.5 {
            soles.0.extend(bare.frame.soles(&carried));
        }
        for (bone, mut at, old) in &mut bones {
            let Some(mut now) = carried.get(bone.0).copied() else { continue };
            if (0..2).any(|side| bare.frame.hand(side) == bone.0 && wrists.0[side].is_some() && !wrists.1[side]) {
                now.scale = Vec3::splat(0.001);
            }
            now.translation.y -= if shown.whole || old { 0.0 } else { AWAY };
            *at = now;
        }
        return;
    }
    if shown.whole {
        ends.0 = Some(End::of(&pose, rest, wrists.0[0].is_none() || wrists.1[0]));
    }
    for (bone, mut at, old) in &mut bones {
        // Arms were made hanging: along them is up and down.
        let mut scale = Vec3::new(1.0, pose.long[bone.0], 1.0);
        // A glove that holds something is the hand then.
        if HANDS.iter().zip(wrists.0).zip(wrists.1).any(|((hand, holds), own)| *hand == bone.0 && holds.is_some() && !own) {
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

    /// `MINDTIDE_OUTSIDE=2.6,40,10,0.1`: the view stands so many metres off, so many degrees round to the right of straight
    /// ahead and so many up, and looks at the body; with 0 metres it stays in the eye and looks so many degrees up instead.
    /// With less than 0 it is the game's own view, untouched.
    /// Every so many seconds a picture goes to `MINDTIDE_SHOTS`. For pictures only; walks go as ever.
    #[allow(clippy::type_complexity)]
    pub fn from_outside(
        mut commands: Commands,
        time: Res<Time>,
        picture: Option<Res<crate::world::offscreen::Picture>>,
        mut taken: Local<(u32, f32)>,
        intent: Res<PlayerIntent>,
        mut camera: Single<&mut Transform, With<PlayerCamera>>,
        mut outside: ResMut<Outside>,
    ) {
        let Some([far, round, up, every]) = asked() else { return };
        let head = outside.lends(&camera);
        let turn = Quat::from_rotation_y(intent.yaw - round.to_radians()) * Quat::from_rotation_x(up.to_radians());
        if let Some([from, to]) = FIXED.lock().ok().and_then(|f| *f) {
            **camera = Transform::from_translation(from).looking_at(to, Vec3::Y);
        } else if far > 0.0 {
            // From near by it is the face one wants to see, else all of them.
            let middle = head.translation - Vec3::Y * if far < 1.6 { 0.06 } else { 0.75 };
            **camera = Transform::from_translation(middle + turn * Vec3::NEG_Z * far).looking_at(middle, Vec3::Y);
        } else if far == 0.0 {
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

#[cfg(test)]
mod end_tests {
    use super::*;

    #[test]
    fn a_band_is_as_wide_as_the_sleeve_it_sits_on() {
        let (elbow, wrist) = (Vec3::new(-0.25, 1.1, 0.0), Vec3::new(-0.30, 0.85, -0.03));
        let on = worn_on(elbow, wrist, Quat::IDENTITY);
        assert!((on * Vec3::X).x > 0.9, "towards the body");
        // A sleeve 9 by 7 centimetres, a little beside the bones, and a hand under it that does not count.
        let ring = |up: f32, half: Vec2| (0..24).map(move |i| wrist + on * (Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0) * half + Vec2::new(0.004, 0.0)).extend(up));
        let (middle, half) = cuff(ring(0.025, Vec2::new(0.045, 0.035)).chain(ring(-0.05, Vec2::splat(0.05))), elbow, wrist).expect("a sleeve");
        assert!(half.distance(Vec2::new(0.045, 0.035)) < 1e-3 && middle.distance(Vec2::new(0.004, 0.0)) < 1e-3, "{middle} {half}");
        assert!(cuff(ring(0.025, Vec2::splat(0.005)), elbow, wrist).is_none());
    }

    #[test]
    fn what_hangs_on_the_hip_is_no_sleeve() {
        let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::PointList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[9, 0, 0, 0], [0, 9, 0, 0], [0, 10, 0, 0]]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0, 0.0, 0.0, 0.0], [0.7, 0.3, 0.0, 0.0], [0.4, 0.6, 0.0, 0.0]]);
        assert_eq!(goes_with(&mesh, &[9, 10]).iter().map(|p| p.x).collect::<Vec<_>>(), [1.0, 3.0]);
    }

    /// The band on the wrist and the pane under the foot asked a body for this that only a trial switch gives: nobody ever saw the band.
    #[test]
    fn everybodys_body_tells_where_its_soles_and_left_wrist_are() {
        let mut rest = [Vec3::ZERO; 27];
        for ([.., foot, toe], x) in LEGS.into_iter().zip([-0.1, 0.1]) {
            (rest[foot], rest[toe]) = (Vec3::new(x, 0.08, 0.0), Vec3::new(x, 0.03, -0.14));
        }
        (rest[ARMS[0][3]], rest[ARMS[0][4]]) = (Vec3::new(-0.3, 1.1, 0.0), Vec3::new(-0.3, 0.85, 0.0));
        let mut pose = Pose { at: rest, turn: [Quat::IDENTITY; 27], long: [1.0; 27], air: 0.0 };
        let stands = End::of(&pose, &rest, true);
        assert!(stands.soles.iter().all(|s| (s.y - 0.03).abs() < 1e-4) && stands.soles[0].x < 0.0);
        assert!(stands.wrist.is_some_and(|(elbow, wrist, _)| elbow.y > wrist.y));
        // On tiptoe before oneself the sole is behind the ankle, not under it.
        let foot = LEGS[1][4];
        pose.turn[foot] = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        assert!(End::of(&pose, &rest, true).soles[1].z > stands.soles[1].z);
        assert!(End::of(&pose, &rest, false).wrist.is_none(), "a glove stands for the hand");
    }
}
