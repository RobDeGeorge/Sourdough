//! Last Boat: a night shift in a warehouse that stands in the sea. The boat calls out what it wants, order by
//! order; whoever plays finds it on the racks and puts it on the pallet at the gate before the boat's time is up.
//!
//! The area is `assets/areas/last_boat`, made by `scripts/last_boat/build.mjs`; what is ordered and how long the
//! boat waits is in `orders.json` there. Picking up and throwing are the world's own (`loose.rs`). Nothing here
//! runs in any other area. `Shift` is the game without the world, so that it can be tried without one.

use avian3d::prelude::*;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

use super::hearing::happens;
use super::werewolf::smaller;
use super::loose::{Hands, Loose};
use crate::area::{AreaHandles, CurrentArea};
use crate::messages::{Slip, ToUi};
use crate::player::PlayerCamera;
use crate::state::{AppState, PanelOpen};
use crate::switches::assets_folder;

const AREA: &str = "last_boat";
/// Seconds between two orders.
const PAUSE: f32 = 5.0;
/// Slower than this, for so long, and a thing lies on the pallet.
const STILL: f32 = 0.6;
const LIES: f32 = 0.25;
/// After this share of an order's time the slip says how far each thing is.
const HELP: f32 = 0.35;
/// So long a thing may lie where nobody gets at it, in the sea, before it is back on its shelf.
const LOST: f32 = 2.0;

#[derive(Debug, Clone, Deserialize)]
struct Pallet {
    middle: Vec3,
    half: Vec3,
}

#[derive(Debug, Clone, Deserialize)]
struct Order {
    name: String,
    seconds: f32,
    items: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Rules {
    pallet: Pallet,
    /// Seconds a wrong thing costs.
    wrong: f32,
    /// Points for a thing, and for a second that is left over.
    item: u32,
    second: u32,
    /// What each thing is called on the slip.
    says: BTreeMap<String, String>,
    orders: Vec<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Nobody has taken a step yet.
    Waiting,
    Running,
    /// Until the next order; whether the last one was filled.
    Between(f32, bool),
    Over,
}

/// What became of a thing that was put on the pallet.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Put {
    Wanted,
    Wrong,
    /// No order runs, or it is on the slip already.
    Idle,
}

#[derive(Debug)]
struct Shift {
    rules: Rules,
    order: usize,
    left: f32,
    there: BTreeSet<String>,
    phase: Phase,
    score: u32,
    filled: usize,
}

impl Shift {
    fn new(rules: Rules) -> Self {
        let left = rules.orders.first().map_or(0.0, |o| o.seconds);
        Self { rules, order: 0, left, there: default(), phase: Phase::Waiting, score: 0, filled: 0 }
    }

    fn now(&self) -> &Order {
        &self.rules.orders[self.order.min(self.rules.orders.len() - 1)]
    }

    fn begin(&mut self) {
        if self.phase == Phase::Waiting {
            self.phase = Phase::Running;
        }
    }

    fn pass(&mut self, secs: f32) {
        match self.phase {
            Phase::Running => {
                self.left -= secs;
                if self.left <= 0.0 {
                    self.left = 0.0;
                    self.phase = Phase::Between(PAUSE, false);
                }
            }
            Phase::Between(wait, filled) if wait > secs => self.phase = Phase::Between(wait - secs, filled),
            Phase::Between(..) => {
                self.there.clear();
                self.order += 1;
                self.phase = match self.rules.orders.get(self.order) {
                    Some(next) => {
                        self.left = next.seconds;
                        Phase::Running
                    }
                    None => Phase::Over,
                };
            }
            _ => {}
        }
    }

    /// Something lies on the pallet.
    fn put(&mut self, what: &str) -> Put {
        if self.phase != Phase::Running || self.there.contains(what) {
            return Put::Idle;
        }
        if !self.now().items.iter().any(|i| i == what) {
            self.left = (self.left - self.rules.wrong).max(0.0);
            return Put::Wrong;
        }
        self.there.insert(what.into());
        self.score += self.rules.item;
        if self.there.len() == self.now().items.len() {
            self.score += self.left as u32 * self.rules.second;
            self.filled += 1;
            self.phase = Phase::Between(PAUSE, true);
        }
        Put::Wanted
    }

