//! Where one kind of ground meets another there is a step, never a painted
//! line. When an area is built the land tool's ground is cut finer along every
//! border and given shape: turf stands proud of whatever it grows over and
//! hangs over its own edge, sand drifts against rock and is pushed up beside a
//! path, and chips of stone gather along the feet of rocks.
//!
//! Only what is drawn changes. What you walk on is still the land tool's
//! ground: nothing here moves it more than a few centimetres, and nearly
//! always up, so things may settle a little into the turf but never float.
//!
//! Where the borders run is worked out here alone. The shader reads it from
//! the ground's uvs: metres inside the turf, metres inside the path; metres
//! inside the rock, and below zero where it is the bare earth under a lip of
//! turf. `Joins` in painted.wesl is the other end.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::ecs::relationship::Relationship;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::lights::SHADOW_ONLY;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use crate::world::layers::Layer;
use crate::area::{CurrentArea, FIRST_SPAWN, InArea};
use crate::state::AppState;
use crate::switches::Switches;
use crate::world::origin::Origin;

/// Pieces to a side of a triangle that has a border in it. They are half a
/// metre, so this makes twelve centimetres.
const PIECES: usize = 4;
/// Borders further than this from where the player starts are left as they came:
/// nobody walks there.
const NEAR: f32 = 46.0;
/// Borders of paths and rock are cut as fine as those of turf only this near.
const CLOSE: f32 = 26.0;
/// Borders shape the ground this far to either side.
const REACH: f32 = 0.60;
/// Stones are gathered into patches this wide. In the browser every piece that
/// is drawn costs more than the points in it.
const PATCH: f32 = 20.0;

/// The ground, once its edges have been given shape. Grass grows on it then.
#[derive(Component)]
pub struct Shaped {
    /// Along the lips of the turf: where, and which way is out.
    pub lips: Vec<(Vec3, Vec3)>,
    /// The triangles from here on are the faces under the lips.
    pub faces_from: usize,
    /// All of it in one, for whatever grows on it. What is drawn is in squares.
    pub whole: Handle<Mesh>,
}

/// A piece of the ground made here, so that it is not taken for the ground as it came.
#[derive(Component)]
struct Square;

/// Round where the player starts, this many squares each way, this wide. All
/// that lies outside them is one more piece. Smaller squares were slower.
const SQUARES: i32 = 1;
const SQUARE: f32 = 48.0;
/// Squares reach this far into each other, so that a finely cut one and a plain
/// one leave no crack between them.
const OVERLAP: f32 = 0.5;
/// Squares whose middle is further off than this are drawn as the land tool
/// made them, but for the step at the edge of the turf.
const FINE: f32 = 60.0;
/// How far the ground that throws the shadows lies below the one you see, or it
/// would shade what is worn down into it.
const LOWER: f32 = 0.12;

pub struct EdgesPlugin;

impl Plugin for EdgesPlugin {
    fn build(&self, app: &mut App) {
        // After everything that reads the ground as it came has done so.
        app.add_systems(Update, shape.run_if(resource_exists::<CurrentArea>.and_then(not(in_state(AppState::Loading)))));
    }
}

