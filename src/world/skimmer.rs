//! The Skimmer: getting on and off, her springs over the ground and the sea, what she runs into, and the view from her.
//! How she rides is `skim.rs`. What is seen of her is `skimmer_model.rs`, or a stand-in of simple
//! shapes while the switch `skimmer_model` is off.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::boat::BOAT;
use super::flight::between;
use super::layers::Layer;
use super::merge::Alone;
use super::painted::{Kind, Painted, PaintedLight};
use super::ship::{self, Cabin, FAR_OUT, PILOT};
use super::ship_lights::Nozzle;
use super::ships::Ships;
use super::skim::{Ride, Sledge};
use super::wash::{Foam, Veil};
use super::water::Sea;
use super::{Dust, Stir};
use crate::area::{CurrentArea, InArea};
use crate::interaction::{Claimed, Noticing};
use crate::messages::ToUi;
use crate::player::motion::{BOUGH, HALF_HEIGHT, MOVABLE, Motion};
use crate::player::{CameraSystems, EYE_HEIGHT, MoveMode, MoveSystems, Outlook, Player, PlayerCamera, PlayerIntent};
use crate::switches::{Switch, Switches, switched_on};

/// The rider's eyes, and the grips of the handlebar, in her own space.
/// Hips and thighs lie on the saddle, whose leather is 0.95 m high: with the eyes at 1.62 one sat 15 cm deep in it (note 169).
const EYE: Vec3 = Vec3::new(0.0, 1.68, 0.25);
pub(super) const GRIPS: [Vec3; 2] = [Vec3::new(-0.34, 1.21, -0.37), Vec3::new(0.34, 1.21, -0.37)];
/// The bar turns no further than both arms can follow, radians.
const STEERS: f32 = 0.35;
/// From her middle one can get on, metres. And so far to her left one gets off.
const REACH: f32 = 1.9;
const OFF: f32 = 1.9;
/// So near, across the water, a swimmer gets on, and no deeper under her than this.
const SWIMS: f32 = 3.0;
const DIVES: f32 = 3.5;
/// How deep the feet of a swimmer hang: let go higher, one drops and goes under.
const FLOATS: f32 = 1.50;
/// Where the handlebar turns about its post.
pub(super) const POST: Vec3 = Vec3::new(0.0, 0.70, -0.62);
/// On the sand of the cove, bow to the sea: by the scene's own list nothing solid stands within three metres of her middle, nor before her.
const STANDS: Vec2 = Vec2::new(8.5, -1.5);
/// Left so far away, and out of sight, she is back where she stands.
const LEFT: f32 = 150.0;
/// Her body for what she runs into: where, how thick.
const BODY: [(Vec3, f32); 5] = [
    (Vec3::new(0.0, 0.45, -2.0), 0.28),
    (Vec3::new(0.0, 0.8, 1.7), 0.42),
    (Vec3::new(1.25, 0.25, 0.15), 0.28),
    (Vec3::new(-1.25, 0.25, 0.15), 0.28),
    (Vec3::new(0.0, 1.35, 0.25), 0.30),
];

/// Seconds to get on, and to get off again.
const GETS: [f32; 2] = [2.0, 1.6];
/// One gets on from here, on either side, in her own space; further off than `NEAR` one walks there first, for `PATIENCE` at most.
const FROM: Vec3 = Vec3::new(1.85, 0.0, 0.20);
const NEAR: f32 = 0.45;
const PATIENCE: f32 = 5.0;
/// Still further off than this when patience ends, or where there is no way to walk, one is in the seat at once: no leg is that long.
const STRIDE: f32 = 0.8;
/// Carried further off than this meanwhile, one has nothing to do with her any more.
const GONE: f32 = 6.0;
/// The ankles on her running boards, outside the hull, and on a float on the way there.
const BOARDS: Vec3 = Vec3::new(0.60, 0.49, 0.35);
const FLOAT: Vec3 = Vec3::new(1.25, 0.62, 0.10);

