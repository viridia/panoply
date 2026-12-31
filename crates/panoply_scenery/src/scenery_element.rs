use bevy::{
    app::Propagate, camera::visibility::RenderLayers, gltf::Gltf, prelude::*,
    world_serialization::WorldAssetRoot,
};

use panoply_core::random::noise3;
use panoply_exemplar::*;
use panoply_precinct::SceneryInstanceId;
use std::sync::Arc;

use super::{
    model_pick::MeshPicked,
    scenery_aspect::{LightSource, ModelComponent, SceneryModels},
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
    mut changed: ChangedExemplars,
    elements: Query<(Entity, &SceneryElement)>,
) {
    let elements = elements.iter().map(|(entity, e)| (entity, &e.exemplar));
    for entity in changed.instances(elements) {
        commands.entity(entity).insert(SceneryElementRebuildAspects);
    }
}

/// Applies the aspects of each element waiting for them, once its exemplar is ready.
pub fn update_se_aspects(
    mut commands: Commands,
    mut q_elements: Query<(Entity, &SceneryElement), With<SceneryElementRebuildAspects>>,
    exemplars: Res<Assets<Exemplar>>,
    server: Res<AssetServer>,
) {
    for (entity, scenery_element) in q_elements.iter_mut() {
        if Exemplar::is_ready(&exemplars, &server, &scenery_element.exemplar) {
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

/// Spawns an element's models and its light. An element without `SceneryModels` (a marker, a
/// region) has no models, but is still marked, and loses any its exemplar had before.
pub fn spawn_se_models(
    mut commands: Commands,
    mut query: Query<
        (
            Entity,
            Option<&SceneryModels>,
            Option<&LightSource>,
            &RenderLayers,
        ),
        With<SceneryElementRebuildModels>,
    >,
    server: Res<AssetServer>,
) {
    for (entity, models, light, layers) in query.iter_mut() {
        commands.entity(entity).despawn_related::<Children>();
        if let Some(light) = light {
            // Its realm's layer, so that it lights no other realm's scenery at the same place.
            commands.spawn((light.point_light(), layers.clone(), ChildOf(entity)));
        }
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
    query: Query<(Entity, &SceneryElementMesh, &ChildOf), Without<WorldAssetRoot>>,
    elements: Query<&SceneryElement>,
    assets_gltf: Res<Assets<Gltf>>,
    server: Res<AssetServer>,
) {
    let mut budget = SCENERY_SCENES_PER_FRAME;
    for (entity, mesh, child_of) in &query {
        if budget == 0 {
            break;
        }
        let result = server.load_state(&mesh.handle);
        if result.is_loaded() {
            let asset = assets_gltf.get(&mesh.handle);
            if let Some(gltf) = asset {
                if let Some(scene_handle) = gltf.named_scenes.get(mesh.label.as_str()) {
                    budget -= 1;
                    let position = elements
                        .get(child_of.parent())
                        .map_or(Vec3::ZERO, |element| element.position);
                    let transform = model_transform(&mesh.placement, position);
                    commands
                        .entity(entity)
                        .try_insert((WorldAssetRoot(scene_handle.clone()), transform));
                } else {
                    error!("Model not found: [{}]", mesh.label);
                    info!("Available scenes: [{:?}]", gltf.named_scenes.keys());
                    commands.entity(entity).despawn();
                }
            }
        }
    }
}

/// Places the models of an element that moved again, since how each varies depends on where the
/// element stands.
pub(crate) fn vary_moved_models(
    elements: Query<(&SceneryElement, &Children), Changed<SceneryElement>>,
    mut models: Query<(&SceneryElementMesh, &mut Transform), With<WorldAssetRoot>>,
) {
    for (element, children) in &elements {
        for &child in children {
            if let Ok((mesh, mut transform)) = models.get_mut(child) {
                transform.set_if_neq(model_transform(&mesh.placement, element.position));
            }
        }
    }
}

/// Where a model stands relative to its element, which is at `position` in its precinct. Its
/// variances turn and scale it by noise from that place, so it looks the same at each load.
fn model_transform(placement: &ModelComponent, position: Vec3) -> Transform {
    let x = (position.x * 16.).round() as i32;
    let z = (position.z * 16.).round() as i32;
    let vary = |value: Option<f32>, default: f32, variance: Option<f32>, seed: i32| {
        value.unwrap_or(default) + (noise3(x, z, seed) - 0.5) * variance.unwrap_or(0.)
    };
    let turn_x = vary(placement.x_rotation, 0., placement.x_rotation_variance, 11);
    let turn_y = vary(placement.y_rotation, 0., placement.y_rotation_variance, 13);
    let turn_z = vary(placement.z_rotation, 0., placement.z_rotation_variance, 14);
    let scale = vary(placement.scale, 1., placement.scale_variance, 17);
    Transform {
        translation: placement.offset.unwrap_or_default(),
        rotation: Quat::from_euler(
            EulerRot::XYZ,
            turn_x.to_radians(),
            turn_y.to_radians(),
            turn_z.to_radians(),
        ),
        scale: Vec3::splat(scale),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_vary_by_place_within_their_variance() {
        let crop = ModelComponent {
            y_rotation_variance: Some(360.),
            scale: Some(0.7),
            scale_variance: Some(0.3),
            ..default()
        };
        // To a precinct's far corner, the largest numbers the noise is given.
        let places = (0..=64).map(|i| Vec3::new(i as f32, 0., 64.));
        let stood: Vec<Transform> = places.map(|at| model_transform(&crop, at)).collect();
        assert!(stood
            .iter()
            .all(|model| (0.55..=0.85).contains(&model.scale.x)));
        assert!(stood.windows(2).all(|two| two[0] != two[1]));
        assert_eq!(model_transform(&crop, Vec3::new(3., 0., 64.)), stood[3]);
    }

    #[test]
    fn a_model_with_no_variance_stands_as_authored() {
        let model = ModelComponent {
            y_rotation: Some(90.),
            offset: Some(Vec3::X),
            ..default()
        };
        let expected = Transform::from_translation(Vec3::X)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        let stood = model_transform(&model, Vec3::new(5., 0., 9.));
        assert!(stood.rotation.angle_between(expected.rotation) < 1e-3);
        assert_eq!(stood.translation, expected.translation);
        assert_eq!(stood.scale, Vec3::ONE);
    }

    #[test]
    fn an_element_has_one_light_while_it_has_the_aspect() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        let world = app.world_mut();
        let layer = RenderLayers::layer(3);
        let element = world.spawn((LightSource::default(), layer.clone())).id();
        let mut lights = world.query_filtered::<(&ChildOf, &RenderLayers), With<PointLight>>();
        // Built twice, as when its exemplar is edited.
        for _ in 0..2 {
            world
                .entity_mut(element)
                .insert(SceneryElementRebuildModels);
            world.run_system_cached(spawn_se_models).unwrap();
            let (parent, light_layer) = lights.single(world).unwrap();
            assert_eq!((parent.parent(), light_layer), (element, &layer));
        }
        world
            .entity_mut(element)
            .remove::<LightSource>()
            .insert(SceneryElementRebuildModels);
        world.run_system_cached(spawn_se_models).unwrap();
        assert_eq!(lights.iter(world).count(), 0);
    }

    #[test]
    fn a_model_varies_anew_as_its_element_moves() {
        let mut world = World::new();
        let element = world.spawn(SceneryElement::default()).id();
        let placement = ModelComponent {
            y_rotation_variance: Some(360.),
            ..default()
        };
        let model = world
            .spawn((
                SceneryElementMesh {
                    placement: placement.clone(),
                    ..default()
                },
                WorldAssetRoot::default(),
                Transform::default(),
                ChildOf(element),
            ))
            .id();
        let position = Vec3::new(7., 0., 3.);
        world.get_mut::<SceneryElement>(element).unwrap().position = position;
        world.run_system_cached(vary_moved_models).unwrap();
        assert_eq!(
            *world.get::<Transform>(model).unwrap(),
            model_transform(&placement, position)
        );
    }
}
