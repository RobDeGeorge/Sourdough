//! Bracken, the fern of pine woods, as in `reference/bracken`. It has no
//! middle: single fronds come up from roots that run underground, each a bare
//! stalk that leans over at the top into a flat, three-cornered blade, widest
//! at its foot. Blades lie side by side at one height like a low roof.
//!
//! Grown under the pines when an area is built, and drawn three ways: each
//! small leaf by itself, then by the handful, then only the side branches.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{AttributeQuantization, Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::edges::Shaped;
use super::grass::packed;
use super::herbs::patchy;
use super::lights::SHADOW_ONLY;
use super::painted::{Kind, Painted, PaintedLight};
use super::pseudo_rand;
use crate::area::{CurrentArea, InArea};

/// Plants to a square metre where they stand thickest; each is one to four fronds.
const PLANTS: f32 = 2.6;
/// How far from a trunk they still grow.
const SHADE: f32 = 5.5;
/// Drawn in squares this wide, each in three ways, up to these distances.
const STAND: f32 = 6.0;
const SEEN: [f32; 4] = [0.0, 6.5, 16.0, 55.0];

pub struct BrackenPlugin;

impl Plugin for BrackenPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(grow);
    }
}

#[derive(Default)]
struct Bracken {
    /// 0 to be looked at closely, 1 for some way off, 2 for further.
    simple: usize,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Bracken {
    /// `size` is 1 in the middle of a thicket and less at its edge.
    fn plant(&mut self, foot: Vec3, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(149).wrapping_add(i));
        let many = 1 + (r(0) * 2.2 + size * 1.2) as u32;
        let first = r(1) * TAU;
        for n in 0..many {
            let k = 10 + n * 8;
            let turn = first + n as f32 * TAU / many as f32 + (r(k) - 0.5) * 1.3;
            let apart = Vec2::from_angle(turn + r(k + 1)) * 0.07 * n as f32;
            self.frond(foot + Vec3::new(apart.x, -0.03, apart.y), turn, size * (0.70 + 0.45 * r(k + 2)), seed.wrapping_mul(977).wrapping_add(n * 131));
        }
    }

