//! Build mode (M): placing things with one's own hands, while the game runs. What stands is kept in `things.rs`.
//! Off, it hears nothing but M. On, it takes the mouse buttons, the wheel and a few keys for itself.
//!
//! Click: take up what one looks at, and put it down again. E: a new one of the chosen kind in the hand; the wheel chooses the
//! kind while nothing is held or looked at. Wheel: turn, with Shift the size, with Alt the height. X away with it, Z undo, F5 save.
//! The right button, or Esc by way of the menu, lets go: what was carried is back where it was.
//!
//! It is also asked where the player stands and what they look at, for `scripts/build --here` on kora.

use avian3d::prelude::*;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use serde::Serialize;
use serde_json::json;

use super::day::Now;
use super::origin::Origin;
use super::things::{Placed, Put, Shell, Thing, is_land};
use crate::area::{CurrentArea, InArea};
use crate::messages::{ToGame, ToUi};
use crate::player::{CameraSystems, IntentSystems, Player, PlayerCamera, PlayerIntent};
use crate::state::{AppState, PanelOpen};
use crate::switches::Switches;

/// How far the hand reaches, and how far a thing is held where there is nothing to put it on.
const REACH: f32 = 60.0;
const HELD: f32 = 7.0;
/// So many metres past its frame one still means it.
const BESIDE: f32 = 0.15;
/// One notch of the wheel: degrees, times the size, metres.
const TURN: f32 = 15.0;
const GROW: f32 = 1.1;
const LIFT: f32 = 0.1;

#[derive(Resource, Default)]
struct Placing {
    on: bool,
    kinds: Vec<String>,
    kind: usize,
    carry: Option<Carry>,
    /// What one looks at.
    aimed: Option<String>,
    /// A thing that is turned notch by notch is told of once the wheel rests.
    turned: Option<(String, f32)>,
}

struct Carry {
    /// As it stood before; none for a new one.
    was: Option<Thing>,
    /// Above where the hand points.
    up: f32,
}

/// For the panel.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shown {
    pub kind: String,
    pub which: [usize; 2],
    pub thing: Option<(String, Thing)>,
    pub carried: bool,
    pub standing: usize,
    pub fault: Option<String>,
}

/// The frame round what one looks at or carries.
#[derive(Component)]
struct Frame;

pub struct PlacingPlugin;

impl Plugin for PlacingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Placing>()
            .add_systems(OnExit(AppState::Playing), |mut placing: ResMut<Placing>, mut all: ResMut<Placed>| {
                (placing.carry, placing.aimed, placing.turned, all.carried) = (None, None, None, None);
            })
            .add_systems(PreUpdate, work.after(IntentSystems).run_if(in_state(AppState::Playing)).run_if(|p: Res<Placing>| p.on))
            .add_systems(Update, switch.run_if(in_state(AppState::Playing)))
            .add_systems(PostUpdate, (point.run_if(on_message::<ToGame>), show.run_if(|p: Res<Placing>, was: Local<bool>| changed(p.on, was))).after(CameraSystems).before(bevy::transform::TransformSystems::Propagate).run_if(in_state(AppState::Playing)));
    }
}

/// While it is on, and once more after that.
fn changed(on: bool, mut was: Local<bool>) -> bool {
    std::mem::replace(&mut *was, on) || on
}

fn switch(mut asked: MessageReader<ToGame>, switches: Res<Switches>, mut placing: ResMut<Placing>, mut all: ResMut<Placed>, area: Res<CurrentArea>, mut ui: MessageWriter<ToUi>) {
    for _ in asked.read().filter(|a| matches!(a, ToGame::Placing)) {
        placing.on = !placing.on && switches.on("build");
        if placing.on {
            placing.kinds = all.kinds();
        } else {
            let_go(&mut placing, &mut all);
            tell(&mut placing, &mut all, &area.id, 0.0, &mut ui);
        }
    }
}

