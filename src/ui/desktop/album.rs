//! Many pictures of people in one run, to judge them beside photographs and at the far ends of every slider:
//! `MINDTIDE_PEOPLE=list.json`, pictures into `MINDTIDE_SHOTS`. Only in the walking program (scripts/people_sheet.py).
//!
//! The list: `[{"name": "nose", "open": "fisher:Nose:max:side", "person": {…}, "page": false}]`. `open` is as for
//! `MINDTIDE_OPEN=person:…`, `person` a file of somebody, and with `page` the whole page is taken, not only them.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use serde::Deserialize;

use super::curtain::Waiting;
use super::figure::{Bench, Figure, dressed};
use super::folk::{Folk, Person};
use super::maker::{Draft, pose};
use crate::world::offscreen::Picture;

#[derive(Deserialize)]
struct Shot {
    name: String,
    #[serde(default)]
    open: String,
    #[serde(default)]
    person: serde_json::Value,
    #[serde(default)]
    page: bool,
    /// The room is cleared before and everything put into it anew, as when the page is opened.
    #[serde(default)]
    fresh: bool,
    /// How many pictures long to stand there after it, and say how long each took.
    #[serde(default)]
    hold: u32,
}

#[derive(Resource)]
struct Album {
    shots: Vec<Shot>,
    at: usize,
    /// Pictures since they stand there as asked; before that it is 0.
    stands: u32,
    /// How long each of those took that are counted, in ms.
    took: Vec<f32>,
}

pub struct AlbumPlugin;

impl Plugin for AlbumPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("MINDTIDE_HATS").is_some() {
            app.add_systems(Last, other_hats.run_if(in_state(crate::state::AppState::Playing)));
        }
        let Ok(path) = std::env::var("MINDTIDE_PEOPLE") else { return };
        let text = std::fs::read_to_string(&path).expect("MINDTIDE_PEOPLE should be readable");
        let shots = serde_json::from_str(&text).expect("a list of pictures");
        app.insert_resource(Album { shots, at: 0, stands: 0, took: vec![] }).add_systems(Last, take);
    }
}

/// `MINDTIDE_HATS=1`: whoever one is puts on another hat ten times, as with "Done" on the page, and says the latest picture of each time.
fn other_hats(time: Res<Time<Real>>, mut kept: ResMut<super::keep::Kept>, mut exit: MessageWriter<AppExit>, mut was: Local<(f32, usize, Vec<f32>)>) {
    const EVERY: f32 = 4.0;
    let (since, turn, took) = &mut *was;
    *since += time.delta_secs();
    took.push(time.delta_secs() * 1000.0);
    // The first is only for waiting: the world has just begun.
    if *since < if *turn == 0 { 20.0 } else { EVERY } {
        return;
    }
    took.sort_by(f32::total_cmp);
    println!("HAT {turn} latest {:.1} middle {:.1} late {}", took[took.len() - 1], took[took.len() / 2], took.iter().filter(|ms| **ms > 33.3).count());
    (*since, *turn) = (0.0, *turn + 1);
    took.clear();
    if *turn > 10 {
        exit.write(AppExit::Success);
        return;
    }
    let now = kept.folk.who;
    if let Some(who) = kept.folk.all.get_mut(now) {
        who.hat.is = if who.hat.is == "beanie" { "no_hat" } else { "beanie" }.into();
    }
}

fn take(time: Res<Time<Real>>, mut commands: Commands, mut bench: ResMut<Bench>, mut album: ResMut<Album>, mut draft: ResMut<Draft>, mut figure: ResMut<Figure>, picture: Option<Res<Picture>>, programs: Option<Res<Waiting>>, mut exit: MessageWriter<AppExit>) {
    if !draft.open {
        return;
    }
    let album = &mut *album;
    let Some(shot) = album.shots.get(album.at) else {
        // The last one is still being written.
        album.stands += 1;
        if album.stands > 120 {
            exit.write(AppExit::Success);
        }
        return;
    };
    if album.stands == 0 {
        let person = if shot.person.is_null() { Person::default() } else { Person::read(&shot.person) };
        if shot.fresh {
            bench.clear();
            figure.shown = None;
        }
        *draft = Draft::default();
        (draft.folk, draft.open) = (Folk { who: 0, all: vec![person] }, true);
        (figure.turn, figure.near, figure.day) = (0.0, 0.0, false);
        let words: Vec<String> = shot.open.split(':').map(str::to_owned).collect();
        pose(&mut draft, &mut figure, &words);
        album.stands = 1;
        return;
    }
    let there = figure.shown.as_ref().zip(draft.folk.now()).filter(|((shown, _), who)| dressed(who, false) == *shown);
    let Some(((_, took), _)) = there.filter(|_| programs.is_none_or(|p| p.over())) else {
        album.stands = 1;
        return;
    };
    album.stands += 1;
    // The first ones wait for what the card has never drawn before.
    let settled = if album.at == 0 { 500 } else { 12 };
    if album.stands == settled {
        info!("{}: shaped in {took:.1} ms", shot.name);
        let of = if shot.page { picture.map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone())) } else { Screenshot::image(figure.picture.clone()) };
        let dir = std::env::var("MINDTIDE_SHOTS").unwrap_or_else(|_| "target/people".into());
        commands.spawn(of).observe(save_to_disk(format!("{dir}/{:03}-{}.png", album.at, shot.name)));
    }
    let hold = shot.hold;
    if hold > 0 && album.stands > settled + 30 {
        album.took.push(time.delta_secs() * 1000.0);
    }
    if album.stands > settled + 2 && (hold == 0 || album.took.len() >= hold as usize) {
        if hold > 0 {
            album.took.sort_by(f32::total_cmp);
            let (many, name) = (album.took.len(), &shot.name);
            info!("TOOK {name}: {:.3} ms in the middle, {:.3} on average, of {many}", album.took[many / 2], album.took.iter().sum::<f32>() / many as f32);
            album.took.clear();
        }
        (album.at, album.stands) = (album.at + 1, 0);
    }
}
