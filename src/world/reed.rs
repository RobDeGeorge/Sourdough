//! Common reed where a stream meets still water, as in `reference/reed`: straight stems close
//! together, taller than a person, long leaves that the wind has all swung to one side, plumes
//! that nod, and last year's straw among the green.
//!
//! A few small stands of some two dozen stems, made once, each drawn three ways, and set down
//! again and again along the shore beside the mouth of the stream.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::{Aabb, MeshAabb};
use bevy::camera::visibility::{NoAutoAabb, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::brook::Stream;
use super::grass::packed;
use super::heather;
use super::herbs::patchy;
use super::lights::SHADOW_ONLY;
use super::origin::Origin;
use super::painted::Painted;
use super::strewn::{number, share};
use super::tiles::{Land, Plan, Raw, SMALLEST, Square};
use crate::area::{CurrentArea, InArea};
use crate::state::AppState;
use crate::switches::Switches;

const KINDS: usize = 4;
/// Close by every leaf with its bend and the threads of the plumes, then leaves as mere blades,
/// then a few broad strokes: how far off each of them ends.
const SEEN: [f32; 3] = [9.0, 30.0, 150.0];
/// Stems in a stand, by how it is drawn, and leaves on a stem.
const STEMS: [usize; 3] = [26, 26, 13];
const LEAVES: [usize; 3] = [9, 6, 3];

const GREEN: Vec3 = Vec3::new(0.085, 0.125, 0.032);
const PALE: Vec3 = Vec3::new(0.150, 0.185, 0.060);
const YELLOW: Vec3 = Vec3::new(0.250, 0.205, 0.070);
const STRAW: Vec3 = Vec3::new(0.330, 0.275, 0.165);
const PLUME: Vec3 = Vec3::new(0.290, 0.195, 0.118);

struct Reed {
    kind: usize,
    simple: usize,
    at: Vec<[f32; 3]>,
    up: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

/// One stand, its middle at the origin; the wind has come from -x.
fn mesh(kind: usize, simple: usize) -> Mesh {
    let reed = Reed::grown(kind, simple);
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, reed.at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, reed.up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, reed.color)
        .with_inserted_indices(Indices::U32(reed.faces));
    packed(mesh, AttributeQuantization::Unorm8)
}

impl Reed {
    fn grown(kind: usize, simple: usize) -> Self {
        let mut reed = Self { kind, simple, at: vec![], up: vec![], color: vec![], faces: vec![] };
        for n in 0..STEMS[simple] {
            reed.stem(n);
        }
        reed
    }

    /// The same number for the same stem, however simply it is drawn.
    fn luck(&self, stem: usize, what: u32) -> f32 {
        share(number(stem as i32, self.kind as i32, 0x4EED_00 + what))
    }

    fn stem(&mut self, n: usize) {
        // Evenly over a round patch, never in rings.
        let out = ((n as f32 + 0.5) / 26.0).sqrt() * (0.58 + 0.16 * self.luck(n, 0));
        let round = n as f32 * 2.399_963 + self.luck(n, 1) * 0.9;
        let foot = Vec3::new(round.cos() * out, -0.12, round.sin() * out);
        // Lower at the rim. One in five is last year's: bare, pale and leaning.
        let old = self.luck(n, 2) < 0.20;
        let high = (1.55 + 0.75 * self.luck(n, 3)) * (1.0 - 0.28 * (out / 0.74).powi(2)) * if old { 0.88 } else { 1.0 };
        let tilt = if old { 0.10 + 0.32 * self.luck(n, 4).powi(2) } else { 0.09 };
        let way = self.luck(n, 5) * TAU;
        let lean = Vec3::new(way.cos() * tilt + 0.05, 0.0, way.sin() * tilt);
        let bow = 0.10 + 0.10 * self.luck(n, 6);
        let on = |t: f32| foot + Vec3::Y * high * t + lean * high * t + Vec3::X * bow * high * t * t * 0.6;
        let own = self.luck(n, 7);
        let tint = if old { STRAW * (0.78 + 0.34 * own) } else { GREEN.lerp(PALE, own).lerp(YELLOW, if own > 0.82 { 0.5 } else { 0.0 }) };

        let bits = [4, 2, 1][self.simple];
        let thick = [0.0048, 0.0062, 0.0130][self.simple];
        // Seen from any side it has some width: two strips crosswise, further off one.
        for across in [Vec3::Z, Vec3::X].into_iter().take(if self.simple == 2 { 1 } else { 2 }) {
            for i in 0..bits {
                let (a, b) = (i as f32 / bits as f32, (i + 1) as f32 / bits as f32);
                let first = self.at.len() as u32;
                for (t, side) in [(a, -1.0), (a, 1.0), (b, -1.0), (b, 1.0)] {
                    let round = (across * side + Vec3::Y * 0.4).normalize();
                    self.point(on(t) + across * side * thick * (1.15 - 0.6 * t), round, STRAW.lerp(tint, 0.35 + 0.5 * t), high * t);
                }
                self.faces.extend([first, first + 1, first + 2, first + 1, first + 3, first + 2]);
            }
        }
        let plume = self.luck(n, 8) < if old { 0.35 } else { 0.55 };
        if !old {
            let many = LEAVES[self.simple];
            for k in 0..many {
                let salt = 20 + k as u32 * 4;
                let t = 0.20 + (0.93 - 0.20) * (k as f32 + 0.3 + 0.5 * self.luck(n, salt)) / many as f32;
                // In two rows, but the wind has turned most of them away from it.
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let turn = side * (0.35 + 0.95 * self.luck(n, salt + 1));
                let long = (0.34 + 0.20 * self.luck(n, salt + 2)) * (1.0 - 0.35 * (t - 0.55).abs());
                // The lowest have withered.
                let dry = ((0.42 - t) * 4.0 + self.luck(n, salt + 3) * 0.7 - 0.35).clamp(0.0, 1.0);
                self.leaf(on(t), turn, long, tint.lerp(STRAW * 0.8, dry), dry, high * t);
            }
        }
        if plume {
            self.plume(n, on(0.985), (on(1.0) - on(0.95)).normalize_or(Vec3::Y), high, old);
        }
    }

    /// Up from the stem first, then over and down under its own weight, drawn out to a point.
    fn leaf(&mut self, from: Vec3, turn: f32, long: f32, tint: Vec3, dry: f32, high: f32) {
        let flat = Vec3::new(turn.cos(), 0.0, turn.sin());
        let across = Vec3::new(-flat.z, 0.0, flat.x);
        let steps = [4, 2, 1][self.simple];
        let wide = [0.0125, 0.0145, 0.026][self.simple];
        let path = |u: f32| from + flat * long * (u * 0.92 - 0.10 * u * u) + Vec3::Y * long * ((0.78 - 0.9 * dry) * u - (0.62 + 0.3 * dry) * u * u);
        let half = |u: f32| wide * ((u + 0.10) * 6.0).min(1.0) * (1.0 - u).powf(0.7);
        let normal = |u: f32| (Vec3::Y * 0.8 - flat * (0.55 - 0.9 * u)).normalize();
        let first = self.at.len() as u32;
        for i in 0..steps {
            let u = i as f32 / steps as f32;
            // One stroke is broadest where it leaves the stem, or it would hardly be seen.
            let half = if self.simple == 2 { wide } else { half(u) };
            for side in [-1.0, 1.0] {
                self.point(path(u) + across * side * half, (normal(u) + across * side * 0.3).normalize(), tint * (0.86 + 0.24 * u), high);
            }
        }
        self.point(path(1.0), normal(1.0), tint * 1.12, high + long * 0.3);
        let steps = steps as u32;
        for i in 0..steps - 1 {
            let a = first + i * 2;
            self.faces.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
        self.faces.extend([first + steps * 2 - 2, first + steps * 2 - 1, first + steps * 2]);
    }

    /// A soft spindle of very many hairs all round a nodding stalk, swept forward along it and
    /// blown over to the lee: each one sliver, so that none of them shows a shape of its own.
    fn plume(&mut self, n: usize, from: Vec3, ahead: Vec3, high: f32, old: bool) {
        let long = 0.22 + 0.12 * self.luck(n, 9);
        let (hairs, wide) = [(140, 0.0016), (24, 0.0058), (4, 0.022)][self.simple];
        let tint = PLUME.lerp(STRAW, if old { 0.65 } else { 0.30 * self.luck(n, 10) });
        let spine = |u: f32| from + ahead * long * u + (Vec3::X * 0.42 - Vec3::Y * 0.24) * long * u * u;
        for k in 0..hairs {
            let salt = 60 + k as u32 * 3;
            let (a, b, c) = (self.luck(n, salt), self.luck(n, salt + 1), self.luck(n, salt + 2));
            let u = (k as f32 + a) / hairs as f32 * 0.94;
            let on = (spine(u + 0.05) - spine(u)).normalize_or(ahead);
            // All round, one after the other by the golden angle.
            let round = k as f32 * 2.399_963 + b;
            let side = on.cross(Vec3::Z).normalize_or(Vec3::X);
            let out = side * round.cos() + on.cross(side) * round.sin();
            // Fullest a third of the way up, drawn out to a point.
            let full = (0.30 + 2.6 * u).min(1.0) * (1.0 - u).powf(0.55) + 0.12;
            let reach = long * 0.40 * full * (0.65 + 0.6 * c);
            let way = (on * 1.05 + out * (0.34 + 0.38 * c) + Vec3::X * 0.28).normalize();
            let tip = spine(u) + way * reach - Vec3::Y * reach * 0.16;
            let across = way.cross(out).normalize_or(Vec3::Z) * wide;
            // Lit as one soft body, a little deeper towards the stalk.
            let normal = (out * 0.7 + Vec3::Y * 0.55).normalize();
            let shade = tint * (0.70 + 0.45 * c);
            let first = self.at.len() as u32;
            for (at, light) in [(spine(u) - across, 0.62), (spine(u) + across, 0.62), (tip, 1.15)] {
                self.point(at, normal, shade * light, high);
            }
            self.faces.extend([first, first + 1, first + 2]);
        }
    }

    /// `high` above the ground: it is dark down between the stems, and moves more at the top.
    fn point(&mut self, at: Vec3, normal: Vec3, color: Vec3, high: f32) {
        let rim = (at.xz().length() / 0.8).min(1.0);
        let open = ((high - 0.15) / 1.1).clamp(0.0, 1.0).max(rim * 0.45);
        let c = color * (0.28 + 0.72 * open);
        self.at.push(at.to_array());
        self.up.push(normal.to_array());
        self.color.push([c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), 0.15 * (high / 2.2).clamp(0.0, 1.0).powi(2)]);
    }
}

pub struct ReedPlugin;

impl Plugin for ReedPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Reeds>())
            .add_systems(OnEnter(AppState::Building), begin)
            .add_systems(Update, set_down.run_if(resource_exists::<Reeds>.and_then(resource_exists::<Land>).and_then(resource_exists::<CurrentArea>)));
    }
}

