//! Water that answers. A square of the sea around the player is a real wave
//! simulation: things push it, waves spread, bounce off posts and rocks, cross
//! each other and die away. `water.rs` lays the result over the open sea.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::{Splash, Stir};
use crate::area::CurrentArea;
use crate::player::{MoveMode, Player};
use crate::state::AppState;

/// Points along each side, and how far apart they are in metres.
const N: usize = 160;
const CELL: f32 = 0.16;
/// How fast ripples travel. Must stay under CELL / STEP / 1.42.
const SPEED: f32 = 1.7;
const STEP: f32 = 1.0 / 60.0;
const FEET_BELOW_CENTRE: f32 = crate::player::motion::HALF_HEIGHT;

/// The simulated square.
#[derive(Resource)]
pub struct Pool {
    height: Vec<f32>,
    speed: Vec<f32>,
    solid: Vec<bool>,
    /// World cell of the first corner.
    corner: IVec2,
    level: f32,
    left_over: f32,
    last_player: Vec3,
    fresh: bool,
    /// Slope of the surface, x and z, for the shader.
    pub slopes: Handle<Image>,
    /// Anything moving at all? A still pool costs nothing.
    pub stirring: bool,
}

impl Pool {
    /// Corner and width in metres, for the shader.
    pub fn place(&self) -> Vec4 {
        let c = self.corner.as_vec2() * CELL;
        Vec4::new(c.x, c.y, N as f32 * CELL, if self.stirring { 1.0 } else { 0.0 })
    }

    fn push(&mut self, at: Vec2, radius: f32, amount: impl Fn(Vec2) -> f32) {
        let middle = at / CELL - self.corner.as_vec2();
        let reach = radius / CELL;
        for y in (middle.y - reach).floor().max(1.0) as usize..=(middle.y + reach).ceil().clamp(1.0, N as f32 - 2.0) as usize {
            for x in (middle.x - reach).floor().max(1.0) as usize..=(middle.x + reach).ceil().clamp(1.0, N as f32 - 2.0) as usize {
                let off = Vec2::new(x as f32, y as f32) - middle;
                let near = 1.0 - off.length() / reach;
                if near > 0.0 && !self.solid[y * N + x] {
                    self.speed[y * N + x] += amount(off / reach) * near * near * (3.0 - 2.0 * near);
                    self.stirring = true;
                }
            }
        }
    }

    fn step(&mut self) {
        let k = (SPEED / CELL).powi(2) * STEP;
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = y * N + x;
                if self.solid[i] {
                    continue;
                }
                let here = self.height[i];
                // A wall sends the wave back: it reads as the same height.
                let side = |j: usize| if self.solid[j] { here } else { self.height[j] };
                let around = side(i - 1) + side(i + 1) + side(i - N) + side(i + N) - 4.0 * here;
                self.speed[i] += around * k;
            }
        }
        let mut most = 0.0f32;
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = y * N + x;
                // Waves leave by the edges rather than bouncing off them.
                let rim = x.min(y).min(N - 1 - x).min(N - 1 - y) as f32;
                let keep = 0.9955 - 0.10 * (1.0 - rim / 12.0).max(0.0);
                self.speed[i] *= keep;
                self.height[i] = (self.height[i] + self.speed[i] * STEP) * 0.9990;
                most = most.max(self.height[i].abs()).max(self.speed[i].abs() * 0.1);
            }
        }
        if most < 0.00015 {
            self.stirring = false;
            self.height.fill(0.0);
            self.speed.fill(0.0);
        }
    }
}

pub struct RipplesPlugin;

impl Plugin for RipplesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Building), fill_pool)
            .add_systems(Update, (follow, disturb, run, publish).chain().run_if(in_state(AppState::Playing)));
    }
}

fn fill_pool(mut commands: Commands, area: Res<CurrentArea>, mut images: ResMut<Assets<Image>>) {
    let Some(level) = area.def.water_level_y else {
        commands.remove_resource::<Pool>();
        return;
    };
    let mut slopes = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0; N * N * 4],
        TextureFormat::Rg16Float,
        RenderAssetUsages::default(),
    );
    slopes.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    commands.insert_resource(Pool {
        height: vec![0.0; N * N],
        speed: vec![0.0; N * N],
        solid: vec![false; N * N],
        corner: IVec2::splat(i32::MIN / 2),
        level,
        left_over: 0.0,
        last_player: Vec3::ZERO,
        fresh: true,
        slopes: images.add(slopes),
        stirring: false,
    });
}

/// Keep the square around the player, moving it by whole cells so waves stay
/// put. Newly covered water is still, and is checked for things standing in it.
fn follow(pool: Option<ResMut<Pool>>, player: Query<&Transform, With<Player>>, space: SpatialQuery) {
    let (Some(mut pool), Ok(player)) = (pool, player.single()) else { return };
    let want = (player.translation.xz() / CELL).round().as_ivec2() - IVec2::splat(N as i32 / 2);
    // Only now and then, so the checks come in small batches.
    let shift = want - pool.corner;
    if !pool.fresh && shift.abs().max_element() < 8 {
        return;
    }
    let old = (pool.height.clone(), pool.speed.clone(), pool.solid.clone());
    let probe = Collider::sphere(CELL * 0.55);
    let filter = SpatialQueryFilter::from_mask(!(crate::player::motion::LOOSE | crate::player::motion::MOVABLE | super::boat::BOAT));
    let all_new = pool.fresh || shift.abs().max_element() >= N as i32;
    for y in 0..N as i32 {
        for x in 0..N as i32 {
            let to = (y * N as i32 + x) as usize;
            let from = IVec2::new(x, y) + if all_new { IVec2::splat(-1) } else { shift };
            if from.min_element() >= 0 && from.max_element() < N as i32 {
                let from = (from.y * N as i32 + from.x) as usize;
                (pool.height[to], pool.speed[to], pool.solid[to]) = (old.0[from], old.1[from], old.2[from]);
            } else {
                let at = (want + IVec2::new(x, y)).as_vec2() * CELL;
                let at = Vec3::new(at.x, pool.level, at.y);
                (pool.height[to], pool.speed[to]) = (0.0, 0.0);
                // The player is not something the water has to go round.
                pool.solid[to] = at.xz().distance(player.translation.xz()) > 0.7
                    && !space.shape_intersections(&probe, at, Quat::IDENTITY, &filter).is_empty();
            }
        }
    }
    pool.corner = want;
    pool.fresh = false;
}

