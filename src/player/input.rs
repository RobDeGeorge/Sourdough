//! Keys and mouse in, `PlayerIntent` out. Nothing else reads raw input for
//! movement, so a gamepad, touch controls or a test can fill in the same thing.

use bevy::input::InputSystems;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;

use crate::messages::{ToGame, ToUi};
use crate::state::PanelOpen;

const BASE_SENSITIVITY: f32 = 0.0024;
const KEY_LOOK_SPEED: f32 = 1.65;
pub(super) const MAX_PITCH: f32 = 1.38;
/// No hand moves a mouse this many pixels at once: the system put the pointer somewhere.
const JUMP: f32 = 300.0;

/// What the player wants to do right now.
#[derive(Resource)]
pub struct PlayerIntent {
    pub yaw: f32,
    pub pitch: f32,
    /// x = right, y = up, z = forward; each -1..1.
    pub travel: Vec3,
    /// Shift is held.
    pub sprint: bool,
    /// On foot: it was tapped, and one runs on (`runs.rs`).
    pub runs: bool,
    /// Held until the next movement tick uses it, so a quick tap is never lost.
    pub jump: bool,
    /// Down, or up again. Held until the next movement tick, like `jump`.
    pub crouch: bool,
    /// Held until handled.
    pub toggle_mode: bool,
    /// True for the one frame the key went down.
    pub interact: bool,
    /// True for the one frame the key went down.
    pub bookmark: bool,
    /// True for the one frame the key went down: throws what is carried, or switches the lamp one wears.
    pub throw: bool,
    /// True for the one frame the key went down.
    pub light: bool,
    /// True for the one frame the key went down.
    pub pebble: bool,
    /// True for the one frame the key went down.
    pub grab: bool,
    /// True for the one frame the key went down.
    pub change_view: bool,
    /// Uses what is held (`world/in_hand.rs`): true for the one frame the left mouse button went down.
    pub use_hand: bool,
    /// While it stays down.
    pub using: bool,
    /// The second use, a block or a look through the sight, while the right button is down.
    pub second: bool,
    /// True for the one frame: put away what is held, or draw the next.
    pub next_tool: bool,
    /// How far the mouse was moved by hand in this picture, in pixels, and how many notches its wheel went, away from one being 1.
    pub hand: Vec2,
    pub notches: f32,
    /// While the hand turns something else than the view: how much of it still turns that. The mouse's wheel is not for the tools then.
    pub lent: Option<f32>,
    pub sensitivity: f32,
    /// How many times nearer everything is seen: through a scope. The hand is as much steadier.
    pub zoom: f32,
    /// Times the usual speed, on foot and flying.
    pub pace: f32,
}

impl Default for PlayerIntent {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            travel: Vec3::ZERO,
            sprint: false,
            runs: false,
            jump: false,
            crouch: false,
            toggle_mode: false,
            interact: false,
            bookmark: false,
            throw: false,
            light: false,
            pebble: false,
            grab: false,
            change_view: false,
            use_hand: false,
            using: false,
            second: false,
            next_tool: false,
            hand: Vec2::ZERO,
            notches: 0.0,
            lent: None,
            sensitivity: 1.0,
            zoom: 1.0,
            pace: 1.0,
        }
    }
}

