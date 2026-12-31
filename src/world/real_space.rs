//! Sound in the real place, switch `real_space`: every sound that has a place takes the ways it really would, off the walls that
//! really stand there. The engine finds them (`nature_sound::rays`); here is what it asks the world, and who sounds where.
//! What it found goes to `nature.rs` as `ToUi::Ways`.

use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use nature_sound::Paths;
use nature_sound::rays::{Hit, Material as Stuff, Source, Tracer, World as Around};

use super::hearing::GroundMap;
use super::portal::Way;
use super::see_through::Portals;
use super::water::Sea;
use crate::area::CurrentArea;
use crate::messages::{ToUi, Ways, WayTo};
use crate::player::motion::LOOSE;
use crate::player::{Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// Questions to the world for every picture, and how often a second what was found is passed on.
const RAYS: usize = 110;
/// Milliseconds a picture they may take: where a ray is dear, fewer are asked, and what is heard settles a little later.
const MAY_TAKE: f32 = 0.38;
const RATE: f32 = 20.0;
/// What sounded once is followed for so many seconds: by then its echoes are over.
const ONCE: f32 = 1.6;
/// Nothing further off is followed, and no more than so many, the nearest first.
const FAR: f32 = 150.0;
const MOST: usize = 12;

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
    area: Res<'w, CurrentArea>,
    sea: Sea<'w>,
}

/// The walls of a room people live in, with all that stands before them: curtains, beds, shelves, a rug. The rays meet only the
/// bare walls, and a room of bare walls rings like an empty one.
const HOME: Stuff = Stuff { name: "wall", swallows: [0.15, 0.22, 0.28], rough: 0.6, lets: [0.30, 0.12, 0.05], skin: 0 };

/// All of the ship is one skin.
pub(super) const SHIP: u32 = 1;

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
    fn made_of(&self, thing: Entity, at: Vec3, before: Vec3) -> Stuff {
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
        let known = if known == Stuff::ROCK { stuff("", over) } else { known };
        // A wall is met on its face: a hand's breadth into the room says which room it is. The tower is bare stone.
        let lived_in = |at: Vec3| self.area.room_at(at).is_some_and(|room| room != super::indoors::TOWER);
        // One hears a little through the house's walls and roof, which throw back as much as they did; the tower's are a metre of stone.
        let house = ["House_Walls", "House_Roof", "Slates_House"].iter().any(|n| own.starts_with(n) || over.starts_with(n));
        let known = if house { Stuff { lets: HOME.lets, ..known } } else { known };
        // She is solid in a dozen full bodies that reach into one another: one skin all the same.
        if own.starts_with("Ship_") || over.starts_with("Ship_") {
            return Stuff { skin: SHIP, ..known };
        }
        if known != Stuff::GLASS && lived_in(at + before * 0.1) { HOME } else { known }
    }
}

impl Walls<'_, '_> {
    /// Whether that lies in water, by a hand's breadth or more.
    fn sunk(&self, at: Vec3) -> bool {
        self.sea.here(at).is_some_and(|(_, level)| at.y < level - 0.08)
    }
}

impl Around for Walls<'_, '_> {
    fn portals(&self) -> [Option<([f32; 3], [f32; 3])>; 2] {
        let [Some(a), Some(b)] = self.portals.0 else { return [None; 2] };
        let before = |p: super::portal::Portal| (p.at + p.out() * 0.2).to_array();
        [Some((before(a), before(b))), Some((before(b), before(a)))]
    }

    fn ray(&self, from: [f32; 3], way: [f32; 3], far: f32) -> Option<Hit> {
        let (from, way) = (Vec3::from(from), Vec3::from(way));
        let ahead = Dir3::new(way).ok()?;
        let filter = SpatialQueryFilter::from_excluded_entities(self.me.iter()).with_mask(!LOOSE);
        let solid = self.space.cast_ray(from, ahead, far, false, &filter);
        // From inside something, the cockpit, its far wall counts. The sea is no solid thing, and still it throws sound back.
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
        Some(Hit { distance: hit.distance, normal: normal.to_array(), material: self.made_of(hit.entity, from + way * hit.distance, normal), onward: None })
    }
}

/// What goes on sounding in one place, by a number of its own: said again as long as it is so.
#[derive(Resource, Default)]
pub struct Lasting(HashMap<u64, (Vec3, f32)>);

pub const FIRE: u64 = 1;
pub const FEET: u64 = 2;
/// The smith's hearth.
pub const FORGE: u64 = 3;
/// The nearest portal that stands open.
pub const GATE: u64 = 4;
/// Birds are numbered from here, by their trees; what sounds once from far above.
pub const BIRDS: u64 = 1 << 32;
pub const ONCES: u64 = 1 << 40;

impl Lasting {
    pub fn say(&mut self, id: u64, at: Vec3) {
        self.0.insert(id, (at, 0.5));
    }

    pub fn at(&self, id: u64) -> Option<Vec3> {
        self.0.get(&id).map(|l| l.0)
    }
}

