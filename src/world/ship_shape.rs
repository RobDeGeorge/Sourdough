//! What of the ship is solid: a few simple bodies cut from her own model, so that they fit whatever becomes of it. One shape for
//! everybody who meets her: feet, blades, shots, portals. They are full inside, so whoever gets in is pushed out again; a skin
//! alone would let one stand in it. Her own way through trees and against the ground is `BODY` in ship.rs.

use avian3d::math::*;
use avian3d::prelude::*;
use bevy::prelude::*;

/// Along her, where the body is cut into pieces that are each nearly convex, and how far they reach into one another.
const CUTS: [f32; 7] = [-4.5, -3.3, -1.6, 0.2, 1.75, 3.0, 4.7];
const LAP: f32 = 0.3;

/// The bodies of her hull, from the corners of its mesh.
pub fn hull(points: &[Vec3]) -> Vec<Collider> {
    let pick = |inside: &dyn Fn(Vec3) -> bool| whole(points.iter().copied().filter(|p| inside(*p)));
    // Astern the fin and the tailplane stand out of her body.
    let mut all: Vec<_> = CUTS
        .windows(2)
        .map(|w| pick(&|p| (w[0] - LAP..=w[1] + LAP).contains(&p.z) && p.x.abs() < 1.3 && p.y < 1.6 && (p.z < 2.6 || p.y < 1.45 && p.x.abs() < 0.62)))
        .collect();
    all.extend([-1.0, 1.0].map(|side| pick(&|p| p.x * side > 1.0 && p.y > 1.2 && p.z < 2.0)));
    all.push(pick(&|p| p.x.abs() < 0.3 && p.y > 1.2 && p.z > 2.4));
    all.push(pick(&|p| p.z > 3.3 && (1.0..1.25).contains(&p.y)));
    if all.iter().any(Option::is_none) {
        warn!("the ship: a part of her hull cannot be made solid, her model has changed");
    }
    all.into_iter().flatten().collect()
}

