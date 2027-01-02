//! The Petrel: a ship to climb into, fly, and land. How she moves is in
//! `flight.rs`; this is everything round it: getting in and out, what is
//! underneath, what turns and folds, and what she blows about.
//!
//! She is a model of her own, `assets/things/petrel.glb` from
//! `blender/petrel.py`, put wherever `ship` in an area's `area.json` says. She
//! is put together here piece by piece and not as a scene: when a scene
//! arrives, the sea, the ground and the lamps all take it for the area.

use avian3d::prelude::*;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::boat::BOAT;
use super::grove::Growing;
use super::felling;
use super::timber::{self, Timber};
use super::day::Now;
use super::ships::Ships;
use super::flight::{Craft, EDGE, FASTEST, Felt, Footing, Helm, Rest};
use super::lights::SHADOW_ONLY;
use super::loose::Hands;
use super::painted::{Kind, Painted, PaintedLight};
use super::ship_shape;
use super::{ship_arm, ship_wreck};
use super::wreck::{self, Stage, Wreck};
use super::water::Sea;
use super::{Blow, Bubbles, By, Dust, Splash, Spray, Stir, pseudo_rand};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::dev::{DevList, Tool};
use crate::feel::Feel;
use crate::interaction::{Claimed, Noticing};
use crate::messages::{ToGame, ToUi};
use crate::player::motion::{BODY_HEIGHT, BODY_RADIUS, HALF_HEIGHT, MOVABLE, Motion};
use crate::player::{Camp, CameraSystems, EYE_HEIGHT, IntentSystems, MoveMode, MoveSystems, Outlook, Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::Switches;

const MODEL: &str = "things/petrel.glb";

/// Her own space: bow along -z, y up from the waterline.
/// Feet of the three legs, when they are out.
const FEET: [Vec3; 3] = [Vec3::new(0.0, -1.05, -2.72), Vec3::new(1.42, -1.05, 1.12), Vec3::new(-1.42, -1.05, 1.12)];
/// The lowest part of her with the legs in.
const KEEL: f32 = 0.52;
pub(super) const PILOT: Vec3 = Vec3::new(0.0, 1.54, -0.84);
/// Where the pilot's eye goes on the way in: beside the ladder, up it, over the rim, down.
const WAY_IN: [Vec3; 5] = [
    Vec3::new(-2.10, EYE_HEIGHT - 1.05, -1.45),
    // As near the ladder as the arms are long, or the hands hold nothing.
    Vec3::new(-1.50, 1.25, -1.45),
    // Off the ladder before one stands upright above it: from there on the hands would hold nothing.
    Vec3::new(-1.134, 2.069, -1.133),
    // Astride the rim, and upright till both legs are in; behind the hoop of her screen, or one goes through it.
    Vec3::new(-0.553, 1.904, -1.215),
    PILOT,
];
/// When, in seconds, it is at each.
const WHEN: [f32; 5] = [0.0, 0.70, 1.15, 1.918, 2.701];
/// From when on the hands and feet are no longer on the ladder.
const OFF_LADDER: f32 = WHEN[2] + 0.05;
/// She obeys whoever sits in her, before the last of settling down.
const FLIES: f32 = WHEN[4] - 0.15;
/// And from when on, with both feet on her floor, one sits down.
const SITS_FROM: f32 = 2.15;
/// Where the ankles are on the ladder then, left and right, and where the right foot first stands on her floor.
const ON_TOP: [Vec3; 2] = [Vec3::new(-1.342, 0.632, -1.55), Vec3::new(-1.353, 0.566, -1.35)];
const INSIDE: Vec3 = Vec3::new(-0.30, 0.46, -1.16);
/// Where the ankles of the pilot are, the right one; the left one is the other side of her middle.
pub(super) const PEDALS: Vec3 = Vec3::new(0.17, 0.46, -1.36);
/// Her model has the stick between the pedals, two hands further off than an arm is long: so it stands that much nearer to the seat, and
/// that much taller, and comes up between the knees. Any lower, and the sleeve of stout people lies in the thigh as she is turned hard.
const STICK: (f32, f32) = (0.20, 1.70);
/// Where a fist closes round it, in its own space.
const ON_STICK: Vec3 = Vec3::new(0.0, 0.41, 0.065);

fn stick_stands(built: Transform) -> Transform {
    Transform { translation: built.translation + Vec3::Z * STICK.0, scale: built.scale * Vec3::new(1.0, STICK.1, 1.0), ..built }
}

/// How it leans with the gas so far ahead, the turn, and her nose so far up. Pulled it comes only half as far: there is somebody's belly.
fn stick_leans(ahead: f32, turn: f32, nose: f32) -> Quat {
    Quat::from_euler(EulerRot::XZY, if ahead < 0.0 { -0.10 } else { -0.20 } * ahead + 0.10 * nose, 0.22 * turn, 0.0)
}

/// Somebody with these bones in her seat, the stick leaning so; and its foot, its top and the fist round it.
#[cfg(test)]
pub(crate) fn pilot([ahead, turn, nose]: [f32; 3], rest: &super::body::Places, eyes: Vec3) -> (super::gait::Pose, [Vec3; 3]) {
    let stick = stick_stands(Transform::from_xyz(0.0, 0.36, -1.42)).with_rotation(stick_leans(ahead, turn, nose));
    let hands = [Vec3::new(-0.55, 0.87, -1.18), stick.transform_point(ON_STICK)];
    let feet = [-1.0, 1.0].map(|s| PEDALS * Vec3::new(s, 1.0, 1.0));
    let wrists = hands.map(|h| Some(h + Vec3::new(0.0, 0.03, 0.085)));
    let mut plan = super::postures::aboard(Transform::IDENTITY, feet, wrists, 0.3, PILOT).round_the_stick(1.0);
    plan.handles = hands.map(|h| Some((h, Vec3::Y)));
    (super::postures::lay(&plan, PILOT, (0.0, 0.0), rest, eyes), [stick.translation, stick.transform_point(Vec3::new(0.0, 0.47, 0.065)), hands[1]])
}

/// The tube of her screen's hoop where a hand closes round it, from the wrist of `ON_RIM`, and which way the tube goes up there:
/// measured at `Ship_Screen` in petrel.glb. Seen from the ladder's side.
pub(super) const HOOP: [Vec3; 2] = [Vec3::new(0.03, -0.04, -0.08), Vec3::new(0.535, 0.845, 0.0)];
/// Where the wrists are meanwhile, left and right of whoever comes up the ladder: at the hoop of her screen, and on the rim.
const ON_RIM: [Vec3; 2] = [Vec3::new(-0.64, 1.47, -1.46), Vec3::new(-0.68, 1.25, -0.98)];
/// So high the ankles go over her rim, which is 1.14 m up and 0.68 m from her middle.
const OVER_RIM: f32 = 1.36;

/// Over the rim, all in her own space: the right leg first and down to the floor, then the left one, and as one sits down the right foot goes
/// on to where it belongs. Both ankles, and how far one has turned from the ladder to her bow. The moments were searched for till no leg
/// was longer than it is, no foot went through the rim or past the chest, and one foot always stood.
fn steps_in(at: f32) -> ([Vec3; 2], f32) {
    let t = |from: f32, to: f32| {
        let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let over = |from: Vec3, z: f32, to: Vec3, t: f32| {
        let bend = Vec3::new(-0.68, OVER_RIM, z) * 2.0 - (from + to) * 0.5;
        from * (1.0 - t).powi(2) + bend * (2.0 * t * (1.0 - t)) + to * t * t
    };
    let left = over(ON_TOP[0], -1.42, PEDALS * Vec3::new(-1.0, 1.0, 1.0), t(1.704, 2.218));
    let on = t(2.283, 2.620);
    let right = if on == 0.0 { over(ON_TOP[1], -1.28, INSIDE, t(1.205, 1.734)) } else { INSIDE.lerp(PEDALS, on) + Vec3::Y * (0.40 * on * (1.0 - on)) };
    ([left, right], t(OFF_LADDER, 2.09))
}
/// Out over her wing, where the water is too deep beside her or the rocks too near: the eye after `PILOT`, backwards like `WAY_IN`. One
/// gets up, sets the left foot on the rim, the right one on the root of the wing, and both come to stand where the eye ends.
const OVER_WING: [Vec3; 3] = [Vec3::new(-1.133, 2.767, -0.339), Vec3::new(-1.027, 2.611, -0.772), Vec3::new(-0.308, 2.006, -1.125)];
/// Where `ashore` looks for the top of the wing, and how high the ankles are on it there.
const ON_WING: Vec3 = Vec3::new(-1.8, 1.70, 0.75);
/// The ankles meanwhile, left and right, and how far one has turned from her bow to the left. `at` runs as in `steps_in`, and the moments
/// were searched for in the same way.
fn steps_over_wing(at: f32) -> ([Vec3; 2], f32) {
    const TURNS: f32 = 2.3;
    let gone = WHEN[4] - at;
    let t = |from: f32, to: f32| {
        let t = ((gone - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let over = |from: Vec3, high: f32, to: Vec3, t: f32| {
        let bend = ((from + to) * 0.5).with_y(2.0 * high - (from.y + to.y) * 0.5);
        from * (1.0 - t).powi(2) + bend * (2.0 * t * (1.0 - t)) + to * t * t
    };
    let apart = Quat::from_rotation_y(TURNS) * Vec3::X * 0.10;
    let (rim, root) = (Vec3::new(-0.70, 1.25, -1.052), Vec3::new(-1.086, 1.64, 0.056));
    let left = if gone < 1.004 { over(PEDALS * Vec3::new(-1.0, 1.0, 1.0), 1.38, rim, t(0.589, 1.004)) } else { over(rim, 1.95, ON_WING - apart, t(1.747, 2.352)) };
    let up = t(0.08, 0.42);
    let right = match gone {
        g if g < 0.883 => PEDALS.lerp(INSIDE, up) + Vec3::Y * (0.40 * up * (1.0 - up)),
        g if g < 2.352 => over(INSIDE, 1.78, root, t(0.883, 1.75)),
        _ => over(root, 1.80, ON_WING + apart, t(2.352, 2.66)),
    };
    ([left, right], TURNS * t(0.25, 1.55))
}
/// How near the foot of the ladder counts as at it.
const REACH: f32 = 1.7;
/// How wide she is all round, for things in the way: a ball goes from her middle to each place and so far beyond it. Place, how far
/// beyond, and the ball. Laid out against the corners of her model: bow, flanks, belly, fin, hood; then on each side the pod's front,
/// back and outside, the tip of the tailplane, and the hull before and behind the wing. What she feels falls 5 cm short of her as a rule.
const BODY: [(Vec3, f32, f32); 19] = [
    (Vec3::new(0.00, 0.40, -3.65), 0.55, 0.45),
    (Vec3::new(0.00, 0.35, -1.80), 1.05, 0.45),
    (Vec3::new(0.00, 0.40, 0.60), 1.10, 0.45),
    (Vec3::new(0.00, 0.95, 3.60), 0.50, 0.40),
    (Vec3::new(0.00, 2.10, 3.40), 0.45, 0.22),
    (Vec3::new(0.00, 1.55, -0.90), 0.55, 0.45),
    (Vec3::new(0.00, 0.00, -0.60), 0.50, 0.45),
    (Vec3::new(2.75, 1.60, -0.15), 0.50, 0.40),
    (Vec3::new(2.75, 1.30, 1.60), 0.50, 0.40),
    (Vec3::new(2.93, 1.44, 0.72), 0.55, 0.40),
    (Vec3::new(1.30, 1.12, 3.75), 0.30, 0.22),
    (Vec3::new(0.80, 0.55, -2.40), 0.25, 0.40),
    (Vec3::new(0.80, 0.50, 1.40), 0.30, 0.40),
    (Vec3::new(-2.75, 1.60, -0.15), 0.50, 0.40),
    (Vec3::new(-2.75, 1.30, 1.60), 0.50, 0.40),
    (Vec3::new(-2.93, 1.44, 0.72), 0.55, 0.40),
    (Vec3::new(-1.30, 1.12, 3.75), 0.30, 0.22),
    (Vec3::new(-0.80, 0.55, -2.40), 0.25, 0.40),
    (Vec3::new(-0.80, 0.50, 1.40), 0.30, 0.40),
];
/// How far out from the middle of the island the wind turns her back.
pub(super) const FAR_OUT: f32 = 400.0;
/// Middle of each pod.
const POD: Vec3 = Vec3::new(2.93, 1.44, 0.72);

#[derive(Component)]
pub struct Ship {
    pub(super) craft: Craft,
    home: (Vec3, f32),
    /// As she stood when the place was loaded: there she stands again after the worst.
    pub(super) stands: Craft,
    pub(super) wreck: Wreck,
    /// Knocks of this tick, metres a second and on which side, for `ship_wreck.rs`.
    pub(super) hurts: Vec<(f32, Vec3)>,
    /// 0 shut, 1 slid right back.
    hood: f32,
    /// How far under her the ground or the sea is.
    high: f32,
    steep: f32,
    /// Is there footing at the bottom of the ladder?
    ashore: Option<Vec3>,
    drops: f32,
    pub(super) shaken: f32,
    /// Caught among trees, and whether they give way to her just now.
    wedged: timber::Wedged,
    gives: bool,
    /// Metres of water over her, and seconds that water still runs off her.
    deep: f32,
    wet: f32,
}

impl Ship {
    /// For the Dev page: one stage worse, the end at once, or whole again.
    pub fn worse(&mut self) {
        self.wreck.worse();
    }

    pub fn blow_up(&mut self) {
        self.wreck.end();
    }

    pub fn mend(&mut self) {
        self.wreck.mend();
    }

    /// How well her lamps are fed just now, 0 to 1.
    pub fn current(&self, seconds: f32) -> f32 {
        self.wreck.current(seconds)
    }

    /// How she moves, for `ship_lights.rs` and the walks in `autotest.rs`.
    pub fn craft(&self) -> &Craft {
        &self.craft
    }

    /// How dark the water over her makes it, 0 to 1: her lamp minds it as it minds the night.
    pub fn gloom(&self) -> f32 {
        smooth((self.deep - 1.5) / 5.0)
    }

    /// How high her feet are.
    pub fn feet(&self) -> f32 {
        self.craft.pos.y + FEET[0].y
    }

    /// The ground under her rose or sank: `tiles/brush.rs`.
    pub fn lift(&mut self, by: f32) {
        self.craft.pos.y += by;
    }

    /// Put down somewhere for a picture: x, y, z and where her bow points. In water she floats, on land she stands.
    pub fn park(&mut self, [x, y, z, heading]: [f32; 4]) {
        self.craft = Craft::resting(Vec3::new(x, y, z), heading.to_radians());
    }
}

/// Something of hers that moves.
#[derive(Component, Clone, Copy, PartialEq)]
enum Moving {
    Pod(f32),
    Leg,
    Hood,
    Ladder,
    Stick,
    Lever,
    Needle(u8),
}

#[derive(Component)]
struct Built(Transform);

/// The paint of her engines' throats.
#[derive(Component)]
struct Throat(Handle<Painted>);

/// What the lamp under her dash shines on, lit already in Blender
/// (`panel_light` in petrel.py) and laid over the dark cockpit.
#[derive(Component, Clone)]
struct Dusk(Handle<StandardMaterial>, LinearRgba);

/// How bright that is at night. The world outside stays the brightest thing.
const PANEL: f32 = 0.50;

/// Her small things are drawn from this near only, and beyond the second she is
/// a plainer copy of herself: `Ship_Inside` and `Ship_Plain_..` in petrel.py.
const SMALL_THINGS: f32 = 13.0;
const PLAINER: f32 = 35.0;
/// What is drawn stays so for this much longer, or parts would flicker in the
/// eye that follows her: at full speed it hangs back about 13 m.
const SLACK: f32 = 1.5;

/// Drawn from this near to this far. Not the engine's `VisibilityRange`: that
/// needs shaders of its own, and they are waited for.
#[derive(Component, Clone, Copy)]
struct Seen(f32, f32);

/// Getting in or out. `at` runs along `WHEN`, one way or the other.
#[derive(Resource, Default)]
pub(super) struct Aboard {
    ship: Option<Entity>,
    at: f32,
    leaving: bool,
    /// Where the eye was when E was pressed.
    from: Vec3,
    /// Where to stand afterwards.
    to: Vec3,
    rungs: u32,
    /// Seen from behind her, not from the seat.
    outside: bool,
    /// A barrel roll that was asked for: -1 left, 1 right.
    roll: f32,
    /// How far A and D have turned her since the first of two taps, and whether the key of the second is still down.
    swung: f32,
    held: bool,
}

/// What somebody in the ship has their hands and feet on, for `body.rs`.
#[derive(Resource, Default)]
pub(super) struct Cabin {
    pub frame: Transform,
    /// On the ladder, and not yet over the rim.
    pub climbs: bool,
    /// Down in the seat, 0 to 1: before that one stands, and the lever and the stick are where the thighs are.
    pub sits: f32,
    /// The pilot's eyes, and the ankles if they are not on her own rests, in her own space.
    pub head: Vec3,
    pub feet: Option<[Vec3; 2]>,
    /// Over the ship's rim: how far the body still has to turn to her bow, in radians, for it comes from the ladder.
    pub turned: Option<f32>,
    /// Down on her other side, where there is no ladder.
    pub slides: bool,
    /// And where the hands can lean on it meanwhile, in her own space.
    pub rim: [Vec3; 2],
    /// The lever and the stick, in her own space: left, right.
    pub hands: [Vec3; 2],
    /// Along each of them, the way the thumb lies: the fist closes round that line.
    pub thumbs: [Vec3; 2],
    /// At a bar instead, which is turned so far, in radians: the shoulders go with it.
    pub bar: Option<f32>,
}

fn cabin(aboard: Res<Aboard>, switches: Res<Switches>, ships: Query<&Transform, With<Ship>>, parts: Query<(&Moving, &ChildOf, &Transform), Without<Ship>>, mut cabin: ResMut<Cabin>) {
    let Some((ship, frame)) = aboard.ship.and_then(|s| Some((s, ships.get(s).ok()?))) else { return };
    (cabin.head, cabin.feet, cabin.turned, cabin.bar) = (PILOT, None, None, None);
    cabin.frame = *frame;
    // Both stand upright.
    cabin.thumbs = [Vec3::Y; 2];
    let (side, by) = aboard.way_out(frame);
    let over_wing = by == WayOut::Wing && switches.on("ship_steps");
    cabin.climbs = aboard.at < OFF_LADDER && !over_wing;
    cabin.slides = cabin.climbs && side < 0.0;
    if switches.on("ship_steps") && !cabin.climbs && aboard.at < WHEN[4] && by != WayOut::Air {
        let (feet, turned) = if over_wing { steps_over_wing(aboard.at) } else { steps_in(aboard.at) };
        // Out on her other side all of it is the other way round.
        let as_it_lies = |both: [Vec3; 2]| {
            let [left, right] = both.map(|p| p * Vec3::new(side, 1.0, 1.0));
            if side > 0.0 { [left, right] } else { [right, left] }
        };
        cabin.feet = Some(as_it_lies(feet));
        // With one's face to the wing the other hand is at the hoop.
        cabin.rim = as_it_lies(if over_wing { [ON_RIM[1], ON_RIM[0]] } else { ON_RIM });
        cabin.turned = Some(if over_wing { turned } else { -std::f32::consts::FRAC_PI_2 * (1.0 - turned) } * side);
    }
    let down = ((aboard.at - SITS_FROM) / (WHEN[4] - 0.05 - SITS_FROM)).clamp(0.0, 1.0);
    cabin.sits = down * down * (3.0 - 2.0 * down);
    for (moving, of, at) in &parts {
        if of.parent() != ship {
            continue;
        }
        match moving {
            Moving::Lever => cabin.hands[0] = at.transform_point(Vec3::Y * 0.17),
            Moving::Stick => cabin.hands[1] = at.transform_point(ON_STICK),
            _ => {}
        }
    }
}

/// How one gets out: down her side, on foot over a wing, or, where there is neither, high over her to bow, stern or a rock.
#[derive(Clone, Copy, Debug, PartialEq)]
enum WayOut {
    Side,
    Wing,
    Air,
}

impl WayOut {
    /// Where the feet are to stand, in her own space.
    fn to(feet: Vec3) -> Self {
        let off = Vec3::new(feet.x.abs(), feet.y + 0.09, feet.z) - ON_WING * Vec3::new(-1.0, 1.0, 1.0);
        if off.xz().length() < 0.45 && off.y.abs() < 0.35 {
            Self::Wing
        } else if feet.y > 0.5 || feet.z.abs() > 4.0 {
            Self::Air
        } else {
            Self::Side
        }
    }
}

impl Aboard {
    /// Out on her other side is -1, and by which way, as the place lies.
    fn way_out(&self, at: &Transform) -> (f32, WayOut) {
        if !self.leaving {
            return (1.0, WayOut::Side);
        }
        let to = at.compute_affine().inverse().transform_point3(self.to);
        (if to.x > 0.3 { -1.0 } else { 1.0 }, WayOut::to(to))
    }

    /// Is somebody in this one, or on the way in or out?
    pub(super) fn on(&self, ship: Entity) -> bool {
        self.ship == Some(ship)
    }

    /// Out of the seat, over the board and her nose.
    pub(super) fn from_seat(&self) -> bool {
        self.seated() && !self.outside
    }

    pub(super) fn seated(&self) -> bool {
        self.ship.is_some() && !self.leaving && self.at >= FLIES
    }
}

#[derive(Resource)]
struct Model(Handle<Gltf>);

pub struct ShipPlugin;

impl Plugin for ShipPlugin {
    fn build(&self, app: &mut App) {
        app.dev_list("The Ship", tools)
            .init_resource::<Aboard>().init_resource::<Cabin>().init_resource::<ship_wreck::Embers>()
            .add_systems(OnEnter(AppState::Building), send_for)
            .add_systems(PreUpdate, (hands_full, taps).in_set(Tapping).after(IntentSystems).in_set(crate::state::Playing))
            .add_systems(
                Update,
                (
                    launch.run_if(resource_exists::<Model>),
                    (board.after(super::seats::Choosing).before(Noticing), (outlook, work_parts, cabin, report)).chain().before(CameraSystems),
                    (light_panel, plainer, ship_wreck::show_once),
                )
                    .in_set(crate::state::Playing),
            )
            .add_systems(FixedUpdate, (fly, blow, (ship_wreck::suffer, ship_wreck::stay_above).chain().run_if(suffers), climb).chain().after(MoveSystems).in_set(crate::state::Playing));
    }
}

/// Switched off while she lies in pieces, she still comes home first.
fn suffers(switches: Res<Switches>, ships: Query<&Ship>) -> bool {
    switches.on("ship_breaks") || ships.iter().any(|s| s.wreck.returns() > 0.0)
}

fn tools(_: &World) -> Vec<Tool> {
    fn to_her(world: &mut World, what: fn(&mut Ship)) {
        let mut switches = world.resource_mut::<Switches>();
        if !switches.on("ship_breaks") {
            switches.turn("ship_breaks");
        }
        world.query::<&mut Ship>().iter_mut(world).for_each(|mut ship| what(&mut ship));
    }
    vec![
        Tool::button("Damage Her One Stage", "Marks, then smoke, then flames, then five seconds to get out. Turns on the switch for damage.", |w| to_her(w, Ship::worse)),
        Tool::button("Blow Her Up", "At once, without a warning. Whoever sits in her is thrown clear, and she is back in half a minute.", |w| to_her(w, Ship::blow_up)),
        Tool::button("Make Her Whole", "Everything mended. In pieces, she stands on the beach again.", |w| to_her(w, Ship::mend)),
    ]
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, assets: Res<AssetServer>, mut aboard: ResMut<Aboard>, mut camp: ResMut<Camp>, mut outlook: ResMut<Outlook>) {
    *aboard = default();
    camp.0 = None;
    *outlook = default();
    commands.remove_resource::<Model>();
    if area.def.ship.is_some() {
        commands.insert_resource(Model(assets.load(MODEL)));
    }
}

/// Put her together once she has all arrived.
fn launch(
    mut commands: Commands,
    model: Res<Model>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    player: Single<Entity, With<Player>>,
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut meshes, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if !assets.is_loaded_with_dependencies(&model.0) {
        return;
    }
    let (Some(gltf), Some(def)) = (gltfs.get(&model.0), &area.def.ship) else { return };
    let Some(root) = gltf.named_nodes.get("Petrel").and_then(|n| nodes.get(n)) else {
        error!("{MODEL} has no Petrel in it");
        commands.remove_resource::<Model>();
        return;
    };
    // Standing with her bow that way: 0 is north (+x), 90 east (+z).
    let bow = def.facing.to_radians();
    let heading = (-bow.cos()).atan2(-bow.sin());
    let from = Vec3::new(def.at[0], 60.0, def.at[1]);
    let craft = Craft::resting(from, heading);
    let Some(rest) = footing(&space, *player, &craft, 100.0) else { return };
    commands.remove_resource::<Model>();
    let place = from.with_y(rest.height);
    let mut craft = Craft::resting(place, heading);
    craft.up = rest.up;

    let mut paints: HashMap<AssetId<GltfMaterial>, Handle<Painted>> = default();
    let mut dusk: HashMap<AssetId<GltfMaterial>, Dusk> = default();
    for (name, handle) in &gltf.named_materials {
        // The loader keeps what the engine paints with under a name of its own.
        let index = gltf.materials.iter().position(|m| m == handle);
        let look = index.and_then(|i| assets.get_handle::<StandardMaterial>(format!("{MODEL}#Material{i}/std")));
        let Some(mut base) = look.and_then(|h| looks.get(&h)).cloned() else {
            warn!("the ship's paint {name} is missing");
            continue;
        };
        base.fog_enabled = false;
        if name.starts_with("Dusk_") {
            // Its light times its colour, added to what is there.
            let paint = StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, base_color: base.base_color, base_color_texture: base.base_color_texture, fog_enabled: false, ..default() };
            dusk.insert(handle.id(), Dusk(looks.add(paint), base.base_color.to_linear()));
            continue;
        }
        let mut light = PaintedLight::new(&area, Kind::Plain);
        if &**name == "Emissive_Fresnel" {
            light.lit_at_dusk();
        }
        paints.insert(handle.id(), painted.add(Painted { base, extension: light }));
    }
    let glow = gltf.named_materials.get("Petrel_Glow").map(|h| h.id());
    // Rivets, switches and knobs: nobody would miss their shadows.
    let small: Vec<_> = ["Petrel_Brass", "Petrel_Bits", "Petrel_Dials", "Petrel_Iron", "Petrel_Steel"].iter().filter_map(|n| gltf.named_materials.get(*n)).map(|h| h.id()).collect();

    let ship = commands
        .spawn((
            (InArea, Layer::Boats),
            Name::new("Petrel"),
            Ship { craft, stands: craft, wreck: Wreck::default(), hurts: vec![], home: (place, heading), hood: 0.0, high: 0.0, steep: 0.0, ashore: None, drops: 0.0, shaken: 0.0, wedged: default(), gives: false, deep: 0.0, wet: 0.0 },
            Transform::from_translation(place).with_rotation(craft.attitude()),
            Visibility::default(),
            RigidBody::Kinematic,
            CustomPositionIntegration,
            TransformInterpolation,
        ))
        .id();
    // What of her is solid is gathered part by part: `ship_shape.rs`.
    let mut torn: [(Vec<ship_wreck::Look>, Vec<Vec3>); ship_wreck::CUT + 3] = default();
    // The arm of her searchlight comes down in one piece, as it is when it is out.
    let arm = ship_arm::Rig::read(|name| Some(nodes.get(gltf.named_nodes.get(name)?)?.transform)).map(|rig| rig.placed(1.0, Vec2::ZERO));
    // Her skin, near by and from further off, for the marks of blows.
    let mut skins: [ship_wreck::Skin; 2] = default();
    let skinned: Vec<_> = ["Petrel_Hull", "Petrel_Cream", "Petrel_Ink"].iter().filter_map(|n| gltf.named_materials.get(*n)).map(|h| h.id()).collect();
    let mut scorched: HashMap<AssetId<Painted>, Handle<Painted>> = default();
    let mut todo: Vec<(Entity, Handle<GltfNode>)> = root.children.iter().map(|c| (ship, c.clone())).collect();
    while let Some((parent, handle)) = todo.pop() {
        let Some(node) = nodes.get(&handle) else { continue };
        let name = node.name.as_str();
        let stands = if name == "Ship_Stick" { stick_stands(node.transform) } else { node.transform };
        let object = commands.spawn((Name::new(node.name.clone()), stands, Visibility::default(), Built(stands), ChildOf(parent))).id();
        let moving = match name {
            "Ship_Pod_R" => Some(Moving::Pod(1.0)),
            "Ship_Pod_L" => Some(Moving::Pod(-1.0)),
            "Ship_Hood" => Some(Moving::Hood),
            "Ship_Ladder" => Some(Moving::Ladder),
            "Ship_Stick" => Some(Moving::Stick),
            "Ship_Lever" => Some(Moving::Lever),
            "Ship_Needle_Speed" => Some(Moving::Needle(0)),
            "Ship_Needle_Height" => Some(Moving::Needle(1)),
            "Ship_Needle_Power" => Some(Moving::Needle(2)),
            "Ship_Needle_Way" => Some(Moving::Needle(3)),
            n if n.starts_with("Ship_Leg_") => Some(Moving::Leg),
            _ => None,
        };
        if let Some(moving) = moving {
            commands.entity(object).insert(moving);
        }
        if matches!(name, "Ship_Inside" | "Ship_Panel" | "Ship_Stick" | "Ship_Lever") || name.starts_with("Ship_Needle") {
            commands.entity(object).insert(Seen(0.0, SMALL_THINGS));
        } else if name == "Ship_Planks" {
            commands.entity(object).insert((Seen(SMALL_THINGS, PLAINER), Visibility::Hidden));
        }
        let mut corners = Vec::new();
        // Which pieces she would come down in: six of her hull, and the pods whole.
        let pod = match name {
            "Ship_Plain_Pod_L" => Some(ship_wreck::CUT),
            "Ship_Plain_Pod_R" => Some(ship_wreck::CUT + 1),
            _ => None,
        };
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            let look = part.material.as_ref().map(|m| m.id());
            if matches!(name, "Ship_Plain_Hull" | "Ship_Pod_R" | "Ship_Pod_L" | "Ship_Hood" | "Ship_Screen") || name.starts_with("Ship_Leg_") {
                let places = meshes.get(&part.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)).and_then(|a| a.as_float3());
                corners.extend(places.unwrap_or_default().iter().map(|p| Vec3::from(*p)));
            }
            if let Some(lit) = look.and_then(|id| dusk.get(&id)) {
                commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(lit.0.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, lit.clone(), ChildOf(object)));
                continue;
            }
            let Some(paint) = look.and_then(|id| paints.get(&id)) else { continue };
            if let Some(i) = ship_arm::PARTS.iter().position(|n| *n == name) {
                if let Some(lies) = arm.map(|a| a[i]) {
                    let points = meshes.get(&part.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)).and_then(|a| a.as_float3()).unwrap_or_default();
                    torn[ship_wreck::CUT + 2].1.extend(points.iter().map(|p| lies.transform_point(Vec3::from(*p))));
                    torn[ship_wreck::CUT + 2].0.push((part.mesh.clone(), paint.clone(), lies));
                }
                // It hangs in her own shade, and is too small to be made out from far off.
                commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), Seen(0.0, PLAINER), NotShadowCaster, ChildOf(object)));
                continue;
            }
            if matches!(name, "Ship_Hull" | "Ship_Plain_Hull") && look.is_some_and(|id| skinned.contains(&id)) && let Some(mesh) = meshes.get(&part.mesh) {
                skins[usize::from(name == "Ship_Plain_Hull")].extend(ship_wreck::skin(mesh));
            }
            if name == "Ship_Plain_Hull" || pod.is_some() {
                let black = scorched.entry(paint.id()).or_insert_with(|| {
                    let mut burnt = painted.get(paint).cloned().expect("her own paint");
                    burnt.base.base_color = burnt.base.base_color.mix(&Color::srgb(0.02, 0.018, 0.016), 0.72);
                    // Torn open one sees the inside of the sheet.
                    (burnt.base.cull_mode, burnt.base.double_sided) = (None, true);
                    painted.add(burnt)
                });
                if let Some(pod) = pod {
                    let points = meshes.get(&part.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)).and_then(|a| a.as_float3()).unwrap_or_default();
                    // The pods hang from a node of their own; their shape is told in its space, so off to the side they go.
                    let off = POD * Vec3::new(if pod == ship_wreck::CUT { -1.0 } else { 1.0 }, 1.0, 1.0);
                    torn[pod].1.extend(points.iter().map(|p| Vec3::from(*p) + off));
                    torn[pod].0.push((part.mesh.clone(), black.clone(), Transform::from_translation(off)));
                } else {
                    let cuts: Vec<_> = (0..ship_wreck::CUT).filter_map(|p| Some((p, ship_wreck::cut(meshes.get(&part.mesh)?, p)?))).collect();
                    for (p, (mesh, points)) in cuts {
                        torn[p].0.push((meshes.add(mesh), black.clone(), Transform::IDENTITY));
                        torn[p].1.extend(points);
                    }
                }
            }
            let mut piece = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), ChildOf(object)));
            if name == "Ship_Shade" {
                piece.insert(SHADOW_ONLY);
                continue;
            }
            if name.starts_with("Ship_Plain_") {
                piece.insert((Seen(PLAINER, f32::MAX), Visibility::Hidden));
                // Of the hull there is `Ship_Shade` for that.
                if name == "Ship_Plain_Hull" || painted.get(paint).is_some_and(|p| !matches!(p.base.alpha_mode, AlphaMode::Opaque)) {
                    piece.insert(NotShadowCaster);
                }
                continue;
            }
            if gltf.named_nodes.contains_key(name.replacen("Ship_", "Ship_Plain_", 1).as_str()) {
                piece.insert(Seen(0.0, PLAINER));
            }
            if look == glow {
                piece.insert((Throat(paint.clone()), NotShadowCaster));
            }
            if painted.get(paint).is_some_and(|p| !matches!(p.base.alpha_mode, AlphaMode::Opaque)) || name.starts_with("Ship_Needle") {
                piece.insert(NotShadowCaster);
                continue;
            }
            if name == "Ship_Hull" || matches!(name, "Ship_Inside" | "Ship_Pod_R" | "Ship_Pod_L") && look.is_some_and(|id| small.contains(&id)) {
                piece.insert(NotShadowCaster);
            }
        }
        let solid = if name == "Ship_Plain_Hull" { ship_shape::hull(&corners) } else if corners.is_empty() { vec![] } else { ship_shape::whole(corners).into_iter().collect() };
        for shape in solid {
            commands.spawn((shape, CollisionLayers::new(BOAT, LayerMask::ALL), Transform::default(), ChildOf(object)));
        }
        todo.extend(node.children.iter().map(|c| (object, c.clone())));
    }
    ship_wreck::flash(&mut commands);
    let scars: [Handle<Painted>; 4] = std::array::from_fn(|i| {
        let base = StandardMaterial {
            base_color_texture: Some(assets.load(format!("textures/ship_scar_{i}.png"))),
            perceptual_roughness: 0.75,
            alpha_mode: AlphaMode::Blend,
            depth_bias: 8.0,
            fog_enabled: false,
            ..default()
        };
        painted.add(Painted { base, extension: PaintedLight::new(&area, Kind::Plain) })
    });
    for spot in 0..ship_wreck::MARKS {
        let (Some((at, near)), Some((_, far))) = (ship_wreck::mark(&skins[0], spot, 0.004), ship_wreck::mark(&skins[1], spot, 0.012)) else {
            warn!("the ship: no skin for mark {spot}, her model has changed");
            continue;
        };
        // Never the same on both sides of her: a hole on the right wing, two gashes on the left.
        let paint = &scars[[0, 3, 1, 2, 2, 1, 3, 0][spot % 8]];
        let mark = commands.spawn((Name::new("Ship_Mark"), ship_wreck::Mark(at), Transform::default(), Visibility::Hidden, ChildOf(ship))).id();
        for (mesh, seen, shown) in [(near, Seen(0.0, PLAINER), Visibility::Inherited), (far, Seen(PLAINER, f32::MAX), Visibility::Hidden)] {
            let mesh = meshes.add(mesh);
            ship_wreck::once(&mut commands, mesh.clone(), paint.clone());
            commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint.clone()), Transform::default(), seen, shown, NotShadowCaster, ChildOf(mark)));
        }
    }
    for (looks, points) in torn {
        if !points.is_empty() {
            ship_wreck::make(&mut commands, looks, points);
        }
    }
    info!("the ship stands at {place:.1?}");
}

