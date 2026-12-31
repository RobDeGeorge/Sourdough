//! A shoal of small silver fish, sand smelt after `reference/small-fish`. Nobody leads them: each keeps
//! its distance from those round it, swims as they swim, and stays with them. All of them drift about a
//! home over the weed. Whoever comes near in the water scares the closest, and the fright runs through
//! the rest. The model is `assets/things/small_fish`; `fish.wesl` bends and lights it.
//!
//! `School` is only the movement and knows nothing of the game: `Water` is what it may ask.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use super::doze::{Doze, Eyes, Since, steps};
use super::origin::{Origin, Shifted};
use super::pseudo_rand;
use super::surf::Surf;
use super::tiles::{Land, Plan, Raw};
use super::water::Sea;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

const MANY: usize = 80;
/// Roughly where the shoals live, x and z: over the open sand off the end of the dock, where they stand out; and in the lagoon of the island.
const HOMES: [Vec2; 2] = [Vec2::new(-1.0, -20.0), Vec2::new(150.0, 140.0)];
/// How far round there a good place is looked for.
const LOOKED: f32 = 20.0;
/// How deep they like it at the middle of the tide, and the least they put up with.
const LIKED: f32 = 1.9;
const SHALLOW: f32 = 0.55;
/// How far their wanderings take them from there.
const ROAM: f32 = 3.0;
/// Further off than this nobody sees them, and they stand still.
const SEEN: f32 = 45.0;
/// Closer than this they are drawn with every fin.
const CLOSE: f32 = 3.0;

/// What a shoal may ask about where it is.
pub(super) trait Water {
    /// The bed and the surface there, if there is water.
    fn at(&self, p: Vec2) -> Option<(f32, f32)>;
    /// Something solid along this way within so many metres: how far, and which way it faces.
    fn ahead(&self, from: Vec3, way: Vec3, most: f32) -> Option<(f32, Vec3)>;
}

#[derive(Clone, Copy)]
struct Fish {
    at: Vec3,
    vel: Vec3,
    facing: Vec3,
    /// 1 in full flight.
    fright: f32,
    /// Beats of the tail so far, how hard it beats, how the body is curled, and how it leans over.
    beat: f32,
    effort: f32,
    curl: f32,
    lean: f32,
    /// Away from something solid, and seconds to keep to that.
    round: Vec3,
    hold: f32,
    /// The same for life: size, how fast, how high in the shoal.
    own: [f32; 3],
}

struct School {
    fish: Vec<Fish>,
    home: Vec2,
    t: f32,
    turn: usize,
}

impl School {
    fn new(home: Vec2, water: &impl Water, seed: u32) -> Option<Self> {
        let (bed, top) = water.at(home)?;
        let middle = home.extend(bed.lerp(top, 0.5)).xzy();
        let fish = (0..MANY as u32)
            .map(|i| {
                let r = |k: u32| pseudo_rand(seed.wrapping_add(i * 11 + k));
                let off = Vec3::new(r(0) - 0.5, (r(1) - 0.5) * 0.35, r(2) - 0.5) * 1.6;
                Fish {
                    at: middle + off,
                    vel: Vec3::X * 0.2,
                    facing: Vec3::X,
                    fright: 0.0,
                    beat: r(3),
                    effort: 0.5,
                    curl: 0.0,
                    lean: 0.0,
                    round: Vec3::ZERO,
                    hold: 0.0,
                    own: [r(4), r(5), r(6)],
                }
            })
            .collect();
        Some(Self { fish, home, t: r_start(seed), turn: 0 })
    }

    /// Where the shoal as a whole is bound: slowly about its home, never twice the same way.
    fn bound(&self) -> Vec2 {
        let t = self.t;
        self.home + Vec2::new((t * 0.061).sin() + 0.5 * (t * 0.137 + 1.0).sin(), (t * 0.047 + 2.0).sin() + 0.5 * (t * 0.113).sin()) * (ROAM / 1.5)
    }

    fn shift(&mut self, by: Vec3) {
        self.home -= by.xz();
        self.fish.iter_mut().for_each(|f| f.at -= by);
    }