fn disturb(
    pool: Option<ResMut<Pool>>,
    time: Res<Time>,
    player: Query<(&Transform, &MoveMode), With<Player>>,
    mut splashes: MessageReader<Splash>,
    mut stirs: MessageReader<Stir>,
) {
    let (Some(mut pool), Ok((player, mode))) = (pool, player.single()) else { return };
    let dt = time.delta_secs().clamp(0.001, 0.05);
    let at = player.translation;
    let moved = at - pool.last_player;
    pool.last_player = at;
    let deep = pool.level - (at.y - FEET_BELOW_CENTRE);
    let pace = moved.xz().length() / dt;
    // Wading: water heaps up in front of the legs and drops away behind.
    if *mode == MoveMode::Walk && deep > 0.0 && deep < 2.0 && pace > 0.2 && pace < 15.0 {
        let way = moved.xz().normalize();
        // Two legs, taking turns.
        let stride = (time.elapsed_secs() * 7.0).sin();
        let foot = at.xz() + way.perp() * 0.14 * stride.signum();
        let strength = pace.min(6.0) * 13.0 * dt * (0.5 + 0.5 * stride.abs());
        pool.push(foot, 0.42, |off| off.dot(way) * strength);
    }
    for stir in stirs.read() {
        let push = stir.push.xz();
        pool.push(stir.at.xz(), stir.radius, |off| off.dot(push));
    }
    for hit in splashes.read() {
        let s = hit.strength;
        pool.push(hit.at.xz(), 0.25 + 0.15 * s.min(2.0), |_| -2.6 * s);
    }
}

fn run(pool: Option<ResMut<Pool>>, time: Res<Time>) {
    let Some(mut pool) = pool else { return };
    if !pool.stirring {
        return;
    }
    pool.left_over = (pool.left_over + time.delta_secs()).min(STEP * 4.0);
    while pool.left_over >= STEP {
        pool.left_over -= STEP;
        pool.step();
    }
}

fn publish(pool: Option<Res<Pool>>, mut images: ResMut<Assets<Image>>, mut was: Local<bool>) {
    let Some(pool) = pool else { return };
    // One last time after it settles, to leave the picture flat.
    if !pool.stirring && !*was {
        return;
    }
    *was = pool.stirring;
    let Some(mut image) = images.get_mut(&pool.slopes) else { return };
    let Some(data) = image.data.as_mut() else { return };
    for y in 1..N - 1 {
        for x in 1..N - 1 {
            let i = y * N + x;
            let side = |j: usize| if pool.solid[j] { pool.height[i] } else { pool.height[j] };
            let dx = (side(i + 1) - side(i - 1)) / (2.0 * CELL);
            let dz = (side(i + N) - side(i - N)) / (2.0 * CELL);
            data[i * 4..i * 4 + 2].copy_from_slice(&half::f16::from_f32(dx).to_le_bytes());
            data[i * 4 + 2..i * 4 + 4].copy_from_slice(&half::f16::from_f32(dz).to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn still() -> Pool {
        Pool {
            height: vec![0.0; N * N],
            speed: vec![0.0; N * N],
            solid: vec![false; N * N],
            corner: IVec2::ZERO,
            level: 0.0,
            left_over: 0.0,
            last_player: Vec3::ZERO,
            fresh: false,
            slopes: Handle::default(),
            stirring: false,
        }
    }

    fn after(pool: &mut Pool, steps: usize) -> f32 {
        let mut most = 0.0f32;
        for _ in 0..steps {
            pool.step();
            most = most.max(pool.height.iter().fold(0.0, |m, h| m.max(h.abs())));
        }
        most
    }

    #[test]
    fn a_splash_spreads_and_then_the_water_is_still_again() {
        let mut pool = still();
        pool.push(Vec2::splat(N as f32 * CELL / 2.0), 0.4, |_| -1.0);
        let highest = after(&mut pool, 60);
        assert!(highest > 0.001 && highest < 0.5, "{highest}");
        let ring = pool.height[(N / 2) * N + N / 2 + 9].abs();
        assert!(ring > 0.0001, "nothing reached 1.4 m out: {ring}");
        after(&mut pool, 3000);
        assert!(!pool.stirring);
    }

    #[test]
    fn walls_stop_waves() {
        let mut pool = still();
        for y in 0..N {
            pool.solid[y * N + 80] = true;
        }
        pool.push(Vec2::new(70.0, 64.0) * CELL, 0.4, |_| -1.0);
        after(&mut pool, 200);
        assert!((0..N).all(|y| pool.height[y * N + 81] == 0.0));
    }
}
