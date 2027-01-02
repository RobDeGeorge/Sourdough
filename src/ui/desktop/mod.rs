//! The desktop end: what `web/index.html` is in the browser, inside the game itself.
//!
//! `Panel` says which panel is open; only this file changes it. While one is, the mouse
//! is free and the player stands still. The gallery of renders is only in the browser.

mod bag;
mod build;
mod chart;
mod cloths;
mod console;
mod dev;
mod faint;
mod curtain;
mod here;
mod finer;
mod hud;
mod keep;
#[cfg(not(feature = "autotest"))]
mod loud;
mod look;
mod menu;
mod moved;
mod movement;
mod ships;
mod net;
pub use net::send_run;
mod notes;
mod pace;
#[cfg(feature = "autotest")]
mod album;
mod figure;
mod flesh;
mod folk;
mod kit;
mod layers;
mod maker;
mod person;
mod place;
mod rate;
mod skin;
mod sky;
mod someone;
mod strands;
mod studio;
mod crew;
mod talk;
mod terminal;
mod typing;
mod version;
mod waves;
mod whole;

use bevy::input::ButtonState;
use bevy::input::InputSystems;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use bevy::ui::UiSystems;
use bevy::window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowFocused, WindowMode};

use crate::messages::{ToGame, ToUi};
use crate::player::PlayerCamera;
use crate::state::{Awake, PanelOpen};
use crate::switches::Switches;
use crate::world::offscreen::Picture;
pub use build::made_folder;
pub use keep::cache_folder;
pub use keep::NextStart;
pub use skin::from_afar;
use here::{Seen, look};
use curtain::Drawn;
use keep::{Heading, Kept};
use hud::Tell;
use look::Act;
use menu::{Menu, Page};

/// A test walks, a photograph is taken or speeds are measured: nobody is there to click, the
/// player's settings are left alone and nothing is asked of the server.
pub fn unattended() -> bool {
    let asked = |v: &str| std::env::var_os(v).is_some();
    cfg!(test) || asked("MINDTIDE_SPOTS") || asked("MINDTIDE_SURVEY") || (cfg!(feature = "autotest") && (asked("MINDTIDE_PEOPLE") || asked("MINDTIDE_ROUTE") || asked("MINDTIDE_PHOTOS")))
}

/// Whether the loader hides the world until all can be drawn. Not where nobody waits before it; `MINDTIDE_LOADER=1` keeps it
/// there too, to see what a player sees when it goes.
pub fn loads() -> bool {
    !unattended() || std::env::var_os("MINDTIDE_LOADER").is_some()
}

/// `MINDTIDE_OPEN=graphics` or `graphics+moonwater`: what a picture is to show open, and in which colours. Only where nobody plays.
pub fn opened() -> (String, Option<String>) {
    let said = if unattended() { std::env::var("MINDTIDE_OPEN").unwrap_or_default() } else { String::new() };
    match said.split_once('+') {
        Some((page, theme)) => (page.into(), Some(theme.into())),
        None => (said, None),
    }
}

#[derive(Resource, Default, Debug)]
pub enum Panel {
    /// Not in the world yet.
    #[default]
    Arriving,
    /// Playing.
    None,
    Paused,
    /// Leaving a note.
    Note,
    Console,
    Claude,
    /// A note's picture, over the menu.
    Picture,
    /// Who one is: `person.rs`.
    Person,
    /// What one carries: `bag.rs`.
    Bag,
    Failed(String),
}

/// What only the open pages need: the menu, the bag, the character page, both terminals. All of it sleeps while one plays.
/// Whoever hears messages or a key of the player's stays out: see `Awake`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct Pages;

/// Anything but playing; or the look or the menu's page has changed, for then the pages are made anew while nobody sees it.
fn a_page(panel: Res<Panel>, theme: Option<Res<look::Theme>>, menu: Option<Res<Menu>>, mut had: Local<Option<(Page, bool, bool)>>, mut awake: Local<Awake>) -> bool {
    let now = menu.map(|menu| (menu.page, menu.person, menu.dev));
    let turned = std::mem::replace(&mut *had, now) != now;
    awake.while_(!matches!(*panel, Panel::None) || turned || theme.is_some_and(|theme| theme.is_changed()))
}

