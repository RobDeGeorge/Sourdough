//! The menu (Esc): lines and letters only. Number keys turn the page, arrows go from
//! line to line and move what can be moved, Enter does it; the mouse can do all of that too.

pub mod tiles;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::text::LineHeight;
use bevy::ui::{UiGlobalTransform, UiSystems};
use bevy::window::PrimaryWindow;
use std::collections::BTreeMap;

use super::keep::{Heading, Kept};
use super::look::{Act, Theme, ink, next_theme, rim, gold, muted, glass, pearl, bold, font, held, words};
use super::place::{compass, whereabouts};
use super::{Panel, sky};
use crate::graphics::CHOICES;
use crate::messages::{Click, ToGame, ToUi, ui_sound};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
    Graphics,
    Keys,
    Board,
    Notes,
    /// What we work with: `dev.rs`.
    Dev,
}

impl Page {
    /// By the name on its tab.
    pub fn named(name: &str) -> Option<Self> {
        let name = name.split(':').next().unwrap_or_default();
        PAGES.iter().find(|p| p.1 == name).map(|p| p.0)
    }
}

const PAGES: [(Page, &str); 7] = [(Page::Main, "menu"), (Page::Settings, "settings"), (Page::Graphics, "graphics"), (Page::Keys, "keys"), (Page::Board, "board"), (Page::Notes, "notes"), (Page::Dev, "dev")];

