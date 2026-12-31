//! "Last Light": a game baked from the kit. Five days and nights as the keeper of the lighthouse: find oil by day,
//! keep the great light burning by night, bring the ships past the rocks and yourself past the wolf.
//!
//! `rules.rs` is the game itself, without the engine. Here the world is asked and told: where things lie, what the
//! wolf may do, when the lamp goes out. `shown.rs` draws the pages and the line of what matters now, `story.rs` has the
//! words. `bot.rs` plays it through by itself, to see that it can be.

#[cfg(feature = "autotest")]
mod bot;
pub mod rules;
mod shown;
mod story;

use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::area::{CurrentArea, InArea};
use crate::messages::{ToGame, ToUi, ui_sound, Click};
use crate::player::motion::Motion;
use crate::player::{EYE_HEIGHT, IntentSystems, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::ui::Panel;
use crate::world::day::Now;
use crate::world::hearing::{happens, heard};
use crate::world::in_hand::Carried;
use crate::world::lamps::{ByHand, GREAT};
use crate::world::prowl::Howl;
use crate::world::weather::Kind;
use crate::world::werewolf::{Bite, Hunt, Whereabouts};
use crate::world::worn_lamp::Worn;
use rules::{Event, PAGES, Phase, Run};

/// The oil room's door, x and z, and how near counts as there.
const OIL_ROOM: (Vec2, f32) = (Vec2::new(11.0, 13.0), 4.5);
const TOWER: Vec2 = Vec2::new(17.07, 15.88);
const FIRE: (Vec3, f32) = (Vec3::new(5.45, 3.6, 7.25), 6.0);
/// Where one wakes up again beside it.
const BESIDE_THE_FIRE: Vec2 = Vec2::new(3.4, 9.2);
const DOCK: Vec3 = Vec3::new(-2.0, 1.1, -13.5);
/// Flasks that lie about on a day, and how far from the tower.
const FLASKS: usize = 9;
const ABOUT: (f32, f32) = (28.0, 95.0);
const TAKES: f32 = 2.2;
/// How far out ships pass, and from where to where.
const OFFING: f32 = -210.0;
const PASSAGE: f32 = 170.0;
/// The sword reaches the wolf from so far.
const REACHES: f32 = 3.3;

/// Whether this is played, and not a walk, a picture or a test of the kit underneath.
pub fn on() -> bool {
    !crate::ui::unattended() || std::env::var_os("MINDTIDE_GAME").is_some()
}

/// What somebody chose on a page: by keys, or the bot.
#[derive(Resource, Default)]
struct Wish {
    on: bool,
    one: Option<usize>,
}

#[derive(Resource)]
struct Game {
    run: Run,
    /// A page of the logbook that is open now, from 1.
    reading: Option<u8>,
    given: bool,
    blows: u8,
    /// How often the wolf was driven off.
    drove: u32,
    /// Seconds until the next blow counts.
    swung: f32,
    /// How red the edges are from a bite.
    hurt: f32,
    best: u32,
    /// The clock runs.
    runs: bool,
    fresh: bool,
    /// How many times faster the days go by, for a quick look: `MINDTIDE_HASTE`.
    haste: f32,
}

impl Game {
    fn new(seed: u32) -> Self {
        Self { run: Run::new(seed), reading: None, given: false, blows: 0, drove: 0, swung: 0.0, hurt: 0.0, best: best(), runs: true, fresh: true, haste: haste() }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Flask,
    Page,
    Castaway,
}

/// Something to be found.
#[derive(Component)]
struct Find {
    what: What,
    foot: Vec3,
}

#[derive(Component)]
struct Vessel {
    number: u32,
    /// Seconds it has been sinking, if it is.
    sinks: Option<f32>,
    at: f32,
}

/// What is still to be laid out.
#[derive(Resource, Default)]
struct ToLay(Vec<What>);

/// A line of news, and seconds it has been there.
#[derive(Resource, Default)]
struct News(Vec<(String, f32)>);

impl News {
    fn say(&mut self, words: impl Into<String>) {
        let words = words.into();
        info!("game: {words}");
        // The same news of a different number takes the place of the old.
        let kind = |s: &str| s.split(':').next().unwrap_or(s).to_string();
        self.0.retain(|n| kind(&n.0) != kind(&words));
        self.0.push((words, 0.0));
        if self.0.len() > 3 {
            self.0.remove(0);
        }
    }
}

#[derive(Message)]
struct Happened(Event);

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Game::new(seed()))
            .init_resource::<Wish>()
            .init_resource::<ToLay>()
            .init_resource::<News>()
            .add_message::<Happened>()
            .add_observer(tidy_model)
            .add_plugins(shown::ShownPlugin)
            .add_systems(PreUpdate, no_flying.after(IntentSystems))
            .add_systems(
                Update,
                (choose, turn_pages, time_goes_by, answer, lay, find, wolf, strike, vessels, at_places).chain().run_if(in_state(AppState::Playing).and_then(resource_exists::<Now>)),
            );
        #[cfg(feature = "autotest")]
        app.add_plugins(bot::BotPlugin);
    }
}