/// How far along something is between two moments of getting on.
fn between_times(from: f32, to: f32, k: f32) -> f32 {
    let t = ((k - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Getting on from where the feet were, all in her own space: `k` 0 on the ground, 1 in the seat. The outer foot goes onto the float, the
/// other onto the near board, the first over the seat to the far one, and one sits down. The eye, both ankles, and how far one sits. The
/// moments were searched for till no leg had to be longer than it is.
fn gets_on(feet: Vec3, k: f32) -> (Vec3, [Vec3; 2], f32) {
    let left = feet.x < 0.0;
    let s = if left { -1.0 } else { 1.0 };
    let over_float = Vec3::new(s * 1.01, 1.62, 0.12);
    let on_board = Vec3::new(s * 0.10, 1.75, -0.02);
    // Over the middle of her before the far foot comes down: with the hips still aside, a short leg is stretched right through her side.
    let down = between_times(0.66, 0.88, k);
    let eye = (feet + Vec3::Y * EYE_HEIGHT).lerp(over_float, between_times(0.01, 0.57, k)).lerp(on_board, between_times(0.41, 0.80, k)).lerp(EYE, down);
    // No foot goes up before the body has: out of deep water, or into it, a boot would stand beside one's face.
    let hips = eye.y - 0.735;
    let step = |from: Vec3, to: Vec3, t: f32, high: f32| {
        // Only on the way up: with her nose up in the air the place where one got on lies far behind and higher than the seat.
        let t = if from.y < to.y { t.min(((hips - 0.20 - from.y) / (to.y - from.y)).max(0.0)) } else { t };
        let foot = from.lerp(to, t) + Vec3::Y * (high * 4.0 * t * (1.0 - t));
        // And none stays further below than a leg is long: out of deep water it hangs under the hips as they rise.
        foot.with_y(foot.y.max((hips - 0.80).min(to.y)))
    };
    let ground = |leg: f32| feet + Vec3::new(leg * 0.10, 0.09, 0.0);
    let [on_float, near, far] = [FLOAT, BOARDS, BOARDS * Vec3::new(-1.0, 1.0, 1.0)].map(|p| p * Vec3::new(s, 1.0, 1.0));
    // It stands on its board a good while before the other leaves the float: never are both in the air.
    let inner = step(ground(s), near, between_times(0.11, 0.52, k), 0.29);
    let t = between_times(0.58, 0.93, k);
    let outer = if t == 0.0 {
        step(ground(-s), on_float, between_times(0.0, 0.14, k), 0.12)
    } else {
        // Over the seat, behind oneself, and down well outside the far board: straight down the shin went through her side.
        let down = far + Vec3::new(-s * 0.30, 0.60, 0.08);
        let up = (Vec3::new(0.0, 1.10, 0.40) * 8.0 - on_float - far - down * 3.0) / 3.0;
        on_float * (1.0 - t).powi(3) + up * (3.0 * t * (1.0 - t).powi(2)) + down * (3.0 * t * t * (1.0 - t)) + far * t.powi(3)
    };
    (eye, if left { [inner, outer] } else { [outer, inner] }, down)
}

#[derive(Component)]
pub(super) struct Skimmer {
    sledge: Sledge,
    home: (Vec3, f32),
    /// Somebody rides her; and has asked to get off.
    ridden: bool,
    leaving: bool,
    /// How far one has got on: 0 on the ground, 1 in the seat. And where the feet were or will be, in the world.
    on: f32,
    feet: Vec3,
    /// Getting off, on the way down.
    down: bool,
    /// Somebody is on the way to where one gets on, for so many seconds.
    comes: Option<f32>,
    /// And began it swimming: with a stone under the feet on the way one is still in the water.
    swam: bool,
    outside: bool,
    shaken: f32,
    puff: f32,
    /// What was asked of her at the last tick, and whether the sea bore her: for her sound.
    goes: Ride,
    afloat: bool,
    /// For how many ticks nothing of her has moved.
    quiet: u32,
}

/// So many ticks after she has come to rest she sleeps: until then the handlebar and the glow of her engine have come to rest too.
const QUIET: u32 = 192;
/// Parked, her weight presses her skids so deep into the sand.
const SINKS: f32 = 0.03;
/// Asleep she still looks every so many ticks whether the ground is where it was, or the sea has come to her.
const LOOKS: u32 = 32;

impl Skimmer {
    /// For her sound: how she goes, what is asked of her, whether the sea bears her, and whether somebody rides her.
    pub(super) fn heard(&self) -> (&Sledge, Ride, bool, bool) {
        (&self.sledge, self.goes, self.afloat, self.ridden)
    }

    /// A tick is over; `was` is how she stood before it.
    fn rests(&mut self, was: &Sledge, wet: bool) {
        let s = &self.sledge;
        let turned = [s.heading - was.heading, s.nose - was.nose, s.roll - was.roll].iter().any(|t| t.abs() > 1e-4);
        let moves = self.ridden || wet || turned || s.power > 0.0 || s.pressed > 0.0 || s.vel.length() > 0.01 || s.pos.distance(was.pos) > 2e-4;
        self.quiet = if moves { 0 } else { self.quiet.saturating_add(1) };
    }
}

/// She is ridden, or not yet at rest, or the middle of the numbers has moved.
fn awake(hers: Query<&Skimmer>, mut shifts: MessageReader<super::origin::Shifted>, mut ticks: Local<u32>) -> bool {
    *ticks = ticks.wrapping_add(1);
    let shifted = shifts.read().count() > 0;
    hers.iter().any(|her| shifted || her.ridden || her.quiet < QUIET || ticks.is_multiple_of(LOOKS))
}

/// Where her engine blows from, and how wide.
pub(super) const MOUTH: Vec3 = Vec3::new(0.0, 0.98, 2.42);
const MOUTH_WIDE: f32 = 0.20;
/// How long a kick in the air is seen at her nozzle, seconds; and from how high it still stirs up what lies under her, metres.
const BURST: f32 = 0.45;
const RING: f32 = 4.0;

/// How hard her engine blows: a glow as she hovers, more with the gas and the faster she goes, most with the burner.
fn blows(gas: f32, burner: bool, pace: f32) -> f32 {
    let (gas, fast) = (gas.clamp(0.0, 1.0), (pace / 38.0).clamp(0.0, 1.0));
    0.45 * fast + gas * (0.20 + 0.20 * fast) + if burner { 0.45 * gas } else { 0.0 }
}

/// How she pushes the water about: from where in her own space, how wide, which way and how hard a second.
/// `right` is her right side in the world.
fn wake(vel: Vec3, right: Vec3, power: f32) -> [(Vec3, f32, Vec3); 5] {
    // Harder than this the little waves of the pool only turn to noise.
    let along = vel.with_y(0.0).clamp_length_max(9.0) * 7.0;
    let out = right.with_y(0.0).normalize_or(Vec3::X) * (3.0 * power + along.length() * 0.35);
    [
        (Vec3::new(0.0, 0.0, -1.6), 0.7, along),
        (Vec3::new(1.25, 0.0, 0.2), 0.5, along + out),
        (Vec3::new(-1.25, 0.0, 0.2), 0.5, along - out),
        // Under her middle it gives way to both sides.
        (Vec3::new(0.5, 0.0, 0.9), 0.6, out),
        (Vec3::new(-0.5, 0.0, 0.9), 0.6, -out),
    ]
}

/// Turns with the way she is steered.
#[derive(Component)]
pub(super) struct Bar;

/// One of the simple shapes she is made of until her model is there.
#[derive(Component)]
pub(super) struct StandIn;

pub struct SkimmerPlugin;

impl Plugin for SkimmerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                launch.run_if(switched_on("skimmer")),
                board.after(super::seats::Choosing).before(Noticing),
                // Before the ship's own view takes V.
                change_view.before(ship::outlook),
                view.after(ship::outlook).before(CameraSystems),
            )
                .in_set(crate::state::Playing),
        )
        .add_systems(PreUpdate, come.after(ship::Tapping).in_set(crate::state::Playing))
        .add_systems(FixedUpdate, ride.after(MoveSystems).in_set(crate::state::Playing).run_if(awake));
    }
}