#[derive(Resource)]
struct Space {
    tracer: Tracer,
    once: Vec<(u64, Vec3, f32)>,
    next: u64,
    wait: f32,
    was: bool,
    /// Milliseconds for one ray, as it has been lately.
    dear: f32,
    /// Milliseconds, pictures, rays: for the log.
    cost: (f32, u32, u64),
}

/// When it is worked out on which ways everything is heard.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Follows;

pub struct RealSpacePlugin;

impl Plugin for RealSpacePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Space { tracer: Tracer::new(17), once: Vec::new(), next: ONCES, wait: 0.0, was: false, dear: 0.007, cost: (0.0, 0, 0) })
            .init_resource::<Lasting>()
            .add_message::<Sounded>()
            .add_systems(OnEnter(AppState::Building), |mut space: ResMut<Space>, mut lasting: ResMut<Lasting>| {
                space.tracer.forget();
                space.once.clear();
                lasting.0.clear();
            })
            .add_systems(PreUpdate, move_along)
            // When all that sounds in this picture has said so: its ways must be known as it begins.
            .add_systems(PostUpdate, (super::hearing::also_seen, follow.in_set(Follows)).chain().run_if(in_state(AppState::Playing)));
    }
}

/// The middle of the numbers has moved: what was found is found anew.
fn move_along(mut space: ResMut<Space>, mut lasting: ResMut<Lasting>, mut shifts: MessageReader<super::origin::Shifted>) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        space.tracer.forget();
        space.once.iter_mut().for_each(|o| o.1 -= off);
        lasting.0.values_mut().for_each(|l| l.0 -= off);
    }
}

fn follow(
    time: Res<Time>,
    switches: Res<Switches>,
    walls: Walls,
    ear: Single<&Transform, With<PlayerCamera>>,
    mut space: ResMut<Space>,
    mut lasting: ResMut<Lasting>,
    mut sounds: MessageReader<Sounded>,
    mut ui: MessageWriter<ToUi>,
) {
    let space = &mut *space;
    if !switches.on("real_space") {
        sounds.clear();
        if std::mem::take(&mut space.was) {
            space.once.clear();
            ui.write(ToUi::Ways(None));
        }
        return;
    }
    space.was = true;
    let dt = time.delta_secs();
    let ear = ear.translation;
    lasting.0.retain(|_, l| {
        l.1 -= dt;
        l.1 > 0.0
    });
    space.once.retain_mut(|o| {
        o.2 -= dt;
        o.2 > 0.0
    });
    let mut new = false;
    for s in sounds.read().filter(|s| s.what != "step") {
        space.next += 1;
        space.once.push((space.next, s.at, ONCE));
        new = true;
    }
    let mut sources: Vec<Source> = lasting.0.iter().map(|(id, l)| (*id, l.0)).chain(space.once.iter().map(|o| (o.0, o.1))).filter(|(_, at)| at.distance(ear) < FAR).map(|(id, at)| Source { id, at: at.to_array() }).collect();
    sources.sort_by(|a, b| Vec3::from(a.at).distance_squared(ear).total_cmp(&Vec3::from(b.at).distance_squared(ear)));
    sources.truncate(MOST);
    let (began, asked) = (std::time::Instant::now(), space.tracer.asked);
    let rays = ((MAY_TAKE / space.dear) as usize).clamp(24, RAYS);
    space.tracer.listen(&walls, ear.to_array(), &sources, rays, dt);
    let took = began.elapsed().as_secs_f32() * 1000.0;
    // One picture in which the processor was wanted elsewhere says little.
    let dear = (took / rays as f32).min(space.dear * 2.0);
    space.dear = (space.dear + (dear - space.dear) * 0.05).max(1e-4);
    space.cost.0 += took;
    space.cost.1 += 1;
    space.cost.2 += space.tracer.asked - asked;
    if space.cost.1 == 300 {
        let (ms, n, rays) = std::mem::take(&mut space.cost);
        debug!("real space: {:.3} ms a picture, {:.2} us a ray, {} sources, {:?}", ms / n as f32, ms * 1000.0 / rays.max(1) as f32, sources.len(), space.tracer.room());
    }
    space.wait -= dt;
    // A new sound cannot wait: its ways have to be there before it begins.
    if space.wait > 0.0 && !new {
        return;
    }
    space.wait = 1.0 / RATE;
    let dives = walls.sunk(ear);
    // `below.rs` takes away what water takes, from everything: only what sounds in the water itself is to be told here.
    let below = switches.on("ears_under_water");
    let ways = sources.iter().filter_map(|s| Some(WayTo { id: s.id, off: (Vec3::from(s.at) - ear).to_array(), paths: {
        let paths = Paths::from(space.tracer.heard(s.id)?);
        // What splashes is at the face of the water, and heard above and below.
        let sunk = || walls.sunk(Vec3::from(s.at) - Vec3::Y * 0.3);
        match (dives, below) {
            (false, _) => paths,
            (true, false) => paths.under_water(sunk()),
            (true, true) => if sunk() { paths.beneath() } else { paths },
        }
    } })).collect();
    ui.write(ToUi::Ways(Some(Ways { ways, room: space.tracer.room() })));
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
}
