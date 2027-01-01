//! Counts, without drawing anything, how much hair comes out through a hat: every cut and beard with every hat on every head of the
//! character page, and the islanders, whose hair and hat are one file. Maud saw it on Mara on 1 January 2027: a dark fan on blue wool.
//!
//! From the middle of the hat, further down from its axis at the hair's own height, one looks at every piece of hair. If the hat lies
//! between, and nothing of it beyond, that hair is outside. What hangs out under the edge is not: at its height there is no hat.
//! (From one middle for all, a tail that stands off below the edge was counted too: a line to it goes down through the cloth.)

use std::collections::BTreeMap;
use std::path::Path;

use super::super::figure;
use super::super::folk::{HAIR, HATS, Garment};
use super::super::kit::Part;
use super::super::someone::HEADS;
use super::*;

/// As it is today: nothing may be worse than this file says. `HATTED=write` writes it anew.
const KNOWN: &str = "tests/hair_hats.json";
/// So many square centimetres more are no change.
const GIVES: f32 = 1.0;
/// Hair that lies in the cloth is not seen.
const SKIN: f32 = 0.0005;
const SLICES: usize = 72;

type Tris = Vec<[Vec3; 3]>;

/// The triangles of a file, by the name of what they are painted with.
fn triangles(file: &str) -> Vec<(String, Vec<Vec3>, Vec<[u32; 3]>)> {
    let glb = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people").join(file).with_extension("glb")).unwrap_or_else(|e| panic!("{file}: {e}"));
    let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let said: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
    let bin = &glb[28 + long..];
    let read = |acc: &serde_json::Value, wide: usize| -> Vec<&[u8]> {
        let acc = &said["accessors"][acc.as_u64().unwrap() as usize];
        let view = &said["bufferViews"][acc["bufferView"].as_u64().unwrap() as usize];
        let [at, more, step, n] = [&view["byteOffset"], &acc["byteOffset"], &view["byteStride"], &acc["count"]].map(|v| v.as_u64().map(|v| v as usize));
        (0..n.unwrap()).map(|i| &bin[at.unwrap_or(0) + more.unwrap_or(0) + i * step.unwrap_or(wide)..][..wide]).collect()
    };
    let mut all = vec![];
    for prim in said["meshes"].as_array().unwrap().iter().flat_map(|m| m["primitives"].as_array().unwrap()) {
        let points: Vec<Vec3> = read(&prim["attributes"]["POSITION"], 12).iter().map(|b| Vec3::from([0, 1, 2].map(|k| f32::from_le_bytes(b[4 * k..][..4].try_into().unwrap())))).collect();
        let wide = if said["accessors"][prim["indices"].as_u64().unwrap() as usize]["componentType"] == 5125 { 4 } else { 2 };
        let corners: Vec<u32> = read(&prim["indices"], wide).iter().map(|b| b.iter().rev().fold(0, |sum, byte| sum << 8 | u32::from(*byte))).collect();
        let name = prim["material"].as_u64().and_then(|m| said["materials"][m as usize]["name"].as_str()).unwrap_or_default();
        all.push((name.to_string(), points, corners.as_chunks::<3>().0.to_vec()));
    }
    all
}

fn placed(points: &[Vec3], tris: &[[u32; 3]]) -> Tris {
    tris.iter().map(|t| t.map(|i| points[i as usize])).collect()
}

/// How far along `way` the last of a hat is met, if at all.
fn last<'a>(hat: impl Iterator<Item = &'a [Vec3; 3]>, from: Vec3, way: Vec3) -> Option<f32> {
    let met = |[a, b, c]: &[Vec3; 3]| {
        let (e, f) = (*b - *a, *c - *a);
        let h = way.cross(f);
        let det = e.dot(h);
        if det.abs() < 1e-14 {
            return None;
        }
        let s = from - *a;
        let (u, q) = (s.dot(h) / det, s.cross(e));
        let (v, far) = (way.dot(q) / det, f.dot(q) / det);
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some(far)
    };
    hat.filter_map(met).max_by(f32::total_cmp)
}

