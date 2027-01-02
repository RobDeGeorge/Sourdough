//! What one carries (note 95): I opens and shuts it, the world goes on behind. Left all things as little pictures, right the chosen
//! one large and turning, below what one wears. Arrows and mouse choose, Enter or a click takes it in hand or puts it away, 1 to 9
//! give it that number; while playing the number brings it. Switch `bag`.
//!
//! The little pictures are made beforehand (`scripts/bag_pictures.py`). The large one is drawn in a dark room of its own under the
//! world, which is there only while the page is open. Which things there are is in `THINGS`; which are carried in `crate::bag`.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;

use super::Panel;
use super::folk::{FEET, HATS};
use super::keep::Kept;
use super::look::{Act, Sheet, Theme, bold, font, frame, gold, ink, muted, pearl, rim, window, words};
use super::someone::{Style, TOPS};
use crate::bag::{Bag, NUMBERS, PLACES};
use crate::messages::{ToGame, ToUi};
use crate::switches::Switches;

const CELL: f32 = 122.0;
const GAP: f32 = 9.0;
const WIDE: usize = 4;
/// The large picture, in points; it has twice as many dots each way.
const PICTURE: Vec2 = Vec2::new(430.0, 292.0);
/// The page is the frame of all pages (note 163), and the part with the words is as high whatever is chosen (note 116): four
/// lines, twice as much as the longest needs.
const TITLE: f32 = 32.0;
const ABOUT: f32 = 92.0;
const WORN_HIGH: f32 = 44.0;
/// Radians it turns in a second.
const TURNS: f32 = 0.55;
/// After the last place: what one wears.
const WORN: usize = PLACES;

/// Under everything, beside the room of the character page, and on a layer nobody else sees.
const ROOM: Vec3 = Vec3::new(60.0, -600.0, 0.0);
const LAYER: RenderLayers = RenderLayers::layer(15);
const DARK: Color = Color::linear_rgb(0.0085, 0.0068, 0.0105);

struct Thing {
    /// As the world calls it, and as its picture is called.
    id: &'static str,
    says: &'static str,
    about: &'static str,
    file: &'static str,
    /// The beginnings of the names of its nodes: a file may hold more, a beam or a rack.
    nodes: &'static str,
    /// Radians it is tilted, forward and to the side, and turned as the page opens.
    held: [f32; 3],
}

const THINGS: [Thing; 6] = [
    Thing { id: "Sword", says: "Sword", about: "Long and light. Quick to strike and quick to block.", file: "sword", nodes: "Sword", held: [0.0, -0.785, 0.44] },
    Thing { id: "Axe", says: "Axe", about: "Slower than the sword, and it bites deeper.", file: "axe", nodes: "Axe", held: [0.0, -0.785, 0.44] },
    Thing { id: "Hammer", says: "War Hammer", about: "Heavy. What it hits stays hit.", file: "hammer", nodes: "Hammer", held: [0.0, -0.785, 0.44] },
    Thing { id: "Portal_Gun", says: "Portal Gun", about: "Two doors, one blue and one orange. What goes in at one comes out at the other.", file: "portal-gun", nodes: "Portal_", held: [0.24, 0.0, 1.08] },
    Thing { id: "Laser_Rifle", says: "Laser Rifle", about: "Hits far away, and at once. It has a scope.", file: "laser-rifle", nodes: "Laser_Rifle", held: [0.24, 0.0, 1.22] },
    Thing { id: "Hop_Glass", says: "Hop Glass", about: "Throw it, and where it breaks you stand a moment later.", file: "hop-glass", nodes: "Hop_Glass", held: [0.45, 0.30, 0.44] },
];

fn thing(id: &str) -> Option<&'static Thing> {
    THINGS.iter().find(|t| t.id == id)
}

#[derive(Resource, Default)]
struct Page {
    open: bool,
    /// Which place is chosen, or `WORN`.
    at: usize,
    hand: Option<String>,
    /// The world has been told what was carried when the game was left.
    told: bool,
    turn: f32,
}

#[derive(Resource)]
struct Pictures {
    large: Handle<Image>,
    small: [Handle<Image>; THINGS.len()],
}