const KEYS: [(&str, &str); 32] = [
    ("W A S D", "Move"),
    ("Space", "Jump (up, when flying)"),
    ("F, or L", "The lamp you wear, or the ship's when aboard. Carrying something, F throws it"),
    ("X", "Throw a stone (flat and fast skips it)"),
    ("G", "Pick up / put down"),
    ("[ ]", "An hour back, an hour on"),
    ("Shift", "Run: hold it, or tap it and run on"),
    ("Ctrl", "Crouch, and up again"),
    ("Mouse", "Look around; the arrow keys do too"),
    ("E", "Use: doors, lamps, seats, oars, the ship's ladder"),
    ("Tab, or I", "Your bag"),
    ("Caps Lock", "Walk, or fly about"),
    ("H", "Show or hide the map and the card"),
    ("J", "See the world by its sounds, and as it is again"),
    ("P", "Show or hide the compass and coordinates"),
    ("Enter", "Talk to Claude, and see what it is doing"),
    ("T", "Console: type help for the commands"),
    ("N", "Leave a note here for whoever is building the world"),
    ("B", "The board: what is being worked on"),
    ("M", "Build mode: place, move, turn and take away things. M again leaves it"),
    ("Backspace", "Back to where you arrived"),
    ("E, then Space", "At the ship's ladder: climb aboard and take off"),
    ("W A S D", "Aboard: ahead, back, and steer. The mouse steers too"),
    ("Space, Q", "Aboard: up and down. Low over flat ground Q lands her"),
    ("V", "On foot: see yourself from behind, from the front, or not at all"),
    ("V", "Aboard: see her from outside, or from the seat"),
    ("C", "Bookmark this view"),
    ("Esc", "This menu"),
    ("1 to 7", "In the menu: its pages"),
    ("F1", "The page dev: layers, time, weather, places, switches"),
    ("F11", "Full screen, or a window"),
    ("F10", "Leave the game, whatever is open"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Knob {
    Sensitivity,
    Fov,
    Sways,
    Volume,
    Sea,
    Hour,
}

impl Knob {
    /// Least, most, and one step.
    fn range(self) -> (f32, f32, f32) {
        match self {
            Self::Sensitivity => (0.3, 2.5, 0.1),
            Self::Fov => (48.0, 88.0, 2.0),
            Self::Sways => (0.0, 100.0, 10.0),
            Self::Volume => (0.0, 100.0, 5.0),
            Self::Sea => (0.0, 200.0, 10.0),
            Self::Hour => (0.0, 23.75, 0.25),
        }
    }

    fn on_a_step(self, value: f32) -> f32 {
        let (least, most, step) = self.range();
        (least + ((value - least) / step).round() * step).clamp(least, most)
    }

    fn words(self, value: f32) -> String {
        match self {
            Self::Sensitivity => format!("{value:.1}x"),
            Self::Fov => format!("{value:.0}°"),
            Self::Sways | Self::Volume | Self::Sea => format!("{value:.0}%"),
            Self::Hour => clock(value),
        }
    }
}

pub fn clock(hour: f32) -> String {
    let quarters = (hour * 4.0).floor() as i32;
    format!("{:02}:{:02}", quarters / 4, quarters % 4 * 15)
}

const DAYS: [(f32, &str); 5] = [(0.0, "Time stands still"), (12.0, "12 minutes"), (48.0, "48 minutes"), (180.0, "3 hours"), (1440.0, "A real day")];

pub fn day_words(minutes: f32) -> String {
    DAYS.iter().find(|(m, _)| *m == minutes).map_or_else(|| format!("{minutes} minutes"), |(_, words)| words.to_string())
}

/// The next length of a day in the list, whatever it was before.
pub fn next_day(minutes: f32, on: bool) -> f32 {
    let mut lengths = DAYS.iter().map(|(m, _)| *m);
    if on { lengths.find(|m| *m > minutes).unwrap_or(DAYS[0].0) } else { lengths.rev().find(|m| *m < minutes).unwrap_or(DAYS[4].0) }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Do(Act, &'static str),
    Travel { area: String, name: String },
    Slide(Knob, &'static str),
    Day,
    Mode,
    Dot,
    Hints,
    Chart,
    ChartNotes,
    Compass,
    Fps,
    FullScreen,
    Sounds,
    Flashes,
    /// Which colours: only with the terminal look.
    Theme,
    Level,
    /// One of `CHOICES`.
    Graphic(usize),
    /// A part of the page "dev", and a line of the one that is open.
    Part { at: usize, name: String, open: bool, search: String },
    Tool { at: usize, name: String, what: String, says: Option<String>, bar: Option<f32> },
}

/// The areas there are, and what they are called.
pub fn areas() -> BTreeMap<String, String> {
    serde_json::from_str(include_str!("../../../assets/areas/index.json")).unwrap_or_default()
}

/// What an area is called.
pub fn title(area: &str) -> String {
    areas().remove(area).unwrap_or_else(|| area.replace('_', " "))
}

fn items(page: Page) -> Vec<Item> {
    match page {
        Page::Main => {
            let mut items = vec![
                Item::Do(Act::Resume, "Resume"),
                Item::Do(Act::Bookmark, "Bookmark This View (C)"),
                Item::Do(Act::BackToStart, "Return to Where You Arrived"),
                Item::Do(Act::OpenClaude, "Talk to Claude (Enter)"),
                Item::Do(Act::OpenConsole, "Game Console (T)"),
                Item::Do(Act::OpenNote, "Leave a Note Here (N)"),
            ];
            // With a single one there is nowhere to go.
            items.extend(Some(areas()).filter(|a| a.len() > 1).into_iter().flatten().map(|(area, name)| Item::Travel { area, name }));
            items.push(Item::Do(Act::Quit, "Leave the Game (F10)"));
            items
        }
        Page::Settings => vec![
            Item::Slide(Knob::Sensitivity, "Mouse Sensitivity"),
            Item::Slide(Knob::Fov, "Field of View"),
            Item::Slide(Knob::Sways, "Camera Movement"),
            Item::Slide(Knob::Volume, "Sound"),
            Item::Slide(Knob::Sea, "Sea"),
            Item::Slide(Knob::Hour, "Time of Day"),
            Item::Day,
            Item::Mode,
            Item::Dot,
            Item::Hints,
            Item::Chart,
            Item::ChartNotes,
            Item::Compass,
            Item::Fps,
            Item::FullScreen,
            Item::Sounds,
            Item::Flashes,
        ],
        Page::Graphics => std::iter::once(Item::Level).chain((0..CHOICES.len()).filter(|i| CHOICES[*i].ready).map(Item::Graphic)).collect(),
        Page::Keys | Page::Board | Page::Notes | Page::Dev => vec![],
    }
}

/// How many letters a bar is long, without its brackets.
const BAR: usize = 36;

fn bar(knob: Knob, value: f32) -> (String, String) {
    let (least, most, _) = knob.range();
    let full = (((value - least) / (most - least)).clamp(0.0, 1.0) * BAR as f32).round() as usize;
    (format!("[{}", "#".repeat(full)), "-".repeat(BAR - full))
}

/// Where along the bar the mouse is, 0 to 1 of the whole with its brackets, as a value.
fn at_bar(knob: Knob, along: f32) -> f32 {
    let (least, most, _) = knob.range();
    let part = ((along * (BAR + 2) as f32 - 1.0) / BAR as f32).clamp(0.0, 1.0);
    knob.on_a_step(least + part * (most - least))
}

/// The same on a bar of blocks, which has no brackets.
fn along_blocks(knob: Knob, along: f32) -> f32 {
    let (least, most, _) = knob.range();
    knob.on_a_step(least + along.clamp(0.0, 1.0) * (most - least))
}

#[derive(Resource)]
pub struct Menu {
    pub page: Page,
    row: usize,
    items: Vec<Item>,
    mode: &'static str,
    here: String,
    /// The bar the mouse holds.
    held: Option<usize>,
    /// Whether there is a character page.
    pub person: bool,
    /// Whether it wears the terminal look.
    terminal: bool,
    /// Whether there is a page "dev".
    pub dev: bool,
}

impl Default for Menu {
    fn default() -> Self {
        Self { page: Page::Main, row: 0, items: items(Page::Main), mode: "Walk", here: String::new(), held: None, person: false, terminal: false, dev: false }
    }
}

impl Menu {
    pub fn turn_to(&mut self, page: Page) {
        (self.page, self.row, self.items, self.held) = (page, 0, items(page), None);
        if page == Page::Main && self.person {
            self.items.insert(3, Item::Do(Act::OpenPerson, "Who You Are"));
        }
        // On the first page too, right under "Resume" (the owner's note 86).
        if self.terminal && matches!(page, Page::Main | Page::Settings) {
            self.items.insert(usize::from(page == Page::Main), Item::Theme);
        }
    }
}

impl Menu {
    /// The lines of the page "dev" as they are now.
    pub fn put(&mut self, items: Vec<Item>) {
        if self.items != items {
            self.items = items;
            self.row = self.row.min(self.items.len().saturating_sub(1));
        }
    }
}

/// When the lines of the page are made.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fills;

#[derive(Component)]
pub struct Card;
#[derive(Component)]
struct Tab(Page);
#[derive(Component)]
pub struct Pane;
#[derive(Component)]
struct Row(usize);
#[derive(Component)]
struct Label(usize);
#[derive(Component)]
struct Bar(usize);
#[derive(Component)]
struct BarRest(usize);
#[derive(Component)]
struct Value(usize);
/// What a line of the page "graphics" costs.
#[derive(Component)]
struct Costs(usize);
/// How fast it is now, and what "by itself" comes to.
#[derive(Component)]
struct Speed;
#[derive(Component)]
struct Here;

/// Moves with the wheel when the mouse is over it.
#[derive(Component)]
pub struct Scrolls;

/// The thin bar beside a page that is longer than its frame.
#[derive(Component)]
pub struct ScrollBar;

/// To be put beside the `Scrolls`, in the same frame.
pub fn scroll_bar() -> impl Bundle {
    let node = Node { position_type: PositionType::Absolute, right: px(3), width: px(5), ..default() };
    (ScrollBar, Visibility::Hidden, BackgroundColor(rim()), node)
}

/// Where the bar begins and how long it is, in a frame so high; nothing if all can be seen.
fn thumb(high: f32, all: f32, at: f32) -> Option<(f32, f32)> {
    (all > high + 1.0 && high > 0.0).then(|| {
        let long = (high * high / all).max(24.0).min(high);
        ((high - long) * (at / (all - high)).clamp(0.0, 1.0), long)
    })
}

fn show_bars(
    panes: Query<(&ScrollPosition, &ComputedNode, &UiGlobalTransform, &ChildOf), With<Scrolls>>,
    frames: Query<(&ComputedNode, &UiGlobalTransform, &Children)>,
    mut bars: Query<(&mut Node, &mut Visibility), With<ScrollBar>>,
) {
    for (scroll, node, place, frame) in &panes {
        let Ok((outer, outer_place, beside)) = frames.get(frame.parent()) else { continue };
        let scale = node.inverse_scale_factor;
        let top = (place.translation.y - node.size.y / 2.0 - outer_place.translation.y + outer.size.y / 2.0 - outer.border.min_inset.y) * scale;
        let shown = thumb(node.size.y * scale, node.content_size.y * scale, scroll.0.y);
        let mut beside = bars.iter_many_mut(beside);
        while let Some(one) = beside.fetch_next() {
            // Whatever else stands in the frame is no bar.
            let Ok((mut bar, mut seen)) = one else { continue };
            seen.set_if_neq(if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            if let Some((from, long)) = shown {
                let (top, height) = (px((top + from).round()), px(long.round()));
                if bar.top != top || bar.height != height {
                    (bar.top, bar.height) = (top, height);
                }
            }
        }
    }
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .init_resource::<tiles::Paces>()
            .add_systems(Startup, setup)
            .add_systems(Update, ((rebuild, tiles::fit, tiles::paint).chain().in_set(super::Pages).after(paint), tiles::remember, tiles::blur.in_set(super::Pages)))
            .add_systems(Update, (hear, sky::name, keys.before(super::press_keys), (fill, paint).chain().in_set(Fills).in_set(super::Pages), speed.in_set(super::Pages), allowed.before(super::press_keys)))
            .add_systems(PostUpdate, follow.in_set(super::Pages).after(UiSystems::PostLayout).before(show_bars))
            .add_systems(PostUpdate, (mouse.in_set(super::Pages), wheel, (show_bars, heard).chain().in_set(super::Pages)).chain().after(UiSystems::PostLayout));
    }
}

fn allowed(switches: Res<crate::switches::Switches>, mut menu: ResMut<Menu>) {
    if menu.dev != switches.on("dev_page") {
        menu.dev = !menu.dev;
    }
}

/// The chosen line stays in sight on a page that is longer than its frame.
fn follow(menu: Res<Menu>, rows: Query<(&Row, &ComputedNode, &UiGlobalTransform)>, pane: Single<(&mut ScrollPosition, &ComputedNode, &UiGlobalTransform), With<Pane>>, mut was: Local<Option<(Page, usize)>>) {
    let now = Some((menu.page, menu.row));
    if *was == now || menu.items.is_empty() {
        return;
    }
    let (mut scroll, node, place) = pane.into_inner();
    let Some((_, row, at)) = rows.iter().find(|(row, node, _)| row.0 == menu.row && !node.is_empty()) else { return };
    *was = now;
    let off = at.translation.y - place.translation.y;
    let (above, below) = (off - row.size.y / 2.0 + node.size.y / 2.0, off + row.size.y / 2.0 - node.size.y / 2.0);
    let by = if above < 0.0 { above } else { below.max(0.0) };
    if by != 0.0 {
        scroll.0.y = (scroll.0.y + by * node.inverse_scale_factor).max(0.0);
    }
}

/// The other look has other parts: the menu is made anew when the look changes, not when only its colours do.
fn rebuild(mut commands: Commands, theme: Res<Theme>, mut menu: ResMut<Menu>, mut pictures: ResMut<Assets<Image>>, cards: Query<Entity, With<Card>>) {
    if menu.terminal == theme.terminal() {
        return;
    }
    menu.terminal = theme.terminal();
    let page = menu.page;
    menu.turn_to(page);
    cards.iter().for_each(|card| commands.entity(card).despawn());
    if menu.terminal {
        tiles::setup(&mut commands, &mut pictures);
    } else {
        setup(commands, pictures);
    }
}

fn setup(mut commands: Commands, mut pictures: ResMut<Assets<Image>>) {
    let veil = commands
        .spawn((
            Card,
            super::look::Sheet { always: false },
            Visibility::Hidden,
            GlobalZIndex(42),
            BackgroundColor(Color::srgba(0.024, 0.020, 0.027, 0.55)),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        ))
        .id();
    let card = commands
        .spawn((
            ChildOf(veil),
            BackgroundColor(glass()),
            BorderColor::from(gold()),
            Node { width: px(sky::WIDE + 2.0), max_width: percent(96), height: px(680), max_height: percent(94), border: UiRect::all(px(1)), flex_direction: FlexDirection::Column, ..default() },
        ))
        .id();
    let line = |edge: UiRect| Node { border: edge, flex_shrink: 0.0, ..default() };
    let head = commands
        .spawn((ChildOf(card), BorderColor::from(rim()), Node { height: px(sky::HIGH), overflow: Overflow::clip(), ..line(UiRect::bottom(px(1))) }))
        .id();
    sky::spawn(&mut commands, head, &mut pictures);
    let tabs = commands.spawn((ChildOf(card), BorderColor::from(rim()), Node { flex_wrap: FlexWrap::Wrap, ..line(UiRect::bottom(px(1))) })).id();
    for (page, name) in PAGES {
        commands.spawn((
            ChildOf(tabs),
            Tab(page),
            BorderColor::from(rim()),
            BackgroundColor(Color::NONE),
            Node { padding: UiRect::axes(px(16), px(9)), ..line(UiRect::right(px(1))) },
            children![(Text::new(name), font(14.0), TextColor(muted()))],
        ));
    }
    commands.spawn((
        ChildOf(card),
        Pane,
        Scrolls,
        Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), padding: UiRect::axes(px(20), px(16)), flex_direction: FlexDirection::Column, ..default() },
    ));
    commands.spawn((ChildOf(card), scroll_bar()));
    commands.spawn((
        ChildOf(card),
        BorderColor::from(rim()),
        // In a narrow window the one goes under the other.
        Node { justify_content: JustifyContent::SpaceBetween, flex_wrap: FlexWrap::Wrap, column_gap: px(20), row_gap: px(4), padding: UiRect::axes(px(20), px(9)), ..line(UiRect::top(px(1))) },
        children![(Here, Text::new(""), font(12.0), TextColor(muted()), TextLayout::no_wrap()), (Text::new("1-7 pages · arrows move · Esc resumes"), font(12.0), TextColor(muted()), TextLayout::no_wrap())],
    ));
}

fn hear(mut events: MessageReader<ToUi>, mut menu: ResMut<Menu>, mut turn: Local<f32>) {
    for event in events.read() {
        match event {
            ToUi::Facing { turn: now } => *turn = *now,
            ToUi::Hud { mode, pos, feet, .. } => {
                let here = format!("{}  {}", compass(*turn), whereabouts(*pos, *feet));
                if menu.mode != *mode || menu.here != here {
                    (menu.mode, menu.here) = (mode, here);
                }
            }
            _ => {}
        }
    }
}

/// Everything a line can do, for keys and mouse alike.
fn use_item(item: &Item, step: f32, kept: &mut Kept, heading: &mut Heading, now: f32, acts: &mut MessageWriter<Act>, game: &mut MessageWriter<ToGame>) {
    match item {
        Item::Do(act, _) => {
            acts.write(*act);
        }
        Item::Travel { area, .. } => {
            game.write(ToGame::Travel { area: area.clone(), spawn: None });
            acts.write(Act::Resume);
        }
        Item::Slide(knob, _) => {
            let to = value(*knob, kept, heading, now) + step * knob.range().2;
            slide(*knob, knob.on_a_step(to), kept, heading, now, game);
        }
        Item::Day => {
            let minutes = next_day(kept.minutes, step >= 0.0);
            kept.last(minutes);
            game.write(ToGame::Clock { hour: None, minutes: Some(kept.minutes), day: None });
        }
        Item::Mode => {
            game.write(ToGame::ToggleMode);
        }
        Item::Dot => kept.dot = !kept.dot,
        Item::Hints => kept.hints = !kept.hints,
        Item::Chart => kept.chart = !kept.chart,
        Item::ChartNotes => kept.chart_notes = !kept.chart_notes,
        Item::Compass => kept.compass = !kept.compass,
        Item::Fps => kept.fps = !kept.fps,
        Item::FullScreen => kept.full_screen = !kept.full_screen,
        Item::Sounds => kept.menu_sounds = !kept.menu_sounds,
        Item::Flashes => {
            kept.flashes = !kept.flashes;
            game.write(ToGame::Flashes { soft: !kept.flashes });
        }
        Item::Theme => kept.theme = next_theme(&kept.theme, step >= 0.0).into(),
        Item::Level => kept.graphics.turn(step >= 0.0),
        Item::Graphic(i) => kept.graphics.step(&CHOICES[*i], step >= 0.0),
        Item::Part { at, .. } => _ = acts.write(Act::DevPart(*at)),
        Item::Tool { at, .. } => _ = acts.write(Act::Dev(*at, step as i32)),
    }
}

/// What can be heard to change in the open menu: page, line, the slider of that line, the mode, and all that is kept.
#[derive(Clone, PartialEq)]
struct Shown {
    page: Page,
    row: usize,
    slider: Option<(Knob, f32)>,
    /// Nothing happens here by pressing left or right.
    stiff: bool,
    mode: &'static str,
    kept: Kept,
}

impl Shown {
    fn of(menu: &Menu, kept: &Kept, heading: &Heading, now: f32) -> Self {
        let item = menu.items.get(menu.row);
        let slider = match item {
            Some(Item::Slide(knob, _)) => Some((*knob, value(*knob, kept, heading, now))),
            _ => None,
        };
        // These go on by themselves, whether or not somebody is at the menu.
        let kept = Kept { hour: 0.0, day: 0, heard: 0, lamps: default(), ..kept.clone() };
        Self { page: menu.page, row: menu.row, slider, stiff: matches!(item, Some(Item::Do(..) | Item::Travel { .. })), mode: menu.mode, kept }
    }

    /// What one hears as it becomes `to`; `side`: left or right was pressed.
    fn heard(&self, to: &Self, side: bool) -> Option<Click> {
        if self.page != to.page {
            return Some(if to.page == Page::Main { Click::Back } else { Click::Choose });
        }
        if self.row != to.row {
            return Some(Click::Hover);
        }
        if let (Some((knob, was)), Some((_, now))) = (self.slider, to.slider) {
            let (least, most, _) = knob.range();
            // The hour goes on by itself: so little is no hand on the slider.
            let moved = if knob == Knob::Hour { (now - was).abs() > 0.04 } else { now != was };
            return if moved { Some(Click::Slide((now - least) / (most - least))) } else { side.then_some(Click::No) };
        }
        if self.kept != to.kept || self.mode != to.mode {
            return Some(Click::Choose);
        }
        (side && to.stiff).then_some(Click::No)
    }
}

/// What the menu sounds like: told by what has changed in it, so keys and mouse are heard alike (note 113).
fn heard(
    panel: Res<Panel>,
    menu: Res<Menu>,
    kept: Res<Kept>,
    heading: Res<Heading>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut was: Local<Option<Shown>>,
    mut open: Local<Option<bool>>,
    mut ui: MessageWriter<ToUi>,
) {
    let now_open = matches!(*panel, Panel::Paused);
    // The menu may be open before the game is there: that is not heard.
    if open.replace(now_open).is_some_and(|before| before != now_open) {
        // Shut for another page or the console is a choice, else it is the way back.
        ui.write(ui_sound(match &*panel {
            Panel::Paused => Click::Open,
            Panel::None => Click::Shut,
            _ => Click::Choose,
        }));
        if matches!(*panel, Panel::None) {
            ui.write(ui_sound(Click::Back));
        }
    }
    if !now_open {
        *was = None;
        return;
    }
    let now = Shown::of(&menu, &kept, &heading, time.elapsed_secs());
    let side = keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowRight]);
    if let Some(kind) = was.as_ref().and_then(|was| was.heard(&now, side)) {
        ui.write(ui_sound(kind));
    }
    *was = Some(now);
}

