//! Trees that the ship runs into break (note 99). A trunk that gives way costs her speed, by its thickness; one that is too
//! thick for her stops her, as before. The tree snaps at the height of the blow (`snap.rs`), its top falls away from her,
//! crown first, and lies there; the stump stays. Whole again after a new start and by "Mend Everything". Switch: `trees_break`.
//!
//! The fall is worked out here and not by the physics: so a top never pushes the ship into the ground, never shuts anybody in,
//! and once it lies it costs nothing. It is solid only when nobody is in its way any more.

use std::f32::consts::PI;
use std::sync::{Arc, OnceLock};

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

use super::flight::Craft;
use super::grove::{ALL, Growing};
use super::layers::Layer;
use super::lights::SHADOW_ONLY;
use super::loose::Loose;
use super::orders::{Free, is_a, put};
use super::origin::Shifted;
use super::painted::{Painted, dressed};
use super::ship::Ship;
use super::snap::{Halves, Whole, snap};
use super::tiles::{Firm, unseen};
use super::timber::{self, Timber};
use super::water::Sea;
use super::{Dust, pseudo_rand};
use crate::area::{CurrentArea, InArea};
use crate::messages::{ToGame, ToUi};
use crate::player::PlayerCamera;
use crate::player::motion::Motion;
use crate::state::AppState;
use crate::switches::Switches;

/// Half a trunk's thickness at its foot, metres: from here on it stands whatever hits it. The redwoods and the old oaks.
pub(super) const STANDS: f32 = 0.55;
/// Metres a second the ship loses to a trunk, times the square of half its thickness: `trees.break_costs`.
pub const COSTS: f32 = 40.0;
/// Slower than this she only leans on it.
const PUSHES: f32 = 2.0;
/// How far ahead of her a trunk must have given way, or she would run into what is solid of it.
const AHEAD: f32 = 0.6;
/// So high up a top does not stay on its stump.
const HOLDS: f32 = 1.1;
/// So many tops lie about; then the one furthest off goes.
const MOST: usize = 14;
/// And so many stumps stand.
const STUMPS: usize = 24;
/// Metres within which any of it is drawn, and within which the finest shape is.
const SEEN: f32 = 150.0;
const FINE: f32 = 16.0;
const GRAVITY: f32 = 9.81;
/// Where the ground is asked for, along the way it falls: so many places.
const ASKED: usize = 20;

/// The ship went through a trunk.
#[derive(Message, Debug, Clone, Copy)]
pub(super) struct Rammed {
    pub tree: IVec2,
    /// Where, and which way and how fast she went.
    pub at: Vec3,
    pub way: Vec3,
    pub hard: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moment {
    /// How hard, 0 to 1, and the seconds until it lands.
    Cracks { force: f32, takes: f32 },
    /// Its crown hits the ground, so many metres a second fast at the tip.
    Lands { fast: f32 },
    /// All is still.
    Lies,
}

/// A tree breaks, lands and lies: for the sounds (claude-5).
#[derive(Message, Debug, Clone, Copy)]
pub struct Felled {
    /// The break; later the middle of the crown.
    pub at: Vec3,
    pub what: Moment,
    /// Metres of what falls, and half the thickness of the trunk at the break.
    pub tall: f32,
    pub thick: f32,
    pub needles: bool,
}

/// The way down. Heights are those of the world, the rest is counted from the stump along the way it falls.
#[derive(Clone, Debug)]
struct Fall {
    /// How far its lower end has slid, and how high that is.
    out: f32,
    high: f32,
    sinks: f32,
    /// From upright, and how fast that grows.
    lean: f32,
    turns: f32,
    /// Its lower end has left the stump.
    free: bool,
    tall: f32,
    thick: f32,
    /// From here on, from the break, there is a crown, that wide: it cushions.
    bare: f32,
    wide: f32,
    /// The ground, from the stump on in even steps this far.
    ground: Vec<f32>,
    step: f32,
    landed: bool,
    /// It has come to rest, and for so many seconds.
    rests: bool,
    still: f32,
}

impl Fall {
    fn ground(&self, out: f32) -> f32 {
        let at = (out / self.step).clamp(0.0, (self.ground.len() - 1) as f32);
        let k = (at as usize).min(self.ground.len() - 2);
        self.ground[k].lerp(self.ground[k + 1], at - k as f32)
    }

    /// Whether it would be in the ground, leaning so far.
    fn touches(&self, lean: f32) -> bool {
        let (sin, cos) = lean.sin_cos();
        (2..=12).any(|k| {
            let along = self.tall * k as f32 / 12.0;
            // Boughs give way to about a quarter of their length.
            let crown = if along > self.bare { self.wide * 0.25 * ((self.tall - along) / (self.tall - self.bare).max(0.1)).clamp(0.15, 1.0) } else { 0.0 };
            self.high + along * cos < self.ground(self.out + along * sin) + crown.max(self.thick * (1.0 - 0.7 * along / self.tall))
        })
    }

