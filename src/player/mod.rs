//! The player: what they ask for (`input`), how the body moves (`motion`), and
//! what they see (`camera`).

mod arrive;
mod camera;
pub mod harm;
mod input;
pub mod motion;
pub mod climb;
pub mod movement;
pub mod moves;
pub mod outside;
pub mod neck;
mod runs;
pub mod slips;
pub mod swim;
mod through;
pub mod under;

use avian3d::math::{ToF32Precision, ToRealPrecision};
use avian3d::prelude::*;
use bevy::prelude::*;

pub use camera::{CameraSystems, EYE_HEIGHT, Jar, Outlook, Stoop, PlayerCamera, light_grid};
pub use input::{IntentSystems, PlayerIntent};

use crate::area::{CurrentArea, InArea};
use crate::messages::{ToGame, ToUi};
use crate::state::AppState;
use crate::switches::Switches;
use crate::world::see_through::Portals;
use crate::world::tide::Tide;
use crate::world::tiles::{CEILING, Firm};
use crate::world::water::Sea;
use motion::{HALF_HEIGHT, Motion, Solids};
use moves::{Ask, Both, Flow, Moves};
use swim::Swim;
use under::Under;

const FLY_SPEED: f32 = 10.5;
const FLY_FAST_SPEED: f32 = 22.0;
/// Whoever is put down somewhere is put down no deeper than this.
const WADE_DEPTH: f32 = 0.85;
/// Stands in for the water level where there is none.
const NO_SEA: f32 = -200.0;
/// Further below the sea than this is through the bottom of the world.
const LOST_DEPTH: f32 = 40.0;
/// Whoever fell through the land goes back to where they last stood if it is no further than this.
const NEAR: f32 = 30.0;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMode {
    Walk,
    Fly,
    /// Sitting in a boat, which decides where the body is: `world/boat.rs`.
    Row,
    /// Sitting on something: `world/seats.rs`.
    Sit,
    /// In the ship, or on her ladder: `world/ship.rs`.
    Ride,
    /// In the cannon: `world/cannon.rs`.
    Barrel,
}

/// Somewhere past the edge of the area where the player was set down. They can
/// walk about near it.
#[derive(Resource, Default)]
pub struct Camp(pub Option<Vec3>);

/// How far from there, in metres.
const CAMP: f32 = 24.0;

impl MoveMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Walk => "Walk",
            Self::Fly => "Free-Fly",
            Self::Row => "Row",
            Self::Sit => "Sit",
            Self::Ride => "Ship",
            Self::Barrel => "Cannon",
        }
    }
}

/// Seconds one stands and waits for ground that should be there.
const LONGEST_WAIT: f32 = 10.0;

#[derive(Component, Default)]
pub struct Player {
    /// Body position one fixed tick ago, as if standing up, for smooth drawing between ticks.
    previous: Vec3,
    /// Feet position of the last safe, dry, solid footing.
    safe_feet: Vec3,
    /// Where one wakes up again: the last place where nothing hurt for a while. And the next one, with how long it has been peaceful.
    calm: Option<Vec3>,
    soon: Option<(Vec3, f32)>,
    /// Seconds spent waiting for the ground to come.
    waited: f32,
    /// When they were last put back on top of the land, in seconds.
    /// When one was last lifted out of the ground, by the game's clock.
    pub caught: f32,
}

/// Who stands still stays where they are, to the last digit. `lerp` weighs both ends and adds them up, and at one and the same place
/// the sum still jumps with `share`: so the eye trembled by a millionth of a metre, and all fine paint had to bear it (note 139).
fn between(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    from + (to - from) * share
}

impl Player {
    /// Where the soles are drawn between two ticks, `share` of the way: as the view does it.
    pub fn drawn_feet(&self, motion: &Motion, share: f32) -> Vec3 {
        self.drawn_body(motion, share) - Vec3::Y * HALF_HEIGHT
    }

