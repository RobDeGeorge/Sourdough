//! How it all looks: colours, letters, frames. Every colour is in one of the three tables below, and what is on
//! the screen is painted over when another is chosen, so nothing has to be made anew for it.
//! Switch `terminal_look`: windows with their title in the line, as on a terminal, instead of the old frames.

use bevy::prelude::*;
use bevy::text::{TextCursorStyle, FontCx, FontSize, FontSource, FontWeight, GenericFontFamily, LineHeight};
use bevy::ui::{CalculatedClip, UiGlobalTransform, UiSystems};
use bevy::window::PrimaryWindow;
use std::sync::atomic::{AtomicU8, Ordering};

use super::keep::Kept;
use crate::switches::Switches;


/// Which table is worn. The old look counts as one of them.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Worn,
    Lantern,
    Moonwater,
}

/// Those one can choose between, by the name in the settings.
pub const THEMES: [(Theme, &str); 2] = [(Theme::Lantern, "Lantern"), (Theme::Moonwater, "Moonwater")];

impl Theme {
    pub fn terminal(self) -> bool {
        self != Self::Worn
    }

    pub fn named(name: &str) -> Self {
        THEMES.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map_or(Self::Lantern, |t| t.0)
    }

    fn table(self) -> &'static Table {
        &TABLES[self as usize]
    }
}

/// The name of the theme after this one, or before it.
pub fn next_theme(name: &str, on: bool) -> &'static str {
    let at = THEMES.iter().position(|t| t.0 == Theme::named(name)).unwrap_or(0);
    THEMES[(at + if on { 1 } else { THEMES.len() - 1 }) % THEMES.len()].1
}

struct Table {
    /// What counts just now: the chosen line, the lit frame, a heading.
    gold: Color,
    pearl: Color,
    muted: Color,
    glass: Color,
    rim: Color,
    /// Letters on gold.
    ink: Color,
    good: Color,
    bad: Color,
    cool: Color,
    warm: Color,
}

impl Table {
    fn all(&self) -> [Color; 10] {
        [self.gold, self.pearl, self.muted, self.glass, self.rim, self.ink, self.good, self.bad, self.cool, self.warm]
    }
}