    fn go(&mut self, dt: f32) -> Option<Moment> {
        if self.rests {
            self.still += dt;
            return None;
        }
        // A pole that tips over, and a crown that brakes it.
        self.turns += 1.5 * GRAVITY / self.tall * self.lean.sin().max(0.04) * dt;
        self.turns -= self.turns * self.turns.abs() * 0.22 * dt;
        self.lean += self.turns * dt;
        let floor = self.ground(self.out) + self.thick;
        self.free |= self.lean > 0.75 && self.high - floor > HOLDS || self.lean > 1.0 && self.high - floor > HOLDS * 0.7;
        if self.free && self.high > floor {
            self.sinks += GRAVITY * dt;
            self.high = (self.high - self.sinks * dt).max(floor);
            self.out += 1.3 * dt;
        } else if self.free {
            self.sinks = 0.0;
            self.high = floor;
        }
        let mut lands = None;
        if self.touches(self.lean) {
            let fast = self.turns * self.tall;
            for _ in 0..600 {
                if self.lean <= 0.0 || !self.touches(self.lean) {
                    break;
                }
                self.lean -= 0.004;
            }
            if !self.landed {
                self.landed = true;
                lands = Some(Moment::Lands { fast });
            }
            // It springs back a little from its boughs.
            let hops = self.turns > 0.25;
            self.turns = if hops { -self.turns * 0.16 } else { 0.0 };
            // Its lower end may still be on its way down.
            self.rests = !hops && (!self.free || self.high <= self.ground(self.out) + self.thick + 0.001);
        }
        self.lean = self.lean.clamp(0.0, PI * 0.9);
        lands
    }

    fn lies(&self) -> bool {
        self.still > 0.4
    }

    /// Seconds until it lands, if nothing comes between.
    fn takes(&self) -> f32 {
        let mut it = self.clone();
        (1..600).find(|_| it.go(1.0 / 40.0).is_some()).unwrap_or(120) as f32 / 40.0
    }
}

/// The part that fell, or falls.
#[derive(Component)]
struct Top {
    /// The break on the stump, and which way it goes from there: level, and of length one.
    from: Vec3,
    way: Vec3,
    /// How the tree stood, and the break in its own space.
    stood: Quat,
    size: f32,
    middle: Vec3,
    fall: Option<Fall>,
    needles: bool,
    tufts: Vec<Handle<Mesh>>,
    leaf: Handle<Painted>,
    tall: f32,
    thick: f32,
    /// From one end to the other, once it lies.
    lies: Option<(Vec3, Vec3)>,
}

impl Top {
    fn place(&self, fall: &Fall) -> Transform {
        let axis = Vec3::Y.cross(self.way).normalize_or(Vec3::X);
        let rotation = Quat::from_axis_angle(axis, fall.lean) * self.stood;
        let end = (self.from + self.way * fall.out).with_y(fall.high);
        Transform { translation: end - rotation * (self.middle * self.size), rotation, scale: Vec3::splat(self.size) }
    }

    /// So far along the trunk from the break.
    fn along(&self, fall: &Fall, far: f32) -> Vec3 {
        (self.from + self.way * (fall.out + far * fall.lean.sin())).with_y(fall.high + far * fall.lean.cos())
    }
}

/// Anything of a felled tree, so that all of it can be taken away.
#[derive(Component)]
struct Remains;

#[derive(Component)]
struct Stump;

/// It will be solid from here to there and so thick, once nobody is in the way.
#[derive(Component)]
struct Hardens(Vec3, Vec3, f32);

/// A tuft in the air, and then on the ground.
#[derive(Component)]
struct Tuft {
    vel: Vec3,
    spin: Vec3,
    left: f32,
    floor: f32,
}

struct Coming {
    /// Empty until the tree is cut.
    cut: Arc<OnceLock<Option<Halves>>>,
    what: Rammed,
    paints: Vec<(usize, Handle<Painted>, bool)>,
    needles: bool,
}

/// What is being cut, and the paint of fresh wood.
#[derive(Resource, Default)]
struct Yard {
    /// Hit and not begun with: one tree in each picture, for copying its shapes takes a while and a wing may break three at once.
    waiting: std::collections::VecDeque<Rammed>,
    coming: Vec<Coming>,
    fresh: Option<Handle<Painted>>,
    /// The leaves have been shown behind the curtain: `sample`.
    leaves: bool,
}

/// Shown once behind the curtain, so that the graphics card's program for it is there when the first tree breaks.
#[derive(Component)]
struct Sample;

pub struct FellingPlugin;

impl Plugin for FellingPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Rammed>()
            .add_message::<Felled>()
            .init_resource::<Yard>()
            .add_systems(OnEnter(AppState::Loading), |mut yard: ResMut<Yard>| *yard = default())
            .add_systems(Update, sample.run_if(resource_exists::<Growing>.and_then(resource_exists::<CurrentArea>)))
            .add_systems(
                Update,
                (scene, asked, begin, put_up, fall, harden, clear_away, flutter, load, mend)
                    .chain()
                    .run_if(in_state(AppState::Playing).and_then(resource_exists::<Growing>).and_then(resource_exists::<CurrentArea>)),
            );
    }
}

/// How fast she must go into a trunk so thick, and what it costs her, in metres a second.
fn costs(thick: f32, by: f32) -> (f32, f32) {
    let lost = by * thick * thick;
    (PUSHES + lost * 1.2, lost)
}

/// A trunk she goes through: whose, where, how fast she went against it, what it costs her, and how she goes on.
struct Through {
    tree: IVec2,
    at: Vec3,
    into: f32,
    lost: f32,
    way: Vec3,
}

