//! How a thing in the hand is held, swung and blocked with: places and moments only, nothing of the world.
//! All as the eye sees it: x right, y up, -z ahead, in metres. What is held points along its own +y and cuts with its -z.

use bevy::prelude::*;

/// Where it is and how it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
}

impl Pose {
    const fn still() -> Self {
        Self { at: Vec3::ZERO, turn: Quat::IDENTITY }
    }

    /// By where the grip is, where the blade points and where its edge goes.
    pub(super) fn of(at: [f32; 3], blade: [f32; 3], edge: [f32; 3]) -> Self {
        let blade = Vec3::from(blade).normalize();
        let back = -Vec3::from(edge).reject_from_normalized(blade).normalize();
        Self { at: at.into(), turn: Quat::from_mat3(&Mat3::from_cols(blade.cross(back), blade, back)) }
    }

    pub fn towards(self, to: Self, k: f32) -> Self {
        Self { at: self.at.lerp(to.at, k), turn: self.turn.slerp(to.turn, k) }
    }

    /// A place along it, so many metres from the grip.
    pub fn along(&self, far: f32) -> Vec3 {
        self.at + self.turn * Vec3::Y * far
    }
}

/// What makes a sword of one thing and a hammer of another. Seconds, but for `long`: metres from the grip to its end.
#[derive(Clone, Copy, Debug)]
pub struct Heft {
    pub long: f32,
    pub wind: f32,
    pub cut: f32,
    pub back: f32,
    /// How long it is lifted for a heavy blow.
    pub heave: f32,
    /// How hard it lands: 1 is a sword.
    pub hard: f32,
    /// How far it lags behind hand and eye: 1 is a sword.
    pub lags: f32,
    /// How far its head reaches out before the shaft, at the end; a blade has none.
    pub head: f32,
}

pub const SWORD: Heft = Heft { long: 0.82, wind: 0.12, cut: 0.13, back: 0.30, heave: 0.40, hard: 1.0, lags: 1.0 , head: 0.0 };
/// Its head bites hard and sits far out: slower to lift, and it carries on through.
pub const AXE: Heft = Heft { long: 0.56, wind: 0.24, cut: 0.20, back: 0.42, heave: 0.62, hard: 1.5, lags: 1.35, head: 0.16 };
/// Slowest of the three, and nothing stays where it was.
pub const HAMMER: Heft = Heft { long: 0.62, wind: 0.32, cut: 0.23, back: 0.52, heave: 0.78, hard: 2.2, lags: 1.7, head: 0.10 };