const fn hex(rgb: u32, alpha: f32) -> Color {
    Color::srgba((rgb >> 16) as f32 / 255.0, (rgb >> 8 & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0, alpha)
}

static TABLES: [Table; 3] = [
    Table {
        gold: Color::srgb(1.0, 0.722, 0.361),
        pearl: Color::srgb(0.941, 0.902, 0.839),
        muted: Color::srgb(0.659, 0.584, 0.478),
        glass: Color::srgba(0.043, 0.039, 0.047, 0.93),
        rim: Color::srgba(1.0, 0.722, 0.361, 0.38),
        ink: Color::srgb(0.043, 0.039, 0.047),
        good: hex(0x8fb573, 1.0),
        bad: hex(0xd9705a, 1.0),
        cool: hex(0x6fb3a8, 1.0),
        warm: hex(0xe3c26b, 1.0),
    },
    Table {
        gold: hex(0xf2a65a, 1.0),
        pearl: hex(0xeadcc3, 1.0),
        muted: hex(0xa89680, 1.0),
        glass: hex(0x191512, 0.90),
        rim: hex(0x5b4a3b, 1.0),
        ink: hex(0x0f0c0a, 1.0),
        good: hex(0x8fb573, 1.0),
        bad: hex(0xd9705a, 1.0),
        cool: hex(0x6fb3a8, 1.0),
        warm: hex(0xe3c26b, 1.0),
    },
    Table {
        gold: hex(0x8fb6ff, 1.0),
        pearl: hex(0xd6deec, 1.0),
        muted: hex(0x8d9bb5, 1.0),
        glass: hex(0x10151f, 0.90),
        rim: hex(0x34415c, 1.0),
        ink: hex(0x090c13, 1.0),
        good: hex(0x7fd0c0, 1.0),
        bad: hex(0xef8fa3, 1.0),
        cool: hex(0xb79df0, 1.0),
        warm: hex(0xf0cf8e, 1.0),
    },
];

/// The same as the resource `Theme`, for whoever builds something and has no resources at hand.
static NOW: AtomicU8 = AtomicU8::new(0);

fn now() -> Theme {
    [Theme::Worn, Theme::Lantern, Theme::Moonwater][NOW.load(Ordering::Relaxed) as usize % 3]
}

pub fn gold() -> Color {
    now().table().gold
}
pub fn pearl() -> Color {
    now().table().pearl
}
pub fn muted() -> Color {
    now().table().muted
}
pub fn glass() -> Color {
    now().table().glass
}
pub fn rim() -> Color {
    now().table().rim
}
pub fn ink() -> Color {
    now().table().ink
}
/// The row of colours a terminal shows off with.
pub fn palette() -> [Color; 7] {
    let t = now().table();
    [t.rim, t.bad, t.warm, t.good, t.cool, t.gold, t.pearl]
}

/// The same place in the other table; a colour that is in none stays. How far it lets through is its own,
/// unless it was the table's.
fn repainted(color: Color, from: &Table, to: &Table) -> Color {
    let (old, new) = (from.all(), to.all());
    if let Some(i) = old.iter().position(|c| *c == color) {
        return new[i];
    }
    old.iter().position(|c| c.with_alpha(1.0) == color.with_alpha(1.0)).map_or(color, |i| new[i].with_alpha(color.alpha()))
}

/// The letters of the terminal look, `assets/fonts/victor_mono`. The engine knows them by their name as soon as they are read.
#[derive(Resource)]
struct Shipped([Handle<Font>; 2]);

const SHIPPED: &str = "Mindtide Victor Mono";

/// Puts on what the switch and the settings say, once the letters for it are there.
fn dress(
    switches: Option<Res<Switches>>,
    kept: Option<Res<Kept>>,
    shipped: Res<Shipped>,
    assets: Res<AssetServer>,
    mut theme: ResMut<Theme>,
    mut read: Local<u8>,
    mut texts: Query<&mut TextColor>,
    mut faces: Query<&mut TextFont>,
    mut grounds: Query<&mut BackgroundColor>,
    mut frames: Query<&mut BorderColor>,
    mut pictures: Query<&mut ImageNode>,
    mut cursors: Query<&mut TextCursorStyle>,
) {
    // Some pictures later, for the engine takes them in after they have been read.
    if *read < 4 && shipped.0.iter().all(|f| assets.is_loaded(f)) {
        *read += 1;
    }
    let asked = super::opened().1;
    let to = match kept {
        Some(kept) if *read == 4 && switches.is_some_and(|switches| switches.on("terminal_look")) => Theme::named(asked.as_deref().unwrap_or(&kept.theme)),
        _ => Theme::Worn,
    };
    if *theme == to {
        return;
    }
    let (old, new) = (theme.table(), to.table());
    *theme = to;
    NOW.store(to as u8, Ordering::Relaxed);
    let paint = |color: &mut Color| *color = repainted(*color, old, new);
    texts.iter_mut().for_each(|mut c| paint(&mut c.0));
    grounds.iter_mut().for_each(|mut c| paint(&mut c.0));
    pictures.iter_mut().for_each(|mut c| paint(&mut c.color));
    for mut c in &mut frames {
        let c = &mut *c;
        [&mut c.top, &mut c.right, &mut c.bottom, &mut c.left].into_iter().for_each(paint);
    }
    for mut c in &mut cursors {
        paint(&mut c.color);
        paint(&mut c.selection_color);
    }
    let letters = letters();
    faces.iter_mut().filter(|f| f.font != letters).for_each(|mut f| f.font = letters.clone());
}

/// A window as on a terminal: thin lines, and its title in the upper one, which breaks around it. `node` says how
/// large it is; what comes back takes what it holds, one below the other.
pub fn window(commands: &mut Commands, into: Entity, title: &str, lit: bool, node: Node) -> Entity {
    const LINE: f32 = 1.5;
    let color = if lit { gold() } else { rim() };
    let outer = commands.spawn((ChildOf(into), Node { flex_direction: FlexDirection::Column, padding: UiRect::top(px(HEAD / 2.0)), flex_shrink: 0.0, ..node })).id();
    commands.spawn((
        ChildOf(outer),
        BackgroundColor(glass()),
        BorderColor::from(color),
        Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(HEAD / 2.0), bottom: px(0), border: UiRect::new(px(LINE), px(LINE), px(0), px(LINE)), ..default() },
    ));
    let line = |width: Val, grow: f32| (BackgroundColor(color), Node { width, height: px(LINE), flex_grow: grow, ..default() });
    commands.spawn((
        ChildOf(outer),
        Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(0), height: px(HEAD), align_items: AlignItems::Center, ..default() },
        children![
            line(px(14), 0.0),
            (
                Node { margin: UiRect::horizontal(px(2)), padding: UiRect::horizontal(px(5)), height: px(HEAD), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },
                children![
                    // The glass begins at the line: behind the upper half of the word it takes a piece of its own.
                    (BackgroundColor(glass()), Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(0), height: px(HEAD / 2.0), ..default() }),
                    (Text::new(title), bold(13.0), TextColor(if lit { gold() } else { muted() }), TextLayout::no_wrap()),
                ],
            ),
            line(auto(), 1.0),
        ],
    ));
    commands.spawn((ChildOf(outer), Node { flex_grow: 1.0, min_height: px(0), flex_direction: FlexDirection::Column, padding: UiRect::new(px(16), px(16), px(14), px(12)), ..default() })).id()
}