fn seed() -> u32 {
    let said = std::env::var("MINDTIDE_SEED").ok().and_then(|s| s.parse().ok());
    said.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs() as u32 ^ d.subsec_nanos()))
}

fn haste() -> f32 {
    std::env::var("MINDTIDE_HASTE").ok().and_then(|h| h.parse().ok()).map_or(1.0, |h: f32| h.clamp(1.0, 20.0))
}

fn best_file() -> Option<std::path::PathBuf> {
    (!crate::ui::unattended()).then(crate::ui::desktop::keep::folder).flatten().map(|f| f.join("last-light-best.txt"))
}

fn best() -> u32 {
    best_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// Free flight is a tool of the workshop.
fn no_flying(mut intent: ResMut<PlayerIntent>) {
    intent.toggle_mode = false;
}

fn keys_say(keys: &ButtonInput<KeyCode>) -> Wish {
    use KeyCode::*;
    let one = [[Digit1, Numpad1], [Digit2, Numpad2], [Digit3, Numpad3]].iter().position(|k| keys.any_just_pressed(*k));
    Wish { on: keys.any_just_pressed([Enter, NumpadEnter]), one }
}

fn choose(
    mut game: ResMut<Game>,
    (mut wish, keys): (ResMut<Wish>, Option<Res<ButtonInput<KeyCode>>>),
    (mut lay, mut news, mut hand): (ResMut<ToLay>, ResMut<News>, ResMut<ByHand>),
    old: Query<Entity, Or<(With<Find>, With<Vessel>)>>,
    panel: Res<Panel>,
    mut commands: Commands,
    mut ask: MessageWriter<ToGame>,
    mut ui: MessageWriter<ToUi>,
) {
    let mut wish = std::mem::take(&mut *wish);
    if let Some(keys) = keys.filter(|_| matches!(*panel, Panel::Story)) {
        let said = keys_say(&keys);
        wish = Wish { on: wish.on || said.on, one: wish.one.or(said.one) };
    }
    if game.fresh {
        // The first picture behind the title: dusk, and nobody has lit the lamp.
        game.fresh = false;
        hand.set(GREAT, false);
        ask.write(ToGame::Clock { hour: Some(19.2), minutes: Some(0.0), day: Some(0) });
        ask.write(ToGame::Weather { kind: Some(Kind::Clear) });
    }
    if !wish.on && wish.one.is_none() {
        return;
    }
    if game.reading.is_some() {
        if wish.on {
            game.reading = None;
            ui.write(ui_sound(Click::Back));
        }
        return;
    }
    match game.run.phase {
        Phase::Title if wish.on => {
            game.run.begin();
            ask.write(ToGame::ReturnToSpawn);
            news.say("Oil lies all over the island. Bring it to the lighthouse before dusk");
        }
        Phase::Choose => {
            let Some(perk) = wish.one.and_then(|i| game.run.choose(i)) else { return };
            news.say(format!("Kept: {}", perk.words().0.to_lowercase()));
        }
        Phase::Over(_) if wish.on => {
            old.iter().for_each(|e| commands.entity(e).despawn());
            *game = Game::new(seed());
            lay.0.clear();
            news.0.clear();
            ask.write(ToGame::Pace { times: 1.0 });
            ask.write(ToGame::ReturnToSpawn);
            return;
        }
        _ => return,
    }
    ui.write(ui_sound(Click::Choose));
    // A new day.
    old.iter().for_each(|e| commands.entity(e).despawn());
    lay.0 = vec![What::Flask; FLASKS];
    lay.0.push(What::Page);
    hand.set(GREAT, false);
    let night = game.run.night;
    ask.write(ToGame::Pace { times: game.run.pace() });
    ask.write(ToGame::Clock { hour: Some(rules::DAWN), minutes: Some(rules::DAY_MINUTES / game.haste), day: Some(night as i32) });
    ask.write(ToGame::Weather { kind: Some(if night % 2 == 1 { Kind::Clear } else { Kind::Clouds }) });
    game.runs = true;
}

/// Opens the page the game is at, and stops the world's clock while anything is open.
fn turn_pages(mut game: ResMut<Game>, mut panel: ResMut<Panel>, mut ask: MessageWriter<ToGame>) {
    let wants = game.reading.is_some() || matches!(game.run.phase, Phase::Title | Phase::Choose | Phase::Over(_));
    match (&*panel, wants) {
        (Panel::None, true) => *panel = Panel::Story,
        (Panel::Story, false) => *panel = Panel::None,
        _ => {}
    }
    let runs = matches!(*panel, Panel::None) && matches!(game.run.phase, Phase::Day | Phase::Night);
    if game.runs != runs {
        game.runs = runs;
        ask.write(ToGame::Clock { hour: None, minutes: Some(if runs { rules::DAY_MINUTES / game.haste } else { 0.0 }), day: None });
    }
}

fn time_goes_by(time: Res<Time>, mut game: ResMut<Game>, now: Res<Now>, mut happened: MessageWriter<Happened>, mut news: ResMut<News>) {
    let dt = time.delta_secs().min(0.25);
    news.0.retain_mut(|n| {
        n.1 += dt;
        n.1 < 7.0
    });
    game.hurt = (game.hurt - dt * 1.4).max(0.0);
    game.swung -= dt;
    if game.runs {
        let lit = now.lamps[0] > 0.5;
        let dt = dt * game.haste;
        for event in game.run.step(dt, lit) {
            happened.write(Happened(event));
        }
    }
}

fn answer(
    mut happened: MessageReader<Happened>,
    mut game: ResMut<Game>,
    (mut news, mut hand, mut lay): (ResMut<News>, ResMut<ByHand>, ResMut<ToLay>),
    mut ships: Query<&mut Vessel>,
    finds: Query<(Entity, &Find)>,
    assets: Res<AssetServer>,
    eye: Single<&Transform, With<PlayerCamera>>,
    mut commands: Commands,
    (mut ask, mut ui, mut howls): (MessageWriter<ToGame>, MessageWriter<ToUi>, MessageWriter<Howl>),
) {
    let night = game.run.night;
    let top = Vec3::new(17.0, 31.5, 15.9);
    for Happened(event) in happened.read() {
        match *event {
            Event::Dusk => {
                news.say(story::DUSK[night as usize - 1]);
                ask.write(ToGame::Clock { hour: Some(rules::DUSK), minutes: None, day: Some(night as i32) });
                ask.write(ToGame::Weather { kind: Some([Kind::Clear, Kind::Fog, Kind::Wind, Kind::Fog, Kind::Rain][night as usize - 1]) });
                if night > 1 {
                    howls.write(Howl { at: eye.translation + Vec3::new(90.0, 6.0, 70.0) });
                }
            }
            Event::ShipComes(number) => {
                news.say("A ship is coming in. Keep the light burning");
                let model = assets.load(GltfAssetLabel::Scene(0).from_asset("things/fishing-boat.glb"));
                commands.spawn((InArea, Name::new("Vessel"), Vessel { number, sinks: None, at: 0.0 }, WorldAssetRoot(model), Transform::from_xyz(-PASSAGE, 0.0, OFFING).with_scale(Vec3::splat(2.6)), Visibility::Inherited));
            }
            Event::ShipSaved(_) => news.say("The ship is past the rocks"),
            Event::ShipLost(number) => {
                news.say(format!("A ship has struck the rocks. {} of {} the owners will bear", game.run.lost, rules::LOST));
                if let Some(mut ship) = ships.iter_mut().find(|s| s.number == number) {
                    ship.sinks = Some(0.0);
                }
                ui.write(happens(&eye, "timber", eye.translation + Vec3::new(0.0, 0.0, -40.0), 1.0, 40.0));
            }
            Event::Gust | Event::Dry => {
                news.say(if *event == Event::Gust { "A gust has put out the great light" } else { "The tank is dry. The light is out" });
                hand.set(GREAT, false);
                let (gain, way) = heard(&eye, top, 40.0);
                ui.write(ToUi::Sound { what: "hiss", gain: gain.max(0.3), way });
            }
            Event::Held => news.say("A gust, but the storm glass holds"),
            Event::OilLow => news.say("The light burns low. It wants oil"),
            Event::Castaway => {
                news.say("Somebody has washed ashore, and burns a red flare");
                lay.0.push(What::Castaway);
            }
            Event::CastawayLost => {
                news.say("The red flare has gone out");
                lay.0.retain(|w| *w != What::Castaway);
                finds.iter().filter(|f| f.1.what == What::Castaway).for_each(|f| commands.entity(f.0).despawn());
            }
            Event::Dawn => {
                lay.0.clear();
                hand.set(GREAT, false);
                if game.run.phase == Phase::Leaving {
                    news.say("Morning. The relief boat lies at the dock");
                    ask.write(ToGame::Weather { kind: Some(Kind::Clear) });
                    ask.write(ToGame::Clock { hour: Some(7.6), minutes: Some(0.0), day: Some(night as i32 + 1) });
                }
            }
            Event::Over(_) => {}
        }
    }
    if matches!(game.run.phase, Phase::Over(_)) && game.run.score() > game.best {
        game.best = game.run.score();
        if let Some(file) = best_file() {
            _ = crate::ui::desktop::keep::write(&file, &game.best.to_string());
        }
    }
}

/// Finds a place for what is still to be laid out: dry, level enough, not in the wood's thickest nor under a roof.
fn lay(
    mut commands: Commands,
    mut lay: ResMut<ToLay>,
    mut game: ResMut<Game>,
    land: Whereabouts,
    area: Res<CurrentArea>,
    lying: Query<&Find>,
    (mut meshes, mut looks): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    for _ in 0..12 {
        let Some(&what) = lay.0.last() else { return };
        // Oil comes nearer to whoever has had bad luck; somebody on the shore lies low by the water.
        let (from, to) = if what == What::Castaway { (40.0, 110.0) } else { ABOUT };
        let far = from + (to - from) * game.run.luck();
        let at = TOWER + Vec2::from_angle(game.run.luck() * std::f32::consts::TAU) * far;
        let unknown = -1.0e4;
        let high = |p: Vec2| land.standing(Vec3::new(p.x, unknown, p.y)).y - EYE_HEIGHT;
        let foot = high(at);
        let level = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| (high(at + *d * 1.4) - foot).abs() < 0.8);
        let dry = if what == What::Castaway { 0.9..3.2 } else { 1.3..24.0 };
        let place = Vec3::new(at.x, foot, at.y);
        if !dry.contains(&foot) || !level || area.room_at(place + Vec3::Y).is_some() || lying.iter().any(|f| f.foot.distance(place) < 9.0) {
            continue;
        }
        lay.0.pop();
        let mut look = |r: f32, g: f32, b: f32, a: f32| {
            let alpha_mode = if a < 1.0 { AlphaMode::Add } else { AlphaMode::Opaque };
            looks.add(StandardMaterial { base_color: LinearRgba::new(r, g, b, a).into(), unlit: true, fog_enabled: false, alpha_mode, ..default() })
        };
        let thing = commands.spawn((InArea, Name::new(format!("Find_{what:?}")), Find { what, foot: place }, Transform::from_translation(place), Visibility::Inherited)).id();
        let mut part = |mesh: Mesh, look: Handle<StandardMaterial>, at: Vec3| {
            commands.spawn((ChildOf(thing), Mesh3d(meshes.add(mesh)), MeshMaterial3d(look), Transform::from_translation(at), NotShadowCaster));
        };
        match what {
            What::Flask => {
                part(Capsule3d::new(0.10, 0.14).into(), look(1.5, 0.55, 0.08, 1.0), Vec3::Y * 0.55);
                part(Cylinder::new(0.035, 0.12).into(), look(0.25, 0.16, 0.08, 1.0), Vec3::Y * 0.77);
            }
            What::Page => part(Cuboid::new(0.24, 0.02, 0.32).into(), look(0.85, 0.78, 0.60, 1.0), Vec3::Y * 0.7),
            What::Castaway => {
                part(Sphere::new(0.14).into(), look(9.0, 0.7, 0.3, 1.0), Vec3::Y * 0.9);
                part(Cylinder::new(0.22, 70.0).into(), look(0.7, 0.05, 0.02, 0.35), Vec3::Y * 35.0);
            }
        }
    }
}