    /// The middle of the body in between, as if standing up.
    fn drawn_body(&self, motion: &Motion, share: f32) -> Vec3 {
        between(self.previous, motion.pos + Vec3::Y * (HALF_HEIGHT - motion.half()), share)
    }

    /// Put somewhere else: there at once, not across the land between.
    pub fn arrives(&mut self, motion: &Motion) {
        self.previous = motion.pos + Vec3::Y * (HALF_HEIGHT - motion.half());
    }

    /// The middle of the numbers has moved: `world/origin.rs`.
    pub fn shift(&mut self, off: Vec3) {
        self.previous -= off;
        self.safe_feet -= off;
        self.calm.iter_mut().for_each(|at| *at -= off);
        self.soon.iter_mut().for_each(|(at, _)| *at -= off);
    }
}

/// Moves the body, once per fixed tick.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MoveSystems;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Camp>()
            .add_plugins((input::InputPlugin, camera::CameraPlugin, harm::HarmPlugin, outside::OutsidePlugin, movement::MovementPlugin))
            .add_systems(OnEnter(AppState::Playing), spawn_player)
            .add_systems(
                Update,
                obey_interface
                    .in_set(crate::state::Playing)
                    .before(camera::CameraSystems),
            )
            .add_systems(Update, hints.in_set(crate::state::Playing))
            .init_resource::<climb::Near>()
            .add_systems(FixedUpdate, (climb::look, move_player).chain().in_set(MoveSystems).in_set(crate::state::Playing));
    }
}

fn spawn_player(mut commands: Commands, area: Res<CurrentArea>, mut intent: ResMut<PlayerIntent>) {
    let feet = Vec3::from(area.spawn.pos) + Vec3::Y * 0.1;
    let motion = Motion::standing_at(feet);
    intent.look_along(area.spawn.facing.into());
    commands.spawn((
        InArea,
        Name::new("Player"),
        Player { previous: motion.pos, safe_feet: feet, caught: -10.0, ..default() },
        MoveMode::Walk,
        Swim::No,
        Moves::default(),
        motion,
        Transform::from_translation(motion.pos),
        motion::body_collider(),
        // In the physics world so doors and triggers can notice the player, but
        // moved by `move_player` alone.
        RigidBody::Kinematic,
        CustomPositionIntegration,
    ));
}

