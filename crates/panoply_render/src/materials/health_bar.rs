use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// A bowed glass tube holding a liquid, in one UI quad without textures. Lengths are logical
/// pixels. The tube follows a parabola, its ends on a level and its middle `bow` above them, and
/// may thicken toward the ends.
///
/// The liquid's colors and tints are sRGB, as the shader mixes them as the screen's colors are.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone, PartialEq)]
pub struct HealthBarMaterial {
    /// The liquid at the tube's left end, opaque, as are the next two. The gradient stays with the
    /// tube as the level falls.
    #[uniform(0)]
    pub liquid_left: Vec4,
    #[uniform(0)]
    pub liquid_middle: Vec4,
    #[uniform(0)]
    pub liquid_right: Vec4,
    /// What the liquid is turned toward, its alpha how far.
    #[uniform(0)]
    pub flash: Vec4,
    /// What the liquid's color is turned toward, its alpha how far, where it was lost and has yet
    /// to drain.
    #[uniform(0)]
    pub loss: Vec4,
    /// The empty tube; its alpha is how much it hides what is behind it.
    #[uniform(0)]
    pub glass: LinearRgba,
    /// The line around the tube, opaque.
    #[uniform(0)]
    pub ink: LinearRgba,
    /// The node's size.
    #[uniform(0)]
    pub size: Vec2,
    /// The point on a level with the tube's ends and midway between them, from the node's top left.
    #[uniform(0)]
    pub origin: Vec2,
    /// The tube's whole width, its caps included.
    #[uniform(0)]
    pub width: f32,
    /// At the middle.
    #[uniform(0)]
    pub thickness: f32,
    #[uniform(0)]
    pub bow: f32,
    /// How much thicker the tube is at its ends, as a share of `thickness`.
    #[uniform(0)]
    pub swell: f32,
    /// How square the caps are: round at 0.
    #[uniform(0)]
    pub blunt: f32,
    /// The width of the line around the tube.
    #[uniform(0)]
    pub contour: f32,
    /// How full the tube is of liquid, from 0 to 1.
    #[uniform(0)]
    pub level: f32,
    /// How full it is of liquid and loss together.
    #[uniform(0)]
    pub loss_level: f32,
    /// How far the liquid's surface leans: the foot of it ahead of its middle, and the top behind.
    #[uniform(0)]
    pub lean: f32,
    /// How much lighter the tube is above and darker below.
    #[uniform(0)]
    pub shading: f32,
    /// The opacity of the highlight along the tube.
    #[uniform(0)]
    pub highlight: f32,
    /// The share of the tube's width the highlight runs, centered.
    #[uniform(0)]
    pub highlight_length: f32,
    /// How much of each of the highlight's ends fades, as a share of the tube's width, as the next
    /// two are.
    #[uniform(0)]
    pub highlight_fade: f32,
    /// The width of the gap in the highlight.
    #[uniform(0)]
    pub highlight_gap: f32,
    /// How far right of the tube's middle the gap is.
    #[uniform(0)]
    pub highlight_gap_at: f32,
    /// Of the whole bar.
    #[uniform(0)]
    pub opacity: f32,
}

impl UiMaterial for HealthBarMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/health_bar.wesl".into()
    }
}