fn find(
    mut commands: Commands,
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut news: ResMut<News>,
    body: Single<&Motion>,
    eye: Single<&Transform, (With<PlayerCamera>, Without<Find>)>,
    mut finds: Query<(Entity, &Find, &mut Transform)>,
    mut full: Local<f32>,
    mut ui: MessageWriter<ToUi>,
) {
    *full -= time.delta_secs();
    let feet = body.feet();
    for (one, find, mut at) in &mut finds {
        let t = time.elapsed_secs_wrapped();
        if find.what != What::Castaway {
            at.translation.y = find.foot.y + 0.07 * (t * 1.7 + find.foot.x).sin();
            at.rotation = Quat::from_rotation_y(t * 0.8);
        }
        let off = feet - find.foot;
        if off.xz().length() > TAKES || off.y.abs() > 3.0 || !matches!(game.run.phase, Phase::Day | Phase::Night) {
            continue;
        }
        let what = match find.what {
            What::Flask => {
                if !game.run.take_flask() {
                    if *full <= 0.0 {
                        *full = 6.0;
                        news.say("The bag is full. Bring the oil to the lighthouse");
                    }
                    continue;
                }
                "knock_light"
            }
            What::Page => {
                game.reading = Some(game.run.read_page());
                "straw"
            }
            What::Castaway => {
                if !game.run.rescue() {
                    continue;
                }
                news.say("Alive. They will make their own way to the fire");
                "catch"
            }
        };
        let (gain, way) = heard(&eye, find.foot, 6.0);
        ui.write(ToUi::Sound { what, gain: gain.max(0.4), way });
        commands.entity(one).despawn();
    }
}

