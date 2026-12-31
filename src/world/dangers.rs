//! What on the island hurts whoever has `Health`, besides falls (`player/harm.rs`) and shots (`shots.rs`): standing in a fire, a blast
//! close by, and sitting in the ship when she runs into something. Switch `health`.

use bevy::prelude::*;

use super::{Blow, By, burning, ship_wreck, wreck};
use crate::area::CurrentArea;
use crate::feel::Feel;
use crate::health::{Harm, Health, Kind};
use crate::player::motion::Motion;
use crate::player::{MoveMode, Player};
use crate::state::AppState;
use crate::switches::switched_on;

/// Seconds in a fire that cost nothing, and how often it bites after that.
const DARES: f32 = 0.5;
const BITES: f32 = 0.25;
/// What a blast takes at the most: by itself it is never the end.
const BLAST: f32 = 70.0;
/// Of a hundred, for each metre a second that the ship was stopped by beyond a mere knock; and at the most.
const KNOCK: f32 = 6.0;
const CRASH: f32 = 75.0;
/// Knocks that follow each other within so many seconds are one crash, and it costs what the hardest of them costs: through a grove,
/// or along a wall, one does not pay for every touch.
const ONE: f32 = 1.5;

pub struct DangersPlugin;

impl Plugin for DangersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (fire, blows).run_if(in_state(AppState::Playing)).run_if(switched_on("health")));
    }
}

/// Whether feet there are in a fire with its heart there, which is so wide.
fn burns(feet: Vec3, heart: Vec3, near: f32) -> bool {
    feet.xz().distance(heart.xz()) < near && (-0.9..0.7).contains(&(feet.y - heart.y))
}

fn fire(time: Res<Time>, feel: Res<Feel>, area: Res<CurrentArea>, player: Single<(Entity, &Motion, &MoveMode), With<Player>>, mut harms: MessageWriter<Harm>, mut since: Local<f32>) {
    let (on, motion, mode) = *player;
    let hot = if *mode == MoveMode::Walk { burning::hearts(&area).find(|(heart, near)| burns(motion.feet(), *heart, *near)) } else { None };
    let Some((heart, _)) = hot else {
        *since = 0.0;
        return;
    };
    let had = *since;
    *since += time.delta_secs();
    if *since > DARES && (had / BITES) as u32 != (*since / BITES) as u32 {
        harms.write(Harm { on, much: feel.get("health.fire", 12.0) * BITES, kind: Kind::Fire, from: Some(heart) });
    }
}

/// Of a hundred, so far from a blast that reaches so wide.
fn blast(far: f32, wide: f32) -> f32 {
    BLAST * (1.0 - far / wide.max(0.1)).clamp(0.0, 1.0)
}

/// For whoever sits in the ship when something stops her by so many metres a second.
fn crash(knock: f32) -> f32 {
    ((knock - wreck::SOFT) * KNOCK).clamp(0.0, CRASH)
}

/// The crash one is in: when she last knocked against something, and what it has cost so far.
#[derive(Default)]
struct Crash {
    last: Option<f32>,
    cost: f32,
}

impl Crash {
    /// What this knock costs on top.
    fn takes(&mut self, now: f32, knock: f32) -> f32 {
        let much = crash(knock);
        if much <= 0.0 {
            return 0.0;
        }
        if self.last.is_none_or(|last| now - last > ONE) {
            self.cost = 0.0;
        }
        self.last = Some(now);
        let more = (much - self.cost).max(0.0);
        self.cost += more;
        more
    }
}

fn blows(
    time: Res<Time>,
    mut blows: MessageReader<Blow>,
    living: Query<(Entity, &GlobalTransform), With<Health>>,
    player: Single<(Entity, &MoveMode), With<Player>>,
    mut harms: MessageWriter<Harm>,
    mut crash: Local<Crash>,
) {
    let (me, mode) = *player;
    let now = time.elapsed_secs();
    for blow in blows.read() {
        match blow.by {
            By::Blast => {
                for (on, at) in &living {
                    let much = blast(at.translation().distance(blow.at), blow.wide);
                    if much > 0.0 {
                        harms.write(Harm { on, much, kind: Kind::Blast, from: Some(blow.at) });
                    }
                }
            }
            By::Ship if *mode == MoveMode::Ride => {
                let knock = blow.push.length() / ship_wreck::WEIGHS;
                let much = crash.takes(now, knock);
                if much > 0.0 {
                    info!("crash: {knock:.1} m/s against {:?} at {:.1} costs {much:.0}", blow.on, blow.at);
                    harms.write(Harm { on: me, much, kind: Kind::Crash, from: Some(blow.at) });
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_stands_in_a_fire_and_not_beside_or_over_it() {
        let heart = Vec3::new(3.0, 1.0, 3.0);
        assert!(burns(Vec3::new(3.3, 0.8, 3.0), heart, 0.62));
        assert!(!burns(Vec3::new(3.9, 0.8, 3.0), heart, 0.62) && !burns(Vec3::new(3.0, 2.4, 3.0), heart, 0.62));
    }

    #[test]
    fn a_blast_alone_and_a_crash_alone_leave_one_alive() {
        assert!(blast(0.0, 9.0) < 100.0 && blast(4.5, 9.0) == BLAST / 2.0 && blast(9.5, 9.0) == 0.0);
        assert_eq!(crash(5.0), 0.0);
        assert!(crash(10.0) > 10.0 && crash(200.0) == CRASH);
    }

    #[test]
    fn knock_after_knock_is_one_crash_and_never_the_end() {
        let mut one = Crash::default();
        let cost: f32 = (0..12).map(|i| one.takes(i as f32 * 0.7, 14.0 + (i % 3) as f32)).sum();
        assert!((cost - crash(16.0)).abs() < 1e-3, "{cost}");
        assert_eq!(Crash::default().takes(0.0, 200.0), CRASH);
        // Another one, later, counts anew; a touch does not make the old one longer.
        assert_eq!((one.takes(9.0, 3.0), one.takes(9.5, 14.0)), (0.0, crash(14.0)));
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(fire).initialize(&mut world);
        _ = IntoSystem::into_system(blows).initialize(&mut world);
    }
}
