//! The desktop end: what `web/index.html` is in the browser, inside the game itself.
//!
//! `Panel` says which panel is open; only this file changes it. While one is, the mouse
//! is free and the player stands still. The gallery of renders is only in the browser.

mod build;
mod chart;
mod console;
mod curtain;
mod here;
mod finer;
mod hud;
mod keep;
#[cfg(not(feature = "autotest"))]
mod loud;
mod look;
mod menu;
mod net;
mod notes;
mod pace;
#[cfg(feature = "autotest")]
mod album;
mod figure;
mod folk;
mod kit;
mod maker;
mod person;
mod place;
mod rate;
mod skin;
mod sky;
mod someone;
mod studio;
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
use bevy::window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowFocused, WindowMode};

use crate::area::{AreaHandles, Lore, LoreEntry};
use crate::messages::{ToGame, ToUi};
use crate::player::PlayerCamera;
use crate::state::PanelOpen;
use crate::world::offscreen::Picture;
pub use build::made_folder;
use here::{Seen, look};
use hud::Tell;
use curtain::Drawn;
use keep::{Heading, Kept};
use look::{Act, gold, muted, glass, bold, button, low_row, words};
use menu::{Menu, Page};

/// A test walks, a photograph is taken or speeds are measured: nobody is there to click, the
/// player's settings are left alone and nothing is asked of the server.
pub fn unattended() -> bool {
    let asked = |v: &str| std::env::var_os(v).is_some();
    cfg!(test) || asked("MINDTIDE_SPOTS") || asked("MINDTIDE_SURVEY") || (cfg!(feature = "autotest") && (asked("MINDTIDE_PEOPLE") || asked("MINDTIDE_ROUTE") || asked("MINDTIDE_PHOTOS")))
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
    Talking { entry: LoreEntry, line: usize },
    Failed(String),
}

#[derive(Component)]
struct Dialogue;
#[derive(Component)]
struct Speaker;
#[derive(Component)]
struct Line;
#[derive(Component)]
struct Progress;

pub struct DesktopUiPlugin;

impl Plugin for DesktopUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panel>()
            .init_resource::<Soon>()
            .add_plugins((look::LookPlugin, keep::KeepPlugin, net::NetPlugin, here::HerePlugin, typing::TypingPlugin))
            .add_plugins((finer::FinerPlugin, pace::PacePlugin, hud::HudPlugin, (place::PlacePlugin, rate::RatePlugin, waves::WavesPlugin), studio::StudioPlugin, person::PersonPlugin, chart::ChartPlugin, menu::MenuPlugin, notes::NotesPlugin, terminal::TerminalPlugin, talk::TalkPlugin, version::VersionPlugin, curtain::CurtainPlugin))
            .add_plugins(build::BuildPlugin)
            .add_plugins((figure::FigurePlugin, maker::MakerPlugin, whole::WholePlugin))
            .add_systems(Startup, setup)
            .add_observer(draw_here)
            // By itself and first of all, so that no panel can stand in the way of leaving.
            .add_systems(PreUpdate, (way_out.after(InputSystems), grow))
            .add_systems(Update, (hear_game, press_keys, open_soon, show, hold_mouse, window_size).chain());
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

fn grow(window: Option<Single<&Window, With<PrimaryWindow>>>, panel: Res<Panel>, theme: Res<look::Theme>, picture: Option<Res<Picture>>, images: Res<Assets<Image>>, mut scale: ResMut<UiScale>) {
    let needs = match *panel {
        Panel::Person => Some(person::NEEDS),
        Panel::Paused | Panel::Picture if theme.terminal() => Some(menu::tiles::NEEDS),
        _ => None,
    };
    let to = match &window {
        // These are whole sheets: all of one is to be seen, however small the window.
        Some(window) => needs.map_or_else(|| grown(window.width(), window.height()), |needs| fitting(window.size(), needs)),
        None => match needs {
            Some(needs) => picture.and_then(|p| images.get(&p.0)).map_or(1.0, |p| fitting(p.size_f32(), needs)),
            None => 1.0,
        },
    };
    if scale.0 != to {
        scale.0 = to;
    }
}

fn fitting(room: Vec2, needs: Vec2) -> f32 {
    (room / needs).min_element().clamp(0.2, 4.0)
}

fn setup(mut commands: Commands) {
    let framed = (BackgroundColor(glass()), BorderColor::from(gold()));
    commands.spawn((
        Dialogue,
        Visibility::Hidden,
        GlobalZIndex(40),
        low_row(48.0),
        children![(
            framed,
            Node { width: percent(92), max_width: px(640), padding: UiRect::axes(px(24), px(20)), border: UiRect::all(px(1)), flex_direction: FlexDirection::Column, ..default() },
            children![
                (Speaker, Text::new(""), bold(13.0), TextColor(gold()), Node { margin: UiRect::bottom(px(8)), ..default() }),
                (Line, words("", 16.0, Color::srgb(0.965, 0.949, 1.0)), Node { margin: UiRect::bottom(px(16)), ..default() }),
                (
                    Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                    children![
                        (Progress, words("", 13.0, muted())),
                        (Node { column_gap: px(8), ..default() }, children![button(Act::CloseDialogue, "Close (Esc)", false), button(Act::Next, "Next (E)", true)]),
                    ],
                ),
            ],
        )],
    ));
}