/// What was carried is where it was, and a new one is nowhere.
fn let_go(placing: &mut Placing, all: &mut Placed) {
    if placing.carry.take().is_some() {
        all.carried = None;
        all.look_again();
    }
}

/// Sends what the wheel changed, if it has rested so long.
fn tell(placing: &mut Placing, all: &mut Placed, area: &str, now: f32, ui: &mut MessageWriter<ToUi>) {
    if let Some((name, since)) = &placing.turned
        && (now <= 0.0 || now - since > 0.35)
    {
        if let Some(thing) = all.wanted.get(name) {
            ui.write(ToUi::Placed { area: area.into(), set: [(name.clone(), Some(thing.clone()))].into() });
        }
        (placing.turned, all.busy) = (None, None);
    }
}

/// What the look falls on: how far off it is, and the thing, if it is one of ours.
fn looked_at(eye: &Transform, space: &SpatialQuery, body: Entity, not: Option<&str>, shells: &Query<&Shell>, things: &Query<(&Put, &GlobalTransform)>) -> (Option<f32>, Option<String>, Option<Entity>) {
    let filter = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities([body]);
    let mine = |e: Entity| shells.get(e).ok().and_then(|s| things.get(s.0).ok()).map(|(p, _)| p.name.as_str());
    let hit = space.cast_ray_predicate(eye.translation, eye.forward(), REACH, true, &filter, &|e| not.is_none() || mine(e) != not);
    let wall = hit.map(|h| h.distance);
    if let Some(name) = hit.and_then(|h| mine(h.entity)) {
        return (wall, Some(name.into()), None);
    }
    // Beside it is near enough: what was just put down stands above the dot. And a bush stops nobody. Of several boxes the smallest
    // counts, and not one that one stands in, or a big tree would be meant wherever one looked.
    let near = things.iter().filter(|(p, _)| Some(p.name.as_str()) != not).filter_map(|(p, at)| {
        let back = at.affine().inverse();
        let (from, way) = (back.transform_point3(eye.translation), back.transform_vector3(*eye.forward()));
        let [lo, hi] = [p.reach[0] - BESIDE / p.thing.size, p.reach[1] + BESIDE / p.thing.size];
        // The way keeps its length in the world's metres, so the answer is in them too.
        let far = through(from, way, [lo, hi]).filter(|far| *far > 0.0 && *far < wall.unwrap_or(REACH))?;
        Some(((hi - lo).element_product() * p.thing.size.powi(3), far, p.name.clone()))
    });
    let near = near.min_by(|a, b| a.0.total_cmp(&b.0));
    (wall, near.map(|n| n.2), hit.map(|h| h.entity))
}

/// Where a ray enters a box; 0 from inside it.
fn through(from: Vec3, way: Vec3, [lo, hi]: [Vec3; 2]) -> Option<f32> {
    let way = Vec3::select(way.abs().cmplt(Vec3::splat(1e-6)), Vec3::splat(1e-6), way);
    let (a, b) = ((lo - from) / way, (hi - from) / way);
    let (near, far) = (a.min(b).max_element().max(0.0), a.max(b).min_element());
    (near <= far).then_some(near)
}

/// A name nobody has yet. With a g, so that kora never gives the same one at the same moment.
fn fresh(kind: &str, all: &Placed) -> String {
    (1..).map(|i| format!("{}_g{i}", &kind[..kind.len().min(50)])).find(|n| all.one(n).is_none()).unwrap_or_default()
}

