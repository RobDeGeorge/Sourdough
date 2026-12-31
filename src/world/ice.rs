//! How ice is painted (`ice.wesl`): the spikes of the spell book, `shots.rs`. Flat sides one sees half through, white at the
//! edges and where they turn away from the eye.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::air::Air;
use super::day::Now;
use crate::area::CurrentArea;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Ice {
    /// x: how much light of its own.
    #[uniform(0)]
    glows: Vec4,
    #[uniform(100)]
    air: Air,
}

impl Ice {
    pub fn new(area: &CurrentArea, glows: f32) -> Self {
        Self { glows: Vec4::new(glows, 0.0, 0.0, 0.0), air: Air::of(area) }
    }
}

impl Material for Ice {
    fn fragment_shader() -> ShaderRef {
        "shaders/ice.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

pub struct IcePlugin;

impl Plugin for IcePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<Ice>::default()).add_systems(Update, hour.run_if(resource_exists::<CurrentArea>));
    }
}

fn hour(area: Res<CurrentArea>, now: Option<Res<Now>>, mut all: ResMut<Assets<Ice>>, mut fresh: MessageReader<AssetEvent<Ice>>) {
    let new = fresh.read().any(|e| matches!(e, AssetEvent::Added { .. }));
    let Some(now) = now.filter(|n| n.is_changed() || new) else { return };
    let air = Air::at(&area, &now);
    for (_, ice) in all.iter_mut() {
        ice.air.turn_to(&air);
    }
}