fn hear_game(
    mut events: MessageReader<ToUi>,
    lore: Res<Assets<Lore>>,
    handles: Option<Res<AreaHandles>>,
    mut panel: ResMut<Panel>,
    mut menu: ResMut<Menu>,
    mut tell: MessageWriter<Tell>,
) {
    for event in events.read() {
        match event {
            ToUi::Interact { id } => {
                let entry = handles.as_ref().and_then(|h| lore.get(&h.lore)).and_then(|l| l.interactables.get(id));
                match entry {
                    Some(entry) if entry.lines.is_empty() => {
                        tell.write(Tell("The gallery is only in the browser for now".into()));
                    }
                    Some(entry) => *panel = Panel::Talking { entry: entry.clone(), line: 0 },
                    None => {}
                }
            }
            ToUi::Failed { message } => *panel = Panel::Failed(message.clone()),
            ToUi::Arriving { .. } => *panel = Panel::Arriving,
            // `MINDTIDE_OPEN=menu`: to measure what the menu costs. `graphics`, or any other: that page of it, for a picture.
            ToUi::Ready { .. } if Page::named(&opened().0).is_some() => {
                *panel = Panel::Paused;
                menu.turn_to(Page::named(&opened().0).unwrap_or(Page::Main));
            }
            ToUi::Ready { .. } if unattended() => *panel = Panel::None,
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
    mut was_talking: Local<bool>,
    mut heading: ResMut<Heading>,
    mut menu: ResMut<Menu>,
    mut soon: ResMut<Soon>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    mut game: MessageWriter<ToGame>,
    mut exit: MessageWriter<AppExit>,
) {
    let mut asked: Vec<Act> = acts.read().copied().collect();
    let escape = keys.just_pressed(KeyCode::Escape);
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
            } else if keys.just_pressed(KeyCode::KeyM) {
                game.write(ToGame::Placing);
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
        Panel::Paused if escape => asked.push(Act::Resume),
        Panel::Person if escape => *panel = Panel::None,
        Panel::Picture if escape || mouse.just_pressed(MouseButton::Left) => *panel = Panel::Paused,
        Panel::Talking { .. } if escape => asked.push(Act::CloseDialogue),
        // The key press that opened the dialogue must not also advance it.
        Panel::Talking { .. } if *was_talking && keys.any_just_pressed([KeyCode::KeyE, KeyCode::Enter]) => asked.push(Act::Next),
        _ => {}
    }
    for act in asked {
        match (act, &mut *panel) {
            (Act::Resume, Panel::Paused) => *panel = Panel::None,
            (Act::OpenPerson, Panel::Paused) => *panel = Panel::Person,
            (Act::BackToStart, Panel::Paused) => {
                game.write(ToGame::ReturnToSpawn);
                *panel = Panel::None;
            }
            (Act::CloseDialogue, Panel::Talking { .. }) => *panel = Panel::None,
            (Act::Next, Panel::Talking { entry, line }) => {
                *line += 1;
                if *line >= entry.lines.len() {
                    *panel = Panel::None;
                }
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
    *was_talking = matches!(*panel, Panel::Talking { .. });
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
    mut dialogue: Single<&mut Visibility, With<Dialogue>>,
    mut texts: ParamSet<(Single<&mut Text, With<Speaker>>, Single<&mut Text, With<Line>>, Single<&mut Text, With<Progress>>)>,
) {
    let is_open = !matches!(*panel, Panel::None);
    if open.0 != is_open {
        open.0 = is_open;
    }
    let seen = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
    dialogue.set_if_neq(seen(matches!(*panel, Panel::Talking { .. })));
    if let Panel::Talking { entry, line } = &*panel
        && panel.is_changed()
    {
        texts.p0().set_if_neq(Text(entry.speaker.to_uppercase()));
        texts.p1().set_if_neq(Text(entry.lines.get(*line).cloned().unwrap_or_default()));
        texts.p2().set_if_neq(Text(format!("{} / {}", line + 1, entry.lines.len())));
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

    fn talk(lines: usize) -> Panel {
        Panel::Talking { entry: LoreEntry { speaker: "Mara".into(), lines: vec!["so".into(); lines] }, line: 0 }
    }

    #[test]
    fn letters_grow_only_on_large_screens() {
        let sizes = [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0), (1080.0, 1920.0), (3440.0, 1440.0), (0.0, 0.0)];
        assert_eq!(sizes.map(|(wide, high)| grown(wide, high)), [1.0, 1.0, 16.0 / 12.0, 2.0, 1.0, 16.0 / 12.0, 1.0]);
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
    fn the_e_that_begins_a_talk_does_not_skip_its_first_line() {
        let mut app = game();
        app.insert_resource(talk(2));
        tap(&mut app, KeyCode::KeyE);
        assert!(matches!(app.world().resource(), Panel::Talking { line: 0, .. }));
        tap(&mut app, KeyCode::KeyE);
        assert!(matches!(app.world().resource(), Panel::Talking { line: 1, .. }));
        tap(&mut app, KeyCode::KeyE);
        assert!(matches!(app.world().resource(), Panel::None));
    }

    #[test]
    fn whatever_is_open_f10_leaves_and_f11_changes_the_window() {
        for panel in [Panel::Arriving, Panel::None, Panel::Paused, Panel::Note, Panel::Console, Panel::Claude, Panel::Picture, Panel::Person, talk(1), Panel::Failed("broken".into())] {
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
