//! Many pictures of people in one run, to judge them beside photographs and at the far ends of every slider:
//! `MINDTIDE_PEOPLE=list.json`, pictures into `MINDTIDE_SHOTS`. Only in the walking program (scripts/people_sheet.py).
//!
//! The list: `[{"name": "nose", "open": "fisher:Nose:max:side", "person": {…}, "page": false}]`. `open` is as for
//! `MINDTIDE_OPEN=person:…`, `person` a file of somebody, and with `page` the whole page is taken, not only them.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use serde::Deserialize;

use super::curtain::Waiting;
use super::figure::{Bench, Figure};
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
}

#[derive(Resource)]
struct Album {
    shots: Vec<Shot>,
    at: usize,
    /// Pictures since they stand there as asked; before that it is 0.
    stands: u32,
}

pub struct AlbumPlugin;

impl Plugin for AlbumPlugin {
    fn build(&self, app: &mut App) {
        let Ok(path) = std::env::var("MINDTIDE_PEOPLE") else { return };
        let text = std::fs::read_to_string(&path).expect("MINDTIDE_PEOPLE should be readable");
        let shots = serde_json::from_str(&text).expect("a list of pictures");
        app.insert_resource(Album { shots, at: 0, stands: 0 }).add_systems(Last, take);
    }
}

fn take(mut commands: Commands, mut bench: ResMut<Bench>, mut album: ResMut<Album>, mut draft: ResMut<Draft>, mut figure: ResMut<Figure>, picture: Option<Res<Picture>>, programs: Option<Res<Waiting>>, mut exit: MessageWriter<AppExit>) {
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
    let there = figure.shown.as_ref().zip(draft.folk.now()).filter(|((shown, _), who)| Person { name: String::new(), ..(*who).clone() } == *shown);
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
    if album.stands > settled + 2 {
        (album.at, album.stands) = (album.at + 1, 0);
    }
}
