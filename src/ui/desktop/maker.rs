//! The character page, from head to foot: somebody to turn and to look at closely on the left, and on the right
//! everything about them, in groups, by mouse or by keys. Switch `person_maker`; without it `person.rs` is the page.
//!
//! What is made is a `Person` (`folk.rs`), drawn by `figure.rs`. Several are kept side by side, and nothing of it is
//! kept before Done.

use std::sync::atomic::Ordering;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;

use super::Panel;
use super::figure::{CLOSED, Figure, LARGE};
use super::folk::{BODY, BUILDS, BUILT, DYES, EYES, FACE, FACE_PARTS, FEET, Folk, Garment, HAIR, HANDS, HATS, LEGS, MANES, MOST, PARTS, Person, SKIN, TONES, build_of, looks};
use super::keep::Kept;
use super::look::{Theme, bold, font, glass, gold, ink, muted, pearl, rim, window, words};
use super::menu::Menu;
use super::someone::{BEARDS, HEADS, Head, LETTERS, Style, TOPS, Tone, named};
use super::studio::Studio;
use super::typing::{Typed, line, set_words, take_keys};
use crate::messages::{Click, ToUi, ui_sound};
use crate::switches::Switches;

#[cfg(feature = "autotest")]
#[path = "hand.rs"]
pub mod hand;

/// Somebody's picture on the page: as `figure::LARGE`, smaller.
const PICTURE: Vec2 = Vec2::new(400.0, 400.0 * LARGE.y as f32 / LARGE.x as f32);
/// Radians somebody turns for a point the mouse is drawn.
const TURN: f32 = 0.007;
/// How they stand when the page opens.
const STANDS: f32 = 0.30;
/// Between two steps of a slider by key.
const STEP: f32 = 0.05;
/// So many steps back.
const BACK: usize = 200;

/// Which of the things somebody wears.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Wears {
    Top,
    Legs,
    Feet,
    Hands,
    Hat,
}

