//! The character page: the first time one arrives, and from the menu. Somebody to turn on the left, three steps
//! on the right, by mouse alone. Switch `person_page`.
//!
//! What is chosen is `Someone` (`someone.rs`), drawn by `studio.rs`; here is only how the page looks. It shows
//! nothing that has not been modelled.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::text::EditableText;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;

use super::keep::Kept;
use super::look::{BORDER, GOLD, MUTED, PEARL, bold, font, shadow, words};
use super::menu::Menu;
use super::someone::{HAIRS, HEADS, LETTERS, SKINS, Someone, Tone, named};
use super::studio::Studio;
use super::typing::{Typed, line, set_words, take_keys};
use super::{Panel, unattended};
use crate::messages::ToUi;
use crate::switches::Switches;

/// The whole page, in points; its shape is in `person.wesl`. The letters shrink with the window so that it fits.
const ROOM: Vec2 = Vec2::new(1784.0, 976.0);
pub const NEEDS: Vec2 = Vec2::new(1840.0, 1040.0);
/// Radians somebody turns for a point the mouse is drawn.
const TURN: f32 = 0.007;
/// How they stand when the page opens.
const STANDS: f32 = 0.25;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct PagePaint {
    #[uniform(0)]
    room: Vec4,
    #[texture(1)]
    #[sampler(2)]
    someone: Handle<Image>,
}

impl UiMaterial for PagePaint {
    fn fragment_shader() -> ShaderRef {
        "shaders/person.wesl".into()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Face,
    Hair,
    Name,
}

const STEPS: [(Step, &str); 3] = [(Step::Face, "Face"), (Step::Hair, "Hair"), (Step::Name, "Name")];

/// What a click on something does.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Press {
    To(Step),
    Head(usize),
    Skin(usize),
    Hair(usize),
    Long(bool),
    Random,
    Done,
}

/// What is being chosen: nothing is kept before Done.
#[derive(Resource)]
struct Draft {
    who: Someone,
    step: Step,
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
struct NameBox;
#[derive(Component)]
struct NameLine;
/// Where the mouse takes hold of them.
#[derive(Component)]
struct Hold;

pub struct PersonPlugin;

impl Plugin for PersonPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<PagePaint>::default())
            .insert_resource(Draft { who: Someone::default(), step: Step::Face, own_name: false, open: false })
            .add_systems(Startup, setup.after(super::studio::setup))
            .add_systems(Update, (arrive, open, mouse, name, lay_out).chain().after(super::press_keys));
    }
}

fn setup(mut commands: Commands, studio: Res<Studio>, mut paints: ResMut<Assets<PagePaint>>) {
    let veil = commands
        .spawn((
            Whole,
            Visibility::Hidden,
            GlobalZIndex(43),
            BackgroundColor(Color::srgba(0.024, 0.020, 0.027, 0.5)),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        ))
        .id();
    let paint = paints.add(PagePaint { room: ROOM.extend(0.0).extend(0.0), someone: studio.large.clone() });
    let page = commands.spawn((ChildOf(veil), Node { width: px(ROOM.x), height: px(ROOM.y), flex_shrink: 0.0, ..default() }, MaterialNode(paint))).id();
    commands.spawn((ChildOf(page), Hold, at(34.0, 34.0, 560.0, 850.0)));
    commands.spawn((ChildOf(page), Node { justify_content: JustifyContent::Center, ..at(34.0, 902.0, 470.0, 30.0) }, children![(words("drag to turn", 17.0, MUTED), shadow())]));
    commands.spawn((ChildOf(page), at(870.0, 26.0, 800.0, 50.0), children![(Text::new("Who are you?"), bold(34.0), TextColor(GOLD), shadow())]));
    commands.spawn((ChildOf(page), Choices, at(0.0, 0.0, ROOM.x, ROOM.y)));
    let name = commands
        .spawn((
            ChildOf(page),
            NameBox,
            Visibility::Hidden,
            BorderColor::from(GOLD),
            BackgroundColor(Color::srgb(0.052, 0.040, 0.062)),
            Node { border: UiRect::all(px(2)), padding: UiRect::axes(px(20), px(12)), align_items: AlignItems::Center, ..at(870.0, 190.0, 560.0, 64.0) },
        ))
        .id();
    commands.spawn((ChildOf(name), NameLine, line(false, 26.0))).insert(EditableText { visible_lines: Some(1.0), max_characters: Some(LETTERS), ..default() });
}