/// The whole page, made anew when anything on it is another.
#[derive(Component)]
struct Whole;
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Press {
    Place(usize),
    Hand,
}
/// What never moves and never grows.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Stays {
    Page,
    Left,
    Right,
    Picture,
    Title,
    About,
    /// The first line under the words.
    Does,
}
/// The room and all in it.
#[derive(Component)]
struct Room;
#[derive(Component)]
struct Turns(&'static Thing);

pub struct BagPlugin;

impl Plugin for BagPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Page>()
            .add_systems(Startup, setup)
            .add_systems(Update, (hear, numbers, (open, keys, mouse, lay_out, furnish, turn).chain().in_set(super::Pages)).chain().after(super::press_keys));
    }
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let large = images.add(Image::new_target_texture(PICTURE.x as u32 * 2, PICTURE.y as u32 * 2, TextureFormat::Bgra8UnormSrgb, None));
    commands.insert_resource(Pictures { large, small: THINGS.map(|t| assets.load(format!("bag/{}.png", t.id))) });
}

fn hear(mut events: MessageReader<ToUi>, mut kept: ResMut<Kept>, mut page: ResMut<Page>, mut panel: ResMut<Panel>, mut game: MessageWriter<ToGame>) {
    for event in events.read() {
        match event {
            ToUi::Ready { .. } if !page.told => {
                page.told = true;
                // `MINDTIDE_OPEN=bag`: for a picture, with all there is.
                let shown = super::opened().0 == "bag";
                let what = if shown { THINGS.map(|t| t.id.to_owned()).to_vec() } else { kept.bag.names() };
                game.write(ToGame::Carry { what });
                if shown {
                    *panel = Panel::Bag;
                }
            }
            ToUi::Carries { what, hand } => {
                let mut bag = kept.bag.clone();
                bag.follow(what);
                if bag != kept.bag {
                    kept.bag = bag;
                }
                if page.hand != *hand {
                    page.hand.clone_from(hand);
                }
            }
            _ => {}
        }
    }
}

const DIGITS: [[KeyCode; 2]; NUMBERS] = [
    [KeyCode::Digit1, KeyCode::Numpad1],
    [KeyCode::Digit2, KeyCode::Numpad2],
    [KeyCode::Digit3, KeyCode::Numpad3],
    [KeyCode::Digit4, KeyCode::Numpad4],
    [KeyCode::Digit5, KeyCode::Numpad5],
    [KeyCode::Digit6, KeyCode::Numpad6],
    [KeyCode::Digit7, KeyCode::Numpad7],
    [KeyCode::Digit8, KeyCode::Numpad8],
    [KeyCode::Digit9, KeyCode::Numpad9],
];

fn digit(keys: &ButtonInput<KeyCode>) -> Option<usize> {
    DIGITS.iter().position(|both| keys.any_just_pressed(*both))
}

/// Into the hand, or if it is there already, away.
fn takes(what: &str, hand: Option<&str>) -> ToGame {
    ToGame::InHand { what: (hand != Some(what)).then(|| what.to_owned()) }
}

/// While one plays.
fn numbers(keys: Res<ButtonInput<KeyCode>>, panel: Res<Panel>, switches: Option<Res<Switches>>, kept: Res<Kept>, page: Res<Page>, mut game: MessageWriter<ToGame>) {
    if matches!(*panel, Panel::None)
        && !page.open
        && switches.is_none_or(|switches| switches.on("bag"))
        && let Some(what) = digit(&keys).and_then(|n| kept.bag.numbers[n].as_deref())
    {
        game.write(takes(what, page.hand.as_deref()));
    }
}

fn open(panel: Res<Panel>, kept: Res<Kept>, mut page: ResMut<Page>) {
    let now = matches!(*panel, Panel::Bag);
    if now == page.open {
        return;
    }
    page.open = now;
    if now {
        // At what is in the hand, or the first there is.
        let at = |what: &str| kept.bag.places.iter().position(|p| p.as_ref().is_some_and(|s| s.what == what));
        page.at = page.hand.as_deref().and_then(at).or_else(|| kept.bag.places.iter().position(Option::is_some)).unwrap_or(0);
        page.turn = 0.0;
    }
}

/// Where an arrow leads: across and down the places, and under them to what one wears.
fn step(at: usize, across: i32, down: i32) -> usize {
    if at == WORN {
        return if down < 0 { PLACES - WIDE } else { WORN };
    }
    let (x, y) = ((at % WIDE) as i32 + across, (at / WIDE) as i32 + down);
    if y >= (PLACES / WIDE) as i32 {
        return WORN;
    }
    y.max(0) as usize * WIDE + x.clamp(0, WIDE as i32 - 1) as usize
}

