//! From fine to plain without a jump. Whoever draws a thing in steps says, with
//! `VisibilityRange::abrupt`, where one shape takes over from the next. Here, in one
//! place for all of them, that line becomes a stretch in which both are drawn, each
//! with the points the other leaves out (`visibility_range_dither` in painted.wesl).
//!
//! `MINDTIDE_STEPS=hard` leaves the lines as they are, and `MINDTIDE_STEPS=1.03`
//! sets them all so many times as far as well: two pictures from one place, with
//! and without, show just what jumps while one flies that much nearer.
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoFrustumCulling, VisibilityRange, VisibilitySystems};
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

use super::painted::Painted;

/// How much of the way to the line lies on either side of it.
const WIDTH: f32 = 0.10;
/// The same for trees, `Fades`. In its stretch a tree is drawn twice, and the card paints whole squares of four dots where only one is
/// kept: in a wood at 0.10 that was 1.1 of 12.7 ms while walking (kora, 31 December). At 60 m this is still 5 m of way.
pub(super) const TREES: f32 = 0.04;
/// Details are seen from so many times as far as on a slow machine, which draws them at 1: "Details
/// Seen From" on the page "graphics" (`graphics.rs`), or by itself where there is room (`finer.rs`). `MINDTIDE_FAR=2.5` for pictures.
#[derive(Resource, Clone, Copy, PartialEq, PartialOrd, Debug)]
pub struct Further(pub f32);

impl Default for Further {
    fn default() -> Self {
        Self(1.0)
    }
}

/// What is nearer than this goes so many times as far; what is further gains as many metres and no more,
/// for a wood that is drawn twice as fine all the way out is more than any card can do.
const SMALL: f32 = 30.0;

impl Further {
    /// Where a line at so many metres lies now. `further` in painted.wesl is the same sum.
    pub fn at(self, metres: f32) -> f32 {
        if metres < NO_END { metres + metres.min(SMALL) * (self.0 - 1.0) } else { metres }
    }
}

/// Beyond this nothing ends: it only says "from here on".
const NO_END: f32 = 5000.0;

/// Up to here the lines stay lines: a machine that draws details no further than this has no time for soft ones.
/// Whatever can fade is drawn by a shader with holes in it, all of the time and not only while it fades: 2 of 16 ms
/// at three spots of the cove on kora, 28 December.
const SOFT_FROM: Further = Further(1.0);

/// How the lines are drawn in this run.
#[derive(Resource, Clone, Copy)]
struct Steps {
    width: f32,
    times: f32,
    further: Further,
    /// Soft on a machine that sees no further, too: `Fades`.
    always: bool,
}

/// Its owner knows how near one is to its lines, and says so only while one is: then it is soft on every machine, and costs
/// nothing before and after, when it is as hard as anything. Without this it is soft where details go further, all of the time.
/// Its lines lie where the owner says and nowhere else: so they move in the very picture in which its shapes come and go.
/// When all lines moved at once and a tree was looked at only a few pictures later, it had no shape until then (note 160).
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(super) struct Fades {
    pub now: bool,
    pub further: Further,
    /// So many times nearer through a scope: 1 without.
    pub nearer: f32,
}

impl Default for Fades {
    fn default() -> Self {
        Self { now: false, further: default(), nearer: 1.0 }
    }
}

impl Steps {
    fn asked(by: Option<&str>) -> Self {
        match by {
            None => Self { width: WIDTH, times: 1.0, further: Further(1.0), always: false },
            Some(by) => Self { width: 0.0, times: by.parse().unwrap_or(1.0), further: Further(1.0), always: false },
        }
    }

    /// Two shapes that meet at a line must both get the same stretch from it.
    fn line(self, at: f32) -> std::ops::Range<f32> {
        let at = if at < NO_END { self.further.at(at) * self.times } else { at };
        let wide = if at < NO_END && (self.always || self.further > SOFT_FROM) { at * self.width } else { 0.0 };
        at - wide..at + wide
    }

