//! Things one holds and uses: a sword first (the owner's note 61), then the portal gun and the laser rifle (56, 57).
//! G takes one from its place and puts it back there, Z or the wheel puts it away and draws it, the left mouse button
//! uses it (held down: a heavy blow), the right one blocks. How it moves is in `swing.rs`; here is what it strikes.
//! Whoever wants to be struck reads `Struck`.

use avian3d::prelude::*;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::boat::Boat;
use super::draw::{Draw, Off, manner};
use super::hearing::heard;
use super::apart::Apart;
use super::holds::Near;
use super::holster::OnBody;
use super::loose::{Hands, Loose};
use super::origin::Origin;
use super::painted::{Kind, Painted, PaintedLight};
use super::smithy::Peg;
use super::swing::{AXE, Blow, HAMMER, Heft, Pose, SWORD, Sway, Swing, Told};
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use super::{Burst, Dust, Splash, Struck, pseudo_rand};
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::feel::Feel;
use crate::messages::{ToGame, ToUi};
use crate::player::motion::{Motion, met_by_blows};
use crate::player::moves::Moves;
use crate::player::{CameraSystems, MoveMode, Player, PlayerCamera, PlayerIntent};
use crate::player::swim::Swim;
use crate::state::AppState;
use crate::switches::{Switch, Switches};

/// The post and the sword beside it, from the middle of the workshop's round.
pub(super) const POST: Vec2 = Vec2::new(3.4, -3.0);
const RACK: Vec3 = Vec3::new(0.95, 0.0, 0.35);
const TALL: f32 = 1.75;
/// As far as one reaches for it.
const REACH: f32 = 2.3;
/// What stands no further from the eye than this is struck, if one looks at it, give or take so much to the side.
/// The arm goes out as far as the blade needs to get there, but no further than the sleeve is long: `gloves.rs`.
const STRIKES: f32 = 2.0;
const BESIDE: f32 = 0.24;
pub(super) const REACHES_OUT: f32 = 0.30;
/// Where along the blade it is felt for what it meets.
const FEELS: [f32; 4] = [0.30, 0.52, 0.72, 0.95];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Place {
    Rack,
    Hand,
    Belt,
}

/// Whatever one can take along: blades here, guns in `portal_gun.rs`, the book in `spells.rs`.
#[derive(Component)]
pub struct Carried {
    /// As its peg is called in the smithy, and which one it is, for the order in which they are drawn.
    pub(super) name: &'static str,
    pub(super) one: usize,
    pub(super) place: Place,
    /// Where it belongs. Axe and hammer have no place without a smithy, and then they are not there.
    pub(super) rack: Option<Transform>,
    /// How far it has come into the hand, or out of it.
    pub(super) draw: Draw,
    /// How one holds it now, as the eye sees it, before the hand sways and before `draw`.
    pub(super) pose: Pose,
}

/// What is to be in the hand. What is there goes first, then this comes.
#[derive(Resource, Default)]
struct Wanted {
    one: Option<usize>,
    /// This one is laid back in its place, instead of being put away.
    lay: Option<usize>,
    /// What `change` has put into the hand. If something else is there, somebody has put it there by hand.
    was: Option<usize>,
}

/// The lights of a thing, which wake as it comes up: each paint, and how bright it is when awake.
#[derive(Component)]
pub(super) struct Glows {
    pub paints: Vec<(Handle<Painted>, LinearRgba)>,
    pub now: f32,
}

/// Where an empty hand hangs, as the eye sees it.
pub(super) const HANGS: Vec3 = Vec3::new(0.25, -0.86, 0.02);
/// So many different ones there are.
const ALL: usize = 7;

impl Carried {
    pub(super) fn new(name: &'static str, one: usize, rack: Option<Transform>) -> Self {
        Self { name, one, place: Place::Rack, rack, draw: Draw::default(), pose: manner(name).rest }
    }

    /// What one would say of it, if it is in the hand.
    pub fn held(&self) -> Option<&'static str> {
        (self.place == Place::Hand).then_some(if self.name == "Hammer" { "War_Hammer" } else { self.name })
    }

    /// For a film: whatever hangs in its place is taken along.
    #[cfg(feature = "autotest")]
    pub fn carry(&mut self) {
        if self.place == Place::Rack {
            self.place = Place::Belt;
        }
    }

    /// For a picture: "Axe cut" is the axe in the hand; without a name it is the sword; "rack" puts all in their places.
    #[cfg(feature = "autotest")]
    pub fn show(&mut self, what: &str, at: &mut Transform) {
        if let (true, Some(rack)) = (what == "rack", self.rack) {
            *at = rack;
        }
        let name = what.split_once(' ').map_or("Sword", |(name, _)| name);
        self.draw = Draw::default();
        self.place = if what == "rack" { Place::Rack } else if name == self.name { Place::Hand } else { Place::Belt };
    }
}

#[derive(Component)]
pub struct Tool {
    heft: Heft,
    swing: Swing,
    sway: Sway,
    /// Where the edge was a moment ago.
    edge: Option<[Vec3; 4]>,
    /// This blow has struck, or gone into water, already.
    done: bool,
    wet: bool,
    /// Where the tip was, from the eye, and whether it was heard: for the sound of the air round it.
    tip: Option<(Vec3, bool)>,
    /// How far the arm reaches out, for what stands a little too far off.
    out: f32,
    /// For a picture: it stays as it is.
    still: bool,
}

impl Tool {
    /// Held for a picture as in one moment of a blow: "held", "drawn", "cut", "heavy" or "block"; anything else: in its place.
    #[cfg(feature = "autotest")]
    pub fn show(&mut self, what: &str) {
        let what = what.split_once(' ').map_or(what, |(_, what)| what);
        (self.swing, self.still) = (Swing::default(), true);
        let mut run = |told: Told, steps: u32| (0..steps).for_each(|_| self.swing.step(&self.heft, told, 1.0 / 120.0));
        let pressed = Told { pressed: true, held: true, ..default() };
        match what {
            "drawn" => { run(pressed, 1); run(Told { held: true, ..default() }, 16) }
            "cut" => { run(pressed, 1); run(default(), 23) }
            "heavy" => { run(pressed, 1); run(Told { held: true, ..default() }, 90) }
            "block" => run(Told { block: true, ..default() }, 40),
            _ => {}
        }
    }
}

#[derive(Component, Default)]
struct Post {
    lean: Vec2,
    speed: Vec2,
    struck: u32,
}

/// The part of it that shakes.
#[derive(Component)]
struct Shakes;

#[derive(Component)]
struct Straw {
    speed: Vec3,
    spin: Vec3,
    age: f32,
    lies: bool,
    floor: f32,
}

