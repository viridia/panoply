//! Picking by a model's own triangles, for the models whose placement asks for it
//! ([`ModelComponent::pick_by_mesh`](crate::scenery_aspect::ModelComponent)): a skinny part a
//! collider misses, or an element with no collider. Play's picking and the editor's selection mode
//! each cast this beside their collider ray and take the nearer hit, so a mesh adds to what its
//! colliders catch, and a wall's collider still hides a mesh behind it.

use bevy::{
    camera::visibility::RenderLayers,
    ecs::system::SystemParam,
    mesh::skinning::SkinnedMesh,
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility},
    prelude::*,
};

/// On each entity of a model picked by its meshes: the element the model belongs to. Propagated
/// from the model's root, so the meshes its scene spawns get it too.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct MeshPicked(pub Entity);

/// Casts rays at the meshes of models picked by them.
#[derive(SystemParam)]
pub struct ModelPick<'w, 's> {
    ray_cast: MeshRayCast<'w, 's>,
    // A skinned mesh's triangles are tested where its bind pose puts them, not where it stands.
    meshes: Query<'w, 's, (&'static MeshPicked, &'static RenderLayers), Without<SkinnedMesh>>,
}

impl ModelPick<'_, '_> {
    /// The nearest mesh along `ray`, within `range`, of a model picked by its meshes and drawn on
    /// `layers`, the viewed realm's, passing through what is hidden: the element the model belongs
    /// to, how far along the ray it was hit, and the normal there.
    pub fn pick(
        &mut self,
        ray: Ray3d,
        range: f32,
        layers: &RenderLayers,
    ) -> Option<(Entity, f32, Vec3)> {
        let meshes = &self.meshes;
        let filter = |entity| {
            meshes
                .get(entity)
                .is_ok_and(|(_, drawn)| drawn.intersects(layers))
        };
        let settings = MeshRayCastSettings::default()
            .with_visibility(RayCastVisibility::Visible)
            .with_filter(&filter);
        let (entity, hit) = self.ray_cast.cast_ray(ray, &settings).first()?;
        let (&MeshPicked(element), _) = meshes.get(*entity).ok()?;
        (hit.distance <= range).then_some((element, hit.distance, hit.normal))
    }
}

/// Whichever of two hits, each an entity, a distance and a normal, is nearer.
pub fn nearer(
    a: Option<(Entity, f32, Vec3)>,
    b: Option<(Entity, f32, Vec3)>,
) -> Option<(Entity, f32, Vec3)> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.1 < a.1 { b } else { a }),
        (a, b) => a.or(b),
    }
}
