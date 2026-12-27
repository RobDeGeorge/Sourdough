//! The desktop end: a prompt, a dialogue box, and a pause screen. Plain on
//! purpose until the art style settles.

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowMode};

use crate::area::{AreaHandles, Lore, LoreEntry};
use crate::interaction::Nearby;
use crate::messages::{ToGame, ToUi};
use crate::state::PanelOpen;

const PAUSED: &str = "MINDTIDE\n\nClick or Esc to continue\n\n\
    WASD move    Shift run    Space jump\n\
    E interact    G pick up    F throw    Ctrl crouch\n\
    Tab walk / fly    V view from the ship    [ ] the hour\n\
    Backspace return to start\n\n\
    F11 full screen    F10 quit";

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

/// What the keys do just now.
#[derive(Component)]
struct Keys;

/// What the game last said about hands, boat, ship, seat and body.
#[derive(Resource, Default)]
struct Held {
    hands: Option<&'static str>,
    boat: Option<&'static str>,
    ship: Option<&'static str>,
    seat: Option<&'static str>,
    door: Option<&'static str>,
    body: Option<&'static str>,
}

impl Held {
    /// The same words, in the same order of weight, as `showHands` in web/index.html.
    fn hint(&self) -> &'static str {
        if let Some(ship) = self.ship.filter(|s| *s != "beside" || (self.seat.is_none() && self.door.is_none() && self.hands.is_none() && self.boat.is_none())) {
            return match ship {
                "ladder" => "[E] Climb aboard",
                "beside" => "The ladder is on her left side, by the hood",
                "parked" => "[Space] Take off   [E] Climb out   [V] View",
                "hemmed" => "[Space] Take off   No room to climb out here",
                "adrift" => "[W] Taxi   [Space] Take off   Too deep to climb out",
                "flying" => "[W S] Ahead, back   [A D] or mouse Steer   [Space Q] Up, down   [Shift] Faster   [V] View",
                "steep" => "Too steep to land here",
                "edge" => "The wind turns you back: that is as far as the world goes",
                _ => "",
            };
        }
        let state = match (self.hands, self.boat) {
            (Some("carrying"), Some("near")) => Some("loading"),
            (Some("carrying"), _) => Some("carrying"),
            _ => self.seat.or(self.door).or(self.hands).or(self.boat).or(self.body),
        };
        match state.unwrap_or_default() {
            "within_reach" => "[G] Pick up",
            "carrying" => "[F] Throw   [G] Put down",
            "loading" => "[E] Take the oars with it   [F] Throw   [G] Put down",
            "near" => "[E] Take the oars",
            "afloat" => "[W A S D] Row",
            "landing" => "[W A S D] Row   [E] Step out",
            "seat" => "[E] Sit down",
            "seated" => "[E] Get up",
            "shut" => "[E] Open the door",
            "open" => "[E] Shut the door",
            "low" => "[Ctrl] Stand up",
            "swimming" => "[Q] Dive   [Shift] Faster",
            "under" => "[Space] Up   [Q] Down",
            "ledge" => "[Space] Climb out",
            _ => "",
        }
    }
}

pub struct DesktopUiPlugin;

impl Plugin for DesktopUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panel>()
            .add_systems(Startup, setup)
            .init_resource::<Held>()
            .add_systems(Update, (hear_game, press_keys, show, show_keys, window_keys).chain());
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
    commands.spawn((row(px(28)), children![(Keys, Text::new(""), TextFont::from_font_size(15.0), TextColor(Color::srgba(1.0, 0.97, 0.9, 0.85)))]));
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
    mut held: ResMut<Held>,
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
            ToUi::Arriving { .. } => {
                *panel = Panel::None;
                *held = Held::default();
            }
            ToUi::Hands { state } => held.hands = *state,
            ToUi::Boat { state } => held.boat = *state,
            ToUi::Ship { state } => held.ship = *state,
            ToUi::Seat { state } => held.seat = *state,
            ToUi::Door { state } => held.door = *state,
            ToUi::Body { state } => held.body = *state,
            ToUi::Ready { .. } | ToUi::Facing { .. } | ToUi::Hud { .. } | ToUi::Engine { .. } | ToUi::Sound { .. } | ToUi::Clock { .. } | ToUi::Air { .. } | ToUi::Answer { .. } | ToUi::Things { .. } => {}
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

fn show_keys(held: Res<Held>, open: Res<PanelOpen>, mut keys: Single<&mut Text, With<Keys>>) {
    let hint = if open.0 { "" } else { held.hint() };
    if keys.0 != hint {
        keys.0 = hint.into();
    }
}

/// F11; the hour with [ and ]; and a pause when another window is in front.
fn window_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut panel: ResMut<Panel>,
    mut was_in_front: Local<bool>,
    mut hour: Local<f32>,
    mut told: MessageReader<ToUi>,
    mut requests: MessageWriter<ToGame>,
) {
    for event in told.read() {
        if let ToUi::Clock { hour: now, .. } = event {
            *hour = *now;
        }
    }
    if keys.just_pressed(KeyCode::F11) {
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
    let by = keys.just_pressed(KeyCode::BracketRight) as i8 - keys.just_pressed(KeyCode::BracketLeft) as i8;
    if by != 0 && matches!(*panel, Panel::None) {
        *hour = (*hour + by as f32).rem_euclid(24.0);
        requests.write(ToGame::Clock { hour: Some(*hour), minutes: None, day: None });
    }
    if *was_in_front && !window.focused && matches!(*panel, Panel::None) {
        *panel = Panel::Paused;
    }
    *was_in_front = window.focused;
}
