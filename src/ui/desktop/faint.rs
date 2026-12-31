//! The picture goes dark when somebody has no health left, and comes back where they wake up: `player/harm.rs`.

use bevy::prelude::*;

use crate::messages::ToUi;

#[derive(Component)]
struct Dark;

pub struct FaintPlugin;

impl Plugin for FaintPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, darken);
    }
}

/// Over the world, and under everything one reads.
fn setup(mut commands: Commands) {
    let all = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    commands.spawn((Dark, GlobalZIndex(10), Visibility::Hidden, all, BackgroundColor(Color::BLACK)));
}

fn darken(mut events: MessageReader<ToUi>, dark: Single<(&mut BackgroundColor, &mut Visibility), With<Dark>>) {
    let Some(much) = events.read().filter_map(|e| if let ToUi::Health { dark, .. } = e { Some(*dark) } else { None }).last() else { return };
    let (mut color, mut seen) = dark.into_inner();
    color.0 = Color::BLACK.with_alpha(much);
    seen.set_if_neq(if much > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
}
