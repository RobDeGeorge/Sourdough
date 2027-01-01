//! The large animals of the sea, joined to the game: `animals.rs` says what they do, this gives them
//! what they ask about the world, and draws them. So far one seal, `assets/things/sea_beasts/seal.glb`
//! from `models/sea-beasts`.
//!
//! The model is one straight seal without bones. How its spine runs is told to the shader, `spine` in
//! painted.wesl: neck, tail, the wave of swimming, breath and flippers.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use avian3d::prelude::*;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::animals::{Animal, Event, Kind as Beast, Pose, Seen, World as Around};
use super::day::Clock;
use super::lights::SHADOW_ONLY;
use super::origin::{Origin, Shifted};
use super::painted::{Kind, Painted, PaintedLight};
use super::surf::Surf;
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use crate::world::layers::Layer;
use crate::messages::ToUi;
use crate::area::{CurrentArea, InArea};
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// Further off than this nobody makes out a seal, and it stands still.
const SEEN: f32 = 170.0;
/// Closer than this it is drawn with eyes and whiskers.
const CLOSE: f32 = 22.0;
/// From the middle of its body to its belly.
const BELLY: f32 = 0.21;

/// Where a seal lives, x and z: the quiet end of the cove's strand; the flat rock at the island's cape.
fn home(area: &str) -> Option<Vec2> {
    match area {
        "twinmoon_cove" => Some(Vec2::new(-37.0, -27.0)),
        // The level slab at the outer edge of the shelf under the headland: dry at most high waters, deep water beside it.
        "island_cove" => Some(Vec2::new(-203.0, -14.5)),
        _ => None,
    }
}

/// How high the ground is, every half metre, once somebody has asked. By place in the world, not as drawn.
#[derive(Default)]
pub(super) struct Heights(Mutex<HashMap<IVec2, f32>>, Mutex<OpenSea>);

/// Where nothing solid lay when somebody last asked, out at sea and where land has not come yet, and what was taken for the ground
/// there. Not for good, for land may come. Until 1 January that was asked anew each time: four dolphins that nobody saw sent some
/// hundred rays into nothing at each of their steps, up to three milliseconds in one picture.
#[derive(Default)]
struct OpenSea(HashMap<IVec2, (f32, f64)>);

impl OpenSea {
    /// So many seconds it holds, and so many places are kept.
    const HOLDS: f64 = 2.0;
    const MOST: usize = 4096;

    fn at(&self, cell: IVec2, now: f64) -> Option<f32> {
        // A little longer here than there, or all would be asked for again at once.
        let holds = Self::HOLDS * (1.0 + 0.125 * f64::from((cell.x ^ cell.y) & 7));
        self.0.get(&cell).filter(|(_, when)| now - when < holds).map(|(high, _)| *high)
    }

    fn note(&mut self, cell: IVec2, high: f32, now: f64) {
        if self.0.len() >= Self::MOST {
            self.0.clear();
        }
        self.0.insert(cell, (high, now));
    }
}

/// The switch `open_sea`, as it was last read.
static REMEMBERS: AtomicBool = AtomicBool::new(true);

fn now() -> f64 {
    static BEGUN: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
    BEGUN.elapsed().as_secs_f64()
}

const STEP: f32 = 0.5;

pub(super) struct Here<'a, 'w, 's> {
    pub(super) sea: &'a Sea<'w>,
    pub(super) middle: f32,
    pub(super) surf: &'a Surf,
    /// Land in tiles knows the bed where the waves of the cove do not reach.
    pub(super) land: Option<(&'a Land, &'a Plan, &'a Assets<Raw>)>,
    pub(super) off: Vec2,
    pub(super) space: &'a SpatialQuery<'w, 's>,
    pub(super) heights: &'a Heights,
    /// What stands still, without the player: heights are kept for good.
    pub(super) solid: &'a SpatialQueryFilter,
}

