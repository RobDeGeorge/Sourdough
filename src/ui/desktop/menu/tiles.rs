//! The menu as tiled windows of a terminal: a bar along the top, the page's lines in the lit window, and beside it
//! what belongs to the page. Which line is chosen and what it does is `menu.rs`'s; here is only how it looks.

use bevy::asset::RenderAssetUsages;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::super::Panel;
use super::super::curtain::Curtain;
use super::super::here::Here as Place;
use super::super::keep::{Heading, Kept};
use super::super::look::{BETWEEN, FRAME, Theme, bold, font, gold, held, muted, palette, pearl, rim, window, words};
use super::super::pace::Pace;
use super::*;
use super::Label;
use crate::graphics::What;
use crate::player::PlayerCamera;
use crate::switches::Switches;

/// Until the bus has been read, or when nobody answers.
pub const NO_NEWS: &str = "No news";

/// So wide is the page's own window where others stand beside it. Without them it takes all of the frame.
const MAIN: f32 = 650.0;
const RIGHT: f32 = FRAME.x - BETWEEN - MAIN;
/// How high a line of the page is, and how many blocks a bar has.
const LINE: f32 = 32.0;
const BLOCKS: usize = 20;
/// So many half seconds the page "graphics" looks back, and so many lines its drawing is high.
const BACK: usize = 40;
const HIGH: usize = 5;

/// How high the words are that say what the chosen line is: always the same, or all beside the list moves as one goes down it
/// (note 116). Eight lines hold the longest there is, a switch's.
const WHAT: f32 = 8.0 * 17.0;