/// What she would stand on, from the ground under each foot.
fn footing(space: &SpatialQuery, me: Entity, craft: &Craft, reach: f32) -> Option<Rest> {
    let filter = SpatialQueryFilter::from_excluded_entities([me]).with_mask(LayerMask::DEFAULT);
    let way = craft.way();
    let below = |local: Vec3| {
        let from = (craft.pos + way * local).with_y(craft.pos.y + 0.6);
        space.cast_ray(from, Dir3::NEG_Y, reach, true, &filter).map(|h| from - Vec3::Y * h.distance)
    };
    let (f, r, l) = (below(FEET[0])?, below(FEET[1])?, below(FEET[2])?);
    let up = (r - f).cross(l - f).normalize_or(Vec3::Y);
    let up = if up.y < 0.0 { -up } else { up };
    if up.y < 0.2 {
        return Some(Rest { height: f.y.max(r.y).max(l.y) + 1.05, up });
    }
    let at = f.y - (up.x * (craft.pos.x - f.x) + up.z * (craft.pos.z - f.z)) / up.y;
    let mut height = at + 1.05 / up.y;
    // A rock between the legs holds her up by the keel.
    for along in [-1.6, 0.0, 1.4] {
        if let Some(p) = below(Vec3::Z * along) {
            let plane = f.y - (up.x * (p.x - f.x) + up.z * (p.z - f.z)) / up.y;
            height = height.max(at + (p.y - plane) + KEEL + 0.05);
        }
    }
    Some(Rest { height, up })
}

