//! Features that can be turned on and off without building anything:
//! `assets/switches.json` has a line for each. Finished work can go live
//! switched off, and be switched on later by changing that file.
//!
//! What counts, the later over the earlier: the file; what `scripts/talk switch`
//! says, also while somebody plays; the address, `?on=ship_jets&off=bracken`
//! (`MINDTIDE_ON` and `MINDTIDE_OFF` on the desktop), for measuring.
//!
//! To join: a line in the file, and in the code
//! - `.run_if(switched_on("bracken"))` on what the feature does every frame;
//! - `Switch::new("bracken")` on the thing it all hangs from, one whose
//!   `Visibility` nobody else sets while the feature is off. Hidden things are not drawn;
//! - or, for what is only decided when an area is built, `switches.on("bracken")`
//!   there, and `"reload": true` in the file. It then changes on entering an area.

use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use serde::Deserialize;

use crate::area::JsonLoader;
use crate::messages::ToGame;

#[derive(Debug, Clone, Deserialize)]
struct Line {
    on: bool,
    /// What it is, for `scripts/talk switch` and the Dev page.
    what: String,
    /// Only looked at when an area is built.
    #[serde(default)]
    reload: bool,
}

#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
struct SwitchFile(HashMap<String, serde_json::Value>);

impl SwitchFile {
    /// A line that makes no sense turns off only what it is about.
    fn lines(&self) -> HashMap<String, Line> {
        let line = |(name, value): (&String, &serde_json::Value)| match Line::deserialize(value) {
            Ok(line) => Some((name.clone(), line)),
            Err(err) => {
                error!("assets/switches.json, {name}: {err}. It is off");
                None
            }
        };
        self.0.iter().filter_map(line).collect()
    }
}

#[derive(Resource, Default)]
pub struct Switches {
    file: Option<HashMap<String, Line>>,
    said: HashMap<String, bool>,
    asked: HashMap<String, bool>,
    now: HashSet<String>,
    /// What was asked for as the game began.
    began: HashMap<String, bool>,
}

/// A switch as the Dev page shows it.
pub struct Shown {
    pub name: String,
    pub what: String,
    pub on: bool,
    /// Turned, but it only counts once an area is built.
    pub waits: bool,
}

impl Switches {
    /// What the file does not know is off: better a thing missing than one nobody approved.
    pub fn on(&self, name: &str) -> bool {
        self.now.contains(name)
    }

    /// The file has been read.
    pub fn ready(&self) -> bool {
        self.file.is_some()
    }

    /// An area is about to be built: what waited for that changes now.
    pub fn enter(&mut self) {
        self.settle(true);
    }

    fn settle(&mut self, entering: bool) {
        let Some(file) = &self.file else { return };
        for (name, line) in file {
            if line.reload && !entering {
                continue;
            }
            if *self.asked.get(name).or(self.said.get(name)).unwrap_or(&line.on) {
                self.now.insert(name.clone());
            } else {
                self.now.remove(name);
            }
        }
    }

    /// For tests elsewhere: these are on, and nothing else.
    #[cfg(test)]
    pub fn with(names: &[&str]) -> Self {
        Self { now: names.iter().map(|n| n.to_string()).collect(), ..default() }
    }

    /// All there are, by name.
    pub fn all(&self) -> Vec<Shown> {
        let mut all: Vec<_> = self.file.iter().flatten().map(|(name, line)| {
            let on = *self.asked.get(name).or(self.said.get(name)).unwrap_or(&line.on);
            Shown { name: name.clone(), what: line.what.clone(), on, waits: on != self.now.contains(name) }
        }).collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        all
    }

    /// The other way round, until the game ends.
    pub fn turn(&mut self, name: &str) {
        let Some(line) = self.file.as_ref().and_then(|f| f.get(name)) else { return };
        let on = *self.asked.get(name).or(self.said.get(name)).unwrap_or(&line.on);
        self.asked.insert(name.into(), !on);
        self.settle(false);
    }

    /// Whatever was turned while playing is as it came.
    pub fn as_it_came(&mut self) {
        self.asked = self.began.clone();
        self.settle(false);
    }

    fn unknown(&self) -> Vec<&String> {
        let Some(file) = &self.file else { return vec![] };
        self.asked.keys().chain(self.said.keys()).filter(|n| !file.contains_key(*n)).collect()
    }
}