#[derive(Resource)]
struct Reeds {
    shapes: Vec<[(Option<Aabb>, Handle<Mesh>); 3]>,
    paint: Handle<Painted>,
    /// Still to be set down, by the square of land they stand on; none until the plan has come.
    left: Option<Vec<(Square, Vec<Place>)>>,
}

/// Where a stand would like to be: its middle (x and z), before anybody knows how high the ground is.
#[derive(Debug, Clone, Copy)]
struct Place {
    at: Vec2,
    kind: usize,
    turn: f32,
    size: f32,
}

fn begin(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, mut meshes: ResMut<Assets<Mesh>>, mut painted: ResMut<Assets<Painted>>) {
    if !area.def.tiles || !switches.on("reeds") {
        return;
    }
    let shapes = (0..KINDS)
        .map(|kind| {
            [0, 1, 2].map(|simple| {
                let mesh = mesh(kind, simple);
                (mesh.get_aabb(), meshes.add(mesh))
            })
        })
        .collect();
    commands.insert_resource(Reeds { shapes, paint: heather::paint(&area, &mut painted), left: None });
}

/// The square of land that holds a place.
fn square(at: Vec2) -> Square {
    let cell = (at / SMALLEST as f32).floor().as_ivec2();
    Square { wide: SMALLEST, x: cell.x, y: -cell.y - 1 }
}

