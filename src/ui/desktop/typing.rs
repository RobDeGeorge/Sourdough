//! A line to type in. The engine draws the letters and the cursor; which key does what is said here,
//! for Enter, Tab and the arrows mean something else in a console than in a letter.

use bevy::input::ButtonState;
use bevy::input::InputSystems;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, LineHeight, TextCursorStyle, TextEdit};

use super::look::{GOLD, PEARL, font};

/// Where one types. `many`: several lines, and the arrows walk about in them.
#[derive(Component)]
pub struct Line {
    pub many: bool,
}

/// A key that was not a letter, in the line that has the keys.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub enum Typed {
    Enter,
    Tab { back: bool },
    Older,
    Newer,
    PageUp,
    PageDown,
    /// The words changed.
    Words,
}

pub fn line(many: bool, size: f32) -> impl Bundle {
    (
        Line { many },
        EditableText { allow_newlines: many, visible_lines: Some(if many { 4.0 } else { 1.0 }), max_characters: Some(2000), ..default() },
        font(size),
        TextColor(PEARL),
        LineHeight::RelativeToFont(1.5),
        TextCursorStyle { color: GOLD, selection_color: GOLD.with_alpha(0.3), ..default() },
        Node { flex_grow: 1.0, min_width: px(0), ..default() },
    )
}

pub fn take_keys(focus: &mut InputFocus, line: Entity) {
    focus.set(line, FocusCause::Navigated);
}

pub fn set_words(line: &mut EditableText, words: &str) {
    line.clear();
    line.queue_edit(TextEdit::Insert(words.into()));
}

pub struct TypingPlugin;

impl Plugin for TypingPlugin {
    fn build(&self, app: &mut App) {
        // Before any key opens a panel, so that the key that opens it is not typed into it.
        app.add_message::<Typed>().add_systems(PreUpdate, type_in.after(InputSystems));
    }
}

/// What a key does to the words, or `None` if it is not for them.
fn edit(key: &Key, text: Option<&str>, many: bool, ctrl: bool, alt: bool, shift: bool) -> Option<TextEdit> {
    if ctrl && !alt {
        return match key {
            Key::Character(c) => match c.to_lowercase().as_str() {
                "a" => Some(TextEdit::SelectAll),
                "c" => Some(TextEdit::Copy),
                "x" => Some(TextEdit::Cut),
                "v" => Some(TextEdit::Paste),
                _ => None,
            },
            Key::Backspace => Some(TextEdit::BackspaceWord),
            Key::Delete => Some(TextEdit::DeleteWord),
            Key::ArrowLeft => Some(TextEdit::WordLeft(shift)),
            Key::ArrowRight => Some(TextEdit::WordRight(shift)),
            _ => None,
        };
    }
    match key {
        Key::Enter if many && shift => Some(TextEdit::Insert("\n".into())),
        Key::Enter | Key::Tab | Key::Escape => None,
        Key::Backspace => Some(TextEdit::Backspace),
        Key::Delete => Some(TextEdit::Delete),
        Key::ArrowLeft => Some(TextEdit::Left(shift)),
        Key::ArrowRight => Some(TextEdit::Right(shift)),
        Key::ArrowUp if many => Some(TextEdit::Up(shift)),
        Key::ArrowDown if many => Some(TextEdit::Down(shift)),
        Key::Home => Some(TextEdit::LineStart(shift)),
        Key::End => Some(TextEdit::LineEnd(shift)),
        _ => text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control)).map(|t| TextEdit::Insert(t.into())),
    }
}

fn type_in(
    mut keys: MessageReader<KeyboardInput>,
    held: Res<ButtonInput<Key>>,
    focus: Res<InputFocus>,
    mut lines: Query<(&Line, &mut EditableText)>,
    mut typed: MessageWriter<Typed>,
) {
    // Read them in any case: what is typed while no line has the keys is not for the next one.
    let keys = keys.read().filter(|k| k.state == ButtonState::Pressed);
    let Some((line, mut text)) = focus.get().and_then(|at| lines.get_mut(at).ok()) else {
        keys.for_each(drop);
        return;
    };
    let (ctrl, alt, shift) = (held.pressed(Key::Control), held.pressed(Key::Alt), held.pressed(Key::Shift));
    for key in keys {
        if let Some(edit) = edit(&key.logical_key, key.text.as_deref(), line.many, ctrl, alt, shift) {
            text.queue_edit(edit);
            typed.write(Typed::Words);
            continue;
        }
        let what = match key.logical_key {
            Key::Enter if !key.repeat => Typed::Enter,
            Key::Tab => Typed::Tab { back: shift },
            Key::ArrowUp => Typed::Older,
            Key::ArrowDown => Typed::Newer,
            Key::PageUp => Typed::PageUp,
            Key::PageDown => Typed::PageDown,
            _ => continue,
        };
        typed.write(what);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_typed_and_commands_are_not() {
        let plain = |key: &Key, text| edit(key, text, false, false, false, false);
        assert_eq!(plain(&Key::Character("n".into()), Some("n")), Some(TextEdit::Insert("n".into())));
        assert_eq!(plain(&Key::Space, Some(" ")), Some(TextEdit::Insert(" ".into())));
        assert_eq!(plain(&Key::F10, None), None);
        assert_eq!(plain(&Key::Escape, Some("\u{1b}")), None);
        assert_eq!(plain(&Key::Enter, Some("\r")), None);
        assert_eq!(edit(&Key::Character("v".into()), Some("\u{16}"), false, true, false, false), Some(TextEdit::Paste));
        assert_eq!(edit(&Key::Character("w".into()), Some("\u{17}"), false, true, false, false), None);
        // AltGr comes as both on some keyboards, and types @ and the like.
        assert_eq!(edit(&Key::Character("@".into()), Some("@"), false, true, true, false), Some(TextEdit::Insert("@".into())));
    }

    #[test]
    fn a_letter_has_lines_and_a_command_does_not() {
        assert_eq!(edit(&Key::Enter, Some("\r"), true, false, false, true), Some(TextEdit::Insert("\n".into())));
        assert_eq!(edit(&Key::Enter, Some("\r"), true, false, false, false), None);
        assert_eq!(edit(&Key::Enter, Some("\r"), false, false, false, true), None);
        assert_eq!(edit(&Key::ArrowUp, None, false, false, false, false), None);
        assert_eq!(edit(&Key::ArrowUp, None, true, false, false, false), Some(TextEdit::Up(false)));
    }
}
