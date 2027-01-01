//! The cinema shows who builds the world and what they say and do (the owner's note 166): the one who leads on the big screen, the
//! others three to a screen beside it, as in a terminal that is split. Switch `cinema_crew`.
//!
//! Names, words and pictures come from the server while the game runs, from the one it came from, and none of them stand in here.
//! Nobody there, or nothing to tell, and the cinema shows its pictures. It asks only while somebody is in the hall, on a thread of
//! its own, and a screen is drawn only when a line of it is new.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{PipelineCache, TextureFormat};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::text::{LineBreak, LineHeight, TextLayout};
use serde_json::Value;

use super::look::{bold, font, gold, ink, muted, pearl, rim};
use super::net::{Door, Net};
use super::unattended;
use crate::world::cinema::{Billing, color_of};

const SIZE: UVec2 = UVec2::new(1280, 720);
/// Seconds between two questions; while nobody answers; and until the list of who there is is asked for anew, which is long.
const ASKS: f32 = 3.0;
const ASKS_IN_VAIN: f32 = 30.0;
const WHO: f32 = 60.0;
/// So many times in a row without an answer, and the pictures run again.
const PATIENCE: u32 = 3;
/// The newest picture of somebody is on the big screen after so many seconds, then every so many, for so many.
const PICTURE: [f32; 3] = [90.0, 600.0, 12.0];
/// A new line comes so many seconds after the one before.
const LINE: f32 = 0.10;
/// So many pictures long a camera draws what has changed: the letters come a picture later than the boxes.
const DRAWS: u8 = 4;
/// And the first time so many, counted from when the card has made all it needs: letters want a program of their own, and without it
/// only the ground of the page is drawn. Until then the hall shows its pictures.
const FIRST: u8 = 90;
/// But no longer than so many seconds: something else may always be in the making.
const MAKES: f32 = 20.0;
/// Whoever has not answered after so many seconds will not.
const LOST: f32 = 120.0;
/// Nobody reads further back.
const KEEPS: usize = 60;
const OTHERS: usize = 6;

/// Height of the letters, lines, and letters to a line: on the big screen and in a pane beside it.
#[derive(Clone, Copy)]
struct Print {
    high: f32,
    lines: usize,
    wide: usize,
}
const LARGE: Print = Print { high: 34.0, lines: 13, wide: 63 };
const SMALL: Print = Print { high: 38.0, lines: 3, wide: 57 };

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Says,
    Tells,
    Does,
}

#[derive(Clone, PartialEq, Debug)]
struct Line {
    kind: Kind,
    text: String,
}

#[derive(Clone, PartialEq, Debug)]
struct Agent {
    name: String,
    doing: String,
    leads: bool,
}

#[derive(Clone, PartialEq, Debug)]
struct Item {
    id: u64,
    who: String,
    kind: Kind,
    text: String,
}

struct Somebody {
    is: Agent,
    lines: Vec<Line>,
    /// How many of them are on the screen; the rest come one by one.
    shown: usize,
    /// The newest thing heard of them: what comes again because it has ended is no news.
    newest: u64,
}

impl Somebody {
    fn hears(&mut self, items: &[Item], wide: usize) {
        for item in items.iter().filter(|i| i.who == self.is.name && i.id > self.newest) {
            self.lines.extend(wrapped(&item.text, wide).into_iter().map(|text| Line { kind: item.kind, text }));
        }
        self.newest = items.iter().filter(|i| i.who == self.is.name).map(|i| i.id).fold(self.newest, u64::max);
        let old = self.lines.len().saturating_sub(KEEPS);
        self.lines.drain(..old);
        self.shown = self.shown.saturating_sub(old);
    }
}

enum News {
    /// Who there is, if that was asked; what was said and done; and up to where that goes.
    Said(Option<Vec<Agent>>, Vec<Item>, u64),
    Picture(Box<Image>, Vec3, String),
    /// There is none, or it is no good.
    NoPicture,
    Nobody,
}

