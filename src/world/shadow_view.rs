//! Leaves out of the shadow map of the sun and moon what cannot throw a shadow on anything in view.
//!
//! The engine draws into it whatever lies in a square of 118 metres, though shadows are
//! shown only as far as `CascadeShadowConfig` says, 45 metres ahead of the eye: things behind
//! you, too, and beside you, whose shadow falls where you do not look. Counted at the ten spots
//! of `mt speed`: 1.7 million triangles, of which 1 million could be of use.
//!
//! Seen from the light, what you see is a flat shape with at most eight corners, and what
//! may shade it lies in front of that shape. The engine sorts by six planes, four of
//! them for the sides; here those four are laid along the shape instead of the square.
//! The map itself, and so every shadow, stays as it was.
//!
//! In `assets/switches.json`: `shadow_view`.

use bevy::camera::primitives::CascadesFrusta;
use bevy::light::{CascadeShadowConfig, SimulationLightSystems};
use bevy::math::Vec3A;
use bevy::prelude::*;
use bevy::shape::HalfSpace;

use crate::switches::switched_on;

/// Metres of room all round: shadows have soft edges and are looked up a little off the surface.
const ROOM: f32 = 1.0;

pub struct ShadowViewPlugin;

impl Plugin for ShadowViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            fit.run_if(switched_on("shadow_view"))
                .after(SimulationLightSystems::UpdateLightFrusta)
                .before(SimulationLightSystems::CheckLightVisibility),
        );
    }
}

fn fit(
    eyes: Query<(&GlobalTransform, &Projection), With<Camera3d>>,
    mut lights: Query<(&GlobalTransform, &DirectionalLight, &CascadeShadowConfig, &mut CascadesFrusta)>,
) {
    for (light, shines, config, mut frusta) in &mut lights {
        if !shines.shadow_maps_enabled {
            continue;
        }
        let turn = light.rotation();
        for (view, cascades) in &mut frusta.frusta {
            let Ok((eye, projection)) = eyes.get(*view) else { continue };
            for (frustum, far) in cascades.iter_mut().zip(&config.bounds) {
                let seen = projection.get_frustum_corners(-config.minimum_distance, -far).map(|c| Vec3::from(eye.affine().transform_point3a(Vec3A::from(c))));
                if let Some(sides) = sides(&seen, turn) {
                    // The first four are the sides; near and far stay the engine's.
                    frustum.0.half_spaces[..4].copy_from_slice(&sides);
                }
            }
        }
    }
}

/// Four planes along the light, close around all that is seen.
fn sides(seen: &[Vec3; 8], light: Quat) -> Option<[HalfSpace; 4]> {
    let (x, y) = (light * Vec3::X, light * Vec3::Y);
    let shape = around(seen.map(|p| Vec2::new(p.dot(x), p.dot(y))).to_vec());
    if shape.len() < 3 {
        return None;
    }
    // A point is inside an edge if `way.dot(point) + off` is not negative.
    let edges: Vec<(Vec2, f32)> = (0..shape.len())
        .map(|i| {
            let way = (shape[(i + 1) % shape.len()] - shape[i]).perp().normalize();
            (way, ROOM - way.dot(shape[i]))
        })
        .collect();
    let n = edges.len();
    let mut best = (f32::MAX, [0; 4]);
    if n < 4 {
        best.1 = [0, 1, 2, 2];
    }
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                for d in c + 1..n {
                    let size = left(&shape, [a, b, c, d].map(|i| edges[i]));
                    if size < best.0 {
                        best = (size, [a, b, c, d]);
                    }
                }
            }
        }
    }
    Some(best.1.map(|i| {
        let (way, off) = edges[i];
        HalfSpace::new((x * way.x + y * way.y).extend(off))
    }))
}

