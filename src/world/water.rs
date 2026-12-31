//! The sea. Its surface comes with the scene, as meshes whose material is
//! named "Sea"; this gives them their look.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::camera::MipBias;
use bevy::render::render_resource::{AsBindGroup, PipelineCache, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::ShaderRef;
use bevy::world_serialization::WorldInstanceReady;

use super::air::Air;
use super::brook::{Body, BrookMaterial, Ponds};
use super::geometry::AreaRoot;
use super::origin::{Origin, Shifted};
use super::painted::{LandPaint, Painted};
use super::ripples::{Pool, RINGS};
use super::see_through::Portals;
use super::surf::{Surf, Water};
use super::tide::Tide;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, InArea};
use crate::graphics::{Graphics, Much};
use crate::player::{CameraSystems, PlayerCamera};
use crate::state::AppState;

/// Matches `Ocean` in assets/shaders/ocean.wesl.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Ocean {
    deep: Vec4,
    shallow: Vec4,
    /// The colour, then how high the tide stands.
    foam: Vec4,
    /// Towards the moon that is not lighting the world, and how bright it is; below 0 it is lightning, for as long as that lasts.
    other: Vec4,
    /// The ship's lamp: where, and how strong; which way, and how wide; its colour.
    beam: Vec4,
    beam_way: Vec4,
    beam_color: Vec4,
}

/// How much a sheet of water works out: the line "Water" on the page "graphics". Each step is a program of its own for the
/// card, and the usual one says nothing to its shader, so that it stays word for word what it was.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Detail(pub Much);

impl Detail {
    pub fn tell(self, descriptor: &mut RenderPipelineDescriptor) {
        if self.0 == Much::Less
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("LESS".into());
        }
    }
}

impl From<&OceanMaterial> for Detail {
    fn from(sea: &OceanMaterial) -> Self {
        Self(sea.much)
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Detail)]
pub struct OceanMaterial {
    #[uniform(0)]
    ocean: Ocean,
    /// Where the simulated water is, and the slopes of its surface.
    #[uniform(1)]
    pool: Vec4,
    #[texture(2)]
    #[sampler(3)]
    slopes: Option<Handle<Image>>,
    /// `Pool::rings`.
    #[uniform(4)]
    rings: [Vec4; RINGS],
    #[uniform(100)]
    pub air: Air,
    pub much: Much,
}

impl OceanMaterial {
    #[cfg(test)]
    fn for_tests(area: &CurrentArea) -> Self {
        let ocean = Ocean { deep: Vec4::ZERO, shallow: Vec4::ZERO, foam: Vec4::ZERO, other: Vec4::Y, beam: Vec4::ZERO, beam_way: Vec4::ZERO, beam_color: Vec4::ZERO };
        Self { ocean, pool: Vec4::ZERO, slopes: None, rings: [Vec4::ZERO; RINGS], air: Air::of(area), much: Much::Usual }
    }

    /// The moon that is not lighting the world makes a road too.
    pub fn set_other(&mut self, moon: Vec4) {
        self.ocean.other = moon;
    }

    /// Lightning that way, 0 to 1. It has the other moon's place for that moment: `set_other` gives it back.
    pub fn set_flash(&mut self, way: Vec3, bright: f32) {
        self.ocean.other = way.extend(-bright);
    }

    /// The ship's lamp on the water; all zero when it is out.
    pub fn beam(&self) -> [Vec4; 3] {
        [self.ocean.beam, self.ocean.beam_way, self.ocean.beam_color]
    }

    pub fn set_beam(&mut self, [at, way, color]: [Vec4; 3]) {
        (self.ocean.beam, self.ocean.beam_way, self.ocean.beam_color) = (at, way, color);
    }
}

impl Material for OceanMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/ocean.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/ocean.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Its underside is seen from under water.
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        // The ripples shine by their slope, so the noise under them may not jump where its cells meet: it drew
        // straight dashes on the water (the owner's note 39). `corner` in air.wesl.
        descriptor.vertex.shader_defs.push("LARGE".into());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("LARGE".into());
        }
        key.bind_group_data.tell(descriptor);
        Ok(())
    }

    /// Draw the sea before anything else you can see through. It is one huge
    /// mesh, so sorting by distance would put it over flames and glass.
    fn depth_bias(&self) -> f32 {
        -10_000.0
    }
}

