//! Being in a house: which room a place is in, and how light it is there.
//! `air.wesl` and `painted.wesl` ask the same questions the same way.

use bevy::camera::primitives::Aabb;
use bevy::prelude::*;

use super::day::Now;
use super::doors::Ajar;
use crate::area::{CurrentArea, HouseDef, TowerDef};
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Matches `rooms` in assets/shaders/air.wesl.
pub const MAX_ROOMS: usize = 6;
/// The tower is one room, and this is its number.
pub const TOWER: usize = MAX_ROOMS - 1;
/// What a lamp of a hundred watts gives a room by way of its walls.
const BOUNCE: f32 = 0.17;
/// How much of the sky's light comes back off the walls of a room.
const FROM_WINDOWS: f32 = 0.10;

/// Stands inside one room. From far off the walls hide it, so it is not drawn.
#[derive(Component)]
pub struct Furnishing;

/// What is inside the lighthouse. Its walls hide it, but not from everywhere.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Within {
    /// The front room: seen through its window and its door.
    Oil,
    /// The round wall behind it, and its floor: seen through the front room.
    Well,
    /// What stands and hangs in there: seen once the door is open.
    Stair,
    /// The great lens: seen from anywhere but close below.
    Lens,
}

const WITHIN: [(&str, Within); 8] = [
    ("Station_Oil_", Within::Oil),
    ("Tower_Oil_", Within::Oil),
    ("Station_Well", Within::Well),
    ("Station_Stair", Within::Stair),
    ("Tower_Stair_", Within::Stair),
    ("Station_Lamp_Weight", Within::Stair),
    ("Station_Tower_Brackets", Within::Stair),
    ("Station_Lens", Within::Lens),
];

/// Further off than this the window and the door show nothing worth drawing.
const TOWER_WITHIN: f32 = 16.0;

/// How near the middle of the house it is drawn from. Its far corner is 8 m
/// off, and at 16 m a window shows no more than its light.
const SEEN_WITHIN: f32 = 24.0;
/// With real glass in the windows (`real_windows`), which is clear up to 24 m: painted.wesl.
const CLEAR_WITHIN: f32 = 32.0;

/// The windows of the tower: which way each looks, in degrees as `faces`, and how high its middle is. TOWER_WINDOWS in blender/station.py.
const TOWER_WINDOWS: [[f32; 2]; 7] = [[238.5, 10.2], [328.5, 13.0], [58.5, 15.8], [148.5, 18.6], [238.5, 21.4], [328.5, 24.2], [148.5, 27.0]];
/// Nearer than this a window of the tower shows what is behind it, further off a painted room.
const WINDOW_WITHIN: f32 = 24.5;

/// The panes of the tower twice over: painted ones, that hide what is behind them, and clear ones. One of the two is there.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(super) enum TowerPane {
    Painted,
    Clear,
}

pub struct IndoorsPlugin;

impl Plugin for IndoorsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (find_furniture.before(super::merge::merge).run_if(resource_changed::<State<AppState>>), show_furniture).run_if(in_state(AppState::Playing)),
        );
    }
}

fn find_furniture(
    mut commands: Commands,
    area: Res<CurrentArea>,
    names: Query<&Name>,
    things: Query<(Entity, &ChildOf, &Aabb, &GlobalTransform), With<Mesh3d>>,
) {
    if area.def.house.is_none() {
        return;
    }
    let mut found = 0;
    for (thing, object, bounds, at) in &things {
        if let Some((_, within)) = names.get(object.parent()).ok().and_then(|n| WITHIN.iter().find(|(t, _)| n.starts_with(t))) {
            commands.entity(thing).insert(*within);
            continue;
        }
        // A cup may be carried out of the door.
        if names.get(object.parent()).is_ok_and(|n| super::merge::moves(&area, n.as_str())) {
            continue;
        }
        let (middle, half) = (Vec3::from(bounds.center), Vec3::from(bounds.half_extents));
        let room = |x: f32, y: f32, z: f32| area.room_at(at.transform_point(middle + half * Vec3::new(x, y, z)));
        let first = room(-1.0, -1.0, -1.0);
        // Every corner in the same room: the walls themselves reach out of it.
        let all = [-1.0, 1.0].iter().all(|x| [-1.0, 1.0].iter().all(|y| [-1.0, 1.0].iter().all(|z| room(*x, *y, *z) == first)));
        if first.is_some() && all {
            commands.entity(thing).insert(Furnishing);
            found += 1;
        }
    }
    info!("{found} things stand in the house");
}