fn at_places(time: Res<Time>, mut game: ResMut<Game>, mut news: ResMut<News>, body: Single<&Motion>, mut ui: MessageWriter<ToUi>) {
    let feet = body.feet();
    if game.run.flasks > 0 && feet.xz().distance(OIL_ROOM.0) < OIL_ROOM.1 {
        let poured = game.run.pour();
        if poured > 0 {
            news.say(format!("Filled up: {:.0} of {:.0}", game.run.oil, rules::TANK));
            ui.write(ToUi::Sound { what: "drip", gain: 0.8, way: [0.0, -1.0, 0.0] });
        }
    }
    if game.runs && by_the_fire(feet) {
        game.run.rest(time.delta_secs());
    }
    if game.run.phase == Phase::Leaving && feet.distance(DOCK) < 5.0 {
        game.run.leave();
    }
}

fn by_the_fire(feet: Vec3) -> bool {
    feet.distance(FIRE.0) < FIRE.1
}

/// What the wolf may do now, and what comes of it when he does.
fn wolf(
    mut game: ResMut<Game>,
    mut hunt: ResMut<Hunt>,
    (panel, worn, area): (Res<Panel>, Res<Worn>, Res<CurrentArea>),
    he: Whereabouts,
    body: Single<&Motion>,
    eye: Single<&Transform, With<PlayerCamera>>,
    mut bites: MessageReader<Bite>,
    mut news: ResMut<News>,
    mut ask: MessageWriter<ToGame>,
    mut ui: MessageWriter<ToUi>,
) {
    let on = game.run.hunted();
    hunt.on = on;
    hunt.still = !matches!(*panel, Panel::None);
    hunt.safe = by_the_fire(body.feet()) || area.room_at(eye.translation).is_some();
    let to = he.now().map(|at| at + Vec3::Y * 1.1 - eye.translation);
    hunt.dazzled = worn.on && to.is_some_and(|to| to.length() < 22.0 && to.normalize_or(Vec3::Y).dot(*eye.forward()) > 0.9);
    // Faster than a walk and slower than a run: whoever keeps running gets away.
    hunt.pace = 5.6 + 0.35 * game.run.night as f32;
    hunt.respite = game.run.respite();
    if !hunt.near {
        game.blows = 0;
    }
    for _ in bites.read().filter(|_| on) {
        game.hurt = 1.0;
        ui.write(ToUi::Sound { what: "growl", gain: 1.0, way: to.unwrap_or(Vec3::Y).normalize_or(Vec3::Y).to_array() });
        if game.run.bitten() {
            news.say("You wake beside the fire. The bag is gone");
            hunt.driven = true;
            ask.write(ToGame::Stand { x: BESIDE_THE_FIRE.x, z: BESIDE_THE_FIRE.y, look: Some((FIRE.0 - Vec3::new(BESIDE_THE_FIRE.x, FIRE.0.y + 0.8, BESIDE_THE_FIRE.y)).to_array()) });
        }
    }
}

