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
    /// A trial: what is not drawn meanwhile, words split by ",".
    #[serde(default)]
    without: String,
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
        if std::env::var_os("MINDTIDE_DOORS").is_some() {
            app.add_systems(Last, (doors, grid));
        }
        let Ok(path) = std::env::var("MINDTIDE_PEOPLE") else { return };
        let text = std::fs::read_to_string(&path).expect("MINDTIDE_PEOPLE should be readable");
        let shots = serde_json::from_str(&text).expect("a list of pictures");
        app.insert_resource(Album { shots, at: 0, stands: 0, took: vec![] }).add_systems(Last, take).add_systems(PostUpdate, strip.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
    }
}

/// A trial: the page is opened and shut, and the longest pictures in the second after each are told. The last time each picture is kept.
fn doors(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut panel: ResMut<super::Panel>,
    unseen: Option<Res<crate::ready::Unseen>>,
    picture: Option<Res<Picture>>,
    eye: Query<&Camera, With<crate::player::PlayerCamera>>,
    mut exit: MessageWriter<AppExit>,
    (mut at, mut since, mut took, mut total, mut kept): (Local<usize>, Local<f32>, Local<Vec<f32>>, Local<Vec<f32>>, Local<u32>),
) {
    // Seconds each lasts; the page is open in every second one.
    const LAST: [f32; 11] = [25.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 20.0, 6.0, 60.0, 6.0];
    if unseen.is_some_and(|u| u.0) || *at >= LAST.len() {
        return;
    }
    let dt = time.delta_secs();
    *since += dt;
    if *since <= 1.0 && *since > dt {
        took.push(dt * 1000.0);
    } else if *since > 1.0 {
        total.push(dt * 1000.0);
    }
    let open = *at % 2 == 1;
    // The last opening and shutting are not for measuring: every picture is kept.
    if (*at >= 9 && *kept < 30 || !open && *at > 0 && *kept < 10) && let Some(picture) = &picture {
        let dir = std::env::var("MINDTIDE_SHOTS").unwrap_or_else(|_| "target/people".into());
        commands.spawn(Screenshot::image(picture.0.clone())).observe(save_to_disk(format!("{dir}/{}-{:04}.png", if open { "opens" } else { "shuts" }, *at * 100 + *kept as usize)));
        *kept += 1;
    }
    if *since >= LAST[*at] {
        took.sort_by(|a, b| b.total_cmp(a));
        total.sort_by(f32::total_cmp);
        let eyes = eye.iter().filter(|c| c.is_active).count();
        info!("DOOR {} {}: longest {:.1} {:.1} {:.1} ms in the first second, then {:.2} in the middle; world drawn: {eyes}", *at, if open { "open" } else { "shut" }, took.first().unwrap_or(&0.0), took.get(1).unwrap_or(&0.0), took.get(2).unwrap_or(&0.0), total.get(total.len() / 2).unwrap_or(&0.0));
        (took.clear(), total.clear());
        (*at, *since, *kept) = (*at + 1, 0.0, 0);
        if *at >= LAST.len() {
            exit.write(AppExit::Success);
            return;
        }
        *panel = if *at % 2 == 1 { super::Panel::Person } else { super::Panel::None };
    }
}

/// A trial: what the searchlight and the light grid do in the first pictures after the page is shut. At every second shutting the grid
/// reaches as far as is said, and not as far as the card told some pictures ago.
fn grid(
    panel: Res<super::Panel>,
    mut eye: Query<(Entity, &Camera, &bevy::light::cluster::Clusters, Option<&mut bevy::light::cluster::ClusterConfig>), With<crate::player::PlayerCamera>>,
    lights: Query<(&SpotLight, &ViewVisibility)>,
    mut commands: Commands,
    (mut was, mut n, mut shut): (Local<bool>, Local<u32>, Local<u32>),
) {
    use bevy::light::cluster::{ClusterConfig, ClusterFarZMode, ClusterZConfig};
    let open = matches!(*panel, super::Panel::Person);
    if *was && !open {
        (*n, *shut) = (0, *shut + 1);
    }
    let fixed = *shut % 2 == 1;
    if open && !*was {
        for (e, ..) in &eye {
            let z_config = ClusterZConfig { far_z_mode: if fixed { ClusterFarZMode::MaxClusterableObjectRange } else { ClusterFarZMode::Constant(300.0) }, ..default() };
            commands.entity(e).insert(ClusterConfig::FixedZ { total: 4096, z_slices: 24, z_config, dynamic_resizing: true });
        }
    }
    *was = open;
    *n += 1;
    if *n > 14 {
        return;
    }
    for (_, camera, clusters, config) in &mut eye {
        let lamp: Vec<_> = lights.iter().filter(|(l, _)| l.intensity > 0.0).map(|(l, v)| (v.get(), l.intensity as i32, l.range as i32)).collect();
        info!("GRID shut {} picture {} open {open}: eye {} near {:.1} far {:.1} told {:?} cells {:?} set {:?} spots {lamp:?}", *shut, *n, camera.is_active, clusters.near, clusters.far, clusters.last_frame_farthest_z, clusters.dimensions, config.map(|c| format!("{:?}", *c).contains("Constant")));
    }
}

/// A trial: one thing after the other is left out, and the stopwatch says what it cost.
#[allow(clippy::type_complexity)]
fn strip(
    album: Res<Album>,
    draft: Res<Draft>,
    mut commands: Commands,
    mut world: Query<(Entity, &mut Camera), (With<crate::player::PlayerCamera>, Without<super::figure::Eye>)>,
    mut room: Query<(Entity, &mut Camera), (With<super::figure::Eye>, Without<crate::player::PlayerCamera>)>,
    mut sitter: Query<&mut Visibility, (With<super::figure::Sitter>, Without<Node>)>,
    mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<super::figure::Sitter>)>,
    mut sun: Query<&mut DirectionalLight>,
    mut lamp: Query<&mut SpotLight, With<super::figure::Lamp>>,
    mut was: Local<Option<String>>,
) {
    let Some(shot) = album.shots.get(album.at).filter(|_| draft.open) else { return };
    let no = |what: &str| shot.without.split(',').any(|w| w == what);
    for (_, mut camera) in &mut world {
        if no("world") { camera.is_active = false; }
    }
    for (_, mut camera) in &mut room {
        camera.is_active = !no("room");
    }
    let seen = |gone: bool| if gone { Visibility::Hidden } else { Visibility::Inherited };
    sitter.iter_mut().for_each(|mut v| _ = v.set_if_neq(seen(no("person"))));
    sun.iter_mut().for_each(|mut l| l.shadow_maps_enabled = !no("sunshadow"));
    lamp.iter_mut().for_each(|mut l| l.shadow_maps_enabled = !no("lampshadow"));
    if was.as_ref() != Some(&shot.without) {
        for (e, _) in &world {
            if no("things") { commands.entity(e).insert(bevy::camera::visibility::RenderLayers::none()); } else { commands.entity(e).remove::<bevy::camera::visibility::RenderLayers>(); }
        }
        for (e, _) in &room {
            commands.entity(e).insert(if no("samples") { Msaa::Off } else { Msaa::Sample4 });
        }
        roots.iter_mut().for_each(|mut v| *v = seen(no("letters")));
        info!("without: {:?}, {} views of the world, {} of the room", shot.without, world.iter().len(), room.iter().len());
        *was = Some(shot.without.clone());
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