fn shape(
    mut commands: Commands,
    parts: Query<(Entity, &ChildOf, &Mesh3d, &MeshMaterial3d<Painted>, &Transform, &GlobalTransform), (Added<MeshMaterial3d<Painted>>, Without<Shaped>, Without<Square>)>,
    names: Query<&Name>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    (area, switches, origin): (Res<CurrentArea>, Res<Switches>, Res<Origin>),
) {
    let ground = parts.iter().find(|(_, of, ..)| names.get(of.get()).is_ok_and(|n| n.as_str() == "Ground"));
    let Some((part, node, mesh, paint, place, stands)) = ground else { return };
    let began = bevy::platform::time::Instant::now();
    let cut = meshes.get(&mesh.0).and_then(|m| super::cellar::opened(m, stands, &area, &switches, &origin));
    if cut.is_some() {
        info!("edges: the land came before the cellar, so the shaft is opened here");
    }
    let whole = cut.map_or_else(|| mesh.0.clone(), |m| meshes.add(m));
    let Some(land) = meshes.get(&whole).and_then(Land::read) else {
        warn!("the ground has no paint to find edges in");
        commands.entity(part).insert(Shaped { lips: default(), faces_from: usize::MAX, whole });
        return;
    };
    let before = land.points.len();
    let sea = area.def.water_level_y.unwrap_or(-1000.0);
    let middle = area.layout.spawns.get(FIRST_SPAWN).map_or(Vec2::ZERO, |s| Vec3::from(s.pos).xz());
    let plain = land.clone().shaped(sea, middle, false);
    let shaped = land.shaped(sea, middle, true);
    let stones = shaped.stones();
    let (points, faces_from) = (shaped.points.len(), shaped.faces_from);
    let lips = shaped.lips.clone();
    let edge = lips.len();
    let mut many = 0;
    let mut show = |shape: &Shape, inside: bool, seen: Option<VisibilityRange>| {
        for square in shape.squares(middle, inside) {
            many += 1;
            // No `InArea`: it goes when the ground it hangs under goes.
            let mut piece = commands.spawn((Square, ChildOf(node.parent()), Mesh3d(meshes.add(square)), paint.clone(), *place, NotShadowCaster));
            if let Some(seen) = &seen {
                piece.insert(seen.clone());
            }
        }
    };
    let seen = |from, to| Some(VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) });
    show(&shaped, false, None);
    show(&shaped, true, seen(0.0, FINE));
    show(&plain, true, seen(FINE, 10_000.0));
    // The ground as it came throws the shadows, unseen: about a millisecond less.
    // The gulls find the ground by this copy, so its mesh must stay readable.
    let low = Transform { translation: place.translation - Vec3::Y * LOWER, ..*place };
    commands.spawn((Square, ChildOf(node.parent()), Mesh3d(whole), paint.clone(), low, SHADOW_ONLY));
    let whole = meshes.add(shaped.mesh());
    commands.entity(part).remove::<Mesh3d>().insert(Shaped { lips, faces_from, whole });

    let material = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, ..default() },
        extension: if area.def.tiles { PaintedLight::tidal(&area, Kind::Rock) } else { PaintedLight::new(&area, Kind::Rock) },
    });
    let mut pebbled = 0;
    for ((x, z), heap) in stones {
        pebbled += heap.positions.len();
        commands.spawn((
            (InArea, Layer::Rocks),
            NotShadowCaster,
            Mesh3d(meshes.add(heap.mesh())),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * PATCH),
            VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, 17.0) },
        ));
    }
    info!("edges: ground {before} points, now {points} in {many} squares; {pebbled} in loose stones, {} pieces of lip; {} ms", edge, began.elapsed().as_millis());
}

fn hash2(p: Vec2) -> f32 {
    let part = |x: f32| x - x.floor();
    let q = Vec3::new(part(p.x * 0.1031), part(p.y * 0.1031), part(p.x * 0.1031));
    let q = q + q.dot(Vec3::new(q.y, q.z, q.x) + 33.33);
    part((q.x + q.y) * q.z)
}

/// `noise2` in air.wesl, so that borders run where they always have.
fn noise2(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i).lerp(hash2(i + Vec2::X), u.x);
    let b = hash2(i + Vec2::Y).lerp(hash2(i + Vec2::ONE), u.x);
    a.lerp(b, u.y) * 2.0 - 1.0
}

