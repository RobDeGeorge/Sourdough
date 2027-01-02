//! The compass (P): a band that slides as you turn, and where you are. As `web/place.js`:
//! x runs north, z runs east, y is height.

use bevy::prelude::*;
use bevy::ui::{UiTransform, Val2};
use bevy::window::PrimaryWindow;

use super::Panel;
use super::chart::{EDGE, WIDE};
use super::curtain::Curtain;
use super::keep::Kept;
use super::look::{Theme, glass, rim, gold, pearl, bold, font, shadow};
use crate::messages::ToUi;

const LETTERS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
/// How much of the horizon shows at once, in degrees.
const SEEN: f32 = 130.0;
const HIGH: f32 = 48.0;

pub fn compass(turn: f32) -> String {
    format!("{} {}°", LETTERS[(turn / 45.0).round() as usize % 8], turn.round() as i32 % 360)
}

pub fn whereabouts(pos: [f32; 3], feet: f32) -> String {
    let tidy = |v: f32| if v.abs() < 0.05 { 0.0 } else { v };
    format!("x {:.1}  z {:.1}  height {:.1}", tidy(pos[0]), tidy(pos[2]), tidy(feet))
}

/// Degrees from the middle of the band to a mark, the short way round.
fn off(mark: f32, turn: f32) -> f32 {
    (mark - turn + 180.0).rem_euclid(360.0) - 180.0
}

/// How wide the band is on a page so wide: it ends well before the map begins.
fn wide(page: f32) -> f32 {
    (page * 0.72).min(page - 2.0 * (EDGE + WIDE + 24.0)).clamp(320.0, 1200.0)
}

/// Whole in the middle, gone at both ends.
fn fade(off: f32) -> f32 {
    ((0.5 - (off / SEEN).abs()) / 0.18).clamp(0.0, 1.0)
}

#[derive(Component)]
struct Place;

#[derive(Component)]
struct Band;

#[derive(Component)]
struct Mark(f32);

#[derive(Component)]
struct Point;

#[derive(Component)]
struct Numbers;

/// The line below the band, with the numbers in it.
#[derive(Component)]
struct Line;

pub struct PlacePlugin;

impl Plugin for PlacePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, |commands: Commands| setup(commands, false)).add_systems(Update, (dress, hear, show).chain()).add_systems(
            PostUpdate,
            slide.after(crate::ui::report_facing).before(bevy::ui::UiSystems::Layout),
        );
    }
}

/// On the terminal look the band is a window like the others: that is another frame, not only another color.
fn dress(mut commands: Commands, theme: Res<Theme>, place: Query<Entity, With<Place>>, mut now: Local<bool>) {
    if *now != theme.terminal() {
        *now = theme.terminal();
        place.iter().for_each(|e| commands.entity(e).despawn());
        setup(commands, *now);
    }
}

pub(super) fn setup(mut commands: Commands, terminal: bool) {
    let top = commands
        .spawn((
            Place,
            GlobalZIndex(16),
            Visibility::Hidden,
            Node { position_type: PositionType::Absolute, top: px(if terminal { EDGE } else { 16.0 }), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() },
        ))
        .id();
    let dark = |at: f32, much: f32| ColorStop::percent(Color::srgba(0.03, 0.03, 0.05, much), at);
    let band = commands
        .spawn((
            Band,
            ChildOf(top),
            Node { width: px(wide(1280.0)), height: px(HIGH), overflow: Overflow::clip(), justify_content: JustifyContent::Center, ..default() },
            BackgroundGradient::from(LinearGradient::to_right(vec![dark(0.0, 0.0), dark(18.0, 0.34), dark(82.0, 0.34), dark(100.0, 0.0)])),
        ))
        .id();
    if terminal {
        commands.entity(band).remove::<BackgroundGradient>().insert((BackgroundColor(glass()), BorderColor::from(rim())));
        commands.entity(band).entry::<Node>().and_modify(|mut node| node.border = UiRect::all(px(1.5)));
    }
    for mark in (0..360).step_by(5) {
        let (main, letter) = (mark % 90 == 0, mark % 45 == 0);
        let color = if main { gold() } else { pearl() };
        let high = if letter { 14.0 } else if mark % 15 == 0 { 10.0 } else { 5.0 };
        let node = Node { position_type: PositionType::Absolute, bottom: px(0), width: px(2), height: px(high), ..default() };
        commands.spawn((ChildOf(band), Mark(mark as f32), UiTransform::default(), node, BackgroundColor(color)));
        let (text, face) = match (letter, mark % 15 == 0) {
            (true, _) => (LETTERS[mark as usize / 45].to_string(), bold(if main { 27.0 } else { 21.0 })),
            (_, true) => (mark.to_string(), font(15.0)),
            _ => continue,
        };
        // As wide as any of them, so that each stands with its middle over its line.
        let node = Node { position_type: PositionType::Absolute, bottom: px(16), width: px(80), justify_content: JustifyContent::Center, ..default() };
        commands.spawn((ChildOf(band), Mark(mark as f32), UiTransform::default(), node, children![(Text::new(text), face, TextColor(color), shadow())]));
    }
    // The pointer: a small square on its corner, half of it behind the edge of the window's top.
    commands.spawn((
        ChildOf(top),
        Node { position_type: PositionType::Absolute, top: px(-6), left: percent(50), margin: UiRect::left(px(-5)), width: px(10), height: px(10), ..default() },
        UiTransform::from_rotation(Rot2::degrees(45.0)),
        BackgroundColor(gold()),
    ));
    // Both keep their width, or the line shifts about while you walk.
    commands.spawn((
        ChildOf(top),
        Line,
        BackgroundColor(if terminal { glass() } else { Color::NONE }),
        Node { column_gap: px(20), margin: UiRect::top(px(2)), padding: UiRect::horizontal(px(if terminal { 8.0 } else { 0.0 })), ..default() },
        children![
            (Node { width: px(80), justify_content: JustifyContent::End, ..default() }, children![(Point, Text::new(""), bold(16.0), TextColor(gold()), shadow())]),
            (Node { width: px(320), ..default() }, children![(Numbers, Text::new(""), font(16.0), TextColor(pearl()), shadow())]),
        ],
    ));
}

