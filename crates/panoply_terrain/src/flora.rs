use std::sync::{Arc, Mutex, RwLock};

use crate::{
    flora_physics::{canopy_shape, trunk_shape, FloraShapes},
    BiomesAsset, BiomesHandle, BiomesTable, FloraType, Parcel, ParcelFloraChanged, ParcelTerrainFx,
    RebuildParcelTerrainFx, RotatingSquareArray, ShapeRef, SquareArray, TerrainContoursHandle,
    TerrainContoursTable, TerrainContoursTableAsset,
};
use bevy::{app::Propagate, platform::collections::HashMap};
use panoply_core::{
    random::{noise3, WeightedChoice},
    realm_physics::collision_groups,
    OwnedColliders, Realm, RealmPhysics,
};
use rapier3d::prelude::{ColliderBuilder, Group, InteractionGroups, InteractionTestMode};

use super::{
    terrain_map::TerrainMap, PARCEL_HEIGHT_SCALE, PARCEL_SIZE, PARCEL_SIZE_F, PARCEL_SIZE_U,
};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task},
    world_serialization::WorldAssetRoot,
};
use futures_lite::future;

#[derive(Component)]
pub struct ComputeFloraTask(Task<Option<FloraPlacementResult>>);

/// A parcel's flora: the entity whose children are its trees, shrubs and herbs.
#[derive(Component, Clone, Default)]
pub struct ParcelFlora;

#[derive(Default)]
pub struct FloraPlacementResult {
    /// Map of model resource names to instances, used in building the instance components.
    /// Each terrain parcel or scenery precinct will have one of these, which specifies how many
    /// instances of each model are placed in the world, and where they are located.
    models: HashMap<String, Vec<(UVec2, Transform)>>,
    /// Base and collider radius of each tree trunk.
    pub(crate) trunks: Vec<(Vec3, f32)>,
    shapes: Option<FloraShapes>,
}

#[derive(Debug, Component, Default)]
pub struct FloraInstance {
    pub coords: UVec2,
    pub handle: Handle<Gltf>,
    pub label: String,
    pub transform: Transform,
}

/// Spawns a task for each parcel to compute the ground mesh geometry.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn gen_flora(
    mut commands: Commands,
    mut q_parcels: Query<
        (Entity, &mut Parcel),
        (With<ParcelFloraChanged>, Without<RebuildParcelTerrainFx>),
    >,
    q_realms: Query<(&Realm, &TerrainMap)>,
    server: Res<AssetServer>,
    ts_handle: Res<TerrainContoursHandle>,
    ts_assets: Res<Assets<TerrainContoursTableAsset>>,
    bm_handle: Res<BiomesHandle>,
    bm_assets: Res<Assets<BiomesAsset>>,
) {
    let pool = AsyncComputeTaskPool::get();

    for (entity, parcel) in q_parcels.iter_mut() {
        let realm = q_realms.get(parcel.realm);
        if realm.is_err() {
            return;
        }

        // Ensure that both the terrain contours and biomes are loaded.
        if !server.load_state(&ts_handle.0).is_loaded()
            || !server.load_state(&bm_handle.0).is_loaded()
        {
            return;
        }

        let contours = ts_assets
            .get(&ts_handle.0)
            .expect("contours asset required")
            .0
            .clone();

        let biomes = bm_assets
            .get(&bm_handle.0)
            .expect("biomes asset required")
            .0
            .clone();

        let shape_ref = parcel.center_shape();
        let adjacent = parcel.contours;
        let biome_indices = parcel.biomes;
        let coords = IVec2::new(parcel.coords.x * PARCEL_SIZE, parcel.coords.y * PARCEL_SIZE);
        let terrain_fx = parcel.terrain_fx;
        let flora_table = parcel.flora.clone();

        let task = pool.spawn(async move {
            let mut result = FloraPlacementResult::default();
            if !compute_flora_placement(
                coords,
                shape_ref,
                &contours,
                &terrain_fx,
                &flora_table,
                biome_indices,
                &biomes,
                &mut result,
            ) {
                return None;
            }
            result.shapes = Some(FloraShapes {
                trunks: trunk_shape(&result.trunks),
                canopy: canopy_shape(&adjacent, &contours.read().unwrap(), &terrain_fx),
            });
            Some(result)
        });
        commands
            .entity(entity)
            .insert(ComputeFloraTask(task))
            .remove::<ParcelFloraChanged>();
    }
}

