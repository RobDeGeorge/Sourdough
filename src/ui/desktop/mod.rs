//! The desktop end: what `web/index.html` is in the browser, inside the game itself.
//!
//! `Panel` says which panel is open; only this file changes it. While one is, the mouse
//! is free and the player stands still. The menu, notes, console and the talk
//! with Claude are still to come: board, #121.

mod hud;
mod keep;
mod look;
mod place;

use bevy::input::ButtonState;
use bevy::input::InputSystems;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowFocused, WindowMode};

use crate::area::{AreaHandles, Lore, LoreEntry};
use crate::messages::{ToGame, ToUi};
use crate::state::PanelOpen;
use hud::Tell;
use keep::Kept;
use look::{Act, GOLD, MUTED, PANEL, PEARL, bold, button, low_row, words};

/// A test walks or a photograph is taken: nobody is there to click, and nothing may lie over the picture.
pub fn unattended() -> bool {
    cfg!(any(test, feature = "autotest")) && (cfg!(test) || ["MINDTIDE_ROUTE", "MINDTIDE_PHOTOS"].iter().any(|v| std::env::var_os(v).is_some()))
}

#[derive(Resource, Default, Debug)]
pub enum Panel {
    /// Not in the world yet.
    #[default]
    Arriving,
    /// Playing.
    None,
    Paused,
    Talking { entry: LoreEntry, line: usize },
    Failed(String),
}

#[derive(Component)]
struct Menu;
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
            .add_plugins((look::LookPlugin, keep::KeepPlugin, hud::HudPlugin, place::PlacePlugin))
            .add_systems(Startup, setup)
            // By itself and first of all, so that no panel can stand in the way of leaving.
            .add_systems(PreUpdate, way_out.after(InputSystems))
            .add_systems(Update, (hear_game, press_keys, show, hold_mouse, window_size).chain());
    }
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

