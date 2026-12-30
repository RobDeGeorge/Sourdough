//! Lamps that stay put, put out and lit by hand: look at one within reach and press E.
//!
//! Left alone, a lamp follows the hour (`Now::by_hour`). One that somebody has touched stays as
//! they left it, whatever the hour, and after the next start too: `keep.rs`. Everything that
//! belongs to a lamp - flame, glass, haze, the light on the walls and its shadows - goes by
//! `Now::lamps`, so that number alone is changed here, over half a second.

use std::collections::BTreeMap;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::air::MAX_LAMPS;
use super::day::Now;
use super::hand_lamp::HandLamp;
use super::hearing::heard;
use super::loose::Hands;
use super::painted::{Kind, Painted, PaintedLight};
use super::seats::Choosing;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea, LightDef};
use crate::interaction::{Claimed, Noticing, Somebody, faces_somebody, in_reach};
use crate::messages::{ToGame, ToUi};
use crate::player::{MoveMode, PlayerCamera, PlayerIntent};
use crate::state::AppState;

/// From the eye to the flame, at most.
const REACH: f32 = 2.3;
/// How far beside the middle of the view a lamp may be, in metres, and still be meant.
const BESIDE: f32 = 0.24;
/// The same for the great light's wheel, which has to be found in the dark.
const GROPING: f32 = 0.45;
/// The standing lamp that burns by day too: no daylight comes where it is.
pub const EVER: &str = "cave_lantern";
/// And the other one.
const EVER_TOO: &str = super::cellar::LAMP;
/// Seconds from lit to out.
const TAKES: f32 = 0.5;

/// The great light has a flame as large as a fist and takes its time.
const GREAT_TAKES: f32 = 2.5;
/// Its name among those that somebody has set, and in the tests.
pub const GREAT: &str = "great_light";
/// Every surface there is hears of each step up or down, so none is smaller than this.
const STEP: f32 = 0.025;

/// Which lamps somebody has set, by name, and to what; and how bright each is just now.
#[derive(Resource, Default)]
pub struct ByHand {
    set: BTreeMap<String, bool>,
    shown: [Option<f32>; MAX_LAMPS],
}

impl ByHand {
    /// One step for one lamp: `hour` is what it would be if nobody had touched it.
    fn step(&mut self, lamp: usize, name: &str, hour: f32, dt: f32) -> f32 {
        let takes = if name == GREAT { GREAT_TAKES } else { TAKES };
        let Some(&lit) = self.set.get(name) else {
            self.shown[lamp] = None;
            return hour;
        };
        let goal = if lit { 1.0 } else { 0.0 };
        // Found so on arriving, it does not go out before one's eyes.
        let was = self.shown[lamp].unwrap_or(goal);
        let now = was + (goal - was).clamp(-dt / takes, dt / takes);
        self.shown[lamp] = Some(now);
        now
    }

    /// Light it if it is out, and the other way round. `now` is how bright it is.
    fn turn(&mut self, lamp: usize, name: &str, now: f32) -> bool {
        let lit = now < 0.5;
        self.set.insert(name.to_string(), lit);
        self.shown[lamp] = Some(now);
        lit
    }
}

/// A lamp beyond the 24 of the area, lit by the engine and by whoever set it down: `camp.rs`. E and the hour turn it like the
/// others. It is where its `GlobalTransform` is, and `fire.rs` gives it a flame.
#[derive(Component)]
pub struct StandingLamp {
    name: &'static str,
    /// How bright it is just now, 0 to 1.
    pub lit: f32,
    fresh: bool,
}

impl StandingLamp {
    pub fn new(name: &'static str) -> Self {
        Self { name, lit: 0.0, fresh: true }
    }

    pub fn name(&self) -> &str {
        self.name
    }
}

