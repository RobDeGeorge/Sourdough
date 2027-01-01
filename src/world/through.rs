//! Looking through a scope brings what lies in its narrow cone so many times nearer. What grows there then has to be as
//! fine as if one stood so much closer (the owner's note 87), and only there, or the whole wood would be dear.
//! Switch `fine_through_scope`.

use bevy::camera::visibility::{RenderLayers, VisibilityRange};
use bevy::prelude::*;

use super::lights::SHADOW_ONLY;
use super::rifle::NEARER;
use super::soft::Fades;
use crate::player::PlayerIntent;
use crate::player::motion::Motion;
use crate::state::AppState;
use crate::switches::Switches;

/// Half the round picture is so wide a metre off, of the widest view there is, and some room beside it: what comes in as
/// one turns is ready then.
const SPREAD: f32 = 1.11 / NEARER * 1.35;
/// It stays so long after the eye has left the scope: whoever looks again at once finds it ready.
const LINGERS: f32 = 1.5;
/// Half as wide as the widest that is drawn by its distance. The same for all, so that the stages of one thing, which stand
/// at one place, always change together and never leave a gap.
const WIDE: f32 = 6.0;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Through {
    /// How many times nearer; 1 or less when nobody looks through anything.
    times: f32,
    from: Vec3,
    way: Vec3,
}

impl Through {
    pub fn looks(&self) -> bool {
        self.times > 1.0
    }

    /// Whether something of this size round a place is in the cone.
    pub fn holds(&self, place: Vec3, size: f32) -> bool {
        if !self.looks() {
            return false;
        }
        let to = place - self.from;
        let along = to.dot(self.way);
        along > -size && (to - self.way * along).length() < size + along.max(0.0) * SPREAD
    }

    /// The same for a round piece of the ground, however high what stands on it: seen from above.
    pub fn holds_ground(&self, place: Vec2, size: f32) -> bool {
        let flat = self.way.xz();
        let level = flat.length();
        if !self.looks() {
            return false;
        }
        // Straight down there is no side to look to: only what is below.
        if level < 0.25 {
            return place.distance(self.from.xz()) < size + 40.0;
        }
        let (to, flat) = (place - self.from.xz(), flat / level);
        let along = to.dot(flat);
        along > -size && (to - flat * along).length() < size + along.max(0.0) * SPREAD / level
    }

    /// As far off as it looks.
    pub fn seems(&self, away: f32, held: bool) -> f32 {
        if held { away / self.times } else { away }
    }
}

/// From where to where it is drawn when nobody looks through a scope.
#[derive(Component)]
struct Usual(VisibilityRange);

/// So many times further.
fn stretched(range: &VisibilityRange, times: f32) -> VisibilityRange {
    let far = |r: &std::ops::Range<f32>| r.start * times..r.end * times;
    VisibilityRange { start_margin: far(&range.start_margin), end_margin: far(&range.end_margin), use_aabb: range.use_aabb }
}

pub struct ThroughPlugin;

impl Plugin for ThroughPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Through>()
            .add_systems(OnExit(AppState::Playing), |mut through: ResMut<Through>| *through = default())
            // Before anything asks, so that it begins to grow in the very picture in which the rifle goes up.
            .add_systems(PreUpdate, look.in_set(crate::state::Playing))
            .add_systems(Update, stretch.run_if(resource_changed::<Through>.or_else(|through: Res<Through>| through.looks())));
    }
}

fn look(time: Res<Time>, switches: Res<Switches>, intent: Res<PlayerIntent>, player: Query<&Motion>, mut through: ResMut<Through>, mut since: Local<f32>) {
    let Ok(motion) = player.single() else { return };
    // From the first lift of the rifle on, before the glass is at the eye.
    let up = intent.zoom > 1.0;
    *since = if up { 0.0 } else { *since + time.delta_secs() };
    let on = switches.on("fine_through_scope") && (up || through.looks() && *since < LINGERS);
    let now = if on { Through { times: NEARER, from: motion.pos + Vec3::Y * 0.75, way: intent.look() * Vec3::NEG_Z } } else { default() };
    through.set_if_neq(now);
}

