//! What the pages "Movement" and "Ships" of the Dev page have in common: a line with a bar for every number, what was moved kept in
//! `~/.config/mindtide`, told to whoever builds the world as a line in the talk, and asked for from outside with `scripts/talk tune`.
//! The sets themselves: `tries.rs`.

use bevy::app::OnAppExitSystems;
use bevy::ecs::component::Mutable;
use bevy::prelude::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::ops::DerefMut;
use std::time::Duration;

use super::here::Here;
use super::keep::{self, Kept};
use super::net::{Heard, Net};
use super::unattended;
use crate::dev::{DevTools, Tool};
use crate::switches::Switches;
use crate::tries::{Line, Numbers, Set, Tries};

pub(super) trait Page: Resource<Mutability = Mutable> + Serialize + DeserializeOwned + DerefMut<Target = Tries<Self::Of>> {
    type Of: Numbers;
    const NAME: &'static str;
    /// Where it is kept, what it is called in the settings from outside, and what switches it off.
    const FILE: &'static str;
    const GROUP: &'static str;
    const SWITCH: &'static str;

    /// Whoever wrote the file: only what there is, within its limits.
    fn sane(self) -> Self;
    /// Nobody has ever touched it: there is nothing to keep.
    fn as_it_came(&self) -> bool {
        self.moved.is_empty() && self.before.is_empty() && self.outside.is_empty()
    }
    /// Whoever builds the world does not know of it yet; and now does.
    fn is_news(&self) -> bool {
        self.told != self.moved
    }
    fn is_told(&mut self) {
        self.told = self.moved.clone();
    }
    /// In words both people and `scripts/talk tune` can read.
    fn tells(&self) -> String;
}

pub(super) fn tidy(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

/// As many places as its step has.
pub(super) fn shown(line: &Line, v: f32) -> String {
    let places = if line.step >= 1.0 { 0 } else if line.step.fract() * 10.0 % 1.0 < 0.001 { 1 } else { 2 };
    let v = format!("{v:.places$}");
    if line.unit.is_empty() { v } else { format!("{v} {}", line.unit) }
}

fn limits<N: Numbers>(line: &Line) -> (f32, f32) {
    N::limits(line.name).unwrap_or((0.0, 1.0))
}

pub(super) fn along<N: Numbers>(line: &Line, part: f32) -> f32 {
    let (least, most) = limits::<N>(line);
    let part = if line.turned { 1.0 - part } else { part };
    let to = least + part.clamp(0.0, 1.0) * (most - least);
    (to / line.step).round() * line.step
}

pub(super) fn bar<N: Numbers>(line: &Line, v: f32) -> f32 {
    let (least, most) = limits::<N>(line);
    let part = (v - least) / (most - least);
    if line.turned { 1.0 - part } else { part }
}

fn put<P: Page>(world: &mut World, name: &str, to: f32) {
    let now = world.resource::<Time<Real>>().elapsed_secs();
    world.resource_mut::<P>().put(name, to, now);
}

/// How a line says what its number is, and what else there is to say of it beside the list.
type Says<P> = fn(&P, &Line) -> String;

fn tool<P: Page>(line: &'static Line, says: Says<P>, more: Says<P>) -> Tool {
    Tool::moved(
        line.title,
        line.what,
        move |w| says(w.resource::<P>(), line),
        move |w, step| {
            let m = w.resource::<P>();
            let to = if step == 0 { m.as_built(line.name) } else { ((m.get(line.name) + step as f32 * line.step * if line.turned { -1.0 } else { 1.0 }) / line.step).round() * line.step };
            put::<P>(w, line.name, to);
        },
    )
    .with_more(move |w| more(w.resource::<P>(), line))
    .with_bar(move |w| bar::<P::Of>(line, w.resource::<P>().get(line.name)), move |w, part| put::<P>(w, line.name, along::<P::Of>(line, part)))
}

/// Every part with its headline, which puts the whole part back, and its lines.
pub(super) fn parts<P: Page, I: Iterator<Item = &'static Line> + 'static>(names: &'static [&'static str], all: fn() -> I, says: Says<P>, more: Says<P>) -> Vec<Tool> {
    let mut lines = Vec::new();
    for (part, name) in names.iter().enumerate() {
        let of = move || all().filter(move |l| l.part == part);
        lines.push(Tool::moved(
            name.to_uppercase(),
            "Enter or a click puts everything in this part back to usual.",
            move |w| {
                let n = of().filter(|l| w.resource::<P>().moved.contains_key(l.name)).count();
                if n == 0 { String::new() } else { format!("{n} changed") }
            },
            move |w, step| {
                if step == 0 {
                    of().for_each(|l| {
                        let usual = w.resource::<P>().as_built(l.name);
                        put::<P>(w, l.name, usual);
                    });
                }
            },
        ));
        lines.extend(of().map(|l| tool(l, says, more)));
    }
    lines
}

/// Goes back and forth between now and before.
pub(super) fn as_before<P: Page>() -> Tool {
    Tool::moved(
        "As Before",
        "Goes back and forth between what you have now and what you had before your last changes, so that you can feel the two one after the other.",
        |w| {
            let m = w.resource::<P>();
            if m.before == m.moved { "the same".into() } else { format!("other: {} moved", m.before.len()) }
        },
        |w, _| w.resource_mut::<P>().swap(),
    )
}