impl PlayerIntent {
    pub fn look(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    pub fn look_towards(&mut self, from: Vec3, to: Vec3) {
        self.look_along(to - from);
    }

    pub fn look_along(&mut self, dir: Vec3) {
        let dir = dir.normalize_or(Vec3::NEG_Z);
        self.yaw = (-dir.x).atan2(-dir.z);
        self.pitch = dir.y.clamp(-0.98, 0.98).asin();
    }

    /// Running, whether Shift is held or was tapped. Only on foot; whoever flies, swims or steers holds it.
    pub fn hurries(&self) -> bool {
        self.sprint || self.runs
    }

    pub fn walk_direction(&self) -> Vec3 {
        let flat = Vec3::new(self.travel.x, 0.0, -self.travel.z);
        Quat::from_rotation_y(self.yaw) * flat.clamp_length_max(1.0)
    }

    pub fn fly_direction(&self) -> Vec3 {
        let level = self.look() * Vec3::new(self.travel.x, 0.0, -self.travel.z);
        (level + Vec3::Y * self.travel.y).clamp_length_max(1.0)
    }
}

/// Fills in `PlayerIntent`. Anything that drives the player instead of the
/// keyboard has to run after this, and before the fixed movement tick.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct IntentSystems;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerIntent>()
            .init_resource::<super::neck::Neck>()
            .init_resource::<super::neck::Before>()
            .add_systems(PreUpdate, (super::neck::note, read_input, super::neck::hold, super::runs::keeps_running).chain().in_set(IntentSystems).after(InputSystems))
            .add_systems(Update, apply_settings)
            .add_systems(
                Update,
                bookmark.in_set(crate::state::Playing),
            );
    }
}

fn read_input(
    time: Res<Time>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: MessageReader<MouseMotion>,
    (buttons, mut wheel): (Option<Res<ButtonInput<MouseButton>>>, Option<MessageReader<bevy::input::mouse::MouseWheel>>),
    mut caught: Local<bool>,
    panel: Res<PanelOpen>,
    mut intent: ResMut<PlayerIntent>,
) {
    intent.interact = false;
    intent.bookmark = false;
    intent.throw = false;
    intent.light = false;
    intent.pebble = false;
    intent.grab = false;
    (intent.use_hand, intent.using, intent.second, intent.next_tool) = (false, false, false, false);
    let (mut turned, mut notches) = (false, 0.0);
    for by in wheel.iter_mut().flat_map(|w| w.read()) {
        (turned, notches) = (true, notches + if by.y == 0.0 { 0.0 } else { by.y.signum() });
    }
    (intent.hand, intent.notches) = (Vec2::ZERO, if panel.0 { 0.0 } else { notches });
    if panel.0 {
        // In the browser a key let go while typing is never heard of: let go of them all now.
        // A window hears it, and the menu wants to know what is held down.
        if cfg!(target_arch = "wasm32") {
            keys.release_all();
        }
        mouse.clear();
        *caught = false;
        intent.travel = Vec3::ZERO;
        intent.sprint = false;
        intent.jump = false;
        intent.crouch = false;
        return;
    }

    // In the browser the page reports the mouse itself: see ui/web.rs.
    if cfg!(not(target_arch = "wasm32")) {
        intent.turn(hand(mouse.read().map(|m| m.delta), &mut caught));
    }

    let axis = |plus: &[KeyCode], minus: &[KeyCode]| {
        keys.any_pressed(plus.iter().copied()) as i8 as f32
            - keys.any_pressed(minus.iter().copied()) as i8 as f32
    };
    use KeyCode::*;
    let turn = Vec2::new(axis(&[ArrowRight], &[ArrowLeft]), axis(&[ArrowDown], &[ArrowUp]));
    let step = KEY_LOOK_SPEED * time.delta_secs().min(0.05);
    intent.turn_radians(turn * step);

    intent.travel = Vec3::new(
        axis(&[KeyD], &[KeyA]),
        axis(&[Space, KeyR], &[ControlLeft, KeyQ]),
        axis(&[KeyW], &[KeyS]),
    );
    intent.sprint = keys.any_pressed([ShiftLeft, ShiftRight]);
    intent.jump |= keys.just_pressed(Space);
    // A tap and not a hold: the browser closes the page on Ctrl with W.
    intent.crouch |= keys.any_just_pressed([ControlLeft, ControlRight]);
    // The key and not its lamp: every press counts once, whether capitals are on or off.
    intent.toggle_mode |= keys.just_pressed(CapsLock);
    intent.interact = keys.just_pressed(KeyE);
    intent.bookmark = keys.just_pressed(KeyC);
    intent.throw = keys.just_pressed(KeyF);
    intent.light = keys.just_pressed(KeyL);
    intent.pebble = keys.just_pressed(KeyX);
    intent.grab = keys.just_pressed(KeyG);
    intent.change_view = keys.just_pressed(KeyV);
    if let Some(buttons) = buttons {
        intent.use_hand = buttons.just_pressed(MouseButton::Left);
        intent.using = buttons.pressed(MouseButton::Left);
        // Also when it was let go again within the same picture.
        intent.second = buttons.pressed(MouseButton::Right) || buttons.just_pressed(MouseButton::Right);
    }
    intent.next_tool = keys.just_pressed(KeyZ) || turned && intent.lent.is_none();
}