    fn over(self, was: &VisibilityRange) -> VisibilityRange {
        let (start, end) = (self.line(was.start_margin.start), self.line(was.end_margin.end));
        // Too short to come and go in: where the two would cross, they meet.
        let start_end = start.end.min(end.start.max(start.start));
        VisibilityRange { start_margin: start.start..start_end, end_margin: end.start.max(start_end)..end.end, use_aabb: was.use_aabb }
    }
}

/// Where the middle of a shape is from its own origin, for the shader: a quarter
/// of a metre to a step, ten bits each way. `middle_of` in painted.wesl.
fn tag(middle: Vec3) -> Option<u32> {
    let steps = (middle * 4.0).round();
    if steps.abs().max_element() > 511.0 {
        return None;
    }
    let [x, y, z] = steps.to_array().map(|v| (v as i32 + 512) as u32);
    Some(1 << 30 | x << 20 | y << 10 | z)
}

pub struct SoftPlugin;

/// For a film of note 160, never to be handed in: with `MINDTIDE_FAR_TURNS` details go from 2.5 to 1 and back, every nine seconds.
#[cfg(feature = "autotest")]
fn turns(time: Res<Time>, mut further: ResMut<Further>) {
    if std::env::var_os("MINDTIDE_FAR_TURNS").is_none() {
        return;
    }
    let now = Further(if (time.elapsed_secs() / 9.0) as u32 % 2 == 0 { 2.5 } else { 1.0 });
    if *further != now {
        info!("FAR_TURNS: details now {} at {:.2} s", now.0, time.elapsed_secs());
        *further = now;
    }
}

impl Plugin for SoftPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "autotest")]
        app.add_systems(PreUpdate, turns);
        let far = std::env::var("MINDTIDE_FAR").ok().and_then(|by| by.parse().ok()).unwrap_or_else(|| crate::graphics::asked().map_or(1.0f32, |g| g.far));
        app.insert_resource(Further(far.clamp(1.0, 4.0))).insert_resource(Steps::asked(std::env::var("MINDTIDE_STEPS").ok().as_deref()))
            .add_systems(PostUpdate, (go_further, soften).chain().after(VisibilitySystems::CalculateBounds).before(VisibilitySystems::CheckVisibility));
    }
}

/// Not yet looked at, or set anew by whoever owns it, as flowers do when their fine shape has come.
/// Bounds are worked out only once the mesh is there.
type New = (With<Mesh3d>, Or<(Without<Softened>, Changed<VisibilityRange>, Changed<Fades>)>);

/// What was made of its range here: as long as it says that, nobody else has touched it. And what its owner
/// had asked for, from which it is made again when details go further.
#[derive(Component)]
struct Softened {
    made: VisibilityRange,
    asked: VisibilityRange,
    at: Further,
    fades: Option<Fades>,
}

/// Details go further now, or less far: every line anew, from what its owner asked for.
fn go_further(further: Res<Further>, mut steps: ResMut<Steps>, mut all: Query<(&mut VisibilityRange, &Softened), Without<Fades>>) {
    if steps.further == *further {
        return;
    }
    steps.further = *further;
    for (mut range, done) in &mut all {
        // `soften` looks at what has changed.
        range.set_changed();
        if *range == done.made {
            *range = done.asked.clone();
        }
    }
}

