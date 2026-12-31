//! A line to type in. The engine draws the letters and the cursor; which key does what is said here,
//! for Enter, Tab and the arrows mean something else in a console than in a letter.

use bevy::input::ButtonState;
use bevy::input::InputSystems;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, LineHeight, TextCursorStyle, TextEdit};

use super::look::{gold, pearl, font};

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
        TextColor(pearl()),
        LineHeight::RelativeToFont(1.5),
        TextCursorStyle { color: gold(), selection_color: gold().with_alpha(0.3), ..default() },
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

/// Caps Lock flies in this game, so letters go by Shift alone: whoever flew an odd number of times would write in capitals.
fn by_shift(text: &str, shift: bool) -> String {
    let one = |c: char| {
        let other: Vec<char> = if shift { c.to_uppercase().collect() } else { c.to_lowercase().collect() };
        // What has no single other letter, such as ß, stays.
        if let [other] = other[..] { other } else { c }
    };
    text.chars().map(one).collect()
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
        _ => text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control)).map(|t| TextEdit::Insert(by_shift(t, shift).into())),
    }
}

const HELD: [Key; 3] = [Key::Control, Key::Alt, Key::Shift];

/// The keys pressed, each with what was held down at that moment. At the end of the picture is
/// too late to ask: Shift and Enter may both be up again by then.
fn with_held<'a>(keys: impl Iterator<Item = &'a KeyboardInput>, down: &mut [bool; 3]) -> Vec<(&'a KeyboardInput, [bool; 3])> {
    let mut pressed = vec![];
    for key in keys {
        let press = key.state == ButtonState::Pressed;
        match HELD.iter().position(|h| *h == key.logical_key) {
            Some(which) => down[which] = press,
            None if press => pressed.push((key, *down)),
            None => {}
        }
    }
    pressed
}

fn type_in(
    mut keys: MessageReader<KeyboardInput>,
    held: Res<ButtonInput<Key>>,
    focus: Res<InputFocus>,
    mut lines: Query<(&Line, &mut EditableText)>,
    mut typed: MessageWriter<Typed>,
    mut down: Local<[bool; 3]>,
) {
    // Read them in any case: what is typed while no line has the keys is not for the next one.
    let keys = with_held(keys.read(), &mut down);
    *down = HELD.map(|key| held.pressed(key));
    let Some((line, mut text)) = focus.get().and_then(|at| lines.get_mut(at).ok()) else {
        return;
    };
    for (key, [ctrl, alt, shift]) in keys {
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
    fn capitals_come_from_shift_and_not_from_caps_lock() {
        let typed = |text: &str, shift| edit(&Key::Character(text.into()), Some(text), false, false, false, shift);
        let is = |text: &str| Some(TextEdit::Insert(text.into()));
        // With the lamp on the keyboard says N for n, and n for Shift and n.
        assert_eq!((typed("N", false), typed("n", true)), (is("n"), is("N")));
        assert_eq!((typed("n", false), typed("N", true)), (is("n"), is("N")));
        assert_eq!((typed("Ä", false), typed("ß", true), typed("!", true), typed("1", false)), (is("ä"), is("ß"), is("!"), is("1")));
    }

    #[test]
    fn a_quick_shift_and_enter_in_one_picture() {
        let key = |logical_key: Key, state| KeyboardInput { key_code: KeyCode::Enter, logical_key, state, text: None, repeat: false, window: Entity::PLACEHOLDER };
        let (on, off) = (ButtonState::Pressed, ButtonState::Released);
        let keys = [key(Key::Shift, on), key(Key::Enter, on), key(Key::Enter, off), key(Key::Shift, off), key(Key::Enter, on)];
        let mut down = [false; 3];
        let held: Vec<bool> = with_held(keys.iter(), &mut down).iter().map(|(_, held)| held[2]).collect();
        assert_eq!((held, down), (vec![true, false], [false; 3]));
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