fn burn_standing(time: Res<Time>, area: Res<CurrentArea>, hand: Res<ByHand>, now: Res<Now>, mut lamps: Query<&mut StandingLamp>) {
    // The first lamp that is no fire says what the hour asks of them all.
    let like = area.layout.lights.iter().position(|l| !l.is_fire()).map(|i| i + area.layout.beacons.len());
    for mut lamp in &mut lamps {
        let hour = like.and_then(|i| now.by_hour.get(i)).copied().unwrap_or(0.0);
        let set = hand.set.get(lamp.name);
        let hour = if [EVER, EVER_TOO].contains(&lamp.name) { 1.0 } else { hour };
        let goal = set.map_or(hour, |&lit| lit as u8 as f32);
        let step = time.delta_secs().min(0.1) / TAKES;
        // Found so on arriving, it does not go out before one's eyes.
        // One nobody has touched goes with the hour at once, as all the others do, even when the hour jumps.
        let lit = if lamp.fresh || set.is_none() { goal } else { lamp.lit + (goal - lamp.lit).clamp(-step, step) };
        if lit != lamp.lit || lamp.fresh {
            (lamp.lit, lamp.fresh) = (lit, false);
        }
    }
}

/// The lamp that E would turn now, if one is meant.
#[derive(Resource, Default)]
struct Meant(bool);

/// What else is within reach and goes by E, as it was last said: a boat, a seat, a door, the ship.
/// A lantern in the hand is always there, so it lets all of them go first.
#[derive(Resource, Default)]
struct Others([bool; 4]);

fn listen(mut said: MessageReader<ToUi>, mut others: ResMut<Others>) {
    for word in said.read() {
        match word {
            ToUi::Boat { state } => others.0[0] = state.is_some(),
            ToUi::Seat { state } => others.0[1] = state.is_some(),
            ToUi::Door { state } => others.0[2] = state.is_some(),
            // Beside her there is only a word about where the ladder is.
            ToUi::Ship { state } => others.0[3] = state.is_some_and(|s| s != "beside"),
            ToUi::Arriving { .. } => *others = default(),
            _ => {}
        }
    }
}

pub struct LampsPlugin;

impl Plugin for LampsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ByHand>()
            .init_resource::<Meant>()
            .init_resource::<Others>()
            .add_systems(OnEnter(AppState::Building), build_valve)
            .add_systems(Update, turn_valve.run_if(resource_exists::<Now>))
            .add_systems(PreUpdate, (burn, burn_standing).after(super::day::Hours).run_if(resource_exists::<Now>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(
                Update,
                (
                    remember,
                    listen.before(reach),
                    // Before a seat or a door can take the key: whoever looks straight at a lamp means the lamp.
                    reach.before(Choosing).run_if(in_state(AppState::Playing)),
                    // A seat has the last word on what is claimed, so say it again after that.
                    (|meant: Res<Meant>, mut claimed: ResMut<Claimed>| claimed.0 |= meant.0).after(Choosing).before(Noticing).run_if(in_state(AppState::Playing)),
                ),
            )
            .add_systems(OnExit(AppState::Playing), |mut meant: ResMut<Meant>| meant.0 = false);
    }
}

/// How the player left them, from the settings.
fn remember(mut asked: MessageReader<ToGame>, mut hand: ResMut<ByHand>) {
    for ask in asked.read() {
        if let ToGame::Lamps { set } = ask {
            hand.set = set.clone();
        }
    }
}

/// Lamps with a flame one can turn down; not a fire, nor one that is carried.
fn fixed(area: &CurrentArea) -> impl Iterator<Item = (usize, &LightDef)> {
    let first = area.layout.beacons.len();
    area.layout.lights.iter().enumerate().map(move |(i, l)| (first + i, l)).filter(|(i, l)| *i < MAX_LAMPS && l.fixed && !l.is_fire())
}

fn burn(time: Res<Time>, area: Res<CurrentArea>, mut hand: ResMut<ByHand>, mut now: ResMut<Now>, hidden: Option<Res<super::layers::Hidden>>, mut dark: Local<bool>) {
    let dt = time.delta_secs().min(0.1);
    let hand = hand.bypass_change_detection();
    let (before, mut lamps) = (hand.shown, now.by_hour);
    if !area.layout.beacons.is_empty() {
        lamps[0] = hand.step(0, GREAT, now.by_hour[0], dt);
    }
    for (i, lamp) in fixed(&area) {
        lamps[i] = hand.step(i, &lamp.name, now.by_hour[i], dt);
    }
    // Left out on the Dev page: none burns, and every surface hears of it at once, as when they come back.
    let was = std::mem::replace(&mut *dark, hidden.is_some_and(|h| h.has(Layer::Lights)));
    if *dark || was {
        if *dark {
            lamps.fill(0.0);
        }
        if lamps != now.lamps {
            now.set_lamps(lamps);
        }
        return;
    }
    // Only while one goes up or down: then every surface there is hears of it at once, which is dear.
    if before != hand.shown {
        let far = lamps.iter().zip(&now.lamps).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        let there = hand.shown.iter().flatten().all(|s| *s == 0.0 || *s == 1.0);
        if far >= STEP || there {
            now.set_lamps(lamps);
        }
    } else if lamps != now.lamps {
        // A new hour, which everybody hears of in turn.
        now.bypass_change_detection().lamps = lamps;
    }
}

