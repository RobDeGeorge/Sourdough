//! The round map top left and the card bottom left (note 69). H hides both, and so does the settings page.
//! The map is a picture painted beforehand, `assets/maps/<area>.jpg` by `scripts/look/minimap.py`, never the
//! world a second time; `chart.wesl` turns it and draws the marks.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui::{UiTransform, Val2};

use super::Panel;
use super::keep::Kept;
use super::look::{BORDER, GOLD, MUTED, PANEL, PEARL, bold, font, shadow};
use super::talk::Stack;
use crate::area::{AreaHandles, Lore};
use crate::messages::{ToGame, ToUi};
use crate::switches::Switches;

/// As in `scripts/look/minimap.py`: so many metres to every side of zero.
const HALF: f32 = 288.0;
/// Areas that have a picture.
const MAPS: [&str; 1] = ["island_cove"];
/// Metres from the middle to the rim.
const SEEN: f32 = 95.0;
/// In points: the whole, with room for the letters, and the map in it.
const WIDE: f32 = 208.0;
const RADIUS: f32 = 88.0;
/// As many as `chart.wesl` has room for.
const MOST: usize = 40;
/// Which of the named places get a mark: those one goes to, not every step and ledge on the way.
const SHOWN: [&str; 12] = ["dock", "porch", "workshop", "clearing", "headland", "strand", "eastfield", "seaview", "pond", "cave", "camp", "giants"];
/// How far up the agents' words stand, with the card under them and without.
const TALK: [f32; 2] = [64.0, 116.0];
/// So many seconds a breath lasts, and so many it takes to catch it again. Nobody drowns here: it is only shown.
const BREATH: [f32; 2] = [45.0, 4.0];

#[derive(ShaderType, Debug, Clone, PartialEq)]
struct Drawn {
    here: Vec4,
    ship: Vec4,
    size: Vec4,
    marks: [Vec4; MOST],
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Chart {
    #[uniform(0)]
    drawn: Drawn,
    #[texture(1)]
    #[sampler(2)]
    island: Handle<Image>,
}

impl UiMaterial for Chart {
    fn fragment_shader() -> ShaderRef {
        "shaders/chart.wesl".into()
    }
}

/// What the game last said, as far as it is shown here.
#[derive(Resource, Default)]
struct Known {
    area: String,
    here: Vec3,
    ship: Option<[f32; 3]>,
    notes: Vec<Vec2>,
    hand: Option<String>,
    under: bool,
}

#[derive(Component)]
struct Map;
/// Degrees from north.
#[derive(Component)]
struct Letter(f32);
#[derive(Component)]
struct Card;
#[derive(Component)]
struct InHand;
#[derive(Component)]
struct BreathRow;
#[derive(Component)]
struct Breath;

pub struct ChartPlugin;

impl Plugin for ChartPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Known>()
            .add_plugins(UiMaterialPlugin::<Chart>::default())
            .add_systems(Startup, setup)
            .add_systems(Update, (hear, show, breathe).chain())
            .add_systems(PostUpdate, turn.after(crate::ui::report_chart).before(bevy::ui::UiSystems::Layout));
    }
}