    /// `threat` is whoever is in the water, and how fast.
    fn swim(&mut self, water: &impl Water, threat: Option<(Vec3, f32)>, dt: f32) {
        self.t += dt;
        let bound = self.bound();
        self.turn = (self.turn + 1) % 8;
        let before = self.fish.clone();
        for (i, f) in self.fish.iter_mut().enumerate() {
            let (mut apart, mut along, mut heart, mut near) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.0);
            let mut told: f32 = 0.0;
            for (j, o) in before.iter().enumerate() {
                let off = o.at - f.at;
                let far2 = off.length_squared();
                if i == j || far2 > 0.64 {
                    continue;
                }
                let far = far2.sqrt().max(0.01);
                // What is behind is hardly seen.
                let sees = 0.35 + 0.65 * (off.dot(f.facing) / far * 0.5 + 0.5);
                let w = sees * (1.0 - far / 0.8);
                along += o.vel * w;
                heart += o.at * w;
                near += w;
                apart -= off / far * ((0.17 - far) / 0.17).max(0.0);
                if far < 0.45 {
                    told = told.max(o.fright);
                }
            }
            // The fright of those close by jumps over, a little weaker each time.
            f.fright = (f.fright - dt / 1.6).max(0.0).max((told - 0.12).min(f.fright + dt * 9.0));
            let mut want = Vec3::ZERO;
            if near > 0.0 {
                want += (along / near - f.vel) * 1.6 + (heart / near - f.at) * 1.5;
            }
            want += apart * 3.2;
            if let Some((who, fast)) = threat {
                let off = f.at - who;
                // A swimmer who hangs still is let much closer.
                let room = 1.3 + 0.7 * (fast / 1.5).min(1.0);
                let far = off.length().max(0.05);
                if far < room {
                    f.fright = f.fright.max((1.35 * (1.0 - far / room)).min(1.0));
                    // Round the danger rather than straight off: the shoal parts, and closes again behind.
                    let side = off.with_y(0.0).normalize_or(f.facing);
                    let past = f.facing - side * f.facing.dot(side);
                    want += (off / far * 9.0 + past * 3.0) * (1.0 - far / room);
                }
            }
            // Together towards where they are bound; each a little at its own height.
            let to = bound - f.at.xz();
            let pull = ((to.length() - 0.7) / 2.0).clamp(0.0, 1.0) * 0.55;
            want += (to.normalize_or_zero() * pull).extend(0.0).xzy();
            let ahead = f.at + f.vel * 0.7 + f.facing * 0.2;
            match water.at(ahead.xz()).filter(|(bed, top)| top - bed > SHALLOW) {
                Some((bed, top)) => {
                    let room = top - bed;
                    let like = bed + room * (0.42 + 0.22 * f.own[2]);
                    want.y += (like - f.at.y) * 0.5;
                    let margin = (room * 0.3).min(0.30);
                    want.y += (((bed + margin - ahead.y) / margin).max(0.0) - ((ahead.y - top + margin) / margin).max(0.0)) * 5.0;
                }
                // The shore, or beyond what is known.
                None => want += ((self.home - f.at.xz()).normalize_or_zero() * 5.0).extend(0.0).xzy(),
            }
            // They take turns at looking for posts and stones.
            if i % 8 == self.turn {
                let way = f.vel.normalize_or(f.facing);
                if let Some((far, faces)) = water.ahead(f.at, way, 0.5 + f.vel.length() * 0.5) {
                    f.round = (faces + (way - faces * way.dot(faces)) * 0.8).normalize_or(faces) * (1.0 - far).max(0.35);
                    f.hold = 0.35;
                }
            }
            if f.hold > 0.0 {
                f.hold -= dt;
                want += f.round * 6.0;
            }
            // Water carries them on; only a frightened fish turns on the spot.
            let strong = 1.6 + 16.0 * f.fright;
            let cruise = (0.20 + 0.10 * f.own[1]).lerp(1.75 + 0.35 * f.own[1], f.fright);
            let speed = f.vel.length();
            want += f.vel.normalize_or(f.facing) * (cruise - speed) * 2.2;
            let mut vel = f.vel + want.clamp_length_max(strong) * dt;
            vel.y *= 1.0 - 1.5 * dt;
            vel = vel.clamp_length(0.06, 2.2);
            f.vel = vel;
            f.at += vel * dt;
            if let Some((bed, top)) = water.at(f.at.xz()) && top - bed > 0.12 {
                f.at.y = f.at.y.clamp(bed + 0.05, top - 0.05);
            }
            // The nose follows, hardly up or down.
            let old = f.facing;
            let aim = Vec3::new(vel.x, vel.y * 0.6, vel.z).normalize_or(old);
            f.facing = old.lerp(aim, 1.0 - (-dt * (7.0 + 14.0 * f.fright)).exp()).normalize_or(old);
            let turned = old.xz().perp_dot(f.facing.xz()) / dt.max(1e-4);
            let ease = 1.0 - (-dt * 9.0).exp();
            f.curl += ((turned * 0.22).clamp(-1.0, 1.0) - f.curl) * ease;
            // Into the turn, so that a whole flank shows the sky for a moment.
            f.lean += ((turned * 0.30).clamp(-0.95, 0.95) - f.lean) * ease;
            // Small fish beat a few times, then glide.
            let glide = ((self.t * (0.9 + 0.5 * f.own[1]) + f.own[0] * TAU).sin() * 1.6 + 0.9).clamp(0.12, 1.0).max(f.fright);
            f.effort += ((0.45 + 0.5 * speed) * glide - f.effort) * (1.0 - (-dt * 7.0).exp());
            f.beat = (f.beat + dt * (2.2 + 5.5 * speed.min(1.6))).fract();
        }
    }
}

