//! Talking to Claude from inside the game (Enter): one question to the server is held open and is
//! answered when there is news. `scripts/talk` is the other end, and `web/talk.js` the same in the browser.

use bevy::prelude::*;
use bevy::text::{LineBreak, LineHeight, TextLayout};
use serde_json::{Value, json};
use std::time::Duration;

use super::here::{Here, Seen, look};
use super::keep::Kept;
use super::look::{BORDER, GOLD, MUTED, PEARL, bold, font, words};
use super::net::{Heard, Net};
use super::notes::since;
use super::terminal::{Kind, Terminals, Which};
use super::{Panel, unattended};
use crate::messages::ToGame;

#[derive(Resource, Default)]
pub struct Talk {
    /// Lines typed at the terminal, not dealt with yet.
    pub asked: Vec<String>,
    /// The server knows this player.
    pub known: bool,
    pub listening: bool,
    /// Which run of questions counts: a new passcode begins a new one.
    turn: u32,
    rev: String,
    /// When to ask again.
    next: Option<Duration>,
    /// A passcode that is being tried.
    trying: Option<String>,
    /// Waits for its picture.
    waiting: Option<String>,
    tuned: Value,
    /// How many times the usual each sound is, as `scripts/talk tune sound.sea=0.6` has it.
    pub sounds: Value,
}

/// The terminal shows bold and code; here they are only stars and ticks.
fn plain(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

fn passcode_in(text: &str) -> String {
    let text = text.trim().trim_start_matches('/');
    let cut = |text: &str, word: &str| text.get(..word.len()).filter(|t| t.eq_ignore_ascii_case(word)).map(|_| text[word.len()..].trim_start().to_string());
    let text = cut(text, "claude ").unwrap_or(text.to_string());
    cut(&text, "passcode").unwrap_or(text).split_whitespace().collect()
}

#[derive(Component)]
struct Stack;
/// Gone after a while.
#[derive(Component)]
struct Fades(Duration);
#[derive(Component)]
struct Step;

pub struct TalkPlugin;

impl Plugin for TalkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Talk>().add_systems(Startup, setup);
        if !unattended() {
            app.add_systems(Update, (ask, hear, send, fade).chain());
        }
    }
}

fn setup(mut commands: Commands, net: Res<Net>, mut talk: ResMut<Talk>, mut terminals: ResMut<Terminals>) {
    commands.spawn((
        Stack,
        GlobalZIndex(26),
        Node { position_type: PositionType::Absolute, left: px(24), bottom: px(64), width: px(520), max_width: percent(94), flex_direction: FlexDirection::Column, row_gap: px(6), ..default() },
    ));
    talk.known = net.has_key();
    talk.next = Some(Duration::ZERO);
    let hello = if talk.known { "This is the Claude session that is building the world. Type anything." } else { "Type the passcode once, and this game can talk to Claude." };
    terminals.say(Which::Claude, Kind::Said, hello);
}

fn ask(net: Res<Net>, time: Res<Time<Real>>, kept: Res<Kept>, mut talk: ResMut<Talk>) {
    if !talk.next.is_some_and(|next| time.elapsed() >= next) {
        return;
    }
    talk.next = None;
    let signs = |c: char| if c.is_ascii_alphanumeric() || c == '-' { c.to_string() } else { c.to_string().bytes().map(|b| format!("%{b:02X}")).collect() };
    let path = format!("/api/live?rev={}&after={}", talk.rev.chars().map(signs).collect::<String>(), kept.heard);
    let (door, turn) = (net.open(), talk.turn);
    // The server holds it open for 25 seconds.
    net.apart(move |send| _ = send.send(Heard::Live(turn, door.json("GET", &path, None, 40))));
}

/// The settings that were changed from outside, as the game takes them.
fn tuned(settings: &Value) -> Value {
    let part = |name: &str| settings.get(name).filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
    json!({ "type": "tune", "numbers": part("numbers"), "objects": part("objects"), "switches": part("switches") })
}