#[derive(Resource)]
struct Bundle {
    straw: Handle<Mesh>,
    look: Handle<Painted>,
}

/// When it is settled what is seen of all that one carries.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Shows;

/// When what one holds in the hand is where it belongs in this picture.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Holds;

pub struct InHandPlugin;

impl Plugin for InHandPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wanted>().add_systems(PreUpdate, move_along).add_systems(OnEnter(AppState::Building), send_for).add_systems(
            Update,
            (
                set_up.run_if(resource_exists::<Models>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)),
                (hang, take, change, wake).chain().before(super::stones::throw).in_set(crate::state::Playing),
                (show.in_set(Shows), wield.in_set(Holds), shake, fly).chain().after(CameraSystems).in_set(crate::state::Playing),
            ),
        );
    }
}

/// Where each thing belongs is kept as a place, so it moves with the middle of the numbers.
fn move_along(mut things: Query<&mut Carried>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        things.iter_mut().filter_map(|t| t.into_inner().rack.as_mut()).for_each(|rack| rack.translation -= off);
    }
}

/// The dark wood of what the guns lie on.
pub(super) fn dark_wood(area: &CurrentArea) -> Painted {
    paint(area, Kind::Wood, [0.085, 0.058, 0.038], 0.85, 0.0)
}

pub(super) fn paint(area: &CurrentArea, kind: Kind, [r, g, b]: [f32; 3], rough: f32, metal: f32) -> Painted {
    Painted {
        base: StandardMaterial { base_color: Color::linear_rgb(r, g, b), perceptual_roughness: rough, metallic: metal, fog_enabled: false, ..default() },
        extension: PaintedLight::new(area, kind),
    }
}

/// What one can hold, and the post it is tried on, from `models/weapons` (claude).
#[derive(Resource)]
struct Models([Handle<Gltf>; 4]);
const FILES: [&str; 4] = ["things/sword.glb", "things/axe.glb", "things/hammer.glb", "things/post.glb"];
const WEAPONS: [(&str, Heft); 3] = [("Sword", SWORD), ("Axe", AXE), ("Hammer", HAMMER)];

/// The post the sword leans on where there is no smithy.
#[derive(Component)]
struct Stand;

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    commands.remove_resource::<Models>();
    if area.def.tiles && switches.on("sword") {
        commands.insert_resource(Models(FILES.map(|file| assets.load(file))));
    }
}

/// Everything a file draws, by the name of the thing it belongs to.
pub(super) fn pieces(gltf: &Gltf, paints: &HashMap<AssetId<GltfMaterial>, Handle<Painted>>, nodes: &Assets<GltfNode>, shapes: &Assets<GltfMesh>) -> Vec<(String, Handle<Mesh>, Handle<Painted>, Transform)> {
    let mut all = vec![];
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)) {
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            if let Some(paint) = part.material.as_ref().and_then(|m| paints.get(&m.id())) {
                all.push((node.name.clone(), part.mesh.clone(), paint.clone(), node.transform));
            }
        }
    }
    all
}

fn set_up(
    mut commands: Commands,
    there: Query<(), With<Tool>>,
    (land, plans, raws, origin): (Res<Land>, Res<Assets<Plan>>, Res<Assets<Raw>>, Res<Origin>),
    (area, models, assets): (Res<CurrentArea>, Res<Models>, Res<AssetServer>),
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    (mut meshes, mut painted): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>),
) {
    if !there.is_empty() || !models.0.iter().all(|m| assets.is_loaded_with_dependencies(m)) {
        return;
    }
    let [Some(sword_file), Some(axe_file), Some(hammer_file), Some(post_file)] = [0, 1, 2, 3].map(|i| gltfs.get(&models.0[i])) else { return };
    let Some(plan) = plans.get(&land.plan) else { return };
    let Some(middle) = plan.place("workshop") else { return };
    // Not before the ground there has come.
    let Some(ground) = land.spot(plan, &raws, middle + POST) else { return };
    let off = origin.here(IVec2::ZERO);
    let foot = Vec3::new(middle.x + POST.x + off.x, ground.high, middle.y + POST.y + off.y);

    let mut look = |kind, colour, rough, metal| painted.add(paint(&area, kind, colour, rough, metal));
    let wood = look(Kind::Wood, [0.16, 0.11, 0.07], 0.85, 0.0);
    let straw = look(Kind::Plain, [0.40, 0.28, 0.10], 0.9, 0.0);
    let files = [sword_file, axe_file, hammer_file, post_file];
    let paints = [0, 1, 2, 3].map(|i| (FILES[i], files[i])).map(|(file, gltf)| super::yard::paints(file, gltf, &assets, &looks, &mut painted, &area));
    let mut mesh = |m: Mesh| meshes.add(m);

    let rack = Transform::from_translation(foot + RACK + Vec3::Y * 0.80).with_rotation(Quat::from_rotation_x(std::f32::consts::PI) * Quat::from_rotation_z(0.10));
    commands.spawn(((InArea, Layer::Things), Stand, Name::new("Sword_Stand"), Switch::new("sword"), Transform::from_translation(foot + RACK + Vec3::new(0.10, 0.40, 0.0)), Mesh3d(mesh(Cuboid::new(0.09, 0.90, 0.09).into())), MeshMaterial3d(wood.clone()), RigidBody::Static, Collider::cuboid(0.09, 0.90, 0.09)));
    let pieces = |gltf: &Gltf, paints: &HashMap<AssetId<GltfMaterial>, Handle<Painted>>| pieces(gltf, paints, &nodes, &shapes).into_iter().map(|(_, mesh, paint, at)| (mesh, paint, at)).collect::<Vec<_>>();
    for (one, (name, heft)) in WEAPONS.into_iter().enumerate() {
        let rack = (one == 0).then_some(rack);
        let weapon = commands
            .spawn((
                (InArea, Layer::Things),
                Name::new(name),
                Switch::new("sword"),
                Carried::new(name, one, rack),
                Tool { heft, swing: default(), sway: default(), edge: None, done: false, wet: false, tip: None, out: 0.0, still: false },
                rack.unwrap_or_default(),
                Visibility::Hidden,
            ))
            .id();
        for (shape, paint, at) in pieces(files[one], &paints[one]) {
            commands.spawn((Mesh3d(shape), MeshMaterial3d(paint), at, NotShadowCaster, ChildOf(weapon)));
        }
    }

    let post = commands
        .spawn(((InArea, Layer::Things), Name::new("Practice_Post"), Switch::new("sword"), Post::default(), Transform::from_translation(foot), Visibility::default(), RigidBody::Static, Collider::compound(vec![(Vec3::Y * TALL / 2.0, Quat::IDENTITY, Collider::cylinder(0.13, TALL))])))
        .id();
    let shaking = commands.spawn((Shakes, Transform::default(), Visibility::default(), ChildOf(post))).id();
    for (shape, paint, at) in pieces(post_file, &paints[3]) {
        commands.spawn((Mesh3d(shape), MeshMaterial3d(paint), at, ChildOf(shaking)));
    }
    commands.insert_resource(Bundle { straw: mesh(Cuboid::new(0.007, 0.16, 0.004).into()), look: straw });
}