/// The window with the page's own lines, and the column it stands in.
#[derive(Component)]
pub struct Main;
#[derive(Component)]
pub struct Left;
/// A window that is there on some pages only.
#[derive(Component)]
pub struct Side(&'static [Page]);
/// What it says about where one is.
#[derive(Component, Clone, Copy)]
pub enum Fact {
    Who,
    Place,
    Hour,
    How,
    Stand,
    /// In the bar: the island and the place; the hour and the speed.
    Where,
    Now,
    Speed,
    Spark,
    /// The line of the page "graphics" that is chosen, and what it costs.
    About,
    Costs,
    Theme,
    /// The line of the page "dev" that is chosen, and what it is.
    Tool,
    What,
}
#[derive(Component)]
pub struct Block {
    row: usize,
    at: usize,
}
/// The next bus on the first page: `notes.rs` writes them.
#[derive(Component)]
pub struct InShort;

/// Speeds of the last half seconds, the newest last.
#[derive(Resource, Default)]
pub struct Paces(Vec<f32>);

pub fn setup(commands: &mut Commands, pictures: &mut Assets<Image>) {
    let whole = commands
        .spawn((
            Card,
            super::super::look::Sheet { always: false },
            Visibility::Hidden,
            GlobalZIndex(42),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.22)),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        ))
        .id();
    let bar = commands
        .spawn((
            ChildOf(whole),
            BackgroundColor(super::super::look::glass()),
            Node { position_type: PositionType::Absolute, left: px(14), right: px(14), top: px(12), height: px(34), padding: UiRect::horizontal(px(4)), align_items: AlignItems::Center, ..default() },
        ))
        .id();
    for (i, (page, name)) in PAGES.into_iter().enumerate() {
        commands.spawn((
            ChildOf(bar),
            Tab(page),
            BackgroundColor(Color::NONE),
            Node { height: px(26), padding: UiRect::horizontal(px(10)), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },
            children![(Text::new(format!("{} {name}", i + 1)), font(14.0), TextColor(muted()), TextLayout::no_wrap())],
        ));
    }
    commands.spawn((ChildOf(bar), Fact::Where, Text::new(""), font(14.0), TextColor(pearl()), TextLayout::no_wrap(), Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), overflow: Overflow::clip(), margin: UiRect::horizontal(px(28)), ..default() }));
    commands.spawn((ChildOf(bar), Fact::Now, Text::new(""), font(14.0), TextColor(gold()), TextLayout::no_wrap(), Node { flex_shrink: 0.0, margin: UiRect::right(px(12)), ..default() }));

    let body = super::super::look::frame(commands, whole);
    let column = |commands: &mut Commands, wide: f32| commands.spawn((ChildOf(body), Node { width: px(wide), height: percent(100), flex_direction: FlexDirection::Column, row_gap: px(8), flex_shrink: 0.0, ..default() })).id();
    let left = column(commands, MAIN);
    commands.entity(left).insert(Left);
    let main = window(commands, left, "menu", true, Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), ..default() });
    commands.entity(main).insert(Main);
    commands.spawn((
        ChildOf(main),
        Pane,
        Scrolls,
        Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), padding: UiRect::right(px(8)), flex_direction: FlexDirection::Column, ..default() },
    ));
    commands.spawn((ChildOf(main), scroll_bar()));
    let side = |commands: &mut Commands, into: Entity, title: &str, pages: &'static [Page], node: Node| {
        let holder = commands.spawn((ChildOf(into), Side(pages), Node { flex_direction: FlexDirection::Column, flex_grow: node.flex_grow, ..default() })).id();
        window(commands, holder, title, false, node)
    };
    let keys = side(commands, left, "keys", &[Page::Main, Page::Settings, Page::Graphics], default());
    let dev_keys = side(commands, left, "keys", &[Page::Dev], default());
    let long_keys = side(commands, left, "keys", &[Page::Keys, Page::Board, Page::Notes], default());
    told(commands, long_keys, &[("↑ ↓", " or the wheel move the page   "), ("1-7", " pages")]);
    told(commands, long_keys, &[("mouse", " does it all   "), ("esc", " resumes")]);
    told(commands, dev_keys, &[("↑ ↓", " choose   "), ("enter", " does it   "), ("← →", " change")]);
    told(commands, dev_keys, &[("letters", " look for something in an open part   "), ("F1", " closes")]);
    told(commands, keys, &[("↑ ↓", " choose   "), ("← →", " change   "), ("1-7", " pages")]);
    told(commands, keys, &[("mouse", " does it all   "), ("esc", " resumes")]);

    let right = column(commands, RIGHT);
    commands.entity(right).insert(Side(&[Page::Main, Page::Settings, Page::Graphics, Page::Dev]));
    let you = side(commands, right, "you", &[Page::Main, Page::Settings], default());
    let row = commands.spawn((ChildOf(you), Node { column_gap: px(22), align_items: AlignItems::Center, ..default() })).id();
    moons(commands, row, pictures);
    let facts = commands.spawn((ChildOf(row), Node { flex_direction: FlexDirection::Column, row_gap: px(1), ..default() })).id();
    commands.spawn((ChildOf(facts), Fact::Who, Text::new(""), bold(15.0), TextColor(gold())));
    commands.spawn((ChildOf(facts), BackgroundColor(rim()), Node { width: px(290), height: px(1.5), margin: UiRect::vertical(px(6)), ..default() }));
    for (name, fact) in [("place", Fact::Place), ("hour", Fact::Hour), ("you are", Fact::How), ("stand at", Fact::Stand)] {
        let line = commands.spawn((ChildOf(facts), Node::default())).id();
        commands.spawn((ChildOf(line), words(name, 14.0, gold()), Node { width: px(84), flex_shrink: 0.0, ..default() }));
        commands.spawn((ChildOf(line), fact, words("", 14.0, pearl()), TextLayout::no_wrap()));
    }
    swatches(commands, facts, 28.0, 14.0);

    let board = side(commands, right, "board", &[Page::Main], Node { height: px(196), ..default() });
    commands.spawn((ChildOf(board), InShort, Node { flex_direction: FlexDirection::Column, overflow: Overflow::clip(), ..default() }, children![words(NO_NEWS, 14.0, muted())]));

    let theme = side(commands, right, "theme", &[Page::Main, Page::Settings], to_the_foot());
    commands.spawn((ChildOf(theme), Fact::Theme, words("", 14.0, gold())));
    swatches(commands, theme, 48.0, 26.0);
    commands.spawn((ChildOf(theme), words("Menus, map, card and compass wear it", 13.0, muted()), Node { margin: UiRect::top(px(8)), ..default() }));

    let speed = side(commands, right, "speed", &[Page::Graphics, Page::Dev], default());
    commands.spawn((ChildOf(speed), Fact::Spark, Text::new(""), font(14.0), TextColor(palette()[3]), TextLayout::no_wrap(), LineHeight::RelativeToFont(1.0)));
    commands.spawn((ChildOf(speed), Fact::Speed, words("", 14.0, pearl()), Node { margin: UiRect::top(px(8)), ..default() }));

    let about = side(commands, right, "about", &[Page::Graphics], to_the_foot());
    commands.spawn((ChildOf(about), Fact::About, words("", 14.0, gold()), TextLayout::no_wrap(), Node { height: px(21), ..default() }));
    commands.spawn((ChildOf(about), Fact::Costs, words("", 14.0, pearl()), Node { height: px(42), ..default() }));
    commands.spawn((ChildOf(about), words("All but \"finer\" changes at once", 13.0, muted()), Node { margin: UiRect::top(px(6)), ..default() }));

    // As high as its words: under it one sees in the world what one changes.
    let tool = side(commands, right, "what it is", &[Page::Dev], default());
    commands.spawn((ChildOf(tool), Fact::Tool, held("", 14.0, gold(), Justify::Left, Node { height: px(36), ..default() })));
    commands.spawn((ChildOf(tool), Fact::What, held("", 14.0, pearl(), Justify::Left, Node { height: px(WHAT), ..default() })));
}