fn r_start(seed: u32) -> f32 {
    pseudo_rand(seed ^ 0x5EA) * 300.0
}

impl Fish {
    fn size(&self) -> f32 {
        1.05 + 0.45 * self.own[0]
    }

    fn placed(&self) -> Transform {
        Transform::from_translation(self.at).looking_to(self.facing, Vec3::Y).with_scale(Vec3::splat(self.size())) * Transform::from_rotation(Quat::from_rotation_z(-self.lean))
    }

    /// All that the shader needs to know of this one. `fish.wesl` takes it apart.
    fn tag(&self) -> u32 {
        let bits = |v: f32, many: u32| (v.clamp(0.0, 1.0) * ((1 << many) - 1) as f32).round() as u32;
        bits(self.beat, 10) | bits(self.effort / 2.0, 6) << 10 | bits(self.curl * 0.5 + 0.5, 8) << 16 | bits(self.own[1], 8) << 24
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct FishMaterial {
    /// The level of the water; how long the fish is; 1 for one that lies on its side.
    #[uniform(0)]
    pub(super) sea: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub(super) skin: Handle<Image>,
    #[texture(3)]
    pub(super) silver: Handle<Image>,
    #[uniform(100)]
    pub(super) air: Air,
}

impl Material for FishMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/fish.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/fish.wesl".into()
    }

    /// After the sea, which would hide them: like the weed they let through as much water as lies over them.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // Fins are seen from both sides. A fish hides its own far flank.
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        Ok(())
    }
}

/// The middle of each shoal, for whoever wants to look at it; after them the larger fish (`fishes.rs`).
#[derive(Resource)]
pub struct Heart(pub Vec<Vec3>);

impl Default for Heart {
    fn default() -> Self {
        Self(vec![Vec3::ZERO; HOMES.len() + super::fishes::GROUPS.len()])
    }
}

pub(super) const SHOALS: usize = HOMES.len();

pub struct ShoalPlugin;

impl Plugin for ShoalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Heart>()
            .add_plugins(crate::ready::PaintPlugin::<FishMaterial>::default())
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Shoals>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, (live, light).chain().run_if(resource_exists::<Shoals>.and_then(resource_exists::<CurrentArea>).and_then(in_state(AppState::Playing)).and_then(awake)));
    }
}

#[derive(Resource)]
struct Shoals {
    /// Close by, then far off.
    shapes: [Handle<Mesh>; 2],
    paint: Handle<FishMaterial>,
    /// A home that turned out too shallow stays empty.
    schools: Vec<Option<School>>,
    /// Which homes have been looked for.
    settled: [bool; HOMES.len()],
    before: Option<Vec3>,
}

/// Which fish of which shoal.
#[derive(Component)]
struct OfShoal(usize, usize);