/// Each to its peg in the smithy, once that stands.
fn hang(mut commands: Commands, pegs: Query<(&Peg, &Transform), Without<Carried>>, mut tools: Query<(&mut Carried, &mut Transform)>, stands: Query<Entity, With<Stand>>) {
    for (peg, at) in &pegs {
        let Some((mut tool, mut now)) = tools.iter_mut().find(|(t, _)| t.name == peg.0) else { continue };
        if tool.rack == Some(*at) {
            continue;
        }
        tool.rack = Some(*at);
        if tool.place == Place::Rack {
            *now = *at;
        }
        if tool.one == 0 {
            stands.iter().for_each(|old| commands.entity(old).despawn());
        }
    }
}

/// What has a stand of its own in the laboratory, and what it lies on until that is there.
pub(super) trait Kept: Component {
    const STAND: &'static str;
    type Until: Component;
}

/// All that is called `Stand_...`, noted as it comes: looking for them among all that has a name took longer than the rest.
#[derive(Resource, Default)]
struct Stands(Vec<Entity>);

fn note_stand(new: On<Add<Name>>, names: Query<&Name>, mut stands: ResMut<Stands>) {
    if names.get(new.entity).is_ok_and(|n| n.starts_with("Stand_")) {
        stands.0.push(new.entity);
    }
}

/// Has the thing itself come, or a stand come or moved?
fn stirs<G: Kept>(new: Query<(), Added<G>>, stands: Res<Stands>, moved: Query<(), Changed<GlobalTransform>>) -> bool {
    !new.is_empty() || stands.0.iter().any(|s| moved.contains(*s))
}

/// Brings `G` to its stand.
pub(super) fn keep<G: Kept>(app: &mut App) {
    if !app.world().contains_resource::<Stands>() {
        app.init_resource::<Stands>().add_observer(note_stand);
    }
    app.add_systems(Update, stand::<G>.run_if(stirs::<G>));
}

/// Each to its stand, whichever of the two comes first.
fn stand<G: Kept>(
    mut commands: Commands,
    mut stands: ResMut<Stands>,
    all: Query<(&Name, &GlobalTransform)>,
    names: Query<&Name>,
    mut things: Query<(&mut Carried, &mut Transform), With<G>>,
    until: Query<Entity, With<G::Until>>,
) {
    // Those of the area before are gone.
    if stands.0.iter().any(|s| !names.contains(*s)) {
        stands.0.retain(|s| names.contains(*s));
    }
    let Some((_, at)) = all.iter_many(&stands.0).flatten().filter(|(name, _)| name.as_str() == G::STAND).last() else { return };
    let place = at.compute_transform();
    for (mut thing, mut now) in &mut things {
        thing.rack = Some(place);
        if thing.place == Place::Rack {
            *now = place;
        }
        until.iter().for_each(|old| commands.entity(old).despawn());
    }
}

/// Whether one has one's hands for what one carries. Whoever sits or rides does not, though the thing still counts as being in the hand:
/// it is there again as soon as one gets up.
pub(super) fn free(mode: MoveMode) -> bool {
    matches!(mode, MoveMode::Walk | MoveMode::Fly)
}