/// What water is where, and how high it stands: the sea with its tide and waves, ponds, pools and streams. Whoever wades,
/// swims, floats, splashes or looks from under water asks here, so that all of it is water in the same way.
/// More of it, such as a pool in a cave, goes into `Ponds`. The twin of `swell` in ocean.wesl.
#[derive(SystemParam)]
pub struct Sea<'w> {
    area: Res<'w, CurrentArea>,
    pub tide: Res<'w, Tide>,
    time: Res<'w, Time<Virtual>>,
    surf: Res<'w, Surf>,
    origin: Res<'w, Origin>,
    ponds: Res<'w, Ponds>,
}

impl Sea<'_> {
    pub fn level(&self) -> Option<f32> {
        self.tide.level(&self.area)
    }

    fn on_land(&self, p: Vec3) -> Vec3 {
        let middle = self.origin.here(IVec2::ZERO);
        p - Vec3::new(middle.x, 0.0, middle.y)
    }

    /// Which water there is at a place, and how high it stands without its waves.
    pub fn here(&self, p: Vec3) -> Option<(Body, f32)> {
        let sea = self.level();
        // The tide comes up into the mouth of a stream.
        let fresh = self.ponds.here(self.on_land(p)).filter(|(_, level)| sea.is_none_or(|sea| *level > sea));
        fresh.or(sea.map(|sea| (Body::Sea, sea)))
    }

    /// The water that rings can spread on round a place: the one that is there, else still water close by, else the sea.
    pub fn around(&self, p: Vec3) -> Option<(Body, f32)> {
        let sea = self.level().map(|sea| (Body::Sea, sea));
        let near = self.ponds.near(self.on_land(p), RINGS_BESIDE);
        let here = self.ponds.here(self.on_land(p));
        // Whoever has the feet in the sea at the mouth of a stream is in the sea.
        if let (None, Some(sea)) = (here, sea)
            && sea.1 > p.y - 0.9
        {
            return Some(sea);
        }
        let nearer = |a: (Body, f32), b: (Body, f32)| if (a.1 - p.y).abs() <= (b.1 - p.y).abs() { a } else { b };
        match (here, near, sea) {
            (Some(fresh), ..) => Some(fresh),
            (_, Some(near), Some(sea)) => Some(nearer(near, sea)),
            (_, near, sea) => near.or(sea),
        }
    }

    /// Which way the water goes at a place and how fast, in metres a second: streams and their falls. The sea stays where it is.
    pub fn flow(&self, p: Vec3) -> Vec3 {
        self.ponds.flow(self.on_land(p))
    }

    /// The next crest at a place on the shore: in how many seconds, and how big, 1 on an open shore.
    pub fn next_crest(&self, p: Vec3) -> (f32, f32) {
        self.surf.next(p.xz() + self.origin.patterns(), self.time.elapsed_secs_wrapped())
    }

    /// Height of the water at a place, waves and all, or `None` where there is none.
    pub fn surface(&self, p: Vec3) -> Option<f32> {
        if let Some((body, level)) = self.here(p)
            && body != Body::Sea
        {
            return Some(level);
        }
        let level = self.level()?;
        let (at, t) = (p.xz() + self.origin.patterns(), self.time.elapsed_secs_wrapped());
        let deep = self.surf.spot(at).map_or(4.0, |s| s.deep + self.tide.height);
        let k = (deep / 4.0).clamp(0.0, 1.0);
        Some(level + swell(at, t) * SWELL * (1.0 + 2.0 * super::wind::gale()) * k * k * (3.0 - 2.0 * k) - 0.01 + self.surf.lift(at, self.tide.height, t))
    }
}

/// So far from a pond its water is made ready: half the square that `ripples.rs` works out.
const RINGS_BESIDE: f32 = 12.8;
/// Matches the vertex shader.
const SWELL: f32 = 0.08;

fn swell(p: Vec2, t: f32) -> f32 {
    (p.y * 0.21 + t * 0.55 + p.x * 0.05).sin() * 0.5
        + (p.x * 0.13 - p.y * 0.11 + t * 0.41).sin() * 0.3
        + (p.x * 0.33 + p.y * 0.27 + t * 0.8).sin() * 0.2
}

/// The sea of this area, for whoever makes more of it later: `tiles.rs`.
#[derive(Resource)]
pub struct SeaPaint(pub Handle<OceanMaterial>);

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Surf>().add_plugins(crate::ready::PaintPlugin::<OceanMaterial>::default()).add_observer(pour_sea).add_systems(Update, (stir.after(CameraSystems), rise, choose))
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<SeaPaint>())
            .add_systems(Update, wet_eye.after(CameraSystems).run_if(in_state(AppState::Playing)));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, (|cache: Res<PipelineCache>| UNMADE.store(cache.waiting_pipelines().count(), Relaxed)).in_set(RenderSystems::Cleanup));
        }
    }
}

