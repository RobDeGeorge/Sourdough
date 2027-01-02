//! The page "dev" of the menu (F1): the world goes on behind it, and what is changed is seen at once. The lines come from `dev.rs`.
//! Switch `dev_page`.

use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::entity::EntityHashMap;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;

use super::Panel;
use super::here::Here;
use super::keep::{Heading, Kept};
use super::look::Act;
use super::menu::{Item, Menu, Page, clock, day_words, next_day};
use crate::dev::{DevList, DevTools, Tool};
use crate::messages::{Click, ToGame, ToUi, ui_sound};
use crate::state::{Eye, Hop};
use crate::switches::{Switches, assets_folder};
use crate::world::layers::{Counted, Hidden, Layer};
use crate::world::weather::Kind;

/// Which part is open, its lines, and what is being looked for among them.
#[derive(Resource, Default)]
pub struct Dev {
    open: Option<usize>,
    lines: Vec<Tool>,
    search: String,
    stale: bool,
    /// Where one stood before the last leap.
    before: Option<([f32; 3], [f32; 3])>,
    pace: Option<f32>,
}

pub struct DevPlugin;

impl Plugin for DevPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Dev { open: Some(0), ..default() })
            .init_resource::<DevTools>()
            .dev_list("New in This Version", news)
            .dev_list("Layers", layers)
            .dev_list("Time", time)
            .dev_list("Weather", weather)
            .dev_list("Places", places)
            .dev_list("Moving", moving)
            .dev_list("Switches", switches)
            .add_systems(Startup, open_for_a_picture)
            .add_systems(Update, (look_for, act, list.in_set(super::Pages)).chain().after(super::press_keys).before(super::menu::Fills))
            .add_systems(PostUpdate, hide_hud.after(VisibilitySystems::VisibilityPropagate).before(VisibilitySystems::CheckVisibility));
    }
}

/// `MINDTIDE_OPEN=dev:Movement`.
fn open_for_a_picture(tools: Res<DevTools>, mut dev: ResMut<Dev>) {
    if let Some(part) = super::opened().0.strip_prefix("dev:") {
        dev.open = tools.0.iter().position(|(name, _)| *name == part).or(dev.open);
    }
}

fn say(world: &mut World, what: ToGame) {
    world.write_message(what);
}

fn on(yes: bool) -> String {
    if yes { "on" } else { "off" }.into()
}

fn leap(world: &mut World, pos: [f32; 3], target: [f32; 3], walk: bool) {
    let here = world.resource::<Here>();
    let from = here.known.then_some((here.pos, here.target));
    if let Some(from) = from {
        world.resource_mut::<Dev>().before = Some(from);
    }
    say(world, ToGame::Teleport { pos, target, walk });
}

#[derive(serde::Deserialize)]
struct New {
    name: String,
    what: String,
    #[serde(default)]
    place: Option<([f32; 3], [f32; 3])>,
}

/// `assets/new_here.json`: written for every TEST, the newest first.
fn news(_: &World) -> Vec<Tool> {
    let new: Vec<New> = std::fs::read(assets_folder().join("new_here.json")).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
    new.into_iter()
        .map(|n| match n.place {
            Some((pos, target)) => Tool::button(n.name, format!("{}\n\nEnter or a click takes you there.", n.what), move |w| leap(w, pos, target, true)),
            None => Tool::button(n.name, n.what, |_| ()),
        })
        .collect()
}

fn layers(_: &World) -> Vec<Tool> {
    let mut lines = vec![Tool::button("Show Everything", "All layers on again.", |w| w.resource_mut::<Hidden>().all_on())];
    lines.extend(Layer::ALL.map(|(layer, name, holds)| {
        let what = format!("{holds}\n\nEnter or a click: on or off.\n→ or the right button: only this one, and once more for all.\n\nThe number is how many pieces you see now.");
        let says = move |w: &World| {
            let seen = w.resource::<Counted>().seen[layer as usize];
            let many = if seen > 0 { format!("{seen}   ") } else { String::new() };
            many + &on(!w.resource::<Hidden>().has(layer))
        };
        Tool::moved(name, what.trim_start(), says, move |w, step| {
            let mut hidden = w.resource_mut::<Hidden>();
            if step > 0 { hidden.only(layer) } else { hidden.turn(layer) }
        })
    }));
    lines
}

fn to_hour(world: &mut World, hour: impl Fn(f32) -> f32) {
    let now = world.resource::<Time<Real>>().elapsed_secs();
    let from = world.resource::<Heading>().or(world.resource::<Kept>().hour, now);
    let to = world.resource_mut::<Heading>().go_to(hour(from), now);
    say(world, to);
}

