use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, StandardMaterial},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

/// Hair: a `StandardMaterial` for its diffuse and a band of shine across the strands, whose
/// direction is the mesh's `TANGENT` (D29). The base's `reflectance` should be 0, or its round
/// highlight shows too.
pub type HairMaterial = ExtendedMaterial<StandardMaterial, HairExtension>;

/// Bindless, so that the hair materials share a bind group and batch with one another. It has no
/// resources, but its index table, after `StandardMaterial`'s at binding 100, keeps one unused entry:
/// Bevy creates no buffer for an empty table, and then panics binding it.
#[derive(AsBindGroup, TypePath, Debug, Clone, Default, Asset)]
#[bindless(index_table(range(50..51), binding(100)))]
pub struct HairExtension {}

impl MaterialExtension for HairExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/hair.wesl".into()
    }
}