fn chosen(bag: &Bag, at: usize) -> Option<&str> {
    bag.places.get(at)?.as_ref().map(|s| s.what.as_str())
}

fn keys(keys: Res<ButtonInput<KeyCode>>, mut page: ResMut<Page>, mut kept: ResMut<Kept>, mut game: MessageWriter<ToGame>, mut acts: MessageWriter<Act>) {
    if !page.open {
        return;
    }
    let way = |on, back| keys.just_pressed(on) as i32 - keys.just_pressed(back) as i32;
    let to = step(page.at, way(KeyCode::ArrowRight, KeyCode::ArrowLeft), way(KeyCode::ArrowDown, KeyCode::ArrowUp));
    if to != page.at {
        page.at = to;
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        if page.at == WORN {
            acts.write(Act::OpenPerson);
        } else if let Some(what) = chosen(&kept.bag, page.at) {
            game.write(takes(what, page.hand.as_deref()));
        }
    }
    if let Some(n) = digit(&keys)
        && let Some(what) = chosen(&kept.bag, page.at).map(str::to_owned)
    {
        kept.bag.number(n, &what);
    }
}

fn mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    button: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&Press, &ComputedNode, &UiGlobalTransform)>,
    kept: Res<Kept>,
    mut page: ResMut<Page>,
    mut game: MessageWriter<ToGame>,
    mut acts: MessageWriter<Act>,
    mut was: Local<Option<Vec2>>,
) {
    let at = window.filter(|w| w.focused && page.open).and_then(|w| w.physical_cursor_position());
    let before = std::mem::replace(&mut *was, at);
    // What the mouse only lies on does not take the choice from the arrows; and the first picture is not a move.
    let (Some(at), Some(before)) = (at, before) else { return };
    let Some(press) = buttons.iter().find(|(_, node, place)| node.contains_point(**place, at)).map(|b| *b.0) else { return };
    let click = button.just_pressed(MouseButton::Left);
    if let Press::Place(i) = press
        && (click || at != before)
        && page.at != i
    {
        page.at = i;
    }
    if !click {
        return;
    }
    if page.at == WORN {
        acts.write(Act::OpenPerson);
    } else if let Some(what) = chosen(&kept.bag, page.at) {
        game.write(takes(what, page.hand.as_deref()));
    }
}

fn says(styles: &[Style], id: &str) -> &'static str {
    styles.iter().find(|s| s.id == id).map_or("None", |s| s.says)
}