    /// Last year's fronds, lying dark and brown under it: they hide the turf, and
    /// without them it seems to float. `up` is the slope they lie on.
    fn litter(&mut self, foot: Vec3, up: Vec3, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(211).wrapping_add(i));
        let across = up.cross(Vec3::Z).normalize_or(Vec3::X);
        let along = across.cross(up);
        let on = |v: Vec2| across * v.x + along * v.y;
        // Fewer and broader from further off.
        let (many, broad) = [(30, 1.0), (12, 1.8), (4, 3.4)][self.simple];
        for i in 0..many {
            let k = i * 6;
            let way = Vec2::from_angle(r(k) * TAU);
            let at = Vec2::from_angle(r(k + 1) * TAU) * 0.46 * size * r(k + 2).sqrt();
            let long = size * (0.10 + 0.16 * r(k + 3));
            let wide = way.perp() * 0.013 * size * broad * (0.6 + 0.8 * r(k + 4));
            let lift = up * (0.012 + 0.030 * r(k + 5));
            let color = Vec3::new(0.018, 0.012, 0.007).lerp(Vec3::new(0.072, 0.040, 0.019), r(k + 4) * r(k + 5));
            let from = foot + on(at - way * long * 0.5) + lift;
            self.leaf([from - on(wide), from + on(wide), foot + on(at + way * long) + lift * 0.6], up, color, 0.0);
        }
    }

    fn frond(&mut self, foot: Vec3, turn: f32, size: f32, seed: u32) {
        let r = |i: u32| pseudo_rand(seed.wrapping_mul(101).wrapping_add(i));
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        // Most to the knee, some to the hip: a roof with steps in it, not a carpet.
        let stalk = size * (0.46 + 0.62 * r(0) * r(0).sqrt());
        let long = size * (0.62 + 0.30 * r(1));
        let lean = 0.16 + 0.26 * r(2);
        // How steeply the blade sets off, and how far it has bent over by its tip.
        let (rise, droop) = (0.75 + 0.35 * r(3), 0.95 + 0.55 * r(4));
        let bend = (r(5) - 0.5) * 0.7;
        let tint = self.tint(r(6), r(7));
        let sways = |high: f32| (0.055 * high * high).min(0.09);

        // The stalk: straight, thin, brown at the foot.
        let neck = foot + out * stalk * lean + Vec3::Y * stalk;
        self.stalk(foot, neck, 0.0052 * size, tint, sways(stalk));

        let pairs = [11, 8, 6][self.simple];
        let steps = pairs + 1;
        let mut at = neck;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let slope = rise - droop * t.sqrt() * 1.25;
            let heading = turn + bend * t;
            let flat = Vec3::new(heading.cos(), 0.0, heading.sin());
            let ahead = flat * slope.cos() + Vec3::Y * slope.sin();
            let across = Vec3::new(-flat.z, 0.0, flat.x);
            let up = ahead.cross(across) * -1.0;
            let up = if up.y < 0.0 { -up } else { up };
            // Side branches stand wide apart below and close towards the tip.
            let step = long * (1.45 - 0.9 * t) / steps as f32;
            // Three-cornered: the lowest pair is the longest, or nearly.
            let reach = long * 0.50 * (1.0 - t).powf(0.82) * if i == 0 { 0.88 } else { 1.0 };
            for side in [-1.0f32, 1.0] {
                let k = 20 + i as u32 * 6 + if side > 0.0 { 3 } else { 0 };
                let sweep = 0.24 + 0.30 * t + 0.16 * (r(k) - 0.5);
                let own = reach * (0.86 + 0.24 * r(k + 1));
                let way = (across * side + ahead * sweep + up * (0.20 * (r(k + 2) - 0.35))).normalize();
                let shade = tint * (0.84 + 0.30 * r(k + 2)) * (0.86 + 0.14 * t);
                self.branch(at + ahead * step * 0.35 * r(k), way, ahead, up, own, step, shade, sways(at.y - foot.y));
            }
            let next = at + ahead * step;
            if self.simple == 0 {
                self.strip(at, next, across * 0.0024 * size * (1.1 - t), up, tint * 0.8, sways(at.y - foot.y));
            }
            at = next;
        }
        // The very tip, all grown together.
        let flat = Vec3::new((turn + bend).cos(), 0.0, (turn + bend).sin());
        let across = Vec3::new(-flat.z, 0.0, flat.x) * long * 0.022;
        let tip = at + (flat * 0.9 - Vec3::Y * 0.35) * long * 0.09;
        self.leaf([at - across, at + across, tip], Vec3::Y, tint, sways(at.y - foot.y));
    }

    /// Green, yellower in some, and here and there one that has died and gone brown.
    fn tint(&self, own: f32, luck: f32) -> Vec3 {
        if luck < 0.045 {
            return Vec3::new(0.150, 0.074, 0.026).lerp(Vec3::new(0.235, 0.130, 0.048), own);
        }
        let green = Vec3::new(0.050, 0.092, 0.018).lerp(Vec3::new(0.112, 0.150, 0.030), own);
        if luck < 0.13 { green.lerp(Vec3::new(0.205, 0.165, 0.035), 0.55) } else { green }
    }

    /// A side branch: a thin rib with small leaves both ways, long in its
    /// lower half and running out to a point.
    #[allow(clippy::too_many_arguments)]
    fn branch(&mut self, from: Vec3, way: Vec3, ahead: Vec3, up: Vec3, long: f32, apart: f32, tint: Vec3, sway: f32) {
        // Never wider than the room between it and the next.
        let half = (apart * 0.74).min(long * 0.27);
        let hang = |u: f32| from + way * long * u - Vec3::Y * long * 0.20 * u * u;
        let off = (ahead - way * ahead.dot(way)).normalize_or(ahead);
        let leaves = match self.simple {
            0 => ((long / 0.026) as usize).clamp(3, 11),
            1 => ((long / 0.085) as usize).clamp(1, 3),
            _ => 1,
        };
        // Further off fewer leaves have to fill the same room.
        let filled = [0.96, 1.0, 1.0][self.simple];
        for i in 0..leaves {
            let u = i as f32 / leaves as f32;
            let each = 1.0 / leaves as f32;
            let (a, b) = (hang(u), hang(u + each * filled));
            // Broadest a third of the way out.
            let wide = half * (0.72 + 0.9 * u).min(1.0) * (1.0 - u).powf(0.7) * if self.simple == 0 { 1.12 } else { 1.0 };
            for side in [-1.0f32, 1.0] {
                let tip = hang((u + each * 0.75).min(1.0)) + off * side * wide - up * wide * 0.16;
                let tip = if leaves == 1 { tip - way * long * 0.45 } else { tip };
                let end = if leaves == 1 { hang(1.0) } else { b };
                let normal = (up + off * side * 0.30).normalize_or(up);
                self.leaf([a, end, tip], normal, tint * if side > 0.0 { 1.06 } else { 0.94 }, sway + 0.006 * u);
            }
        }
        if self.simple == 0 {
            // What is left at the end.
            let u = 1.0 - 0.6 / leaves as f32;
            let w = off * half * 0.14;
            self.leaf([hang(u) - w, hang(u) + w, hang(1.06)], up, tint, sway);
        }
    }

    fn stalk(&mut self, from: Vec3, to: Vec3, thick: f32, tint: Vec3, sway: f32) {
        let sides = if self.simple == 0 { 3 } else { 2 };
        let first = self.positions.len() as u32;
        for (at, color, sway, thick) in [(from, Vec3::new(0.050, 0.030, 0.016), 0.0, thick * 1.25), (to, tint.lerp(Vec3::new(0.13, 0.12, 0.035), 0.5), sway, thick)] {
            for k in 0..sides {
                let a = Vec2::from_angle(k as f32 * TAU / sides as f32 + 0.6);
                let out = Vec3::new(a.x, 0.0, a.y);
                self.point(at + out * thick, (out + Vec3::Y * 0.4).normalize(), color, sway);
            }
        }
        for k in 0..if sides == 2 { 1 } else { sides } {
            let n = (k + 1) % sides;
            self.indices.extend([first + k, first + sides + k, first + n, first + n, first + sides + k, first + sides + n]);
        }
    }

    fn strip(&mut self, from: Vec3, to: Vec3, half: Vec3, up: Vec3, color: Vec3, sway: f32) {
        let first = self.positions.len() as u32;
        for p in [from - half, from + half, to - half, to + half] {
            self.point(p + up * 0.001, up, color, sway);
        }
        self.indices.extend([first, first + 1, first + 2, first + 1, first + 3, first + 2]);
    }

    fn leaf(&mut self, corners: [Vec3; 3], normal: Vec3, color: Vec3, sway: f32) {
        let first = self.positions.len() as u32;
        for (i, p) in corners.into_iter().enumerate() {
            // Paler at the tip, darker where it joins.
            self.point(p, normal, color * if i == 2 { 1.14 } else { 0.86 }, sway);
        }
        self.indices.extend([first, first + 1, first + 2]);
    }

    fn point(&mut self, at: Vec3, normal: Vec3, color: Vec3, sway: f32) {
        self.positions.push(at.to_array());
        self.normals.push(normal.to_array());
        self.colors.push(color.extend(sway).to_array());
    }

    /// Low down under the roof of blades it is dark.
    fn shaded(&mut self, floor: impl Fn(Vec3) -> f32) {
        for (p, c) in self.positions.iter().zip(&mut self.colors) {
            let high = (Vec3::from(*p).y - floor(Vec3::from(*p))).max(0.0);
            let light = 0.36 + 0.64 * (high / 0.75).min(1.0);
            for v in &mut c[..3] {
                *v = (*v * light).min(1.0);
            }
        }
    }

    fn mesh(self) -> Mesh {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices));
        packed(mesh, AttributeQuantization::Unorm8)
    }
}

