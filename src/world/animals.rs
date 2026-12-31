//! Sea animals of Mindtide: moon jellyfish, harbour seals, evening pods of four
//! dolphins, and a shy mermaid who sings from dark water.
//!
//! World axes are `+X` north, `+Y` up, `+Z` east, in metres and seconds.
//! Local model axes in [`Pose`] match `EXAMPLE_birds.rs`: `+Z` ahead, `+Y` dorsal
//! (up), and `+X` to the left side, so `turn = Quat::IDENTITY` faces east (`+Z`).
//!
//! # [`Pose::parts`] channels by [`Kind`]
//! - [`Kind::Jellyfish`]:
//!   `[0]` bell contraction (`0..1`), `[1]` bell-rim follow-through (`-1..1`),
//!   `[2]` oral-arm flare (`0..1`), `[3]` fore-aft tentacle sway (rad),
//!   `[4]` lateral tentacle sway (rad), `[5]` tentacle wave phase (`0..TAU`).
//! - [`Kind::Seal`]:
//!   `[0]` left fore-flipper sweep (rad), `[1]` right fore-flipper sweep (rad),
//!   `[2]` hind-flipper scull (rad), `[3]` head lift (rad),
//!   `[4]` head look yaw (rad), `[5]` breath expansion (`0..1`).
//! - [`Kind::Dolphin`]:
//!   `[0]` tail-fluke pitch (rad), `[1]` left pectoral angle (rad),
//!   `[2]` right pectoral angle (rad), `[3]` lateral spine turn bend (rad),
//!   `[4]` blowhole open (`0..1`), `[5]` dorsal roll/leap arch (`-1..1`).
//! - [`Kind::Mermaid`]:
//!   `[0]` tail-fluke pitch (rad), `[1]` left arm sweep (rad),
//!   `[2]` right arm sweep (rad), `[3]` lateral waist bend (rad),
//!   `[4]` head yaw towards listener (rad), `[5]` song breath envelope (`0..1`).

use std::f32::consts::{PI, TAU};

use bevy::math::{Quat, Vec3};

/// Queries into the island terrain, sea surface, and nearby solid obstacles.
pub trait World {
    /// Height of the seabed or dry ground at `(x, z)`.
    fn ground(&self, x: f32, z: f32) -> Option<f32>;
    /// Height of the water surface at `(x, z)`, if water is present.
    fn water(&self, x: f32, z: f32) -> Option<f32>;
    /// Signed or unsigned distance in metres from `p` to the nearest solid thing.
    fn gap(&self, p: Vec3) -> f32;
}

/// What an animal can observe about the player, tide, and time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub player: Vec3,
    pub speed: Vec3,
    pub swimming: bool,
    pub in_boat: bool,
    pub light_on: bool,
    /// Hour of day in `0.0..24.0`.
    pub hour: f32,
    pub day: u32,
    /// Tide from `0.0` (high tide) to `1.0` (low tide).
    pub low_tide: f32,
}

/// Species of sea animal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Jellyfish,
    Seal,
    Dolphin,
    Mermaid,
}

impl Kind {
    /// Hard upper bound on speed in metres per second (leaps included).
    pub const fn top_speed(self) -> f32 {
        match self {
            Self::Jellyfish => 0.5,
            Self::Seal => 4.5,
            Self::Dolphin => 8.5,
            Self::Mermaid => 6.0,
        }
    }
}

/// Moments for sound and water effects emitted during [`Animal::step`] or [`Pod::step`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Splash { at: Vec3, strength: f32 },
    Breath { at: Vec3 },
    Call { at: Vec3 },
    SongStart { at: Vec3 },
    SongStop { at: Vec3 },
}

impl Event {
    /// World position where the event happened.
    pub fn at(&self) -> Vec3 {
        match *self {
            Self::Splash { at, .. }
            | Self::Breath { at }
            | Self::Call { at }
            | Self::SongStart { at }
            | Self::SongStop { at } => at,
        }
    }
}

/// Instantaneous rig state of one animal for mesh posing, shaders, and culling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
    /// Spine curvature from head (`bend[0]`) to tail (`bend[3]`), in radians.
    pub bend: [f32; 4],
    /// Species-specific fin, bell, head, and breath channels; see module docs.
    pub parts: [f32; 6],
    pub glow: f32,
    pub under: bool,
    pub visible: bool,
}

/// Shared leader reference allowing four dolphins to swim as one school.
#[derive(Clone, Copy, Debug)]
pub struct Company {
    pub leader_at: Vec3,
    pub leader_vel: Vec3,
    pub leader_yaw: f32,
    pub slot: u8,
}

/// One sea animal with its own seeded state, inertia, and mood machine.
#[derive(Clone, Debug)]
pub struct Animal {
    home: Vec3,
    settled: bool,
    body: Body,
}

#[derive(Clone, Debug)]
enum Body {
    Jellyfish(Jellyfish),
    Seal(Seal),
    Dolphin(Dolphin),
    Mermaid(Mermaid),
}

impl Animal {
    pub fn new(kind: Kind, home: Vec3, seed: u64) -> Self {
        let home = clean_vec3(home);
        let body = match kind {
            Kind::Jellyfish => Body::Jellyfish(Jellyfish::new(home, seed)),
            Kind::Seal => Body::Seal(Seal::new(home, seed)),
            Kind::Dolphin => Body::Dolphin(Dolphin::new(home, seed, seed, 0)),
            Kind::Mermaid => Body::Mermaid(Mermaid::new(home, seed)),
        };
        Self { home, settled: false, body }
    }

    pub fn kind(&self) -> Kind {
        match &self.body {
            Body::Jellyfish(_) => Kind::Jellyfish,
            Body::Seal(_) => Kind::Seal,
            Body::Dolphin(_) => Kind::Dolphin,
            Body::Mermaid(_) => Kind::Mermaid,
        }
    }

    pub fn home(&self) -> Vec3 {
        self.home
    }

    pub fn top_speed(&self) -> f32 {
        self.kind().top_speed()
    }

    /// Gives a standalone dolphin a pod leader to keep company with.
    pub fn set_company(&mut self, company: Option<Company>) {
        if let Body::Dolphin(d) = &mut self.body {
            d.company = company.map(|mut c| {
                c.leader_at = clean_vec3(c.leader_at);
                c.leader_vel = clean_vec3(c.leader_vel);
                c.leader_yaw = clean_f32(c.leader_yaw, 0.0);
                c
            });
        }
    }

    /// How far the mermaid has come to trust you, and the last evening that counted: to be kept between two games.
    pub fn trust(&self) -> Option<(u32, Option<u32>)> {
        if let Body::Mermaid(m) = &self.body { Some(m.trust()) } else { None }
    }

    /// Give her back what `trust` said.
    pub fn remember(&mut self, kept: (u32, Option<u32>)) {
        if let Body::Mermaid(m) = &mut self.body {
            m.remember(kept);
        }
    }

    pub fn step(&mut self, world: &impl World, seen: &Seen, dt: f32) -> Vec<Event> {
        let mut events = Vec::new();
        self.step_into(world, seen, dt, &mut events);
        events
    }

    fn step_into(&mut self, world: &impl World, seen: &Seen, dt: f32, events: &mut Vec<Event>) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.05) } else { 0.0 };
        let clean = sanitize_seen(seen, self.home);
        if !self.settled {
            self.settled = true;
            match &mut self.body {
                Body::Jellyfish(j) => j.settle(world, self.home),
                Body::Seal(s) => s.settle(world, self.home, &clean),
                Body::Dolphin(d) => d.settle(world, self.home, &clean),
                Body::Mermaid(m) => m.settle(world, self.home, &clean),
            }
        }
        if dt <= 0.0 {
            return;
        }
        match &mut self.body {
            Body::Jellyfish(j) => j.step(world, self.home, &clean, dt),
            Body::Seal(s) => s.step(world, self.home, &clean, dt, events),
            Body::Dolphin(d) => d.step(world, self.home, &clean, dt, events),
            Body::Mermaid(m) => m.step(world, self.home, &clean, dt, events),
        }
    }

    pub fn pose(&self) -> Pose {
        match &self.body {
            Body::Jellyfish(j) => j.pose(),
            Body::Seal(s) => s.pose(),
            Body::Dolphin(d) => d.pose(),
            Body::Mermaid(m) => m.pose(),
        }
    }

    pub fn shift(&mut self, by: Vec3) {
        let by = clean_vec3(by);
        self.home += by;
        match &mut self.body {
            Body::Jellyfish(j) => j.shift(by),
            Body::Seal(s) => s.shift(by),
            Body::Dolphin(d) => d.shift(by),
            Body::Mermaid(m) => m.shift(by),
        }
    }
}

/// A school of four dolphins that visit together and swim in loose echelon.
#[derive(Clone, Debug)]
pub struct Pod {
    home: Vec3,
    dolphins: [Animal; 4],
    /// They come whatever the day and the hour: for pictures.
    rehearses: bool,
}

/// Metres from the middle of one to the middle of the next that they like to keep.
const ROOM: f32 = 2.4;

impl Pod {
    pub fn new(home: Vec3, seed: u64) -> Self {
        let home = clean_vec3(home);
        let offsets = [
            Vec3::ZERO,
            Vec3::new(-1.7, -0.18, -1.9),
            Vec3::new(1.8, -0.14, -2.3),
            Vec3::new(0.25, -0.32, -3.9),
        ];
        let dolphins = std::array::from_fn(|i| {
            let member_seed = mix64(seed ^ ((i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            let mut d = Dolphin::new(home, member_seed, seed, i as u8);
            d.swim.at = home + offsets[i];
            d.pod_managed = true;
            Animal {
                home,
                settled: false,
                body: Body::Dolphin(d),
            }
        });
        Self { home, dolphins, rehearses: false }
    }

    pub fn step(&mut self, world: &impl World, seen: &Seen, dt: f32) -> Vec<Event> {
        let mut events = Vec::new();
        let clean = sanitize_seen(seen, self.home);
        let clean_dt = if dt.is_finite() { dt.clamp(0.0, 0.05) } else { 0.0 };
        self.dolphins[0].step_into(world, seen, dt, &mut events);
        let company = match &self.dolphins[0].body {
            Body::Dolphin(lead) => (lead.swim.at, lead.swim.vel, lead.swim.yaw),
            _ => (self.home, Vec3::ZERO, 0.0),
        };
        for slot in 1..4 {
            self.dolphins[slot].set_company(Some(Company {
                leader_at: company.0,
                leader_vel: company.1,
                leader_yaw: company.2,
                slot: slot as u8,
            }));
            self.dolphins[slot].step_into(world, seen, dt, &mut events);
        }

        // They give each other room, all the more the closer they are.
        for a in 0..4 {
            for b in 0..a {
                let (Body::Dolphin(p), Body::Dolphin(q)) = (&self.dolphins[a].body, &self.dolphins[b].body) else { continue };
                // One in the air cannot swerve; the other does it for both.
                let give = [p, q].map(|d| if d.mood == DolphinMood::Leap { 0.0 } else { 1.0 });
                let off = p.swim.at - q.swim.at;
                let near = (1.0 - off.length() / ROOM).max(0.0);
                if near > 0.0 {
                    let way = Vec3::new(off.x, off.y * 0.3, off.z).normalize_or(Vec3::new((a as f32).cos(), 0.0, (a as f32).sin()));
                    let push = way * (near * 14.0 * clean_dt);
                    for (k, by) in [(a, push * give[0]), (b, -push * give[1])] {
                        if let Body::Dolphin(d) = &mut self.dolphins[k].body {
                            d.swim.vel += by;
                            d.swim.at += by.with_y(0.0) * 0.12;
                        }
                    }
                }
            }
        }

        // All four dolphins appear together out at sea and hide together out at sea,
        // never until every member is submerged and far off (> 150 m) or deep.
        let is_evening = (16.5..20.5).contains(&clean.hour);
        let comes_today = match &self.dolphins[0].body {
            Body::Dolphin(lead) => dolphin_comes(lead.schedule_seed, clean.day),
            _ => false,
        };
        let has_all_sea = self.dolphins.iter().all(|a| {
            let p = a.pose().at;
            Column::sample(world, p.x, p.z).water.is_some()
        });
        let wants_visit = has_all_sea && (self.rehearses || comes_today && is_evening);
        let any_visible = self.dolphins.iter().any(|a| a.pose().visible);
        let all_can_hide = self.dolphins.iter().all(|a| match &a.body {
            Body::Dolphin(d) => {
                d.mood != DolphinMood::Leap
                    && can_be_hidden_at(world, d.swim.at, d.under, clean.player)
            }
            _ => true,
        });

        let next_visible = if !has_all_sea {
            Some(false)
        } else if wants_visit {
            if any_visible || all_can_hide { Some(true) } else { None }
        } else if any_visible && all_can_hide {
            Some(false)
        } else {
            None
        };
        if let Some(vis) = next_visible {
            for a in &mut self.dolphins {
                if let Body::Dolphin(d) = &mut a.body {
                    d.visible = vis;
                }
            }
        }
        events
    }

    pub fn pose(&self) -> [Pose; 4] {
        std::array::from_fn(|i| self.dolphins[i].pose())
    }

    /// They are at home now, whatever the hour: for pictures.
    pub fn rehearse(&mut self, water: f32) {
        self.rehearses = true;
        for (i, a) in self.dolphins.iter_mut().enumerate() {
            a.settled = true;
            if let Body::Dolphin(d) = &mut a.body {
                (d.visible, d.under, d.leap_timer, d.roll_timer) = (true, true, 0.4 + 0.5 * i as f32, 0.2);
                // They may have been far out, on their way to the open sea.
                let from = [Vec3::ZERO, Vec3::new(-1.7, 0.0, -1.9), Vec3::new(1.8, 0.0, -2.3), Vec3::new(0.25, 0.0, -3.9)][i];
                (d.called, d.swim.at) = (true, (a.home + from).with_y(water - 1.0));
            }
        }
    }

    pub fn poses(&self) -> [Pose; 4] {
        self.pose()
    }

    pub fn animals(&self) -> &[Animal; 4] {
        &self.dolphins
    }

    pub fn shift(&mut self, by: Vec3) {
        let by = clean_vec3(by);
        self.home += by;
        for d in &mut self.dolphins {
            d.shift(by);
        }
    }
}

// ---------------------------------------------------------------------------
// Small deterministic PRNG and schedule hashes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64, salt: u64) -> Self {
        Self(mix64(seed ^ salt))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }

    fn next_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) * (1.0 / ((1u32 << 24) as f32))
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }

    fn signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }
}

const fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn day_luck(seed: u64, day: u32, salt: u64) -> f32 {
    let h = mix64(seed ^ salt ^ ((day as u64).wrapping_mul(0x517C_C1B7_2722_0A95)));
    ((h >> 40) as u32 as f32) * (1.0 / ((1u32 << 24) as f32))
}

/// Dolphins come on about three evenings in four.
fn dolphin_comes(schedule_seed: u64, day: u32) -> bool {
    day_luck(schedule_seed, day, 0xD01F_1400_5EA5_C3A1) < 0.75
}

/// The mermaid comes on about one evening in five (`0.20`).
fn mermaid_comes(seed: u64, evening_day: u32) -> bool {
    day_luck(seed, evening_day, 0x4E24_A1D0_5047_91E3) < 0.20
}

fn evening_day_for(day: u32, hour: f32) -> u32 {
    if hour < 5.0 {
        day.wrapping_sub(1)
    } else {
        day
    }
}

// ---------------------------------------------------------------------------
// Math, time-of-day, and safe world queries
// ---------------------------------------------------------------------------

#[inline]
fn clean_f32(x: f32, fallback: f32) -> f32 {
    if x.is_finite() { x } else { fallback }
}

#[inline]
fn clean_vec3(v: Vec3) -> Vec3 {
    if v.is_finite() { v } else { Vec3::ZERO }
}