fn show(sound: Res<super::waves::Last>, kept: Res<Kept>, panel: Res<Panel>, curtain: Res<Curtain>, mut place: Single<&mut Visibility, With<Place>>, mut line: Single<&mut Visibility, (With<Line>, Without<Place>)>) {
    let shown = kept.compass && !sound.seen() && (curtain.hides() || !matches!(*panel, Panel::Arriving | Panel::Failed(_) | Panel::Paused | Panel::Picture | Panel::Person));
    place.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    // The bag's upper edge goes through it. The band above keeps its place.
    line.set_if_neq(if matches!(*panel, Panel::Bag) { Visibility::Hidden } else { Visibility::Inherited });
}

fn hear(mut events: MessageReader<ToUi>, mut numbers: Single<&mut Text, With<Numbers>>) {
    for event in events.read() {
        if let ToUi::Hud { pos, feet, .. } = event {
            let text = whereabouts(*pos, *feet);
            if numbers.0 != text {
                numbers.0 = text;
            }
        }
    }
}

/// In the same picture in which the view turns, or the band would seem to swim.
fn slide(
    mut events: MessageReader<ToUi>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    scale: Res<UiScale>,
    kept: Res<Kept>,
    mut marks: Query<(&Mark, &mut UiTransform, &mut Visibility, Option<&mut BackgroundColor>, Option<&Children>)>,
    mut letters: Query<&mut TextColor, Without<Point>>,
    mut point: Single<&mut Text, With<Point>>,
    mut band: Single<&mut Node, With<Band>>,
    mut turn: Local<f32>,
    mut drawn: Local<Option<(f32, f32)>>,
) {
    for event in events.read() {
        if let ToUi::Facing { turn: now } = event {
            *turn = *now;
        }
    }
    if !kept.compass {
        return;
    }
    // Without a window it is drawn as wide as `offscreen.rs` draws.
    let wide = wide(window.map_or(1280.0, |w| w.width()) / scale.0);
    if drawn.replace((*turn, wide)) == Some((*turn, wide)) {
        return;
    }
    if band.width != px(wide) {
        band.width = px(wide);
    }
    for (mark, mut place, mut seen, ground, below) in &mut marks {
        let off = off(mark.0, *turn);
        let much = fade(off);
        seen.set_if_neq(if much > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        if much == 0.0 {
            continue;
        }
        place.translation = Val2::px(off / SEEN * wide, 0.0);
        // Behind the letters there is nothing to fade.
        if let Some(mut ground) = ground.filter(|_| below.is_none()) {
            let color = ground.0.with_alpha(much);
            ground.set_if_neq(BackgroundColor(color));
        }
        for &letter in below.into_iter().flatten() {
            if let Ok(mut color) = letters.get_mut(letter) {
                let faded = color.0.with_alpha(much);
                color.set_if_neq(TextColor(faded));
            }
        }
    }
    let text = compass(*turn);
    if point.0 != text {
        point.0 = text;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_ends_before_the_map() {
        for page in [1024.0, 1280.0, 1440.0, 1920.0, 2560.0] {
            assert!((page - wide(page)) / 2.0 > EDGE + WIDE, "{page}");
        }
    }

    /// The bag's edge goes through the line below the band (Maud on note 191): that hides, and the band stays as it is.
    #[test]
    fn the_numbers_hide_behind_the_bag() {
        let mut app = App::new();
        app.init_resource::<super::super::waves::Last>().init_resource::<Curtain>().insert_resource(Kept { compass: true, ..default() });
        app.world_mut().run_system_cached(|commands: Commands| setup(commands, true)).unwrap();
        for (panel, hides) in [(Panel::None, false), (Panel::Bag, true), (Panel::None, false), (Panel::Console, false)] {
            app.insert_resource(panel);
            app.world_mut().run_system_cached(show).unwrap();
            let line = *app.world_mut().query_filtered::<&Visibility, With<Line>>().single(app.world()).unwrap();
            let band = *app.world_mut().query_filtered::<&Visibility, With<Place>>().single(app.world()).unwrap();
            assert!((line == Visibility::Hidden) == hides && band == Visibility::Inherited, "{:?}: {line:?} {band:?}", app.world().resource::<Panel>());
        }
    }

    #[test]
    fn the_same_words_as_the_page() {
        assert_eq!(["N 0°", "E 90°", "NW 315°", "N 0°"].map(String::from), [0.2, 90.0, 315.0, 359.8].map(compass));
        assert_eq!(whereabouts([-0.01, 3.0, 12.34], 1.26), "x 0.0  z 12.3  height 1.3");
    }

    #[test]
    fn marks_come_round_the_short_way() {
        assert_eq!(off(350.0, 10.0), -20.0);
        assert_eq!(off(10.0, 350.0), 20.0);
        assert_eq!(off(90.0, 90.0), 0.0);
    }

    #[test]
    fn it_is_whole_in_the_middle_and_gone_at_the_ends() {
        assert_eq!((fade(0.0), fade(30.0), fade(65.0), fade(-179.0)), (1.0, 1.0, 0.0, 0.0));
    }
}
