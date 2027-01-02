//! Measuring outside the browser what `scripts/look/tour.mjs` measures in it: the same spots
//! at the same hour, a second and a half to settle and as long to count. Asked for with
//! `MINDTIDE_SPOTS=scripts/look/spots.json`; pictures go to `MINDTIDE_SHOTS`, if that is set.
//! Nothing else about the game changes, so what is measured is what is played.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::time::TimeUpdateStrategy;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use serde::Deserialize;

use super::offscreen::Picture;
use super::origin::Origin;
use super::tiles::brush::{Brush, Kind};
use crate::player::{IntentSystems, PlayerIntent};
use crate::messages::{SoundView, ToGame};

const SETTLE: f32 = 1.5;
const COUNT: f32 = 1.5;
/// The brush: until all has grown there, how long it is held, and how long one waits after.
const BRUSH: [f32; 3] = [6.0, 2.0, 5.0];
/// Milliseconds over which a picture comes late: two turns of a 60 Hz screen. `scripts/look/late.py` has the same.
const LATE: f32 = 33.3;
/// Seconds to a frame of a film that is drawn slower than it plays.
const TICK: f32 = 1.0 / 30.0;
/// Pictures in a row that lack nothing before a spot counts, and the seconds after which it is measured all the same, and said.
const WHOLE: u32 = 30;
const LONGEST: f32 = 120.0;
const FOR_SOMEBODY: f32 = 300.0;
/// Programs for the graphics card still being made. What waits for one is not drawn: on 28 December the grass was
/// missing for ten seconds and more, and an island without it was measured.
static UNMADE: AtomicUsize = AtomicUsize::new(0);

fn count_unmade(cache: Res<PipelineCache>) {
    let making = cache.pipelines().filter(|p| matches!(p.state, CachedPipelineState::Queued | CachedPipelineState::Creating(_)));
    UNMADE.store(making.count() + cache.waiting_pipelines().count(), Relaxed);
}

/// Frames that a picture may take to be written.
const DEVELOP: u32 = 40;