#[inline]
fn smooth_rate(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

#[inline]
fn wrap_angle(mut a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    a = (a + PI).rem_euclid(TAU) - PI;
    a
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / denom).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sanitize_seen(seen: &Seen, fallback_pos: Vec3) -> Seen {
    let player = if seen.player.is_finite() { seen.player } else { fallback_pos };
    let speed = clean_vec3(seen.speed);
    let hour = clean_f32(seen.hour, 12.0).rem_euclid(24.0);
    let low_tide = clean_f32(seen.low_tide, 0.5).max(0.0).min(1.0);
    Seen {
        player,
        speed,
        swimming: seen.swimming,
        in_boat: seen.in_boat,
        light_on: seen.light_on,
        hour,
        day: seen.day,
        low_tide,
    }
}

/// Smooth darkness factor `0.0..=1.0` for night bioluminescence.
fn night_factor(hour: f32) -> f32 {
    if hour >= 18.2 {
        smoothstep(18.2, 20.4, hour)
    } else if hour <= 6.4 {
        1.0 - smoothstep(4.4, 6.4, hour)
    } else {
        0.0
    }
}

#[derive(Clone, Copy)]
struct Column {
    ground: Option<f32>,
    water: Option<f32>,
}

impl Column {
    fn sample(world: &impl World, x: f32, z: f32) -> Self {
        let ground = world.ground(x, z).filter(|v| v.is_finite());
        let water = world.water(x, z).filter(|v| v.is_finite());
        Self { ground, water }
    }

    fn depth(self) -> f32 {
        match (self.ground, self.water) {
            (Some(g), Some(w)) => (w - g).max(0.0),
            (None, Some(_)) => 40.0,
            (_, None) => 0.0,
        }
    }

    fn has_water(self, min_depth: f32) -> bool {
        self.water.is_some() && self.depth() >= min_depth
    }

    fn dry_ground(self) -> Option<f32> {
        let g = self.ground?;
        match self.water {
            Some(w) if g <= w => None,
            _ => Some(g),
        }
    }

    fn clamp_submerged(self, y: f32, floor_pad: f32, surf_pad: f32) -> Option<f32> {
        let w = self.water?;
        let g = self.ground.unwrap_or(w - 40.0);
        if w < g {
            return None;
        }
        let lo = g + floor_pad;
        let hi = w - surf_pad;
        if lo <= hi {
            Some(y.max(lo).min(hi))
        } else {
            // Very shallow water: stay strictly between ground and water without panicking.
            let mid = 0.5 * (g + w);
            Some(mid.max(g).min(w))
        }
    }
}

fn safe_gap(world: &impl World, p: Vec3) -> f32 {
    let g = world.gap(p);
    if g.is_finite() { g } else { 10.0 }
}

fn gap_outward(world: &impl World, p: Vec3) -> Vec3 {
    let e = 0.30;
    let dx = safe_gap(world, p + Vec3::X * e) - safe_gap(world, p - Vec3::X * e);
    let dy = safe_gap(world, p + Vec3::Y * e) - safe_gap(world, p - Vec3::Y * e);
    let dz = safe_gap(world, p + Vec3::Z * e) - safe_gap(world, p - Vec3::Z * e);
    Vec3::new(dx, dy, dz).normalize_or(Vec3::Y)
}

/// Horizontal direction toward deeper water around `(x, z)`.
fn deeper_water_way(world: &impl World, x: f32, z: f32, span: f32) -> Vec3 {
    let d_px = Column::sample(world, x + span, z).depth();
    let d_mx = Column::sample(world, x - span, z).depth();
    let d_pz = Column::sample(world, x, z + span).depth();
    let d_mz = Column::sample(world, x, z - span).depth();
    Vec3::new(d_px - d_mx, 0.0, d_pz - d_mz).normalize_or_zero()
}

/// Finds the nearest spot around `origin` with at least `min_depth` of water.
fn find_water_spot(world: &impl World, origin: Vec3, min_depth: f32) -> Option<(Vec3, Column)> {
    let here = Column::sample(world, origin.x, origin.z);
    if here.has_water(min_depth) {
        return Some((origin, here));
    }
    for r in [2.5, 6.0, 12.0, 22.0, 36.0, 55.0, 85.0] {
        let mut best: Option<(f32, Vec3, Column)> = None;
        for i in 0..16 {
            let a = (i as f32) * (TAU / 16.0);
            let x = origin.x + a.cos() * r;
            let z = origin.z + a.sin() * r;
            let col = Column::sample(world, x, z);
            if col.has_water(min_depth) {
                let d = col.depth();
                if best.is_none_or(|b| d > b.0) {
                    best = Some((d, Vec3::new(x, origin.y, z), col));
                }
            }
        }
        if let Some((_, p, col)) = best {
            return Some((p, col));
        }
    }
    None
}

/// Distance buffer (> 150 m) beyond which an underwater visitor may appear or hide out at sea.
const HIDE_FAR_BUFFER: f32 = 152.0;
/// Submergence depth (metres below surface) at which an underwater visitor counts as deep out of view.
const HIDE_DEEP_WATER: f32 = 16.0;

/// True when `at` is submerged under water and hidden from view either by open-sea distance
/// (`> 150 m` from `player`) or by deep water (`>= 16 m` below the surface).
fn can_be_hidden_at(world: &impl World, at: Vec3, under: bool, player: Vec3) -> bool {
    let col = Column::sample(world, at.x, at.z);
    let Some(w) = col.water else {
        return true;
    };
    if !under {
        return false;
    }
    let submergence = w - at.y;
    let min_sub = (col.depth() * 0.40).clamp(0.30, 1.10);
    if submergence < min_sub {
        return false;
    }
    let horiz_dist = (at - player).with_y(0.0).length();
    let far_off = horiz_dist > HIDE_FAR_BUFFER && at.distance(player) > HIDE_FAR_BUFFER;
    let deep = submergence >= HIDE_DEEP_WATER && (player.y - at.y) >= 14.5;
    far_off || deep
}

/// Horizontal unit vector pointing from coastal water out towards the open sea.
fn open_sea_way(world: &impl World, at: Vec3, home: Vec3, player: Vec3) -> Vec3 {
    let grad = deeper_water_way(world, at.x, at.z, 5.0)
        + deeper_water_way(world, at.x, at.z, 24.0) * 1.3
        + deeper_water_way(world, home.x, home.z, 32.0) * 1.3;
    if grad.length_squared() > 0.04 {
        return grad.normalize_or(Vec3::new(0.0, 0.0, -1.0));
    }
    let away = (home - player)
        .with_y(0.0)
        .normalize_or((at - player).with_y(0.0).normalize_or(Vec3::new(0.0, 0.0, -1.0)));
    let mut best_score = f32::MIN;
    let mut best_dir = away;
    for i in 0..12 {
        let a = (i as f32) * (TAU / 12.0);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let mut score = dir.dot(away) * 2.5;
        for dist in [45.0, 105.0, 175.0] {
            let p = home + dir * dist;
            let col = Column::sample(world, p.x, p.z);
            if col.water.is_some() {
                score += col.depth().min(30.0) + 8.0;
            } else {
                score -= 40.0;
            }
        }
        if score > best_score {
            best_score = score;
            best_dir = dir;
        }
    }
    best_dir
}

/// Offshore holding station well beyond 150 m seaward of both `home` and `player`.
fn open_sea_target(world: &impl World, at: Vec3, home: Vec3, player: Vec3) -> Vec3 {
    let sea_dir = open_sea_way(world, at, home, player);
    let anchor = if (home - player).with_y(0.0).dot(sea_dir) > 0.0 {
        home
    } else {
        player
    };
    let min_from_player = 185.0;
    let along = (anchor - player).with_y(0.0).dot(sea_dir).max(0.0);
    let push = (min_from_player - along).max(142.0);
    anchor + sea_dir * push
}

/// Finds an initial submerged spot out in the open sea (`> 150 m` from `player` or deep)
/// so non-visiting dolphins and the mermaid begin hidden offshore rather than near shore.
fn find_open_sea_spot(world: &impl World, home: Vec3, player: Vec3) -> Option<(Vec3, f32)> {
    let sea_dir = open_sea_way(world, home, home, player);
    let base_ang = sea_dir.x.atan2(sea_dir.z);
    let anchor = if (home - player).with_y(0.0).dot(sea_dir) > 0.0 {
        home
    } else {
        player
    };
    for dist in [185.0, 205.0, 230.0, 168.0] {
        for spread in [0.0, 0.35, -0.35, 0.75, -0.75, 1.25, -1.25, 1.85, -1.85, PI] {
            let ang = base_ang + spread;
            let dir = Vec3::new(ang.sin(), 0.0, ang.cos());
            let cand = anchor + dir * dist;
            if (cand - player).with_y(0.0).length() <= HIDE_FAR_BUFFER + 8.0 {
                continue;
            }
            let col = Column::sample(world, cand.x, cand.z);
            if col.has_water(1.8) {
                let w = col.water.unwrap_or(0.0);
                let target_depth = (col.depth() - 1.2).clamp(1.6, 18.5);
                let y = col.clamp_submerged(w - target_depth, 0.45, 0.45).unwrap_or(w - 1.0);
                let yaw = wrap_angle((-dir.x).atan2(-dir.z));
                return Some((Vec3::new(cand.x, y, cand.z), yaw));
            }
        }
    }
    for r in [95.0, 65.0, 40.0, 20.0] {
        for i in 0..16 {
            let a = base_ang + (i as f32) * (TAU / 16.0);
            let cand = home + Vec3::new(a.sin() * r, 0.0, a.cos() * r);
            let col = Column::sample(world, cand.x, cand.z);
            if col.has_water(HIDE_DEEP_WATER + 1.2) {
                let w = col.water.unwrap_or(0.0);
                let y = col
                    .clamp_submerged(w - (HIDE_DEEP_WATER + 0.8), 0.45, 0.45)
                    .unwrap_or(w - HIDE_DEEP_WATER);
                return Some((Vec3::new(cand.x, y, cand.z), base_ang));
            }
        }
    }
    None
}

/// Advances a submerged swimmer from `at` towards `want` while strictly obeying:
/// - `to.distance(at) <= max_step`
/// - `to.y >= ground` and `to.y <= water`
fn move_in_water(
    world: &impl World,
    at: Vec3,
    vel: &mut Vec3,
    dt: f32,
    max_speed: f32,
    floor_pad: f32,
    surf_pad: f32,
    gap_room: f32,
) -> (Vec3, bool) {
    let max_step = max_speed * dt * 0.992;
    if max_step <= 0.0 {
        return (at, Column::sample(world, at.x, at.z).water.is_some());
    }

    let v_lim = max_speed * 0.96;
    if vel.length_squared() > v_lim * v_lim {
        *vel = vel.normalize_or_zero() * v_lim;
    }

    let mut candidate = at + *vel * dt;

    // Slide around solid obstacles reported by `world.gap`.
    if gap_room > 0.0 {
        let g_here = safe_gap(world, at);
        let need = gap_room.min(g_here);
        if safe_gap(world, candidate) < need {
            let out = gap_outward(world, at);
            let into = vel.dot(out).min(0.0);
            *vel = *vel - out * into + out * 0.35;
            if vel.length_squared() > v_lim * v_lim {
                *vel = vel.normalize_or_zero() * v_lim;
            }
            candidate = at + *vel * dt;
        }
    }

    let col_to = Column::sample(world, candidate.x, candidate.z);
    if let Some(clamped_y) = col_to.clamp_submerged(candidate.y, floor_pad, surf_pad) {
        let to = Vec3::new(candidate.x, clamped_y, candidate.z);
        if to.distance(at) <= max_step {
            return (to, true);
        }
        // Spend step budget on vertical surface/ground safety first, then horizontal travel.
        let col_here = Column::sample(world, at.x, at.z);
        if let Some(y_here) = col_here.clamp_submerged(candidate.y, floor_pad, surf_pad) {
            let dy = (y_here - at.y).max(-max_step).min(max_step);
            let rem = (max_step * max_step - dy * dy).max(0.0).sqrt() * 0.98;
            let horiz = (candidate - at).with_y(0.0);
            let step_h = if horiz.length() > rem {
                horiz.normalize_or_zero() * rem
            } else {
                horiz
            };
            let trial_xz = at + step_h;
            let col_trial = Column::sample(world, trial_xz.x, trial_xz.z);
            if let Some(y_trial) = col_trial.clamp_submerged(at.y + dy, floor_pad, surf_pad) {
                let trial = Vec3::new(trial_xz.x, y_trial, trial_xz.z);
                if trial.distance(at) <= max_step {
                    return (trial, true);
                }
            }
            return (Vec3::new(at.x, at.y + dy, at.z), true);
        }
    }

    // Candidate stepped onto dry land or no-water column: hold horizontal position and steer offshore.
    let offshore = deeper_water_way(world, at.x, at.z, 2.0);
    *vel = offshore * (max_speed * 0.35);
    let col_here = Column::sample(world, at.x, at.z);
    if let Some(y_here) = col_here.clamp_submerged(at.y, floor_pad, surf_pad) {
        let dy = (y_here - at.y).max(-max_step).min(max_step);
        return (Vec3::new(at.x, at.y + dy, at.z), true);
    }
    if let Some(g) = col_here.ground {
        let dy = (g - at.y).max(0.0).min(max_step);
        return (Vec3::new(at.x, at.y + dy, at.z), false);
    }
    (at, false)
}

#[inline]
fn body_turn(yaw: f32, pitch: f32, roll: f32) -> Quat {
    let q = Quat::from_rotation_y(yaw)
        * Quat::from_rotation_x(-pitch)
        * Quat::from_rotation_z(roll);
    if q.is_finite() { q.normalize() } else { Quat::IDENTITY }
}

// ---------------------------------------------------------------------------
// 1. Moon Jellyfish
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum JellyMood {
    Pulse,
    Glide,
    Sink,
}

#[derive(Clone, Debug)]
struct Jellyfish {
    mood: JellyMood,
    at: Vec3,
    vel: Vec3,
    yaw: f32,
    yaw_rate: f32,
    tilt_x: f32,
    tilt_z: f32,
    timer: f32,
    bell: f32,
    rim: f32,
    ripple: f32,
    flash: f32,
    glow: f32,
    bend: [f32; 4],
    parts: [f32; 6],
    drift_way: Vec3,
    has_water: bool,
    rng: Rng,
}

impl Jellyfish {
    fn new(home: Vec3, seed: u64) -> Self {
        let mut rng = Rng::new(seed, 0x7E11_1F15_4000_0001);
        let yaw = rng.range(0.0, TAU);
        let a = rng.range(0.0, TAU);
        Self {
            mood: JellyMood::Sink,
            at: home,
            vel: Vec3::ZERO,
            yaw,
            yaw_rate: 0.0,
            tilt_x: 0.0,
            tilt_z: 0.0,
            timer: rng.range(0.4, 2.2),
            bell: 0.0,
            rim: 0.0,
            ripple: rng.range(0.0, TAU),
            flash: 0.0,
            glow: 0.0,
            bend: [0.0; 4],
            parts: [0.0; 6],
            drift_way: Vec3::new(a.cos(), 0.0, a.sin()),
            has_water: true,
            rng,
        }
    }

    fn settle(&mut self, world: &impl World, home: Vec3) {
        let here = Column::sample(world, self.at.x, self.at.z);
        if here.has_water(0.6) {
            let w = here.water.unwrap_or(self.at.y);
            let g = here.ground.unwrap_or(w - 20.0);
            if self.at.y >= g && self.at.y <= w {
                self.has_water = true;
                return;
            }
        }
        if let Some((spot, col)) = find_water_spot(world, home, 1.2)
            .or_else(|| find_water_spot(world, home, 0.3))
        {
            let target_depth = self.rng.range(1.0, 2.8);
            let w = col.water.unwrap_or(0.0);
            let y = col
                .clamp_submerged(w - target_depth, 0.25, 0.5)
                .unwrap_or(w);
            self.at = Vec3::new(spot.x, y, spot.z);
            self.has_water = true;
        } else {
            if let Some(g) = here.ground {
                self.at.y = self.at.y.max(g);
            }
            self.has_water = false;
        }
    }

    fn step(&mut self, world: &impl World, home: Vec3, seen: &Seen, dt: f32) {
        let col = Column::sample(world, self.at.x, self.at.z);
        let water_y = col.water;
        let depth_now = water_y.map_or(2.0, |w| w - self.at.y);
        let total_depth = col.depth();

        self.timer -= dt;
        match self.mood {
            JellyMood::Pulse => {
                if self.timer <= 0.0 {
                    self.mood = JellyMood::Glide;
                    self.timer = self.rng.range(0.9, 1.4);
                }
            }
            JellyMood::Glide => {
                if self.timer <= 0.0 {
                    self.mood = JellyMood::Sink;
                    self.timer = self.rng.range(1.4, 2.8);
                }
            }
            JellyMood::Sink => {
                // Pulse sooner if sinking near 4 m or near the seabed; wait longer if close to 0.5 m.
                let deep = depth_now > 3.55 || (total_depth > 0.8 && depth_now > total_depth - 0.55);
                let too_high = depth_now < 0.72;
                if (self.timer <= 0.0 && !too_high) || deep {
                    self.mood = JellyMood::Pulse;
                    self.timer = self.rng.range(0.85, 1.15);
                    let turn_wander = self.rng.signed() * 0.65;
                    self.drift_way = (Quat::from_rotation_y(turn_wander) * self.drift_way)
                        .with_y(0.0)
                        .normalize_or(Vec3::X);
                }
            }
        }

        // Gentle pull toward calm deeper water around `home` (shift-invariant: `self.at - home`).
        let from_home = (self.at - home).with_y(0.0);
        let mut horiz_aim = self.drift_way * 0.11;
        if from_home.length() > 14.0 {
            horiz_aim -= from_home.normalize_or_zero() * 0.10;
        }
        if total_depth < 2.4 {
            horiz_aim += deeper_water_way(world, self.at.x, self.at.z, 2.5) * 0.20;
        }

        let target_bell = match self.mood {
            JellyMood::Pulse => 1.0,
            JellyMood::Glide => 0.22,
            JellyMood::Sink => 0.0,
        };
        let prev_bell = self.bell;
        self.bell += (target_bell - self.bell) * smooth_rate(3.6, dt);
        let bell_push = ((self.bell - prev_bell) / dt).max(0.0);
        self.rim += ((self.bell * 2.0 - 1.0) - self.rim) * smooth_rate(2.4, dt);

        // Pulse pushes up and slightly along drift; between pulses it sinks slowly.
        let mut want_vy = match self.mood {
            JellyMood::Pulse => 0.14 + 0.08 * bell_push.min(2.0),
            JellyMood::Glide => 0.02,
            JellyMood::Sink => -0.085,
        };
        if depth_now < 0.68 {
            want_vy = want_vy.min(-0.08 - (0.68 - depth_now) * 0.25);
        } else if depth_now > 3.70 {
            want_vy = want_vy.max(0.11 + (depth_now - 3.70) * 0.25);
        }

        let pulse_gain = 0.45 + 0.85 * self.bell;
        let want_vel = Vec3::new(horiz_aim.x * pulse_gain, want_vy, horiz_aim.z * pulse_gain);
        self.vel += (want_vel - self.vel) * smooth_rate(1.9, dt);

        let (to, ok) = move_in_water(
            world,
            self.at,
            &mut self.vel,
            dt,
            Kind::Jellyfish.top_speed(),
            0.22,
            0.50,
            0.35,
        );
        self.at = to;
        self.has_water = ok;

        // Slow axial rotation and gentle bell tilt along drift path.
        let want_yaw_rate = 0.08 * (self.ripple * 0.5).sin();
        self.yaw_rate += (want_yaw_rate - self.yaw_rate) * smooth_rate(1.5, dt);
        self.yaw = (self.yaw + self.yaw_rate * dt).rem_euclid(TAU);
        self.tilt_x += ((self.vel.z * 0.65).clamp(-0.28, 0.28) - self.tilt_x) * smooth_rate(2.0, dt);
        self.tilt_z += ((-self.vel.x * 0.65).clamp(-0.28, 0.28) - self.tilt_z) * smooth_rate(2.0, dt);

        let speed = self.vel.length();
        self.ripple = (self.ripple + dt * (1.1 + 3.2 * speed)).rem_euclid(TAU);

        // Bioluminescence: faint at night, brighter for a moment where a swimmer passes within 2 m.
        let dist = seen.player.distance(self.at);
        let swimmer_near = dist <= 2.0
            && (seen.swimming || water_y.is_some_and(|w| seen.player.y <= w + 0.35 && !seen.in_boat));
        if swimmer_near {
            let prox = (1.0 - dist / 2.0).max(0.25);
            self.flash += (1.0 - self.flash) * smooth_rate(7.5 * prox, dt);
        } else {
            self.flash *= (-0.85 * dt).exp();
        }
        let night = night_factor(seen.hour);
        let want_glow = night * (0.18 + 0.06 * self.bell + 0.74 * self.flash).min(1.0);
        self.glow += (want_glow - self.glow) * smooth_rate(6.0, dt);

        for i in 0..4 {
            let lag = i as f32 * 0.65;
            let sway = (self.ripple - lag).sin() * (0.04 + 0.14 * speed) * (0.4 + 0.2 * i as f32)
                + self.yaw_rate * 0.15 * (i as f32 + 1.0);
            self.bend[i] += (sway - self.bend[i]) * smooth_rate(4.0, dt);
        }

        let flare = 1.0 - 0.65 * self.bell;
        let sway_fore = (self.ripple - 0.5).sin() * (0.12 + 0.35 * speed);
        let sway_side = (self.ripple - 1.3).cos() * (0.10 + 0.30 * speed);
        self.parts[0] = self.bell;
        self.parts[1] = self.rim;
        self.parts[2] += (flare - self.parts[2]) * smooth_rate(3.5, dt);
        self.parts[3] += (sway_fore - self.parts[3]) * smooth_rate(3.5, dt);
        self.parts[4] += (sway_side - self.parts[4]) * smooth_rate(3.5, dt);
        self.parts[5] = self.ripple;
    }

    fn pose(&self) -> Pose {
        let turn = (Quat::from_rotation_y(self.yaw)
            * Quat::from_rotation_x(self.tilt_x)
            * Quat::from_rotation_z(self.tilt_z))
        .normalize();
        Pose {
            at: self.at,
            turn: if turn.is_finite() { turn } else { Quat::IDENTITY },
            bend: self.bend,
            parts: self.parts,
            glow: self.glow,
            under: true,
            visible: self.has_water,
        }
    }

    fn shift(&mut self, by: Vec3) {
        self.at += by;
    }
}

// ---------------------------------------------------------------------------
// Shared Swimmer Kinematics (Seal, Dolphin, Mermaid)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Swimmer {
    at: Vec3,
    vel: Vec3,
    yaw: f32,
    yaw_rate: f32,
    pitch: f32,
    roll: f32,
    speed: f32,
    phase: f32,
    amp: f32,
    bend: [f32; 4],
}

impl Swimmer {
    fn new(at: Vec3, yaw: f32, phase: f32) -> Self {
        Self {
            at,
            vel: Vec3::ZERO,
            yaw,
            yaw_rate: 0.0,
            pitch: 0.0,
            roll: 0.0,
            speed: 0.0,
            phase,
            amp: 0.1,
            bend: [0.0; 4],
        }
    }

    fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
    }

    #[allow(clippy::too_many_arguments)]
    fn swim_step(
        &mut self,
        world: &impl World,
        want_dir: Vec3,
        want_speed: f32,
        want_y: f32,
        max_turn: f32,
        accel: f32,
        max_speed: f32,
        floor_pad: f32,
        surf_pad: f32,
        gap_room: f32,
        base_freq: f32,
        freq_per_mps: f32,
        upright_blend: f32,
        dt: f32,
    ) -> bool {
        let heading = self.forward();
        let flat_aim = want_dir.with_y(0.0).normalize_or(heading);
        let err = heading.cross(flat_aim).y.atan2(heading.dot(flat_aim));
        let target_rate = (err * 2.1).clamp(-max_turn, max_turn);
        self.yaw_rate += (target_rate - self.yaw_rate) * smooth_rate(4.2, dt);
        self.yaw = wrap_angle(self.yaw + self.yaw_rate * dt);

        let capped_speed = want_speed.max(0.0).min(max_speed * 0.94);
        self.speed += (capped_speed - self.speed) * smooth_rate(accel, dt);

        let fwd = self.forward();
        let max_vy = (max_speed * 0.65).max(0.4);
        let want_vy = ((want_y - self.at.y) * 1.9).clamp(-max_vy, max_vy);
        let target_vel = fwd * self.speed + Vec3::Y * want_vy;
        self.vel += (target_vel - self.vel) * smooth_rate(3.6, dt);

        let (to, ok) = move_in_water(
            world,
            self.at,
            &mut self.vel,
            dt,
            max_speed,
            floor_pad,
            surf_pad,
            gap_room,
        );
        let actual_v = (to - self.at) / dt;
        self.at = to;

        let path_pitch = (actual_v.y / self.speed.max(0.45)).atan().clamp(-0.85, 0.85);
        let want_pitch = path_pitch * (1.0 - upright_blend) + 0.32 * upright_blend;
        self.pitch += (want_pitch - self.pitch) * smooth_rate(4.0, dt);

        let want_roll = -(self.speed * self.yaw_rate / 9.81).atan().clamp(-0.65, 0.65)
            * (1.0 - 0.75 * upright_blend);
        self.roll += (want_roll - self.roll) * smooth_rate(4.2, dt);

        // Beat follows from speed; bend follows from turning and from the beat.
        let freq = base_freq + freq_per_mps * self.speed;
        self.phase = (self.phase + freq * TAU * dt).rem_euclid(TAU);
        let want_amp = (0.10 + 0.90 * (self.speed / (max_speed * 0.65)).min(1.25))
            * (1.0 - 0.45 * upright_blend);
        self.amp += (want_amp - self.amp) * smooth_rate(3.8, dt);

        self.update_spine(dt);
        ok
    }

    fn update_spine(&mut self, dt: f32) {
        let weights = [0.09, 0.22, 0.46, 0.78];
        let turn_weights = [0.16, 0.24, 0.28, 0.32];
        for i in 0..4 {
            let lag = i as f32 * 0.72;
            let wave = (self.phase - lag).sin() * self.amp * weights[i];
            let turn_curve = (self.yaw_rate * 0.45).clamp(-0.6, 0.6) * turn_weights[i];
            let target = wave + turn_curve;
            self.bend[i] += (target - self.bend[i]) * smooth_rate(9.5, dt);
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Harbour Seal
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum SealMood {
    HaulRest,
    HaulWatch,
    SlideToSea,
    ClimbOut,
    SurfaceFollow,
    DiveAway,
    Swim,
}

/// Where the seal's look round for a flat place has got to.
#[derive(Clone, Debug, Default)]
struct RockSearch {
    next: usize,
    /// How good, the place, and where one slides into the sea from it.
    best: Option<(f32, Vec3, Vec3)>,
}

/// How far out the seal looks, and at how many places in each ring but the first.
const ROCK_RINGS: [f32; 10] = [0.0, 1.2, 2.4, 3.8, 5.5, 8.0, 11.0, 15.0, 20.0, 26.0];
const ROCK_ROUND: usize = 26;
/// So many heights it asks for in one step: each is a ray into the land. All of them at once took 18 ms every 3.5 seconds,
/// wherever a seal was awake (kora, 31 December).
const ROCK_ASKS: usize = 60;

#[derive(Clone, Debug)]
struct Seal {
    mood: SealMood,
    swim: Swimmer,
    rock: Option<Vec3>,
    sea_entry: Option<Vec3>,
    dive_to: Vec3,
    rock_scan_timer: f32,
    search: RockSearch,
    shift_timer: f32,
    rest_yaw_goal: f32,
    rest_roll_goal: f32,
    breath_timer: f32,
    call_timer: f32,
    dive_timer: f32,
    trust: f32,
    head_lift: f32,
    head_yaw: f32,
    breath_pulse: f32,
    on_land: bool,
    under: bool,
    parts: [f32; 6],
    rng: Rng,
    /// In the water: it is where it likes to be, and only watches.
    stays: bool,
}

/// The place at `x`, `z`, `r` metres from home, if a seal can lie there and it is better than `best`.
fn rock_at(world: &impl World, x: f32, z: f32, r: f32, best: Option<f32>, asked: &mut usize) -> Option<(f32, Vec3, Vec3)> {
    *asked += 2;
    let col = Column::sample(world, x, z);
    let g = col.dry_ground()?;
    if col.water.is_some_and(|w| g < w + 0.05) {
        return None;
    }
    // Measure flatness across a 1.2 m span.
    let e = 0.6;
    *asked += 4;
    let at = |x: f32, z: f32| world.ground(x, z).filter(|v| v.is_finite());
    let (gx1, gx0, gz1, gz0) = (at(x + e, z)?, at(x - e, z)?, at(x, z + e)?, at(x, z - e)?);
    let slope = ((gx1 - gx0) / (2.0 * e)).hypot((gz1 - gz0) / (2.0 * e));
    if slope > 0.14 {
        return None;
    }
    // The further the sea, the worse: once that alone makes it worse than the best, nobody need look further.
    let score = |sea: f32| -slope * 36.0 - sea * 0.35 - r * 0.08;
    let hopeless = |sea: f32| best.is_some_and(|b| score(sea) <= b);
    const SEA: [f32; 6] = [2.0, 3.5, 5.5, 8.0, 11.0, 14.0];
    if hopeless(SEA[0]) {
        return None;
    }
    // Room for the whole of it: no edge and no hole within a metre and a bit.
    *asked += 8;
    let whole = (0..8).all(|k| {
        let (sin, cos) = (k as f32 * TAU / 8.0).sin_cos();
        world.ground(x + cos * 1.1, z + sin * 1.1).is_some_and(|v| (v - g).abs() < 0.24)
    });
    if !whole {
        return None;
    }
    // Must have swimmable water nearby so it can slide into the sea.
    for d in SEA {
        if hopeless(d) {
            return None;
        }
        for k in 0..10 {
            let ka = (k as f32) * (TAU / 10.0);
            let (sx, sz) = (x + ka.cos() * d, z + ka.sin() * d);
            *asked += 2;
            let col = Column::sample(world, sx, sz);
            if col.has_water(0.50) {
                return Some((score(d), Vec3::new(x, g, z), Vec3::new(sx, col.water.unwrap_or(g) - 0.35, sz)));
            }
        }
    }
    None
}

impl Seal {
    fn new(home: Vec3, seed: u64) -> Self {
        let mut rng = Rng::new(seed, 0x5EA1_0000_2026_1111);
        let yaw = rng.range(0.0, TAU);
        let phase = rng.range(0.0, TAU);
        Self {
            mood: SealMood::Swim,
            swim: Swimmer::new(home, yaw, phase),
            rock: None,
            sea_entry: None,
            dive_to: home,
            rock_scan_timer: 0.0,
            search: RockSearch::default(),
            shift_timer: rng.range(18.0, 42.0),
            rest_yaw_goal: yaw,
            rest_roll_goal: 0.0,
            breath_timer: rng.range(60.0, 180.0),
            call_timer: rng.range(75.0, 190.0),
            dive_timer: 0.0,
            trust: 0.0,
            head_lift: 0.0,
            head_yaw: 0.0,
            breath_pulse: 0.0,
            stays: false,
            on_land: false,
            under: true,
            parts: [0.0; 6],
            rng,
        }
    }

    fn settle(&mut self, world: &impl World, home: Vec3, seen: &Seen) {
        self.refresh_rock(world, home);
        let is_night = seen.hour >= 20.5 || seen.hour < 5.5;
        let wants_rock = is_night || seen.low_tide >= 0.55;

        let here = Column::sample(world, self.swim.at.x, self.swim.at.z);
        // Best of all on the flat place it has chosen (at low tide / night when safe) or in nearby water.
        if wants_rock {
            if let Some(rock) = self.rock {
                if seen.player.distance(rock) > 13.5 {
                    if let Some(g) = Column::sample(world, rock.x, rock.z).dry_ground() {
                        self.swim.at = Vec3::new(rock.x, g, rock.z);
                        self.on_land = true;
                        self.under = false;
                        self.mood = if seen.player.distance(self.swim.at) <= 25.0 {
                            SealMood::HaulWatch
                        } else {
                            SealMood::HaulRest
                        };
                        return;
                    }
                }
            }
        }
        // If `home` is already on dry ground and the seal wants the rock, rest there if valid.
        if let Some(g) = here.dry_ground() {
            if (self.swim.at.y - g).abs() < 0.35 {
                self.swim.at.y = g;
                self.on_land = true;
                self.under = false;
                self.mood = if seen.player.distance(self.swim.at) <= 25.0 {
                    SealMood::HaulWatch
                } else {
                    SealMood::HaulRest
                };
                return;
            }
        }
        // If `home` is already underwater and valid, keep it with zero snap.
        if here.has_water(0.35) {
            let w = here.water.unwrap_or(self.swim.at.y);
            let g = here.ground.unwrap_or(w - 20.0);
            if self.swim.at.y >= g && self.swim.at.y <= w {
                self.on_land = false;
                self.under = self.swim.at.y < w - 0.25;
                self.mood = SealMood::SurfaceFollow;
                return;
            }
        }
        if let Some((spot, col)) = find_water_spot(world, home, 0.8)
            .or_else(|| find_water_spot(world, home, 0.25))
        {
            let w = col.water.unwrap_or(0.0);
            let y = col.clamp_submerged(w - 0.14, 0.15, 0.08).unwrap_or(w);
            self.swim.at = Vec3::new(spot.x, y, spot.z);
            self.on_land = false;
            self.under = false;
            self.mood = SealMood::SurfaceFollow;
        } else if let Some(g) = here.ground {
            self.swim.at.y = g;
            self.on_land = true;
            self.under = false;
            self.mood = SealMood::HaulRest;
        }
    }

    fn refresh_rock(&mut self, world: &impl World, home: Vec3) {
        self.search = RockSearch::default();
        while !self.look_for_rock(world, home, usize::MAX) {}
        self.rock_scan_timer = 3.5;
    }

    /// Goes on looking until it has asked for `most` heights. True once it has been everywhere, and then the place is chosen.
    fn look_for_rock(&mut self, world: &impl World, home: Vec3, most: usize) -> bool {
        let mut asked = 0;
        while self.search.next <= (ROCK_RINGS.len() - 1) * ROCK_ROUND {
            if asked >= most {
                return false;
            }
            let n = self.search.next;
            self.search.next += 1;
            let (r, i) = if n == 0 { (ROCK_RINGS[0], 0) } else { (ROCK_RINGS[1 + (n - 1) / ROCK_ROUND], (n - 1) % ROCK_ROUND) };
            let a = i as f32 * (TAU / ROCK_ROUND as f32);
            let best = self.search.best.map(|b| b.0);
            if let Some(found) = rock_at(world, home.x + a.cos() * r, home.z + a.sin() * r, r, best, &mut asked) {
                self.search.best = Some(found);
            }
        }
        let best = std::mem::take(&mut self.search).best;
        self.rock = best.map(|b| b.1);
        self.sea_entry = best.map(|b| b.2);
        true
    }

    fn step(
        &mut self,
        world: &impl World,
        home: Vec3,
        seen: &Seen,
        dt: f32,
        events: &mut Vec<Event>,
    ) {
        self.rock_scan_timer -= dt;
        if self.rock_scan_timer <= 0.0 {
            if self.look_for_rock(world, home, ROCK_ASKS) {
                self.rock_scan_timer = 3.5;
            }
        }

        // Animals are shy at first and come closer when you keep still.
        let player_spd = seen.speed.length();
        if player_spd < 0.30 {
            self.trust = (self.trust + 0.016 * dt).min(1.0);
        } else if player_spd > 1.4 {
            self.trust = (self.trust - 0.05 * dt).max(0.0);
        }

        let is_night = seen.hour >= 20.5 || seen.hour < 5.5;
        let wants_rock = (is_night || seen.low_tide >= 0.55) && self.rock.is_some();
        let high_tide_day = !is_night && seen.low_tide < 0.42;
        let dist_player = seen.player.distance(self.swim.at);

        self.breath_timer -= dt;
        self.breath_pulse *= (-2.4 * dt).exp();

        if matches!(self.mood, SealMood::HaulRest | SealMood::HaulWatch) {
            let here = Column::sample(world, self.swim.at.x, self.swim.at.z);
            let rock_flooded = here.dry_ground().is_none();
            if dist_player <= 12.0 || rock_flooded || high_tide_day {
                self.mood = SealMood::SlideToSea;
            } else if dist_player <= 25.0 {
                self.mood = SealMood::HaulWatch;
            } else if dist_player > 26.5 {
                self.mood = SealMood::HaulRest;
            }
        }

        match self.mood {
            SealMood::HaulRest | SealMood::HaulWatch => {
                let here = Column::sample(world, self.swim.at.x, self.swim.at.z);
                self.on_land = true;
                self.under = false;
                self.swim.speed *= (-4.0 * dt).exp();
                self.swim.vel = Vec3::ZERO;
                self.swim.pitch *= (-3.5 * dt).exp();
                if let Some(g) = here.ground {
                    let max_step = Kind::Seal.top_speed() * dt * 0.99;
                    let dy = (g - self.swim.at.y).clamp(-max_step, max_step);
                    self.swim.at.y += dy;
                }

                // Shifts now and then on the rock, turning and rolling smoothly with inertia.
                self.shift_timer -= dt;
                if self.shift_timer <= 0.0 {
                    self.shift_timer = self.rng.range(16.0, 44.0);
                    self.rest_yaw_goal = wrap_angle(self.swim.yaw + self.rng.signed() * 0.45);
                    self.rest_roll_goal = self.rng.signed() * 0.14;
                }
                let yaw_err = wrap_angle(self.rest_yaw_goal - self.swim.yaw);
                let want_rate = (yaw_err * 1.8).clamp(-0.65, 0.65);
                self.swim.yaw_rate += (want_rate - self.swim.yaw_rate) * smooth_rate(3.5, dt);
                self.swim.yaw = wrap_angle(self.swim.yaw + self.swim.yaw_rate * dt);
                self.rest_roll_goal *= (-0.75 * dt).exp();
                self.swim.roll += (self.rest_roll_goal - self.swim.roll) * smooth_rate(2.8, dt);

                // Night: sleeps on the rock, seldom a call.
                if is_night && self.mood == SealMood::HaulRest {
                    self.call_timer -= dt;
                    if self.call_timer <= 0.0 {
                        self.call_timer = self.rng.range(95.0, 220.0);
                        events.push(Event::Call { at: self.swim.at });
                    }
                }

                // Breathes every one to three minutes (plus quiet chest rhythm).
                if self.breath_timer <= 0.0 {
                    self.breath_timer = self.rng.range(60.0, 180.0);
                    self.breath_pulse = 1.0;
                    events.push(Event::Breath { at: self.swim.at });
                }
                self.swim.phase = (self.swim.phase + 0.24 * TAU * dt).rem_euclid(TAU);
                self.update_land_pose(seen, is_night, false, dt);
                return;
            }
            SealMood::SlideToSea => {
                let away_player = (self.swim.at - seen.player).with_y(0.0).normalize_or(Vec3::Z);
                let sea_dir = self
                    .sea_entry
                    .map(|p| (p - self.swim.at).with_y(0.0).normalize_or_zero())
                    .filter(|v| v.length_squared() > 0.1)
                    .unwrap_or_else(|| deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.0));
                let aim = (sea_dir * 1.4 + away_player * 0.5).normalize_or(away_player);

                let finished = self.belly_shuffle_step(world, aim, 2.6, dt);
                let col = Column::sample(world, self.swim.at.x, self.swim.at.z);
                if finished || col.has_water(0.38) {
                    let w = col.water.unwrap_or(self.swim.at.y);
                    self.on_land = false;
                    self.under = self.swim.at.y < w - 0.24;
                    events.push(Event::Splash {
                        at: Vec3::new(self.swim.at.x, w, self.swim.at.z),
                        strength: 0.78,
                    });
                    self.pick_dive_elsewhere(world, home, seen);
                    self.mood = SealMood::DiveAway;
                    self.dive_timer = self.rng.range(5.5, 9.0);
                    self.update_water_parts(seen, false, dt);
                } else {
                    self.update_land_pose(seen, is_night, true, dt);
                }
                return;
            }
            SealMood::ClimbOut => {
                let Some(rock) = self.rock else {
                    self.mood = SealMood::Swim;
                    self.step_water_body(world, home, seen, dt, events);
                    return;
                };
                if seen.player.distance(rock) < 16.0 || dist_player <= 12.0 || high_tide_day {
                    if self.on_land {
                        self.mood = SealMood::SlideToSea;
                        self.update_land_pose(seen, is_night, true, dt);
                    } else if dist_player <= 12.0 {
                        self.pick_dive_elsewhere(world, home, seen);
                        self.mood = SealMood::DiveAway;
                        self.dive_timer = self.rng.range(5.5, 9.0);
                        self.step_water_body(world, home, seen, dt, events);
                    } else {
                        self.mood = SealMood::SurfaceFollow;
                        self.step_water_body(world, home, seen, dt, events);
                    }
                    return;
                }
                let col = Column::sample(world, self.swim.at.x, self.swim.at.z);
                let to_rock = (rock - self.swim.at).with_y(0.0);
                if to_rock.length() < 0.45 && col.dry_ground().is_some() {
                    self.on_land = true;
                    self.under = false;
                    self.mood = SealMood::HaulRest;
                    self.rest_yaw_goal = self.swim.yaw;
                    self.rest_roll_goal = 0.0;
                    self.shift_timer = self.rng.range(20.0, 45.0);
                    self.update_land_pose(seen, is_night, false, dt);
                    return;
                }
                if col.dry_ground().is_some() || col.depth() < 0.32 {
                    self.belly_shuffle_step(world, to_rock.normalize_or(Vec3::X), 1.35, dt);
                    self.update_land_pose(seen, is_night, true, dt);
                    return;
                }
                let w = col.water.unwrap_or(self.swim.at.y);
                self.on_land = false;
                self.under = false;
                self.swim.swim_step(
                    world,
                    to_rock.normalize_or(Vec3::X),
                    1.7,
                    w - 0.10,
                    1.8,
                    2.4,
                    Kind::Seal.top_speed(),
                    0.12,
                    0.06,
                    0.25,
                    0.8,
                    0.65,
                    0.25,
                    dt,
                );
                self.update_water_parts(seen, true, dt);
                return;
            }
            SealMood::DiveAway => {
                self.dive_timer -= dt;
                let col = Column::sample(world, self.swim.at.x, self.swim.at.z);
                let w = col.water.unwrap_or(self.swim.at.y);
                let gap = (self.dive_to - self.swim.at).with_y(0.0);
                let offshore = deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.0);
                let way = (gap.normalize_or(self.swim.forward()) + offshore * 0.45)
                    .normalize_or(self.swim.forward());
                let dive_depth = (col.depth() * 0.65).clamp(0.8, 2.8);
                let dive_surf_pad = (w - self.swim.at.y).clamp(0.06, 0.28);
                self.on_land = false;
                self.swim.swim_step(
                    world,
                    way,
                    3.6,
                    w - dive_depth,
                    2.3,
                    3.4,
                    Kind::Seal.top_speed(),
                    0.22,
                    dive_surf_pad,
                    0.40,
                    1.0,
                    0.75,
                    0.0,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.24;
                if self.dive_timer <= 0.0 || (gap.length() < 2.5 && dist_player > 16.0) {
                    self.mood = SealMood::SurfaceFollow;
                    if self.breath_timer < 12.0 {
                        self.breath_timer = 0.25;
                    }
                }
                self.update_water_parts(seen, false, dt);
                return;
            }
            SealMood::SurfaceFollow | SealMood::Swim => {}
        }

        // In-water moods: `SurfaceFollow` and `Swim`.
        // Dives if you swim up to it (or press too close), comes up elsewhere.
        let swim_rush = seen.swimming && dist_player < 12.5;
        let too_close = dist_player < 8.5;
        if swim_rush || too_close {
            let col = Column::sample(world, self.swim.at.x, self.swim.at.z);
            if let Some(w) = col.water {
                if !self.under {
                    events.push(Event::Splash {
                        at: Vec3::new(self.swim.at.x, w, self.swim.at.z),
                        strength: 0.48,
                    });
                }
            }
            self.pick_dive_elsewhere(world, home, seen);
            self.mood = SealMood::DiveAway;
            self.dive_timer = self.rng.range(6.0, 10.5);
            self.step_water_body(world, home, seen, dt, events);
            return;
        }

        // Haul out onto the flat rock at low tide or night once the coast is clear.
        if wants_rock {
            if let Some(rock) = self.rock {
                if seen.player.distance(rock) > 20.0 && dist_player > 16.0 {
                    self.mood = SealMood::ClimbOut;
                }
            }
        }
        if self.mood != SealMood::ClimbOut {
            self.mood = if dist_player < 55.0 {
                SealMood::SurfaceFollow
            } else {
                SealMood::Swim
            };
        }
        self.step_water_body(world, home, seen, dt, events);
    }

    fn step_water_body(
        &mut self,
        world: &impl World,
        home: Vec3,
        seen: &Seen,
        dt: f32,
        events: &mut Vec<Event>,
    ) {
        let col = Column::sample(world, self.swim.at.x, self.swim.at.z);
        let w = col.water.unwrap_or(self.swim.at.y);
        let to_player = (seen.player - self.swim.at).with_y(0.0);
        let dist_horiz = to_player.length();

        // Comfortable distance: ~23 m when shy, closer (~15.5 m) when you keep still.
        let comfort = 23.0 - 7.5 * self.trust;
        let need_breath = self.breath_timer <= 3.0;

        let (way, want_spd, want_y, head_out) = if self.mood == SealMood::SurfaceFollow {
            let radial = to_player.normalize_or(self.swim.forward());
            let tangent = Vec3::new(-radial.z, 0.0, radial.x);
            let err = dist_horiz - comfort;
            // Once at a good distance it stays there and watches; it needs a reason to swim again. Without that
            // slack it turned about for ever. No nearer to somebody on dry land than the water lets it.
            let ahead = self.swim.at + radial * 5.0;
            let shore = err > 0.0 && Column::sample(world, ahead.x, ahead.z).depth() < 1.0;
            self.stays = shore || if self.stays { (-7.0..6.0).contains(&err) } else { (-1.0..1.5).contains(&err) };
            let mut dir = if self.stays {
                // Treading water with head out, turned to watch you.
                radial
            } else if err > 0.0 {
                radial + tangent * 0.30
            } else {
                -radial + tangent * 0.35
            };
            if col.depth() < 1.1 && !self.stays {
                dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.0) * 1.3;
            }
            let spd = if self.stays {
                0.0
            } else {
                (err.abs() * 0.28).clamp(0.6, 2.3)
            };
            (dir.normalize_or(radial), spd, w - 0.11, true)
        } else {
            let from_home = (self.swim.at - home).with_y(0.0);
            let orbit = Vec3::new(-from_home.z, 0.0, from_home.x).normalize_or(Vec3::X);
            let mut dir = orbit - from_home.normalize_or_zero() * ((from_home.length() - 18.0) * 0.07).clamp(-1.0, 1.0);
            if col.depth() < 1.5 {
                dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.0) * 1.4;
            }
            let target_y = if need_breath {
                w - 0.10
            } else {
                w - (col.depth() * 0.45).clamp(0.45, 1.7)
            };
            (dir.normalize_or(Vec3::X), 1.65, target_y, need_breath)
        };

        let surf_pad = if head_out {
            0.08
        } else {
            (w - self.swim.at.y).clamp(0.08, 0.25)
        };
        let upright = if head_out && want_spd < 0.75 { 0.55 } else { 0.15 };
        self.on_land = false;
        self.swim.swim_step(
            world,
            way,
            want_spd,
            want_y,
            1.75,
            2.4,
            Kind::Seal.top_speed(),
            0.20,
            surf_pad,
            0.35,
            0.65,
            0.70,
            upright,
            dt,
        );
        self.under = self.swim.at.y < w - 0.24;

        // Breathes at the surface every one to three minutes.
        if self.breath_timer <= 0.0 && !self.under {
            self.breath_timer = self.rng.range(60.0, 180.0);
            self.breath_pulse = 1.0;
            events.push(Event::Breath {
                at: Vec3::new(self.swim.at.x, w, self.swim.at.z),
            });
        }

        self.update_water_parts(seen, head_out, dt);
    }

    /// Belly-shuffle step across rock or beach; returns `true` once inside swimmable water.
    fn belly_shuffle_step(&mut self, world: &impl World, want_dir: Vec3, speed_goal: f32, dt: f32) -> bool {
        let max_speed = Kind::Seal.top_speed();
        let max_step = max_speed * dt * 0.99;

        let heading = self.swim.forward();
        let flat = want_dir.with_y(0.0).normalize_or(heading);
        let err = heading.cross(flat).y.atan2(heading.dot(flat));
        let want_rate = (err * 2.8).clamp(-2.6, 2.6);
        self.swim.yaw_rate += (want_rate - self.swim.yaw_rate) * smooth_rate(6.0, dt);
        self.swim.yaw = wrap_angle(self.swim.yaw + self.swim.yaw_rate * dt);

        let align = self.swim.forward().dot(flat).max(0.15);
        self.swim.speed += (speed_goal * align - self.swim.speed) * smooth_rate(4.0, dt);
        self.swim.phase = (self.swim.phase + (1.3 + 0.9 * self.swim.speed) * TAU * dt).rem_euclid(TAU);
        let hop = 0.60 + 0.40 * self.swim.phase.sin().max(0.0);
        let step_horiz = self.swim.forward() * (self.swim.speed * hop * dt);

        let mut cand = self.swim.at;
        let mut scale = 1.0_f32;
        for _ in 0..5 {
            let nx = self.swim.at.x + step_horiz.x * scale;
            let nz = self.swim.at.z + step_horiz.z * scale;
            let col = Column::sample(world, nx, nz);
            let g = col.ground.unwrap_or(self.swim.at.y);
            let mut ny = g;
            if let Some(w) = col.water {
                if g < w && self.swim.at.y > w {
                    ny = (self.swim.at.y - 2.8 * dt).max(g);
                }
            }
            let trial = Vec3::new(nx, ny, nz);
            if trial.distance(self.swim.at) <= max_step {
                cand = trial;
                break;
            }
            scale *= 0.5;
        }
        if cand == self.swim.at {
            let g_here = Column::sample(world, self.swim.at.x, self.swim.at.z)
                .ground
                .unwrap_or(self.swim.at.y);
            let dy = (g_here - self.swim.at.y).clamp(-max_step, max_step);
            cand = Vec3::new(self.swim.at.x, self.swim.at.y + dy, self.swim.at.z);
        }

        let actual = (cand - self.swim.at) / dt;
        self.swim.vel = actual;
        self.swim.at = cand;

        let slope_pitch = (actual.y / self.swim.speed.max(0.4)).atan().clamp(-0.6, 0.6);
        self.swim.pitch += (slope_pitch - self.swim.pitch) * smooth_rate(4.0, dt);
        self.swim.roll *= (-4.0 * dt).exp();

        let col_now = Column::sample(world, self.swim.at.x, self.swim.at.z);
        let in_water = col_now.water.is_some_and(|w| self.swim.at.y <= w && col_now.depth() >= 0.36);
        self.on_land = !in_water;
        self.under = false;
        in_water
    }

    fn pick_dive_elsewhere(&mut self, world: &impl World, home: Vec3, seen: &Seen) {
        let base = (self.swim.at - seen.player).with_y(0.0).normalize_or(Vec3::new(0.0, 0.0, -1.0));
        let base_ang = base.x.atan2(base.z);
        for _ in 0..10 {
            let delta = self.rng.range(0.9, 2.3) * if self.rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
            let dist = self.rng.range(22.0, 31.0);
            let ang = base_ang + delta;
            let cand = seen.player + Vec3::new(ang.sin() * dist, 0.0, ang.cos() * dist);
            let col = Column::sample(world, cand.x, cand.z);
            if col.has_water(1.2) {
                let w = col.water.unwrap_or(0.0);
                self.dive_to = Vec3::new(cand.x, w - 1.2, cand.z);
                return;
            }
        }
        if let Some((spot, col)) = find_water_spot(world, home, 1.4) {
            self.dive_to = Vec3::new(spot.x, col.water.unwrap_or(0.0) - 1.2, spot.z);
        } else {
            self.dive_to = self.swim.at + base * 22.0;
        }
    }

    fn update_land_pose(&mut self, seen: &Seen, is_night: bool, shuffling: bool, dt: f32) {
        let want_head = if self.mood == SealMood::HaulWatch {
            0.62
        } else if shuffling {
            0.28
        } else if is_night {
            0.0
        } else {
            0.08
        };
        self.head_lift += (want_head - self.head_lift) * smooth_rate(3.8, dt);

        let to_p = (seen.player - self.swim.at).with_y(0.0).normalize_or(self.swim.forward());
        let fwd = self.swim.forward();
        let look_err = fwd.cross(to_p).y.atan2(fwd.dot(to_p));
        let want_look = if self.mood == SealMood::HaulWatch {
            look_err.clamp(-0.85, 0.85)
        } else {
            0.0
        };
        self.head_yaw += (want_look - self.head_yaw) * smooth_rate(3.4, dt);

        for i in 0..4 {
            let target = if shuffling {
                (self.swim.phase - i as f32 * 0.8).sin() * 0.24
                    + (self.swim.yaw_rate * 0.20) * (i as f32 + 1.0) * 0.25
            } else if i == 0 {
                self.head_lift * 0.55
            } else {
                0.03 * (self.swim.phase - i as f32 * 0.5).sin()
            };
            self.swim.bend[i] += (target - self.swim.bend[i]) * smooth_rate(6.0, dt);
        }

        let pull_l = if shuffling { self.swim.phase.sin() * 0.55 } else { -0.15 };
        let pull_r = if shuffling { (self.swim.phase + 0.35).sin() * 0.55 } else { -0.15 };
        let breath = (0.25 + 0.20 * self.swim.phase.sin() + 0.55 * self.breath_pulse).clamp(0.0, 1.0);
        self.parts[0] += (pull_l - self.parts[0]) * smooth_rate(6.0, dt);
        self.parts[1] += (pull_r - self.parts[1]) * smooth_rate(6.0, dt);
        self.parts[2] += (0.0 - self.parts[2]) * smooth_rate(5.0, dt);
        self.parts[3] = self.head_lift;
        self.parts[4] = self.head_yaw;
        self.parts[5] += (breath - self.parts[5]) * smooth_rate(4.0, dt);
    }

    fn update_water_parts(&mut self, seen: &Seen, head_out: bool, dt: f32) {
        let want_head = if head_out { 0.52 } else { 0.05 };
        self.head_lift += (want_head - self.head_lift) * smooth_rate(4.0, dt);

        let to_p = (seen.player - self.swim.at).with_y(0.0).normalize_or(self.swim.forward());
        let fwd = self.swim.forward();
        let look_err = fwd.cross(to_p).y.atan2(fwd.dot(to_p));
        let want_look = if head_out { look_err.clamp(-0.9, 0.9) } else { 0.0 };
        self.head_yaw += (want_look - self.head_yaw) * smooth_rate(3.8, dt);

        let row = (self.swim.phase + 0.6).cos() * 0.28 * self.swim.amp;
        let steer = (self.swim.yaw_rate * 0.35).clamp(-0.45, 0.45);
        let scull = (self.swim.phase - 1.9).sin() * 0.65 * self.swim.amp;
        let breath = (0.15 + 0.85 * self.breath_pulse).clamp(0.0, 1.0);
        self.parts[0] += ((row - steer) - self.parts[0]) * smooth_rate(7.0, dt);
        self.parts[1] += ((row + steer) - self.parts[1]) * smooth_rate(7.0, dt);
        self.parts[2] += (scull - self.parts[2]) * smooth_rate(8.0, dt);
        self.parts[3] = self.head_lift;
        self.parts[4] = self.head_yaw;
        self.parts[5] += (breath - self.parts[5]) * smooth_rate(5.0, dt);
    }

    fn pose(&self) -> Pose {
        Pose {
            at: self.swim.at,
            turn: body_turn(self.swim.yaw, self.swim.pitch, self.swim.roll),
            bend: self.swim.bend,
            parts: self.parts,
            glow: 0.0,
            under: !self.on_land && self.under,
            visible: true,
        }
    }

    fn shift(&mut self, by: Vec3) {
        self.swim.at += by;
        if let Some((_, rock, sea)) = &mut self.search.best {
            *rock += by;
            *sea += by;
        }
        if let Some(r) = &mut self.rock {
            *r += by;
        }
        if let Some(p) = &mut self.sea_entry {
            *p += by;
        }
        self.dive_to += by;
    }
}

