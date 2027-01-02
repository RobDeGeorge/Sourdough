//! How it all looks: colours, letters, frames. Every colour is in one of the tables below, and what is on
//! the screen is painted over when another is chosen, so nothing has to be made anew for it.
//! Switch `terminal_look`: windows with their title in the line, as on a terminal, instead of the old frames.

use bevy::app::Propagate;
use bevy::prelude::*;
use bevy::reflect::GetPath;
use bevy::text::{TextCursorStyle, FontCx, FontSize, FontSource, FontWeight, GenericFontFamily, LineHeight};
use bevy::ui::{CalculatedClip, ComputedUiRenderTargetInfo, UiGlobalTransform, UiSystems};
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
    /// Cold blue grey.
    Fjord,
    /// Warm browns, as old screens had them.
    Hearth,
    /// Pale colours on dark violet.
    Nightshade,
    /// Green on black.
    Phosphor,
}

/// Those one can choose between, by the name in the settings.
pub const THEMES: [(Theme, &str); 6] = [
    (Theme::Lantern, "Lantern"),
    (Theme::Moonwater, "Moonwater"),
    (Theme::Fjord, "Fjord"),
    (Theme::Hearth, "Hearth"),
    (Theme::Nightshade, "Nightshade"),
    (Theme::Phosphor, "Phosphor"),
];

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

/// In the order of `Theme`. No colour twice in a table: `repainted` finds its place by the colour alone.
static TABLES: [Table; 7] = [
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
    Table {
        gold: hex(0x85c1d4, 1.0),
        pearl: hex(0xe3e9f0, 1.0),
        muted: hex(0x9dabbe, 1.0),
        glass: hex(0x262d39, 0.92),
        rim: hex(0x4d5a70, 1.0),
        ink: hex(0x161b23, 1.0),
        good: hex(0xa5c492, 1.0),
        bad: hex(0xd98088, 1.0),
        cool: hex(0xb1a0cf, 1.0),
        warm: hex(0xe8c98a, 1.0),
    },
    Table {
        gold: hex(0xf0b03c, 1.0),
        pearl: hex(0xecdcb4, 1.0),
        muted: hex(0xb09d84, 1.0),
        glass: hex(0x25211e, 0.92),
        rim: hex(0x5c5148, 1.0),
        ink: hex(0x171412, 1.0),
        good: hex(0xb4bb45, 1.0),
        bad: hex(0xf2705a, 1.0),
        cool: hex(0x85ab9c, 1.0),
        warm: hex(0xe38f45, 1.0),
    },
    Table {
        gold: hex(0xc9a4f5, 1.0),
        pearl: hex(0xdcdff2, 1.0),
        muted: hex(0xa2a6c4, 1.0),
        glass: hex(0x1f1d2e, 0.92),
        rim: hex(0x4c4966, 1.0),
        ink: hex(0x13121d, 1.0),
        good: hex(0xa6dfa8, 1.0),
        bad: hex(0xf28fae, 1.0),
        cool: hex(0x8cd2e6, 1.0),
        warm: hex(0xf5ca96, 1.0),
    },
    Table {
        gold: hex(0x4df585, 1.0),
        pearl: hex(0xbdf0c8, 1.0),
        muted: hex(0x69b27d, 1.0),
        glass: hex(0x060b07, 0.92),
        rim: hex(0x1f5231, 1.0),
        ink: hex(0x020503, 1.0),
        good: hex(0x9ae84c, 1.0),
        bad: hex(0xff7f66, 1.0),
        cool: hex(0x5bd9cf, 1.0),
        warm: hex(0xdbe860, 1.0),
    },
];

/// The same as the resource `Theme`, for whoever builds something and has no resources at hand.
static NOW: AtomicU8 = AtomicU8::new(0);

