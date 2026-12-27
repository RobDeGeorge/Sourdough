//! Settings that change while somebody is playing. Claude sends them with
//! `scripts/talk tune`; the page passes the whole set on each time it changes.
//! What the owner likes is then built in properly, and taken out of there.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::boat::Boat;
use super::day::Hour;
use super::loose::Loose;
use crate::area::{CurrentArea, InArea};
use crate::messages::ToGame;
use crate::state::AppState;

/// How many times the usual each thing is. `scripts/talk` lists the names too.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tune {
    /// The sun, or the moon at night, as a light.
    pub light: f32,
    /// What the sky itself gives, in the shadows too.
    pub sky_light: f32,
    /// The colours of the sky.
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub haze: f32,
    pub mist: f32,
    /// How lamps light the air round them.
    pub glow: f32,
    /// The body of the sea.
    pub sea: f32,
    pub stars: f32,
    pub twinkle: f32,
    /// How solid things are put in order for drawing: `order.rs`. For measuring.
    pub order: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self { light: 1.0, sky_light: 1.0, red: 1.0, green: 1.0, blue: 1.0, haze: 1.0, mist: 1.0, glow: 1.0, sea: 1.0, stars: 1.0, twinkle: 1.0, order: 1.0 }
    }
}

impl Tune {
    /// Nothing sent from outside may turn the picture to nonsense.
    fn sane(mut self) -> Self {
        for v in [
            &mut self.light, &mut self.sky_light, &mut self.red, &mut self.green, &mut self.blue,
            &mut self.haze, &mut self.mist, &mut self.glow, &mut self.sea, &mut self.stars,
            &mut self.twinkle, &mut self.order,
        ] {
            *v = if v.is_finite() { v.clamp(0.0, 10.0) } else { 1.0 };
        }
        self
    }

    pub fn touch(&self, sky: &mut Hour) {
        let tint = Vec3::new(self.red, self.green, self.blue);
        for c in [&mut sky.horizon, &mut sky.low, &mut sky.mid, &mut sky.zenith, &mut sky.sunset] {
            *c *= tint;
        }
        sky.lux *= self.light;
        sky.sky_light *= self.sky_light;
        sky.haze *= self.haze;
        sky.mist *= self.mist;
        sky.glow *= self.glow;
        sky.sea *= self.sea;
    }
}

/// Moved from where it was built: metres north, up and east, degrees round, and size.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Shift(pub [f32; 5]);

/// What was last asked for. It outlasts the area.
#[derive(Resource, Default)]
pub struct Tuned {
    pub tune: Tune,
    objects: HashMap<String, Shift>,
}

/// Where a moved thing was built.
#[derive(Component)]
struct Built(Transform);

pub struct TunePlugin;

impl Plugin for TunePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tuned>()
            .add_systems(Update, listen)
            .add_systems(Update, (touch_the_air, shift_things).after(listen).run_if(in_state(AppState::Playing)));
    }
}

fn listen(mut asked: MessageReader<ToGame>, mut tuned: ResMut<Tuned>) {
    for ask in asked.read() {
        if let ToGame::Tune { numbers, objects, .. } = ask {
            *tuned = Tuned { tune: numbers.clone().sane(), objects: objects.clone() };
        }
    }
}

fn touch_the_air(tuned: Res<Tuned>, mut area: ResMut<CurrentArea>) {
    // Telling the area it changed makes everything look at the hour afresh.
    if area.tune != tuned.tune {
        area.tune = tuned.tune.clone();
    }
}

fn shift_things(
    mut commands: Commands,
    tuned: Res<Tuned>,
    fresh: Query<(), Added<InArea>>,
    mut things: Query<(Entity, &Name, &mut Transform, Option<&Built>), (Without<Loose>, Without<Boat>)>,
) {
    if !tuned.is_changed() && fresh.is_empty() {
        return;
    }
    for (entity, name, mut at, built) in &mut things {
        let shift = tuned.objects.get(name.as_str()).filter(|s| s.0.iter().all(|v| v.is_finite()));
        let from = built.map_or(*at, |b| b.0);
        match (shift, built) {
            (Some(Shift([north, up, east, round, size])), _) => {
                if built.is_none() {
                    commands.entity(entity).insert(Built(from));
                }
                *at = Transform {
                    translation: from.translation + Vec3::new(*north, *up, *east),
                    rotation: Quat::from_rotation_y(-round.to_radians()) * from.rotation,
                    scale: from.scale * size.clamp(0.05, 20.0),
                };
            }
            (None, Some(_)) => {
                *at = from;
                commands.entity(entity).remove::<Built>();
            }
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_may_send_only_what_differs() {
        let ask = r#"{"type":"tune","numbers":{"haze":2.5,"stars":-3},"objects":{"Bench_1":[1,0,0,90,1]},"switches":{"ship_jets":false}}"#;
        let ToGame::Tune { numbers, objects, switches } = serde_json::from_str(ask).unwrap() else { panic!("not a tune") };
        let tune = numbers.sane();
        assert_eq!((tune.haze, tune.stars, tune.light), (2.5, 0.0, 1.0));
        assert_eq!(objects["Bench_1"], Shift([1.0, 0.0, 0.0, 90.0, 1.0]));
        assert!(!switches["ship_jets"]);
    }
}