fn setup(mut commands: Commands, mut charts: ResMut<Assets<Chart>>) {
    let drawn = Drawn { here: Vec4::ZERO, ship: Vec4::ZERO, size: Vec4::new(HALF, WIDE, RADIUS, 0.0), marks: [Vec4::ZERO; MOST] };
    let map = commands
        .spawn((
            Map,
            GlobalZIndex(16),
            Visibility::Hidden,
            Node { position_type: PositionType::Absolute, left: px(14), top: px(10), width: px(WIDE), height: px(WIDE), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            MaterialNode(charts.add(Chart { drawn, island: default() })),
        ))
        .id();
    for (at, letter) in [(0.0, "N"), (90.0, "E"), (180.0, "S"), (270.0, "W")] {
        let (face, color) = if at == 0.0 { (bold(17.0), GOLD) } else { (bold(14.0), PEARL) };
        commands.spawn((ChildOf(map), Letter(at), UiTransform::default(), Node { position_type: PositionType::Absolute, ..default() }, children![(Text::new(letter), face, TextColor(color), shadow())]));
    }
    // A plain figure, until the owner says whose face it is.
    let clay = BackgroundColor(Color::srgb(0.36, 0.32, 0.29));
    let round = |left: f32, top: f32, wide: f32, high: f32| Node { position_type: PositionType::Absolute, left: px(left), top: px(top), width: px(wide), height: px(high), border_radius: BorderRadius::MAX, ..default() };
    commands.spawn((
        Card,
        GlobalZIndex(16),
        Visibility::Hidden,
        BackgroundColor(PANEL.with_alpha(0.78)),
        BorderColor::from(BORDER),
        Node { position_type: PositionType::Absolute, left: px(24), bottom: px(40), padding: UiRect::all(px(7)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), column_gap: px(12), align_items: AlignItems::Center, ..default() },
        children![
            (
                Node { width: px(48), height: px(48), overflow: Overflow::clip(), ..default() },
                BackgroundColor(Color::srgb(0.095, 0.085, 0.105)),
                children![(round(16.0, 8.0, 16.0, 19.0), clay), (round(6.0, 30.0, 36.0, 40.0), clay)],
            ),
            (
                Node { flex_direction: FlexDirection::Column, row_gap: px(5), min_width: px(0), ..default() },
                children![
                    (InHand, Text::new(""), font(14.0), TextColor(PEARL), Node { display: Display::None, ..default() }),
                    (
                        BreathRow,
                        Node { display: Display::None, column_gap: px(8), align_items: AlignItems::Center, ..default() },
                        children![
                            (Text::new("Breath"), font(12.0), TextColor(MUTED)),
                            (
                                Node { width: px(110), height: px(5), ..default() },
                                BackgroundColor(Color::srgb(0.17, 0.155, 0.175)),
                                children![(Breath, Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.43, 0.69, 0.75)))],
                            ),
                        ],
                    ),
                ],
            ),
        ],
    ));
}