/// The corners of the smallest shape without dents round all points, against the clock.
fn around(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = Vec2>| {
        let mut out: Vec<Vec2> = vec![];
        for p in points {
            // Corners a hair apart, as those at the eye are, would give edges that point anywhere.
            if out.last().is_some_and(|q| q.distance(p) < 1e-3) {
                continue;
            }
            while out.len() > 1 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(p - out[out.len() - 2]) <= 1e-4 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut shape = half(&mut points.iter().copied());
    shape.extend(half(&mut points.iter().rev().copied()));
    shape
}

/// How much four edges leave of a very large square round the shape: one that is open to a side leaves far too much.
fn left(shape: &[Vec2], edges: [(Vec2, f32); 4]) -> f32 {
    let middle = shape.iter().sum::<Vec2>() / shape.len() as f32;
    let mut rest: Vec<Vec2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| middle + Vec2::new(a, b) * 2000.0).to_vec();
    for (way, off) in edges {
        let mut kept = Vec::with_capacity(rest.len() + 1);
        for i in 0..rest.len() {
            let (p, q) = (rest[i], rest[(i + 1) % rest.len()]);
            let (a, b) = (way.dot(p) + off, way.dot(q) + off);
            if a >= 0.0 {
                kept.push(p);
            }
            if a * b < 0.0 {
                kept.push(p + (q - p) * (a / (a - b)));
            }
        }
        rest = kept;
    }
    (0..rest.len()).map(|i| (rest[i] - middle).perp_dot(rest[(i + 1) % rest.len()] - middle)).sum::<f32>().abs() * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looks() -> impl Iterator<Item = (GlobalTransform, Quat)> {
        (0..400).map(|n| {
            let n = n as f32;
            let eye = Transform::from_xyz(n.sin() * 40.0, 3.0 + n % 7.0, n.cos() * 40.0).with_rotation(Quat::from_euler(EulerRot::YXZ, n * 0.7, (n * 0.37).sin() * 1.4, 0.0));
            let sun = Vec3::new(-0.42, 0.05 + (n * 0.11).sin().abs(), (n * 0.23).cos()).normalize();
            (eye.into(), Transform::from_translation(sun).looking_at(Vec3::ZERO, Vec3::Y).rotation)
        })
    }

    fn corners(eye: &GlobalTransform) -> [Vec3; 8] {
        let lens = Projection::Perspective(PerspectiveProjection { aspect_ratio: 2.0, fov: 1.05, ..default() });
        lens.get_frustum_corners(-0.1, -45.0).map(|c| eye.transform_point(c.into()))
    }

    fn inside(sides: &[HalfSpace; 4], p: Vec3) -> bool {
        sides.iter().all(|s| s.normal_d().dot(p.extend(1.0)) >= 0.0)
    }

    /// The one thing that must never happen: something is left out whose shadow would be seen.
    #[test]
    fn whatever_shades_a_place_in_view_is_kept() {
        for (eye, light) in looks() {
            let seen = corners(&eye);
            let sides = sides(&seen, light).expect("a shape");
            let up = light * Vec3::Z;
            for n in 0..200 {
                // Some place in view, and something that stands in its light.
                let part = |k: f32| ((n as f32 + 1.0) * k).sin().abs();
                let (a, b, c) = (part(1.3), part(2.1), part(3.7));
                let mix = |k: usize| seen[k].lerp(seen[k + 1], a).lerp(seen[k + 3].lerp(seen[k + 2], a), b);
                let place = mix(0).lerp(mix(4), c);
                for high in [0.0, 5.0, 300.0] {
                    assert!(inside(&sides, place + up * high), "seen from {eye:?} by {light}");
                }
            }
        }
    }

    fn shows(view: &bevy::camera::primitives::Frustum, p: Vec3) -> bool {
        view.0.half_spaces.iter().all(|s| s.normal_d().dot(p.extend(1.0)) >= 0.0)
    }

    /// A gull, or the ship, comes from behind the eye with a low sun at its back: it is never in view
    /// itself, and its shadow runs over the ground ahead. As long as it does, the engine must draw it.
    #[test]
    fn what_flies_up_from_behind_throws_its_shadow_ahead() {
        for low in [4.0_f32, 8.0, 15.0, 30.0] {
            for turned in [0.0_f32, 0.5, 2.0, 4.0] {
                let turn = Quat::from_rotation_y(turned);
                let eye = GlobalTransform::from(Transform::from_xyz(12.0, 1.7, -30.0).with_rotation(turn * Quat::from_rotation_x(-0.1)));
                let ahead = turn * Vec3::NEG_Z;
                let sun = -ahead * low.to_radians().cos() + Vec3::Y * low.to_radians().sin();
                let light = Transform::from_translation(sun).looking_at(Vec3::ZERO, Vec3::Y).rotation;
                let seen = corners(&eye);
                let sides = sides(&seen, light).unwrap();
                let lens = Projection::Perspective(PerspectiveProjection { aspect_ratio: 2.0, fov: 1.05, far: 45.0, ..default() });
                let view = lens.compute_frustum(&eye);
                let mut from_behind = 0;
                // Its shadow goes along the ground, from under the eye to where shadows end.
                for step in 0..90 {
                    let ground = Vec3::new(12.0, 0.0, -30.0) + ahead * step as f32 * 0.5;
                    if !shows(&view, ground) {
                        continue;
                    }
                    for high in [3.0_f32, 6.0, 12.0] {
                        let flies = ground + sun * (high / sun.y);
                        if (flies - eye.translation()).dot(ahead) < 0.0 {
                            from_behind += 1;
                            assert!(!shows(&view, flies));
                            assert!(inside(&sides, flies), "{high} m up, sun at {low} degrees, {step}");
                        }
                    }
                }
                assert!(from_behind > 20, "sun at {low} degrees: only {from_behind} places tried");
            }
        }
    }

    #[test]
    fn it_leaves_out_what_is_behind() {
        // Looking north with the sun overhead: nothing behind the back can shade what is seen.
        let eye = GlobalTransform::from(Transform::from_xyz(0.0, 2.0, 0.0));
        let light = Transform::from_translation(Vec3::Y).looking_at(Vec3::ZERO, Vec3::X).rotation;
        let sides = sides(&corners(&eye), light).unwrap();
        assert!(inside(&sides, Vec3::new(0.0, 9.0, -20.0)));
        assert!(!inside(&sides, Vec3::new(0.0, 9.0, 4.0)));
        assert!(!inside(&sides, Vec3::new(40.0, 9.0, -10.0)));
    }

    #[test]
    fn the_four_sides_are_closed() {
        for (eye, light) in looks() {
            let sides = sides(&corners(&eye), light).unwrap();
            let (x, y) = (light * Vec3::X, light * Vec3::Y);
            let middle = corners(&eye).iter().sum::<Vec3>() / 8.0;
            for n in 0..32 {
                let way = Vec2::from_angle(n as f32 * 0.196);
                assert!(!inside(&sides, middle + (x * way.x + y * way.y) * 400.0), "open to {way}");
            }
        }
    }
}