/// How far the mouse was moved by hand. The first movement after it is caught may be the
/// way from wherever the pointer was, and does not count.
fn hand(moves: impl Iterator<Item = Vec2>, caught: &mut bool) -> Vec2 {
    let mut sum = Vec2::ZERO;
    for by in moves {
        debug!("mouse {by}");
        if std::mem::replace(caught, true) && by.abs().max_element() < JUMP {
            sum += by;
        }
    }
    sum
}

impl PlayerIntent {
    /// Turn by a mouse movement in pixels.
    pub fn turn(&mut self, pixels: Vec2) {
        self.hand += pixels;
        self.turn_radians(pixels * self.lent.unwrap_or(1.0) * self.sensitivity * BASE_SENSITIVITY / self.zoom.max(1.0));
    }

    fn turn_radians(&mut self, by: Vec2) {
        self.yaw -= by.x;
        self.pitch = (self.pitch - by.y).clamp(-MAX_PITCH, MAX_PITCH);
    }
}

fn apply_settings(
    mut requests: MessageReader<ToGame>,
    mut intent: ResMut<PlayerIntent>,
    mut panel: ResMut<PanelOpen>,
) {
    for request in requests.read() {
        match request {
            ToGame::Panel { open } => panel.0 = *open,
            ToGame::Settings { sensitivity: Some(s), .. } => {
                intent.sensitivity = s.clamp(0.2, 3.3);
            }
            ToGame::Pace { times } if times.is_finite() => intent.pace = times.clamp(0.1, 10.0),
            _ => {}
        }
    }
}

/// Send the exact view out, so Blender can render from the same spot.
fn bookmark(
    intent: Res<PlayerIntent>,
    mut requests: MessageReader<ToGame>,
    camera: Single<&Transform, With<super::PlayerCamera>>,
    mut ui: MessageWriter<ToUi>,
) {
    let asked = requests.read().filter(|r| matches!(r, ToGame::Bookmark)).count() > 0;
    if asked || intent.bookmark {
        ui.write(ToUi::Bookmark {
            pos: camera.translation.into(),
            target: (camera.translation + camera.forward() * 12.0).into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_hand_turns_the_view() {
        let mut caught = false;
        let by = |x: f32| Vec2::new(x, 0.0);
        assert_eq!(hand([by(120.0), by(3.0), by(4.0)].into_iter(), &mut caught), by(7.0));
        assert_eq!(hand([by(640.0), by(-5.0)].into_iter(), &mut caught), by(-5.0));
    }

    #[test]
    fn under_a_panel_nobody_walks_but_the_menu_knows_what_is_held() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<MouseMotion>()
            .init_resource::<PanelOpen>()
            .init_resource::<PlayerIntent>()
            .add_systems(Update, read_input);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        app.update();
        assert!(app.world().resource::<PlayerIntent>().travel != Vec3::ZERO);
        app.world_mut().resource_mut::<PanelOpen>().0 = true;
        app.update();
        assert_eq!(app.world().resource::<PlayerIntent>().travel, Vec3::ZERO);
        assert!(app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::KeyW));
    }
}