fn value(knob: Knob, kept: &Kept, heading: &Heading, now: f32) -> f32 {
    match knob {
        Knob::Sensitivity => kept.sensitivity,
        Knob::Fov => kept.fov,
        Knob::Sways => kept.sways,
        Knob::Volume => kept.volume,
        Knob::Sea => kept.sea,
        Knob::Hour => heading.or(kept.hour, now),
    }
}

fn slide(knob: Knob, to: f32, kept: &mut Kept, heading: &mut Heading, now: f32, game: &mut MessageWriter<ToGame>) {
    match knob {
        Knob::Sensitivity => kept.sensitivity = to,
        Knob::Fov => kept.fov = to,
        Knob::Sways => kept.sways = to,
        Knob::Volume => kept.volume = to,
        Knob::Sea => kept.sea = to,
        Knob::Hour => {
            game.write(heading.go_to(to, now));
            return;
        }
    }
    game.write(kept.settings());
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    panel: Res<Panel>,
    time: Res<Time<Real>>,
    mut menu: ResMut<Menu>,
    mut kept: ResMut<Kept>,
    mut heading: ResMut<Heading>,
    mut acts: MessageWriter<Act>,
    mut game: MessageWriter<ToGame>,
    mut pane: Single<&mut ScrollPosition, With<Pane>>,
    mut held_since: Local<f32>,
) {
    let numbers = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7];
    let number = numbers.iter().position(|k| keys.just_pressed(*k)).map(|i| PAGES[i].0).filter(|page| *page != Page::Dev || menu.dev);
    if !matches!(*panel, Panel::Paused) {
        // It opens on its first page, unless another is asked for or a picture lies over it.
        if matches!(*panel, Panel::None) && (menu.page != Page::Main || menu.row != 0) {
            menu.turn_to(Page::Main);
        }
        // A slow picture can bring the Esc that opens it and the number together.
        if let Some(page) = number.filter(|_| matches!(*panel, Panel::None) && keys.just_pressed(KeyCode::Escape)) {
            menu.turn_to(page);
        }
        return;
    }
    if let Some(page) = number {
        menu.turn_to(page);
    }
    let down = keys.just_pressed(KeyCode::ArrowDown) as i32 - keys.just_pressed(KeyCode::ArrowUp) as i32;
    if menu.items.is_empty() {
        let hold = keys.pressed(KeyCode::ArrowDown) as i32 - keys.pressed(KeyCode::ArrowUp) as i32;
        if hold != 0 {
            pane.0.y += hold as f32 * 500.0 * time.delta_secs();
        }
        return;
    }
    if down != 0 {
        menu.row = (menu.row as i32 + down).rem_euclid(menu.items.len() as i32) as usize;
    }
    let now = time.elapsed_secs();
    let mut step = keys.just_pressed(KeyCode::ArrowRight) as i32 - keys.just_pressed(KeyCode::ArrowLeft) as i32;
    if step != 0 {
        *held_since = now;
    } else if now - *held_since > 0.4 && matches!(menu.items[menu.row], Item::Slide(..) | Item::Tool { bar: Some(_), .. }) {
        // Held down: twenty steps a second.
        step = keys.pressed(KeyCode::ArrowRight) as i32 - keys.pressed(KeyCode::ArrowLeft) as i32;
        *held_since += if step != 0 { 0.05 } else { 0.0 };
    }
    let enter = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
    let item = menu.items[menu.row].clone();
    // Left and right only move what can be moved: they never leave the menu.
    let moves = !matches!(item, Item::Do(..) | Item::Travel { .. } | Item::Part { .. } | Item::Tool { says: None, .. });
    if (step != 0 && moves) || (enter && !matches!(item, Item::Slide(..))) {
        use_item(&item, step as f32, &mut kept, &mut heading, now, &mut acts, &mut game);
    }
}