// ---------------------------------------------------------------------------
// 3. Dolphin (and four-dolphin Pod)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum DolphinMood {
    Cruise,
    Roll,
    PreLeap,
    Leap,
    BesideBoat,
    TurnAway,
}

#[derive(Clone, Debug)]
struct Dolphin {
    schedule_seed: u64,
    slot: u8,
    pod_managed: bool,
    /// Here whatever the evening: for pictures.
    called: bool,
    company: Option<Company>,
    mood: DolphinMood,
    swim: Swimmer,
    orbit_off: Vec3,
    orbit_radius: f32,
    orbit_way: f32,
    orbit_timer: f32,
    roll_timer: f32,
    roll_clock: f32,
    roll_breathed: bool,
    leap_timer: f32,
    escort_timer: f32,
    escort_cooldown: f32,
    night_breath_timer: f32,
    trust: f32,
    arch: f32,
    blowhole: f32,
    visible: bool,
    under: bool,
    parts: [f32; 6],
    rng: Rng,
}

impl Dolphin {
    fn new(home: Vec3, member_seed: u64, schedule_seed: u64, slot: u8) -> Self {
        let mut rng = Rng::new(member_seed, 0xD01F_1400_0000_0001 ^ (slot as u64));
        let yaw = rng.range(0.0, TAU);
        let phase = rng.range(0.0, TAU);
        let stagger = slot as f32 * 3.1;
        Self {
            schedule_seed,
            slot,
            pod_managed: false,
            called: false,
            company: None,
            mood: DolphinMood::Cruise,
            swim: Swimmer::new(home, yaw, phase),
            orbit_off: Vec3::new(rng.range(-12.0, 12.0), 0.0, rng.range(-12.0, 12.0)),
            orbit_radius: rng.range(24.0, 42.0),
            orbit_way: if rng.next_f32() < 0.55 { 1.0 } else { -1.0 },
            orbit_timer: rng.range(18.0, 38.0),
            roll_timer: rng.range(6.0, 13.0) + stagger,
            roll_clock: 0.0,
            roll_breathed: false,
            leap_timer: rng.range(16.0, 34.0) + stagger * 1.4,
            escort_timer: 0.0,
            escort_cooldown: 0.0,
            night_breath_timer: rng.range(18.0, 48.0) + stagger * 2.0,
            trust: 0.0,
            arch: 0.0,
            blowhole: 0.0,
            visible: false,
            under: true,
            parts: [0.0; 6],
            rng,
        }
    }

    fn settle(&mut self, world: &impl World, home: Vec3, seen: &Seen) {
        let is_evening = (16.5..20.5).contains(&seen.hour);
        let comes_today = dolphin_comes(self.schedule_seed, seen.day);
        let wants_visit = comes_today && is_evening;
        let here = Column::sample(world, self.swim.at.x, self.swim.at.z);

        if wants_visit {
            if here.has_water(1.2) {
                let w = here.water.unwrap_or(self.swim.at.y);
                let g = here.ground.unwrap_or(w - 30.0);
                if self.swim.at.y >= g && self.swim.at.y <= w {
                    self.visible = true;
                    self.under = self.swim.at.y < w - 0.24;
                    return;
                }
            }
            if let Some((spot, col)) = find_water_spot(world, self.swim.at, 2.2)
                .or_else(|| find_water_spot(world, home, 2.2))
                .or_else(|| find_water_spot(world, home, 0.5))
            {
                let w = col.water.unwrap_or(0.0);
                let y = col.clamp_submerged(w - 1.3, 0.35, 0.35).unwrap_or(w);
                self.swim.at = Vec3::new(spot.x, y, spot.z);
                self.visible = true;
                self.under = self.swim.at.y < w - 0.24;
            } else {
                if let Some(g) = here.ground {
                    self.swim.at.y = self.swim.at.y.max(g);
                }
                self.visible = false;
                self.under = false;
            }
            return;
        }

        // Not currently visiting: begin hidden out in the open sea (> 150 m or deep), under water.
        if let Some(c) = self.company {
            let lead_rot = Quat::from_rotation_y(c.leader_yaw);
            let target = c.leader_at + lead_rot * self.formation_offset();
            let col = Column::sample(world, target.x, target.z);
            if col.has_water(1.2) {
                let w = col.water.unwrap_or(c.leader_at.y);
                let y = col.clamp_submerged(target.y, 0.40, 0.45).unwrap_or(w - 0.6);
                self.swim.at = Vec3::new(target.x, y, target.z);
                self.swim.yaw = c.leader_yaw;
                self.visible = false;
                self.under = self.swim.at.y < w - 0.24;
                return;
            }
        }

        if here.has_water(1.5) {
            let w = here.water.unwrap_or(self.swim.at.y);
            let g = here.ground.unwrap_or(w - 30.0);
            let sub = self.swim.at.y < w - 0.24;
            if self.swim.at.y >= g
                && self.swim.at.y <= w
                && can_be_hidden_at(world, self.swim.at, sub, seen.player)
            {
                self.visible = false;
                self.under = true;
                return;
            }
        }

        if let Some((spot, yaw)) = find_open_sea_spot(world, home, seen.player) {
            self.swim.at = spot;
            self.swim.yaw = yaw;
            self.visible = false;
            self.under = true;
        } else if let Some((spot, col)) = find_water_spot(world, home, 2.2)
            .or_else(|| find_water_spot(world, home, 0.5))
        {
            let w = col.water.unwrap_or(0.0);
            let deep_goal = (col.depth() - 0.8).clamp(1.2, 18.5);
            let y = col.clamp_submerged(w - deep_goal, 0.35, 0.35).unwrap_or(w);
            self.swim.at = Vec3::new(spot.x, y, spot.z);
            self.under = self.swim.at.y < w - 0.24;
            self.visible = !can_be_hidden_at(world, self.swim.at, self.under, seen.player);
        } else {
            if let Some(g) = here.ground {
                self.swim.at.y = self.swim.at.y.max(g);
            }
            self.visible = false;
            self.under = false;
        }
    }

    fn formation_offset(&self) -> Vec3 {
        match self.slot % 4 {
            0 => Vec3::ZERO,
            1 => Vec3::new(-1.8, -0.15, -2.0),
            2 => Vec3::new(1.9, -0.12, -2.4),
            _ => Vec3::new(0.3, -0.30, -4.1),
        }
    }

    fn can_leap_ahead(&self, world: &impl World) -> bool {
        let here = Column::sample(world, self.swim.at.x, self.swim.at.z);
        if !here.has_water(3.0) {
            return false;
        }
        let fwd = self.swim.forward();
        for d in [4.0, 9.0, 14.0] {
            let p = self.swim.at + fwd * d;
            if !Column::sample(world, p.x, p.z).has_water(2.8) {
                return false;
            }
            if safe_gap(world, Vec3::new(p.x, here.water.unwrap_or(0.0) - 0.5, p.z)) < 1.5 {
                return false;
            }
        }
        true
    }