/// How far beside the middle of the view a place is, in metres, if it is ahead and within reach.
fn beside(eye: Vec3, ahead: Vec3, at: Vec3, by: f32) -> Option<f32> {
    let to = at - eye;
    let along = to.dot(ahead);
    let off = (to - ahead * along).length();
    (along > 0.0 && to.length() < REACH && off < by).then_some(off)
}

/// What the look is on.
enum Target {
    Great,
    Fixed(usize),
    Carried(Entity),
    Standing(Entity),
}

fn reach(
    area: Res<CurrentArea>,
    now: Option<Res<Now>>,
    (hands, others, hatch): (Res<Hands>, Res<Others>, Res<super::cellar::Meant>),
    mode: Single<&MoveMode>,
    eye: Single<&Transform, With<PlayerCamera>>,
    people: Query<&GlobalTransform, With<Somebody>>,
    mut intent: ResMut<PlayerIntent>,
    mut hand: ResMut<ByHand>,
    mut meant: ResMut<Meant>,
    mut carried: Query<(Entity, &mut HandLamp, &Transform), Without<PlayerCamera>>,
    standing: Query<(Entity, &StandingLamp, &GlobalTransform)>,
    mut ui: MessageWriter<ToUi>,
    mut told: Local<Option<&'static str>>,
) {
    let mut state = None;
    let free = matches!(**mode, MoveMode::Walk | MoveMode::Sit) && !faces_somebody(&area, &eye, &people);
    if let (true, Some(now)) = (free, now) {
        let (from, ahead) = (eye.translation, *eye.forward());
        let room = area.room_at(from);
        // Not through a wall.
        let near = |at: Vec3| beside(from, ahead, at, BESIDE).filter(|_| area.room_at(at) == room);
        let still = fixed(&area).filter_map(|(i, l)| Some((near(l.pos.into())?, Target::Fixed(i))));
        let others = carried.iter().filter_map(|(e, lamp, at)| {
            // In the hand it need not be looked at, but then anything else that wants the key goes first.
            let held = hands.0 == Some(e) && !others.0.contains(&true) && !hatch.0 && in_reach(&area, &eye).next().is_none();
            near(lamp.flame(at)).or(held.then_some(BESIDE)).map(|off| (off, Target::Carried(e)))
        });
        let great = great_valve(&area).and_then(|at| Some((beside(from, ahead, at.translation, GROPING)?, Target::Great)));
        let stand = standing.iter().filter_map(|(e, _, at)| Some((near(at.translation())?, Target::Standing(e))));
        let target = still.chain(great).chain(others).chain(stand).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| t);
        let press = target.is_some() && std::mem::take(&mut intent.interact);
        let (lit, at) = match target {
            Some(Target::Fixed(i)) => {
                let light = &area.layout.lights[i - area.layout.beacons.len()];
                let set = hand.set.get(&light.name).copied().unwrap_or(now.lamps[i] >= 0.5);
                let lit = if press { hand.turn(i, &light.name, now.lamps[i]) } else { set };
                if press {
                    ui.write(ToUi::Lamps { set: hand.set.clone() });
                }
                (Some(lit), Vec3::from(light.pos))
            }
            Some(Target::Great) => {
                let set = hand.set.get(GREAT).copied().unwrap_or(now.lamps[0] >= 0.5);
                let lit = if press { hand.turn(0, GREAT, now.lamps[0]) } else { set };
                if press {
                    ui.write(ToUi::Lamps { set: hand.set.clone() });
                }
                (Some(lit), Vec3::from(area.layout.beacons[0].pos))
            }
            Some(Target::Carried(e)) => carried.get_mut(e).map_or((None, from), |(_, mut lamp, at)| {
                let place = lamp.flame(at);
                if press {
                    lamp.asked = Some(!lamp.lit);
                }
                (Some(lamp.lit != press), place)
            }),
            Some(Target::Standing(e)) => standing.get(e).map_or((None, from), |(_, lamp, at)| {
                let lit = hand.set.get(lamp.name).copied().unwrap_or(lamp.lit >= 0.5) != press;
                if press {
                    hand.set.insert(lamp.name.to_string(), lit);
                    ui.write(ToUi::Lamps { set: hand.set.clone() });
                }
                (Some(lit), at.translation())
            }),
            None => (None, from),
        };
        state = lit.map(|lit| match (&target, lit) {
            (Some(Target::Great), true) => "beaming",
            (Some(Target::Great), false) => "dark",
            (_, true) => "lit",
            (_, false) => "out",
        });
        // The carried one makes its own sound.
        if press && let (Some(lit), Some(Target::Fixed(_) | Target::Great | Target::Standing(_))) = (lit, target) {
            let (gain, way) = heard(&eye, at, 6.0);
            ui.write(ToUi::Sound { what: if lit { "catch" } else { "hiss" }, gain: gain * 0.7, way });
        }
    }
    meant.0 = state.is_some();
    if *told != state {
        *told = state;
        ui.write(ToUi::Lamp { state });
    }
}

