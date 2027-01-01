//! The character page: the first time one arrives, and from the menu. A window with somebody to turn on the left,
//! and all there is to choose on the right, by mouse alone; only a name is typed. Switch `person_page`.
//!
//! What is chosen is `Someone` (`someone.rs`), drawn by `studio.rs`; here is only how the page looks. It shows
//! nothing that has not been modelled.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;

use super::Panel;
use super::keep::Kept;
use super::look::{Theme, bold, font, glass, gold, ink, muted, pearl, rim, window, words};
use super::menu::Menu;
use super::someone::{BEARDS, CUTS, HAIRS, HEADS, LETTERS, OLDER, SKINS, Someone, Style, TOPS, Tone, named};
use super::studio::Studio;
use super::typing::{Typed, line, set_words, take_keys};
use crate::messages::ToUi;
use crate::switches::Switches;

/// What the page is laid out for, in points. The letters shrink and grow with the window so that it fits.
pub const NEEDS: Vec2 = super::menu::tiles::NEEDS;
/// Somebody's picture on the page: as `studio::LARGE`, smaller.
const PICTURE: Vec2 = Vec2::new(400.0, 464.0);
/// Radians somebody turns for a point the mouse is drawn.
const TURN: f32 = 0.007;
/// How they stand when the page opens.
const STANDS: f32 = 0.25;

/// What a click on something does.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Press {
    Head(usize),
    Skin(usize),
    Hair(usize),
    Cut(usize),
    Beard(usize),
    Top(usize),
    Random,
    Done,
}

/// What is being chosen: nothing is kept before Done.
#[derive(Resource)]
struct Draft {
    who: Someone,
    /// The name was typed and not thrown: Random leaves it alone.
    own_name: bool,
    open: bool,
}

#[derive(Component)]
struct Whole;
/// What is made anew with every choice.
#[derive(Component)]
struct Choices;
#[derive(Component)]
struct NameLine;
/// Where the mouse takes hold of them.
#[derive(Component)]
struct Hold;

pub struct PersonPlugin;

impl Plugin for PersonPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Draft { who: Someone::default(), own_name: false, open: false })
            .add_systems(Startup, (|commands: Commands, studio: Res<Studio>| setup(commands, &studio)).after(super::studio::setup))
            .add_systems(Update, (arrive, (dress, open, mouse).chain().in_set(super::Pages), name, lay_out.in_set(super::Pages)).chain().after(super::press_keys));
    }
}

/// Frames and letters are made for one look; for another they are made anew.
fn dress(commands: Commands, theme: Res<Theme>, studio: Res<Studio>, whole: Query<Entity, With<Whole>>, mut draft: ResMut<Draft>, mut now: Local<Theme>) {
    if *now == *theme {
        return;
    }
    *now = *theme;
    let mut commands = commands;
    whole.iter().for_each(|e| commands.entity(e).despawn());
    draft.open = false;
    setup(commands, &studio);
}

fn setup(mut commands: Commands, studio: &Studio) {
    let whole = commands
        .spawn((
            Whole,
            Visibility::Hidden,
            GlobalZIndex(43),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.22)),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: px(14), ..default() },
        ))
        .id();
    let left = window(&mut commands, whole, "you", false, Node { height: px(546), ..default() });
    commands.spawn((ChildOf(left), Hold, ImageNode::new(studio.large.clone()), Node { width: px(PICTURE.x), height: px(PICTURE.y), flex_shrink: 0.0, ..default() }));
    commands.spawn((ChildOf(left), words("drag to turn", 13.0, muted()), Node { margin: UiRect::top(px(6)), align_self: AlignSelf::Center, ..default() }));
    let right = window(&mut commands, whole, "who are you?", true, Node { width: px(620), height: px(546), ..default() });
    let named = row(&mut commands, right, "name");
    let field = commands
        .spawn((
            ChildOf(named),
            BorderColor::from(gold()),
            BackgroundColor(glass()),
            Node { width: px(260), border: UiRect::all(px(1.5)), padding: UiRect::axes(px(12), px(5)), align_items: AlignItems::Center, ..default() },
        ))
        .id();
    commands.spawn((ChildOf(field), NameLine, line(false, 16.0))).insert(EditableText { visible_lines: Some(1.0), max_characters: Some(LETTERS), ..default() });
    commands.spawn((ChildOf(right), Choices, Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, ..default() }));
}