fn notched(thing: &mut Thing, by: f32, shift: bool, alt: bool) {
    if shift {
        thing.size = (thing.size * GROW.powf(by)).clamp(0.05, 20.0);
    } else if !alt {
        thing.turn = (thing.turn + TURN * by).rem_euclid(360.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn work(
    (keys, buttons, mut wheel): (Res<ButtonInput<KeyCode>>, Option<Res<ButtonInput<MouseButton>>>, MessageReader<MouseWheel>),
    (time, panel): (Res<Time<Real>>, Res<PanelOpen>),
    (area, origin): (Res<CurrentArea>, Res<Origin>),
    mut intent: ResMut<PlayerIntent>,
    mut placing: ResMut<Placing>,
    mut all: ResMut<Placed>,
    space: SpatialQuery,
    (eye, body): (Single<&Transform, With<PlayerCamera>>, Single<Entity, With<Player>>),
    (shells, things): (Query<&Shell>, Query<(&Put, &GlobalTransform)>),
    mut ui: MessageWriter<ToUi>,
) {
    let placing = &mut *placing;
    let notches: f32 = wheel.read().map(|w| if w.y != 0.0 { w.y.signum() } else { -w.x.signum() * (w.x != 0.0) as u8 as f32 }).sum();
    if panel.0 {
        let_go(placing, &mut all);
        return;
    }
    // These are for the hands that build, and for nobody else.
    let (click, right) = (intent.use_hand, buttons.is_some_and(|b| b.just_pressed(MouseButton::Right)));
    let new = std::mem::take(&mut intent.interact);
    (intent.use_hand, intent.using, intent.second, intent.next_tool, intent.pebble, intent.grab) = (false, false, false, false, false, false);
    let (shift, alt) = (keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]), keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]));
    let now = time.elapsed_secs();

    let carried = all.carried.as_ref().map(|c| c.0.clone());
    let (wall, aimed, _) = looked_at(&eye, &space, *body, carried.as_deref(), &shells, &things);
    let at = eye.translation + *eye.forward() * wall.unwrap_or(HELD);
    let spot = |up: f32| {
        let off = origin.here(IVec2::ZERO);
        ([at.x - off.x, at.z - off.y], Some(at.y + up))
    };

    if keys.just_pressed(KeyCode::F5) {
        tell(placing, &mut all, &area.id, 0.0, &mut ui);
        ui.write(ToUi::SavePlaced);
    }
    if keys.just_pressed(KeyCode::KeyZ) {
        if placing.carry.is_some() {
            let_go(placing, &mut all);
        } else {
            tell(placing, &mut all, &area.id, 0.0, &mut ui);
            ui.write(ToUi::UndoPlaced);
        }
        return;
    }

    if let (Some(mut carry), Some((name, mut thing))) = (placing.carry.take(), all.carried.take()) {
        placing.aimed = None;
        let gone = keys.just_pressed(KeyCode::KeyX);
        if right || gone && carry.was.is_none() {
            all.look_again();
            return;
        }
        if gone {
            all.put(&name, None);
            ui.write(ToUi::Placed { area: area.id.clone(), set: [(name, None)].into() });
            return;
        }
        if notches != 0.0 {
            notched(&mut thing, notches, shift, alt);
            carry.up += if alt && !shift { LIFT * notches } else { 0.0 };
        }
        (thing.at, thing.high) = spot(carry.up);
        if click {
            all.put(&name, Some(thing.clone()));
            ui.write(ToUi::Placed { area: area.id.clone(), set: [(name, Some(thing))].into() });
            return;
        }
        if all.path(&thing.model).is_none() {
            return;
        }
        all.carried = Some((name, thing));
        all.look_again();
        placing.carry = Some(carry);
        return;
    }

    if new && let Some(model) = placing.kinds.get(placing.kind).cloned() {
        tell(placing, &mut all, &area.id, 0.0, &mut ui);
        let (at, high) = spot(0.0);
        // Its front to whoever places it.
        let turn = (eye.forward().z.atan2(eye.forward().x).to_degrees() / TURN).round() * TURN;
        all.carried = Some((fresh(&model, &all), Thing { model, at, high, turn: turn.rem_euclid(360.0), ..default() }));
        all.look_again();
        placing.carry = Some(Carry { was: None, up: 0.0 });
        return;
    }
    if notches != 0.0 && aimed.is_none() && !placing.kinds.is_empty() {
        placing.kind = (placing.kind as i32 - notches as i32).rem_euclid(placing.kinds.len() as i32) as usize;
    }
    if let Some(name) = &aimed
        && let Some(mut thing) = all.wanted.get(name).cloned()
    {
        if keys.just_pressed(KeyCode::KeyX) {
            (placing.turned, all.busy) = (None, None);
            all.put(name, None);
            ui.write(ToUi::Placed { area: area.id.clone(), set: [(name.clone(), None)].into() });
        } else if click {
            tell(placing, &mut all, &area.id, 0.0, &mut ui);
            all.carried = Some((name.clone(), thing.clone()));
            all.look_again();
            placing.carry = Some(Carry { was: Some(thing), up: 0.0 });
        } else if notches != 0.0 {
            if placing.turned.as_ref().is_some_and(|(n, _)| n != name) {
                tell(placing, &mut all, &area.id, 0.0, &mut ui);
            }
            notched(&mut thing, notches, shift, alt);
            if alt && !shift {
                let foot = things.iter().find(|(p, _)| p.name == *name).map(|(_, at)| at.translation().y);
                thing.high = thing.high.or(foot).map(|h| h + LIFT * notches);
            }
            all.put(name, Some(thing));
            placing.turned = Some((name.clone(), now));
            all.busy = Some(name.clone());
        }
    }
    placing.aimed = aimed;
    tell(placing, &mut all, &area.id, now, &mut ui);
}