/// Square centimetres of hair outside the hat, and by how many millimetres at the most.
fn outside(hair: &Tris, hat: &Tris) -> [f32; 2] {
    let ends = |k: usize| hat.iter().flatten().map(|p| p[k]).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let (low, high) = ends(1);
    let middle = Vec3::new(0.0, low + 0.35 * (high - low), 0.5 * (ends(2).0 + ends(2).1));
    // Every line goes out from the axis, so it meets only what lies in its own slice of the cake.
    let slice = |p: Vec3| (((p.x.atan2(p.z - middle.z) / std::f32::consts::TAU + 0.5) * SLICES as f32) as usize).min(SLICES - 1);
    let mut cake = vec![vec![]; SLICES];
    for (i, t) in hat.iter().enumerate() {
        let mut at = t.map(slice);
        at.sort_unstable();
        // Across the seam of the circle, or over its very middle: into all.
        let those = if at[2] - at[0] < SLICES / 4 { at[0]..=at[2] } else { 0..=SLICES - 1 };
        those.for_each(|k| cake[k].push(i));
    }
    let [mut area, mut deep] = [0.0_f32; 2];
    for [a, b, c] in hair {
        let lies = (*a + *b + *c) / 3.0;
        let from = middle.with_y(middle.y.min(lies.y));
        let to = lies - from;
        let over = last(cake[slice(lies)].iter().map(|i| &hat[*i]), from, to.normalize_or_zero()).map_or(0.0, |far| to.length() - far - SKIN);
        if over > 0.0 {
            area += (*b - *a).cross(*c - *a).length() * 0.5e4;
            deep = deep.max((over + SKIN) * 1000.0);
        }
    }
    [area, deep]
}

/// Whoever stands on the island in a hat. It is part of their clothes there: what of them lies above the eyes.
fn islanders() -> BTreeMap<String, [f32; 2]> {
    let mut all = BTreeMap::new();
    for who in ["mara", "sailor", "fisher"] {
        for far in ["", "3", "9"] {
            let parts = triangles(&format!("islander-{who}-b{far}"));
            let of = |is: &dyn Fn(&str) -> bool| parts.iter().filter(|p| is(&p.0)).flat_map(|p| placed(&p.1, &p.2)).collect::<Tris>();
            let hat: Tris = of(&|name| name == "Suit").into_iter().filter(|t| t.iter().all(|p| p.y > 1.585)).collect();
            let hair = of(&|name| name == "Hair" || name.starts_with("Strands"));
            if hat.len() > 50 && !hair.is_empty() {
                all.insert(format!("islander {who}{far}"), outside(&hair, &hat));
            }
        }
    }
    all
}

