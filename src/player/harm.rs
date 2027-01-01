//! What hurts whoever plays, and what comes of it: a hard landing takes some of the `Health`, and at the end of it the picture
//! darkens and one wakes up, well, where one last stood in peace. Nothing is lost by it. Switch `health`.

use bevy::prelude::*;

use super::{MoveMode, MoveSystems, Player, PlayerCamera, moves::Moves, motion::Motion, swim::Swim};
use crate::area::CurrentArea;
use crate::dev::{DevList, Tool};
use crate::feel::Feel;
use crate::health::{Down, Harm, Health, Kind};
use crate::messages::ToUi;
use crate::state::{AppState, PanelOpen};
use crate::switches::{Switches, switched_on};
use crate::world::tiles::Firm;
use crate::world::water::Sea;
use avian3d::prelude::*;

/// Speeds on landing: from here a fall hurts, and this one nobody bears. The course has to stay below the first.
pub const FALLS: [f32; 2] = [17.0, 28.0];
/// Seconds: the picture darkens, stays dark, and comes back; and so long after it nothing hurts.
const DARKENS: f32 = 0.6;
const DARK: f32 = 0.5;
const CLEARS: f32 = 0.9;
const SPARED: f32 = 2.0;
/// Seconds without harm that make a place one to wake up in.
const PEACE: f32 = 3.0;
/// So deep water takes the whole of a fall, in metres.
const SOFT: f32 = 1.0;

/// On whoever plays, for as long as no landing shall hurt: out of the cannon.
#[derive(Component)]
pub struct Soft;

/// Not hurt by anything, by the Dev page.
#[derive(Resource, Default)]
struct Safe(bool);

/// Seconds since one went down.
#[derive(Resource, Default)]
struct Faint(Option<f32>);

/// How fast one was falling before this tick.
#[derive(Resource, Default)]
struct Falling(f32);

/// Of a hundred, for landing at that speed with the feet so deep in water.
fn fall_costs(speed: f32, deep: f32, [begins, all]: [f32; 2]) -> f32 {
    let part = ((speed - begins) / (all - begins).max(0.1)).clamp(0.0, 1.0);
    100.0 * part * (1.0 - deep / SOFT).clamp(0.0, 1.0)
}

pub struct HarmPlugin;

impl Plugin for HarmPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Safe>()
            .init_resource::<Faint>()
            .init_resource::<Falling>()
            .dev_list("Health", tools)
            .add_systems(OnEnter(AppState::Playing), |mut faint: ResMut<Faint>| faint.0 = None)
            .add_systems(FixedUpdate, (falling.before(MoveSystems), landed.after(MoveSystems)).in_set(crate::state::Playing).run_if(switched_on("health")))
            .add_systems(Update, (give, spare, remember, wake.after(crate::health::live), tell, felt).chain().in_set(crate::state::Playing));
    }
}

fn give(mut commands: Commands, switches: Res<Switches>, new: Query<Entity, (With<Player>, Without<Health>)>, old: Query<Entity, (With<Player>, With<Health>)>) {
    if switches.on("health") {
        new.iter().for_each(|e| _ = commands.entity(e).insert(Health::default()));
    } else {
        old.iter().for_each(|e| _ = commands.entity(e).remove::<Health>());
    }
}

fn falling(mut was: ResMut<Falling>, player: Single<(&Motion, &MoveMode), With<Player>>) {
    let (motion, mode) = *player;
    was.0 = if *mode == MoveMode::Walk && motion.ground.is_none() { -motion.vel.y } else { 0.0 };
}

fn landed(was: Res<Falling>, feel: Res<Feel>, water: Sea, player: Single<(Entity, &Motion, &Swim), (With<Player>, Without<Soft>)>, mut harms: MessageWriter<Harm>) {
    let (on, motion, swim) = *player;
    if motion.ground.is_none() || was.0 < 5.0 || *swim != Swim::No {
        return;
    }
    let deep = water.surface(motion.pos).map_or(0.0, |s| (s - motion.feet().y).max(0.0));
    let much = fall_costs(was.0, deep, [feel.get("health.fall_begins", FALLS[0]), feel.get("health.fall_all", FALLS[1])]);
    if much > 0.0 {
        harms.write(Harm { on, much, kind: Kind::Fall, from: None });
    }
}