/// Held down longer than this it is a heavy blow.
const HELD: f32 = 0.20;
/// It stands still for a moment where it struck: that is what makes a blow felt.
const STUCK: f32 = 0.055;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blow {
    /// From the right shoulder down to the left.
    Down,
    /// And back again.
    Across,
    /// From over the head with all one has.
    Heavy,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Doing {
    Holds,
    Winds(Blow),
    Cuts(Blow),
    /// It hit something it does not go through.
    Stuck,
    Returns,
    Blocks,
}

/// What the hand is told in this moment.
#[derive(Clone, Copy, Default)]
pub struct Told {
    pub pressed: bool,
    pub held: bool,
    pub block: bool,
}

#[derive(Debug)]
pub struct Swing {
    doing: Doing,
    /// Seconds into it.
    t: f32,
    from: Pose,
    now: Pose,
    next: Blow,
    /// Pressed again before it was done.
    again: bool,
}

impl Default for Swing {
    fn default() -> Self {
        Self { doing: Doing::Holds, t: 0.0, from: held(), now: held(), next: Blow::Down, again: false }
    }
}

pub(super) fn held() -> Pose {
    Pose::of([0.30, -0.37, -0.58], [-0.16, 0.90, -0.40], [0.10, -0.40, -1.0])
}

fn blocks() -> Pose {
    Pose::of([0.42, -0.31, -0.50], [-0.94, 0.36, -0.08], [0.0, 0.1, -1.0])
}

/// Drawn back, half way through, and where it ends.
fn path(blow: Blow) -> [Pose; 3] {
    match blow {
        Blow::Down => [
            Pose::of([0.42, 0.00, -0.42], [0.42, 0.76, 0.48], [-0.6, 0.1, -0.8]),
            Pose::of([0.09, -0.17, -0.70], [0.06, 0.06, -1.0], [-1.0, -0.40, 0.0]),
            Pose::of([-0.36, -0.42, -0.50], [-0.86, -0.36, -0.36], [-0.3, -0.6, 0.7]),
        ],
        Blow::Across => [
            Pose::of([-0.30, -0.04, -0.46], [-0.74, 0.58, 0.32], [0.5, 0.2, -0.8]),
            Pose::of([0.02, -0.20, -0.70], [-0.06, 0.02, -1.0], [1.0, -0.20, 0.0]),
            Pose::of([0.50, -0.36, -0.44], [0.86, -0.26, -0.42], [0.4, -0.4, 0.8]),
        ],
        Blow::Heavy => [
            Pose::of([0.12, 0.20, -0.36], [0.12, 0.58, 0.80], [0.0, 0.8, -0.58]),
            Pose::of([0.05, -0.06, -0.70], [0.0, 0.22, -1.0], [0.0, -1.0, -0.22]),
            Pose::of([0.03, -0.48, -0.60], [-0.02, -0.62, -0.78], [0.0, -0.78, 0.62]),
        ],
    }
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Swing {
    pub fn pose(&self) -> Pose {
        self.now
    }

    /// Which blow it is, while the edge is on its way.
    pub fn cutting(&self) -> Option<Blow> {
        if let Doing::Cuts(blow) = self.doing { Some(blow) } else { None }
    }

    /// Drawn back or on its way: the time in which one steps into it.
    pub fn striking(&self) -> bool {
        matches!(self.doing, Doing::Winds(_) | Doing::Cuts(_) | Doing::Stuck)
    }

    /// The edge has come as far as it reaches, or further.
    pub fn stretched(&self, heft: &Heft) -> bool {
        self.cutting().is_some() && self.t >= heft.cut * 0.61
    }

    pub fn blocking(&self) -> bool {
        self.doing == Doing::Blocks
    }

    fn begin(&mut self, doing: Doing) {
        (self.doing, self.t, self.from) = (doing, 0.0, self.now);
    }

    /// It struck what does not give way.
    pub fn stop(&mut self) {
        if self.cutting().is_some() {
            self.begin(Doing::Stuck);
        }
    }

    pub fn step(&mut self, heft: &Heft, told: Told, dt: f32) {
        self.t += dt;
        self.again |= told.pressed && !matches!(self.doing, Doing::Holds | Doing::Blocks);
        match self.doing {
            Doing::Holds | Doing::Returns | Doing::Blocks if told.pressed || self.again && self.t > heft.back * 0.35 && self.doing == Doing::Returns => {
                self.again = false;
                let blow = self.next;
                self.next = if blow == Blow::Down { Blow::Across } else { Blow::Down };
                self.begin(Doing::Winds(blow));
            }
            Doing::Holds | Doing::Returns if told.block => self.begin(Doing::Blocks),
            Doing::Blocks if !told.block => self.begin(Doing::Returns),
            // Still held: it is lifted over the head, and stays there until it is let go.
            Doing::Winds(blow) if blow != Blow::Heavy && told.held && self.t > HELD => {
                self.next = Blow::Down;
                self.begin(Doing::Winds(Blow::Heavy));
            }
            Doing::Winds(blow) if !told.held && self.t >= if blow == Blow::Heavy { heft.heave } else { heft.wind } => self.begin(Doing::Cuts(blow)),
            Doing::Cuts(_) if self.t >= heft.cut => self.begin(Doing::Returns),
            Doing::Stuck if self.t >= STUCK => self.begin(Doing::Returns),
            Doing::Returns if self.t >= heft.back => {
                self.begin(Doing::Holds);
                self.next = Blow::Down;
            }
            _ => {}
        }
        self.now = match self.doing {
            Doing::Holds => held(),
            Doing::Winds(blow) => self.from.towards(path(blow)[0], soft(self.t / if blow == Blow::Heavy { heft.heave } else { heft.wind })),
            Doing::Cuts(blow) => {
                // It gathers speed: slow out of the shoulder, fastest where it is stretched out.
                let k = (self.t / heft.cut).clamp(0.0, 1.0).powf(1.4);
                let [_, through, end] = path(blow);
                if k < 0.5 { self.from.towards(through, k * 2.0) } else { through.towards(end, k * 2.0 - 1.0) }
            }
            Doing::Stuck => self.from,
            Doing::Returns => self.from.towards(held(), soft(self.t / heft.back)),
            Doing::Blocks => self.from.towards(blocks(), soft(self.t / 0.12)),
        };
    }
}

/// What is held lags behind the eye when that turns, and goes up and down with the steps. A spring, so it settles.
#[derive(Default, Debug)]
pub struct Sway {
    /// Radians it hangs behind: to the side, and up.
    behind: Vec2,
    speed: Vec2,
    stride: f32,
    walks: f32,
    look: Option<Vec2>,
}

impl Sway {
    /// `look`: yaw and pitch. `pace`: metres a second over the ground, 0 in the air.
    pub fn step(&mut self, heft: &Heft, look: Vec2, pace: f32, dt: f32) {
        let dt = dt.min(0.05);
        let last = self.look.replace(look).unwrap_or(look);
        let mut turned = look - last;
        turned.x = (turned.x + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.behind = (self.behind - turned * 0.35 * heft.lags).clamp_length_max(0.22);
        let steps = (dt / 0.004).ceil().max(1.0);
        for _ in 0..steps as u32 {
            let dt = dt / steps;
            self.speed += (-self.behind * 130.0 / heft.lags - self.speed * 15.0) * dt;
            self.behind += self.speed * dt;
        }
        self.walks += ((pace / 4.5).min(1.0) - self.walks) * (1.0 - (-7.0 * dt).exp());
        self.stride = (self.stride + dt * (3.2 + pace)).rem_euclid(std::f32::consts::TAU * 2.0);
    }

    pub fn put_on(&self, pose: Pose) -> Pose {
        let bob = Vec3::new((self.stride * 0.5).sin() * 0.016, -(self.stride.sin() * 0.5 + 0.5) * 0.014, 0.0) * self.walks;
        let turn = Quat::from_euler(EulerRot::YXZ, self.behind.x, self.behind.y, self.behind.x * 0.6);
        // About the shoulder, not the eye: so the grip moves too, but less than the point.
        let shoulder = Vec3::new(0.18, -0.30, -0.15);
        Pose { at: shoulder + turn * (pose.at - shoulder) + bob, turn: turn * pose.turn }
    }
}

impl Default for Pose {
    fn default() -> Self {
        Self::still()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(swing: &mut Swing, told: Told, seconds: f32) -> Vec<Pose> {
        (0..(seconds / DT) as u32).map(|_| { swing.step(&SWORD, told, DT); swing.pose() }).collect()
    }

    #[test]
    fn a_tap_cuts_once_and_comes_back() {
        let mut s = Swing::default();
        s.step(&SWORD, Told { pressed: true, held: true, ..default() }, DT);
        let (mut cuts, mut was) = (0, false);
        let mut tip = Vec3::ZERO;
        let mut fastest = 0.0f32;
        for _ in 0..90 {
            s.step(&SWORD, Told::default(), DT);
            let now = s.cutting().is_some();
            cuts += (now && !was) as u32;
            was = now;
            let at = s.pose().along(SWORD.long);
            if now {
                fastest = fastest.max(at.distance(tip) / DT);
            }
            tip = at;
        }
        assert_eq!(cuts, 1);
        assert!(s.pose().at.distance(held().at) < 1e-3);
        assert!((10.0..45.0).contains(&fastest), "its point goes {fastest} m/s");
    }

    #[test]
    fn it_is_stretched_out_while_it_cuts_and_never_before() {
        for heft in [SWORD, AXE, HAMMER] {
            let (mut swing, mut furthest, mut seen) = (Swing::default(), 0.0_f32, None);
            for i in 0..240 {
                swing.step(&heft, Told { pressed: i == 0, ..default() }, 1.0 / 240.0);
                let ahead = -swing.pose().along(heft.long).z;
                furthest = furthest.max(ahead);
                if swing.stretched(&heft) && seen.is_none() {
                    assert!(swing.striking());
                    seen = Some(ahead);
                }
            }
            assert!(seen.is_some_and(|ahead| ahead > furthest - 0.08), "{seen:?} of {furthest}");
        }
    }

    #[test]
    fn the_second_comes_from_the_other_side_and_a_held_one_is_heavy() {
        let mut s = Swing::default();
        let mut seen = vec![];
        for i in 0..80 {
            s.step(&SWORD, Told { pressed: i == 0 || i == 14, ..default() }, DT);
            seen.extend(s.cutting().filter(|b| seen.last() != Some(b)));
        }
        assert_eq!(seen, [Blow::Down, Blow::Across]);
        run(&mut s, Told::default(), 1.0);
        s.step(&SWORD, Told { pressed: true, held: true, ..default() }, DT);
        run(&mut s, Told { held: true, ..default() }, 2.0);
        assert!(s.cutting().is_none(), "it waits until it is let go");
        s.step(&SWORD, Told::default(), DT);
        assert_eq!(s.cutting(), Some(Blow::Heavy));
    }

    #[test]
    fn it_never_jumps_and_never_goes_behind_the_eye() {
        let mut s = Swing::default();
        let mut last = s.pose();
        for i in 0..900 {
            let told = Told { pressed: i % 37 == 0, held: i % 200 > 120, block: i % 300 > 250 };
            s.step(&SWORD, told, DT);
            if i % 91 == 0 {
                s.stop();
            }
            let now = s.pose();
            assert!(now.at.distance(last.at) < 0.30, "a jump of {} at {i}", now.at.distance(last.at));
            assert!(now.at.z < -0.25 && now.turn.is_normalized());
            last = now;
        }
    }

    #[test]
    fn a_block_stands_across_and_gives_way_to_a_blow() {
        let mut s = Swing::default();
        run(&mut s, Told { block: true, ..default() }, 0.5);
        assert!(s.blocking() && s.pose().along(0.8).x < -0.3);
        s.step(&SWORD, Told { pressed: true, block: true, ..default() }, DT);
        assert!(!s.blocking());
    }

    #[test]
    fn it_lags_when_the_eye_turns_and_settles() {
        let mut sway = Sway::default();
        let mut most = 0.0f32;
        for i in 0..120 {
            sway.step(&SWORD, Vec2::new((i.min(12) as f32) * 0.06, 0.0), 0.0, DT);
            most = most.max(sway.behind.x.abs());
        }
        assert!((0.02..=0.22).contains(&most), "{most}");
        assert!(sway.behind.length() < 0.002);
    }
}