/// The keys of this picture have been heard before, so a page is there in the picture that opens it.
fn pages_sleep(app: &mut App) {
    app.configure_sets(Update, Pages.after(open_soon).run_if(a_page)).configure_sets(PostUpdate, Pages.run_if(a_page));
}

pub struct DesktopUiPlugin;

impl Plugin for DesktopUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panel>()
            .init_resource::<Soon>()
            .add_plugins((look::LookPlugin, keep::KeepPlugin, net::NetPlugin, here::HerePlugin, typing::TypingPlugin))
            .add_plugins((finer::FinerPlugin, pace::PacePlugin, hud::HudPlugin, (place::PlacePlugin, rate::RatePlugin, waves::WavesPlugin), studio::StudioPlugin, person::PersonPlugin, chart::ChartPlugin, menu::MenuPlugin, notes::NotesPlugin, terminal::TerminalPlugin, (talk::TalkPlugin, crew::CrewPlugin), (movement::MovementPagePlugin, ships::ShipsPagePlugin), version::VersionPlugin, curtain::CurtainPlugin))
            .add_plugins((build::BuildPlugin, dev::DevPlugin, bag::BagPlugin, faint::FaintPlugin))
            .add_plugins((figure::FigurePlugin, flesh::FleshPlugin, maker::MakerPlugin, whole::WholePlugin))
            .add_observer(draw_here)
            // By itself and first of all, so that no panel can stand in the way of leaving.
            .init_resource::<look::SheetScale>()
            .add_systems(PreUpdate, (way_out.after(InputSystems), grow))
            .add_systems(PostUpdate, look::size_sheets.after(UiSystems::Prepare).before(UiSystems::Propagate))
            .add_systems(Update, (hear_game, press_keys, open_soon, show, hold_mouse, window_size).chain());
        pages_sleep(app);
        #[cfg(feature = "autotest")]
        app.add_plugins((album::AlbumPlugin, maker::hand::HandPlugin));
        #[cfg(not(feature = "autotest"))]
        app.add_plugins(loud::LoudPlugin);
    }
}

/// The interface is drawn with the world also where there is no window (`offscreen.rs`), so that
/// what is measured there is what is played.
fn draw_here(camera: On<Add<PlayerCamera>>, mut commands: Commands) {
    commands.entity(camera.entity).insert(IsDefaultUiCamera);
}

/// F10 ends the game, F11 goes to full screen and back, whatever is open. It hears the
/// keys themselves: what else is pressed, typed into or stuck is all the same to it.
fn way_out(mut keys: MessageReader<KeyboardInput>, mut kept: ResMut<Kept>, mut exit: MessageWriter<AppExit>) {
    for key in keys.read().filter(|k| k.state == ButtonState::Pressed && !k.repeat) {
        match key.key_code {
            KeyCode::F10 => {
                exit.write(AppExit::Success);
            }
            KeyCode::F11 => kept.full_screen = !kept.full_screen,
            _ => {}
        }
    }
}