/// On her way from `came` to where she is now: the trunks that cannot hold her. She is slower by each.
/// With each ball of wood comes half the thickness of its trunk at the foot: where boughs meet a ball is far thicker than the trunk.
fn through(craft: &mut Craft, came: Vec3, trunks: &[(IVec2, Vec4, f32)], by: f32) -> Vec<Through> {
    let turn = craft.attitude();
    let on = craft.vel.normalize_or_zero();
    let to = craft.pos + on * AHEAD;
    let steps = (to.distance(came) / 0.25).ceil().clamp(1.0, 16.0);
    let mut met: Vec<Through> = vec![];
    for k in 1..=steps as usize {
        let pos = came.lerp(to, k as f32 / steps);
        // Of each tree, where she goes against it hardest: the first touch may only graze it, and a step on she is full into it.
        let mut now: Vec<(IVec2, Vec4, f32, f32)> = vec![];
        for (tree, ball, foot) in trunks.iter().filter(|t| !met.iter().any(|m| m.tree == t.0)) {
            let Some((out, _)) = timber::touches(pos, turn, *ball) else { continue };
            let into = -craft.vel.dot(out.with_y(out.y * 0.3).normalize_or_zero());
            match now.iter_mut().find(|n| n.0 == *tree) {
                Some(n) if n.2 >= into => (),
                Some(n) => *n = (*tree, *ball, into, *foot),
                None => now.push((*tree, *ball, into, *foot)),
            }
        }
        for (tree, ball, into, foot) in now {
            let (need, lost) = costs(ball.w.min(foot), by);
            // Not marked as met: the next step may meet it squarely.
            if into < need {
                if into > 5.0 {
                    info!("ship: a trunk held at {into:.1} of {need:.1} m/s, ball {ball:.2}, foot {foot:.2}");
                }
                continue;
            }
            craft.vel *= (1.0 - lost / craft.vel.length()).max(0.0);
            met.push(Through { tree, at: ball.truncate(), into, lost, way: craft.vel });
        }
    }
    met
}

/// Trunks that cannot hold her give way, and slow her down. Says how hard each blow was and where on her. What stays standing
/// is left to `timber::stop`.
pub(super) fn ram(craft: &mut Craft, came: Vec3, growing: &mut Growing, by: f32, told: &mut MessageWriter<Rammed>) -> Vec<(f32, Vec3)> {
    if !growing.breaks || craft.vel.length() < PUSHES {
        return vec![];
    }
    let trunks = growing.trunks((came + craft.pos) * 0.5, timber::REACH + AHEAD + 1.0);
    let back = craft.attitude().inverse();
    let met = through(craft, came, &trunks, by);
    met.into_iter()
        .map(|t| {
            growing.give_way(t.tree);
            told.write(Rammed { tree: t.tree, at: t.at, way: t.way, hard: t.into });
            (t.lost, back * (t.at - craft.pos))
        })
        .collect()
}

/// She was about to be stopped by this ball. Is it the trunk of a tree that cannot hold her at that speed, it gives way after all:
/// `through` looks ahead before she has met anything else in the same moment, and on 31 December trees that break held her
/// at 39 m/s. Says what it costs her.
pub(super) fn yields(growing: &mut Growing, ball: Vec4, struck: f32, way: Vec3, by: f32, told: &mut MessageWriter<Rammed>) -> Option<f32> {
    if !growing.breaks {
        return None;
    }
    let (tree, _, foot) = growing.trunks(ball.truncate(), 0.5).into_iter().find(|(_, b, _)| b.distance_squared(ball) < 1e-6)?;
    let (need, lost) = costs(ball.w.min(foot), by);
    if struck < need {
        return None;
    }
    info!("ship: a tree gives way late, at {struck:.1} of {need:.1} m/s, ball {ball:.2}, foot {foot:.2}, way {way:.1}");
    growing.give_way(tree);
    told.write(Rammed { tree, at: ball.truncate(), way: way * (1.0 - lost / way.length().max(0.1)).max(0.0), hard: struck });
    Some(lost)
}

type WoodNews = (With<Timber>, Or<(Changed<Timber>, Changed<GlobalTransform>, Changed<ChildOf>)>);

/// The pines that came with the cove, beside the ship's berth, break like the grown ones.
#[allow(clippy::type_complexity)]
fn scene(mut growing: ResMut<Growing>, trees: Query<(Entity, &Timber, &ChildOf, &GlobalTransform)>, names: Query<&Name>, children: Query<&Children>, shapes: Query<(&Mesh3d, &MeshMaterial3d<Painted>)>, news: Query<(), WoodNews>) {
    // Those that came or moved since this last looked, also while it was not asked.
    let news = !news.is_empty();
    if !growing.breaks {
        growing.unsure |= news;
        return;
    }
    if !news && !growing.unsure {
        return;
    }
    let mut unsure = false;
    for (solid, wood, on, at) in &trees {
        let at = at.compute_transform();
        unsure |= !wood.known();
        if wood.foot().is_none() || growing.stands_at(solid, at) || !names.get(on.parent()).is_ok_and(|n| n.starts_with("pine_")) {
            continue;
        }
        let parts = children.get(on.parent()).into_iter().flatten().filter_map(|e| shapes.get(*e).ok().map(|(mesh, paint)| (*e, mesh.0.clone(), paint.0.clone(), *e == solid)));
        let parts: Vec<_> = parts.collect();
        // Its leaves may not have their paint yet.
        if parts.len() > 1 {
            growing.knows(solid, at, wood.clone(), parts);
        } else {
            unsure = true;
        }
    }
    growing.unsure = unsure;
}