#[derive(Resource)]
struct Crew {
    send: Sender<News>,
    back: Mutex<Receiver<News>>,
    all: Vec<Somebody>,
    last: u64,
    /// A question is on its way.
    asking: bool,
    in_vain: u32,
    asked: f32,
    /// Seconds: until the next question, until who there is is asked for, until the next picture, until the next line.
    next: f32,
    who: f32,
    picture: f32,
    line: f32,
    /// The picture that is on the big screen, whose it is and what it shows, and for how long still.
    on: Option<(Handle<Image>, Vec3, String, f32)>,
    drawn: Option<Drawn>,
}

impl Default for Crew {
    fn default() -> Self {
        let (send, back) = channel();
        Self { send, back: Mutex::new(back), all: vec![], last: 0, asking: false, in_vain: 0, asked: 0.0, next: 0.0, who: 0.0, picture: PICTURE[0], line: 0.0, on: None, drawn: None }
    }
}

/// The three screens: what they are drawn into, by which camera, from which boxes, and how many pictures long still.
struct Drawn {
    images: [Handle<Image>; 3],
    cameras: [Entity; 3],
    roots: [Entity; 3],
    left: [u8; 3],
    /// Something may be new on it.
    marked: [bool; 3],
    lit: [Vec3; 3],
    /// Each was drawn once, and with everything that draws it.
    ready: bool,
    /// Seconds since there are screens.
    since: f32,
}

/// Programs the card still waits for.
#[derive(Resource, Clone, Default)]
struct Unmade(Arc<AtomicUsize>);

pub struct CrewPlugin;

impl Plugin for CrewPlugin {
    fn build(&self, app: &mut App) {
        let unmade = Unmade::default();
        app.init_resource::<Crew>().insert_resource(unmade.clone()).add_systems(Update, (ask, hear, draw).chain().run_if(wanted));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(unmade).add_systems(Render, (|cache: Res<PipelineCache>, unmade: Res<Unmade>| unmade.0.store(cache.waiting_pipelines().count(), Relaxed)).in_set(RenderSystems::Cleanup));
        }
    }
}

/// In the hall, and for one picture after it, to put everything away.
fn wanted(billing: Res<Billing>, crew: Res<Crew>) -> bool {
    billing.asked || crew.drawn.is_some() || !crew.all.is_empty() || crew.asking
}

/// For pictures without a server: a file with what it would have said.
fn made_up() -> Option<String> {
    if cfg!(feature = "autotest") { std::env::var("MINDTIDE_CREW").ok().and_then(|path| std::fs::read_to_string(path).ok()) } else { None }
}

fn ask(time: Res<Time<Real>>, billing: Res<Billing>, net: Option<Res<Net>>, mut crew: ResMut<Crew>) {
    let dt = time.delta_secs().min(0.5);
    if crew.asking {
        crew.asked += dt;
        if crew.asked > LOST {
            (crew.asking, crew.in_vain) = (false, crew.in_vain + 1);
        }
        return;
    }
    if !billing.asked {
        return;
    }
    (crew.next, crew.who, crew.picture) = (crew.next - dt, crew.who - dt, crew.picture - dt);
    if crew.next > 0.0 {
        return;
    }
    (crew.asking, crew.asked, crew.next) = (true, 0.0, if crew.in_vain >= PATIENCE { ASKS_IN_VAIN } else { ASKS });
    let send = crew.send.clone();
    if let Some(said) = made_up() {
        let said: Value = serde_json::from_str(&said).unwrap_or_default();
        _ = send.send(News::Said(Some(agents(&said)), items(&said), 1));
        return;
    }
    let Some(net) = net.filter(|_| !unattended()) else {
        _ = send.send(News::Nobody);
        return;
    };
    let door = net.open();
    if crew.picture <= 0.0 && !crew.all.is_empty() {
        crew.picture = PICTURE[1];
        net.apart(move |_| _ = send.send(newest_picture(&door).unwrap_or(News::NoPicture)));
        return;
    }
    let whole = crew.all.is_empty() || crew.who <= 0.0;
    if whole {
        crew.who = WHO;
    }
    let (names, last) = (crew.all.iter().map(|s| s.is.name.clone()).collect(), crew.last);
    net.apart(move |_| _ = send.send(question(&door, whole, names, last).unwrap_or(News::Nobody)));
}

