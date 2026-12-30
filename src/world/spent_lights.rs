//! A light that is out draws no more shadows.
//!
//! The engine keeps a view for each of the six sides of a lamp that throws live shadows, and takes them away when it sees the
//! lamp again with its shadows off. A lamp that is hidden in the same picture it never sees again, and drew the six sides on and
//! on for a light that is not there: a lantern put down and lit from its own map, one put out, the camp fire behind one's back.
//! Half a millisecond of the card and more of the processor for each (measured in the keeper's room).
//!
//! The engine's fault, bevy_pbr 0.20.1, src/render/light.rs: `extract_lights` (line 482, spot lights 614) takes `ExtractedPointLight`
//! from a hidden light, and `prepare_lights` (line 1593) clears `PointAndSpotLightViewEntities` only of lights that still have it.
//! Once that is mended there this file can go.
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
/// What `extract_lights` has just ordered is not done yet when this runs, so whether the light is still gone is asked when it is
/// this order's turn: one that was hidden for a single picture would lose the list it needs, and be dark.
fn clear_away(mut commands: Commands, spent: Query<(Entity, &PointAndSpotLightViewEntities), Without<ExtractedPointLight>>) {
    for (light, views) in &spent {
        if !views.is_empty() {
            commands.queue(move |world: &mut World| {
                if let Ok(mut light) = world.get_entity_mut(light)
                    && !light.contains::<ExtractedPointLight>()
                {
                    light.remove::<PointAndSpotLightViewEntities>();
                }
            });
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

    fn shining() -> ExtractedPointLight {
        ExtractedPointLight {
            color: LinearRgba::WHITE,
            intensity: 1.0,
            range: 1.0,
            radius: 0.0,
            transform: default(),
            shadow_maps_enabled: true,
            contact_shadows_enabled: false,
            shadow_depth_bias: 0.0,
            shadow_normal_bias: 0.0,
            shadow_map_near_z: 0.1,
            spot_light_angles: None,
            volumetric: false,
            soft_shadows_enabled: false,
            affects_lightmapped_mesh_diffuse: false,
        }
    }

    #[test]
    fn a_light_that_comes_back_in_the_same_picture_keeps_its_views() {
        #[derive(Resource)]
        struct Lamp(Entity);
        let mut app = App::new();
        // As in `ExtractSchedule`: what the first one orders is not done yet when the second one looks.
        app.add_systems(Update, ((|mut commands: Commands, lamp: Res<Lamp>| {
            commands.entity(lamp.0).insert(shining());
        }), clear_away).chain_ignore_deferred());
        let view = app.world_mut().spawn_empty().id();
        let mut views = PointAndSpotLightViewEntities::default();
        views.push(view);
        let lamp = app.world_mut().spawn(views).id();
        app.insert_resource(Lamp(lamp));
        app.update();
        let lamp = app.world().entity(lamp);
        assert!(lamp.contains::<ExtractedPointLight>());
        assert_eq!(lamp.get::<PointAndSpotLightViewEntities>().map(|v| v.len()), Some(1));
    }
}
