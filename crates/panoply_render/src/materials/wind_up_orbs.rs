use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// The most orbs a [`WindUpOrbsMaterial`] draws.
pub const MAX_ORBS: usize = 8;

/// Glass orbs that light one after another, the last with a glow around it, in one UI quad without
/// textures. One quad for them all, since nodes are placed on whole pixels, and orbs this small
/// would shift against each other as they move. Lengths are logical pixels.
///
/// Colors are sRGB, as the shader mixes them as the screen's colors are.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone, PartialEq)]
pub struct WindUpOrbsMaterial {
    /// Each orb's center, from the node's top left, and in `z` its light: 0 dark, 1 lit, and more
    /// as it flashes.
    #[uniform(0)]
    pub orbs: [Vec4; MAX_ORBS],
    /// The glass of an unlit orb, at its upper right and at its lower left, where light gathers.
    #[uniform(0)]
    pub dark_deep: Vec4,
    #[uniform(0)]
    pub dark_pale: Vec4,
    /// Of a lit one.
    #[uniform(0)]
    pub lit_deep: Vec4,
    #[uniform(0)]
    pub lit_pale: Vec4,
    /// Of the last, lit.
    #[uniform(0)]
    pub last_deep: Vec4,
    #[uniform(0)]
    pub last_pale: Vec4,
    /// Around the last while it is lit; its alpha is the glow's strength.
    #[uniform(0)]
    pub glow: Vec4,
    /// The line around each orb, opaque.
    #[uniform(0)]
    pub ink: Vec4,
    /// The node's size.
    #[uniform(0)]
    pub size: Vec2,
    /// How many of `orbs` there are.
    #[uniform(0)]
    pub count: u32,
    #[uniform(0)]
    pub radius: f32,
    /// The width of the line around each orb.
    #[uniform(0)]
    pub contour: f32,
    /// How far the glow reaches past the line.
    #[uniform(0)]
    pub glow_width: f32,
}

impl UiMaterial for WindUpOrbsMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/wind_up_orbs.wesl".into()
    }
}
