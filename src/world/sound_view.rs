//! Sound that can be seen: `sound see`. A sound sends out sparks to all sides, so slow that one can follow them; they bounce off
//! what really stands there, fade by what each wall swallows, and the ways that reach the ear light up. They ask the
//! same question of the same walls as the ear does: `Walls` here, the rest in the engine (`nature_sound::rays`).
//! `sound room` is an empty place high over the sea with three walls, to try it out: rock, wood and glass.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use nature_sound::rays::{AIR, Heard, Hit, Material as Stuff, Source, Spark, Tracer, World as Around};

use super::hearing::GroundMap;
use super::portal::Way;
use super::see_through::Portals;
use super::water::Sea;
use crate::area::InArea;
use crate::messages::{SoundView, ToGame, ToUi, Waves};
use crate::player::motion::LOOSE;
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// So many times slower than it is.
const SLOW: f32 = 40.0;
/// A wave is followed for so many seconds of its own time.
const LONG: f32 = 0.24;
/// And so many waves at once.
const MOST: usize = 4;
/// Seconds of its own time that a spark's tail is long, and that a wall glows where it was met.
const TAIL: f32 = 0.0016;
const GLOWS: f32 = 0.007;

/// Something sounded there, once. `loud` is 0..1.
#[derive(Message, Clone, Copy, Debug)]
pub struct Sounded {
    pub what: &'static str,
    pub at: Vec3,
    pub loud: f32,
}

/// The walls as sound meets them.
#[derive(SystemParam)]
pub struct Walls<'w, 's> {
    space: SpatialQuery<'w, 's>,
    paints: Query<'w, 's, &'static GltfMaterialName>,
    names: Query<'w, 's, &'static Name>,
    parents: Query<'w, 's, &'static ChildOf>,
    me: Query<'w, 's, Entity, With<Player>>,
    ground: Res<'w, GroundMap>,
    portals: Res<'w, Portals>,
    sea: Sea<'w>,
}

/// What a thing is made of, by the name of its paint, else by its own.
fn stuff(paint: &str, name: &str) -> Stuff {
    let has = |of: &str, words: &[&str]| words.iter().any(|w| of.contains(w));
    if has(paint, &["Glass", "Mirror", "Bottle"]) {
        Stuff::GLASS
    } else if has(paint, &["Iron", "Tin", "Brass", "Copper", "Lead", "Steel", "Metal"]) {
        Stuff::METAL
    } else if has(paint, &["Cloth", "Wool", "Rag", "Leather", "Rope", "Skin"]) {
        Stuff::CLOTH
    } else if has(paint, &["Leaf"]) {
        Stuff::LEAVES
    } else if has(paint, &["Timber", "Plank", "Bark", "Drift", "Log", "Wood", "Cork", "Paint"]) {
        Stuff::WOOD
    } else if has(name, &["Dock", "Boat", "boat", "Barrel", "Prop_", "Log", "Drift", "drift", "Porch", "Boards", "Trunk", "Tree", "Pine", "Giant", "Stump", "Wood", "Door"]) {
        Stuff::WOOD
    } else if has(name, &["Glass", "Window"]) {
        Stuff::GLASS
    } else if has(name, &["Ship", "Lab", "Robot"]) {
        Stuff::METAL
    } else {
        Stuff::ROCK
    }
}

impl Walls<'_, '_> {
    fn made_of(&self, thing: Entity, at: Vec3) -> Stuff {
        let paint = self.paints.get(thing).map_or("", |p| p.0.as_str());
        let own = self.names.get(thing).map_or("", |n| n.as_str());
        let over = self.parents.get(thing).ok().and_then(|p| self.names.get(p.parent()).ok()).map_or("", |n| n.as_str());
        if own == "Ground" || over == "Ground" || paint == "Land" {
            let c = self.ground.at(at).unwrap_or(Vec4::X);
            return if c.x > 0.5 {
                Stuff::SAND
            } else if c.y > 0.45 {
                Stuff::GRASS
            } else if c.z > 0.5 {
                Stuff::ROCK
            } else {
                Stuff::EARTH
            };
        }
        let known = stuff(paint, own);
        if known == Stuff::ROCK { stuff("", over) } else { known }
    }
}