fn launch(
    mut commands: Commands,
    already: Query<(), With<Skimmer>>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    player: Single<Entity, With<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<Painted>>,
    switches: Res<Switches>,
) {
    let shown = if switches.on("skimmer_model") { Visibility::Hidden } else { Visibility::Inherited };
    // Where the ship is, she is too.
    if area.def.ship.is_none() || !already.is_empty() {
        return;
    }
    let (from, heading) = (Vec3::new(STANDS.x, 60.0, STANDS.y), 0.0);
    let filter = SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT);
    let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, 100.0, true, &filter) else { return };
    let place = from - Vec3::Y * hit.distance;

    let mut paint = |red: f32, green: f32, blue: f32, rough: f32, metal: f32| {
        let base = StandardMaterial { base_color: Color::srgb(red, green, blue), perceptual_roughness: rough, metallic: metal, fog_enabled: false, ..default() };
        paints.add(Painted { base, extension: PaintedLight::new(&area, Kind::Plain) })
    };
    let (cream, ink) = (paint(0.80, 0.77, 0.69, 0.5, 0.0), paint(0.10, 0.17, 0.28, 0.45, 0.0));
    let (brass, dark) = (paint(0.72, 0.52, 0.24, 0.35, 1.0), paint(0.05, 0.05, 0.06, 0.7, 0.0));
    let ball = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("not too many"));
    let rod = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(24));
    let ring = meshes.add(Torus { minor_radius: 0.045, major_radius: 0.40 });
    let lying = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let egg = |x: f32, y: f32, z: f32, wide: f32, high: f32, long: f32| Transform::from_xyz(x, y, z).with_scale(Vec3::new(wide, high, long));
    let bar = |from: Vec3, to: Vec3, thick: f32| Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize())).with_scale(Vec3::new(thick, from.distance(to), thick));

    let her = commands
        .spawn((
            (InArea, Layer::Boats),
            Name::new("Skimmer"),
            Switch::new("skimmer"),
            Skimmer { sledge: Sledge::resting(place, heading), home: (place, heading), ridden: false, leaving: false, on: 0.0, feet: Vec3::ZERO, down: false, comes: None, swam: false, outside: true, shaken: 0.0, puff: 0.0, goes: default(), afloat: false, quiet: 0 },
            Transform::from_translation(place).with_rotation(Quat::from_rotation_y(heading)),
            Visibility::default(),
            RigidBody::Kinematic,
            CustomPositionIntegration,
            TransformInterpolation,
        ))
        .with_children(|on| {
            for (at, size) in [(Vec3::new(0.0, 0.5, -0.1), [0.75, 0.75, 4.4]), (Vec3::new(1.25, 0.25, 0.15), [0.36, 0.32, 2.1]), (Vec3::new(-1.25, 0.25, 0.15), [0.36, 0.32, 2.1]), (Vec3::new(0.0, 0.95, 1.7), [0.8, 0.8, 1.2])] {
                on.spawn((Collider::cuboid(size[0], size[1], size[2]), CollisionLayers::new(BOAT, LayerMask::ALL), Transform::from_translation(at)));
            }
            let mut put = |mesh: &Handle<Mesh>, paint: &Handle<Painted>, at: Transform| {
                // `Alone`, or her hull is drawn together with what stands there for good.
                on.spawn((StandIn, shown, Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), Alone, at));
            };
            // Hull: blue below, cream above, a brass nose.
            put(&ball, &ink, egg(0.0, 0.42, -0.1, 0.40, 0.32, 2.35));
            put(&ball, &cream, egg(0.0, 0.56, -0.1, 0.36, 0.27, 2.25));
            put(&ball, &brass, egg(0.0, 0.47, -2.32, 0.11, 0.11, 0.17));
            put(&ball, &ink, egg(0.0, 0.86, 0.45, 0.20, 0.14, 0.78));
            // The engine behind, with its fin.
            put(&rod, &cream, Transform::from_xyz(0.0, 0.98, 1.85).with_rotation(lying).with_scale(Vec3::new(0.36, 1.0, 0.36)));
            put(&rod, &dark, Transform::from_xyz(0.0, 0.98, 1.80).with_rotation(lying).with_scale(Vec3::new(0.30, 1.22, 0.30)));
            put(&ring, &ink, Transform::from_xyz(0.0, 0.98, 1.34).with_rotation(lying).with_scale(Vec3::new(1.0, 3.4, 1.0)));
            put(&ring, &brass, Transform::from_xyz(0.0, 0.98, 2.34).with_rotation(lying).with_scale(Vec3::new(0.84, 1.0, 0.84)));
            put(&ball, &ink, Transform::from_xyz(0.0, 1.52, 1.95).with_rotation(Quat::from_rotation_x(-0.5)).with_scale(Vec3::new(0.035, 0.38, 0.20)));
            for side in [1.0, -1.0] {
                put(&ball, &cream, egg(1.25 * side, 0.26, 0.15, 0.18, 0.13, 1.10));
                put(&ball, &ink, egg(1.25 * side, 0.21, 0.15, 0.17, 0.12, 1.06));
                put(&ball, &brass, egg(1.25 * side, 0.25, -0.93, 0.05, 0.05, 0.10));
                for z in [-0.35, 0.75] {
                    put(&rod, &cream, bar(Vec3::new(0.24 * side, 0.62, z), Vec3::new(0.80 * side, 0.60, z), 0.055));
                    put(&rod, &cream, bar(Vec3::new(0.78 * side, 0.61, z), Vec3::new(1.22 * side, 0.32, z), 0.050));
                    put(&ball, &cream, egg(0.79 * side, 0.605, z, 0.058, 0.058, 0.058));
                }
                // Skid and running board.
                put(&rod, &dark, bar(Vec3::new(0.30 * side, 0.04, -1.2), Vec3::new(0.30 * side, 0.04, 1.3), 0.03));
                put(&rod, &dark, bar(Vec3::new(0.30 * side, 0.04, -0.8), Vec3::new(0.18 * side, 0.30, -0.8), 0.02));
                put(&rod, &dark, bar(Vec3::new(0.30 * side, 0.04, 0.9), Vec3::new(0.18 * side, 0.30, 0.9), 0.02));
                put(&ball, &dark, egg(0.46 * side, 0.36, 0.05, 0.13, 0.03, 0.45));
            }
            on.spawn((Nozzle { wide: MOUTH_WIDE, ..default() }, Transform::from_translation(MOUTH).with_rotation(Quat::from_rotation_y(std::f32::consts::PI))));
            // The handlebar turns about its post.
            on.spawn((Bar, Transform::from_translation(POST), Visibility::default())).with_children(|bars| {
                for (paint, from, to, thick) in [
                    (&brass, Vec3::ZERO, Vec3::new(0.0, 0.40, 0.16), 0.022),
                    (&brass, Vec3::new(-0.24, 0.41, 0.16), Vec3::new(0.24, 0.41, 0.16), 0.018),
                    (&dark, Vec3::new(-0.42, 0.42, 0.21), Vec3::new(-0.24, 0.41, 0.16), 0.024),
                    (&dark, Vec3::new(0.24, 0.41, 0.16), Vec3::new(0.42, 0.42, 0.21), 0.024),
                ] {
                    bars.spawn((StandIn, shown, Mesh3d(rod.clone()), MeshMaterial3d(paint.clone()), Alone, bar(from, to, thick)));
                }
            });
        })
        .id();
    info!("the skimmer {her} stands at {place:.1?}");
}

fn change_view(mut intent: ResMut<PlayerIntent>, mut hers: Query<&mut Skimmer>) {
    for mut her in &mut hers {
        if her.ridden && std::mem::take(&mut intent.change_view) {
            her.outside ^= true;
        }
    }
}

/// How far this place is from the line from her nose to her engine.
fn from_hull(at: &Transform, place: Vec3) -> f32 {
    let on = at.rotation.inverse() * (place - at.translation);
    on.distance(Vec3::new(0.0, 0.0, on.z.clamp(-1.8, 2.0)))
}

/// Whether one is near enough to get on. Over deep water she hovers two metres above a swimmer's feet, and one gets off beside her further
/// out than `REACH`: for who swims only the way across the water counts, or nobody in the sea would ever get on again.
fn in_reach(at: &Transform, feet: Vec3, swims: bool) -> bool {
    if swims { at.translation.y - feet.y < DIVES && from_hull(at, feet.with_y(at.translation.y)) < SWIMS } else { from_hull(at, feet) < REACH }
}

/// Whether nothing firm is between whoever stands there and her seat: nobody is put on her through a wall. What reaches no higher than the
/// hips one steps over, and she herself is no wall.
fn open_to(space: &SpatialQuery, me: Entity, at: &Transform, feet: Vec3) -> bool {
    clear(space, me, feet + Vec3::Y * CHEST, at.transform_point(Vec3::new(0.0, 1.35, 0.2)))
}

/// Whether E would bring one on to her: from where one stands, or from beside her if the way there is open. Otherwise nobody is told of it.
fn offers(space: &SpatialQuery, me: Entity, at: &Transform, feet: Vec3) -> bool {
    let to = beside(at, feet).with_y(feet.y);
    open_to(space, me, at, feet) || clear(space, me, feet + Vec3::Y * CHEST, to + Vec3::Y * CHEST) && open_to(space, me, at, to)
}

/// So high above the feet is looked for what is between.
const CHEST: f32 = 1.2;

fn clear(space: &SpatialQuery, me: Entity, from: Vec3, to: Vec3) -> bool {
    let Ok((way, far)) = Dir3::new_and_length(to - from) else { return true };
    let firm = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities([me]);
    space.cast_shape(&Collider::sphere(0.12), from, Quat::IDENTITY, way, &ShapeCastConfig::from_max_distance(far), &firm).is_none()
}

/// Where one gets on, on the side one stands on.
fn beside(at: &Transform, feet: Vec3) -> Vec3 {
    let side = if at.compute_affine().inverse().transform_point3(feet).x < 0.0 { -1.0 } else { 1.0 };
    at.transform_point(FROM * Vec3::new(side, 1.0, 1.0))
}

/// Where to go next on the way there, both in her own space: from her bow or stern first out to the side, round the floats.
fn round_her(feet: Vec3) -> Vec3 {
    let (side, end) = (if feet.x < 0.0 { -1.0 } else { 1.0 }, if feet.z < FROM.z { -1.0 } else { 1.0 });
    if (feet.z - FROM.z).abs() > 1.0 && feet.x.abs() < 1.9 { Vec3::new(2.3 * side, 0.0, FROM.z + 1.6 * end) } else { FROM * Vec3::new(side, 1.0, 1.0) }
}

/// Whoever asked from too far off walks to where one gets on. Their own keys come first.
fn come(time: Res<Time>, mut intent: ResMut<PlayerIntent>, player: Single<(&Motion, &MoveMode)>, mut hers: Query<(&mut Skimmer, &Transform)>, mut held: Local<Vec3>) {
    for (mut her, at) in &mut hers {
        let Some(since) = her.comes else { continue };
        let to = beside(at, player.0.feet()) - player.0.feet();
        if *player.1 != MoveMode::Walk || to.length() > GONE || since > PATIENCE + 0.5 || super::seats::thinks_better(&mut held, intent.travel, since) {
            her.comes = None;
            continue;
        }
        her.comes = Some(since + time.delta_secs());
        let feet = player.0.feet();
        let to = (at.transform_point(round_her(at.compute_affine().inverse().transform_point3(feet))) - feet).with_y(0.0);
        let way = Quat::from_rotation_y(-intent.yaw) * (to / 0.25).clamp_length_max(1.0) * 0.5;
        intent.travel = Vec3::new(way.x, 0.0, -way.z);
    }
}

