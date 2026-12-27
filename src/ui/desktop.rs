//! The desktop end: a prompt, a dialogue box, and a pause screen. Plain on
//! purpose until the art style settles.

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::area::{AreaHandles, Lore, LoreEntry};
use crate::interaction::Nearby;
use crate::messages::{ToGame, ToUi};
use crate::state::PanelOpen;

const PAUSED: &str = "MINDTIDE\n\nClick or Esc to continue\n\n\
    WASD move    Shift run    Space jump\n\
    E interact    Tab walk / fly    C bookmark view\n\
    Backspace return to start    F10 quit";

#[derive(Resource, Default)]
enum Panel {
    #[default]
    None,
    Paused,
    Talking { entry: LoreEntry, line: usize },
    Failed(String),
}

#[derive(Component)]
struct Prompt;

#[derive(Component)]
struct PanelText;

pub struct DesktopUiPlugin;

impl Plugin for DesktopUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panel>()
            .add_systems(Startup, setup)
            .add_systems(Update, (hear_game, press_keys, show).chain());
    }
}

fn setup(mut commands: Commands) {
    let row = |bottom: Val| Node {
        position_type: PositionType::Absolute,
        bottom,
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    };
    commands.spawn((row(px(64)), children![(Prompt, Text::new(""))]));
    commands.spawn((
        row(percent(12)),
        children![(
            PanelText,
            Text::new("Arriving..."),
            TextLayout::justify(Justify::Center),
            Node { max_width: px(760), padding: UiRect::all(px(20)), ..default() },
            BackgroundColor(Color::srgba(0.06, 0.05, 0.10, 0.88)),
        )],
    ));
}

fn hear_game(
    mut events: MessageReader<ToUi>,
    lore: Res<Assets<Lore>>,
    handles: Option<Res<AreaHandles>>,
    mut panel: ResMut<Panel>,
) {
    for event in events.read() {
        match event {
            ToUi::Interact { id } => {
                let entry = handles
                    .as_ref()
                    .and_then(|h| lore.get(&h.lore))
                    .and_then(|l| l.interactables.get(id));
                if let Some(entry) = entry.filter(|e| !e.lines.is_empty()) {
                    *panel = Panel::Talking { entry: entry.clone(), line: 0 };
                }
            }
            ToUi::Failed { message } => *panel = Panel::Failed(message.clone()),
            ToUi::Bookmark { pos, target } => {
                info!("bookmark: pos {pos:?} target {target:?}");
            }
            ToUi::Arriving { .. } => *panel = Panel::None,
            ToUi::Ready { .. } | ToUi::Facing { .. } | ToUi::Hud { .. } | ToUi::Hands { .. } | ToUi::Boat { .. } | ToUi::Ship { .. } | ToUi::Engine { .. } | ToUi::Seat { .. } | ToUi::Door { .. } | ToUi::Body { .. } | ToUi::Sound { .. } | ToUi::Clock { .. } | ToUi::Air { .. } | ToUi::Answer { .. } | ToUi::Things { .. } => {}
        }
    }
}

fn press_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut panel: ResMut<Panel>,
    mut was_talking: Local<bool>,
    mut requests: MessageWriter<ToGame>,
    mut exit: MessageWriter<AppExit>,
) {
    let next = keys.just_pressed(KeyCode::KeyE) || mouse.just_pressed(MouseButton::Left);
    let escape = keys.just_pressed(KeyCode::Escape);
    if keys.just_pressed(KeyCode::F10) {
        exit.write(AppExit::Success);
    }
    match &mut *panel {
        Panel::None => {
            if escape {
                *panel = Panel::Paused;
            } else if keys.just_pressed(KeyCode::Backspace) {
                requests.write(ToGame::ReturnToSpawn);
            }
        }
        Panel::Paused => {
            if escape || mouse.just_pressed(MouseButton::Left) {
                *panel = Panel::None;
            }
        }
        Panel::Talking { entry, line } => {
            if escape {
                *panel = Panel::None;
            // The key press that opened the dialogue must not also advance it.
            } else if next && *was_talking {
                *line += 1;
                if *line >= entry.lines.len() {
                    *panel = Panel::None;
                }
            }
        }
        Panel::Failed(_) => {}
    }
    *was_talking = matches!(*panel, Panel::Talking { .. });
}

fn show(
    state: Res<State<crate::state::AppState>>,
    panel: Res<Panel>,
    nearby: Res<Nearby>,
    lore: Res<Assets<Lore>>,
    handles: Option<Res<AreaHandles>>,
    mut open: ResMut<PanelOpen>,
    mut prompt: Single<&mut Text, (With<Prompt>, Without<PanelText>)>,
    text: Single<(&mut Text, &mut Visibility), With<PanelText>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let playing = *state.get() == crate::state::AppState::Playing;
    let content = match &*panel {
        Panel::None if playing => None,
        Panel::None => Some("Arriving...".to_string()),
        Panel::Paused => Some(PAUSED.to_string()),
        Panel::Failed(message) => Some(format!("{message}\n\nF10 to quit")),
        Panel::Talking { entry, line } => Some(format!(
            "{}\n\n{}\n\n{} / {}    E next    Esc close",
            entry.speaker,
            entry.lines[*line],
            line + 1,
            entry.lines.len()
        )),
    };

    let is_open = content.is_some();
    if open.0 != is_open {
        open.0 = is_open;
    }
    let grab = if is_open { CursorGrabMode::None } else { CursorGrabMode::Locked };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = is_open;
    }

    let (mut text, mut visibility) = text.into_inner();
    visibility.set_if_neq(if is_open { Visibility::Inherited } else { Visibility::Hidden });
    let content = content.unwrap_or_default();
    if text.0 != content {
        text.0 = content;
    }

    let hint = match (&nearby.0, is_open) {
        (Some(thing), false) => {
            let said = handles
                .as_ref()
                .and_then(|h| lore.get(&h.lore))
                .and_then(|l| l.interactables.get(&thing.id))
                .map_or(thing.id.as_str(), |e| e.prompt.as_str());
            format!("[E] {said}")
        }
        _ => String::new(),
    };
    if prompt.0 != hint {
        prompt.0 = hint;
    }
}