/// Everybody of the character page: of all heads the one on which it is worst.
fn page() -> (BTreeMap<String, [f32; 2]>, Vec<String>) {
    let kit = Kit::read(&std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/people/kit.folk")).unwrap()).unwrap();
    let mut files: BTreeMap<String, (Vec<Vec3>, Vec<[u32; 3]>)> = BTreeMap::new();
    let (mut all, mut whose) = (BTreeMap::<String, [f32; 2]>::new(), vec![]);
    for head in &HEADS {
        let mut seen = std::collections::BTreeSet::new();
        for (cut, beard, hat) in HAIR.iter().flat_map(|c| ["none", "short", "full"].into_iter().flat_map(move |b| HATS[1..].iter().map(move |h| (c.id, b, h.id)))) {
            let who = Person { from: head.id.into(), cut: cut.into(), beard: beard.into(), hat: Garment { is: hat.into(), dye: None, worn: 0.5 }, ..default() };
            let who = figure::dressed(&who, false);
            let goes = kit.goes(&who).unwrap();
            let (mut hats, mut hairs) = (vec![], vec![]);
            for piece in figure::pieces(&who).into_iter().filter(|p| matches!(p.follows, Follows::Own(_) | Follows::Hair(_) | Follows::Hat(_))) {
                let file = figure::in_the_world(piece.file.clone());
                let (points, tris) = files.entry(file.clone()).or_insert_with(|| { let (_, p, t) = triangles(&file).swap_remove(0); (p, t) });
                let n = points.len();
                let is_hat = piece.called.starts_with("Hat_");
                if !is_hat && !seen.insert((file, hat)) {
                    continue;
                }
                let part = Part::new(&kit, piece.follows, points.clone(), vec![Vec3::Y; n], vec![Vec4::ONE; n], vec![], tris.clone());
                let lies = placed(&part.shaped(&goes).0, tris);
                if is_hat { hats.extend(lies) } else { hairs.push((piece.called, lies)) }
            }
            assert!(!hats.is_empty(), "{hat} is no hat");
            for (called, hair) in hairs {
                let now = outside(&hair, &hats);
                if now[0] > GIVES {
                    whose.push(format!("{} in {hat}: {:.0} cm2, {:.1} mm", head.id, now[0], now[1]));
                }
                let worst = all.entry(format!("{hat} | {called} {}", if called == "Beard" { beard } else { &who.cut })).or_default();
                *worst = [worst[0].max(now[0]), worst[1].max(now[1])];
            }
        }
    }
    (all, whose)
}

#[test]
fn no_more_hair_comes_through_the_hats() {
    let began = std::time::Instant::now();
    let mut now = islanders();
    let (page, whose) = page();
    now.extend(page);
    println!("counted in {:.0} s", began.elapsed().as_secs_f32());
    assert!(now.len() > 6, "{now:?}");
    let now: BTreeMap<String, [f32; 2]> = now.into_iter().map(|(k, v)| (k, v.map(|v| (v * 10.0).ceil() / 10.0))).collect();
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(KNOWN);
    let said = serde_json::to_string_pretty(&now).unwrap();
    println!("hair outside the hat, cm2 and mm: {said}");
    if std::env::var("HATTED").is_ok_and(|v| v == "write") {
        std::fs::write(file, said).unwrap();
        return;
    }
    let known: BTreeMap<String, [f32; 2]> = std::fs::read(file).ok().and_then(|f| serde_json::from_slice(&f).ok()).unwrap_or_default();
    let worse: Vec<String> = now.iter().filter(|(k, v)| v[0] > known.get(*k).map_or(0.0, |was| was[0] * 1.05) + GIVES).map(|(k, v)| format!("{k}: {:.1} cm2, up to {:.1} mm, was {:?}", v[0], v[1], known.get(k))).collect();
    assert!(worse.is_empty(), "more hair comes through the hats than before:\n{}\n{}\n{said}", worse.join("\n"), whose.join("; "));
}

/// The counting itself: a cap over a ball, and a lock over it, in it and hanging out under its edge.
#[test]
fn a_lock_over_a_cap_is_seen() {
    let round = |r: f32| (0..32).flat_map(move |i| (0..8).map(move |k| {
        let at = |i: i32, k: i32| { let (a, e) = (i as f32 * std::f32::consts::TAU / 32.0, k as f32 * std::f32::consts::FRAC_PI_2 / 8.0); Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos()) * r };
        [[at(i, k), at(i + 1, k), at(i, k + 1)], [at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)]]
    })).flatten().collect::<Tris>();
    let cap = round(0.10);
    let lock = |y: f32, z: f32| vec![[Vec3::new(-0.01, y, z), Vec3::new(0.01, y, z), Vec3::new(0.0, y + 0.02, z)]];
    assert_eq!(outside(&lock(0.03, 0.085), &cap), [0.0, 0.0], "inside");
    assert_eq!(outside(&lock(-0.08, 0.12), &cap), [0.0, 0.0], "under the edge");
    assert_eq!(outside(&lock(-0.01, 0.14), &cap), [0.0, 0.0], "just under the edge, standing off");
    let [area, deep] = outside(&lock(0.03, 0.12), &cap);
    assert!((area - 2.0).abs() < 0.01 && deep > 15.0, "{area} {deep}");
}