/// Where the wheel of the great light's oil cock is, z out of it towards whoever turns it: below
/// the rim of the table the lens stands on, on the side where one comes up the stair.
fn great_valve(area: &CurrentArea) -> Option<Transform> {
    let lamp = Vec3::from(area.layout.beacons.first()?.pos);
    // Only where there is a tower one can go up in. Its room ends at the lantern's floor, so `room_at` knows nothing of the lamp.
    area.def.house.as_ref()?.tower.as_ref()?;
    let out = Vec3::new(0.76, 0.0, 0.65).normalize();
    Some(Transform::from_translation(lamp + out * 0.955 - Vec3::Y * 1.52).looking_to(-out, Vec3::Y))
}

#[derive(Component)]
struct Wheel;

/// The oil pipe up from the floor into the lamp's table, the cock in it, and its hand wheel.
fn build_valve(mut commands: Commands, area: Res<CurrentArea>, mut meshes: ResMut<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
    let Some(at) = great_valve(&area) else { return };
    let mut paint = |color: [f32; 3], metallic: f32, rough: f32| {
        let base = StandardMaterial { base_color: Color::linear_rgb(color[0], color[1], color[2]), metallic, perceptual_roughness: rough, ..default() };
        MeshMaterial3d(painted.add(Painted { base, extension: PaintedLight::new(&area, Kind::Plain) }))
    };
    // Brass gone brown, and red enamel rubbed dark by hands.
    let (brass, enamel) = (paint([0.36, 0.23, 0.085], 1.0, 0.42), paint([0.30, 0.036, 0.022], 0.0, 0.40));
    let rod = |thick: f32, long: f32| Cylinder::new(thick, long).mesh().resolution(14).build();
    let lying = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    // Seen from the wheel: up is y, and the pipe stands behind it.
    const PIPE: f32 = -0.205;
    let mut fixed = rod(0.016, 1.21).translated_by(Vec3::new(0.0, -0.355, PIPE));
    for part in [
        rod(0.030, 0.10).translated_by(Vec3::new(0.0, 0.0, PIPE)),
        rod(0.037, 0.018).translated_by(Vec3::new(0.0, 0.052, PIPE)),
        rod(0.037, 0.018).translated_by(Vec3::new(0.0, -0.052, PIPE)),
        rod(0.045, 0.014).translated_by(Vec3::new(0.0, -0.952, PIPE)),
        rod(0.026, 0.055).rotated_by(lying).translated_by(Vec3::new(0.0, 0.0, PIPE + 0.045)),
        rod(0.031, 0.020).rotated_by(lying).translated_by(Vec3::new(0.0, 0.0, PIPE + 0.080)),
        rod(0.009, 0.150).rotated_by(lying).translated_by(Vec3::new(0.0, 0.0, PIPE + 0.140)),
    ] {
        fixed.merge(&part).expect("made alike");
    }
    let mut wheel = Torus { minor_radius: 0.0105, major_radius: 0.088 }.mesh().minor_resolution(10).major_resolution(36).build().rotated_by(lying);
    wheel.merge(&rod(0.021, 0.026).rotated_by(lying)).expect("made alike");
    for k in 0..5 {
        let way = Quat::from_rotation_z(k as f32 / 5.0 * std::f32::consts::TAU + 0.2);
        wheel.merge(&rod(0.0068, 0.080).translated_by(Vec3::Y * 0.048).rotated_by(way)).expect("made alike");
    }
    commands.spawn(((InArea, Layer::Buildings), at, Visibility::default(), Name::new("Great_Light_Valve"))).with_children(|on| {
        on.spawn((Mesh3d(meshes.add(fixed)), brass, NotShadowCaster));
        on.spawn((Wheel, Mesh3d(meshes.add(wheel)), enamel, NotShadowCaster));
    });
}