fn hear(
    mut commands: Commands,
    mut heard: MessageReader<Heard>,
    mut net: ResMut<Net>,
    time: Res<Time<Real>>,
    panel: Res<Panel>,
    stack: Single<(Entity, Option<&Children>), With<Stack>>,
    steps: Query<Entity, With<Step>>,
    (mut talk, mut kept, mut terminals): (ResMut<Talk>, ResMut<Kept>, ResMut<Terminals>),
    mut game: MessageWriter<ToGame>,
) {
    for one in heard.read() {
        match one {
            Heard::Live(turn, _) if *turn != talk.turn => {}
            Heard::Live(_, Err(_)) => {
                talk.listening = false;
                talk.next = Some(time.elapsed() + Duration::from_secs(8));
            }
            Heard::Live(_, Ok(news)) => {
                talk.next = Some(time.elapsed() + Duration::from_secs(1));
                talk.listening = news["listening"] == true;
                if net.has_key() {
                    talk.known = news["key"] == "ok" || news["key"] == "wait";
                }
                if let Some(rev) = news["rev"].as_str().filter(|rev| *rev != talk.rev) {
                    talk.rev = rev.into();
                    if talk.sounds != news["settings"]["sounds"] {
                        talk.sounds = news["settings"]["sounds"].clone();
                    }
                    let now = tuned(&news["settings"]);
                    // Nothing was ever changed, and nothing is: nothing to say.
                    if now != talk.tuned && !(talk.tuned.is_null() && now == tuned(&Value::Null)) {
                        match serde_json::from_value::<ToGame>(now.clone()) {
                            Ok(tune) => _ = game.write(tune),
                            Err(err) => warn!("settings from the server make no sense: {err}"),
                        }
                    }
                    talk.tuned = now;
                }
                let mut fresh = vec![];
                for said in news["said"].as_array().into_iter().flatten() {
                    let id = said["id"].as_u64().unwrap_or(0);
                    if id <= kept.heard {
                        continue;
                    }
                    kept.heard = id;
                    let (who, kind) = (said["who"].as_str().unwrap_or("?"), said["kind"].as_str().unwrap_or("said"));
                    let text = plain(said["text"].as_str().unwrap_or_default());
                    match (who, kind) {
                        ("owner", _) => continue,
                        // At the terminal, by the same person.
                        (_, "typed") => {
                            terminals.say(Which::Claude, Kind::Asked, format!("> {text}"));
                            continue;
                        }
                        (_, "step") => terminals.say(Which::Claude, Kind::Step, format!("· {text}")),
                        (_, "said") => terminals.say(Which::Claude, Kind::Said, text.clone()),
                        _ => terminals.say(Which::Claude, Kind::Said, format!("{who}: {text}")),
                    }
                    // What is old was for another time.
                    if since(said["at_iso"].as_str().unwrap_or_default()).is_some_and(|s| s < 90) {
                        fresh.push((text, kind == "step"));
                    }
                }
                if matches!(*panel, Panel::Claude) {
                    continue;
                }
                let (into, there) = *stack;
                let old = there.map_or(0, |c| c.len());
                for (text, step) in &fresh {
                    if *step {
                        // One line that says what is being done, not a pile of them.
                        steps.iter().for_each(|e| commands.entity(e).try_despawn());
                    }
                    let until = time.elapsed() + Duration::from_millis((7000 + 75 * text.len() as u64).min(40000));
                    show(&mut commands, into, text, *step, until);
                }
                let gone = (old + fresh.len()).saturating_sub(3);
                there.into_iter().flatten().take(gone).for_each(|&e| commands.entity(e).try_despawn());
            }
            Heard::Key(said) => {
                let Some(key) = talk.trying.take() else { continue };
                match said {
                    Ok(()) => {
                        net.set_key(key);
                        (talk.known, talk.rev, talk.turn, talk.next) = (true, String::new(), talk.turn + 1, Some(time.elapsed()));
                        terminals.say(Which::Claude, Kind::Said, "This game knows you now. Type anything and press Enter: it goes straight to Claude, with what you see.");
                    }
                    Err(why) => terminals.say(Which::Claude, Kind::Wrong, why.clone()),
                }
            }
            Heard::Told(Err(why)) => terminals.say(Which::Claude, Kind::Wrong, format!("Not sent: {why}.")),
            Heard::Told(Ok(())) if !talk.listening => terminals.say(Which::Claude, Kind::Said, "Kept. Nobody is listening just now."),
            _ => {}
        }
    }
}

