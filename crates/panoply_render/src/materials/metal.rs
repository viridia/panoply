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

/// Bindless, so that the metal materials share a bind group and batch with one another. Its index
/// table, after `StandardMaterial`'s, takes bindless indices 50 and 51 and binding 100; without
/// bindless, the texture and sampler are bound at 50 and 51.
#[derive(AsBindGroup, TypePath, Debug, Clone, Default, Asset)]
#[bindless(index_table(range(50..52), binding(100)))]
pub struct MetalExtension {
    #[texture(50)]
    #[sampler(51)]
    pub matcap: Handle<Image>,
}

impl MaterialExtension for MetalExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/metal.wesl".into()
    }
}