/// From where to look down for somewhere to stand: at the ladder, on the other side, before and behind her, and at last, `true`, on a
/// wing: there she herself carries one.
fn places_to_stand() -> impl Iterator<Item = (Vec3, bool)> {
    let left = [(-2.15, -1.45), (-2.5, -1.45), (-2.2, -2.2), (-2.2, -0.7), (-2.9, -1.45), (-2.6, -2.8), (-2.5, 0.2)];
    let beside = left.into_iter().chain(left.map(|(x, z)| (-x, z))).chain([(-1.2, 5.2), (1.2, 5.2), (0.0, -5.4)]).map(|(x, z)| (Vec3::new(x, 1.0, z), false));
    beside.chain([-1.0, 1.0].map(|side| (Vec3::new(-ON_WING.x * side, 2.6, ON_WING.z), true)))
}

/// Somewhere to stand at the bottom of the ladder.
fn ashore(space: &SpatialQuery, me: Entity, ship: &Transform, sea: Option<f32>) -> Option<Vec3> {
    let any = SpatialQueryFilter::from_excluded_entities([me]);
    let (ground, solid) = (any.clone().with_mask(LayerMask::DEFAULT), any.with_mask([LayerMask::DEFAULT, BOAT, MOVABLE]));
    let body = Collider::capsule(BODY_RADIUS * 0.9, BODY_HEIGHT - 2.0 * BODY_RADIUS);
    places_to_stand().find_map(|(place, wing)| {
        let from = ship.transform_point(place);
        let on = if wing { &solid } else { &ground };
        let hit = space.cast_ray(from, Dir3::NEG_Y, 3.1, true, on)?;
        let feet = from - Vec3::Y * hit.distance;
        let dry = sea.is_none_or(|s| feet.y > s - 0.75);
        let free = space.shape_intersections(&body, feet + Vec3::Y * (HALF_HEIGHT + 0.12), Quat::IDENTITY, &solid).is_empty();
        (hit.normal.y > 0.7 && dry && free).then_some(feet)
    })
}