fn sample(
    mut commands: Commands,
    area: Res<CurrentArea>,
    (switches, state): (Res<Switches>, Option<Res<State<AppState>>>),
    mut growing: ResMut<Growing>,
    mut yard: ResMut<Yard>,
    mut painted: ResMut<Assets<Painted>>,
    mut meshes: ResMut<Assets<Mesh>>,
    shown: Query<Entity, With<Sample>>,
) {
    growing.breaks = switches.on("trees_break");
    let curtain = unseen(&state);
    if !curtain {
        shown.iter().for_each(|e| commands.entity(e).despawn());
    }
    if curtain && growing.breaks && !yard.leaves {
        // What flies about stands on its own, and falling tops are never faded: the graphics card has another program for that. Until it
        // was there only their shape was drawn, and they flew about black for a second and a half (seen on zion, 31 December).
        for (mesh, paint) in growing.leaves() {
            yard.leaves = true;
            let at = Transform::from_xyz(0.0, -300.0, 0.0).with_scale(Vec3::splat(0.01));
            let part = (Mesh3d(mesh), MeshMaterial3d(paint), at, Visibility::default(), bevy::camera::visibility::NoFrustumCulling);
            commands.spawn(((InArea, Layer::Trees, Sample, NotShadowCaster), part.clone()));
            commands.spawn(((InArea, Layer::Trees, Sample), part, VisibilityRange::abrupt(0.0, 9000.0)));
        }
    }
    if yard.fresh.is_some() || !growing.breaks {
        return;
    }
    let mut paint = dressed("PBR_DockPlanks", StandardMaterial::default(), &area);
    // Torn open just now: neither silvered nor scrubbed.
    paint.base.base_color = Color::linear_rgb(0.30, 0.175, 0.075);
    let paint = painted.add(paint);
    yard.fresh = Some(paint.clone());
    // Switched on while one plays, the first break may show a moment late.
    if !curtain {
        return;
    }
    let mesh = Mesh::from(Cuboid::from_length(0.2)).with_duplicated_vertices();
    commands.spawn(((InArea, Sample, bevy::camera::visibility::NoFrustumCulling), Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::from_xyz(0.0, -300.0, 0.0), Visibility::default(), VisibilityRange::abrupt(0.0, 4000.0)));
}

/// From the Dev page, and for the walks: what stands near falls, away from whoever asks.
fn asked(mut asked: MessageReader<ToGame>, camera: Single<&Transform, With<PlayerCamera>>, mut growing: ResMut<Growing>, tops: Query<&Top>, yard: Res<Yard>, mut told: MessageWriter<Rammed>, mut ui: MessageWriter<ToUi>) {
    for ask in asked.read() {
        match ask {
            ToGame::Fell { within } => {
                let eye = camera.translation;
                let mut near = growing.trunks(eye, *within);
                near.sort_by(|a, b| (a.1.y - eye.y).abs().total_cmp(&(b.1.y - eye.y).abs()));
                let mut many = 0;
                for (tree, ball, _) in near {
                    if !growing.breaks || growing.gave_way(tree) {
                        continue;
                    }
                    growing.give_way(tree);
                    many += 1;
                    let at = ball.truncate();
                    told.write(Rammed { tree, at, way: (at - eye).with_y(0.0).normalize_or(Vec3::X) * 12.0, hard: 12.0 });
                }
                let text = match many {
                    0 => "No tree here that would fall.".to_string(),
                    1 => "One tree falls.".to_string(),
                    _ => format!("{many} trees fall."),
                };
                ui.write(ToUi::Answer { text, ok: many > 0 });
            }
            ToGame::Tops => {
                let moving = tops.iter().filter(|t| t.fall.is_some()).count() + yard.coming.len() + yard.waiting.len();
                let still = if moving == 0 { "all lie still".to_string() } else { format!("{moving} still fall") };
                ui.write(ToUi::Answer { text: format!("{} trees are down, {still}.", tops.iter().len()), ok: moving == 0 });
            }
            _ => (),
        }
    }
}

/// The tree is cut beside the pictures. Until that is done, two or three of them, it stands there as it was.
fn begin(mut hits: MessageReader<Rammed>, mut growing: ResMut<Growing>, meshes: Res<Assets<Mesh>>, mut yard: ResMut<Yard>) {
    yard.waiting.extend(hits.read().copied());
    if let Some(hit) = yard.waiting.pop_front() {
        // Its square is being made anew: it stands, or nobody could touch it any more though it is drawn.
        let Some((at, levels, needles)) = growing.shapes_of(hit.tree) else {
            growing.stands_again(hit.tree);
            return;
        };
        let (mut parts, mut paints) = (vec![], vec![]);
        for (level, mesh, paint, bark) in levels {
            // Not here any more: it stands as it stood.
            let Some(mesh) = meshes.get(&mesh) else { continue };
            parts.push(Whole { mesh: mesh.clone(), bark });
            paints.push((level, paint, bark));
        }
        if parts.is_empty() {
            growing.stands_again(hit.tree);
            return;
        }
        let (size, seed) = (at.scale.x, (hit.tree.x as u32).wrapping_mul(31) ^ hit.tree.y as u32);
        let high = ((hit.at.y - at.translation.y) / size).max(0.35);
        // On a thread of its own: beside the pictures so much waits while she flies fast, squares and shapes, that the tree
        // stood for two seconds more after the blow (seen 30 December).
        let cut = Arc::new(OnceLock::new());
        let to = cut.clone();
        let work = move || {
            let since = std::time::Instant::now();
            // Under load it comes late: with this a walk shows that the ship does not mind.
            #[cfg(feature = "autotest")]
            if let Some(late) = std::env::var("MINDTIDE_LATE_CUT").ok().and_then(|s| s.parse().ok()) {
                std::thread::sleep(std::time::Duration::from_secs_f32(late));
            }
            drop(to.set(snap(&parts, high, 0.15, seed)));
            info!("a tree is cut, in {:.0} ms", since.elapsed().as_secs_f32() * 1000.0);
        };
        if std::thread::Builder::new().name("cut".into()).spawn(work).is_err() {
            growing.stands_again(hit.tree);
            return;
        }
        yard.coming.push(Coming { cut, what: hit, paints, needles });
    }
}