impl Here<'_, '_, '_> {
    /// As measured beforehand, by place in the world; `None` where nobody has yet.
    pub(super) fn bed(&self, p: Vec2) -> Option<f32> {
        self.surf.spot(p).map(|s| self.middle - s.deep).or_else(|| self.land.and_then(|(land, plan, raws)| Some(land.spot(plan, raws, p)?.high)))
    }

    fn height(&self, cell: IVec2) -> f32 {
        let mut known = self.heights.0.lock().expect("nobody panics with it in hand");
        if let Some(y) = known.get(&cell) {
            return *y;
        }
        let (remembers, now) = (REMEMBERS.load(Relaxed), now());
        let mut open = self.heights.1.lock().expect("nobody panics with it in hand");
        if remembers && let Some(y) = open.at(cell, now) {
            return y;
        }
        let p = cell.as_vec2() * STEP - self.off;
        let top = self.middle + 14.0;
        match self.space.cast_ray(Vec3::new(p.x, top, p.y), Dir3::NEG_Y, 40.0, true, self.solid) {
            Some(hit) => {
                known.insert(cell, top - hit.distance);
                top - hit.distance
            }
            // Out at sea nothing is solid, nor is land that is far off.
            None => {
                let high = self.bed(p + self.off).unwrap_or(self.middle - 20.0);
                open.note(cell, high, now);
                high
            }
        }
    }
}

impl Around for Here<'_, '_, '_> {
    fn ground(&self, x: f32, z: f32) -> Option<f32> {
        let at = (Vec2::new(x, z) + self.off) / STEP;
        let (cell, f) = (at.floor().as_ivec2(), at.fract_gl());
        let row = |z: i32| {
            let (a, b) = (self.height(cell + IVec2::new(0, z)), self.height(cell + IVec2::new(1, z)));
            a + (b - a) * f.x
        };
        let (a, b) = (row(0), row(1));
        Some(a + (b - a) * f.y)
    }

    fn water(&self, x: f32, z: f32) -> Option<f32> {
        self.sea.surface(Vec3::new(x, 0.0, z))
    }

    fn gap(&self, p: Vec3) -> f32 {
        self.space.project_point(p, true, self.solid).map_or(30.0, |on| on.point.distance(p))
    }
}

#[derive(Resource)]
struct Beasts {
    seal: Animal,
    /// Skin, eyes, whiskers.
    paints: [Handle<Painted>; 3],
    heights: Heights,
    before: Option<Vec3>,
    /// 1 where it lies on land, and where it hangs upright in the water to look about.
    lies: f32,
    hangs: f32,
    /// How far the rock under it leans up ahead, and how high it is there against its middle.
    lie: Vec2,
}

/// Where the seal is, for whoever wants to look at it.
#[derive(Resource, Default)]
pub struct SealAt(pub Vec3);

#[derive(Component)]
struct Seal;

#[derive(Component, PartialEq, Clone, Copy)]
enum Shape {
    Near,
    Far,
    /// Throws the shadow while it lies on land, unseen itself.
    Shade,
}

pub struct BeastsPlugin;

impl Plugin for BeastsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SealAt>()
            .add_systems(Update, (|switches: Res<Switches>| REMEMBERS.store(switches.on("open_sea"), Relaxed)).run_if(resource_exists_and_changed::<Switches>))
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Beasts>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, live.run_if(resource_exists::<Beasts>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing))));
    }
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, origin: Res<Origin>, assets: Res<AssetServer>, mut paints: ResMut<Assets<Painted>>) {
    let (Some(home), Some(middle)) = (home(&area.id), area.def.water_level_y) else { return };
    if !switches.on("seal") {
        return;
    }
    let file = "things/sea_beasts/seal.glb";
    let shape = |mesh, primitive| Mesh3d(assets.load(GltfAssetLabel::Primitive { mesh, primitive }.from_asset(file)));
    // Wet skin, eyes, whiskers.
    let paints = [0.42, 0.08, 0.8].map(|rough| {
        let base = StandardMaterial { perceptual_roughness: rough, fog_enabled: false, double_sided: true, cull_mode: None, ..default() };
        let mut extension = PaintedLight::new(&area, Kind::Plain);
        extension.bends();
        paints.add(Painted { base, extension })
    });
    commands.spawn(((InArea, Layer::Animals), Seal, Transform::default(), Visibility::Hidden)).with_children(|seal| {
        // The shader bends it out of its box.
        for (n, paint) in paints.iter().enumerate() {
            seal.spawn((Shape::Near, shape(0, n), MeshMaterial3d(paint.clone()), NotShadowCaster, NoFrustumCulling));
        }
        seal.spawn((Shape::Far, shape(1, 0), MeshMaterial3d(paints[0].clone()), NotShadowCaster, NoFrustumCulling));
        seal.spawn((Shape::Shade, shape(3, 0), MeshMaterial3d(paints[0].clone()), SHADOW_ONLY));
    });
    let at = (home - origin.patterns()).extend(middle).xzy();
    commands.insert_resource(Beasts { seal: Animal::new(Beast::Seal, at, 35), paints, heights: Heights::default(), before: None, lies: 0.0, hangs: 0.0, lie: Vec2::ZERO });
}