/// One out of a few.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pick {
    Who,
    /// Somebody to begin from.
    Look,
    Build,
    Head,
    /// Another face, mixed into it.
    With,
    /// Whose this one of `PARTS` is.
    Part(usize),
    Skin,
    Eyes,
    Cut,
    Hair,
    Beard,
    Is(Wears),
    Dye(Wears),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Slide {
    /// By name in the kit; whether of the body.
    Kit(&'static str, bool),
    /// `folk::SKIN`, by its place there.
    Skin(usize),
    Worn(Wears),
    /// How much of `Pick::With`.
    Mix,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Row {
    Pick(&'static str, Pick),
    Slide(&'static str, Slide),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Random,
    Undo,
    Redo,
    Middle,
    Done,
}

const FOOT: [(Do, &str); 5] = [(Do::Random, "Surprise me"), (Do::Undo, "Undo"), (Do::Redo, "Redo"), (Do::Middle, "Reset group"), (Do::Done, "Done")];

/// What a click on something does.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Press {
    Group(usize),
    Pick(Pick, usize),
    New,
    Remove,
    Do(Do),
    Near(f32),
    Day(bool),
}

const GROUPS: usize = FACE.len() + 6;

fn group_name(i: usize) -> &'static str {
    match i {
        0 => "Person",
        i if i <= FACE.len() => FACE[i - 1].name,
        i => ["Skin", "Hair", "Hat", "Body", "Clothes"][i - FACE.len() - 1],
    }
}

fn rows(group: usize) -> Vec<Row> {
    let clothes = FACE.len() + 5;
    match group {
        0 => vec![Row::Pick("People", Pick::Who), Row::Pick("Start from", Pick::Look), Row::Slide("Man / woman", Slide::Kit("figure", true)), Row::Slide("Age", Slide::Kit("age", false)), Row::Pick("Body", Pick::Build), Row::Slide("Height", Slide::Kit("height", true)), Row::Pick("Skin", Pick::Skin), Row::Pick("Hair", Pick::Cut)],
        1 => [Row::Pick("Face", Pick::Head), Row::Pick("Mixed with", Pick::With), Row::Slide("How much", Slide::Mix)].into_iter().chain(FACE[0].sliders.iter().map(|(name, says)| Row::Slide(says, Slide::Kit(name, false)))).collect(),
        i if i <= FACE.len() => {
            // Small pictures of everybody's, above the sliders that change them further.
            let part = ["Eyes", "Nose", "Mouth", "Head, ears", "Cheeks, jaw"].iter().position(|name| *name == FACE[i - 1].name).filter(|_| FACE_PARTS.load(Ordering::Relaxed));
            part.map(|k| Row::Pick(PARTS[k].1, Pick::Part(k))).into_iter().chain(FACE[i - 1].sliders.iter().map(|(name, says)| Row::Slide(says, Slide::Kit(name, false)))).collect()
        }
        i if i == clothes => [("Top", Wears::Top), ("Pants", Wears::Legs), ("Boots", Wears::Feet)].iter().flat_map(|(says, w)| [Row::Pick(says, Pick::Is(*w)), Row::Pick("  Color", Pick::Dye(*w)), Row::Slide("  Wear", Slide::Worn(*w))]).chain([Row::Pick("Hands", Pick::Is(Wears::Hands))]).collect(),
        i if i == clothes - 1 => [Row::Pick("Type", Pick::Build)].into_iter().chain(BODY.sliders.iter().map(|(name, says)| Row::Slide(says, Slide::Kit(name, true)))).collect(),
        i if i == FACE.len() + 1 => [Row::Pick("Skin", Pick::Skin)].into_iter().chain(SKIN.iter().enumerate().map(|(k, (_, says))| Row::Slide(says, Slide::Skin(k)))).chain([Row::Pick("Eyes", Pick::Eyes)]).collect(),
        i if i == FACE.len() + 2 => vec![Row::Pick("Hair", Pick::Cut), Row::Pick("Color", Pick::Hair), Row::Pick("Beard", Pick::Beard)],
        _ => vec![Row::Pick("Hat", Pick::Is(Wears::Hat)), Row::Pick("Color", Pick::Dye(Wears::Hat))],
    }
}

/// How near one looks at a group: the whole of them, or the face.
fn nearness(group: usize) -> f32 {
    if group == 0 || group > FACE.len() + 3 { 0.0 } else { 1.0 }
}

fn garment(who: &Person, w: Wears) -> &Garment {
    match w {
        Wears::Top => &who.top,
        Wears::Legs => &who.legs,
        Wears::Feet => &who.feet,
        Wears::Hands => &who.hands,
        Wears::Hat => &who.hat,
    }
}

fn garment_mut(who: &mut Person, w: Wears) -> &mut Garment {
    match w {
        Wears::Top => &mut who.top,
        Wears::Legs => &mut who.legs,
        Wears::Feet => &mut who.feet,
        Wears::Hands => &mut who.hands,
        Wears::Hat => &mut who.hat,
    }
}

/// What there is to pick from: words, or colours. The first of the dyes is none.
enum Offer {
    Styles(&'static [Style]),
    Tones(&'static [Tone]),
    Dyes,
    Heads,
    /// One of `PARTS`, each by its own picture.
    Parts(usize),
    People,
    Looks,
    Builds,
}

impl Pick {
    fn offer(self) -> Offer {
        match self {
            Pick::Who => Offer::People,
            Pick::Look => Offer::Looks,
            Pick::Build => Offer::Builds,
            Pick::Head | Pick::With => Offer::Heads,
            Pick::Part(k) => Offer::Parts(k),
            Pick::Skin => Offer::Tones(&TONES),
            Pick::Eyes => Offer::Tones(&EYES),
            Pick::Hair => Offer::Tones(&MANES),
            Pick::Cut => Offer::Styles(&HAIR),
            Pick::Beard => Offer::Styles(&BEARDS),
            Pick::Is(Wears::Top) => Offer::Styles(&TOPS),
            Pick::Is(Wears::Legs) => Offer::Styles(&LEGS),
            Pick::Is(Wears::Feet) => Offer::Styles(&FEET),
            Pick::Is(Wears::Hands) => Offer::Styles(&HANDS),
            Pick::Is(Wears::Hat) => Offer::Styles(&HATS),
            Pick::Dye(_) => Offer::Dyes,
        }
    }

    fn many(self, folk: &Folk) -> usize {
        match self.offer() {
            Offer::Styles(s) => s.len(),
            Offer::Tones(t) => t.len(),
            Offer::Dyes => DYES.len() + 1,
            // One's own first, then all the others.
            Offer::Heads | Offer::Parts(_) => HEADS.len(),
            Offer::People => folk.all.len(),
            Offer::Looks => looks().len(),
            Offer::Builds => BUILDS.len(),
        }
    }

    fn now(self, folk: &Folk) -> Option<usize> {
        let who = folk.now()?;
        let style = |all: &[Style], id: &str| all.iter().position(|s| s.id == id);
        match self {
            Pick::Who => Some(folk.who),
            // Whatever they are called.
            Pick::Look => looks().iter().position(|l| Person { name: who.name.clone(), ..l.clone() } == *who),
            Pick::Build => (0..BUILDS.len()).position(|k| BUILT.iter().zip(build_of(k, &who.body)).all(|(name, v)| who.body.get(*name).copied().unwrap_or(0.0) == v)),
            Pick::Head => HEADS.iter().position(|h| h.id == who.from),
            // One's own face: nobody is mixed in.
            Pick::With => HEADS.iter().position(|h| h.id == if who.mix > 0.0 && !who.with.is_empty() { &who.with } else { &who.from }),
            Pick::Part(k) => Some(who.parts.get(PARTS[k].0).and_then(|whose| others(&who.from).position(|h| h.id == whose)).map_or(0, |i| i + 1)),
            Pick::Eyes => EYES.iter().position(|t| Some(*t) == who.eyes),
            Pick::Skin => TONES.iter().position(|t| *t == who.skin),
            Pick::Hair => MANES.iter().position(|t| *t == who.hair),
            Pick::Cut => style(&HAIR, &who.cut),
            Pick::Beard => style(&BEARDS, &who.beard),
            Pick::Is(Wears::Top) => style(&TOPS, &who.top.is),
            Pick::Is(Wears::Legs) => style(&LEGS, &who.legs.is),
            Pick::Is(Wears::Feet) => style(&FEET, &who.feet.is),
            Pick::Is(Wears::Hands) => style(&HANDS, &who.hands.is),
            Pick::Is(Wears::Hat) => style(&HATS, &who.hat.is),
            Pick::Dye(w) => garment(who, w).dye.map_or(Some(0), |d| DYES.iter().position(|t| *t == d).map(|i| i + 1)),
        }
    }

    fn take(self, folk: &mut Folk, i: usize) {
        if self == Pick::Who {
            folk.who = i.min(folk.all.len().saturating_sub(1));
            return;
        }
        let at = folk.who;
        let Some(who) = folk.all.get_mut(at) else { return };
        match self {
            Pick::Who => {}
            Pick::Look => {
                // A name somebody gave stays theirs; that of another look does not.
                let own = !who.name.is_empty() && looks().iter().all(|l| l.name != who.name);
                let name = if own { std::mem::take(&mut who.name) } else { looks()[i].name.clone() };
                *who = Person { name, ..looks()[i].clone() };
            }
            Pick::Build => BUILT.iter().zip(build_of(i, &who.body)).for_each(|(name, v)| Slide::Kit(name, true).put(who, v)),
            Pick::Head => {
                who.from = HEADS[i].id.into();
                who.parts.retain(|_, whose| *whose != who.from);
                if who.with == who.from {
                    (who.with, who.mix) = (String::new(), 0.0);
                }
            }
            Pick::With if HEADS[i].id == who.from => (who.with, who.mix) = (String::new(), 0.0),
            Pick::With => {
                who.with = HEADS[i].id.into();
                who.mix = if who.mix > 0.0 { who.mix } else { 0.5 };
            }
            Pick::Part(k) => match i.checked_sub(1).and_then(|i| others(&who.from).nth(i)) {
                Some(head) => _ = who.parts.insert(PARTS[k].0.into(), head.id.into()),
                None => _ = who.parts.remove(PARTS[k].0),
            },
            Pick::Skin => who.skin = TONES[i],
            Pick::Eyes => who.eyes = Some(EYES[i]),
            Pick::Hair => who.hair = MANES[i],
            Pick::Cut => who.cut = HAIR[i].id.into(),
            Pick::Beard => who.beard = BEARDS[i].id.into(),
            Pick::Is(w) => {
                let id = match w {
                    Wears::Top => TOPS[i].id,
                    Wears::Legs => LEGS[i].id,
                    Wears::Feet => FEET[i].id,
                    Wears::Hands => HANDS[i].id,
                    Wears::Hat => HATS[i].id,
                };
                garment_mut(who, w).is = id.into();
            }
            Pick::Dye(w) => garment_mut(who, w).dye = i.checked_sub(1).map(|i| DYES[i]),
        }
    }
}

impl Slide {
    fn from_nothing(self) -> bool {
        matches!(self, Slide::Skin(_) | Slide::Worn(_) | Slide::Mix)
    }

    fn now(self, who: &Person) -> f32 {
        match self {
            Slide::Kit(name, body) => if body { &who.body } else { &who.face }.get(name).copied().unwrap_or(0.0),
            Slide::Skin(k) => who.skin_part(k) * 2.0 - 1.0,
            Slide::Worn(w) => garment(who, w).worn * 2.0 - 1.0,
            Slide::Mix => who.mix * 2.0 - 1.0,
        }
    }

    /// `to` from -1 to 1. Near the middle it is the middle.
    fn put(self, who: &mut Person, to: f32) {
        let to = (to.clamp(-1.0, 1.0) * 100.0).round() / 100.0;
        match self {
            Slide::Kit(name, body) => {
                let all = if body { &mut who.body } else { &mut who.face };
                if to == 0.0 {
                    all.remove(name);
                } else {
                    all.insert(name.into(), to);
                }
            }
            Slide::Skin(k) => _ = who.skin_is.insert(SKIN[k].0.into(), ((to + 1.0) * 50.0).round() / 100.0),
            Slide::Worn(w) => garment_mut(who, w).worn = (to + 1.0) / 2.0,
            // With nobody chosen it takes the next face.
            Slide::Mix => {
                who.mix = ((to + 1.0) * 50.0).round() / 100.0;
                if who.with.is_empty() && who.mix > 0.0 {
                    who.with = HEADS.iter().find(|h| h.id != who.from).map_or(String::new(), |h| h.id.into());
                }
            }
        }
    }

    fn says(self, who: &Person) -> String {
        let v = (self.now(who) * 100.0).round() as i32;
        match self {
            Slide::Worn(_) | Slide::Skin(_) | Slide::Mix => format!("{}%", (v + 100) / 2),
            Slide::Kit("height", _) => {
                // As one is measured here: in feet.
                let inches = (172.0 * (1.0 + 0.11 * v as f32 / 100.0) / 2.54).round() as i32;
                format!("{}'{}\"", inches / 12, inches % 12)
            }
            _ if v == 0 => "0".into(),
            _ => format!("{v:+}"),
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct Draft {
    pub(super) folk: Folk,
    before: Vec<Folk>,
    after: Vec<Folk>,
    pub(super) open: bool,
    group: usize,
    /// The line the keys are at; one past the last is the row of buttons, and there which.
    row: usize,
    foot: usize,
    /// The slider the mouse holds.
    held: Option<usize>,
}

impl Draft {
    /// Before anything is changed.
    fn mark(&mut self) {
        if self.before.last() != Some(&self.folk) {
            self.before.push(self.folk.clone());
            if self.before.len() > BACK {
                self.before.remove(0);
            }
        }
        self.after.clear();
    }

    fn back(&mut self, forth: bool) {
        let (from, to) = if forth { (&mut self.after, &mut self.before) } else { (&mut self.before, &mut self.after) };
        while let Some(was) = from.pop() {
            if was != self.folk {
                to.push(std::mem::replace(&mut self.folk, was));
                return;
            }
        }
    }

    fn who(&mut self) -> Option<&mut Person> {
        self.folk.all.get_mut(self.folk.who)
    }

    fn turn_to(&mut self, group: usize) {
        (self.group, self.row, self.held) = (group % GROUPS, 0, None);
    }

    /// Everything of this group as it was modelled.
    fn middle(&mut self) {
        self.mark();
        let group = self.group;
        let Some(who) = self.who() else { return };
        let fresh = Person::of(&super::someone::Someone { head: who.from.clone(), ..worn_by(&who.from) });
        for row in rows(group) {
            match row {
                Row::Slide(_, Slide::Worn(w)) => garment_mut(who, w).worn = 0.5,
                // Nobody becomes half a man and half a woman by it.
                Row::Slide(_, Slide::Kit("figure", _)) => {}
                Row::Slide(_, Slide::Skin(k)) => _ = who.skin_is.remove(SKIN[k].0),
                Row::Slide(_, Slide::Mix) => (who.with, who.mix) = (String::new(), 0.0),
                Row::Slide(_, slide) => slide.put(who, 0.0),
                Row::Pick(_, Pick::Part(k)) => _ = who.parts.remove(PARTS[k].0),
                Row::Pick(_, Pick::Eyes) => who.eyes = None,
                Row::Pick(_, Pick::Skin) => who.skin = fresh.skin,
                Row::Pick(_, Pick::Hair) => who.hair = fresh.hair,
                Row::Pick(_, Pick::Cut) => who.cut.clone_from(&fresh.cut),
                Row::Pick(_, Pick::Beard) => who.beard.clone_from(&fresh.beard),
                Row::Pick(_, Pick::Is(w)) => garment_mut(who, w).is.clone_from(&garment(&fresh, w).is),
                Row::Pick(_, Pick::Dye(w)) => garment_mut(who, w).dye = None,
                Row::Pick(_, Pick::Who | Pick::Look | Pick::Head | Pick::With) => {}
                Row::Pick(_, Pick::Build) => BUILT.iter().for_each(|name| Slide::Kit(name, true).put(who, 0.0)),
            }
        }
    }

    fn random(&mut self, dice: u64) {
        self.mark();
        let Some(who) = self.who() else { return };
        let name = std::mem::take(&mut who.name);
        *who = Person::anybody(dice);
        // A name somebody gave stays theirs.
        if !name.is_empty() {
            who.name = name;
        }
    }
}

fn worn_by(head: &str) -> super::someone::Someone {
    let mut who = super::someone::Someone::default();
    if let Some(head) = HEADS.iter().find(|h| h.id == head) {
        who.wear(head);
    }
    who
}

#[derive(Component)]
struct Whole;
/// What is made anew with another group.
#[derive(Component)]
struct Pane;
#[derive(Component)]
struct NameLine;
/// Where the mouse takes hold of them.
#[derive(Component)]
struct Hold;
/// The bar of a slider, by its line; its two halves of filling, its knob and its number.
#[derive(Component)]
struct Bar(usize);
#[derive(Component)]
struct Fill(usize);
#[derive(Component)]
struct Knob(usize);
#[derive(Component)]
struct Number(usize);
/// Over the picture while there is nobody in it yet.
#[derive(Component)]
struct Coming;
/// Over one's own face where another is chosen to mix in: that place means nobody.
#[derive(Component)]
struct Nobody(usize);
/// The words before a line.
#[derive(Component)]
struct Label(usize);

pub struct MakerPlugin;

impl Plugin for MakerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Draft>()
            .add_systems(Startup, (|commands: Commands, figure: Res<Figure>| setup(commands, &figure)).after(super::figure::setup))
            .add_systems(Update, (arrive, (dress, open, press_keys, mouse, heard, name, lay_out, fill).chain().in_set(super::Pages)).chain().after(super::press_keys));
    }
}

/// Whether this is the page, and not the one before it.
pub fn on(switches: &Switches) -> bool {
    switches.on("person_page") && switches.on("person_maker")
}

/// Frames and letters are made for one look; for another they are made anew.
fn dress(commands: Commands, theme: Res<Theme>, figure: Res<Figure>, whole: Query<Entity, With<Whole>>, mut draft: ResMut<Draft>, mut now: Local<Theme>) {
    if *now == *theme {
        return;
    }
    *now = *theme;
    let mut commands = commands;
    whole.iter().for_each(|e| commands.entity(e).despawn());
    draft.open = false;
    setup(commands, &figure);
}

fn setup(mut commands: Commands, figure: &Figure) {
    let whole = commands
        .spawn((
            Whole,
            super::look::Sheet { always: true },
            Visibility::Hidden,
            GlobalZIndex(43),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.22)),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: px(14), ..default() },
        ))
        .id();
    // Both windows side by side in the frame of all pages.
    let sheet = super::look::frame(&mut commands, whole);
    let left = window(&mut commands, sheet, "you", false, Node { height: percent(100), ..default() });
    commands.spawn((ChildOf(left), Hold, ImageNode::new(figure.picture.clone()), Node { width: px(PICTURE.x), height: px(PICTURE.y), flex_shrink: 0.0, ..default() }));
    commands.spawn((ChildOf(left), Coming, words("Getting ready ...", 14.0, muted()), Node { position_type: PositionType::Absolute, top: px(PICTURE.y / 2.0), left: px(0), right: px(0), justify_self: JustifySelf::Center, ..default() }, TextLayout::justify(Justify::Center)));
    let under = commands.spawn((ChildOf(left), Node { margin: UiRect::top(px(8)), column_gap: px(6), align_items: AlignItems::Center, ..default() })).id();
    for (press, says) in [(Press::Near(0.0), "Body"), (Press::Near(0.62), "Chest"), (Press::Near(1.0), "Face")] {
        button(&mut commands, under, press, says, false, 26.0);
    }
    commands.spawn((ChildOf(under), Node { flex_grow: 1.0, ..default() }));
    for (press, says) in [(Press::Day(false), "Lamp"), (Press::Day(true), "Daylight")] {
        button(&mut commands, under, press, says, false, 26.0);
    }

    let right = window(&mut commands, sheet, "who are you?", true, Node { flex_grow: 1.0, flex_basis: px(0), height: percent(100), ..default() });
    let top = commands.spawn((ChildOf(right), Node { align_items: AlignItems::Center, column_gap: px(12), margin: UiRect::bottom(px(8)), flex_shrink: 0.0, ..default() })).id();
    commands.spawn((ChildOf(top), Node { width: px(104), flex_shrink: 0.0, ..default() }, children![words("Name", 15.0, gold())]));
    let field = commands
        .spawn((ChildOf(top), BorderColor::from(gold()), BackgroundColor(glass()), Node { width: px(240), border: UiRect::all(px(1.5)), padding: UiRect::axes(px(12), px(4)), align_items: AlignItems::Center, ..default() }))
        .id();
    commands.spawn((ChildOf(field), NameLine, line(false, 16.0))).insert(EditableText { visible_lines: Some(1.0), max_characters: Some(LETTERS), ..default() });
    let middle = commands.spawn((ChildOf(right), Node { flex_grow: 1.0, min_height: px(0), column_gap: px(18), ..default() })).id();
    let groups = commands.spawn((ChildOf(middle), Node { width: px(108), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(4), ..default() })).id();
    for i in 0..GROUPS {
        button(&mut commands, groups, Press::Group(i), group_name(i), false, 28.0);
    }
    commands.spawn((ChildOf(middle), Pane, Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, ..default() }));
    commands.spawn((ChildOf(right), words("Arrows: choose and change   Tab: next group   Ctrl+Z: undo   Esc: leave as it was", 12.0, muted()), Node { margin: UiRect::vertical(px(4)), ..default() }));
    let feet = commands.spawn((ChildOf(right), Node { column_gap: px(8), flex_shrink: 0.0, ..default() })).id();
    for (what, says) in FOOT {
        if what == Do::Done {
            commands.spawn((ChildOf(feet), Node { flex_grow: 1.0, ..default() }));
        }
        button(&mut commands, feet, Press::Do(what), says, what == Do::Done, 34.0);
    }
}

/// Everybody but this one: whoever a part of the face can be had from.
fn others(from: &str) -> impl Iterator<Item = &'static Head> {
    HEADS.iter().filter(move |h| h.id != from)
}