    fn helps(&self) -> bool {
        self.phase == Phase::Running && self.left < self.now().seconds * (1.0 - HELP)
    }

    /// The slip as it is now. `way` says where a thing is.
    fn slip(&self, best: u32, way: impl Fn(&str) -> Option<String>) -> Slip {
        let all = self.rules.orders.len();
        let order = self.now();
        let numbered = format!("{}/{all}  {}", self.order + 1, order.name);
        let lines = || {
            order.items.iter().map(|i| {
                let there = self.there.contains(i);
                let way = if there || !self.helps() { None } else { way(i) };
                (self.rules.says.get(i).unwrap_or(i).clone(), there, way.unwrap_or_default())
            })
        };
        let (title, says, left, lines) = match self.phase {
            Phase::Waiting => (
                "Last Boat".into(),
                "The boat leaves tonight. Find what it wants on the racks and put it on the pallet by the gate. G picks up and puts down, F throws. For the high shelves step back and look up. Her clock starts when you do.".into(),
                None,
                vec![],
            ),
            Phase::Running => (numbered, String::new(), Some(self.left.ceil() as u32), lines().collect()),
            Phase::Between(_, true) => (numbered, format!("All aboard, with {} seconds to spare.", self.left as u32), None, lines().collect()),
            Phase::Between(_, false) => (numbered, "Too late. She takes what is there.".into(), None, lines().collect()),
            Phase::Over => {
                let how = if self.filled == all {
                    "Every order filled. She sails with a full hold, and there is fresh bread for the crew."
                } else if self.filled * 2 >= all {
                    "She sails. Something is missing, but nobody will go hungry."
                } else {
                    "She sails with half a hold. The crew will remember this night."
                };
                ("The boat has sailed".into(), format!("{} of {all} orders filled. {how}", self.filled), None, vec![])
            }
        };
        Slip { title, says, left, lines, score: self.score, best, over: self.phase == Phase::Over }
    }
}

/// The shift, while the player is in the warehouse.
#[derive(Resource)]
struct Tonight {
    shift: Shift,
    began: Vec3,
}

/// The most points so far, as long as the game runs.
#[derive(Resource, Default)]
struct Best(u32);

/// One of the things the boat may want, or that only look like it.
#[derive(Component)]
struct Stock {
    name: String,
    lay: f32,
    lost: f32,
    /// It was thrown off the pallet and has not left it yet.
    refused: bool,
}

/// On the pallet for good; it goes up when the boat takes it.
#[derive(Component, Default)]
struct Aboard {
    hoisted: Option<f32>,
}

pub struct LastBoatPlugin;

impl Plugin for LastBoatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Best>()
            .add_systems(Update, comb.run_if(in_state(AppState::Building).and_then(|area: Res<CurrentArea>| area.id == AREA)))
            .add_systems(OnExit(AppState::Playing), |mut commands: Commands| commands.remove_resource::<Tonight>())
            .add_systems(OnEnter(AppState::Playing), open.run_if(|area: Res<CurrentArea>| area.id == AREA))
            .add_systems(Update, (label, begin, pallet, fetch_back, run, hoist, tell).chain().run_if(in_state(AppState::Playing).and_then(resource_exists::<Tonight>)));
    }
}

