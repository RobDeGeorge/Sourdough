//! What lies over the world while you play: the dot, the row of keys for whoever wants it (off by default,
//! note 71), speed and height, short messages, and the picture while loading.

use bevy::prelude::*;
use bevy::text::LetterSpacing;
use std::time::Duration;

use super::Panel;
use super::curtain::Curtain;
use super::keep::Kept;
use super::look::{rim, gold, muted, glass, pearl, font, low_row, shadow, words, write};
use crate::messages::ToUi;
use crate::player::PlayerCamera;

/// Something short to read under the compass, for a few seconds.
#[derive(Message)]
pub struct Tell(pub String);

#[derive(Component)]
struct Dot;
#[derive(Component)]
struct Hint;
#[derive(Component)]
struct Gauges;
#[derive(Component)]
struct Toast;
#[derive(Component)]
struct ToastWords;
#[derive(Component)]
struct Loader;
#[derive(Component)]
struct LoaderWords;

/// What the player holds, sits on or stands by, as the game last said.
#[derive(Resource, Default, Clone, PartialEq)]
struct Held {
    hands: Option<&'static str>,
    boat: Option<&'static str>,
    seat: Option<&'static str>,
    door: Option<&'static str>,
    lamp: Option<&'static str>,
    body: Option<&'static str>,
    ship: Option<&'static str>,
    worn: Option<&'static str>,
}

const STEER: &str = "*W S* Ahead, back   *A D* or mouse Steer   *Space Q* Up, down   *Shift* Faster   *F* Light   *V* View";

/// The one line of keys that matter now; the names come from `ToUi`. `*so*` is a key.
fn hint(held: &Held) -> &'static str {
    let by_hand = held.seat.is_some() || held.door.is_some() || held.hands.is_some() || held.boat.is_some();
    if let Some(ship) = held.ship.filter(|&s| s != "beside" || !by_hand) {
        return match ship {
            "ladder" => "*E* Climb aboard",
            "skim_near" => "*E* Ride the Skimmer",
            "skim_rides" => "*W S* Gas, brake   *A D* Steer   *Shift* Burner   *Space* Hold and let go: hop   *V* View   *E* Get off",
            "beside" => "The ladder is on her left side, by the hood",
            "parked" => "*Space* Take off   *E* Climb out   *F* Light   *V* View",
            "hemmed" => "*Space* Take off   *F* Light   No room to climb out here",
            "adrift" => "*W* Taxi   *Space* Take off   *F* Light   Too deep to climb out",
            "under" => "*W S* Ahead, back   *A D* or mouse Steer   *Space Q* Up, down   *Shift* Faster   *F* Light   *V* View",
            "flying" => STEER,
            "steep" => "Too steep to land here",
            "edge" => "The wind turns you back: that is as far as the world goes",
            _ => "",
        };
    }
    let carrying = (held.hands == Some("carrying")).then_some(if held.boat == Some("near") { "loading" } else { "carrying" });
    // Whoever looks straight at a lamp means it, whatever else is by.
    match (held.lamp, held.hands) {
        (Some("beaming"), _) => return "*E* Put out the great light",
        (Some("dark"), _) => return "*E* Light the great light",
        (Some("lit"), Some("carrying")) => return "*E* Put out the light   *F* Throw   *G* Put down",
        (Some(_), Some("carrying")) => return "*E* Light the lamp   *F* Throw   *G* Put down",
        (Some("lit"), _) => return "*E* Put out the light",
        (Some(_), _) => return "*E* Light the lamp",
        _ => {}
    }
    match carrying.or(held.seat).or(held.door).or(held.hands).or(held.boat).or(held.body).or(held.worn) {
        Some("within_reach") => "*G* Pick up",
        Some("carrying") => "*F* Throw   *G* Put down",
        Some("loading") => "*E* Take the oars with it   *F* Throw   *G* Put down",
        Some("near") => "*E* Take the oars",
        Some("afloat") => "*W A S D* Row",
        Some("landing") => "*W A S D* Row   *E* Step out",
        Some("seat") => "*E* Sit down",
        Some("shut") => "*E* Open the door",
        Some("open") => "*E* Shut the door",
        Some("robots_rest") => "*E* Make the robots fight back",
        Some("robots_fight") => "*E* Calm the robots down",
        Some("seated") => "*E* Get up",
        Some("low") => "*Ctrl* Stand up",
        Some("swimming") => "*Q* Dive   *Shift* Faster",
        Some("under") => "*Space* Up   *Q* Down",
        Some("ledge") => "*Space* Climb out",
        Some("dark") => "*F* Light",
        _ => "",
    }
}