fn put_up(
    mut commands: Commands,
    mut growing: ResMut<Growing>,
    mut yard: ResMut<Yard>,
    mut meshes: ResMut<Assets<Mesh>>,
    (firm, space, sea, ships): (Firm, SpatialQuery, Sea, Query<Entity, With<Ship>>),
    mut told: MessageWriter<Felled>,
) {
    let Yard { coming, fresh, .. } = &mut *yard;
    let mut done = vec![];
    coming.retain_mut(|c| {
        // The thread holds it a moment longer than it needs it; one tree in each picture.
        let Some(cut) = Arc::get_mut(&mut c.cut).filter(|_| done.is_empty()) else { return true };
        // The thread is gone. Did it leave nothing, it came to grief, and the tree stands.
        done.push((cut.take().flatten(), c.what, std::mem::take(&mut c.paints), c.needles));
        false
    });
    for (halves, hit, paints, needles) in done {
        let Some((stood, ..)) = growing.shapes_of(hit.tree) else {
            growing.stands_again(hit.tree);
            continue;
        };
        let Some(halves) = halves.filter(|h| h.tall > 0.8) else {
            growing.stands_again(hit.tree);
            continue;
        };
        let roots = growing.roots_of(hit.tree);
        growing.fell(hit.tree, &mut commands);
        let size = stood.scale.x;
        let from = stood.transform_point(halves.middle);
        let seed = (hit.tree.x as u32).wrapping_mul(131) ^ hit.tree.y as u32;
        // Away from her, and a little to whichever side.
        let level = hit.way.with_y(0.0).normalize_or(Vec3::X);
        let way = Quat::from_rotation_y((pseudo_rand(seed) - 0.5) * 0.9) * level;
        let tall = halves.tall * size;
        let thick = halves.thick * size;
        let step = (tall + 4.0) / (ASKED - 1) as f32;
        let mut solid = SpatialQueryFilter::from_mask(LayerMask::DEFAULT);
        solid.excluded_entities.extend(ships.iter());
        let ground: Vec<f32> = (0..ASKED)
            .map(|k| {
                let at = from + way * (k as f32 * step);
                let high = if firm.tiled(at) { firm.drawn(at) } else { None };
                let high = high.or_else(|| space.cast_ray(at + Vec3::Y * 2.0, Dir3::NEG_Y, 60.0, true, &solid).map(|h| at.y + 2.0 - h.distance)).unwrap_or(stood.translation.y);
                // On the water it swims.
                high.max(sea.level().map_or(f32::MIN, |l| l - 0.3))
            })
            .collect();
        let fall = Fall {
            out: 0.0,
            high: from.y,
            sinks: 0.0,
            lean: 0.05,
            // The blow gives it a start.
            turns: (hit.hard * 0.35 / tall).min(1.1),
            free: false,
            tall,
            thick,
            bare: ((halves.leaves - halves.middle.y) * size).clamp(0.0, tall * 0.8),
            wide: halves.wide * size,
            ground,
            step,
            landed: false,
            rests: false,
            still: 0.0,
        };
        let force = (hit.hard / 40.0).clamp(0.2, 1.0);
        let takes = fall.takes();
        info!("a tree broke {:.1} m up, {:.2} m thick: {tall:.1} m of it fall for {takes:.1} s", from.y - stood.translation.y, thick * 2.0);
        told.write(Felled { at: from, what: Moment::Cracks { force, takes }, tall, thick, needles });

        let leaf = paints.iter().find(|p| !p.2).or(paints.first()).map(|p| p.1.clone()).unwrap_or_default();
        let tufts: Vec<Handle<Mesh>> = halves.tufts.into_iter().map(|m| meshes.add(m)).collect();
        let top = Top { from, way, stood: stood.rotation, size, middle: halves.middle, fall: Some(fall), needles, tufts, leaf, tall, thick, lies: None };
        let place = top.place(top.fall.as_ref().unwrap());
        let foot = stood.translation;
        blow_about(&mut commands, &top, from + Vec3::Y * (tall * 0.35), halves.wide * size, foot.y, level * 4.0, 26, seed);
        let root = |commands: &mut Commands, name: &'static str, at: Transform| commands.spawn(((InArea, Layer::Trees), Name::new(name), Remains, at, Visibility::default())).id();
        let (stump, crown) = (root(&mut commands, "Stump", stood), root(&mut commands, "Felled_Top", place));
        commands.entity(crown).insert(top);
        commands.entity(stump).insert(Stump);
        commands.entity(stump).insert(Hardens(foot - Vec3::Y * 0.3, from - Vec3::Y * thick.min(0.2), thick));
        for ((level, paint, _), (low, high)) in paints.into_iter().zip(halves.parts) {
            for (of, mesh) in [(stump, low), (crown, high)] {
                let Some(mesh) = mesh.map(|m| meshes.add(m)) else { continue };
                let seen = match level {
                    0 => VisibilityRange::abrupt(0.0, FINE),
                    ALL => VisibilityRange::abrupt(0.0, SEEN),
                    _ => VisibilityRange::abrupt(FINE, SEEN),
                };
                let mut part = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), Transform::default(), seen, ChildOf(of)));
                if of == stump {
                    part.insert(MeshTag::new(roots));
                }
                if level == 0 {
                    part.insert(NotShadowCaster);
                } else if level != ALL {
                    // Close by the plainer shape throws the shadow, as with all trees.
                    commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint.clone()), Transform::default(), VisibilityRange::abrupt(0.0, FINE), SHADOW_ONLY, ChildOf(of)));
                }
            }
        }
        if let (Some((low, high)), Some(paint)) = (halves.fresh, fresh.as_ref()) {
            for (of, mesh) in [(stump, low), (crown, high)] {
                commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()), Transform::default(), VisibilityRange::abrupt(0.0, 70.0), NotShadowCaster, ChildOf(of)));
            }
        }
    }
}