/// Where one stands, the slope there, how big it is, and its seed.
type One = (Vec3, Vec3, f32, u32);
type Stands = HashMap<(i32, i32), Vec<One>>;

fn grow(
    ready: On<Add<Shaped>>,
    mut commands: Commands,
    parts: Query<&Shaped>,
    names: Query<(Entity, &Name)>,
    placed: Query<&Transform>,
    parents: Query<&ChildOf>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
    area: Res<CurrentArea>,
) {
    let Ok(shaped) = parts.get(ready.entity) else { return };
    let trunks: Vec<Vec2> = names
        .iter()
        .filter(|(_, name)| name.starts_with("pine_") && name.matches('_').count() == 2)
        .map(|(tree, _)| {
            // Nothing has told the trees where they are yet, so ask upwards.
            let mut at = Mat4::IDENTITY;
            let mut above = Some(tree);
            while let Some(one) = above {
                at = placed.get(one).map_or(Mat4::IDENTITY, |t| t.to_matrix()) * at;
                above = parents.get(one).ok().map(ChildOf::parent);
            }
            at.w_axis.truncate().xz()
        })
        .collect();
    let Some(mesh) = meshes.get(&shaped.whole) else { return };
    // Not in the house, nor against its walls.
    let built = |p: Vec3| [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().any(|d| area.room_at(p + *d * 0.8 + Vec3::Y).is_some());
    let stands = stands(mesh, shaped, &trunks, built);
    let mut drawn = [0; 3];
    let material = painted.add(Painted {
        base: StandardMaterial { fog_enabled: false, cull_mode: None, double_sided: false, perceptual_roughness: 0.75, reflectance: 0.2, ..default() },
        extension: PaintedLight::new(&area, Kind::Leaf),
    });
    for ((x, z), plants) in &stands {
        let high = plants.iter().map(|p| p.0.y).sum::<f32>() / plants.len() as f32 + 0.5;
        let middle = Vec3::new((*x as f32 + 0.5) * STAND, high, (*z as f32 + 0.5) * STAND);
        for simple in 0..3 {
            let stand = stand(plants, middle, simple);
            drawn[simple] += stand.indices.len() / 3;
            let mesh = meshes.add(stand.mesh());
            // Close by, the shadow is thrown by the simpler shape: the full one twice was the dearest
            // thing about it. Under trees nobody misses the shadow a few steps away.
            if simple == 1 {
                commands.spawn((
                    InArea,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(middle),
                    VisibilityRange::abrupt(SEEN[0], SEEN[1]),
                    SHADOW_ONLY,
                ));
            }
            commands.spawn((
                InArea,
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(middle),
                VisibilityRange::abrupt(SEEN[simple], SEEN[simple + 1]),
                NotShadowCaster,
            ));
        }
    }
    info!("bracken: {} plants under {} pines, in {} stands; {drawn:?} triangles", stands.values().map(Vec::len).sum::<usize>(), trunks.len(), stands.len());
}

fn stand(plants: &[One], middle: Vec3, simple: usize) -> Bracken {
    let mut all = Bracken { simple, ..default() };
    for &(foot, slope, size, seed) in plants {
        let mut one = Bracken { simple, ..default() };
        one.plant(foot - middle, size, seed);
        one.shaded(|_| foot.y - middle.y);
        one.litter(foot - middle, slope, size, seed);
        let first = all.positions.len() as u32;
        all.positions.extend(one.positions);
        all.normals.extend(one.normals);
        all.colors.extend(one.colors);
        all.indices.extend(one.indices.iter().map(|i| i + first));
    }
    all
}

/// In thickets under the trees, with ways through between them.
fn stands(mesh: &Mesh, shaped: &Shaped, trunks: &[Vec2], built: impl Fn(Vec3) -> bool) -> Stands {
    let mut stands = Stands::default();
    let (Some(VertexAttributeValues::Float32x3(at)), Some(color), Some(indices), Some(VertexAttributeValues::Float32x2(joins))) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        mesh.indices(),
        mesh.attribute(Mesh::ATTRIBUTE_UV_0),
    ) else {
        return stands;
    };
    let grass = |i: usize| match color {
        VertexAttributeValues::Float32x4(c) => c[i][1],
        VertexAttributeValues::Unorm8x4(c) => c[i][1] as f32 / 255.0,
        VertexAttributeValues::Unorm16x4(c) => c[i][1] as f32 / 65535.0,
        _ => 0.0,
    };
    let corners: Vec<usize> = indices.iter().collect();
    for (n, tri) in corners.chunks_exact(3).take(shaped.faces_from).enumerate() {
        // Well inside the turf: off the path, the sand and the floor of the house.
        if tri.iter().any(|&i| joins[i][0] < 0.5 || grass(i) < 0.9) {
            continue;
        }
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[tri[k]]));
        let across = (b - a).cross(c - a);
        let heart = (a + b + c) / 3.0;
        let up = across.normalize_or(Vec3::Y);
        let up = if up.y < 0.0 { -up } else { up };
        if up.y < 0.75 {
            continue;
        }
        let trunk = trunks.iter().map(|t| t.distance(heart.xz())).fold(f32::MAX, f32::min);
        if trunk > SHADE + 2.0 {
            continue;
        }
        let salt = (n as u32).wrapping_mul(64).wrapping_add(7 << 27);
        let thick = thicket(heart, trunk);
        for k in 0..(across.length() * 0.5 * PLANTS * thick + pseudo_rand(salt)) as u32 {
            let s = salt.wrapping_add(k * 3 + 1);
            let (mut u, mut v) = (pseudo_rand(s), pseudo_rand(s + 1));
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let spot = a + (b - a) * u + (c - a) * v;
            if trunks.iter().any(|t| t.distance(spot.xz()) < 0.45) || built(spot) {
                continue;
            }
            stands.entry(((spot.x / STAND).floor() as i32, (spot.z / STAND).floor() as i32)).or_default().push((spot, up, 0.62 + 0.45 * thick, s));
        }
    }
    stands
}