/// One body for a part that is nearly convex by itself: a pod, a leg, the windscreen, the canopy.
pub fn whole(points: impl IntoIterator<Item = Vec3>) -> Option<Collider> {
    let points: Vec<_> = points.into_iter().map(|p| p.real()).collect();
    if points.len() < 4 { None } else { Collider::convex_hull(&points) }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::player::motion::tests::{TICK, world};
    use crate::player::motion::{Motion, Solids, advance, body_collider};

    /// The corners of one part of her, as the file has them, in her own space. The part and what it hangs from only stand off, unturned.
    fn part(called: &str) -> Vec<Vec3> {
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/petrel.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let file: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let data = &glb[28 + long..];
        let nodes = file["nodes"].as_array().unwrap();
        let mut at = nodes.iter().position(|n| n["name"] == called).unwrap();
        let mesh = nodes[at]["mesh"].as_u64().unwrap() as usize;
        let triple = |v: &serde_json::Value| Vec3::from_slice(&v.as_array().map_or(vec![0.0; 3], |a| a.iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<_>>()));
        let mut off = Vec3::ZERO;
        loop {
            assert!(nodes[at].get("rotation").is_none() && nodes[at].get("scale").is_none(), "{called} is turned: this test cannot read it");
            off += triple(&nodes[at]["translation"]);
            match nodes.iter().position(|n| n["children"].as_array().is_some_and(|c| c.iter().any(|c| c.as_u64() == Some(at as u64)))) {
                Some(up) => at = up,
                None => break,
            }
        }
        let mut all = Vec::new();
        for piece in file["meshes"][mesh]["primitives"].as_array().unwrap() {
            let a = &file["accessors"][piece["attributes"]["POSITION"].as_u64().unwrap() as usize];
            assert_eq!(a["componentType"], 5126);
            let view = &file["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
            let from = (view["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
            let step = view["byteStride"].as_u64().unwrap_or(12) as usize;
            for i in 0..a["count"].as_u64().unwrap() as usize {
                let one = |k: usize| f32::from_le_bytes(data[from + i * step + k * 4..][..4].try_into().unwrap());
                all.push(off + Vec3::new(one(0), one(1), one(2)));
            }
        }
        all
    }

    fn all() -> Vec<Collider> {
        let mut all = hull(&part("Ship_Plain_Hull"));
        assert_eq!(all.len(), CUTS.len() - 1 + 4);
        all.extend(["Ship_Pod_R", "Ship_Pod_L", "Ship_Leg_F", "Ship_Leg_R", "Ship_Leg_L", "Ship_Hood", "Ship_Screen"].map(|n| whole(part(n)).unwrap()));
        all
    }

    fn holds(all: &[Collider], p: Vec3, near: f32) -> bool {
        all.iter().any(|c| c.distance_to_point(RVector::ZERO, Quat::IDENTITY, p.real(), true) <= near.real())
    }

    #[test]
    fn it_is_as_large_as_she_looks() {
        let all = all();
        let skin = part("Ship_Hull");
        let out = skin.iter().filter(|p| !holds(&all, **p, 0.05)).count();
        assert!(out * 50 < skin.len(), "{out} of {} corners stick out", skin.len());
        assert!(skin.iter().all(|p| holds(&all, *p, 0.30)));
        // In the cockpit, in the glass, in the pilot's place.
        for full in [Vec3::new(0.0, 0.6, -1.0), Vec3::new(0.0, 1.5, -0.8), Vec3::new(0.6, 1.4, -1.0), Vec3::new(0.0, 1.2, -1.8), Vec3::new(2.93, 1.44, 0.7)] {
            assert!(holds(&all, full, 0.0), "hollow at {full}");
        }
        // Under a wing, and before the tail over her back, there is air.
        for free in [Vec3::new(2.0, 0.6, 0.2), Vec3::new(-2.1, 0.0, 0.7), Vec3::new(0.0, 2.2, 1.0), Vec3::new(1.2, 0.3, 3.4)] {
            assert!(!holds(&all, free, 0.02), "something at {free}");
        }
    }

    /// The pilot hears what happens beside her, muffled, and not nothing: her bodies reach into one another, and are one skin.
    #[test]
    fn one_hears_out_of_her() {
        use nature_sound::rays::{Hit, Material, Source, Tracer};
        let mut app = world(all().into_iter().map(|c| (c, Transform::default())));
        let lost = app
            .world_mut()
            .run_system_once(move |space: SpatialQuery| {
                let round = |from: [f32; 3], way: [f32; 3], far: f32| {
                    let hit = space.cast_ray(Vec3::from(from), Dir3::new(Vec3::from(way)).ok()?, far, false, &default())?;
                    Some(Hit { distance: hit.distance, normal: (-Vec3::from(way)).to_array(), material: Material { skin: super::super::real_space::SHIP, ..Material::METAL }, onward: None })
                };
                let open = |_: [f32; 3], _: [f32; 3], _: f32| None;
                let eye = super::super::ship::PILOT.to_array();
                (0..12)
                    .map(|n| {
                        let turn = n as f32 / 12.0 * std::f32::consts::TAU;
                        let at = [turn.sin() * 5.0, -0.6, turn.cos() * 5.0 - 0.8];
                        let heard = |world: &dyn Fn([f32; 3], [f32; 3], f32) -> Option<Hit>| {
                            let (mut t, world) = (Tracer::new(3), |a: [f32; 3], b: [f32; 3], c: f32| world(a, b, c));
                            (0..60).for_each(|_| t.listen(&world, eye, &[Source { id: 1, at }], 60, 1.0 / 60.0));
                            t.heard(1).map_or([0.0; 3], |h| h.direct.gain)
                        };
                        let (shut, free) = (heard(&round), heard(&open));
                        [0, 1, 2].map(|b| 20.0 * (shut[b].max(1e-6) / free[b]).log10())
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap();
        println!("{lost:.0?}");
        assert!(lost.iter().all(|l| (-24.0..-6.0).contains(&l[0]) && l[2] < l[0] - 8.0), "{lost:.0?}");
    }

    /// From all round, on foot and in the air, standing level and on a slope: nobody gets into her.
    #[test]
    fn nobody_walks_into_her() {
        for tilt in [Quat::IDENTITY, Quat::from_euler(EulerRot::YXZ, 0.7, 0.20, -0.25)] {
            let stands = Transform::from_xyz(0.0, 1.05, 0.0).with_rotation(tilt);
            let mut app = world(all().into_iter().map(|c| (c, stands)));
            app.world_mut()
                .run_system_once(move |query: MoveAndSlide| {
                    let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                    let solids = Solids { query: &query, shape: &shape, filter: &filter };
                    let slim = Collider::capsule(0.26, 1.10);
                    for from in 0..24 {
                        let way = Quat::from_rotation_y(from as f32 / 24.0 * std::f32::consts::TAU) * Vec3::X;
                        for (high, pace) in [(0.0, 4.6), (0.0, 8.4), (1.3, 6.0), (2.6, 6.0)] {
                            let mut m = Motion::standing_at(way * 7.0 + Vec3::Y * high);
                            for _ in 0..(3.0 / TICK.as_secs_f32()) as usize {
                                let wish = -way * pace;
                                if high == 0.0 {
                                    advance(&mut m, &solids, wish, false, TICK);
                                } else {
                                    m.pos = solids.slide(m.pos, wish, TICK, false).0;
                                }
                                let inside = query.spatial_query.shape_intersections(&slim, m.pos.real(), Quat::IDENTITY, &filter);
                                assert!(inside.is_empty(), "from {from}, {high} m up, tilted {tilt}: inside her at {}", m.pos);
                            }
                        }
                    }
                })
                .unwrap();
        }
    }

    /// She comes down on somebody, or slides against them: aside they go, a little each tick, and never stay in her.
    #[test]
    fn whoever_is_in_her_way_is_put_aside() {
        for at in [Vec3::new(1.0, 0.0, -2.0), Vec3::new(0.2, 0.0, 1.0), Vec3::new(-2.2, 0.0, 0.6), Vec3::new(0.0, 0.0, 3.9)] {
            let mut m = Motion::standing_at(at);
            for i in 0..200 {
                // At 0.75 m/s, as she sets down.
                let high = (3.4 - i as f32 * 0.75 * TICK.as_secs_f32()).max(1.05);
                let mut app = world(all().into_iter().map(|c| (c, Transform::from_xyz(0.0, high, 0.0))));
                let was = m;
                m = app
                    .world_mut()
                    .run_system_once(move |query: MoveAndSlide| {
                        let (shape, filter) = (body_collider(), SpatialQueryFilter::default());
                        let mut m = was;
                        advance(&mut m, &Solids { query: &query, shape: &shape, filter: &filter }, Vec3::ZERO, false, TICK);
                        m
                    })
                    .unwrap();
                assert!(m.pos.distance(was.pos) < 0.35 && m.feet().y > -0.05, "from {at}: thrown from {} to {}", was.pos, m.pos);
            }
            let mut app = world(all().into_iter().map(|c| (c, Transform::from_xyz(0.0, 1.05, 0.0))));
            let inside = app
                .world_mut()
                .run_system_once(move |space: SpatialQuery| space.shape_intersections(&Collider::capsule(0.24, 1.10), m.pos.real(), Quat::IDENTITY, &default()).len())
                .unwrap();
            assert_eq!(inside, 0, "from {at}: still in her at {}", m.pos);
        }
    }
}