/// What of all this is to be seen: if that is the same, nothing is made anew.
#[derive(PartialEq, Clone)]
struct Seen {
    bag: Bag,
    at: usize,
    hand: Option<String>,
    worn: [&'static str; 3],
    theme: Theme,
}

fn lay_out(mut commands: Commands, page: Res<Page>, kept: Res<Kept>, theme: Res<Theme>, pictures: Res<Pictures>, whole: Query<Entity, With<Whole>>, mut shown: Local<Option<Seen>>) {
    if !page.open {
        if shown.take().is_some() {
            whole.iter().for_each(|e| commands.entity(e).despawn());
        }
        return;
    }
    if shown.is_some() && !(page.is_changed() || kept.is_changed() || theme.is_changed()) {
        return;
    }
    let folk = super::maker::folk_of(&kept);
    let worn = folk.now().map_or(["None"; 3], |who| [says(&HATS, &who.hat.is), says(&TOPS, &who.top.is), says(&FEET, &who.feet.is)]);
    let now = Seen { bag: kept.bag.clone(), at: page.at, hand: page.hand.clone(), worn, theme: *theme };
    if shown.as_ref() == Some(&now) {
        return;
    }
    whole.iter().for_each(|e| commands.entity(e).despawn());
    draw(&mut commands, &now, &tells(&now), &pictures);
    *shown = Some(now);
}

/// What is said of the chosen place, and what can be done there: how it is said, the key, and whether a click does it.
struct Tells {
    title: String,
    about: String,
    does: Vec<(&'static str, &'static str, bool)>,
}

fn tells(now: &Seen) -> Tells {
    if now.at == WORN {
        return Tells { title: "What you wear".into(), about: "Hat, clothes and boots belong to your figure and are changed there.".into(), does: vec![("To your figure", "Enter", true)] };
    }
    if let Some(what) = chosen(&now.bag, now.at) {
        let known = thing(what);
        let take = if now.hand.as_deref() == Some(what) { "Put away" } else { "Take in hand" };
        return Tells {
            title: known.map_or_else(|| what.replace('_', " "), |t| t.says.into()),
            about: known.map_or("", |t| t.about).into(),
            does: vec![(take, "Enter", true), ("Set on a number", "1 to 9", false), ("Lay down where it belongs, outside", "G", false)],
        };
    }
    let free = PLACES - now.bag.many();
    if free == PLACES {
        return Tells { title: "Nothing yet".into(), about: "Look at a thing and press G to take it along.".into(), does: vec![] };
    }
    Tells { title: "An empty place".into(), about: format!("{free} {} free. Look at a thing and press G to take it along.", if free == 1 { "place is" } else { "places are" }), does: vec![] }
}

fn draw(commands: &mut Commands, now: &Seen, tells: &Tells, pictures: &Pictures) {
    let whole = commands
        .spawn((Whole, Sheet { always: true }, GlobalZIndex(43), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }))
        .id();
    let sheet = frame(commands, whole);
    let page = window(commands, sheet, &format!("bag  {} of {PLACES}", now.bag.many()), true, Node { width: percent(100), height: percent(100), ..default() });
    commands.entity(page).insert(Stays::Page);
    let halves = commands.spawn((ChildOf(page), Node { justify_content: JustifyContent::SpaceEvenly, column_gap: px(26), padding: UiRect::axes(px(8), px(8)), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), ..default() })).id();
    // ---- the things
    let grid_wide = WIDE as f32 * CELL + (WIDE - 1) as f32 * GAP;
    let left = commands.spawn((ChildOf(halves), Stays::Left, Node { width: px(grid_wide), flex_direction: FlexDirection::Column, flex_shrink: 0.0, ..default() })).id();
    let grid = commands.spawn((ChildOf(left), Node { flex_wrap: FlexWrap::Wrap, column_gap: px(GAP), row_gap: px(GAP), ..default() })).id();
    for (i, stack) in now.bag.places.iter().enumerate() {
        let on = i == now.at;
        let cell = commands
            .spawn((
                ChildOf(grid),
                Press::Place(i),
                BorderColor::from(if on { gold() } else { rim() }),
                BackgroundColor(if on { gold().with_alpha(0.12) } else { ink().with_alpha(0.45) }),
                Node { width: px(CELL), height: px(CELL), border: UiRect::all(px(if on { 2.0 } else { 1.0 })), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            ))
            .id();
        let Some(stack) = stack else { continue };
        match THINGS.iter().position(|t| t.id == stack.what) {
            Some(t) => commands.spawn((ChildOf(cell), ImageNode::new(pictures.small[t].clone()), Node { width: px(CELL - 14.0), height: px(CELL - 14.0), ..default() })),
            // Something from a later game: it keeps its place.
            None => commands.spawn((ChildOf(cell), words(stack.what.replace('_', " "), 13.0, muted()))),
        };
        let corner = |right: bool, low: bool| {
            let to = |yes| if yes { px(3) } else { auto() };
            Node { position_type: PositionType::Absolute, left: to(!right), right: to(right), top: to(!low), bottom: to(low), padding: UiRect::horizontal(px(4)), ..default() }
        };
        if let Some(n) = now.bag.number_of(&stack.what) {
            commands.spawn((ChildOf(cell), corner(false, false), children![(Text::new(format!("{}", n + 1)), bold(15.0), TextColor(if on { gold() } else { muted() }))]));
        }
        if stack.many > 1 {
            commands.spawn((ChildOf(cell), corner(true, false), children![(Text::new(format!("{}", stack.many)), font(14.0), TextColor(pearl()))]));
        }
        if now.hand.as_deref() == Some(stack.what.as_str()) {
            commands.spawn((ChildOf(cell), corner(true, true), BackgroundColor(gold()), children![(Text::new("hand"), bold(13.0), TextColor(ink()))]));
        }
    }
    // ---- what one wears
    let on = now.at == WORN;
    let worn = commands
        .spawn((
            ChildOf(left),
            Press::Place(WORN),
            BorderColor::from(if on { gold() } else { rim() }),
            Node { height: px(WORN_HIGH), margin: UiRect::top(px(14)), padding: UiRect::horizontal(px(12)), border: UiRect::all(px(if on { 2.0 } else { 1.0 })), align_items: AlignItems::Center, column_gap: px(12), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() },
        ))
        .id();
    commands.spawn((ChildOf(worn), (Text::new("worn"), bold(15.0), TextColor(gold()))));
    for (what, is) in ["hat", "top", "feet"].into_iter().zip(now.worn) {
        commands.spawn((ChildOf(worn), words(what, 14.0, muted()), TextLayout::no_wrap()));
        commands.spawn((ChildOf(worn), words(is, 14.0, pearl()), TextLayout::no_wrap()));
    }
    // ---- the chosen one
    let right = commands.spawn((ChildOf(halves), Stays::Right, Node { width: px(PICTURE.x), flex_direction: FlexDirection::Column, flex_shrink: 0.0, ..default() })).id();
    let frame = commands.spawn((ChildOf(right), Stays::Picture, BorderColor::from(rim()), Node { width: px(PICTURE.x), height: px(PICTURE.y), border: UiRect::all(px(1)), margin: UiRect::bottom(px(12)), flex_shrink: 0.0, ..default() })).id();
    if chosen(&now.bag, now.at).and_then(thing).is_some() {
        commands.spawn((ChildOf(frame), ImageNode::new(pictures.large.clone()), Node { width: percent(100), height: percent(100), ..default() }));
    }
    let cut = |high: f32| Node { width: percent(100), height: px(high), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() };
    commands.spawn((ChildOf(right), Stays::Title, cut(TITLE), children![(Text::new(&tells.title), bold(24.0), TextColor(gold()), TextLayout::no_wrap())]));
    commands.spawn((ChildOf(right), Stays::About, Node { margin: UiRect::vertical(px(4)), ..cut(ABOUT) }, children![words(&tells.about, 15.0, pearl())]));
    for (i, &(says, key, press)) in tells.does.iter().enumerate() {
        let row = commands
            .spawn((ChildOf(right), BackgroundColor(if press { gold() } else { Color::NONE }), Node { padding: UiRect::axes(px(8), px(4)), margin: UiRect::top(px(6)), justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..default() }))
            .id();
        if press {
            commands.entity(row).insert(Press::Hand);
        }
        if i == 0 {
            commands.entity(row).insert(Stays::Does);
        }
        let face = || if press { bold(15.0) } else { font(15.0) };
        commands.spawn((ChildOf(row), Text::new(says), face(), TextColor(if press { ink() } else { pearl() })));
        commands.spawn((ChildOf(row), Text::new(key), face(), TextColor(if press { ink() } else { muted() })));
    }
    commands.spawn((ChildOf(page), words("arrows or mouse   Tab or Esc closes", 13.0, muted()), Node { margin: UiRect::left(px(8)), flex_shrink: 0.0, ..default() }));
}

