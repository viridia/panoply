use bevy::{
    annotations::{Step, Unit, ValueRange},
    mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        VertexFormat,
    },
    shader::ShaderRef,
};

use crate::{load_tiling_data_texture, load_tiling_texture, GroundMaterial};

/// The water's depth in meters, then its current in world x and z, 0 to 1 long.
pub const ATTRIBUTE_DEPTH_MOTION: MeshVertexAttribute =
    MeshVertexAttribute::new("depth_motion", 0x1000, VertexFormat::Float32x3);

/// How water looks, in every realm. Reflected, so it can be tuned in the entity inspector.
#[derive(Resource, Reflect, Clone, Debug, PartialEq)]
#[reflect(Resource, Default)]
pub struct WaterSurface {
    /// The water's own color, where it reflects no sky.
    pub water_color: Color,
    /// How much the water hides the ground under it, seen from straight above.
    #[reflect(@Step(0.01), @ValueRange(0.0..=1.0))]
    pub opacity: f32,
    /// Sky reflected from near the horizon, by ripples tilted away from the camera.
    pub sky_horizon: Color,
    /// Sky reflected from overhead, by ripples tilted toward the camera.
    pub sky_zenith: Color,
    /// How fast the reflection grows as the view flattens. At 45 degrees, a still surface reflects
    /// about a twelfth of this.
    #[reflect(@Step(0.01), @ValueRange(0.0..=5.0))]
    pub sky_strength: f32,
    /// How steep the ripples are: the typical slope is a bit under half of this.
    #[reflect(@Step(0.01), @ValueRange(0.0..=2.0))]
    pub ripple_strength: f32,
    /// Multiplies the ripples' size.
    #[reflect(@Step(0.05), @ValueRange(0.05..=20.0))]
    pub ripple_scale: f32,
    /// Speed of the longest ripples. Shorter ones are slower.
    #[reflect(@Step(0.05), @ValueRange(0.0..=10.0), @Unit("m/s"))]
    pub ripple_speed: f32,
    /// Brightness of the sun's glint at its center, as a multiple of the sun's light.
    #[reflect(@Step(0.1), @ValueRange(0.0..=100.0))]
    pub glint_brightness: f32,
    /// How far a ripple may tilt from mirroring the sun exactly and still glint.
    #[reflect(@Step(0.001), @ValueRange(0.001..=1.0), @Unit("rad"))]
    pub glint_size: f32,
    /// Depth over which the foam along shores fades out.
    #[reflect(@Step(0.05), @ValueRange(0.05..=10.0), @Unit("m"))]
    pub foam_width: f32,
    /// What the ground's color blends toward as it goes deeper underwater.
    pub seabed_tint: Color,
}

impl Default for WaterSurface {
    fn default() -> Self {
        Self {
            water_color: Color::srgb(0.02, 0.23, 0.29),
            opacity: 0.5,
            sky_horizon: Color::srgb(0.75, 0.82, 0.9),
            sky_zenith: Color::srgb(0.25, 0.42, 0.68),
            sky_strength: 0.8,
            ripple_strength: 0.11,
            ripple_scale: 0.75,
            ripple_speed: 1.2,
            glint_brightness: 2.0,
            glint_size: 0.02,
            foam_width: 0.5,
            seabed_tint: Color::srgb(0.0, 0.25, 0.3),
        }
    }
}

impl WaterSurface {
    fn uniform(&self) -> WaterSurfaceUniform {
        WaterSurfaceUniform {
            water_color: self.water_color.to_linear(),
            sky_horizon: self.sky_horizon.to_linear(),
            sky_zenith: self.sky_zenith.to_linear(),
            opacity: self.opacity,
            sky_strength: self.sky_strength,
            ripple_strength: self.ripple_strength,
            ripple_scale: self.ripple_scale.max(0.01),
            ripple_speed: self.ripple_speed,
            glint_brightness: self.glint_brightness,
            glint_size: self.glint_size.max(0.0001),
            foam_width: self.foam_width.max(0.001),
        }
    }
}

/// `WaterSurface` as the shader reads it.
#[derive(ShaderType, Debug, Clone)]
pub struct WaterSurfaceUniform {
    water_color: LinearRgba,
    sky_horizon: LinearRgba,
    sky_zenith: LinearRgba,
    opacity: f32,
    sky_strength: f32,
    ripple_strength: f32,
    ripple_scale: f32,
    ripple_speed: f32,
    glint_brightness: f32,
    glint_size: f32,
    foam_width: f32,
}

#[derive(AsBindGroup, TypePath, Debug, Clone, Asset)]
pub struct WaterMaterial {
    #[uniform(1)]
    pub surface: WaterSurfaceUniform,

    #[texture(2)]
    #[sampler(3)]
    pub waves: Handle<Image>,

    #[texture(4)]
    #[sampler(5)]
    pub foam: Handle<Image>,
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_terrain/shaders/water.wesl".into()
    }

    fn vertex_shader() -> ShaderRef {
        "embedded://panoply_terrain/shaders/water.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            ATTRIBUTE_DEPTH_MOTION.at_shader_location(2),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        Ok(())
    }
}

#[derive(Resource, Default)]
pub struct WaterMaterialResource {
    pub handle: Handle<WaterMaterial>,
}

pub fn create_water_material(
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut resource: ResMut<WaterMaterialResource>,
    surface: Res<WaterSurface>,
    asset_server: Res<AssetServer>,
) {
    resource.handle = materials.add(WaterMaterial {
        surface: surface.uniform(),
        waves: load_tiling_data_texture(&asset_server, "terrain/textures/water-waves-normal.ktx2"),
        foam: load_tiling_texture(&asset_server, "terrain/textures/noise.ktx2"),
    });
}

/// Copies the water's look into the water material when it changes, and the seabed's tint into
/// ground materials that are out of date (including ones created since the last change).
pub(crate) fn sync_water_surface(
    surface: Res<WaterSurface>,
    resource: Res<WaterMaterialResource>,
    mut water_materials: ResMut<Assets<WaterMaterial>>,
    mut ground_materials: ResMut<Assets<GroundMaterial>>,
) {
    if surface.is_changed() {
        if let Some(mut material) = water_materials.get_mut(&resource.handle) {
            material.surface = surface.uniform();
        }
    }

    let tint = surface.seabed_tint.to_linear();
    let stale: Vec<_> = ground_materials
        .iter()
        .filter(|(_, material)| material.water_color != tint)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut material) = ground_materials.get_mut(id) {
            material.water_color = tint;
        }
    }
}
