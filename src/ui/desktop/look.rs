//! How it all looks: the colours, letters and frames of `web/index.html`.

use bevy::prelude::*;
use bevy::text::{FontSize, FontSource, FontWeight, LineHeight};
use bevy::ui::{CalculatedClip, UiGlobalTransform, UiSystems};
use bevy::window::PrimaryWindow;

pub const GOLD: Color = Color::srgb(1.0, 0.722, 0.361);
pub const PEARL: Color = Color::srgb(0.941, 0.902, 0.839);
pub const MUTED: Color = Color::srgb(0.659, 0.584, 0.478);
pub const PANEL: Color = Color::srgba(0.043, 0.039, 0.047, 0.93);
pub const BORDER: Color = Color::srgba(1.0, 0.722, 0.361, 0.38);

/// The computer's own monospace letters, as on the page, and behind them the few the
/// engine brings along.
fn letters() -> FontSource {
    FontSource::List(vec![
        FontSource::families("'Cascadia Mono', 'JetBrains Mono', Menlo, Consolas, 'DejaVu Sans Mono', 'Liberation Mono', monospace"),
        FontSource::Handle(Handle::default()),
    ])
}

pub fn font(size: f32) -> TextFont {
    TextFont { font: letters(), font_size: FontSize::Px(size), ..default() }
}

pub fn bold(size: f32) -> TextFont {
    TextFont { weight: FontWeight(600), ..font(size) }
}

pub fn words(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), font(size), TextColor(color), LineHeight::RelativeToFont(1.5))
}

/// Letters over the world itself need something dark behind them.
pub fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::new(0.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.85) }
}

/// Across the whole window, its contents in the middle, so far above the bottom.
pub fn low_row(bottom: f32) -> Node {
    Node { position_type: PositionType::Absolute, bottom: px(bottom), width: percent(100), justify_content: JustifyContent::Center, ..default() }
}

/// Text in which `*so*` is gold and bold, as the keys in the hints are.
pub fn write(commands: &mut Commands, into: Entity, text: &str, size: f32) {
    // The text anew too: the engine does not see that the last word has gone.
    commands.entity(into).despawn_children().insert(Text::default());
    for (i, part) in text.split('*').enumerate().filter(|(_, part)| !part.is_empty()) {
        let key = i % 2 == 1;
        let face = if key { bold(size) } else { font(size) };
        commands.spawn((ChildOf(into), TextSpan::new(part), face, TextColor(if key { GOLD } else { PEARL })));
    }
}

/// What a button does. Whoever shows the button also listens for it.
#[derive(Message, Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Resume,
    Next,
    CloseDialogue,
    BackToStart,
    Bookmark,
    OpenNote,
    OpenConsole,
    OpenClaude,
    /// To where a note was left.
    GoTo(u32),
    Settle(u32, bool),
    /// The picture of a note.
    Show(u32),
    /// A section of the board, open or shut.
    Fold(u8),
    Quit,
}

pub fn button(act: Act, text: &str, chief: bool) -> impl Bundle {
    (
        act,
        Node { padding: UiRect::axes(px(14), px(8)), border: UiRect::all(px(1)), justify_content: JustifyContent::Center, ..default() },
        BorderColor::from(if chief { GOLD } else { BORDER }),
        BackgroundColor(PANEL),
        children![(Text::new(text), if chief { bold(14.0) } else { font(14.0) }, TextColor(if chief { GOLD } else { PEARL }))],
    )
}

/// A button that is only words.
#[derive(Component)]
struct Link;

pub fn link(act: Act, text: &str, size: f32) -> impl Bundle {
    (act, Link, Node { padding: UiRect::vertical(px(2)), ..default() }, BackgroundColor(Color::NONE), children![(Text::new(text), font(size), TextColor(GOLD))])
}

/// Pieces of text one after the other, each in its colour, exactly as they are.
pub fn write_plain(commands: &mut Commands, into: Entity, parts: &[(&str, Color)], size: f32) {
    commands.entity(into).despawn_children().insert(Text::default());
    for (text, color) in parts.iter().filter(|(text, _)| !text.trim().is_empty()) {
        commands.spawn((ChildOf(into), TextSpan::new(*text), font(size), TextColor(*color)));
    }
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        // Where things are is known after the last layout, so this looks at the picture on the screen.
        app.add_message::<Act>().add_systems(PostUpdate, press.after(UiSystems::PostLayout));
    }
}

/// The mouse on buttons: lit under it, and pressed.
fn press(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut buttons: Query<(&Act, Has<Link>, &ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&CalculatedClip>, &mut BackgroundColor)>,
    mut acts: MessageWriter<Act>,
) {
    let Some(window) = window else { return };
    let at = window.physical_cursor_position().filter(|_| window.focused);
    for (act, link, node, place, seen, clip, mut ground) in &mut buttons {
        let under = seen.get() && !node.is_empty() && at.is_some_and(|at| node.contains_point(*place, at) && clip.is_none_or(|c| c.contains_point(at)));
        ground.set_if_neq(BackgroundColor(if under { GOLD.with_alpha(0.2) } else if link { Color::NONE } else { PANEL }));
        if under && mouse.just_pressed(MouseButton::Left) {
            acts.write(*act);
        }
    }
}