fn mouse(
    panel: Res<Panel>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    button: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    mut menu: ResMut<Menu>,
    mut kept: ResMut<Kept>,
    mut heading: ResMut<Heading>,
    tabs: Query<(&Tab, &ComputedNode, &UiGlobalTransform)>,
    rows: Query<(&Row, &ComputedNode, &UiGlobalTransform)>,
    bars: Query<(&Bar, &ComputedNode, &UiGlobalTransform)>,
    pane: Single<(&ComputedNode, &UiGlobalTransform), With<Pane>>,
    mut acts: MessageWriter<Act>,
    mut game: MessageWriter<ToGame>,
    mut last: Local<Option<Vec2>>,
) {
    let at = window.and_then(|w| w.physical_cursor_position()).filter(|_| matches!(*panel, Panel::Paused));
    if !button.pressed(MouseButton::Left) || at.is_none() {
        menu.held = None;
    }
    let Some(at) = at else {
        *last = None;
        return;
    };
    // A mouse that lies still does not take the line from the arrow keys, nor from "Resume"
    // when the menu opens: it lies in the middle of the screen then.
    let moved = last.replace(at).is_some_and(|before| before != at);
    let click = button.just_pressed(MouseButton::Left);
    let now = time.elapsed_secs();
    if click && let Some((tab, ..)) = tabs.iter().filter(|t| t.0.0 != Page::Dev || menu.dev).find(|(_, node, place)| node.contains_point(**place, at)) {
        return menu.turn_to(tab.0);
    }
    if let Some(held) = menu.held {
        if let Some((_, node, place)) = bars.iter().find(|(bar, ..)| bar.0 == held)
            && let Some(point) = node.normalize_point(*place, at)
        {
            let along = point.x + 0.5;
            match menu.items[held] {
                Item::Slide(knob, _) => {
                    let to = if menu.terminal { along_blocks(knob, along) } else { at_bar(knob, along) };
                    if to != value(knob, &kept, &heading, now) {
                        slide(knob, to, &mut kept, &mut heading, now, &mut game);
                    }
                }
                Item::Graphic(i) => {
                    let to = tiles::step_at(CHOICES[i].steps.len(), along);
                    if CHOICES[i].steps[to].0 != kept.graphics.get(CHOICES[i].what) {
                        kept.graphics.put(&CHOICES[i], to);
                    }
                }
                Item::Tool { at, bar: Some(_), .. } => _ = acts.write(Act::DevTo(at, (along.clamp(0.0, 1.0) * 1000.0) as u16)),
                _ => {}
            }
        }
        return;
    }
    if !(moved || click || button.just_pressed(MouseButton::Right)) || !pane.0.contains_point(*pane.1, at) {
        return;
    }
    let Some(row) = rows.iter().find(|(_, node, place)| node.contains_point(**place, at)).map(|(row, ..)| row.0) else { return };
    // The rows of the last page, for the one picture until they are gone.
    let Some(item) = menu.items.get(row).cloned() else { return };
    if menu.row != row {
        menu.row = row;
    }
    if let Item::Tool { bar, .. } = &item
        && bar.is_none()
    {
        // The right button is what → is on the keys.
        let right = button.just_pressed(MouseButton::Right);
        if click || right {
            use_item(&item, f32::from(right), &mut kept, &mut heading, now, &mut acts, &mut game);
        }
        return;
    }
    let on_bar = bars.iter().any(|(bar, node, place)| bar.0 == row && node.contains_point(*place, at));
    if click && (matches!(item, Item::Slide(..) | Item::Tool { .. }) || on_bar) {
        menu.held = on_bar.then_some(row);
    } else if click {
        use_item(&item, 1.0, &mut kept, &mut heading, now, &mut acts, &mut game);
    }
}

