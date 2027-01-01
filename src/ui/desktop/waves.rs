//! Beside the sound that is seen (`sound see`, in `world/sound_view.rs`): when it reaches the ear on which way, and how loud.
//! Time to the right in milliseconds, height in dB, one bar for every way; what has not come yet is dim. Below it the tail.

use bevy::prelude::*;

use super::Panel;
use super::curtain::Curtain;
use super::look::{bold, font, gold, muted, palette, pearl, window};
use crate::messages::{ToUi, Waves};

/// The picture in points, and what it shows: so many ms, and from the loudest dB down to the softest.
const WIDE: f32 = 320.0;
const HIGH: f32 = 84.0;
const LONG: f32 = 240.0;
const LOUD: f32 = 6.0;
const SOFT: f32 = -54.0;
const BARS: usize = 7;
const SLOPE: usize = 48;

#[derive(Component)]
struct Beside;
#[derive(Component)]
struct Bar(usize);
#[derive(Component)]
struct Slope(usize);
#[derive(Component)]
struct Hand;
#[derive(Component)]
struct Row(usize, usize);
#[derive(Component)]
struct Line(usize);
#[derive(Component)]
struct Head;
#[derive(Component)]
struct Foot;

#[derive(Resource, Default)]
pub(super) struct Last(Option<Waves>, bool);

impl Last {
    /// Sound is being looked at: map, compass and card make way.
    pub fn seen(&self) -> bool {
        self.0.is_some() || self.1
    }
}

pub struct WavesPlugin;

impl Plugin for WavesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Last>().add_systems(Update, (take, (set_up, show, bars, words).chain().run_if(looked_at)).chain().after(super::press_keys));
    }
}

fn looked_at(last: Res<Last>, mut awake: Local<crate::state::Awake>) -> bool {
    awake.while_(last.0.is_some() || last.is_changed())
}

fn take(mut told: MessageReader<ToUi>, mut last: ResMut<Last>) {
    for t in told.read() {
        if let ToUi::Waves(now) = t {
            last.0 = now.clone();
        } else if let ToUi::ByEar(on) = t {
            last.1 = *on;
        }
    }
}

fn high(db: f32) -> f32 {
    ((db - SOFT) / (LOUD - SOFT)).clamp(0.0, 1.0) * HIGH
}

fn across(ms: f32) -> f32 {
    (ms / LONG).clamp(0.0, 1.0) * WIDE
}

/// Not before somebody asks for it.
fn set_up(mut commands: Commands, last: Res<Last>, there: Query<(), With<Beside>>) {
    if last.0.is_none() || !there.is_empty() {
        return;
    }
    let root = commands.spawn((Beside, GlobalZIndex(22), Visibility::Hidden, Node { position_type: PositionType::Absolute, right: px(8), bottom: px(8), ..default() })).id();
    let into = window(&mut commands, root, "sound", true, Node::default());
    commands.spawn((ChildOf(into), Head, Text::new(""), bold(14.0), TextColor(pearl()), Node { margin: UiRect::bottom(px(8)), ..default() }));
    let graph = commands.spawn((ChildOf(into), Node { width: px(WIDE), height: px(HIGH), ..default() })).id();
    let at = |left: f32, bottom: f32, width: f32, height: f32| Node { position_type: PositionType::Absolute, left: px(left), bottom: px(bottom), width: px(width), height: px(height), ..default() };
    for ms in (0..=LONG as i32).step_by(40) {
        commands.spawn((ChildOf(graph), at(across(ms as f32), 0.0, 1.0, HIGH), BackgroundColor(muted().with_alpha(0.16))));
    }
    for db in (SOFT as i32 / 20 * 20..=0).step_by(20) {
        commands.spawn((ChildOf(graph), at(0.0, high(db as f32), WIDE, 1.0), BackgroundColor(muted().with_alpha(0.16))));
        commands.spawn((ChildOf(graph), Text::new(format!("{db} dB")), font(10.0), TextColor(muted()), Node { position_type: PositionType::Absolute, right: px(2), bottom: px(high(db as f32) + 1.0), ..default() }));
    }
    for i in 0..SLOPE {
        commands.spawn((ChildOf(graph), Slope(i), at(i as f32 * WIDE / SLOPE as f32, 0.0, WIDE / SLOPE as f32 - 1.0, 0.0), BackgroundColor(Color::NONE)));
    }
    for i in 0..BARS {
        commands.spawn((ChildOf(graph), Bar(i), at(0.0, 0.0, 3.0, 0.0), BackgroundColor(gold())));
    }
    commands.spawn((ChildOf(graph), Hand, at(0.0, 0.0, 1.0, HIGH), BackgroundColor(pearl())));
    let marks = commands.spawn((ChildOf(into), Node { width: px(WIDE), height: px(16), margin: UiRect::bottom(px(6)), ..default() })).id();
    for ms in (0..LONG as i32).step_by(80) {
        commands.spawn((ChildOf(marks), Text::new(format!("{ms} ms")), font(10.0), TextColor(muted()), Node { position_type: PositionType::Absolute, left: px(across(ms as f32)), ..default() }));
    }
    for i in 0..BARS {
        let row = commands.spawn((ChildOf(into), Line(i), Node { width: px(WIDE), height: px(18), ..default() })).id();
        for (n, left) in [0.0, 84.0, 164.0].into_iter().enumerate() {
            commands.spawn((ChildOf(row), Row(i, n), Text::new(""), font(13.0), TextColor(muted()), Node { position_type: PositionType::Absolute, left: px(left), ..default() }));
        }
    }
    commands.spawn((ChildOf(into), Foot, Text::new(""), font(13.0), TextColor(muted()), Node { margin: UiRect::top(px(6)), ..default() }));
}