/// The pictures come out of the file at one size, and labels, fences and the holes in the ceiling glitter from afar.
/// Here they get smaller copies of themselves, while the world is still being built.
fn comb(handles: Res<AreaHandles>, area: Res<CurrentArea>, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>, mut done: Local<Option<Handle<Image>>>) {
    // The area's own lamp map is made anew each time one comes in: so this happens once a visit.
    if done.as_ref() == Some(&area.lamp_map) || !assets.is_loaded_with_dependencies(&handles.scene) {
        return;
    }
    *done = Some(area.lamp_map.clone());
    let file = std::path::Path::new("areas").join(AREA).join("scene.glb");
    let ours: Vec<_> = images.ids().filter(|id| assets.get_path(*id).is_some_and(|p| p.path() == file)).collect();
    let mut taken: Vec<_> = ours
        .into_iter()
        .filter_map(|id| {
            let mut image = images.get_mut(id)?;
            let (wide, high) = (image.width() as usize, image.height() as usize);
            let four = matches!(image.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm);
            let whole = four && image.texture_descriptor.mip_level_count == 1 && image.data.as_ref().is_some_and(|d| d.len() == wide * high * 4);
            whole.then(|| (id, wide, high, image.data.take().unwrap_or_default(), 1))
        })
        .collect();
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get());
    let share = taken.len().div_ceil(hands).max(1);
    // The large ones first, dealt out in turn, so that all are done at about the same time.
    taken.sort_by_key(|t| std::cmp::Reverse(t.1 * t.2));
    let mut dealt: Vec<Vec<_>> = (0..hands).map(|_| Vec::with_capacity(share)).collect();
    for (i, one) in taken.into_iter().enumerate() {
        dealt[i % hands].push(one);
    }
    std::thread::scope(|s| {
        for part in &mut dealt {
            s.spawn(|| part.iter_mut().for_each(|(_, wide, high, data, levels)| *levels = smaller(data, *wide, *high)));
        }
    });
    for (id, _, _, data, levels) in dealt.into_iter().flatten() {
        let Some(mut image) = images.get_mut(id) else { continue };
        image.data = Some(data);
        image.texture_descriptor.mip_level_count = levels;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
    }
}

fn read() -> Result<Rules, String> {
    let path = assets_folder().join("areas").join(AREA).join("orders.json");
    let text = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let rules: Rules = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if rules.orders.is_empty() { Err(format!("{}: no orders in it", path.display())) } else { Ok(rules) }
}

fn open(mut commands: Commands, area: Res<CurrentArea>) {
    match read() {
        Ok(rules) => commands.insert_resource(Tonight { shift: Shift::new(rules), began: area.spawn.pos.into() }),
        Err(why) => error!("no orders tonight: {why}"),
    }
}

fn label(mut commands: Commands, new: Query<(Entity, &Name), (With<Loose>, Without<Stock>)>, tonight: Res<Tonight>) {
    for (thing, name) in &new {
        if tonight.shift.rules.says.contains_key(name.as_str()) {
            commands.entity(thing).insert(Stock { name: name.to_string(), lay: 0.0, lost: 0.0, refused: false });
        }
    }
}

/// Her clock waits for the first steps.
fn begin(mut tonight: ResMut<Tonight>, eye: Single<&Transform, With<PlayerCamera>>, hands: Res<Hands>) {
    if tonight.shift.phase == Phase::Waiting && (hands.0.is_some() || eye.translation.xz().distance(tonight.began.xz()) > 1.2) {
        tonight.shift.begin();
    }
}

fn pallet(
    mut commands: Commands,
    time: Res<Time>,
    mut tonight: ResMut<Tonight>,
    hands: Res<Hands>,
    ear: Single<&Transform, With<PlayerCamera>>,
    mut stock: Query<(Entity, &Loose, &mut Stock, &Transform, &mut LinearVelocity, &mut AngularVelocity), Without<PlayerCamera>>,
    mut ui: MessageWriter<ToUi>,
) {
    let pallet = tonight.shift.rules.pallet.clone();
    for (thing, loose, mut stock, at, mut speed, mut spin) in &mut stock {
        let middle = at.translation + at.rotation * loose.middle();
        let on = (middle - pallet.middle).abs().cmple(pallet.half).all();
        if !on {
            stock.refused = false;
        }
        if !on || hands.0 == Some(thing) || speed.length() > STILL {
            stock.lay = 0.0;
            continue;
        }
        stock.lay += time.delta_secs();
        if stock.lay < LIES {
            continue;
        }
        stock.lay = 0.0;
        // Still there after the throw: once more, but it costs nothing.
        let put = if stock.refused { Put::Wrong } else { tonight.shift.put(&stock.name) };
        match put {
            Put::Wanted => {
                info!("last boat: {} is aboard", stock.name);
                commands.entity(thing).remove::<Loose>().insert((RigidBody::Static, Aboard::default()));
                ui.write(happens(&ear, "rung", middle, 0.9, 6.0));
            }
            Put::Wrong => {
                info!("last boat: {} was not ordered", stock.name);
                stock.refused = true;
                commands.entity(thing).remove::<Sleeping>();
                speed.0 = Vec3::new(-3.6, 3.2, 0.6 * middle.z.signum());
                spin.0 = Vec3::new(0.0, 0.0, 3.0);
                ui.write(happens(&ear, "clang", middle, 0.7, 6.0));
            }
            Put::Idle => {}
        }
    }
}

