use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// A round glass vessel of liquid, set in a border image: three layers of waves, far to front,
/// over an empty background, the border drawn over them all. The shader moves the waves by the
/// global time; what a blow changes is written here.
///
/// The glass is a circle of radius 1, y up, from its center. Colors are sRGB, as the shader mixes
/// them as the screen's colors are, like the gauge's bench did.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone, PartialEq)]
pub struct HealthGaugeMaterial {
    #[uniform(0)]
    pub empty: Vec4,
    #[uniform(0)]
    pub far_color: Vec4,
    #[uniform(0)]
    pub middle_color: Vec4,
    #[uniform(0)]
    pub front_color: Vec4,
    /// Each layer's surface: its height at the middle, its waves' height, its waves' number (in
    /// radians per unit across), and their speed (in waves a second). Speeds that are whole
    /// multiples of 0.05 waves a second keep the waves seamless when the global time wraps, every
    /// hour.
    #[uniform(0)]
    pub far_wave: Vec4,
    #[uniform(0)]
    pub middle_wave: Vec4,
    #[uniform(0)]
    pub front_wave: Vec4,
    /// How far each layer, far to front, darkens with depth.
    #[uniform(0)]
    pub gradients: Vec3,
    /// The metal of the border, which recolors it by its own light and shade.
    #[uniform(0)]
    pub metal: Vec4,
    /// The slope every surface leans by, about the glass's middle.
    #[uniform(0)]
    pub lean: f32,
    /// How much darker the glass is toward its edge.
    #[uniform(0)]
    pub shading: f32,
    /// The glass's radius, as a share of the node's width.
    #[uniform(0)]
    pub glass_radius: f32,
    /// Drawn over the liquid, centered on the glass. Only its alpha and blue are read: its blue is
    /// the metal's lightness.
    #[texture(1)]
    #[sampler(2)]
    pub border: Handle<Image>,
}

impl UiMaterial for HealthGaugeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/health_gauge.wesl".into()
    }
}