pub fn wheel(
    mut turns: MessageReader<MouseWheel>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut panes: Query<(&mut ScrollPosition, &ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Scrolls>>,
) {
    let by: f32 = turns.read().map(|t| if t.unit == MouseScrollUnit::Line { t.y * 48.0 } else { t.y }).sum();
    let at = window.and_then(|w| w.physical_cursor_position());
    for (mut scroll, node, place, seen) in &mut panes {
        let most = ((node.content_size.y - node.size.y) * node.inverse_scale_factor).max(0.0);
        let over = seen.get() && at.is_some_and(|at| node.contains_point(*place, at));
        let to = (scroll.0.y - if over { by } else { 0.0 }).clamp(0.0, most);
        if to != scroll.0.y {
            scroll.0.y = to;
        }
    }
}

/// The lines of the page that is open.
fn fill(mut commands: Commands, menu: Res<Menu>, mut pane: Single<(Entity, &mut ScrollPosition), With<Pane>>, mut shown: Local<Option<(Page, usize, Entity, usize)>>) {
    let now = (menu.page, menu.items.len(), pane.0, menu.items.iter().filter(|i| matches!(i, Item::Tool { bar: Some(_), .. })).count());
    if shown.replace(now) == Some(now) {
        return;
    }
    let into = pane.0;
    pane.1.0 = Vec2::ZERO;
    commands.entity(into).despawn_children();
    let wide = |width: f32| Node { width: px(width), flex_shrink: 0.0, ..default() };
    for (i, item) in menu.items.iter().enumerate() {
        if menu.terminal {
            tiles::row(&mut commands, into, i, item);
            continue;
        }
        let row = commands.spawn((ChildOf(into), Row(i), Node { padding: UiRect::vertical(px(5)), column_gap: px(12), flex_wrap: if matches!(item, Item::Slide(..)) { FlexWrap::Wrap } else { FlexWrap::NoWrap }, flex_shrink: 0.0, ..default() })).id();
        let graphic = menu.page == Page::Graphics;
        let setting = graphic || matches!(menu.page, Page::Settings | Page::Dev);
        commands.spawn((ChildOf(row), Label(i), words("", 14.0, pearl()), wide(if setting { 215.0 } else { 600.0 })));
        if matches!(item, Item::Slide(..)) {
            commands.spawn((
                ChildOf(row),
                Bar(i),
                // Never torn in two: where there is no room beside its name it goes below.
                (Text::new(""), font(14.0), TextColor(gold()), TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }),
                children![(BarRest(i), TextSpan::new(""), font(14.0), TextColor(gold().with_alpha(0.35))), (TextSpan::new("]"), font(14.0), TextColor(gold()))],
            ));
            commands.spawn((ChildOf(row), Node { flex_grow: 1.0, ..default() }));
        }
        if setting {
            commands.spawn((ChildOf(row), Value(i), held("", 14.0, gold(), Justify::Left, if graphic { wide(160.0) } else { Node { flex_shrink: 1.0, ..default() } })));
        }
        if graphic {
            commands.spawn((ChildOf(row), Costs(i), held("", 12.0, muted(), Justify::Left, Node { flex_grow: 1.0, flex_basis: px(0), ..default() })));
        }
    }
    if menu.page == Page::Graphics && !menu.terminal {
        commands.spawn((ChildOf(into), Speed, words("", 14.0, pearl()), Node { margin: UiRect::top(px(18)), flex_shrink: 0.0, ..default() }));
        commands.spawn((ChildOf(into), words("All but \"finer\" changes at once. Close the menu to see the world as it is then.", 12.0, muted()), Node { margin: UiRect::top(px(6)), flex_shrink: 0.0, ..default() }));
    }
    if matches!(menu.page, Page::Board | Page::Notes) {
        commands.spawn((ChildOf(into), words("Reading…", 13.0, muted())));
    }
    if menu.page == Page::Keys {
        for (key, does) in KEYS {
            let row = commands.spawn((ChildOf(into), Node { column_gap: px(14), margin: UiRect::bottom(px(5)), flex_shrink: 0.0, ..default() })).id();
            commands.spawn((ChildOf(row), Text::new(key), bold(14.0), TextColor(gold()), wide(125.0)));
            commands.spawn((ChildOf(row), words(does, 14.0, pearl()), Node { flex_shrink: 1.0, ..default() }));
        }
    }
}

