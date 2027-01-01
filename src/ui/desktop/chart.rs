//! The map top left and the card bottom left (note 69), both right in their corners. H hides both, and so does the settings page.
//! The map is a picture painted beforehand, `assets/maps/<area>.jpg` by `scripts/look/minimap.py`, never the
//! world a second time; `chart.wesl` turns it and draws the marks. `card.wesl` draws the card's shape.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui::{UiTransform, Val2};

use super::curtain::Curtain;
use super::hud::Stopgap;
use super::Panel;
use super::keep::Kept;
use super::look::{Theme, glass, muted, rim, gold, pearl, bold, font, shadow};
use super::studio::Studio;
use super::talk::Stack;
use crate::area::{AreaHandles, Places};
use crate::messages::{ToGame, ToUi};
use crate::ready::{Trial, Unseen};
use crate::switches::Switches;

/// As in `scripts/look/minimap.py`: so many metres to every side of zero.
const HALF: f32 = 288.0;
/// Areas that have a picture.
const MAPS: [&str; 1] = ["island_cove"];
/// Metres from the middle to the edge.
const SEEN: f32 = 95.0;
/// In points: the whole, with its frame, and half the map in it; how far in from that the letters run;
/// and how far map and card stay from the edges of the screen.
pub(super) const WIDE: f32 = 184.0;
const RADIUS: f32 = 89.0;
const INSET: f32 = 15.0;
pub(super) const EDGE: f32 = 8.0;
/// As many as `chart.wesl` has room for.
const MOST: usize = 40;
/// Which of the named places get a mark: those one goes to, not every step and ledge on the way.
const SHOWN: [&str; 12] = ["dock", "porch", "workshop", "clearing", "headland", "strand", "eastfield", "seaview", "pond", "cave", "camp", "giants"];
/// How far up the agents' words stand, with the card under them and without.
const TALK: [f32; 2] = [64.0, 124.0];
/// Seconds for which what was lost still shows.
const STAYS: f32 = 0.5;

#[derive(ShaderType, Debug, Clone, PartialEq)]
struct Drawn {
    here: Vec4,
    ship: Vec4,
    size: Vec4,
    marks: [Vec4; MOST],
    look: Look,
}

/// The colors of the look, as the shaders want them.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
struct Look {
    /// What is lit; and 1 with the terminal look, 0 with the frames of worn metal.
    lit: Vec4,
    line: Vec4,
    ground: Vec4,
}

impl Look {
    fn now(terminal: bool) -> Self {
        let color = |c: Color| c.to_linear().to_vec4();
        Self { lit: color(gold()).truncate().extend(f32::from(u8::from(terminal))), line: color(rim()), ground: color(glass()) }
    }
}

#[derive(ShaderType, Debug, Clone, PartialEq)]
struct CardDrawn {
    /// How wide and high its room is; 1 with the bar; how well one is, 0 to 1.
    size: Vec4,
    /// x: how well one was a moment ago.
    was: Vec4,
    look: Look,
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

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct CardPaint {
    #[uniform(0)]
    drawn: CardDrawn,
    /// Who looks out of it: nobody in particular, until one has made somebody.
    #[texture(1)]
    #[sampler(2)]
    someone: Handle<Image>,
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
    /// How well one is, 0 to 1, and in the picture before.
    left: f32,
    had: f32,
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
struct Name;

pub struct ChartPlugin;

impl Plugin for ChartPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Known { left: 1.0, had: 1.0, ..default() })
            .add_plugins((UiMaterialPlugin::<Chart>::default(), UiMaterialPlugin::<CardPaint>::default()))
            .add_systems(Startup, setup)
            .add_systems(Update, (dress, hear, show, fare, portray).chain())
            .add_systems(PostUpdate, turn.after(crate::ui::report_chart).before(bevy::ui::UiSystems::Layout))
            .add_systems(Update, also_in_front.run_if(|unseen: Option<Res<Unseen>>, switches: Option<Res<Switches>>| unseen.is_some_and(|u| u.0) && switches.is_some_and(|s| s.on("all_programs"))));
    }
}