/// What a thing is called in Blender, as one would say it: `Loose_Oil_Can.002` is an oil can.
fn called(name: &str) -> String {
    let parts = name.split(['_', '.', ' ']).filter(|p| !p.is_empty() && !p.eq_ignore_ascii_case("loose") && !p.chars().all(|c| c.is_ascii_digit()));
    let said = parts.map(str::to_lowercase).collect::<Vec<_>>().join(" ");
    let mut letters = said.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn hear(mut events: MessageReader<ToUi>, mut asked: MessageReader<ToGame>, mut known: ResMut<Known>, assets: Res<AssetServer>, map: Single<&MaterialNode<Chart>, With<Map>>, mut charts: ResMut<Assets<Chart>>) {
    for event in events.read() {
        match event {
            ToUi::Arriving { .. } => known.area.clear(),
            ToUi::Ready { area, .. } => {
                known.area = area.clone();
                if MAPS.contains(&area.as_str())
                    && let Some(mut chart) = charts.get_mut(&map.0)
                {
                    chart.island = assets.load(format!("maps/{area}.jpg"));
                }
            }
            ToUi::Body { state } => known.under = *state == Some("under"),
            ToUi::Hud { hand, .. } => known.hand = hand.as_deref().map(called),
            _ => {}
        }
    }
    for request in asked.read() {
        if let ToGame::Marks { at } = request {
            known.notes = at.iter().map(|m| Vec2::new(m.pos[0], m.pos[2])).collect();
        }
    }
}

/// The marks: places first, and the notes for whoever wants them.
fn marks(places: impl Iterator<Item = Vec2>, notes: &[Vec2]) -> (usize, [Vec4; MOST]) {
    let (mut all, mut n) = ([Vec4::ZERO; MOST], 0);
    for mark in places.map(|p| p.extend(0.0)).chain(notes.iter().rev().map(|p| p.extend(1.0))).take(MOST) {
        all[n] = mark.extend(0.0);
        n += 1;
    }
    (n, all)
}

fn show(
    kept: Res<Kept>,
    panel: Res<Panel>,
    known: Res<Known>,
    switches: Option<Res<Switches>>,
    mut parts: ParamSet<(Single<&mut Visibility, With<Map>>, Single<&mut Visibility, With<Card>>)>,
    mut hand: Single<(&mut Text, &mut Node), With<InHand>>,
    mut talk: Single<&mut Node, (With<Stack>, Without<InHand>)>,
) {
    let wanted = kept.chart && switches.is_none_or(|s| s.on("chart")) && !known.area.is_empty();
    // As the compass: not under the menu. The card makes way for whatever is open at the bottom.
    let map = wanted && MAPS.contains(&known.area.as_str()) && !matches!(*panel, Panel::Arriving | Panel::Failed(_) | Panel::Paused | Panel::Picture);
    let card = wanted && matches!(*panel, Panel::None);
    let seen = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
    parts.p0().set_if_neq(seen(map));
    parts.p1().set_if_neq(seen(card));
    let up = px(TALK[wanted as usize]);
    if talk.bottom != up {
        talk.bottom = up;
    }
    let (words, node) = &mut *hand;
    words.set_if_neq(Text(known.hand.clone().unwrap_or_default()));
    let how = if known.hand.is_some() { Display::Flex } else { Display::None };
    if node.display != how {
        node.display = how;
    }
}

fn breathe(time: Res<Time>, known: Res<Known>, mut left: Local<Option<f32>>, mut row: Single<&mut Node, With<BreathRow>>, mut bar: Single<&mut Node, (With<Breath>, Without<BreathRow>)>) {
    let was = left.unwrap_or(1.0);
    let now = (was + time.delta_secs() * if known.under { -1.0 / BREATH[0] } else { 1.0 / BREATH[1] }).clamp(0.0, 1.0);
    *left = Some(now);
    let how = if known.under || now < 1.0 { Display::Flex } else { Display::None };
    if row.display != how {
        row.display = how;
    }
    // In small steps, for every one lays the page out anew.
    let wide = percent((now * 110.0).round() / 1.1);
    if bar.width != wide {
        bar.width = wide;
    }
}

/// In the same picture in which the view turns, or the map would seem to swim.
fn turn(
    mut events: MessageReader<ToUi>,
    mut known: ResMut<Known>,
    kept: Res<Kept>,
    lore: Res<Assets<Lore>>,
    handles: Option<Res<AreaHandles>>,
    map: Single<(&MaterialNode<Chart>, &Visibility), With<Map>>,
    mut letters: Query<(&Letter, &mut UiTransform)>,
    mut charts: ResMut<Assets<Chart>>,
) {
    for event in events.read() {
        if let ToUi::Chart { at, turn, ship } = event {
            known.here = Vec3::new(at[0], at[1], *turn);
            known.ship = *ship;
        }
    }
    let (chart, shown) = *map;
    if *shown == Visibility::Hidden {
        return;
    }
    let places = handles.as_ref().and_then(|h| lore.get(&h.lore)).into_iter().flat_map(|l| SHOWN.iter().filter_map(|name| l.places.get(*name))).map(|p| Vec2::new(p.target[0], p.target[2]));
    let (n, marks) = marks(places, if kept.chart_notes { &known.notes } else { &[] });
    let drawn = Drawn {
        here: known.here.extend(SEEN),
        ship: known.ship.map_or(Vec4::ZERO, |s| Vec3::from(s).extend(1.0)),
        size: Vec4::new(HALF, WIDE, RADIUS, n as f32),
        marks,
    };
    if charts.get(&chart.0).is_some_and(|c| c.drawn != drawn)
        && let Some(mut chart) = charts.get_mut(&chart.0)
    {
        chart.drawn = drawn;
    }
    for (letter, mut place) in &mut letters {
        let way = letter.0.to_radians() - known.here.z;
        let to = Val2::px(way.sin() * RADIUS, -way.cos() * RADIUS);
        if place.translation != to {
            place.translation = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_called_what_one_would_say() {
        assert_eq!(called("Loose_Oil_Can.002"), "Oil can");
        assert_eq!(called("Lantern"), "Lantern");
        assert_eq!(called("Crate_3"), "Crate");
        assert_eq!(called(""), "");
    }

    #[test]
    fn places_keep_their_marks_however_many_notes_there_are() {
        let notes = vec![Vec2::ONE; 90];
        let (n, all) = marks([Vec2::ZERO; 12].into_iter(), &notes);
        assert_eq!(n, MOST);
        assert!(all[..12].iter().all(|m| m.z == 0.0) && all[12..].iter().all(|m| m.z == 1.0));
        assert_eq!(marks([Vec2::ZERO; 12].into_iter(), &[]).0, 12);
    }

    /// The picture and the numbers here were made by two programs.
    #[test]
    fn every_map_is_there() {
        for area in MAPS {
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/maps/{area}.jpg")).exists(), "{area}");
        }
        let maker = include_str!("../../../scripts/look/minimap.py");
        assert!(maker.contains(&format!("HALF, PER_METRE, FINE = {HALF:.0},")), "minimap.py has another size");
    }
}