/// Tufts of its leaves, round a place.
fn blow_about(commands: &mut Commands, top: &Top, at: Vec3, wide: f32, floor: f32, push: Vec3, many: u32, seed: u32) {
    if top.tufts.is_empty() {
        return;
    }
    for i in 0..many {
        let r = |k: u32| pseudo_rand(seed.wrapping_add(i * 17 + k)) - 0.5;
        let off = Vec3::new(r(0), r(1) * 0.7, r(2)) * wide * 1.5;
        let tuft = Tuft {
            vel: push * (0.6 + r(3)) + off.normalize_or_zero() * 2.5 + Vec3::Y * (1.5 + 3.0 * r(4)),
            spin: Vec3::new(r(5), r(6), r(7)) * 9.0,
            left: 7.0 + 5.0 * r(8),
            floor,
        };
        let place = Transform { translation: at + off, rotation: Quat::from_rotation_y(r(9) * 6.0), scale: Vec3::splat(top.size * (1.0 + r(10))) };
        commands.spawn(((InArea, Layer::Trees), Remains, tuft, Mesh3d(top.tufts[i as usize % top.tufts.len()].clone()), MeshMaterial3d(top.leaf.clone()), place, Visibility::default(), NotShadowCaster));
    }
}

fn fall(
    mut commands: Commands,
    time: Res<Time>,
    mut shifts: MessageReader<Shifted>,
    mut tops: Query<(Entity, &mut Top, &mut Transform)>,
    mut stumps: Query<&mut Hardens>,
    mut dusts: MessageWriter<Dust>,
    mut told: MessageWriter<Felled>,
) {
    let off: Vec3 = shifts.read().map(|s| s.0).sum();
    if off != Vec3::ZERO {
        for (_, mut top, _) in &mut tops {
            top.from -= off;
            top.lies = top.lies.map(|(a, b)| (a - off, b - off));
        }
        stumps.iter_mut().for_each(|mut s| (s.0, s.1) = (s.0 - off, s.1 - off));
    }
    let dt = time.delta_secs().min(0.05);
    for (entity, mut top, mut at) in &mut tops {
        let Some(mut fall) = top.fall.take() else { continue };
        // In small steps: a slow picture must not throw it through the ground.
        let mut lands = None;
        for _ in 0..2 {
            lands = lands.or(fall.go(dt * 0.5));
        }
        *at = top.place(&fall);
        let crown = top.along(&fall, (fall.bare + fall.tall) * 0.5);
        let (tall, thick, needles) = (top.tall, top.thick, top.needles);
        if let Some(what) = lands {
            told.write(Felled { at: crown, what, tall, thick, needles });
            let floor = fall.ground(fall.out + tall * 0.6);
            blow_about(&mut commands, &top, crown, fall.wide, floor, Vec3::Y * 1.5, 22, entity.index_u32());
            for k in 1..4 {
                let place = top.along(&fall, tall * k as f32 / 3.0);
                dusts.write(Dust { at: place.with_y(floor + 0.1), push: Vec3::Y * 0.5, wide: 1.2, puffs: 5 });
            }
        }
        if fall.lies() {
            told.write(Felled { at: crown, what: Moment::Lies, tall, thick, needles });
            // Where it is too thin to stand on, it is not solid either.
            let ends = (top.along(&fall, thick), top.along(&fall, (tall * 0.6).max(thick)));
            top.lies = Some(ends);
            commands.entity(entity).insert(Hardens(ends.0, ends.1, thick * 0.8));
            continue;
        }
        top.fall = Some(fall);
    }
}

/// How far a place is from the line between two others.
fn from_line(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + along * t).distance(p)
}

/// More of them than anybody needs: those furthest off go, tops only once they lie. Each has shapes of its own to draw.
fn clear_away(mut commands: Commands, camera: Single<&Transform, With<PlayerCamera>>, tops: Query<(Entity, &Top, &Transform)>, stumps: Query<(Entity, &Transform), With<Stump>>) {
    let away = |at: &Transform| at.translation.distance_squared(camera.translation);
    let lie = tops.iter().filter(|t| t.1.fall.is_none()).map(|(e, _, at)| (away(at), e)).collect();
    let stand = stumps.iter().map(|(e, at)| (away(at), e)).collect();
    for e in furthest(lie, tops.iter().len().saturating_sub(MOST)).into_iter().chain(furthest(stand, stumps.iter().len().saturating_sub(STUMPS))) {
        commands.entity(e).despawn();
    }
}

fn furthest<T>(mut all: Vec<(f32, T)>, many: usize) -> Vec<T> {
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().take(many).map(|a| a.1).collect()
}

/// What is solid of a stump, or of a tree that lies.
#[derive(Component)]
pub struct Broken;

/// Solid only when nobody would be inside it: neither whoever walks nor the ship.
fn harden(mut commands: Commands, player: Query<&Motion>, ships: Query<&Ship>, soft: Query<(Entity, &Hardens, &Transform)>) {
    for (entity, Hardens(a, b, thick), at) in &soft {
        let walker = player.iter().all(|m| from_line(m.pos, *a, *b).min(from_line(m.pos + Vec3::Y * 0.9, *a, *b)).min(from_line(m.pos + Vec3::Y * 1.7, *a, *b)) > thick + 0.7);
        if !walker || ships.iter().any(|s| from_line(s.craft.pos, *a, *b) < timber::REACH + 1.0) {
            continue;
        }
        let back = at.to_matrix().inverse();
        let (a, b) = (back.transform_point3(*a), back.transform_point3(*b));
        let shape = Collider::capsule_endpoints(thick / at.scale.x, a, b);
        commands.entity(entity).remove::<Hardens>().with_child((Broken, RigidBody::Static, shape, Transform::default()));
    }
}