/// The room with the chosen thing in it: there while the page shows one, and gone with it.
#[allow(clippy::too_many_arguments)]
fn furnish(
    mut commands: Commands,
    page: Res<Page>,
    kept: Res<Kept>,
    pictures: Res<Pictures>,
    assets: Res<AssetServer>,
    (files, nodes, shapes, meshes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<Mesh>>),
    rooms: Query<Entity, With<Room>>,
    there: Query<(Entity, &Turns)>,
    mut coming: Local<Option<(&'static str, Handle<Gltf>)>>,
) {
    let wants = page.open.then(|| chosen(&kept.bag, page.at).and_then(thing)).flatten();
    let Some(wants) = wants else {
        *coming = None;
        rooms.iter().for_each(|e| commands.entity(e).despawn());
        return;
    };
    if there.iter().any(|(_, t)| t.0.id == wants.id) {
        return;
    }
    if rooms.is_empty() {
        lamps_and_eye(&mut commands, pictures.large.clone());
    }
    // What was there goes at once: nobody is to see the sword under the name of the axe.
    there.iter().for_each(|(e, _)| commands.entity(e).despawn());
    if coming.as_ref().is_none_or(|c| c.0 != wants.id) {
        *coming = Some((wants.id, assets.load(format!("things/{}.glb", wants.file))));
    }
    let Some((_, file)) = coming.as_ref() else { return };
    if !assets.is_loaded_with_dependencies(file) {
        return;
    }
    let Some(gltf) = files.get(file) else { return };
    let mut parts = vec![];
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    for node in gltf.nodes.iter().filter_map(|n| nodes.get(n)).filter(|n| n.name.starts_with(wants.nodes)) {
        for part in node.mesh.as_ref().and_then(|m| shapes.get(m)).into_iter().flat_map(|m| &m.primitives) {
            // The engine's own paint for it, as the character page has it: the world's needs the world's light.
            let Some(paint) = part.material.as_ref().and_then(|m| m.path()).map(|p| assets.load::<StandardMaterial>(format!("{p}/std"))) else { continue };
            for at in meshes.get(&part.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()).into_iter().flatten() {
                let at = node.transform.transform_point(Vec3::from(*at));
                (low, high) = (low.min(at), high.max(at));
            }
            parts.push((part.mesh.clone(), paint, node.transform));
        }
    }
    // As large as the picture has room for, whichever way it turns.
    let (middle, size) = if low.x <= high.x { ((low + high) / 2.0, 1.0 / (high - low).length().max(0.01)) } else { (Vec3::ZERO, 1.0) };
    let turning = commands.spawn((Room, Turns(wants), Transform::from_translation(ROOM), Visibility::default())).id();
    let inside = commands.spawn((ChildOf(turning), Transform::from_scale(Vec3::splat(size)).with_translation(-middle * size), Visibility::default())).id();
    for (mesh, paint, at) in parts {
        commands.spawn((ChildOf(inside), LAYER, NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(paint), at));
    }
}

fn lamps_and_eye(commands: &mut Commands, picture: Handle<Image>) {
    commands.spawn((
        Room,
        LAYER,
        Camera3d::default(),
        Camera { order: -3, clear_color: ClearColorConfig::Custom(DARK), ..default() },
        RenderTarget::Image(picture.into()),
        Projection::Perspective(PerspectiveProjection { fov: 25f32.to_radians(), near: 0.1, far: 6.0, ..default() }),
        Tonemapping::AcesFitted,
        Msaa::Sample4,
        Transform::from_translation(ROOM + Vec3::new(0.0, 0.22, 2.35)).looking_at(ROOM, Vec3::Y),
    ));
    // The last two are wide and soft: a blade shows only what it mirrors, and was nearly black without them.
    for (at, color, much, size) in [(Vec3::new(-0.9, 1.1, 1.2), [1.0, 0.84, 0.66], 80_000.0, 0.10), (Vec3::new(1.2, 0.2, 1.0), [0.55, 0.70, 1.0], 26_000.0, 0.20), (Vec3::new(0.5, 0.9, -1.1), [1.0, 0.66, 0.36], 45_000.0, 0.05), (Vec3::new(-1.5, -0.1, 1.5), [1.0, 0.93, 0.84], 90_000.0, 0.60), (Vec3::new(0.3, 0.5, 2.3), [0.90, 0.95, 1.0], 90_000.0, 0.50)] {
        commands.spawn((Room, LAYER, PointLight { color: Color::linear_rgb(color[0], color[1], color[2]), intensity: much, range: 6.0, radius: size, shadow_maps_enabled: false, ..default() }, Transform::from_translation(ROOM + at)));
    }
}

fn turn(time: Res<Time<Real>>, mut page: ResMut<Page>, mut there: Query<(&Turns, &mut Transform)>) {
    if there.is_empty() {
        return;
    }
    let page = page.bypass_change_detection();
    page.turn = (page.turn + time.delta_secs().min(0.1) * TURNS).rem_euclid(std::f32::consts::TAU);
    for (thing, mut at) in &mut there {
        let [forward, aside, from] = thing.0.held;
        at.rotation = Quat::from_rotation_y(from + page.turn) * Quat::from_rotation_z(aside) * Quat::from_rotation_x(forward);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thing_has_its_picture_and_its_nodes() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for thing in &THINGS {
            assert_eq!(image::image_dimensions(assets.join(format!("bag/{}.png", thing.id))).unwrap(), (256, 256), "{}", thing.id);
            let glb = std::fs::read(assets.join(format!("things/{}.glb", thing.file))).unwrap();
            let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
            let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
            assert!(said["nodes"].as_array().unwrap().iter().any(|n| n["name"].as_str().is_some_and(|n| n.starts_with(thing.nodes)) && !n["mesh"].is_null()), "{}", thing.id);
        }
    }

    #[test]
    fn arrows_go_over_all_places_and_down_to_what_one_wears() {
        assert_eq!([step(0, 1, 0), step(3, 1, 0), step(0, 0, -1), step(1, 0, 1), step(9, 0, 1), step(WORN, 0, 1), step(WORN, 1, 0), step(WORN, 0, -1)], [1, 3, 0, 5, WORN, WORN, WORN, 8]);
    }

    fn game() -> App {
        let mut app = App::new();
        let mut kept = Kept::default();
        kept.bag.follow(&["Sword".into(), "Axe".into()]);
        app.add_message::<ToGame>().add_message::<ToUi>().add_message::<Act>().init_resource::<ButtonInput<KeyCode>>().insert_resource(kept).init_resource::<Page>().insert_resource(Panel::None);
        app.add_systems(Update, (hear, numbers, open, keys).chain());
        app
    }

    fn tap(app: &mut App, key: KeyCode) -> Vec<Option<String>> {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.world_mut().resource_mut::<Messages<ToGame>>().drain().filter_map(|m| if let ToGame::InHand { what } = m { Some(what) } else { None }).collect()
    }

    #[test]
    fn a_number_brings_its_thing_and_puts_it_away() {
        let mut app = game();
        assert_eq!(tap(&mut app, KeyCode::Digit2), [Some("Axe".into())]);
        app.world_mut().write_message(ToUi::Carries { what: vec!["Sword".into(), "Axe".into()], hand: Some("Axe".into()) });
        assert_eq!(tap(&mut app, KeyCode::Digit2), [None]);
        assert!(tap(&mut app, KeyCode::Digit7).is_empty());
        app.insert_resource(Panel::Note);
        assert!(tap(&mut app, KeyCode::Digit1).is_empty(), "a number in a note is a number");
    }

    #[test]
    fn on_the_page_a_number_is_given_and_enter_takes() {
        let mut app = game();
        app.insert_resource(Panel::Bag);
        app.update();
        assert!(tap(&mut app, KeyCode::ArrowRight).is_empty());
        assert!(tap(&mut app, KeyCode::Digit5).is_empty());
        assert_eq!(app.world().resource::<Kept>().bag.number_of("Axe"), Some(4));
        assert_eq!(tap(&mut app, KeyCode::Enter), [Some("Axe".into())]);
        tap(&mut app, KeyCode::ArrowDown);
        assert!(tap(&mut app, KeyCode::Enter).is_empty(), "there is nothing in that place");
    }

    #[test]
    fn the_world_hears_once_what_was_carried_and_the_bag_follows_it() {
        let mut app = game();
        app.world_mut().write_message(ToUi::Carries { what: vec!["Axe".into()], hand: None });
        app.update();
        assert_eq!(app.world().resource::<Kept>().bag.names(), ["Axe"]);
    }

    /// Note 116: one after the other, every place in every bag, on the owner's narrow window and on a large one, with letters of every
    /// size. The page, its halves, the picture, the words and the places stand where they stood, and the words have room.
    #[test]
    fn the_page_stays_as_it_is_whatever_is_chosen() {

        #[derive(Resource)]
        struct Shown(Seen, bool);

        let bags = [vec![], vec!["Sword"], THINGS.iter().map(|t| t.id).chain(["Something_From_A_Later_Game_With_A_Very_Long_Name"]).collect()];
        for (wide, high) in [(730, 1386), (1280, 689), (2560, 1440)] {
            for dots in [0.8, 1.0, 1.5] {
                let mut app = super::super::look::laid_out((wide, high), dots, Panel::Bag);
                app
                .insert_resource(Shown(Seen { bag: Bag::default(), at: 0, hand: None, worn: ["None"; 3], theme: Theme::default() }, false))
                .insert_resource(Pictures { large: default(), small: std::array::from_fn(|_| default()) })
                .add_systems(Update, |mut commands: Commands, shown: Res<Shown>, pictures: Res<Pictures>, whole: Query<Entity, With<Whole>>| {
                    if !shown.is_changed() {
                        return;
                    }
                    whole.iter().for_each(|e| commands.entity(e).despawn());
                    let mut told = tells(&shown.0);
                    if shown.1 {
                        told.about = format!("{} {}", told.about, told.about);
                    }
                    draw(&mut commands, &shown.0, &told, &pictures);
                });
                let mut first: Option<Vec<(String, Vec2, Vec2)>> = None;
                for things in &bags {
                    let mut bag = Bag::default();
                    bag.follow(&things.iter().map(|t| t.to_string()).collect::<Vec<_>>());
                    for (at, twice, held) in (0..=WORN).flat_map(|at| [(at, false, false), (at, true, true)]) {
                        let worn = if held { [HATS.iter().max_by_key(|h| h.says.len()).unwrap().says, TOPS.iter().max_by_key(|h| h.says.len()).unwrap().says, FEET.iter().max_by_key(|h| h.says.len()).unwrap().says] } else { ["None"; 3] };
                        *app.world_mut().resource_mut::<Shown>() = Shown(Seen { bag: bag.clone(), at, hand: chosen(&bag, at).filter(|_| held).map(str::to_owned), worn, theme: Theme::default() }, twice);
                        (0..3).for_each(|_| app.update());
                        let case = format!("{wide}x{high} at {dots}, {} things, place {at}, twice as long: {twice}", things.len());
                        let world = app.world_mut();
                        let mut now: Vec<_> = world.query::<(&Stays, &ComputedNode, &UiGlobalTransform)>().iter(world).filter(|(s, ..)| **s != Stays::Does).map(|(s, n, p)| (format!("{s:?}"), n.size, p.translation)).collect();
                        now.extend(world.query::<(&Press, &ComputedNode, &UiGlobalTransform)>().iter(world).filter(|(p, ..)| **p != Press::Hand).map(|(s, n, p)| (format!("{s:?}"), n.size, p.translation)));
                        now.sort_by(|a, b| a.0.cmp(&b.0));
                        assert_eq!(now.len(), 6 + PLACES + 1, "{case}");
                        // All of it in the window, and the words in their part of it.
                        let (_, size, place) = now.iter().find(|n| n.0 == "Page").unwrap();
                        let (low, high_) = (*place - *size / 2.0, *place + *size / 2.0);
                        assert!(size.min_element() > 100.0 && low.min_element() >= 0.0 && high_.x <= wide as f32 && high_.y <= high as f32, "{case}: from {low} to {high_}");
                        let (words, room): (Vec<_>, Vec<_>) = world.query::<(&Stays, &ComputedNode, &Children)>().iter(world).filter(|(s, ..)| **s == Stays::About).map(|(_, n, c)| (c[0], n.size)).unzip();
                        let text = world.get::<ComputedNode>(words[0]).unwrap().size;
                        assert!(text.y <= room[0].y + 0.5 && text.x <= room[0].x + 0.5, "{case}: words of {text} in {}", room[0]);
                        // The lowest line of the right half is above the foot of the page.
                        if let Some(first_line) = world.query::<(&Stays, &ComputedNode, &UiGlobalTransform)>().iter(world).find(|(s, ..)| **s == Stays::Does).map(|(_, n, p)| (n.size, p.translation)) {
                            assert!(first_line.1.y + first_line.0.y * 3.6 < high_.y, "{case}: the lines at {} run out of the page at {high_}", first_line.1);
                        }
                        // The one name that is far too long is cut off, all else has room.
                        let out: Vec<_> = super::super::look::spilled(world).into_iter().filter(|s| !s.contains("Later")).collect();
                        assert!(out.is_empty(), "{case}: {out:#?}");
                        let was = first.get_or_insert_with(|| now.clone());
                        for (a, b) in was.iter().zip(&now) {
                            assert!(a.0 == b.0 && (a.1 - b.1).abs().max_element() < 0.01 && (a.2 - b.2).abs().max_element() < 0.01, "{case}: {} was {} at {}, is {} at {}", a.0, a.1, a.2, b.1, b.2);
                        }
                    }
                }
            }
        }
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(hear).initialize(&mut world);
        _ = IntoSystem::into_system(keys).initialize(&mut world);
        _ = IntoSystem::into_system(mouse).initialize(&mut world);
        _ = IntoSystem::into_system(lay_out).initialize(&mut world);
        _ = IntoSystem::into_system(furnish).initialize(&mut world);
        _ = IntoSystem::into_system(turn).initialize(&mut world);
    }
}