/// A line of the page: what it is about, and then whatever is put into it.
fn row(commands: &mut Commands, into: Entity, says: &str) -> Entity {
    let row = commands.spawn((ChildOf(into), Node { align_items: AlignItems::Center, column_gap: px(6), margin: UiRect::bottom(px(12)), flex_shrink: 0.0, ..default() })).id();
    commands.spawn((ChildOf(row), Node { width: px(76), flex_shrink: 0.0, ..default() }, children![words(says, 15.0, gold())]));
    row
}

/// The first time one is here it opens by itself. Whoever has been made already gets their portrait on the card.
fn arrive(switches: Res<Switches>, kept: Res<Kept>, mut events: MessageReader<ToUi>, mut panel: ResMut<Panel>, mut menu: ResMut<Menu>, mut studio: ResMut<Studio>, mut asked: Local<bool>) {
    let on = switches.on("person_page");
    if menu.person != on {
        menu.person = on;
        let page = menu.page;
        menu.turn_to(page);
    }
    let ready = events.read().any(|e| matches!(e, ToUi::Ready { .. }));
    // Then `maker.rs` is the page.
    if !on || super::maker::on(&switches) {
        return;
    }
    // `MINDTIDE_OPEN=person`: for a picture.
    if super::unattended() {
        if ready && super::opened().0 == "person" {
            *panel = Panel::Person;
        }
    } else if !*asked && matches!(*panel, Panel::None) {
        *asked = true;
        if !kept.someone.made {
            *panel = Panel::Person;
        }
    }
    if ready && kept.someone.made && !studio.taken {
        studio.portrait(&kept.someone);
    }
}

fn open(
    switches: Res<Switches>,
    panel: Res<Panel>,
    kept: Res<Kept>,
    mut draft: ResMut<Draft>,
    mut studio: ResMut<Studio>,
    mut whole: Single<&mut Visibility, With<Whole>>,
    mut entry: Single<(Entity, &mut EditableText), With<NameLine>>,
    mut focus: ResMut<InputFocus>,
) {
    let now = matches!(*panel, Panel::Person) && !super::maker::on(&switches);
    if now != draft.open {
        draft.open = now;
        whole.set_if_neq(if now { Visibility::Inherited } else { Visibility::Hidden });
        if now {
            (draft.who, draft.own_name) = (kept.someone.clone(), !kept.someone.name.is_empty());
            set_words(&mut entry.1, &draft.who.name);
            studio.turn = STANDS;
            take_keys(&mut focus, entry.0);
        } else if focus.get() == Some(entry.0) {
            focus.clear();
        }
    }
    let sits = now.then(|| draft.who.clone());
    if studio.sits != sits {
        studio.sits = sits;
    }
}