fn flutter(mut commands: Commands, time: Res<Time>, mut tufts: Query<(Entity, &mut Tuft, &mut Transform)>) {
    let (dt, t) = (time.delta_secs().min(0.05), time.elapsed_secs());
    for (entity, mut tuft, mut at) in &mut tufts {
        tuft.left -= dt;
        if tuft.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if tuft.left < 0.6 {
            at.scale *= (1.0 - 4.0 * dt).max(0.0);
        }
        if at.translation.y <= tuft.floor + 0.03 {
            continue;
        }
        // Light as it is, the air soon has it: it sinks at about a metre a second, and rocks.
        let own = entity.index_u32() as f32;
        tuft.vel = tuft.vel * (-1.8 * dt).exp() + Vec3::NEG_Y * 2.0 * dt;
        let rocks = Vec3::new((t * 3.1 + own).sin(), 0.0, (t * 2.7 + own * 1.7).cos()) * 0.5;
        at.translation += (tuft.vel + rocks) * dt;
        at.translation.y = at.translation.y.max(tuft.floor + 0.02);
        let spin = tuft.spin * dt;
        at.rotate(Quat::from_scaled_axis(spin));
    }
}

/// What leans on a trunk when it is cleared away must not come to harm by that: a walk puts barrels there first.
#[allow(clippy::type_complexity)]
fn load(mut commands: Commands, mut asked: MessageReader<ToGame>, tops: Query<&Top>, mut things: Query<(Entity, &Name, &mut Loose, &Transform), Free>, mut ui: MessageWriter<ToUi>) {
    if !asked.read().any(|a| matches!(a, ToGame::LoadTops)) {
        return;
    }
    let mut used = vec![];
    for (a, b) in tops.iter().filter_map(|t| t.lies).take(4) {
        let on = a.lerp(b, 0.4);
        let near = things.iter().filter(|(e, name, ..)| is_a(name, "barrel") && !used.contains(e)).map(|(e, _, _, t)| (t.translation.distance(on), e)).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, barrel)) = near else { break };
        let Ok((_, _, mut thing, now)) = things.get_mut(barrel) else { continue };
        thing.taken();
        used.push(barrel);
        let aside = Vec3::Y.cross(b - a).normalize_or(Vec3::X) * 0.25;
        // Falling already, or it dozes off in the air.
        let (spot, turn) = (on + aside + Vec3::Y * (thing.half().y + 0.6), thing.home.rotation);
        put(&mut commands, barrel, Transform { translation: spot - turn * thing.middle(), rotation: turn, scale: now.scale }, Vec3::NEG_Y);
    }
    ui.write(ToUi::Answer { text: format!("{} barrels lean on trunks.", used.len()), ok: !used.is_empty() });
}

