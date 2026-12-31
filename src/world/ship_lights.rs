//! What the ship gives off: the blue jets behind her engines, and the lamp in
//! her nose. How she flies is `flight.rs`, her parts are `ship.rs`; all that is
//! asked of them here is how hard she works.
//!
//! Her model says where: an empty called `Ship_Jet_..` under a pod, or
//! `Ship_Lamp_..`, each with -Z the way it blows or shines. The scale of a jet
//! is how wide its nozzle is open. Without them the places below are used,
//! measured from the model.

use avian3d::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;
use serde::{Deserialize, Serialize};

use super::beam::beam_mesh;
use super::cave::Hollow;
use super::day::Now;
use super::flight::{FASTEST, Footing};
use super::ship::{Aboard, Ship};
use super::ship_arm::{Arm, lay};
use super::water::{OceanMaterial, Sea};
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::{Player, PlayerCamera, PlayerIntent};
use crate::recipes::Recipe;
use crate::state::AppState;
use crate::switches::{Switch, Switches, switched_on};

/// The lip of the nozzle, in a pod, and how wide it is open.
const LIP: Vec3 = Vec3::new(0.0, 0.0, 0.93);
const WIDE: f32 = 0.21;
/// The glass in her nose.
const NOSE: Vec3 = Vec3::new(0.0, 0.49, -4.36);
/// Below this the engines only glow.
const LIGHTS_UP: f32 = 0.03;
/// How many times its own width a jet can spread, along the ground too.
/// jet.wesl stays inside it.
const ROOM: f32 = 4.2;

/// The lamp in her nose: `assets/recipes/ship_lamp.json`. Pairs are first standing or
/// low, then up in the air, unless they say otherwise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipLampRecipe {
    /// What it gives where it lands, in lux. The moons give up to 2700, and it should
    /// cut through the dark: brighter than a true one.
    pub lands: [f32; 2],
    /// What level ground gets at least, in lux. Parked she shines along it so flat that only a tenth of `lands` counts.
    pub on_ground: f32,
    /// How far it is tipped down, in radians. From behind her one sees over her nose
    /// no lower than about 0.17 below the horizon.
    pub tip: [f32; 2],
    /// It looks for the ground this many metres ahead, as far as `tip` lets it.
    pub ahead: f32,
    /// It gets stronger with the distance no further than this.
    pub far: f32,
    /// Where its light ends.
    pub reach: f32,
    /// How wide it is: radians off its middle, full and none.
    pub cone: [f32; 2],
    /// How many metres of it are seen in the air, and how strongly.
    pub beam: f32,
    pub haze: f32,
    /// What is left of that looking straight along it, 0 to 1: from behind her that is
    /// nearly how one looks. And what is left standing in it.
    pub haze_along: f32,
    pub haze_within: f32,
    /// How bright the sea gets where it lands.
    pub on_water: f32,
    /// The same lamp drawn narrow, when somebody at the controls searches with it: about 23 m across a hundred metres off,
    /// with a soft rim. Its cone; how wide what hangs in the air is, only the core of it; how long that is, how strongly, and what is left of that looking along it.
    pub search_cone: [f32; 2],
    pub search_shaft: f32,
    pub search_beam: f32,
    pub search_haze: f32,
    pub search_along: f32,
    /// So many times as bright where it lands, but not on what is close by.
    pub search_lands: f32,
    /// And on the sea.
    pub search_on_water: f32,
    pub warm: [f32; 3],
    /// Warmer in the air, for there it is laid over a blue night.
    pub haze_color: [f32; 3],
}

impl Default for ShipLampRecipe {
    fn default() -> Self {
        Self {
            lands: [3600.0, 11000.0],
            on_ground: 1600.0,
            tip: [0.10, 0.14],
            ahead: 80.0,
            far: 230.0,
            reach: 420.0,
            cone: [0.08, 0.25],
            beam: 110.0,
            haze: 2.2,
            haze_along: 0.03,
            haze_within: 0.3,
            on_water: 2.5,
            search_cone: [0.03, 0.20],
            search_shaft: 0.055,
            search_beam: 480.0,
            search_haze: 9.0,
            search_along: 0.22,
            search_lands: 2.2,
            search_on_water: 2.4,
            warm: [1.0, 0.80, 0.52],
            haze_color: [1.0, 0.69, 0.40],
        }
    }
}

impl Recipe for ShipLampRecipe {
    const NAME: &'static str = "ship_lamp";

    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let mut all = vec![
            (&mut self.ahead, 10.0, 400.0), (&mut self.far, 14.0, 400.0), (&mut self.reach, 30.0, 600.0), (&mut self.beam, 5.0, 300.0),
            (&mut self.haze, 0.0, 20.0), (&mut self.haze_along, 0.0, 1.0), (&mut self.haze_within, 0.0, 1.0), (&mut self.on_water, 0.0, 10.0), (&mut self.on_ground, 0.0, 6000.0),
            (&mut self.search_shaft, 0.02, 0.8), (&mut self.search_beam, 5.0, 900.0), (&mut self.search_haze, 0.0, 40.0), (&mut self.search_along, 0.0, 1.0), (&mut self.search_lands, 0.0, 6.0), (&mut self.search_on_water, 0.0, 10.0),
        ];
        all.extend(self.lands.iter_mut().map(|v| (v, 0.0, 60_000.0)));
        all.extend(self.tip.iter_mut().map(|v| (v, 0.02, 1.2)));
        let [full, none] = &mut self.cone;
        all.extend([(full, 0.0, 0.7), (none, 0.05, 0.8)]);
        let [full, none] = &mut self.search_cone;
        all.extend([(full, 0.0, 0.7), (none, 0.03, 0.8)]);
        all.extend(self.warm.iter_mut().chain(&mut self.haze_color).map(|v| (v, 0.0, 1.0)));
        all
    }
}