/// Only the part itself, cut out of a picture of that head by `blender/people/kit/partpictures.py`.
fn part_picture(k: usize, head: &str) -> String {
    format!("things/people/page/parts/{}-{head}.jpg", PARTS[k].0)
}

/// As wide as six go beside each other, and as high as the part needs, in the order of `PARTS`.
const PART_WIDE: f32 = 65.0;
const PART_HIGH: [f32; 5] = [33.0, 65.0, 43.0, 65.0, 47.0];

/// The face one chooses: as it is drawn now, made anew or not.
fn head_picture(head: &str) -> String {
    let who = Person { from: head.into(), ..default() };
    format!("things/people/page/{}.jpg", who.head())
}

/// Taken with `scripts/zion people` from three quarters, and cut to the head.
fn look_picture(look: &Person) -> String {
    format!("things/people/looks/{}.jpg", look.name.to_lowercase().replace(' ', "_"))
}

/// How large the faces are shown, in dots: the more there are the smaller, so that choosing, mixing and the sliders stay on one page.
fn face_size(large: bool, many: usize) -> i32 {
    match (large, many) {
        (true, 0..=3) => 136,
        (true, 4..=8) => 98,
        (true, 9..=10) => 78,
        (true, _) => 64,
        (false, 0..=6) => 60,
        (false, _) => 46,
    }
}

