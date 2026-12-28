//! How it all looks: the colours, letters and frames of `web/index.html`.

use bevy::prelude::*;
use bevy::text::{FontCx, FontSize, FontSource, FontWeight, GenericFontFamily, LineHeight};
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
    let names = FAMILIES.map(|name| format!("'{name}'")).join(", ");
    FontSource::List(vec![FontSource::families(format!("{names}, monospace")), FontSource::Handle(Handle::default())])
}

const FAMILIES: [&str; 6] = ["Cascadia Mono", "JetBrains Mono", "Menlo", "Consolas", "DejaVu Sans Mono", "Liberation Mono"];

/// The computer's letters, held for as long as the game runs.
#[derive(Resource)]
struct Held(#[allow(dead_code)] Vec<Box<dyn std::any::Any + Send + Sync>>);

/// The engine drops a font of the computer's when no text has changed for two pictures, and reads
/// it again for the next. Each time it counts as a new font and gets new sheets of letters, a
/// megabyte apiece here and on the card, and the old ones stay: half a gigabyte a minute of
/// walking, with the numbers under the compass. As long as somebody holds the font, it stays the same.
fn hold(fonts: &mut FontCx) -> Held {
    let fonts = &mut fonts.context;
    fonts.source_cache.make_shared();
    let mut families: Vec<_> = FAMILIES.iter().filter_map(|name| fonts.collection.family_id(name)).collect();
    families.extend(fonts.collection.generic_families(GenericFontFamily::Monospace.into()));
    let mut held = Held(vec![]);
    for family in families {
        let Some(family) = fonts.collection.family(family) else { continue };
        for font in family.fonts() {
            if let Some(data) = font.load(Some(&mut fonts.source_cache)) {
                held.0.push(Box::new(data));
            }
        }
    }
    held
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
    /// The character page.
    OpenPerson,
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
        app.add_systems(PreStartup, |mut commands: Commands, mut fonts: ResMut<FontCx>| commands.insert_resource(hold(&mut fonts)));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The number the engine knows a font of this computer by, once nobody has asked for it a while.
    fn after_a_pause(fonts: &mut FontCx) -> Option<u64> {
        let fonts = &mut fonts.context;
        (0..5).for_each(|_| fonts.source_cache.prune(2, false));
        let family = FAMILIES.iter().find_map(|name| fonts.collection.family_by_name(name))?;
        Some(family.default_font()?.load(Some(&mut fonts.source_cache))?.id())
    }

    /// On 27 December every pause in the numbers under the compass cost a megabyte for good.
    #[test]
    fn a_font_stays_the_same_font() {
        let mut fonts = FontCx::default();
        let Some(first) = after_a_pause(&mut fonts) else {
            eprintln!("none of our fonts is on this computer: nothing tested");
            return;
        };
        assert_ne!(after_a_pause(&mut fonts), Some(first), "the engine keeps it by itself now: `hold` can go");
        let _held = hold(&mut fonts);
        let first = after_a_pause(&mut fonts);
        assert!((0..3).all(|_| after_a_pause(&mut fonts) == first));
    }
}
