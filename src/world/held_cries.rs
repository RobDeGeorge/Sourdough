//! What it sounds like when something comes into the hand and goes out of it (the owner's note 94): steel along leather, a shaft in the
//! palm, a gun that wakes. `in_hand.rs` says when; what one carries about, a lantern or a crate, is seen here.

use bevy::prelude::*;

use super::broken::bench;
use super::hearing::HearingSystems;
use super::loose::Hands;
use super::{orders::is_a, pseudo_rand};
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

pub struct HeldCriesPlugin;

impl Plugin for HeldCriesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, carries.in_set(HearingSystems).run_if(in_state(AppState::Playing)));
    }
}

fn of_a_tool(name: &str) -> Option<&'static str> {
    match name {
        "Sword" => Some("hold_sword"),
        "Axe" => Some("hold_axe"),
        "Hammer" => Some("hold_hammer"),
        "Portal_Gun" => Some("hold_portal"),
        "Laser_Rifle" => Some("hold_rifle"),
        _ => None,
    }
}

/// `hands.quick` as the sounds take it: 0 is three times as quick, 1 two and a half times as slow.
fn slow(quick: f32) -> f32 {
    ((3.0 / quick.clamp(0.4, 3.0)).ln() / 7.5f32.ln()).clamp(0.0, 1.0)
}

fn tell(what: &'static str, up: bool, quick: f32, ear: &Transform, seed: u32) -> ToUi {
    // Down there where the hand is; and no two times as firmly.
    let off = ear.rotation * Vec3::new(if what == "hold_sword" { -0.05 } else { 0.25 }, -0.45, -0.45);
    ToUi::Tree { what, turns: [0.45 + 0.5 * pseudo_rand(seed), up as u8 as f32, slow(quick)], off: off.to_array() }
}

/// A tool comes up or goes down.
pub(super) fn tool(switches: &Switches, name: &str, up: bool, quick: f32, ear: &Transform, seed: u32) -> Option<ToUi> {
    of_a_tool(name).filter(|_| bench(switches)).map(|what| tell(what, up, quick, ear, seed))
}

/// Taken up and let go: what then falls knocks by itself.
fn carries(
    time: Res<Time>,
    switches: Res<Switches>,
    hands: Res<Hands>,
    names: Query<&Name>,
    ear: Single<&Transform, With<PlayerCamera>>,
    mut had: Local<Option<Entity>>,
    mut ui: MessageWriter<ToUi>,
) {
    if *had == hands.0 {
        return;
    }
    let was = std::mem::replace(&mut *had, hands.0);
    if !bench(&switches) {
        return;
    }
    // What broke in the hands or was left behind with its world is not there any more.
    for (one, up) in [(was, false), (hands.0, true)] {
        let Some(name) = one.and_then(|e| names.get(e).ok()) else { continue };
        let what = if is_a(name, "lantern") { "hold_lantern" } else if is_a(name, "crate") || is_a(name, "barrel") { "hold_crate" } else { continue };
        ui.write(tell(what, up, 1.0, &ear, time.elapsed().as_millis() as u32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quicker_hands_are_told_as_quicker() {
        assert!(slow(3.0) == 0.0 && (slow(1.0) - 0.545).abs() < 0.001 && (slow(0.4) - 1.0).abs() < 0.001);
        assert!(slow(0.0) == 1.0 && slow(99.0) == 0.0);
    }

    #[test]
    fn a_lantern_is_heard_when_taken_and_when_let_go() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).init_resource::<Hands>().insert_resource(Switches::with(&["sound_bench", "sound_guns"])).add_message::<ToUi>().add_systems(Update, carries);
        app.world_mut().spawn((PlayerCamera::default(), Transform::default()));
        let lantern = app.world_mut().spawn(Name::new("Prop_Lantern_1")).id();
        let heard = |app: &mut App, holds: Option<Entity>| {
            app.world_mut().resource_mut::<Hands>().0 = holds;
            app.update();
            app.world_mut().resource_mut::<Messages<ToUi>>().drain().filter_map(|m| if let ToUi::Tree { what, turns, .. } = m { Some((what, turns[1])) } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(heard(&mut app, Some(lantern)), [("hold_lantern", 1.0)]);
        assert!(heard(&mut app, Some(lantern)).is_empty());
        assert_eq!(heard(&mut app, None), [("hold_lantern", 0.0)]);
    }
}