/// They doze while nobody can see any of them. A place that is still to be found counts as if they were there.
fn awake(shoals: Res<Shoals>, sea: Sea, origin: Res<Origin>, eyes: Eyes, mut doze: Doze) -> bool {
    let level = sea.level().unwrap_or(0.0);
    let near = shoals.schools.iter().zip(HOMES).zip(shoals.settled).any(|((school, rough), settled)| {
        let home = match school {
            Some(school) => school.home,
            None if settled => return false,
            None => rough - origin.patterns(),
        };
        eyes.may_see(home.extend(level - 1.0).xzy(), ROAM + 4.0, SEEN)
    });
    doze.over(near, 0.1)
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>, mut paints: ResMut<Assets<FishMaterial>>) {
    let here = matches!(area.id.as_str(), "twinmoon_cove" | "island_cove");
    if area.def.water_level_y.is_none() || !here || !switches.on("shoal") {
        return;
    }
    let file = "things/small_fish/small_fish.glb";
    let shape = |mesh| assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(file));
    let picture = |n| assets.load(GltfAssetLabel::Texture(n).from_asset(file));
    let paint = paints.add(FishMaterial { sea: Vec4::new(0.0, 0.110, 0.0, 0.0), skin: picture(0), silver: picture(1), air: Air::of(&area) });
    commands.insert_resource(Shoals { shapes: [shape(1), shape(0)], paint, schools: HOMES.iter().map(|_| None).collect(), settled: [false, area.id != "island_cove"], before: None });
}

pub(super) struct Around<'a, 'w, 's> {
    pub(super) level: f32,
    pub(super) middle: f32,
    pub(super) surf: &'a Surf,
    /// Land in tiles knows the bed where the waves of the cove do not reach.
    pub(super) land: Option<(&'a Land, &'a Plan, &'a Assets<Raw>)>,
    pub(super) off: Vec2,
    pub(super) space: &'a SpatialQuery<'w, 's>,
}

impl Around<'_, '_, '_> {
    /// Whether the bed all round a home can be asked for yet.
    pub(super) fn known(&self, home: Vec2) -> bool {
        self.surf.spot(home).is_some()
            || self.land.is_some_and(|(land, plan, raws)| (0..8).all(|i| land.spot(plan, raws, home + Vec2::from_angle(i as f32 * PI / 4.0) * (LOOKED + 4.0)).is_some()))
    }
}

impl Water for Around<'_, '_, '_> {
    fn at(&self, p: Vec2) -> Option<(f32, f32)> {
        let p = p + self.off;
        let in_tiles = || self.land.and_then(|(land, plan, raws)| Some(self.middle - land.spot(plan, raws, p)?.high));
        let deep = self.surf.spot(p).map(|s| s.deep).or_else(in_tiles)?;
        (self.level > self.middle - deep).then_some((self.middle - deep, self.level))
    }

    fn ahead(&self, from: Vec3, way: Vec3, most: f32) -> Option<(f32, Vec3)> {
        let solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
        self.space.cast_ray(from, Dir3::new(way).ok()?, most, true, &solid).map(|hit| (hit.distance, hit.normal))
    }
}

