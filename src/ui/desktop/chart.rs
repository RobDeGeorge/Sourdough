//! The map top left and the card bottom left (note 69), both right in their corners. H hides both, and so does the settings page.
//! The map is a picture painted beforehand, `assets/maps/<area>.jpg` by `scripts/look/minimap.py`, never the
//! world a second time; `chart.wesl` turns it and draws the marks. `card.wesl` draws the card's shape.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui::{UiTransform, Val2};

use super::Panel;
use super::keep::Kept;
use super::look::{GOLD, PEARL, bold, font, shadow};
use super::talk::Stack;
use crate::area::{AreaHandles, Lore};
use crate::messages::{ToGame, ToUi};
use crate::switches::Switches;

/// As in `scripts/look/minimap.py`: so many metres to every side of zero.
const HALF: f32 = 288.0;
/// Areas that have a picture.
const MAPS: [&str; 1] = ["island_cove"];
/// Metres from the middle to the edge.
const SEEN: f32 = 95.0;
/// In points: the whole, with its frame, and half the map in it; how far in from that the letters run;
/// and how far map and card stay from the edges of the screen.
const WIDE: f32 = 184.0;
const RADIUS: f32 = 89.0;
const INSET: f32 = 11.0;
const EDGE: f32 = 8.0;
/// As many as `chart.wesl` has room for.
const MOST: usize = 40;
/// Which of the named places get a mark: those one goes to, not every step and ledge on the way.
const SHOWN: [&str; 12] = ["dock", "porch", "workshop", "clearing", "headland", "strand", "eastfield", "seaview", "pond", "cave", "camp", "giants"];
/// How far up the agents' words stand, with the card under them and without.
const TALK: [f32; 2] = [64.0, 100.0];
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

