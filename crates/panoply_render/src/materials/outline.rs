use bevy::{
    annotations::Step,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use panoply_core::Viewpoint;

use crate::models::ModelWarmup;

/// An outline drawn by normal extrusion (an inverted hull): the mesh is redrawn slightly
/// expanded along its normals, with front faces culled, so only the rim behind the original
/// shows. Put it on a child entity that shares the mesh, never as a second material on the mesh
/// entity itself (see `models::process_material_extras`).
///
/// Unlit, and kept out of the depth prepass and shadow maps: an outline neither casts shadows
/// nor needs lighting.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct OutlineMaterial {
    /// Line color.
    #[uniform(0)]
    pub color: LinearRgba,

    /// Extrusion distance along the normal, in the mesh's local units.
    #[uniform(1)]
    pub width: f32,
}

impl Default for OutlineMaterial {
    fn default() -> Self {
        Self {
            color: LinearRgba::BLACK,
            width: 0.015,
        }
    }
}

/// The camera distance past which no outlines are drawn, too thin to show from there. Reflected, so
/// it can be tuned at runtime over BRP.
#[derive(Resource, Reflect, Debug)]
#[reflect(Resource)]
pub struct OutlineRange(#[reflect(@Step(1.0))] pub f32);

impl Default for OutlineRange {
    fn default() -> Self {
        Self(40.)
    }
}

/// Hides every outline while the camera is past [`OutlineRange`], but not during a warm-up, which
/// must draw them.
pub(super) fn hide_far_outlines(
    viewpoint: Res<Viewpoint>,
    range: Res<OutlineRange>,
    warmups: Query<(), With<ModelWarmup>>,
    mut outlines: Query<&mut Visibility, With<MeshMaterial3d<OutlineMaterial>>>,
) {
    let wanted = if viewpoint.camera_distance() > range.0 && warmups.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut visibility in &mut outlines {
        visibility.set_if_neq(wanted);
    }
}

impl Material for OutlineMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://panoply_render/materials/outline.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://panoply_render/materials/outline.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}