/// E beside her, and E on her.
fn board(
    intent: Res<PlayerIntent>,
    mut claimed: ResMut<Claimed>,
    switches: Res<Switches>,
    player: Single<(Entity, &mut Motion, &mut MoveMode)>,
    mut hands: ResMut<super::loose::Hands>,
    mut hers: Query<(&mut Skimmer, &Transform)>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
    (space, sea, mut commands): (SpatialQuery, Sea, Commands),
) {
    let (me, mut motion, mut mode) = player.into_inner();
    let mut now = None;
    let swims = sea.surface(motion.feet()).is_some_and(|w| w - motion.feet().y > 1.0) && motion.ground.is_none();
    for (mut her, at) in &mut hers {
        if her.ridden {
            // Flown off by oneself, or fetched away.
            if *mode != MoveMode::Ride || !switches.on("skimmer") {
                (her.ridden, her.leaving, her.down) = (false, false, false);
                if *mode == MoveMode::Ride {
                    *mode = MoveMode::Walk;
                }
                continue;
            }
            now = Some("skim_rides");
            her.leaving |= intent.interact && her.on >= 1.0;
            // Gas again, and one stays.
            her.leaving &= intent.travel.z <= 0.0 || her.down;
        } else if *mode == MoveMode::Walk && switches.on("skimmer") && (her.comes.is_some() || in_reach(at, motion.feet(), swims) && offers(&space, me, at, motion.feet())) {
            now = Some("skim_near");
            let asks = intent.interact && !claimed.0;
            let slowly = switches.on("skimmer_mounts");
            let to = beside(at, motion.feet());
            let far = to.with_y(0.0).distance(motion.feet().with_y(0.0));
            // Who swims goes there swimming; who would have to step off a dock gets on from where they are.
            let solid = SpatialQueryFilter::from_mask(MOVABLE | LayerMask::DEFAULT).with_excluded_entities([me]);
            let walks = || swims || motion.ground.is_some() && space.cast_ray(to.with_y(motion.feet().y + 0.6), Dir3::NEG_Y, 1.2, true, &solid).is_some();
            if asks && slowly && far > NEAR && her.comes.is_none() && walks() {
                (her.comes, her.swam) = (Some(0.0), swims);
            } else if asks && her.comes.is_none() || her.comes.is_some_and(|since| far < NEAR * 0.5 || since > PATIENCE) {
                // A wall, a pile or a rock between: nobody is lifted over that on to her. In the water one looks over what stops one.
                let stuck = (swims || her.swam) && far >= STRIDE && her.comes.is_some();
                if stuck || !open_to(&space, me, at, motion.feet()) {
                    her.comes = None;
                    continue;
                }
                (her.ridden, her.leaving, her.down, her.comes) = (true, false, false, None);
                (her.on, her.feet) = (if slowly && far < STRIDE { 0.0 } else { 1.0 }, motion.feet());
                super::loose::lets_go(&mut commands, &mut hands);
                *mode = MoveMode::Ride;
                motion.vel = Vec3::ZERO;
                motion.ground = None;
                ui.write(ToUi::Sound { what: "rung", gain: 0.6, way: [0.0, -1.0, 0.0] });
            }
        }
    }
    claimed.0 |= now.is_some();
    if *told != now {
        *told = now;
        ui.write(ToUi::Ship { state: now });
    }
}