#[derive(ShaderType, Debug, Clone, PartialEq)]
struct CardDrawn {
    size: Vec4,
    figure: Vec4,
    breath: Vec4,
    bar: [Vec4; 4],
    frame: [Vec4; CORNERS],
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct CardPaint {
    #[uniform(0)]
    drawn: CardDrawn,
}

impl UiMaterial for CardPaint {
    fn fragment_shader() -> ShaderRef {
        "shaders/card.wesl".into()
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

pub struct ChartPlugin;

impl Plugin for ChartPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Known>()
            .add_plugins((UiMaterialPlugin::<Chart>::default(), UiMaterialPlugin::<CardPaint>::default()))
            .add_systems(Startup, setup)
            .add_systems(Update, (hear, show, breathe).chain())
            .add_systems(PostUpdate, turn.after(crate::ui::report_chart).before(bevy::ui::UiSystems::Layout));
    }
}

fn setup(mut commands: Commands, mut charts: ResMut<Assets<Chart>>, mut cards: ResMut<Assets<CardPaint>>) {
    let drawn = Drawn { here: Vec4::ZERO, ship: Vec4::ZERO, size: Vec4::new(HALF, WIDE, RADIUS, 0.0), marks: [Vec4::ZERO; MOST] };
    let map = commands
        .spawn((
            Map,
            GlobalZIndex(16),
            Visibility::Hidden,
            Node { position_type: PositionType::Absolute, left: px(EDGE), top: px(EDGE), width: px(WIDE), height: px(WIDE), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            MaterialNode(charts.add(Chart { drawn, island: default() })),
        ))
        .id();
    for (at, letter) in [(0.0, "N"), (90.0, "E"), (180.0, "S"), (270.0, "W")] {
        let (face, color) = if at == 0.0 { (bold(16.0), GOLD) } else { (bold(13.0), PEARL) };
        commands.spawn((ChildOf(map), Letter(at), UiTransform::default(), Node { position_type: PositionType::Absolute, ..default() }, children![(Text::new(letter), face, TextColor(color), shadow())]));
    }
    let shape = cards.add(CardPaint { drawn: SHAPES[0].drawn(1.0, true) });
    commands.spawn((
        Card,
        GlobalZIndex(16),
        Visibility::Hidden,
        Node { position_type: PositionType::Absolute, left: px(EDGE), bottom: px(EDGE), width: px(CARD.x), height: px(CARD.y), ..default() },
        MaterialNode(shape),
        children![(InHand, Text::new(""), font(14.0), TextColor(PEARL), shadow(), Node { position_type: PositionType::Absolute, ..default() })],
    ));
}

/// Along the square's edge, a little in, that way from its middle.
fn along(way: f32) -> Vec2 {
    let to = Vec2::new(way.sin(), -way.cos());
    to * (RADIUS - INSET) / to.abs().max_element()
}

/// The card's room, in points, from its lower left corner.
const CARD: Vec2 = Vec2::new(250.0, 84.0);
/// As many corners as `card.wesl` has room for.
const CORNERS: usize = 24;

/// A card: what the portrait looks out of, and the bar beside it, from the lower left corner, up and right.
struct Shape {
    frame: &'static [[f32; 2]],
    /// Rounded, about the lower left corner: `frame` is then what is left of it.
    round: f32,
    bar: [[f32; 2]; 4],
    /// Where the figure stands in it, and how large.
    figure: [f32; 3],
    /// Where the words begin, and the middle of their height.
    words: [f32; 2],
}

/// How many there are to choose from, in the settings.
pub(super) const CARDS: [&str; 3] = ["Porthole", "Hexagon", "Shield"];

const SHAPES: [Shape; 3] = [
    // A quarter of a porthole, as the ship has them, with its rivets; the bar thins out like a wing.
    Shape { frame: &[[1.0, 1.0]], round: 72.0, bar: [[70.0, 1.0], [70.0, 28.0], [198.0, 28.0], [238.0, 1.0]], figure: [29.0, 33.0, 37.0], words: [86.0, 15.0] },
    Shape { frame: &[[1.0, 21.0], [1.0, 60.0], [35.0, 79.0], [69.0, 60.0], [69.0, 21.0], [35.0, 2.0]], round: 0.0, bar: [[69.0, 21.0], [69.0, 52.0], [218.0, 52.0], [236.0, 21.0]], figure: [35.0, 43.0, 39.0], words: [84.0, 37.0] },
    Shape { frame: &[[1.0, 1.0], [1.0, 76.0], [58.0, 76.0], [75.0, 41.0], [46.0, 1.0]], round: 0.0, bar: [[53.5, 11.0], [70.0, 34.0], [232.0, 34.0], [217.0, 11.0]], figure: [32.0, 42.0, 39.0], words: [84.0, 23.0] },
];

impl Shape {
    fn drawn(&self, breath: f32, bar: bool) -> CardDrawn {
        let mut all: Vec<Vec2> = self.frame.iter().map(|p| Vec2::from(*p)).collect();
        if self.round > 0.0 {
            // From the foot of the arc to its top.
            let steps = CORNERS - self.frame.len();
            all.extend((0..steps).map(|i| Vec2::ONE + Vec2::from_angle(std::f32::consts::FRAC_PI_2 * i as f32 / (steps - 1) as f32) * self.round));
        }
        let mut frame = [Vec4::ZERO; CORNERS];
        for (to, p) in frame.iter_mut().zip(&all) {
            *to = p.extend(0.0).extend(0.0);
        }
        CardDrawn {
            size: Vec4::new(CARD.x, CARD.y, all.len() as f32, bar as u32 as f32),
            figure: Vec4::new(self.figure[0], self.figure[1], self.figure[2], self.round),
            breath: Vec4::new(breath, 0.0, 0.0, 0.0),
            bar: self.bar.map(|p| Vec2::from(p).extend(0.0).extend(0.0)),
            frame,
        }
    }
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
    let wanted = kept.chart && switches.is_none_or(|switches| switches.on("chart")) && !known.area.is_empty();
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
    let [left, middle] = SHAPES[kept.card.min(SHAPES.len() - 1)].words;
    let at = (px(left), px(middle - 8.0));
    if (node.left, node.bottom) != at {
        (node.left, node.bottom) = at;
    }
}

/// The bar is there for what it says: what one carries, and a line of breath under water.
fn breathe(time: Res<Time>, kept: Res<Kept>, known: Res<Known>, mut left: Local<Option<f32>>, card: Single<&MaterialNode<CardPaint>, With<Card>>, mut paints: ResMut<Assets<CardPaint>>) {
    let now = (left.unwrap_or(1.0) + time.delta_secs() * if known.under { -1.0 / BREATH[0] } else { 1.0 / BREATH[1] }).clamp(0.0, 1.0);
    *left = Some(now);
    let short = known.under || now < 1.0;
    // Nought means that there is nothing to show; in small steps, for every one is sent to the card anew.
    let breath = if short { (now * 160.0).round().max(1.0) / 160.0 } else { 0.0 };
    let drawn = SHAPES[kept.card.min(SHAPES.len() - 1)].drawn(breath, short || known.hand.is_some());
    if paints.get(&card.0).is_some_and(|p| p.drawn != drawn)
        && let Some(mut paint) = paints.get_mut(&card.0)
    {
        paint.drawn = drawn;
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
        let to = along(way);
        let to = Val2::px(to.x, to.y);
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

    #[test]
    fn letters_run_along_the_edge_of_the_square() {
        for i in 0..64 {
            let to = along(i as f32 * 0.1);
            assert!((to.abs().max_element() - (RADIUS - INSET)).abs() < 0.01);
        }
        assert!(along(0.0).y < 0.0 && along(std::f32::consts::FRAC_PI_2).x > 0.0);
    }

    #[test]
    fn every_card_fits_its_room() {
        assert_eq!(SHAPES.len(), CARDS.len());
        for shape in &SHAPES {
            let drawn = shape.drawn(1.0, true);
            let n = drawn.size.z as usize;
            assert!((3..=CORNERS).contains(&n));
            for p in drawn.frame[..n].iter().chain(&drawn.bar) {
                // The gold line is 0.75 to either side. A hair less than 1, for the arc ends where cosine is not quite nought.
                assert!(p.x > 0.99 && p.y > 0.99 && p.x <= CARD.x - 1.0 && p.y <= CARD.y - 1.0, "{p}");
            }
        }
    }

    /// The picture and the number here are made by two programs. Two dots to a metre.
    #[test]
    fn every_map_is_there_and_as_wide_as_is_said_here() {
        for area in MAPS {
            let picture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/maps/{area}.jpg"));
            assert_eq!(image::image_dimensions(&picture).unwrap(), (HALF as u32 * 4, HALF as u32 * 4), "{area}");
        }
    }
}
