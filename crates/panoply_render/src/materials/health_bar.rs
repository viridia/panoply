use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// A bowed glass tube holding a liquid, in one UI quad without textures. Lengths are logical
/// pixels. The tube follows a parabola, its ends on a level and its middle `bow` above them, and
/// may thicken toward the ends.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone, PartialEq)]
pub struct HealthBarMaterial {
    /// The liquid, opaque.
    #[uniform(0)]
    pub liquid: LinearRgba,
    /// What was lost and has yet to drain, opaque.
    #[uniform(0)]
    pub loss: LinearRgba,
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
    /// The tube's whole width, its round ends included.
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
    /// Of the whole bar.
    #[uniform(0)]
    pub opacity: f32,
}

impl UiMaterial for HealthBarMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/health_bar.wesl".into()
    }
}
