//! The arm that carries the ship's searchlight: folded behind two doors under her nose, and out below it while the lamp
//! burns. Its parts and how they lie folded come from `blender/petrel.py`; where they go is worked out here. What the light
//! does is `ship_lights.rs`, which asks here where the glass is.

use bevy::prelude::*;

use super::ship::Ship;

/// Seconds from folded to out, from where on the lamp burns, and how many seconds it takes to come up.
const SWINGS_OUT: f32 = 1.0;
const LIGHTS: f32 = 0.67;
const WARMS: f32 = 0.25;
/// Out: how far the two halves of the arm lean down from level, in radians, and how far the doors stand open.
const UPPER: f32 = -0.960;
const FORE: f32 = -0.209;
const DOORS: f32 = 2.653;

/// The parts by name, each hanging from the one before it.
pub const PARTS: [&str; 4] = ["Ship_Search_Upper", "Ship_Search_Fore", "Ship_Search_Ring", "Ship_Search_Lamp"];
const DOOR: [&str; 2] = ["Ship_Lamp_Door_R", "Ship_Lamp_Door_L"];
const GLASS: &str = "Ship_Lamp_1";

/// How it is built: where each part sits on the one before it, folded.
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    parts: [Transform; 4],
    doors: [Transform; 2],
    glass: Vec3,
}

fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The same with some weight in it: a little too far, and back.
fn heavy(t: f32) -> f32 {
    const OVER: f32 = 0.035;
    if t < 0.75 { (1.0 + OVER) * soft(t / 0.75) } else { 1.0 + OVER * (1.0 - soft((t - 0.75) / 0.25)) }
}

impl Rig {
    pub fn read(at: impl Fn(&str) -> Option<Transform>) -> Option<Self> {
        let [a, b, c, d] = PARTS.map(&at);
        let [r, l] = DOOR.map(&at);
        Some(Self { parts: [a?, b?, c?, d?], doors: [r?, l?], glass: at(GLASS)?.translation })
    }

    /// Each part on the one before it, `out` of the way (0 to 1), with the lamp pointing by `points`: turn and rise in her own
    /// space. It only turns once it is clear of the doors.
    fn pose(&self, out: f32, points: Vec2) -> [Transform; 4] {
        let points = points * soft((out - 0.55) / 0.45);
        let folded = self.parts[1].rotation.to_scaled_axis().x;
        let upper = UPPER * heavy((out - 0.2) / 0.8);
        let fore = folded + (FORE - folded) * heavy((out - 0.15) / 0.85);
        let turned = [
            Quat::from_rotation_x(upper),
            Quat::from_rotation_x(fore - upper),
            // The ring stays level however the arm leans.
            Quat::from_rotation_x(-fore) * Quat::from_rotation_y(points.x),
            Quat::from_rotation_x(points.y),
        ];
        std::array::from_fn(|i| self.parts[i].with_rotation(turned[i]))
    }

    /// The same, each in her own space.
    pub fn placed(&self, out: f32, points: Vec2) -> [Transform; 4] {
        let mut on = Transform::IDENTITY;
        self.pose(out, points).map(|part| {
            on = on * part;
            on
        })
    }

    /// The middle of the glass in her own space.
    fn glass(&self, out: f32, points: Vec2) -> Vec3 {
        self.placed(out, points)[3].transform_point(self.glass)
    }

    fn doors(&self, out: f32) -> [Transform; 2] {
        let open = DOORS * soft(out / 0.4);
        [1.0, -1.0].map(|side| Quat::from_rotation_z(side * open)).into_iter().zip(self.doors).map(|(turn, door)| door.with_rotation(door.rotation * turn)).collect::<Vec<_>>().try_into().expect("two doors")
    }
}

/// The arm of the ship it sits on.
#[derive(Component)]
pub struct Arm {
    rig: Rig,
    parts: [Entity; 4],
    doors: [Entity; 2],
    /// 0 is folded with the doors shut, 1 all the way out.
    out: f32,
    warm: f32,
}

impl Arm {
    /// From the parts of a ship that has just been put together. An older model has none.
    pub fn find(parts: &[(Entity, &str)], places: &Query<&Transform>) -> Option<Self> {
        let called = |name: &str| parts.iter().find(|p| p.1 == name).map(|p| p.0);
        let rig = Rig::read(|name| places.get(called(name)?).ok().copied())?;
        let [a, b, c, d] = PARTS.map(called);
        let [r, l] = DOOR.map(called);
        Some(Self { rig, parts: [a?, b?, c?, d?], doors: [r?, l?], out: 0.0, warm: 0.0 })
    }