fn gauges(speed: f32, high: f32) -> String {
    let high = if high < 10.0 { format!("{high:.1}") } else { format!("{high:.0}") };
    format!("{:.0} km/h   {high} m up", speed * 3.6)
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Tell>().init_resource::<Held>().add_systems(Startup, setup).add_systems(Update, (hear, show, toast, loader, stopgap).after(super::press_keys));
    }
}

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        GlobalZIndex(15),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        children![(
            Dot,
            Visibility::Hidden,
            Node { width: px(DOT[0]), height: px(DOT[0]), border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(Color::srgba(1.0, 0.918, 0.761, 0.65)),
        )],
    ));
    let framed = |color: Color| (BackgroundColor(glass()), BorderColor::from(color));
    commands.spawn((GlobalZIndex(24), low_row(28.0), children![(Hint, Text::new(""), font(13.0), shadow())]));
    let corner = Node { position_type: PositionType::Absolute, right: px(28), bottom: px(28), ..default() };
    commands.spawn((Gauges, GlobalZIndex(24), Visibility::Hidden, corner, Text::new(""), font(14.0), TextColor(pearl()), shadow()));
    commands.spawn((
        // Under the compass.
        GlobalZIndex(55),
        Node { position_type: PositionType::Absolute, top: px(104), width: percent(100), justify_content: JustifyContent::Center, ..default() },
        children![(
            Toast,
            Visibility::Hidden,
            framed(gold()),
            Node { padding: UiRect::axes(px(18), px(10)), border: UiRect::all(px(1)), max_width: percent(90), ..default() },
            children![(ToastWords, words("", 14.0, pearl()))],
        )],
    ));
    let middle = TextLayout::justify(Justify::Center);
    commands.spawn((
        Loader,
        GlobalZIndex(50),
        BackgroundColor(Color::srgb(0.047, 0.039, 0.071)),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(14),
            padding: UiRect::all(px(24)),
            ..default()
        },
        children![
            (Text::new("MINDTIDE"), font(32.0), TextColor(gold()), LetterSpacing::Px(5.0)),
            (words("Arriving", 14.0, muted()), middle),
            (LoaderWords, words("", 13.0, pearl()), middle, Node { max_width: px(760), ..default() }),
            words("F10 leaves the game", 12.0, rim()),
        ],
    ));
}