/// The wolf is a skin on bones and no solid body, so a blow at him is counted here.
fn strike(
    intent: Res<PlayerIntent>,
    mut game: ResMut<Game>,
    mut hunt: ResMut<Hunt>,
    mut tools: Query<&mut Carried>,
    he: Whereabouts,
    eye: Single<&Transform, With<PlayerCamera>>,
    mut news: ResMut<News>,
    mut ui: MessageWriter<ToUi>,
) {
    if !game.given && game.run.phase == Phase::Day {
        for mut tool in &mut tools {
            game.given |= tool.give("Sword");
        }
    }
    let Some(at) = he.now().filter(|_| hunt.near && intent.use_hand && game.swung <= 0.0) else { return };
    if !tools.iter().any(|t| t.held().is_some()) {
        return;
    }
    game.swung = 0.55;
    let to = at + Vec3::Y * 1.1 - eye.translation;
    if to.length() > REACHES || to.with_y(0.0).normalize_or(Vec3::Y).dot(eye.forward().with_y(0.0).normalize_or(Vec3::X)) < 0.7 {
        return;
    }
    game.blows += 1;
    hunt.dazed = 0.9;
    ui.write(ToUi::Sound { what: "straw", gain: 0.9, way: to.normalize_or(Vec3::Y).to_array() });
    ui.write(ToUi::Sound { what: "growl", gain: 0.7, way: to.normalize_or(Vec3::Y).to_array() });
    if game.blows >= game.run.blows() {
        hunt.driven = true;
        game.blows = 0;
        game.drove += 1;
        news.say("The wolf has had enough, for now");
    }
}