impl Around for Walls<'_, '_> {
    fn ray(&self, from: [f32; 3], way: [f32; 3], far: f32) -> Option<Hit> {
        let (from, way) = (Vec3::from(from), Vec3::from(way));
        let ahead = Dir3::new(way).ok()?;
        let filter = SpatialQueryFilter::from_excluded_entities(self.me.iter()).with_mask(!LOOSE);
        let solid = self.space.cast_ray(from, ahead, far, true, &filter);
        // The sea is no solid thing, and still it throws sound back.
        let level = self.sea.level().unwrap_or(f32::NEG_INFINITY);
        let to_sea = (level - from.y) / way.y;
        let wet = (from.y > level && to_sea > 0.0 && to_sea < solid.map_or(far, |s| s.distance)).then_some(to_sea).filter(|d| self.sea.here(from + way * *d).is_some());
        let near = wet.or(solid.map(|s| s.distance));
        // A portal lies on a wall, so it is met before it.
        if let [Some(a), Some(b)] = self.portals.0 {
            for (one, other) in [(a, b), (b, a)] {
                if let Some((far, at, on)) = (Way { from: one, to: other }).ray(from, way, near.map_or(far, |d| (d + 0.05).min(far))) {
                    return Some(Hit { distance: far, normal: (-way).to_array(), material: Stuff::ROCK, onward: Some((at.to_array(), on.to_array())) });
                }
            }
        }
        if let Some(distance) = wet {
            return Some(Hit { distance, normal: [0.0, 1.0, 0.0], material: Stuff::WATER, onward: None });
        }
        let hit = solid?;
        // Shells of triangles may face either way.
        let normal = if hit.normal.dot(way) > 0.0 { -hit.normal } else { hit.normal };
        let normal = normal.normalize_or(-way);
        Some(Hit { distance: hit.distance, normal: normal.to_array(), material: self.made_of(hit.entity, from + way * hit.distance), onward: None })
    }
}

struct Wave {
    id: u64,
    what: &'static str,
    at: Vec3,
    loud: f32,
    /// Seconds of its own time.
    time: f32,
    sparks: Vec<Spark>,
}

#[derive(Resource)]
struct View {
    on: bool,
    only: Option<String>,
    /// Where it is listened from, when not from one's own ears.
    ear: Option<Vec3>,
    waves: Vec<Wave>,
    next: u64,
    tracer: Tracer,
    /// The room with three walls: where its floor's middle is, and how long until it claps again.
    room: Option<Vec3>,
    clap: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { on: false, only: None, ear: None, waves: Vec::new(), next: 0, tracer: Tracer::new(5), room: None, clap: 0.0 }
    }
}

#[derive(Component)]
struct Shown;
#[derive(Component)]
struct Room;

pub struct SoundViewPlugin;