/// On a thread of its own. At first the last things of each, after that only what is new.
fn question(door: &Door, whole: bool, mut names: Vec<String>, last: u64) -> Option<News> {
    // Nobody at all is no news: the server has just begun to look, or could not. Whoever is on the screens stays there.
    let there = if whole { Some(agents(&door.json("GET", "/api/dashboard", None, 10).ok()?)).filter(|all| !all.is_empty()) } else { None };
    if last > 0 && !names.is_empty() {
        let said = door.json("GET", &format!("/api/dashboard/stream?after={last}"), None, 8).ok()?;
        return Some(News::Said(there, items(&said), said["last"].as_u64().unwrap_or(last)));
    }
    if let Some(there) = &there {
        names = there.iter().map(|a| a.name.clone()).collect();
    }
    let (mut all, mut until) = (vec![], u64::MAX);
    for name in names.iter().filter(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        let said = door.json("GET", &format!("/api/dashboard/stream?who={name}"), None, 8).ok()?;
        all.extend(items(&said));
        until = until.min(said["last"].as_u64().unwrap_or(0));
    }
    Some(News::Said(there, all, if until == u64::MAX { 0 } else { until }))
}

fn newest_picture(door: &Door) -> Option<News> {
    let said = door.json("GET", "/api/dashboard/gallery", None, 8).ok()?;
    let one = said["items"].as_array()?.first()?;
    // Only from there, whatever it says.
    let path = one["picture"].as_str().filter(|p| p.starts_with("/api/dashboard/gallery/"))?;
    let (code, bytes) = door.ask("GET", path, None, 15).ok()?;
    if code != 200 || bytes.len() > 12 << 20 {
        return None;
    }
    let kind = ImageType::MimeType(if bytes.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" });
    let image = Image::from_buffer(&bytes, kind, CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::default()).ok()?;
    let of = |key: &str| clean(one[key].as_str().unwrap_or_default());
    let words = [of("who"), of("title")].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(": ");
    Some(News::Picture(Box::new(image.clone()), color_of(&image)?, words))
}

/// Who there is: the one who leads first, then the others who were heard of, in the server's order.
fn agents(said: &Value) -> Vec<Agent> {
    let all = said["pulse"]["agents"].as_array().map(Vec::as_slice).unwrap_or_default();
    let one = |a: &Value| {
        let name = a["name"].as_str().filter(|n| !n.is_empty())?;
        Some(Agent { name: name.into(), doing: clean(a["doing"].as_str().unwrap_or_default()), leads: a["role"] == "orchestrator" })
    };
    let (mut first, others): (Vec<_>, Vec<_>) = all.iter().filter(|a| a["heard_iso"].is_string()).filter_map(one).partition(|a| a.leads);
    first.truncate(1);
    first.extend(others.into_iter().take(OTHERS));
    first
}

fn items(said: &Value) -> Vec<Item> {
    let one = |i: &Value| {
        let (who, text) = (i["who"].as_str()?, i["text"].as_str()?);
        let kind = match i["kind"].as_str()? {
            "says" => Kind::Says,
            "message" => Kind::Tells,
            "does" => Kind::Does,
            _ => return None,
        };
        let text = match (kind, i["to"].as_str()) {
            (Kind::Tells, Some(to)) => format!("→ {to}: {text}"),
            (Kind::Tells, None) => format!("→ {text}"),
            (Kind::Does, _) => format!("● {text}"),
            _ => text.into(),
        };
        Some(Item { id: i["id"].as_u64()?, who: who.into(), kind, text })
    };
    said["items"].as_array().map(|all| all.iter().filter_map(one).collect()).unwrap_or_default()
}

/// What the letters of the menus have a sign for; for anything else there is one that says so, and what only dresses up the sign
/// before it goes.
fn clean(text: &str) -> String {
    let sign = |c: char| match c {
        '\n' => Some('\n'),
        ' '..='~' | '¡'..='ÿ' | 'А'..='я' => Some(c),
        'Ā'..='ſ' if !"ĔĕĬĭĲĳĸĿŀŉŎŏ".contains(c) => Some(c),
        '…' | '–' | '—' | '→' | '←' | '•' | '│' | '─' | '“' | '”' | '’' | '●' | '≥' => Some(c),
        '\t' | '\u{a0}' | '\u{2009}' | '\u{202f}' => Some(' '),
        '‘' => Some('’'),
        '✓' | '✔' | '✅' => Some('+'),
        '✗' | '❌' => Some('×'),
        c if c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{300}'..='\u{36f}') => None,
        _ => Some('·'),
    };
    let text: String = text.replace("**", "").replace('`', "").chars().filter_map(sign).collect();
    text.trim().into()
}

/// In lines of so many letters; a word that is longer than a line is broken.
fn wrapped(text: &str, wide: usize) -> Vec<String> {
    let mut out = vec![];
    for part in clean(text).lines() {
        let mut line = String::new();
        let mut long = 0;
        for word in part.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            if long > 0 && long + 1 + word.len() > wide {
                out.push(std::mem::take(&mut line));
                long = 0;
            }
            if long > 0 {
                line.push(' ');
                long += 1;
            }
            while word.len() > wide {
                out.push(word.drain(..wide).collect());
            }
            long += word.len();
            line.extend(word);
        }
        if long > 0 {
            out.push(line);
        }
    }
    out
}

