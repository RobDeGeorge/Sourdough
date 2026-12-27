//! A new version while playing: the launcher says which one this is, the server which one there is.
//! Y saves the spot and ends with 75; then the launcher fetches the new one and starts it.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::num::NonZeroU8;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::here::Here;
use super::keep::{folder, write};
use super::look::{BORDER, PANEL, PEARL, words};
use super::net::{Heard, Net};
use super::{Panel, unattended};
use crate::area::{CurrentArea, Held};
use crate::messages::{ToGame, ToUi};

const FETCH_THE_NEW_ONE: NonZeroU8 = NonZeroU8::new(75).unwrap();

#[derive(Resource)]
struct Running(String);

#[derive(Component)]
struct Offer;

/// Where to come back to.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Back {
    when: u64,
    area: String,
    pos: [f32; 3],
    target: [f32; 3],
    walk: bool,
}

/// What to put on the screen, if there is something new.
fn offer(running: &str, said: &Value) -> Option<String> {
    said["version"].as_str().filter(|v| !v.is_empty() && *v != running)?;
    let what: String = said["what"].as_str().unwrap_or_default().chars().map(|c| if c.is_control() { ' ' } else { c }).take(120).collect();
    let what = what.trim();
    Some(if what.is_empty() { "A new version is there. Y restarts into it".into() } else { format!("A new version is there: {what}. Y restarts into it") })
}

pub struct VersionPlugin;

impl Plugin for VersionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup);
        if unattended() {
            return;
        }
        app.add_systems(Update, come_back);
        // Started by hand: not a word about versions.
        if let Some(running) = std::env::var("MINDTIDE_VERSION").ok().filter(|v| !v.is_empty()) {
            app.insert_resource(Running(running)).add_systems(Update, (ask, hear, go).chain().after(super::press_keys));
        }
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Offer,
        Visibility::Hidden,
        GlobalZIndex(26),
        BackgroundColor(PANEL.with_alpha(0.72)),
        BorderColor::from(BORDER),
        Node { position_type: PositionType::Absolute, right: px(24), top: px(104), max_width: px(420), border: UiRect::all(px(1)), padding: UiRect::axes(px(10), px(6)), ..default() },
        children![words("", 12.0, PEARL)],
    ));
}

fn ask(net: Res<Net>, time: Res<Time<Real>>, mut next: Local<Duration>) {
    if time.elapsed() >= *next {
        *next = time.elapsed() + Duration::from_secs(60);
        net.get("/desktop/version.json", Heard::Version);
    }
}

fn hear(mut heard: MessageReader<Heard>, running: Res<Running>, line: Single<(&mut Visibility, &Children), With<Offer>>, mut texts: Query<&mut Text>) {
    let (mut seen, below) = line.into_inner();
    for one in heard.read() {
        let Heard::Version(said) = one else { continue };
        let words = said.as_ref().ok().and_then(|said| offer(&running.0, said));
        seen.set_if_neq(if words.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let (Some(words), Ok(mut text)) = (words, texts.get_mut(below[0])) {
            text.set_if_neq(Text(words));
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn go(keys: Res<ButtonInput<KeyCode>>, panel: Res<Panel>, here: Res<Here>, line: Single<&Visibility, With<Offer>>, mut exit: MessageWriter<AppExit>) {
    if !keys.just_pressed(KeyCode::KeyY) || !matches!(*panel, Panel::None) || **line == Visibility::Hidden {
        return;
    }
    let back = Back { when: now(), area: here.filed().into(), pos: here.pos, target: here.target, walk: here.mode != "Free-Fly" };
    if let (Some(folder), Ok(text)) = (folder(), serde_json::to_string(&back))
        && let Err(err) = write(&folder.join("back.json"), &text)
    {
        warn!("the spot could not be kept: {err}");
    }
    exit.write(AppExit::Error(FETCH_THE_NEW_ONE));
}

/// To the same spot as before the restart, unless that was long ago.
fn come_back(mut events: MessageReader<ToUi>, current: Option<Res<CurrentArea>>, mut game: MessageWriter<ToGame>) {
    for event in events.read() {
        let ToUi::Ready { area, .. } = event else { continue };
        let Some(path) = folder().map(|f| f.join("back.json")) else { continue };
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        _ = std::fs::remove_file(path);
        // The new version may open on another place, in which the old one lies.
        let held = current.as_ref().and_then(|c| c.def.held());
        let back = serde_json::from_str::<Back>(&text).ok().filter(|b| Held::is_here(held.as_ref(), area, &b.area, b.pos) && now().saturating_sub(b.when) < 600);
        if let Some(Back { pos, target, walk, .. }) = back {
            game.write(ToGame::Teleport { pos, target, walk });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_another_version_is_offered() {
        assert_eq!(offer("7", &json!({ "version": "7", "what": "x" })), None);
        for nothing in [json!({}), json!({ "version": "" }), json!({ "version": 8 }), Value::Null] {
            assert_eq!(offer("7", &nothing), None);
        }
        assert_eq!(offer("7", &json!({ "version": "8", "what": "The ship\nhas lamps" })).unwrap(), "A new version is there: The ship has lamps. Y restarts into it");
        assert!(offer("7", &json!({ "version": "8", "what": "x".repeat(900) })).unwrap().len() < 200);
        assert_eq!(offer("7", &json!({ "version": "8" })).unwrap(), "A new version is there. Y restarts into it");
    }
}
