use bevy::{
    app::Propagate, camera::visibility::RenderLayers, gltf::Gltf, prelude::*,
    world_serialization::WorldAssetRoot,
};

use panoply_exemplar::*;
use panoply_precinct::SceneryInstanceId;
use std::sync::Arc;

use super::{
    model_pick::MeshPicked,
    scenery_aspect::{ModelComponent, SceneryModels},
};

#[derive(Debug, Component, Clone, Default)]
pub struct SceneryElement {
    pub iid: SceneryInstanceId,
    /// The instance's label, if it has one.
    pub label: Option<Arc<str>>,
    pub exemplar: Handle<Exemplar>,
    pub facing: f32,
    pub position: Vec3,
}

#[derive(Component, Clone)]
#[component(storage = "SparseSet")]
pub struct SceneryElementRebuildAspects;

#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct SceneryElementRebuildModels;

/// Marks an element whose colliders need building: its aspects were applied, or it moved.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct SceneryElementRebuildColliders;

#[derive(Debug, Component, Default)]
pub struct SceneryElementMesh {
    pub handle: Handle<Gltf>,
    pub label: String,
    pub placement: ModelComponent,
}

/// Applies the aspects again to each element whose exemplar, or one it extends, changed: edited,
/// or reloaded from its file.
pub fn rebuild_changed_se_aspects(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Exemplar>>,
    elements: Query<(Entity, &SceneryElement)>,
    exemplars: Res<Assets<Exemplar>>,
) {
    let changed: Vec<AssetId<Exemplar>> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    for (entity, element) in &elements {
        let exemplar = element.exemplar.id();
        if changed
            .iter()
            .any(|&id| Exemplar::chain_contains(&exemplars, exemplar, id))
        {
            commands.entity(entity).insert(SceneryElementRebuildAspects);
        }
    }
}

pub fn update_se_aspects(
    mut commands: Commands,
    mut q_elements: Query<(Entity, &SceneryElement), With<SceneryElementRebuildAspects>>,
    server: Res<AssetServer>,
) {
    for (entity, scenery_element) in q_elements.iter_mut() {
        let st = server.load_state(&scenery_element.exemplar);
        if st.is_loaded() {
            // The element may be despawned before these run, as when its precinct reloads.
            commands
                .entity(entity)
                .queue_silenced(UpdateAspects {
                    exemplar: scenery_element.exemplar.clone(),
                    finish: (SceneryElementRebuildModels, SceneryElementRebuildColliders),
                })
                .try_remove::<SceneryElementRebuildAspects>();
        }
    }
}

/// Spawns an element's models. An element without `SceneryModels` (a marker, a region) has
/// none, but is still marked, and loses any models its exemplar had before.
pub fn spawn_se_models(
    mut commands: Commands,
    mut query: Query<
        (Entity, Option<&SceneryModels>, &RenderLayers),
        With<SceneryElementRebuildModels>,
    >,
    server: Res<AssetServer>,
) {
    for (entity, models, layers) in query.iter_mut() {
        commands.entity(entity).despawn_related::<Children>();
        for model in models.into_iter().flat_map(|models| models.0.iter()) {
            if let Some((fname, fragment)) = model.asset.0.split_once('#') {
                let handle: Handle<Gltf> = server.load(fname.to_owned());
                let mut spawned = commands.spawn((
                    SceneryElementMesh {
                        handle,
                        label: String::from(fragment),
                        placement: model.clone(),
                    },
                    Propagate(layers.clone()),
                    ChildOf(entity),
                ));
                if model.pick_by_mesh == Some(true) {
                    spawned.insert(Propagate(MeshPicked(entity)));
                }
            }
        }
        commands
            .entity(entity)
            .remove::<SceneryElementRebuildModels>();
    }
}

/// Scenery scenes instantiated per frame. A precinct holds hundreds of elements; instantiating
/// all their models in one frame stalls it.
const SCENERY_SCENES_PER_FRAME: usize = 64;

pub fn spawn_se_model_instances(
    mut commands: Commands,
    mut query: Query<(Entity, &SceneryElementMesh), Without<WorldAssetRoot>>,
    assets_gltf: Res<Assets<Gltf>>,
    server: Res<AssetServer>,
) {
    let mut budget = SCENERY_SCENES_PER_FRAME;
    for (entity, mesh) in query.iter_mut() {
        if budget == 0 {
            break;
        }
        let result = server.load_state(&mesh.handle);
        if result.is_loaded() {
            let asset = assets_gltf.get(&mesh.handle);
            if let Some(gltf) = asset {
                if let Some(scene_handle) = gltf.named_scenes.get(mesh.label.as_str()) {
                    budget -= 1;
                    let mut transform = Transform::from_translation(Vec3::new(0., 0., 0.));
                    component_transform(&mut transform, &mesh.placement);
                    commands
                        .entity(entity)
                        .try_insert((WorldAssetRoot(scene_handle.clone()), transform));
                } else {
                    error!("Model not found: [{}]", mesh.label);
                    info!("Available scenes: [{:?}]", gltf.named_scenes.keys());
                    commands.entity(entity).despawn();
                    // panic!();
                }
            }
        }
    }
}

fn component_transform(transform: &mut Transform, placement: &ModelComponent) {
    // const nx = Math.round(position.x * 16);
    // const ny = Math.round(position.z * 16);
    // if (xRotationVariance) {
    //   xRotation = MathUtils.euclideanModulo(
    //     xRotation + (noise3(nx, ny, 11) - 0.5) * xRotationVariance,
    //     360
    //   );
    // }
    // if (yRotationVariance) {
    //   yRotation = MathUtils.euclideanModulo(
    //     yRotation + (noise3(nx, ny, 13) - 0.5) * yRotationVariance,
    //     360
    //   );
    // }
    // if (zRotationVariance) {
    //   zRotation = MathUtils.euclideanModulo(
    //     zRotation + (noise3(nx, ny, 14) - 0.5) * zRotationVariance,
    //     360
    //   );
    // }
    if let Some(offset) = placement.offset {
        transform.translation += offset;
    }
    if let Some(rot) = placement.x_rotation {
        transform.rotate_x(rot * std::f32::consts::PI / 180.0);
    }
    if let Some(rot) = placement.y_rotation {
        transform.rotate_y(rot * std::f32::consts::PI / 180.0);
    }
    if let Some(rot) = placement.z_rotation {
        transform.rotate_z(rot * std::f32::consts::PI / 180.0);
    }
    // if (scaleVariance) {
    //   scale += (noise3(nx, ny, 17) - 0.5) * scaleVariance;
    // }
    if let Some(scale) = placement.scale {
        transform.scale = Vec3::new(scale, scale, scale);
    }
}