/// The lowest window of a column: it ends where the frame does.
fn to_the_foot() -> Node {
    Node { flex_grow: 1.0, ..default() }
}

/// Keys and what they do, on one line.
fn told(commands: &mut Commands, into: Entity, parts: &[(&str, &str)]) {
    let line = commands.spawn((ChildOf(into), Text::default(), font(13.0), LineHeight::RelativeToFont(1.5), TextLayout::no_wrap())).id();
    for (key, does) in parts {
        commands.spawn((ChildOf(line), TextSpan::new(*key), font(13.0), TextColor(gold())));
        commands.spawn((ChildOf(line), TextSpan::new(*does), font(13.0), TextColor(muted())));
    }
}

fn swatches(commands: &mut Commands, into: Entity, wide: f32, high: f32) {
    let row = commands.spawn((ChildOf(into), Node { margin: UiRect::top(px(8)), ..default() })).id();
    for color in palette() {
        commands.spawn((ChildOf(row), BackgroundColor(color), Node { width: px(wide), height: px(high), ..default() }));
    }
}

/// Luma and Vesper in little squares. The lit side of each and the dark of both are three pictures, for each has its colour.
fn moons(commands: &mut Commands, into: Entity, pictures: &mut Assets<Image>) {
    const SIDE: usize = 26;
    const DOT: usize = 6;
    // Where they stand and how large they are, in squares; and how far the shadow has come in.
    let discs = [(Vec2::new(9.5, 15.5), 9.3, 5.0), (Vec2::new(21.5, 4.5), 3.8, 2.2)];
    let holder = commands.spawn((ChildOf(into), Node { width: px(118), height: px(118), flex_shrink: 0.0, ..default() })).id();
    for (part, color) in [pearl(), gold(), rim()].into_iter().enumerate() {
        let mut dots = vec![0_u8; (SIDE * DOT).pow(2) * 4];
        for y in 0..SIDE * DOT {
            for x in 0..SIDE * DOT {
                let square = Vec2::new((x / DOT) as f32 + 0.5, (y / DOT) as f32 + 0.5);
                let gap = x % DOT == 0 || y % DOT == 0;
                let on = discs.iter().enumerate().any(|(i, (middle, size, shade))| {
                    let lit = square.distance(*middle + Vec2::new(*shade, 0.0) + Vec2::X * size) > *size * 1.15;
                    square.distance(*middle) <= *size && if part == 2 { !lit } else { lit && i == part }
                });
                let at = (y * SIDE * DOT + x) * 4;
                dots[at..at + 4].copy_from_slice(&[255, 255, 255, if on && !gap { 255 } else { 0 }]);
            }
        }
        let size = Extent3d { width: (SIDE * DOT) as u32, height: (SIDE * DOT) as u32, depth_or_array_layers: 1 };
        let image = pictures.add(Image::new(size, TextureDimension::D2, dots, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
        commands.spawn((ChildOf(holder), ImageNode { image, color, ..default() }, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }));
    }
}

/// `Bookmark This View (C)` is a name, and a key beside it.
fn name_and_key(name: &str) -> (&str, &str) {
    name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).unwrap_or((name, ""))
}