impl Plugin for SoundViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<View>()
            .add_message::<Sounded>()
            .add_systems(PreUpdate, move_along)
            .add_systems(OnEnter(AppState::Building), |mut view: ResMut<View>| *view = default())
            .add_systems(Update, (asked, begin, go_on).chain().after(super::hearing::HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

/// The middle of the numbers has moved, and all this stays where it is in the land.
fn move_along(mut view: ResMut<View>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        view.waves.clear();
        view.tracer.forget();
        let view = &mut *view;
        view.ear.iter_mut().chain(&mut view.room).for_each(|at| *at -= off);
    }
}

/// The empty room stands so high over whoever asks for it, where nothing else is; and from there one sees all of it.
pub const HIGH: f32 = 240.0;
pub const LOOK_FROM: Vec3 = Vec3::new(-7.6, 4.2, -1.2);
pub const LOOK_AT: Vec3 = Vec3::new(3.0, 1.2, 0.3);
const FLOOR: Vec3 = Vec3::new(17.0, 0.2, 12.0);
const WALL: f32 = 5.0;

fn asked(
    mut commands: Commands,
    mut asks: MessageReader<ToGame>,
    mut sounds: MessageWriter<Sounded>,
    mut view: ResMut<View>,
    switches: Res<Switches>,
    eye: Single<&Transform, With<PlayerCamera>>,
    shown: Query<(), With<Shown>>,
    rooms: Query<Entity, With<Room>>,
    walls: Walls,
    (mut meshes, mut paints): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    for ask in asks.read() {
        let ToGame::Sound(how) = ask else { continue };
        if !switches.on("sound_see") {
            continue;
        }
        match how {
            SoundView::See { only } => (view.on, view.only) = (true, only.clone()),
            SoundView::Off => {
                let next = view.next;
                *view = View { next, room: view.room, ..default() };
            }
            SoundView::Ear { here } => view.ear = here.then_some(eye.translation),
            SoundView::Clap => {
                view.on = true;
                // At arm's length in front, short of any wall.
                let ahead = eye.forward();
                let far = walls.ray(eye.translation.to_array(), ahead.to_array(), 1.0).map_or(0.7, |h| (h.distance - 0.2).clamp(0.05, 0.7));
                sounds.write(Sounded { what: "clap", at: eye.translation + ahead * far, loud: 1.0 });
            }
            SoundView::Room { at } => {
                let middle = Vec3::from(*at);
                rooms.iter().for_each(|old| commands.entity(old).despawn());
                build(&mut commands, &mut meshes, &mut paints, middle);
                view.on = true;
                view.room = Some(middle);
                view.ear = Some(middle + Vec3::new(-2.5, 1.6, 2.6));
                view.clap = 2.0;
                view.waves.clear();
                view.tracer.forget();
            }
        }
    }
    if view.on && shown.is_empty() {
        let paint = paints.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, double_sided: true, fog_enabled: false, ..default() });
        let mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
        commands.spawn((InArea, Shown, Name::new("Sound_Seen"), Mesh3d(mesh), MeshMaterial3d(paint), Transform::default(), NotShadowCaster, NoFrustumCulling));
    }
}

fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, paints: &mut Assets<StandardMaterial>, middle: Vec3) {
    let mut slab = |name: &'static str, size: Vec3, at: Vec3, colour: Color| {
        let clear = colour.alpha() < 1.0;
        let paint = StandardMaterial { base_color: colour, perceptual_roughness: 0.9, reflectance: 0.2, alpha_mode: if clear { AlphaMode::Blend } else { AlphaMode::Opaque }, fog_enabled: false, ..default() };
        commands.spawn((InArea, Room, Name::new(name), Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(paints.add(paint)), Transform::from_translation(middle + at), RigidBody::Static, Collider::cuboid(size.x, size.y, size.z)));
    };
    let (x, z) = (FLOOR.x * 0.5, FLOOR.z * 0.5);
    slab("Test_Stone_Floor", FLOOR, Vec3::Y * -0.1, Color::linear_rgb(0.035, 0.037, 0.042));
    slab("Test_Stone", Vec3::new(0.3, WALL, FLOOR.z), Vec3::new(x, WALL * 0.5, 0.0), Color::linear_rgb(0.060, 0.062, 0.070));
    slab("Test_Wood", Vec3::new(FLOOR.x, WALL, 0.3), Vec3::new(0.0, WALL * 0.5, -z), Color::linear_rgb(0.085, 0.045, 0.022));
    slab("Test_Glass", Vec3::new(FLOOR.x, WALL, 0.3), Vec3::new(0.0, WALL * 0.5, z), Color::linear_rgba(0.05, 0.11, 0.13, 0.55));
}