#[derive(Deserialize)]
struct Spot {
    name: String,
    pos: [f32; 3],
    target: [f32; 3],
    /// Hold the ground brush there: x, z, how wide, and which one. It tells the log how that went.
    #[serde(default)]
    brush: Option<(f32, f32, f32, Kind)>,
    /// Put the ship there before: x, y, z and where her bow points.
    #[serde(default)]
    ship: Option<[f32; 4]>,
    /// Measured in this weather; what the hour brings if it does not say.
    #[serde(default)]
    weather: Option<super::weather::Kind>,
    /// So many seconds of film from here, twelve pictures a second: name-000.png and on. Nothing is measured then.
    #[serde(default)]
    film: f32,
    /// Or so many pictures a second, as jpg. Then a second is as long as its pictures take: nothing moves faster than it is drawn.
    #[serde(default)]
    a_second: Option<f32>,
    /// In the film, walk up to the werewolf after so many seconds, wherever he is, and look at him from the first.
    #[serde(default)]
    chase: Option<f32>,
    /// `pos` and `target` as seen from this islander, "mara", "sailor" or "fisher": feet at 0, ahead is -z. The old man's boat swings at her anchor.
    #[serde(default)]
    beside: Option<String>,
    /// And what they are to show in the picture, as the console's `face` has it: a feeling and how much; "rest" for none.
    #[serde(default)]
    feels: Option<(String, f32)>,
    /// What is asked of the game there, and at which second: of the film where one is taken (before it begins, below 0: 3 seconds at
    /// most), else since arriving; counted is from 1.5 to 3.
    #[serde(default)]
    asks: Vec<(f32, ToGame)>,
    /// On foot there, looking the same way: then one has a body, and is measured with it.
    #[serde(default)]
    on_foot: bool,
    /// And there, press E once: into the boat, or onto a seat.
    #[serde(default)]
    press: bool,
    /// In the film, hold the right button from one second to another, and but for the first and last 0.6 move the mouse so many pixels a second.
    #[serde(default)]
    chooses: Option<[f32; 3]>,
    /// In the film, jump at these seconds.
    #[serde(default)]
    jumps: Vec<f32>,
    /// Go on ahead all the while: walk, swim, row.
    #[serde(default)]
    ahead: bool,
    /// In the film, on foot, from which second on one goes which way: to the right and ahead, -1 to 1.
    #[serde(default)]
    goes: Vec<(f32, [f32; 2])>,
    /// In the film, press E at this second.
    #[serde(default)]
    enters: Option<f32>,
    /// In the film, press G at this second: takes the loose thing one looks at.
    #[serde(default)]
    grabs: Option<f32>,
    /// In a film, lose so many of a hundred of one's health at this second. Only in the walking program.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    hurts: Option<(f32, f32)>,
    /// Seen from "behind" or "front" there, else with one's own eyes. Only in the walking program.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    eye: Option<String>,
    /// Seen from outside, so many metres off, so many degrees round to the right of straight ahead, and so many up. Only in the
    /// walking program.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    outside: Option<[f32; 3]>,
    /// One crouches there. Only in the walking program.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    crouches: bool,
    /// In the film, sprint through these places one after the other, looking to the next, and press there "jump", "crouch" or "".
    /// Only in the walking program.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    runs: Vec<([f32; 2], String)>,
    /// So many seconds one stands there first, until the body has come; pictures are kept only from shortly before that.
    #[serde(default)]
    after: f32,
    /// Seen from outside by an eye that stands still: where it is, and where it looks. Only in the walking program.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    fixed: Option<[[f32; 3]; 2]>,
    /// In the film, hold the left button from this second to that one.
    #[serde(default)]
    holds: Option<[f32; 2]>,
    /// While it is measured, by the clock on the wall: turns so many pages of the spell book, then again and again, every so many
    /// seconds, holds the left button for so long.
    #[serde(default)]
    casts: Option<(u32, f32, f32)>,
    /// In the film, the right button is pressed at these seconds, for a moment.
    #[serde(default)]
    seconds: Vec<f32>,
    /// In the film, from here in a straight line to there, looking there at the end.
    #[serde(default)]
    glide: Option<[[f32; 3]; 2]>,
    /// Only in the walking program: in a film, from which second on what is in the hand: a weapon by its name, "Lantern", or "" for nothing.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    takes: Vec<(f32, String)>,
    /// The sword in the hand, and a blow every so many seconds. Only in the walking program.
    #[cfg(feature = "autotest")]
    #[serde(default)]
    blows: Option<f32>,
    #[serde(default)]
    hour: Option<f32>,
    /// Portals that are open there, two at most: the middle of each and which way it looks out of its wall.
    #[serde(default)]
    portals: Vec<[[f32; 3]; 2]>,
    /// The werewolf stands here, as for a picture.
    #[serde(default)]
    wolf: Option<super::werewolf::Call>,
    /// Seen with the ears there, as after `sound see`.
    #[serde(default)]
    by_ear: bool,
    /// The small lamp on the chest is on there; in a film it goes on and off every second with `blinks`.
    #[serde(default)]
    worn: bool,
    #[serde(default)]
    blinks: bool,
    /// In a film, the smoothing changes under way: after so many seconds to this step of its line, 1 off, 2 simple, 3 over time.
    #[serde(default)]
    smooths: Vec<(f32, f32)>,
    /// The same for the line "Water": 1 simple, 2 normal.
    #[serde(default)]
    waters: Vec<(f32, f32)>,
    /// The lantern is in the hand there.
    #[serde(default)]
    held: bool,
    /// In a film, go over there and back again, at one pace and still looking at the target.
    #[serde(default)]
    over: Option<[f32; 3]>,
    /// Clap as the counting begins, and say what the dearest fifth of a second cost.
    #[serde(default)]
    clap: bool,
    /// Switches turned from there on: name and whether on. The same spot with and without in one run is not misled by a card
    /// that is slower in one run than in the next: up to 1.7 ms on 30 December.
    #[serde(default)]
    switches: Vec<(String, bool)>,
    /// Left out there, to see what it costs: `measure::leave_out`.
    #[cfg(feature = "measure")]
    #[serde(default)]
    without: Vec<String>,
}