/// Not before something was drawn: a window that is made over the whole screen at once stayed
/// black on a screen without a window manager, for as long as it ran.
fn window_size(kept: Res<Kept>, drawn: Res<Drawn>, window: Option<Single<&mut Window, With<PrimaryWindow>>>, mut now: Local<bool>) {
    let Some(mut window) = window.filter(|_| drawn.0) else { return };
    if *now != kept.full_screen {
        *now = kept.full_screen;
        window.mode = if *now { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    }
}

/// Letters grow with the window from 1080 lines upwards, or a large screen that asks for no
/// scaling shows them tiny. Lines are the desktop's own, so where it does scale, nothing is added.
fn grown(wide: f32, high: f32) -> f32 {
    // In small steps: every size has its letters drawn anew, and an edge being dragged has many.
    ((high / 1080.0).min(wide / 1440.0) * 12.0).round().clamp(12.0, 48.0) / 12.0
}

/// Whatever is open: compass, map, card and talk have their size from the window alone.
fn grow(window: Option<Single<&Window, With<PrimaryWindow>>>, picture: Option<Res<Picture>>, images: Res<Assets<Image>>, mut scale: ResMut<UiScale>, mut sheet: ResMut<look::SheetScale>) {
    let (to, room) = match &window {
        Some(window) => (grown(window.width(), window.height()), Some(window.size())),
        None => (1.0, picture.and_then(|p| images.get(&p.0)).map(|p| p.size_f32())),
    };
    if scale.0 != to {
        scale.0 = to;
    }
    // All of a sheet is to be seen, however small the window.
    sheet.set_if_neq(look::SheetScale(room.map_or(1.0, |room| fitting(room, look::SHEET))));
}

fn fitting(room: Vec2, needs: Vec2) -> f32 {
    (room / needs).min_element().clamp(0.2, 4.0)
}

fn hear_game(
    mut events: MessageReader<ToUi>,
    mut panel: ResMut<Panel>,
    mut menu: ResMut<Menu>,
) {
    for event in events.read() {
        match event {
            ToUi::Failed { message } => *panel = Panel::Failed(message.clone()),
            ToUi::Arriving { .. } => *panel = Panel::Arriving,
            // `MINDTIDE_OPEN=menu`: to measure what the menu costs. `graphics`, or any other: that page of it, for a picture; `dev:Movement`: that part of the page.
            ToUi::Ready { .. } if Page::named(&opened().0).is_some() => {
                *panel = Panel::Paused;
                menu.turn_to(Page::named(&opened().0).unwrap_or(Page::Main));
            }
            ToUi::Ready { .. } if !loads() => *panel = Panel::None,
            // The curtain says when: `curtain.rs`.
            ToUi::Ready { .. } => {}
            _ => {}
        }
    }
}

fn press_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut acts: MessageReader<Act>,
    mut focus: MessageReader<WindowFocused>,
    mut panel: ResMut<Panel>,
    mut kept: ResMut<Kept>,
    mut heading: ResMut<Heading>,
    mut menu: ResMut<Menu>,
    mut soon: ResMut<Soon>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    (mut game, switches): (MessageWriter<ToGame>, Option<Res<Switches>>),
    mut exit: MessageWriter<AppExit>,
) {
    let mut asked: Vec<Act> = acts.read().copied().collect();
    let escape = keys.just_pressed(KeyCode::Escape);
    let f1 = keys.just_pressed(KeyCode::F1) && menu.dev;
    // Not with Alt: that is somebody on the way to another window.
    let bag = keys.just_pressed(KeyCode::KeyI) || keys.just_pressed(KeyCode::Tab) && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let left = focus.read().filter(|f| !f.focused).count() > 0 && !unattended();
    // A slow picture can bring the Esc that shuts a panel and the next key together: that key
    // counts as pressed after it.
    let shut = escape && matches!(*panel, Panel::Note | Panel::Console | Panel::Claude);
    if shut {
        *panel = Panel::None;
    }
    match &*panel {
        Panel::None => {
            if (escape && !shut) || left {
                *panel = Panel::Paused;
            } else if keys.just_pressed(KeyCode::Backspace) {
                game.write(ToGame::ReturnToSpawn);
            } else if keys.just_pressed(KeyCode::KeyN) {
                asked.push(Act::OpenNote);
            } else if keys.just_pressed(KeyCode::KeyT) {
                asked.push(Act::OpenConsole);
            } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
                asked.push(Act::OpenClaude);
            } else if keys.just_pressed(KeyCode::KeyB) {
                menu.turn_to(Page::Board);
                *panel = Panel::Paused;
            } else if f1 {
                menu.turn_to(Page::Dev);
                *panel = Panel::Paused;
            } else if bag {
                asked.push(Act::OpenBag);
            } else if keys.just_pressed(KeyCode::KeyM) {
                game.write(ToGame::Placing);
            } else if keys.just_pressed(KeyCode::KeyJ) {
                game.write(ToGame::Sound(crate::messages::SoundView::Turn));
            } else if keys.just_pressed(KeyCode::KeyP) {
                kept.compass = !kept.compass;
            } else if keys.just_pressed(KeyCode::KeyH) {
                kept.chart = !kept.chart;
            } else {
                let step = keys.just_pressed(KeyCode::BracketRight) as i8 - keys.just_pressed(KeyCode::BracketLeft) as i8;
                if step != 0 {
                    let now = time.elapsed_secs();
                    let from = heading.or(kept.hour, now);
                    game.write(heading.go_to(from + step as f32, now));
                }
            }
        }
        Panel::Paused if escape || f1 && menu.page == Page::Dev => asked.push(Act::Resume),
        Panel::Paused if f1 => menu.turn_to(Page::Dev),
        Panel::Person if escape => *panel = Panel::None,
        Panel::Bag if escape || bag => *panel = Panel::None,
        Panel::Picture if escape || mouse.just_pressed(MouseButton::Left) => *panel = Panel::Paused,
        _ => {}
    }
    for act in asked {
        match (act, &mut *panel) {
            (Act::Resume, Panel::Paused) => *panel = Panel::None,
            (Act::OpenPerson, Panel::Paused | Panel::Bag) => *panel = Panel::Person,
            (Act::OpenBag, Panel::None) if switches.as_ref().is_none_or(|switches| switches.on("bag")) => *panel = Panel::Bag,
            (Act::BackToStart, Panel::Paused) => {
                game.write(ToGame::ReturnToSpawn);
                *panel = Panel::None;
            }
            (Act::Bookmark, Panel::Paused) => {
                game.write(ToGame::Bookmark);
                *panel = Panel::None;
            }
            (Act::OpenNote | Act::OpenConsole | Act::OpenClaude, Panel::None | Panel::Paused | Panel::Console) => soon.0 = Some(act),
            (Act::Quit, _) => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
    }
}