/// Aboard, both hands are busy: nothing is thrown or picked up.
fn hands_full(mut intent: ResMut<PlayerIntent>, mode: Single<&MoveMode, With<Player>>) {
    if **mode == MoveMode::Ride {
        // F has nothing to throw here, so it is the key for light.
        intent.light |= intent.throw;
        (intent.throw, intent.grab, intent.jump) = (false, false, false);
    }
}

/// Where taps are told from holding. Who steers in place of the keys must have done so before, or nobody hears it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tapping;

/// Left or right twice, so quickly, is a barrel roll. Held, these keys turn her: what the taps turned is taken back.
const TWICE: f32 = 0.32;

fn taps(time: Res<Time>, mut intent: ResMut<PlayerIntent>, switches: Res<Switches>, mut aboard: ResMut<Aboard>, mut was: Local<f32>, mut last: Local<(f32, f32)>) {
    let way = if intent.travel.x.abs() > 0.5 { intent.travel.x.signum() } else { 0.0 };
    if std::mem::replace(&mut *was, way) == way || way == 0.0 || !aboard.seated() {
        return;
    }
    let now = time.elapsed_secs();
    if last.0 == way && now - last.1 < TWICE && switches.on("ship_dash") {
        aboard.roll = way;
        intent.yaw += std::mem::take(&mut aboard.swung);
        aboard.held = true;
        *last = default();
    } else {
        *last = (way, now);
        aboard.swung = 0.0;
    }
}

/// E at the ladder, E in the seat, and being sent home.
fn board(
    time: Res<Time>,
    mut intent: ResMut<PlayerIntent>,
    mut aboard: ResMut<Aboard>,
    mut claimed: ResMut<Claimed>,
    (mut hands, mut commands): (ResMut<Hands>, Commands),
    mut requests: MessageReader<ToGame>,
    area: Res<CurrentArea>,
    mut camp: ResMut<Camp>,
    camera: Single<&Transform, (With<PlayerCamera>, Without<Ship>)>,
    player: Single<(&mut Motion, &mut MoveMode)>,
    mut ships: Query<(Entity, &mut Ship, &Transform)>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let (mut motion, mut mode) = player.into_inner();
    let (mut home, mut asked) = (false, false);
    for r in requests.read() {
        home |= matches!(r, ToGame::ReturnToSpawn | ToGame::TidyUp | ToGame::ShipHome);
        asked |= matches!(r, ToGame::ShipHome);
    }
    let b = area.layout.bounds;
    let beyond = |p: Vec3| p.x < b.min_x || p.x > b.max_x || p.z < b.min_z || p.z > b.max_z;
    if home {
        // Not from under somebody, nor away from somebody she carried out there.
        let stays = *mode == MoveMode::Ride || beyond(motion.pos);
        for (_, mut ship, _) in ships.iter_mut().filter(|_| !stays) {
            if ship.wreck.returns() > 0.0 {
                // In pieces: `suffer` sets her up whole.
                ship.wreck.mend();
                continue;
            }
            let (place, heading) = ship.home;
            ship.craft = Craft::resting(place, heading);
        }
        if asked {
            let text = if ships.is_empty() { "There is no ship here." } else if stays { "Not while you are out with her." } else { "She is back on the beach." };
            ui.write(ToUi::Answer { text: text.into(), ok: !stays && !ships.is_empty() });
        }
    }
    // Flying off by yourself also counts as getting out: she lands on her own.
    if *mode != MoveMode::Ride {
        aboard.ship = None;
    }
    let mut now = None;
    if let Some((_, ship, at)) = aboard.ship.and_then(|s| ships.get(s).ok()) {
        now = Some(if !aboard.seated() {
            "climbing"
        } else if ship.craft.footing == Footing::Air {
            if ship.steep > 0.0 {
                "steep"
            } else if ship.craft.pos.with_y(0.0).length() > ship.craft.edge {
                "edge"
            } else {
                "flying"
            }
        } else if ship.craft.footing == Footing::Under {
            "under"
        } else if ship.ashore.is_some() {
            "parked"
        } else if ship.craft.footing == Footing::Water {
            "adrift"
        } else {
            "hemmed"
        });
        if let ("parked", true, Some(feet)) = (now.unwrap_or(""), intent.interact, ship.ashore) {
            let was = (aboard.leaving, aboard.to);
            (aboard.leaving, aboard.to) = (true, feet);
            if aboard.at < WHEN[4] && aboard.way_out(at) != (1.0, WayOut::Side) {
                // Still on the way in from the ladder: any other way out begins in the seat, or the eye would jump across.
                (aboard.leaving, aboard.to) = was;
            } else {
                ui.write(ToUi::Sound { what: "hood", gain: 0.5, way: [0.0, 1.0, 0.0] });
            }
        }
    } else if *mode == MoveMode::Walk {
        let near = ships.iter().filter(|(_, s, _)| s.craft.footing != Footing::Air).find_map(|(e, ship, at)| {
            let feet = at.compute_affine().inverse().transform_point3(motion.feet());
            let ladder = Vec3::new(-1.85, 0.0, -1.45);
            let off = (feet - ladder).with_y(0.0).length();
            // Under the wing or round the other side is not at the ladder.
            if off < REACH && feet.x < -0.9 && feet.y < 1.0 {
                Some((e, "ladder", ship.craft.heading))
            } else if feet.length() < 5.2 {
                Some((e, "beside", ship.craft.heading))
            } else {
                None
            }
        });
        now = near.map(|(_, what, _)| what);
        if let (true, Some((entity, "ladder", _))) = (intent.interact, near) {
            // From one's own eye. Whoever is looked at from outside has the camera elsewhere, and set off from there, in the air.
            let eye = motion.pos + Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT);
            let from = if camera.translation.distance(eye) < 0.4 { camera.translation } else { eye };
            *aboard = Aboard { ship: Some(entity), from, ..default() };
            super::loose::lets_go(&mut commands, &mut hands);
            *mode = MoveMode::Ride;
            motion.vel = Vec3::ZERO;
            motion.ground = None;
            ui.write(ToUi::Sound { what: "hood", gain: 0.6, way: [0.0, 1.0, 0.0] });
        }
    }
    // A and D turn her, as they turn the boat.
    if aboard.seated() {
        aboard.held &= intent.travel.x != 0.0;
        if !aboard.held {
            let turning = intent.travel.x * 1.25 * time.delta_secs().min(0.05);
            intent.yaw -= turning;
            aboard.swung += turning;
        }
    }
    camp.0 = ships.iter().find(|(_, s, _)| s.craft.footing == Footing::Ground && beyond(s.craft.pos)).map(|(_, s, _)| s.craft.pos);
    claimed.0 |= now.is_some_and(|n| n != "beside");
    if *told != now {
        *told = now;
        ui.write(ToUi::Ship { state: now });
    }
}