/// Map and card are drawn by the world's camera, or by a plain one in front when the world goes into a picture of its own
/// (`finer.rs`): for that one the card needs other programs. The loader's camera is as plain, so they are asked for behind the loader.
fn also_in_front(mut commands: Commands, plain: Query<Entity, With<Stopgap>>, map: Query<&MaterialNode<Chart>, With<Map>>, card: Query<&MaterialNode<CardPaint>, With<Card>>, mut done: Local<Option<Entity>>) {
    let (Some(camera), Some(map), Some(card)) = (plain.iter().next(), map.iter().next(), card.iter().next()) else { return };
    if done.replace(camera) == Some(camera) {
        return;
    }
    let speck = (Trial, UiTargetCamera(camera), GlobalZIndex(i32::MIN), Node { position_type: PositionType::Absolute, width: px(1), height: px(1), ..default() });
    commands.spawn((speck.clone(), MaterialNode(map.0.clone())));
    commands.spawn((speck, MaterialNode(card.0.clone())));
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, mut charts: ResMut<Assets<Chart>>, mut cards: ResMut<Assets<CardPaint>>) {
    let drawn = Drawn { here: Vec4::ZERO, ship: Vec4::ZERO, size: Vec4::new(HALF, WIDE, RADIUS, 0.0), marks: [Vec4::ZERO; MOST], look: Look::now(false) };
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
        let (face, color) = if at == 0.0 { (bold(16.0), gold()) } else { (bold(13.0), pearl()) };
        commands.spawn((ChildOf(map), Letter(at), UiTransform::default(), Node { position_type: PositionType::Absolute, ..default() }, children![(Text::new(letter), face, TextColor(color), shadow())]));
    }
    card(&mut commands, &assets, &mut cards, false);
}

/// The other look has a larger card with more to read on it.
fn dress(mut commands: Commands, theme: Res<Theme>, assets: Res<AssetServer>, mut cards: ResMut<Assets<CardPaint>>, old: Query<Entity, With<Card>>, mut now: Local<bool>) {
    if *now != theme.terminal() {
        *now = theme.terminal();
        old.iter().for_each(|e| commands.entity(e).despawn());
        card(&mut commands, &assets, &mut cards, *now);
    }
}

fn card(commands: &mut Commands, assets: &AssetServer, cards: &mut Assets<CardPaint>, terminal: bool) {
    let room = if terminal { TILE } else { CARD };
    let shape = cards.add(CardPaint { drawn: CardDrawn { size: room.extend(0.0).extend(1.0), was: Vec4::X, look: Look::now(terminal) }, someone: assets.load("maps/nobody.png") });
    let card = commands
        .spawn((
            Card,
            GlobalZIndex(16),
            Visibility::Hidden,
            Node { position_type: PositionType::Absolute, left: px(EDGE), bottom: px(EDGE), width: px(room.x), height: px(room.y), ..default() },
            MaterialNode(shape),
        ))
        .id();
    let at = |left: f32, bottom: f32| Node { position_type: PositionType::Absolute, left: px(left), bottom: px(bottom), ..default() };
    if !terminal {
        commands.spawn((ChildOf(card), InHand, Text::new(""), font(14.0), TextColor(pearl()), shadow(), at(WORDS.x, WORDS.y)));
        return;
    }
    commands.spawn((ChildOf(card), Name, Text::new(""), bold(15.0), TextColor(gold()), at(ROWS.x, ROWS.y + 40.0)));
    commands.spawn((ChildOf(card), Text::new("holds"), font(14.0), TextColor(muted()), at(ROWS.x, ROWS.y + 20.0)));
    commands.spawn((ChildOf(card), InHand, Text::new(""), font(14.0), TextColor(pearl()), TextLayout::no_wrap(), at(ROWS.x + 60.0, ROWS.y + 20.0)));
    commands.spawn((ChildOf(card), Text::new("health"), font(14.0), TextColor(muted()), at(ROWS.x, ROWS.y)));
}