fn mend(mut commands: Commands, mut asked: MessageReader<ToGame>, mut growing: ResMut<Growing>, mut yard: ResMut<Yard>, remains: Query<Entity, With<Remains>>, mut ui: MessageWriter<ToUi>) {
    if !asked.read().any(|a| matches!(a, ToGame::Mend)) {
        return;
    }
    yard.coming.clear();
    yard.waiting.clear();
    remains.iter().for_each(|e| commands.entity(e).despawn());
    let many = growing.grow_again(&mut commands);
    if many > 0 {
        let text = if many == 1 { "One tree stands again.".to_string() } else { format!("{many} trees stand again.") };
        ui.write(ToUi::Answer { text, ok: true });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trees are looked at when one is new or was not worked out yet, and then no more.
    #[test]
    fn a_new_tree_is_looked_at_until_it_is_known() {
        let mut world = World::new();
        world.insert_resource(Growing::nothing(false));
        let scene_of = world.spawn(Name::new("pine_1")).id();
        let tree = world.spawn((Timber::default(), GlobalTransform::default(), ChildOf(scene_of))).id();
        let unsure = |world: &mut World| {
            world.run_system_cached(scene).unwrap();
            world.resource::<Growing>().unsure
        };
        // Switched off it only keeps in mind that there is something.
        assert!(unsure(&mut world));
        world.resource_mut::<Growing>().breaks = true;
        assert!(unsure(&mut world) && unsure(&mut world), "its trunk is still being worked out");
        world.entity_mut(tree).insert(Timber::bare());
        assert!(!unsure(&mut world) && !unsure(&mut world));
        world.spawn((Timber::default(), GlobalTransform::default(), ChildOf(scene_of)));
        assert!(unsure(&mut world));
    }

    #[test]
    fn the_furthest_go_and_never_more_than_there_are() {
        assert_eq!(furthest(vec![(3.0, 'a'), (9.0, 'b'), (5.0, 'c')], 2), ['b', 'c']);
        assert_eq!(furthest(vec![(3.0, 'a')], 4), ['a']);
        assert!(furthest(vec![(3.0, 'a')], 0).is_empty());
    }

    fn pine(break_at: f32, ground: impl Fn(f32) -> f32) -> Fall {
        let (tall, step) = (6.0, 10.0 / (ASKED - 1) as f32);
        Fall {
            out: 0.0,
            high: break_at,
            sinks: 0.0,
            lean: 0.05,
            turns: 0.8,
            free: false,
            tall,
            thick: 0.2,
            bare: 2.0,
            wide: 2.5,
            ground: (0..ASKED).map(|k| ground(k as f32 * step)).collect(),
            step,
            landed: false,
            rests: false,
            still: 0.0,
        }
    }

    /// Lands once, lies after a while, and is nowhere in the ground.
    fn falls(mut it: Fall) -> (Fall, f32) {
        let mut landed = vec![];
        for k in 0..1200 {
            if let Some(what) = it.go(1.0 / 120.0) {
                landed.push((k as f32 / 120.0, what));
            }
            assert!(it.lean.is_finite() && it.high.is_finite());
            if it.lies() {
                assert!(!it.touches(it.lean - 0.03), "in the ground: {it:?}");
                assert_eq!(landed.len(), 1);
                return (it, landed[0].0);
            }
        }
        panic!("it never lies: {it:?}");
    }

    #[test]
    fn a_top_falls_and_lies_on_flat_ground_on_a_slope_and_over_an_edge() {
        let (flat, takes) = falls(pine(0.8, |_| 0.0));
        assert!((1.2..1.75).contains(&flat.lean) && !flat.free, "{flat:?}");
        assert!((0.8..3.5).contains(&takes), "{takes}");
        assert!((flat.clone().ground(3.0)).abs() < 1e-6);
        let (up, _) = falls(pine(0.8, |x| x * 0.4));
        let (down, _) = falls(pine(0.8, |x| -x * 0.4));
        assert!(up.lean < flat.lean && flat.lean < down.lean);
        falls(pine(0.8, |x| if x > 3.0 { -8.0 } else { 0.0 }));
    }

    #[test]
    fn broken_high_up_it_comes_down_from_its_stump() {
        let (it, _) = falls(pine(4.0, |_| 0.0));
        assert!(it.free && (it.high - it.thick).abs() < 0.01 && it.out > 0.2, "{it:?}");
    }

    #[test]
    fn how_long_it_takes_is_known_beforehand() {
        let it = pine(0.8, |_| 0.0);
        let said = it.takes();
        assert!((falls(it).1 - said).abs() < 0.15);
    }

    /// Six pines in a row, each a little to the side of the last. She must get through at the speed one flies there, with
    /// trunks that only graze her at first, and none may stop her dead: 30 December she ended among them.
    #[test]
    fn she_gets_through_six_pines_and_none_holds_her() {
        use super::super::flight::{FASTEST, Footing, Helm};
        let pine = |k: i32, x: f32| (0..36).map(move |n| (IVec2::new(k, 0), Vec4::new(x, n as f32 * 0.25, -8.0 * k as f32, if n == 20 { 1.4 } else { 0.33 - n as f32 * 0.006 }), 0.33));
        for aside in [0.0, 0.4, 0.95, 1.3, 1.9, 2.9, 3.6] {
            let mut trunks: Vec<_> = (0..6).flat_map(|k| pine(k, aside * if k % 2 == 0 { 1.0 } else { -1.0 })).collect();
            let mut c = Craft::resting(Vec3::new(0.0, 3.0, 12.0), 0.0);
            c.footing = Footing::Air;
            c.vel = c.fore() * FASTEST;
            let helm = Helm { manned: true, ahead: 1.0, ..default() };
            let (mut broke, mut held) = (0, 0.0f32);
            for _ in 0..300 {
                let was = c.pos;
                c.step(&helm, None, None, 1.0 / 60.0);
                for t in through(&mut c, was, &trunks, COSTS) {
                    trunks.retain(|b| b.0 != t.tree);
                    broke += 1;
                }
                let wood: Vec<Vec4> = trunks.iter().map(|t| t.1).collect();
                held = held.max(timber::stop(&mut c, was, &wood));
            }
            assert!(c.pos.z < -45.0, "{aside} m aside she ends at {}, {broke} broke, held with {held}", c.pos);
            assert!(held < 8.0, "{aside} m aside a trunk that should break held her with {held} m/s");
            assert!(aside > 3.0 || broke == 6, "{aside} m aside only {broke} broke");
        }
    }

    #[test]
    fn a_birch_costs_her_little_a_pine_more_and_a_redwood_stands() {
        let [birch, pine, alder] = [0.09, 0.25, 0.37].map(|r| costs(r, COSTS));
        assert!(birch.1 < 1.0 && (2.0..4.0).contains(&pine.1) && (4.5..7.0).contains(&alder.1));
        // She always has something left of her speed, and leaning on a trunk does not fell it.
        assert!([birch, pine, alder].iter().all(|c| c.0 > c.1 + 1.0));
        assert!(costs(STANDS, COSTS).1 < super::super::flight::FASTEST);
    }

    #[test]
    fn the_break_of_the_top_is_where_it_was_on_the_stump() {
        let it = pine(3.0, |_| 0.0);
        let stood = Transform { translation: Vec3::new(5.0, 1.0, 9.0), rotation: Quat::from_rotation_y(1.0), scale: Vec3::splat(1.25) };
        let middle = Vec3::new(0.1, 1.6, 0.0);
        let from = stood.transform_point(middle);
        let top = Top { from, way: Vec3::X, stood: stood.rotation, size: 1.25, middle, fall: None, needles: true, tufts: vec![], leaf: default(), tall: 6.0, thick: 0.2, lies: None };
        let begins = top.place(&Fall { lean: 0.0, high: from.y, ..it.clone() });
        assert!(begins.translation.distance(stood.translation) < 1e-4 && begins.rotation.angle_between(stood.rotation) < 1e-3);
        // Its tip goes the way it was pushed.
        let tip = |lean: f32| top.place(&Fall { lean, high: from.y, ..it.clone() }).transform_point(middle + Vec3::Y * 4.0);
        assert!((tip(PI * 0.5) - (from + Vec3::X * 5.0)).length() < 1e-3, "{}", tip(PI * 0.5));
        assert!((top.along(&Fall { lean: PI * 0.5, high: from.y, ..it.clone() }, 5.0) - tip(PI * 0.5)).length() < 1e-3);
    }
}