fn short(text: &str, wide: usize) -> String {
    if text.chars().count() <= wide { text.into() } else { text.chars().take(wide.saturating_sub(1)).chain(['…']).collect() }
}

fn hear(mut crew: ResMut<Crew>, mut images: ResMut<Assets<Image>>, billing: Res<Billing>) {
    let news: Vec<News> = crew.back.lock().map(|back| back.try_iter().collect()).unwrap_or_default();
    for news in news {
        crew.asking = false;
        if !billing.asked {
            continue;
        }
        match news {
            News::Said(there, items, last) => {
                let first = crew.all.is_empty();
                if let Some(there) = there {
                    crew.takes(there);
                }
                crew.in_vain = if crew.all.is_empty() { crew.in_vain + 1 } else { 0 };
                crew.last = last;
                let crew = &mut *crew;
                for one in &mut crew.all {
                    let wide = if one.is.leads { LARGE } else { SMALL }.wide;
                    one.hears(&items, wide);
                    if first {
                        one.shown = one.lines.len();
                    }
                }
                crew.touched();
            }
            News::Picture(image, color, words) => {
                crew.on = Some((images.add(*image), color, words, PICTURE[2]));
                crew.touch(0);
            }
            News::NoPicture => {}
            News::Nobody => crew.in_vain += 1,
        }
    }
}

impl Crew {
    /// Who is there now. Whoever was there keeps what they said.
    fn takes(&mut self, there: Vec<Agent>) {
        let mut had = std::mem::take(&mut self.all);
        for is in there {
            let was = had.iter().position(|s| s.is.name == is.name).map(|i| had.swap_remove(i));
            self.all.push(Somebody { is: is.clone(), ..was.unwrap_or(Somebody { is, lines: vec![], shown: 0, newest: 0 }) });
        }
    }

    /// This screen is not as it should be any more.
    fn touch(&mut self, screen: usize) {
        if let Some(drawn) = &mut self.drawn {
            drawn.marked[screen] = true;
        }
    }

    /// Only who has a new line, or something else to do, is drawn anew: `draw` sees for itself whether anything differs.
    fn touched(&mut self) {
        (0..3).for_each(|screen| self.touch(screen));
    }

    /// Who is on which screen.
    fn on_screen(&self, screen: usize) -> Vec<&Somebody> {
        match screen {
            0 => self.all.iter().filter(|s| s.is.leads).collect(),
            _ => self.all.iter().filter(|s| !s.is.leads).skip((screen - 1) * 3).take(3).collect(),
        }
    }

    fn there(&self) -> bool {
        !self.all.is_empty() && self.in_vain < PATIENCE
    }
}

/// What stands on one screen. Two that are the same look the same.
#[derive(Clone, PartialEq, Default)]
struct Page {
    /// How much larger the menus are drawn than they are: on the screens here nothing is.
    scale: f32,
    panes: Vec<(String, String, Vec<Line>)>,
    picture: Option<(Handle<Image>, String)>,
}