/// Metres a second from which others hear that she ran into something: she can settle beside a barrel and leave it whole.
const TELLS: f32 = 1.5;

fn fly(
    time: Res<Time>,
    (mut aboard, switches, feel, moved): (ResMut<Aboard>, Res<Switches>, Option<Res<Feel>>, Option<Res<Ships>>),
    intent: Res<PlayerIntent>,
    space: SpatialQuery,
    sea: Sea,
    player: Single<(Entity, &Motion), With<Player>>,
    mut ships: Query<(Entity, &mut Ship, &mut Transform)>,
    (mut splashes, mut sprays, mut bubbles, mut dusts, mut ui, mut blows): (MessageWriter<Splash>, MessageWriter<Spray>, MessageWriter<Bubbles>, MessageWriter<Dust>, MessageWriter<ToUi>, MessageWriter<Blow>),
    area: Res<CurrentArea>,
    (mut grown, trees, mut rammed, lie): (Option<ResMut<Growing>>, Query<(Entity, &Timber, &GlobalTransform)>, MessageWriter<felling::Rammed>, Query<&ColliderAabb, With<felling::Broken>>),
) {
    let (me, body) = *player;
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    let roll = if aboard.roll == 0.0 { 0.0 } else { std::mem::take(&mut aboard.roll) };
    for (entity, mut ship, mut at) in &mut ships {
        let ship = &mut *ship;
        ship.hurts.clear();
        // In pieces, until `ship_wreck.rs` puts her back.
        if ship.wreck.stage() == Stage::Gone {
            continue;
        }
        let mine = aboard.ship == Some(entity) && aboard.seated();
        let helm = if mine {
            Helm { manned: true, ahead: intent.travel.z, rise: intent.travel.y, hurry: intent.sprint && ship.wreck.burner(), yaw: intent.yaw + if ship.craft.footing == Footing::Air { ship.wreck.pull() } else { 0.0 }, pitch: intent.pitch, swift: switches.on("ship_dash"), dives: switches.on("ship_dives"), roll }
        } else {
            Helm::default()
        };
        let cold = !mine && ship.craft.footing == Footing::Ground && ship.craft.power < 0.01 && ship.craft.sag.abs() < 0.001;
        let water = sea.surface(ship.craft.pos);
        // Round the island there is sea bed for twice as far.
        if mine {
            let (flies, _) = Ships::if_on(moved.as_deref(), &switches);
            ship.craft.feels = feel.as_ref().map_or(flies, |feel| flies.seen(feel));
        }
        ship.craft.edge = if area.def.tiles && switches.on("ship_dives") { FAR_OUT } else { EDGE };
        // Parked and cold, she needs looking after only when the sea comes in.
        let rest = footing(&space, me, &ship.craft, 260.0);
        let (was, came) = (ship.craft.vel, ship.craft.pos);
        let felt: Felt = ship.craft.step(&helm, rest, water, dt);
        let under = rest.map_or(f32::MIN, |r| r.height).max(water.unwrap_or(f32::MIN));
        ship.high = if under == f32::MIN { 0.0 } else { (ship.craft.pos.y - under).max(0.0) };
        ship.steep = if felt.steep { 0.6 } else { (ship.steep - dt).max(0.0) };
        let hear = |at: Vec3| (at - body.pos).normalize_or(Vec3::NEG_Y).to_array();
        let near = 1.0 / (1.0 + (ship.craft.pos.distance(body.pos) / 14.0).powi(2));

        if matches!(ship.craft.footing, Footing::Air | Footing::Under) {
            // Trunks that cannot hold her give way, before anything of them is in her way.
            let by = feel.as_ref().map_or(felling::COSTS, |f| f.get("trees.break_costs", felling::COSTS));
            let through = grown.as_mut().map_or(vec![], |g| felling::ram(&mut ship.craft, came, g, by, &mut rammed));
            let broken: Vec<Entity> = grown.iter().flat_map(|g| g.solid_of_broken()).chain([me]).collect();
            let filter = SpatialQueryFilter::from_excluded_entities(broken).with_mask(LayerMask::DEFAULT);
            let core = ship.craft.pos + Vec3::Y * 0.7;
            let turn = ship.craft.attitude();
            let mut hard = through.iter().map(|t| t.0).fold(0.0f32, f32::max);
            ship.hurts.extend(through);
            // What grows on the land, and the trees that came with the scene.
            let (round, reach) = (ship.craft.pos, timber::REACH + 1.0);
            let mut others: Vec<Vec4> = vec![];
            for (own, tree, at) in &trees {
                // Those that can break came with the grown ones.
                if !grown.as_ref().is_some_and(|g| g.has(own)) && at.translation().distance(round) < 30.0 {
                    others.extend(tree.near(&at.compute_transform(), round, reach));
                }
            }
            let mut wood: Vec<Vec4> = grown.iter().flat_map(|g| g.wood(round, reach)).chain(others.iter().copied()).collect();
            let before = (ship.craft.pos.y, ship.craft.vel.y);
            let mut in_wood = timber::in_it(&ship.craft, &wood);
            // What she runs into feels it as well: the hardest of this tick. A trunk that gives way is broken already.
            let mut blow: Option<Blow> = None;
            let mut over = false;
            for (place, wide, feeler) in BODY {
                let to = ship.craft.pos + turn * place - core;
                let far = to.length() + wide;
                let Ok(dir) = Dir3::new(to) else { continue };
                let how = ShapeCastConfig { max_distance: far - feeler, ignore_origin_penetration: true, ..default() };
                if let Some(hit) = space.cast_shape(&Collider::sphere(feeler), core, Quat::IDENTITY, dir, &how, &filter) {
                    let deep = far - feeler - hit.distance;
                    // The keel stands on things; `footing` sees to that.
                    if deep > 0.0 && !(place.y < 0.1 && hit.normal1.y > 0.7) {
                        if timber::is_wood(hit.point1, &wood) {
                            in_wood = true;
                        }
                        if let Ok(stump) = lie.get(hit.entity) {
                            in_wood = true;
                            // Not while she is being set down: she would bob on it.
                            let low = helm.manned && helm.rise >= 0.0 && timber::is_low(&ship.craft, stump.max.y);
                            // Once a tick, however many of her parts are at it.
                            if low && !over {
                                timber::gets_over(&mut ship.craft, dt);
                                over = true;
                            }
                            if low || ship.gives {
                                continue;
                            }
                        }
                        let knock = ship.craft.bump(hit.normal1, deep * 0.35);
                        let into = -(turn.inverse() * hit.normal1);
                        ship.hurts.push((knock, if place.x == 0.0 { place + into * wide } else { place }));
                        if knock > hard.max(TELLS) {
                            blow = Some(Blow { at: hit.point1, push: -hit.normal1 * knock * ship_wreck::WEIGHS, wide: 1.5, by: By::Ship, on: Some(hit.entity) });
                        }
                        hard = hard.max(knock);
                    }
                }
            }
            let on = ship.craft.vel.normalize_or_zero();
            if ship.gives {
                timber::slip(&mut ship.craft);
                timber::only_trunks(&mut wood);
            }
            let mut struck = 0.0;
            // Each time round one tree fewer.
            for _ in 0..6 {
                let free = ship.craft;
                let (hit, against) = timber::stopped_by(&mut ship.craft, came, &wood);
                struck = hit;
                let Some(ball) = against else { break };
                let Some(lost) = grown.as_mut().and_then(|g| felling::yields(g, ball, hit, free.vel, by, &mut rammed)) else { break };
                ship.craft = free;
                let fast = ship.craft.vel.length().max(0.1);
                ship.craft.vel *= (1.0 - lost / fast).max(0.0);
                let at = ship.craft.attitude().inverse() * (ball.truncate() - ship.craft.pos);
                ship.hurts.push((lost, at));
                struck = 0.0;
                wood = grown.iter().flat_map(|g| g.wood(round, reach)).chain(others.iter().copied()).collect();
                if ship.gives {
                    timber::only_trunks(&mut wood);
                }
            }
            if in_wood && ship.craft.footing == Footing::Air && helm.rise >= 0.0 {
                timber::keep_height(&mut ship.craft, ship.high, before);
            }
            let asks = mine && (helm.ahead.abs() > 0.3 || helm.rise > 0.3);
            ship.gives = ship.wedged.gives(asks, ship.craft.pos, in_wood, dt);
            if struck > hard.max(TELLS) {
                blow = Some(Blow { at: ship.craft.pos + on * 2.0, push: on * struck * ship_wreck::WEIGHS, wide: 2.5, by: By::Ship, on: None });
            }
            if let Some(blow) = blow {
                blows.write(blow);
            }
            if struck > 1.2 {
                let own = trees.iter().filter(|(e, _, at)| at.translation().distance(ship.craft.pos) < 14.0 && !grown.as_ref().is_some_and(|g| g.has(*e))).map(|(e, tree, at)| (e, at.translation(), tree.foot(), tree.near(&at.compute_transform(), ship.craft.pos, 4.0).count())).collect::<Vec<_>>();
                info!("ship: against wood at {:.1}, {struck:.1} m/s; own {own:?}; grown {:?}", ship.craft.pos, grown.as_ref().map(|g| g.about(ship.craft.pos, 5.0)));
            }
            // At her bow, on neither side.
            ship.hurts.push((struck, Vec3::NEG_Z * 3.0));
            hard = hard.max(struck);
            if hard > 1.2 {
                ship.shaken = (hard * 0.12).min(1.0);
                let (loud, off) = ((hard * 0.09).min(1.0), ship.craft.pos - body.pos);
                // A blow that harms her has a sound of its own, which comes with `ShipNews`.
                if hard < wreck::SOFT || !switches.on("ship_breaks") {
                    ui.write(ToUi::Happens { what: "clang", loud, off: off.to_array(), old: (loud * near, hear(ship.craft.pos)) });
                }
            }
        }
        ship.deep = if ship.craft.footing == Footing::Under { water.map_or(0.0, |w| (w - ship.craft.pos.y).max(0.0)) } else { 0.0 };
        if let (Some(speed), Some(top)) = (felt.dived.or(felt.rose), water) {
            // A wall of foam to both sides, and a column where she went through.
            let at = ship.craft.pos.with_y(top);
            let hard = (speed / 25.0).clamp(0.15, 1.6);
            splashes.write(Splash { at, strength: (0.8 + 1.6 * hard).min(3.0) });
            for along in [-2.6, 0.0, 2.6] {
                for side in [-1.0, 1.0] {
                    let out = ship.craft.way() * Vec3::X * side;
                    let push = out * (1.5 + 2.5 * hard) + ship.craft.vel.with_y(0.0) * 0.22 + Vec3::Y * (2.0 + 4.5 * hard);
                    sprays.write(Spray { at: at - ship.craft.fore() * along + out * 0.9, push, drops: (10.0 + 14.0 * hard) as u32, wide: 0.9, mist: 0.75 });
                }
            }
            if felt.dived.is_some() {
                bubbles.write(Bubbles { at: ship.craft.pos - Vec3::Y * 0.6, push: ship.craft.vel * 0.35, count: (30.0 + 40.0 * hard) as u32, wide: 1.6 });
                ship.shaken = ship.shaken.max((hard * 0.5).min(0.8));
            } else {
                ship.wet = 1.8;
            }
        }
        if ship.wet > 0.0 && ship.craft.footing != Footing::Under {
            // What she took up with her runs off along the wings.
            ship.wet -= dt;
            let r = |i: u32| pseudo_rand((t * 997.0) as u32 * 7 + i);
            let at = ship.craft.pos + ship.craft.attitude() * Vec3::new((r(0) - 0.5) * 5.0, 0.6 * r(1), (r(2) - 0.5) * 3.5);
            sprays.write(Spray { at, push: ship.craft.vel * 0.8, drops: (4.0 * ship.wet).ceil() as u32, wide: 0.5, mist: 0.15 });
        }
        if let Some(speed) = felt.landed {
            let foot = ship.craft.pos;
            if ship.craft.footing == Footing::Water {
                splashes.write(Splash { at: foot.with_y(water.unwrap_or(foot.y)), strength: (0.7 + speed * 0.5 + was.length() * 0.05).min(2.4) });
            } else {
                ship.shaken = (speed * 0.14).min(0.4);
                ui.write(ToUi::Sound { what: "touchdown", gain: (0.35 + speed * 0.3).min(1.0) * near, way: hear(foot - Vec3::Y) });
                for foot in FEET {
                    dusts.write(Dust { at: foot_at(ship, foot), push: Vec3::Y * 0.3, wide: 0.9, puffs: 5 });
                }
            }
        }
        if felt.left {
            ui.write(ToUi::Sound { what: "legs", gain: 0.4 * near, way: hear(ship.craft.pos) });
        }
        ship.shaken *= (-3.5 * dt).exp();
        ship.drops += dt;
        if matches!(ship.craft.footing, Footing::Ground | Footing::Water) && (ship.drops > 0.4 || felt.landed.is_some()) {
            ship.drops = 0.0;
            ship.ashore = ashore(&space, me, &at, sea.level());
        }
        let open = aboard.ship == Some(entity) && !aboard.seated();
        ship.hood = ship.hood + if open { dt * 1.1 } else { -dt * 0.9 };
        ship.hood = ship.hood.clamp(0.0, 1.0);

        if cold && felt.landed.is_none() && ship.craft.pos.distance(at.translation) < 0.0005 {
            continue;
        }
        // Hanging in the air, or afloat, nothing is quite still.
        let alive = if ship.craft.footing == Footing::Ground { 0.0 } else { 1.0 };
        let sway = Vec3::new((t * 0.9).sin() * 0.03, (t * 1.3 + 0.7).sin() * 0.05, (t * 0.7 + 2.0).sin() * 0.03) * alive * (1.0 - ship.craft.cruise * 0.7);
        let roll = Quat::from_euler(EulerRot::YXZ, 0.0, (t * 1.1).sin() * 0.010, (t * 0.83 + 1.0).sin() * 0.014);
        at.translation = ship.craft.pos + sway + Vec3::Y * ship.craft.sag;
        at.rotation = ship.craft.attitude() * Quat::IDENTITY.slerp(roll, alive);
    }
}