/// A square at a time, as its ground comes.
fn set_down(mut commands: Commands, mut reeds: ResMut<Reeds>, land: Res<Land>, plans: Res<Assets<Plan>>, raws: Res<Assets<Raw>>, origin: Res<Origin>) {
    let Some(plan) = plans.get(&land.plan) else { return };
    let Reeds { shapes, paint, left } = &mut *reeds;
    let left = left.get_or_insert_with(|| {
        let mut all: Vec<(Square, Vec<Place>)> = vec![];
        for place in plan.streams.iter().flat_map(|s| beside(s, &plan.ways)) {
            let s = square(place.at);
            match all.iter_mut().find(|a| a.0 == s) {
                Some(a) => a.1.push(place),
                None => all.push((s, vec![place])),
            }
        }
        all
    });
    if left.is_empty() {
        commands.remove_resource::<Reeds>();
        return;
    }
    let Some((k, points)) = left.iter().enumerate().find_map(|(k, (s, _))| Some((k, land.points(plan, &raws, *s)?))) else { return };
    let (s, places) = left.swap_remove(k);
    let middle = origin.here(IVec2::ZERO);
    let mut many = 0;
    for p in places {
        let ground = points.spot(p.at - s.least().as_vec2(), SMALLEST as f32, plan.patch);
        if !likes(ground.high, p.at) {
            continue;
        }
        many += 1;
        let at = Transform {
            translation: Vec3::new(p.at.x + middle.x, ground.high, p.at.y + middle.y),
            rotation: Quat::from_rotation_y(p.turn),
            scale: Vec3::new(p.size, p.size * if ground.high > 0.25 { 0.82 } else { 1.0 }, p.size),
        };
        // The simplest shape throws the shadow of all of them, near by.
        let drawn = [(0, 0.0, SEEN[0], false), (1, SEEN[0], SEEN[1], false), (2, SEEN[1], SEEN[2], false), (2, 0.0, 32.0, true)];
        for (simple, from, to, shadow) in drawn {
            let (size, mesh) = &shapes[p.kind][simple];
            let mut part = commands.spawn((InArea, Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), at, VisibilityRange::abrupt(from, to)));
            if let Some(size) = size {
                part.insert((*size, NoAutoAabb));
            }
            if shadow { part.insert(SHADOW_ONLY) } else { part.insert(NotShadowCaster) };
        }
    }
    info!("reeds: {many} stands on one square");
}