fn now() -> Theme {
    let number = NOW.load(Ordering::Relaxed);
    THEMES.iter().map(|t| t.0).find(|t| *t as u8 == number).unwrap_or_default()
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

/// What every page is laid out for, in points; letters shrink and grow with the window so that it always fits.
pub const SHEET: Vec2 = Vec2::new(1280.0, 720.0);
/// The one frame of all pages, the menu's, the bag and the character page: so nothing skips when one goes from page to page
/// (note 163). It begins below the menu's bar of pages, whether that is there or not.
pub const FRAME: Vec2 = Vec2::new(1172.0, 646.0);
const FRAME_TOP: f32 = 56.0;
/// Between the windows in it.
pub const BETWEEN: f32 = 14.0;

/// On the root of a page that is laid out for `SHEET`: it is drawn as large as fits the window, and what belongs to playing keeps its size
/// beside it (the owner's note 191). In the worn look only those that are `always` one.
#[derive(Component, Clone, Copy)]
pub struct Sheet {
    pub always: bool,
}

/// So many times larger than it was laid out a sheet is drawn.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct SheetScale(pub f32);

impl Default for SheetScale {
    fn default() -> Self {
        Self(1.0)
    }
}

/// The engine has one scale for everything, and hands it down from each root. Between the two a sheet gets its own, so its letters are drawn in
/// the size they are seen in. The field has no other way in than by its name.
pub fn size_sheets(theme: Res<Theme>, all: Res<UiScale>, own: Res<SheetScale>, mut roots: Query<(&Sheet, &mut Propagate<ComputedUiRenderTargetInfo>)>) {
    for (sheet, mut handed) in &mut roots {
        if (sheet.always || theme.terminal()) && all.0 > 0.0
            && let Ok(scale) = handed.0.path_mut::<f32>("scale_factor")
        {
            *scale *= own.0 / all.0;
        }
    }
}

/// That frame itself: it is not seen, and whatever a page shows lies in it, side by side.
#[derive(Component)]
pub struct Frame;

pub fn frame(commands: &mut Commands, page: Entity) -> Entity {
    let below = SHEET.y - FRAME_TOP - FRAME.y;
    let room = commands
        .spawn((ChildOf(page), Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(FRAME_TOP), bottom: px(below), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }))
        .id();
    commands.spawn((ChildOf(room), Frame, Node { width: px(FRAME.x), height: px(FRAME.y), column_gap: px(BETWEEN), flex_shrink: 0.0, ..default() })).id()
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
    commands.spawn((ChildOf(outer), Node { flex_grow: 1.0, min_height: px(0), flex_direction: FlexDirection::Column, padding: UiRect::new(px(16), px(16), px(14), px(12)), overflow: Overflow::clip(), ..default() })).id()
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

/// Words that stay in the box they are put in, however long: they go on in the next line, and one that is longer than a line, a
/// switch's name, is broken. The box grows downward or scrolls. `node` says how wide; never wider than what it lies in.
pub fn held(text: impl Into<String>, size: f32, color: Color, justify: Justify, node: Node) -> impl Bundle {
    let layout = TextLayout { justify, linebreak: LineBreak::WordOrCharacter, ..default() };
    (Text::new(text), font(size), TextColor(color), LineHeight::RelativeToFont(1.2), layout, Node { min_width: px(0), max_width: percent(100), ..node })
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
    BackToStart,
    Bookmark,
    OpenNote,
    OpenConsole,
    OpenClaude,
    /// The character page.
    OpenPerson,
    /// What one carries.
    OpenBag,
    /// To where a note was left.
    GoTo(u32),
    Settle(u32, bool),
    /// The picture of a note.
    Show(u32),
    /// A section of the board, open or shut.
    Fold(u8),
    /// A part of the Dev page, open or shut; and one of its lines, as `Tool::does` has it.
    DevPart(usize),
    Dev(usize, i32),
    /// So many thousandths along its bar.
    DevTo(usize, u16),
    Quit,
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

/// The interface laid out as in the game, with its own letters, in a window so large whose dots count so much; nothing is drawn.
#[cfg(test)]
pub fn laid_out(window: (u32, u32), dots: f32, panel: super::Panel) -> App {
    use bevy::render::{RenderPlugin, settings::{RenderCreation, WgpuSettings}};
    #[derive(Resource)]
    struct Letters(#[allow(dead_code)] [Handle<Font>; 2]);

    let mut app = App::new();
    let nothing_drawn = WgpuSettings { backends: None, ..default() };
    let window = Window { resolution: bevy::window::WindowResolution::new(window.0, window.1).with_scale_factor_override(dots), ..default() };
    app.add_plugins(
        DefaultPlugins
            .build()
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::log::LogPlugin>()
            .set(WindowPlugin { primary_window: Some(window), ..default() })
            .set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(nothing_drawn)), ..default() }),
    )
    .insert_resource(Theme::Lantern)
    .insert_resource(panel)
    .add_systems(PreStartup, |mut commands: Commands, mut fonts: ResMut<Assets<Font>>| {
        let files: [&[u8]; 2] = [include_bytes!("../../../assets/fonts/victor_mono/Regular.ttf"), include_bytes!("../../../assets/fonts/victor_mono/Bold.ttf")];
        commands.insert_resource(Letters(files.map(|f| fonts.add(Font::from_bytes(f.to_vec())))));
        commands.spawn((Camera2d, bevy::ui::IsDefaultUiCamera));
    })
    .init_resource::<SheetScale>()
    .add_systems(PreUpdate, super::grow)
    .add_systems(PostUpdate, size_sheets.after(UiSystems::Prepare).before(UiSystems::Propagate))
    // Not by `NOW`, which all tests share.
    .add_systems(Last, |mut faces: Query<&mut TextFont, Added<TextFont>>| faces.iter_mut().for_each(|mut f| f.font = FontSource::List(vec![FontSource::family(SHIPPED), FontSource::Handle(Handle::default())])));
    app.finish();
    app.cleanup();
    (0..5).for_each(|_| app.update());
    app
}