/// The frame round it, and the words for the panel.
fn show(
    mut commands: Commands,
    placing: Res<Placing>,
    all: Res<Placed>,
    things: Query<(&Put, &Transform), Without<Frame>>,
    frame: Option<Single<(&mut Transform, &mut Visibility), With<Frame>>>,
    (mut meshes, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut told: Local<Option<Shown>>,
    mut ui: MessageWriter<ToUi>,
) {
    let name = all.carried.as_ref().map(|c| &c.0).or(placing.aimed.as_ref()).filter(|_| placing.on);
    let thing = name.and_then(|n| Some((n.clone(), all.one(n)?.clone())));
    let now = placing.on.then(|| Shown {
        kind: placing.kinds.get(placing.kind).cloned().unwrap_or_default(),
        which: [placing.kind + 1, placing.kinds.len()],
        carried: all.carried.is_some(),
        standing: all.wanted.len(),
        fault: name.and_then(|n| all.faults.get(n)).cloned().or_else(|| all.faults.iter().min().map(|(n, why)| format!("{n}: {why}"))),
        thing,
    });
    if *told != now {
        ui.write(ToUi::Placing { now: now.clone() });
        *told = now;
    }
    let Some(frame) = frame else {
        let look = StandardMaterial { base_color: Color::linear_rgb(1.6, 0.85, 0.25), unlit: true, fog_enabled: false, ..default() };
        commands.spawn((InArea, Frame, Name::new("Build_Frame"), Mesh3d(meshes.add(edges_of_a_box())), MeshMaterial3d(looks.add(look)), bevy::light::NotShadowCaster, bevy::camera::visibility::NoFrustumCulling, Transform::default(), Visibility::Hidden));
        return;
    };
    let (mut at, mut seen) = frame.into_inner();
    let round = name.and_then(|n| things.iter().find(|(p, _)| p.name == *n));
    seen.set_if_neq(if round.is_some() { Visibility::Visible } else { Visibility::Hidden });
    if let Some((put, its)) = round {
        let [lo, hi] = put.reach;
        let to = Transform { translation: its.transform_point((lo + hi) / 2.0), rotation: its.rotation, scale: (hi - lo) * its.scale + 0.04 };
        at.set_if_neq(to);
    }
}

fn edges_of_a_box() -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;
    let corner = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 1 { 0.5 } else { -0.5 });
    let lines: Vec<[f32; 3]> = (0..8).flat_map(|i| (0..3).filter(move |k| i >> k & 1 == 0).flat_map(move |k| [corner(i), corner(i | 1 << k)])).collect();
    Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; lines.len()]).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, lines)
}