fn paint(
    panel: Res<Panel>,
    menu: Res<Menu>,
    kept: Res<Kept>,
    heading: Res<Heading>,
    time: Res<Time<Real>>,
    mut card: Single<&mut Visibility, (With<Card>, Without<sky::Light>, Without<sky::Beam>)>,
    mut tabs: Query<(&Tab, &mut BackgroundColor, &Children)>,
    mut faces: Query<&mut TextFont>,
    mut texts: ParamSet<(
        Query<(&Label, &mut Text, &mut TextColor)>,
        Query<(&Bar, &mut Text)>,
        Query<(&BarRest, &mut TextSpan)>,
        Query<(&Value, &mut Text)>,
        Query<&mut TextColor>,
        Query<&mut Text, With<Here>>,
    )>,
    mut lights: Query<(&sky::Light, &mut Node, &mut Visibility), Without<sky::Beam>>,
    mut beam: Option<Single<&mut Visibility, With<sky::Beam>>>,
    mut drawn: Local<Option<f32>>,
) {
    let open = matches!(*panel, Panel::Paused);
    card.set_if_neq(if open { Visibility::Inherited } else { Visibility::Hidden });
    if !open {
        return;
    }
    let now = time.elapsed_secs();
    let hour = (value(Knob::Hour, &kept, &heading, now) * 4.0).floor() / 4.0;
    if drawn.replace(hour) != Some(hour) {
        // The drawing is only at the head of the old look.
        if let Some(beam) = beam.as_mut() {
            sky::turn(hour, &mut lights, beam);
        }
    }
    for (tab, mut ground, below) in &mut tabs {
        let on = tab.0 == menu.page;
        ground.set_if_neq(BackgroundColor(if on { gold() } else { Color::NONE }));
        for &letters in below {
            if let Ok(mut face) = faces.get_mut(letters) {
                let weight = if on { bold(14.0) } else { font(14.0) }.weight;
                if face.weight != weight {
                    face.weight = weight;
                }
            }
            if let Ok(mut color) = texts.p4().get_mut(letters) {
                color.set_if_neq(TextColor(if on { ink() } else { muted() }));
            }
        }
    }
    for mut text in &mut texts.p5() {
        text.set_if_neq(Text(menu.here.clone()));
    }
    let on = |yes: bool| if yes { "[x] on" } else { "[ ] off" }.to_string();
    for (label, mut text, mut color) in &mut texts.p0() {
        let Some(item) = menu.items.get(label.0) else { continue };
        let here = menu.row == label.0;
        let name = match item {
            Item::Do(_, name) if menu.terminal => tiles::label(name, here),
            Item::Do(_, name) => format!("{}{name}", if here { "> " } else { "  " }),
            Item::Travel { name, .. } => format!("{}Travel to {name}", if here { "> " } else { "  " }),
            Item::Slide(_, name) => name.to_string(),
            Item::Day => "A Day Lasts".into(),
            Item::Mode => "Camera Mode".into(),
            Item::Dot => "Center Dot".into(),
            Item::Hints => "Key Hints".into(),
            Item::Chart => "Map and Card (H)".into(),
            Item::ChartNotes => "Notes on the Map".into(),
            Item::Compass => "Compass and Place".into(),
            Item::Fps => "Frames a Second".into(),
            Item::FullScreen => "Full Screen (F11)".into(),
            Item::Sounds => "Menu Sounds".into(),
            Item::Flashes => "Lightning Flashes".into(),
            Item::Theme => "Theme".into(),
            Item::Level => "All of It".into(),
            Item::Graphic(i) => CHOICES[*i].name.into(),
            Item::Part { name, .. } => name.clone(),
            Item::Tool { name, .. } => format!("  {name}"),
        };
        let name = if menu.terminal && !matches!(item, Item::Do(..) | Item::Travel { .. }) { tiles::label(&name, here) } else { name };
        text.set_if_neq(Text(name));
        color.set_if_neq(TextColor(if here { gold() } else { pearl() }));
    }
    for (value_of, mut text) in &mut texts.p3() {
        let words = match menu.items.get(value_of.0) {
            Some(Item::Slide(knob, _)) => knob.words(value(*knob, &kept, &heading, now)),
            Some(Item::Day) => day_words(kept.minutes),
            Some(Item::Mode) => menu.mode.to_string(),
            Some(Item::Dot) => on(kept.dot),
            Some(Item::Hints) => on(kept.hints),
            Some(Item::Chart) => on(kept.chart),
            Some(Item::ChartNotes) => on(kept.chart_notes),
            Some(Item::Compass) => on(kept.compass),
            Some(Item::Fps) => on(kept.fps),
            Some(Item::FullScreen) => on(kept.full_screen),
            Some(Item::Sounds) => on(kept.menu_sounds),
            Some(Item::Flashes) => if kept.flashes { "full" } else { "soft" }.into(),
            Some(Item::Theme) => format!("< {} >", kept.theme),
            Some(Item::Level) => format!("< {} >", kept.graphics.level.name()),
            Some(Item::Graphic(i)) => kept.graphics.words(&CHOICES[*i]),
            Some(Item::Part { open, search, .. }) => match (open, search.as_str()) {
                (false, _) => "+".into(),
                (true, "") => "–".into(),
                (true, word) => format!("with \"{word}\""),
            },
            Some(Item::Tool { says, .. }) => says.clone().unwrap_or_default(),
            _ => continue,
        };
        text.set_if_neq(Text(words));
    }
    let bar_of = |i: usize| match menu.items.get(i) {
        Some(Item::Slide(knob, _)) => Some(bar(*knob, value(*knob, &kept, &heading, now))),
        _ => None,
    };
    for (at, mut text) in &mut texts.p1() {
        if let Some((full, _)) = bar_of(at.0) {
            text.set_if_neq(Text(full));
        }
    }
    for (at, mut text) in &mut texts.p2() {
        if let Some((_, rest)) = bar_of(at.0) {
            if text.0 != rest {
                text.0 = rest;
            }
        }
    }
}

