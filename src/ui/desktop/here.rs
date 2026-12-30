//! Where the player is, as the game last said it; and what they see, as a picture.
//! Notes, the console and Claude all send or use this.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use serde_json::{Value, json};
use std::collections::BTreeMap;

use super::unattended;
use super::net::{Heard, Net, base64};
use crate::area::{AreaHandles, CurrentArea, Held, Places, Spot};
use crate::messages::ToUi;
use crate::state::Ease;

/// Places on the island that are younger than its land, whose own names are in its `places.json`: the eye and what it looks at.
/// tests/views/island_cove_named.json photographs them.
const LATER: [(&str, [f32; 3], [f32; 3]); 7] = [
    ("lab", [-141.5, 11.6, 5.0], [-132.9, 9.8, -0.2]),
    ("falls", [3.8, 5.5, 153.7], [-1.7, 6.0, 145.0]),
    ("glow worms", [-8.2, 4.5, 148.9], [-12.0, 5.2, 152.0]),
    ("course", [-63.6, 14.5, 59.9], [-76.1, 12.8, 62.2]),
    ("lagoon", [172.6, 2.6, 104.2], [160.0, 1.4, 128.0]),
    ("fishing boat", [38.0, 3.0, 219.0], [24.0, 1.2, 248.0]),
    ("sailor", [177.4, 2.85, 103.2], [176.0, 2.1, 100.9]),
];

fn named(area: &str, mut places: BTreeMap<String, Spot>) -> BTreeMap<String, Spot> {
    if area == "island_cove" {
        for (name, pos, target) in LATER {
            places.entry(name.into()).or_insert(Spot { pos, target, flying: false });
        }
    }
    places
}

#[derive(Resource, Default, Debug, Clone)]
pub struct Here {
    pub area: String,
    /// What the area is called.
    pub name: String,
    /// The place set into it, whose name what is left there goes by.
    pub held: Option<Held>,
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub feet: f32,
    pub mode: &'static str,
    /// Degrees from north.
    pub turn: f32,
    pub places: BTreeMap<String, Spot>,
    pub things: Vec<&'static str>,
    pub fps: f32,
    pub ease: u8,
    /// Has the game said where the player is, since arriving?
    pub known: bool,
}

impl Here {
    /// "By the porch" means more to a reader than three numbers.
    pub fn near(&self) -> Option<&str> {
        let far = |spot: &Spot| (spot.pos[0] - self.pos[0]).hypot(spot.pos[2] - self.pos[2]);
        self.places.iter().map(|(name, spot)| (name, far(spot))).filter(|(_, far)| *far < 40.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(name, _)| name.as_str())
    }

    /// The name to write beside something left at the spot where the player is.
    pub fn filed(&self) -> &str {
        Held::name(self.held.as_ref(), &self.area, self.pos)
    }

    /// Was something, with the name `area` beside it, left in this place?
    pub fn has(&self, area: &str, at: [f32; 3]) -> bool {
        Held::is_here(self.held.as_ref(), &self.area, area, at)
    }

    /// Words said here and now, as the server wants them. `scripts/notes` and `scripts/talk` read it.
    pub fn say(&self, text: &str, hour: f32, picture: Option<&str>) -> Value {
        json!({
            "text": text, "area": self.filed(), "pos": self.pos, "target": self.target, "mode": self.mode, "hour": hour,
            "fps": self.fps.round(), "sharp": 1, "ease": self.ease, "near": self.near(), "picture": picture,
        })
    }
}

/// The last picture of what the player sees, and when it was taken.
#[derive(Resource, Default)]
pub struct Seen {
    pub picture: Option<String>,
    pub at: f32,
    pub on_its_way: bool,
}

pub struct HerePlugin;

impl Plugin for HerePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Here>().init_resource::<Seen>().add_systems(PreUpdate, hear).add_systems(PreUpdate, keep_picture);
        if !unattended() {
            app.add_systems(Startup, look_once);
        }
    }
}

/// The engine leaves the window black for the picture in which it first photographs itself: it has
/// no program yet to show that one. So it does that before there is anything to be seen.
fn look_once(mut commands: Commands) {
    commands.spawn(Screenshot::primary_window());
}