/// Asked for, and opened a moment later: what one sees is photographed first, for whoever reads
/// the words, and nothing should lie over it.
#[derive(Resource, Default)]
struct Soon(Option<Act>);

fn open_soon(mut commands: Commands, mut soon: ResMut<Soon>, mut panel: ResMut<Panel>, mut seen: ResMut<Seen>, time: Res<Time<Real>>, mut taken: Local<bool>) {
    let Some(act) = soon.0 else { return };
    if !*taken && !matches!(*panel, Panel::None) {
        // Over the menu or the other terminal: those go first.
        *panel = Panel::None;
        return;
    }
    if !*taken {
        *taken = true;
        look(&mut commands, &mut seen, time.elapsed_secs());
        return;
    }
    (*taken, soon.0) = (false, None);
    *panel = match act {
        Act::OpenNote => Panel::Note,
        Act::OpenConsole => Panel::Console,
        _ => Panel::Claude,
    };
}

fn show(
    panel: Res<Panel>,
    mut open: ResMut<PanelOpen>,
) {
    let is_open = !matches!(*panel, Panel::None);
    if open.0 != is_open {
        open.0 = is_open;
    }
}

/// Held while you play, let go for a panel, or when another window is in front.
fn hold_mouse(open: Res<PanelOpen>, window: Option<Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>>) {
    let Some(window) = window else { return };
    let (window, mut cursor) = window.into_inner();
    let hold = !open.0 && window.focused;
    let grab = if hold { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !hold;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> App {
        let mut app = App::new();
        app.add_message::<Act>()
            .add_message::<WindowFocused>()
            .add_message::<ToGame>()
            .add_message::<AppExit>()
            .add_message::<KeyboardInput>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time<Real>>()
            .insert_resource(Kept::default())
            .init_resource::<Heading>()
            .init_resource::<Menu>()
            .init_resource::<Soon>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(Panel::None)
            .add_systems(Update, (way_out, press_keys).chain());
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }

    #[test]
    fn letters_grow_only_on_large_screens() {
        let sizes = [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0), (1080.0, 1920.0), (3440.0, 1440.0), (0.0, 0.0)];
        assert_eq!(sizes.map(|(wide, high)| grown(wide, high)), [1.0, 1.0, 16.0 / 12.0, 2.0, 1.0, 16.0 / 12.0, 1.0]);
    }

    /// The owner's note 191: the compass grew when the bag opened. Map and notes hang on the window by their roots as these do.
    #[test]
    fn what_belongs_to_playing_keeps_its_size_and_place_whatever_opens() {
        use bevy::ui::{ComputedNode, UiGlobalTransform};
        #[derive(Component)]
        struct Page;

        for (wide, high) in [(1280, 689), (1920, 1080), (2560, 1440), (1713, 901)] {
            for dots in [1.0, 1.25] {
                let mut app = look::laid_out((wide, high), dots, Panel::None);
                app.world_mut().run_system_cached(hud::setup).unwrap();
                app.world_mut().run_system_cached(rate::setup).unwrap();
                app.world_mut().run_system_cached(|commands: Commands| place::setup(commands, true)).unwrap();
                let playing: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<ComputedNode>>().iter(app.world()).collect();
                assert!(playing.len() > 20);
                let whole = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
                let page = app.world_mut().spawn((Page, look::Sheet { always: true }, whole)).id();
                app.world_mut().run_system_cached_with(|page: In<Entity>, mut commands: Commands| _ = look::frame(&mut commands, *page), page).unwrap();
                (0..3).for_each(|_| app.update());
                let places = |app: &App| -> Vec<(Vec2, Vec2)> {
                    playing.iter().map(|e| (app.world().get::<ComputedNode>(*e).unwrap().size, app.world().get::<UiGlobalTransform>(*e).unwrap().translation)).collect()
                };
                let before = places(&app);
                assert!(before.iter().filter(|(size, _)| size.min_element() > 0.0).count() > 10);
                for panel in [Panel::Bag, Panel::Person, Panel::Paused, Panel::Picture, Panel::Console, Panel::None] {
                    app.insert_resource(panel);
                    (0..3).for_each(|_| app.update());
                    let worst = places(&app).iter().zip(&before).map(|(a, b)| (a.0 - b.0).abs().max((a.1 - b.1).abs()).max_element()).fold(0.0, f32::max);
                    assert!(worst < 0.01, "{wide}x{high} at {dots}, {:?}: {worst} dots off", app.world().resource::<Panel>());
                    // And the page is as large as the window lets it be.
                    let frame = app.world_mut().query_filtered::<&ComputedNode, With<look::Frame>>().single(app.world()).unwrap().size;
                    let fits = Vec2::new(wide as f32, high as f32) / look::SHEET;
                    assert!((frame - look::FRAME * fits.min_element()).abs().max_element() < 1.5, "{wide}x{high} at {dots}: {frame}");
                }
            }
        }
    }

    /// Shut, they sleep; in the picture that opens one they are awake, and after it closes until they have cleared away.
    #[test]
    fn pages_sleep_and_wake_in_the_same_picture() {
        #[derive(Resource, Default)]
        struct Ran(u32, u32);
        let mut app = game();
        pages_sleep(&mut app);
        app.init_resource::<Ran>()
            .init_resource::<Seen>()
            .init_resource::<look::Theme>()
            .add_systems(Update, open_soon.after(press_keys))
            .add_systems(Update, (|mut ran: ResMut<Ran>| ran.0 += 1).in_set(Pages))
            .add_systems(PostUpdate, (|mut ran: ResMut<Ran>| ran.1 += 1).in_set(Pages));
        let ran = |app: &mut App, key: Option<KeyCode>| {
            *app.world_mut().resource_mut::<Ran>() = Ran::default();
            match key {
                Some(key) => tap(app, key),
                None => app.update(),
            }
            let ran = app.world().resource::<Ran>();
            (ran.0, ran.1)
        };
        for _ in 0..6 {
            ran(&mut app, None);
        }
        assert_eq!(ran(&mut app, None), (0, 0));
        for opens in [KeyCode::Escape, KeyCode::Tab] {
            assert_eq!(ran(&mut app, Some(opens)), (1, 1), "it opens in this picture");
            for _ in 0..6 {
                assert_eq!(ran(&mut app, None), (1, 1));
            }
            assert_eq!(ran(&mut app, Some(KeyCode::Escape)), (1, 1), "it closes in this one");
            assert_eq!(ran(&mut app, None), (1, 1));
            for _ in 0..4 {
                ran(&mut app, None);
            }
            assert_eq!(ran(&mut app, None), (0, 0));
        }
        *app.world_mut().resource_mut::<look::Theme>() = look::Theme::default();
        assert_eq!(ran(&mut app, None), (1, 1), "another look dresses the pages while nobody sees them");
    }

    #[test]
    fn esc_opens_the_menu_and_closes_it() {
        let mut app = game();
        tap(&mut app, KeyCode::Escape);
        assert!(matches!(app.world().resource(), Panel::Paused));
        tap(&mut app, KeyCode::Escape);
        assert!(matches!(app.world().resource(), Panel::None));
    }

    #[test]
    fn tab_and_i_open_the_bag_and_close_it_as_esc_does() {
        for (opens, shuts) in [(KeyCode::Tab, KeyCode::Tab), (KeyCode::KeyI, KeyCode::KeyI), (KeyCode::Tab, KeyCode::Escape)] {
            let mut app = game();
            tap(&mut app, opens);
            assert!(matches!(app.world().resource(), Panel::Bag));
            tap(&mut app, shuts);
            assert!(matches!(app.world().resource(), Panel::None));
        }
        let mut app = game();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::AltLeft);
        tap(&mut app, KeyCode::Tab);
        assert!(matches!(app.world().resource(), Panel::None), "Alt+Tab goes to another window");
        let mut app = game();
        app.insert_resource(Panel::Note);
        tap(&mut app, KeyCode::KeyI);
        assert!(matches!(app.world().resource(), Panel::Note), "an i in a note is a letter");
    }

    #[test]
    fn a_key_in_the_same_picture_as_esc_is_not_lost() {
        let mut app = game();
        app.insert_resource(Panel::Console);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyN);
        tap(&mut app, KeyCode::Escape);
        assert!(matches!(app.world().resource(), Panel::None));
        assert!(matches!(app.world().resource::<Soon>().0, Some(Act::OpenNote)));
        // Esc alone shuts the panel, and does not open the menu as well.
        let mut app = game();
        app.insert_resource(Panel::Note);
        tap(&mut app, KeyCode::Escape);
        assert!(matches!(app.world().resource(), Panel::None));
    }

    #[test]
    fn j_turns_the_sight_by_ear_and_does_nothing_while_one_types() {
        let turns = |app: &mut App| app.world_mut().resource_mut::<Messages<ToGame>>().drain().filter(|m| matches!(m, ToGame::Sound(crate::messages::SoundView::Turn))).count();
        let mut app = game();
        for _ in 0..2 {
            tap(&mut app, KeyCode::KeyJ);
            assert_eq!(turns(&mut app), 1);
        }
        for panel in [Panel::Arriving, Panel::Paused, Panel::Note, Panel::Console, Panel::Claude, Panel::Picture, Panel::Person, Panel::Bag] {
            app.insert_resource(panel);
            tap(&mut app, KeyCode::KeyJ);
            assert_eq!(turns(&mut app), 0, "{:?}", app.world().resource::<Panel>());
        }
    }

    #[test]
    fn whatever_is_open_f10_leaves_and_f11_changes_the_window() {
        for panel in [Panel::Arriving, Panel::None, Panel::Paused, Panel::Note, Panel::Console, Panel::Claude, Panel::Picture, Panel::Person, Panel::Bag, Panel::Failed("broken".into())] {
            let mut app = game();
            app.insert_resource(panel);
            for key_code in [KeyCode::F11, KeyCode::F10] {
                app.world_mut().write_message(KeyboardInput {
                    key_code,
                    logical_key: bevy::input::keyboard::Key::F10,
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                });
            }
            app.update();
            assert!(app.world().resource::<Kept>().full_screen);
            assert!(app.should_exit().is_some(), "{:?}", app.world().resource::<Panel>());
        }
    }

    #[test]
    fn hours_add_up_while_the_sky_is_still_turning() {
        let mut app = game();
        tap(&mut app, KeyCode::BracketRight);
        tap(&mut app, KeyCode::BracketRight);
        let hours: Vec<f32> = app
            .world_mut()
            .resource_mut::<Messages<ToGame>>()
            .drain()
            .filter_map(|m| match m {
                ToGame::Clock { hour, .. } => hour,
                _ => None,
            })
            .collect();
        assert_eq!(hours, [20.0, 21.0]);
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(grow).initialize(&mut world);
        _ = IntoSystem::into_system(press_keys).initialize(&mut world);
        _ = IntoSystem::into_system(show).initialize(&mut world);
    }
}