/// What is chosen by its picture: how the files begin that `scripts/zion people` took of it, on the head it was made for.
fn pictured(pick: Pick) -> Option<&'static str> {
    match pick {
        Pick::Cut => Some("cut"),
        Pick::Beard => Some("beard"),
        Pick::Is(Wears::Hat) => Some("hat"),
        _ => None,
    }
}

fn style_picture(kind: &str, style: &str) -> String {
    format!("things/people/page/styles/{kind}-{style}.jpg")
}

fn button(commands: &mut Commands, into: Entity, press: Press, says: &str, main: bool, high: f32) {
    commands.spawn((
        ChildOf(into),
        press,
        BorderColor::from(rim()),
        BackgroundColor(if main { gold() } else { Color::NONE }),
        Node { height: px(high), padding: UiRect::horizontal(px(if high > 32.0 { 14 } else { 9 })), border: UiRect::all(px(1.5)), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },
        children![(Text::new(says), if main { bold(14.0) } else { font(14.0) }, TextColor(if main { ink() } else { pearl() }), TextLayout::no_wrap())],
    ));
}

/// Whoever was made on the page before is the first here.
pub(super) fn folk_of(kept: &Kept) -> Folk {
    let mut folk = kept.folk.clone();
    if folk.all.is_empty() {
        folk.all.push(Person::of(&kept.someone));
        folk.who = 0;
    }
    folk
}

/// The first time one is here it opens by itself. Whoever has been made already gets their portrait on the card.
fn arrive(switches: Res<Switches>, kept: Res<Kept>, mut events: MessageReader<ToUi>, mut panel: ResMut<Panel>, mut menu: ResMut<Menu>, mut figure: ResMut<Figure>, studio: Res<Studio>, mut asked: Local<bool>) {
    let ready = events.read().any(|e| matches!(e, ToUi::Ready { .. }));
    if !on(&switches) {
        return;
    }
    if !menu.person {
        menu.person = true;
        let page = menu.page;
        menu.turn_to(page);
    }
    if super::unattended() {
        if ready && for_a_picture().is_some() {
            *panel = Panel::Person;
        }
    } else if !*asked && matches!(*panel, Panel::None) {
        *asked = true;
        if !kept.someone.made {
            *panel = Panel::Person;
        }
    }
    if ready && kept.someone.made && !studio.taken
        && let Some(who) = folk_of(&kept).now()
    {
        figure.portrait(who);
    }
}

/// `MINDTIDE_OPEN=person:Nose:max:fisher:day`: the page as a picture is to show it. A group, `min` or `max` for all of its
/// sliders, a head, `day`, `side`, `back`, `far`, `near`, or `dice7` for anybody at all, in this order or another.
fn for_a_picture() -> Option<Vec<String>> {
    if cfg!(feature = "autotest") && std::env::var_os("MINDTIDE_PEOPLE").is_some() {
        return Some(vec![]);
    }
    let said = super::opened().0;
    let mut parts = said.split(':');
    (parts.next() == Some("person")).then(|| parts.map(str::to_owned).collect())
}

pub(super) fn pose(draft: &mut Draft, figure: &mut Figure, asked: &[String]) {
    for word in asked {
        if let Some(i) = (0..GROUPS).find(|i| group_name(*i) == word) {
            draft.turn_to(i);
            figure.near = nearness(i);
        }
        if let Some(dice) = word.strip_prefix("dice").and_then(|n| n.parse().ok()) {
            draft.random(dice);
        }
        if let (Some(i), Some(who)) = (HEADS.iter().position(|h| h.id == word), draft.who()) {
            *who = Person { from: HEADS[i].id.into(), ..Person::of(&worn_by(HEADS[i].id)) };
        }
    }
    for word in asked {
        match word.as_str() {
            // `turn-35`: so many degrees.
            w if w.strip_prefix("turn").is_some_and(|n| n.parse::<f32>().is_ok()) => figure.turn = w[4..].parse::<f32>().unwrap_or(0.0).to_radians(),
            "day" => figure.day = true,
            "side" => figure.turn = 1.35,
            "back" => figure.turn = 2.8,
            "front" => figure.turn = 0.0,
            "far" => figure.near = 0.0,
            "near" => figure.near = 1.0,
            "grip" => draft.who().into_iter().for_each(|who| who.hands.is = CLOSED.into()),
            "min" | "max" => {
                let to = if word == "max" { 1.0 } else { -1.0 };
                let all = rows(draft.group);
                let Some(who) = draft.who() else { continue };
                for row in all {
                    if let Row::Slide(_, slide) = row {
                        slide.put(who, to);
                    }
                }
            }
            _ => {}
        }
    }
}

