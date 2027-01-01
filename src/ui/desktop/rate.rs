//! Top right, small: how many pictures a second, how long one takes, and the slowest of the last seconds.
//! In two lines, so that it stays clear of the compass on a narrow screen. Twice a second and no more often. `fps on` and `fps off`, or the settings; H hides it with the map.

use bevy::prelude::*;

use super::Panel;
use super::chart::EDGE;
use super::curtain::Curtain;
use super::keep::Kept;
use super::look::{font, glass, pearl, shadow};

/// Real seconds between two readings, and how many of them the slowest one is taken from.
const EACH: f32 = 0.5;
const BACK: usize = 8;

#[derive(Component)]
struct Rate;

pub struct RatePlugin;

impl Plugin for RatePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (show, count).after(super::press_keys));
    }
}

fn setup(mut commands: Commands) {
    let node = Node { position_type: PositionType::Absolute, right: px(EDGE), top: px(EDGE), padding: UiRect::axes(px(8), px(2)), ..default() };
    commands.spawn((Rate, GlobalZIndex(23), Visibility::Hidden, node, BackgroundColor(glass()), Text::new(""), TextLayout::justify(Justify::Right), font(13.0), TextColor(pearl()), shadow()));
}

fn show(kept: Res<Kept>, panel: Res<Panel>, curtain: Res<Curtain>, mut rate: Single<&mut Visibility, With<Rate>>) {
    let shown = kept.fps && kept.chart && (curtain.hides() || !matches!(*panel, Panel::Arriving | Panel::Failed(_) | Panel::Paused | Panel::Picture | Panel::Person | Panel::Bag));
    rate.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
}

/// What was measured since the last reading, and the slowest picture of each reading before.
#[derive(Default)]
struct Count {
    long: f32,
    pictures: u32,
    slowest: f32,
    before: Vec<f32>,
}

impl Count {
    /// One more picture, that took so many seconds. Now and then there is something to say.
    fn add(&mut self, took: f32) -> Option<String> {
        self.long += took;
        self.pictures += 1;
        self.slowest = self.slowest.max(took);
        if self.long < EACH {
            return None;
        }
        self.before.push(self.slowest);
        if self.before.len() > BACK {
            self.before.remove(0);
        }
        let each = self.long / self.pictures as f32;
        let worst = self.before.iter().copied().fold(0.0, f32::max);
        (self.long, self.pictures, self.slowest) = (0.0, 0, 0.0);
        Some(format!("{:.0} fps  {:.1} ms\nslowest {:.1}", 1.0 / each, each * 1000.0, worst * 1000.0))
    }
}

fn count(time: Res<Time<Real>>, mut so_far: Local<Count>, rate: Single<(&mut Text, &Visibility), With<Rate>>) {
    let said = so_far.add(time.delta_secs());
    let (mut text, seen) = rate.into_inner();
    if let Some(said) = said.filter(|s| *seen != Visibility::Hidden && *s != text.0) {
        text.0 = said;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twice_a_second_with_the_slowest_of_the_last_four() {
        let mut count = Count::default();
        // One late picture, then a steady hundred a second.
        assert_eq!(count.add(0.05), None);
        let said: Vec<String> = (0..700).filter_map(|_| count.add(0.01)).collect();
        assert!((13..=14).contains(&said.len()), "{}", said.len());
        assert!(said[0].ends_with("slowest 50.0"), "{}", said[0]);
        assert!(said[13 - 1].starts_with("100 fps  10.0 ms") && said[12].ends_with("slowest 10.0"), "{}", said[12]);
    }
}
