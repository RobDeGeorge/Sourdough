//! A light that is out draws no more shadows.
//!
//! The engine keeps a view for each of the six sides of a lamp that throws live shadows, and takes them away when it sees the
//! lamp again with its shadows off. A lamp that is hidden in the same picture, as a lantern is once it is lit from its own map,
//! or one that is out of view by then, it never sees again: the six sides were drawn on and on for a light that is not there,
//! for as long as the game ran. Half a millisecond of the card and more of the processor (measured in the keeper's room).
//!
//! In `assets/switches.json`: `spent_lights`.

use bevy::pbr::{ExtractedPointLight, PointAndSpotLightViewEntities, extract_lights};
use bevy::prelude::*;
use bevy::render::{Extract, ExtractSchedule, RenderApp};

use crate::switches::Switches;

pub struct SpentLightsPlugin;

impl Plugin for SpentLightsPlugin {
    fn build(&self, app: &mut App) {
        // Where nothing is drawn there is no such world.
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, clear_away.after(extract_lights).run_if(wanted));
        }
    }
}

fn wanted(switches: Extract<Option<Res<Switches>>>) -> bool {
    switches.as_ref().is_some_and(|switches| switches.on("spent_lights"))
}

/// With the list of its views gone the engine takes them away itself. A lamp that shines again gets a new, empty list with its light.
fn clear_away(mut commands: Commands, spent: Query<(Entity, &PointAndSpotLightViewEntities), Without<ExtractedPointLight>>) {
    for (light, views) in &spent {
        if !views.is_empty() {
            commands.entity(light).remove::<PointAndSpotLightViewEntities>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_light_that_is_gone_and_has_views_left_loses_them() {
        let mut app = App::new();
        app.add_systems(Update, clear_away);
        let list = |world: &mut World| {
            let view = world.spawn_empty().id();
            let mut views = PointAndSpotLightViewEntities::default();
            views.push(view);
            views
        };
        let views = list(app.world_mut());
        let spent = app.world_mut().spawn(views).id();
        let empty = app.world_mut().spawn(PointAndSpotLightViewEntities::default()).id();
        app.update();
        assert!(!app.world().entity(spent).contains::<PointAndSpotLightViewEntities>());
        assert!(app.world().entity(empty).contains::<PointAndSpotLightViewEntities>());
    }
}