/// A new sound sets out.
fn begin(time: Res<Time>, mut sounds: MessageReader<Sounded>, mut own: Local<Vec<Sounded>>, mut view: ResMut<View>, ear: Single<&Transform, With<PlayerCamera>>, mut ui: MessageWriter<ToUi>) {
    own.extend(sounds.read().copied());
    if !view.on {
        own.clear();
        return;
    }
    if let Some(room) = view.room {
        if ear.translation.distance(room) > 60.0 {
            (view.room, view.ear) = (None, None);
        } else {
            view.clap -= time.delta_secs();
            if view.clap <= 0.0 {
                view.clap = LONG * SLOW + 1.5;
                own.push(Sounded { what: "clap", at: room + Vec3::new(1.2, 1.5, -2.4), loud: 1.0 });
            }
        }
    }
    for s in own.drain(..) {
        if view.only.as_ref().is_some_and(|only| !s.what.contains(only.as_str())) {
            continue;
        }
        if s.what == "clap" {
            let (gain, way) = super::hearing::heard(&ear, s.at, 7.0);
            ui.write(ToUi::Sound { what: "knock_light", gain, way });
        }
        // Small ones wait until there is room; a clap makes it.
        if view.waves.len() >= MOST {
            if s.what != "clap" {
                continue;
            }
            view.waves.remove(0);
        }
        let count = if s.what == "clap" { 1600 } else { 250 + (450.0 * s.loud) as usize };
        view.next += 1;
        let id = view.next;
        let sparks = (0..count).map(|i| Spark::new(s.at.to_array(), i, count)).collect();
        view.waves.push(Wave { id, what: s.what, at: s.at, loud: s.loud.clamp(0.05, 1.0), time: 0.0, sparks });
    }
}

/// From loud to soft: nearly white, amber, red, violet, deep blue. `db` is against the sound itself one metre off.
fn colour(db: f32) -> Vec3 {
    const STEPS: [(f32, Vec3); 6] = [
        (6.0, Vec3::new(1.0, 0.92, 0.72)),
        (-6.0, Vec3::new(1.0, 0.55, 0.13)),
        (-16.0, Vec3::new(0.95, 0.16, 0.10)),
        (-26.0, Vec3::new(0.50, 0.08, 0.55)),
        (-38.0, Vec3::new(0.07, 0.10, 0.50)),
        (-56.0, Vec3::new(0.0, 0.01, 0.05)),
    ];
    let next = STEPS.iter().position(|s| db >= s.0).unwrap_or(STEPS.len());
    match next {
        0 => STEPS[0].1,
        n if n == STEPS.len() => STEPS[n - 1].1,
        n => STEPS[n].1.lerp(STEPS[n - 1].1, (db - STEPS[n].0) / (STEPS[n - 1].0 - STEPS[n].0)),
    }
}

fn db(energy: f32, far: f32) -> f32 {
    10.0 * energy.max(1e-9).log10() - 20.0 * far.max(1.0).log10()
}

/// What is drawn: all in one mesh, made anew for every picture.
#[derive(Default)]
struct Lines {
    points: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
    corners: Vec<u32>,
    eye: Vec3,
}

impl Lines {
    fn four(&mut self, corners: [Vec3; 4], a: Vec3, b: Vec3) {
        let n = self.points.len() as u32;
        self.points.extend(corners.map(|c| c.to_array()));
        self.colours.extend([a, a, b, b].map(|c| c.extend(1.0).to_array()));
        self.corners.extend([n, n + 1, n + 2, n + 2, n + 1, n + 3]);
    }

    /// From dim to bright, always broad side on, and never thinner than one can see.
    fn line(&mut self, from: Vec3, to: Vec3, a: Vec3, b: Vec3, thick: f32) {
        let wide = |p: Vec3| thick.max(p.distance(self.eye) * 0.0011);
        let across = (to - from).cross(self.eye - to).normalize_or_zero();
        let (u, v) = (across * wide(from) * 0.5, across * wide(to));
        self.four([from - u, from + u, to - v, to + v], a, b);
    }