/// One line of the page.
pub(super) fn row(commands: &mut Commands, into: Entity, i: usize, item: &Item) {
    let row = commands
        .spawn((
            ChildOf(into),
            Row(i),
            BackgroundColor(Color::NONE),
            BorderColor::from(Color::NONE),
            Node { min_height: px(LINE), padding: UiRect::axes(px(10), px(5)), border: UiRect::left(px(2)), align_items: AlignItems::Center, column_gap: px(14), flex_shrink: 0.0, ..default() },
        ))
        .id();
    let does = matches!(item, Item::Do(..) | Item::Travel { .. });
    let wide = match item {
        Item::Tool { bar: Some(_), .. } => 240.0,
        Item::Part { .. } | Item::Tool { .. } => 300.0,
        _ if does => 270.0,
        _ => 196.0,
    };
    commands.spawn((ChildOf(row), Label(i), held("", 15.0, pearl(), Justify::Left, Node { width: px(wide), flex_shrink: 0.0, ..default() })));
    if has_bar(item) {
        let bar = commands.spawn((ChildOf(row), Bar(i), Node { height: px(LINE - 10.0), align_items: AlignItems::Center, column_gap: px(2), flex_shrink: 0.0, ..default() })).id();
        for at in 0..BLOCKS {
            commands.spawn((ChildOf(bar), Block { row: i, at }, BackgroundColor(rim()), Node { width: px(8), height: px(15), ..default() }));
        }
    }
    if let Item::Do(_, name) = item {
        commands.spawn((ChildOf(row), Node { flex_grow: 1.0, ..default() }));
        commands.spawn((ChildOf(row), Text::new(name_and_key(name).1), font(13.0), TextColor(muted())));
    } else if !does {
        commands.spawn((ChildOf(row), Value(i), held("", 15.0, gold(), Justify::Right, Node { flex_grow: 1.0, flex_basis: px(0), ..default() })));
    }
}

fn has_bar(item: &Item) -> bool {
    match item {
        Item::Slide(..) | Item::Tool { bar: Some(_), .. } => true,
        // How many pictures a second is a number, not a more or less.
        Item::Graphic(i) => CHOICES[*i].steps.len() > 2 && CHOICES[*i].what != What::Frames,
        _ => false,
    }
}

/// How the line begins and what it is called.
pub fn label(name: &str, here: bool) -> String {
    format!("{}{}", if here { "❯ " } else { "  " }, name_and_key(name).0)
}

/// How far along the bar the mouse is, 0 to 1, as one of so many steps.
pub fn step_at(steps: usize, along: f32) -> usize {
    ((along.clamp(0.0, 1.0) * steps as f32) as usize).min(steps.saturating_sub(1))
}

/// How many of the blocks are lit.
fn lit(part: f32) -> usize {
    (part.clamp(0.0, 1.0) * BLOCKS as f32).round() as usize
}

/// What stands beside the page, and its name. The frame is the same for all of them: what is longer moves inside, what is shorter
/// leaves room.
pub fn fit(
    menu: Res<Menu>,
    theme: Res<Theme>,
    mains: Query<(Entity, &ChildOf), With<Main>>,
    mut nodes: Query<&mut Node>,
    children: Query<&Children>,
    mut texts: Query<&mut Text>,
    sides: Query<(Entity, &Side)>,
    lefts: Query<Entity, With<Left>>,
    mut shown: Local<Option<(Page, usize, Entity)>>,
) {
    let Ok((main, outer)) = mains.single() else { return };
    if !theme.terminal() || shown.replace((menu.page, menu.items.len(), main)) == Some((menu.page, menu.items.len(), main)) {
        return;
    }
    let alone = matches!(menu.page, Page::Keys | Page::Board | Page::Notes);
    for left in &lefts {
        if let Ok(mut node) = nodes.get_mut(left) {
            node.width = px(if alone { FRAME.x } else { MAIN });
        }
    }
    // Its title is the only text in the frame around it.
    for part in children.iter_descendants(outer.parent()).filter(|e| *e != main).take(12) {
        if let Ok(mut text) = texts.get_mut(part) {
            text.0 = PAGES.iter().find(|p| p.0 == menu.page).map_or("menu", |p| p.1).into();
            break;
        }
    }
    for (side, pages) in &sides {
        if let Ok(mut node) = nodes.get_mut(side) {
            node.display = if pages.0.contains(&menu.page) { Display::Flex } else { Display::None };
        }
    }
}