fn foot_at(ship: &Ship, foot: Vec3) -> Vec3 {
    ship.craft.pos + ship.craft.attitude() * foot
}

/// What her engines do to the ground and the sea.
fn blow(
    time: Res<Time>,
    sea: Sea,
    space: SpatialQuery,
    player: Single<Entity, With<Player>>,
    ships: Query<&Ship>,
    mut wait: Local<f32>,
    mut count: Local<u32>,
    mut stirs: MessageWriter<Stir>,
    mut sprays: MessageWriter<Spray>,
    (mut dusts, mut bubbles): (MessageWriter<Dust>, MessageWriter<Bubbles>),
) {
    let dt = time.delta_secs();
    *wait -= dt;
    let puff = *wait <= 0.0;
    if puff {
        *wait = 0.05;
    }
    for ship in &ships {
        let c = &ship.craft;
        let force = ((c.power - 0.16) / 0.5).clamp(0.0, 1.4) * (1.0 - c.cruise);
        if c.footing == Footing::Water && c.vel.length() > 1.0 {
            // A bow wave, and spray off the chine.
            let nose = c.pos + c.fore() * 2.6;
            stirs.write(Stir { at: nose, radius: 1.3, push: c.vel * 3.0 * dt });
            if puff && c.vel.length() > 3.0 {
                for side in [-1.0, 1.0] {
                    let out = c.way() * Vec3::X * side;
                    sprays.write(Spray { at: nose + out * 0.9, push: out * 1.6 + c.vel * 0.5 + Vec3::Y * 1.3, drops: 6, wide: 0.5, mist: 0.5 });
                }
            }
        }
        if c.footing == Footing::Under {
            // Behind each pod a stream of bubbles, thick in a hurry.
            for side in [-1.0, 1.0] {
                let pod = c.pos + c.attitude() * (POD * Vec3::new(side, 1.0, 1.0) + Vec3::Z * 0.9);
                if puff && c.power > 0.1 && pod.y < c.pos.y + ship.deep {
                    let astern = (c.attitude() * Vec3::Z) * (2.0 + 4.0 * c.power);
                    bubbles.write(Bubbles { at: pod, push: astern + c.vel, count: 2 + (c.power * 3.0 + c.burn * 3.0) as u32, wide: 0.16 });
                }
            }
            continue;
        }
        if force <= 0.02 || ship.high > 9.0 {
            continue;
        }
        let near = (1.0 - ship.high / 9.0) * force;
        let filter = SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT);
        for side in [-1.0, 1.0] {
            let pod = c.pos + c.attitude() * (POD * Vec3::new(side, 1.0, 1.0));
            let ground = space.cast_ray(pod, Dir3::NEG_Y, 14.0, true, &filter).map(|h| pod.y - h.distance);
            let water = sea.surface(pod);
            let wet = water.is_some_and(|w| ground.is_none_or(|g| w > g));
            let Some(floor) = (if wet { water } else { ground }) else { continue };
            *count = count.wrapping_add(1);
            let r = |i: u32| pseudo_rand(count.wrapping_mul(131).wrapping_add(i));
            let turn = r(0) * std::f32::consts::TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let at = pod.with_y(floor + 0.05) + out * (0.4 + 1.1 * r(1));
            if wet {
                stirs.write(Stir { at, radius: 0.9, push: out * near * 9.0 * dt });
                if puff && r(2) < near {
                    sprays.write(Spray { at, push: out * (2.0 + 2.5 * near) + Vec3::Y * 0.8, drops: 5, wide: 0.6, mist: 0.6 });
                }
            } else if puff && r(2) < near * 1.1 {
                dusts.write(Dust { at, push: out * (1.6 + 2.6 * near) + Vec3::Y * 0.25, wide: 0.5, puffs: 1 });
            }
        }
    }
}

/// Where one looks on that part of the way, from her bow, and how soon. Out on her other side (-1) it is the other way round, as the body is.
fn looks(part: usize, leaving: bool, side: f32) -> (Vec2, f32) {
    let (yaw, pitch, sure) = match part {
        0 if leaving => (1.9, -0.10, 2.0),
        0 => (-1.45, 0.05, 4.0),
        1 => (-1.35, -0.25, 5.0),
        2 => (-0.70, -0.35, 5.5),
        _ => (0.0, -0.08, 7.0),
    };
    (Vec2::new(yaw * side, pitch), sure)
}

/// The pilot's eye goes with her: up the ladder, in the seat, and down again.
fn climb(
    time: Res<Time>,
    mut aboard: ResMut<Aboard>,
    mut intent: ResMut<PlayerIntent>,
    player: Single<(Entity, &mut Motion, &mut MoveMode)>,
    ships: Query<(&Ship, &Transform)>,
    space: SpatialQuery,
    mut ui: MessageWriter<ToUi>,
) {
    let (body, mut motion, mut mode) = player.into_inner();
    let Some((ship, at)) = aboard.ship.filter(|_| *mode == MoveMode::Ride).and_then(|s| ships.get(s).ok()) else { return };
    let dt = time.delta_secs();
    if aboard.leaving || aboard.at < WHEN[4] {
        aboard.at = (aboard.at + if aboard.leaving { -dt } else { dt }).clamp(0.0, WHEN[4]);
    }
    let along = aboard.at;
    let start = if aboard.leaving { aboard.to + Vec3::Y * EYE_HEIGHT } else { aboard.from };
    let (side, by) = aboard.way_out(at);
    let place = |i: usize| match i {
        0 => start,
        1 if by == WayOut::Air => at.transform_point(Vec3::new(-1.5 * side, 3.4, -0.6)),
        1..=3 if by == WayOut::Wing => at.transform_point(OVER_WING[i - 1] * Vec3::new(side, 1.0, 1.0)),
        _ => at.transform_point(WAY_IN[i] * Vec3::new(side, 1.0, 1.0)),
    };
    let i = (0..4).find(|i| along < WHEN[i + 1]).unwrap_or(3);
    let k = ((along - WHEN[i]) / (WHEN[i + 1] - WHEN[i])).clamp(0.0, 1.0);
    // Through every place without stopping at any of them.
    let (a, b) = (place(i), place(i + 1));
    let into = if i == 0 { Vec3::ZERO } else { (b - place(i - 1)) * 0.5 };
    let out = if i == 3 { Vec3::ZERO } else { (place(i + 2) - a) * 0.5 };
    let (k2, k3) = (k * k, k * k * k);
    let mut eye = a * (2.0 * k3 - 3.0 * k2 + 1.0) + into * (k3 - 2.0 * k2 + k) + b * (3.0 * k2 - 2.0 * k3) + out * (k3 - k2);
    if i == 0 && by == WayOut::Side {
        // Upright as far as the ladder, and only then up: whoever rose on the way there walked on air.
        const WALKS: f32 = 0.5;
        // And close to it by then: whoever still came nearer on the first rungs hung far back from them.
        let n = (k / 0.7).min(1.0);
        let there = a.lerp(b, n * n * (3.0 - 2.0 * n)) + out * (k3 - k2);
        (eye.x, eye.z) = (there.x, there.z);
        let k = ((k - WALKS) / (1.0 - WALKS)).max(0.0);
        let (k2, k3) = (k * k, k * k * k);
        let up = 3.0 * k2 - 2.0 * k3;
        // The sand rises on the way: the eye goes up with it, or one comes to the ladder squatting.
        let not = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities(aboard.ship.into_iter().chain([body]));
        let sand = |at: Vec3| space.cast_ray(at.with_y(a.y - 0.6), Dir3::NEG_Y, 2.2, true, &not).filter(|h| h.normal.y > 0.5 && h.distance > 0.0).map(|h| -h.distance);
        let rises = sand(eye).zip(sand(a)).map_or(0.0, |(here, there)| (here - there).clamp(-0.6, 0.6));
        eye.y = a.y + rises * (1.0 - up) + (b.y - a.y) * up + out.y * (1.0 - WALKS) * (k3 - k2);
    }
    if aboard.outside && aboard.seated() {
        // Behind her one doesn't go round with the seat when she rolls.
        eye = at.translation + ship.craft.level() * PILOT;
    }
    if along > 0.0 && along < WHEN[2] && side > 0.0 && by == WayOut::Side {
        // Hand over hand.
        eye += at.rotation * Vec3::Z * (along * 12.0).sin() * 0.025;
        let rung = (along / 0.22) as u32;
        if rung != aboard.rungs {
            aboard.rungs = rung;
            ui.write(ToUi::Sound { what: "rung", gain: 0.4, way: [0.0, -1.0, 0.0] });
        }
    }
    if !aboard.seated() {
        // Look at the ladder, then ahead. Whoever moves the mouse adds to it.
        let (want, sure) = if by == WayOut::Wing { (Vec2::new(steps_over_wing(along).1 * side, -0.45), 5.0) } else { looks(i, aboard.leaving, side) };
        let e = 1.0 - (-sure * dt).exp();
        intent.yaw += super::flight::between(intent.yaw, ship.craft.heading + want.x) * e;
        intent.pitch += (want.y - intent.pitch) * e;
    }
    motion.pos = eye - Vec3::Y * (EYE_HEIGHT - HALF_HEIGHT);
    motion.vel = Vec3::ZERO;
    if aboard.leaving && aboard.at <= 0.0 {
        *mode = MoveMode::Walk;
        *motion = Motion::standing_at(aboard.to + Vec3::Y * 0.03);
        aboard.ship = None;
    }
}