/// Whoever flies free or builds cannot be hurt, nor whoever is just waking up.
fn spare(mut said: MessageReader<ToUi>, mut builds: Local<bool>, (safe, faint, panel, switches): (Res<Safe>, Res<Faint>, Res<PanelOpen>, Res<Switches>), player: Single<(&MoveMode, &mut Health), With<Player>>) {
    let (mode, mut health) = player.into_inner();
    for event in said.read() {
        if let ToUi::Placing { now } = event {
            *builds = now.is_some();
        }
    }
    let spared = safe.0 || *builds || *mode == MoveMode::Fly || faint.0.is_some();
    if health.spared != spared {
        health.spared = spared;
    }
    // The world goes on behind a page, and nobody there can step aside (task 435).
    let away = panel.0 && switches.on("safe_at_pages");
    if health.away != away {
        health.away = away;
    }
}

/// Where one stood is a place to wake up in when nothing has hurt for a while after.
fn remember(time: Res<Time>, water: Sea, player: Single<(&Motion, &MoveMode, &mut Player, Ref<Health>)>, mut had: Local<f32>) {
    let (motion, mode, mut player, health) = player.into_inner();
    let hurt = health.left() < std::mem::replace(&mut *had, health.left());
    if hurt {
        player.soon = None;
        return;
    }
    let feet = motion.feet();
    // In a pond or a stream nobody wants to wake up either.
    let dry = water.here(feet).is_none_or(|(_, level)| feet.y > level);
    match &mut player.soon {
        Some((_, waited)) if *waited < PEACE => *waited += time.delta_secs(),
        _ if *mode == MoveMode::Walk && motion.ground.is_some() && dry => {
            if let Some((place, _)) = player.soon.replace((feet, 0.0)) {
                player.calm = Some(place);
            }
        }
        _ => {}
    }
}

fn wake(
    time: Res<Time>,
    panel: Res<PanelOpen>,
    area: Res<CurrentArea>,
    (space, firm): (SpatialQuery, Firm),
    mut downs: MessageReader<Down>,
    mut faint: ResMut<Faint>,
    player: Single<(Entity, &mut Motion, &mut MoveMode, &mut Swim, &mut Moves, &mut Player, &mut Health)>,
) {
    let (me, mut motion, mut mode, mut swim, mut moves, mut player, mut health) = player.into_inner();
    if downs.read().any(|d| d.0 == me) && faint.0.is_none() {
        faint.0 = Some(0.0);
    }
    let Some(was) = faint.0 else { return };
    // Not behind a menu.
    if panel.0 {
        return;
    }
    let now = was + time.delta_secs();
    faint.0 = (now < DARKENS + DARK + CLEARS.max(SPARED)).then_some(now);
    if was < DARKENS && now >= DARKENS {
        // What one stood on may have gone: the ship's deck, a boat. Ground that has yet to come is waited for in `move_player`.
        let stands = |feet: &Vec3| {
            let from = *feet + Vec3::Y * 0.5;
            !firm.at(*feet) || space.cast_ray(from, Dir3::NEG_Y, 2.5, true, &SpatialQueryFilter::from_excluded_entities([me])).is_some()
        };
        let feet = player.calm.filter(stands).unwrap_or(Vec3::from(area.spawn.pos) + Vec3::Y * 0.1);
        info!("down: wakes up at {feet:.1}");
        *motion = Motion::standing_at(feet + Vec3::Y * 0.05);
        *mode = MoveMode::Walk;
        *swim = Swim::No;
        moves.stop();
        (player.previous, player.soon) = (motion.pos, None);
        let away = health.away;
        *health = Health::default();
        (health.spared, health.away) = (true, away);
    }
}