/// For `run_if`.
pub fn switched_on(name: &'static str) -> impl Fn(Res<Switches>) -> bool + Clone {
    move |switches| switches.on(name)
}

/// Hidden, with all that hangs from it, while its feature is off.
#[derive(Component)]
pub struct Switch {
    name: &'static str,
    hidden: bool,
}

impl Switch {
    pub fn new(name: &'static str) -> Self {
        Self { name, hidden: false }
    }
}

#[derive(Resource)]
struct Waiting(Handle<SwitchFile>);

pub struct SwitchPlugin;

impl Plugin for SwitchPlugin {
    fn build(&self, app: &mut App) {
        let mut asked = HashMap::default();
        for (list, on) in [(asked_for("on"), true), (asked_for("off"), false)] {
            asked.extend(names(&list).map(|n| (n, on)));
        }
        app.init_asset::<SwitchFile>()
            .register_asset_loader(JsonLoader::<SwitchFile>::default())
            .insert_resource(at_once(Switches { began: asked.clone(), asked, ..default() }))
            .add_systems(Startup, |mut commands: Commands, assets: Res<AssetServer>| commands.insert_resource(Waiting(assets.load("switches.json"))))
            .add_systems(PreUpdate, (read.run_if(resource_exists::<Waiting>), listen, hide.run_if(turned)).chain());
    }
}

/// Where the game reads its files from, outside the browser.
#[cfg(not(target_arch = "wasm32"))]
pub fn assets_folder() -> std::path::PathBuf {
    bevy::asset::io::file::FileAssetReader::get_base_path().join("assets")
}

/// Which place opens first hangs on a switch, and that is asked before any file has been loaded. So
/// outside the browser it is read at once; `read` goes over it again and says what is wrong with it.
fn at_once(mut switches: Switches) -> Switches {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(file) = std::fs::read(assets_folder().join("switches.json")).ok().and_then(|text| serde_json::from_slice::<SwitchFile>(&text).ok()) {
        switches.file = Some(file.lines());
        switches.settle(true);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = &mut switches;
    switches
}

/// `?on=` or `?off=` in the address, `MINDTIDE_ON` or `MINDTIDE_OFF` on the desktop.
fn asked_for(which: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    let list = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| web_sys::UrlSearchParams::new_with_str(&q).ok())
        .and_then(|q| q.get(which));
    #[cfg(not(target_arch = "wasm32"))]
    let list = std::env::var(format!("MINDTIDE_{}", which.to_uppercase())).ok();
    list.unwrap_or_default()
}

fn names(list: &str) -> impl Iterator<Item = String> + '_ {
    list.split(',').map(str::trim).filter(|n| !n.is_empty()).map(String::from)
}

fn read(mut commands: Commands, waiting: Res<Waiting>, files: Res<Assets<SwitchFile>>, assets: Res<AssetServer>, mut switches: ResMut<Switches>) {
    if let Some(file) = files.get(&waiting.0) {
        switches.file = Some(file.lines());
    } else if assets.load_state(&waiting.0).is_failed() {
        error!("assets/switches.json could not be read: everything that has a switch is off");
        switches.file = Some(default());
    } else {
        return;
    }
    commands.remove_resource::<Waiting>();
    switches.settle(true);
    for name in switches.unknown() {
        warn!("there is no switch called {name:?}");
    }
}

fn listen(mut messages: MessageReader<ToGame>, mut switches: ResMut<Switches>) {
    for message in messages.read() {
        match message {
            ToGame::Tune { switches: said, .. } if switches.said != *said => switches.said = said.clone(),
            ToGame::Switch { names, on } => switches.asked.extend(names.iter().map(|n| (n.clone(), *on))),
            _ => continue,
        }
        switches.settle(false);
    }
}

/// A switch was turned, or a thing with one has come. In most pictures neither.
#[allow(clippy::type_complexity)]
fn turned(switches: Res<Switches>, new: Query<(), (With<Switch>, With<Visibility>, Or<(Added<Switch>, Added<Visibility>)>)>) -> bool {
    switches.is_changed() || !new.is_empty()
}

