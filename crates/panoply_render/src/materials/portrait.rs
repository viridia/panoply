use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, StandardMaterial},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

/// A portrait's shading, in place of a `StandardMaterial`'s on a portrait's copy of an actor: each
/// light lit in a soft-edged band rather than by Lambert's falloff, the side it leaves in a tint of
/// the ambient light, a rim along the silhouette, and on hair a banded shine. Its base's color,
/// textures and alpha are the material's it replaces; its lighting is its own, so the base's PBR
/// fields do nothing.
pub type PortraitMaterial = ExtendedMaterial<StandardMaterial, PortraitExtension>;

/// Bindless, so that a portrait's materials share a bind group and batch with one another; its
/// data goes in an array at binding 101, indexed from the table at binding 100.
#[derive(AsBindGroup, TypePath, Debug, Clone, Asset)]
#[data(50, PortraitUniform, binding_array(101))]
#[bindless(index_table(range(50..51), binding(100)))]
pub struct PortraitExtension {
    /// What the ambient light is multiplied by: the color of the side no light reaches.
    pub shade: LinearRgba,
    /// The rim's color, added at full strength where the surface turns edge-on to the camera.
    pub rim: LinearRgba,
    /// How fast the rim falls off from the silhouette inward: higher is thinner.
    pub rim_power: f32,
    /// How far past the terminator a light reaches, in `N·L`: 0 stops at it, 1 wraps to the back.
    pub wrap: f32,
    /// Where on the wrapped `N·L` a light's band ends, from 0 to 1.
    pub threshold: f32,
    /// Half the width of a band's soft edge, in wrapped `N·L`: 0 is a hard cel edge.
    pub softness: f32,
    /// Whether it replaced a `HairMaterial`, and gives the strands a band of shine, as hair's
    /// (D29) but cut at `threshold` and `softness`. The mesh's `TANGENT` is the strand.
    pub hair: bool,
    /// The shine's strength, on hair.
    pub shine: f32,
}

impl Default for PortraitExtension {
    fn default() -> Self {
        Self {
            shade: LinearRgba::WHITE,
            rim: LinearRgba::BLACK,
            rim_power: 3.0,
            wrap: 0.5,
            threshold: 0.4,
            softness: 0.15,
            hair: false,
            shine: 0.07,
        }
    }
}

/// [`PortraitExtension`] as the shader reads it.
#[derive(Clone, Default, ShaderType)]
pub struct PortraitUniform {
    shade: Vec4,
    rim: Vec4,
    /// `wrap`, `threshold`, `softness`, `rim_power`.
    ramp: Vec4,
    /// The shine's strength, 0 on all but hair; the rest unused.
    shine: Vec4,
}

impl From<&PortraitExtension> for PortraitUniform {
    fn from(extension: &PortraitExtension) -> Self {
        Self {
            shade: extension.shade.to_vec4(),
            rim: extension.rim.to_vec4(),
            ramp: Vec4::new(
                extension.wrap,
                extension.threshold,
                extension.softness,
                extension.rim_power,
            ),
            shine: Vec4::new(
                if extension.hair { extension.shine } else { 0.0 },
                0.0,
                0.0,
                0.0,
            ),
        }
    }
}

impl MaterialExtension for PortraitExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/portrait.wesl".into()
    }
}