fn show_furniture(
    area: Res<CurrentArea>,
    eye: Query<&Transform, With<PlayerCamera>>,
    mut things: Query<&mut Visibility, (With<Furnishing>, Without<Within>)>,
    mut tower_things: Query<(&mut Visibility, &Within)>,
    ajar: Res<Ajar>,
    mut was: Local<Option<bool>>,
    fresh: Query<(), Added<Furnishing>>,
    mut panes: Query<(&mut Visibility, &TowerPane), (Without<Within>, Without<Furnishing>)>,
    switches: Res<Switches>,
) {
    let (Some(house), Ok(eye)) = (&area.def.house, eye.single()) else { return };
    let clear = switches.on("real_windows");
    if let Some(tower) = &house.tower {
        for (mut seen, within) in &mut tower_things {
            let glazed = clear && matches!(within, Within::Stair | Within::Well) && tower.through_window(eye.translation);
            seen.set_if_neq(if glazed || tower.shows(*within, eye.translation, ajar.0) { Visibility::Inherited } else { Visibility::Hidden });
        }
        let pane = if clear { tower.pane(eye.translation) } else { TowerPane::Painted };
        for (mut seen, which) in &mut panes {
            seen.set_if_neq(if *which == pane { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
    let near = Vec2::from(house.middle).distance(eye.translation.xz()) < if clear { CLEAR_WITHIN } else { SEEN_WITHIN };
    if was.replace(near) == Some(near) && fresh.is_empty() {
        return;
    }
    for mut seen in &mut things {
        seen.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
    }
}

impl TowerDef {
    /// Whether an eye there can see it.
    pub(super) fn shows(&self, what: Within, eye: Vec3, ajar: bool) -> bool {
        let (sin, cos) = self.faces.to_radians().sin_cos();
        let off = Vec2::new(eye.x - self.middle[0], self.middle[1] - eye.z);
        let far = off.length();
        // Up in the lantern the hatch is open.
        let inside = self.holds(eye) || eye.y > self.ceiling - 1.0 && far < 4.5;
        let in_front = far < TOWER_WITHIN && off.x * cos + off.y * sin > self.front[1] - 0.2;
        match what {
            Within::Oil | Within::Well => inside || in_front,
            Within::Stair => inside || in_front && ajar,
            // From below, past the edge of the gallery, one sees over it.
            Within::Lens => inside || self.ceiling - eye.y < 1.35 * (far - 3.35).max(0.0),
        }
    }

    /// Whether an eye outside is near one of the windows and before it, so that it sees in.
    pub(super) fn through_window(&self, eye: Vec3) -> bool {
        TOWER_WINDOWS.iter().any(|[turn, high]| {
            let (sin, cos) = turn.to_radians().sin_cos();
            let out = Vec3::new(cos, 0.0, -sin);
            let to = eye - (Vec3::new(self.middle[0], *high, self.middle[1]) + out * 3.0);
            to.dot(out) > 0.0 && to.length() < WINDOW_WITHIN
        })
    }

    /// From within, the panes stay as they are, and from far off, where nothing can be made out through them.
    fn pane(&self, eye: Vec3) -> TowerPane {
        if !self.holds(eye) && self.through_window(eye) { TowerPane::Clear } else { TowerPane::Painted }
    }

    /// `in_tower` in air.wesl asks the same.
    fn holds(&self, p: Vec3) -> bool {
        if p.y < self.floor - 0.1 || p.y > self.ceiling {
            return false;
        }
        let (sin, cos) = self.faces.to_radians().sin_cos();
        let off = Vec2::new(p.x - self.middle[0], self.middle[1] - p.z);
        let (out, aside) = (off.x * cos + off.y * sin, (off.y * cos - off.x * sin).abs());
        let [from, to, half, top] = self.front;
        // The windows are cut deep into the wall, and low down its outer side is a wall of the front room.
        let (r, wall) = (off.length(), 3.70 - 0.0635 * (p.y - 7.10));
        r < self.radius + 0.05
            || p.y > 9.1 && r < wall - 0.30
            || out > 0.0 && out < from && r > wall - 0.06 && aside < half && p.y < top - 0.1 - 0.75 * aside
            || out > from && out < to && aside < half && p.y < top
            || out > 0.0 && out <= from && aside < self.way[0] + 0.02 && p.y < self.floor + self.way[1] + 0.02
    }

    fn for_shader(&self) -> [Vec4; 3] {
        let (sin, cos) = self.faces.to_radians().sin_cos();
        [
            Vec4::new(self.middle[0], self.middle[1], cos, sin),
            Vec4::new(self.floor - 0.1, self.ceiling, self.radius + 0.05, self.floor + self.way[1] + 0.02),
            Vec4::from(self.front),
        ]
    }
}

impl HouseDef {
    /// For the shaders. All nought where there is no tower.
    pub fn tower_for_shader(&self) -> [Vec4; 3] {
        self.tower.as_ref().map(|t| t.for_shader()).unwrap_or_default()
    }

    /// Metres east and north of the south-west corner, as the plan has them.
    fn on_plan(&self, p: Vec3) -> Vec2 {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let off = Vec2::new(p.x - self.middle[0], self.middle[1] - p.z);
        Vec2::new(off.x * cos + off.y * sin, off.y * cos - off.x * sin) + Vec2::from(self.size) * 0.5
    }

    /// Floor, ceiling and walls of that room, in square metres.
    pub fn walls_of(&self, room: usize) -> f32 {
        let [x0, x1, y0, y1] = self.rooms.get(room).copied().unwrap_or_default();
        2.0 * ((x1 - x0) * (y1 - y0) + (x1 - x0 + y1 - y0) * (self.ceiling - self.floor))
    }

    pub fn room_at(&self, p: Vec3) -> Option<usize> {
        if self.tower.as_ref().is_some_and(|t| t.holds(p)) {
            return Some(TOWER);
        }
        if p.y < self.floor - 0.1 || p.y > self.ceiling + 0.1 {
            return None;
        }
        let at = self.on_plan(p);
        self.rooms.iter().take(MAX_ROOMS).position(|[x0, x1, y0, y1]| at.x > *x0 && at.x < *x1 && at.y > *y0 && at.y < *y1)
    }

    /// For the shaders: the middle and the turn, then floor, ceiling and how
    /// many rooms, then each room measured from the middle.
    pub fn for_shader(&self) -> (Vec4, Vec4, [Vec4; MAX_ROOMS]) {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let mut rooms = [Vec4::ZERO; MAX_ROOMS];
        let half = Vec2::from(self.size) * 0.5;
        for (to, [x0, x1, y0, y1]) in rooms.iter_mut().zip(&self.rooms) {
            *to = Vec4::new(x0 - half.x, x1 - half.x, y0 - half.y, y1 - half.y);
        }
        let count = self.rooms.len().min(MAX_ROOMS) as f32;
        (Vec4::new(self.middle[0], self.middle[1], cos, sin), Vec4::new(self.floor - 0.1, self.ceiling + 0.1, count, 0.0), rooms)
    }
}

impl CurrentArea {
    pub fn room_at(&self, p: Vec3) -> Option<usize> {
        self.def.house.as_ref()?.room_at(p)
    }
}

/// The light that wanders about in each room once it is in, from the windows
/// and from whatever burns there.
pub fn room_light(area: &CurrentArea, now: &Now) -> [Vec4; MAX_ROOMS] {
    let mut out = [Vec4::ZERO; MAX_ROOMS];
    let Some(house) = &area.def.house else { return out };
    let sky = &now.sky;
    let outside = (sky.low * 0.5 + sky.mid * 1.6 + sky.horizon * 0.15) * sky.sky_light + sky.light * (now.lux / area.def.look.moon_lux) * 0.12;
    // It has been round cream walls and brown boards by then, and lost its blue.
    let grey = outside.dot(Vec3::new(0.21, 0.72, 0.07));
    let outside = outside.lerp(grey * Vec3::new(1.10, 1.0, 0.84), 0.65);
    for light in &mut out[..house.rooms.len().min(MAX_ROOMS)] {
        *light = (outside * FROM_WINDOWS).extend(1.0);
    }
    if house.tower.is_some() {
        // Little of the sky gets down there.
        out[TOWER] = (outside * FROM_WINDOWS * 0.8).extend(1.0);
    }
    let first = area.layout.beacons.len();
    for (i, lamp) in area.layout.lights.iter().enumerate().filter(|(_, l)| l.fixed) {
        let Some(room) = house.room_at(lamp.pos.into()) else { continue };
        let [x0, x1, y0, y1] = house.rooms.get(room).copied().unwrap_or([0.0, 4.0, 0.0, 6.0]);
        // The same lamp lights a cupboard better than a hall.
        let size = ((x1 - x0) * (y1 - y0) / 16.0).max(0.6).sqrt();
        let lit = now.lamps.get(first + i).copied().unwrap_or(0.0);
        out[room] += (lamp.tint() * lamp.watts / 100.0 * lit * BOUNCE / size).extend(0.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_house_knows_its_rooms() {
        let house = HouseDef {
            middle: [18.6, 33.6],
            turn: 6.0,
            size: [13.4, 9.0],
            floor: 6.8,
            ceiling: 9.4,
            rooms: vec![[0.1, 7.26, 0.1, 8.9], [7.26, 9.64, 3.92, 5.14]],
            chimney: None,
            tower: None,
        };
        // The fireplace, and the lantern outside the door: lighting design, section 2.
        assert_eq!(house.room_at(Vec3::new(12.38, 7.22, 32.54)), Some(0));
        assert_eq!(house.room_at(Vec3::new(20.89, 8.22, 32.93)), Some(1));
        assert_eq!(house.room_at(Vec3::new(16.56, 8.75, 29.04)), None);
        assert_eq!(house.room_at(Vec3::new(12.38, 11.0, 32.54)), None);
    }

    #[test]
    fn walls_hide_what_is_in_the_tower() {
        let tower = TowerDef { middle: [0.0, 0.0], floor: 6.55, ceiling: 28.95, radius: 1.95, faces: 0.0, front: [4.02, 6.5, 1.95, 11.0], way: [0.41, 2.1] };
        let sees = |x: f32, y: f32, z: f32, ajar| [Within::Oil, Within::Well, Within::Stair, Within::Lens].map(|w| tower.shows(w, Vec3::new(x, y, z), ajar));
        // On the porch, the door shut and open.
        assert_eq!(sees(8.0, 8.2, 0.0, false), [true, true, false, false]);
        assert_eq!(sees(8.0, 8.2, 0.0, true), [true, true, true, false]);
        // Behind the tower, and down at the shore.
        assert_eq!(sees(-9.0, 8.2, 3.0, true), [false, false, false, false]);
        assert_eq!(sees(40.0, 3.0, 0.0, true), [false, false, false, true]);
        // At the foot of the stair, on the gallery, and flying past.
        assert_eq!(sees(0.0, 8.2, 0.0, false), [true; 4]);
        assert_eq!(sees(3.0, 30.6, 0.0, false), [true; 4]);
        assert_eq!(sees(-8.0, 29.5, 0.0, false), [false, false, false, true]);
    }

    #[test]
    fn one_sees_through_the_windows_of_the_tower_from_near_and_only_from_outside() {
        let tower = TowerDef { middle: [17.07, 15.88], floor: 6.55, ceiling: 29.0, radius: 1.95, faces: 148.5, front: [4.02, 6.5, 1.95, 11.0], way: [0.41, 2.1] };
        // Where the owner flew when they saw books behind the glass: note 134.
        assert_eq!(tower.pane(Vec3::new(20.72, 24.76, 19.18)), TowerPane::Clear);
        assert_eq!(tower.pane(Vec3::new(17.07, 15.0, 15.88)), TowerPane::Painted, "on the stair");
        assert_eq!(tower.pane(Vec3::new(80.0, 20.0, 15.88)), TowerPane::Painted, "far off");
        // Straight before each of them, 10 m off.
        for [turn, high] in TOWER_WINDOWS {
            let (sin, cos) = turn.to_radians().sin_cos();
            assert_eq!(tower.pane(Vec3::new(17.07 + cos * 13.0, high, 15.88 - sin * 13.0)), TowerPane::Clear, "{turn} {high}");
        }
    }

    #[test]
    fn the_tower_is_a_room_all_the_way_up() {
        let tower = TowerDef { middle: [17.07, 15.88], floor: 6.55, ceiling: 29.0, radius: 1.95, faces: 148.5, front: [4.02, 6.5, 1.95, 11.0], way: [0.41, 2.1] };
        let from_door = |out: f32, up: f32| {
            let a = 148.5f32.to_radians();
            Vec3::new(17.07 + a.cos() * out, up, 15.88 - a.sin() * out)
        };
        for (out, up, inside) in [(0.0, 7.0, true), (0.0, 28.0, true), (0.0, 30.0, false), (-1.9, 20.0, true), (3.0, 7.5, true), (3.0, 8.9, false), (3.0, 10.2, true), (3.4, 10.2, false), (3.7, 8.0, true), (3.5, 12.0, false), (5.5, 9.5, true), (7.0, 7.5, false), (-3.0, 7.5, false)] {
            assert_eq!(tower.holds(from_door(out, up)), inside, "{out} m out, {up} m up");
        }
    }
}