/// Where the straight model goes, and how its spine runs: three times four numbers for `spine` in painted.wesl.
fn posed(pose: &Pose, lies: f32, hangs: f32, water: f32, (tilt, rise): (f32, f32)) -> (Transform, [Vec4; 3]) {
    let turn = pose.turn * Quat::from_rotation_y(std::f32::consts::PI);
    // A seal that looks about hangs in the water like a bottle, nose and eyes over it.
    let up = 0.95 * hangs;
    let mut at = pose.at + Vec3::Y * (BELLY + rise) * lies;
    at.y += (water + 0.06 - 0.80 * up.sin() - at.y) * hangs;
    let [left, right, scull, lift, look, breath] = pose.parts;
    // Lying down its thin end sinks to the rock as well; only the head is held up. The head stays level when it hangs.
    let neck = lift + (0.16 - tilt * 0.6) * lies - up * 0.95;
    let spine = [Vec4::new(neck, look, -0.17 * lies, breath), Vec4::from(pose.bend), Vec4::new(left, right, scull, 0.0)];
    (Transform::from_translation(at).with_rotation(turn * Quat::from_rotation_x(up + tilt * lies)), spine)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn live(
    mut beasts: ResMut<Beasts>,
    sea: Sea,
    surf: Res<Surf>,
    (land, plans, raws): (Option<Res<Land>>, Option<Res<Assets<Plan>>>, Option<Res<Assets<Raw>>>),
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    (time, clock): (Res<Time>, Res<Clock>),
    (eye, body): (Single<&Transform, With<PlayerCamera>>, Query<Entity, With<Player>>),
    mut shifts: MessageReader<Shifted>,
    (mut splashes, mut ui): (MessageWriter<crate::world::Splash>, MessageWriter<ToUi>),
    mut known: ResMut<SealAt>,
    mut paints: ResMut<Assets<Painted>>,
    whole: Single<(&mut Transform, &mut Visibility), (With<Seal>, Without<PlayerCamera>, Without<Shape>)>,
    mut shapes: Query<(&Shape, &mut Visibility), Without<Seal>>,
) {
    let Some(middle) = area.def.water_level_y else { return };
    let beasts = &mut *beasts;
    let moved: Vec3 = shifts.read().map(|s| s.0).sum();
    beasts.seal.shift(moved);
    let (who, dt) = (eye.translation, time.delta_secs().min(0.05));
    let speed = beasts.before.map_or(Vec3::ZERO, |b| (who + moved - b) / dt.max(1e-3));
    let speed = if speed.length() > 30.0 { Vec3::ZERO } else { speed };
    beasts.before = Some(who);
    let (mut whole, mut shown) = whole.into_inner();
    let far = beasts.seal.pose().at.distance(who);
    // Until the sea bed has been measured nobody knows where the water is.
    let land = land.as_deref().and_then(|l| Some((l, plans.as_deref()?.get(&l.plan)?, raws.as_deref()?)));
    let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT).with_excluded_entities(body.iter());
    let here = Here { solid: &solid, sea: &sea, middle, surf: &surf, land, off: origin.patterns(), space: &space, heights: &beasts.heights };
    if far > SEEN || dt <= 0.0 || here.bed(beasts.seal.home().xz() + here.off).is_none() {
        shown.set_if_neq(if far > SEEN { Visibility::Hidden } else { *shown });
        return;
    }
    let level = sea.level().unwrap_or(middle);
    let deep = here.bed(who.xz() + here.off).is_some_and(|bed| level - bed > 0.9);
    let seen = Seen {
        player: who,
        speed,
        swimming: deep && who.y < level + 0.6,
        hour: clock.hour,
        day: clock.day.max(0) as u32,
        low_tide: (0.5 - sea.tide.height / 0.9).clamp(0.0, 1.0),
        ..default()
    };
    for event in beasts.seal.step(&here, &seen, dt) {
        match event {
            Event::Splash { at, strength } => _ = splashes.write(crate::world::Splash { at, strength }),
            Event::Breath { at } => {
                let (gain, way) = super::hearing::heard(&eye, at, 7e+00);
                ui.write(ToUi::Sound { what: "snort", gain: gain * 0.4, way });
            }
            _ => {}
        }
    }
    let pose = beasts.seal.pose();
    let (ground, water) = (here.ground(pose.at.x, pose.at.z).unwrap_or(middle), here.water(pose.at.x, pose.at.z).unwrap_or(level));
    let ashore = ground > water - 0.25 && pose.at.y < ground + 0.35;
    // Its head is out and it looks at something: `parts[3]` is how far the head is lifted.
    let looks = !ashore && !pose.under && pose.parts[3] > 0.3 && water - ground > 1.0;
    let ease = 1.0 - (-dt * 2.2).exp();
    beasts.lies += (f32::from(ashore) - beasts.lies) * ease;
    beasts.hangs += (f32::from(looks) - beasts.hangs) * ease;
    // It lies along the rock, not level over it.
    let ahead = (pose.turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z) * 0.55;
    let rock = |way: Vec3| here.ground(pose.at.x + way.x, pose.at.z + way.z).unwrap_or(ground);
    let (front, back) = (rock(ahead), rock(-ahead));
    let wanted = if ashore { Vec2::new(((front - back) / 1.1).atan().clamp(-0.4, 0.4), ((front + back) * 0.5 - ground).clamp(-0.10, 0.15)) } else { Vec2::ZERO };
    let lie = beasts.lie.lerp(wanted, ease);
    beasts.lie = lie;
    let (at, spine) = posed(&pose, beasts.lies, beasts.hangs, water, lie.into());
    (*whole, known.0) = (at, at.translation);
    shown.set_if_neq(if pose.visible { Visibility::Inherited } else { Visibility::Hidden });
    for (shape, mut shown) in &mut shapes {
        let see = match shape {
            Shape::Near => far < CLOSE,
            Shape::Far => far >= CLOSE,
            Shape::Shade => ashore,
        };
        shown.set_if_neq(if see { Visibility::Inherited } else { Visibility::Hidden });
    }
    for paint in &beasts.paints[..if far < CLOSE { 3 } else { 1 }] {
        if let Some(mut paint) = paints.get_mut(paint) {
            paint.extension.spine(spine);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(at: Vec3) -> Pose {
        Pose { at, turn: Quat::IDENTITY, bend: [0.0; 4], parts: [0.0, 0.0, 0.0, 0.5, 0.0, 0.0], glow: 0.0, under: false, visible: true }
    }

    /// Land that comes later is found: what was noted over open sea is forgotten after a while, and never grows without end.
    #[test]
    fn open_sea_is_remembered_for_a_while_only() {
        let mut open = OpenSea::default();
        let cell = IVec2::new(-60, 40);
        assert_eq!(open.at(cell, 10.0), None);
        open.note(cell, -9.5, 10.0);
        assert_eq!(open.at(cell, 11.9), Some(-9.5));
        assert_eq!(open.at(cell, 14.1), None);
        for x in 0..10_000 {
            open.note(IVec2::new(x, 0), 0.0, 20.0);
        }
        assert!(open.0.len() <= OpenSea::MOST);
    }

    #[test]
    fn it_looks_where_it_goes_and_hangs_with_its_head_out() {
        // Ahead is +Z for `animals.rs`, and the model's nose is at -Z.
        let (at, _) = posed(&pose(Vec3::ZERO), 0.0, 0.0, 0.0, (0.0, 0.0));
        assert!((at.transform_point(Vec3::NEG_Z) - Vec3::Z).length() < 1e-4);
        let (at, _) = posed(&pose(Vec3::new(0.0, -0.3, 0.0)), 0.0, 1.0, 0.0, (0.0, 0.0));
        let eyes = at.transform_point(Vec3::new(0.0, 0.05, -0.86));
        assert!((0.0..0.25).contains(&eyes.y), "its eyes are at {:.2}", eyes.y);
        assert!(at.transform_point(Vec3::Z).y < -1.0, "its tail hangs down");
    }

    #[test]
    fn on_land_its_belly_is_on_the_ground() {
        let (at, _) = posed(&pose(Vec3::Y), 1.0, 0.0, 0.0, (0.0, 0.0));
        assert!((at.transform_point(Vec3::NEG_Y * BELLY).y - 1.0).abs() < 1e-4);
        // Where the rock rises ahead of it, so does its nose.
        let (at, _) = posed(&pose(Vec3::Y), 1.0, 0.0, 0.0, (0.2, 0.0));
        assert!(at.transform_point(Vec3::NEG_Z).y > at.transform_point(Vec3::Z).y + 0.3);
    }
}