/// Along the square's edge, a little in, that way from its middle.
fn along(way: f32) -> Vec2 {
    let to = Vec2::new(way.sin(), -way.cos());
    to * (RADIUS - INSET) / to.abs().max_element()
}

/// The card's room, in points, and where the words in its bar begin: from its lower left corner. Its shape is in `card.wesl`.
const CARD: Vec2 = Vec2::new(250.0, 84.0);
const WORDS: Vec2 = Vec2::new(83.0, 8.0);
/// The same of the terminal look: three lines, the lowest one here.
const TILE: Vec2 = Vec2::new(330.0, 108.0);
const ROWS: Vec2 = Vec2::new(116.0, 7.0);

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
            ToUi::Health { left, .. } => known.left = *left,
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
    (panel, curtain): (Res<Panel>, Res<Curtain>),
    known: Res<Known>,
    switches: Option<Res<Switches>>,
    (charts, assets): (Res<Assets<Chart>>, Res<AssetServer>),
    island: Single<&MaterialNode<Chart>, With<Map>>,
    mut parts: ParamSet<(Single<&mut Visibility, With<Map>>, Single<&mut Visibility, With<Card>>)>,
    (theme, sound): (Res<Theme>, Res<super::waves::Last>),
    mut hand: Single<&mut Text, With<InHand>>,
    mut name: Query<&mut Text, (With<Name>, Without<InHand>)>,
    mut talk: Single<&mut Node, With<Stack>>,
) {
    let wanted = kept.chart && !sound.seen() && switches.as_ref().is_none_or(|switches| switches.on("chart")) && !known.area.is_empty();
    // Without its picture the map's letters would hang in the sky by themselves.
    let painted = charts.get(&island.0).is_some_and(|c| assets.is_loaded(&c.island));
    // As the compass: not under the menu. The card makes way for whatever is open at the bottom.
    let map = wanted && painted && MAPS.contains(&known.area.as_str()) && (curtain.hides() || !matches!(*panel, Panel::Arriving | Panel::Failed(_) | Panel::Paused | Panel::Picture | Panel::Person | Panel::Bag));
    let card = wanted && (curtain.hides() || matches!(*panel, Panel::None));
    let seen = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
    parts.p0().set_if_neq(seen(map));
    parts.p1().set_if_neq(seen(card));
    let up = px(TALK[wanted as usize]);
    if talk.bottom != up {
        talk.bottom = up;
    }
    if theme.terminal() {
        for mut name in &mut name {
            name.set_if_neq(Text(mine(&kept, switches.as_deref()).unwrap_or_else(|| "you".into())));
        }
        hand.set_if_neq(Text(known.hand.as_deref().map_or("nothing".into(), str::to_lowercase)));
        return;
    }
    hand.set_if_neq(Text(known.hand.clone().or_else(|| mine(&kept, switches.as_deref())).unwrap_or_default()));
}

/// The name one has given oneself, if the character page is on.
fn mine(kept: &Kept, switches: Option<&Switches>) -> Option<String> {
    (switches.is_some_and(|s| s.on("person_page")) && kept.someone.made && !kept.someone.name.is_empty()).then(|| kept.someone.name.clone())
}

/// The portrait, once it has been taken.
fn portray(switches: Option<Res<Switches>>, studio: Res<Studio>, assets: Res<AssetServer>, card: Single<&MaterialNode<CardPaint>, With<Card>>, mut paints: ResMut<Assets<CardPaint>>, mut now: Local<Option<AssetId<CardPaint>>>) {
    let to = studio.taken && switches.is_some_and(|s| s.on("person_page"));
    if to != (*now == Some(card.0.id()))
        && let Some(mut paint) = paints.get_mut(&card.0)
    {
        *now = to.then(|| card.0.id());
        paint.someone = if to { studio.small.clone() } else { assets.load("maps/nobody.png") };
    }
}

