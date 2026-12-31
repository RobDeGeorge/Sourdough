//! Plays "Last Light" from the title to the end by itself: `MINDTIDE_BOT=1 MINDTIDE_GAME=1`, with `MINDTIDE_BLIND=1`
//! without drawing and as fast as it goes. It does not walk but is set down where it wants to be: that everything can
//! be reached on foot is for whoever plays. It goes through the same finds, lamp, wolf, pages and ends as a player.
//! `MINDTIDE_BOT=idle` brings no oil and has to lose. `MINDTIDE_BOT=sights` only takes pictures: a day, then the third
//! night with the wolf and a ship from near by, a page and an ending; `ship` only the ship. `MINDTIDE_SHOTS` is a folder for pictures.

use bevy::camera::primitives::{Aabb, MeshAabb};
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling, VisibilitySystems, calculate_bounds};
use bevy::ecs::schedule::ScheduleCleanupPolicy;
use bevy::pbr::check_entities_needing_specialization;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::time::Duration;

use super::rules::{End, Event, Phase};
use super::{BESIDE_THE_FIRE, DOCK, Find, Game, Happened, OIL_ROOM, ToLay, What, Wish};
use crate::messages::ToGame;
use crate::player::{IntentSystems, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::world::lamps::{ByHand, GREAT};
use crate::world::offscreen::Picture;
use crate::world::painted::Painted;
use crate::world::werewolf::{Bite, Hunt, Whereabouts};

pub struct BotPlugin;

impl Plugin for BotPlugin {
    fn build(&self, app: &mut App) {
        let Ok(how) = std::env::var("MINDTIDE_BOT") else { return };
        if crate::autotest::blind() {
            // The light changes every surface in every frame, and for each the engine measures its mesh again. With nothing
            // drawn those are still in memory, millions of points: nine tenths of all the time. Once is enough.
            let gone = app.remove_systems_in_set(PostUpdate, calculate_bounds, ScheduleCleanupPolicy::RemoveSystemsOnly);
            let more = app.remove_systems_in_set(PostUpdate, check_entities_needing_specialization::<Painted>, ScheduleCleanupPolicy::RemoveSystemsOnly);
            println!("without drawing, so left out: {gone:?} {more:?}");
            app.add_systems(PostUpdate, bounds_once.in_set(VisibilitySystems::CalculateBounds));
        }
        // As long for every picture, however long it takes to make.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_micros(33_333)));
        app.insert_resource(Bot {
            frames: 0,
            ready: 0,
            open: 0,
            since: std::time::Instant::now(),
            idle: how == "idle",
            sights: how == "sights" || how == "ship",
            wait: 0.0,
            dark: 0.0,
            all: 0.0,
            bites: 0,
            hunts: 0,
            hunted: false,
            swings: false,
            // For the ship alone the wolf counts as seen.
            shots: if how == "ship" { vec!["wolf".into()] } else { vec![] },
        }).add_systems(Update, (sights, play).chain().run_if(in_state(AppState::Playing))).add_systems(PreUpdate, swing.after(IntentSystems));
    }
}

type Unmeasured = (Without<Aabb>, Without<NoFrustumCulling>, Without<NoAutoAabb>);

fn bounds_once(mut commands: Commands, meshes: Res<Assets<Mesh>>, new: Query<(Entity, &Mesh3d), Unmeasured>) {
    for (one, mesh) in &new {
        if let Some(bounds) = meshes.get(mesh).and_then(|m| m.get_aabb()) {
            commands.entity(one).try_insert(bounds);
        }
    }
}

#[derive(Resource)]
struct Bot {
    frames: u32,
    ready: u32,
    open: u32,
    since: std::time::Instant,
    idle: bool,
    sights: bool,
    wait: f32,
    /// Seconds until a lamp that went out is lit again.
    dark: f32,
    all: f32,
    bites: u32,
    hunts: u32,
    hunted: bool,
    swings: bool,
    shots: Vec<String>,
}

impl Bot {
    fn has(&self, name: &str) -> bool {
        self.shots.iter().any(|s| s.starts_with(name))
    }
}

/// Fast to the third night, slowly through it, and to the end once all has been seen.
fn sights(bot: Res<Bot>, ships: Query<(), With<super::Vessel>>, mut game: ResMut<Game>, mut ask: MessageWriter<ToGame>) {
    if !bot.sights || bot.ready < 40 || matches!(game.run.phase, Phase::Title | Phase::Over(_)) {
        return;
    }
    if game.run.night == 1 {
        // As if two nights were over.
        (game.run.night, game.run.saved, game.run.phase) = (2, 3, Phase::Night);
        game.run.into = super::rules::NIGHT - 0.1;
    }
    let haste = if game.run.phase != Phase::Night || bot.has("wolf") && ships.is_empty() { 16.0 } else { 2.0 };
    if game.haste != haste {
        game.haste = haste;
        if game.runs {
            ask.write(ToGame::Clock { hour: None, minutes: Some(super::rules::DAY_MINUTES / haste), day: None });
        }
    }
    if bot.has("wolf") && bot.has("ship") {
        (game.run.pages, game.run.phase) = (super::PAGES, Phase::Over(End::Relieved));
    }
}

/// The left button, as long as the wolf is in reach.
fn swing(bot: Res<Bot>, mut intent: ResMut<PlayerIntent>) {
    intent.use_hand |= bot.swings;
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut commands: Commands,
    time: Res<Time>,
    mut bot: ResMut<Bot>,
    game: Res<Game>,
    (lay, hunt, picture, he, eye): (Res<ToLay>, Res<Hunt>, Option<Res<Picture>>, Whereabouts, Single<&Transform, With<PlayerCamera>>),
    (finds, ships): (Query<&Find>, Query<&Transform, (With<super::Vessel>, Without<PlayerCamera>)>),
    mut wish: ResMut<Wish>,
    mut hand: ResMut<ByHand>,
    mut happened: MessageReader<Happened>,
    mut bites: MessageReader<Bite>,
    mut ask: MessageWriter<ToGame>,
    mut exit: MessageWriter<AppExit>,
) {
    let dt = time.delta_secs();
    let run = &game.run;
    // Pictures before everything can be drawn would be empty. Ready is what stays so for a while.
    if picture.is_some() && bot.ready < 40 {
        bot.ready = if crate::autotest::still_unbuilt() == 0 { bot.ready + 1 } else { 0 };
        if bot.ready == 40 {
            println!("everything can be drawn after {:.0} real seconds", bot.since.elapsed().as_secs_f32());
        }
        return;
    }
    bot.frames += 1;
    if bot.frames % 600 == 0 {
        println!("{:6.0} s  frame {}  {:?} of day {}, {:.0} s in, {:.1} real seconds", bot.all, bot.frames, run.phase, run.night, run.into, bot.since.elapsed().as_secs_f32());
        bot.since = std::time::Instant::now();
    }
    bot.all += dt * game.haste;
    bot.wait -= dt;
    bot.bites += bites.read().count() as u32;
    bot.hunts += (hunt.near && !bot.hunted) as u32;
    bot.hunted = hunt.near;
    // The third night it lets itself be bitten, the fourth it fights.
    let sights = bot.sights;
    let wolf = he.now().filter(|at| hunt.near && if sights { at.distance(eye.translation) < 22.0 } else { run.night == 4 && at.distance(eye.translation) < 4.5 });
    bot.swings = wolf.is_some() && !sights;
    let faced = |at: Vec3| (at - eye.translation).normalize_or(Vec3::Y).dot(*eye.forward()) > 0.93;
    if wolf.is_some() {
        bot.wait = bot.wait.min(0.15);
    }
    for Happened(event) in happened.read() {
        println!("{:6.0} s  night {}  {event:?}  oil {:.0} health {:.0}", bot.all, run.night, run.oil, run.health);
        match event {
            Event::Dusk => bot.dark = 8.0,
            Event::Gust | Event::Dry => bot.dark = 14.0,
            _ => {}
        }
    }
    if run.phase == Phase::Night && !bot.idle && bot.dark > 0.0 {
        bot.dark -= dt * game.haste;
        if bot.dark <= 0.0 && run.oil > 0.0 {
            hand.set(GREAT, true);
        }
    }
    let name = match (game.reading, run.phase) {
        (Some(_), _) => "page".to_string(),
        (_, Phase::Night) if sights => match (wolf, ships.iter().next()) {
            (Some(wolf), _) if wolf.distance(eye.translation) < 9.0 && faced(wolf) => "wolf".into(),
            (_, Some(ship)) if bot.has("wolf") && eye.translation.distance(DOCK) < 6.0 && faced(ship.translation) => "ship".into(),
            _ => "night".into(),
        },
        (_, Phase::Night) if hunt.near => format!("wolf-{}", run.night),
        (_, phase) => format!("{phase:?}-{}", run.night).to_lowercase().replace(['(', ')'], "-"),
    };
    // A page is open only a moment after the game is at it.
    let paged = game.reading.is_some() || matches!(run.phase, Phase::Title | Phase::Choose | Phase::Over(_));
    bot.open = if paged { bot.open + 1 } else { 0 };
    if paged && bot.open < 10 {
        return;
    }
    // Late enough that something has happened there.
    let ripe = !matches!(run.phase, Phase::Day | Phase::Night) || run.into > 12.0 || matches!(name.as_str(), "wolf" | "ship");
    if ripe && bot.wait < 0.5 && !bot.shots.contains(&name) && let Ok(folder) = std::env::var("MINDTIDE_SHOTS") {
        let shot = match &picture {
            Some(picture) => Screenshot::image(picture.0.clone()),
            None => Screenshot::primary_window(),
        };
        commands.spawn(shot).observe(save_to_disk(format!("{folder}/{name}.png")));
        bot.shots.push(name);
        bot.wait = bot.wait.max(0.6);
        return;
    }
    if bot.wait > 0.0 {
        return;
    }
    bot.wait = 1.6 / game.haste.sqrt();
    // The way to look, and not the place looked at.
    let mut stand = |at: Vec2, look: Vec3| _ = ask.write(ToGame::Stand { x: at.x, z: at.y, look: Some((look - Vec3::new(at.x, eye.translation.y.min(8.0), at.y)).to_array()) });
    if game.reading.is_some() {
        wish.on = true;
        return;
    }
    let light = Vec3::new(17.0, 13.0, 15.9);
    match run.phase {
        Phase::Title => wish.on = true,
        Phase::Choose => wish.one = Some(0),
        Phase::Day | Phase::Night if bot.idle => {}
        Phase::Day | Phase::Night => {
            let next = |what: What| finds.iter().find(|f| f.what == what).map(|f| f.foot);
            let waits = run.phase == Phase::Night && (3..5).contains(&run.night) && run.into < 75.0;
            if let Some(wolf) = wolf {
                stand(eye.translation.xz(), wolf + Vec3::Y);
                bot.wait = 0.3;
                return;
            }
            if let Some(ship) = ships.iter().next().filter(|_| sights && bot.has("wolf")) {
                stand(DOCK.xz(), ship.translation + Vec3::Y * 8.0);
                return;
            }
            let goes = if waits {
                Vec3::new(30.0, 0.0, 45.0)
            } else if let Some(at) = next(What::Castaway) {
                at
            } else if run.flasks == run.carries() && run.oil < 50.0 {
                Vec3::new(OIL_ROOM.0.x, 0.0, OIL_ROOM.0.y)
            } else if let Some(at) = next(What::Page).filter(|_| lay.0.is_empty()) {
                at
            } else if let Some(at) = next(What::Flask).filter(|_| run.flasks < run.carries()) {
                at
            } else if run.phase == Phase::Night && run.into < 60.0 {
                // Out in the open, for the wolf to come.
                Vec3::new(30.0, 0.0, 45.0)
            } else if run.flasks > 0 && run.oil < 50.0 {
                Vec3::new(OIL_ROOM.0.x, 0.0, OIL_ROOM.0.y)
            } else {
                Vec3::new(BESIDE_THE_FIRE.x, 0.0, BESIDE_THE_FIRE.y)
            };
            stand(goes.xz(), light);
        }
        Phase::Leaving => stand(DOCK.xz(), light),
        Phase::Over(end) => {
            println!("over after {:.1} min: {end:?}, {} saved, {} lost, {} rescued, {} pages, {} falls, {} hunts, {} bites, driven off {}, {} points, {}", bot.all / 60.0, run.saved, run.lost, run.rescued, run.pages, run.falls, bot.hunts, bot.bites, game.drove, run.score(), run.rank());
            let well = if bot.idle { end == End::Dismissed } else { end == End::Relieved && run.pages == super::PAGES && run.rescued > 0 && bot.hunts > 0 && bot.bites > 0 && game.drove > 0 && bot.all > 1800.0 };
            exit.write(if well { AppExit::Success } else { AppExit::error() });
        }
    }
}
