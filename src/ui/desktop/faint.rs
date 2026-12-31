//! The picture goes dark when somebody has no health left, and comes back where they wake up: `player/harm.rs`. When something hurts,
//! its edge reddens for a moment, more on the side that it came from; with little left it stays a little red.

use bevy::prelude::*;

use crate::messages::ToUi;

#[derive(Component)]
struct Dark;

/// Seconds until the red has nearly gone.
const FADES: f32 = 0.7;
/// With less than this left the edge stays red, and so much of it at the very end.
const LITTLE: f32 = 0.3;
const STAYS: f32 = 0.35;

/// The red at the edge, left and right.
#[derive(Component, Default)]
struct Edge {
    now: [f32; 2],
    left: f32,
}

/// What one harm adds, left and right.
fn reddens(much: f32, side: f32) -> [f32; 2] {
    let all = (0.25 + 1.2 * much).min(0.75);
    [all * (1.0 - side).clamp(0.15, 1.0), all * (1.0 + side).clamp(0.15, 1.0)]
}

/// How red it stays with so much left.
fn stays(left: f32) -> f32 {
    STAYS * (1.0 - left / LITTLE).clamp(0.0, 1.0)
}

fn red(much: [f32; 2]) -> BackgroundGradient {
    let from = |a: f32| vec![ColorStop::percent(Color::srgba(0.45, 0.02, 0.01, a), 0.0), ColorStop::percent(Color::srgba(0.45, 0.02, 0.01, 0.0), 22.0)];
    BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(from(much[0]))), Gradient::Linear(LinearGradient::to_left(from(much[1])))])
}

pub struct FaintPlugin;

impl Plugin for FaintPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (darken, redden));
    }
}

/// Over the world, and under everything one reads.
fn setup(mut commands: Commands) {
    let all = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    commands.spawn((Dark, GlobalZIndex(10), Visibility::Hidden, all, BackgroundColor(Color::BLACK)));
    let all = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    commands.spawn((Edge { left: 1.0, ..default() }, GlobalZIndex(9), Visibility::Hidden, all, red([0.0; 2])));
}

fn redden(time: Res<Time>, mut events: MessageReader<ToUi>, edge: Single<(&mut Edge, &mut BackgroundGradient, &mut Visibility)>) {
    let (mut edge, mut paint, mut seen) = edge.into_inner();
    let (mut now, mut left) = (edge.now, edge.left);
    for event in events.read() {
        match event {
            ToUi::Hurt { much, side } => now = std::array::from_fn(|i| now[i].max(reddens(*much, *side)[i])),
            ToUi::Health { left: to, .. } => left = *to,
            _ => {}
        }
    }
    let rests = stays(left);
    let fades = (-4.0 / FADES * time.delta_secs()).exp();
    now = now.map(|n| if n > rests + 0.004 { rests + (n - rests) * fades } else { rests });
    // Most of the time nothing hurts, and then nothing is touched.
    if (now, left) != (edge.now, edge.left) {
        (edge.now, edge.left) = (now, left);
        *paint = red(now);
        seen.set_if_neq(if now == [0.0; 2] { Visibility::Hidden } else { Visibility::Inherited });
    }
}

fn darken(mut events: MessageReader<ToUi>, dark: Single<(&mut BackgroundColor, &mut Visibility), With<Dark>>) {
    let Some(much) = events.read().filter_map(|e| if let ToUi::Health { dark, .. } = e { Some(*dark) } else { None }).last() else { return };
    let (mut color, mut seen) = dark.into_inner();
    color.0 = Color::BLACK.with_alpha(much);
    seen.set_if_neq(if much > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_redder_on_the_side_it_came_from_and_stays_only_with_little_left() {
        let [left, right] = reddens(0.14, 1.0);
        assert!(right > 2.0 * left && left > 0.0);
        assert_eq!(reddens(0.2, 0.0)[0], reddens(0.2, 0.0)[1]);
        assert!(stays(1.0) == 0.0 && stays(0.3) == 0.0 && stays(0.05) > 0.2);
    }
}