fn speed(
    kept: Res<Kept>,
    menu: Res<Menu>,
    (pace, drawn, further, reach, ease): (Res<super::pace::Pace>, Res<super::finer::Drawn>, Res<crate::world::soft::Further>, Res<crate::world::lights::ShadowReach>, Res<crate::state::Ease>),
    mut costs: Query<(&Costs, &mut Text), Without<Speed>>,
    mut line: Query<&mut Text, With<Speed>>,
) {
    for (at, mut text) in &mut costs {
        text.set_if_neq(Text(match menu.items.get(at.0) {
            Some(Item::Level) => kept.graphics.about(pace.0),
            Some(Item::Graphic(i)) => CHOICES[*i].costs.into(),
            _ => continue,
        }));
    }
    for mut text in &mut line {
        let shade = reach.reaches(further.0, ease.0);
        text.set_if_neq(Text(format!("Now: {:.0} frames a second, sharpness {:.0}%, details {}, shadows {shade:.0} m", pace.0, drawn.0 * 100.0, if further.0 == 1.0 { "near by".into() } else { format!("{} times as far", further.0) })));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_tells_how_far_one_is() {
        assert_eq!(thumb(400.0, 400.0, 0.0), None);
        assert_eq!(thumb(400.0, 800.0, 0.0), Some((0.0, 200.0)));
        assert_eq!(thumb(400.0, 800.0, 400.0), Some((200.0, 200.0)));
        assert_eq!(thumb(100.0, 100_000.0, 99_900.0), Some((76.0, 24.0)));
    }

    #[test]
    fn a_bar_is_always_as_long() {
        for knob in [Knob::Sensitivity, Knob::Fov, Knob::Sways, Knob::Volume, Knob::Sea, Knob::Hour] {
            let (least, most, step) = knob.range();
            for value in [least, least + step, most, most + 9.0] {
                let (full, rest) = bar(knob, value);
                assert_eq!(full.len() + rest.len(), BAR + 1);
            }
            assert_eq!((at_bar(knob, 0.0), at_bar(knob, 1.0)), (least, most));
            // Where the mouse takes hold of the end of the bar, the value stays.
            let middle = knob.on_a_step((least + most) / 2.0);
            let end = (1.0 + (middle - least) / (most - least) * BAR as f32) / (BAR + 2) as f32;
            assert!((at_bar(knob, end) - middle).abs() < 0.01);
        }
    }

    #[test]
    fn hours_and_days_read_as_on_the_page() {
        assert_eq!((clock(19.0), clock(5.8), clock(23.99)), ("19:00".into(), "05:45".into(), "23:45".into()));
        assert_eq!((day_words(0.0), day_words(180.0), day_words(5.0)), ("Time stands still".into(), "3 hours".into(), "5 minutes".into()));
        assert_eq!((next_day(48.0, true), next_day(1440.0, true), next_day(5.0, false), next_day(0.0, false)), (180.0, 0.0, 0.0, 1440.0));
    }

    #[test]
    fn the_menu_is_heard_only_when_somebody_does_something() {
        let (mut menu, mut kept, heading) = (Menu::default(), Kept::default(), Heading::default());
        for page in [Page::Main, Page::Settings, Page::Graphics] {
            menu.turn_to(page);
            for row in 0..menu.items.len() {
                menu.row = row;
                let before = Shown::of(&menu, &kept, &heading, 0.0);
                // The clock goes on, a lamp goes out, Claude says something.
                kept.hour += 0.01;
                kept.day += 1;
                kept.heard += 1;
                kept.lamps.insert(format!("{page:?}{row}"), false);
                assert_eq!(before.heard(&Shown::of(&menu, &kept, &heading, 0.02), false), None, "{page:?} {row}");
            }
        }
        menu.turn_to(Page::Settings);
        let before = Shown::of(&menu, &kept, &heading, 0.0);
        kept.sensitivity = Knob::Sensitivity.range().1;
        assert_eq!(before.heard(&Shown::of(&menu, &kept, &heading, 0.0), true), Some(Click::Slide(1.0)));
        let before = Shown::of(&menu, &kept, &heading, 0.0);
        assert_eq!(before.heard(&before.clone(), true), Some(Click::No), "at its end");
        menu.row = menu.items.len() - 1;
        let line = Shown::of(&menu, &kept, &heading, 0.0);
        assert_eq!(before.heard(&line, false), Some(Click::Hover));
        kept.menu_sounds = false;
        assert_eq!(line.heard(&Shown::of(&menu, &kept, &heading, 0.0), false), Some(Click::Choose));
        menu.turn_to(Page::Main);
        assert_eq!(line.heard(&Shown::of(&menu, &kept, &heading, 0.0), false), Some(Click::Back));
    }

    #[test]
    fn there_is_always_a_way_out_on_the_first_page() {
        let items = items(Page::Main);
        assert_eq!(items.first(), Some(&Item::Do(Act::Resume, "Resume")));
        assert_eq!(items.last(), Some(&Item::Do(Act::Quit, "Leave the Game (F10)")));
        assert!(areas().contains_key("twinmoon_cove") && !areas().contains_key("workshop"));
        assert!(!items.iter().any(|i| matches!(i, Item::Travel { .. })), "there is one place, so nowhere to go");
    }

    /// Every page in both looks, with every choice there is: what is written stays in its box, whatever the window.
    #[test]
    fn no_page_lets_its_words_out() {
        let mut wrong = vec![];
        for theme in [Theme::Worn, Theme::Lantern] {
            for ((wide, high), dots) in [(730, 1386), (1280, 689), (1920, 1080), (2560, 1440)].into_iter().flat_map(|w| [0.8, 1.0, 1.5].map(|d| (w, d))) {
                let mut app = super::super::look::laid_out((wide, high), dots, Panel::Paused);
                app.insert_resource(theme)
                    .insert_resource(Menu { person: true, terminal: theme.terminal(), mode: "Walk", here: "NNW  -1234.5, 123.4, -1234.5".into(), ..default() })
                    .init_resource::<Kept>()
                    .init_resource::<Heading>()
                    .init_resource::<super::super::here::Here>()
                    .init_resource::<super::super::pace::Pace>()
                    .init_resource::<super::super::finer::Drawn>()
                    .init_resource::<tiles::Paces>()
                    .add_systems(Update, (fill, paint, tiles::fit, tiles::paint, costs_told).chain());
                match theme.terminal() {
                    true => _ = app.world_mut().run_system_cached(|mut commands: Commands, mut pictures: ResMut<Assets<Image>>| tiles::setup(&mut commands, &mut pictures)),
                    false => _ = app.world_mut().run_system_cached(setup),
                }
                for page in [Page::Main, Page::Settings, Page::Graphics, Page::Keys] {
                    app.world_mut().resource_mut::<Menu>().turn_to(page);
                    // One choice after the other on every line at once.
                    let steps = if page == Page::Graphics { CHOICES.iter().map(|c| c.steps.len()).max().unwrap() } else { 1 };
                    for step in 0..steps {
                        let world = app.world_mut();
                        for choice in &CHOICES {
                            world.resource_mut::<Kept>().graphics.put(choice, step.min(choice.steps.len() - 1));
                        }
                        let mut menu = world.resource_mut::<Menu>();
                        menu.row = step.min(menu.items.len().saturating_sub(1));
                        (0..3).for_each(|_| app.update());
                        let out = super::super::look::spilled(app.world_mut());
                        wrong.extend(out.into_iter().map(|o| format!("{theme:?} {page:?} {wide}x{high} at {dots}, step {step}: {o}")));
                    }
                }
            }
        }
        wrong.dedup_by_key(|w| w.split('"').nth(1).map(str::to_owned));
        assert!(wrong.is_empty(), "{} of them: {:#?}", wrong.len(), &wrong[..wrong.len().min(24)]);
    }

    /// `speed` without all that it asks of the world.
    fn costs_told(menu: Res<Menu>, mut costs: Query<(&Costs, &mut Text)>) {
        for (at, mut text) in &mut costs {
            if let Some(Item::Graphic(i)) = menu.items.get(at.0) {
                text.set_if_neq(Text(CHOICES[*i].costs.into()));
            }
        }
    }

    #[test]
    fn the_theme_can_be_changed_on_the_first_page() {
        let mut menu = Menu { terminal: true, person: true, ..default() };
        menu.turn_to(Page::Main);
        assert_eq!((&menu.items[0], &menu.items[1]), (&Item::Do(Act::Resume, "Resume"), &Item::Theme));
        assert_eq!(menu.items.iter().filter(|i| **i == Item::Theme).count(), 1);
        menu.turn_to(Page::Settings);
        assert_eq!(menu.items[0], Item::Theme);
    }

    /// The page of keys is longer than its frame, whatever the screen: it can be moved to its end,
    /// and a bar says so.
    #[test]
    fn a_long_page_moves_to_its_end() {
        use bevy::render::{RenderPlugin, settings::{RenderCreation, WgpuSettings}};
        let mut app = App::new();
        let nothing_drawn = WgpuSettings { backends: None, ..default() };
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::log::LogPlugin>()
                .set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(nothing_drawn)), ..default() }),
        )
        .init_resource::<Menu>()
        .init_resource::<Kept>()
        .init_resource::<Heading>()
        .insert_resource(Panel::Paused)
        .add_message::<Act>()
        .add_message::<ToGame>()
        .add_systems(Startup, (setup, |mut commands: Commands| _ = commands.spawn(Camera2d)))
        .add_systems(Update, (keys, fill).chain())
        .add_systems(PostUpdate, (wheel, show_bars).chain().after(UiSystems::PostLayout));
        app.finish();
        app.cleanup();
        app.world_mut().resource_mut::<Menu>().turn_to(Page::Keys);
        for _ in 0..4 {
            app.update();
        }
        let world = app.world_mut();
        let mut panes = world.query_filtered::<(&mut ScrollPosition, &ComputedNode), With<Pane>>();
        let (place, node) = panes.single_mut(world).unwrap();
        println!("frame {:?}, content {:?}, scale {}", node.size, node.content_size, node.inverse_scale_factor);
        assert!(node.content_size.y > node.size.y + 40.0);
        assert_eq!((place.0.y, node.scroll_position.y), (0.0, 0.0));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ArrowDown);
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            app.update();
        }
        let world = app.world_mut();
        let (place, node) = panes.single(world).unwrap();
        println!("asked {:?}, drawn at {:?}", place.0, node.scroll_position);
        assert!(node.scroll_position.y > 40.0);
        let seen = world.query_filtered::<&Visibility, With<ScrollBar>>().single(world).unwrap();
        assert_eq!(*seen, Visibility::Inherited);
    }

    #[test]
    fn the_clock_alone_is_not_heard_in_the_menu() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time<Real>>()
            .init_resource::<Menu>()
            .init_resource::<Kept>()
            .init_resource::<Heading>()
            .insert_resource(Panel::Paused)
            .add_message::<ToUi>()
            .add_systems(Update, heard);
        let clicks = |app: &mut App| {
            app.update();
            app.world_mut().resource_mut::<Messages<ToUi>>().drain().filter(|m| matches!(m, ToUi::Click(_))).count()
        };
        clicks(&mut app);
        for i in 0..5 {
            let mut kept = app.world_mut().resource_mut::<Kept>();
            (kept.hour, kept.day) = (19.0 + i as f32 * 0.1, i);
            assert_eq!(clicks(&mut app), 0);
        }
        app.world_mut().resource_mut::<Kept>().dot = false;
        assert_eq!(clicks(&mut app), 1);
    }

    #[test]
    fn a_number_in_the_same_picture_as_esc_opens_its_page() {
        let page = |pressed: &[KeyCode]| {
            let mut app = App::new();
            app.init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<Time<Real>>()
                .init_resource::<Menu>()
                .init_resource::<Kept>()
                .init_resource::<Heading>()
                .insert_resource(Panel::None)
                .add_message::<Act>()
                .add_message::<ToGame>()
                .add_systems(Update, keys);
            app.world_mut().spawn((Pane, ScrollPosition::default()));
            for key in pressed {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(*key);
            }
            app.update();
            app.world().resource::<Menu>().page
        };
        assert!(page(&[KeyCode::Escape, KeyCode::Digit3]) == Page::Graphics);
        assert!(page(&[KeyCode::Escape, KeyCode::Digit4]) == Page::Keys);
        assert!(page(&[KeyCode::Digit3]) == Page::Main);
        assert!(page(&[KeyCode::Escape]) == Page::Main);
    }
}