#[allow(clippy::too_many_arguments)]
fn mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    button: Res<ButtonInput<MouseButton>>,
    scale: Res<UiScale>,
    time: Res<Time<Real>>,
    mut draft: ResMut<Draft>,
    mut kept: ResMut<Kept>,
    mut studio: ResMut<Studio>,
    mut panel: ResMut<Panel>,
    mut buttons: Query<(&Press, &ComputedNode, &UiGlobalTransform, &mut BorderColor)>,
    hold: Single<(&ComputedNode, &UiGlobalTransform), With<Hold>>,
    mut entry: Single<&mut EditableText, With<NameLine>>,
    mut held: Local<Option<Vec2>>,
    mut was_open: Local<bool>,
) {
    // The click that opened the page is not one on it.
    if !std::mem::replace(&mut *was_open, draft.open) || !draft.open {
        *held = None;
        return;
    }
    let Some((at, dots)) = window.filter(|w| w.focused).and_then(|w| w.physical_cursor_position().map(|at| (at, w.scale_factor()))) else {
        *held = None;
        return;
    };
    let click = button.just_pressed(MouseButton::Left);
    if click && hold.0.contains_point(*hold.1, at) {
        *held = Some(at);
    } else if !button.pressed(MouseButton::Left) {
        *held = None;
    }
    if let Some(from) = held.as_mut().filter(|from| from.x != at.x) {
        studio.turn += (at.x - from.x) / (dots * scale.0) * TURN;
        *from = at;
    }
    let mut pressed = None;
    for (press, node, place, mut edge) in &mut buttons {
        let under = node.contains_point(*place, at);
        edge.set_if_neq(BorderColor::from(if under || chosen(*press, &draft) { gold() } else { rim() }));
        if under && click {
            pressed = Some(*press);
        }
    }
    let Some(press) = pressed else { return };
    match press {
        Press::Head(i) => draft.who.wear(&HEADS[i]),
        Press::Skin(i) => draft.who.skin = i,
        Press::Hair(i) => draft.who.hair = i,
        Press::Cut(i) => draft.who.cut = CUTS[i].id.into(),
        Press::Beard(i) => draft.who.beard = BEARDS[i].id.into(),
        Press::Top(i) => draft.who.top = TOPS[i].id.into(),
        Press::Random => {
            let own = draft.own_name.then(|| draft.who.name.clone());
            draft.who.anybody(time.elapsed().as_nanos() as u64);
            match own {
                Some(name) => draft.who.name = name,
                None => set_words(&mut entry, &draft.who.name.clone()),
            }
        }
        Press::Done => done(&draft.who, &mut kept, &mut studio, &mut panel),
    }
}

fn done(who: &Someone, kept: &mut Kept, studio: &mut Studio, panel: &mut Panel) {
    kept.someone = Someone { made: true, name: named(&who.name), ..who.clone() };
    studio.portrait(&kept.someone);
    *panel = Panel::None;
}

fn name(mut typed: MessageReader<Typed>, entry: Single<&EditableText, With<NameLine>>, mut draft: ResMut<Draft>, mut kept: ResMut<Kept>, mut studio: ResMut<Studio>, mut panel: ResMut<Panel>) {
    let keys: Vec<Typed> = typed.read().copied().collect();
    if !draft.open {
        return;
    }
    // The line takes in a key some time after it is told of it, so it is read every time.
    let now = named(&entry.value().to_string());
    if now != draft.who.name {
        draft.who.name = now;
    }
    if keys.contains(&Typed::Words) {
        draft.own_name = true;
    }
    if keys.contains(&Typed::Enter) {
        done(&draft.who, &mut kept, &mut studio, &mut panel);
    }
}

fn chosen(press: Press, draft: &Draft) -> bool {
    match press {
        Press::Head(i) => HEADS[i].id == draft.who.head,
        Press::Skin(i) => i == draft.who.skin,
        Press::Hair(i) => i == draft.who.hair,
        Press::Cut(i) => CUTS[i].id == draft.who.cut,
        Press::Beard(i) => BEARDS[i].id == draft.who.beard,
        Press::Top(i) => TOPS[i].id == draft.who.top,
        Press::Random | Press::Done => false,
    }
}