fn open(
    switches: Res<Switches>,
    panel: Res<Panel>,
    kept: Res<Kept>,
    mut draft: ResMut<Draft>,
    mut figure: ResMut<Figure>,
    mut whole: Single<&mut Visibility, With<Whole>>,
    mut entry: Single<(Entity, &mut EditableText), With<NameLine>>,
    mut focus: ResMut<InputFocus>,
) {
    let now = matches!(*panel, Panel::Person) && on(&switches);
    if now != draft.open {
        *draft = Draft { open: now, ..default() };
        whole.set_if_neq(if now { Visibility::Inherited } else { Visibility::Hidden });
        if now {
            draft.folk = folk_of(&kept);
            (figure.turn, figure.near) = (STANDS, 0.0);
            pose(&mut draft, &mut figure, &for_a_picture().unwrap_or_default());
            let name = draft.folk.now().map(|p| p.name.clone()).unwrap_or_default();
            set_words(&mut entry.1, &name);
            if name.is_empty() {
                take_keys(&mut focus, entry.0);
            }
        } else if focus.get() == Some(entry.0) {
            focus.clear();
        }
    }
    let sits = draft.open.then(|| draft.folk.now().cloned()).flatten();
    if figure.sits != sits {
        figure.sits = sits;
    }
}

/// What the page changes besides the draft.
#[derive(bevy::ecs::system::SystemParam)]
struct Around<'w, 's> {
    kept: ResMut<'w, Kept>,
    figure: ResMut<'w, Figure>,
    panel: ResMut<'w, Panel>,
    focus: ResMut<'w, InputFocus>,
    entry: Single<'w, 's, (Entity, &'static mut EditableText), With<NameLine>>,
    time: Res<'w, Time<Real>>,
    ui: MessageWriter<'w, ToUi>,
}

impl Around<'_, '_> {
    fn press(&mut self, draft: &mut Draft, press: Press) {
        let was = (draft.folk.who, draft.folk.now().map(|p| p.name.clone()));
        let can = match press {
            Press::New => draft.folk.all.len() < MOST,
            Press::Remove => draft.folk.all.len() > 1,
            Press::Do(Do::Undo) => !draft.before.is_empty(),
            Press::Do(Do::Redo) => !draft.after.is_empty(),
            _ => true,
        };
        self.ui.write(ui_sound(if can { Click::Choose } else { Click::No }));
        match press {
            Press::Group(i) => {
                draft.turn_to(i);
                self.figure.near = nearness(i);
            }
            Press::Pick(pick, i) => {
                if pick.now(&draft.folk) != Some(i) {
                    draft.mark();
                    pick.take(&mut draft.folk, i);
                }
            }
            Press::New if draft.folk.all.len() < MOST => {
                draft.mark();
                let mut new = Person::anybody(self.dice());
                new.built("Athletic");
                draft.folk.all.push(new);
                draft.folk.who = draft.folk.all.len() - 1;
            }
            Press::Remove if draft.folk.all.len() > 1 => {
                draft.mark();
                let at = draft.folk.who;
                draft.folk.all.remove(at);
                draft.folk.who = at.min(draft.folk.all.len() - 1);
            }
            Press::New | Press::Remove => {}
            Press::Near(near) => self.figure.near = near,
            Press::Day(day) => self.figure.day = day,
            Press::Do(Do::Random) => draft.random(self.dice()),
            Press::Do(Do::Undo) => draft.back(false),
            Press::Do(Do::Redo) => draft.back(true),
            Press::Do(Do::Middle) => draft.middle(),
            Press::Do(Do::Done) => self.done(draft),
        }
        if let Some(who) = draft.folk.now()
            && was != (draft.folk.who, Some(who.name.clone()))
        {
            set_words(&mut self.entry.1, &who.name);
        }
    }

    fn dice(&self) -> u64 {
        self.time.elapsed().as_nanos() as u64
    }

    fn done(&mut self, draft: &Draft) {
        let Some(who) = draft.folk.now() else { return };
        // The page before this one, and the card, still read that.
        self.kept.someone = who.someone();
        self.figure.portrait(who);
        self.kept.folk = draft.folk.clone();
        *self.panel = Panel::None;
    }
}

fn press_keys(keys: Res<ButtonInput<KeyCode>>, time: Res<Time<Real>>, mut draft: ResMut<Draft>, mut around: Around, mut typed: MessageReader<Typed>, mut was_open: Local<bool>, mut held: Local<f32>) {
    let typed: Vec<Typed> = typed.read().copied().collect();
    // The key that opened the page is not one on it.
    if !std::mem::replace(&mut *was_open, draft.open) || !draft.open {
        return;
    }
    let draft = &mut *draft;
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if around.focus.get() == Some(around.entry.0) {
        if typed.iter().any(|t| matches!(t, Typed::Enter | Typed::Newer | Typed::Tab { .. })) {
            around.focus.clear();
            draft.row = 0;
        }
        return;
    }
    if keys.just_pressed(KeyCode::Tab) {
        let to = draft.group + if shift { GROUPS - 1 } else { 1 };
        return around.press(draft, Press::Group(to % GROUPS));
    }
    if ctrl && keys.just_pressed(KeyCode::KeyZ) {
        return around.press(draft, Press::Do(if shift { Do::Redo } else { Do::Undo }));
    }
    if ctrl && keys.just_pressed(KeyCode::KeyY) {
        return around.press(draft, Press::Do(Do::Redo));
    }
    let all = rows(draft.group);
    if keys.just_pressed(KeyCode::ArrowDown) {
        draft.row = (draft.row + 1).min(all.len());
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        if draft.row == 0 {
            let entry = around.entry.0;
            return take_keys(&mut around.focus, entry);
        }
        draft.row -= 1;
    }
    let way = |k: fn(&ButtonInput<KeyCode>, KeyCode) -> bool| k(&keys, KeyCode::ArrowRight) as i32 - k(&keys, KeyCode::ArrowLeft) as i32;
    let step = way(|keys, k| keys.just_pressed(k));
    let going = way(|keys, k| keys.pressed(k));
    match all.get(draft.row).copied() {
        Some(Row::Slide(_, slide)) => {
            // A tap is a step; held, it runs after a moment.
            *held = if going == 0 || step != 0 { 0.0 } else { *held + time.delta_secs() };
            let by = if step != 0 { step as f32 * STEP } else if *held > 0.35 { going as f32 * time.delta_secs() * 0.8 } else { 0.0 };
            if step != 0 {
                draft.mark();
            }
            if by != 0.0
                && let Some(who) = draft.who()
            {
                let now = slide.now(who);
                // Never so little that rounding swallows it.
                slide.put(who, now + if by.abs() < 0.01 { 0.01 * by.signum() } else { by });
            }
        }
        Some(Row::Pick(_, pick)) if step != 0 => {
            let many = pick.many(&draft.folk).max(1);
            let to = pick.now(&draft.folk).map_or(0, |i| (i + many).wrapping_add_signed(step as isize) % many);
            around.press(draft, Press::Pick(pick, to));
        }
        None => {
            draft.foot = draft.foot.saturating_add_signed(step as isize).min(FOOT.len() - 1);
            if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
                around.press(draft, Press::Do(FOOT[draft.foot].0));
            }
        }
        _ => {}
    }
}