fn window_size(kept: Res<Kept>, window: Option<Single<&mut Window, With<PrimaryWindow>>>, mut now: Local<bool>) {
    let Some(mut window) = window else { return };
    if *now != kept.full_screen {
        *now = kept.full_screen;
        window.mode = if *now { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    }
}

fn setup(mut commands: Commands) {
    let framed = (BackgroundColor(PANEL), BorderColor::from(GOLD));
    commands.spawn((
        Dialogue,
        Visibility::Hidden,
        GlobalZIndex(40),
        low_row(48.0),
        children![(
            framed.clone(),
            Node { width: percent(92), max_width: px(640), padding: UiRect::axes(px(24), px(20)), border: UiRect::all(px(1)), flex_direction: FlexDirection::Column, ..default() },
            children![
                (Speaker, Text::new(""), bold(13.0), TextColor(GOLD), Node { margin: UiRect::bottom(px(8)), ..default() }),
                (Line, words("", 16.0, Color::srgb(0.965, 0.949, 1.0)), Node { margin: UiRect::bottom(px(16)), ..default() }),
                (
                    Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                    children![
                        (Progress, words("", 13.0, MUTED)),
                        (Node { column_gap: px(8), ..default() }, children![button(Act::CloseDialogue, "Close (Esc)", false), button(Act::Next, "Next (E)", true)]),
                    ],
                ),
            ],
        )],
    ));
    commands.spawn((
        Menu,
        Visibility::Hidden,
        GlobalZIndex(42),
        BackgroundColor(Color::srgba(0.024, 0.020, 0.027, 0.55)),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        children![(
            framed,
            Node { width: px(460), padding: UiRect::all(px(20)), border: UiRect::all(px(1)), flex_direction: FlexDirection::Column, row_gap: px(8), ..default() },
            children![
                button(Act::Resume, "Resume (Esc)", true),
                button(Act::BackToStart, "Return to where you arrived", false),
                button(Act::FullScreen, "Full screen, or a window (F11)", false),
                button(Act::Quit, "Leave the game (F10)", false),
                words("W A S D move, Shift run, Space jump, Ctrl crouch\nE talk or use, G pick up, F throw, Tab walk or fly\nP compass, [ ] an hour back or on", 13.0, PEARL),
            ],
        )],
    ));
}

fn hear_game(
    mut events: MessageReader<ToUi>,
    lore: Res<Assets<Lore>>,
    handles: Option<Res<AreaHandles>>,
    mut panel: ResMut<Panel>,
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
            ToUi::Bookmark { pos, target } => {
                info!("bookmark: pos {pos:?} target {target:?}");
                tell.write(Tell("Bookmarks cannot be kept from the desktop yet".into()));
            }
            ToUi::Arriving { .. } => *panel = Panel::Arriving,
            ToUi::Ready { .. } => *panel = Panel::None,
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
    mut heading: Local<Option<(f32, f32)>>,
    time: Res<Time<Real>>,
    mut game: MessageWriter<ToGame>,
    mut exit: MessageWriter<AppExit>,
) {
    let mut asked: Vec<Act> = acts.read().copied().collect();
    let escape = keys.just_pressed(KeyCode::Escape);
    let left = focus.read().filter(|f| !f.focused).count() > 0 && !unattended();
    match &*panel {
        Panel::None => {
            if escape || left {
                *panel = Panel::Paused;
            } else if keys.just_pressed(KeyCode::Backspace) {
                game.write(ToGame::ReturnToSpawn);
            } else if keys.just_pressed(KeyCode::KeyP) {
                kept.compass = !kept.compass;
            } else {
                let step = keys.just_pressed(KeyCode::BracketRight) as i8 - keys.just_pressed(KeyCode::BracketLeft) as i8;
                if step != 0 {
                    // Several taps add up, though the sky is still on its way to the first.
                    let now = time.elapsed_secs();
                    let from = heading.filter(|(_, when)| now - when < 3.0).map_or(kept.hour, |(hour, _)| hour);
                    let hour = (from + step as f32).rem_euclid(24.0);
                    *heading = Some((hour, now));
                    game.write(ToGame::Clock { hour: Some(hour), minutes: None, day: None });
                }
            }
        }
        Panel::Paused if escape => asked.push(Act::Resume),
        Panel::Talking { .. } if escape => asked.push(Act::CloseDialogue),
        // The key press that opened the dialogue must not also advance it.
        Panel::Talking { .. } if *was_talking && keys.any_just_pressed([KeyCode::KeyE, KeyCode::Enter]) => asked.push(Act::Next),
        _ => {}
    }
    for act in asked {
        match (act, &mut *panel) {
            (Act::Resume, Panel::Paused) => *panel = Panel::None,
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
            (Act::FullScreen, _) => kept.full_screen = !kept.full_screen,
            (Act::Quit, _) => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
    }
    *was_talking = matches!(*panel, Panel::Talking { .. });
}

fn show(
    panel: Res<Panel>,
    mut open: ResMut<PanelOpen>,
    mut menu: Single<&mut Visibility, (With<Menu>, Without<Dialogue>)>,
    mut dialogue: Single<&mut Visibility, With<Dialogue>>,
    mut texts: ParamSet<(Single<&mut Text, With<Speaker>>, Single<&mut Text, With<Line>>, Single<&mut Text, With<Progress>>)>,
) {
    let is_open = !matches!(*panel, Panel::None);
    if open.0 != is_open {
        open.0 = is_open;
    }
    let seen = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
    menu.set_if_neq(seen(matches!(*panel, Panel::Paused)));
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
        Panel::Talking { entry: LoreEntry { speaker: "Mara".into(), prompt: String::new(), lines: vec!["so".into(); lines] }, line: 0 }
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
        for panel in [Panel::Arriving, Panel::None, Panel::Paused, talk(1), Panel::Failed("broken".into())] {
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
}