/// Tell every shader at once how far the eye is under water: `eye_under` in air.wesl. The camera
/// has no slot for a word of ours, but it has one for how sharp textures are, which nothing here
/// uses. A ten-thousandth of a step in that is not to be seen.
fn wet_eye(mut commands: Commands, sea: Sea, eye: Single<(Entity, &Transform), With<PlayerCamera>>) {
    let (camera, at) = *eye;
    let under = sea.surface(at.translation).map_or(-1.0, |level| level - at.translation.y);
    commands.entity(camera).insert(so_deep(under));
}

/// What a camera carries to say how many metres it is under water; above it, less than nothing. One that says nothing is
/// taken for an eye right at the surface, and sees all below the horizon in the colour of the sea.
pub fn so_deep(under: f32) -> MipBias {
    MipBias(under.clamp(-10.0, 60.0) / 10_000.0)
}

/// So many metres off, for an eye that sees 60 degrees, nothing is left of a ring: `ring_wave` in sea_life.wesl leaves out
/// what is finer than the picture, and of the rest the steepest slope of the hardest splash is a twentieth of a degree.
const RINGS_SEEN: f32 = 300.0;
/// More than the edge of the picture, for whoever turns: the sine of it.
const ASIDE: f32 = 0.35;

/// Whether an eye at `from` that looks along `way` can make out something at `place` that goes `round` it so far. `half` is the tangent
/// of half the angle it sees upwards, `aspect` how many times as wide the picture is.
fn makes_out(from: Vec3, way: Vec3, half: f32, aspect: f32, place: Vec3, round: f32) -> bool {
    let to = place - from;
    let away = to.length() - round;
    if away < 25.0 {
        return true;
    }
    // A scope brings it nearer.
    if away * half / 0.577 > RINGS_SEEN {
        return false;
    }
    let corner = (half * aspect.max(1.0).hypot(1.0)).atan() + ASIDE.asin() + (round / to.length()).min(1.0).asin();
    corner >= std::f32::consts::PI || to.normalize().dot(way) > corner.cos()
}

/// Hand the simulated water to the shader, and to the sea bed, where its waves
/// gather the light. Touching the material is also what
/// makes it notice the new picture, and has all of them made ready anew: so not for rings that nobody can see.
#[allow(clippy::too_many_arguments)]
fn stir(
    pool: Option<Res<Pool>>,
    mut seas: ResMut<Assets<OceanMaterial>>,
    mut brooks: ResMut<Assets<BrookMaterial>>,
    land: Option<Res<LandPaint>>,
    mut painted: ResMut<Assets<Painted>>,
    mut was: Local<bool>,
    // Portals and mirrors have eyes of their own.
    eyes: Query<(&Camera, &GlobalTransform, &Projection), With<Camera3d>>,
    portals: Option<Res<Portals>>,
    mut shifts: MessageReader<Shifted>,
) {
    // The rings have moved along with the world, and the eyes are told where they are only after this: for this picture nobody
    // knows who sees what. And the eye behind a portal is opened after this too.
    let all = shifts.read().count() > 0 || portals.is_some_and(|p| p.0.iter().all(Option::is_some));
    let Some(pool) = pool else { return };
    if !pool.stirring && !*was {
        return;
    }
    let rings = pool.rings(|place, round| {
        all || eyes.iter().filter(|(camera, ..)| camera.is_active).any(|(_, at, how)| match how {
            Projection::Perspective(p) => makes_out(at.translation(), *at.forward(), (p.fov * 0.5).tan(), p.aspect_ratio, place, round),
            _ => true,
        })
    });
    let seen = pool.moves() || rings[0].w > 0.0;
    if !seen && !*was {
        return;
    }
    *was = seen;
    // Only the water that is stirred shows it; the sea may lie under the same place, far below a pond.
    let (salt, fresh) = if pool.body == Body::Sea { (pool.place(seen), Vec4::ZERO) } else { (Vec4::ZERO, pool.place(seen)) };
    for (_, brook) in brooks.iter_mut() {
        brook.pool = fresh;
        brook.slopes = Some(pool.slopes.clone());
        brook.rings = rings;
    }
    for (_, sea) in seas.iter_mut() {
        sea.pool = salt;
        sea.slopes = Some(pool.slopes.clone());
        sea.rings = rings;
    }
    // The ground of the scene, and that of the tiles.
    for ground in land.iter().flat_map(|l| &l.0) {
        if let Some(mut bed) = painted.get_mut(ground) {
            bed.extension.surface.pool = salt;
            bed.extension.surface.rings = rings;
            bed.extension.ripples = Some(pool.slopes.clone());
        }
    }
}

