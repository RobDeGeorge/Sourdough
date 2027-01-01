//! Light hanging in misty air: soft-edged beams and halos.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct BeamMaterial {
    #[uniform(0)]
    glow: Glow,
}

#[derive(ShaderType, Debug, Clone)]
struct Glow {
    color: LinearRgba,
    shape: Vec4,
    axis: Vec4,
}

impl BeamMaterial {
    /// For a [`beam_mesh`]. Alpha is the strength at the lamp.
    pub fn beam(color: LinearRgba) -> Self {
        Self { glow: Glow { color, shape: Vec4::new(2.2, 1.0, 0.0, 0.0), axis: Vec4::ZERO } }
    }

    /// For a round rod along `way`, as bright from end to end: soft towards its outline from wherever one looks.
    pub fn ray(color: LinearRgba, way: Dir3, soft: f32) -> Self {
        Self { glow: Glow { color, shape: Vec4::new(soft, 0.0, 1.0, 0.0), axis: way.extend(1.0) } }
    }

    /// A ray that has turned, for `ray`.
    pub fn set_way(&mut self, way: Dir3) {
        self.glow.axis = way.extend(1.0);
    }

    /// For a ball: brightest in its middle, and without an outline.
    pub fn halo(color: LinearRgba, soft: f32) -> Self {
        Self { glow: Glow { color, shape: Vec4::new(soft, 0.0, 1.0, 0.0), axis: Vec4::ZERO } }
    }

    pub fn strength(&self) -> f32 {
        self.glow.color.alpha
    }

    pub fn set_strength(&mut self, strength: f32) {
        self.glow.color.alpha = strength;
    }
}

impl Material for BeamMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/beam.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
}

pub struct BeamPlugin;

impl Plugin for BeamPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::ready::PaintPlugin::<BeamMaterial>::default());
    }
}

/// An open cone from the origin along `aim`. V runs from 0 at the lamp to 1.
pub fn beam_mesh(aim: Vec3, length: f32, near_radius: f32, far_radius: f32) -> Mesh {
    const SIDES: u32 = 48;
    const RINGS: u32 = 12;
    let turn = Quat::from_rotation_arc(Vec3::NEG_Z, aim.normalize());
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for ring in 0..=RINGS {
        let v = ring as f32 / RINGS as f32;
        let radius = near_radius + (far_radius - near_radius) * v;
        for side in 0..=SIDES {
            let u = side as f32 / SIDES as f32;
            let (sin, cos) = (u * std::f32::consts::TAU).sin_cos();
            positions.push((turn * Vec3::new(cos * radius, sin * radius, -v * length)).to_array());
            normals.push((turn * Vec3::new(cos, sin, 0.0)).to_array());
            uvs.push([u, v]);
        }
    }
    let mut indices = Vec::new();
    let row = SIDES + 1;
    for ring in 0..RINGS {
        for side in 0..SIDES {
            let a = ring * row + side;
            indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}