/// 1 where they stand thickest, 0 where none do.
fn thicket(at: Vec3, trunk: f32) -> f32 {
    let near = ((SHADE - trunk) / 2.5).clamp(0.0, 1.0);
    let company = patchy(at.x / 3.4 + 17.0, at.z / 3.4, 61) * 0.65 + patchy(at.x / 1.3, at.z / 1.3 + 5.0, 67) * 0.35;
    near * ((company - 0.47) * 5.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fronds_are_whole_and_stand_knee_high() {
        for seed in 0..60 {
            for simple in 0..3 {
                let mut plant = Bracken { simple, ..default() };
                plant.plant(Vec3::ZERO, 1.0, seed * 7919);
                plant.shaded(|_| 0.0);
                plant.litter(Vec3::ZERO, Vec3::new(0.3, 0.9, 0.3).normalize(), 1.0, seed);
                assert!(plant.indices.iter().all(|i| (*i as usize) < plant.positions.len()));
                assert!(plant.positions.iter().chain(&plant.normals).flatten().all(|v| v.is_finite()));
                assert!(plant.colors.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
                let high = plant.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
                assert!((0.4..1.9).contains(&high), "{high} m");
                let most = [2600, 900, 170][simple];
                assert!(plant.indices.len() / 3 < most, "{} triangles", plant.indices.len() / 3);
            }
        }
    }

    /// Where the thickets are, to know where to stand for a picture.
    #[test]
    #[ignore]
    fn where_they_are() {
        let trees = [[-13.7, 27.4], [-15.6, 52.5], [-18.6, 33.1], [0.2, 51.6], [11.3, 57.9], [-28.0, 35.5], [-11.0, 50.9], [-1.8, 43.6], [-14.1, 38.2], [6.5, 57.8], [-8.4, 37.7], [6.0, 26.9], [-20.7, 47.4], [-7.7, 45.9], [1.0, 36.4], [11.0, 43.5], [-4.8, 30.5], [-10.6, 42.1], [-7.1, 24.6], [0.8, 21.6]].map(Vec2::from);
        for z in 0..44 {
            let row: String = (0..50)
                .map(|x| {
                    let p = Vec3::new(18.0 - x as f32, 0.0, 18.0 + z as f32);
                    let trunk = trees.iter().map(|t| t.distance(p.xz())).fold(f32::MAX, f32::min);
                    if trunk < 0.75 { 'T' } else { b" .:-=+*#%@"[(thicket(p, trunk) * 9.0) as usize] as char }
                })
                .collect();
            println!("{:>3} {row}", 18 + z);
        }
    }

    /// For looking at without the game: `scripts/look/bracken.py`.
    #[test]
    #[ignore]
    fn drawn_to_a_file() {
        let plants: Vec<_> = (0..40u32)
            .map(|i| (Vec3::new(pseudo_rand(i * 5) * 4.0 - 2.0, 0.0, pseudo_rand(i * 5 + 1) * 4.0 - 2.0), Vec3::Y, 0.7 + 0.35 * pseudo_rand(i * 5 + 2), i * 7919))
            .collect();
        for simple in 0..3 {
            for (name, plants) in [("one", &plants[3..4]), ("many", &plants[..])] {
                let s = stand(plants, if name == "one" { plants[0].0 } else { Vec3::ZERO }, simple);
                let text = format!("[{:?},{:?},{:?},{:?}]", s.positions, s.normals, s.colors, s.indices);
                std::fs::write(format!("target/bracken-{name}-{simple}.json"), text).unwrap();
            }
        }
    }
}