/// How high a window's title is; the line runs through the middle of it.
pub const HEAD: f32 = 20.0;

/// The computer's own monospace letters, as on the page, and behind them the few the
/// engine brings along.
fn letters() -> FontSource {
    if now().terminal() {
        return FontSource::List(vec![FontSource::family(SHIPPED), FontSource::Handle(Handle::default())]);
    }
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
        commands.spawn((ChildOf(into), TextSpan::new(part), face, TextColor(if key { gold() } else { pearl() })));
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
        BorderColor::from(if chief { gold() } else { rim() }),
        BackgroundColor(glass()),
        children![(Text::new(text), if chief { bold(14.0) } else { font(14.0) }, TextColor(if chief { gold() } else { pearl() }))],
    )
}

/// A button that is only words.
#[derive(Component)]
struct Link;

pub fn link(act: Act, text: &str, size: f32) -> impl Bundle {
    (act, Link, Node { padding: UiRect::vertical(px(2)), ..default() }, BackgroundColor(Color::NONE), children![(Text::new(text), font(size), TextColor(gold()))])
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
        app.init_resource::<Theme>()
            .add_systems(PreStartup, |mut commands: Commands, assets: Res<AssetServer>| {
                commands.insert_resource(Shipped(["Regular", "Bold"].map(|w| assets.load(format!("fonts/victor_mono/{w}.ttf")))));
            })
            .add_systems(PreUpdate, dress);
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
        ground.set_if_neq(BackgroundColor(if under { gold().with_alpha(0.2) } else if link { Color::NONE } else { glass() }));
        if under && mouse.just_pressed(MouseButton::Left) {
            acts.write(*act);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_finds_its_place_in_the_other_table_and_back() {
        for (from, to) in [(0, 1), (1, 2), (2, 1), (2, 0)] {
            let (from, to) = (&TABLES[from], &TABLES[to]);
            for (old, new) in from.all().into_iter().zip(to.all()) {
                assert_eq!(repainted(old, from, to), new);
            }
        }
        let faint = repainted(TABLES[1].gold.with_alpha(0.3), &TABLES[1], &TABLES[2]);
        assert_eq!(faint, TABLES[2].gold.with_alpha(0.3));
        assert_eq!(repainted(Color::srgb(0.2, 0.9, 0.1), &TABLES[1], &TABLES[2]), Color::srgb(0.2, 0.9, 0.1));
    }

    #[test]
    fn themes_go_round_and_an_unknown_one_is_the_first() {
        assert_eq!((next_theme("Lantern", true), next_theme("moonwater", true), next_theme("Lantern", false)), ("Moonwater", "Lantern", "Moonwater"));
        assert_eq!(Theme::named("velvet"), Theme::Lantern);
    }

    #[test]
    fn the_letters_and_their_licence_are_shipped() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/victor_mono");
        assert!(["Regular.ttf", "Bold.ttf", "LICENSE.txt"].iter().all(|f| folder.join(f).is_file()));
    }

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