fn move_player(
    mut commands: Commands,
    time: Res<Time>,
    area: Res<CurrentArea>,
    water: Sea,
    (camp, portals, climb): (Res<Camp>, Res<Portals>, Res<climb::Near>),
    mut intent: ResMut<PlayerIntent>,
    query: MoveAndSlide,
    (firm, parents, names): (Firm, Query<&ChildOf>, Query<&Name>),
    switches: Res<Switches>,
    (mut was_low, mut on_foot): (Local<bool>, Local<bool>),
    player: Single<(Entity, &MoveMode, &mut Swim, &mut Moves, &mut Player, &mut Motion, &mut Transform)>,
) {
    let (entity, mode, mut swim, mut moves, mut player, mut motion, mut transform) = player.into_inner();
    // With no sea, only a fall out of the world counts as lost.
    let sea = water.level().unwrap_or(NO_SEA);
    motion.limbs = area.recipes.moves.limbs();
    if !switches.on("rounds_corners") {
        motion.limbs.head_rounds = 0.0;
    }
    motion.limbs.trunk_rounds = switches.on("rounds_trunks");
    let before = *motion;
    // Whoever rows gets out with a jump: `world/boat.rs` takes that one.
    let jump = *mode != MoveMode::Row && std::mem::take(&mut intent.jump);
    let crouch = std::mem::take(&mut intent.crouch);
    player.previous = before.pos + Vec3::Y * (HALF_HEIGHT - before.half());
    if *mode != MoveMode::Walk {
        *on_foot = false;
        motion.up();
        moves.stop();
        swim.set_if_neq(Swim::No);
    }

    match mode {
        MoveMode::Row | MoveMode::Sit | MoveMode::Ride | MoveMode::Barrel => {}
        MoveMode::Fly => {
            let speed = if intent.sprint { FLY_FAST_SPEED } else { FLY_SPEED };
            let wish = intent.fly_direction() * speed * intent.pace;
            motion.pos += wish * time.delta_secs();
            motion.pos.y = motion.pos.y.clamp(sea - 0.5, if area.def.tiles { CEILING } else { 75.0 });
            motion.vel = Vec3::ZERO;
            motion.ground = None;
        }
        // Put down where the ground has yet to come: wait for it, or one falls through the land.
        // Whoever is flung high over it needs none yet, and keeps their speed where they have to wait.
        MoveMode::Walk if !firm.at(motion.pos) && !(motion.flung && firm.height(motion.pos).is_some_and(|h| motion.feet().y > h + 8.0)) => {
            if !motion.flung {
                motion.vel = Vec3::ZERO;
            }
            player.waited += time.delta_secs();
            // It never came: back to where one stood last, and if that is here, to the start.
            if player.waited > LONGEST_WAIT {
                let start = Vec3::from(area.spawn.pos) + Vec3::Y * 0.1;
                let back = if player.safe_feet.distance(motion.feet()) > 1.0 { player.safe_feet } else { start };
                *motion = Motion::standing_at(back + Vec3::Y * 0.05);
                (player.previous, player.waited) = (motion.pos, 0.0);
            }
        }
        MoveMode::Walk => {
            player.waited = 0.0;
            let boughs = motion::boughs_hold(&query.spatial_query, &motion);
            let filter = SpatialQueryFilter::from_excluded_entities([entity]).with_mask(if boughs { !motion::LOOSE } else { !(motion::LOOSE | motion::BOUGH) });
            let (tall, low) = (motion::body_collider(), motion::low_collider());
            let with = |low_now: bool| Solids { query: &query, shape: if low_now { &low } else { &tall }, filter: &filter };
            // Down from flying, or up from a seat: with the feet in the ground, one is stood on it before anything else.
            let net = switches.on("back_on_top") && firm.sheets();
            if net && !std::mem::replace(&mut *on_foot, true)
                && !firm.in_cellar(motion.pos)
                && let Under::Sunk(top) | Under::Below(top) = under::under(&query.spatial_query, &filter, &firm.ground(motion.pos), &motion)
            {
                info!("stood on the ground: feet at {:.2}, it is {top:.2} high", motion.feet());
                *motion = motion.put(motion.feet().with_y(top + 0.05));
                player.previous = motion.pos;
            }
            let surface = water.surface(motion.pos);
            let deep = surface.map_or(0.0, |s| s - motion.feet().y);
            let flow = water.flow(motion.pos.with_y(surface.unwrap_or(motion.pos.y)));
            let quick = switches.on("moves") && *swim == Swim::No && deep < 0.6;
            if !quick {
                moves.stop();
            }
            let both = Both { tall: with(false), low: with(true) };
            let jump = if quick && switches.on("forgiving_jumps") { moves.press(&mut motion, &both, jump, surface, &area.recipes.moves, time.delta()) } else { jump };
            let keeps_on = Flow { keeps: switches.on("keeps_speed"), turns: switches.on("steers_air"), leaps: switches.on("slides_leap"), unders: switches.on("passes_under"), hands: switches.on("quick_hands"), slopes: switches.on("slopes_pay"), walls: switches.on("walls_hold"), rims: switches.on("falls_softly"), through: switches.on("runs_through"), scales: climb.3 && !climb.2 };
            let sprint = if quick && keeps_on.through { moves.runs_on(&motion, intent.hurries(), intent.walk_direction(), &area.recipes.moves, time.delta()) } else { intent.hurries() };
            let ask = Ask { way: intent.walk_direction(), sprint, jump, crouch, air: switches.on("wall_run"), hangs: switches.on("hangs") && !climb.2, climb: climb.0, cable: climb.1, keys: Vec2::new(intent.travel.x, intent.travel.z), flow: keeps_on };
            let moved = quick && moves.advance(&mut motion, &both, ask, &area.recipes.moves, time.delta());
            // Jumping, and water to the chest, bring you up as well.
            if moved {
                if moves.over().is_some() { moves.slip.climbs(motion.feet()) } else { moves.slip.stop() }
            } else if motion.low && (crouch || jump || deep > 0.9) {
                motion.rise(&with(true));
            } else if crouch && motion.ground.is_some() && deep < 0.6 {
                motion.crouch();
            }
            let jump = jump && !before.low;
            let solids = with(motion.low);
            let mut wants = Vec3::ZERO;
            if !moved && (motion.low || !swim::advance(&mut motion, &mut swim, &solids, &intent, jump, surface, flow, time.delta())) {
                let speed = if motion.low { motion.limbs.crouched } else if sprint { motion.limbs.run } else { motion.limbs.walk };
                let wish = intent.walk_direction() * speed * intent.pace * swim::wading(deep) + flow.with_y(0.0) * swim::pushed(deep);
                let wish = if quick { moves::carried(&mut motion, &moves, ask, wish, &area.recipes.moves, time.delta()) } else { wish };
                let slips = if quick && *swim == Swim::No && switches.on("slips_steep") {
                    // What lies under the middle of the body, and whether somebody built it.
                    let (at, up) = (motion.feet() + Vec3::Y * 0.3, motion.ground);
                    let under = || {
                        let hit = query.spatial_query.cast_ray(at.real(), Dir3::NEG_Y, (0.9f32).real(), true, &filter)?;
                        let name = parents.get(hit.entity).ok().and_then(|p| names.get(p.parent()).ok()).or(names.get(hit.entity).ok());
                        Some((hit.normal.f32(), name.is_some_and(|n| slips::nobody_built(n))))
                    };
                    let goes_on = |way: Vec3| {
                        let way = way.with_y(0.0).normalize_or_zero();
                        let below = |i: usize| {
                            let from = motion.feet() + way * (i as f32 * slips::APART) + Vec3::Y * 0.5;
                            query.spatial_query.cast_ray(from.real(), Dir3::NEG_Y, (0.5 + slips::DEEP).real(), true, &filter).map(|hit| hit.distance.f32())
                        };
                        let here = below(0).unwrap_or(0.5);
                        !slips::breaks_off((1..=slips::SPOTS).map(|i| below(i).map(|down| down - here)))
                    };
                    let r = &area.recipes.moves;
                    moves.slip.step(motion.feet(), up, jump || wish.with_y(0.0).length() > 0.05, (r.slips_from, r.slips_hold), under, goes_on, time.delta_secs())
                } else {
                    moves.slip = default();
                    Vec3::ZERO
                };
                motion::advance(&mut motion, &solids, wish + slips, jump, time.delta());
                wants = wish;
                if *swim == Swim::No && quick && switches.on("frees_wedged") && moves.frees(&mut motion, &solids, time.delta()) {
                    info!("was wedged in the air, now at {:.2}", motion.feet());
                }
            }
            if let Some(way) = through::pass(&portals.0, &mut motion, before.vel, wants) {
                let look = way.look(intent.look() * Vec3::NEG_Z);
                intent.look_along(look);
                moves.stop();
                // There at once, not across the land between.
                player.previous = motion.pos + Vec3::Y * (HALF_HEIGHT - motion.half());
            }

            let b = area.layout.bounds;
            let edge = area.def.edge_margin;
            let inside = Vec3::new(motion.pos.x.clamp(b.min_x + edge, b.max_x - edge), motion.pos.y, motion.pos.z.clamp(b.min_z + edge, b.max_z - edge));
            motion.pos = match camp.0 {
                Some(camp) if inside != motion.pos => {
                    let out = (motion.pos - camp).with_y(0.0);
                    let kept = camp.with_y(motion.pos.y) + out.clamp_length_max(CAMP);
                    // Whichever is nearer: home, or the ship.
                    if kept.distance(motion.pos) < inside.distance(motion.pos) { kept } else { inside }
                }
                _ => inside,
            };

            let feet = motion.feet();
            let at = if net && !firm.in_cellar(motion.pos) { under::under(&query.spatial_query, &filter, &firm.ground(motion.pos), &motion) } else { Under::No };
            if let Under::Sunk(top) | Under::Below(top) = at {
                // Straight up out of the ground; from below it, back to where one stood, if that is near.
                // Not there twice in a row: that place may have sunk under the land itself.
                let again = std::mem::replace(&mut player.caught, time.elapsed_secs()) > time.elapsed_secs() - 1.5;
                let near = matches!(at, Under::Below(_)) && !again && player.safe_feet.xz().distance(feet.xz()) < NEAR;
                let back = if near { player.safe_feet } else { feet.with_y(top) };
                info!("back on top: {at:?}, feet at {feet:.2}, now at {back:.2}");
                *motion = motion.put(back + Vec3::Y * 0.05);
                moves.stop();
                swim.set_if_neq(Swim::No);
                player.previous = motion.pos;
            } else if feet.y < sea - LOST_DEPTH {
                // The tide may have covered it since.
                if player.safe_feet.y < sea - WADE_DEPTH {
                    player.safe_feet = Vec3::from(area.spawn.pos) + Vec3::Y * 0.1;
                }
                *motion = Motion::standing_at(player.safe_feet + Vec3::Y * 0.05);
                player.previous = motion.pos;
            } else if motion.ground.is_some() && feet.y > sea {
                player.safe_feet = feet;
            }
        }
    }
    // Into the tent's hall or out of it. Both ends of the step move, so that the eye glides on.
    let by = firm.tent_takes(motion.pos);
    if by != Vec3::ZERO {
        motion.pos += by;
        player.previous += by;
        info!("through the tent's opening, {:.2} m", by.y);
    }
    if *was_low != motion.low {
        *was_low = motion.low;
        // Not by `&mut Collider`: `query` reads everybody's, and Bevy refuses both in one system.
        commands.entity(entity).try_insert(if motion.low { motion::low_collider() } else { motion::body_collider() });
    }
    transform.translation = motion.pos;
}