fn soften(
    steps: Res<Steps>,
    mut commands: Commands,
    mut paints: Query<&mut MeshMaterial3d<Painted>>,
    mut new: Query<(Entity, &mut VisibilityRange, Option<&Softened>, Option<&Aabb>, Has<NotShadowCaster>, Has<NoFrustumCulling>, Option<&Fades>), New>,
) {
    for (entity, mut range, done, bounds, no_shadow, unbounded, fades) in &mut new {
        let fades = fades.copied();
        if done.is_some_and(|done| done.made == *range && done.at == steps.further && done.fades == fades) {
            continue;
        }
        let mut how = *steps;
        if let Some(Fades { now, further, nearer }) = fades {
            how.further = further;
            how.times *= nearer;
            how.always = now;
            how.width = if now { how.width.min(TREES) } else { 0.0 };
        }
        if range.use_aabb {
            if unbounded {
                commands.entity(entity).insert(Softened { made: range.clone(), asked: range.clone(), at: steps.further, fades });
                continue;
            }
            let Some(bounds) = bounds else { continue };
            // The engine's own shader for shadows would ask from the wrong place.
            if let Some(middle) = tag(bounds.center.into()).filter(|_| no_shadow) {
                commands.entity(entity).insert(MeshTag::new(middle));
            } else {
                how.width = 0.0;
            }
        }
        // Only that it fades is new: it was asked for what it was.
        let asked = done.filter(|done| done.made == *range).map_or_else(|| range.clone(), |done| done.asked.clone());
        let hard = range.is_abrupt();
        *range = how.over(&asked);
        // The engine asks whether something fades only when it chooses its shader, and a new range is no reason for it to choose
        // again: both shapes would be drawn whole, one within the other.
        if hard != range.is_abrupt()
            && let Ok(mut paint) = paints.get_mut(entity)
        {
            paint.set_changed();
        }
        commands.entity(entity).insert(Softened { made: range.clone(), asked, at: steps.further, fades });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine with room: details twice as far.
    fn roomy() -> Steps {
        Steps { further: Further(2.0), ..Steps::asked(None) }
    }

    #[test]
    fn a_slow_machine_keeps_hard_lines() {
        let r = Steps::asked(None).over(&VisibilityRange::abrupt(16.0, 42.0));
        assert!(r.is_abrupt());
        assert_eq!((r.start_margin.end, r.end_margin.start), (16.0, 42.0));
    }

    /// What stands there and begins to fade gets another shader for it, and only then.
    #[test]
    fn the_engine_hears_of_it_when_something_begins_to_fade() {
        #[derive(Resource, Default)]
        struct Heard(usize);
        let mut app = App::new();
        app.insert_resource(Steps::asked(None)).init_resource::<Heard>();
        app.add_systems(Update, (soften, |all: Query<(), Changed<MeshMaterial3d<Painted>>>, mut heard: ResMut<Heard>| heard.0 = all.iter().count()).chain());
        let tree = app.world_mut().spawn((Mesh3d::default(), MeshMaterial3d::<Painted>::default(), VisibilityRange::abrupt(16.0, 42.0), Fades::default())).id();
        let now = |app: &mut App, fades: bool| {
            if let Some(mut own) = app.world_mut().get_mut::<Fades>(tree) {
                own.set_if_neq(Fades { now: fades, ..default() });
            }
            app.update();
            (app.world().resource::<Heard>().0, app.world().get::<VisibilityRange>(tree).unwrap().is_abrupt())
        };
        now(&mut app, false);
        assert_eq!(now(&mut app, false), (0, true));
        assert_eq!(now(&mut app, true), (1, false));
        let stretch = app.world().get::<VisibilityRange>(tree).unwrap().end_margin.clone();
        assert!((stretch.start - 42.0 * (1.0 - TREES)).abs() < 1e-3 && (stretch.end - 42.0 * (1.0 + TREES)).abs() < 1e-3, "{stretch:?}");
        assert_eq!(now(&mut app, true), (0, false));
        assert_eq!(now(&mut app, false), (1, true));
        assert!(*app.world().get::<VisibilityRange>(tree).unwrap() == VisibilityRange::abrupt(16.0, 42.0), "its lines are where they were");
    }

    #[test]
    fn what_says_so_is_soft_on_a_slow_machine_too() {
        let soft = Steps { always: true, ..Steps::asked(None) };
        let (fine, plain) = (soft.over(&VisibilityRange::abrupt(0.0, 16.0)), soft.over(&VisibilityRange::abrupt(16.0, 42.0)));
        assert_eq!(fine.end_margin, plain.start_margin);
        assert!((fine.end_margin.start - 14.4).abs() < 1e-3 && !fine.is_abrupt());
    }

    #[test]
    fn two_shapes_share_the_stretch_where_they_meet() {
        let s = roomy();
        let (fine, plain, last) = (s.over(&VisibilityRange::abrupt(0.0, 16.0)), s.over(&VisibilityRange::abrupt(16.0, 42.0)), s.over(&VisibilityRange::abrupt(42.0, 10_000.0)));
        assert_eq!(fine.end_margin, plain.start_margin);
        assert_eq!(plain.end_margin, last.start_margin);
        assert_eq!(fine.start_margin, 0.0..0.0);
        assert_eq!(last.end_margin, 10_000.0..10_000.0);
        assert!(!fine.is_abrupt() && !last.is_abrupt());
    }

    #[test]
    fn a_short_step_still_goes_forward() {
        let r = roomy().over(&VisibilityRange::abrupt(10.0, 11.0));
        assert!(r.start_margin.start <= r.start_margin.end && r.start_margin.end <= r.end_margin.start && r.end_margin.start <= r.end_margin.end);
        assert!(Steps::asked(Some("hard")).over(&VisibilityRange::abrupt(10.0, 11.0)).is_abrupt());
        assert_eq!(Steps::asked(Some("1.5")).over(&VisibilityRange::abrupt(10.0, 12.0)).end_margin, 18.0..18.0);
    }

    #[test]
    fn set_anew_it_is_softened_anew_and_only_once() {
        let mut app = App::new();
        app.insert_resource(roomy()).add_systems(Update, soften);
        let piece = app.world_mut().spawn((Mesh3d(Handle::default()), VisibilityRange::abrupt(0.0, 40.0))).id();
        let range = |app: &App| app.world().get::<VisibilityRange>(piece).unwrap().clone();
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(range(&app).end_margin, 63.0..77.0, "once, however often it is looked at");
        *app.world_mut().get_mut::<VisibilityRange>(piece).unwrap() = VisibilityRange::abrupt(20.0, 40.0);
        for _ in 0..4 {
            app.update();
        }
        assert_eq!((range(&app).start_margin, range(&app).end_margin), (36.0..44.0, 63.0..77.0));
    }

    #[test]
    fn details_go_further_and_back_and_shapes_still_take_turns() {
        let mut app = App::new();
        app.insert_resource(Steps::asked(None)).insert_resource(Further(1.0)).add_systems(Update, (go_further, soften).chain());
        let pieces = [(0.0, 11.5), (11.5, 42.0), (42.0, 10_000.0), (0.0, 0.01)].map(|(a, b)| app.world_mut().spawn((Mesh3d(Handle::default()), VisibilityRange::abrupt(a, b))).id());
        let range = |app: &App, n: usize| app.world().get::<VisibilityRange>(pieces[n]).unwrap().clone();
        for _ in 0..3 {
            app.update();
        }
        let before = [0, 1, 2, 3].map(|n| range(&app, n));
        for far in [2.5, 4.0, 1.5] {
            app.insert_resource(Further(far));
            for _ in 0..3 {
                app.update();
            }
            assert_eq!(range(&app, 0).end_margin, range(&app, 1).start_margin);
            assert_eq!(range(&app, 1).end_margin, range(&app, 2).start_margin);
            assert!((range(&app, 0).end_margin.start - 11.5 * far * 0.9).abs() < 1e-3, "{:?}", range(&app, 0).end_margin);
            assert!((range(&app, 1).end_margin.start - (42.0 + 30.0 * (far - 1.0)) * 0.9).abs() < 1e-3);
            assert_eq!(range(&app, 2).end_margin, 10_000.0..10_000.0);
        }
        // Somebody sets one anew meanwhile, in the measure of a slow machine.
        *app.world_mut().get_mut::<VisibilityRange>(pieces[3]).unwrap() = VisibilityRange::abrupt(0.0, 7.0);
        app.update();
        assert!((range(&app, 3).end_margin.end - 7.0 * 1.5 * 1.1).abs() < 1e-3);
        *app.world_mut().get_mut::<VisibilityRange>(pieces[3]).unwrap() = VisibilityRange::abrupt(0.0, 0.01);
        app.insert_resource(Further(1.0));
        for _ in 0..3 {
            app.update();
        }
        assert!(before == [0, 1, 2, 3].map(|n| range(&app, n)));
    }

    #[test]
    fn the_middle_fits_in_a_tag() {
        let t = tag(Vec3::new(1.5, -2.0, 100.25)).unwrap();
        let back = |by: u32| ((t >> by & 1023) as f32 - 512.0) / 4.0;
        assert_eq!([back(20), back(10), back(0)], [1.5, -2.0, 100.25]);
        assert_eq!(t >> 30, 1);
        assert!(tag(Vec3::X * 200.0).is_none());
    }
}