fn hear(
    mut commands: Commands,
    mut events: MessageReader<ToUi>,
    mut held: ResMut<Held>,
    hint_line: Single<Entity, With<Hint>>,
    mut dials: Single<(&mut Text, &mut Visibility), With<Gauges>>,
) {
    let before = held.clone();
    for event in events.read() {
        match event {
            ToUi::Hands { state } => held.hands = *state,
            ToUi::Boat { state } => held.boat = *state,
            ToUi::Seat { state } => held.seat = *state,
            ToUi::Door { state } => held.door = *state,
            ToUi::Lamp { state } => held.lamp = *state,
            ToUi::Body { state } => held.body = *state,
            ToUi::Worn { state } => held.worn = *state,
            ToUi::Ship { state } => held.ship = *state,
            ToUi::Arriving { .. } => {
                *held = default();
                dials.1.set_if_neq(Visibility::Hidden);
            }
            // For whoever flies her from outside and cannot see the dials.
            ToUi::Engine { speed, high, aboard, inside, .. } => {
                dials.0.set_if_neq(Text(gauges(*speed, *high)));
                dials.1.set_if_neq(if *aboard && !*inside { Visibility::Inherited } else { Visibility::Hidden });
            }
            // Named one by one, so that a new message cannot be forgotten: the files beside
            // this one hear these. `Sound`, `Air` and `Hum` are for `ui/sound.rs`.
            ToUi::Health { .. } | ToUi::Skims(_) | ToUi::Ready { .. } | ToUi::Tree { .. } | ToUi::Utters { .. } | ToUi::Failed { .. } | ToUi::Facing { .. } | ToUi::Chart { .. } | ToUi::Hud { .. } | ToUi::Carries { .. } | ToUi::Sound { .. } | ToUi::Foot { .. } | ToUi::Air { .. } | ToUi::Hum { .. } | ToUi::Songs { .. } | ToUi::Splash { .. } | ToUi::Under { .. } | ToUi::Knock { .. } | ToUi::Swing { .. } | ToUi::Switched { .. } | ToUi::Click(_) | ToUi::Happens { .. } | ToUi::Waves(_) | ToUi::ByEar(_) | ToUi::Ways(_) | ToUi::Clock { .. } | ToUi::Lamps { .. } | ToUi::CourseBest { .. } | ToUi::Bookmark { .. } | ToUi::Things { .. } | ToUi::Answer { .. } | ToUi::Pointed { .. } | ToUi::Placed { .. } | ToUi::Shaped { .. } | ToUi::UndoPlaced | ToUi::RedoPlaced | ToUi::SavePlaced | ToUi::Placing { .. } | ToUi::Hurt { .. } | ToUi::Heart { .. } | ToUi::Thunder { .. } | ToUi::Touch(_) | ToUi::Shard(_) => {}
        }
    }
    if hint(&before) != hint(&held) {
        write(&mut commands, *hint_line, hint(&held), 13.0);
    }
}

/// The dot is so wide, and so wide where a key would do something: that is all that is said of it.
const DOT: [f32; 2] = [4.0, 9.0];

/// Whether E, or G for picking up, would do something with what one stands before. Getting up and out
/// one can always do, and that would keep the dot wide all the while.
fn of_use(held: &Held) -> bool {
    let line = hint(held);
    (line.contains("*E*") || line.contains("Pick up")) && !line.contains("Get up") && !line.contains("Climb out") && !line.contains("Get off")
}

fn show(
    kept: Res<Kept>,
    panel: Res<Panel>,
    held: Res<Held>,
    time: Res<Time<Real>>,
    dot: Single<(&mut Visibility, &mut Node, &mut BackgroundColor), With<Dot>>,
    mut hints: Single<&mut Visibility, (With<Hint>, Without<Dot>)>,
) {
    let free = matches!(*panel, Panel::None);
    hints.set_if_neq(if free && kept.hints { Visibility::Inherited } else { Visibility::Hidden });
    let (mut seen, mut node, mut paint) = dot.into_inner();
    seen.set_if_neq(if free && kept.dot { Visibility::Inherited } else { Visibility::Hidden });
    let (Val::Px(wide), to) = (node.width, DOT[of_use(&held) as usize]) else { return };
    if wide != to {
        let next = wide + (to - wide) * (1.0 - (-time.delta_secs() * 14.0).exp());
        let next = if (next - to).abs() < 0.1 { to } else { next };
        (node.width, node.height) = (px(next), px(next));
        paint.0.set_alpha(0.65 + 0.2 * (next - DOT[0]) / (DOT[1] - DOT[0]));
    }
}

fn toast(
    mut told: MessageReader<Tell>,
    time: Res<Time<Real>>,
    mut box_: Single<&mut Visibility, With<Toast>>,
    mut text: Single<&mut Text, With<ToastWords>>,
    mut until: Local<Duration>,
) {
    if let Some(Tell(said)) = told.read().last() {
        text.0 = said.clone();
        *until = time.elapsed() + Duration::from_millis(4200);
    }
    box_.set_if_neq(if time.elapsed() < *until { Visibility::Inherited } else { Visibility::Hidden });
}

/// The world's camera comes when the area has been read and goes with it. Until then the loader,
/// or why there is no world, needs one to be drawn by.
#[derive(Component)]
pub(super) struct Stopgap;