#[derive(Resource)]
struct Rounds {
    spots: Vec<Spot>,
    at: usize,
    /// Since arriving at the spot.
    since: Option<Instant>,
    last: Instant,
    frames: Vec<f32>,
    developing: u32,
    means: Vec<f32>,
    filmed: u32,
    /// Where the chase has come to, and where he was last.
    chase: Option<(Vec3, Vec3)>,
}

pub fn asked() -> bool {
    std::env::var("MINDTIDE_SPOTS").is_ok()
}

pub struct RoundsPlugin;

impl Plugin for RoundsPlugin {
    fn build(&self, app: &mut App) {
        let Ok(file) = std::env::var("MINDTIDE_SPOTS") else { return };
        let spots = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Vec<Spot>>(&t).ok());
        let Some(spots) = spots.filter(|s| !s.is_empty()) else {
            error!("no spots to measure in {file}");
            return;
        };
        app.insert_resource(Rounds { spots, at: 0, since: None, last: Instant::now(), frames: vec![], developing: 0, means: vec![], filmed: 0, chase: None })
            .add_systems(PreUpdate, (keys.after(IntentSystems), lamps, smooths, asks).in_set(crate::state::Playing))
            .add_systems(Last, go_round.in_set(crate::state::Playing));
        #[cfg(feature = "autotest")]
        app.add_systems(PreUpdate, (blows, takes, body).after(IntentSystems).in_set(crate::state::Playing));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_unmade.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Each in its turn, and once.
fn asks(rounds: Res<Rounds>, mut ask: MessageWriter<ToGame>, mut done: Local<(usize, usize)>) {
    let (Some(spot), Some(since)) = (rounds.spots.get(rounds.at), rounds.since) else { return };
    if done.0 != rounds.at {
        *done = (rounds.at, 0);
    }
    let gone = Instant::now().saturating_duration_since(since).as_secs_f32();
    let second = match spot.film > 0.0 {
        true if rounds.filmed > 0 => rounds.filmed as f32 / spot.a_second.unwrap_or(12.0),
        true => (gone - SETTLE * 2.0).min(0.0),
        false => gone,
    };
    while let Some((_, what)) = spot.asks.get(done.1).filter(|(when, _)| second >= *when) {
        ask.write(what.clone());
        done.1 += 1;
    }
}

/// The sword is in the hand where there are blows, and strikes as if the button were pressed.
#[cfg(feature = "autotest")]
fn blows(rounds: Res<Rounds>, time: Res<Time>, mut intent: ResMut<PlayerIntent>, mut carried: Query<(&mut super::in_hand::Carried, &mut Transform)>, mut last: Local<(Option<usize>, f32)>) {
    let Some(every) = rounds.spots.get(rounds.at).filter(|_| rounds.since.is_some()).and_then(|s| s.blows) else { return };
    if last.0 != Some(rounds.at) {
        *last = (Some(rounds.at), 0.0);
        carried.iter_mut().for_each(|(mut one, mut at)| one.show("held", &mut at));
    }
    last.1 += time.delta_secs();
    if last.1 > every {
        last.1 = 0.0;
        intent.use_hand = true;
    }
}

/// Things are changed as in the game, by asking for them; all of them are carried.
#[cfg(feature = "autotest")]
fn takes(
    rounds: Res<Rounds>,
    mut carried: Query<&mut super::in_hand::Carried>,
    mut hands: ResMut<super::loose::Hands>,
    lanterns: Query<Entity, With<super::hand_lamp::HandLamp>>,
    mut ask: MessageWriter<ToGame>,
    mut last: Local<Option<(usize, usize)>>,
) {
    let Some(spot) = rounds.spots.get(rounds.at).filter(|s| !s.takes.is_empty() && rounds.since.is_some()) else { return };
    let second = rounds.filmed as f32 / spot.a_second.unwrap_or(12.0);
    let Some(step) = spot.takes.iter().rposition(|(from, _)| second >= *from) else { return };
    let lantern = lanterns.iter().next().filter(|_| spot.takes[step].1 == "Lantern");
    if last.replace((rounds.at, step)) == Some((rounds.at, step)) {
        // It stands further off than one reaches, and is lost until it has come.
        if hands.0.is_none() && lantern.is_some() {
            hands.0 = lantern;
        }
        return;
    }
    carried.iter_mut().for_each(|mut one| one.carry());
    let what = spot.takes[step].1.as_str();
    // Only a lantern is put there: to be set down for the next thing is what the film shows.
    if lantern.is_some() {
        hands.0 = lantern;
    }
    ask.write(ToGame::InHand { what: Some(what.to_string()).filter(|w| !w.is_empty() && w != "Lantern") });
}

/// Hurt once, G once, and from where one is seen. The view is left alone in lists that never speak of it: `MINDTIDE_EYE` holds there.
#[cfg(feature = "autotest")]
fn body(
    rounds: Res<Rounds>,
    me: Option<Single<Entity, With<crate::player::Player>>>,
    mut intent: ResMut<PlayerIntent>,
    mut eye: ResMut<crate::state::Eye>,
    mut harm: MessageWriter<crate::health::Harm>,
    mut done: Local<[Option<usize>; 2]>,
    stands: Query<&crate::player::motion::Motion>,
    mut asked: Local<f32>,
    mut ran: Local<(usize, usize)>,
) {
    use crate::state::Eye;
    let Some(spot) = rounds.spots.get(rounds.at).filter(|_| rounds.since.is_some()) else { return };
    if rounds.spots.iter().any(|s| s.eye.is_some()) {
        eye.set_if_neq(match spot.eye.as_deref() {
            Some("behind") => Eye::Behind,
            Some("front") => Eye::Front,
            _ => Eye::Own,
        });
    }
    if rounds.spots.iter().any(|s| s.outside.is_some() || s.fixed.is_some())
        && let Ok(mut outside) = super::body::OUTSIDE.lock()
    {
        // One that stands still counts as outside too, wherever it is.
        *outside = spot.outside.or(spot.fixed.map(|_| [4.0, 0.0, 0.0])).map(|[far, round, up]| [far, round, up, f32::MAX]);
    }
    if rounds.spots.iter().any(|s| s.fixed.is_some())
        && let Ok(mut fixed) = super::body::FIXED.lock()
    {
        *fixed = spot.fixed.map(|two| two.map(Vec3::from));
    }
    // The key goes down and up again: asked for twice a second until it is so.
    let since = rounds.since.map_or(0.0, |since| Instant::now().saturating_duration_since(since).as_secs_f32());
    if rounds.spots.iter().any(|s| s.crouches) && since > 0.5 && (since - *asked).abs() > 0.5 && stands.iter().any(|m| m.low != spot.crouches) {
        *asked = since;
        intent.crouch = true;
    }
    if rounds.filmed == 0 {
        return;
    }
    let second = rounds.filmed as f32 / spot.a_second.unwrap_or(12.0);
    if ran.0 != rounds.at {
        *ran = (rounds.at, 0);
    }
    if let (Some((to, key)), Some(me)) = (spot.runs.get(ran.1).filter(|_| second >= spot.after), stands.iter().next()) {
        intent.look_towards(me.pos, Vec3::new(to[0], me.pos.y, to[1]));
        intent.travel = Vec3::Z;
        intent.sprint = true;
        if Vec2::from(*to).distance(me.pos.xz()) < 0.45 {
            intent.jump |= key == "jump";
            intent.crouch |= key == "crouch";
            ran.1 += 1;
        }
    }
    if spot.grabs.is_some_and(|at| second >= at) && done[0].replace(rounds.at) != Some(rounds.at) {
        intent.grab = true;
    }
    if let (Some((at, much)), Some(me)) = (spot.hurts, me)
        && second >= at
        && done[1].replace(rounds.at) != Some(rounds.at)
    {
        harm.write(crate::health::Harm { on: *me, much, kind: crate::health::Kind::Trial, from: None });
    }
}

/// The lamps one has on oneself there.
fn lamps(rounds: Res<Rounds>, mut worn: ResMut<super::worn_lamp::Worn>, mut hands: ResMut<super::loose::Hands>, lanterns: Query<Entity, With<super::hand_lamp::HandLamp>>, mut held: Local<bool>) {
    let Some(spot) = rounds.spots.get(rounds.at) else { return };
    let second = rounds.filmed as f32 / spot.a_second.unwrap_or(12.0);
    let on = spot.worn && !(spot.blinks && second as u32 % 2 == 0);
    if worn.on != on {
        worn.on = on;
    }
    // Once one stands there: whoever jumps so far loses what is in the hand.
    let there = rounds.since.is_some_and(|since| Instant::now().saturating_duration_since(since).as_secs_f32() > 0.3);
    if spot.held && there && hands.0.is_none() {
        hands.0 = lanterns.iter().next();
        *held = true;
    } else if *held && !spot.held {
        hands.0 = None;
        *held = false;
    }
}

/// The smoothing or the water changes while the world runs, as on the page "graphics"; and how long the pictures after it take, with what they still lack.
fn smooths(rounds: Res<Rounds>, mut graphics: ResMut<crate::graphics::Graphics>, mut told: Local<(u32, Option<Instant>)>) {
    use crate::graphics::What;
    let Some(spot) = rounds.spots.get(rounds.at).filter(|s| !(s.smooths.is_empty() && s.waters.is_empty()) && rounds.since.is_some()) else { return };
    let second = rounds.filmed as f32 / spot.a_second.unwrap_or(12.0);
    for (what, name, steps) in [(What::Smooth, "smoothing", &spot.smooths), (What::Water, "water", &spot.waters)] {
        let Some((_, to)) = steps.iter().rev().find(|(from, _)| second >= *from) else { continue };
        if graphics.get(what) != *to {
            info!("{} picture {}: {name} to {to}", spot.name, rounds.filmed);
            graphics.at(what, Some(*to));
        }
    }
    if told.0 != rounds.filmed {
        let took = told.1.replace(Instant::now()).map_or(0.0, |then| then.elapsed().as_secs_f32() * 1000.0);
        println!("LACKS {} {} {} {took:.0}", spot.name, rounds.filmed, UNMADE.load(Relaxed));
        told.0 = rounds.filmed;
    }
}

/// Whether the left and the right button are down so many seconds after one came, for `casts`.
fn casting((pages, every, long): (u32, f32, f32), gone: f32) -> (bool, bool) {
    const TURNS: f32 = 0.8;
    let turned = pages as f32 * TURNS + 1.0;
    if gone < turned {
        let turn = (gone - 0.5) / TURNS;
        return (false, turn >= 0.0 && turn < pages as f32 && turn.fract() * TURNS < 0.1);
    }
    ((gone - turned) % every.max(0.1) < long, false)
}

/// What a player would press at this spot.
fn keys((time, rounds): (Res<Time>, Res<Rounds>), mut intent: ResMut<PlayerIntent>, mut pressed: Local<Option<usize>>, mut down: Local<bool>, mut jumped: Local<(usize, usize)>) {
    let (Some(spot), Some(since)) = (rounds.spots.get(rounds.at), rounds.since) else { return };
    let filmed = rounds.filmed as f32 / spot.a_second.unwrap_or(12.0);
    if spot.enters.is_some_and(|at| filmed >= at) && *pressed != Some(rounds.at) {
        *pressed = Some(rounds.at);
        intent.interact = true;
    }
    let (casts, turns) = spot.casts.map_or((false, false), |c| casting(c, Instant::now().saturating_duration_since(since).as_secs_f32()));
    let using = casts || spot.holds.is_some_and(|[from, to]| (from..to).contains(&filmed));
    intent.use_hand |= using && !std::mem::replace(&mut *down, using);
    *down = using;
    intent.using |= using;
    intent.second |= spot.chooses.is_some_and(|[from, to, _]| (from..to).contains(&filmed));
    intent.hand.x += spot.chooses.filter(|[from, to, _]| (*from + 0.6..*to - 0.6).contains(&filmed)).map_or(0.0, |c| c[2] * time.delta_secs());
    if jumped.0 != rounds.at {
        *jumped = (rounds.at, 0);
    }
    if rounds.filmed > 0 && spot.jumps.get(jumped.1).is_some_and(|at| filmed >= *at) {
        (jumped.1, intent.jump) = (jumped.1 + 1, true);
    }
    intent.second |= turns || spot.seconds.iter().any(|at| (*at..*at + 0.1).contains(&filmed));
    if !spot.goes.is_empty() {
        let second = rounds.filmed as f32 / spot.a_second.unwrap_or(12.0);
        if let Some((_, [aside, ahead])) = spot.goes.iter().rev().find(|(from, _)| second >= *from) {
            intent.travel = Vec3::new(*aside, 0.0, *ahead);
        }
        return;
    }
    if !spot.press && !spot.ahead || Instant::now().saturating_duration_since(since).as_secs_f32() < 0.4 {
        return;
    }
    if spot.press && *pressed != Some(rounds.at) {
        *pressed = Some(rounds.at);
        intent.interact = true;
    } else if spot.ahead {
        intent.travel = Vec3::Z;
    }
}

fn go_round(
    mut commands: Commands,
    mut rounds: ResMut<Rounds>,
    mut ask: MessageWriter<ToGame>,
    picture: Option<Res<Picture>>,
    mut exit: MessageWriter<AppExit>,
    (mut brush, origin, mut ships, mut wolf, mut open): (ResMut<Brush>, Res<Origin>, Query<&mut super::ship::Ship>, ResMut<super::werewolf::Called>, ResMut<super::see_through::Portals>),
    (wolves, coming, folk, awaited): (super::werewolf::Whereabouts, Query<(), With<Screenshot>>, Query<(&super::islanders::Islander, &GlobalTransform)>, Res<super::islanders::Folk>),
    (mut clock, mut played): (ResMut<TimeUpdateStrategy>, Local<f32>),
    mut whole: Local<(u32, f32)>,
) {
    let now = Instant::now();
    let took = now.duration_since(std::mem::replace(&mut rounds.last, now)).as_secs_f32() * 1000.0;
    // With `MINDTIDE_LOADER=1` it looks about first, as for a player.
    if crate::ready::hidden() {
        return;
    }
    let Some(spot) = rounds.spots.get(rounds.at) else {
        // Pictures still on their way would be lost.
        if !coming.is_empty() {
            return;
        }
        let mean = rounds.means.iter().sum::<f32>() / rounds.means.len() as f32;
        println!("SPOT average {mean:.2}");
        exit.write(AppExit::Success);
        return;
    };
    let Some(since) = rounds.since else {
        // Time stands still, or it is evening with all lamps lit by the last spot: on 28 December that made the woods 5 ms dearer.
        if rounds.at == 0 {
            ask.write(ToGame::Clock { hour: Some(17.0), minutes: Some(0.0), day: Some(0) });
        }
        open.0 = std::array::from_fn(|i| spot.portals.get(i).map(|[at, out]| super::portal::Portal::on(origin.here(IVec2::ZERO).extend(0.0).xzy() + Vec3::from(*at), (*out).into(), Vec3::X)));
        if spot.hour.is_some() {
            ask.write(ToGame::Clock { hour: spot.hour, minutes: None, day: Some(0) });
        }
        if let Some([x, y, z, bow]) = spot.ship {
            let off = origin.here(IVec2::ZERO);
            ships.iter_mut().for_each(|mut ship| ship.park([x + off.x, y, z + off.y, bow]));
        }
        #[cfg(feature = "measure")]
        {
            *crate::measure::WITHOUT.lock().unwrap() = spot.without.clone();
        }
        wolf.0 = spot.wolf.clone().filter(|w| !w.flees);
        for (name, on) in &spot.switches {
            ask.write(ToGame::Switch { names: vec![name.clone()], on: *on });
        }
        ask.write(ToGame::Weather { kind: spot.weather });
        ask.write(ToGame::Sound(if spot.by_ear { SoundView::Sight { slow: 10.0 } } else { SoundView::Off }));
        ask.write(ToGame::Teleport { pos: spot.pos, target: spot.target, walk: spot.on_foot });
        // The first spot also waits for what still arrives, as the page does.
        rounds.since = Some(now + std::time::Duration::from_secs_f32(if rounds.at == 0 { 3.0 } else { 0.0 }));
        return;
    };
    // The time to settle begins when all there is to see here can be drawn, and the islanders are themselves.
    if whole.0 < WHOLE {
        whole.0 = if UNMADE.load(Relaxed) == 0 && !awaited.waits { whole.0 + 1 } else { 0 };
        whole.1 += took / 1000.0;
        // Whoever is filmed is worth a longer wait: without a card their programs take minutes.
        let longest = if spot.beside.is_some() { FOR_SOMEBODY } else { LONGEST };
        if whole.0 < WHOLE && whole.1 < longest {
            rounds.since = Some(since.max(now));
            return;
        }
        if whole.0 < WHOLE {
            println!("NOTE  {}: {} programs are still not made after {longest} s; measured without what they draw", spot.name, UNMADE.load(Relaxed));
        }
        *whole = (WHOLE, whole.1);
    }
    let gone = now.saturating_duration_since(since).as_secs_f32();
    if let Some(who) = &spot.beside
        && let Some((_, at)) = folk.iter().find(|(one, _)| one.who == who)
    {
        let off = origin.here(IVec2::ZERO);
        let on = |p: [f32; 3]| (at.transform_point(p.into()) - Vec3::new(off.x, 0.0, off.y)).into();
        ask.write(ToGame::Teleport { pos: on(spot.pos), target: on(spot.target), walk: false });
    }
    if let Some((x, z, wide, kind)) = spot.brush {
        let off = origin.here(IVec2::ZERO);
        let [settle, hold, rest] = BRUSH;
        let held = (settle..settle + hold).contains(&gone);
        if let Some(why) = brush.why.filter(|_| held) {
            println!("      the brush does nothing here: {why}");
        }
        *brush = Brush { on: gone < settle + hold + rest, at: Some(Vec3::new(x + off.x, spot.pos[1], z + off.y)), wide, kind, held, ..default() };
        if gone < settle + hold + rest {
            return;
        }
    } else if gone < SETTLE {
        return;
    }
    if spot.film > 0.0 && rounds.developing == 0 {
        let (long, name) = (spot.film, spot.name.clone());
        let (from, over, target) = (Vec3::from(spot.pos), spot.over, spot.target);
        let (rate, kind) = spot.a_second.map_or((12.0, "png"), |r| (r, "jpg"));
        // Longer to settle: what still comes in would be seen.
        let mut at = gone - SETTLE * 2.0;
        if spot.a_second.is_some() {
            // More than thirty a second: as many as the owner's screen, for what drags a trail does so from picture to picture.
            let tick = if rate > 30.0 { TICK / 2.0 } else { TICK };
            *clock = TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(tick));
            if at > 0.0 {
                *played += tick;
            }
            at = if at > 0.0 { *played } else { at };
        }
        if at > 0.0 && wolf.0.is_none() && spot.wolf.is_some() {
            wolf.0 = spot.wolf.clone();
        }
        if let Some([pos, target]) = spot.glide {
            let share = (at / long).clamp(0.0, 1.0);
            // Towards somebody, if it says beside whom.
            let one = spot.beside.as_ref().and_then(|who| folk.iter().find(|(one, _)| one.who == *who)).map(|(_, at)| *at);
            let off = origin.here(IVec2::ZERO);
            let on = |from: [f32; 3], to: [f32; 3]| {
                let to = Vec3::from(from).lerp(to.into(), share);
                one.map_or(to, |one| one.transform_point(to) - Vec3::new(off.x, 0.0, off.y)).into()
            };
            ask.write(ToGame::Teleport { pos: on(spot.pos, pos), target: on(spot.target, target), walk: false });
        }
        if at > 0.0
            && rounds.filmed == 0
            && let Some((shows, much)) = spot.feels.clone()
        {
            ask.write(ToGame::Face { shows, much });
        }
        let kept_from = spot.after - 0.3;
        if let Some(after) = spot.chase {
            let (from, him) = rounds.chase.unwrap_or((spot.pos.into(), spot.target.into()));
            let him = wolves.now().unwrap_or(him);
            let step = (him - from).with_y(0.0).normalize_or_zero() * if at > after { 4.0 * TICK } else { 0.0 };
            let pos = wolves.standing(from + step);
            ask.write(ToGame::Teleport { pos: pos.into(), target: (him + Vec3::Y * 1.2).into(), walk: false });
            rounds.chase = Some((pos, him));
        }
        if let Some(over) = over {
            let part = 1.0 - (2.0 * (at / long).clamp(0.0, 1.0) - 1.0).abs();
            ask.write(ToGame::Teleport { pos: from.lerp(over.into(), part).into(), target, walk: false });
        }
        if at >= rounds.filmed as f32 / rate
            && let Ok(dir) = std::env::var("MINDTIDE_SHOTS")
        {
            if at >= kept_from {
                let shot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
                commands.spawn(shot).observe(save_to_disk(format!("{dir}/{name}-{:03}.{kind}", rounds.filmed)));
            }
            rounds.filmed += 1;
        }
        if at > long {
            rounds.chase = None;
            *played = 0.0;
            *clock = TimeUpdateStrategy::Automatic;
            rounds.filmed = 0;
            rounds.developing = DEVELOP;
        }
        return;
    }
    if rounds.developing == 0 {
        if rounds.frames.is_empty()
            && let Some((shows, much)) = rounds.spots[rounds.at].feels.clone()
        {
            ask.write(ToGame::Face { shows, much });
        }
        if rounds.frames.is_empty() && rounds.spots[rounds.at].clap {
            ask.write(ToGame::Sound(SoundView::Clap));
        }
        #[cfg(feature = "measure")]
        if rounds.frames.is_empty() {
            *crate::measure::COUNTS.lock().unwrap() = Some(rounds.spots[rounds.at].name.clone());
        }
        rounds.frames.push(took);
        if gone < SETTLE + COUNT {
            return;
        }
        #[cfg(feature = "measure")]
        {
            *crate::measure::COUNTS.lock().unwrap() = None;
        }
        let mut frames = std::mem::take(&mut rounds.frames);
        // Twelve pictures at a time, the middle one of each: a lone late one is no price.
        let peak = frames.chunks(12).map(|c| { let mut c = c.to_vec(); c.sort_by(f32::total_cmp); c[c.len() / 2] }).fold(0.0, f32::max);
        println!("PEAK {} {peak:.3}", rounds.spots[rounds.at].name);
        frames.sort_by(f32::total_cmp);
        let of = |f: &[f32]| f.iter().sum::<f32>() / f.len().max(1) as f32;
        let slowest = &frames[frames.len() - (frames.len() / 20).max(1)..];
        let late = frames.iter().filter(|ms| **ms > LATE).count();
        println!("SPOT {} {:.2} {:.2} {:.2} {} {late}", rounds.spots[rounds.at].name, of(&frames), of(slowest), frames[frames.len() - 1], frames.len());
        // The middle one: what one late picture does not shift.
        println!("MIDDLE {} {:.3}", rounds.spots[rounds.at].name, frames[frames.len() / 2]);
        rounds.means.push(of(&frames));
        if let Some(dir) = std::env::var("MINDTIDE_SHOTS").ok().filter(|d| !d.is_empty()) {
            let shot = picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
            commands.spawn(shot).observe(save_to_disk(format!("{dir}/{}.png", rounds.spots[rounds.at].name)));
            rounds.developing = DEVELOP;
            return;
        }
    } else if rounds.developing > 1 {
        rounds.developing -= 1;
        return;
    }
    rounds.developing = 0;
    rounds.at += 1;
    rounds.since = None;
    *whole = (0, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_the_pages_and_then_casts_again_and_again() {
        let presses = |which: fn((bool, bool)) -> bool, pages: u32, to: f32| {
            let down: Vec<bool> = (0..(to * 60.0) as usize).map(|i| which(casting((pages, 1.5, 0.8), i as f32 / 60.0))).collect();
            down.windows(2).filter(|w| !w[0] && w[1]).count()
        };
        for pages in 0..3 {
            assert_eq!(presses(|b| b.1, pages, 12.0), pages as usize, "pages");
            assert_eq!(presses(|b| b.0, pages, 1.0 + pages as f32 * 0.8 + 4.4), 3, "casts");
        }
        assert!((0..60).all(|i| casting((0, 1.5, 0.8), i as f32 / 61.0) == (false, false)), "none before it has settled");
    }
}