fn hear(
    mut events: MessageReader<ToUi>,
    spots: Res<Assets<Places>>,
    handles: Option<Res<AreaHandles>>,
    current: Option<Res<CurrentArea>>,
    time: Res<Time<Real>>,
    ease: Res<Ease>,
    mut here: ResMut<Here>,
) {
    let took = time.delta_secs();
    if took > 0.0 {
        here.fps += (1.0 / took - here.fps) * (took * 2.0).min(1.0);
    }
    here.ease = ease.0;
    for event in events.read() {
        match event {
            ToUi::Arriving { .. } => here.known = false,
            ToUi::Ready { area, name } => {
                (here.area, here.name) = (area.clone(), name.clone());
                here.held = current.as_ref().and_then(|c| c.def.held());
                here.places = named(area, handles.as_ref().and_then(|h| spots.get(&h.places)).map(|l| l.places.clone()).unwrap_or_default());
            }
            ToUi::Facing { turn } => here.turn = *turn,
            ToUi::Hud { mode, pos, target, feet, .. } => {
                (here.mode, here.pos, here.target, here.feet, here.known) = (mode, *pos, *target, *feet, true);
            }
            ToUi::Things { names } => here.things = names.clone(),
            _ => {}
        }
    }
}

/// Take a picture of what this very frame shows. `Heard::Seen` says when it is there.
pub fn look(commands: &mut Commands, seen: &mut Seen, now: f32) {
    (seen.picture, seen.at, seen.on_its_way) = (None, now, true);
    commands.spawn(Screenshot::primary_window()).observe(|taken: On<ScreenshotCaptured>, net: Res<Net>| {
        let picture = taken.image.clone();
        net.apart(move |send| _ = send.send(Heard::Seen(jpeg(picture).unwrap_or_default())));
    });
}

fn keep_picture(mut heard: MessageReader<Heard>, mut seen: ResMut<Seen>) {
    for one in heard.read() {
        if let Heard::Seen(picture) = one {
            (seen.picture, seen.on_its_way) = (Some(picture.clone()).filter(|p| !p.is_empty()), false);
        }
    }
}

/// Small enough to send: 1280 across at most.
fn jpeg(picture: Image) -> Option<String> {
    let mut picture = picture.try_into_dynamic().ok()?;
    if picture.width() > 1280 {
        picture = picture.resize(1280, 1280, image::imageops::FilterType::Triangle);
    }
    let mut bytes = Vec::new();
    picture.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 82)).ok()?;
    Some(format!("data:image/jpeg;base64,{}", base64(&bytes)))
}

/// `19:07`
pub fn clock_face(hour: f32) -> String {
    let minutes = (hour * 60.0).round() as i32 % 1440;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn the_later_places_are_on_the_island_only_and_are_the_ones_photographed() {
        let old: BTreeMap<String, Spot> = [("lab".to_string(), Spot { pos: [1.0; 3], target: [2.0; 3], flying: false })].into();
        assert_eq!(named("twinmoon_cove", old.clone()), old);
        let now = named("island_cove", old);
        assert!(now.len() == LATER.len() && now["lab"].pos == [1.0; 3], "what the land itself says goes first");
        let views: Value = serde_json::from_str(include_str!("../../../tests/views/island_cove_named.json")).unwrap();
        for ((name, pos, target), view) in LATER.iter().zip(views.as_array().unwrap()) {
            assert_eq!(view["name"].as_str(), Some(name.replace(' ', "-").as_str()));
            assert_eq!(serde_json::from_value::<Spot>(view.clone()).unwrap(), Spot { pos: *pos, target: *target, flying: false }, "{name}");
        }
        assert_eq!(views.as_array().unwrap().len(), LATER.len());
    }

    #[test]
    fn the_nearest_place_within_reach_is_named() {
        let spot = |x: f32| Spot { pos: [x, 0.0, 0.0], target: [0.0; 3], flying: false };
        let mut here = Here { places: [("dock".into(), spot(10.0)), ("porch".into(), spot(-5.0))].into(), ..default() };
        assert_eq!(here.near(), Some("porch"));
        here.pos = [100.0, 0.0, 0.0];
        assert_eq!(here.near(), None);
        let said = here.say("too high", 19.0, None);
        assert_eq!((said["text"].as_str(), said["near"].is_null(), said["pos"][0].as_f64()), (Some("too high"), true, Some(100.0)));
    }

    #[test]
    fn a_picture_becomes_a_jpeg_of_modest_size() {
        let size = Extent3d { width: 1920, height: 1080, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[200, 100, 50, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all());
        let text = jpeg(picture).unwrap();
        // ff d8 ff, as every JPEG begins.
        assert!(text.starts_with("data:image/jpeg;base64,/9j/") && text.len() < 200_000);
    }

    #[test]
    fn hours_to_the_minute() {
        assert_eq!((clock_face(7.5), clock_face(23.999)), ("07:30".into(), "00:00".into()));
    }
}