fn fbm2(p: Vec2) -> f32 {
    noise2(p) * 0.55 + noise2(p * 2.03 + 17.1) * 0.28 + noise2(p * 4.1 + 5.7) * 0.17
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 to 1, `size` metres from one hump to the next.
fn humps(at: Vec3, size: f32, salt: f32) -> f32 {
    noise2(at.xz() / size + salt) * 0.5 + 0.5
}

#[derive(Clone, Copy, Default)]
struct Point {
    at: Vec3,
    up: Vec3,
    /// Sand, grass, rock, openness; path is what the first three leave.
    paint: Vec4,
    /// Metres inside each: turf, path, rock.
    turf: f32,
    path: f32,
    rock: f32,
    /// Below zero: the bare earth under a lip of turf.
    earth: f32,
}

impl Point {
    fn between(self, to: Self, t: f32) -> Self {
        Self::blend([self, to, to], [1.0 - t, t, 0.0])
    }

    fn blend(of: [Self; 3], by: [f32; 3]) -> Self {
        let f = |get: fn(&Self) -> f32| get(&of[0]) * by[0] + get(&of[1]) * by[1] + get(&of[2]) * by[2];
        Self {
            at: of[0].at * by[0] + of[1].at * by[1] + of[2].at * by[2],
            up: (of[0].up * by[0] + of[1].up * by[1] + of[2].up * by[2]).normalize_or(Vec3::Y),
            paint: of[0].paint * by[0] + of[1].paint * by[1] + of[2].paint * by[2],
            turf: f(|p| p.turf),
            path: f(|p| p.path),
            rock: f(|p| p.rock),
            earth: f(|p| p.earth),
        }
    }

    /// How much more sand, path and rock than it takes for them to show. They
    /// sway with noise, so no border is a smooth line.
    fn amounts(&self) -> Vec3 {
        let p = self.at.xz();
        let mid = fbm2(p * 0.55 + 31.0);
        let edge = mid * 0.30 + noise2(p * 3.1) * 0.10;
        let path = (1.0 - self.paint.x - self.paint.y - self.paint.z).clamp(0.0, 1.0);
        // Neither turf nor sand stays on a wall.
        let wall = 0.6 * smoothstep(0.84, 0.66, self.up.y);
        // Judged against what the path leaves, or turf would show along it on the beach.
        Vec3::new(self.paint.x / (1.0 - path).max(0.05) + edge - 0.5, path + edge * 0.8 - 0.475, self.paint.z + wall + edge * 0.9 - 0.48)
    }

    /// Whether the ground is worth cutting finer here.
    fn at_border(&self, sea: f32) -> bool {
        let low = self.turf < 0.3;
        self.at.y > sea - 0.9
            && (self.turf.abs() < REACH
                || low && (self.path.abs() < REACH || self.rock.abs() < REACH))
    }
}

/// How fast each of three amounts changes along the ground, at every point.
fn slopes(points: &[Point], tris: &[[u32; 3]], amounts: &[Vec3]) -> Vec<Vec3> {
    let mut sums = vec![([Vec3::ZERO; 3], 0.0f32); points.len()];
    for tri in tris {
        let [a, b, c] = tri.map(|i| points[i as usize].at);
        let n = (b - a).cross(c - a);
        let twice = n.length();
        if twice < 1e-9 {
            continue;
        }
        let n = n / twice;
        let v = tri.map(|i| amounts[i as usize]);
        // Twice the area is in here once over: it is the weight of the triangle.
        let (ea, eb, ec) = (n.cross(c - b), n.cross(a - c), n.cross(b - a));
        for i in tri {
            let (sum, weight) = &mut sums[*i as usize];
            for k in 0..3 {
                sum[k] += ea * v[0][k] + eb * v[1][k] + ec * v[2][k];
            }
            *weight += twice;
        }
    }
    sums.iter().map(|(g, w)| Vec3::new(g[0].length(), g[1].length(), g[2].length()) / w.max(1e-9)).collect()
}

/// Turn amounts into metres from the border.
fn measure(points: &mut [Point], tris: &[[u32; 3]]) {
    let amounts: Vec<_> = points.iter().map(|p| p.amounts()).collect();
    let slopes = slopes(points, tris, &amounts);
    for ((p, over), slope) in points.iter_mut().zip(amounts).zip(slopes) {
        // Where hardly anything changes, a border could be anywhere.
        let far = (over / slope.max(Vec3::splat(0.16))).clamp(Vec3::splat(-2.0), Vec3::splat(2.0));
        p.path = far.y;
        p.rock = far.z;
        // Turf is whatever none of the others has taken. It ends in tongues.
        // Bites have been kicked out of it along a path.
        let bitten = 0.09 * smoothstep(-0.7, 0.0, p.path) * smoothstep(0.1, 0.6, noise2(p.at.xz() * 2.3 + 60.0));
        p.turf = -far.x.max(far.y).max(far.z) + noise2(p.at.xz() * 4.7 + 3.0) * 0.055 + noise2(p.at.xz() * 9.1 + 8.0) * 0.030 - bitten;
    }
}

#[derive(Clone)]
struct Land {
    points: Vec<Point>,
    tris: Vec<[u32; 3]>,
}

impl Land {
    fn read(mesh: &Mesh) -> Option<Self> {
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
        let up = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
        let paint: Vec<Vec4> = match mesh.attribute(Mesh::ATTRIBUTE_COLOR)? {
            VertexAttributeValues::Float32x4(c) => c.iter().map(|c| Vec4::from(*c)).collect(),
            VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 255.0))).collect(),
            VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| Vec4::from(c.map(|v| v as f32 / 65535.0))).collect(),
            _ => return None,
        };
        let points = at.iter().zip(up).zip(paint).map(|((at, up), paint)| Point { at: (*at).into(), up: (*up).into(), paint, ..default() });
        let corners: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
        Some(Self { points: points.collect(), tris: corners.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect() })
    }

    /// Cut the triangles with borders in them into small ones, those beside
    /// them into larger ones, and the rest to match, so there is never a gap or
    /// a loose corner. Small triangles are dear: every one is shaded a little
    /// past its own edges, and the ground is the dearest thing to shade.
    fn cut_finer(&mut self, sea: f32, middle: Vec2) {
        let points = &mut self.points;
        let near: Vec<bool> = points.iter().map(|p| p.at.xz().distance(middle) < NEAR && p.at_border(sea)).collect();
        let wanted = |t: &[u32; 3]| {
            if !t.iter().any(|i| near[*i as usize]) {
                return 1;
            }
            let p = t.map(|i| points[i as usize]);
            let crossed = |of: fn(&Point) -> f32| p.iter().any(|p| of(p) > 0.0) && p.iter().any(|p| of(p) <= 0.0);
            let close = p[0].at.xz().distance(middle) < CLOSE && p.iter().any(|p| p.turf < 0.0);
            if crossed(|p| p.turf) || close && (crossed(|p| p.path) || crossed(|p| p.rock)) { PIECES } else { PIECES / 2 }
        };
        let coarse = std::mem::take(&mut self.tris);
        // Into how many each side is cut: what the more demanding side of it wants.
        let mut along: HashMap<(u32, u32), (u32, usize)> = default();
        for t in &coarse {
            let many = wanted(t);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let side = along.entry((a.min(b), a.max(b))).or_insert((0, 1));
                side.1 = side.1.max(many);
            }
        }
        for ((a, b), (first, many)) in along.iter_mut() {
            *first = points.len() as u32;
            let (from, to) = (points[*a as usize], points[*b as usize]);
            points.extend((1..*many).map(|i| from.between(to, i as f32 / *many as f32)));
        }
        let pieces = |a: u32, b: u32| along[&(a.min(b), a.max(b))].1;
        // The `i`th of the way from one corner to another.
        let on_side = |a: u32, b: u32, i: usize| {
            let (first, many) = along[&(a.min(b), a.max(b))];
            first + if a < b { i - 1 } else { many - 1 - i } as u32
        };
        for t in &coarse {
            let [a, b, c] = *t;
            let corners = t.map(|i| points[i as usize]);
            let many = pieces(a, b);
            if many == 1 && pieces(b, c) == 1 && pieces(c, a) == 1 {
                self.tris.push(*t);
                continue;
            }
            if many == pieces(b, c) && many == pieces(c, a) {
                let mut grid = [[0u32; PIECES + 1]; PIECES + 1];
                for i in 0..=many {
                    for j in 0..=many - i {
                        grid[i][j] = match (i, j) {
                            (0, 0) => a,
                            (i, 0) if i == many => b,
                            (0, j) if j == many => c,
                            (i, 0) => on_side(a, b, i),
                            (0, j) => on_side(a, c, j),
                            (i, j) if i + j == many => on_side(b, c, j),
                            (i, j) => {
                                points.push(Point::blend(corners, [many - i - j, i, j].map(|w| w as f32 / many as f32)));
                                points.len() as u32 - 1
                            }
                        };
                    }
                }
                for i in 0..many {
                    for j in 0..many - i {
                        self.tris.push([grid[i][j], grid[i + 1][j], grid[i][j + 1]]);
                        if i + j + 1 < many {
                            self.tris.push([grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]]);
                        }
                    }
                }
                continue;
            }
            let mut rim = Vec::new();
            for (from, to) in [(a, b), (b, c), (c, a)] {
                rim.push(from);
                rim.extend((1..pieces(from, to)).map(|i| on_side(from, to, i)));
            }
            points.push(Point::blend(corners, [1.0 / 3.0; 3]));
            let middle = points.len() as u32 - 1;
            self.tris.extend((0..rim.len()).map(|i| [middle, rim[i], rim[(i + 1) % rim.len()]]));
        }
    }

    fn shaped(mut self, sea: f32, middle: Vec2, fine: bool) -> Shape {
        measure(&mut self.points, &self.tris);
        if fine {
            self.cut_finer(sea, middle);
            measure(&mut self.points, &self.tris);
        }
        let Self { mut points, tris } = self;

        // Part the turf from the rest, exactly along its border.
        let (mut high, mut low): (Vec<[u32; 3]>, Vec<[u32; 3]>) = default();
        let mut cuts: HashMap<(u32, u32), [u32; 2]> = default();
        let mut border: Vec<[[u32; 2]; 2]> = Vec::new();
        for t in tris {
            let turf = t.map(|i| points[i as usize].turf > 0.0);
            let Some(lone) = (0..3).find(|k| turf[*k] != turf[(k + 1) % 3] && turf[*k] != turf[(k + 2) % 3]) else {
                if turf[0] { high.push(t) } else { low.push(t) }
                continue;
            };
            let [a, b, c] = [0, 1, 2].map(|k| t[(lone + k) % 3]);
            let mut cut = |to: u32| {
                *cuts.entry((a.min(to), a.max(to))).or_insert_with(|| {
                    let (from, to) = (points[a.min(to) as usize], points[a.max(to) as usize]);
                    let t = from.turf / (from.turf - to.turf);
                    let new = Point { turf: 0.0, ..from.between(to, t.clamp(0.02, 0.98)) };
                    // The foot of the step, then the lip.
                    points.extend([new, new]);
                    [points.len() as u32 - 2, points.len() as u32 - 1]
                })
            };
            let (p, q) = (cut(b), cut(c));
            border.push([p, q]);
            let (here, there, h, o) = if turf[lone] { (&mut high, &mut low, 1, 0) } else { (&mut low, &mut high, 0, 1) };
            here.push([a, p[h], q[h]]);
            there.extend([[b, c, q[o]], [b, q[o], p[o]]]);
        }

        // Rock too, where it comes out of the sand: a crease, not a step.
        let mut creases: HashMap<(u32, u32), u32> = default();
        let mut below = Vec::with_capacity(low.len());
        for t in low {
            let rock = t.map(|i| points[i as usize].rock > 0.0);
            let Some(lone) = (0..3).find(|k| rock[*k] != rock[(k + 1) % 3] && rock[*k] != rock[(k + 2) % 3]) else {
                below.push(t);
                continue;
            };
            let [a, b, c] = [0, 1, 2].map(|k| t[(lone + k) % 3]);
            let mut cut = |to: u32| {
                *creases.entry((a.min(to), a.max(to))).or_insert_with(|| {
                    let (from, to) = (points[a.min(to) as usize], points[a.max(to) as usize]);
                    let t = from.rock / (from.rock - to.rock);
                    points.push(Point { rock: 0.0, ..from.between(to, t.clamp(0.02, 0.98)) });
                    points.len() as u32 - 1
                })
            };
            let (p, q) = (cut(b), cut(c));
            below.extend([[a, p, q], [b, c, q], [b, q, p]]);
        }

        let mut shape = Shape { is_turf: vec![false; points.len()], points, ..default() };
        for t in &high {
            t.iter().for_each(|i| shape.is_turf[*i as usize] = true);
        }
        shape.tris = high;
        shape.tris.append(&mut below);
        shape.raise();
        shape.face_the_lips(&border);
        shape
    }
}