/// What the page says can be done here.
fn hints(player: Single<&Swim, With<Player>>, moves: Single<&Moves>, motion: Single<&Motion>, mut ui: MessageWriter<ToUi>, mut told: Local<Option<&'static str>>) {
    let now = player.says().or((motion.low && !moves.bent()).then_some("low"));
    if *told != now {
        *told = now;
        ui.write(ToUi::Body { state: now });
    }
}

/// Somebody on the way to a spot where the ground is not there yet: `ToGame::Stand`.
struct Waits {
    request: ToGame,
    /// Frames before giving up, and for how many the ground has been there.
    left: u32,
    solid: u32,
    /// Where to go back to if there is nowhere to stand.
    back: (Motion, MoveMode),
}

/// Requests from the pause menu and the page around the game.
fn obey_interface(
    mut requests: MessageReader<ToGame>,
    area: Res<CurrentArea>,
    tide: Res<Tide>,
    space: SpatialQuery,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    mut intent: ResMut<PlayerIntent>,
    player: Single<(Entity, &mut Player, &mut Motion, &mut MoveMode, &mut Swim)>,
    mut ui: MessageWriter<ToUi>,
    firm: Firm,
    mut waits: Local<Option<Waits>>,
) {
    let (me, mut player, mut motion, mut mode, mut swim) = player.into_inner();
    let mut toggle = std::mem::take(&mut intent.toggle_mode);
    let asked: Vec<ToGame> = requests.read().cloned().collect();
    // Whoever asks to go elsewhere meanwhile does not go there any more.
    if asked.iter().any(|r| matches!(r, ToGame::Teleport { .. } | ToGame::Stand { .. } | ToGame::ReturnToSpawn)) {
        *waits = None;
    }
    let again = waits.as_ref().map(|w| w.request.clone());
    for request in asked.iter().chain(&again) {
        if matches!(request, ToGame::Teleport { .. } | ToGame::Stand { .. } | ToGame::ReturnToSpawn) {
            *swim = Swim::No;
        }
        match request {
            ToGame::ToggleMode => toggle = !toggle,
            // Out of a boat or the ship you step with E, or fly.
            ToGame::Mode { fly: false } if matches!(*mode, MoveMode::Row | MoveMode::Ride) => {}
            ToGame::Mode { fly } => *mode = if *fly { MoveMode::Fly } else { MoveMode::Walk },
            ToGame::Teleport { pos, target, walk } => {
                // A bookmark stores where the eye was.
                let eye = Vec3::from(*pos);
                *motion = Motion::standing_at(eye - Vec3::Y * camera::EYE_HEIGHT);
                *mode = if *walk { MoveMode::Walk } else { MoveMode::Fly };
                intent.look_towards(eye, (*target).into());
                player.previous = motion.pos;
            }
            ToGame::Stand { x, z, look } => {
                let (b, edge) = (area.layout.bounds, area.def.edge_margin);
                let (in_x, in_z) = (x.clamp(b.min_x + edge, b.max_x - edge), z.clamp(b.min_z + edge, b.max_z - edge));
                let sea = tide.level(&area).unwrap_or(NO_SEA);
                // The ground there comes when somebody is there, so go ahead and wait above it.
                let there = Vec3::new(in_x, motion.pos.y, in_z);
                if waits.is_none() && !firm.at(there) {
                    *waits = Some(Waits { request: request.clone(), left: 600, solid: 0, back: (*motion, *mode) });
                }
                if let Some(w) = waits.as_mut() {
                    w.left -= 1;
                    w.solid = if firm.at(there) { w.solid + 1 } else { 0 };
                    let high = firm.height(there).map_or(motion.pos.y, |h| h.max(sea) + 3.0);
                    *motion = Motion::standing_at(there.with_y(high));
                    *mode = MoveMode::Fly;
                    player.previous = motion.pos;
                    // Solid, and the rest round it, and known to what looks for a place to stand.
                    if w.solid < 12 && w.left > 0 {
                        continue;
                    }
                }
                let back = waits.take().map(|w| w.back);
                // What is solid is a part of the thing that has the name.
                let land = |part: Entity| parents.get(part).ok().and_then(|p: &ChildOf| names.get(p.parent()).ok()).is_some_and(|n| n.as_str() == "Ground");
                let Some(feet) = arrive::stand(&space, &land, me, in_x, in_z, sea - WADE_DEPTH + 0.1) else {
                    ui.write(ToUi::Answer { text: format!("There is nowhere to stand near {in_x:.1} {in_z:.1}."), ok: false });
                    if let Some((was, how)) = back {
                        (*motion, *mode) = (was, how);
                        player.previous = motion.pos;
                    }
                    continue;
                };
                *motion = Motion::standing_at(feet + Vec3::Y * 0.05);
                *mode = MoveMode::Walk;
                if let Some(look) = look {
                    intent.look_along((*look).into());
                }
                player.previous = motion.pos;
                let edge = if (in_x, in_z) == (*x, *z) { "" } else { " That is as far as the world goes." };
                ui.write(ToUi::Answer { text: format!("At {:.1} {:.1}, height {:.1}.{edge}", feet.x, feet.z, feet.y), ok: true });
            }
            ToGame::ReturnToSpawn => {
                *motion = Motion::standing_at(Vec3::from(area.spawn.pos) + Vec3::Y * 0.1);
                *mode = MoveMode::Walk;
                intent.look_along(area.spawn.facing.into());
                player.previous = motion.pos;
            }
            _ => {}
        }
    }
    if toggle {
        *mode = match *mode {
            MoveMode::Walk | MoveMode::Row | MoveMode::Sit | MoveMode::Ride | MoveMode::Barrel => MoveMode::Fly,
            MoveMode::Fly => MoveMode::Walk,
        };
    }
}