    /// A patch flat on a wall.
    fn patch(&mut self, at: Vec3, out: Vec3, half: f32, colour: Vec3) {
        let (u, v) = out.normalize_or(Vec3::Y).any_orthonormal_pair();
        let at = at + out * 0.012;
        self.four([at - u * half, at - v * half, at + v * half, at + u * half], colour, colour);
    }

    fn ring(&mut self, at: Vec3, half: f32, colour: Vec3) {
        let (u, v) = (self.eye - at).normalize_or(Vec3::Y).any_orthonormal_pair();
        let on = |i: usize| at + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0).x * u * half + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0).y * v * half;
        for i in 0..24 {
            self.line(on(i), on(i + 1), colour, colour, 0.004);
        }
    }

    fn into_mesh(self, mesh: &mut Mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.points);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colours);
        mesh.insert_indices(Indices::U32(self.corners));
    }
}

/// The ways on which the ear hears it: what it bounced off, its energy, and the corners of the way.
fn ways(heard: &Heard, from: Vec3, ear: Vec3) -> Vec<(&'static str, f32, f32, Vec<Vec3>)> {
    let straight = if heard.bent { "round the corner" } else { "straight" };
    let first = (heard.direct.gain[1] > 1e-5).then(|| (straight, heard.direct));
    first
        .into_iter()
        .chain(heard.echoes.iter().map(|(a, name)| (*name, *a)))
        .map(|(name, a)| {
            let way = if name == "straight" { vec![from, ear] } else { vec![from, a.over.into(), ear] };
            (name, a.delay, 20.0 * a.gain[1].max(1e-6).log10(), way)
        })
        .collect()
}

