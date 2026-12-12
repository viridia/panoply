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

pub struct FloraPlacementResult {
    /// Map of model resource names to instances, used in building the instance components.
    /// Each terrain parcel or scenery precinct will have one of these, which specifies how many
    /// instances of each model are placed in the world, and where they are located.
    models: HashMap<String, Vec<(UVec2, Transform)>>,
    /// Base and collider radius of each tree trunk.
    trunks: Vec<(Vec3, f32)>,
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
            let mut result = FloraPlacementResult {
                models: HashMap::new(),
                trunks: Vec::new(),
                shapes: None,
            };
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
    mut q_flora: Query<(&mut FloraInstance, &mut Transform)>,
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
                                if let Some(flora) = existing_flora.remove(&ipos) {
                                    // Update old flora in place
                                    if let Ok((mut flora_cmp, mut transform_cmp)) =
                                        q_flora.get_mut(flora)
                                    {
                                        if flora_cmp.handle != handle || flora_cmp.label != fragment
                                        {
                                            // Replace flora model
                                            flora_cmp.handle = handle.clone();
                                            flora_cmp.label = fragment.to_string();
                                            commands
                                                .entity(flora)
                                                .remove::<WorldAssetRoot>()
                                                .insert(Name::new(fragment.to_string()));
                                        }
                                        if *transform_cmp != transform {
                                            *transform_cmp = transform;
                                        }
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

fn compute_flora_placement(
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

    // Flora array
    // let flora = RotatingSquareArray::new(PARCEL_SIZE_U, shape_ref.rotation, center.flora.elts());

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
            // + match feature {
            //     FloraType::None => unreachable!(),
            //     FloraType::RandomTree => 1.25,
            //     FloraType::RandomShrub => 0.5,
            //     FloraType::RandomHerb => 0.75,
            // };

            let translation = Vec3::new(tx, ty, tz);
            // Seed 8: the three.js version used 6, which here picks the biome along z.
            let rotation = Quat::from_rotation_y(noise3(gx, gz, 8) * std::f32::consts::TAU);
            // let mut scale = Vec3::new(1., 1., 1.);
            if let Some(entry) = feature_model {
                if let Some(ref model) = entry.proto {
                    let scale = entry.scale + (noise3(gx, gz, 7) * 2. - 1.) * entry.scale_variation;
                    if feature == FloraType::RandomTree {
                        out.trunks.push((translation, entry.trunk_radius * scale));
                    }
                    // println!("Biome: {gx} {gz} {}", model);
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

            //     const flora = floraSelector.get(x, z);
            //     if (!flora) {
            //       continue;
            //     }
            //     const [type, model] = flora;
            //     if (model?.proto) {
            //       const tx = x + 0.2 + noise3(gx, gy, 4) * 0.6;
            //       const ty = z + 0.2 + noise3(gx, gy, 5) * 0.6;
            //       const position = new Vector3(tx, interp(tx, ty) * 0.5 - 0.05, ty);
            //       if (this.engine.models) {
            //         this.featureModels.addStaticComponents([
            //           {
            //             component: {
            //               model: model.proto,
            //               yRotation: noise3(gx, gy, 6) * Math.PI * 2,
            //               scale: noise3(gx, gy, 7) * 0.3 + 0.5,
            //             },
            //             position,
            //           },
            //         ]);
            //       }
            //       if (this.engine.models) {
            //         treePosition.copy(position);
            //         if (type === FloraType.RandomTree) {
            //           treePosition.y += 1.25;
            //           this.featureBillboards.add('pine.png', treePosition, new Vector2(1.5, 2.5));
            //         } else if (type === FloraType.RandomShrub) {
            //           treePosition.y += 0.5;
            //           this.featureBillboards.add('shrub.png', treePosition, new Vector2(1.0, 1.0));
            //         } else if (type === FloraType.RandomHerb) {
            //           treePosition.y += 0.75;
            //           this.featureBillboards.add('herb.png', treePosition, new Vector2(1.0, 1.5));
            //         }
            //       }
            //       if (type === FloraType.RandomTree) {
            //         const index = (z * 2 + 1) * TREE_ARRAY_STRIDE + x * 2 + 1;
            //         this.treeLocations[index] = 1;
            //         treePositions.push([x, z]);
            //       }
            //     }
        }
    }
    // for (let y = 0; y < PLOT_LENGTH; y += 1) {
    //   for (let x = 0; x < PLOT_LENGTH; x += 1) {
    //     const tx = x * 2 + 1;
    //     const ty = y * 2 + 1;
    //     const index = ty * TREE_ARRAY_STRIDE + tx;
    //     this.treeLocations[index + 1] = this.treeLocations[index] & this.treeLocations[index + 2];
    //     this.treeLocations[index + TREE_ARRAY_STRIDE] =
    //       this.treeLocations[index] & this.treeLocations[index + TREE_ARRAY_STRIDE * 2];
    //   }
    // }
    // for (let y = 1; y < PLOT_LENGTH; y += 1) {
    //   for (let x = 1; x < PLOT_LENGTH; x += 1) {
    //     const tx = x * 2;
    //     const ty = y * 2;
    //     const index = ty * TREE_ARRAY_STRIDE + tx;
    //     this.treeLocations[index] =
    //       (this.treeLocations[index - 1] & this.treeLocations[index + 1]) |
    //       (this.treeLocations[index - TREE_ARRAY_STRIDE] &
    //         this.treeLocations[index + TREE_ARRAY_STRIDE]);
    //   }
    // }
    // this.featureModels.buildMeshInstances();
    // this.featureBillboards.build();
    // this.treeCoords.set(treePositions);
    // // Kindof brute force here.
    // this.engine.navigation.invalidateTract(
    //   this.realm.name,
    //   Math.floor(this.origin.x / TRACT_SIZE),
    //   Math.floor(this.origin.y / TRACT_SIZE)
    // );

    // center.flora

    //     const floraArray = this.plot.flora;
    //     // Absolute coordinates for use with noise.
    //     const gx = this.origin.x + x;
    //     const gy = this.origin.y + y;

    //     // Weighted random selection of biome N or N+1.
    //     const xt = Math.floor(gx / PLOT_LENGTH + noise3(gx, gy, 5));
    //     const yt = Math.floor(gy / PLOT_LENGTH + noise3(gx, gy, 6));
    //     const biomeIndex = this.realm.getBiomeAt(xt, yt);
    //     const biome = this.world.getBiomeByIndex(biomeIndex) || this.world.getBiomeByIndex(0)!;

    //     // Get the flora type specified by the plot's flora map
    //     const { dx, dy, baseIndex } = this.accessor;
    //     const floraSelection = floraArray[baseIndex + x * dx + y * dy];

    //     // Pick a random flora model based on weighted probability in the biome table.
    //     if (floraSelection !== FloraType.None) {
    //       switch (floraSelection) {
    //         case FloraType.RandomTree:
    //           return [floraSelection, biome.getTree(gx, gy, 3)];
    //         case FloraType.RandomShrub:
    //           return [floraSelection, biome.getShrub(gx, gy, 3)];
    //         case FloraType.RandomHerb:
    //           return [floraSelection, biome.getHerb(gx, gy, 3)];
    //         default:
    //           return null;
    //       }
    //     }
    //     return null;
    //   }

    true
}