    /// One step out or back in. The lamp goes out first, and lights last.
    pub fn step(&mut self, lit: bool, dt: f32) {
        // Time standing still is a picture being taken.
        let (by, warmer) = if dt <= 0.0 { (1.0, 1.0) } else { (dt / SWINGS_OUT, dt / WARMS) };
        self.out = (self.out + if lit { by } else { -by }).clamp(0.0, 1.0);
        self.warm = if lit && self.out >= LIGHTS { (self.warm + warmer).min(1.0) } else { (self.warm - warmer).max(0.0) };
    }

    /// What is left of the light while it is not all the way out, 0 to 1.
    pub fn burns(&self) -> f32 {
        self.warm
    }

    pub fn glass(&self, points: Vec2) -> Vec3 {
        self.rig.glass(self.out, points)
    }
}

/// Put the parts where the arm has got to. Folded none of it is drawn: the doors are shut.
pub fn lay(arms: Query<(&Arm, &super::ship_lights::Points), With<Ship>>, mut parts: Query<(&mut Transform, &mut Visibility), Without<Ship>>) {
    for (arm, points) in &arms {
        let seen = if arm.out > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        for (part, to) in arm.parts.into_iter().zip(arm.rig.pose(arm.out, points.0)) {
            if let Ok((mut at, mut shown)) = parts.get_mut(part) {
                at.set_if_neq(to);
                shown.set_if_neq(seen);
            }
        }
        for (door, to) in arm.doors.into_iter().zip(arm.rig.doors(arm.out)) {
            if let Ok((mut at, _)) = parts.get_mut(door) {
                at.set_if_neq(to);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the model has it.
    fn rig() -> Rig {
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/things/petrel.glb")).unwrap();
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let file: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let list = |v: &serde_json::Value| v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<_>>());
        Rig::read(|name| {
            let node = file["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name)?;
            Some(Transform {
                translation: list(&node["translation"]).map_or(Vec3::ZERO, |v| Vec3::from_slice(&v)),
                rotation: list(&node["rotation"]).map_or(Quat::IDENTITY, |v| Quat::from_slice(&v)),
                scale: Vec3::ONE,
            })
        })
        .expect("petrel.glb has the arm")
    }

    #[test]
    fn folded_it_lies_as_it_was_built() {
        let rig = rig();
        for (is, was) in rig.pose(0.0, Vec2::new(1.0, -1.0)).into_iter().zip(rig.parts).chain(rig.doors(0.0).into_iter().zip(rig.doors)) {
            assert!(is.translation.distance(was.translation) < 1e-4 && is.rotation.angle_between(was.rotation) < 2e-3, "{is:?} {was:?}");
        }
    }

    #[test]
    fn out_it_hangs_below_her_nose_and_off_the_ground() {
        let rig = rig();
        for points in [Vec2::ZERO, Vec2::new(1.4, -1.3), Vec2::new(-1.4, 0.6), Vec2::new(0.0, -1.3)] {
            let glass = rig.glass(1.0, points);
            // Her feet stand 1.05 m below her middle; the bezel is a hand wide.
            assert!(glass.y < -0.2 && glass.y - 0.11 > -0.95, "{glass}");
            assert!((-4.3..-3.3).contains(&glass.z) && glass.x.abs() < 0.3, "{glass}");
            // It looks where it is told to.
            let way = rig.placed(1.0, points)[3].forward().as_vec3();
            let told = Quat::from_euler(EulerRot::YXZ, points.x, points.y, 0.0) * Vec3::NEG_Z;
            assert!(way.distance(told) < 1e-3, "{way} {told}");
        }
    }

    #[test]
    fn it_never_jumps_and_the_light_comes_last() {
        let rig = rig();
        let mut arm = Arm { rig, parts: [Entity::PLACEHOLDER; 4], doors: [Entity::PLACEHOLDER; 2], out: 0.0, warm: 0.0 };
        let (dt, points) = (1.0 / 60.0, Vec2::new(0.8, -0.5));
        let mut was = arm.glass(points);
        for i in 0..150 {
            arm.step(i < 75, dt);
            let is = arm.glass(points);
            assert!(is.distance(was) < 0.07, "{i}: {}", is.distance(was));
            assert!(arm.burns() == 0.0 || arm.out > 0.4, "it burns in the bay");
            was = is;
            if i == 62 {
                assert!(arm.out == 1.0 && arm.burns() == 1.0);
            }
        }
        assert!(arm.out == 0.0 && arm.burns() == 0.0);
    }
}
