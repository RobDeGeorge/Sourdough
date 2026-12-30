//! The sea. Its surface comes with the scene, as meshes whose material is
//! named "Sea"; this gives them their look.

use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::camera::MipBias;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use bevy::world_serialization::WorldInstanceReady;

use super::air::Air;
use super::brook::{Body, BrookMaterial, Ponds};
use super::geometry::AreaRoot;
use super::origin::Origin;
use super::painted::{LandPaint, Painted};
use super::ripples::{Pool, RINGS};
use super::surf::{Surf, Water};
use super::tide::Tide;
use crate::area::CurrentArea;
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
        let word = match self.0 {
            Much::Less => "LESS",
            Much::Usual => return,
            Much::More => "MORE",
        };
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(word.into());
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
    /// The moon that is not lighting the world makes a road too.
    pub fn set_other(&mut self, moon: Vec4) {
        self.ocean.other = moon;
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
        app.init_resource::<Surf>().add_plugins(MaterialPlugin::<OceanMaterial>::default()).add_observer(pour_sea).add_systems(Update, (stir, rise, choose))
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<SeaPaint>())
            .add_systems(Update, wet_eye.after(CameraSystems).run_if(in_state(AppState::Playing)));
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

/// Hand the simulated water to the shader, and to the sea bed, where its waves
/// gather the light. Touching the material is also what
/// makes it notice the new picture.
fn stir(
    pool: Option<Res<Pool>>,
    mut seas: ResMut<Assets<OceanMaterial>>,
    mut brooks: ResMut<Assets<BrookMaterial>>,
    land: Option<Res<LandPaint>>,
    mut painted: ResMut<Assets<Painted>>,
    mut was: Local<bool>,
) {
    let Some(pool) = pool else { return };
    if !pool.stirring && !*was {
        return;
    }
    *was = pool.stirring;
    // Only the water that is stirred shows it; the sea may lie under the same place, far below a pond.
    let (salt, fresh) = if pool.body == Body::Sea { (pool.place(), Vec4::ZERO) } else { (Vec4::ZERO, pool.place()) };
    for (_, brook) in brooks.iter_mut() {
        brook.pool = fresh;
        brook.slopes = Some(pool.slopes.clone());
        brook.rings = pool.rings();
    }
    for (_, sea) in seas.iter_mut() {
        sea.pool = salt;
        sea.slopes = Some(pool.slopes.clone());
        sea.rings = pool.rings();
    }
    // The ground of the scene, and that of the tiles.
    for ground in land.iter().flat_map(|l| &l.0) {
        if let Some(mut bed) = painted.get_mut(ground) {
            bed.extension.surface.pool = salt;
            bed.extension.surface.rings = pool.rings();
            bed.extension.ripples = Some(pool.slopes.clone());
        }
    }
}

/// The step that was chosen, for the water that is there and for what is poured later. A water is touched only when it changes.
fn choose(graphics: Option<Res<Graphics>>, mut seas: ResMut<Assets<OceanMaterial>>, mut brooks: ResMut<Assets<BrookMaterial>>) {
    let much = graphics.map_or(Much::Usual, |g| g.water());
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