/// 0 is as ever, 1 is black.
fn dark(since: f32) -> f32 {
    if since < DARKENS { since / DARKENS } else { 1.0 - ((since - DARKENS - DARK) / CLEARS).clamp(0.0, 1.0) }
}

fn tell(faint: Res<Faint>, health: Query<&Health, With<Player>>, mut ui: MessageWriter<ToUi>, mut told: Local<Option<[f32; 2]>>) {
    let now = [health.single().map_or(1.0, Health::left), faint.0.map_or(0.0, dark)];
    if *told != Some(now) {
        *told = Some(now);
        ui.write(ToUi::Health { left: now[0], dark: now[1] });
    }
}

/// Tells the interface what has just hurt, and from which side. What cost nothing, because one is spared, is no harm.
fn felt(mut harms: MessageReader<Harm>, player: Single<(Entity, &Health), With<Player>>, camera: Single<&Transform, With<PlayerCamera>>, mut had: Local<f32>, mut ui: MessageWriter<ToUi>) {
    let (me, health) = *player;
    let from = harms.read().filter(|h| h.on == me).last().and_then(|h| h.from);
    let lost = std::mem::replace(&mut *had, health.left()) - health.left();
    if lost > 0.0 {
        let side = from.map_or(0.0, |at| (at - camera.translation).with_y(0.0).normalize_or_zero().dot(*camera.right()));
        ui.write(ToUi::Hurt { much: lost, side });
    }
}

fn tools(_: &World) -> Vec<Tool> {
    vec![
        Tool::moved("Can't Be Hurt", "Nothing hurts any more, until this is off again or the game ends.", |w| if w.resource::<Safe>().0 { "on" } else { "off" }.into(), |w, _| {
            let mut safe = w.resource_mut::<Safe>();
            safe.0 = !safe.0;
        }),
        Tool::button("Hurt Me a Little", "Takes a third, to see the bar go down and fill up again. Three times quickly, and you wake up elsewhere. Not while flying free.", |w| {
            let me = w.query_filtered::<Entity, With<Player>>().single(w);
            if let Ok(on) = me {
                w.write_message(Harm { on, much: 34.0, kind: Kind::Trial, from: None });
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_costs_nothing_a_cliff_everything_and_water_breaks_it() {
        assert_eq!(fall_costs(5.4, 0.0, FALLS), 0.0);
        let some = fall_costs(22.0, 0.0, FALLS);
        assert!(some > 20.0 && some < 80.0, "{some}");
        assert_eq!(fall_costs(40.0, 0.0, FALLS), 100.0);
        assert_eq!(fall_costs(40.0, 1.2, FALLS), 0.0);
        assert!(fall_costs(22.0, 0.5, FALLS) < some);
    }

    #[test]
    fn the_course_costs_nothing() {
        let hardest = crate::world::course::hardest_landing();
        let begins = Feel::of_the_file().get("health.fall_begins", FALLS[0]);
        assert!(hardest > 10.0 && hardest < begins, "one lands at {hardest:.1} m/s, and it hurts from {begins}");
    }

    #[test]
    fn it_is_black_when_one_is_put_elsewhere() {
        assert_eq!((dark(0.0), dark(DARKENS), dark(DARKENS + DARK), dark(DARKENS + DARK + CLEARS)), (0.0, 1.0, 1.0, 0.0));
    }

    /// Two parameters that want the same thing stop the game only when it starts: so it is asked here.
    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(falling).initialize(&mut world);
        _ = IntoSystem::into_system(landed).initialize(&mut world);
        _ = IntoSystem::into_system(spare).initialize(&mut world);
        _ = IntoSystem::into_system(remember).initialize(&mut world);
        _ = IntoSystem::into_system(wake).initialize(&mut world);
        _ = IntoSystem::into_system(tell).initialize(&mut world);
        _ = IntoSystem::into_system(felt).initialize(&mut world);
    }
}