/// Where the player stands, what they look at, and how each placed thing is doing.
fn point(
    mut asked: MessageReader<ToGame>,
    (area, origin, now): (Res<CurrentArea>, Res<Origin>, Option<Res<Now>>),
    all: Res<Placed>,
    space: SpatialQuery,
    (eye, body): (Single<&Transform, With<PlayerCamera>>, Single<(Entity, &crate::player::motion::Motion), With<Player>>),
    (shells, things): (Query<&Shell>, Query<(&Put, &GlobalTransform)>),
    (names, parents): (Query<&Name>, Query<&ChildOf>),
    mut ui: MessageWriter<ToUi>,
) {
    let Some(ask) = asked.read().filter_map(|a| if let ToGame::Point { ask } = a { Some(*ask) } else { None }).last() else { return };
    let (player, motion) = *body;
    let off = origin.here(IVec2::ZERO);
    let world = |p: Vec3| [p.x - off.x, p.y, p.z - off.y].map(|v| (f64::from(v) * 100.0).round() / 100.0);
    let (wall, aimed, what) = looked_at(&eye, &space, player, None, &shells, &things);
    let standing: serde_json::Map<String, serde_json::Value> = things.iter().filter(|(p, _)| !all.coming(&p.name)).map(|(p, at)| (p.name.clone(), json!({ "thing": p.thing, "foot": at.translation().y, "solid": p.solid_now() }))).collect();
    let here = json!({
        "area": area.id, "feet": world(motion.pos - Vec3::Y * motion.half()), "eye": world(eye.translation),
        "turn": eye.forward().z.atan2(eye.forward().x).to_degrees().rem_euclid(360.0).round(),
        "looks_at": wall.map(|far| world(eye.translation + *eye.forward() * far)), "far": wall, "thing": aimed, "on_ground": what.is_some_and(|e| is_land(e, &names, &parents)),
        "standing": standing, "faults": all.faults, "hour": now.map(|n| n.hour),
    });
    ui.write(ToUi::Pointed { ask, here });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_goes_through_a_box_or_past_it() {
        let a_box = [Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 2.0, 1.0)];
        assert_eq!(through(Vec3::new(-5.0, 1.0, 0.0), Vec3::X, a_box), Some(4.0));
        assert_eq!(through(Vec3::new(0.0, 1.0, 0.0), Vec3::X, a_box), Some(0.0));
        assert_eq!(through(Vec3::new(-5.0, 3.0, 0.0), Vec3::X, a_box), None);
        assert_eq!(through(Vec3::new(5.0, 1.0, 0.0), Vec3::X, a_box), None, "behind one's back");
    }

    #[test]
    fn the_wheel_turns_or_grows() {
        let mut thing = Thing { turn: 350.0, ..default() };
        notched(&mut thing, 1.0, false, false);
        assert_eq!((thing.turn, thing.size), (5.0, 1.0));
        notched(&mut thing, -1.0, true, false);
        assert!(thing.size < 1.0 && thing.turn == 5.0);
        (0..99).for_each(|_| notched(&mut thing, 1.0, true, false));
        assert_eq!(thing.size, 20.0);
        notched(&mut thing, 1.0, false, true);
        assert_eq!(thing.turn, 5.0, "with Alt it is the height, and that is not its own");
    }

    #[test]
    fn new_names_are_free() {
        let mut all = Placed::default();
        assert_eq!(fresh("pine", &all), "pine_g1");
        all.put("pine_g1", Some(Thing::default()));
        assert_eq!(fresh("pine", &all), "pine_g2");
    }

    #[test]
    fn a_box_has_twelve_edges() {
        assert_eq!(edges_of_a_box().count_vertices(), 24);
    }
}