impl ShipLampRecipe {
    /// How far to tip the lamp down this high above the ground, and how far off it
    /// then lands. She looks for the ground some way ahead, not straight below.
    fn aim(&self, high: f32) -> (f32, f32) {
        let [least, most] = self.tip;
        let tip = high.max(0.0).atan2(self.ahead).clamp(least, most.max(least));
        (tip, (high / tip.sin()).clamp(14.0, self.far.max(14.0)))
    }

    /// Searching: where it points in her own space, turn and rise in radians, and how far off it lands. `look` is where the pilot
    /// looks, seen from her. Level it is the lamp of always; further down it goes where they look, and up with them.
    fn seeks(&self, high: f32, look: Vec2, seat: bool) -> (Vec2, f32) {
        let (tip, _) = self.aim(high);
        // Over her bow, and over the board from the seat: right where one looks it would be hidden behind her own nose.
        let down = if look.y > 0.0 { tip - look.y } else { tip.max(-look.y - OVER) };
        // Out of the seat nothing is seen steeply below: there it runs along ahead, as low as it still shows over her nose.
        let down = down.clamp(-RISES, if seat { SHOWS } else { DIPS });
        let far = if down > 0.02 { high.max(0.0) / down.sin() } else { self.far };
        (Vec2::new(look.x.clamp(-SWINGS, SWINGS), -down), far.clamp(14.0, self.far.max(14.0)))
    }

    /// What it gives where it lands: the full strength only from high up and on something far off. A slope
    /// close in front fills half the view, and would be a white disc in the night.
    fn strength(&self, high: f32, far: f32) -> f32 {
        let up = ((high - 3.0) / 12.0).clamp(0.0, 1.0);
        let off = ((far - 25.0) / 115.0).clamp(0.0, 1.0);
        self.lands[0].lerp(self.lands[1], up * off * off)
    }

    /// The same, and as much more as ground needs that it only grazes. `square` is how squarely it strikes: 1 is a wall,
    /// which gets nothing on top.
    fn grazing(&self, strength: f32, square: f32) -> f32 {
        strength.max(self.on_ground / square.clamp(0.09, 1.0))
    }

    /// Never fuller than it is wide. `narrow` is how far it is drawn together for searching, 0 to 1.
    fn cone(&self, narrow: f32) -> (f32, f32) {
        let none = self.cone[1].lerp(self.search_cone[1], narrow);
        (self.cone[0].lerp(self.search_cone[0], narrow).min(none - 0.01), none)
    }

    /// How wide its light in the air is: searching, less than what it lights.
    fn shaft(&self, narrow: f32) -> f32 {
        self.cone[1].lerp(self.search_shaft, narrow)
    }

    /// What its light in the air is stretched by, sideways and lengthways: it is made for the wide one.
    fn drawn(&self, narrow: f32) -> Vec3 {
        let long = self.beam.lerp(self.search_beam, narrow) / self.beam;
        let wide = self.shaft(narrow).tan() / self.shaft(0.0).tan() * long;
        Vec3::new(wide, wide, long)
    }

    /// How many times as bright a narrow one is on what it lands on `far` off: a wall close by is not burnt white.
    fn brighter(&self, narrow: f32, far: f32) -> f32 {
        1.0 + (self.search_lands - 1.0) * narrow * ((far - 15.0) / 45.0).clamp(0.0, 1.0)
    }
}

/// How far the lamp turns to either side, up and down when it follows the pilot's look, in radians: never into her own hull. And how fast.
const SWINGS: f32 = 1.4;
const RISES: f32 = 0.5;
const DIPS: f32 = 1.3;
const SHOWS: f32 = 0.15;
const TURNS: f32 = 2.4;
/// So far above the middle of the view it lands.
const OVER: f32 = 0.16;

/// One step of the way there: quickly off, gently in, and never faster than a lamp of brass can be swung.
fn swung(from: Vec2, to: Vec2, dt: f32) -> Vec2 {
    from + ((to - from) * (1.0 - (-7.0 * dt).exp())).clamp_length_max(TURNS * dt)
}

/// How wide the glass is.
const GLASS: f32 = 0.085;

#[derive(ShaderType, Debug, Clone, Default)]
struct Blast {
    /// The middle of the nozzle, and how hard it blows, 0 to 1.
    mouth: Vec4,
    /// Which way, and how far.
    along: Vec4,
    /// How wide it leaves; how high the ground or sea under it is; how much room it has to the side.
    size: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
struct JetMaterial {
    #[uniform(0)]
    blast: Blast,
}

impl Material for JetMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/jet.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    /// Both sides: standing in the jet, only the far one is there to draw it on.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(ShaderType, Debug, Clone, Default)]
struct Shine {
    /// The point of the cone, and how strong.
    lamp: Vec4,
    /// Which way, and how far.
    along: Vec4,
    /// The cosine of how wide; how high the ground is where it lands; what is left
    /// looking along it, and standing in it.
    size: Vec4,
    /// Its colour, and how far until something solid stands in its way.
    color: Vec4,
    /// How far it is drawn together: then it thins from the lamp on, all the way.
    thins: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
struct ShineMaterial {
    #[uniform(0)]
    shine: Shine,
}

impl Material for ShineMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/lamp_beam.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    /// Its far side is what you see from within.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Sits at a nozzle, -Z the way it blows.
#[derive(Component)]
struct Jet {
    paint: Handle<JetMaterial>,
    wide: f32,
    room: Entity,
    light: Entity,
}

/// An engine that is not the ship's, -Z the way it blows: whoever has it says how hard, and the fire comes by itself.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[require(Transform, Visibility)]
pub struct Nozzle {
    pub wide: f32,
    /// How far the engine has come up, 0 to 1.
    pub power: f32,
    /// 0 a glow in the nozzle, 1 the whole flame, over 1 whiter.
    pub push: f32,
    /// How long the flame is, metres.
    pub long: f32,
}

/// The light of her lamp in the air: turned by the lamp, stretched by itself.
#[derive(Component)]
struct Shaft;

/// Where her lamp points in her own space, turn and rise: for the arm that carries it.
#[derive(Component, Default)]
pub struct Points(pub Vec2);

/// Sits at the glass and tips up and down.
#[derive(Component)]
struct NoseLamp {
    light: Entity,
    beam: Entity,
    paint: Handle<ShineMaterial>,
    /// Where it points in her own space, turn and rise.
    points: Vec2,
    /// How far it is drawn together for searching, 0 to 1.
    narrow: f32,
    /// How high it is above what is under it.
    high: f32,
    /// How far off it lands, and how strong it is made for that: a wall close by is not burnt white.
    lands: f32,
    /// How far any of it gets at all: its light does not go on behind a cliff.
    gets: f32,
    /// How squarely it strikes what it lands on: 1 is a wall, level ground is a tenth.
    square: f32,
    /// How much of it is kept from whoever stands in a cave with rock between, 0 to 1.
    shut: f32,
}

/// Her lamp burns with the others, by the hour, until somebody at the controls says otherwise.
#[derive(Resource, Default)]
struct ByHand(Option<bool>);

impl ByHand {
    /// How bright it burns, 0 to 1, when the lamps of the hour burn so bright.
    fn lit(&self, hour: f32) -> f32 {
        self.0.map_or(hour, f32::from)
    }