/// What fell into the sea would be missing for the rest of the night.
fn fetch_back(
    time: Res<Time>,
    area: Res<CurrentArea>,
    hands: Res<Hands>,
    mut stock: Query<(Entity, &Loose, &mut Stock, &mut Transform, &mut LinearVelocity, &mut AngularVelocity)>,
) {
    let Some(floor) = area.def.house.as_ref().map(|h| h.floor) else { return };
    for (thing, loose, mut stock, mut at, mut speed, mut spin) in &mut stock {
        if hands.0 == Some(thing) || at.translation.y > floor - 0.4 {
            stock.lost = 0.0;
            continue;
        }
        stock.lost += time.delta_secs();
        if stock.lost > LOST {
            info!("last boat: {} is back on its shelf", stock.name);
            *at = loose.home;
            (speed.0, spin.0, stock.lost) = (Vec3::ZERO, Vec3::ZERO, 0.0);
        }
    }
}

fn run(time: Res<Time>, open: Res<PanelOpen>, mut tonight: ResMut<Tonight>, mut best: ResMut<Best>, mut aboard: Query<&mut Aboard>, eye: Single<&Transform, With<PlayerCamera>>, mut ui: MessageWriter<ToUi>, mut was: Local<Option<Phase>>) {
    if open.0 {
        return;
    }
    let shift = &mut tonight.shift;
    shift.pass(time.delta_secs());
    if let (Phase::Between(_, filled), false) = (shift.phase, matches!(*was, Some(Phase::Between(..)))) {
        info!("last boat: order {} {}, {} points", shift.order + 1, if filled { "filled" } else { "too late" }, shift.score);
        for mut thing in &mut aboard {
            thing.hoisted.get_or_insert(0.0);
        }
        ui.write(happens(&eye, if filled { "touchdown" } else { "clang" }, shift.rules.pallet.middle, 1.0, 8.0));
    }
    if shift.phase == Phase::Over && *was != Some(Phase::Over) {
        info!("last boat: over, {} orders filled, {} points", shift.filled, shift.score);
        best.0 = best.0.max(shift.score);
    }
    *was = Some(shift.phase);
}

/// The full pallet goes up into the dark, faster and faster.
fn hoist(mut commands: Commands, time: Res<Time>, mut aboard: Query<(Entity, &mut Aboard, &mut Transform)>) {
    for (thing, mut aboard, mut at) in &mut aboard {
        let Some(since) = &mut aboard.hoisted else { continue };
        *since += time.delta_secs();
        // It lies there for a moment, to be seen.
        let up = (*since - 1.0).max(0.0);
        at.translation.y += up * 2.5 * time.delta_secs();
        if up > 3.0 {
            commands.entity(thing).despawn();
        }
    }
}