#[derive(Default)]
struct Shape {
    points: Vec<Point>,
    is_turf: Vec<bool>,
    tris: Vec<[u32; 3]>,
    faces_from: usize,
    lips: Vec<(Vec3, Vec3)>,
}

/// How far the ground stands out here, in metres.
fn rise(p: &Point, turf: bool) -> f32 {
    // Along a good part of the shore wind has filled in the foot of the step,
    // and the grass stands in sand; elsewhere it is cut clean.
    let sandy = smoothstep(0.02, 0.15, p.paint.x);
    let buried = sandy * smoothstep(0.42, 0.62, humps(p.at, 1.7, 5.0));
    let drift = 0.055 * buried * smoothstep(-0.55, 0.0, p.turf);
    // Sand lies up against whatever it cannot get past.
    let bank = 0.045 * smoothstep(-0.45, 0.0, p.rock) * (0.35 + 0.65 * humps(p.at, 0.9, 11.0));
    // Not on steep ground: the stones there are stairs, as high as a step can be.
    // Feet push it up along both sides of a path and wear down the middle: a
    // short steep side to the path, a long easy one away from it.
    let beside = p.path + 0.05;
    let kicked = 0.070 * sandy * (-(beside / if beside > 0.0 { 0.07 } else { 0.26 }).powi(2)).exp() * (0.45 + 0.55 * humps(p.at, 0.6, 23.0));
    let foot = drift.max(bank).max(kicked) - 0.022 * smoothstep(-0.03, 0.12, p.path) * smoothstep(0.90, 0.97, p.up.y);
    if turf {
        let proud = 0.030 + 0.070 * humps(p.at, 1.1, 41.0) + 0.018 * humps(p.at, 0.25, 43.0);
        // Only a thin mat clings to steep rock.
        let proud = (proud * smoothstep(0.35, 0.85, p.up.y).max(0.3)).lerp(foot + 0.008, buried);
        // It rounds over at the lip, and further in sinks back to where it was.
        let back = 1.0 - smoothstep(0.15, 1.5, p.turf);
        return proud * (0.80 + 0.20 * smoothstep(0.0, 0.08, p.turf)) * back;
    }
    // Rock comes up out of the ground in lumps, but lets turf lie over it.
    let lump = (0.025 + 0.085 * humps(p.at, 0.45, 61.0).powi(2)) * smoothstep(0.0, 0.10, p.rock) * (1.0 - smoothstep(0.2, REACH, p.rock)) * smoothstep(0.05, 0.4, -p.turf);
    foot + lump
}