fn page(crew: &Crew, screen: usize, scale: f32) -> Page {
    let print = if screen == 0 { LARGE } else { SMALL };
    let pane = |one: &Somebody| {
        let upto = one.shown.min(one.lines.len());
        (one.is.name.clone(), one.is.doing.clone(), one.lines[upto.saturating_sub(print.lines)..upto].to_vec())
    };
    let picture = crew.on.as_ref().filter(|_| screen == 0).map(|on| (on.0.clone(), on.2.clone()));
    Page { scale, panes: crew.on_screen(screen).into_iter().map(pane).collect(), picture }
}

fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut crew: ResMut<Crew>,
    mut billing: ResMut<Billing>,
    mut images: ResMut<Assets<Image>>,
    (scale, unmade): (Option<Res<UiScale>>, Res<Unmade>),
    mut cameras: Query<&mut Camera>,
    mut pages: Local<[Option<Page>; 3]>,
) {
    let crew = &mut *crew;
    if !billing.asked || !crew.there() {
        if let Some(drawn) = crew.drawn.take() {
            drawn.cameras.iter().chain(&drawn.roots).for_each(|e| commands.entity(*e).despawn());
            *pages = default();
        }
        if billing.on.is_some() {
            billing.on = None;
        }
        if !billing.asked && !crew.asking {
            *crew = Crew::default();
        }
        return;
    }
    let dt = time.delta_secs().min(0.5);
    if let Some(on) = &mut crew.on {
        on.3 -= dt;
        if on.3 <= 0.0 {
            crew.on = None;
            crew.touch(0);
        }
    }
    crew.line -= dt;
    if crew.line <= 0.0 && crew.all.iter().any(|s| s.shown < s.lines.len()) {
        crew.line = LINE;
        for one in crew.all.iter_mut().filter(|s| s.shown < s.lines.len()) {
            one.shown += 1;
        }
        crew.touched();
    }
    if crew.drawn.is_none() {
        crew.drawn = Some(set_up(&mut commands, &mut images));
    }
    if scale.as_ref().is_some_and(|s| s.is_changed()) {
        crew.touched();
    }
    let scale = scale.map_or(1.0, |s| s.0.max(0.01));
    let now = [0, 1, 2].map(|screen| page(crew, screen, scale));
    let Some(drawn) = &mut crew.drawn else { return };
    drawn.since += dt;
    let makes = !drawn.ready && drawn.since < MAKES && unmade.0.load(Relaxed) > 0;
    for (screen, now) in now.into_iter().enumerate() {
        // Marked, but the same: nothing is drawn.
        if std::mem::take(&mut drawn.marked[screen]) && pages[screen].as_ref() != Some(&now) {
            fill(&mut commands, drawn.roots[screen], &now, if screen == 0 { LARGE } else { SMALL });
            drawn.lit[screen] = crew.on.as_ref().filter(|_| screen == 0).map_or_else(|| glow(&now, screen), |on| on.1);
            drawn.left[screen] = if pages[screen].is_none() { FIRST } else { DRAWS.max(drawn.left[screen]) };
            pages[screen] = Some(now);
        }
        if let Ok(mut camera) = cameras.get_mut(drawn.cameras[screen]) {
            let draws = drawn.left[screen] > 0;
            if camera.is_active != draws {
                camera.is_active = draws;
            }
            drawn.left[screen] = if makes { FIRST } else { drawn.left[screen].saturating_sub(1) };
        }
    }
    drawn.ready |= pages.iter().all(Option::is_some) && drawn.left.iter().all(|left| *left <= DRAWS);
    if drawn.ready {
        let on = [0, 1, 2].map(|i| (drawn.images[i].clone(), drawn.lit[i]));
        if billing.on.as_ref() != Some(&on) {
            billing.on = Some(on);
        }
    }
}

/// The light of a screen full of letters, on the whole.
fn glow(page: &Page, screen: usize) -> Vec3 {
    let most = if screen == 0 { LARGE.lines } else { 3 * SMALL.lines } as f32;
    let full = page.panes.iter().map(|p| p.2.len()).sum::<usize>() as f32 / most;
    let of = |c: Color| { let c = c.to_linear(); Vec3::new(c.red, c.green, c.blue) };
    of(ink()) + of(pearl()) * (0.02 + 0.07 * full)
}