fn show(commands: &mut Commands, into: Entity, text: &str, step: bool, until: Duration) {
    let ground = (Fades(until), ChildOf(into), BackgroundColor(Color::srgba(0.043, 0.039, 0.047, 0.80)), TextLayout { linebreak: LineBreak::WordOrCharacter, ..default() });
    let frame = |x: f32, y: f32| Node { border: UiRect::left(px(2)), padding: UiRect::axes(px(x), px(y)), ..default() };
    if step {
        commands.spawn((ground, Step, words(text, 12.0, MUTED), BorderColor::from(BORDER), Node { align_self: AlignSelf::FlexStart, ..frame(12.0, 3.0) }));
        return;
    }
    let long = text.chars().count() > 600;
    let text = if long { format!("{}… Enter shows the rest", text.chars().take(560).collect::<String>()) } else { text.into() };
    commands.spawn((ground, Text::new("claude "), bold(14.0), TextColor(GOLD), LineHeight::RelativeToFont(1.5), BorderColor::from(GOLD), frame(12.0, 8.0), children![(TextSpan::new(text), font(14.0), TextColor(PEARL))]));
}

fn fade(mut commands: Commands, time: Res<Time<Real>>, panel: Res<Panel>, rows: Query<(Entity, &Fades)>, mut stack: Single<&mut Visibility, With<Stack>>) {
    for (row, fades) in &rows {
        if time.elapsed() > fades.0 {
            commands.entity(row).try_despawn();
        }
    }
    // The terminals lie over the same corner.
    let hidden = matches!(*panel, Panel::Claude | Panel::Console | Panel::Note);
    stack.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
}

/// What was typed at the terminal: a passcode, or words for Claude.
fn send(
    mut commands: Commands,
    net: Res<Net>,
    here: Res<Here>,
    kept: Res<Kept>,
    time: Res<Time<Real>>,
    mut seen: ResMut<Seen>,
    mut talk: ResMut<Talk>,
    mut terminals: ResMut<Terminals>,
) {
    let now = time.elapsed_secs();
    if talk.waiting.is_none() && !talk.asked.is_empty() {
        let text = talk.asked.remove(0);
        if !talk.known || text.trim_start().to_lowercase().starts_with("passcode") {
            let key = passcode_in(&text);
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
                terminals.say(Which::Claude, Kind::Wrong, "Type the passcode.");
                return;
            }
            let door = net.with_key(key.clone());
            talk.trying = Some(key);
            net.apart(move |send| {
                let said = door.json("GET", "/api/live", None, 15).map_err(|why| format!("It could not be asked: {why}."));
                let said = said.and_then(|news| match news["key"].as_str() {
                    Some("ok") => Ok(()),
                    Some("wait") => Err("Too many wrong passcodes. Try again in ten minutes.".into()),
                    _ => Err("That is not the passcode.".into()),
                });
                _ = send.send(Heard::Key(said));
            });
            return;
        }
        if !here.known {
            terminals.say(Which::Claude, Kind::Wrong, "Not in the world yet.");
            return;
        }
        // The one from before the terminal opened has nothing lying over it, but it must not be old.
        if !seen.on_its_way && (seen.picture.is_none() || now - seen.at > 30.0) {
            look(&mut commands, &mut seen, now);
        }
        talk.waiting = Some(text);
    }
    // A picture that does not come must not hold the words back.
    if talk.waiting.is_some() && (!seen.on_its_way || now - seen.at > 3.0) {
        let text = talk.waiting.take().unwrap_or_default();
        net.post("/api/talk", here.say(&text, kept.hour, seen.picture.as_deref()), |said| Heard::Told(said.map(drop)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passcode_however_it_is_given() {
        for text in ["ab12", "passcode ab12", "/claude passcode ab 12", " Passcode  ab12 "] {
            assert_eq!(passcode_in(text), "ab12");
        }
        assert_eq!(passcode_in("passcode"), "");
        assert_eq!(passcode_in("é"), "é");
    }

    #[test]
    fn settings_from_the_server_are_what_the_game_takes() {
        let now = tuned(&json!({ "numbers": { "haze": 1.5 }, "switches": { "ship_lamp": true }, "sounds": { "sea": 0.5 } }));
        let ToGame::Tune { numbers, switches, .. } = serde_json::from_value(now).unwrap() else { panic!() };
        assert_eq!((numbers.haze, numbers.light, switches.get("ship_lamp")), (1.5, 1.0, Some(&true)));
        assert_eq!(tuned(&Value::Null), tuned(&json!({ "numbers": [] })));
    }

    #[test]
    fn stars_and_ticks_are_left_out() {
        assert_eq!(plain("**Done**: `main.rs`"), "Done: main.rs");
    }
}