fn tell(tonight: Res<Tonight>, best: Res<Best>, eye: Single<&Transform, With<PlayerCamera>>, area: Res<CurrentArea>, stock: Query<(Entity, &Stock, &Transform), Without<PlayerCamera>>, hands: Res<Hands>, mut ui: MessageWriter<ToUi>, mut was: Local<Slip>) {
    let floor = area.def.house.as_ref().map_or(0.0, |h| h.floor);
    let slip = tonight.shift.slip(best.0, |name| {
        let (thing, _, at) = stock.iter().find(|s| s.1.name == name)?;
        if hands.0 == Some(thing) {
            return Some("in your hands".into());
        }
        let far = at.translation.xz().distance(eye.translation.xz());
        Some(format!("{far:.0} m{}", if at.translation.y - floor > 1.9 { ", up high" } else { "" }))
    });
    // A slip that was told before the area was left is told again: the interface has forgotten it.
    if *was != slip || tonight.is_added() {
        *was = slip.clone();
        ui.write(ToUi::Slip(slip));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shift() -> Shift {
        let mut shift = Shift::new(read().unwrap());
        shift.begin();
        shift
    }

    fn fill(shift: &mut Shift) {
        for item in shift.now().items.clone() {
            assert_eq!(shift.put(&item), Put::Wanted);
        }
    }

    #[test]
    fn every_thing_ordered_is_in_the_warehouse_and_has_a_name() {
        let rules = read().unwrap();
        let layout = std::fs::read_to_string(assets_folder().join("areas/last_boat/layout.json")).unwrap();
        let mut seen = BTreeSet::new();
        for item in rules.orders.iter().flat_map(|o| &o.items) {
            assert!(seen.insert(item), "{item} is ordered twice, and there is one");
            assert!(rules.says.contains_key(item), "{item} has no name");
        }
        for thing in rules.says.keys() {
            assert!(layout.contains(&format!("\"{thing}\":{{\"shape\":\"loose\"")), "{thing} cannot be picked up");
        }
    }

    #[test]
    fn a_whole_night_goes_well() {
        let mut shift = shift();
        let orders = shift.rules.orders.len();
        for n in 1..=orders {
            fill(&mut shift);
            assert_eq!((shift.filled, shift.phase), (n, Phase::Between(PAUSE, true)));
            shift.pass(PAUSE + 0.1);
        }
        assert_eq!(shift.phase, Phase::Over);
        let slip = shift.slip(0, |_| None);
        assert!(slip.over && slip.says.contains("full hold") && shift.score > 0);
    }

    #[test]
    fn too_late_and_the_next_order_comes() {
        let mut shift = shift();
        let first = shift.now().items[0].clone();
        shift.put(&first);
        shift.pass(1000.0);
        assert_eq!((shift.phase, shift.filled, shift.score), (Phase::Between(PAUSE, false), 0, shift.rules.item));
        // What comes while she sails does not count.
        let second = shift.now().items[1].clone();
        assert_eq!(shift.put(&second), Put::Idle);
        shift.pass(PAUSE + 0.1);
        assert_eq!((shift.order, shift.phase, shift.there.len()), (1, Phase::Running, 0));
        assert_eq!(shift.left, shift.now().seconds);
    }

    #[test]
    fn a_wrong_thing_costs_time_and_no_points() {
        let mut shift = shift();
        let before = shift.left;
        assert_eq!(shift.put("Stock_wheel"), Put::Wrong);
        assert_eq!((shift.left, shift.score), (before - shift.rules.wrong, 0));
        shift.left = 1.0;
        shift.put("Stock_wheel");
        assert_eq!(shift.left, 0.0);
        shift.pass(0.01);
        assert_eq!(shift.phase, Phase::Between(PAUSE, false));
    }

    #[test]
    fn help_comes_after_a_while_and_the_clock_waits_for_the_first_step() {
        let mut shift = Shift::new(read().unwrap());
        shift.pass(500.0);
        assert_eq!(shift.phase, Phase::Waiting);
        shift.begin();
        let way = |_: &str| Some("7 m".to_string());
        assert!(shift.slip(0, way).lines.iter().all(|l| l.2.is_empty()));
        shift.pass(shift.now().seconds * 0.5);
        assert!(shift.slip(0, way).lines.iter().all(|l| l.2 == "7 m"));
    }
}