/// Consumes the output of the compute task and creates instances for trees and.
pub fn insert_flora(
    mut commands: Commands,
    mut q_parcels: Query<(Entity, &mut Parcel, &mut ComputeFloraTask)>,
    mut q_flora: Query<(&FloraInstance, &mut Transform)>,
    q_children: Query<&Children>,
    mut q_realms: Query<(&Realm, &mut RealmPhysics)>,
    server: Res<AssetServer>,
) {
    for (entity, mut parcel, mut task) in q_parcels.iter_mut() {
        if let Ok((realm, mut physics)) = q_realms.get_mut(parcel.realm) {
            if let Some(task_result) = future::block_on(future::poll_once(&mut task.0)) {
                // A parcel without terrain loses its trees' colliders.
                if task_result.is_none() {
                    if let Some(flora_entity) = parcel.flora_entity {
                        commands.entity(flora_entity).remove::<OwnedColliders>();
                    }
                }
                // If there is flora
                if let Some(mut flora_placement) = task_result {
                    // Get or create flora entity. Also record existing flora instances.
                    let mut existing_flora = HashMap::<UVec2, Entity>::new();
                    let flora_entity = match parcel.flora_entity {
                        Some(flora_ent) => {
                            // Remove existing flora
                            if let Ok(children) = q_children.get(flora_ent) {
                                existing_flora.reserve(children.len());
                                for child in children.iter() {
                                    if let Ok((flora, _)) = q_flora.get(child) {
                                        existing_flora.insert(flora.coords, child);
                                    } else {
                                        commands.entity(child).despawn();
                                    }
                                }
                            }

                            flora_ent
                        }
                        None => {
                            let child = commands
                                .spawn((
                                    Transform::default(),
                                    Visibility::Inherited,
                                    ParcelFlora,
                                    Name::new("Flora"),
                                    realm.layer.clone(),
                                ))
                                .id();
                            commands.entity(entity).add_child(child);
                            parcel.flora_entity = Some(child);
                            child
                        }
                    };

                    // Trunks and canopy, owned by the flora entity; the previous ones go with
                    // the insert.
                    let shapes = flora_placement
                        .shapes
                        .take()
                        .into_iter()
                        .flat_map(|shapes| {
                            [
                                (shapes.trunks, collision_groups::FLORA),
                                (shapes.canopy, collision_groups::CANOPY),
                            ]
                        });
                    let handles = shapes
                        .filter_map(|(shape, group)| Some((shape?, group)))
                        .map(|(shape, group)| {
                            let collider = ColliderBuilder::new(shape)
                                .collision_groups(InteractionGroups::new(
                                    group,
                                    Group::ALL,
                                    InteractionTestMode::And,
                                ))
                                .user_data(entity.to_bits() as u128)
                                .build();
                            physics.insert_collider(parcel.physics, collider)
                        })
                        .collect();
                    commands.entity(flora_entity).insert(OwnedColliders {
                        realm: parcel.realm,
                        handles,
                    });

                    // Generate model placements for flora.
                    let count = flora_placement.models.iter().fold(0, |n, c| n + c.1.len());
                    let mut children = Vec::<Entity>::with_capacity(count);
                    for (model, value) in flora_placement.models.drain() {
                        if let Some((fname, fragment)) = model.split_once('#') {
                            let handle: Handle<Gltf> = server.load(fname.to_owned());
                            for (ipos, transform) in value {
                                // A plant that keeps its model is moved. One whose model changed is
                                // left in `existing_flora`, to be despawned, and spawned anew:
                                // removing its `WorldAssetRoot` would leave the old model standing,
                                // since Bevy then forgets the instance without despawning it.
                                let kept = existing_flora.get(&ipos).copied().filter(|&flora| {
                                    q_flora.get(flora).is_ok_and(|(flora, _)| {
                                        flora.handle == handle && flora.label == fragment
                                    })
                                });
                                if let Some(flora) = kept {
                                    existing_flora.remove(&ipos);
                                    if let Ok((_, mut transform_cmp)) = q_flora.get_mut(flora) {
                                        transform_cmp.set_if_neq(transform);
                                        children.push(flora);
                                    }
                                } else {
                                    // Spawn new flora
                                    children.push(
                                        commands
                                            .spawn((
                                                FloraInstance {
                                                    coords: ipos,
                                                    handle: handle.clone(),
                                                    label: fragment.to_string(),
                                                    transform,
                                                },
                                                Name::new(fragment.to_string()),
                                                Propagate(realm.layer.clone()),
                                            ))
                                            .id(),
                                    );
                                }
                            }
                        }
                    }

                    // Replace children
                    commands.entity(flora_entity).remove::<Children>();
                    commands
                        .entity(flora_entity)
                        .add_related::<ChildOf>(&children);

                    // Despawn any remaining flora
                    for (_, child_entity) in existing_flora.iter() {
                        commands.entity(*child_entity).despawn();
                    }
                }

                commands.entity(entity).remove::<ComputeFloraTask>();
            }
        }
    }
}