/// What is on one's back or belongs nowhere is not seen, nor is what one holds while one sits or rides.
fn show(mode: Single<&MoveMode, With<Player>>, (on, switches): (Res<OnBody>, Res<Switches>), mut tools: Query<(&Carried, &mut Visibility)>) {
    let free = free(**mode);
    let worn = switches.on("things_on_body");
    for (tool, mut seen) in &mut tools {
        let shown = match tool.place {
            Place::Rack => tool.rack.is_some(),
            // What comes out of the bag is not seen until the hand has it.
            Place::Hand if free => tool.draw.hand().is_none() || !tool.draw.goes_round() || on.waits(tool.name),
            _ => worn && on.shows(tool.name),
        };
        seen.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The next of what one carries, and after the last of them empty hands.
fn next(carried: [bool; ALL], now: Option<usize>) -> Option<usize> {
    (now.map_or(0, |n| n + 1)..ALL).find(|n| carried[*n])
}

/// Longer nobody takes to set a thing down, in seconds.
const SETTING_DOWN: f32 = 2.5;

/// Taken from its place and put back there, put away and drawn. One carries as many as one likes, and holds one.
fn take(
    mut intent: ResMut<PlayerIntent>,
    hands: Res<Hands>,
    camera: Single<&Transform, With<PlayerCamera>>,
    tools: Query<&Carried>,
    mut wanted: ResMut<Wanted>,
    mut asks: MessageReader<ToGame>,
    time: Res<Time>,
    // What one gets as soon as the crate stands on the ground, and for how long one waits for that.
    mut after: Local<Option<(usize, f32)>>,
) {
    wanted.adopt(tools.iter().find(|t| t.place == Place::Hand).map(|t| t.one));
    let was = wanted.one;
    let (mut held, mut frees) = (was, false);
    for ask in asks.read() {
        if let ToGame::InHand { what } = ask {
            held = what.as_ref().and_then(|what| tools.iter().find(|t| t.name == what.as_str() && t.place != Place::Rack)).map(|t| t.one);
            // A lantern or a crate in the hands is set down for it, as by the key for that (`reach_out` in loose.rs).
            frees = held.is_some() && hands.0.is_some();
            *after = None;
        }
    }
    if hands.0.is_none() && let Some((one, _)) = after.take() {
        held = Some(one);
    }
    *after = after.map(|(one, left)| (one, left - time.delta_secs())).filter(|a| a.1 > 0.0);
    if intent.grab && hands.0.is_none() {
        // Of what hangs there, and of the place of what one holds: whichever one looks at.
        let at = tools
            .iter()
            .filter(|t| t.place != Place::Belt)
            .filter_map(|t| {
                let to = t.rack?.translation - camera.translation;
                let looks = camera.forward().dot(to.normalize_or_zero());
                (to.length() < REACH && looks > 0.80).then_some((t.one, looks))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((one, _)) = at {
            intent.grab = false;
            held = Some(one).filter(|_| was != Some(one));
            wanted.lay = Some(one).filter(|_| held.is_none());
        }
    }
    if frees {
        intent.grab = true;
        *after = held.take().map(|one| (one, SETTING_DOWN));
    } else if hands.0.is_some() {
        // Two hands for a crate.
        held = None;
    } else if intent.next_tool {
        let mut carried = [false; ALL];
        tools.iter().for_each(|t| carried[t.one] = t.place != Place::Rack && wanted.lay != Some(t.one));
        held = next(carried, held);
    }
    wanted.one = held;
    if held.is_some() && wanted.lay == held {
        wanted.lay = None;
    }
}

impl Wanted {
    /// Whether somebody else has changed what is in the hand: then that is wanted.
    fn adopt(&mut self, hand: Option<usize>) -> bool {
        let other = hand != self.was;
        if other {
            *self = Self { one: hand, lay: None, was: hand };
        }
        other
    }
}

/// First what is in the hand goes, then what is wanted comes (the owner's note 94). Without the switch both are done at once.
fn change(
    time: Res<Time>,
    (switches, feel, on, apart): (Res<Switches>, Option<Res<Feel>>, Res<OnBody>, Res<Apart>),
    me: Single<(&MoveMode, Option<&Moves>, Option<&Motion>, Option<&Swim>), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut tools: Query<(&mut Carried, &mut Transform), Without<PlayerCamera>>,
    mut wanted: ResMut<Wanted>,
    (mut was_free, mut away): (Local<bool>, Local<bool>),
    mut ui: MessageWriter<ToUi>,
) {
    const AT_ONCE: f32 = 1e3;
    /// So much faster it goes away with an edge in the other hand.
    const AWAY: f32 = 3.0;
    /// At a run one is up in half a second: the hands are free at once.
    const AWAY_UP: f32 = 9.0;
    let (mode, moves, motion, swim) = *me;
    let free = free(*mode);
    // Whoever hangs from an edge, or gets up over a high one, needs both hands: what one holds goes on the back, and comes again as soon as one stands, swims or flies (note 175).
    let hangs_on = moves.is_some_and(|m| m.both_hands()) && switches.on("both_hands_hang");
    let falls = matches!(mode, MoveMode::Walk) && matches!(swim, None | Some(Swim::No)) && motion.is_some_and(|m| m.ground.is_none());
    *away = free && (hangs_on || *away && (falls || moves.is_some_and(|m| m.busy())));
    let up_again = free && !std::mem::replace(&mut *was_free, free);
    let slowly = free && switches.on("draw_things");
    let quick = feel.map_or(1.0, |f| f.get("hands.quick", 1.0));
    let mut dt = if slowly { time.delta_secs() * quick * if !*away { 1.0 } else if moves.is_some_and(|m| m.hanging()) { AWAY } else { AWAY_UP } } else { AT_ONCE };
    let hand = tools.iter().find(|(t, _)| t.place == Place::Hand).map(|(t, _)| t.one);
    if wanted.adopt(hand) {
        tools.iter_mut().for_each(|(mut t, _)| t.draw = Draw::default());
    }
    let one = wanted.one.filter(|_| !*away);
    let peg = |t: &Carried| {
        let (rack, back) = (t.rack?, camera.rotation.inverse());
        Some(Off::between(manner(t.name).rest, Pose { at: back * (rack.translation - camera.translation), turn: back * rack.rotation }))
    };
    // Round the body, where there is one and the thing has a place on it.
    let round = |name: &str| on.way(name, camera.rotation);
    let goes_round = slowly && switches.on("things_on_body");
    let inside = |at: Vec3, round: f32| on.inside(at, round, camera.rotation);
    let near = Near { inside: &inside, shoulder: on.shoulder(camera.rotation) };
    let lift = |name: &str, held: Vec3| camera.rotation.inverse() * (on.sunk + on.off_chest(name, camera.rotation)) + if switches.on("hands_clear") { apart.lifts(name, held, camera.rotation) } else { Vec3::ZERO };
    // The empty hand hangs at one's side, or is where it has just let go of something.
    let mut from = HANGS;
    let mut heard = |name: &str, up: bool| {
        if let Some(it) = super::held_cries::tool(&switches, name, up, quick, &camera, time.elapsed().as_millis() as u32).filter(|_| slowly) {
            ui.write(it);
        }
    };
    // What goes, and in the same picture what comes after it.
    if let Some((mut tool, mut at)) = tools.iter_mut().find(|(t, _)| t.place == Place::Hand) {
        let tool = &mut *tool;
        let m = manner(tool.name);
        if one == Some(tool.one) {
            if tool.draw.goes() && tool.draw.goes_round() && let Some((it, _)) = round(tool.name) {
                tool.draw.back_round(it);
            } else if tool.draw.goes() {
                tool.draw.come_back(&m);
            } else if up_again && slowly && tool.draw.ready() {
                tool.draw.come(&m, false);
            }
        } else if !tool.draw.goes() {
            let lay = wanted.lay == Some(tool.one) && tool.rack.is_some();
            let now = Off::between(m.rest, tool.pose);
            match round(tool.name).filter(|_| goes_round && !lay) {
                Some((it, _)) => tool.draw.go_round(&m, it, now),
                None => tool.draw.go(&m, now, lay),
            }
            heard(tool.name, false);
        }
        if tool.draw.ready() {
            return;
        }
        let its = peg(tool);
        match round(tool.name).filter(|_| tool.draw.goes_round()) {
            Some((it, way)) => tool.draw.step_round(it, &way, near, lift(tool.name, m.rest.at), dt),
            None => tool.draw.step(&m, its, dt),
        }
        if !tool.draw.gone() {
            return;
        }
        from = tool.draw.last_hand().unwrap_or(from);
        // Out of the hand.
        tool.place = if tool.draw.at_peg() { Place::Rack } else { Place::Belt };
        if let (Place::Rack, Some(rack)) = (tool.place, tool.rack) {
            *at = rack;
        }
        if wanted.lay == Some(tool.one) {
            wanted.lay = None;
        }
        wanted.was = None;
    }
    let Some(one) = one else { return };
    let Some((mut tool, _)) = tools.iter_mut().find(|(t, _)| t.one == one) else {
        wanted.one = None;
        return;
    };
    let tool = &mut *tool;
    let m = manner(tool.name);
    let hangs = tool.place == Place::Rack && tool.rack.is_some();
    match round(tool.name).filter(|_| goes_round && !hangs) {
        Some((it, _)) => tool.draw.come_round(&m, it, from),
        None => tool.draw.come(&m, hangs),
    }
    (tool.place, tool.pose, wanted.was) = (Place::Hand, m.rest, Some(one));
    heard(tool.name, true);
    if slowly {
        dt = 0.0;
    }
    let its = peg(tool);
    match round(tool.name).filter(|_| tool.draw.goes_round()) {
        Some((it, way)) => tool.draw.step_round(it, &way, near, lift(tool.name, m.rest.at), dt),
        None => tool.draw.step(&m, its, dt),
    }
}

/// The lights of what comes up wake, and go out as it goes.
fn wake(mut things: Query<(&Carried, &mut Glows)>, mut painted: ResMut<Assets<Painted>>) {
    for (tool, mut glows) in &mut things {
        let k = if tool.place == Place::Hand { tool.draw.wakes() } else { 1.0 };
        // Out of sight it need not be told.
        if tool.place == Place::Belt || (k - glows.now).abs() < 1e-3 {
            continue;
        }
        glows.now = k;
        for (paint, full) in &glows.paints {
            if let Some(mut paint) = painted.get_mut(paint) {
                paint.base.emissive = *full * k;
            }
        }
    }
}

/// How heavy the air round it sounds, and how fast its tip goes at most, in metres a second: `swing.rs`.
fn airs(name: &str) -> (f32, f32) {
    match name {
        "Axe" => (0.5, 18.0),
        "Hammer" => (1.0, 17.0),
        _ => (0.0, 35.0),
    }
}

fn wield(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    player: Single<(Entity, &Motion, &MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    sea: Sea,
    (bodies, kinds, boats): (Query<&ColliderOf>, Query<&RigidBody>, Query<(), With<Boat>>),
    mut tools: Query<(&mut Carried, &mut Tool, &mut Transform), Without<PlayerCamera>>,
    (mut things, posts, names): (Query<(&mut Loose, Forces), Without<Tool>>, Query<(), With<Post>>, Query<&Name>),
    (mut struck, mut blows, mut splashes, mut bursts, mut dusts, mut ui): (MessageWriter<Struck>, MessageWriter<super::Blow>, MessageWriter<Splash>, MessageWriter<Burst>, MessageWriter<Dust>, MessageWriter<ToUi>),
    switches: Res<Switches>,
) {
    let benched = switches.on("sound_bench");
    let (me, motion, mode) = *player;
    let free = free(*mode);
    let filter = met_by_blows(me);
    let whole = |part: Entity| bodies.get(part).map_or(part, |c| c.body);
    // What one means to strike: the post, or whatever is not a fixed part of the world, and nothing before it.
    let meant = || {
        let eye = camera.translation;
        let how = ShapeCastConfig::from_max_distance(STRIKES - BESIDE);
        let worth = |part: Entity| posts.contains(whole(part)) || kinds.get(whole(part)).is_ok_and(|k| *k != RigidBody::Static);
        let hit = space.cast_shape_predicate(&Collider::sphere(BESIDE), eye, Quat::IDENTITY, camera.forward(), &how, &filter, &worth)?;
        let (way, far) = Dir3::new_and_length(hit.point1 - eye).ok()?;
        let open = space.cast_ray(eye, way, far - 0.02, true, &filter).is_none_or(|before| whole(before.entity) == whole(hit.entity));
        open.then_some((hit.point1, hit.entity, hit.normal1))
    };
    for (mut carried, mut tool, mut at) in &mut tools {
        let (carried, tool) = (&mut *carried, &mut *tool);
        if carried.place != Place::Hand || !free {
            // Taken up again it begins anew.
            (tool.edge, tool.out) = (None, 0.0);
            if tool.tip.take().is_some_and(|t| t.1) {
                ui.write(ToUi::Swing { fast: 0.0, weight: 0.0 });
            }
            if !tool.still {
                tool.swing = default();
            }
            continue;
        }
        let dt = time.delta_secs();
        // No blow before it is up. What was left of one when it was put away is in `draw` already.
        let up = carried.draw.ready();
        if !up && !tool.still {
            (tool.swing, tool.out) = (default(), 0.0);
        }
        let was = tool.swing.cutting();
        if !tool.still {
            tool.swing.step(&tool.heft, Told { pressed: intent.use_hand && up, held: intent.using && up, block: intent.second && up }, dt);
        }
        let pace = if motion.ground.is_some() { motion.vel.with_y(0.0).length() } else { 0.0 };
        tool.sway.step(&tool.heft, Vec2::new(intent.yaw, intent.pitch), pace, dt);
        let mut pose = tool.sway.put_on(tool.swing.pose());
        let blade = 0.70 + tool.heft.long;
        let short = if tool.swing.striking() && !tool.still { meant().map_or(0.0, |(to, ..)| to.distance(camera.translation) + 0.12 - blade) } else { 0.0 };
        tool.out += (short.clamp(0.0, REACHES_OUT) - tool.out) * (1.0 - (-24.0 * dt).exp());
        pose.at.z -= tool.out;
        if up {
            carried.pose = tool.swing.pose();
            carried.pose.at.z -= tool.out;
        }
        let pose = carried.draw.put_on(pose);
        *at = Transform { translation: camera.transform_point(pose.at), rotation: camera.rotation * pose.turn, scale: Vec3::ONE };

        if benched && !tool.still {
            let tip = at.transform_point(Vec3::new(0.0, tool.heft.long * 0.95, -tool.heft.head)) - camera.translation;
            let (weight, fastest) = airs(carried.name);
            let fast = tool.tip.map_or(0.0, |(was, _)| tip.distance(was) / dt.max(1e-3) / fastest).min(1.0);
            // At rest it breathes with the hand: that is not heard, and need not be told.
            let fast = if fast < 0.03 { 0.0 } else { fast };
            if fast > 0.0 || tool.tip.is_some_and(|t| t.1) {
                ui.write(ToUi::Swing { fast, weight });
            }
            tool.tip = Some((tip, fast > 0.0));
        }

        // The moment after the cut still counts: with few pictures a second it may be over from one to the next.
        let cuts = tool.swing.cutting();
        let Some(blow) = cuts.or(was).filter(|_| !tool.still) else {
            tool.edge = None;
            continue;
        };
        if was.is_none() {
            (tool.done, tool.wet) = (false, false);
            // Heavier is lower and louder: `synth.rs` makes both of the one number.
            let gain = (0.22 + 0.16 * tool.heft.hard * if blow == Blow::Heavy { 1.6 } else { 1.0 }).min(0.9);
            ui.write(ToUi::Sound { what: "whoosh", gain, way: camera.forward().to_array() });
        }
        let edge = FEELS.map(|k| at.transform_point(Vec3::new(0.0, tool.heft.long * k, if k > 0.8 { -tool.heft.head } else { 0.0 })));
        // At its first moment it has not come from anywhere yet.
        let before = tool.edge.replace(edge).unwrap_or(edge);
        let tip = edge[3];
        if !tool.wet && let Some(top) = sea.surface(tip) && tip.y < top && before[3].y >= top - 0.05 {
            tool.wet = true;
            splashes.write(Splash { at: tip.with_y(top), strength: 0.35 * tool.heft.hard });
        }
        if tool.done {
            continue;
        }
        // Along the way of the edge, and along the blade itself: or something thin slips through between.
        let ways = before.iter().zip(&edge).map(|(a, b)| (*a, *b)).chain([(at.translation, tip)]);
        let hit = ways
            .filter_map(|(a, b)| {
                let (way, far) = Dir3::new_and_length(b - a).ok()?;
                let hit = space.cast_ray(a, way, far, false, &filter)?;
                Some((a + way * hit.distance, hit.entity, hit.normal))
            })
            .min_by(|a, b| a.0.distance_squared(camera.translation).total_cmp(&b.0.distance_squared(camera.translation)));
        // One swings at a thing right before one and hits it, though the edge itself went by.
        let late = cuts.is_none() || tool.swing.stretched(&tool.heft);
        let Some((place, part, normal)) = hit.or_else(|| late.then(meant).flatten()) else { continue };
        tool.done = true;
        let body = whole(part);
        let hard = tool.heft.hard * if blow == Blow::Heavy { 2.2 } else { 1.0 };
        let way = (edge[2] - before[2]).normalize_or(*camera.forward());
        let strikes = Struck { body, at: place, push: way * hard };
        struck.write(strikes);
        blows.write(strikes.blow(if carried.name == "Hammer" { super::By::Hammer } else { super::By::Sword }));
        let (gain, from) = heard(&camera, place, 9.0);
        let mut say = |what: &'static str, loud: f32| _ = ui.write(ToUi::Sound { what, gain: gain * loud, way: from });
        if let Ok((mut thing, mut forces)) = things.get_mut(body) {
            // It flies off, and the blade goes on through.
            thing.taken();
            forces.apply_linear_impulse_at_point((way + Vec3::Y * 0.25) * 9.0 * hard, place);
            say("knock_light", 0.9);
        } else if posts.contains(body) {
            tool.swing.stop();
            say("straw", 0.8);
        } else if normal.y > 0.75 {
            // Into the ground.
            tool.swing.stop();
            dusts.write(Dust { at: place, push: Vec3::Y * 0.5 + way * 0.4, wide: 0.15, puffs: 2 });
            say("knock_light", 0.5);
        } else {
            tool.swing.stop();
            if boats.contains(body) {
                // Planks: chips and a knock, no sparks.
                dusts.write(Dust { at: place, push: normal * 0.5 + way * 0.2, wide: 0.06, puffs: 1 });
                say("knock_light", 0.9);
                continue;
            }
            bursts.write(Burst { at: place + normal * 0.03, sparks: (9.0 * hard) as u32 });
            let what = match names.get(part).map(|n| n.as_str()) {
                Ok("Solid_Anvil") => "anvil",
                Ok("Solid_Bellows") if benched => "bellows",
                // Thin sheet over ribs.
                Ok(part) if part.starts_with("Ship_") && super::broken::bench(&switches) => "hull_struck",
                _ => "clang",
            };
            let loud = if benched && what != "clang" { (0.6 * hard).min(1.0) } else { 0.6 };
            ui.write(super::hearing::happens(&camera, what, place, loud, 9.0));
        }
    }
}

/// The post gives a little, shakes itself still, and loses straw.
fn shake(
    mut commands: Commands,
    time: Res<Time>,
    bundle: Option<Res<Bundle>>,
    mut struck: MessageReader<Struck>,
    mut posts: Query<(&mut Post, &Transform, &Children), Without<Shakes>>,
    mut shaking: Query<&mut Transform, With<Shakes>>,
) {
    for hit in struck.read() {
        let (Ok((mut post, at, _)), Some(bundle)) = (posts.get_mut(hit.body), &bundle) else { continue };
        let high = ((hit.at.y - at.translation.y) / TALL).clamp(0.0, 1.0);
        post.speed += hit.push.xz() * 1.5 * high;
        if !(0.55..1.68).contains(&(hit.at.y - at.translation.y)) {
            continue;
        }
        for _ in 0..(5.0 * hit.push.length()) as u32 {
            post.struck = post.struck.wrapping_add(1);
            let r = |k: u32| pseudo_rand(post.struck.wrapping_mul(31).wrapping_add(k));
            let loose = Vec3::new(r(0) - 0.5, r(1) * 0.9, r(2) - 0.5);
            commands.spawn((
                (InArea, Layer::Things),
                Straw { speed: hit.push * (0.5 + r(3)) + loose * 2.2, spin: Vec3::new(r(4) - 0.5, r(5) - 0.5, r(6) - 0.5) * 22.0, age: 0.0, lies: false, floor: at.translation.y },
                Mesh3d(bundle.straw.clone()),
                MeshMaterial3d(bundle.look.clone()),
                Transform::from_translation(hit.at + loose * 0.08).with_rotation(Quat::from_euler(EulerRot::XYZ, r(7) * 6.0, r(8) * 6.0, 0.0)),
                NotShadowCaster,
            ));
        }
    }
    let dt = time.delta_secs().min(0.05);
    for (mut post, _, parts) in &mut posts {
        if post.lean.length() + post.speed.length() < 1e-4 {
            continue;
        }
        let steps = (dt / 0.004).ceil().max(1.0);
        for _ in 0..steps as u32 {
            let push = -post.lean * 900.0 - post.speed * 7.0;
            post.speed += push * dt / steps;
            let speed = post.speed;
            post.lean += speed * dt / steps;
        }
        for part in parts.iter() {
            if let Ok(mut at) = shaking.get_mut(part) {
                // About its foot, away from where it was struck.
                at.rotation = Quat::from_scaled_axis(Vec3::new(post.lean.y, 0.0, -post.lean.x));
            }
        }
    }
}

fn fly(mut commands: Commands, time: Res<Time>, mut straws: Query<(Entity, &mut Straw, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    for (one, mut straw, mut at) in &mut straws {
        straw.age += dt;
        if straw.age > 14.0 {
            commands.entity(one).despawn();
            continue;
        }
        if straw.lies {
            continue;
        }
        // Light as it is, the air soon has it.
        let drag = (-3.2 * dt).exp();
        straw.speed = straw.speed * drag - Vec3::Y * 9.8 * 0.45 * dt;
        at.translation += straw.speed * dt;
        at.rotate(Quat::from_scaled_axis(straw.spin * dt));
        if at.translation.y < straw.floor + 0.008 {
            at.translation.y = straw.floor + 0.008;
            let way = at.rotation * Vec3::Y;
            at.rotation = Quat::from_rotation_arc(Vec3::Y, way.with_y(0.0).normalize_or(Vec3::X));
            straw.lies = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_names_what_is_drawn_and_nothing_else() {
        let held = |name, place| Carried { place, ..Carried::new(name, 0, None) }.held();
        assert_eq!(held("Hammer", Place::Hand), Some("War_Hammer"));
        assert_eq!(held("Portal_Gun", Place::Hand), Some("Portal_Gun"));
        assert_eq!((held("Sword", Place::Belt), held("Axe", Place::Rack)), (None, None));
    }

    #[test]
    fn one_goes_through_what_one_carries_and_then_has_empty_hands() {
        assert_eq!(next([true, false, true, false, false, false, false], None), Some(0));
        assert_eq!(next([true, false, true, false, false, false, false], Some(0)), Some(2));
        assert_eq!(next([true, false, true, false, false, false, false], Some(2)), None);
        assert_eq!(next([false; ALL], None), None);
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(set_up).initialize(&mut world);
        _ = IntoSystem::into_system(take).initialize(&mut world);
        _ = IntoSystem::into_system(change).initialize(&mut world);
        _ = IntoSystem::into_system(wake).initialize(&mut world);
        _ = IntoSystem::into_system(wield).initialize(&mut world);
        _ = IntoSystem::into_system(shake).initialize(&mut world);
    }

    /// All five, a player and an eye; what hangs in the smithy hangs right before one.
    fn armoury(carried: &[&str]) -> App {
        let mut app = App::new();
        app.init_resource::<PlayerIntent>()
            .init_resource::<Hands>()
            .init_resource::<Wanted>()
            .init_resource::<Time>()
            .init_resource::<OnBody>()
            .init_resource::<Apart>()
            .insert_resource(Switches::with(&["draw_things"]))
            .add_message::<ToGame>()
            .add_message::<ToUi>()
            .add_systems(Update, (take, change).chain());
        app.world_mut().spawn((Player::default(), MoveMode::Walk));
        app.world_mut().spawn((PlayerCamera::default(), Transform::from_xyz(0.0, 1.7, 0.0)));
        for (one, name) in ["Sword", "Axe", "Hammer", "Portal_Gun", "Laser_Rifle", "Spell_Book"].into_iter().enumerate() {
            let mut thing = Carried::new(name, one, Some(Transform::from_xyz(one as f32 * 3.0, 1.7, -1.0)));
            if carried.contains(&name) {
                thing.place = Place::Belt;
            }
            app.world_mut().spawn((thing, Transform::default()));
        }
        // Whoever has just come has not stood up from anywhere.
        app.update();
        app
    }

    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 100.0).round() as u32 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(10));
            app.update();
            let mut intent = app.world_mut().resource_mut::<PlayerIntent>();
            (intent.grab, intent.next_tool) = (false, false);
            let world = app.world_mut();
            assert!(world.query::<&Carried>().iter(world).filter(|t| t.place == Place::Hand).count() < 2, "two things in one hand");
        }
    }

    fn ask(app: &mut App, what: &str) {
        app.world_mut().write_message(ToGame::InHand { what: Some(what.to_string()).filter(|w| !w.is_empty()) });
    }

    /// What is in the hand, and whether it is up.
    fn hand(app: &mut App) -> Option<(&'static str, bool)> {
        let world = app.world_mut();
        world.query::<&Carried>().iter(world).find(|t| t.place == Place::Hand).map(|t| (t.name, t.draw.ready()))
    }

    #[test]
    fn the_old_thing_goes_before_the_new_one_comes() {
        let mut app = armoury(&["Sword", "Portal_Gun"]);
        ask(&mut app, "Sword");
        run(&mut app, 0.1);
        assert_eq!(hand(&mut app), Some(("Sword", false)));
        run(&mut app, 0.4);
        assert_eq!(hand(&mut app), Some(("Sword", true)));
        ask(&mut app, "Portal_Gun");
        run(&mut app, 0.1);
        assert_eq!(hand(&mut app), Some(("Sword", false)));
        run(&mut app, 0.2);
        assert_eq!(hand(&mut app), Some(("Portal_Gun", false)));
        run(&mut app, 0.5);
        assert_eq!(hand(&mut app), Some(("Portal_Gun", true)));
        // What still hangs in its place cannot be asked for.
        ask(&mut app, "Hammer");
        run(&mut app, 0.5);
        assert_eq!(hand(&mut app), None);
    }

    /// Note 175: one hung by the left hand with the sword in the right.
    #[test]
    fn whoever_hangs_from_an_edge_has_both_hands_free_and_gets_the_thing_back_on_top() {
        for name in ["Sword", "Laser_Rifle", "Spell_Book"] {
            let mut app = armoury(&[name]);
            app.insert_resource(Switches::with(&["draw_things", "both_hands_hang"]));
            let world = app.world_mut();
            let me = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
            app.world_mut().entity_mut(me).insert((Moves::default(), Motion { ground: Some(Vec3::Y), ..Motion::standing_at(Vec3::ZERO) }));
            ask(&mut app, name);
            run(&mut app, 1.0);
            assert_eq!(hand(&mut app), Some((name, true)));
            app.world_mut().entity_mut(me).insert((Moves::at_an_edge(), Motion { ground: None, ..Motion::standing_at(Vec3::ZERO) }));
            run(&mut app, 0.3);
            assert_eq!(hand(&mut app), None, "{name} is still in the hand");
            // Off it again and in the air: not yet.
            app.world_mut().entity_mut(me).insert(Moves::default());
            run(&mut app, 0.5);
            assert_eq!(hand(&mut app), None, "{name} came in the air");
            app.world_mut().entity_mut(me).insert(Motion { ground: Some(Vec3::Y), ..Motion::standing_at(Vec3::ZERO) });
            run(&mut app, 1.0);
            assert_eq!(hand(&mut app), Some((name, true)), "{name} did not come back");
            // Straight up over a high edge at a run it is away within a tenth of a second or so; over a crate one keeps it.
            for (high, keeps) in [(2.0, false), (0.9, true)] {
                app.world_mut().entity_mut(me).insert(Moves::getting_up(high));
                run(&mut app, 0.15);
                assert_eq!(hand(&mut app).is_some(), keeps, "{name} at {high} m");
                app.world_mut().entity_mut(me).insert(Moves::default());
                run(&mut app, 1.0);
            }
            // Let go over deep water, or flying off: there is no ground in either, and it is back all the same.
            for (mode, swim) in [(MoveMode::Walk, Swim::Yes { under: true, ledge: false, asked: 0.0 }), (MoveMode::Fly, Swim::No)] {
                app.world_mut().entity_mut(me).insert((Moves::at_an_edge(), MoveMode::Walk, Swim::No, Motion { ground: None, ..Motion::standing_at(Vec3::ZERO) }));
                run(&mut app, 0.3);
                assert_eq!(hand(&mut app), None, "{name} is still in the hand");
                app.world_mut().entity_mut(me).insert((Moves::default(), mode, swim));
                run(&mut app, 1.0);
                assert_eq!(hand(&mut app), Some((name, true)), "{name} stayed on the back: {mode:?}");
            }
        }
    }

    #[test]
    fn whoever_changes_their_mind_gets_the_last_thing_they_asked_for() {
        let mut app = armoury(&["Sword", "Axe", "Hammer"]);
        for quick in 1..40 {
            for name in ["Sword", "Axe", "Hammer", "", "Axe"] {
                ask(&mut app, name);
                run(&mut app, quick as f32 * 0.01);
            }
            run(&mut app, 1.2);
            assert_eq!(hand(&mut app), Some(("Axe", true)), "{quick} pictures between");
        }
    }

    #[test]
    fn what_fills_the_hands_is_set_down_for_what_is_asked_for() {
        let mut app = armoury(&["Hammer"]);
        // As `reach_out` does it, which needs a world with weight.
        app.add_systems(Update, (|intent: Res<PlayerIntent>, mut hands: ResMut<Hands>| if intent.grab { hands.0 = None }).after(change));
        let lantern = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<Hands>().0 = Some(lantern);
        // What one does not carry is no reason to let go, and neither are empty hands.
        for nothing in ["Axe", ""] {
            ask(&mut app, nothing);
            run(&mut app, 0.5);
            assert_eq!((app.world().resource::<Hands>().0, hand(&mut app)), (Some(lantern), None));
        }
        ask(&mut app, "Hammer");
        run(&mut app, 0.8);
        assert_eq!((app.world().resource::<Hands>().0, hand(&mut app)), (None, Some(("Hammer", true))));
    }

    /// Set down gently a crate takes most of a second: the tool one asked for comes all the same.
    #[test]
    fn what_is_asked_for_waits_until_the_crate_stands() {
        let mut app = armoury(&["Hammer"]);
        app.add_systems(Update, (|intent: Res<PlayerIntent>, time: Res<Time>, mut left: Local<Option<f32>>, mut hands: ResMut<Hands>| {
            if intent.grab && left.is_none() && hands.0.is_some() { *left = Some(0.9) }
            *left = left.map(|l| l - time.delta_secs());
            if left.is_some_and(|l| l < 0.0) { (*left, hands.0) = (None, None) }
        }).after(change));
        let crate_ = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<Hands>().0 = Some(crate_);
        ask(&mut app, "Hammer");
        run(&mut app, 0.5);
        assert_eq!((app.world().resource::<Hands>().0, hand(&mut app)), (Some(crate_), None));
        run(&mut app, 1.4);
        assert_eq!((app.world().resource::<Hands>().0, hand(&mut app)), (None, Some(("Hammer", true))));
    }

    #[test]
    fn taken_from_its_place_and_laid_back_there() {
        let mut app = armoury(&["Axe"]);
        ask(&mut app, "Axe");
        run(&mut app, 0.6);
        let press = |app: &mut App| app.world_mut().resource_mut::<PlayerIntent>().grab = true;
        press(&mut app);
        run(&mut app, 1.2);
        assert_eq!(hand(&mut app), Some(("Sword", true)));
        press(&mut app);
        run(&mut app, 0.1);
        assert_eq!(hand(&mut app), Some(("Sword", false)));
        run(&mut app, 0.7);
        assert_eq!(hand(&mut app), None);
        let world = app.world_mut();
        let (sword, at) = world.query::<(&Carried, &Transform)>().iter(world).find(|(t, _)| t.name == "Sword").unwrap();
        assert!(sword.place == Place::Rack && Some(*at) == sword.rack);
        // The axe went on the belt and is still there.
        app.world_mut().resource_mut::<PlayerIntent>().next_tool = true;
        run(&mut app, 0.8);
        assert_eq!(hand(&mut app), Some(("Axe", true)));
    }

    #[derive(Component)]
    struct Gun;
    #[derive(Component)]
    struct Pole;
    impl Kept for Gun {
        const STAND: &'static str = "Stand_Gun";
        type Until = Pole;
    }

    /// Now the laboratory is there first and now the gun: once it stayed in the yard on every other start.
    #[test]
    fn a_gun_gets_to_its_stand_whichever_comes_first() {
        let there = Transform::from_xyz(-129.0, 9.6, -2.0);
        for gun_first in [true, false] {
            for frames in 0..3 {
                let mut app = App::new();
                app.add_plugins((MinimalPlugins, TransformPlugin));
                keep::<Gun>(&mut app);
                for gun in [gun_first, !gun_first] {
                    if gun {
                        app.world_mut().spawn((Gun, Carried::new("Gun", 3, Some(default())), Transform::default()));
                        app.world_mut().spawn(Pole);
                    } else {
                        let hall = app.world_mut().spawn(there).id();
                        app.world_mut().spawn((Name::new("Stand_Gun"), Transform::default(), ChildOf(hall)));
                    }
                    (0..frames).for_each(|_| app.update());
                }
                (0..3).for_each(|_| app.update());
                let world = app.world_mut();
                let (gun, at) = world.query::<(&Carried, &Transform)>().single(world).unwrap();
                assert!(gun.rack == Some(there) && *at == there, "gun first: {gun_first}, {frames} frames between: {at:?}");
                assert_eq!(world.query::<&Pole>().iter(world).count(), 0);
            }
        }
    }

    /// Between two visits it sleeps; it has to notice the hall moving, and the next area's hall.
    #[test]
    fn a_gun_goes_along_with_its_stand_and_to_the_next_one() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin));
        keep::<Gun>(&mut app);
        let build = |app: &mut App, x: f32| {
            let hall = app.world_mut().spawn(Transform::from_xyz(x, 0.0, 0.0)).id();
            app.world_mut().spawn((Name::new("Stand_Gun"), Transform::default(), ChildOf(hall)));
            hall
        };
        let lies = |app: &mut App| {
            (0..4).for_each(|_| app.update());
            let world = app.world_mut();
            world.query_filtered::<&Transform, With<Gun>>().single(world).unwrap().translation.x
        };
        let gun = app.world_mut().spawn((Gun, Carried::new("Gun", 3, Some(default())), Transform::default())).id();
        let hall = build(&mut app, 5.0);
        assert_eq!(lies(&mut app), 5.0);
        app.world_mut().get_mut::<Transform>(hall).unwrap().translation.x = 7.0;
        assert_eq!(lies(&mut app), 7.0);
        app.world_mut().despawn(hall);
        app.world_mut().despawn(gun);
        app.update();
        build(&mut app, 9.0);
        (0..3).for_each(|_| app.update());
        app.world_mut().spawn((Gun, Carried::new("Gun", 3, Some(default())), Transform::default()));
        assert_eq!(lies(&mut app), 9.0);
        assert_eq!(app.world().resource::<Stands>().0.len(), 1, "the old one is forgotten");
    }
}