/// It turns while the flame comes up or dies away: once round and a bit.
fn turn_valve(now: Res<Now>, mut wheels: Query<&mut Transform, With<Wheel>>) {
    for mut at in &mut wheels {
        at.set_if_neq(Transform::from_rotation(Quat::from_rotation_z(now.lamps[0] * 7.6)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_nobody_touched_follows_the_hour() {
        let mut hand = ByHand::default();
        assert_eq!(hand.step(3, "a", 0.0, 0.1), 0.0);
        assert_eq!(hand.step(3, "a", 1.0, 0.1), 1.0);
    }

    #[test]
    fn put_out_it_fades_and_stays_out_over_dusk() {
        let mut hand = ByHand::default();
        assert!(!hand.turn(3, "a", 1.0));
        let first = hand.step(3, "a", 1.0, 0.1);
        assert!((0.75..0.85).contains(&first), "at once {first}");
        (0..5).for_each(|_| _ = hand.step(3, "a", 1.0, 0.1));
        for hour in [1.0, 0.0, 1.0] {
            assert_eq!(hand.step(3, "a", hour, 0.1), 0.0);
        }
        assert_eq!(hand.step(4, "b", 1.0, 0.1), 1.0, "another went out with it");
        // And lit again it burns by day too.
        assert!(hand.turn(3, "a", 0.0));
        (0..6).for_each(|_| _ = hand.step(3, "a", 0.0, 0.1));
        assert_eq!(hand.step(3, "a", 0.0, 0.1), 1.0);
    }

    #[test]
    fn the_great_light_takes_its_time() {
        let mut hand = ByHand::default();
        hand.turn(0, GREAT, 1.0);
        (0..12).for_each(|_| _ = hand.step(0, GREAT, 1.0, 0.1));
        let half = hand.step(0, GREAT, 1.0, 0.0);
        assert!((0.4..0.6).contains(&half), "after 1.2 seconds {half}");
        (0..14).for_each(|_| _ = hand.step(0, GREAT, 1.0, 0.1));
        assert_eq!(hand.step(0, GREAT, 1.0, 0.1), 0.0);
    }

    #[test]
    fn what_was_left_out_is_out_on_coming_back() {
        let mut hand = ByHand { set: [("a".to_string(), false)].into(), ..default() };
        assert_eq!(hand.step(3, "a", 1.0, 0.01), 0.0);
    }

    #[test]
    fn only_a_lamp_one_looks_at_within_reach() {
        let at = Vec3::new(1.5, 0.1, 0.0);
        assert!(beside(Vec3::ZERO, Vec3::X, at, BESIDE).is_some());
        assert!(beside(Vec3::ZERO, Vec3::Z, at, BESIDE).is_none());
        assert!(beside(Vec3::ZERO, Vec3::NEG_X, at, BESIDE).is_none());
        assert!(beside(Vec3::ZERO, Vec3::X, at * 2.0, BESIDE).is_none());
        assert!(beside(Vec3::ZERO, Vec3::X, Vec3::new(1.5, 0.5, 0.0), BESIDE).is_none());
    }
}
