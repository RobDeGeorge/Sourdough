//! One wind for everything that drifts. `painted.wesl` sways leaves by the
//! same gusts, so smoke and grass lean together.

use bevy::prelude::*;

/// Air movement in metres a second at a place and time.
pub fn wind_at(p: Vec3, t: f32) -> Vec3 {
    let gust = 0.65 + 0.35 * (t * 0.37 + p.x * 0.05).sin() * (t * 0.23 + p.z * 0.07).cos();
    // Slower near the ground, where the land holds it back.
    let height = (0.35 + p.y.max(0.0) * 0.06).min(1.4);
    let steady = Vec3::new(1.0, 0.0, 0.35) * gust * height;
    // Eddies: the curl of a few waves, so air swirls without piling up.
    let q = p * 1.7 + Vec3::new(-t * 0.6, -t * 0.9, t * 0.2);
    let eddy = Vec3::new(
        (q.y * 1.3 + q.z).sin() + 0.5 * (q.z * 2.3 + q.y * 0.7 + 1.3).cos(),
        0.4 * ((q.z * 1.1 + q.x).sin() + (q.x * 2.1 + 0.4).cos()),
        (q.x * 1.2 + q.y * 0.9).cos() + 0.5 * (q.y * 2.5 + q.x + 2.1).sin(),
    );
    steady + eddy * 0.22
}