/// From a little above high water down to where it is knee-deep at low; ragged, not along a height.
fn likes(high: f32, at: Vec2) -> bool {
    let ragged = (patchy(at.x / 2.3, at.y / 2.3, 91) - 0.5) * 0.3;
    (-0.62..0.42).contains(&(high + ragged))
}

/// To both sides of the mouth in beds with gaps between them, clear of the running water and of paths.
fn beside(s: &Stream, ways: &[Vec2]) -> Vec<Place> {
    // Metres between two stands, how far they go to either side and past the end, and what the stream keeps.
    const APART: f32 = 0.78;
    const WIDE: f32 = 15.0;
    const ON: f32 = 7.0;
    const FREE: f32 = 2.3;
    let Some(mouth) = s.mouth else { return vec![] };
    let from = mouth.saturating_sub(24);
    let (Some(a), Some(b)) = (s.line.get(from), s.line.last()) else { return vec![] };
    let (a, b) = (a.xz(), b.xz());
    let ahead = (b - a).normalize_or(Vec2::X);
    let side = ahead.perp();
    let (long, rows) = (((b - a).length() + ON) / APART, (WIDE / APART) as i32);
    let mut all = vec![];
    for i in 0..long as i32 {
        for j in -rows..=rows {
            let luck = |what: u32| share(number(i, j, 0x4EED_B0 + what));
            let off = Vec2::new(luck(0), luck(1)) - 0.5;
            let at = a + (ahead * (i as f32 + off.x * 0.8) + side * (j as f32 + off.y * 0.8)) * APART;
            // Dense beds; they thin out over half a metre, and go no further than they would by themselves.
            let bed = patchy(at.x / 4.6, at.y / 4.6, 57) - 0.18 * (j as f32 / rows as f32).powi(2);
            if luck(2) > ((bed - 0.36) * 7.0).clamp(0.0, 0.94) {
                continue;
            }
            let free = |p: Vec2, room: f32| p.distance_squared(at) > room * room;
            if s.line[from..].iter().all(|p| free(p.xz(), FREE + 0.5 * luck(3))) && ways.iter().all(|w| free(*w, 2.2)) {
                // All swung about one way, as the wind has them.
                all.push(Place { at, kind: number(i, j, 0x4EED) as usize % KINDS, turn: (luck(4) - 0.5) * 1.5 - 0.6, size: 0.82 + 0.34 * luck(5) });
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::super::brook::Still;
    use super::*;

    #[test]
    fn tall_and_all_swung_one_way() {
        for kind in 0..KINDS {
            let reed = Reed::grown(kind, 0);
            let high = reed.at.iter().map(|p| p[1]).fold(0.0, f32::max);
            assert!((1.8..2.9).contains(&high), "kind {kind} is {high} m high");
            let top: Vec<f32> = reed.at.iter().filter(|p| p[1] > 1.0).map(|p| p[0]).collect();
            assert!(top.iter().sum::<f32>() / top.len() as f32 > 0.1, "it does not lean away from the wind");
            assert!(reed.at.iter().chain(&reed.up).flatten().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn it_costs_less_further_off() {
        for kind in 0..KINDS {
            let [a, b, c] = [0, 1, 2].map(|simple| Reed::grown(kind, simple).faces.len() / 3);
            assert!(a < 4200 && b < 1200 && c < 120, "{a} {b} {c}");
        }
    }

    #[test]
    fn beds_leave_the_stream_and_the_path_free() {
        let line: Vec<Vec3> = (0..200).map(|i| Vec3::new(i as f32 * 0.25, 1.0 - i as f32 * 0.005, 0.0)).collect();
        let s = Stream { mouth: Some(120), deep: vec![], pool: Still { middle: Vec3::ZERO, edge: vec![], rings: vec![] }, spring: None, line };
        let ways: Vec<Vec2> = (0..20).map(|i| Vec2::new(38.0, i as f32 * 1.5 - 14.0)).collect();
        let all = beside(&s, &ways);
        assert!((60..500).contains(&all.len()), "{} stands", all.len());
        assert!(all.iter().all(|p| (p.at.x > 50.0 || p.at.y.abs() > 2.2) && ways.iter().all(|w| w.distance(p.at) > 2.1)));
        assert!(all.iter().any(|p| p.at.y > 4.0) && all.iter().any(|p| p.at.y < -4.0), "all on one side");
    }

    #[test]
    fn a_place_is_on_its_own_square() {
        for at in [Vec2::new(118.0, 140.0), Vec2::new(-3.0, 31.9), Vec2::new(0.0, -64.0)] {
            let on = at - square(at).least().as_vec2();
            assert!(on.min_element() >= 0.0 && on.max_element() < SMALLEST as f32, "{at} is at {on}");
        }
    }
}
