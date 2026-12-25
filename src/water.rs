use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct OceanUniforms {
    pub deep_color: Vec4,
    pub shallow_color: Vec4,
    pub sky_horizon: Vec4,
    pub sky_zenith: Vec4,
    pub luma_dir: Vec4,
    pub vesper_dir: Vec4,
    pub beacon_pos: Vec4,
    pub params: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct OceanMaterial {
    #[uniform(0)]
    pub uniforms: OceanUniforms,
    #[texture(1)]
    #[sampler(2)]
    pub normal_texture: Handle<Image>,
}

impl Material for OceanMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/ocean.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}