/// What a feeler beside the straight way back met: how far off, and whether it is the same thing that stands in that way.
type Beside = Option<(f32, bool)>;

/// Whether what stands `off` in the way of the eye is a wall, by what the feelers to its left, to its right and above it met: it
/// is itself as wide as that, or closed on both sides. A trunk or a mast goes by, whatever else stands about.
fn is_wall(off: f32, left: Beside, right: Beside, above: Beside) -> bool {
    let same = [left, right, above].into_iter().flatten().filter(|(_, same)| *same).count();
    let level = |b: Beside| b.is_some_and(|(far, _)| (far - off).abs() < 0.8);
    same >= 2 || (level(left) && level(right))
}

/// How far back from `from` the eye behind a ship can stand, `want` at most. Every trunk that went by behind her used to throw it to
/// her bow and back. `wide` is how far aside and above it feels whether what is in its way is a wall.
pub(super) fn eye_has(space: &SpatialQuery, filter: &SpatialQueryFilter, from: Vec3, back: Vec3, want: f32, wide: [f32; 2]) -> f32 {
    const BALL: f32 = 0.35;
    let Ok(way) = Dir3::new(back) else { return want };
    let ball = Collider::sphere(BALL);
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X) * wide[0];
    // One thing after another: behind a trunk there may be a cliff.
    let mut others = filter.clone();
    let mut nearest = want;
    for _ in 0..6 {
        let Some(hit) = space.cast_shape(&ball, from, Quat::IDENTITY, way, &ShapeCastConfig::from_max_distance(want), &others) else { break };
        let [left, right, above] = [-side, side, Vec3::Y * wide[1]].map(|off| space.cast_ray(from + off, way, want, true, filter).map(|h| (h.distance, h.entity == hit.entity)));
        if is_wall(hit.distance, left, right, above) {
            return hit.distance;
        }
        nearest = nearest.min(hit.distance);
        others.excluded_entities.insert(hit.entity);
    }
    // Only not inside a trunk: rather a little nearer.
    let free = |far: f32| space.shape_intersections(&ball, from + way * far, Quat::IDENTITY, filter).is_empty();
    (0..6).map(|i| want - i as f32 * 0.8).find(|far| *far >= nearest && free(*far)).unwrap_or(nearest)
}

/// From the seat, or from behind her: V changes.
pub(super) fn outlook(
    time: Res<Time>,
    mut intent: ResMut<PlayerIntent>,
    (mut aboard, switches): (ResMut<Aboard>, Res<Switches>),
    mut view: ResMut<Outlook>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    player: Single<Entity, With<Player>>,
    ships: Query<(&Ship, &Transform)>,
) {
    let changed = std::mem::take(&mut intent.change_view);
    let Some((ship, at)) = aboard.ship.and_then(|s| ships.get(s).ok()) else {
        *view = default();
        return;
    };
    if changed && aboard.seated() {
        aboard.outside ^= true;
    }
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    let c = &ship.craft;
    let out = aboard.outside && aboard.seated();
    let fast = (c.vel.length() / FASTEST).clamp(0.0, 1.0);
    let rough = ship.shaken + if out { 0.0 } else { 0.004 * c.power + 0.010 * fast * fast };
    // The burner: while it still gains one is pressed back, and at full speed one sees wider.
    let push = if c.boost && switches.on("ship_dash") { c.burn * (1.0 - c.vel.length() / c.feels.hurry).max(0.0) * smooth((c.vel.length() - 4.0) / 10.0) } else { 0.0 };
    let dash = if switches.on("ship_dash") { c.burn * smooth((c.vel.length() - c.feels.cruise) / (c.feels.hurry - c.feels.cruise)) } else { 0.0 };
    let rough = rough + 0.35 * push + 0.12 * dash;
    let wide = c.feels.wider * dash;
    view.wide += (wide - view.wide) * (1.0 - (-5.0 * dt).exp());
    if view.wide < 1e-4 {
        view.wide = 0.0;
    }
    // How far round she is drawn just now: the steps of flying are coarser than the pictures.
    let round = {
        let q = c.level().inverse() * at.rotation;
        2.0 * q.z.atan2(q.w)
    };
    // In the seat one goes round with her, or she would turn round one's head; behind her the horizon only tips.
    let rolls = if c.whirl() == 0.0 { 0.0 } else if out { -c.whirl().signum() * c.feels.tips * (1.0 - round.cos()) * 0.5 } else { round };
    view.lean = c.bank * if out { 0.25 } else { 0.7 } + rolls;
    view.shake = Vec3::new((t * 47.0).sin(), (t * 61.0 + 1.0).sin(), (t * 53.0 + 2.0).sin()) * rough * 0.05;
    if !out {
        view.shake.z += 0.05 * push;
    }
    let mut want = if out { 8.6 + 3.6 * fast + c.feels.back * push + 1.6 * dash } else { 0.0 };
    if out {
        // No wall may come between her and the eye.
        let filter = SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT);
        let from = at.transform_point(PILOT) + Vec3::Y * 1.0;
        want = eye_has(&space, &filter, from, *camera.back(), want, [1.4, 1.2]);
    }
    let rate = if want < view.behind { 14.0 } else { 3.5 };
    view.behind += (want - view.behind) * (1.0 - (-rate * dt).exp());
    if !out && view.behind < 0.02 {
        view.behind = 0.0;
    }
    view.above = view.behind * 0.17;
}

fn work_parts(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    aboard: Res<Aboard>,
    ships: Query<(Entity, &Ship)>,
    mut parts: Query<(&Moving, &Built, &ChildOf, &mut Transform), Without<Ship>>,
    throats: Query<&Throat>,
    mut painted: ResMut<Assets<Painted>>,
    mut shone: Local<Option<f32>>,
    mut needles: Local<[f32; 4]>,
) {
    let dt = time.delta_secs();
    for (moving, built, parent, mut at) in &mut parts {
        let Ok((entity, ship)) = ships.get(parent.parent()) else { continue };
        let c = &ship.craft;
        let mine = aboard.ship == Some(entity) && aboard.seated();
        let mut to = built.0;
        match moving {
            Moving::Pod(side) => {
                // Nozzles down to hang, back to go; one a little ahead of the other to turn.
                let hang = (1.0 - c.cruise) * if c.footing == Footing::Air { 1.48 } else { 1.48 * (0.25 + 0.75 * (c.power * 2.2).min(1.0)) };
                let push = (c.vel.dot(c.fore()) * -0.018).clamp(-0.25, 0.25) * (1.0 - c.cruise);
                to.rotation *= Quat::from_rotation_x(hang + push + side * c.turn * 0.12);
            }
            Moving::Leg => {
                // Up and in, until the feet lie inside the hull.
                let away = 1.0 - smooth(c.legs);
                to.translation.y += 0.98 * away - c.sag * c.legs;
                to.translation.x -= 0.56 * away * built.0.translation.x.signum() * (built.0.translation.x.abs() > 0.1) as u8 as f32;
            }
            Moving::Hood => {
                let k = smooth(ship.hood);
                to.translation += Vec3::new(0.0, 0.17 * (k * 5.0).min(1.0), 1.20 * k);
            }
            Moving::Ladder => {
                let out = c.footing != Footing::Air && c.power < 0.45 && c.legs > 0.9 || aboard.ship == Some(entity) && !mine;
                to.scale.y = at.scale.y + ((if out { 1.0 } else { 0.10 }) - at.scale.y) * (1.0 - (-4.0 * dt).exp());
            }
            Moving::Stick => {
                let (ahead, turn) = if mine { (intent.travel.z, c.turn) } else { (0.0, 0.0) };
                let to_be = built.0.rotation * stick_leans(ahead, turn, c.nose);
                to.rotation = at.rotation.slerp(to_be, 1.0 - (-9.0 * dt).exp());
            }
            Moving::Lever => to.rotation *= Quat::from_rotation_x(0.55 - 1.15 * c.power),
            Moving::Needle(which) => {
                let i = *which as usize;
                let want = match which {
                    0 => 2.356 - 4.712 * (c.vel.length() / 40.0).min(1.0),
                    1 => 2.356 - 4.712 * (ship.high / 150.0).clamp(0.0, 1.0).sqrt(),
                    2 => 2.356 - 4.712 * c.power.min(1.0),
                    _ => c.heading,
                };
                needles[i] += super::flight::between(needles[i], want) * (1.0 - (-6.0 * dt).exp());
                to.rotation *= Quat::from_rotation_z(needles[i] + (time.elapsed_secs() * 31.0 + i as f32).sin() * 0.008 * c.power);
            }
        }
        at.set_if_neq(to);
    }
    // Dull when cold; alight and breathing when they work, blue like the jets
    // (jet.wesl). Where is painted: `throat` in petrel_paint.py.
    let Some((_, ship)) = ships.iter().next() else { return };
    let p = ship.craft.power;
    let glow = p * p * (0.35 + 1.35 * ship.craft.burn) * (1.0 + 0.09 * (time.elapsed_secs() * 23.0).sin());
    if shone.is_none_or(|s| (glow - s).abs() > 0.01) && !throats.is_empty() {
        *shone = Some(glow);
        for throat in &throats {
            if let Some(mut paint) = painted.get_mut(&throat.0) {
                paint.base.emissive = LinearRgba::rgb(0.7 * glow, 2.6 * glow, 6.0 * glow);
            }
        }
    }
}