fn stopgap(mut commands: Commands, panel: Res<Panel>, world: Query<(), With<PlayerCamera>>, own: Query<Entity, With<Stopgap>>, loader: Single<Entity, With<Loader>>) {
    // While arriving it lies over the world's own picture: the world's camera needs drawing
    // programs of its own for the loader, and would show the bare world until it has them.
    match (world.is_empty() || matches!(*panel, Panel::Arriving), own.iter().next()) {
        (true, None) => {
            let own = commands.spawn((Stopgap, Camera2d, Camera { order: 10, ..default() })).id();
            commands.entity(*loader).insert(UiTargetCamera(own));
        }
        (false, Some(own)) => {
            commands.entity(*loader).remove::<UiTargetCamera>();
            commands.entity(own).despawn();
        }
        _ => {}
    }
}

fn loader(panel: Res<Panel>, curtain: Res<Curtain>, mut screen: Single<&mut Visibility, With<Loader>>, mut text: Single<&mut Text, With<LoaderWords>>) {
    let said = match &*panel {
        Panel::Arriving if !curtain.doing.is_empty() => &curtain.doing,
        Panel::Arriving => "Building the world",
        Panel::Failed(why) => why,
        _ => "",
    };
    screen.set_if_neq(if said.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    if !said.is_empty() && text.0 != said {
        text.0 = said.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_that_matters_most_wins() {
        let held = Held { hands: Some("carrying"), boat: Some("near"), body: Some("low"), ..default() };
        assert!(hint(&held).contains("with it") && hint(&held).contains("Throw"));
        assert_eq!(hint(&Held { boat: None, ..held.clone() }), "*F* Throw   *G* Put down");
        assert_eq!(hint(&Held { hands: Some("within_reach"), door: Some("shut"), ..default() }), "*E* Open the door");
        assert_eq!(hint(&Held { hands: Some("within_reach"), seat: Some("seat"), ..default() }), "*E* Sit down");
        // The ladder is only pointed out to empty hands; at the stick only she counts.
        assert!(hint(&Held { ship: Some("beside"), ..held.clone() }).contains("Throw"));
        assert!(hint(&Held { ship: Some("beside"), ..default() }).contains("ladder"));
        assert_eq!(hint(&Held { ship: Some("flying"), ..held }), STEER);
        assert_eq!(hint(&Held { ship: Some("climbing"), ..default() }), "");
        assert_eq!(hint(&Held { lamp: Some("lit"), seat: Some("seat"), ..default() }), "*E* Put out the light");
        assert_eq!(hint(&default()), "");
    }

    #[test]
    fn the_dot_grows_only_before_something_to_use() {
        for (held, want) in [
            (Held { door: Some("shut"), ..default() }, true),
            (Held { door: Some("robots_rest"), ..default() }, true),
            (Held { door: Some("robots_fight"), ..default() }, true),
            (Held { lamp: Some("lit"), ..default() }, true),
            (Held { seat: Some("seat"), ..default() }, true),
            (Held { hands: Some("within_reach"), ..default() }, true),
            (Held { ship: Some("ladder"), ..default() }, true),
            (Held { ship: Some("skim_near"), ..default() }, true),
            (Held { ship: Some("skim_rides"), ..default() }, false),
            (Held { seat: Some("seated"), ..default() }, false),
            (Held { ship: Some("parked"), ..default() }, false),
            (Held { ship: Some("flying"), ..default() }, false),
            (Held { worn: Some("dark"), ..default() }, false),
            (default(), false),
        ] {
            assert_eq!(of_use(&held), want, "{}", hint(&held));
        }
    }

    /// Whatever the game can say has to mean something here, or be left out on purpose.
    #[test]
    fn stars_come_in_pairs() {
        for ship in ["ladder", "skim_near", "skim_rides", "beside", "parked", "hemmed", "adrift", "under", "flying", "steep", "edge"] {
            let line = hint(&Held { ship: Some(ship), ..default() });
            assert!(!line.is_empty() && line.matches('*').count() % 2 == 0, "{ship}");
        }
        for body in ["low", "swimming", "under", "ledge"] {
            assert!(!hint(&Held { body: Some(body), ..default() }).is_empty(), "{body}");
        }
    }

    #[test]
    fn dials_read_as_on_the_page() {
        assert_eq!(gauges(10.0, 3.21), "36 km/h   3.2 m up");
        assert_eq!(gauges(0.0, 45.6), "0 km/h   46 m up");
    }
}