fn ride(
    time: Res<Time>,
    ships: Option<Res<Ships>>,
    intent: Res<PlayerIntent>,
    space: SpatialQuery,
    sea: Sea,
    player: Single<(Entity, &mut Motion, &mut MoveMode), With<Player>>,
    mut hers: Query<(Entity, &mut Skimmer, &mut Transform)>,
    (mut bars, mut nozzles): (Query<&mut Transform, (With<Bar>, Without<Skimmer>)>, Query<(&mut Nozzle, &ChildOf)>),
    mut shifts: MessageReader<super::origin::Shifted>,
    (mut dusts, mut veils, mut foams, mut stirs, mut ui): (MessageWriter<Dust>, MessageWriter<Veil>, MessageWriter<Foam>, MessageWriter<Stir>, MessageWriter<ToUi>),
    switches: Res<Switches>,
) {
    let (me, mut motion, mut mode) = player.into_inner();
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    let dt = time.delta_secs();
    let (_, mut feel) = Ships::if_on(ships.as_deref(), &switches);
    if !switches.on("skimmer_boost") {
        feel.kicks = 0.0;
    }
    let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(LayerMask::DEFAULT);
    for (hull, mut her, mut at) in &mut hers {
        let her = &mut *her;
        her.sledge.pos -= off;
        her.home.0 -= off;
        her.feet -= off;
        let far = |p: Vec3| p.distance(motion.pos) > LEFT;
        if !her.ridden && far(her.sledge.pos) && her.home.0.distance(her.sledge.pos) > 20.0 {
            her.sledge = Sledge::resting(her.home.0, her.home.1);
        }
        let mine = her.ridden && !her.leaving && her.on >= 1.0;
        let go = if mine {
            Ride { gas: intent.travel.z, turn: intent.travel.x, burn: intent.sprint, press: intent.travel.y > 0.5, on: true }
        } else {
            // Brakes first, then the engine goes off.
            Ride { gas: if her.ridden && her.sledge.vel.with_y(0.0).length() > 1.0 { -1.0 } else { 0.0 }, on: her.ridden && her.sledge.vel.with_y(0.0).length() > 4.0, ..default() }
        };
        let (was, mut wet) = (her.sledge, 0);
        let under = her.sledge.springs(dt).map(|p| {
            let from = p + Vec3::Y * 1.3;
            let ground = space.cast_ray(from, Dir3::NEG_Y, 80.0, true, &filter).map_or(p.y - 40.0, |h| from.y - h.distance) - SINKS * (1.0 - her.sledge.power);
            // Floating she lies a hand deep.
            let water = sea.surface(p).map_or(f32::MIN, |w| w - 0.15 * (1.0 - her.sledge.power));
            wet += u32::from(water > ground);
            ground.max(water)
        });
        let afloat = wet >= 2;
        (her.goes, her.afloat) = (go, afloat);
        // As high as the ship may go and no higher.
        if her.sledge.pos.y > super::flight::CEILING - 5.0 {
            feel.kicks = 0.0;
        }
        let landed = her.sledge.step(&feel, go, under, afloat, dt);
        // A kick close over something: what lies there is blown away in a ring.
        let low = her.sledge.pos.y - under.into_iter().fold(f32::MIN, f32::max);
        if her.sledge.since < was.since && low < RING {
            let strong = 1.0 - 0.6 * low / RING;
            let mid = her.sledge.pos.with_y(under.into_iter().sum::<f32>() / 4.0 + 0.06);
            for i in 0..12 {
                let round = |i: f32| Quat::from_rotation_y(i * std::f32::consts::TAU / 12.0) * Vec3::X;
                let (out, next) = (round(i as f32), round(i as f32 + 1.0));
                if afloat {
                    veils.write(Veil { at: mid + out * 1.1, along: (next - out) * 1.1, push: out * 5.0 * strong + Vec3::Y * 1.6 * strong, count: 4 });
                } else {
                    dusts.write(Dust { at: mid + out * 1.1, push: out * 3.2 * strong + Vec3::Y * 0.5, wide: 0.5, puffs: 1 });
                }
            }
            if afloat {
                stirs.write(Stir { at: mid, radius: 1.6, push: Vec3::NEG_Y * 1.2 * strong });
            }
        }

        // What she runs into.
        let mut hard = 0f32;
        let turn = her.sledge.attitude();
        let core = her.sledge.pos + turn * Vec3::Y * 0.8;
        for (place, wide) in BODY {
            let to = her.sledge.pos + turn * place - core;
            let far = to.length() + wide;
            let Ok(way) = Dir3::new(to) else { continue };
            let how = ShapeCastConfig { max_distance: far - 0.15, ignore_origin_penetration: true, ..default() };
            if let Some(hit) = space.cast_shape(&Collider::sphere(0.15), core, Quat::IDENTITY, way, &how, &filter) {
                let deep = far - 0.15 - hit.distance;
                // Ground she can ride over is the springs' affair.
                if deep > 0.0 && hit.normal1.y < 0.65 {
                    hard = hard.max(her.sledge.bump(hit.normal1, deep * 0.35));
                }
            }
        }
        // As far as the ship may go, and no further.
        let out = her.sledge.pos.with_y(0.0);
        if out.length() > FAR_OUT {
            let way = out.normalize();
            let leaves = her.sledge.vel.dot(way).max(0.0);
            her.sledge.vel -= way * (leaves * 3.0 * dt).min(leaves);
            her.sledge.vel -= way * (out.length() - FAR_OUT).min(20.0) * dt;
        }
        her.shaken = (her.shaken * (-6.0 * dt).exp()).max((landed * 0.10 + hard * 0.10).min(1.0));
        // How she touches down is heard for itself (`skimmer_cries.rs`): iron only when her keel strikes hard.
        let down = if switches.on("skimmer_sound") && landed < 6.0 { 0.0 } else { landed * 0.6 };
        if hard.max(down) > 2.0 {
            let loud = (hard.max(down) * 0.07).min(1.0);
            ui.write(ToUi::Happens { what: "clang", loud, off: (her.sledge.pos - motion.pos).to_array(), old: (loud, [0.0, -1.0, 0.0]) });
        }

        // What her springs and her haste stir up.
        her.puff -= dt;
        let pace = her.sledge.vel.with_y(0.0).length();
        // The air she rides on presses a trough into the sea; under way she leaves two waves and white water.
        if afloat && her.sledge.power > 0.1 && her.sledge.aloft < 0.1 {
            for push in wake(her.sledge.vel, turn * Vec3::X, her.sledge.power) {
                let at = her.sledge.pos + turn * push.0;
                stirs.write(Stir { at: at.with_y(under[0]), radius: push.1, push: push.2 * dt });
            }
        }
        // Low over the sea: a fan of fine droplets from under each float, and a line of foam behind it.
        if switches.on("skimmer_spray") {
            let low = afloat && her.sledge.power > 0.1 && her.sledge.aloft < 0.1;
            for (line, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                let [tail, bow] = [0.9, -0.7].map(|z| (her.sledge.pos + turn * Vec3::new(1.25 * side, 0.0, z)).with_y(under[0]));
                let out = (turn * Vec3::X * side).with_y(0.0).normalize_or_zero();
                foams.write(Foam { line, at: tail, out, white: if low { ((pace - 3.0) / 9.0).clamp(0.0, 1.0) } else { 0.0 } });
                if low && pace > 5.0 {
                    let push = her.sledge.vel.with_y(0.0) * 0.45 + out * (0.9 + pace * 0.07) + Vec3::Y * (0.5 + pace * 0.035);
                    veils.write(Veil { at: bow + Vec3::Y * 0.04, along: tail - bow, push, count: if pace > 14.0 { 5 } else { 3 } });
                }
            }
        }
        if her.puff <= 0.0 && !afloat && her.sledge.power > 0.5 && her.sledge.aloft < 0.1 && pace > 5.0 {
            her.puff = 0.07;
            let behind = her.sledge.pos + turn * Vec3::new(0.0, 0.0, 1.6);
            let back = -her.sledge.vel * 0.15 + Vec3::Y * (0.6 + pace * 0.06);
            dusts.write(Dust { at: behind.with_y(under[1] + 0.05), push: back * 0.6, wide: 0.6, puffs: 1 });
        }
        for (mut nozzle, _) in nozzles.iter_mut().filter(|n| n.1.parent() == hull) {
            let push = blows(go.gas, go.burn, her.sledge.vel.length());
            // A kick is there at once, and burns out within half a second.
            let kick = (1.0 - her.sledge.since / BURST).max(0.0);
            let push = (nozzle.push + (push - nozzle.push) * (1.0 - (-6.0 * dt).exp())).max(1.5 * kick);
            // From behind one looks over it: never as far as the eye.
            nozzle.set_if_neq(Nozzle { wide: MOUTH_WIDE * (1.0 + 0.45 * kick), power: her.sledge.power, push, long: 0.25 + 1.15 * push });
        }
        at.translation = her.sledge.pos;
        at.rotation = turn;
        her.rests(&was, wet > 0);
        for mut bar in &mut bars {
            let to = Quat::from_rotation_y(-STEERS * go.turn);
            bar.rotation = bar.rotation.slerp(to, 1.0 - (-10.0 * dt).exp());
        }

        if her.ridden {
            her.on = (her.on + if her.down { -dt / GETS[1] } else { dt / GETS[0] }).clamp(0.0, 1.0);
            let (eye, ..) = gets_on(at.compute_affine().inverse().transform_point3(her.feet), her.on);
            motion.pos = at.transform_point(eye) - Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT);
            motion.vel = Vec3::ZERO;
            if her.down && her.on <= 0.0 {
                (her.ridden, her.leaving, her.down) = (false, false, false);
                *mode = MoveMode::Walk;
                *motion = Motion::standing_at(her.feet + Vec3::Y * 0.03);
            } else if her.leaving && !her.down && her.sledge.power < 0.05 && her.sledge.vel.length() < 1.0 && her.sledge.vel.with_y(0.0).length() < 0.4 {
                // On her left, else on her right: where there is room.
                // Under a tree one gets off under its boughs, not on to them.
                let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(!BOUGH);
                let feet = [-OFF, OFF].into_iter().find_map(|x| {
                    let from = at.transform_point(Vec3::new(x, 0.0, 0.2)) + Vec3::Y * 1.6;
                    let ground = space.cast_ray(from, Dir3::NEG_Y, 6.0, true, &filter).map_or(f32::MIN, |h| from.y - h.distance);
                    // In deep water one swims.
                    let feet = from.with_y(ground.max(sea.surface(from).map_or(f32::MIN, |w| w - FLOATS)));
                    let body = Collider::capsule(0.26, 1.10);
                    (feet.y > f32::MIN && space.shape_intersections(&body, feet + Vec3::Y * (HALF_HEIGHT + 0.12), Quat::IDENTITY, &filter).is_empty()).then_some(feet)
                });
                if let Some(feet) = feet {
                    (her.feet, her.down) = (feet, true);
                    if !switches.on("skimmer_mounts") {
                        her.on = 0.0;
                    }
                }
            }
        }
    }
}

/// The eye behind her stands so much higher, for each metre it is off.
const ABOVE: f32 = 0.20;

/// How much lower than her the view behind her is, metres: in the air she goes up first and it follows, or nobody sees that she flies.
fn falls_behind(was: f32, rises: f32, dt: f32) -> f32 {
    ((was + rises * dt) * (-3.0 * dt).exp()).clamp(-0.9, 0.9)
}

/// How far back from `from` the eye can stand, `want` at most: by the big ship's rule, along the line it really stands on.
fn eye_has(space: &SpatialQuery, filter: &SpatialQueryFilter, from: Vec3, back: Vec3, rises: f32, want: f32) -> f32 {
    let way = back + Vec3::Y * rises;
    let long = way.length().max(0.1);
    super::ship::eye_has(space, filter, from, way, want * long, [0.9, 0.8]) / long
}