/// The bar is there for what it says: what one carries, else one's name, and a line of how well one is when something hurt.
fn fare(time: Res<Time>, mut known: ResMut<Known>, kept: Res<Kept>, switches: Option<Res<Switches>>, theme: Res<Theme>, mut was: Local<[f32; 2]>, card: Single<&MaterialNode<CardPaint>, With<Card>>, mut paints: ResMut<Assets<CardPaint>>) {
    // What was lost stays pale for a moment, then runs after the rest.
    let now = known.left;
    let [had, since] = &mut *was;
    *since = if now < known.had { 0.0 } else { *since + time.delta_secs() };
    *had = if *since < STAYS { *had } else { *had - time.delta_secs() }.max(now);
    let terminal = theme.terminal();
    let short = *had < 1.0;
    // In small steps, for every one is sent to the card anew.
    let step = |part: f32| (part * 160.0).ceil() / 160.0;
    let size = if terminal { TILE } else { CARD }.extend(f32::from(u8::from(terminal || short || known.hand.is_some() || mine(&kept, switches.as_deref()).is_some()))).extend(step(now));
    let drawn = CardDrawn { size, was: Vec4::X * step(*had), look: Look::now(terminal) };
    known.had = now;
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
    (kept, theme): (Res<Kept>, Res<Theme>),
    named: Res<Assets<Places>>,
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
    let places = handles.as_ref().and_then(|h| named.get(&h.places)).into_iter().flat_map(|l| SHOWN.iter().filter_map(|name| l.places.get(*name))).map(|p| Vec2::new(p.target[0], p.target[2]));
    let (n, marks) = marks(places, if kept.chart_notes { &known.notes } else { &[] });
    let drawn = Drawn {
        here: known.here.extend(SEEN),
        ship: known.ship.map_or(Vec4::ZERO, |s| Vec3::from(s).extend(1.0)),
        size: Vec4::new(HALF, WIDE, RADIUS, n as f32),
        marks,
        look: Look::now(theme.terminal()),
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
    fn map_and_card_are_tried_out_once_before_the_loaders_camera() {
        let mut app = App::new();
        app.add_systems(Update, also_in_front);
        app.world_mut().spawn((Map, MaterialNode::<Chart>(default())));
        app.world_mut().spawn((Card, MaterialNode::<CardPaint>(default())));
        let tried = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            (world.query_filtered::<&UiTargetCamera, (With<Trial>, With<MaterialNode<Chart>>)>().iter(world).count(), world.query_filtered::<&UiTargetCamera, (With<Trial>, With<MaterialNode<CardPaint>>)>().iter(world).count())
        };
        assert_eq!(tried(&mut app), (0, 0));
        app.world_mut().spawn(Stopgap);
        assert_eq!((tried(&mut app), tried(&mut app)), ((1, 1), (1, 1)));
    }

    #[test]
    fn things_are_called_what_one_would_say() {
        assert_eq!(called("Loose_Oil_Can.002"), "Oil can");
        assert_eq!(called("Lantern"), "Lantern");
        assert_eq!(called("War_Hammer"), "War hammer");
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

    /// The picture and the number here are made by two programs. Two dots to a metre.
    #[test]
    fn every_map_is_there_and_as_wide_as_is_said_here() {
        for area in MAPS {
            let picture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/maps/{area}.jpg"));
            assert_eq!(image::image_dimensions(&picture).unwrap(), (HALF as u32 * 4, HALF as u32 * 4), "{area}");
        }
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(hear).initialize(&mut world);
        _ = IntoSystem::into_system(dress).initialize(&mut world);
        _ = IntoSystem::into_system(show).initialize(&mut world);
        _ = IntoSystem::into_system(fare).initialize(&mut world);
        _ = IntoSystem::into_system(portray).initialize(&mut world);
        _ = IntoSystem::into_system(turn).initialize(&mut world);
    }
}
