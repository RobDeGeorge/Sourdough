//! What is seen of the game over the world: the state of things, what lies where, news, and whole pages.

use bevy::prelude::*;

use super::rules::{self, Phase};
use super::{DOCK, Find, Game, News, OIL_ROOM, Vessel, What, pages, story};
use crate::player::PlayerCamera;
use crate::ui::Panel;
use crate::ui::desktop::look::{bold, font, gold, muted, pearl, shadow, words, write};
use crate::world::day::Now;

pub struct ShownPlugin;

impl Plugin for ShownPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (state, page, tell)).add_systems(PostUpdate, signs.after(bevy::transform::TransformSystems::Propagate).before(bevy::ui::UiSystems::Layout));
    }
}

const SIGNS: usize = 10;
const WIDE: f32 = 190.0;
/// How far the panel reaches from the right and from the top.
const PANEL: Vec2 = Vec2::new(400.0, 295.0);

#[derive(Component)]
struct Over;
#[derive(Component)]
struct Head;
#[derive(Component)]
struct Rest;
/// 0 oil, 1 health.
#[derive(Component)]
struct Bar(u8);
#[derive(Component)]
struct Told;
#[derive(Component)]
struct Sheet;
#[derive(Component)]
struct SheetHead;
#[derive(Component)]
struct SheetWords;
#[derive(Component)]
struct SheetFoot;
#[derive(Component)]
struct Hurt;
#[derive(Component)]
struct Sign(usize);

fn setup(mut commands: Commands) {
    let bar = |which: u8, color: Color| {
        (
            Node { width: px(WIDE), height: px(6), border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
            children![(Bar(which), Node { width: percent(100), height: percent(100), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(color))],
        )
    };
    // The map is at the top left, and how fast it draws at the top right.
    commands.spawn((
        Over,
        Visibility::Hidden,
        GlobalZIndex(24),
        Node { position_type: PositionType::Absolute, right: px(28), top: px(52), align_items: AlignItems::End, flex_direction: FlexDirection::Column, row_gap: px(7), ..default() },
        children![
            (Head, Text::new(""), bold(18.0), TextColor(gold()), shadow()),
            (Text::new("Oil"), font(12.0), TextColor(pearl()), shadow()),
            bar(0, Color::srgb(0.95, 0.65, 0.22)),
            (Text::new("Health"), font(12.0), TextColor(pearl()), shadow()),
            bar(1, Color::srgb(0.80, 0.33, 0.28)),
            (Rest, Text::new(""), font(13.0), TextColor(pearl()), shadow(), TextLayout::justify(Justify::Right)),
        ],
    ));
    commands.spawn((
        GlobalZIndex(26),
        Node { position_type: PositionType::Absolute, bottom: percent(16), width: percent(100), padding: UiRect::horizontal(px(60)), justify_content: JustifyContent::Center, ..default() },
        children![(Told, Text::new(""), font(16.0), TextColor(pearl()), shadow(), TextLayout::justify(Justify::Center))],
    ));
    commands.spawn((Hurt, GlobalZIndex(23), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::NONE)));
    for i in 0..SIGNS {
        commands.spawn((Sign(i), Visibility::Hidden, GlobalZIndex(22), Node { position_type: PositionType::Absolute, ..default() }, Text::new(""), font(12.0), TextColor(pearl()), shadow()));
    }
    commands.spawn((
        Sheet,
        Visibility::Hidden,
        GlobalZIndex(40),
        BackgroundColor(Color::srgba(0.02, 0.02, 0.035, 0.72)),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(26),
            padding: UiRect::all(px(40)),
            ..default()
        },
        children![
            (SheetHead, Text::new(""), bold(38.0), TextColor(gold()), shadow()),
            (SheetWords, words("", 16.0, pearl()), Node { max_width: px(820), ..default() }),
            (SheetFoot, words("", 14.0, muted())),
        ],
    ));
}

fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn state(
    game: Res<Game>,
    panel: Res<Panel>,
    now: Option<Res<Now>>,
    mut over: Single<&mut Visibility, With<Over>>,
    mut head: Single<&mut Text, (With<Head>, Without<Rest>)>,
    mut rest: Single<&mut Text, With<Rest>>,
    mut bars: Query<(&Bar, &mut Node)>,
    mut hurt: Single<&mut BackgroundColor, With<Hurt>>,
) {
    let run = &game.run;
    let plays = matches!(run.phase, Phase::Day | Phase::Night | Phase::Leaving);
    over.set_if_neq(if plays && matches!(*panel, Panel::None) { Visibility::Inherited } else { Visibility::Hidden });
    let red = Color::srgba(0.5, 0.0, 0.0, (game.hurt * 0.45).min(0.45));
    if hurt.0 != red {
        hurt.0 = red;
    }
    if !plays {
        return;
    }
    let title = match run.phase {
        Phase::Day => format!("Day {} of {}   dusk in {}", run.night, rules::NIGHTS, clock(run.left())),
        Phase::Night => format!("Night {} of {}   dawn in {}", run.night, rules::NIGHTS, clock(run.left())),
        _ => "Go to the dock".into(),
    };
    head.set_if_neq(Text(title));
    let lit = now.is_some_and(|n| n.lamps[0] > 0.5);
    let lamp = if lit { "burning" } else { "out" };
    rest.set_if_neq(Text(format!("Great light {lamp}\nFlasks {}/{}\nShips saved {}   lost {}/{}\nPages {}", run.flasks, run.carries(), run.saved, run.lost, rules::LOST, pages(run))));
    for (bar, mut node) in &mut bars {
        let full = if bar.0 == 0 { run.oil / rules::TANK } else { run.health / 100.0 };
        let width = percent((full * 100.0).round().clamp(0.0, 100.0));
        if node.width != width {
            node.width = width;
        }
    }
}

fn tell(news: Res<News>, panel: Res<Panel>, mut told: Single<&mut Text, With<Told>>) {
    let lines: Vec<&str> = if matches!(*panel, Panel::None) { news.0.iter().map(|n| n.0.as_str()).collect() } else { vec![] };
    told.set_if_neq(Text(lines.join("\n")));
}

fn page(
    mut commands: Commands,
    game: Res<Game>,
    panel: Res<Panel>,
    mut sheet: Single<&mut Visibility, With<Sheet>>,
    parts: (Single<Entity, With<SheetHead>>, Single<Entity, With<SheetWords>>, Single<Entity, With<SheetFoot>>),
    mut was: Local<Option<(Phase, Option<u8>)>>,
) {
    let open = matches!(*panel, Panel::Story);
    sheet.set_if_neq(if open { Visibility::Inherited } else { Visibility::Hidden });
    let now = open.then_some((game.run.phase, game.reading));
    if *was == now {
        return;
    }
    *was = now;
    let run = &game.run;
    let (head, body, foot) = match (game.reading, run.phase) {
        (Some(number), _) => {
            let (head, body) = story::page(number);
            (head, body.to_string(), "*Enter* put it away")
        }
        (_, Phase::Title) => (story::TITLE.into(), story::HOW.into(), "*Enter* begin   *F10* leave"),
        (_, Phase::Choose) => {
            let offers: Vec<String> = run.offers.iter().enumerate().map(|(i, p)| format!("*{}*  {}: {}", i + 1, p.words().0, p.words().1.to_lowercase())).collect();
            let so_far = format!("Ships saved {}, lost {}.  Rescued from the shore {}.", run.saved, run.lost, run.rescued);
            (format!("Morning of day {}", run.night), format!("{so_far}\n\nThe tide has brought three things. You can carry one.\n\n{}", offers.join("\n\n")), "*1 2 3* keep it")
        }
        (_, Phase::Over(end)) => {
            let (head, body) = story::end(end, run);
            let sum = format!("Ships saved {}   lost {}   rescued {}   pages {}   falls {}", run.saved, run.lost, run.rescued, run.pages, run.falls);
            (head.into(), format!("{body}\n\n{sum}\n\n*{}*   {} points   best {}", run.rank(), run.score(), game.best.max(run.score())), "*Enter* another week   *F10* leave")
        }
        _ => return,
    };
    // `write` cuts at stars, and none is in a heading.
    commands.entity(*parts.0).insert(Text::new(head));
    write(&mut commands, *parts.1, &body, 16.0);
    write(&mut commands, *parts.2, foot, 14.0);
}