fn time(_: &World) -> Vec<Tool> {
    let mut lines = vec![
        Tool::moved(
            "Hour",
            "← and → move it by half an hour.",
            |w| clock(w.resource::<Heading>().or(w.resource::<Kept>().hour, w.resource::<Time<Real>>().elapsed_secs())),
            |w, step| to_hour(w, |from| from + if step < 0 { -0.5 } else { 0.5 }),
        ),
        Tool::moved(
            "A Day Lasts",
            "How long a whole day takes, or time stands still.",
            |w| day_words(w.resource::<Kept>().minutes),
            |w, step| {
                let minutes = next_day(w.resource::<Kept>().minutes, step >= 0);
                w.resource_mut::<Kept>().last(minutes);
                say(w, ToGame::Clock { hour: None, minutes: Some(minutes), day: None });
            },
        ),
        Tool::moved(
            "Night",
            "The two moons differ every night. ← and → go to the night before and after.",
            |w| format!("{}", w.resource::<Kept>().day + 1),
            |w, step| {
                let day = (w.resource::<Kept>().day + if step < 0 { -1 } else { 1 }).max(0);
                w.resource_mut::<Kept>().day = day;
                say(w, ToGame::Clock { hour: None, minutes: None, day: Some(day) });
            },
        ),
    ];
    let hours = [("Sunrise", 6.3), ("Morning", 9.0), ("Noon", 12.0), ("Golden Light", 17.6), ("Dusk", 19.0), ("Midnight", 0.0)];
    lines.extend(hours.map(|(name, hour)| Tool::button(name, clock(hour), move |w| to_hour(w, |_| hour))));
    lines
}

fn weather(_: &World) -> Vec<Tool> {
    let kinds = [("Clear", Some(Kind::Clear)), ("Clouds", Some(Kind::Clouds)), ("Wind", Some(Kind::Wind)), ("Fog", Some(Kind::Fog)), ("Rain", Some(Kind::Rain)), ("Thunderstorm", Some(Kind::Storm)), ("After Rain", Some(Kind::After)), ("As It Comes", None)];
    let mut lines: Vec<Tool> = kinds.map(|(name, kind)| Tool::button(name, "It takes a little while to change.", move |w| say(w, ToGame::Weather { kind }))).into();
    let strikes = [("Lightning Near By", "It strikes 300 metres off, whatever the weather. Its thunder comes a second later.", true), ("Lightning Out at Sea", "It strikes a kilometre off. Its thunder takes three seconds.", false)];
    lines.extend(strikes.map(|(name, what, near)| Tool::button(name, what, move |w| say(w, ToGame::Strike { near }))));
    lines
}