/// The view follows her, and comes back to her bow when the mouse rests. V: from behind.
fn view(
    time: Res<Time>,
    mut intent: ResMut<PlayerIntent>,
    mut outlook: ResMut<Outlook>,
    mut cabin: ResMut<Cabin>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Skimmer>)>,
    (space, sea): (SpatialQuery, Sea),
    player: Single<Entity, With<Player>>,
    hers: Query<(&Skimmer, &Transform)>,
    bars: Query<&Transform, (With<Bar>, Without<Skimmer>, Without<PlayerCamera>)>,
    mut was: Local<Option<(f32, f32, f32)>>,
    mut rests: Local<f32>,
    mut kept: Local<(f32, f32, f32)>,
) {
    let Some((her, at)) = hers.iter().find(|h| h.0.ridden) else {
        (*was, *kept) = (None, default());
        return;
    };
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    let s = &her.sledge;
    // With her as she turns; and whoever has not touched the mouse for a while looks ahead.
    let (heading, yaw, pitch) = was.unwrap_or((s.heading, intent.yaw, intent.pitch));
    let moved = between(yaw, intent.yaw).abs() + (intent.pitch - pitch).abs() > 1e-4;
    *rests = if moved { 0.0 } else { *rests + dt };
    intent.yaw += between(heading, s.heading);
    if *rests > 0.8 || was.is_none() {
        let e = 1.0 - (-2.2 * dt).exp();
        intent.yaw += between(intent.yaw, s.heading) * e;
        intent.pitch += (-0.10 - intent.pitch) * e;
    }
    *was = Some((s.heading, intent.yaw, intent.pitch));

    let pace = s.vel.length();
    let fast = (pace / 38.0).clamp(0.0, 1.0);
    // A kick is there at once: the view widens, she runs away from it a little, and it comes after her.
    let kick = (1.0 - s.since / BURST).max(0.0);
    kept.0 += (0.16 * fast * fast + 0.14 * kick - kept.0) * (1.0 - (-if kick > 0.0 { 12.0 } else { 5.0 } * dt).exp());
    kept.2 = falls_behind(kept.2, if s.aloft > 0.0 { s.vel.y } else { 0.0 }, dt);
    let mut want = if her.outside { 5.6 + 2.2 * fast + 1.8 * kick } else { 0.0 };
    // What she flies ahead of the view is part of the line the eye stands on: pulled in close it is all but nothing.
    let rises = if her.outside { ABOVE - kept.2 / want } else { ABOVE };
    if her.outside {
        want = eye_has(&space, &SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT), at.transform_point(EYE), *camera.back(), rises, want);
    }
    kept.1 += (want - kept.1) * (1.0 - (-if want < kept.1 { 10.0 } else { 3.0 } * dt).exp());
    let mut above = kept.1 * rises;
    if her.outside {
        // The sea stops no ball: over it the eye is held by hand.
        let eye = at.transform_point(EYE) + *camera.back() * kept.1 + Vec3::Y * above;
        above += sea.surface(eye).map_or(0.0, |water| (water + 0.4 - eye.y).max(0.0));
    }
    let rough = her.shaken + if her.outside { 0.0 } else { 0.05 * fast * fast };
    *outlook = Outlook {
        behind: if kept.1 < 0.02 { 0.0 } else { kept.1 },
        above,
        // The horizon tips with her, but less than she does.
        lean: s.roll * if her.outside { 0.15 } else { 0.45 },
        shake: Vec3::new((t * 47.0).sin(), (t * 61.0 + 1.0).sin(), (t * 53.0 + 2.0).sin()) * rough * 0.05,
        wide: kept.0,
    };
    // The body sits as in the ship, with the hands at the grips.
    let (eye, feet, sits) = gets_on(at.compute_affine().inverse().transform_point3(her.feet), her.on);
    (cabin.head, cabin.feet, cabin.turned, cabin.sits) = (eye - EYE + PILOT, Some(feet.map(|f| f - EYE + PILOT)), None, sits);
    (cabin.climbs, cabin.slides) = (false, false);
    cabin.frame = Transform::from_translation(at.transform_point(EYE - PILOT)).with_rotation(at.rotation);
    let steered = bars.iter().next().map_or(Quat::IDENTITY, |b| b.rotation);
    let (hands, thumbs) = at_grips(steered);
    (cabin.hands, cabin.thumbs) = (hands.map(|g| g - EYE + PILOT), thumbs);
    cabin.bar = Some(steered.to_euler(EulerRot::YXZ).0);
}

/// Where the hands are with the bar turned so, in her own space, and which way the thumbs lie: it lies crosswise, so knuckles forward
/// and the thumbs towards each other.
fn at_grips(steered: Quat) -> ([Vec3; 2], [Vec3; 2]) {
    (GRIPS.map(|g| POST + steered * (g - POST)), [Vec3::X, Vec3::NEG_X].map(|way| steered * way))
}

/// How deep that point lies in her hull, in metres, or under the top of a running board; less than 0 is outside. Her measures are the
/// rows of `body` in blender/skimmer.py: along her, half wide, crown, chine, keel. The saddle and the tank on top of her are not in it.
#[cfg(test)]
pub(crate) fn inside(p: Vec3) -> f32 {
    const ROWS: [[f32; 5]; 7] = [
        [-1.25, 0.375, 0.70, 0.455, 0.235], [-0.60, 0.43, 0.77, 0.45, 0.20], [0.10, 0.445, 0.785, 0.45, 0.19], [0.80, 0.42, 0.80, 0.465, 0.205],
        [1.45, 0.335, 0.755, 0.49, 0.265], [2.00, 0.205, 0.665, 0.52, 0.36], [2.30, 0.105, 0.60, 0.535, 0.44],
    ];
    let (x, along) = (p.x.abs(), -p.z);
    let board = if (0.40..0.63).contains(&x) && (-0.55..0.51).contains(&along) && p.y > 0.36 { 0.391 - p.y } else { -1.0 };
    let Some(pair) = ROWS.windows(2).find(|r| (r[0][0]..r[1][0]).contains(&along)) else { return board };
    let k = (along - pair[0][0]) / (pair[1][0] - pair[0][0]);
    let [wide, crown, chine, keel] = [1, 2, 3, 4].map(|i| pair[0][i] + (pair[1][i] - pair[0][i]) * k);
    // The topsides are round, by the power the model has; below them it goes in to the keel.
    const SOFT: f32 = 2.0 / 0.78;
    let rest = |share: f32| (1.0 - share.clamp(0.0, 1.0).powf(SOFT)).powf(1.0 / SOFT);
    let hull = if p.y >= chine {
        (wide * rest((p.y - chine) / (crown - chine)) - x).min(chine + (crown - chine) * rest(x / wide) - p.y)
    } else {
        (wide * ((p.y - keel) / (chine - keel)).max(0.0).powf(1.0 / 1.35) - x).min(p.y - keel)
    };
    hull.max(board)
}

/// Getting on from either side, `k` of the way: eye and ankles.
#[cfg(test)]
pub(crate) fn getting_on(left: bool, k: f32, rest: &super::body::Places, eyes: Vec3) -> super::gait::Pose {
    let (eye, feet, sits) = gets_on(FROM * Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0), k);
    let plan = super::postures::aboard(Transform::IDENTITY, feet, [None; 2], 0.3, eye).at_the_bar(0.0, sits, true, eye, rest, eyes).astride(sits);
    super::postures::lay(&plan, eye, (0.0, -0.1), rest, eyes)
}