/// Shapes in a model that are only there to be solid are not to be seen. A ship also carries a light.
fn tidy_model(ready: On<WorldInstanceReady>, ships: Query<(), With<Vessel>>, children: Query<&Children>, names: Query<&Name>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut looks: ResMut<Assets<StandardMaterial>>) {
    if !ships.contains(ready.entity) {
        return;
    }
    for part in children.iter_descendants(ready.entity).filter(|e| names.get(*e).is_ok_and(|n| n.starts_with("Solid_"))) {
        commands.entity(part).insert(Visibility::Hidden);
    }
    let light = looks.add(StandardMaterial { base_color: LinearRgba::rgb(9.0, 5.5, 2.0).into(), unlit: true, fog_enabled: false, ..default() });
    commands.spawn((ChildOf(ready.entity), Mesh3d(meshes.add(Sphere::new(0.30))), MeshMaterial3d(light), Transform::from_xyz(0.0, 5.2, 0.0), NotShadowCaster));
}

fn vessels(mut commands: Commands, time: Res<Time>, game: Res<Game>, mut ships: Query<(Entity, &mut Vessel, &mut Transform)>) {
    if !game.runs {
        return;
    }
    let dt = time.delta_secs() * game.haste;
    for (one, mut ship, mut at) in &mut ships {
        ship.at += if ship.sinks.is_some() { 0.0 } else { dt };
        let way = ship.at / rules::CROSSING;
        let t = time.elapsed_secs_wrapped();
        let roll = 0.05 * (t * 0.9 + ship.number as f32).sin();
        let down = ship.sinks.map_or(0.0, |s| s / 14.0);
        // The bow of the model looks to -z; it goes from south to north.
        at.rotation = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2) * Quat::from_euler(EulerRot::XYZ, 0.5 * down, 0.0, roll + 0.7 * down);
        at.translation = Vec3::new(-PASSAGE + 2.0 * PASSAGE * way, 0.12 * (t * 0.7).sin() - 13.0 * down * down, OFFING);
        if let Some(sinks) = &mut ship.sinks {
            *sinks += dt;
        }
        if way > 1.7 || down > 1.0 {
            commands.entity(one).despawn();
        }
    }
}

/// How many pages there are left, for the line at the top.
fn pages(run: &Run) -> String {
    format!("{}/{PAGES}", run.pages)
}