fn set_up(commands: &mut Commands, images: &mut Assets<Image>) -> Drawn {
    let pictures = [0, 1, 2].map(|_| images.add(Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Bgra8UnormSrgb, None)));
    let cameras = [0, 1, 2].map(|i| {
        let camera = Camera { order: -10 - i as isize, is_active: false, clear_color: ClearColorConfig::Custom(ink().with_alpha(1.0)), ..default() };
        commands.spawn((Name::new("Cinema_Crew_Eye"), Camera2d, camera, RenderTarget::Image(pictures[i].clone().into()), Msaa::Off)).id()
    });
    let roots = cameras.map(|eye| {
        let node = Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, overflow: Overflow::clip(), ..default() };
        commands.spawn((Name::new("Cinema_Crew_Screen"), UiTargetCamera(eye), node)).id()
    });
    Drawn { images: pictures, cameras, roots, left: [0; 3], marked: [true; 3], lit: [Vec3::ZERO; 3], ready: false, since: 0.0 }
}

fn letters(text: String, (size, fat): (f32, bool), color: Color, high: f32, scale: f32) -> impl Bundle {
    let look = if fat { bold(size / scale) } else { font(size / scale) };
    let layout = TextLayout { linebreak: LineBreak::NoWrap, ..default() };
    (Text::new(text), look, TextColor(color), LineHeight::RelativeToFont(1.33 * high / size), layout, Node { height: px(high * 1.33 / scale), flex_shrink: 0.0, ..default() })
}