/// The best place near where they ought to live: about as deep as they like it, and deep all round.
fn settle(rough: Vec2, water: &impl Water) -> Option<Vec2> {
    let deep = |p: Vec2| water.at(p).map_or(0.0, |(bed, top)| top - bed);
    let worth = |p: Vec2| {
        let round = (0..8).map(|i| deep(p + Vec2::from_angle(i as f32 * PI / 4.0) * 3.0)).fold(f32::MAX, f32::min);
        (round >= 0.8).then(|| (deep(p) - LIKED).abs() + p.distance(rough) * 0.12)
    };
    (0..400)
        .map(|i| rough + Vec2::from_angle(i as f32 * 2.399_963) * (i as f32).sqrt())
        .filter_map(|p| Some((worth(p)?, p)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

#[allow(clippy::too_many_arguments)]
fn live(
    mut commands: Commands,
    mut shoals: ResMut<Shoals>,
    sea: Sea,
    surf: Res<Surf>,
    (land, plans, raws): (Option<Res<Land>>, Option<Res<Assets<Plan>>>, Option<Res<Assets<Raw>>>),
    origin: Res<Origin>,
    area: Res<CurrentArea>,
    space: SpatialQuery,
    (time, mut slept): (Res<Time>, Local<Since>),
    eye: Single<&Transform, With<PlayerCamera>>,
    mut shifts: MessageReader<Shifted>,
    mut heart: ResMut<Heart>,
    mut fish: Query<(&OfShoal, &mut Transform, &mut MeshTag, &mut Mesh3d, &mut Visibility), Without<PlayerCamera>>,
) {
    let _watch = super::survey::watch("fishes");
    let (Some(level), Some(middle)) = (sea.level(), area.def.water_level_y) else { return };
    let shoals = &mut *shoals;
    let moved: Vec3 = shifts.read().map(|s| s.0).sum();
    shoals.schools.iter_mut().flatten().for_each(|s| s.shift(moved));
    let land = land.as_deref().and_then(|l| Some((l, plans.as_deref()?.get(&l.plan)?, raws.as_deref()?)));
    let water = Around { level, middle, surf: &surf, land, off: origin.patterns(), space: &space };
    // Until the sea bed there has been measured nobody knows where it is deep.
    if let Some(n) = (0..HOMES.len()).find(|n| !shoals.settled[*n] && water.known(HOMES[*n])) {
        shoals.settled[n] = true;
        let at_mean = Around { level: middle, ..water };
        let school = settle(HOMES[n] - water.off, &at_mean).and_then(|home| School::new(home, &water, 77 + n as u32 * 991));
        match &school {
            Some(s) => info!("shoal: {} fish live near {:.1}", s.fish.len(), s.home + water.off),
            None => warn!("shoal: nowhere deep enough near {}", HOMES[n]),
        }
        for (i, f) in school.iter().flat_map(|s| s.fish.iter().enumerate()) {
            // Bent out of its box by the shader, and too small to be worth asking about.
            commands.spawn(((InArea, Layer::Animals), OfShoal(n, i), NotShadowCaster, NoFrustumCulling, Mesh3d(shoals.shapes[1].clone()), MeshMaterial3d(shoals.paint.clone()), MeshTag::new(f.tag()), f.placed(), Visibility::Hidden));
        }
        shoals.schools[n] = school;
        return;
    }
    let who = eye.translation;
    let since = slept.last(&time);
    let (many, dt) = steps(since);
    // Who has just been put here from elsewhere did not swim here.
    let fast = shoals.before.map_or(0.0, |b| (who + moved - b).length() / since.max(1e-3));
    let fast = if fast > 12.0 { 0.0 } else { fast };
    shoals.before = Some(who);
    // Wading counts too: legs are in the water, a metre and a half below the eyes.
    let threat = (who.y < level + 1.5 && water.at(who.xz()).is_some()).then(|| (who.with_y(who.y.min(level - 0.35)), fast));
    for school in shoals.schools.iter_mut().flatten() {
        if school.home.distance(who.xz()) < SEEN + ROAM {
            (0..many).for_each(|_| school.swim(&water, threat, dt));
        }
    }
    for (heart, school) in heart.0.iter_mut().zip(&shoals.schools) {
        let Some(school) = school else { continue };
        *heart = school.fish.iter().map(|f| f.at).sum::<Vec3>() / school.fish.len() as f32;
    }
    for (of, mut at, mut tag, mut shape, mut shown) in &mut fish {
        let Some(Some(school)) = shoals.schools.get(of.0) else { continue };
        let f = &school.fish[of.1];
        let far = f.at.distance(who);
        shown.set_if_neq(if far < SEEN { Visibility::Inherited } else { Visibility::Hidden });
        if far > SEEN {
            continue;
        }
        (*at, tag.value) = (f.placed(), f.tag());
        // A little slack, or one at the edge would flicker between the two.
        let close = shape.0 == shoals.shapes[0];
        let wanted = far < if close { CLOSE + 0.4 } else { CLOSE };
        if wanted != close {
            shape.0 = shoals.shapes[usize::from(!wanted)].clone();
        }
    }
}

fn light(shoals: Res<Shoals>, area: Res<CurrentArea>, now: Option<Res<Now>>, sea: Sea, origin: Res<Origin>, mut paints: ResMut<Assets<FishMaterial>>, mut last: Local<f32>, fresh: Query<(), Added<OfShoal>>) {
    let (Some(now), Some(level)) = (now, sea.level()) else { return };
    if !now.is_changed() && !origin.is_changed() && fresh.is_empty() && (level - *last).abs() < 0.003 {
        return;
    }
    let Some(mut paint) = paints.get_mut(&shoals.paint) else { return };
    *last = level;
    paint.air = Air::at(&area, &now);
    let off = origin.patterns();
    (paint.air.origin.x, paint.air.origin.z) = (off.x, off.y);
    paint.sea.x = level;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bay that slopes off to the west, with one post in it.
    struct Bay;

    const POST: Vec2 = Vec2::new(1.5, -14.0);

    impl Water for Bay {
        fn at(&self, p: Vec2) -> Option<(f32, f32)> {
            let bed = (0.15 * (p.y + 4.0)).clamp(-3.0, 1.0);
            (bed < 0.0).then_some((bed, 0.0))
        }

        fn ahead(&self, from: Vec3, way: Vec3, most: f32) -> Option<(f32, Vec3)> {
            (1..20).map(|i| i as f32 / 20.0 * most).find_map(|s| {
                let off = (from + way * s).xz() - POST;
                (off.length() < 0.15).then(|| (s, off.normalize_or(Vec2::X).extend(0.0).xzy()))
            })
        }
    }

    fn school() -> School {
        School::new(settle(Vec2::new(0.0, -14.0), &Bay).unwrap(), &Bay, 5).unwrap()
    }

    fn heart(s: &School) -> Vec3 {
        s.fish.iter().map(|f| f.at).sum::<Vec3>() / s.fish.len() as f32
    }

    #[test]
    fn they_stay_together_and_in_the_water() {
        let mut s = school();
        for step in 0..60 * 240 {
            s.swim(&Bay, None, 1.0 / 60.0);
            for f in &s.fish {
                let (bed, top) = Bay.at(f.at.xz()).expect("one is on the beach");
                assert!(f.at.is_finite() && f.at.y > bed && f.at.y < top, "{} at step {step}", f.at);
            }
        }
        let middle = heart(&s);
        let mut far: Vec<f32> = s.fish.iter().map(|f| f.at.distance(middle)).collect();
        far.sort_by(f32::total_cmp);
        assert!(far[MANY * 9 / 10] < 1.8, "nine in ten are within {:.2} m", far[MANY * 9 / 10]);
        assert!(far[MANY / 2] > 0.25, "all in one heap: half within {:.2} m", far[MANY / 2]);
    }

    #[test]
    fn they_swim_as_one() {
        let mut s = school();
        let mut same = 0.0;
        for step in 0..60 * 60 {
            s.swim(&Bay, None, 1.0 / 60.0);
            if step > 600 {
                same += (s.fish.iter().map(|f| f.facing).sum::<Vec3>() / MANY as f32).length() / 3000.0;
            }
        }
        assert!(same > 0.6, "they look the same way by {same:.2}");
    }

    #[test]
    fn they_flee_from_a_swimmer_and_calm_down() {
        let mut s = school();
        (0..600).for_each(|_| s.swim(&Bay, None, 1.0 / 60.0));
        let who = heart(&s) + Vec3::X * 0.8;
        let mut most: f32 = 0.0;
        for _ in 0..90 {
            s.swim(&Bay, Some((who, 1.0)), 1.0 / 60.0);
            most = most.max(s.fish.iter().map(|f| f.vel.length()).fold(0.0, f32::max));
        }
        let least = s.fish.iter().map(|f| f.at.distance(who)).fold(f32::MAX, f32::min);
        assert!(least > 0.6, "one is {least:.2} m from the swimmer");
        assert!((1.0..2.3).contains(&most), "they fled at {most:.2} m/s");
        (0..60 * 25).for_each(|_| s.swim(&Bay, None, 1.0 / 60.0));
        assert!(s.fish.iter().all(|f| f.fright < 0.05 && f.vel.length() < 0.8), "still in fright");
        let middle = heart(&s);
        assert!(s.fish.iter().filter(|f| f.at.distance(middle) < 2.5).count() > MANY * 8 / 10, "they did not find each other again");
    }

    #[test]
    fn a_slow_machine_does_not_scatter_them() {
        let mut s = school();
        (0..2400).for_each(|_| s.swim(&Bay, None, 0.05));
        let middle = heart(&s);
        assert!(s.fish.iter().all(|f| f.at.distance(middle) < 6.0 && f.vel.length() < 2.3));
    }

    #[test]
    fn the_tag_holds_what_the_shader_takes_out() {
        let f = Fish { at: Vec3::ZERO, vel: Vec3::X, facing: Vec3::X, fright: 0.0, beat: 0.5, effort: 1.0, curl: -1.0, lean: 0.0, round: Vec3::ZERO, hold: 0.0, own: [0.0, 1.0, 0.0] };
        let tag = f.tag();
        assert!(((tag & 1023) as f32 / 1023.0 - 0.5).abs() < 0.001);
        assert!(((tag >> 10 & 63) as f32 / 63.0 * 2.0 - 1.0).abs() < 0.02);
        assert_eq!((tag >> 16 & 255, tag >> 24), (0, 255));
        // Its nose is at -Z in the file.
        assert!((f.placed().rotation * Vec3::NEG_Z).distance(Vec3::X) < 1e-4);
    }
}