/// All there is to choose, laid out anew when something is chosen.
fn lay_out(mut commands: Commands, assets: Res<AssetServer>, draft: Res<Draft>, into: Single<Entity, With<Choices>>, mut shown: Local<Option<(Entity, Someone)>>) {
    let into = *into;
    let now = draft.open.then(|| (into, Someone { name: String::new(), ..draft.who.clone() }));
    if *shown == now {
        return;
    }
    shown.clone_from(&now);
    commands.entity(into).despawn_children();
    if now.is_none() {
        return;
    }
    let edge = |press: Press| BorderColor::from(if chosen(press, &draft) { gold() } else { rim() });
    let button = |commands: &mut Commands, row: Entity, press: Press, says: &str| {
        let main = press == Press::Done;
        let color = if main { ink() } else if chosen(press, &draft) { gold() } else { pearl() };
        commands.spawn((
            ChildOf(row),
            press,
            edge(press),
            BackgroundColor(if main { gold() } else { Color::NONE }),
            Node { height: px(34), padding: UiRect::horizontal(px(if main || press == Press::Random { 16 } else { 9 })), border: UiRect::all(px(1.5)), align_items: AlignItems::Center, ..default() },
            children![(Text::new(says), if main { bold(15.0) } else { font(15.0) }, TextColor(color))],
        ));
    };
    let swatches = |commands: &mut Commands, says: &str, tones: &[Tone], press: fn(usize) -> Press| {
        let row = row(commands, into, says);
        for (i, tone) in tones.iter().enumerate() {
            let press = press(i);
            // The frame stands a little off, so that it is seen round a dark color too.
            commands.spawn((
                ChildOf(row),
                press,
                edge(press),
                Node { width: px(46), height: px(34), border: UiRect::all(px(if chosen(press, &draft) { 2.0 } else { 1.0 })), padding: UiRect::all(px(3)), ..default() },
                children![(BackgroundColor(Color::srgb_u8(tone[0], tone[1], tone[2])), Node { width: percent(100), height: percent(100), ..default() })],
            ));
        }
    };

    let faces = row(&mut commands, into, "face");
    for (i, head) in HEADS[..OLDER].iter().enumerate() {
        let press = Press::Head(i);
        commands.spawn((
            ChildOf(faces),
            press,
            edge(press),
            Node { width: px(118), height: px(118), border: UiRect::all(px(if chosen(press, &draft) { 3 } else { 1 })), ..default() },
            children![(ImageNode::new(assets.load(format!("things/people/{}.jpg", head.id))), Node { width: percent(100), height: percent(100), ..default() })],
        ));
    }
    swatches(&mut commands, "skin", &SKINS, Press::Skin);
    let kinds = |commands: &mut Commands, says: &str, styles: &[Style], press: fn(usize) -> Press| {
        let row = row(commands, into, says);
        styles.iter().enumerate().for_each(|(i, style)| button(commands, row, press(i), style.says));
    };
    kinds(&mut commands, "hair", &CUTS, Press::Cut);
    kinds(&mut commands, "beard", &BEARDS, Press::Beard);
    swatches(&mut commands, "color", &HAIRS, Press::Hair);
    kinds(&mut commands, "clothes", &TOPS, Press::Top);
    commands.spawn((ChildOf(into), Node { flex_grow: 1.0, ..default() }));
    commands.spawn((ChildOf(into), words("All of this can be changed later, from the menu", 13.0, muted()), Node { margin: UiRect::bottom(px(12)), ..default() }));
    let feet = commands.spawn((ChildOf(into), Node { column_gap: px(10), flex_shrink: 0.0, ..default() })).id();
    button(&mut commands, feet, Press::Random, "Random");
    button(&mut commands, feet, Press::Done, "Done");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_picture_of_every_face() {
        for head in &HEADS[..OLDER] {
            let picture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/things/people/{}.jpg", head.id));
            let (wide, high) = image::image_dimensions(&picture).unwrap();
            assert!(wide == high && wide >= 210, "{}", head.id);
        }
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(arrive).initialize(&mut world);
        _ = IntoSystem::into_system(open).initialize(&mut world);
        _ = IntoSystem::into_system(mouse).initialize(&mut world);
        _ = IntoSystem::into_system(name).initialize(&mut world);
        _ = IntoSystem::into_system(lay_out).initialize(&mut world);
        _ = IntoSystem::into_system(dress).initialize(&mut world);
    }
}