/// Flora scenes instantiated per frame. Several parcels' placements often finish together, and
/// instantiating all their scenes at once (hundreds, with thousands of entities) stalls a frame.
const FLORA_SCENES_PER_FRAME: usize = 64;

pub fn spawn_flora_model_instances(
    mut commands: Commands,
    mut q_flora_instance: Query<(Entity, &FloraInstance), Without<WorldAssetRoot>>,
    assets_gltf: Res<Assets<Gltf>>,
    server: Res<AssetServer>,
) {
    let mut budget = FLORA_SCENES_PER_FRAME;
    for (entity, mesh) in q_flora_instance.iter_mut() {
        if budget == 0 {
            break;
        }
        let result = server.load_state(&mesh.handle);
        if result.is_loaded() {
            let asset = assets_gltf.get(&mesh.handle);
            if let Some(gltf) = asset {
                if let Some(scene_handle) = gltf.named_scenes.get(mesh.label.as_str()) {
                    budget -= 1;
                    commands
                        .entity(entity)
                        .try_insert((WorldAssetRoot(scene_handle.clone()), mesh.transform));
                } else {
                    error!("Model not found: [{}]", mesh.label);
                    info!("Available scenes: [{:?}]", gltf.named_scenes.keys());
                    commands.entity(entity).despawn();
                }
            }
        }
    }
}

/// Radius of a tree's trunk collider at scale 1, scaled with each tree. Wider than the trunk itself,
/// since the low branches around it keep actors back too.
pub(crate) const TRUNK_RADIUS: f32 = 0.3;

