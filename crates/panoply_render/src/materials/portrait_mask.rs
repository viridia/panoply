use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// A portrait image shown through a mask: the portrait's alpha times the mask's, where the mask
/// covers. The mask is placed by `mask_rect`, so it can be larger or smaller than the portrait and
/// line up with a frame drawn around it.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct PortraitMaskMaterial {
    /// Where the mask lies, in the node's UV space: its top left corner, then its size. A size of
    /// zero shows the portrait unmasked.
    #[uniform(0)]
    pub mask_rect: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub portrait: Handle<Image>,
    /// Only its alpha is read.
    #[texture(3)]
    #[sampler(4)]
    pub mask: Handle<Image>,
}

impl UiMaterial for PortraitMaskMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/portrait_mask.wesl".into()
    }
}