/// Programs the card is still being taught.
static UNMADE: AtomicUsize = AtomicUsize::new(0);

/// Water of the step that was chosen, far below the world where nobody sees it: so the card learns its programs while the water
/// of before is still there. Without that the sea was gone for a second, and one looked at its bed.
#[derive(Component)]
struct Rehearsal;

/// So many pictures until what is new has been asked for, and as many with nothing left to learn.
const SETTLES: u32 = 6;
/// Then it changes all the same, in seconds.
const PATIENCE: f32 = 15.0;

type Sheets<'w, 's, M> = Query<'w, 's, (&'static Mesh3d, &'static MeshMaterial3d<M>), Without<Rehearsal>>;

/// The step that was chosen, for the water that is there and for what is poured later. A water is touched only when it changes.
#[allow(clippy::too_many_arguments)]
fn choose(
    mut commands: Commands,
    graphics: Option<Res<Graphics>>,
    state: Option<Res<State<AppState>>>,
    time: Res<Time<Real>>,
    (mut seas, mut brooks): (ResMut<Assets<OceanMaterial>>, ResMut<Assets<BrookMaterial>>),
    (sheets, fresh): (Sheets<OceanMaterial>, Sheets<BrookMaterial>),
    rehearsed: Query<Entity, With<Rehearsal>>,
    mut under_way: Local<Option<(Much, f32, u32, u32)>>,
) {
    let much = graphics.map_or(Much::Usual, |g| g.water());
    let old_seas: Vec<_> = sheets.iter().filter(|(_, m)| seas.get(&m.0).is_some_and(|sea| sea.much != much)).map(|(mesh, m)| (mesh.clone(), m.0.clone())).collect();
    let old_brooks: Vec<_> = fresh.iter().filter(|(_, m)| brooks.get(&m.0).is_some_and(|brook| brook.much != much)).map(|(mesh, m)| (mesh.clone(), m.0.clone())).collect();
    let seen = state.is_some_and(|state| *state.get() == AppState::Playing) && !(old_seas.is_empty() && old_brooks.is_empty());
    if seen {
        // Chosen anew, or another step before the last was there.
        if under_way.is_none_or(|(to, ..)| to != much) {
            rehearsed.iter().for_each(|e| commands.entity(e).despawn());
            let below = || (Transform::from_xyz(0.0, -9_000.0, 0.0), Rehearsal, (InArea, Layer::Water), NotShadowCaster, NoFrustumCulling);
            if let Some(sea) = old_seas.first().and_then(|(_, sea)| seas.get(sea)).cloned() {
                let sea = seas.add(OceanMaterial { much, ..sea });
                old_seas.into_iter().for_each(|(mesh, _)| _ = commands.spawn((mesh, MeshMaterial3d(sea.clone()), below())));
            }
            if let Some(brook) = old_brooks.first().and_then(|(_, brook)| brooks.get(brook)).cloned() {
                let brook = brooks.add(BrookMaterial { much, ..brook });
                old_brooks.into_iter().for_each(|(mesh, _)| _ = commands.spawn((mesh, MeshMaterial3d(brook.clone()), below())));
            }
            *under_way = Some((much, time.elapsed_secs(), 0, 0));
            return;
        }
        if let Some((_, since, pictures, quiet)) = under_way.as_mut() {
            *pictures += 1;
            *quiet = if *pictures > SETTLES && UNMADE.load(Relaxed) == 0 { *quiet + 1 } else { 0 };
            if *quiet < SETTLES && time.elapsed_secs() - *since < PATIENCE {
                return;
            }
        }
    }
    if under_way.take().is_some() {
        rehearsed.iter().for_each(|e| commands.entity(e).despawn());
    }
    let stale: Vec<_> = seas.iter().filter(|(_, sea)| sea.much != much).map(|(id, _)| id).collect();
    for id in stale {
        if let Some(mut sea) = seas.get_mut(id) {
            sea.much = much;
        }
    }
    let stale: Vec<_> = brooks.iter().filter(|(_, brook)| brook.much != much).map(|(id, _)| id).collect();
    for id in stale {
        if let Some(mut brook) = brooks.get_mut(id) {
            brook.much = much;
        }
    }
}