pub(crate) fn compute_flora_placement(
    origin: IVec2,
    shape_ref: ShapeRef,
    contours: &Arc<RwLock<TerrainContoursTable>>,
    terrain_fx: &ParcelTerrainFx,
    flora: &SquareArray<FloraType>,
    biome_indices: [u8; 4],
    biomes: &Arc<Mutex<BiomesTable>>,
    out: &mut FloraPlacementResult,
) -> bool {
    let contours_table = contours.read().unwrap();
    let biomes_table = biomes.lock().unwrap();
    let center = contours_table.get(shape_ref.shape as usize);
    if !center.has_terrain {
        return false;
    }

    let heights = RotatingSquareArray::new(
        center.height.size(),
        shape_ref.rotation,
        center.height.elts(),
    );

    for x in 0..PARCEL_SIZE_U {
        for z in 0..PARCEL_SIZE_U {
            // Don't place flora on roads or other terrain fx.
            let fx = terrain_fx.get(x + 1, z + 1);
            if !fx.effect.is_empty() {
                continue;
            }
            let feature = flora.get(x, z);
            if feature == FloraType::None {
                continue;
            }

            // Weighted random selection of biome N or N+1.
            let gx = origin.x + x as i32;
            let gz = origin.y + z as i32;
            let xt: usize = if (x as f32 / PARCEL_SIZE_F + noise3(gx, gz, 5)) < 1. {
                0
            } else {
                1
            };
            let zt: usize = if (z as f32 / PARCEL_SIZE_F + noise3(gx, gz, 6)) < 1. {
                0
            } else {
                2
            };
            let biome_index = biome_indices[xt + zt] as usize;
            if biome_index >= biomes_table.biomes.len() {
                continue;
            }
            let biome = &biomes_table.biomes[biome_index];
            let feature_selection = noise3(gx, gz, 3);
            let feature_model = match feature {
                FloraType::None => unreachable!(),
                FloraType::RandomTree => WeightedChoice::choice(&biome.trees, feature_selection),
                FloraType::RandomShrub => WeightedChoice::choice(&biome.shrubs, feature_selection),
                FloraType::RandomHerb => WeightedChoice::choice(&biome.herbs, feature_selection),
            };

            let tx = x as f32 + 0.2 + noise3(gx, gz, 4) * 0.6;
            let tz = z as f32 + 0.2 + noise3(gx, gz, 5) * 0.6;
            let ty: f32 = heights.get_interpolated(tx, tz) * PARCEL_HEIGHT_SCALE;

            let translation = Vec3::new(tx, ty, tz);
            // Seed 8: the three.js version used 6, which here picks the biome along z.
            let rotation = Quat::from_rotation_y(noise3(gx, gz, 8) * std::f32::consts::TAU);
            if let Some(entry) = feature_model {
                if let Some(ref model) = entry.proto {
                    let scale = entry.scale + (noise3(gx, gz, 7) * 2. - 1.) * entry.scale_variation;
                    if feature == FloraType::RandomTree {
                        out.trunks.push((translation, TRUNK_RADIUS * scale));
                    }
                    let entry = out
                        .models
                        .entry(model.clone())
                        .or_insert(Vec::with_capacity(6));
                    entry.push((
                        UVec2::new(x as u32, z as u32),
                        Transform {
                            translation,
                            rotation,
                            scale: Vec3::new(scale, scale, scale),
                        },
                    ))
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use rapier3d::prelude::{ColliderHandle, RigidBodyBuilder};

    use super::*;
    use crate::{TerrainFxVertexAttr, ADJACENT_COUNT, PARCEL_TERRAIN_FX_AREA};

    /// A plant whose model changes is a new entity, since the old one's model would stay under it;
    /// one that keeps its model is the same entity, moved.
    #[test]
    fn only_a_plant_with_a_new_model_is_replaced() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Gltf>()
            .add_systems(Update, insert_flora)
            // As `spawn_flora_model_instances` does with a loaded model.
            .add_observer(
                |add: On<Add<FloraInstance>>,
                 plants: Query<&FloraInstance>,
                 mut commands: Commands| {
                    let transform = plants.get(add.entity).unwrap().transform;
                    commands.entity(add.entity).insert(transform);
                },
            );
        let mut physics = RealmPhysics::default();
        let body = physics.insert_body(RigidBodyBuilder::fixed().build());
        let realm = app.world_mut().spawn((Realm::new("test", 1), physics)).id();
        let parcel = app
            .world_mut()
            .spawn(Parcel {
                realm,
                coords: IVec2::ZERO,
                visible: true,
                contours: [ShapeRef::new(); ADJACENT_COUNT],
                biomes: [0; 4],
                ground_entity: None,
                water_entity: None,
                flora_entity: None,
                terrain_fx: ParcelTerrainFx(
                    [TerrainFxVertexAttr::default(); PARCEL_TERRAIN_FX_AREA],
                ),
                physics: body,
                terrain_collider: ColliderHandle::default(),
                has_terrain: true,
                has_water: false,
                flora: SquareArray::new(PARCEL_SIZE_U, FloraType::None),
            })
            .id();

        // Places a plant of each model, in cells 0 and 1, and returns the plants by cell.
        let mut place = |models: [&str; 2], height: f32| {
            let mut result = FloraPlacementResult::default();
            for (x, model) in models.into_iter().enumerate() {
                result.models.entry(model.to_string()).or_default().push((
                    UVec2::new(x as u32, 0),
                    Transform::from_xyz(x as f32, height, 0.),
                ));
            }
            let task = AsyncComputeTaskPool::get().spawn(async move { Some(result) });
            app.world_mut()
                .entity_mut(parcel)
                .insert(ComputeFloraTask(task));
            for _ in 0..1000 {
                app.update();
                if !app.world().entity(parcel).contains::<ComputeFloraTask>() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let mut plants: Vec<(u32, Entity, String, f32)> = app
                .world_mut()
                .query::<(Entity, &FloraInstance, &Transform)>()
                .iter(app.world())
                .map(|(e, f, at)| (f.coords.x, e, f.label.clone(), at.translation.y))
                .collect();
            plants.sort_by_key(|plant| plant.0);
            plants
        };

        let before = place(["a.glb#oak", "a.glb#pine"], 0.);
        let after = place(["a.glb#fir", "a.glb#pine"], 2.);
        assert_eq!((before.len(), after.len()), (2, 2));
        assert_ne!(after[0].1, before[0].1);
        assert_eq!(after[0].2, "fir");
        assert_eq!(after[1].1, before[1].1);
        assert_eq!(after[1].3, 2.);
    }
}