fn at(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(left), top: px(top), width: px(width), height: px(height), ..default() }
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
    if !on {
        return;
    }
    // `MINDTIDE_OPEN=person`, `person-hair`, `person-name`: for a picture.
    if unattended() {
        if ready && std::env::var("MINDTIDE_OPEN").is_ok_and(|v| v.starts_with("person") && v != "person-done") {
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
    panel: Res<Panel>,
    kept: Res<Kept>,
    mut draft: ResMut<Draft>,
    mut studio: ResMut<Studio>,
    mut whole: Single<&mut Visibility, (With<Whole>, Without<NameBox>)>,
    mut box_: Single<&mut Visibility, (With<NameBox>, Without<Whole>)>,
    mut entry: Single<(Entity, &mut EditableText), With<NameLine>>,
    mut focus: ResMut<InputFocus>,
    mut typing: Local<bool>,
) {
    let now = matches!(*panel, Panel::Person);
    if now != draft.open {
        draft.open = now;
        whole.set_if_neq(if now { Visibility::Inherited } else { Visibility::Hidden });
        if now {
            let asked = if unattended() { std::env::var("MINDTIDE_OPEN").unwrap_or_default() } else { default() };
            let step = STEPS.iter().find(|(_, name)| asked.ends_with(&name.to_lowercase())).map_or(Step::Face, |s| s.0);
            (draft.who, draft.step, draft.own_name) = (kept.someone.clone(), step, !kept.someone.name.is_empty());
            set_words(&mut entry.1, &draft.who.name);
            studio.turn = STANDS;
        }
    }
    let sits = now.then(|| draft.who.clone());
    if studio.sits != sits {
        studio.sits = sits;
    }
    let types = now && draft.step == Step::Name;
    if types != *typing {
        *typing = types;
        box_.set_if_neq(if types { Visibility::Inherited } else { Visibility::Hidden });
        if types {
            take_keys(&mut focus, entry.0);
        } else if focus.get() == Some(entry.0) {
            focus.clear();
        }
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
        edge.set_if_neq(BorderColor::from(if under || chosen(*press, &draft) { GOLD } else { BORDER }));
        if under && click {
            pressed = Some(*press);
        }
    }
    let Some(press) = pressed else { return };
    match press {
        Press::To(step) => draft.step = step,
        Press::Head(i) => draft.who.wear(&HEADS[i]),
        Press::Skin(i) => draft.who.skin = i,
        Press::Hair(i) => draft.who.hair = i,
        Press::Long(yes) => draft.who.long = yes,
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
    if !draft.open || draft.step != Step::Name {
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
        Press::To(step) => step == draft.step,
        Press::Head(i) => HEADS[i].id == draft.who.head,
        Press::Skin(i) => i == draft.who.skin,
        Press::Hair(i) => i == draft.who.hair,
        Press::Long(yes) => yes == draft.who.long,
        Press::Random | Press::Done => false,
    }
}

/// The step's own things, laid out anew when something is chosen.
fn lay_out(mut commands: Commands, assets: Res<AssetServer>, draft: Res<Draft>, into: Single<Entity, With<Choices>>, mut shown: Local<Option<(Step, Someone)>>) {
    let now = draft.open.then(|| (draft.step, Someone { name: String::new(), ..draft.who.clone() }));
    if *shown == now {
        return;
    }
    shown.clone_from(&now);
    commands.entity(*into).despawn_children();
    if now.is_none() {
        return;
    }
    let edge = |press: Press| BorderColor::from(if chosen(press, &draft) { GOLD } else { BORDER });
    let row = |commands: &mut Commands, left: f32, top: f32, gap: f32| commands.spawn((ChildOf(*into), Node { position_type: PositionType::Absolute, left: px(left), top: px(top), column_gap: px(gap), align_items: AlignItems::Center, ..default() })).id();
    let button = |commands: &mut Commands, row: Entity, press: Press, says: &str| {
        let main = press == Press::Done;
        let on = chosen(press, &draft);
        let color = if main { Color::srgb(0.10, 0.07, 0.04) } else if on { GOLD } else { PEARL };
        let ground = if main { Color::srgb(0.90, 0.64, 0.36) } else if on { Color::srgb(0.17, 0.14, 0.125) } else { Color::srgb(0.10, 0.09, 0.114) };
        commands.spawn((
            ChildOf(row),
            press,
            edge(press),
            BackgroundColor(ground),
            Node { height: px(58), padding: UiRect::horizontal(px(28)), border: UiRect::all(px(2)), align_items: AlignItems::Center, ..default() },
            children![(Text::new(says), if main { bold(22.0) } else { font(22.0) }, TextColor(color))],
        ));
    };
    let swatches = |commands: &mut Commands, top: f32, says: &str, tones: &[Tone], press: fn(usize) -> Press| {
        let row = row(commands, 800.0, top, 12.0);
        commands.spawn((ChildOf(row), Node { width: px(120), ..default() }, children![words(says, 21.0, PEARL)]));
        for (i, tone) in tones.iter().enumerate() {
            let press = press(i);
            commands.spawn((ChildOf(row), press, edge(press), BackgroundColor(Color::srgb_u8(tone[0], tone[1], tone[2])), Node { width: px(58), height: px(58), border: UiRect::all(px(if chosen(press, &draft) { 4 } else { 2 })), ..default() }));
        }
    };

    let tabs = row(&mut commands, 870.0, 96.0, 10.0);
    for (i, (step, says)) in STEPS.iter().enumerate() {
        button(&mut commands, tabs, Press::To(*step), &format!("{} {says}", i + 1));
    }
    match draft.step {
        Step::Face => {
            let faces = row(&mut commands, 870.0, 190.0, 18.0);
            for (i, head) in HEADS.iter().enumerate() {
                let press = Press::Head(i);
                commands.spawn((
                    ChildOf(faces),
                    press,
                    edge(press),
                    Node { width: px(210), height: px(210), border: UiRect::all(px(if chosen(press, &draft) { 4 } else { 2 })), ..default() },
                    children![(ImageNode::new(assets.load(format!("things/people/{}.jpg", head.id))), Node { width: percent(100), height: percent(100), ..default() })],
                ));
            }
            swatches(&mut commands, 690.0, "Skin", &SKINS, Press::Skin);
        }
        Step::Hair => {
            let kinds = row(&mut commands, 870.0, 190.0, 18.0);
            button(&mut commands, kinds, Press::Long(false), "Under the cap");
            button(&mut commands, kinds, Press::Long(true), "Long");
            if draft.who.long {
                swatches(&mut commands, 690.0, "Colour", &HAIRS, Press::Hair);
            }
        }
        Step::Name => {
            let says = row(&mut commands, 800.0, 690.0, 0.0);
            commands.spawn((ChildOf(says), words("It is written on your card. All of this can be changed later, from the menu.", 18.0, PEARL), Node { width: px(720), ..default() }));
        }
    }
    let feet = row(&mut commands, 690.0, 888.0, 16.0);
    let here = STEPS.iter().position(|s| s.0 == draft.step).unwrap_or(0);
    button(&mut commands, feet, Press::Random, "Random");
    if here > 0 {
        button(&mut commands, feet, Press::To(STEPS[here - 1].0), "Back");
    }
    if let Some((step, says)) = STEPS.get(here + 1) {
        button(&mut commands, feet, Press::To(*step), &format!("Next: {says}"));
    }
    button(&mut commands, feet, Press::Done, "Done");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_picture_of_every_face() {
        for head in &HEADS {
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
        _ = IntoSystem::into_system(setup).initialize(&mut world);
    }
}