    /// The other way from how it is. What the hour would do anyway is left to the hour again.
    fn turn(&mut self, hour: f32) {
        let by_itself = hour > 0.3;
        let on = self.lit(hour) <= 0.3;
        self.0 = (on != by_itself).then_some(on);
    }
}

pub struct ShipLightsPlugin;

impl Plugin for ShipLightsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((crate::ready::PaintPlugin::<JetMaterial>::default(), crate::ready::PaintPlugin::<ShineMaterial>::default()))
            .init_resource::<ByHand>()
            .add_systems(OnEnter(AppState::Loading), |mut by_hand: ResMut<ByHand>| by_hand.0 = None)
            .add_systems(Update, (swing.before(shine).run_if(resource_exists::<Now>), lay.after(shine).after(swing)).in_set(crate::state::Playing))
            .add_systems(Update, fit_nozzles.in_set(crate::state::Playing))
            .add_systems(Update, (fit, by_hand.before(swing).before(shine).run_if(resource_exists::<Now>).run_if(switched_on("ship_lamp")), shine.run_if(resource_exists::<Now>).run_if(switched_on("ship_lamp"))).in_set(crate::state::Playing))
            // Where the pods have just been turned to, or the jets would trail behind.
            .add_systems(PostUpdate, (blow.run_if(switched_on("ship_jets")), hang.run_if(switched_on("ship_lamp")), on_the_sea).after(TransformSystems::Propagate).in_set(crate::state::Playing));
    }
}

/// F, or L, at the controls: `hands_full` in ship.rs makes light of both.
fn by_hand(intent: Res<PlayerIntent>, aboard: Res<Aboard>, now: Res<Now>, ships: Query<&Ship>, mut by_hand: ResMut<ByHand>, mut ui: MessageWriter<ToUi>) {
    if aboard.seated() && intent.light {
        let hour = now.lamps[0].max(ships.iter().next().map_or(0.0, Ship::gloom));
        by_hand.turn(hour);
        ui.write(ToUi::Switched { what: "relay_click", on: by_hand.lit(hour) > 0.3 });
    }
}

/// The arm goes out for the lamp to burn, and in again when it is dark.
fn swing(time: Res<Time>, now: Res<Now>, by_hand: Res<ByHand>, switches: Res<Switches>, mut ships: Query<(&Ship, &mut Arm)>) {
    for (ship, mut arm) in &mut ships {
        let lit = by_hand.lit(now.lamps[0].max(ship.gloom())) > 0.02;
        arm.step(lit && switches.on("ship_lamp") && switches.on("ship_arm"), time.delta_secs());
    }
}

/// How much of her lamp burns for the arm's sake: all of it without one.
fn out(arm: Option<&Arm>, switches: &Switches) -> f32 {
    arm.filter(|_| switches.on("ship_arm")).map_or(1.0, Arm::burns)
}

/// The room a flame may fill: one long, one wide, from the nozzle along -Z.
fn flame_room() -> Mesh {
    Cylinder::new(1.0, 1.0).mesh().resolution(20).build().rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).translated_by(Vec3::NEG_Z * 0.5)
}

/// Fire and light at a nozzle, dark until it blows.
fn kindle(commands: &mut Commands, nozzle: Entity, wide: f32, room: Handle<Mesh>, paint: Handle<JetMaterial>) {
    let space = commands.spawn((Mesh3d(room), MeshMaterial3d(paint.clone()), NotShadowCaster, Transform::default(), Visibility::Hidden, ChildOf(nozzle))).id();
    let light = commands
        .spawn((
            PointLight { color: Color::linear_rgb(0.16, 0.42, 1.0), intensity: 0.0, range: 9.0, radius: 0.2, shadow_maps_enabled: false, ..default() },
            Transform::from_translation(Vec3::NEG_Z * 0.8),
            Visibility::Hidden,
            ChildOf(nozzle),
        ))
        .id();
    commands.entity(nozzle).insert((Switch::new("ship_jets"), Jet { paint, wide, room: space, light }));
}

fn fit_nozzles(mut commands: Commands, new: Query<(Entity, &Nozzle), Added<Nozzle>>, mut meshes: ResMut<Assets<Mesh>>, mut jets: ResMut<Assets<JetMaterial>>) {
    for (nozzle, how) in &new {
        kindle(&mut commands, nozzle, how.wide, meshes.add(flame_room()), jets.add(JetMaterial::default()));
    }
}

