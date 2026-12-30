//! The slip of paper in Last Boat, on the right: what the boat wants, how long it waits, the points.
//! What is on it comes whole from `world/last_boat.rs`, in `ToUi::Slip`. R begins another shift.

use bevy::prelude::*;

use super::Panel;
use super::look::{bold, font, glass, gold, muted, palette, pearl, rim, words};
use crate::messages::{Slip, ToGame, ToUi};

#[derive(Component)]
struct Paper;

/// What was last heard, and in which area.
#[derive(Resource, Default)]
struct Heard {
    area: String,
    slip: Option<Slip>,
}

pub struct SlipPlugin;

impl Plugin for SlipPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Heard>().add_systems(Startup, setup).add_systems(Update, (hear, draw, again).chain().after(super::press_keys));
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Paper,
        GlobalZIndex(23),
        Visibility::Hidden,
        BackgroundColor(glass()),
        BorderColor::from(rim()),
        Node {
            position_type: PositionType::Absolute,
            right: px(28),
            top: px(72),
            width: px(340),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            padding: UiRect::axes(px(18), px(14)),
            border: UiRect::all(px(1)),
            ..default()
        },
    ));
}

fn hear(mut events: MessageReader<ToUi>, mut heard: ResMut<Heard>) {
    for event in events.read() {
        match event {
            ToUi::Arriving { area } => *heard = Heard { area: area.clone(), slip: None },
            ToUi::Slip(slip) => heard.slip = Some(slip.clone()),
            _ => {}
        }
    }
}

pub fn clock(left: u32) -> String {
    format!("{}:{:02}", left / 60, left % 60)
}

fn draw(mut commands: Commands, heard: Res<Heard>, panel: Res<Panel>, paper: Single<(Entity, &mut Visibility), With<Paper>>, mut was: Local<Option<Slip>>) {
    let (paper, mut seen) = paper.into_inner();
    let shown = heard.slip.is_some() && matches!(*panel, Panel::None);
    seen.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    let Some(slip) = &heard.slip else { return };
    if was.as_ref() == Some(slip) {
        return;
    }
    *was = Some(slip.clone());
    let [_, bad, _, good, ..] = palette();
    commands.entity(paper).despawn_children().with_children(|paper| {
        let row = || Node { justify_content: JustifyContent::SpaceBetween, column_gap: px(12), ..default() };
        paper.spawn(row()).with_children(|row| {
            row.spawn((Text::new(&slip.title), bold(17.0), TextColor(gold())));
            if let Some(left) = slip.left {
                row.spawn((Text::new(clock(left)), bold(19.0), TextColor(if left <= 15 { bad } else { pearl() }), TextLayout::no_wrap()));
            }
        });
        if !slip.says.is_empty() {
            paper.spawn(words(&slip.says, 13.0, muted()));
        }
        for (name, there, way) in &slip.lines {
            paper.spawn(row()).with_children(|row| {
                let (mark, color) = if *there { ("[x]", good) } else { ("[ ]", pearl()) };
                row.spawn((Text::new(format!("{mark} {name}")), font(14.0), TextColor(color)));
                row.spawn((Text::new(way), font(12.0), TextColor(muted()), TextLayout::no_wrap()));
            });
        }
        let best = if slip.best > 0 { format!("best {}", slip.best) } else { String::new() };
        paper.spawn(Node { margin: UiRect::top(px(4)), ..row() }).with_children(|row| {
            row.spawn((Text::new(format!("{} points", slip.score)), font(13.0), TextColor(pearl())));
            row.spawn((Text::new(best), font(13.0), TextColor(muted())));
        });
        if slip.over {
            paper.spawn((Text::new("R  another shift"), bold(14.0), TextColor(gold())));
        }
    });
}

fn again(heard: Res<Heard>, panel: Res<Panel>, keys: Res<ButtonInput<KeyCode>>, mut game: MessageWriter<ToGame>) {
    if matches!(*panel, Panel::None) && heard.slip.as_ref().is_some_and(|s| s.over) && keys.just_pressed(KeyCode::KeyR) {
        game.write(ToGame::Travel { area: heard.area.clone(), spawn: None });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_minute_has_sixty_seconds() {
        assert_eq!(super::clock(125), "2:05");
        assert_eq!(super::clock(9), "0:09");
    }
}