/// Somebody with these bones on her, the bar turned by this share of all it can, seen from outside or not: how they hold themselves, and
/// where the grips are.
#[cfg(test)]
pub(crate) fn rider(share: f32, whole: bool, rest: &super::body::Places, eyes: Vec3) -> (super::gait::Pose, [Vec3; 2]) {
    let steer = share * STEERS;
    let (hands, thumbs) = at_grips(Quat::from_rotation_y(steer));
    let feet = [-1.0, 1.0].map(|s| BOARDS * Vec3::new(s, 1.0, 1.0));
    let mut plan = super::postures::aboard(Transform::IDENTITY, feet, hands.map(Some), 0.3, EYE).at_the_bar(steer, 1.0, whole, EYE, rest, eyes).astride(1.0);
    plan.handles = [0, 1].map(|i| Some((hands[i], thumbs[i])));
    (super::postures::lay(&plan, EYE, (0.0, -0.1), rest, eyes), hands)
}

#[cfg(test)]
mod tests {
    use super::super::skim::SPRINGS;
    use super::*;

    /// Claude-7's second: out of deep water the foot left behind hung over a metre below the hips.
    #[test]
    fn no_leg_grows_longer_out_of_deep_water() {
        for (x, deep) in [(1.85, 0.0), (1.85, 0.5), (2.4, 1.6), (2.4, 2.5), (2.4, 3.3)] {
            let all: Vec<_> = (0..=500).map(|i| gets_on(Vec3::new(x, -deep, 0.2), i as f32 / 500.0)).collect();
            for (eye, feet, _) in &all {
                let hips = *eye - Vec3::Y * 0.735;
                assert!(feet.iter().all(|f| f.distance(hips) < 0.86), "{deep}: {feet:?} from {hips}");
            }
            assert!(all.windows(2).all(|two| (0..2).all(|i| two[0].1[i].distance(two[1].1[i]) < 0.08)), "{deep}: a leap");
        }
    }

    /// Claude-7's find: after five seconds of walking against a wall one sat on her behind it.
    #[test]
    fn nobody_is_put_on_her_through_a_wall() {
        use crate::player::motion::tests::{block, world};
        use bevy::ecs::system::RunSystemOnce;
        let at = Transform::from_xyz(0.0, 0.3, 0.0);
        let asks = |solid: Option<(Collider, Transform)>, feet: Vec3| {
            let mut app = world(solid);
            (0..3).for_each(|_| app.update());
            app.world_mut().run_system_once(move |space: SpatialQuery| open_to(&space, Entity::PLACEHOLDER, &at, feet)).unwrap()
        };
        for side in [-1.0, 1.0] {
            let feet = Vec3::new(1.85 * side, 0.0, 0.2);
            let between = |high: f32| Some(block(Vec3::new(0.2, high, 4.0), Vec3::new(1.5 * side, high * 0.5, 0.0)));
            assert!(asks(None, feet), "in the open");
            assert!(!asks(between(2.5), feet), "a wall");
            assert!(asks(between(0.8), feet), "a rail one steps over");
            assert!(asks(Some(block(Vec3::new(0.2, 2.5, 4.0), Vec3::new(3.0 * side, 1.25, 0.0))), feet), "a wall behind one");
        }
    }

    /// The owner wants no key shown that does nothing.
    #[test]
    fn no_key_is_offered_where_a_wall_is_between() {
        use crate::player::motion::tests::{block, world};
        use bevy::ecs::system::RunSystemOnce;
        let at = Transform::from_xyz(0.0, 0.3, 0.0);
        let offered = |solid: Option<(Collider, Transform)>, feet: Vec3| {
            let mut app = world(solid);
            (0..3).for_each(|_| app.update());
            app.world_mut().run_system_once(move |space: SpatialQuery| (open_to(&space, Entity::PLACEHOLDER, &at, feet), offers(&space, Entity::PLACEHOLDER, &at, feet))).unwrap()
        };
        for side in [-1.0, 1.0] {
            let (beside, ahead) = (Vec3::new(1.85 * side, 0.0, 0.2), Vec3::new(1.6 * side, 0.0, -2.2));
            assert!(offered(None, beside).1 && offered(None, ahead).1, "in the open");
            assert!(!offered(Some(block(Vec3::new(0.2, 2.5, 8.0), Vec3::new(1.5 * side, 1.25, 0.0))), beside).1, "a wall");
            // A post straight between, but beside her the way is open.
            let post = Some(block(Vec3::new(0.3, 2.5, 0.3), Vec3::new(0.9 * side, 1.25, -1.15)));
            assert_eq!(offered(post, ahead), (false, true), "round a post");
        }
    }

    /// Filmed on 2 January: for as long as she flew one leg lay back along the seat, towards where one had got on.
    #[test]
    fn seated_both_feet_stay_on_the_boards_wherever_one_got_on() {
        for side in [-1.0, 1.0] {
            for from in [Vec3::new(1.85, 0.0, 0.2), Vec3::new(3.0, 14.0, 80.0), Vec3::new(40.0, -9.0, -60.0), Vec3::new(2.0, 0.49, 30.0)] {
                let (eye, feet, sits) = gets_on(from * Vec3::new(side, 1.0, 1.0), 1.0);
                assert!(eye.distance(EYE) < 1e-3 && sits == 1.0);
                for (foot, s) in feet.iter().zip([-1.0, 1.0]) {
                    assert!(foot.distance(BOARDS * Vec3::new(s, 1.0, 1.0)) < 1e-2, "{side} {from}: {foot}");
                }
            }
        }
    }

    /// Bevy looks at what a system asks for only when it first runs: twice the same thing stops the game there.
    #[test]
    fn what_the_systems_ask_for_does_not_clash() {
        fn starts<M>(system: impl IntoSystem<(), (), M>) {
            IntoSystem::into_system(system).initialize(&mut World::new());
        }
        starts(launch);
        starts(board);
        starts(ride);
        starts(view);
        starts(change_view);
    }

    #[test]
    fn her_engine_blows_harder_the_faster_she_goes() {
        assert_eq!(blows(0.0, false, 0.0), 0.0);
        let faster: Vec<f32> = [0.0, 8.0, 16.0, 25.0].map(|v| blows(1.0, false, v)).to_vec();
        assert!(faster.windows(2).all(|w| w[0] < w[1]) && faster[3] < blows(1.0, true, 25.0), "{faster:?}");
        assert!(blows(-1.0, true, 10.0) < blows(1.0, false, 10.0));
    }

    #[test]
    fn she_parts_the_water_evenly_and_never_too_hard() {
        for vel in [Vec3::ZERO, Vec3::NEG_Z * 4.0, Vec3::NEG_Z * 38.0] {
            let pushes = wake(vel, Vec3::X, 1.0);
            let sum: Vec3 = pushes.iter().map(|p| p.2).sum();
            assert!(sum.x.abs() < 1e-3 && pushes.iter().all(|p| p.2.length() < 95.0), "{vel}: {pushes:?}");
        }
        // White water comes from 4.5 on (`ripples.rs`): none where she only hovers, much under way.
        assert!(wake(Vec3::ZERO, Vec3::X, 1.0).iter().all(|p| p.2.length() < 4.5));
        assert!(wake(Vec3::NEG_Z * 12.0, Vec3::X, 1.0).iter().all(|p| p.2.length() > 4.5));
    }