fn fit(
    mut commands: Commands,
    area: Res<CurrentArea>,
    ships: Query<Entity, Added<Ship>>,
    children: Query<&Children>,
    names: Query<&Name>,
    places: Query<&Transform>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut jets: ResMut<Assets<JetMaterial>>,
    mut beams: ResMut<Assets<ShineMaterial>>,
) {
    for ship in &ships {
        let parts: Vec<(Entity, &str)> = children.iter_descendants(ship).filter_map(|e| Some((e, names.get(e).ok()?.as_str()))).collect();
        let called = |what: &str| parts.iter().filter(|(_, n)| n.starts_with(what)).map(|p| p.0).collect::<Vec<_>>();

        let mut nozzles = called("Ship_Jet_");
        let aft = Transform::from_translation(LIP).with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        if nozzles.is_empty() {
            nozzles = called("Ship_Pod_").into_iter().map(|pod| commands.spawn((aft, Visibility::default(), ChildOf(pod))).id()).collect();
        }
        let room = meshes.add(flame_room());
        for nozzle in nozzles {
            // Its scale is a measure and must not shrink what hangs on it.
            let place = places.get(nozzle).copied().unwrap_or(aft);
            let wide = if place.scale.x < 0.9 { place.scale.x } else { WIDE };
            commands.entity(nozzle).insert(place.with_scale(Vec3::ONE));
            kindle(&mut commands, nozzle, wide, room.clone(), jets.add(JetMaterial::default()));
        }

        let arm = Arm::find(&parts, &places);
        if arm.is_none() {
            warn!("the ship's model has no arm for her lamp");
        }
        commands.entity(ship).insert(Points::default());
        if let Some(arm) = arm {
            commands.entity(ship).insert(arm);
        }
        let lamp_as = &area.recipes.ship_lamp;
        let (full, none) = lamp_as.cone(0.0);
        let [red, green, blue] = lamp_as.warm;
        let cone = meshes.add(beam_mesh(Vec3::NEG_Z, lamp_as.beam, GLASS, GLASS + lamp_as.beam * none.tan()));
        {
            let paint = beams.add(ShineMaterial::default());
            let pivot = commands.spawn((Transform::from_translation(NOSE), Visibility::Hidden, ChildOf(ship))).id();
            let light = commands
                .spawn((
                    SpotLight { color: Color::linear_rgb(red, green, blue), intensity: 0.0, range: lamp_as.reach, inner_angle: full, outer_angle: none, shadow_maps_enabled: false, ..default() },
                    Transform::default(),
                    ChildOf(pivot),
                ))
                .id();
            let beam = commands.spawn((Shaft, NotShadowCaster, Mesh3d(cone.clone()), MeshMaterial3d(paint.clone()), Transform::default(), Visibility::Inherited, ChildOf(pivot))).id();
            commands.entity(pivot).insert((Switch::new("ship_lamp"), NoseLamp { light, beam, paint, points: Vec2::ZERO, narrow: 0.0, high: 0.0, lands: 14.0, gets: 0.0, shut: 0.0, square: 1.0 }));
        }
    }
}

/// Nearer than this it dims no further. At 14 m a slope 5 m off got eight times too much: a white disc (#194).
const NEAREST: f32 = 3.0;

/// How far off the lamp should think its light lands: by what is in the middle of it, and more
/// by what is nearest at its sides. A wall in half of it must not burn white, and what lies
/// behind that wall must not go dark.
fn in_its_way(middle: f32, beside: [f32; 4]) -> f32 {
    let side = beside.into_iter().fold(middle, f32::min).max(1.0);
    (side.powf(0.7) * middle.max(1.0).powf(0.3)).max(NEAREST)
}

/// How far off something struck so squarely counts as standing in its way, of `far`: a wall where it is, ground that
/// is only grazed not at all. The lowest ray always meets the sand a few metres before her nose, and dimmed the lot.
fn stands_at(off: f32, square: f32, far: f32) -> f32 {
    let wall = ((square - 0.3) / 0.3).clamp(0.0, 1.0);
    far.lerp(off.min(far), wall * wall * (3.0 - 2.0 * wall))
}

/// What the engine leaves of a light `off` metres away that ends at `range` (getRangeFalloff in pbr_lighting.wesl).
/// It is given on top, or most of it would be gone just where it lands; at most four times, for what is nearer gets it too.
fn left_of_it(off: f32, range: f32) -> f32 {
    let gone = (off / range.max(0.1)).powi(4);
    (1.0 - gone).max(0.0).powi(2).max(0.25)
}

/// How much of the lamp is kept from somebody so `deep` in a cave (0 to 1), with rock between or not: all of it a few metres in.
fn behind_rock(deep: f32, rock: bool) -> f32 {
    if rock { (deep / 0.25).min(1.0) } else { 0.0 }
}

/// How far any of the light gets, of `whole`: as far as the freest of its rays, and a little into what stops that,
/// for a wall is lit unevenly deep. With one ray free it is as if nothing were there.
fn gets_to(rays: [Option<f32>; 5], whole: f32) -> f32 {
    rays.into_iter().map(|r| r.map_or(whole, |r| r * 1.15 + 1.5)).fold(0.0, f32::max).min(whole)
}