/// Tell the sea how high to stand, when it has moved by a hair or more.
fn rise(tide: Res<Tide>, mut seas: ResMut<Assets<OceanMaterial>>) {
    let stale: Vec<_> = seas.iter().filter(|(_, sea)| (sea.ocean.foam.w - tide.height).abs() > 0.0008).map(|(id, _)| id).collect();
    for id in stale {
        if let Some(mut sea) = seas.get_mut(id) {
            sea.ocean.foam.w = tide.height;
        }
    }
}

fn pour_sea(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    roots: Query<(), With<AreaRoot>>,
    children: Query<&Children>,
    names: Query<&GltfMaterialName>,
    parts: Query<&Mesh3d>,
    objects: Query<&Name>,
    parents: Query<&ChildOf>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surf: ResMut<Surf>,
    mut materials: ResMut<Assets<OceanMaterial>>,
    area: Res<CurrentArea>,
) {
    // A creature whose model comes later is a scene too. It poured a second sea, which stood at dusk, and wiped out where
    // the waves are: boats and swimmers then rode others than were drawn.
    if !roots.contains(ready.entity) {
        return;
    }
    let look = &area.def.look;
    let c = |v: [f32; 3]| Vec3::from(v).extend(1.0);
    let sea = materials.add(OceanMaterial {
        ocean: Ocean {
            deep: c(look.deep_water),
            shallow: c(look.shallow_water),
            foam: Vec3::from(look.foam).extend(0.0),
            other: Vec4::Y,
            beam: Vec4::ZERO,
            beam_way: Vec4::ZERO,
            beam_color: Vec4::ZERO,
        },
        pool: Vec4::ZERO,
        slopes: None, rings: [Vec4::ZERO; RINGS],
        air: Air::of(&area),
        much: Much::Usual,
    });
    commands.insert_resource(SeaPaint(sea.clone()));
    // The far sea is another object, coarser: the waves there go straight on.
    let water: Vec<_> = children.iter_descendants(ready.entity).filter(|p| names.get(*p).is_ok_and(|n| n.0 == "Sea")).collect();
    let near = |part: Entity| parents.get(part).ok().and_then(|p| objects.get(p.parent()).ok()).is_some_and(|n| n.as_str() == "Sea");
    *surf = water
        .iter()
        .find(|p| near(**p))
        .and_then(|p| parts.get(*p).ok())
        .and_then(|m| meshes.get(&m.0))
        .and_then(Surf::survey)
        .unwrap_or_default();
    for part in water {
        if let Some(mut mesh) = parts.get(part).ok().and_then(|m| meshes.get_mut(&m.0)) {
            surf.teach(&mut mesh, if near(part) { Water::Near } else { Water::Far }, Vec2::ZERO);
        }
        {
            commands
                .entity(part)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((MeshMaterial3d(sea.clone()), NotShadowCaster));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_are_made_out_near_by_and_where_somebody_looks() {
        let half = 30.0f32.to_radians().tan();
        let sees = |way: Vec3, half: f32, at: Vec3| makes_out(Vec3::Y * 10.0, way.normalize(), half, 16.0 / 9.0, at, 8.0);
        let ahead = Vec3::NEG_Z;
        // Close by also behind one's back; further off only in the picture and somewhat beside it.
        assert!(sees(ahead, half, Vec3::new(0.0, 0.0, 20.0)) && sees(ahead, half, Vec3::new(40.0, 0.0, -100.0)));
        assert!(sees(ahead, half, Vec3::new(130.0, 0.0, -100.0)), "just past the edge, for whoever turns");
        assert!(!sees(ahead, half, Vec3::new(0.0, 0.0, 100.0)) && !sees(ahead, half, Vec3::new(200.0, 0.0, 10.0)));
        // Too far for the eye, but not for a scope.
        let far = Vec3::new(0.0, 0.0, -500.0);
        assert!(!sees(ahead, half, far) && sees(ahead, half / 6.0, far));
        assert!(sees(Vec3::new(0.0, -1.0, 0.01), half, Vec3::new(4.0, 0.0, 6.0)));
    }

    #[test]
    fn the_water_of_before_stays_until_the_new_one_can_be_drawn() {
        let mut app = scenes::app();
        let mut graphics = Graphics::default();
        app.add_plugins(bevy::state::app::StatesPlugin).insert_state(AppState::Playing);
        app.init_asset::<OceanMaterial>().init_asset::<BrookMaterial>().insert_resource(graphics).add_systems(Update, choose);
        let sea = OceanMaterial::for_tests(app.world().resource::<CurrentArea>());
        let sea = app.world_mut().resource_mut::<Assets<OceanMaterial>>().add(sea);
        app.world_mut().spawn((Mesh3d::default(), MeshMaterial3d(sea.clone())));
        app.update();
        graphics.name(crate::graphics::What::Water, "simple");
        app.insert_resource(graphics);
        let step = |app: &App| app.world().resource::<Assets<OceanMaterial>>().get(&sea).unwrap().much;
        let below = |app: &mut App| app.world_mut().query::<&Rehearsal>().iter(app.world()).count();
        UNMADE.store(2, Relaxed);
        for _ in 0..40 {
            app.update();
            assert_eq!((step(&app), below(&mut app)), (Much::Usual, 1));
        }
        UNMADE.store(0, Relaxed);
        for _ in 0..=SETTLES {
            app.update();
        }
        assert_eq!((step(&app), below(&mut app)), (Much::Less, 0));
        // Back again before it has come: nothing is left lying below.
        graphics.name(crate::graphics::What::Water, "normal");
        app.insert_resource(graphics);
        app.update();
        graphics.name(crate::graphics::What::Water, "simple");
        app.insert_resource(graphics);
        app.update();
        assert_eq!((step(&app), below(&mut app)), (Much::Less, 0));
    }
    /// While a ring is behind one's back nothing is written, but no ring may be gone for a picture when the world is shifted.
    #[test]
    fn rings_stay_in_the_picture_in_which_the_world_shifts() {
        let mut app = scenes::app();
        app.init_asset::<OceanMaterial>().init_asset::<BrookMaterial>().init_asset::<Painted>().add_message::<Shifted>().add_systems(Update, stir);
        let sea = OceanMaterial::for_tests(app.world().resource::<CurrentArea>());
        let sea = app.world_mut().resource_mut::<Assets<OceanMaterial>>().add(sea);
        let eye = |x: f32| GlobalTransform::from(Transform::from_xyz(x, 2.0, 0.0));
        let eyes = app.world_mut().spawn((Camera3d::default(), Projection::default(), eye(0.0))).id();
        app.insert_resource(Pool::with_ring(Vec2::new(0.0, -50.0)));
        let shown = |app: &mut App| {
            app.update();
            let sea = app.world().resource::<Assets<OceanMaterial>>().get(&sea).unwrap();
            (sea.pool.w, sea.rings[0].w > 0.0)
        };
        assert_eq!(shown(&mut app), (1.0, true));
        // As it is for one picture: the ring has moved, the eye not yet.
        app.world_mut().entity_mut(eyes).insert(eye(512.0));
        app.world_mut().write_message(Shifted(Vec3::X * 512.0));
        assert_eq!(shown(&mut app), (1.0, true));
        // And if it stayed so far off, it would be gone with the next.
        assert_eq!(shown(&mut app), (0.0, false));
        app.world_mut().entity_mut(eyes).insert(eye(0.0));
        assert_eq!(shown(&mut app), (1.0, true));
    }

    use crate::world::geometry::scenes;
    use crate::world::surf::Calm;

    #[test]
    fn the_sea_is_poured_once_whatever_else_comes() {
        let mut app = scenes::app();
        app.init_asset::<OceanMaterial>().init_resource::<Surf>().add_observer(pour_sea);
        scenes::come(&mut app, true);
        let first = app.world().resource::<SeaPaint>().0.id();
        // As `tiles.rs` does it, once the land is there.
        app.world_mut().resource_mut::<Surf>().calm = serde_json::from_str::<Calm>(r#"{"step": 8.0, "open": [0, 0, 0, 0]}"#).unwrap();
        scenes::come(&mut app, false);
        assert_eq!(app.world().resource::<Assets<OceanMaterial>>().len(), 1, "a creature poured a second sea");
        assert_eq!(app.world().resource::<SeaPaint>().0.id(), first);
        let known = format!("{:?}", app.world().resource::<Surf>().calm);
        assert_ne!(known, format!("{:?}", Calm::default()), "a creature wiped out where the waves are");
    }
}