fn hide(switches: Res<Switches>, mut things: Query<(&mut Switch, &mut Visibility)>) {
    for (mut switch, mut seen) in &mut things {
        let hidden = !switches.on(switch.name);
        // Left alone while on: its own feature may have reasons to hide it.
        if hidden != switch.hidden {
            switch.hidden = hidden;
            *seen = if hidden { Visibility::Hidden } else { Visibility::Inherited };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Switches {
        let file: SwitchFile = serde_json::from_str(r#"{"bad":{"on":"yes"},"a":{"on":true,"what":""},"b":{"on":false,"what":""},"c":{"on":false,"what":"","reload":true}}"#).unwrap();
        let mut s = Switches { file: Some(file.lines()), ..default() };
        s.settle(true);
        s
    }

    #[test]
    fn the_address_counts_most_and_the_file_least() {
        let mut s = some();
        assert_eq!((s.on("a"), s.on("b"), s.on("nobody"), s.on("bad")), (true, false, false, false));
        s.said = [("a".into(), false), ("b".into(), true)].into_iter().collect();
        s.settle(false);
        assert_eq!((s.on("a"), s.on("b")), (false, true));
        s.asked = names(" a,, ").map(|n| (n, true)).collect();
        s.settle(false);
        assert_eq!((s.on("a"), s.on("b")), (true, true));
        s.said.clear();
        s.settle(false);
        assert!(!s.on("b"));
    }

    #[test]
    fn what_is_built_with_the_area_waits_for_the_next() {
        let mut s = some();
        s.said.insert("c".into(), true);
        s.settle(false);
        assert!(!s.on("c"));
        s.enter();
        assert!(s.on("c"));
    }

    #[test]
    fn what_was_turned_goes_back_to_how_it_came() {
        let mut s = some();
        (s.turn("a"), s.turn("b"), s.turn("c"), s.turn("nobody"));
        let says = |s: &Switches| s.all().into_iter().map(|l| (l.on, l.waits)).collect::<Vec<_>>();
        assert_eq!(says(&s), [(false, false), (true, false), (true, true)]);
        s.as_it_came();
        assert_eq!(says(&s), [(true, false), (false, false), (false, false)]);
    }

    #[test]
    fn a_thing_is_hidden_and_comes_back() {
        let mut app = App::new();
        app.insert_resource(some()).add_systems(Update, hide.run_if(turned));
        let thing = app.world_mut().spawn((Switch::new("a"), Visibility::Inherited)).id();
        for (on, seen) in [(true, Visibility::Inherited), (false, Visibility::Hidden), (true, Visibility::Inherited)] {
            let mut s = app.world_mut().resource_mut::<Switches>();
            s.said.insert("a".into(), on);
            s.settle(false);
            app.update();
            assert_eq!(*app.world().get::<Visibility>(thing).unwrap(), seen);
        }
    }

    #[test]
    fn what_comes_while_its_switch_is_off_is_hidden_too() {
        let mut app = App::new();
        app.insert_resource(some()).add_systems(Update, hide.run_if(turned));
        (0..3).for_each(|_| app.update());
        // Now both at once, and now its visibility only some pictures later.
        let whole = app.world_mut().spawn((Switch::new("b"), Visibility::Inherited)).id();
        let late = app.world_mut().spawn(Switch::new("b")).id();
        (0..3).for_each(|_| app.update());
        assert_eq!(*app.world().get::<Visibility>(whole).unwrap(), Visibility::Hidden);
        app.world_mut().entity_mut(late).insert(Visibility::Inherited);
        app.update();
        assert_eq!(*app.world().get::<Visibility>(late).unwrap(), Visibility::Hidden);
    }

    /// A name written differently here and there would be off for ever, and nobody would know why.
    #[test]
    fn the_file_and_the_code_know_the_same_names() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let file: SwitchFile = serde_json::from_str(&std::fs::read_to_string(root.join("assets/switches.json")).unwrap()).unwrap();
        let (mut folders, mut used) = (vec![root.join("src")], HashSet::<String>::default());
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.file_name().unwrap() != "switches.rs" {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for call in ["switched_on(\"", "Switch::new(\"", "switches.on(\""] {
                        used.extend(text.split(call).skip(1).filter_map(|rest| rest.split('"').next()).map(String::from));
                    }
                }
            }
        }
        assert_eq!(file.0.len(), file.lines().len(), "a line is not right");
        assert_eq!(used, file.0.into_keys().collect::<HashSet<_>>());
    }
}