    fn step(
        &mut self,
        world: &impl World,
        home: Vec3,
        seen: &Seen,
        dt: f32,
        events: &mut Vec<Event>,
    ) {
        let is_evening = (16.5..20.5).contains(&seen.hour);
        let is_dark_night = seen.hour >= 21.0 || seen.hour < 4.5;
        let comes_today = self.called || dolphin_comes(self.schedule_seed, seen.day);
        let col_here = Column::sample(world, self.swim.at.x, self.swim.at.z);
        let has_sea = col_here.water.is_some();
        let wants_visit = has_sea && comes_today && is_evening;

        // Mid-leap dolphin always finishes its parabolic arc back into the sea first.
        if self.mood == DolphinMood::Leap {
            self.step_leap(world, dt, events);
            if !has_sea {
                self.visible = false;
            }
            return;
        }

        if !self.pod_managed {
            if !has_sea {
                self.visible = false;
            } else if wants_visit
                && !self.visible
                && can_be_hidden_at(world, self.swim.at, self.under, seen.player)
            {
                self.visible = true;
            }
        }

        self.blowhole *= (-3.5 * dt).exp();
        self.escort_cooldown = (self.escort_cooldown - dt).max(0.0);

        let player_spd = seen.speed.with_y(0.0).length();
        if player_spd < 0.8 {
            self.trust = (self.trust + 0.015 * dt).min(1.0);
        } else if player_spd > 5.5 {
            self.trust = (self.trust - 0.04 * dt).max(0.0);
        }

        // Hidden out in the open sea (> 150 m or deep), under water.
        if !self.visible {
            self.mood = DolphinMood::Cruise;
            if is_dark_night && has_sea {
                self.night_breath_timer -= dt;
                if self.night_breath_timer <= 0.0 {
                    let eve = evening_day_for(seen.day, seen.hour);
                    let wait = if dolphin_comes(self.schedule_seed, eve) {
                        self.rng.range(20.0, 48.0)
                    } else {
                        self.rng.range(45.0, 95.0)
                    };
                    self.night_breath_timer = wait;
                    let w = col_here.water.unwrap_or(self.swim.at.y);
                    events.push(Event::Breath {
                        at: Vec3::new(self.swim.at.x, w, self.swim.at.z),
                    });
                }
            }

            let (aim, spd) = self.open_sea_aim(world, home, seen.player, wants_visit);
            let w = col_here.water.unwrap_or(self.swim.at.y);
            let deep_goal = (col_here.depth() - 1.2).clamp(1.6, 18.5);
            let surf_pad = (w - self.swim.at.y).clamp(0.35, 0.50);
            let ok = self.swim.swim_step(
                world,
                aim,
                spd,
                w - deep_goal,
                1.55,
                2.4,
                Kind::Dolphin.top_speed(),
                0.40,
                surf_pad,
                0.55,
                0.75,
                0.38,
                0.0,
                dt,
            );
            let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                .water
                .unwrap_or(w);
            self.under = ok && self.swim.at.y < w_now - 0.24;
            if !self.pod_managed
                && ok
                && wants_visit
                && can_be_hidden_at(world, self.swim.at, self.under, seen.player)
            {
                self.visible = true;
            }
            self.update_parts(0.0, dt);
            return;
        }

        // Leaving towards the open sea, under water: remain visible until far off (> 150 m) or deep.
        if !wants_visit {
            self.mood = DolphinMood::Cruise;
            let (aim, spd) = self.open_sea_aim(world, home, seen.player, true);
            let w = col_here.water.unwrap_or(self.swim.at.y);
            let deep_goal = (col_here.depth() - 1.2).clamp(1.8, 18.5);
            let surf_pad = (w - self.swim.at.y).clamp(0.05, 0.45);
            self.swim.swim_step(
                world,
                aim,
                spd,
                w - deep_goal,
                1.75,
                2.8,
                Kind::Dolphin.top_speed(),
                0.40,
                surf_pad,
                0.55,
                0.95,
                0.40,
                0.0,
                dt,
            );
            let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                .water
                .unwrap_or(w);
            self.under = self.swim.at.y < w_now - 0.24;
            if !self.pod_managed
                && can_be_hidden_at(world, self.swim.at, self.under, seen.player)
            {
                self.visible = false;
            }
            self.update_parts(0.0, dt);
            return;
        }

        // Boat escort check (leader or solo dolphin; pod followers stay with their leader).
        let boat_col = Column::sample(world, seen.player.x, seen.player.z);
        let slow_boat = self.company.is_none()
            && seen.in_boat
            && player_spd <= 5.5
            && boat_col.has_water(1.8)
            && seen.player.distance(self.swim.at) < 85.0;

        // Arriving from the open sea towards `home`, under water, before surfacing in the bay.
        let dist_home = (self.swim.at - home).with_y(0.0).length();
        let arriving_threshold = if self.company.is_some() { 54.0 } else { 50.0 };
        if dist_home > arriving_threshold && !(slow_boat && seen.player.distance(self.swim.at) < 32.0) {
            self.mood = DolphinMood::Cruise;
            let w = col_here.water.unwrap_or(self.swim.at.y);
            let (aim, spd) = if self.company.is_some() {
                self.patrol_aim(world, home, dt)
            } else {
                let to_home = (home - self.swim.at).with_y(0.0).normalize_or(self.swim.forward());
                let mut dir = to_home;
                if col_here.depth() < 2.6 {
                    dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.0) * 2.2;
                }
                (dir.normalize_or(to_home), 5.6)
            };
            let want_y = w - (col_here.depth() * 0.45).clamp(1.5, 4.2);
            // Whoever strays this far while at the surface goes down by swimming.
            let surf_pad = (w - self.swim.at.y).clamp(0.05, 0.45);
            self.swim.swim_step(
                world,
                aim,
                spd,
                want_y,
                1.70,
                2.7,
                Kind::Dolphin.top_speed(),
                0.35,
                surf_pad,
                0.55,
                0.95,
                0.40,
                0.0,
                dt,
            );
            let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                .water
                .unwrap_or(w);
            self.under = self.swim.at.y < w_now - 0.24;
            self.update_parts(0.0, dt);
            return;
        }

        if matches!(self.mood, DolphinMood::Cruise) && slow_boat && self.escort_cooldown <= 0.0 {
            self.mood = DolphinMood::BesideBoat;
            self.escort_timer = self.rng.range(16.0, 30.0) + 10.0 * self.trust;
        }

        self.roll_timer -= dt;
        self.leap_timer -= dt;

        if matches!(self.mood, DolphinMood::Cruise | DolphinMood::BesideBoat) {
            if self.leap_timer <= 0.0 && seen.hour < 20.25 && self.can_leap_ahead(world) {
                self.mood = DolphinMood::PreLeap;
                self.roll_clock = 0.0;
            } else if self.roll_timer <= 0.0 {
                self.mood = DolphinMood::Roll;
                self.roll_clock = 0.0;
                self.roll_breathed = false;
            }
        }

        let w = col_here.water.unwrap_or(self.swim.at.y);
        let mut target_arch = 0.0;

        match self.mood {
            DolphinMood::PreLeap => {
                // Down first, then up steeply out of the deep: it leaves the water with the speed it has, on the way it swims.
                self.roll_clock += dt;
                const DOWN: f32 = 0.95;
                let deep = (col_here.depth() - 0.6).min(2.7);
                let rises = self.roll_clock > DOWN;
                let want_y = if rises { w + 3.0 } else { w - deep };
                let fwd = self.swim.forward();
                self.swim.swim_step(world, fwd, 5.4, want_y, 0.9, 4.2, Kind::Dolphin.top_speed(), 0.35, 0.02, 0.55, 1.3, 0.50, 0.0, dt);
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z).water.unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.22;
                if rises && self.swim.at.y >= w_now - 0.30 {
                    if self.swim.vel.y > 3.2 && self.can_leap_ahead(world) {
                        self.mood = DolphinMood::Leap;
                        self.leap_timer = self.rng.range(70.0, 190.0);
                        self.roll_timer = self.rng.range(7.0, 14.0);
                    } else {
                        self.mood = DolphinMood::Cruise;
                        self.leap_timer = self.rng.range(10.0, 22.0);
                    }
                } else if self.roll_clock > 3.0 {
                    self.mood = DolphinMood::Cruise;
                    self.leap_timer = self.rng.range(10.0, 22.0);
                }
            }
            DolphinMood::Roll => {
                // Back rolls through the surface with a breath (`at.y <= w` throughout).
                self.roll_clock += dt;
                let dur = 1.7;
                let t = (self.roll_clock / dur).min(1.0);
                let crest = (t * PI).sin();
                let (aim, base_spd) = if slow_boat && self.escort_timer > 0.0 {
                    self.boat_aim(world, seen)
                } else {
                    self.patrol_aim(world, home, dt)
                };
                let want_y = w - (1.25 - 1.19 * crest);
                self.swim.swim_step(
                    world,
                    aim,
                    base_spd,
                    want_y,
                    1.4,
                    2.8,
                    Kind::Dolphin.top_speed(),
                    0.35,
                    0.05,
                    0.50,
                    0.95,
                    0.40,
                    0.0,
                    dt,
                );
                target_arch = crest * 0.85;
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.22;
                if !self.roll_breathed && t >= 0.46 {
                    self.roll_breathed = true;
                    self.blowhole = 1.0;
                    events.push(Event::Breath {
                        at: Vec3::new(self.swim.at.x, w_now, self.swim.at.z),
                    });
                }
                if self.roll_clock >= dur {
                    self.roll_timer = self.rng.range(8.5, 17.5);
                    self.mood = if slow_boat && self.escort_timer > 0.0 {
                        DolphinMood::BesideBoat
                    } else {
                        DolphinMood::Cruise
                    };
                }
            }
            DolphinMood::BesideBoat => {
                self.escort_timer -= dt;
                if !slow_boat || self.escort_timer <= 0.0 {
                    self.mood = DolphinMood::TurnAway;
                    self.escort_timer = self.rng.range(6.0, 10.0);
                    self.escort_cooldown = self.rng.range(32.0, 62.0);
                }
                let (aim, spd) = self.boat_aim(world, seen);
                let surf_pad = (w - self.swim.at.y).clamp(0.05, 0.25);
                self.swim.swim_step(
                    world,
                    aim,
                    spd,
                    w - 0.85,
                    1.85,
                    2.8,
                    Kind::Dolphin.top_speed(),
                    0.35,
                    surf_pad,
                    0.55,
                    0.9,
                    0.42,
                    0.0,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.24;
            }
            DolphinMood::TurnAway => {
                self.escort_timer -= dt;
                let away = (self.swim.at - seen.player).with_y(0.0).normalize_or(Vec3::new(0.0, 0.0, -1.0));
                let offshore = deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.0);
                let aim = (away + offshore * 0.7).normalize_or(away);
                let surf_pad = (w - self.swim.at.y).clamp(0.05, 0.30);
                self.swim.swim_step(
                    world,
                    aim,
                    4.6,
                    w - 1.45,
                    1.9,
                    3.0,
                    Kind::Dolphin.top_speed(),
                    0.35,
                    surf_pad,
                    0.55,
                    1.0,
                    0.42,
                    0.0,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.24;
                if self.escort_timer <= 0.0 {
                    self.mood = DolphinMood::Cruise;
                }
            }
            DolphinMood::Cruise => {
                let (aim, spd) = self.patrol_aim(world, home, dt);
                let surf_pad = (w - self.swim.at.y).clamp(0.05, 0.28);
                self.swim.swim_step(
                    world,
                    aim,
                    spd,
                    w - 1.25,
                    1.55,
                    2.4,
                    Kind::Dolphin.top_speed(),
                    0.35,
                    surf_pad,
                    0.55,
                    0.85,
                    0.40,
                    0.0,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.24;
            }
            DolphinMood::Leap => {}
        }

        self.update_parts(target_arch, dt);
    }

    fn open_sea_aim(&self, world: &impl World, home: Vec3, player: Vec3, leaving: bool) -> (Vec3, f32) {
        if let Some(c) = self.company {
            let lead_rot = Quat::from_rotation_y(c.leader_yaw);
            let slot_world = c.leader_at + lead_rot * self.formation_offset();
            let gap = (slot_world - self.swim.at).with_y(0.0);
            let lead_fwd = c
                .leader_vel
                .with_y(0.0)
                .normalize_or(Vec3::new(c.leader_yaw.sin(), 0.0, c.leader_yaw.cos()));
            let mut dir = lead_fwd + gap * 0.34;
            if Column::sample(world, self.swim.at.x, self.swim.at.z).depth() < 2.2 {
                dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.5) * 2.0;
            }
            let base = c.leader_vel.with_y(0.0).length().max(if leaving { 5.2 } else { 3.2 });
            let catch_up = (base + (gap.length() - 0.4) * 0.65).clamp(2.4, 7.4);
            return (dir.normalize_or(lead_fwd), catch_up);
        }

        let sea_way = open_sea_way(world, self.swim.at, home, player);
        let station = open_sea_target(world, self.swim.at, home, player);
        let to_station = (station - self.swim.at).with_y(0.0);
        let dist_player = (self.swim.at - player).with_y(0.0).length();