/// What the engine draws by its distance, such as thorn, heather, fern and reed: in the cone it all counts as so much nearer.
/// Trees do that by themselves (`Fades`): two opinions on who is in the cone left some of them without a shape (note 160).
fn stretch(mut commands: Commands, through: Res<Through>, mut things: Query<(Entity, &GlobalTransform, &mut VisibilityRange, Option<&Usual>, Option<&RenderLayers>), Without<Fades>>) {
    for (thing, at, mut range, usual, layers) in &mut things {
        // A shadow is as far off as ever.
        let held = layers != Some(&SHADOW_ONLY) && through.holds(at.translation(), WIDE);
        match usual {
            None if held => {
                let far = stretched(&range, through.times);
                commands.entity(thing).try_insert(Usual(std::mem::replace(&mut *range, far)));
            }
            Some(usual) if !held => {
                *range = usual.0.clone();
                commands.entity(thing).try_remove::<Usual>();
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_drawn_by_distance_comes_nearer_and_goes_back() {
        let mut app = App::new();
        app.insert_resource(north()).add_systems(Update, stretch);
        let range = VisibilityRange::abrupt(16.0, 42.0);
        let mut put = |x: f32, z: f32| app.world_mut().spawn((GlobalTransform::from_xyz(x, 10.0, z), range.clone())).id();
        let (ahead, beside) = (put(160.0, 0.0), put(0.0, 160.0));
        let shade = app.world_mut().spawn((GlobalTransform::from_xyz(160.0, 10.0, 0.0), range.clone(), SHADOW_ONLY)).id();
        // Twice, for it must not grow with every picture.
        app.update();
        app.update();
        let seen = |app: &App, e| app.world().get::<VisibilityRange>(e).unwrap().clone();
        assert!(seen(&app, ahead) == VisibilityRange::abrupt(128.0, 336.0));
        assert!(seen(&app, beside) == range && seen(&app, shade) == range);
        app.insert_resource(Through::default());
        app.update();
        assert!(seen(&app, ahead) == range && app.world().get::<Usual>(ahead).is_none());
    }

    fn north() -> Through {
        Through { times: NEARER, from: Vec3::new(0.0, 10.0, 0.0), way: Vec3::X }
    }

    #[test]
    fn only_the_cone_comes_nearer() {
        let t = north();
        let there = Vec3::new(160.0, 10.0, 0.0);
        assert!(t.holds(there, 1.0) && t.holds_ground(there.xz(), 1.0));
        assert_eq!(t.seems(160.0, true), 20.0);
        for beside in [Vec3::new(160.0, 10.0, 60.0), Vec3::new(-160.0, 10.0, 0.0), Vec3::new(5.0, 10.0, 40.0)] {
            assert!(!t.holds(beside, 1.0) && !t.holds_ground(beside.xz(), 1.0), "{beside}");
        }
        // The crown of a tree reaches in from beside.
        assert!(t.holds(Vec3::new(160.0, 10.0, 40.0), 15.0));
    }

    #[test]
    fn nobody_looks_and_nothing_changes() {
        let t = Through::default();
        assert!(!t.looks() && !t.holds(Vec3::ZERO, 100.0) && !t.holds_ground(Vec2::ZERO, 100.0));
        assert_eq!(t.seems(160.0, false), 160.0);
    }

    #[test]
    fn looking_down_a_slope_the_ground_is_still_in_it() {
        let mut t = north();
        t.way = Vec3::new(0.9, -0.436, 0.0).normalize();
        assert!(t.holds_ground(Vec2::new(100.0, 0.0), 16.0));
        t.way = Vec3::NEG_Y;
        assert!(t.holds_ground(Vec2::new(10.0, 10.0), 16.0) && !t.holds_ground(Vec2::new(100.0, 0.0), 16.0));
    }
}