/// Small words over what matters, at the edge of the screen if it is out of sight.
fn signs(
    game: Res<Game>,
    panel: Res<Panel>,
    scale: Res<UiScale>,
    eye: Option<Single<(&Camera, &GlobalTransform), With<PlayerCamera>>>,
    finds: Query<&Find>,
    ships: Query<(&Vessel, &GlobalTransform)>,
    mut signs: Query<(&Sign, &mut Node, &mut Text, &mut TextColor, &mut Visibility)>,
) {
    let mut all: Vec<(Vec3, &str, Color)> = vec![];
    if let Some(eye) = &eye && matches!(*panel, Panel::None) {
        let run = &game.run;
        let here = eye.1.translation();
        let amber = Color::srgb(1.0, 0.75, 0.35);
        let mut oil: Vec<Vec3> = finds.iter().filter(|f| f.what == What::Flask).map(|f| f.foot + Vec3::Y).collect();
        oil.sort_by(|a, b| a.distance_squared(here).total_cmp(&b.distance_squared(here)));
        if run.flasks < run.carries() {
            all.extend(oil.into_iter().take(3).map(|at| (at, "oil", amber)));
        }
        all.extend(finds.iter().filter(|f| f.what == What::Page).map(|f| (f.foot + Vec3::Y, "page", Color::srgb(0.9, 0.87, 0.75))));
        all.extend(finds.iter().filter(|f| f.what == What::Castaway).map(|f| (f.foot + Vec3::Y * 1.5, "castaway", Color::srgb(1.0, 0.42, 0.34))));
        // At its door one knows.
        if (run.flasks > 0 || run.phase == Phase::Night) && here.xz().distance(OIL_ROOM.0) > 12.0 {
            all.push((Vec3::new(OIL_ROOM.0.x, 9.5, OIL_ROOM.0.y), "lighthouse", gold()));
        }
        if run.phase == Phase::Leaving {
            all.push((DOCK + Vec3::Y * 2.0, "relief boat", gold()));
        }
        all.extend(ships.iter().filter(|s| s.0.sinks.is_none()).map(|(_, at)| (at.translation() + Vec3::Y * 16.0, "ship", pearl())));
    }
    let mut taken: Vec<Vec2> = vec![];
    for (sign, mut node, mut text, mut paint, mut seen) in &mut signs {
        let Some(((at, name, color), eye)) = all.get(sign.0).zip(eye.as_ref()) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (camera, view) = **eye;
        let Some(size) = camera.logical_viewport_size() else { continue };
        let to = view.affine().inverse().transform_point3(*at);
        // Behind one's back it is at the nearer edge.
        let spot = camera.world_to_viewport(view, *at).ok().filter(|_| to.z < 0.0);
        let spot = spot.unwrap_or(Vec2::new(if to.x < 0.0 { 0.0 } else { size.x }, size.y * 0.6));
        // Between the panel at the top right, the map, and the news at the bottom.
        let mut spot = spot.clamp(Vec2::new(30.0, 60.0), size - Vec2::new(130.0, 110.0)) / scale.0;
        if spot.x > size.x / scale.0 - PANEL.x - 60.0 {
            spot.y = spot.y.max(PANEL.y);
        }
        // Two never lie over each other: the later one goes below.
        while let Some(other) = taken.iter().find(|o| (o.x - spot.x).abs() < 95.0 && (o.y - spot.y).abs() < 15.0) {
            spot.y = other.y + 15.5;
        }
        taken.push(spot);
        (node.left, node.top) = (px(spot.x), px(spot.y));
        text.set_if_neq(Text(format!("{name} {:.0} m", at.distance(view.translation()))));
        if paint.0 != *color {
            paint.0 = *color;
        }
        seen.set_if_neq(Visibility::Inherited);
    }
}