    /// From wherever one gets on: no leg is longer than a leg, nothing jumps, and it ends in the seat with both feet on the boards.
    #[test]
    fn one_gets_on_with_legs_as_long_as_they_are() {
        for feet in [Vec3::new(-1.9, -0.1, 0.2), Vec3::new(1.75, -0.1, -0.1), Vec3::new(-2.1, -0.05, 0.4), Vec3::new(1.85, 0.0, 0.2)] {
            let mut last = gets_on(feet, 0.0);
            assert!(last.0.distance(feet + Vec3::Y * EYE_HEIGHT) < 1e-4);
            for i in 0..=120 {
                let now = gets_on(feet, i as f32 / 120.0);
                let hips = now.0 + Vec3::new(0.0, -0.735, 0.08);
                for leg in 0..2 {
                    let hip = hips + Vec3::X * 0.09 * if leg == 0 { -1.0 } else { 1.0 };
                    assert!(hip.distance(now.1[leg]) < 0.90, "leg {leg} from {feet} at {i}: {:.2} m", hip.distance(now.1[leg]));
                    assert!(now.1[leg].distance(last.1[leg]) < 0.12, "foot {leg} jumps at {i}");
                }
                assert!(now.0.distance(last.0) * 60.0 < 2.2, "too fast at {i}");
                // One foot always stands: on the ground, the float or a board.
                let holds = [FLOAT, FLOAT * Vec3::new(-1.0, 1.0, 1.0), BOARDS, BOARDS * Vec3::new(-1.0, 1.0, 1.0)];
                let stands = |foot: Vec3| holds.iter().any(|h| h.distance(foot) < 0.02) || foot.y < feet.y + 0.11;
                assert!(now.1.iter().any(|foot| stands(*foot)), "both feet in the air at {i} from {feet}");
                last = now;
            }
            assert!(last.0.distance(EYE) < 1e-4 && last.2 == 1.0);
            assert!(last.1[0].distance(BOARDS * Vec3::new(-1.0, 1.0, 1.0)) < 1e-4 && last.1[1].distance(BOARDS) < 1e-4, "{:?}", last.1);
        }
    }

    /// Out of water so deep that one swims, and back into it.
    #[test]
    fn no_boot_goes_up_to_the_face() {
        for deep in [0.0, -0.5, -1.0, -1.6] {
            for i in 0..=120 {
                let (eye, feet, _) = gets_on(Vec3::new(-1.9, deep, 0.2), i as f32 / 120.0);
                let over = feet.map(|f| f.y - (eye.y - 0.735));
                // Later one leg swings over the seat.
                assert!(i > 68 || over.iter().all(|o| *o < 0.0), "{deep} m at {i}: {over:?}");
            }
        }
    }

    #[test]
    fn the_view_comes_after_her_and_catches_up() {
        // Up at 6 m/s and down again, as a hop and the boost go: seen, but never lost, and level again soon after.
        let (mut low, mut most) = (0.0, 0f32);
        for i in 0..240 {
            let t = i as f32 / 60.0;
            low = falls_behind(low, if t < 0.84 { 6.0 - 14.3 * t } else { 0.0 }, 1.0 / 60.0);
            most = most.max(low);
            assert!(low.abs() <= 0.9);
        }
        assert!(most > 0.4 && low.abs() < 0.01, "{most} {low}");
    }

    /// Whoever got off over deep water never got on again: she hung too high over them, and they were let off out of reach (2 January).
    #[test]
    fn a_swimmer_gets_on_again_from_both_sides_and_in_waves() {
        for (side, wave, lean) in [-1.0, 1.0].into_iter().flat_map(|s| [-0.4, 0.0, 0.4].into_iter().flat_map(move |w| [-0.15, 0.0, 0.15].map(|l| (s, w, l)))) {
            // She hovers 0.9 m over the water; the swimmer's feet go up and down with their own wave, and the sea carries them off a little.
            let at = Transform::from_xyz(40.0, 0.9, -30.0).with_rotation(Quat::from_rotation_y(0.7) * Quat::from_rotation_z(lean));
            let feet = at.transform_point(Vec3::new(side * (OFF + 0.3), 0.0, 0.2)).with_y(wave - FLOATS);
            assert!(in_reach(&at, feet, true), "side {side}, wave {wave}, lean {lean}");
            assert!(!in_reach(&at, feet - Vec3::Y * 6.0, true), "not from the bottom of the sea");
            assert!(!in_reach(&at, feet, false), "who stands that far below her does not reach her");
        }
    }

    /// From bow and stern one comes to where one gets on, and through neither hull nor floats.
    #[test]
    fn one_goes_round_her() {
        for feet in [Vec3::new(0.1, 0.0, -3.4), Vec3::new(-0.2, 0.0, 3.6), Vec3::new(1.0, 0.0, -2.6), Vec3::new(-2.2, 0.0, 1.9), Vec3::new(2.4, 0.0, 0.2)] {
            let (mut at, mut steps) = (feet, 0);
            while at.distance(FROM * Vec3::new(feet.x.signum(), 1.0, 1.0)) > NEAR * 0.5 {
                at += (round_her(at) - at).clamp_length_max(0.04);
                let (x, z) = (at.x.abs(), at.z);
                assert!(!(x < 0.45 + 0.28 && (-2.2..2.4).contains(&z)), "through her hull at {at} from {feet}");
                assert!(!(x < 1.53 + 0.10 && (-0.9..1.2).contains(&z)), "through a float at {at} from {feet}");
                steps += 1;
                assert!(steps < 200, "never there from {feet}: {at}");
            }
        }
    }

    fn her(sledge: Sledge) -> Skimmer {
        Skimmer { sledge, home: (Vec3::ZERO, 0.0), ridden: false, leaving: false, on: 0.0, feet: Vec3::ZERO, down: false, comes: None, swam: false, outside: true, shaken: 0.0, puff: 0.0, goes: default(), afloat: false, quiet: 0 }
    }

    /// Set down a hand too high, on the level and on a slope: some seconds later she sleeps.
    #[test]
    fn left_alone_she_comes_to_rest() {
        let dt = 1.0 / 64.0;
        for slope in [0.0, 0.08, 0.25] {
            let mut her = her(Sledge::resting(Vec3::Y * 0.2, 0.7));
            for _ in 0..64 * 12 {
                let was = her.sledge;
                let under = was.springs(dt).map(|p| p.x * slope);
                her.sledge.step(&crate::world::skim::Feel::default(), Ride::default(), under, false, dt);
                her.rests(&was, false);
            }
            assert!(her.quiet >= QUIET, "slope {slope}: {} ticks quiet, {:?}", her.quiet, her.sledge);
            let was = her.sledge;
            her.rests(&was, true);
            assert_eq!(her.quiet, 0, "in the water she bobs");
        }
    }

    #[test]
    fn asleep_she_wakes_when_she_must() {
        #[derive(Resource, Default)]
        struct Ran(u32);
        let mut app = App::new();
        app.add_message::<super::super::origin::Shifted>().init_resource::<Ran>().add_systems(Update, (|mut ran: ResMut<Ran>| ran.0 += 1).run_if(awake));
        let ran = |app: &mut App, ticks: u32| {
            app.world_mut().resource_mut::<Ran>().0 = 0;
            (0..ticks).for_each(|_| app.update());
            app.world().resource::<Ran>().0
        };
        assert_eq!(ran(&mut app, 100), 0, "there is no Skimmer");
        let it = app.world_mut().spawn(her(Sledge::resting(Vec3::ZERO, 0.0))).id();
        assert_eq!(ran(&mut app, 10), 10, "not yet at rest");
        app.world_mut().get_mut::<Skimmer>(it).unwrap().quiet = QUIET;
        assert_eq!(ran(&mut app, 2 * LOOKS), 2, "she looks now and then");
        // Right after a look there is none for a while: what wakes her now is the message, and the rider.
        while ran(&mut app, 1) == 0 {}
        app.world_mut().write_message(super::super::origin::Shifted(Vec3::X));
        assert_eq!(ran(&mut app, 4), 1);
        app.world_mut().get_mut::<Skimmer>(it).unwrap().ridden = true;
        assert_eq!(ran(&mut app, 4), 4);
    }

    #[test]
    fn her_springs_lie_under_her_body() {
        for s in SPRINGS {
            assert!(BODY.iter().any(|(b, _)| (b.xz() - s.xz()).length() < 0.6), "{s}");
        }
    }
}