fn go_on(
    time: Res<Time>,
    walls: Walls,
    mut view: ResMut<View>,
    eye: Single<&Transform, With<PlayerCamera>>,
    shown: Query<&Mesh3d, With<Shown>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut was: Local<bool>,
    mut ui: MessageWriter<ToUi>,
) {
    if !view.on {
        if std::mem::take(&mut *was) {
            ui.write(ToUi::Waves(None));
            for mesh in &shown {
                if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
                    Lines::default().into_mesh(&mut mesh);
                }
            }
        }
        return;
    }
    *was = true;
    let dt = time.delta_secs().min(0.05);
    let view = &mut *view;
    let ear = view.ear.unwrap_or(eye.translation);
    let sources: Vec<Source> = view.waves.iter().map(|w| Source { id: w.id, at: w.at.to_array() }).collect();
    view.tracer.listen(&walls, ear.to_array(), &sources, 200, dt);

    let mut lines = Lines { eye: eye.translation, ..default() };
    for wave in &mut view.waves {
        wave.time += dt / SLOW;
        let now = wave.time;
        // It is let out gently, and goes gently.
        let fade = ((LONG - now) / 0.02).clamp(0.0, 1.0);
        for spark in &mut wave.sparks {
            spark.follow(&walls, now);
            for (from, to, left) in spark.between(now - TAIL, now) {
                let c = colour(db(left[1], now * AIR)) * fade * (0.35 + 0.65 * wave.loud);
                lines.line(from.into(), to.into(), c * 0.1, c * 1.6, 0.010);
            }
            // The wall glows where it was met: more, the more of it stays there.
            for (i, turn) in spark.turns.iter().enumerate().skip(1).rev().take(3) {
                let (Some((_, out)), age) = (turn.met, now - turn.time) else { continue };
                if !(0.0..GLOWS).contains(&age) {
                    continue;
                }
                let came = spark.turns[i - 1].left[1];
                let stays = (1.0 - turn.left[1] / came.max(1e-6)).clamp(0.0, 1.0);
                let old = age / GLOWS;
                let c = colour(db(came, turn.time * AIR)) * (1.0 - old).powi(2) * (0.10 + 0.9 * stays) * fade * (0.35 + 0.65 * wave.loud);
                lines.patch(turn.at.into(), out.into(), 0.05 + 0.10 * old, c);
            }
        }
        // The ways to the ear: a thin thread as far as it has come, and a flash when it is there.
        let Some(heard) = view.tracer.heard(wave.id) else { continue };
        for (_, delay, loud, way) in ways(heard, wave.at, ear) {
            let c = colour(loud + 14.0) * fade;
            let since = now - delay;
            let glow = if since > 0.0 { (0.18 + 0.82 * (1.0 - since / 0.02).max(0.0)).max(0.0) } else { 0.22 };
            let mut gone = now * AIR;
            for w in way.windows(2) {
                let far = w[0].distance(w[1]);
                let part = (gone / far.max(1e-3)).clamp(0.0, 1.0);
                if part > 0.0 {
                    lines.line(w[0], w[0].lerp(w[1], part), c * glow, c * glow, 0.007);
                }
                gone -= far;
            }
            if (0.0..0.012).contains(&since) && view.ear.is_some() {
                lines.ring(ear, 0.16 + since * 40.0, c * (1.0 - since / 0.012) * 2.0);
            }
        }
        lines.ring(wave.at, 0.05, Vec3::new(1.0, 0.8, 0.5) * fade);
    }
    if view.ear.is_some() {
        lines.ring(ear, 0.13, Vec3::new(0.25, 0.75, 0.85));
        lines.ring(ear, 0.05, Vec3::new(0.25, 0.75, 0.85));
    }
    // A thin net on the floor of the empty room says how far a metre is.
    if let Some(room) = view.room {
        let (x, z) = (FLOOR.x as i32 / 2, FLOOR.z as i32 / 2);
        let dim = Vec3::new(0.020, 0.030, 0.036);
        for i in -x..=x {
            let at = room + Vec3::new(i as f32, 0.01, 0.0);
            lines.line(at - Vec3::Z * z as f32, at + Vec3::Z * z as f32, dim, dim, 0.004);
        }
        for i in -z..=z {
            let at = room + Vec3::new(0.0, 0.01, i as f32);
            lines.line(at - Vec3::X * FLOOR.x * 0.5, at + Vec3::X * FLOOR.x * 0.5, dim, dim, 0.004);
        }
    }
    for mesh in &shown {
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            std::mem::take(&mut lines).into_mesh(&mut mesh);
        }
    }

    // The window beside it follows the newest one.
    let tail = view.tracer.room();
    if let Some((wave, heard)) = view.waves.last().and_then(|w| Some((w, view.tracer.heard(w.id)?))) {
        let mut rows: Vec<_> = ways(heard, wave.at, ear).into_iter().map(|(name, delay, loud, _)| (name, delay * 1000.0, loud)).collect();
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        ui.write(ToUi::Waves(Some(Waves { what: wave.what, far: wave.at.distance(ear), now: wave.time * 1000.0, slow: SLOW, rows, decay: tail.decay, tail: 20.0 * tail.level[1].max(1e-5).log10(), open: tail.open })));
    }
    view.waves.retain(|w| w.time < LONG);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_wall_is_made_of() {
        assert_eq!(stuff("PBR_DarkTimber", "House"), Stuff::WOOD);
        assert_eq!(stuff("Glass_WindowPane", "House"), Stuff::GLASS);
        assert_eq!(stuff("Kerosene_Iron", ""), Stuff::METAL);
        assert_eq!(stuff("", "Dock_Plank"), Stuff::WOOD);
        assert_eq!(stuff("Rock", "Rock_12"), Stuff::ROCK);
    }

    #[test]
    fn softer_is_darker() {
        let bright = |db: f32| colour(db).element_sum();
        assert!((0..60).all(|i| bright(4.0 - i as f32) >= bright(3.0 - i as f32)), "every step down must be darker");
        assert!(bright(-80.0) < 0.1);
    }
}
