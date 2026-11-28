use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, StandardMaterial},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

/// Polished metal: a `StandardMaterial` lit by the scene's lights, whose flat ambient reflection is
/// replaced by a matcap, a painted sphere looked up by the surface normal, in proportion to its
/// `metallic`. The reflection follows the camera, not the room; its brightness follows the ambient
/// light.
pub type MetalMaterial = ExtendedMaterial<StandardMaterial, MetalExtension>;

#[derive(AsBindGroup, TypePath, Debug, Clone, Default, Asset)]
pub struct MetalExtension {
    #[texture(100)]
    #[sampler(101)]
    pub matcap: Handle<Image>,
}

impl MaterialExtension for MetalExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/metal.wesl".into()
    }
}