pub(super) fn paint(
    panel: Res<Panel>,
    menu: Res<Menu>,
    kept: Res<Kept>,
    heading: Res<Heading>,
    place: Res<Place>,
    paces: Res<Paces>,
    (time, pace, drawn): (Res<Time<Real>>, Res<Pace>, Res<super::super::finer::Drawn>),
    mut facts: Query<(&Fact, &mut Text)>,
    mut blocks: Query<(&Block, &mut BackgroundColor), Without<Row>>,
    mut rows: Query<(&Row, &mut BackgroundColor, &mut BorderColor)>,
) {
    if !matches!(*panel, Panel::Paused) {
        return;
    }
    let hour = super::value(Knob::Hour, &kept, &heading, time.elapsed_secs());
    let near = place.near().map(|n| format!("near the {n}"));
    let island = if place.name.is_empty() { "Mindtide" } else { &place.name };
    let on = island.replacen("The ", "the ", 1);
    for (fact, mut text) in &mut facts {
        let says = match fact {
            Fact::Who => match kept.someone.name.as_str() {
                "" => format!("You on {on}"),
                name => format!("{name} on {on}"),
            },
            Fact::Place => near.clone().unwrap_or_else(|| "out in the open".into()),
            Fact::Hour => format!("{}, day {}", clock(hour), kept.day + 1),
            Fact::How => match menu.mode {
                "Walk" => "on foot".into(),
                other => other.to_lowercase(),
            },
            Fact::Stand => super::super::place::whereabouts(place.pos, place.feet),
            Fact::Where => near.as_ref().map_or_else(|| island.to_string(), |near| format!("{island} · {near}")),
            Fact::Now => format!("{} · {:.0} fps", clock(hour), pace.0),
            Fact::Speed => {
                let least = paces.0.iter().copied().fold(f32::INFINITY, f32::min);
                format!("{:.0} fps   slowest just now {:.0}\nsharpness {:.0}%", pace.0, if least.is_finite() { least } else { pace.0 }, drawn.0 * 100.0)
            }
            Fact::Spark => spark(&paces.0),
            Fact::About => match menu.items.get(menu.row) {
                Some(Item::Level) => format!("All of it: {}", kept.graphics.level.name()),
                Some(Item::Graphic(i)) => CHOICES[*i].name.into(),
                _ => continue,
            },
            Fact::Costs => match menu.items.get(menu.row) {
                Some(Item::Level) => kept.graphics.about(pace.0),
                Some(Item::Graphic(i)) => CHOICES[*i].costs.into(),
                _ => continue,
            },
            Fact::Theme => format!("‹ {} ›", kept.theme),
            Fact::Tool | Fact::What => match (menu.items.get(menu.row), fact) {
                (Some(Item::Tool { name, .. } | Item::Part { name, .. }), Fact::Tool) => name.clone(),
                (Some(Item::Tool { what, .. }), Fact::What) => what.clone(),
                // `ui/desktop/moved.rs`: what one sets there is there to be tried at once, and stays.
                (Some(Item::Part { open: true, name, .. }), Fact::What) if matches!(name.as_str(), "Movement" | "Ships") => {
                    "What you move here counts at once: F1 closes this page to try it, and opens it again right here. It stays after you close the game.\n\nType a word to look for it here.".into()
                }
                (Some(Item::Part { open: true, .. }), Fact::What) => "Type a word to look for it here.".into(),
                (Some(Item::Part { .. }), Fact::What) => "Enter or a click opens it.".into(),
                _ => continue,
            },
        };
        text.set_if_neq(Text(says));
    }
    for (row, mut ground, mut edge) in &mut rows {
        let here = row.0 == menu.row;
        ground.set_if_neq(BackgroundColor(if here { gold().with_alpha(0.16) } else { Color::NONE }));
        edge.set_if_neq(BorderColor::from(if here { gold() } else { Color::NONE }));
    }
    for (block, mut color) in &mut blocks {
        let part = match menu.items.get(block.row) {
            Some(Item::Slide(knob, _)) => {
                let (least, most, _) = knob.range();
                (super::value(*knob, &kept, &heading, time.elapsed_secs()) - least) / (most - least)
            }
            Some(Item::Graphic(i)) => {
                let steps = CHOICES[*i].steps;
                let now = kept.graphics.get(CHOICES[*i].what);
                // The first is "by itself": none is lit then.
                steps.iter().position(|s| s.0 == now).unwrap_or(0) as f32 / (steps.len() - 1).max(1) as f32
            }
            Some(Item::Tool { bar: Some(part), .. }) => *part,
            _ => continue,
        };
        color.set_if_neq(BackgroundColor(if block.at < lit(part) { gold() } else { rim() }));
    }
}