        if leaving {
            let mut dir = if to_station.length() > 10.0 {
                to_station.normalize_or(sea_way)
            } else {
                sea_way
            };
            dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.5) * 0.45;
            return (dir.normalize_or(sea_way), 5.6);
        }

        if dist_player < 168.0 {
            let dir = (sea_way + deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.5) * 0.4)
                .normalize_or(sea_way);
            return (dir, 6.6);
        }
        let out = (self.swim.at - station).with_y(0.0);
        if out.length() > 26.0 {
            return ((-out).normalize_or(sea_way), 5.2);
        }
        let tangent = Vec3::new(-out.z, 0.0, out.x).normalize_or(Vec3::X) * self.orbit_way;
        let dir = tangent - out.normalize_or_zero() * ((out.length() - 12.0) * 0.10).clamp(-1.2, 1.2);
        (dir.normalize_or(sea_way), 3.4)
    }

    fn step_leap(&mut self, world: &impl World, dt: f32, events: &mut Vec<Event>) {
        // True parabolic ballistic arc under gravity `g = 9.81 m/s^2`.
        self.swim.vel.y -= 9.81 * dt;
        let max_v = Kind::Dolphin.top_speed() * 0.96;
        if self.swim.vel.length() > max_v {
            self.swim.vel = self.swim.vel.normalize_or(Vec3::Z) * max_v;
        }
        let mut next = self.swim.at + self.swim.vel * dt;
        let col = Column::sample(world, next.x, next.z);
        if let Some(g) = col.ground {
            if next.y < g + 0.15 {
                next.y = g + 0.15;
            }
        }
        let max_step = Kind::Dolphin.top_speed() * dt * 0.992;
        if next.distance(self.swim.at) > max_step {
            next = self.swim.at + (next - self.swim.at).normalize_or_zero() * max_step;
        }
        let was = self.swim.at.y;
        self.swim.at = next;

        let horiz = self.swim.vel.with_y(0.0).length().max(0.5);
        let path_pitch = self.swim.vel.y.atan2(horiz).clamp(-1.15, 1.15);
        self.swim.pitch += (path_pitch - self.swim.pitch) * smooth_rate(9.0, dt);
        self.swim.roll *= (-4.0 * dt).exp();
        self.swim.phase = (self.swim.phase + 1.6 * TAU * dt).rem_euclid(TAU);
        self.swim.amp += (0.35 - self.swim.amp) * smooth_rate(4.0, dt);
        self.swim.update_spine(dt);

        let hit_ground = col.ground.is_some_and(|g| self.swim.at.y <= g + 0.16);
        match col.water {
            Some(w) => {
                self.under = self.swim.at.y < w;
                let apex_arch = (1.0 - (self.swim.vel.y.abs() / 5.0)).clamp(-0.4, 1.0);
                self.update_parts(apex_arch, dt);
                if self.swim.vel.y < 0.0 && was > w && self.swim.at.y <= w {
                    events.push(Event::Splash {
                        at: Vec3::new(self.swim.at.x, w, self.swim.at.z),
                        strength: 0.92,
                    });
                }
                // It goes on down the way it came in; the water has it only from there.
                if self.swim.vel.y < 0.0 && (self.swim.at.y <= w - 0.45 || hit_ground) {
                    self.mood = DolphinMood::Cruise;
                    self.under = self.swim.at.y < w;
                }
            }
            None => {
                self.under = false;
                self.update_parts(0.0, dt);
                if self.swim.vel.y < 0.0 {
                    self.mood = DolphinMood::Cruise;
                }
            }
        }
    }

    fn patrol_aim(&mut self, world: &impl World, home: Vec3, dt: f32) -> (Vec3, f32) {
        if let Some(c) = self.company {
            let lead_rot = Quat::from_rotation_y(c.leader_yaw);
            let slot_world = c.leader_at + lead_rot * self.formation_offset();
            let gap = (slot_world - self.swim.at).with_y(0.0);
            let lead_fwd = c.leader_vel.with_y(0.0).normalize_or(Vec3::new(c.leader_yaw.sin(), 0.0, c.leader_yaw.cos()));
            let mut dir = lead_fwd + gap * 0.30;
            if Column::sample(world, self.swim.at.x, self.swim.at.z).depth() < 2.2 {
                dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.5) * 2.0;
            }
            let base = c.leader_vel.with_y(0.0).length().max(3.4);
            let catch_up = (base + (gap.length() - 0.4) * 0.62).clamp(2.4, 7.4);
            return (dir.normalize_or(lead_fwd), catch_up);
        }

        self.orbit_timer -= dt;
        if self.orbit_timer <= 0.0 {
            self.orbit_timer = self.rng.range(20.0, 44.0);
            self.orbit_off = Vec3::new(self.rng.range(-16.0, 16.0), 0.0, self.rng.range(-16.0, 16.0));
            self.orbit_radius = self.rng.range(22.0, 44.0);
            self.orbit_way = if self.rng.next_f32() < 0.6 { 1.0 } else { -1.0 };
        }
        let center = home + self.orbit_off;
        let out = (self.swim.at - center).with_y(0.0);
        let tangent = Vec3::new(-out.z, 0.0, out.x).normalize_or(Vec3::X) * self.orbit_way;
        let mut dir = tangent - out.normalize_or_zero() * ((out.length() - self.orbit_radius) * 0.08).clamp(-1.4, 1.4);
        if Column::sample(world, self.swim.at.x, self.swim.at.z).depth() < 2.6 {
            dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.0) * 2.2;
        }
        (dir.normalize_or(Vec3::X), 4.1)
    }

    fn boat_aim(&self, world: &impl World, seen: &Seen) -> (Vec3, f32) {
        if let Some(c) = self.company {
            let lead_rot = Quat::from_rotation_y(c.leader_yaw);
            let target = c.leader_at + lead_rot * self.formation_offset();
            let gap = (target - self.swim.at).with_y(0.0);
            let lead_dir = Vec3::new(c.leader_yaw.sin(), 0.0, c.leader_yaw.cos());
            let mut dir = lead_dir + gap * 0.35;
            if Column::sample(world, self.swim.at.x, self.swim.at.z).depth() < 2.0 {
                dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.0) * 1.8;
            }
            let base = c.leader_vel.with_y(0.0).length().max(2.6);
            return (dir.normalize_or(lead_dir), (base + gap.length() * 0.55).clamp(2.2, 7.4));
        }

        let boat_v = seen.speed.with_y(0.0);
        let boat_spd = boat_v.length();
        let boat_fwd = if boat_spd > 0.25 {
            boat_v / boat_spd
        } else {
            self.swim.forward()
        };
        let beam = Vec3::new(-boat_fwd.z, 0.0, boat_fwd.x);
        let side = if (self.swim.at - seen.player).dot(beam) >= 0.0 { 1.0 } else { -1.0 };
        let flank = seen.player + beam * (side * 7.5) + boat_fwd * 2.0;
        let gap = (flank - self.swim.at).with_y(0.0);
        let mut dir = boat_fwd + gap * 0.25;
        if Column::sample(world, self.swim.at.x, self.swim.at.z).depth() < 2.2 {
            dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.5) * 2.0;
        }
        let spd = (boat_spd.max(2.6) + (gap.length() - 1.0) * 0.38).clamp(2.2, 5.8);
        (dir.normalize_or(boat_fwd), spd)
    }

    fn update_parts(&mut self, target_arch: f32, dt: f32) {
        self.arch += (target_arch - self.arch) * smooth_rate(5.0, dt);
        let fluke = (self.swim.phase - 2.35).sin() * 0.62 * self.swim.amp;
        let bank_steer = (self.swim.yaw_rate * 0.32).clamp(-0.5, 0.5);
        let lateral = (self.swim.yaw_rate * 0.42).clamp(-0.65, 0.65);
        self.parts[0] += (fluke - self.parts[0]) * smooth_rate(9.0, dt);
        self.parts[1] += ((-0.15 - bank_steer) - self.parts[1]) * smooth_rate(6.0, dt);
        self.parts[2] += ((-0.15 + bank_steer) - self.parts[2]) * smooth_rate(6.0, dt);
        self.parts[3] += (lateral - self.parts[3]) * smooth_rate(6.0, dt);
        self.parts[4] = self.blowhole.clamp(0.0, 1.0);
        self.parts[5] = self.arch.clamp(-1.0, 1.0);
    }

    fn pose(&self) -> Pose {
        Pose {
            at: self.swim.at,
            turn: body_turn(self.swim.yaw, self.swim.pitch, self.swim.roll),
            bend: self.swim.bend,
            parts: self.parts,
            glow: 0.0,
            under: self.under,
            visible: self.visible,
        }
    }

    fn shift(&mut self, by: Vec3) {
        self.swim.at += by;
        if let Some(c) = &mut self.company {
            c.leader_at += by;
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Mermaid
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum MermaidMood {
    Hidden,
    Arrive,
    Sing,
    Watch,
    Approach,
    Dive,
    Leave,
}

#[derive(Clone, Debug)]
struct Mermaid {
    seed: u64,
    mood: MermaidMood,
    swim: Swimmer,
    retreat_to: Vec3,
    orbit_way: f32,
    singing: bool,
    song_phase: f32,
    visit_song_time: f32,
    calm_dark_time: f32,
    calm_visits: u32,
    credited_evening: Option<u32>,
    current_evening: Option<u32>,
    dive_timer: f32,
    head_yaw: f32,
    visible: bool,
    under: bool,
    parts: [f32; 6],
    rng: Rng,
}

impl Mermaid {
    fn new(home: Vec3, seed: u64) -> Self {
        let mut rng = Rng::new(seed, 0x4E24_A1D0_0000_7777);
        let yaw = rng.range(0.0, TAU);
        let phase = rng.range(0.0, TAU);
        let orbit_way = if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
        Self {
            seed,
            mood: MermaidMood::Hidden,
            swim: Swimmer::new(home, yaw, phase),
            retreat_to: home,
            orbit_way,
            singing: false,
            song_phase: rng.range(0.0, TAU),
            visit_song_time: 0.0,
            calm_dark_time: 0.0,
            calm_visits: 0,
            credited_evening: None,
            current_evening: None,
            dive_timer: 0.0,
            head_yaw: 0.0,
            visible: false,
            under: true,
            parts: [0.0; 6],
            rng,
        }
    }

    fn settle(&mut self, world: &impl World, home: Vec3, seen: &Seen) {
        let in_hours = seen.hour >= 18.5 || seen.hour < 5.0;
        let eve = evening_day_for(seen.day, seen.hour);
        let wants_visit = in_hours && mermaid_comes(self.seed, eve);
        let here = Column::sample(world, self.swim.at.x, self.swim.at.z);

        if wants_visit {
            if here.has_water(1.0) {
                let w = here.water.unwrap_or(self.swim.at.y);
                let g = here.ground.unwrap_or(w - 30.0);
                if self.swim.at.y >= g && self.swim.at.y <= w {
                    self.visible = true;
                    self.under = self.swim.at.y < w - 0.28;
                    self.mood = if seen.player.distance(self.swim.at) > 40.0 {
                        MermaidMood::Sing
                    } else {
                        MermaidMood::Watch
                    };
                    return;
                }
            }
            let away = (home - seen.player).with_y(0.0).normalize_or(Vec3::new(0.0, 0.0, -1.0));
            let desired = if home.distance(seen.player) < 44.0 {
                seen.player + away * 50.0
            } else {
                home
            };
            if let Some((spot, col)) = find_water_spot(world, desired, 1.8)
                .or_else(|| find_water_spot(world, home, 1.5))
                .or_else(|| find_water_spot(world, home, 0.4))
            {
                let w = col.water.unwrap_or(0.0);
                let y = col.clamp_submerged(w - 0.14, 0.3, 0.10).unwrap_or(w);
                self.swim.at = Vec3::new(spot.x, y, spot.z);
                self.retreat_to = self.swim.at;
                self.visible = true;
                self.under = self.swim.at.y < w - 0.28;
                self.mood = if seen.player.distance(self.swim.at) > 40.0 {
                    MermaidMood::Sing
                } else {
                    MermaidMood::Watch
                };
            } else {
                if let Some(g) = here.ground {
                    self.swim.at.y = self.swim.at.y.max(g);
                }
                self.visible = false;
                self.under = false;
                self.mood = MermaidMood::Hidden;
            }
            return;
        }

        // Not visiting right now: begin hidden out in the open sea (> 150 m or deep), under water.
        if here.has_water(1.5) {
            let w = here.water.unwrap_or(self.swim.at.y);
            let g = here.ground.unwrap_or(w - 30.0);
            let sub = self.swim.at.y < w - 0.28;
            if self.swim.at.y >= g
                && self.swim.at.y <= w
                && can_be_hidden_at(world, self.swim.at, sub, seen.player)
            {
                self.visible = false;
                self.under = true;
                self.mood = MermaidMood::Hidden;
                return;
            }
        }

        if let Some((spot, yaw)) = find_open_sea_spot(world, home, seen.player) {
            self.swim.at = spot;
            self.swim.yaw = yaw;
            self.retreat_to = spot;
            self.visible = false;
            self.under = true;
            self.mood = MermaidMood::Hidden;
        } else if let Some((spot, col)) = find_water_spot(world, home, 1.8)
            .or_else(|| find_water_spot(world, home, 0.4))
        {
            let w = col.water.unwrap_or(0.0);
            let deep_goal = (col.depth() - 0.8).clamp(1.2, 18.5);
            let y = col.clamp_submerged(w - deep_goal, 0.3, 0.3).unwrap_or(w);
            self.swim.at = Vec3::new(spot.x, y, spot.z);
            self.retreat_to = self.swim.at;
            self.under = self.swim.at.y < w - 0.28;
            self.visible = !can_be_hidden_at(world, self.swim.at, self.under, seen.player);
            self.mood = if self.visible {
                MermaidMood::Watch
            } else {
                MermaidMood::Hidden
            };
        } else {
            if let Some(g) = here.ground {
                self.swim.at.y = self.swim.at.y.max(g);
            }
            self.visible = false;
            self.under = false;
            self.mood = MermaidMood::Hidden;
        }
    }

    /// How far she has come to trust you, 0 to 8, and the last evening that counted: to be kept between two games.
    fn trust(&self) -> (u32, Option<u32>) {
        (self.calm_visits, self.credited_evening)
    }

    /// Give her back what `trust` said.
    fn remember(&mut self, (visits, evening): (u32, Option<u32>)) {
        self.calm_visits = visits.min(8);
        self.credited_evening = evening;
    }

    /// Closest distance she will swim to when you sit still with the light out (`>= 6.0 m`).
    fn trusted_approach_dist(&self) -> f32 {
        match self.calm_visits {
            0 => 25.0,
            1 => 21.0,
            2 => 16.5,
            3 => 12.5,
            4 => 9.5,
            5 => 7.7,
            6 => 6.7,
            _ => 6.35,
        }
    }

    fn stop_song_if_needed(&mut self, water_y: f32, events: &mut Vec<Event>) {
        if self.singing {
            self.singing = false;
            events.push(Event::SongStop {
                at: Vec3::new(self.swim.at.x, water_y, self.swim.at.z),
            });
        }
    }

    fn pick_retreat(&mut self, world: &impl World, home: Vec3, seen: &Seen) {
        let away = (self.swim.at - seen.player).with_y(0.0).normalize_or(Vec3::new(0.0, 0.0, -1.0));
        let base_ang = away.x.atan2(away.z);
        for _ in 0..8 {
            let ang = base_ang + self.rng.signed() * 0.85;
            let dist = self.rng.range(50.0, 66.0);
            let cand = seen.player + Vec3::new(ang.sin() * dist, 0.0, ang.cos() * dist);
            let col = Column::sample(world, cand.x, cand.z);
            if col.has_water(2.0) {
                self.retreat_to = Vec3::new(cand.x, col.water.unwrap_or(0.0) - 2.2, cand.z);
                return;
            }
        }
        let fallback = home + away * 30.0;
        if let Some((spot, col)) = find_water_spot(world, fallback, 1.8) {
            self.retreat_to = Vec3::new(spot.x, col.water.unwrap_or(0.0) - 2.0, spot.z);
        } else {
            self.retreat_to = self.swim.at + away * 45.0;
        }
    }

    fn open_sea_aim(&self, world: &impl World, home: Vec3, player: Vec3, leaving: bool) -> (Vec3, f32) {
        let sea_way = open_sea_way(world, self.swim.at, home, player);
        let station = open_sea_target(world, self.swim.at, home, player);
        let to_station = (station - self.swim.at).with_y(0.0);
        let dist_player = (self.swim.at - player).with_y(0.0).length();

        if leaving {
            let mut dir = if to_station.length() > 10.0 {
                to_station.normalize_or(sea_way)
            } else {
                sea_way
            };
            dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.5) * 0.45;
            return (dir.normalize_or(sea_way), 4.9);
        }

        if dist_player < 168.0 {
            let dir = (sea_way + deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.5) * 0.4)
                .normalize_or(sea_way);
            return (dir, 5.2);
        }
        let out = (self.swim.at - station).with_y(0.0);
        if out.length() > 26.0 {
            return ((-out).normalize_or(sea_way), 4.2);
        }
        let tangent = Vec3::new(-out.z, 0.0, out.x).normalize_or(Vec3::X) * self.orbit_way;
        let dir = tangent - out.normalize_or_zero() * ((out.length() - 12.0) * 0.10).clamp(-1.2, 1.2);
        (dir.normalize_or(sea_way), 2.4)
    }

    fn step(
        &mut self,
        world: &impl World,
        home: Vec3,
        seen: &Seen,
        dt: f32,
        events: &mut Vec<Event>,
    ) {
        let in_hours = seen.hour >= 18.5 || seen.hour < 5.0;
        let eve = evening_day_for(seen.day, seen.hour);
        let col = Column::sample(world, self.swim.at.x, self.swim.at.z);
        let has_sea = col.water.is_some();
        let w = col.water.unwrap_or(self.swim.at.y);
        let visits_tonight = has_sea && in_hours && mermaid_comes(self.seed, eve);

        if self.current_evening != Some(eve) && visits_tonight {
            self.current_evening = Some(eve);
            self.visit_song_time = 0.0;
            self.calm_dark_time = 0.0;
        }

        if !has_sea {
            self.stop_song_if_needed(w, events);
            self.mood = MermaidMood::Hidden;
            self.visible = false;
            self.under = false;
            self.update_parts(seen, false, dt);
            return;
        }

        // Hidden out in the open sea (> 150 m or deep), under water.
        if !self.visible {
            self.stop_song_if_needed(w, events);
            if visits_tonight && can_be_hidden_at(world, self.swim.at, self.under, seen.player) {
                self.visible = true;
                self.mood = MermaidMood::Arrive;
            } else {
                self.mood = MermaidMood::Hidden;
                let (aim, spd) = self.open_sea_aim(world, home, seen.player, visits_tonight);
                let deep_goal = (col.depth() - 1.2).clamp(1.6, 18.5);
                let surf_pad = (w - self.swim.at.y).clamp(0.35, 0.50);
                let ok = self.swim.swim_step(
                    world,
                    aim,
                    spd,
                    w - deep_goal,
                    1.5,
                    2.2,
                    Kind::Mermaid.top_speed(),
                    0.35,
                    surf_pad,
                    0.45,
                    0.65,
                    0.45,
                    0.0,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = ok && self.swim.at.y < w_now - 0.28;
                if ok
                    && visits_tonight
                    && can_be_hidden_at(world, self.swim.at, self.under, seen.player)
                {
                    self.visible = true;
                    self.mood = MermaidMood::Arrive;
                }
                self.update_parts(seen, false, dt);
                return;
            }
        }

        // Visit ended: stop singing, slip under water, and swim towards the open sea until far or deep.
        if !visits_tonight {
            self.stop_song_if_needed(w, events);
            self.mood = MermaidMood::Leave;
            let (aim, spd) = self.open_sea_aim(world, home, seen.player, true);
            let deep_goal = (col.depth() - 1.2).clamp(1.8, 18.5);
            let surf_pad = (w - self.swim.at.y).clamp(0.06, 0.45);
            self.swim.swim_step(
                world,
                aim,
                spd,
                w - deep_goal,
                1.8,
                2.8,
                Kind::Mermaid.top_speed(),
                0.35,
                surf_pad,
                0.45,
                0.90,
                0.50,
                0.0,
                dt,
            );
            let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                .water
                .unwrap_or(w);
            self.under = self.swim.at.y < w_now - 0.28;
            if can_be_hidden_at(world, self.swim.at, self.under, seen.player) {
                self.visible = false;
                self.mood = MermaidMood::Hidden;
            }
            self.update_parts(seen, false, dt);
            return;
        }

        if matches!(self.mood, MermaidMood::Hidden | MermaidMood::Leave) {
            self.mood = MermaidMood::Arrive;
        }

        let dist = seen.player.distance(self.swim.at);

        // Arriving from the open sea towards her offshore singing station, under water.
        if self.mood == MermaidMood::Arrive {
            let sea_dir = open_sea_way(world, self.swim.at, home, seen.player);
            let station = if (home - seen.player).with_y(0.0).length() >= 46.0 {
                home
            } else {
                seen.player + sea_dir * 50.0
            };
            let to_station = (station - self.swim.at).with_y(0.0);
            let near_home = (self.swim.at - home).with_y(0.0).length() < 24.0;
            if dist < 20.0 {
                self.pick_retreat(world, home, seen);
                self.mood = MermaidMood::Dive;
                self.dive_timer = self.rng.range(8.0, 13.0);
            } else if to_station.length() < 7.0
                || (dist <= 56.0 && dist > 24.0 && col.depth() >= 1.2 && near_home)
            {
                self.mood = if dist > 40.0 {
                    MermaidMood::Sing
                } else {
                    MermaidMood::Watch
                };
            } else {
                let mut dir = to_station.normalize_or(self.swim.forward());
                if col.depth() < 2.2 {
                    dir += deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.5) * 2.0;
                }
                let want_y = w - (col.depth() * 0.45).clamp(1.5, 4.0);
                let surf_pad = (w - self.swim.at.y).clamp(0.30, 0.45);
                self.swim.swim_step(
                    world,
                    dir.normalize_or(self.swim.forward()),
                    4.9,
                    want_y,
                    1.8,
                    2.6,
                    Kind::Mermaid.top_speed(),
                    0.30,
                    surf_pad,
                    0.42,
                    0.90,
                    0.50,
                    0.0,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.28;
                self.update_parts(seen, false, dt);
                return;
            }
        }

        let still_dark = seen.speed.length() < 0.30 && !seen.light_on;
        if still_dark {
            self.calm_dark_time += dt;
            if self.calm_dark_time >= 7.0 && self.credited_evening != Some(eve) {
                self.credited_evening = Some(eve);
                self.calm_visits = (self.calm_visits + 1).min(8);
            }
        } else {
            self.calm_dark_time = (self.calm_dark_time - dt * 2.5).max(0.0);
        }

        let target_near = self.trusted_approach_dist().max(6.2);
        // Closer than 20 m she dives and slaps the water, unless multi-visit stillness in the dark
        // has earned a closer approach (never closer than 6 m).
        let dive_limit = if still_dark
            && self.calm_visits > 0
            && matches!(self.mood, MermaidMood::Approach | MermaidMood::Watch)
        {
            (target_near - 1.6).max(6.0)
        } else {
            20.0
        };

        // Check flee dive first (`< 20 m`, or `< dive_limit`, or sudden light/movement inside 20 m).
        if self.mood != MermaidMood::Dive && (dist < dive_limit || (dist < 20.0 && !still_dark)) {
            self.stop_song_if_needed(w, events);
            if !self.under {
                events.push(Event::Splash {
                    at: Vec3::new(self.swim.at.x, w, self.swim.at.z),
                    strength: 0.88,
                });
            }
            self.pick_retreat(world, home, seen);
            self.mood = MermaidMood::Dive;
            self.dive_timer = self.rng.range(8.0, 13.0);
        }

        // Within 40 m the song always stops immediately.
        if dist <= 40.0 {
            self.stop_song_if_needed(w, events);
            if self.mood == MermaidMood::Sing {
                self.mood = MermaidMood::Watch;
            }
        }

        match self.mood {
            MermaidMood::Dive => {
                self.dive_timer -= dt;
                let gap = (self.retreat_to - self.swim.at).with_y(0.0);
                let offshore = deeper_water_way(world, self.swim.at.x, self.swim.at.z, 4.0);
                let way = (gap.normalize_or(self.swim.forward()) + offshore * 0.5).normalize_or(Vec3::X);
                let dive_depth = (col.depth() * 0.7).clamp(1.2, 3.8);
                let surf_pad = (w - self.swim.at.y).clamp(0.07, 0.35);
                self.swim.swim_step(
                    world,
                    way,
                    4.6,
                    w - dive_depth,
                    2.1,
                    3.6,
                    Kind::Mermaid.top_speed(),
                    0.32,
                    surf_pad,
                    0.45,
                    1.0,
                    0.55,
                    0.0,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.28;
                if self.dive_timer <= 0.0 && dist > 44.0 {
                    self.mood = MermaidMood::Sing;
                } else if self.dive_timer <= 0.0 && dist > 25.0 {
                    self.mood = MermaidMood::Watch;
                }
                self.update_parts(seen, false, dt);
            }
            MermaidMood::Sing => {
                let to_p = (seen.player - self.swim.at).with_y(0.0);
                let face_p = to_p.normalize_or(self.swim.forward());
                // Hold out beyond 44 m while singing so her first song comes from afar.
                let (aim, spd) = if dist < 44.0 {
                    ((-face_p + deeper_water_way(world, self.swim.at.x, self.swim.at.z, 3.5) * 0.6)
                        .normalize_or(-face_p), 1.1)
                } else {
                    (face_p, 0.22)
                };
                self.swim.swim_step(
                    world,
                    aim,
                    spd,
                    w - 0.10,
                    1.6,
                    2.2,
                    Kind::Mermaid.top_speed(),
                    0.28,
                    0.07,
                    0.40,
                    0.55,
                    0.50,
                    0.65,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.28;
                let dist_now = seen.player.distance(self.swim.at);
                if !self.singing && !self.under && dist_now > 40.0 {
                    self.singing = true;
                    events.push(Event::SongStart {
                        at: Vec3::new(self.swim.at.x, w_now, self.swim.at.z),
                    });
                } else if dist_now <= 40.0 {
                    self.stop_song_if_needed(w_now, events);
                }
                if self.singing {
                    self.visit_song_time += dt;
                }

                // After singing from afar, if you sit still with the light out, she glides nearer.
                let min_song = if self.calm_visits <= 1 { 16.0 } else { 7.5 };
                if still_dark && self.visit_song_time >= min_song && self.calm_dark_time >= 6.0 {
                    self.mood = MermaidMood::Approach;
                }
                self.update_parts(seen, !self.under, dt);
            }
            MermaidMood::Watch => {
                // Only her head between the waves, turned to you.
                let to_p = (seen.player - self.swim.at).with_y(0.0);
                let face_p = to_p.normalize_or(self.swim.forward());
                self.swim.swim_step(
                    world,
                    face_p,
                    0.18,
                    w - 0.14,
                    2.0,
                    2.5,
                    Kind::Mermaid.top_speed(),
                    0.28,
                    0.09,
                    0.40,
                    0.55,
                    0.50,
                    0.75,
                    dt,
                );
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                self.under = self.swim.at.y < w_now - 0.28;

                if still_dark && self.calm_dark_time >= 3.5 {
                    self.mood = MermaidMood::Approach;
                } else if dist > 47.0 {
                    self.mood = MermaidMood::Sing;
                }
                self.update_parts(seen, !self.under, dt);
            }
            MermaidMood::Approach => {
                if !still_dark {
                    self.mood = MermaidMood::Watch;
                }
                let to_p = (seen.player - self.swim.at).with_y(0.0);
                let horiz_d = to_p.length();
                let face_p = to_p.normalize_or(self.swim.forward());
                // Rock may rise steeply out of deep water: her tail needs room under her.
                let ahead = self.swim.at + face_p * 1.6;
                let shallow = col.depth().min(Column::sample(world, ahead.x, ahead.z).depth()) < 1.0;

                // Never approach closer than `target_near` (always >= 6.35 m, hard floor > 6 m).
                let (aim, spd) = if horiz_d > target_near + 0.20 && !shallow {
                    let s = ((horiz_d - target_near) * 0.28).min(1.75);
                    (face_p, s)
                } else if horiz_d < (target_near - 0.25).max(6.30) || shallow {
                    let back = (-face_p + deeper_water_way(world, self.swim.at.x, self.swim.at.z, 2.5))
                        .normalize_or(-face_p);
                    (back, 0.75)
                } else {
                    (face_p, 0.0)
                };

                if dist <= 40.0 {
                    self.stop_song_if_needed(w, events);
                }

                let prev_at = self.swim.at;
                self.swim.swim_step(
                    world,
                    aim,
                    spd,
                    w - 0.13,
                    1.9,
                    2.8,
                    Kind::Mermaid.top_speed(),
                    0.26,
                    0.08,
                    0.38,
                    0.60,
                    0.50,
                    0.65,
                    dt,
                );
                // Prevent turning inertia from ever carrying her inside 6.15 m of the listener.
                if self.swim.at.distance(seen.player) < 6.15 && prev_at.distance(seen.player) >= 6.15 {
                    let y_safe = Column::sample(world, prev_at.x, prev_at.z)
                        .clamp_submerged(self.swim.at.y, 0.26, 0.08)
                        .unwrap_or(prev_at.y);
                    self.swim.at = Vec3::new(prev_at.x, y_safe, prev_at.z);
                    self.swim.vel = Vec3::ZERO;
                    self.swim.speed = 0.0;
                }
                let w_now = Column::sample(world, self.swim.at.x, self.swim.at.z)
                    .water
                    .unwrap_or(w);
                if seen.player.distance(self.swim.at) <= 40.0 {
                    self.stop_song_if_needed(w_now, events);
                }
                self.under = self.swim.at.y < w_now - 0.28;
                self.update_parts(seen, !self.under, dt);
            }
            MermaidMood::Hidden | MermaidMood::Arrive | MermaidMood::Leave => {}
        }
    }

    fn update_parts(&mut self, seen: &Seen, surface_watch: bool, dt: f32) {
        self.song_phase = (self.song_phase + 0.42 * TAU * dt).rem_euclid(TAU);

        // Tail beats up and down like a dolphin's.
        let fluke = (self.swim.phase - 2.30).sin() * 0.64 * self.swim.amp;
        let arm_l = if surface_watch {
            0.30 + 0.18 * self.song_phase.sin()
        } else {
            -0.35
        };
        let arm_r = if surface_watch {
            0.30 + 0.18 * (self.song_phase + 1.2).sin()
        } else {
            -0.35
        };
        let lateral = (self.swim.yaw_rate * 0.38).clamp(-0.6, 0.6);

        let to_p = (seen.player - self.swim.at).with_y(0.0).normalize_or(self.swim.forward());
        let fwd = self.swim.forward();
        let look_err = fwd.cross(to_p).y.atan2(fwd.dot(to_p));
        let want_head = if surface_watch { look_err.clamp(-0.95, 0.95) } else { 0.0 };
        self.head_yaw += (want_head - self.head_yaw) * smooth_rate(4.0, dt);

        let want_song = if self.singing {
            0.55 + 0.45 * self.song_phase.sin()
        } else {
            0.0
        };

        self.parts[0] += (fluke - self.parts[0]) * smooth_rate(9.0, dt);
        self.parts[1] += (arm_l - self.parts[1]) * smooth_rate(4.5, dt);
        self.parts[2] += (arm_r - self.parts[2]) * smooth_rate(4.5, dt);
        self.parts[3] += (lateral - self.parts[3]) * smooth_rate(6.0, dt);
        self.parts[4] = self.head_yaw;
        self.parts[5] += (want_song - self.parts[5]) * smooth_rate(5.0, dt);
    }

    fn pose(&self) -> Pose {
        Pose {
            at: self.swim.at,
            turn: body_turn(self.swim.yaw, self.swim.pitch, self.swim.roll),
            bend: self.swim.bend,
            parts: self.parts,
            glow: 0.0,
            under: self.under,
            visible: self.visible,
        }
    }

    fn shift(&mut self, by: Vec3) {
        self.swim.at += by;
        self.retreat_to += by;
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Simple made-up world: a sloping beach (`z > 0` landward, `z < 0` seaward),
    /// one flat-topped rock on the foreshore near `(0, 0.55, -3)`, a sea stack
    /// obstacle offshore, and water that rises and falls with tide.
    #[derive(Clone, Copy)]
    struct BayWorld {
        sea_level: f32,
        offset: Vec3,
    }

    impl BayWorld {
        fn at_tide(low_tide: f32) -> Self {
            // High tide (`0.0`) -> +0.80 m (submerges rock at 0.55 m);
            // Low tide (`1.0`)  -> -0.60 m (exposes rock 1.15 m above sea).
            Self {
                sea_level: 0.80 - 1.40 * low_tide,
                offset: Vec3::ZERO,
            }
        }

        fn shifted(self, by: Vec3) -> Self {
            Self {
                sea_level: self.sea_level + by.y,
                offset: self.offset + by,
            }
        }

        fn local_ground(lx: f32, lz: f32) -> f32 {
            let beach = lz * 0.12;
            // Flat rock centred at (0.0, -3.0): flat top radius 2.6 m at y = 0.55 m,
            // smooth sloped sides over 1.8 m down to the beach.
            let dx = lx;
            let dz = lz + 3.0;
            let r = (dx * dx + dz * dz).sqrt();
            let rock = if r <= 2.6 {
                0.55
            } else if r <= 4.4 {
                let t = (r - 2.6) / 1.8;
                0.55 * (1.0 - t) + beach * t
            } else {
                beach
            };
            beach.max(rock)
        }
    }

    impl World for BayWorld {
        fn ground(&self, x: f32, z: f32) -> Option<f32> {
            let lx = x - self.offset.x;
            let lz = z - self.offset.z;
            Some(Self::local_ground(lx, lz) + self.offset.y)
        }

        fn water(&self, x: f32, z: f32) -> Option<f32> {
            let g = self.ground(x, z)?;
            if self.sea_level >= g {
                Some(self.sea_level)
            } else {
                None
            }
        }

        fn gap(&self, p: Vec3) -> f32 {
            let g = self.ground(p.x, p.z).unwrap_or(-50.0);
            let floor_gap = p.y - g;
            // One offshore boulder at local (10, -2, -26), radius 1.8 m.
            let boulder = self.offset + Vec3::new(10.0, -2.0, -26.0);
            floor_gap.min(p.distance(boulder) - 1.8)
        }
    }

    fn assert_pose_finite(pose: &Pose) {
        assert!(pose.at.is_finite(), "non-finite position: {:?}", pose.at);
        assert!(pose.turn.is_finite(), "non-finite rotation: {:?}", pose.turn);
        assert!(pose.glow.is_finite(), "non-finite glow: {}", pose.glow);
        for b in pose.bend {
            assert!(b.is_finite(), "non-finite bend: {:?}", pose.bend);
        }
        for p in pose.parts {
            assert!(p.is_finite(), "non-finite parts: {:?}", pose.parts);
        }
    }

    fn is_dolphin_leaping(a: &Animal) -> bool {
        matches!(&a.body, Body::Dolphin(d) if d.mood == DolphinMood::Leap)
    }

    fn is_seal_on_land(a: &Animal) -> bool {
        matches!(&a.body, Body::Seal(s) if s.on_land)
    }

    fn find_visiting_day(kind: Kind, seed: u64) -> u32 {
        (0..500)
            .find(|&d| match kind {
                Kind::Dolphin => dolphin_comes(seed, d),
                Kind::Mermaid => mermaid_comes(seed, d),
                _ => true,
            })
            .unwrap_or(0)
    }

    #[test]
    fn bounds_water_ground_and_top_speed_over_ten_minutes() {
        for &dt in &[1.0 / 60.0_f32, 0.05_f32] {
            let steps = (600.0 / dt).round() as usize;
            let seed = 42;
            let dolphin_day = find_visiting_day(Kind::Dolphin, seed);
            let mermaid_day = find_visiting_day(Kind::Mermaid, seed);

            let cases = [
                (Kind::Jellyfish, Vec3::new(-6.0, -1.8, -32.0), 0, 22.0),
                (Kind::Seal, Vec3::new(0.0, 0.55, -3.0), 0, 14.0),
                (Kind::Dolphin, Vec3::new(4.0, -2.0, -40.0), dolphin_day, 18.2),
                (Kind::Mermaid, Vec3::new(-4.0, -1.5, -48.0), mermaid_day, 20.5),
            ];

            for (kind, home, day, base_hour) in cases {
                let mut animal = Animal::new(kind, home, seed);
                let mut prev = animal.pose().at;

                for step_idx in 0..steps {
                    let t = step_idx as f32 * dt;
                    // Rising and falling tide over ten minutes, and moving player.
                    let low_tide = 0.5 + 0.5 * (t * 0.025).cos();
                    let world = BayWorld::at_tide(low_tide);
                    let player_z = -8.0 - 18.0 * (t * 0.04).sin().abs();
                    let seen = Seen {
                        player: Vec3::new((t * 0.03).sin() * 12.0, world.sea_level, player_z),
                        speed: Vec3::new(0.4, 0.0, -0.3),
                        swimming: (step_idx / 400) % 2 == 1,
                        in_boat: kind == Kind::Dolphin && (step_idx / 600) % 2 == 0,
                        light_on: false,
                        hour: (base_hour + t / 3600.0).rem_euclid(24.0),
                        day,
                        low_tide,
                    };

                    let events = animal.step(&world, &seen, dt);
                    for ev in &events {
                        assert!(ev.at().is_finite());
                    }

                    let pose = animal.pose();
                    assert_pose_finite(&pose);

                    // 1. No jump greater than top_speed * dt (leaps included).
                    let jump = pose.at.distance(prev);
                    let limit = kind.top_speed() * dt + 1e-4;
                    assert!(
                        jump <= limit,
                        "{kind:?} jumped {jump:.5} m > {limit:.5} m at step {step_idx} (dt={dt})"
                    );
                    prev = pose.at;

                    // 2. Never in the ground.
                    let g = world.ground(pose.at.x, pose.at.z).unwrap();
                    assert!(
                        pose.at.y >= g - 1e-4,
                        "{kind:?} entered ground: y={} < ground={} at {:?}",
                        pose.at.y,
                        g,
                        pose.at
                    );

                    // 3. Never above water except in a leap or on land for the seal.
                    match world.water(pose.at.x, pose.at.z) {
                        Some(w) => {
                            if pose.at.y > w + 1e-4 {
                                let allowed = (kind == Kind::Dolphin && is_dolphin_leaping(&animal))
                                    || (kind == Kind::Seal && is_seal_on_land(&animal));
                                assert!(
                                    allowed,
                                    "{kind:?} above water (y={}, water={w}) without leap/land",
                                    pose.at.y
                                );
                            }
                        }
                        None => {
                            assert!(
                                kind == Kind::Seal && is_seal_on_land(&animal),
                                "{kind:?} stranded on dry land at {:?}",
                                pose.at
                            );
                        }
                    }
                }
            }
        }
    }

    /// A little at a time finds the same place as all at once, and no step asks for many heights.
    #[test]
    fn a_seal_looks_for_its_rock_a_little_at_a_time() {
        struct Counted(BayWorld, std::cell::Cell<usize>);
        impl World for Counted {
            fn ground(&self, x: f32, z: f32) -> Option<f32> {
                self.1.set(self.1.get() + 1);
                self.0.ground(x, z)
            }
            fn water(&self, x: f32, z: f32) -> Option<f32> {
                self.1.set(self.1.get() + 1);
                self.0.water(x, z)
            }
            fn gap(&self, p: Vec3) -> f32 {
                self.0.gap(p)
            }
        }
        // As it was written before: everything looked at everywhere.
        let before = |world: &Counted, home: Vec3| -> Option<Vec3> {
            let mut best: Option<(f32, Vec3)> = None;
            for r in ROCK_RINGS {
                let steps = if r == 0.0 { 1 } else { ROCK_ROUND };
                for i in 0..steps {
                    let a = (i as f32) * (TAU / steps as f32);
                    if let Some((score, rock, _)) = rock_at(world, home.x + a.cos() * r, home.z + a.sin() * r, r, None, &mut 0)
                        && best.is_none_or(|b| score > b.0)
                    {
                        best = Some((score, rock));
                    }
                }
            }
            best.map(|b| b.1)
        };
        let mut found = 0;
        for (tide, home) in [0.0, 0.3, 0.5, 0.7, 1.0].into_iter().flat_map(|t| [(0.0, -3.0), (6.0, 4.0), (-9.0, -12.0), (14.0, -8.0), (-20.0, 6.0)].map(|(x, z)| (t, Vec3::new(x, 0.55, z)))) {
            let world = Counted(BayWorld::at_tide(tide), Default::default());
            let (mut whole, mut parts) = (Seal::new(home, 7), Seal::new(home, 7));
            whole.refresh_rock(&world, home);
            let (mut most, mut steps) = (0, 1);
            loop {
                world.1.set(0);
                let done = parts.look_for_rock(&world, home, ROCK_ASKS);
                most = most.max(world.1.get());
                if done {
                    break;
                }
                steps += 1;
            }
            assert_eq!((whole.rock, whole.sea_entry), (parts.rock, parts.sea_entry));
            assert_eq!(whole.rock, before(&world, home), "tide {tide}, home {home}");
            found += whole.rock.is_some() as usize;
            // One place more than allowed, at the most: itself, how flat, how whole, and the sea all round.
            assert!(most <= ROCK_ASKS + 14 + 120, "{most} heights in one step");
            assert!((4..=235).contains(&steps), "{steps} steps");
        }
        assert!(found >= 5, "only {found} rocks: this proves little");
    }

    #[test]
    fn seal_lifts_head_at_25m_flees_at_12m_and_dives_when_swum_up_to() {
        let world = BayWorld::at_tide(1.0); // Low tide: flat rock at (0, 0.55, -3) is dry.
        let rock_home = Vec3::new(0.0, 0.55, -3.0);
        let mut seal = Animal::new(Kind::Seal, rock_home, 7);

        // Far away (35 m): resting on the rock, low head.
        let mut seen = Seen {
            player: Vec3::new(0.0, 3.8, 32.0),
            hour: 13.0,
            low_tide: 1.0,
            ..Seen::default()
        };
        for _ in 0..120 {
            seal.step(&world, &seen, 1.0 / 30.0);
        }
        let rest_pose = seal.pose();
        assert!(is_seal_on_land(&seal), "seal should rest on flat rock at low tide");
        assert!(rest_pose.parts[3] < 0.20, "head should be low when player is 35 m away");

        // Within 25 m (at 19 m): lifts head while staying on rock.
        seen.player = Vec3::new(0.0, 1.9, 16.0);
        for _ in 0..90 {
            seal.step(&world, &seen, 1.0 / 30.0);
        }
        let alert_pose = seal.pose();
        assert!(is_seal_on_land(&seal), "seal should still be on rock at 19 m");
        assert!(
            alert_pose.parts[3] > 0.40,
            "seal should lift head within 25 m (got {})",
            alert_pose.parts[3]
        );

        // Within 12 m (at 9 m): belly-shuffles off the rock into the sea with a splash.
        seen.player = Vec3::new(0.0, 0.7, 6.0);
        let mut splashed = false;
        for _ in 0..240 {
            for ev in seal.step(&world, &seen, 1.0 / 30.0) {
                if matches!(ev, Event::Splash { .. }) {
                    splashed = true;
                }
            }
        }
        assert!(splashed, "seal should splash when entering the sea");
        assert!(!is_seal_on_land(&seal), "seal should now be in the sea");

        // Let the seal settle into following at a safe distance with its head out.
        seen.player = Vec3::new(0.0, world.sea_level, -10.0);
        for _ in 0..360 {
            seal.step(&world, &seen, 1.0 / 30.0);
        }
        let follow_pose = seal.pose();
        let follow_dist = follow_pose.at.distance(seen.player);
        assert!(
            (13.0..30.0).contains(&follow_dist),
            "seal should follow at a respectful distance, got {follow_dist:.2} m"
        );
        assert!(!follow_pose.under, "seal should watch with its head out of the water");

        // Swim right up to the seal: it dives underwater and comes up elsewhere.
        let seal_spot = follow_pose.at;
        seen.swimming = true;
        seen.player = seal_spot + Vec3::new(2.0, 0.0, 2.0);
        seen.speed = Vec3::new(-1.0, 0.0, -1.0);
        let mut dove_under = false;
        for _ in 0..180 {
            seal.step(&world, &seen, 1.0 / 30.0);
            if seal.pose().under {
                dove_under = true;
            }
        }
        assert!(dove_under, "seal must dive when swum up to");
        assert!(
            seal.pose().at.distance(seal_spot) > 10.0,
            "seal should swim away underwater to come up elsewhere"
        );
    }

    #[test]
    fn mermaid_song_stops_at_40m_dives_at_20m_and_approaches_to_6m_over_visits() {
        let world = BayWorld::at_tide(0.3);
        let seed = 19;
        let visit_day = find_visiting_day(Kind::Mermaid, seed);
        let home = Vec3::new(0.0, -1.2, -55.0);
        let mut mermaid = Animal::new(Kind::Mermaid, home, seed);

        // Player at 55 m: mermaid starts singing.
        let mut seen = Seen {
            player: Vec3::new(0.0, world.sea_level, 0.0),
            speed: Vec3::new(0.8, 0.0, 0.0),
            light_on: true,
            hour: 20.5,
            day: visit_day,
            low_tide: 0.3,
            ..Seen::default()
        };
        let mut started = false;
        let mut stopped = false;
        for _ in 0..90 {
            for ev in mermaid.step(&world, &seen, 1.0 / 30.0) {
                if matches!(ev, Event::SongStart { .. }) {
                    started = true;
                }
                if matches!(ev, Event::SongStop { .. }) {
                    stopped = true;
                }
            }
        }
        assert!(started && !stopped, "mermaid should sing when player is > 40 m away");

        // Move within 40 m (to 32 m): song stops, head stays between waves turned to player.
        let m_pos = mermaid.pose().at;
        seen.player = m_pos + Vec3::new(0.0, 0.0, 32.0);
        for _ in 0..90 {
            for ev in mermaid.step(&world, &seen, 1.0 / 30.0) {
                if matches!(ev, Event::SongStop { .. }) {
                    stopped = true;
                }
            }
        }
        assert!(stopped, "song must stop within 40 m");
        assert!(!mermaid.pose().under, "only her head should be between the waves");
        let fwd = mermaid.pose().turn * Vec3::Z;
        let to_player = (seen.player - mermaid.pose().at).with_y(0.0).normalize();
        assert!(fwd.with_y(0.0).normalize().dot(to_player) > 0.7, "mermaid should turn to player");

        // Closer than 20 m (at 15 m): dives and her tail strikes the water.
        let m_pos = mermaid.pose().at;
        seen.player = m_pos + Vec3::new(0.0, 0.0, 15.0);
        let mut tail_splash = false;
        for _ in 0..90 {
            for ev in mermaid.step(&world, &seen, 1.0 / 30.0) {
                if matches!(ev, Event::Splash { .. }) {
                    tail_splash = true;
                }
            }
        }
        assert!(tail_splash, "tail should strike the water with a splash below 20 m");
        assert!(mermaid.pose().under, "mermaid should dive underwater below 20 m");

        // Multi-visit trust: sitting still with the light out over 6 visits brings her
        // step-by-step nearer, never closer than 6 m.
        let mut shy_mermaid = Animal::new(Kind::Mermaid, Vec3::new(0.0, -1.0, -44.0), seed);
        let still_player = Vec3::new(0.0, world.sea_level, -14.0);
        let mut closest_per_visit = Vec::new();
        for d in 0..120 {
            if !mermaid_comes(seed, d) {
                continue;
            }
            let visit_seen = Seen {
                player: still_player,
                speed: Vec3::ZERO,
                light_on: false,
                hour: 21.0,
                day: d,
                low_tide: 0.3,
                ..Seen::default()
            };
            let mut min_d = f32::MAX;
            for _ in 0..1500 {
                shy_mermaid.step(&world, &visit_seen, 0.04);
                let p = shy_mermaid.pose();
                assert!(p.visible);
                let cur_d = p.at.distance(still_player);
                assert!(cur_d >= 6.0, "mermaid came closer than 6 m: {cur_d:.2} m");
                min_d = min_d.min(cur_d);
            }
            closest_per_visit.push(min_d);
            if closest_per_visit.len() >= 6 {
                break;
            }
        }
        assert_eq!(closest_per_visit.len(), 6);
        assert!(
            closest_per_visit[0] > closest_per_visit[2]
                && closest_per_visit[2] > closest_per_visit[5]
                && closest_per_visit[5] < 9.0,
            "mermaid should come nearer over visits (>= 6 m): {closest_per_visit:?}"
        );
    }

    #[test]
    fn determinism_same_seed_matches_and_different_seeds_differ() {
        let world = BayWorld::at_tide(0.4);
        for kind in [Kind::Jellyfish, Kind::Seal, Kind::Dolphin, Kind::Mermaid] {
            let day = find_visiting_day(kind, 101);
            let seen = Seen {
                player: Vec3::new(3.0, world.sea_level, -12.0),
                hour: 19.2,
                day,
                low_tide: 0.4,
                ..Seen::default()
            };
            let home = Vec3::new(0.0, -1.6, -34.0);
            let mut a1 = Animal::new(kind, home, 101);
            let mut a2 = Animal::new(kind, home, 101);
            let mut b = Animal::new(kind, home, 202);

            for _ in 0..300 {
                let e1 = a1.step(&world, &seen, 0.02);
                let e2 = a2.step(&world, &seen, 0.02);
                let _ = b.step(&world, &seen, 0.02);
                assert_eq!(e1, e2, "{kind:?} events differed for identical seed");
                assert_eq!(a1.pose(), a2.pose(), "{kind:?} poses differed for identical seed");
            }
            assert!(
                a1.pose().at.distance(b.pose().at) > 0.25 || a1.pose().turn != b.pose().turn,
                "{kind:?} paths should differ for different seeds"
            );
        }
    }

    #[test]
    fn shift_moves_everything_and_changes_nothing_else() {
        let base_world = BayWorld::at_tide(0.75);
        let by = Vec3::new(140.0, 12.5, -85.0);
        let shifted_world = base_world.shifted(by);

        for kind in [Kind::Jellyfish, Kind::Seal, Kind::Dolphin, Kind::Mermaid] {
            let seed = 555;
            let day = find_visiting_day(kind, seed);
            let home = Vec3::new(0.0, -1.4, -30.0);
            let seen = Seen {
                player: Vec3::new(4.0, base_world.sea_level, -12.0),
                speed: Vec3::new(0.2, 0.0, 0.1),
                in_boat: true,
                hour: 19.0,
                day,
                low_tide: 0.75,
                ..Seen::default()
            };
            let mut a = Animal::new(kind, home, seed);
            let mut b = Animal::new(kind, home, seed);

            for _ in 0..180 {
                a.step(&base_world, &seen, 0.03);
                b.step(&base_world, &seen, 0.03);
            }

            b.shift(by);
            let pa = a.pose();
            let pb = b.pose();
            assert!((pb.at - (pa.at + by)).length() < 1e-4, "{kind:?} pose.at did not shift");
            assert_eq!(pa.turn, pb.turn);
            assert_eq!(pa.bend, pb.bend);
            assert_eq!(pa.parts, pb.parts);
            assert_eq!(pa.glow, pb.glow);
            assert_eq!(pa.under, pb.under);
            assert_eq!(pa.visible, pb.visible);

            let mut shifted_seen = seen;
            shifted_seen.player += by;

            for _ in 0..200 {
                let ea = a.step(&base_world, &seen, 0.03);
                let eb = b.step(&shifted_world, &shifted_seen, 0.03);
                assert_eq!(ea.len(), eb.len());
                for ( x, y ) in ea.iter().zip(eb.iter()) {
                    assert!((y.at() - (x.at() + by)).length() < 1e-3);
                }
                let pa = a.pose();
                let pb = b.pose();
                assert!(
                    (pb.at - (pa.at + by)).length() < 1e-3,
                    "{kind:?} drifted after shift: {:?} vs {:?}",
                    pb.at,
                    pa.at + by
                );
                assert!(pa.turn.dot(pb.turn).abs() > 0.9999);
                assert_eq!(pa.under, pb.under);
                assert_eq!(pa.visible, pb.visible);
            }
        }

        // Also check `Pod::shift`.
        let seed = 88;
        let day = find_visiting_day(Kind::Dolphin, seed);
        let seen = Seen {
            player: Vec3::new(0.0, base_world.sea_level, -20.0),
            in_boat: true,
            speed: Vec3::new(1.5, 0.0, 0.0),
            hour: 18.5,
            day,
            low_tide: 0.75,
            ..Seen::default()
        };
        let mut pod_a = Pod::new(Vec3::new(0.0, -2.0, -38.0), seed);
        let mut pod_b = Pod::new(Vec3::new(0.0, -2.0, -38.0), seed);
        for _ in 0..100 {
            pod_a.step(&base_world, &seen, 0.03);
            pod_b.step(&base_world, &seen, 0.03);
        }
        pod_b.shift(by);
        let mut shifted_seen = seen;
        shifted_seen.player += by;
        for _ in 0..100 {
            pod_a.step(&base_world, &seen, 0.03);
            pod_b.step(&shifted_world, &shifted_seen, 0.03);
        }
        for (pa, pb) in pod_a.pose().iter().zip(pod_b.pose().iter()) {
            assert!((pb.at - (pa.at + by)).length() < 1e-3);
        }
    }

    #[test]
    fn visit_frequencies_over_1000_days() {
        let world = BayWorld::at_tide(0.5);
        let seed = 2026;
        let mut pod = Pod::new(Vec3::new(0.0, -2.0, -40.0), seed);
        let mut mermaid = Animal::new(Kind::Mermaid, Vec3::new(0.0, -1.5, -48.0), seed);

        let mut dolphin_days = 0usize;
        let mut mermaid_days = 0usize;

        for day in 0..1000 {
            // Midday before evening: any visitors from the night before swim out to open/deep sea.
            let midday = Seen {
                player: Vec3::new(0.0, 0.0, 0.0),
                hour: 12.0,
                day,
                low_tide: 0.5,
                ..Seen::default()
            };
            for _ in 0..900 {
                pod.step(&world, &midday, 0.05);
                if pod.pose().iter().all(|p| !p.visible) {
                    break;
                }
            }
            for _ in 0..900 {
                mermaid.step(&world, &midday, 0.05);
                if !mermaid.pose().visible {
                    break;
                }
            }
            assert!(pod.pose().iter().all(|p| !p.visible));
            assert!(!mermaid.pose().visible);

            let sunset = Seen {
                hour: 18.4,
                ..midday
            };
            pod.step(&world, &sunset, 0.04);
            let poses = pod.pose();
            if poses[0].visible {
                assert!(poses.iter().all(|p| p.visible), "all four dolphins come together");
                dolphin_days += 1;
            }

            let moonlight = Seen {
                hour: 21.5,
                ..midday
            };
            mermaid.step(&world, &moonlight, 0.04);
            if mermaid.pose().visible {
                mermaid_days += 1;
            }
        }

        // Dolphins: about three in four (~750 / 1000). Mermaid: about one in five (~200 / 1000).
        assert!(
            (690..=810).contains(&dolphin_days),
            "expected ~750 dolphin evenings in 1000 days, got {dolphin_days}"
        );
        assert!(
            (155..=245).contains(&mermaid_days),
            "expected ~200 mermaid evenings in 1000 days, got {mermaid_days}"
        );
    }

    #[test]
    fn pod_company_leaps_night_breaths_and_jellyfish_glow() {
        let world = BayWorld::at_tide(0.3);
        let seed = 314;
        let day = find_visiting_day(Kind::Dolphin, seed);
        let mut pod = Pod::new(Vec3::new(0.0, -2.0, -42.0), seed);

        let mut leaps = 0usize;
        let mut breaths = 0usize;
        let seen = Seen {
            player: Vec3::new(0.0, world.sea_level, -30.0),
            speed: Vec3::new(2.0, 0.0, 0.0),
            in_boat: true,
            hour: 18.2,
            day,
            low_tide: 0.3,
            ..Seen::default()
        };
        for _ in 0..2400 {
            for ev in pod.step(&world, &seen, 0.04) {
                match ev {
                    Event::Splash { .. } => leaps += 1,
                    Event::Breath { .. } => breaths += 1,
                    _ => {}
                }
            }
            let poses = pod.pose();
            let lead = poses[0].at;
            for follower in &poses[1..] {
                assert!(
                    follower.at.distance(lead) < 20.0,
                    "pod member strayed too far from leader: {:.2} m",
                    follower.at.distance(lead)
                );
            }
        }
        assert!(leaps > 0, "dolphins should leap with a splash during an evening visit");
        assert!(breaths > 0, "dolphins should roll and breathe at the surface");

        // Let dusk pass into night so any mid-air leap finishes and the pod leaves under water
        // towards the open sea rather than vanishing in view.
        let dusk_out = Seen { hour: 21.0, ..seen };
        let mut prev_poses = pod.pose();
        for _ in 0..1500 {
            let _ = pod.step(&world, &dusk_out, 0.04);
            let now = pod.pose();
            for i in 0..4 {
                if prev_poses[i].visible && !now[i].visible {
                    let depth = world.sea_level - now[i].at.y;
                    assert!(
                        now[i].under
                            && (now[i].at.distance(dusk_out.player) > 150.0 || depth >= 15.5),
                        "dolphin {i} vanished in view at {:?}",
                        now[i].at
                    );
                }
            }
            prev_poses = now;
            if now.iter().all(|p| !p.visible) {
                break;
            }
        }
        assert!(pod.pose().iter().all(|p| !p.visible));

        // Dark night: not visible, only a breath to be heard now and then.
        let dark_seen = Seen { hour: 23.0, ..seen };
        let mut night_breaths = 0usize;
        let mut night_splashes = 0usize;
        for _ in 0..2500 {
            for ev in pod.step(&world, &dark_seen, 0.04) {
                match ev {
                    Event::Breath { .. } => night_breaths += 1,
                    Event::Splash { .. } => night_splashes += 1,
                    _ => {}
                }
            }
            assert!(pod.pose().iter().all(|p| !p.visible));
        }
        assert!(night_breaths > 0 && night_splashes == 0);

        // Jellyfish: 0.5..4 m underwater, faint night glow, brighter when swimmer passes within 2 m.
        let mut jelly = Animal::new(Kind::Jellyfish, Vec3::new(0.0, -2.0, -35.0), 9);
        let far_night = Seen {
            player: Vec3::new(20.0, 0.0, -35.0),
            swimming: true,
            hour: 23.0,
            ..Seen::default()
        };
        for _ in 0..100 {
            jelly.step(&world, &far_night, 0.04);
            let depth = world.sea_level - jelly.pose().at.y;
            assert!((0.49..=4.01).contains(&depth), "jellyfish depth out of 0.5..4 m: {depth}");
        }
        let faint = jelly.pose().glow;
        assert!(faint > 0.10 && faint < 0.35, "expected faint night glow, got {faint}");

        let near_swimmer = Seen {
            player: jelly.pose().at + Vec3::new(0.8, 0.0, 0.0),
            ..far_night
        };
        for _ in 0..40 {
            jelly.step(&world, &near_swimmer, 0.04);
        }
        assert!(
            jelly.pose().glow > faint + 0.35,
            "jellyfish should brighten when a swimmer passes within 2 m"
        );
    }

    #[test]
    fn dolphins_and_mermaid_come_and_leave_from_open_sea_never_popping_in_view() {
        let world = BayWorld::at_tide(0.4);
        let player = Vec3::new(0.0, world.sea_level, -10.0);
        let is_far_or_deep = |at: Vec3| -> bool {
            let depth = world.sea_level - at.y;
            at.distance(player) > 150.0 || depth >= 15.5
        };
        let dt = 0.05_f32;

        // 1. Pod of four dolphins + standalone dolphin: afternoon -> sunset visit -> night departure.
        let d_seed = 77;
        let d_day = find_visiting_day(Kind::Dolphin, d_seed);
        let d_home = Vec3::new(0.0, -2.0, -42.0);
        let mut pod = Pod::new(d_home, d_seed);
        let mut solo = Animal::new(Kind::Dolphin, d_home, d_seed);

        let before_sunset = Seen {
            player,
            hour: 15.0,
            day: d_day,
            low_tide: 0.4,
            ..Seen::default()
        };
        pod.step(&world, &before_sunset, dt);
        solo.step(&world, &before_sunset, dt);
        let mut prev_pod = pod.pose();
        let mut prev_solo = solo.pose();
        for p in prev_pod.iter().chain(std::iter::once(&prev_solo)) {
            assert!(!p.visible && p.under && is_far_or_deep(p.at));
            assert!(p.at.z < -150.0, "expected open-sea start, got {:?}", p.at);
        }
        for _ in 0..400 {
            pod.step(&world, &before_sunset, dt);
            solo.step(&world, &before_sunset, dt);
            let cur_pod = pod.pose();
            let cur_solo = solo.pose();
            for (prev, cur) in prev_pod
                .iter()
                .zip(cur_pod.iter())
                .chain(std::iter::once((&prev_solo, &cur_solo)))
            {
                assert!(cur.at.distance(prev.at) <= Kind::Dolphin.top_speed() * dt + 1e-4);
                assert!(!cur.visible && cur.under && is_far_or_deep(cur.at));
            }
            prev_pod = cur_pod;
            prev_solo = cur_solo;
        }

        // Sunset arrives: they appear only while far/deep underwater, swim in underwater to bay.
        let sunset = Seen { hour: 17.5, ..before_sunset };
        let mut pod_reached_bay = [false; 4];
        let mut solo_reached_bay = false;
        let mut appear_z = [0.0_f32; 5];
        for _ in 0..1600 {
            pod.step(&world, &sunset, dt);
            solo.step(&world, &sunset, dt);
            let cur_pod = pod.pose();
            let cur_solo = solo.pose();
            for i in 0..4 {
                assert!(
                    cur_pod[i].at.distance(prev_pod[i].at) <= Kind::Dolphin.top_speed() * dt + 1e-4
                );
                if !cur_pod[i].visible {
                    assert!(cur_pod[i].under && is_far_or_deep(cur_pod[i].at));
                }
                if cur_pod[i].visible != prev_pod[i].visible {
                    assert!(prev_pod[i].under && is_far_or_deep(prev_pod[i].at));
                    assert!(cur_pod[i].under && is_far_or_deep(cur_pod[i].at));
                    appear_z[i] = cur_pod[i].at.z;
                }
                if !pod_reached_bay[i] && (cur_pod[i].at - d_home).with_y(0.0).length() > 56.0 {
                    assert!(cur_pod[i].under, "dolphin {i} surfaced before reaching bay");
                }
                if cur_pod[i].visible && cur_pod[i].at.distance(player) < 70.0 {
                    pod_reached_bay[i] = true;
                }
            }
            assert!(cur_solo.at.distance(prev_solo.at) <= Kind::Dolphin.top_speed() * dt + 1e-4);
            if !cur_solo.visible {
                assert!(cur_solo.under && is_far_or_deep(cur_solo.at));
            }
            if cur_solo.visible != prev_solo.visible {
                assert!(prev_solo.under && is_far_or_deep(prev_solo.at));
                assert!(cur_solo.under && is_far_or_deep(cur_solo.at));
                appear_z[4] = cur_solo.at.z;
            }
            if !solo_reached_bay && (cur_solo.at - d_home).with_y(0.0).length() > 52.0 {
                assert!(cur_solo.under, "solo dolphin surfaced before reaching bay");
            }
            if cur_solo.visible && cur_solo.at.distance(player) < 70.0 {
                solo_reached_bay = true;
            }
            prev_pod = cur_pod;
            prev_solo = cur_solo;
        }
        assert!(pod_reached_bay.into_iter().all(|b| b) && solo_reached_bay);
        assert!(appear_z.into_iter().all(|z| z < -140.0));

        // Sunset ends: they dive underwater, swim back towards the open sea, and hide only far/deep.
        let after_sunset = Seen { hour: 21.2, ..before_sunset };
        let bay_z_pod = prev_pod.map(|p| p.at.z);
        let bay_z_solo = prev_solo.at.z;
        for _ in 0..1600 {
            pod.step(&world, &after_sunset, dt);
            solo.step(&world, &after_sunset, dt);
            let cur_pod = pod.pose();
            let cur_solo = solo.pose();
            for i in 0..4 {
                assert!(
                    cur_pod[i].at.distance(prev_pod[i].at) <= Kind::Dolphin.top_speed() * dt + 1e-4
                );
                if !cur_pod[i].visible {
                    assert!(cur_pod[i].under && is_far_or_deep(cur_pod[i].at));
                }
                if cur_pod[i].visible != prev_pod[i].visible {
                    assert!(prev_pod[i].under && is_far_or_deep(prev_pod[i].at));
                    assert!(cur_pod[i].under && is_far_or_deep(cur_pod[i].at));
                    assert!(cur_pod[i].at.z < bay_z_pod[i] - 25.0 && cur_pod[i].at.z < d_home.z - 90.0);
                }
                if cur_pod[i].at.z < bay_z_pod[i] - 18.0 {
                    assert!(cur_pod[i].under, "leaving dolphin {i} must stay underwater");
                }
            }
            assert!(cur_solo.at.distance(prev_solo.at) <= Kind::Dolphin.top_speed() * dt + 1e-4);
            if !cur_solo.visible {
                assert!(cur_solo.under && is_far_or_deep(cur_solo.at));
            }
            if cur_solo.visible != prev_solo.visible {
                assert!(prev_solo.under && is_far_or_deep(prev_solo.at));
                assert!(cur_solo.under && is_far_or_deep(cur_solo.at));
                assert!(cur_solo.at.z < bay_z_solo - 25.0 && cur_solo.at.z < d_home.z - 90.0);
            }
            if cur_solo.at.z < bay_z_solo - 18.0 {
                assert!(cur_solo.under, "leaving solo dolphin must stay underwater");
            }
            prev_pod = cur_pod;
            prev_solo = cur_solo;
        }
        assert!(prev_pod.iter().all(|p| !p.visible && p.under && is_far_or_deep(p.at)));
        assert!(!prev_solo.visible && prev_solo.under && is_far_or_deep(prev_solo.at));

        // 2. Mermaid: afternoon -> dusk arrival from open sea -> song -> dawn departure to open sea.
        let m_seed = 91;
        let m_day = find_visiting_day(Kind::Mermaid, m_seed);
        let m_home = Vec3::new(0.0, -1.5, -54.0);
        let mut mermaid = Animal::new(Kind::Mermaid, m_home, m_seed);

        let before_dusk = Seen {
            player,
            hour: 16.0,
            day: m_day,
            low_tide: 0.4,
            ..Seen::default()
        };
        mermaid.step(&world, &before_dusk, dt);
        let mut prev_m = mermaid.pose();
        assert!(!prev_m.visible && prev_m.under && is_far_or_deep(prev_m.at));
        assert!(prev_m.at.z < -150.0);
        for _ in 0..400 {
            mermaid.step(&world, &before_dusk, dt);
            let cur = mermaid.pose();
            assert!(cur.at.distance(prev_m.at) <= Kind::Mermaid.top_speed() * dt + 1e-4);
            assert!(!cur.visible && cur.under && is_far_or_deep(cur.at));
            prev_m = cur;
        }

        let dusk = Seen {
            hour: 20.0,
            light_on: true,
            ..before_dusk
        };
        let mut m_reached_bay = false;
        let mut m_sang = false;
        for _ in 0..1600 {
            for ev in mermaid.step(&world, &dusk, dt) {
                if matches!(ev, Event::SongStart { .. }) {
                    m_sang = true;
                }
            }
            let cur = mermaid.pose();
            assert!(cur.at.distance(prev_m.at) <= Kind::Mermaid.top_speed() * dt + 1e-4);
            if !cur.visible {
                assert!(cur.under && is_far_or_deep(cur.at));
            }
            if cur.visible != prev_m.visible {
                assert!(prev_m.under && is_far_or_deep(prev_m.at));
                assert!(cur.under && is_far_or_deep(cur.at));
            }
            if !m_reached_bay && (cur.at - m_home).with_y(0.0).length() > 26.0 {
                assert!(cur.under, "mermaid must swim in from open sea under water");
            }
            if cur.visible && cur.at.distance(player) < 62.0 && !cur.under {
                m_reached_bay = true;
            }
            prev_m = cur;
        }
        assert!(m_reached_bay && m_sang, "mermaid should arrive from open sea and sing");

        let dawn = Seen {
            hour: 6.0,
            day: m_day + 1,
            ..dusk
        };
        let m_bay_z = prev_m.at.z;
        let mut song_stopped = false;
        for _ in 0..1600 {
            for ev in mermaid.step(&world, &dawn, dt) {
                if matches!(ev, Event::SongStop { .. }) {
                    song_stopped = true;
                }
            }
            let cur = mermaid.pose();
            assert!(cur.at.distance(prev_m.at) <= Kind::Mermaid.top_speed() * dt + 1e-4);
            if !cur.visible {
                assert!(cur.under && is_far_or_deep(cur.at));
            }
            if cur.visible != prev_m.visible {
                assert!(prev_m.under && is_far_or_deep(prev_m.at));
                assert!(cur.under && is_far_or_deep(cur.at));
                assert!(cur.at.z < m_bay_z - 40.0);
            }
            if cur.at.z < m_bay_z - 12.0 {
                assert!(cur.under, "leaving mermaid must travel under water");
            }
            prev_m = cur;
        }
        assert!(song_stopped, "mermaid must stop singing when leaving at dawn");
        assert!(!prev_m.visible && prev_m.under && is_far_or_deep(prev_m.at));
    }

    #[test]
    fn empty_world_and_bad_homes_never_panic() {
        struct VoidWorld;
        impl World for VoidWorld {
            fn ground(&self, _: f32, _: f32) -> Option<f32> {
                None
            }
            fn water(&self, _: f32, _: f32) -> Option<f32> {
                None
            }
            fn gap(&self, _: Vec3) -> f32 {
                f32::NAN
            }
        }

        let world = BayWorld::at_tide(0.5);
        let bad_homes = [
            Vec3::new(0.0, -500.0, 50.0),
            Vec3::new(0.0, 200.0, -20.0),
            Vec3::splat(f32::NAN),
        ];
        let bad_seen = Seen {
            player: Vec3::splat(f32::INFINITY),
            speed: Vec3::splat(f32::NAN),
            hour: -99.0,
            day: u32::MAX,
            low_tide: 5.0,
            ..Seen::default()
        };

        for kind in [Kind::Jellyfish, Kind::Seal, Kind::Dolphin, Kind::Mermaid] {
            for home in bad_homes {
                let mut a = Animal::new(kind, home, 0);
                for _ in 0..40 {
                    a.step(&VoidWorld, &bad_seen, 0.05);
                    assert_pose_finite(&a.pose());
                }
                let mut b = Animal::new(kind, home, 1);
                for _ in 0..40 {
                    b.step(&world, &bad_seen, 0.05);
                    assert_pose_finite(&b.pose());
                }
            }
        }
    }

    #[test]
    fn she_remembers_who_sat_still() {
        let mut mermaid = Mermaid::new(Vec3::ZERO, 7);
        let shy = mermaid.trusted_approach_dist();
        mermaid.remember((4, Some(12)));
        assert_eq!(mermaid.trust(), (4, Some(12)));
        assert!(mermaid.trusted_approach_dist() < shy - 10.0);
        mermaid.remember((900, None));
        assert_eq!(mermaid.trust().0, 8);
    }
}