/// The lamp under the dash comes on with the others; by day it is not drawn at all.
fn light_panel(time: Res<Time>, now: Option<Res<Now>>, ships: Query<&Ship>, mut lit: Query<(Ref<Dusk>, &mut Visibility)>, mut paints: ResMut<Assets<StandardMaterial>>, mut was: Local<f32>) {
    let steady = ships.iter().next().map_or(1.0, |s| s.current(time.elapsed_secs()));
    let lamp = now.map_or(0.0, |n| n.lamps[0]) * steady;
    let turned = (lamp - *was).abs() > 0.004 || (lamp != *was && (lamp == 0.0 || lamp == 1.0));
    for (dusk, mut shown) in &mut lit {
        if !turned && !dusk.is_added() {
            continue;
        }
        shown.set_if_neq(if lamp > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(mut paint) = paints.get_mut(&dusk.0) {
            paint.base_color = (dusk.1 * (PANEL * lamp)).with_alpha(1.0).into();
        }
    }
    if turned {
        *was = lamp;
    }
}

/// Her small things from near by, a plainer ship from afar.
fn plainer(camera: Single<&GlobalTransform, With<PlayerCamera>>, ships: Query<&GlobalTransform, With<Ship>>, mut parts: Query<(&Seen, &mut Visibility)>, mut beyond: Local<[bool; 2]>) {
    let Some(ship) = ships.iter().next() else { return };
    let far = camera.translation().distance(ship.translation());
    for (k, limit) in [SMALL_THINGS, PLAINER].into_iter().enumerate() {
        beyond[k] = far >= if beyond[k] { limit } else { limit + SLACK };
    }
    let past = |limit: f32| if limit == SMALL_THINGS { beyond[0] } else if limit == PLAINER { beyond[1] } else { limit <= 0.0 };
    for (seen, mut shown) in &mut parts {
        shown.set_if_neq(if past(seen.0) && !past(seen.1) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What the page needs for her sound and for the line at the bottom.
fn report(
    time: Res<Time>,
    (aboard, intent, feel): (Res<Aboard>, Res<PlayerIntent>, Option<Res<Feel>>),
    view: Res<Outlook>,
    camera: Single<&Transform, With<PlayerCamera>>,
    ships: Query<(Entity, &Ship)>,
    mut wait: Local<f32>,
    (mut quiet, mut boosted): (Local<bool>, Local<bool>),
    mut ui: MessageWriter<ToUi>,
) {
    *wait -= time.delta_secs();
    let Some((entity, ship)) = ships.iter().next().filter(|(_, s)| *wait <= 0.0 || s.craft.boost != *boosted) else { return };
    *wait = 0.1;
    let c = &ship.craft;
    *boosted = c.boost;
    let mine = aboard.ship == Some(entity) && aboard.seated();
    if c.power < 0.01 && !mine {
        if *quiet {
            return;
        }
        *quiet = true;
    } else {
        *quiet = false;
    }
    let off = c.pos + Vec3::Y * 1.4 - camera.translation;
    let far = if mine { view.behind } else { off.length() };
    ui.write(ToUi::Engine {
        power: if *quiet { 0.0 } else { c.power },
        burn: if *quiet { 0.0 } else { c.burn },
        speed: c.vel.length(),
        high: ship.high,
        near: 1.0 / (1.0 + (far / 16.0).powi(2)),
        way: if mine && view.behind < 1.0 { [0.0, 0.2, 1.0] } else { off.normalize_or(Vec3::Y).to_array() },
        aboard: mine,
        inside: mine && view.behind < 1.0,
        boost: c.boost && !*quiet,
        louder: feel.as_ref().map_or(1.0, |f| f.get("ship.burner_loud", 1.0)) - 1.0,
        deep: feel.as_ref().map_or(1.0, |f| f.get("ship.bass", 1.0)) - 1.0,
        throttle: if mine { intent.travel.z } else { 0.0 },
        roll: c.whirl(),
        under: c.footing == Footing::Under,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_closes_round_the_hoop_of_her_screen() {
        // Two places in the middle of its tube, from her model.
        let (low, high) = (Vec3::new(-0.655, 1.35, -1.54), Vec3::new(-0.56, 1.50, -1.54));
        let (grip, up) = (ON_RIM[0] + HOOP[0], (high - low).normalize());
        let off = (grip - low) - up * (grip - low).dot(up);
        assert!(off.length() < 0.012, "beside the tube: {off}");
        assert!(HOOP[1].normalize().dot(up) > 0.99);
    }

    #[test]
    fn body_and_eyes_go_the_same_way_on_both_sides() {
        for side in [1.0, -1.0] {
            for i in 0..=100 {
                let at = WHEN[1] + (WHEN[4] - WHEN[1]) * i as f32 / 100.0;
                let part = (0..4).find(|i| at < WHEN[i + 1]).unwrap_or(3);
                let body = -std::f32::consts::FRAC_PI_2 * (1.0 - steps_in(at).1) * side;
                let off = (looks(part, true, side).0.x - body).abs();
                assert!(off < 1.0, "side {side}, at {at:.2}: eyes {off:.2} from where the body goes");
            }
        }
    }

    #[test]
    fn one_steps_over_her_rim_with_legs_as_long_as_they_are() {
        let (from, to) = (OFF_LADDER, WHEN[4]);
        let eye = |at: f32| {
            let i = if at < WHEN[3] { 2 } else { 3 };
            let k = (at - WHEN[i]) / (WHEN[i + 1] - WHEN[i]);
            let (a, b, into) = (WAY_IN[i], WAY_IN[i + 1], (WAY_IN[i + 1] - WAY_IN[i - 1]) * 0.5);
            let out = if i == 3 { Vec3::ZERO } else { (WAY_IN[i + 2] - a) * 0.5 };
            let (k2, k3) = (k * k, k * k * k);
            a * (2.0 * k3 - 3.0 * k2 + 1.0) + into * (k3 - 2.0 * k2 + k) + b * (3.0 * k2 - 2.0 * k3) + out * (k3 - k2)
        };
        let mut last = steps_in(from).0;
        assert!(last[0].distance(ON_TOP[0]) < 1e-4 && last[1].distance(ON_TOP[1]) < 1e-4);
        for i in 0..=120 {
            let at = from + (to - from) * i as f32 / 120.0;
            let (feet, turned) = steps_in(at);
            let turn = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2 * (1.0 - turned));
            for leg in 0..2 {
                let hip = eye(at) + turn * Vec3::new(if leg == 0 { -0.09 } else { 0.09 }, -0.735, 0.08);
                let foot = feet[leg];
                assert!(hip.distance(foot) < 0.90, "leg {leg} at {at:.2}: {:.2} m", hip.distance(foot));
                assert!((foot.x + 0.68).abs() > 0.10 || foot.y > 1.25, "foot {leg} in the rim at {at:.2}: {foot}");
                assert!(foot.y < hip.y + 0.22, "foot {leg} up at the chest at {at:.2}");
                let fast = foot.distance(last[leg]) * 120.0 / (to - from);
                assert!(fast < 6.2, "foot {leg} jumps at {at:.2}: {fast:.1} m/s");
            }
            assert!(feet[0].distance(ON_TOP[0]) < 0.03 || feet[1].distance(INSIDE) < 0.03 || at > 2.23, "no foot stands at {at:.2}");
            assert!(eye(at).x < -0.85 || eye(at).z > -1.30, "through the hoop at {at:.2}");
            let reach = |i: usize| (eye(at) + turn * Vec3::new([-0.17, 0.17][i], -0.26, 0.08)).distance(ON_RIM[i]);
            assert!(!(1.45..2.1).contains(&at) || reach(0).min(reach(1)) < 0.62, "nothing to hold on to at {at:.2}: {:.2} and {:.2} m", reach(0), reach(1));
            last = feet;
        }
        assert!(last[0].distance(PEDALS * Vec3::new(-1.0, 1.0, 1.0)) < 1e-4 && last[1].distance(PEDALS) < 1e-4, "{last:?}");
    }

    #[test]
    fn only_her_wings_are_got_out_over_as_wings() {
        for (place, wing) in places_to_stand() {
            // As low as the look down reaches beside her, and up to a rock one just still stands on.
            let heights: Vec<f32> = if wing { vec![1.45, 1.61, 1.75] } else { (0..=30).map(|i| 1.0 - i as f32 * 0.1).collect() };
            for y in heights {
                let feet = place.with_y(y);
                let by = WayOut::to(feet);
                assert_eq!(by == WayOut::Wing, wing, "{feet}: {by:?}");
                if by == WayOut::Side {
                    assert!(feet.z.abs() < 4.0 && y <= 0.5, "{feet}");
                }
            }
        }
    }

    #[test]
    fn one_gets_out_over_her_wing_on_ones_feet() {
        let way = [ON_WING + Vec3::Y * (EYE_HEIGHT - 0.09), OVER_WING[0], OVER_WING[1], OVER_WING[2], PILOT];
        let eye = |at: f32| {
            let i = (0..4).find(|i| at < WHEN[i + 1]).unwrap_or(3);
            let k = (at - WHEN[i]) / (WHEN[i + 1] - WHEN[i]);
            let into = if i == 0 { Vec3::ZERO } else { (way[i + 1] - way[i - 1]) * 0.5 };
            let out = if i == 3 { Vec3::ZERO } else { (way[i + 2] - way[i]) * 0.5 };
            let (k2, k3) = (k * k, k * k * k);
            way[i] * (2.0 * k3 - 3.0 * k2 + 1.0) + into * (k3 - 2.0 * k2 + k) + way[i + 1] * (3.0 * k2 - 2.0 * k3) + out * (k3 - k2)
        };
        let step = WHEN[4] / 135.0;
        let mut last = steps_over_wing(WHEN[4]).0;
        assert!(last[0].distance(PEDALS * Vec3::new(-1.0, 1.0, 1.0)) < 1e-4 && last[1].distance(PEDALS) < 1e-4);
        for i in 0..=135 {
            let at = WHEN[4] - step * i as f32;
            let (feet, turned) = steps_over_wing(at);
            let turn = Quat::from_rotation_y(turned);
            let mut moving = 0;
            for leg in 0..2 {
                let hip = eye(at) + turn * Vec3::new(if leg == 0 { -0.09 } else { 0.09 }, -0.735, 0.08);
                let (foot, fast) = (feet[leg], feet[leg].distance(last[leg]) / step);
                assert!(hip.distance(foot) < 0.92, "leg {leg} at {at:.2}: {:.2} m", hip.distance(foot));
                assert!(foot.y < hip.y + 0.15, "foot {leg} up at the chest at {at:.2}");
                assert!((foot.x + 0.68).abs() > 0.10 || foot.y > 1.22, "foot {leg} in the rim at {at:.2}: {foot}");
                assert!(foot.x > -0.9 || foot.z < 0.0 || foot.y > 1.60, "foot {leg} in the wing at {at:.2}: {foot}");
                assert!(fast < 7.0, "foot {leg} jumps at {at:.2}: {fast:.1} m/s");
                moving += (fast > 0.5) as u32;
            }
            assert!(moving < 2 || (1.60..1.90).contains(&at), "no foot stands at {at:.2}");
            // The posts of her hood go as far out as 0.73 m.
            assert!(eye(at).z < -0.45 || eye(at).x < -0.95, "through the hood at {at:.2}: {}", eye(at));
            last = feet;
        }
        assert!(last[0].lerp(last[1], 0.5).distance(ON_WING) < 1e-4);
    }
    use crate::player::motion::tests::{block, world};
    use bevy::ecs::system::RunSystemOnce;

    /// Before what stands behind her the eye comes to rest so many metres off, when it would like to be ten.
    fn far(solids: Vec<(Collider, Transform)>) -> f32 {
        world(solids).world_mut().run_system_once(|space: SpatialQuery| eye_has(&space, &SpatialQueryFilter::default(), Vec3::Y * 4.0, Vec3::Z, 10.0, [1.4, 1.2])).unwrap()
    }

    #[test]
    fn trunks_go_by_between_her_and_the_eye_and_walls_do_not() {
        let trunk = |z: f32| block(Vec3::new(0.7, 12.0, 0.7), Vec3::new(0.2, 5.0, z));
        assert_eq!(far(vec![]), 10.0);
        assert_eq!(far(vec![trunk(4.0)]), 10.0, "a trunk half way");
        assert_eq!(far(vec![trunk(2.0), block(Vec3::new(0.7, 12.0, 0.7), Vec3::new(1.4, 5.0, 6.0))]), 10.0, "two, one of them aside: the other side is free");
        let wood = (0..9).map(|i| block(Vec3::new(0.7, 12.0, 0.7), Vec3::new((i % 3) as f32 * 1.4 - 1.2, 5.0, 1.5 + i as f32 * 0.9))).collect();
        assert!(far(wood) > 7.0, "a dense wood");
        let near = far(vec![trunk(10.0)]);
        assert!((8.0..9.4).contains(&near), "not inside the trunk: {near}");
        let wall = far(vec![block(Vec3::new(12.0, 12.0, 1.0), Vec3::new(0.0, 5.0, 5.0))]);
        assert!((3.9..4.3).contains(&wall), "before the wall: {wall}");
        let behind = far(vec![trunk(2.0), block(Vec3::new(12.0, 12.0, 1.0), Vec3::new(0.0, 5.0, 7.0))]);
        assert!((5.9..6.3).contains(&behind), "a wall behind a trunk: {behind}");
        let corner = far(vec![block(Vec3::new(6.0, 12.0, 1.0), Vec3::new(2.9, 5.0, 5.0))]);
        assert!(corner < 4.3, "a wall that ends beside her is one: {corner}");
    }
}