/// The last speeds as columns of blocks, as high as the fastest of them, but never less than sixty.
fn spark(paces: &[f32]) -> String {
    const PARTS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let most = paces.iter().copied().fold(60.0, f32::max);
    let high = |pace: f32| (pace / most * (HIGH * 8) as f32).round() as usize;
    let line = |up: usize| -> String {
        let empty = std::iter::repeat_n(' ', BACK.saturating_sub(paces.len()));
        empty.chain(paces.iter().map(|p| PARTS[high(*p).saturating_sub(up * 8).min(8)])).collect()
    };
    (0..HIGH).rev().map(line).collect::<Vec<_>>().join("\n")
}

/// Twice a second, menu or not: whoever opens the page sees what has just been.
pub fn remember(pace: Res<Pace>, time: Res<Time<Real>>, mut paces: ResMut<Paces>, mut next: Local<f32>) {
    let now = time.elapsed_secs();
    if now < *next || pace.0 <= 0.0 {
        return;
    }
    *next = now + 0.5;
    paces.0.push(pace.0);
    if paces.0.len() > BACK {
        paces.0.remove(0);
    }
}

/// The world lies blurred behind the windows. Behind the loader too, or its two programs are only asked for at the first Escape.
pub fn blur(mut commands: Commands, panel: Res<Panel>, menu: Res<Menu>, theme: Res<Theme>, (curtain, switches): (Res<Curtain>, Res<Switches>), eye: Option<Single<(Entity, Has<DepthOfField>), With<PlayerCamera>>>) {
    let Some(eye) = eye else { return };
    let (eye, blurred) = *eye;
    // On the page "dev" one wants to see what one changes.
    let clear = matches!(*panel, Panel::Paused) && menu.page == Page::Dev;
    let wanted = theme.terminal() && !clear && matches!(*panel, Panel::Paused | Panel::Picture | Panel::Person)
        || theme.terminal() && curtain.still_makes() && switches.on("all_programs");
    if wanted && !blurred {
        // Sharp only a hand's breadth before the eye, where nothing is: everything else as soft as is allowed.
        commands.entity(eye).insert(DepthOfField { mode: DepthOfFieldMode::Gaussian, focal_distance: 0.1, aperture_f_stops: 0.02, max_circle_of_confusion_diameter: 30.0, ..default() });
    } else if !wanted && blurred {
        commands.entity(eye).remove::<DepthOfField>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Note 163: whichever page is open, and whatever it holds, the frame, its two edges and the foot line stand where they stood.
    #[test]
    fn nothing_skips_from_page_to_page() {
        use bevy::ui::{ComputedNode, UiGlobalTransform};

        for ((wide, high), dots) in [(1280, 720), (2560, 1440), (3840, 2160), (1280, 800), (730, 1386)].into_iter().flat_map(|w| [1.0, 1.5].map(|d| (w, d))) {
            let mut app = super::super::super::look::laid_out((wide, high), dots, Panel::Paused);
            app.insert_resource(Menu { person: true, dev: true, terminal: true, ..default() }).add_systems(Update, fit);
            app.world_mut().run_system_cached(|mut commands: Commands, mut pictures: ResMut<Assets<Image>>| setup(&mut commands, &mut pictures)).unwrap();
            let mut first: Option<(Page, Vec<Vec2>)> = None;
            for page in PAGES.map(|p| p.0) {
                let mut menu = app.world_mut().resource_mut::<Menu>();
                menu.turn_to(page);
                if page == Page::Dev {
                    menu.items = (0..60).map(|at| Item::Tool { at, name: "one".into(), what: "what it is".into(), says: None, bar: None }).collect();
                }
                let items = menu.items.clone();
                app.world_mut()
                    .run_system_cached_with(
                        |items: In<Vec<Item>>, mut commands: Commands, pane: Single<Entity, With<Pane>>| {
                            commands.entity(*pane).despawn_children();
                            items.iter().enumerate().for_each(|(i, item)| row(&mut commands, *pane, i, item));
                        },
                        items,
                    )
                    .unwrap();
                (0..3).for_each(|_| app.update());
                let world = app.world_mut();
                let corners = |node: &ComputedNode, at: &UiGlobalTransform| [at.translation - node.size / 2.0, at.translation + node.size / 2.0];
                let frame = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<super::super::super::look::Frame>>().single(world).map(|(n, at)| corners(n, at)).unwrap();
                let left = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Left>>().single(world).map(|(n, at)| corners(n, at)).unwrap();
                let main = world.query_filtered::<&ChildOf, With<Main>>().single(world).unwrap().parent();
                let main = corners(world.get(main).unwrap(), world.get(main).unwrap());
                // The lowest edge of what stands under the page, and the right edge of what reaches furthest.
                let sides: Vec<_> = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Side>>().iter(world).filter(|(n, _)| n.size.x > 0.0).map(|(n, at)| corners(n, at)).collect();
                let low = sides.iter().map(|s| s[1].y).fold(0.0, f32::max);
                let right = sides.iter().map(|s| s[1].x).chain([main[1].x]).fold(0.0, f32::max);
                let case = format!("{page:?} {wide}x{high} at {dots}");
                let size = Vec2::new(wide as f32, high as f32);
                assert!(frame[0].min_element() >= 0.0 && frame[1].cmple(size + 0.5).all(), "{case}: {frame:?} is larger than the window");
                assert!((left[0] - frame[0]).abs().max_element() < 1.1 && (right - frame[1].x).abs() < 1.1 && (low - frame[1].y).abs() < 1.1, "{case}: {left:?}, to {right} and {low}, does not fill {frame:?}");
                let now = vec![frame[0], frame[1], main[0], Vec2::new(0.0, main[1].y)];
                let (was, before) = first.get_or_insert_with(|| (page, now.clone()));
                assert!(before.iter().zip(&now).all(|(a, b)| (*a - *b).abs().max_element() < 0.01), "{case}: {now:?}, and on {was:?} it was {before:?}");
            }
        }
    }

    #[test]
    fn a_name_and_its_key_stand_apart() {
        assert_eq!(name_and_key("Game Console (T)"), ("Game Console", "T"));
        assert_eq!(name_and_key("Resume"), ("Resume", ""));
        assert_eq!((label("Full Screen (F11)", true), label("Resume", false)), ("❯ Full Screen".into(), "  Resume".into()));
    }

    /// Note 116 again: beside the list of the Dev page stands what a line is, and nothing there moves, however much there is to say.
    #[test]
    fn what_stands_beside_the_list_stays_as_it_is() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::ui::{ComputedNode, UiGlobalTransform};

        let file: serde_json::Map<String, serde_json::Value> = serde_json::from_str(include_str!("../../../../assets/switches.json")).unwrap();
        let mut says: Vec<String> = file.values().filter_map(|s| s["what"].as_str()).map(str::to_owned).collect();
        assert!(says.len() > 20);
        says.extend(crate::ui::desktop::movement::longest());
        says.extend(crate::ui::desktop::ships::longest());
        says.extend(["".into(), "Enter or a click opens it.".into()]);
        for ((wide, high), dots) in [(730, 1386), (1280, 689), (1920, 1080), (2560, 1440)].into_iter().flat_map(|w| [0.8, 1.0, 1.5].map(|d| (w, d))) {
            let mut app = super::super::super::look::laid_out((wide, high), dots, Panel::Paused);
            app
                .world_mut()
                .run_system_once(|mut commands: Commands, mut pictures: ResMut<Assets<Image>>| setup(&mut commands, &mut pictures))
                .unwrap();
            let world = app.world_mut();
            for (side, mut node) in world.query::<(&Side, &mut Node)>().iter_mut(world) {
                node.display = if side.0.contains(&Page::Dev) { Display::Flex } else { Display::None };
            }
            // The lines: every switch by its name, and what else is long, with a number, a word or a bar beside it.
            let pane = world.query_filtered::<Entity, With<Pane>>().single(world).unwrap();
            let outer = world.query_filtered::<&ChildOf, With<Main>>().single(world).unwrap().parent();
            (world.get_mut::<Node>(outer).unwrap().width, world.get_mut::<Node>(outer).unwrap().height) = (px(650), px(500));
            let names = file.keys().map(String::as_str).chain(["Fly to where the ship was left the last time", "A_name_without_any_place_to_break_it_that_is_far_too_long_for_a_line"]);
            let items: Vec<(Item, &str)> = names
                .flat_map(|n| [(None, "on, with a new start"), (Some(0.5), "-1234.5678 m/s"), (Some(1.0), "a_value_as_long_as_no_value_should_ever_be")].map(|(bar, says)| (Item::Tool { at: 0, name: n.into(), what: String::new(), says: Some(says.into()), bar }, says)))
                .chain([(Item::Part { at: 0, name: "New in This Version".into(), open: true, search: String::new() }, "with \"something somebody typed for a long while\"")])
                .collect();
            world.run_system_once_with(|items: In<Vec<Item>>, mut commands: Commands, pane: Single<Entity, With<Pane>>| items.iter().enumerate().for_each(|(i, item)| row(&mut commands, *pane, i, item)), items.iter().map(|i| i.0.clone()).collect::<Vec<_>>()).unwrap();
            assert!(world.get::<Children>(pane).is_some());
            for (at, mut text) in world.query::<(&Label, &mut Text)>().iter_mut(world) {
                text.0 = match &items[at.0].0 {
                    Item::Tool { name, .. } | Item::Part { name, .. } => label(name, true),
                    _ => unreachable!(),
                };
            }
            for (at, mut text) in world.query::<(&Value, &mut Text)>().iter_mut(world) {
                text.0 = items[at.0].1.into();
            }
            (0..3).for_each(|_| app.update());
            let mut first: Option<Vec<(Vec2, Vec2)>> = None;
            for what in &says {
                let world = app.world_mut();
                for (fact, mut text) in world.query::<(&Fact, &mut Text)>().iter_mut(world) {
                    match fact {
                        Fact::What => text.0.clone_from(what),
                        Fact::Tool => text.0 = what.chars().take(60).collect(),
                        _ => {}
                    }
                }
                (0..2).for_each(|_| app.update());
                let world = app.world_mut();
                let now: Vec<_> = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Side>>().iter(world).map(|(n, at)| (n.size, at.translation)).collect();
                let was = first.get_or_insert_with(|| now.clone());
                assert!(was.iter().zip(&now).all(|(a, b)| (a.0 - b.0).abs().max_element() < 0.01 && (a.1 - b.1).abs().max_element() < 0.01), "{wide}x{high}: {was:?} and {now:?} at: {what}");
                let (_, room, words) = world.query::<(&Fact, &ComputedNode, &bevy::text::TextLayoutInfo)>().iter(world).find(|(f, ..)| matches!(f, Fact::What)).unwrap();
                assert!(words.size.y <= room.size.y + 0.5, "{wide}x{high}: words {} high in {}: {what}", words.size.y, room.size.y);
                let out = super::super::super::look::spilled(world);
                assert!(out.is_empty(), "{wide}x{high} at {dots}: {out:#?}");
            }
        }
    }

    #[test]
    fn the_drawing_of_speeds_is_always_as_large() {
        for paces in [vec![], vec![98.0; 7], vec![30.0; BACK]] {
            let drawn = spark(&paces);
            assert_eq!(drawn.lines().count(), HIGH);
            assert!(drawn.lines().all(|l| l.chars().count() == BACK));
        }
        // Half of sixty is half as high.
        assert_eq!(spark(&[30.0; BACK]).matches('█').count(), BACK * 2);
    }

    #[test]
    fn the_mouse_reaches_every_step_of_a_bar() {
        let steps: Vec<usize> = (0..=100).map(|i| step_at(4, i as f32 / 100.0)).collect();
        assert_eq!((steps[0], steps[30], steps[60], steps[100]), (0, 1, 2, 3));
        assert_eq!((lit(0.0), lit(0.5), lit(2.0)), (0, 10, 20));
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(fit).initialize(&mut world);
        _ = IntoSystem::into_system(paint).initialize(&mut world);
        _ = IntoSystem::into_system(blur).initialize(&mut world);
        _ = IntoSystem::into_system(super::super::paint).initialize(&mut world);
    }
}