fn mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    button: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    scale: Res<super::look::SheetScale>,
    mut draft: ResMut<Draft>,
    mut around: Around,
    mut buttons: Query<(&Press, &ComputedNode, &UiGlobalTransform, &mut BorderColor)>,
    bars: Query<(&Bar, &ComputedNode, &UiGlobalTransform)>,
    hold: Single<(&ComputedNode, &UiGlobalTransform), With<Hold>>,
    mut held: Local<Option<Vec2>>,
    mut was_open: Local<bool>,
    mut over: Local<Option<Press>>,
) {
    let rolled: f32 = wheel.read().map(|w| w.y * if w.unit == MouseScrollUnit::Line { 0.14 } else { 0.002 }).sum();
    // The click that opened the page is not one on it.
    if !std::mem::replace(&mut *was_open, draft.open) || !draft.open {
        *held = None;
        return;
    }
    let at = window.filter(|w| w.focused).and_then(|w| w.physical_cursor_position().map(|at| (at, w.scale_factor())));
    let far = Vec2::splat(-1e6);
    let (at, dots) = at.unwrap_or((far, 1.0));
    let click = button.just_pressed(MouseButton::Left);
    if !button.pressed(MouseButton::Left) || at == far {
        *held = None;
        if draft.held.is_some() {
            draft.held = None;
        }
    }
    if hold.0.contains_point(*hold.1, at) {
        if click {
            *held = Some(at);
        }
        if rolled != 0.0 {
            around.figure.near = (around.figure.near + rolled).clamp(0.0, 1.0);
        }
    }
    if let Some(from) = held.as_mut().filter(|from| from.x != at.x) {
        around.figure.turn += (at.x - from.x) / (dots * scale.0) * TURN;
        *from = at;
    }
    let all = rows(draft.group);
    if click && let Some((bar, ..)) = bars.iter().find(|(_, node, place)| node.contains_point(**place, at)) {
        draft.mark();
        (draft.held, draft.row) = (Some(bar.0), bar.0);
    }
    if let Some(i) = draft.held
        && let Some(Row::Slide(_, slide)) = all.get(i).copied()
        && let Some((_, node, place)) = bars.iter().find(|(bar, ..)| bar.0 == i)
        && let Some(point) = node.normalize_point(*place, at)
    {
        let to = point.x * 2.0;
        let to = if to.abs() < 0.03 && !slide.from_nothing() { 0.0 } else { to };
        if let Some(who) = draft.folk.now() {
            let mut next = who.clone();
            slide.put(&mut next, to);
            if next != *who
                && let Some(who) = draft.who()
            {
                *who = next;
            }
        }
    }
    let on_foot = (draft.row >= all.len()).then(|| FOOT[draft.foot].0);
    let mut pressed = None;
    let mut now_over = None;
    for (press, node, place, mut edge) in &mut buttons {
        let under = node.contains_point(*place, at) && draft.held.is_none() && held.is_none();
        let chosen = match press {
            Press::Group(i) => *i == draft.group,
            Press::Pick(pick, i) => pick.now(&draft.folk) == Some(*i),
            Press::Near(near) => (around.figure.near - near).abs() < 0.05,
            Press::Day(day) => *day == around.figure.day,
            Press::Do(what) => on_foot == Some(*what),
            Press::New | Press::Remove => false,
        };
        // "Done" is gold itself: a gold edge is not seen on it.
        let lit = if *press == Press::Do(Do::Done) { pearl() } else { gold() };
        edge.set_if_neq(BorderColor::from(if under || chosen { lit } else { rim() }));
        if under {
            now_over = Some(*press);
        }
        if under && click {
            pressed = Some(*press);
        }
    }
    if *over != now_over {
        *over = now_over;
        if now_over.is_some() {
            around.ui.write(ui_sound(Click::Hover));
        }
    }
    if let Some(press) = pressed {
        around.press(&mut draft, press);
    }
}

/// The lines and sliders of the page, for keys and mouse alike; what is pressed is heard in `Around::press`.
fn heard(draft: Res<Draft>, mut was: Local<Option<(usize, usize, usize, Option<f32>)>>, mut ui: MessageWriter<ToUi>) {
    let slider = match rows(draft.group).get(draft.row) {
        Some(Row::Slide(_, slide)) => draft.folk.now().map(|who| slide.now(who)),
        _ => None,
    };
    let before = std::mem::replace(&mut *was, draft.open.then_some((draft.group, draft.row, draft.foot, slider)));
    let kind = match (before, *was) {
        (None, Some(_)) => Click::Open,
        (Some(_), None) => Click::Shut,
        (Some(b), Some(n)) if b.0 == n.0 && (b.1, b.2) != (n.1, n.2) => Click::Hover,
        // From -1 to 1, or from nothing: the same ladder of notes.
        (Some(b), Some(n)) if b.0 == n.0 && b.3 != n.3 => Click::Slide(n.3.unwrap_or(0.0) * 0.5 + 0.5),
        _ => return,
    };
    ui.write(ui_sound(kind));
}

fn name(entry: Single<(Entity, &EditableText), With<NameLine>>, focus: Res<InputFocus>, mut draft: ResMut<Draft>) {
    if !draft.open || focus.get() != Some(entry.0) {
        return;
    }
    // The line takes in a key some time after it is told of it, so it is read every time.
    let now = named(&entry.1.value().to_string());
    if draft.folk.now().is_some_and(|who| who.name != now)
        && let Some(who) = draft.who()
    {
        who.name = now;
    }
}