/// Every text that reaches out of what it lies in: sideways out of any box around it, or up or down out of its own. For the tests of
/// all pages.
#[cfg(test)]
pub fn spilled(world: &mut World) -> Vec<String> {
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    let shape = |world: &World, e: Entity| -> Option<(Vec2, Vec2)> {
        let (node, at) = (world.get::<ComputedNode>(e)?, world.get::<UiGlobalTransform>(e)?);
        Some((at.translation - node.size / 2.0, at.translation + node.size / 2.0))
    };
    // As far as letters are drawn: a space at the end of a line may stand outside.
    let drawn = |l: &bevy::text::TextLayoutInfo| l.glyphs.iter().map(|g| g.position + g.atlas_info.rect.size() / 2.0).fold(Vec2::ZERO, Vec2::max);
    let all: Vec<_> = world.query::<(Entity, &Text, &bevy::text::TextLayoutInfo)>().iter(world).map(|(e, t, l)| (e, t.0.clone(), drawn(l))).collect();
    let mut out = vec![];
    for (e, says, size) in all {
        let Some((low, high)) = shape(world, e).filter(|s| (s.1 - s.0).x > 0.0 && !says.trim().is_empty()) else { continue };
        assert!(size.x > 0.0, "\"{says}\" has no letters");
        let end = Vec2::new(low.x + size.x, high.y.max(low.y + size.y));
        let mut up = e;
        let mut own = true;
        while let Some(parent) = world.get::<ChildOf>(up).map(ChildOf::parent) {
            if let Some((a, b)) = shape(world, parent) {
                let beside = low.x < a.x - 1.0 || end.x > b.x + 1.0;
                // What scrolls may be longer than its box.
                let scrolls = world.get::<Node>(parent).is_some_and(|n| n.overflow.y == OverflowAxis::Scroll);
                let over = own && !scrolls && (low.y < a.y - 1.0 || end.y > b.y + 1.0);
                if beside || over {
                    out.push(format!("\"{says}\" from {low} to {end}, its box from {a} to {b}"));
                    break;
                }
            }
            (up, own) = (parent, false);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_finds_its_place_in_the_other_table_and_back() {
        for (from, to) in (0..TABLES.len()).flat_map(|from| (0..TABLES.len()).map(move |to| (from, to))) {
            let (from, to) = (&TABLES[from], &TABLES[to]);
            for (old, new) in from.all().into_iter().zip(to.all()) {
                assert_eq!(repainted(old, from, to), new);
            }
        }
        let faint = repainted(TABLES[1].gold.with_alpha(0.3), &TABLES[1], &TABLES[2]);
        assert_eq!(faint, TABLES[2].gold.with_alpha(0.3));
        assert_eq!(repainted(Color::srgb(0.2, 0.9, 0.1), &TABLES[1], &TABLES[2]), Color::srgb(0.2, 0.9, 0.1));
    }

    /// How far apart two colours are in brightness, as the web's rules for readable text count it: 4.5 is enough for small letters.
    fn apart(a: Color, b: Color) -> f32 {
        let light = |c: Color| {
            let c = c.to_linear();
            0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn letters_can_be_read_in_every_theme() {
        for (theme, name) in THEMES {
            let t = theme.table();
            for (i, color) in [t.gold, t.pearl, t.muted, t.good, t.bad, t.cool, t.warm].into_iter().enumerate() {
                assert!(apart(color, t.glass) >= 4.5, "{name}, colour {i}: {}", apart(color, t.glass));
            }
            assert!(apart(t.ink, t.gold) >= 4.5, "{name}, ink on gold: {}", apart(t.ink, t.gold));
        }
    }

    #[test]
    fn themes_go_round_and_an_unknown_one_is_the_first() {
        assert_eq!((next_theme("Lantern", true), next_theme("moonwater", true), next_theme("Lantern", false)), ("Moonwater", "Fjord", "Phosphor"));
        // Round once, past every one of them, whatever it is called on the way.
        let mut name = "Lantern";
        for (theme, called) in THEMES {
            assert_eq!((Theme::named(name), name), (theme, called));
            name = next_theme(name, true);
        }
        assert_eq!(name, "Lantern");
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