pub(super) fn all_back<P: Page>() -> Tool {
    Tool::button(
        "All Back to Usual",
        "Every number as it was built. As Before brings yours back.\n\nWhat you move here stays after you close the game, and is sent to whoever builds the world, so that it can be built in.",
        |w| w.resource_mut::<P>().take(&Set::new()),
    )
}

/// Every number that was moved, by its name.
pub(super) fn listed<N: Numbers>(m: &Tries<N>) -> String {
    let all: Vec<String> = m.moved.iter().map(|(name, to)| format!("{name}={} (usually {})", tidy(*to), tidy(m.as_built(name)))).collect();
    if all.is_empty() { String::new() } else { format!(": {}", all.join(", ")) }
}

/// Whether this is the game of whoever plays here, brought up by the launcher. Any other, a walk, a measurement, a photo, a hidden
/// window or one that an agent began, moves as built: it neither reads what was kept nor what is asked from outside, keeps nothing
/// and tells nobody. The sliders do work there, for that one game.
pub(super) fn owners(unattended: bool, env: impl Fn(&str) -> Option<String>) -> bool {
    let set = |name: &str| env(name).is_some_and(|v| !v.is_empty());
    let launched = set("MINDTIDE_VERSION") || set("MINDTIDE_TEST");
    // The marks of agents' programs; their own account on the other computers; and a folder of its own for the settings.
    let agents = ["CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "CODEX_SANDBOX", "GEMINI_CLI"].into_iter().any(set) || ["USER", "LOGNAME"].into_iter().any(|name| env(name).as_deref() == Some("mindtide"));
    let usual = env("HOME").map(|home| format!("{home}/.config"));
    let elsewhere = env("XDG_CONFIG_HOME").is_some_and(|folder| !folder.is_empty() && Some(folder.trim_end_matches('/')) != usual.as_deref());
    !unattended && launched && !agents && !elsewhere
}

/// Into the list of the Dev page, at that place; and in the player's own game kept, asked for from outside and told.
pub(super) fn hang_in<P: Page>(app: &mut App, place: usize, lines: fn(&World) -> Vec<Tool>) {
    let mut tools = app.world_mut().get_resource_or_init::<DevTools>();
    let place = place.min(tools.0.len());
    tools.0.insert(place, (P::NAME, lines));
    if owners(unattended(), |name| std::env::var(name).ok()) {
        app.add_systems(Startup, remembered::<P>).add_systems(Update, (outside::<P>, tell::<P>)).add_systems(Last, remember::<P>.in_set(OnAppExitSystems));
    }
}

fn remembered<P: Page>(mut page: ResMut<P>) {
    let Some(text) = keep::folder().and_then(|f| std::fs::read_to_string(f.join(P::FILE)).ok()) else { return };
    match serde_json::from_str::<P>(&text) {
        Ok(kept) => *page = kept.sane(),
        Err(err) => warn!("{} makes no sense, so all is as built: {err}", P::FILE),
    }
}

/// A second after the last change, and when the game is left.
fn remember<P: Page>(page: Res<P>, time: Res<Time<Real>>, mut quits: MessageReader<AppExit>, mut kept: Local<Option<String>>, mut due: Local<Option<Duration>>) {
    if page.is_changed() {
        *due = Some(time.elapsed() + Duration::from_secs(1));
    }
    let quits = quits.read().next().is_some();
    if !due.is_some_and(|due| quits || time.elapsed() >= due) {
        return;
    }
    *due = None;
    let Ok(text) = serde_json::to_string_pretty(&*page) else { return };
    // What was just read need not be written.
    if kept.as_ref() != Some(&text)
        && !(kept.is_none() && page.as_it_came())
        && let Some(path) = keep::folder().map(|f| f.join(P::FILE))
    {
        match keep::write(&path, &text) {
            Ok(()) => *kept = Some(text),
            Err(err) => warn!("{} could not be written: {err}", P::FILE),
        }
    }
}

/// What the server says is set: `scripts/talk tune moves.…` or `ships.…`.
fn outside<P: Page>(mut heard: MessageReader<Heard>, mut page: ResMut<P>) {
    for one in heard.read() {
        let Heard::Live(Ok(news)) = one else { continue };
        let asked = asked::<P>(&news["settings"]);
        if asked != page.outside && page.told(&asked) {
            info!("{} from outside: {:?}", P::NAME, page.moved);
        }
    }
}

/// Within the limits from the start: what is set is, and the two are compared, here and after the next start.
pub(super) fn asked<P: Page>(settings: &Value) -> Set {
    let all = settings[P::GROUP].as_object().into_iter().flatten();
    all.filter_map(|(name, v)| {
        let (least, most) = P::Of::limits(name)?;
        Some((name.clone(), (v.as_f64()? as f32).clamp(least, most)))
    })
    .collect()
}

/// To whoever builds the world, once nobody has moved anything for a while: not every step of a hand on a bar.
fn tell<P: Page>(mut page: ResMut<P>, switches: Res<Switches>, net: Res<Net>, here: Res<Here>, kept: Res<Kept>, time: Res<Time<Real>>, mut due: Local<Option<Duration>>) {
    const QUIET: Duration = Duration::from_secs(12);
    if page.is_changed() {
        *due = page.is_news().then(|| time.elapsed() + QUIET);
    }
    if !due.is_some_and(|due| time.elapsed() >= due) || !here.known || !switches.on(P::SWITCH) {
        return;
    }
    *due = None;
    page.is_told();
    // Nobody waits for an answer, and where no server is there is nobody to tell.
    net.post("/api/talk", here.say(&page.tells(), kept.hour, None), |_| Heard::Movement);
}