fn fill(commands: &mut Commands, root: Entity, page: &Page, print: Print) {
    commands.entity(root).despawn_related::<Children>();
    let scale = page.scale;
    let px = |v: f32| Val::Px(v / scale);
    if let Some((picture, words)) = &page.picture {
        commands.entity(root).with_children(|root| {
            root.spawn(Node { width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
                .with_child((ImageNode::new(picture.clone()), Node { max_width: percent(100), max_height: percent(100), ..default() }));
            root.spawn((Node { position_type: PositionType::Absolute, left: px(0.0), bottom: px(0.0), padding: UiRect::axes(px(24.0), px(10.0)), ..default() }, BackgroundColor(ink().with_alpha(0.85))))
                .with_child(letters(short(words, 80), (26.0, false), pearl(), 26.0, scale));
        });
        return;
    }
    let high = print.high;
    commands.entity(root).with_children(|root| {
        for (name, doing, lines) in &page.panes {
            let pane = Node { flex_grow: 1.0, flex_basis: px(0.0), min_height: px(0.0), flex_direction: FlexDirection::Column, border: UiRect::all(px(2.0)), padding: UiRect::axes(px(20.0), px(6.0)), overflow: Overflow::clip(), ..default() };
            root.spawn((pane, BorderColor::all(rim()))).with_children(|pane| {
                pane.spawn(Node { column_gap: px(high * 0.6), flex_shrink: 0.0, ..default() }).with_children(|head| {
                    head.spawn(letters(short(name, 20), (high, true), gold(), high, scale));
                    head.spawn(letters(short(doing, (print.wide * 5 / 4).saturating_sub(name.chars().count().min(20) * 5 / 4 + 4)), (high * 0.8, false), muted(), high, scale));
                });
                // The newest at the bottom.
                pane.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, justify_content: JustifyContent::FlexEnd, min_height: px(0.0), overflow: Overflow::clip(), ..default() }).with_children(|all| {
                    for line in lines {
                        let color = match line.kind {
                            Kind::Says => pearl(),
                            // To another of them: between the names and the steps, and as easy to read.
                            Kind::Tells => gold().mix(&pearl(), 0.35),
                            Kind::Does => muted(),
                        };
                        all.spawn(letters(line.text.clone(), (high, false), color, high, scale));
                    }
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(id: u64, who: &str, kind: &str, text: &str) -> Value {
        json!({ "id": id, "who": who, "kind": kind, "text": text })
    }

    fn there() -> Value {
        let one = |name: &str, role: &str| json!({ "name": name, "role": role, "doing": "**Waves** `a`", "heard_iso": "2030-01-01T00:00:00Z" });
        json!({ "pulse": { "agents": [one("ann", "builder"), one("lead", "orchestrator"), one("bo", "x"), one("cy", "x"), one("di", "x"), one("ed", "x"), one("fy", "x"), one("gus", "x"), { "name": "never heard of", "role": "x", "heard_iso": null }] } })
    }

    #[test]
    fn the_one_who_leads_is_on_the_big_screen_and_six_beside_it() {
        let mut crew = Crew::default();
        crew.takes(agents(&there()));
        let names = |screen| crew.on_screen(screen).iter().map(|s| s.is.name.clone()).collect::<Vec<_>>();
        assert_eq!((names(0), names(1), names(2)), (vec!["lead".into()], ["ann", "bo", "cy"].map(String::from).into(), ["di", "ed", "fy"].map(String::from).into()));
        assert_eq!(crew.all[0].is.doing, "Waves a");
    }

    #[test]
    fn an_answer_that_is_empty_or_makes_no_sense_is_nobody() {
        for said in [json!(null), json!({}), json!([]), json!({ "pulse": null }), json!({ "pulse": { "agents": [] } }), json!({ "pulse": { "agents": [3, {}, { "name": "" }] }, "items": "?" })] {
            assert!(agents(&said).is_empty() && items(&said).is_empty(), "{said}");
        }
        let mut crew = Crew::default();
        crew.takes(vec![]);
        assert!(!crew.there());
    }

    #[test]
    fn long_words_are_broken_and_no_line_is_too_long() {
        let text = format!("one {} two\n\n{}", "x".repeat(200), "three four ".repeat(30));
        for wide in [10, 63, 92] {
            let lines = wrapped(&text, wide);
            assert!(lines.iter().all(|l| !l.is_empty() && l.chars().count() <= wide), "{lines:?}");
            let all = |s: &str| s.split_whitespace().collect::<String>();
            assert_eq!(all(&lines.concat()), all(&text));
        }
        assert!(wrapped(" \n \t", 10).is_empty());
        assert_eq!(short("abcdef", 4), "abc…");
    }

    #[test]
    fn signs_the_letters_do_not_have_become_one_they_have() {
        assert_eq!(clean("**ok** ✅ `a\tb` 👍🏽 漢 é\u{fe0f}"), "ok + a b · · é");
        assert_eq!(clean("\u{1b}[31mred"), "[31mred");
    }

    #[test]
    fn what_was_said_comes_once_and_line_by_line() {
        let mut crew = Crew::default();
        crew.takes(agents(&there()));
        let said = json!({ "items": [item(1, "ann", "says", "hello"), item(2, "bo", "does", "builds"), item(3, "ann", "thinks", "no")] });
        for _ in 0..2 {
            crew.all.iter_mut().for_each(|s| s.hears(&items(&said), 40));
        }
        let ann = crew.all.iter().find(|s| s.is.name == "ann").unwrap();
        assert_eq!((ann.lines.len(), ann.shown), (1, 0));
        // And whoever stays keeps it.
        crew.takes(agents(&there()));
        assert_eq!(crew.all.iter().map(|s| s.lines.len()).sum::<usize>(), 2);
        let many = json!({ "items": (10..200).map(|i| item(i, "ann", "says", "a line")).collect::<Vec<_>>() });
        crew.all.iter_mut().for_each(|s| s.hears(&items(&many), 40));
        assert!(crew.all.iter().all(|s| s.lines.len() <= KEEPS && s.shown <= s.lines.len()));
    }

    /// What a server really says, asked as the game asks: `CREW_SERVER=host:port cargo test what_the_server_says -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn what_the_server_says() {
        let door = Door::to(&std::env::var("CREW_SERVER").expect("CREW_SERVER says whom to ask"));
        let mut crew = Crew::default();
        for turn in 0..4 {
            let whole = crew.all.is_empty() || turn == 3;
            let names = crew.all.iter().map(|s| s.is.name.clone()).collect();
            let Some(News::Said(there, said, last)) = question(&door, whole, names, crew.last) else { panic!("no answer") };
            println!("turn {turn}: who {:?}, {} said, up to {last}", there.as_ref().map(Vec::len), said.len());
            if let Some(there) = there {
                crew.takes(there);
            }
            crew.last = last;
            crew.all.iter_mut().for_each(|s| s.hears(&said, if s.is.leads { LARGE } else { SMALL }.wide));
            std::thread::sleep(Duration::from_secs(3));
        }
        assert!(crew.there() && crew.all[0].is.leads && crew.all.iter().any(|s| !s.lines.is_empty()));
        for one in &crew.all {
            println!("== {} | {}", one.is.name, one.is.doing);
            let wide = if one.is.leads { LARGE } else { SMALL }.wide;
            for line in &one.lines {
                println!("   {}", line.text);
                assert!(line.text.chars().count() <= wide && clean(&line.text) == line.text, "{:?}", line.text);
            }
        }
        assert!(matches!(newest_picture(&door), Some(News::Picture(..))), "no picture");
    }

    /// The whole of it without a card: nobody answers and the pictures run; somebody does, and each screen is drawn for a few pictures
    /// and then not again until there is something new; out of the hall everything is gone.
    #[test]
    fn drawn_only_when_something_is_new_and_gone_with_whoever_looks() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Image>().init_resource::<Billing>().add_plugins(CrewPlugin);
        let drawing = |app: &mut App| app.world_mut().query::<&Camera>().iter(app.world()).filter(|c| c.is_active).count();
        app.world_mut().resource_mut::<Billing>().asked = true;
        (0..5).for_each(|_| app.update());
        assert!(app.world().resource::<Billing>().on.is_none() && drawing(&mut app) == 0, "no server");
        let tell = |app: &mut App, who: Option<Vec<Agent>>, said: Value| {
            _ = app.world().resource::<Crew>().send.send(News::Said(who, items(&said), 9));
            app.update();
        };
        // What draws letters is still being made: drawn on and on, and the pictures run meanwhile.
        app.world().resource::<Unmade>().0.store(1, Relaxed);
        tell(&mut app, Some(agents(&there())), json!({ "items": [item(1, "lead", "says", "hello")] }));
        (0..u32::from(FIRST) * 2).for_each(|_| app.update());
        assert!(app.world().resource::<Billing>().on.is_none());
        // Out of the hall before that is over: nothing goes on being drawn where nobody sees it.
        app.world_mut().resource_mut::<Billing>().asked = false;
        (0..3).for_each(|_| app.update());
        assert_eq!(app.world_mut().query::<&Camera>().iter(app.world()).count(), 0);
        app.world_mut().resource_mut::<Billing>().asked = true;
        app.update();
        app.world().resource::<Unmade>().0.store(0, Relaxed);
        tell(&mut app, Some(agents(&there())), json!({ "items": [item(1, "lead", "says", "hello")] }));
        app.update();
        assert_eq!(drawing(&mut app), 3);
        (0..FIRST + 4).for_each(|_| app.update());
        assert!(app.world().resource::<Billing>().on.is_some() && drawing(&mut app) == 0);
        tell(&mut app, None, json!({ "items": [] }));
        app.update();
        assert_eq!(drawing(&mut app), 0, "nothing new, nothing drawn");
        // The menus twice as large, as on a screen of 2160 lines: drawn anew, and as large on the screen here as before.
        app.update();
        let sizes = |app: &mut App| app.world_mut().query::<&TextFont>().iter(app.world()).map(|f| if let FontSize::Px(v) = f.font_size { v } else { 0.0 }).fold(0.0, f32::max);
        let was = sizes(&mut app);
        app.insert_resource(UiScale(2.0));
        app.update();
        assert_eq!(drawing(&mut app), 3);
        assert!(was > 0.0 && (sizes(&mut app) * 2.0 - was).abs() < 1e-3, "{was}");
        app.world_mut().resource_mut::<Billing>().asked = false;
        (0..3).for_each(|_| app.update());
        assert!(app.world().resource::<Billing>().on.is_none());
        assert_eq!(app.world_mut().query::<&Camera>().iter(app.world()).count(), 0);
    }
}