fn show(last: Res<Last>, panel: Res<Panel>, curtain: Res<Curtain>, mut beside: Query<&mut Visibility, With<Beside>>) {
    let shown = last.0.is_some() && !curtain.hides() && !matches!(*panel, Panel::Arriving | Panel::Failed(_) | Panel::Paused | Panel::Picture | Panel::Person | Panel::Bag);
    for mut b in &mut beside {
        b.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// How loud the tail is at a moment, if it had begun with the sound itself.
fn tail(waves: &Waves, ms: f32) -> f32 {
    let first = waves.rows.first().map_or(0.0, |r| r.1);
    if waves.decay[1] <= 0.0 || ms < first { SOFT } else { waves.tail - 60.0 * (ms - first) / 1000.0 / waves.decay[1] }
}

fn bars(
    last: Res<Last>,
    mut bars: Query<(&Bar, &mut Node, &mut BackgroundColor), (Without<Slope>, Without<Hand>)>,
    mut slope: Query<(&Slope, &mut Node, &mut BackgroundColor), (Without<Bar>, Without<Hand>)>,
    mut hand: Query<&mut Node, With<Hand>>,
) {
    let Some(waves) = last.0.as_ref().filter(|_| last.is_changed()) else { return };
    for (bar, mut node, mut paint) in &mut bars {
        let row = waves.rows.get(bar.0);
        node.left = px(row.map_or(0.0, |r| across(r.1)) - 1.0);
        node.height = px(row.filter(|r| r.1 < LONG).map_or(0.0, |r| high(r.2)));
        let come = row.is_some_and(|r| r.1 <= waves.now);
        paint.0 = gold().with_alpha(if come { 1.0 } else { 0.28 });
    }
    for (step, mut node, mut paint) in &mut slope {
        let ms = (step.0 as f32 + 0.5) * LONG / SLOPE as f32;
        node.height = px(high(tail(waves, ms)));
        paint.0 = palette()[4].with_alpha(if ms <= waves.now { 0.34 } else { 0.10 });
    }
    for mut node in &mut hand {
        node.left = px(across(waves.now));
    }
}

fn words(last: Res<Last>, mut lines: Query<(&Line, &mut Node)>, mut head: Query<&mut Text, (With<Head>, Without<Foot>, Without<Row>)>, mut foot: Query<&mut Text, (With<Foot>, Without<Row>)>, mut rows: Query<(&Row, &mut Text, &mut TextColor)>) {
    let Some(waves) = last.0.as_ref().filter(|_| last.is_changed()) else { return };
    let set = |text: &mut Mut<Text>, to: String| {
        if text.0 != to {
            text.0 = to;
        }
    };
    for (line, mut node) in &mut lines {
        let display = if line.0 < waves.rows.len() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for mut text in &mut head {
        set(&mut text, format!("{} {:.1} m away   {:.0} ms   1/{:.0} speed", waves.what, waves.far, waves.now, waves.slow));
    }
    for (row, mut text, mut paint) in &mut rows {
        let one = waves.rows.get(row.0);
        set(&mut text, one.map_or(String::new(), |(name, ms, db)| match row.1 {
            0 => format!("{ms:.1} ms"),
            // Nothing is "-0".
            1 => format!("{:.0} dB", db.round() + 0.0),
            _ => name.to_string(),
        }));
        // White while the ear flashes, then gold.
        let since = one.map_or(-1.0, |r| waves.now - r.1);
        paint.set_if_neq(TextColor(if since < 0.0 { muted() } else if since < 12.0 { pearl() } else { gold() }));
    }
    for mut text in &mut foot {
        set(&mut text, tail_said(waves));
    }
}

fn tail_said(waves: &Waves) -> String {
    let [low, middle, high] = waves.decay;
    if waves.tail < -45.0 || middle <= 0.0 {
        return "tail none: it is open here".into();
    }
    format!("tail {middle:.1} s, low {low:.1}, high {high:.1}   open {:.0}%", waves.open * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waves() -> Waves {
        Waves { what: "clap", far: 4.0, now: 20.0, slow: 40.0, rows: vec![("straight", 12.0, -12.0), ("rock", 40.0, -24.0)], decay: [1.2, 1.0, 0.5], tail: -20.0, open: 0.1 }
    }

    #[test]
    fn the_tail_falls_sixty_db_in_its_time() {
        let w = waves();
        assert_eq!(tail(&w, 5.0), SOFT);
        assert!((tail(&w, 12.0) + 20.0).abs() < 0.01 && (tail(&w, 512.0) + 50.0).abs() < 0.01);
        assert!(tail_said(&w).starts_with("tail 1.0 s"));
        assert!(tail_said(&Waves { tail: -60.0, ..w }).contains("open here"));
    }

    #[test]
    fn a_bar_stays_in_its_picture() {
        assert_eq!((high(20.0), high(-90.0), across(900.0)), (HIGH, 0.0, WIDE));
    }
}