/// The lines of a group, laid out anew for another group or when there are more people.
fn lay_out(mut commands: Commands, assets: Res<AssetServer>, draft: Res<Draft>, into: Single<Entity, With<Pane>>, mut shown: Local<Option<(Entity, usize, Vec<String>, String, bool)>>) {
    let into = *into;
    let people: Vec<String> = if draft.group == 0 { draft.folk.all.iter().map(|p| if p.name.is_empty() { "no name".into() } else { p.name.clone() }).collect() } else { vec![] };
    // Whoever's face it is stands first among the parts.
    let from = draft.folk.now().map(|who| who.from.clone()).unwrap_or_default();
    let now = draft.open.then(|| (into, draft.group, people, if (2..=FACE.len()).contains(&draft.group) { from.clone() } else { String::new() }, FACE_PARTS.load(Ordering::Relaxed)));
    if *shown == now {
        return;
    }
    shown.clone_from(&now);
    commands.entity(into).despawn_children();
    let Some((_, group, people, ..)) = now else { return };
    let all = rows(group);
    let clothes = all.iter().any(|r| matches!(r, Row::Slide(_, Slide::Worn(_))));
    for (i, row) in all.into_iter().enumerate() {
        let gap = if !clothes { 14 } else if i % 3 == 2 { 20 } else { 8 };
        let line = commands.spawn((ChildOf(into), Node { min_height: px(28), align_items: AlignItems::Center, column_gap: px(8), margin: UiRect::bottom(px(gap)), flex_shrink: 0.0, ..default() })).id();
        let (Row::Pick(says, _) | Row::Slide(says, _)) = row;
        commands.spawn((ChildOf(line), Node { width: px(124), flex_shrink: 0.0, ..default() }, children![(Label(i), words(says, 14.0, pearl()))]));
        match row {
            Row::Slide(_, slide) => {
                // Higher than the line one sees, so that it is easily hit.
                let bar = commands.spawn((ChildOf(line), Bar(i), Node { width: px(330), height: px(26), align_items: AlignItems::Center, ..default() })).id();
                commands.spawn((ChildOf(bar), BackgroundColor(rim()), Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(11), height: px(4), ..default() }));
                if !slide.from_nothing() {
                    commands.spawn((ChildOf(bar), BackgroundColor(muted()), Node { position_type: PositionType::Absolute, left: percent(50), margin: UiRect::left(px(-1)), top: px(6), width: px(2), height: px(14), ..default() }));
                }
                commands.spawn((ChildOf(bar), Fill(i), BackgroundColor(gold()), Node { position_type: PositionType::Absolute, top: px(11), height: px(4), ..default() }));
                commands.spawn((ChildOf(bar), Knob(i), BackgroundColor(gold()), Node { position_type: PositionType::Absolute, top: px(4), width: px(8), height: px(18), margin: UiRect::left(px(-4)), ..default() }));
                commands.spawn((ChildOf(line), Node { width: px(52), justify_content: JustifyContent::FlexEnd, ..default() }, children![(Number(i), words("", 14.0, muted()))]));
            }
            Row::Pick(_, pick) => {
                let wraps = Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(6), width: px(424), ..default() };
                let into = commands.spawn((ChildOf(line), wraps)).id();
                let tone = |commands: &mut Commands, at: usize, tone: Option<Tone>| {
                    let frame = (ChildOf(into), Press::Pick(pick, at), BorderColor::from(rim()));
                    match tone {
                        // The frame stands a little off, so that it is seen round a dark color too.
                        Some(t) => commands.spawn((frame, Node { width: px(30), height: px(28), border: UiRect::all(px(1.5)), padding: UiRect::all(px(2)), ..default() }, children![(BackgroundColor(Color::srgb_u8(t[0], t[1], t[2])), Node { width: percent(100), height: percent(100), ..default() })])),
                        None => commands.spawn((frame, Node { height: px(28), border: UiRect::all(px(1.5)), padding: UiRect::horizontal(px(7)), align_items: AlignItems::Center, ..default() }, children![(Text::new("As made"), font(13.0), TextColor(pearl()), TextLayout::no_wrap())])),
                    };
                };
                match pick.offer() {
                    Offer::Styles(styles) if group != 0 && let Some(kind) = pictured(pick) => {
                        for (k, style) in styles.iter().enumerate() {
                            commands.spawn((
                                ChildOf(into),
                                Press::Pick(pick, k),
                                BorderColor::from(rim()),
                                Node { width: px(78), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::bottom(px(2)), border: UiRect::all(px(1.5)), ..default() },
                                children![
                                    (ImageNode::new(assets.load(style_picture(kind, style.id))), Node { width: px(72), height: px(72), ..default() }),
                                    (Text::new(style.says), font(11.0), TextColor(pearl()), TextLayout::no_wrap())
                                ],
                            ));
                        }
                    }
                    Offer::Styles(styles) => styles.iter().enumerate().for_each(|(k, s)| button(&mut commands, into, Press::Pick(pick, k), s.says, false, 28.0)),
                    Offer::Tones(tones) => tones.iter().enumerate().for_each(|(k, t)| tone(&mut commands, k, Some(*t))),
                    Offer::Dyes => std::iter::once(None).chain(DYES.iter().copied().map(Some)).enumerate().for_each(|(k, t)| tone(&mut commands, k, t)),
                    Offer::People => {
                        people.iter().enumerate().for_each(|(k, name)| button(&mut commands, into, Press::Pick(pick, k), name, false, 28.0));
                        if people.len() < MOST {
                            button(&mut commands, into, Press::New, "+ New", false, 28.0);
                        }
                        if people.len() > 1 {
                            button(&mut commands, into, Press::Remove, "Remove", false, 28.0);
                        }
                    }
                    Offer::Looks => {
                        for (k, look) in looks().iter().enumerate() {
                            commands.spawn((
                                ChildOf(into),
                                Press::Pick(pick, k),
                                BorderColor::from(rim()),
                                Node { width: px(76), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::bottom(px(2)), border: UiRect::all(px(1.5)), ..default() },
                                children![
                                    (ImageNode::new(assets.load(look_picture(look))), Node { width: px(66), height: px(66), ..default() }),
                                    (Text::new(&look.name), font(12.0), TextColor(pearl()), TextLayout::no_wrap())
                                ],
                            ));
                        }
                    }
                    Offer::Builds => BUILDS.iter().enumerate().for_each(|(k, b)| button(&mut commands, into, Press::Pick(pick, k), b.0, false, 28.0)),
                    Offer::Parts(part) => {
                        for (k, head) in std::iter::once(from.as_str()).chain(others(&from).map(|h| h.id)).enumerate() {
                            let size = Node { width: px(PART_WIDE), height: px(PART_HIGH[part]), border: UiRect::all(px(1.5)), ..default() };
                            let tile = commands.spawn((ChildOf(into), Press::Pick(pick, k), BorderColor::from(rim()), size, children![(ImageNode::new(assets.load(part_picture(part, head))), Node { width: percent(100), height: percent(100), ..default() })])).id();
                            if k == 0 {
                                let over = Node { position_type: PositionType::Absolute, bottom: px(0), left: px(0), right: px(0), justify_content: JustifyContent::Center, ..default() };
                                commands.spawn((ChildOf(tile), BackgroundColor(ink()), over, children![(Text::new("Own"), font(10.5), TextColor(pearl()), TextLayout::no_wrap())]));
                            }
                        }
                    }
                    Offer::Heads => {
                        let size = face_size(pick == Pick::Head, HEADS.len());
                        for (k, head) in HEADS.iter().enumerate() {
                            let tile = commands.spawn((
                                ChildOf(into),
                                Press::Pick(pick, k),
                                BorderColor::from(rim()),
                                Node { width: px(size), height: px(size), border: UiRect::all(px(2)), ..default() },
                                children![(ImageNode::new(assets.load(head_picture(head.id))), Node { width: percent(100), height: percent(100), ..default() })],
                            )).id();
                            if pick == Pick::With {
                                let over = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
                                commands.spawn((ChildOf(tile), Nobody(k), Visibility::Hidden, BackgroundColor(ink()), over, children![(Text::new("Nobody"), font(if size < 60 { 10.5 } else { 12.0 }), TextColor(pearl()), TextLayout::no_wrap())]));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Bars and numbers as they are now, and which line the keys are at.
fn fill(
    draft: Res<Draft>,
    focus: Res<InputFocus>,
    entry: Single<Entity, With<NameLine>>,
    mut fills: Query<(&Fill, &mut Node), Without<Knob>>,
    mut knobs: Query<(&Knob, &mut Node), Without<Fill>>,
    mut numbers: Query<(&Number, &mut Text)>,
    mut labels: Query<(&Label, &mut TextColor)>,
    (figure, mut coming, mut nobody): (Res<Figure>, Query<&mut Visibility, With<Coming>>, Query<(&Nobody, &mut Visibility), Without<Coming>>),
) {
    if !draft.open {
        return;
    }
    for mut words in &mut coming {
        words.set_if_neq(if figure.stands || figure.ready { Visibility::Hidden } else { Visibility::Inherited });
    }
    let Some(who) = draft.folk.now() else { return };
    for (tile, mut over) in &mut nobody {
        over.set_if_neq(if HEADS[tile.0].id == who.from { Visibility::Inherited } else { Visibility::Hidden });
    }
    let all = rows(draft.group);
    let slide = |i: usize| match all.get(i) {
        Some(Row::Slide(_, slide)) => Some(*slide),
        _ => None,
    };
    for (fill, mut node) in &mut fills {
        let Some(slide) = slide(fill.0) else { continue };
        let v = slide.now(who);
        // What goes from nothing to all is filled from the left, the others from the middle.
        let (left, width) = if slide.from_nothing() { (percent(0), percent((v + 1.0) * 50.0)) } else { (percent(50.0 + v.min(0.0) * 50.0), percent(v.abs() * 50.0)) };
        if node.left != left || node.width != width {
            (node.left, node.width) = (left, width);
        }
    }
    for (knob, mut node) in &mut knobs {
        let Some(v) = slide(knob.0).map(|s| s.now(who)) else { continue };
        let left = percent(50.0 + v * 50.0);
        if node.left != left {
            node.left = left;
        }
    }
    for (number, mut text) in &mut numbers {
        if let Some(slide) = slide(number.0) {
            text.set_if_neq(Text(slide.says(who)));
        }
    }
    let typing = focus.get() == Some(*entry);
    for (label, mut color) in &mut labels {
        color.set_if_neq(TextColor(if label.0 == draft.row && !typing { gold() } else { pearl() }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dozen_faces_leave_room_for_the_sliders() {
        // As `lay_out` puts them: 424 wide with 6 between, 14 after each line; 505 high, of which each slider takes 42.
        let high = |large: bool, many: usize| {
            let size = face_size(large, many) as usize;
            many.div_ceil((424 + 6) / (size + 6)) * (size + 6) - 6 + 14
        };
        for many in 1..=12 {
            let sliders = rows(1).iter().filter(|r| matches!(r, Row::Slide(..))).count();
            assert!(high(true, many) + high(false, many) + sliders * 42 <= 510, "{many} faces");
        }
    }

    #[test]
    fn there_is_a_picture_of_everybody_to_begin_from() {
        let all = looks().iter().map(look_picture).chain(HEADS.iter().map(|h| h.id).chain(crate::ui::desktop::folk::ANEW.map(|a| a.1)).map(|h| format!("things/people/page/{h}.jpg")))
            .chain([Pick::Cut, Pick::Beard, Pick::Is(Wears::Hat)].into_iter().flat_map(|pick| match pick.offer() {
                Offer::Styles(styles) => styles.iter().map(|s| style_picture(pictured(pick).unwrap(), s.id)).collect::<Vec<_>>(),
                _ => panic!("{pick:?} is not chosen by its style"),
            }));
        for picture in all {
            let (wide, high) = image::image_dimensions(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(&picture)).unwrap();
            assert!(wide == high && wide >= 200, "{picture}");
        }
        for (k, head) in (0..PARTS.len()).flat_map(|k| HEADS.iter().map(move |h| (k, h.id))) {
            let picture = part_picture(k, head);
            let (wide, high) = image::image_dimensions(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(&picture)).unwrap();
            assert!(wide >= 130 && (wide as f32 / high as f32 - (PART_WIDE - 3.0) / (PART_HIGH[k] - 3.0)).abs() < 0.03, "{picture}: {wide} by {high}");
        }
    }

    /// As `lay_out` puts them: 505 high, of which each slider takes 42.
    #[test]
    fn parts_and_their_sliders_fit_on_one_page() {
        for group in 2..=FACE.len() {
            let all = rows(group);
            let Some(Row::Pick(_, Pick::Part(k))) = all.first() else { panic!("no parts in {}", group_name(group)) };
            let lines = HEADS.len().div_ceil(((424.0 + 6.0) / (PART_WIDE + 6.0)) as usize) as f32;
            assert!(lines * (PART_HIGH[*k] + 6.0) - 6.0 + 14.0 + (all.len() - 1) as f32 * 42.0 <= 505.0, "{}", group_name(group));
        }
    }

    /// Another face as the first choice has its own parts again, and nobody has a part of themselves.
    #[test]
    fn a_part_is_somebody_elses_or_ones_own() {
        let mut d = draft();
        Pick::Part(1).take(&mut d.folk, 3);
        let whose = d.folk.now().unwrap().parts["nose"].clone();
        Pick::Head.take(&mut d.folk, HEADS.iter().position(|h| h.id == whose).unwrap());
        assert!(d.folk.now().unwrap().parts.is_empty() && Pick::Part(1).now(&d.folk) == Some(0));
    }

    fn draft() -> Draft {
        Draft { folk: Folk { who: 0, all: vec![Person::default()] }, ..default() }
    }

    #[test]
    fn everything_can_be_undone_and_done_again() {
        let mut d = draft();
        let mut seen = vec![d.folk.clone()];
        for dice in 0..5 {
            d.random(dice);
            seen.push(d.folk.clone());
        }
        for was in seen.iter().rev().skip(1) {
            d.back(false);
            assert_eq!(d.folk, *was);
        }
        d.back(false);
        assert_eq!(d.folk, seen[0]);
        for next in &seen[1..] {
            d.back(true);
            assert_eq!(d.folk, *next);
        }
    }

    #[test]
    fn a_reset_group_is_as_modelled_and_the_others_stay() {
        for group in 0..GROUPS {
            let mut d = draft();
            d.random(41);
            let was = d.folk.now().unwrap().clone();
            d.group = group;
            d.middle();
            let who = d.folk.now().unwrap().clone();
            let mine = rows(group);
            for row in &mine {
                if let Row::Slide(_, slide @ (Slide::Kit(..) | Slide::Worn(_))) = row
                    && *slide != Slide::Kit("figure", true)
                {
                    assert_eq!(slide.now(&who), 0.0);
                }
            }
            for (name, v) in &was.face {
                if !mine.iter().any(|r| matches!(r, Row::Slide(_, Slide::Kit(n, false)) if n == name)) {
                    assert_eq!(who.face.get(name), Some(v));
                }
            }
            assert_eq!((who.name, who.from), (was.name, was.from));
        }
    }

    #[test]
    fn every_choice_can_be_taken() {
        for group in 0..GROUPS {
            for row in rows(group) {
                let Row::Pick(_, pick) = row else { continue };
                let mut d = draft();
                for i in 0..pick.many(&d.folk) {
                    pick.take(&mut d.folk, i);
                    assert_eq!(pick.now(&d.folk), Some(i), "{pick:?}");
                }
            }
        }
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(arrive).initialize(&mut world);
        _ = IntoSystem::into_system(open).initialize(&mut world);
        _ = IntoSystem::into_system(press_keys).initialize(&mut world);
        _ = IntoSystem::into_system(mouse).initialize(&mut world);
        _ = IntoSystem::into_system(name).initialize(&mut world);
        _ = IntoSystem::into_system(lay_out).initialize(&mut world);
        _ = IntoSystem::into_system(fill).initialize(&mut world);
        _ = IntoSystem::into_system(dress).initialize(&mut world);
    }
}