/// Her lamp burns when the others do, and looks for the ground.
fn shine(
    (now, by_hand, intent, aboard, switches): (Res<Now>, Res<ByHand>, Res<PlayerIntent>, Res<Aboard>, Res<Switches>),
    area: Res<CurrentArea>,
    time: Res<Time>,
    mut ships: Query<(&Ship, Option<&Arm>, Option<&mut Points>)>,
    space: SpatialQuery,
    sea: Sea,
    player: Single<Entity, With<Player>>,
    mut lamps: Query<(&mut NoseLamp, &mut Transform, &GlobalTransform, &mut Visibility)>,
    mut lights: Query<&mut SpotLight>,
    mut beams: Query<(&mut Visibility, &mut Transform), (With<Shaft>, Without<NoseLamp>)>,
    (eye, caves): (Query<&Transform, (With<PlayerCamera>, Without<NoseLamp>, Without<Shaft>)>, Query<(&Hollow, &Transform), (Without<PlayerCamera>, Without<NoseLamp>, Without<Shaft>)>),
) {
    let Some((ship, arm, mut points)) = ships.iter_mut().next() else { return };
    let (craft, gloom, current) = (ship.craft(), ship.gloom(), ship.current(time.elapsed_secs()));
    let arm = arm.filter(|_| switches.on("ship_arm"));
    let recipe = &area.recipes.ship_lamp;
    let lit = by_hand.lit(now.lamps[0].max(gloom)) * out(arm, &switches);
    let below = craft.footing == Footing::Under;
    let from = craft.pos + Vec3::Y;
    let filter = SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT);
    for (mut lamp, mut at, was, mut seen) in &mut lamps {
        seen.set_if_neq(if lit > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        if lit <= 0.02 {
            continue;
        }
        let ground = space.cast_ray(from, Dir3::NEG_Y, 250.0, true, &filter).map(|h| from.y - h.distance);
        let floor = ground.into_iter().chain(sea.surface(from).filter(|_| !below)).fold(from.y - 250.0, f32::max);
        // Slowly, as somebody turning it by hand; tree tops do not make it nod.
        let high = lamp.high + (from.y - floor - lamp.high) * (1.0 - (-1.5 * time.delta_secs()).exp());
        lamp.high = high;
        let (to, far) = if !aboard.seated() || !switches.on("ship_search") {
            let (tip, far) = recipe.aim(high);
            (Vec2::new(0.0, -tip), far)
        } else if craft.whirl() != 0.0 {
            // In a barrel roll it goes round with her.
            (lamp.points, lamp.lands)
        } else {
            let way = craft.attitude().inverse() * (Quat::from_euler(EulerRot::YXZ, intent.yaw, intent.pitch, 0.0) * Vec3::NEG_Z);
            recipe.seeks(high, Vec2::new((-way.x).atan2(-way.z), way.y.clamp(-1.0, 1.0).asin()), aboard.from_seat())
        };
        lamp.points = swung(lamp.points, to, time.delta_secs());
        // Standing or just above the ground it lights the way, and is wide.
        let search = if aboard.seated() && switches.on("ship_search") { ((high - 4.0) / 6.0).clamp(0.0, 1.0) } else { 0.0 };
        lamp.narrow += (search - lamp.narrow) * (1.0 - (-2.5 * time.delta_secs()).exp());
        *at = Transform::from_translation(arm.map_or(NOSE, |a| a.glass(lamp.points))).with_rotation(Quat::from_euler(EulerRot::YXZ, lamp.points.x, lamp.points.y, 0.0));
        if let Some(points) = &mut points {
            points.0 = lamp.points;
        }
        // What stands in its way is nearer than the ground. It dims quickly and recovers slowly,
        // so that passing between trees does not make it flicker.
        // Ground it only grazes is where it should land, and not in its way.
        let ray = |way: Dir3| space.cast_ray(was.translation(), way, far, true, &filter).map_or(far, |h| stands_at(h.distance, h.normal.dot(*way).abs(), far));
        let aside = recipe.cone(lamp.narrow).1 * 0.5;
        let sides = [Quat::from_rotation_y(aside), Quat::from_rotation_y(-aside), Quat::from_rotation_x(aside), Quat::from_rotation_x(-aside)]
            .map(|turn| Dir3::new(was.rotation() * turn * Vec3::NEG_Z).unwrap_or(was.forward()));
        let beside = sides.map(ray);
        let stops = |way: Dir3| space.cast_ray(was.translation(), way, recipe.reach, true, &filter).map(|h| h.distance);
        let [a, b, c, d] = sides.map(stops);
        let gets = gets_to([stops(was.forward()), a, b, c, d], recipe.reach);
        // The first time at once. Then as it dims: quickly shorter, slowly longer.
        let quick = if gets < lamp.gets { 6.0 } else { 1.2 };
        lamp.gets = if lamp.gets == 0.0 { gets } else { lamp.gets + (gets - lamp.gets) * (1.0 - (-quick * time.delta_secs()).exp()) };
        let nearest = in_its_way(ray(was.forward()), beside);
        // At 38 m a second a hillside comes six metres nearer in the time of 1 / 6.
        let quick = if nearest < lamp.lands { 16.0 } else { 1.2 };
        lamp.lands += (nearest - lamp.lands) * (1.0 - (-quick * time.delta_secs()).exp());
        let far = lamp.lands;
        // Of all it strikes, what it strikes most squarely: a trunk or a wall in it must not burn white.
        let squarely = |way: Dir3| space.cast_ray(was.translation(), way, recipe.reach, true, &filter).map_or(0.0, |h| h.normal.dot(*way).abs());
        let square = sides.map(squarely).into_iter().fold(squarely(was.forward()), f32::max);
        let quick = if square > lamp.square { 16.0 } else { 1.2 };
        lamp.square += (square - lamp.square) * (1.0 - (-quick * time.delta_secs()).exp());
        // It throws no shadows, so it shone through the hill into the cave, and its haze stood there with straight edges (note 76).
        let shut = eye.single().map_or(0.0, |eye| {
            let deep = caves.iter().map(|(_, at)| Hollow::inside(eye.translation - at.translation)).fold(0.0, f32::max);
            let to = eye.translation - was.translation();
            let rock = deep > 0.0 && Dir3::new(to).is_ok_and(|way| space.cast_ray(was.translation(), way, (to.length() - 0.5).max(0.0), true, &filter).is_some());
            behind_rock(deep, rock)
        });
        lamp.shut = if time.delta_secs() <= 0.0 { shut } else { lamp.shut + (shut - lamp.shut) * (1.0 - (-5.0 * time.delta_secs()).exp()) };
        let lit = lit * (1.0 - lamp.shut) * current;
        if let Ok(mut light) = lights.get_mut(lamp.light) {
            let lands = recipe.grazing(recipe.strength(high, far), lamp.square) * recipe.brighter(lamp.narrow, far);
            (light.inner_angle, light.outer_angle) = recipe.cone(lamp.narrow);
            light.intensity = 4.0 * std::f32::consts::PI * lands * far * far * lit / left_of_it(far, lamp.gets);
            light.range = lamp.gets;
        }
        if let Ok((mut beam, mut drawn)) = beams.get_mut(lamp.beam) {
            drawn.set_if_neq(Transform::from_scale(recipe.drawn(lamp.narrow)));
            beam.set_if_neq(if lit > 0.3 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// Tell the beam where the lamp has just been turned to.
fn hang((time, now, by_hand, switches): (Res<Time>, Option<Res<Now>>, Res<ByHand>, Res<Switches>), ships: Query<(&Ship, Option<&Arm>)>, area: Res<CurrentArea>, lamps: Query<(&NoseLamp, &GlobalTransform)>, mut paints: ResMut<Assets<ShineMaterial>>) {
    let hour = now.map_or(0.0, |n| n.lamps[0]).max(ships.iter().next().map_or(0.0, |s| s.0.gloom()));
    let lit = by_hand.lit(hour) * ships.iter().next().map_or(1.0, |(s, arm)| s.current(time.elapsed_secs()) * out(arm, &switches));
    if lit <= 0.3 {
        return;
    }
    let recipe = &area.recipes.ship_lamp;
    let [red, green, blue] = recipe.haze_color;
    for (lamp, at) in &lamps {
        let Some(mut paint) = paints.get_mut(&lamp.paint) else { continue };
        let along = at.forward().as_vec3();
        // The cone comes to a point a little behind the glass, further the longer it is drawn.
        let long = recipe.drawn(lamp.narrow).z;
        let behind = GLASS * long / recipe.shaft(0.0).tan();
        let point = at.translation() - along * behind;
        paint.shine = Shine {
            // By day the air shows next to nothing of it.
            lamp: point.extend(recipe.haze.lerp(recipe.search_haze, lamp.narrow) * (1.0 - lamp.shut) * (lit - 0.3) / 0.7 * (0.12 + 0.88 * hour.clamp(0.0, 1.0))),
            along: along.extend(recipe.beam * long),
            size: Vec4::new(recipe.shaft(lamp.narrow).cos(), at.translation().y - lamp.high - 1.0, recipe.haze_along.lerp(recipe.search_along, lamp.narrow), recipe.haze_within),
            // It ends where the lamp lands, a little into it, so that no gap shows before a slope.
            color: Vec4::new(red, green, blue, behind + lamp.lands * 1.06 + 0.5),
            thins: Vec4::new(lamp.narrow, 0.0, 0.0, 0.0),
        };
    }
}

/// The sea is lit in its own shader, which has to be told; also when the lamp goes out.
fn on_the_sea(
    (time, now, by_hand, ships): (Res<Time>, Option<Res<Now>>, Res<ByHand>, Query<(&Ship, Option<&Arm>)>),
    area: Option<Res<CurrentArea>>,
    switches: Res<Switches>,
    lamps: Query<(&NoseLamp, &GlobalTransform)>,
    skimmer: Option<Res<super::skimmer_model::OnTheSea>>,
    mut seas: ResMut<Assets<OceanMaterial>>,
) {
    let current = ships.iter().next().map_or(1.0, |(s, arm)| s.current(time.elapsed_secs()) * out(arm, &switches));
    let lit = by_hand.lit(now.map_or(0.0, |n| n.lamps[0])) * current;
    let mut beam = [Vec4::ZERO; 3];
    if let (Some(area), Some((lamp, at))) = (area, lamps.iter().next())
        && lit > 0.02
        && switches.on("ship_lamp")
    {
        let recipe = &area.recipes.ship_lamp;
        beam = [
            at.translation().extend(lamp.lands * lamp.lands * lit * recipe.on_water * 1f32.lerp(recipe.search_on_water, lamp.narrow)),
            at.forward().as_vec3().extend(recipe.cone(lamp.narrow).1.cos()),
            Vec3::from(recipe.warm).extend(lamp.gets),
        ];
    }
    if let Some(hers) = skimmer.and_then(|s| s.0) {
        beam = hers;
    }
    let old: Vec<_> = seas.iter().filter(|(_, sea)| sea.beam() != beam).map(|(id, _)| id).collect();
    for id in old {
        if let Some(mut sea) = seas.get_mut(id) {
            sea.set_beam(beam);
        }
    }
}

fn blow(
    ships: Query<&Ship>,
    jets: Query<(&Jet, &GlobalTransform, Option<&Nozzle>)>,
    space: SpatialQuery,
    sea: Sea,
    player: Single<Entity, With<Player>>,
    mut paints: ResMut<Assets<JetMaterial>>,
    mut rooms: Query<(&mut Transform, &mut Visibility), Without<PointLight>>,
    mut lights: Query<(&mut PointLight, &mut Visibility)>,
) {
    let craft = ships.iter().next().map(Ship::craft);
    let filter = SpatialQueryFilter::from_excluded_entities([*player]).with_mask(LayerMask::DEFAULT);
    for (jet, at, own) in &jets {
        let (Ok((mut room, mut seen)), Ok((mut light, mut lit))) = (rooms.get_mut(jet.room), lights.get_mut(jet.light)) else { continue };
        let Some(power) = own.map(|n| n.power).or(craft.map(|c| c.power)) else { continue };
        let on = power > LIGHTS_UP;
        let show = if on { Visibility::Inherited } else { Visibility::Hidden };
        seen.set_if_neq(show);
        lit.set_if_neq(show);
        if !on {
            continue;
        }
        let power = power.min(1.0);
        let (push, long, bright, below) = if let Some(own) = own {
            (own.push, own.long, 0.04 + 0.5 * own.push, false)
        } else if let Some(craft) = craft {
            let fast = (craft.vel.length() / FASTEST).clamp(0.0, 1.0) * craft.cruise;
            // Under water no flame, but a short glowing stream.
            let below = craft.footing == Footing::Under;
            let burn = craft.burn * if below { 0.12 } else { 1.0 };
            // Tame until the pilot is in a hurry: then the long flame.
            let dash = craft.dash();
            (burn + dash, 0.30 + 0.35 * power + burn * (2.3 + 2.4 * fast) + 4.0 * dash, 0.08 + 0.92 * burn + 0.6 * dash, below)
        } else {
            continue;
        };
        let (from, along) = (at.translation(), at.forward());
        let wide = jet.wide;
        // It does not go into the ground or the sea, but out along it.
        let ground = space.cast_ray(from, Dir3::NEG_Y, long + 1.0, true, &filter).map(|h| from.y - h.distance);
        let floor = ground.into_iter().chain(sea.surface(from).filter(|_| !below)).fold(-1000.0, f32::max);
        room.set_if_neq(Transform::from_scale(Vec3::new(wide * ROOM, wide * ROOM, long)));
        light.intensity = 90_000.0 * power * power * bright;
        if let Some(mut paint) = paints.get_mut(&jet.paint) {
            paint.blast = Blast { mouth: from.extend(power), along: along.as_vec3().extend(long), size: Vec4::new(wide, floor, wide * ROOM, push) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two of its queries reaching for the same thing stop the game as it begins, and no other test here would notice.
    fn starts<M>(system: impl IntoSystem<(), (), M>) {
        let _ = IntoSystem::into_system(system).initialize(&mut World::new());
    }

    #[test]
    fn her_lights_can_begin() {
        starts(by_hand);
        starts(fit);
        starts(fit_nozzles);
        starts(swing);
        starts(lay);
        starts(shine);
        starts(hang);
        starts(on_the_sea);
        starts(blow);
    }

    #[test]
    fn the_searchlight_goes_where_one_looks_and_never_into_her_hull() {
        let recipe = ShipLampRecipe::default();
        // Straight ahead it is the lamp of always.
        let (tip, far) = recipe.aim(30.0);
        let (ahead, lands) = recipe.seeks(30.0, Vec2::ZERO, false);
        assert!((ahead.y + tip).abs() < 1e-5 && ahead.x == 0.0 && (lands - far).abs() < 0.01);
        // Down there: exactly there, and it knows how far that is.
        let (down, lands) = recipe.seeks(30.0, Vec2::new(0.5, -0.8), false);
        assert!((down - Vec2::new(0.5, OVER - 0.8)).length() < 1e-5 && (lands - 30.0 / (0.8 - OVER).sin()).abs() < 0.01, "{down} {lands}");
        // From the seat that would be behind her own nose.
        assert!((recipe.seeks(30.0, Vec2::new(0.5, -0.8), true).0 - Vec2::new(0.5, -SHOWS)).length() < 1e-5);
        // Up, and all round: as far as it can, and it lands far off.
        assert!(recipe.seeks(30.0, Vec2::Y, false).0.y > 0.4 && recipe.seeks(30.0, Vec2::Y, false).1 == recipe.far.max(14.0));
        for look in [Vec2::new(3.1, -1.5), Vec2::new(-3.1, 1.5)] {
            let (to, lands) = recipe.seeks(0.0, look, false);
            assert!(to.x.abs() <= SWINGS && (-DIPS..=RISES).contains(&to.y) && lands.is_finite());
        }
        // It gets there in a moment, and does not jump.
        let (mut at, dt) = (Vec2::ZERO, 1.0 / 60.0);
        for _ in 0..90 {
            let next = swung(at, down, dt);
            assert!(next.distance(at) <= TURNS * dt + 1e-5);
            at = next;
        }
        assert!(at.distance(down) < 0.02, "{at}");
    }

    #[test]
    fn searching_it_is_narrow_and_its_light_in_the_air_fits_it() {
        let r = crate::recipes::from_file::<ShipLampRecipe>();
        // Half as bright about here: some 23 m across, a hundred metres off.
        let (full, none) = r.cone(1.0);
        let across = 200.0 * ((full + none) / 2.0).tan();
        assert!((19.0..27.0).contains(&across), "{across}");
        assert!((r.drawn(0.0) - Vec3::ONE).length() < 1e-5);
        for narrow in [0.0, 0.4, 1.0] {
            // The rim of the drawn cone, seen from the point the shader counts from, lies on the cone that it works out.
            let (by, wide) = (r.drawn(narrow), r.shaft(0.0).tan());
            let behind = GLASS * by.z / wide;
            for on in [0.0, r.beam * 0.5, r.beam] {
                let slope = (GLASS + on * wide) * by.x / (behind + on * by.z);
                assert!((slope - r.shaft(narrow).tan()).abs() < 1e-4, "{narrow} {on}: {slope}");
            }
        }
        assert!(r.brighter(1.0, 10.0) == 1.0 && r.brighter(1.0, 100.0) == r.search_lands && r.brighter(0.0, 100.0) == 1.0);
    }

    #[test]
    fn rock_keeps_the_lamp_out_of_the_cave_but_not_the_open_mouth() {
        assert_eq!((behind_rock(1.0, true), behind_rock(0.3, true)), (1.0, 1.0));
        assert_eq!((behind_rock(1.0, false), behind_rock(0.0, true)), (0.0, 0.0));
        let step = behind_rock(0.1, true);
        assert!(step > 0.0 && step < 1.0, "not at one stroke: {step}");
    }

    #[test]
    fn the_key_turns_it_the_other_way_whatever_the_hour() {
        let mut lamp = ByHand::default();
        assert_eq!((lamp.lit(1.0), lamp.lit(0.0)), (1.0, 0.0));
        lamp.turn(1.0);
        assert_eq!(lamp.lit(1.0), 0.0);
        lamp.turn(1.0);
        // On again, and by day it goes out by itself.
        assert_eq!((lamp.lit(1.0), lamp.lit(0.0)), (1.0, 0.0));
        lamp.turn(0.0);
        assert_eq!((lamp.lit(0.0), lamp.lit(1.0)), (1.0, 1.0));
        lamp.turn(0.0);
        assert_eq!(lamp.lit(0.0), 0.0);
    }

    #[test]
    fn it_does_not_shine_through_a_cliff() {
        let behind = gets_to([Some(12.0), Some(11.0), Some(14.0), Some(13.0), Some(9.0)], 420.0);
        assert!((14.0..19.0).contains(&behind), "{behind}");
        // Past a tree, or over flat ground, it goes on.
        assert_eq!(gets_to([Some(12.0), None, Some(14.0), Some(300.0), Some(9.0)], 420.0), 420.0);
    }

    #[test]
    fn the_lamp_finds_the_ground_ahead() {
        let mut r = crate::recipes::from_file::<ShipLampRecipe>();
        assert!(r.bounds().iter().all(|(v, least, most)| (*least..=*most).contains(&**v)));
        // Standing, it looks nearly level; higher up it lands well ahead of her.
        assert_eq!(r.aim(1.5).0, r.tip[0]);
        for high in [10.0, 20.0, 30.0] {
            let (tip, far) = r.aim(high);
            assert!((far * tip.sin() - high).abs() < 0.01 && far * tip.cos() > 30.0, "{high}: {tip} {far}");
            assert!(tip < 0.17, "from behind, her nose hides it");
        }
        assert!((0..150).all(|h| r.aim(h as f32).1 < r.reach * 0.6));
    }

    #[test]
    fn a_slope_close_in_front_is_no_white_disc() {
        let r = crate::recipes::from_file::<ShipLampRecipe>();
        assert_eq!(r.strength(20.0, r.aim(20.0).1), r.lands[1], "over the open sea as ever");
        assert!(r.strength(20.0, 35.0) < r.lands[0] * 1.3, "{}", r.strength(20.0, 35.0));
        assert!(r.strength(20.0, 70.0) < r.lands[1] * 0.45);
        assert!((14..230).all(|m| r.strength(20.0, m as f32) <= r.strength(20.0, m as f32 + 1.0)));
        assert_eq!(r.strength(1.5, 200.0), r.lands[0]);
    }

    #[test]
    fn level_ground_before_a_parked_ship_is_lit_and_a_wall_is_no_brighter() {
        let r = crate::recipes::from_file::<ShipLampRecipe>();
        let (tip, far) = r.aim(1.5);
        let parked = r.strength(1.5, far);
        assert!(r.grazing(parked, tip.sin()) > parked * 3.0);
        assert_eq!(r.grazing(parked, 1.0), parked);
        // From the air the ground gets as much already.
        let (tip, far) = r.aim(20.0);
        assert!(r.grazing(r.strength(20.0, far), tip.sin()) < r.lands[1] * 1.1);
        assert!(r.grazing(parked, 0.0).is_finite());
    }

    #[test]
    fn no_file_can_turn_the_cone_inside_out() {
        let (r, _) = crate::recipes::read::<ShipLampRecipe>(&serde_json::json!({ "cone": [0.7, 0.05], "tip": [1.0, 0.1], "beam": 0 }));
        assert!((0..=10).all(|n| r.cone(n as f32 / 10.0).0 < r.cone(n as f32 / 10.0).1));
        let (full, none) = r.cone(0.0);
        assert!(full >= 0.0 && full < none && r.beam > 0.0 && r.aim(20.0).1.is_finite());
    }

    #[test]
    fn sand_it_grazes_does_not_dim_it_and_a_wall_does() {
        assert_eq!(stands_at(9.0, 0.27, 25.0), 25.0);
        assert_eq!(stands_at(9.0, 1.0, 25.0), 9.0);
        assert_eq!(stands_at(40.0, 1.0, 25.0), 25.0);
        let slope = stands_at(9.0, 0.45, 25.0);
        assert!(slope > 9.0 && slope < 25.0);
    }

    #[test]
    fn what_the_range_takes_is_given_back_within_reason() {
        assert!(left_of_it(20.0, 420.0) > 0.999);
        let wall = left_of_it(12.0, 12.0 * 1.15 + 1.5);
        assert!(wall > 0.3 && wall < 0.5, "{wall}");
        assert_eq!(left_of_it(30.0, 10.0), 0.25);
        assert_eq!(left_of_it(5.0, 0.0), 0.25);
    }

    #[test]
    fn a_wall_at_the_side_dims_it_and_leaves_what_is_behind() {
        let open = in_its_way(230.0, [230.0; 4]);
        assert!((open - 230.0).abs() < 0.1);
        let wall = in_its_way(230.0, [230.0, 40.0, 230.0, 230.0]);
        assert!(wall > 40.0 && wall < 80.0, "{wall}");
        assert!(in_its_way(2.0, [1.0; 4]) >= NEAREST);
        // A slope five metres off, square before it, gets what it would get further off, and no more than twice that.
        let near = in_its_way(5.0, [5.2; 4]);
        assert!((near / 5.0).powi(2) < 2.0, "{near}");
    }
}