/// The first letter large.
fn titled(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

fn places(world: &World) -> Vec<Tool> {
    let mut lines = vec![Tool::button("Back to Where I Was", "To the spot before the last leap.", |w| {
        if let Some((pos, target)) = w.resource::<Dev>().before {
            leap(w, pos, target, true);
        }
    })];
    lines.extend(world.resource::<Here>().places.iter().map(|(name, spot)| {
        let spot = spot.clone();
        Tool::button(titled(name), "Takes you there, on foot.", move |w| leap(w, spot.pos, spot.target, !spot.flying))
    }));
    lines
}

fn moving(_: &World) -> Vec<Tool> {
    vec![
        Tool::moved(
            "View",
            "First person, third person, or from the front to see your face. V does it too; aboard V is the ship's.",
            |w| w.resource::<Eye>().says().into(),
            |w, step| {
                let mut eye = w.resource_mut::<Eye>();
                *eye = if step < 0 { eye.next().next() } else { eye.next() };
            },
        ),
        Tool::moved(
            "Fly",
            "Through the air, and through nothing solid. Caps Lock does it too.",
            |w| on(w.resource::<Here>().mode == "Fly"),
            |w, _| {
                let fly = w.resource::<Here>().mode != "Fly";
                say(w, ToGame::Mode { fly });
            },
        ),
        Tool::moved(
            "Speed",
            "How many times as fast as usual you walk and fly.",
            |w| format!("{} times", w.resource::<Dev>().pace.unwrap_or(1.0)),
            |w, step| {
                const TIMES: [f32; 6] = [0.5, 1.0, 2.0, 3.0, 5.0, 10.0];
                let mut dev = w.resource_mut::<Dev>();
                let at = TIMES.iter().position(|t| Some(*t) == dev.pace).unwrap_or(1) as i32;
                let times = TIMES[(at + if step < 0 { -1 } else { 1 }).rem_euclid(TIMES.len() as i32) as usize];
                dev.pace = Some(times);
                say(w, ToGame::Pace { times });
            },
        ),
        Tool::moved(
            "Hop Glass Keeps Speed",
            "How much of your running speed you still have where the glass sets you down.",
            |w| format!("{:.0} %", w.resource::<Hop>().keeps * 100.0),
            |w, step| {
                let mut hop = w.resource_mut::<Hop>();
                hop.keeps = (hop.keeps + if step < 0 { -0.25 } else { 0.25 }).clamp(0.0, 1.5);
            },
        ),
        Tool::moved(
            "Hop Glass Comes Back",
            "To your hand after every throw, or a new one waits on its stand.",
            |w| on(w.resource::<Hop>().returns),
            |w, _| {
                let mut hop = w.resource_mut::<Hop>();
                hop.returns = !hop.returns;
            },
        ),
        Tool::button("Ship Back Home", "The ship back where she was built.", |w| say(w, ToGame::ShipHome)),
        Tool::button("Tidy Up", "Every loose thing back where it began.", |w| say(w, ToGame::TidyUp)),
        Tool::button("Break What Is Near", "Barrels, crates, floats and mugs within 4 m go to pieces, if the switch things_break is on.", |w| say(w, ToGame::Break { within: 4.0, push: None })),
        Tool::button("Fell What Is Near", "Trees within 8 m break and fall away from you, if the switch trees_break is on. Redwoods and old oaks stand.", |w| say(w, ToGame::Fell { within: 8.0 })),
        Tool::button("Mend Everything", "Whatever is broken is whole again, and where it began.", |w| say(w, ToGame::Mend)),
        Tool::button("Build Mode", "Place, move and take away things. M does it too.", |w| {
            *w.resource_mut::<Panel>() = Panel::None;
            say(w, ToGame::Placing);
        }),
    ]
}

fn switches(world: &World) -> Vec<Tool> {
    let mut lines = vec![Tool::button("As This Version Came", "Everything you have turned goes back.", |w| w.resource_mut::<Switches>().as_it_came())];
    lines.extend(world.resource::<Switches>().all().into_iter().map(|line| {
        let (name, of) = (line.name.clone(), line.name.clone());
        let says = move |w: &World| {
            let all = w.resource::<Switches>().all();
            all.iter().find(|s| s.name == name).map_or(String::new(), |s| if s.waits { format!("{}, with a new start", on(s.on)) } else { on(s.on) })
        };
        Tool::moved(line.name.replace('_', " "), titled(&line.what), says, move |w, _| w.resource_mut::<Switches>().turn(&of))
    }));
    lines
}

impl Dev {
    /// Which of the lines are shown: all, or those that have the word in them.
    fn shown(&self) -> impl Iterator<Item = (usize, &Tool)> {
        let word = self.search.to_lowercase();
        self.lines.iter().enumerate().filter(move |(_, t)| word.is_empty() || t.name.to_lowercase().contains(&word) || t.what.to_lowercase().contains(&word))
    }
}

/// Letters look for something in the part that is open. Numbers turn the pages.
fn look_for(mut keys: MessageReader<KeyboardInput>, panel: Res<Panel>, menu: Res<Menu>, mut dev: ResMut<Dev>) {
    if !matches!(*panel, Panel::Paused) || menu.page != Page::Dev || dev.open.is_none() {
        keys.clear();
        return;
    }
    // One still held from flying or walking is no search.
    for key in keys.read().filter(|k| k.state == ButtonState::Pressed && (!k.repeat || k.logical_key == Key::Backspace)) {
        match &key.logical_key {
            Key::Character(letters) if letters.chars().all(|c| c.is_alphabetic()) && dev.search.len() < 24 => {
                dev.search.push_str(letters);
                dev.stale = true;
            }
            Key::Space if !dev.search.is_empty() => dev.search.push(' '),
            Key::Backspace if dev.search.pop().is_some() => dev.stale = true,
            _ => {}
        }
    }
}

fn act(mut acts: MessageReader<Act>, mut commands: Commands, mut dev: ResMut<Dev>, mut ui: MessageWriter<ToUi>) {
    for act in acts.read() {
        match *act {
            Act::DevPart(_) | Act::Dev(..) => _ = ui.write(ui_sound(Click::Choose)),
            Act::DevTo(_, part) => _ = ui.write(ui_sound(Click::Slide(f32::from(part) / 1000.0))),
            _ => {}
        }
        match *act {
            Act::DevPart(part) => {
                (dev.open, dev.stale) = ((dev.open != Some(part)).then_some(part), true);
                dev.search.clear();
            }
            Act::Dev(line, step) => {
                if let Some(does) = dev.lines.get(line).map(|t| t.does.clone()) {
                    commands.queue(move |world: &mut World| does(world, step));
                }
            }
            Act::DevTo(line, part) => {
                if let Some((_, slides)) = dev.lines.get(line).and_then(|t| t.bar.clone()) {
                    commands.queue(move |world: &mut World| slides(world, f32::from(part) / 1000.0));
                }
            }
            _ => {}
        }
    }
}

/// The page as it is now. Only while it is open.
fn list(world: &mut World, mut was: Local<bool>, mut next: Local<f32>) {
    let open = matches!(*world.resource::<Panel>(), Panel::Paused) && world.resource::<Menu>().page == Page::Dev;
    let entered = open && !std::mem::replace(&mut *was, open);
    *was = open;
    if world.resource::<Counted>().wanted != open {
        world.resource_mut::<Counted>().wanted = open;
    }
    if !open {
        return;
    }
    let now = world.resource::<Time<Real>>().elapsed_secs();
    let stale = std::mem::take(&mut world.resource_mut::<Dev>().stale) || entered;
    if stale {
        let part = world.resource::<Dev>().open.and_then(|open| world.resource::<DevTools>().0.get(open)).map(|p| p.1);
        let lines = part.map_or(vec![], |lines| lines(world));
        world.resource_mut::<Dev>().lines = lines;
    } else if now < *next && !world.resource::<Messages<Act>>().iter_current_update_messages().any(|a| matches!(a, Act::Dev(..) | Act::DevTo(..))) {
        return;
    }
    *next = now + 0.2;
    let dev = world.resource::<Dev>();
    let mut items = vec![];
    for (at, (part, _)) in world.resource::<DevTools>().0.iter().enumerate() {
        let open = dev.open == Some(at);
        items.push(Item::Part { at, name: (*part).into(), open, search: if open { dev.search.clone() } else { String::new() } });
        if open {
            items.extend(dev.shown().map(|(at, t)| Item::Tool { at, name: t.name.clone(), what: t.more.as_ref().map_or_else(|| t.what.clone(), |more| format!("{}\n\n{}", t.what, more(world))), says: t.says.as_ref().map(|says| says(world)), bar: t.bar.as_ref().map(|(part, _)| part(world)) }));
        }
    }
    world.resource_mut::<Menu>().put(items);
}

/// The HUD left out, but never the menu itself, or nobody could bring it back.
fn hide_hud(
    hidden: Res<Hidden>,
    panel: Res<Panel>,
    mut parts: Query<(Entity, &mut Visibility, &mut InheritedVisibility), With<Node>>,
    parents: Query<&ChildOf>,
    stays: Query<(), With<super::menu::Card>>,
    mut gone: Local<EntityHashMap<()>>,
) {
    let out = hidden.has(Layer::Hud) && matches!(*panel, Panel::None | Panel::Paused);
    if !out && gone.is_empty() {
        return;
    }
    for (part, mut asked, mut seen) in &mut parts {
        if out && !stays.contains(parents.iter_ancestors(part).last().unwrap_or(part)) {
            if seen.get() {
                *seen = InheritedVisibility::HIDDEN;
            }
            gone.insert(part, ());
        } else if gone.remove(&part).is_some() {
            asked.set_changed();
        }
    }
    if !out {
        gone.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_looked_for_is_found_by_its_name_and_by_what_it_is() {
        let line = |name: &str, what: &str| Tool::button(name, what, |_| ());
        let mut dev = Dev { lines: vec![line("still fire", "The hearth"), line("mirrors", "What hangs in the hall")], ..default() };
        let shown = |dev: &Dev| dev.shown().map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!(shown(&dev), [0, 1]);
        dev.search = "HALL".into();
        assert_eq!(shown(&dev), [1]);
        dev.search = "fire".into();
        assert_eq!(shown(&dev), [0]);
    }

    #[test]
    fn the_file_of_what_is_new_can_be_read() {
        let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/new_here.json")).unwrap();
        let new: Vec<New> = serde_json::from_str(&text).unwrap();
        assert!(!new.is_empty() && new.iter().all(|n| !n.name.is_empty() && !n.what.is_empty()));
    }
}