impl Shape {
    fn faces(&self) -> Vec<Vec3> {
        let mut sums = vec![Vec3::ZERO; self.points.len()];
        for t in &self.tris {
            let [a, b, c] = t.map(|i| self.points[i as usize].at);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|i| sums[*i as usize] += n);
        }
        sums.iter().map(|n| n.normalize_or_zero()).collect()
    }

    fn raise(&mut self) {
        let before = self.faces();
        for (p, turf) in self.points.iter_mut().zip(&self.is_turf) {
            let up = p.up.lerp(Vec3::Y, 0.25).normalize_or(Vec3::Y);
            let rise = rise(p, *turf);
            p.at += up * rise;
            // The sky is hidden from the foot of a step.
            if !turf {
                p.paint.w *= 1.0 - 0.45 * smoothstep(-0.16, 0.0, p.turf) - 0.25 * smoothstep(-0.14, 0.0, -p.rock.abs());
            }
        }
        // Only what the new shape adds, so the land keeps its soft shading.
        let after = self.faces();
        for ((p, a), b) in self.points.iter_mut().zip(after).zip(before) {
            p.up = (p.up + (a - b)).normalize_or(p.up);
        }
    }

    /// The turf hangs a little over its edge, with bare earth underneath.
    fn face_the_lips(&mut self, border: &[[[u32; 2]; 2]]) {
        // Outward is across the border, away from the turf.
        let mut out: HashMap<u32, Vec3> = default();
        let mut inside: HashMap<u32, (Vec3, f32)> = default();
        for t in &self.tris {
            let turf = t.map(|i| self.is_turf[i as usize]);
            if !turf[0] || t.iter().all(|i| self.points[*i as usize].turf > 0.0) {
                continue;
            }
            for i in t {
                for j in t {
                    let (p, q) = (self.points[*i as usize], self.points[*j as usize]);
                    if p.turf == 0.0 && q.turf > 0.0 {
                        let sum = inside.entry(*i).or_insert((Vec3::ZERO, 0.0));
                        sum.0 += (p.at - q.at).normalize_or_zero();
                    }
                }
            }
        }
        // Square to the line itself, on the side the turf is not.
        for [p, q] in border {
            let along = self.points[q[1] as usize].at - self.points[p[1] as usize].at;
            for i in [p[1], q[1]] {
                let up = self.points[i as usize].up;
                let mut square = along.cross(up);
                if square.dot(inside.get(&i).map_or(Vec3::ZERO, |s| s.0)) < 0.0 {
                    square = -square;
                }
                *out.entry(i).or_default() += square;
            }
        }
        self.faces_from = self.tris.len();
        // Along the foot, whether or not rock comes up through it just there.
        for (p, turf) in self.points.iter_mut().zip(&self.is_turf) {
            if !turf && p.turf == 0.0 {
                p.turf = -0.02;
            }
        }
        let mut rows: HashMap<u32, [u32; 2]> = default();
        for [p, q] in border {
            let sides = [p, q].map(|[foot, lip]| {
                let way = out[lip].normalize_or(Vec3::X);
                let [under, bottom] = *rows.entry(*lip).or_insert_with(|| {
                    let ground = self.points[*foot as usize];
                    let top = self.points[*lip as usize];
                    let hang = 0.010 + 0.030 * humps(top.at, 0.17, 71.0);
                    let belly = Point {
                        at: ground.at.lerp(top.at, 0.55) + way * (hang + 0.008),
                        up: (way + Vec3::Y * 0.25).normalize(),
                        turf: 0.05,
                        earth: -0.35,
                        paint: top.paint.with_w(top.paint.w * 0.75),
                        ..top
                    };
                    let root = Point {
                        at: ground.at - top.up * 0.012 - way * 0.004,
                        up: (way + Vec3::Y * 0.1).normalize(),
                        turf: 0.05,
                        earth: -1.0,
                        paint: top.paint.with_w(top.paint.w * 0.30),
                        ..top
                    };
                    let lip = &mut self.points[*lip as usize];
                    lip.at += way * hang;
                    lip.up = (lip.up + way * 0.45).normalize_or(Vec3::Y);
                    lip.earth = 0.0;
                    lip.turf = 0.03;
                    self.points.extend([belly, root]);
                    [self.points.len() as u32 - 2, self.points.len() as u32 - 1]
                });
                ([*lip, under, bottom], way)
            });
            let ([a, b], way) = ([sides[0].0, sides[1].0], sides[0].1 + sides[1].1);
            for row in 0..2 {
                for t in [[a[row], a[row + 1], b[row]], [b[row], a[row + 1], b[row + 1]]] {
                    let [x, y, z] = t.map(|i| self.points[i as usize].at);
                    let out = (y - x).cross(z - x).dot(way) >= 0.0;
                    self.tris.push(if out { t } else { [t[0], t[2], t[1]] });
                }
            }
            let [x, y] = [a[0], b[0]].map(|i| self.points[i as usize].at);
            if x.distance_squared(y) > 0.0004 {
                self.lips.push(((x + y) * 0.5, way.normalize_or(Vec3::X)));
            }
        }
    }

    /// Chips under rock, and what feet have kicked to the side of a path.
    fn stones(&self) -> HashMap<(i32, i32), Heap> {
        let mut heaps: HashMap<(i32, i32), Heap> = default();
        for (n, (p, turf)) in self.points.iter().zip(&self.is_turf).enumerate() {
            if *turf || p.earth < 0.0 || p.turf > 0.0 || p.up.y < 0.72 {
                continue;
            }
            let n = n as u32 * 16;
            let r = |i: u32| pseudo_rand(n.wrapping_add(i));
            let gathers = smoothstep(0.30, 0.75, humps(p.at, 0.8, 83.0));
            let under_rock = 0.75 * smoothstep(-0.5, -0.02, p.rock) * (1.0 - smoothstep(0.0, 0.08, p.rock)) * (0.25 + 0.75 * gathers);
            let beside_path = 0.36 * (-(p.path + 0.03).powi(2) / 0.02).exp() * (0.2 + 0.8 * gathers);
            // In the lee of the lip.
            let lee = 0.10 * smoothstep(-0.25, 0.0, p.turf) * gathers;
            if r(0) > under_rock.max(beside_path).max(lee) {
                continue;
            }
            // Many small ones, few big ones.
            let biggest = if under_rock > 0.1 { 0.045 } else { 0.022 };
            let size = 0.007 + 0.010 * r(2) + biggest * r(1).powi(5);
            let round = if under_rock > beside_path { 0.35 } else { 0.9 };
            let at = p.at + Vec3::new(r(3) - 0.5, 0.0, r(4) - 0.5) * 0.09;
            let key = ((at.x / PATCH).floor() as i32, (at.z / PATCH).floor() as i32);
            let middle = Vec3::new(key.0 as f32 + 0.5, 0.0, key.1 as f32 + 0.5) * PATCH;
            heaps.entry(key).or_default().stone(at - middle, p.up, size, round, p.paint.w.max(0.75), n + 8);
        }
        heaps
    }

    /// The ground in squares, each with its own points; or what is outside them.
    fn squares(&self, middle: Vec2, inside: bool) -> Vec<Mesh> {
        let mut squares: HashMap<(i32, i32), (Shape, HashMap<u32, u32>)> = default();
        for t in &self.tris {
            let heart = t.iter().map(|i| self.points[*i as usize].at.xz()).sum::<Vec2>() / 3.0 - middle;
            let (from, to) = ((heart - OVERLAP) / SQUARE, (heart + OVERLAP) / SQUARE);
            let mut keys = Vec::new();
            for x in from.x.floor() as i32..=to.x.floor() as i32 {
                for z in from.y.floor() as i32..=to.y.floor() as i32 {
                    let within = (-SQUARES..SQUARES).contains(&x) && (-SQUARES..SQUARES).contains(&z);
                    let key = if inside { (x, z) } else { (0, 0) };
                    if within == inside && !keys.contains(&key) {
                        keys.push(key);
                    }
                }
            }
            for key in keys {
                let (square, known) = squares.entry(key).or_default();
                let tri = t.map(|i| {
                    *known.entry(i).or_insert_with(|| {
                        square.points.push(self.points[i as usize]);
                        square.points.len() as u32 - 1
                    })
                });
                square.tris.push(tri);
            }
        }
        squares
            .into_values()
            .map(|(square, _)| {
                let mut mesh = square.mesh();
                mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
                mesh
            })
            .collect()
    }

    /// In one piece, for the plants to be sown on. It is never drawn.
    fn mesh(self) -> Mesh {
        let of = |get: fn(&Point) -> [f32; 2]| self.points.iter().map(get).collect::<Vec<_>>();
        let paint: Vec<[f32; 4]> = self.points.iter().map(|p| p.paint.to_array()).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, of(|p| [p.turf, p.path]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, of(|p| [p.rock, p.earth]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points.iter().map(|p| p.at.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.points.iter().map(|p| p.up.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, paint)
            .with_inserted_indices(Indices::U32(self.tris.into_flattened()))
    }
}

/// Loose stones, drawn together.
#[derive(Default)]
struct Heap {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Heap {
    /// Twelve corners pushed in and out: a pebble if `round`, else a chip.
    fn stone(&mut self, at: Vec3, up: Vec3, size: f32, round: f32, open: f32, seed: u32) {
        const G: f32 = 1.618;
        const CORNERS: [[f32; 3]; 12] = [
            [-1.0, G, 0.0], [1.0, G, 0.0], [-1.0, -G, 0.0], [1.0, -G, 0.0], [0.0, -1.0, G], [0.0, 1.0, G],
            [0.0, -1.0, -G], [0.0, 1.0, -G], [G, 0.0, -1.0], [G, 0.0, 1.0], [-G, 0.0, -1.0], [-G, 0.0, 1.0],
        ];
        const SIDES: [[u32; 3]; 20] = [
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ];
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(53).wrapping_add(i));
        let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_euler(EulerRot::YXZ, r(0) * 6.283, (r(1) - 0.5) * 0.7, (r(2) - 0.5) * 0.7);
        let shape = Vec3::new(1.0, 0.34 + 0.34 * r(3), 0.62 + 0.30 * r(4)) * size;
        let first = self.positions.len() as u32;
        for (i, c) in CORNERS.iter().enumerate() {
            let out = Vec3::from(*c).normalize();
            let push = 1.0 + (r(5 + i as u32) - 0.5) * (1.0 - round) * 1.1;
            let spot = turn * (out * push * shape);
            self.positions.push((at + spot + up * shape.y * 0.25).to_array());
            self.normals.push((turn * (out / shape).normalize_or(Vec3::Y)).to_array());
            // No moss on them. Darker underneath.
            self.colors.push([0.0, 0.0, 1.0, open * (0.78 + 0.22 * out.y)]);
        }
        self.indices.extend(SIDES.iter().flatten().map(|i| first + i));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slope from sand up to grass, with rock down one side and a path across.
    fn slope() -> Land {
        let n = 41;
        let mut land = Land { points: vec![], tris: vec![] };
        for i in 0..n * n {
            let (x, z) = ((i % n) as f32 * 0.5, (i / n) as f32 * 0.5);
            let rock = smoothstep(14.0, 17.0, x);
            let path = smoothstep(1.4, 0.6, (z - 6.0).abs()) * (1.0 - rock);
            let sand = smoothstep(11.0, 8.0, z + (x * 0.7).sin()) * (1.0 - rock - path);
            let at = Vec3::new(x, z * 0.08 + rock * 2.0, z);
            land.points.push(Point { at, up: Vec3::Y, paint: Vec4::new(sand, 1.0 - rock - path - sand, rock, 1.0), ..default() });
        }
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let [a, b, c, d] = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| (j * n + i) as u32);
                land.tris.extend([[a, c, b], [b, c, d]]);
            }
        }
        land
    }

    #[test]
    fn edges_have_height_and_no_gaps() {
        let coarse = slope();
        let area: f32 = 20.0 * 20.0;
        let shape = coarse.shaped(-100.0, Vec2::splat(10.0), true);
        assert!(shape.lips.len() > 100, "{} lips", shape.lips.len());
        assert!(shape.points.iter().all(|p| p.at.is_finite() && (p.up.length() - 1.0).abs() < 0.01));
        // Every side of a triangle has a neighbour, but for the outside of the
        // whole and the foot of a step, where the face comes down behind it.
        let mut sides: HashMap<(u32, u32), i32> = default();
        for t in &shape.tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *sides.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        for ((a, b), n) in sides {
            let [p, q] = [a, b].map(|i| shape.points[i as usize]);
            let rim = |p: &Point| p.at.x < 0.1 || p.at.z < 0.1 || p.at.x > 19.9 || p.at.z > 19.9;
            let foot = |p: &Point| p.turf == -0.02 || p.earth == -1.0;
            assert!(n == 2 || n == 1 && (rim(&p) && rim(&q) || foot(&p) && foot(&q)), "{n} at {} {}", p.at, q.at);
        }
        // Seen from above, the ground still covers what it did, once.
        let flat: f32 = shape.tris[..shape.faces_from].iter().map(|t| {
            let [a, b, c] = t.map(|i| shape.points[i as usize].at);
            (b - a).cross(c - a).y * 0.5
        }).sum();
        assert!((flat - area).abs() < area * 0.03, "{flat}");
    }

    #[test]
    fn nothing_moves_far_from_where_feet_are() {
        let mut p = Point { at: Vec3::ZERO, ..default() };
        for i in 0..40_000u32 {
            let r = |k| pseudo_rand(i * 8 + k);
            p.at = Vec3::new(r(0), 0.0, r(1)) * 90.0;
            (p.turf, p.path, p.rock) = (r(2) * 4.0 - 2.0, r(3) * 4.0 - 2.0, r(4) * 4.0 - 2.0);
            for turf in [false, true] {
                let up = rise(&p, turf);
                assert!((-0.0221..0.16).contains(&up), "{up}");
            }
        }
    }
}
