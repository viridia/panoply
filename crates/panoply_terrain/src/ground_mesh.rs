use std::sync::{Arc, RwLock};

use crate::{
    BiomesAsset, BiomesHandle, GroundMaterial, GroundMaterialCache, Parcel, ParcelTerrainFx,
    ParcelThumbnail, RebuildParcelGroundMesh, RebuildParcelTerrainFx, RotatingSquareArray,
    ShapeRef, SquareArray, TerrainOptions, TerrainTypes, ADJACENT_COUNT, CENTER_SHAPE,
    PARCEL_HEIGHT_SCALE, PARCEL_MESH_SCALE, PARCEL_MESH_SIZE, PARCEL_MESH_SIZE_U,
    PARCEL_MESH_STRIDE, PARCEL_MESH_STRIDE_U, PARCEL_MESH_VERTEX_COUNT, PARCEL_SIZE, PARCEL_SIZE_F,
    PARCEL_SIZE_U,
};
use panoply_core::{Realm, RealmPhysics};

use crate::{TerrainContoursHandle, TerrainContoursTable, TerrainContoursTableAsset};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task},
};
use futures_lite::future;
use panoply_core::realm_physics::collision_groups;
use rapier3d::prelude::{
    Collider, ColliderBuilder, ColliderHandle, Group, InteractionGroups, InteractionTestMode,
};

pub struct GroundMeshResult {
    mesh: Mesh,
    collider: Option<Collider>,
}

#[derive(Component)]
pub struct ComputeGroundMeshTask(Task<Option<GroundMeshResult>>);

/// Spawns a task for each parcel to compute the ground mesh geometry.
#[allow(clippy::type_complexity)]
pub fn gen_ground_meshes(
    mut commands: Commands,
    mut q_parcels: Query<
        (Entity, &mut Parcel, Has<ParcelThumbnail>),
        (
            With<RebuildParcelGroundMesh>,
            Without<RebuildParcelTerrainFx>,
        ),
    >,
    q_realms: Query<&Realm>,
    server: Res<AssetServer>,
    ts_handle: Res<TerrainContoursHandle>,
    ts_assets: Res<Assets<TerrainContoursTableAsset>>,
) {
    let pool = AsyncComputeTaskPool::get();

    for (entity, parcel, isolated) in q_parcels.iter_mut() {
        let Ok(realm) = q_realms.get(parcel.realm) else {
            continue;
        };

        if !server.load_state(&ts_handle.0).is_loaded() {
            return;
        }

        let contours = ts_assets
            .get(&ts_handle.0)
            .expect("asset shapes required")
            .0
            .clone();

        let shape_refs = parcel.contours;
        let terrain_fx = parcel.terrain_fx;
        let task =
            pool.spawn(
                async move { compute_ground_mesh(shape_refs, &terrain_fx, &contours, isolated) },
            );
        commands
            .entity(entity)
            .insert(ComputeGroundMeshTask(task))
            .insert(realm.layer.clone())
            .remove::<RebuildParcelGroundMesh>();
    }
}

/// Consumes the output of the compute task and creates a mesh component for the ground geometry.
pub fn insert_ground_meshes(
    mut commands: Commands,
    mut query: Query<(Entity, &mut Parcel, &mut ComputeGroundMeshTask)>,
    mut realms_query: Query<(&Realm, &mut RealmPhysics)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut r_material_cache: ResMut<GroundMaterialCache>,
    bm_handle: Res<BiomesHandle>,
    bm_assets: Res<Assets<BiomesAsset>>,
) {
    let Some(biomes_asset) = bm_assets.get(&bm_handle.0) else {
        return;
    };

    let biomes_table = biomes_asset.0.lock().unwrap();
    for (entity, mut parcel, mut task) in query.iter_mut() {
        if let Ok((realm, mut realm_physics)) = realms_query.get_mut(parcel.realm) {
            if let Some(task_result) = future::block_on(future::poll_once(&mut task.0)) {
                if let Some(ground_result) = task_result {
                    let mesh = meshes.add(ground_result.mesh);
                    let material = r_material_cache.get_material(
                        materials.as_mut(),
                        parcel.biomes,
                        &biomes_table,
                    );
                    match parcel.ground_entity {
                        Some(ground_entity) => {
                            // Replace mesh
                            commands.entity(ground_entity).insert((
                                Mesh3d(mesh),
                                MeshMaterial3d(material),
                                Visibility::Inherited,
                            ));
                        }
                        None => {
                            // Insert new mesh entity
                            parcel.ground_entity = Some(
                                commands
                                    .spawn((
                                        Mesh3d(mesh),
                                        MeshMaterial3d(material),
                                        Visibility::Inherited,
                                        realm.layer.clone(),
                                        // Meshes are pickable by default with bevy_picking.
                                        // TODO: Might want to pick on physics colliders instead.
                                        Name::new("Ground"),
                                        ChildOf(entity),
                                    ))
                                    .id(),
                            );
                        }
                    }
                    realm_physics.remove_collider(parcel.terrain_collider);
                    parcel.terrain_collider = match ground_result.collider {
                        Some(mut collider) => {
                            collider.user_data = entity.to_bits() as u128;
                            realm_physics.insert_collider(parcel.physics, collider)
                        }
                        None => ColliderHandle::default(),
                    };
                } else if let Some(ground_mesh_ent) = parcel.ground_entity {
                    // Remove mesh entity
                    commands.entity(ground_mesh_ent).despawn();
                    parcel.ground_entity = None;
                    realm_physics.remove_collider(parcel.terrain_collider);
                }
                commands.entity(entity).remove::<ComputeGroundMeshTask>();
            }
        }
    }
}

#[allow(clippy::needless_range_loop)]
fn compute_ground_mesh(
    shape_refs: [ShapeRef; ADJACENT_COUNT],
    terrain_fx: &ParcelTerrainFx,
    shapes: &Arc<RwLock<TerrainContoursTable>>,
    isolated: bool,
) -> Option<GroundMeshResult> {
    let shapes_table = shapes.read().unwrap();
    let terrain_shape = shapes_table.get(shape_refs[CENTER_SHAPE].shape as usize);
    if !terrain_shape.has_terrain {
        return None;
    }

    // `ihm` stands for 'Interpolated height map.'
    let mut ihm = SquareArray::<f32>::new((PARCEL_MESH_STRIDE + 2) as usize, 0.);
    compute_interpolated_mesh(&mut ihm, shape_refs, &shapes_table, isolated);

    // `shm` stands for 'Smoothed height map`
    let mut shm = SquareArray::<f32>::new(PARCEL_MESH_STRIDE as usize, 0.);
    compute_smoothed_mesh(&mut shm, &ihm);

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    let mut position: Vec<[f32; 3]> = Vec::with_capacity(PARCEL_MESH_VERTEX_COUNT);
    let mut normal: Vec<[f32; 3]> = Vec::with_capacity(PARCEL_MESH_VERTEX_COUNT);
    let mut indices: Vec<u32> = Vec::with_capacity((PARCEL_MESH_SIZE.pow(2)) as usize * 3);
    let mut collider_indices: Vec<[u32; 3]> =
        Vec::with_capacity((PARCEL_MESH_SIZE.pow(2)) as usize);
    let mut terrain_style_f: Vec<[f32; 3]> = vec![[0., 0., 0.]; PARCEL_MESH_VERTEX_COUNT];
    let mut terrain_style: Vec<[u32; 2]> = vec![[0, 0]; PARCEL_MESH_VERTEX_COUNT];
    let mut terrain_elevation_offset: Vec<f32> = vec![0.; PARCEL_MESH_VERTEX_COUNT];

    for z in -1..PARCEL_SIZE + 1 {
        for x in -1..PARCEL_SIZE + 1 {
            let tfx = terrain_fx.get((x + 1) as usize, (z + 1) as usize);
            let cont_x = tfx.options.contains(TerrainOptions::ContinuousX);
            let cont_z = tfx.options.contains(TerrainOptions::ContinuousY);
            let x_span = if cont_x { -1..=1 } else { 0..=0 };
            let z_span = if cont_z { -1..=1 } else { 0..=0 };

            let elevation = tfx.elevation;
            let mut local_strength = [[[0.0; 5]; 5]; 3];
            for fx in 0..3 {
                let fx_mask = TerrainTypes(1 << fx);
                let has_effect = tfx.effect.contains(fx_mask);
                if has_effect {
                    // For each tile that has a terrain effect, determine whether any neighboring tiles
                    // have the same effect. Fill in the corners and sides of a 5x5 array.
                    let center_strength = tfx.effect_strength;
                    for rz in z_span.clone() {
                        if z + rz < -1 || z + rz > PARCEL_SIZE {
                            continue;
                        }
                        for rx in x_span.clone() {
                            if x + rx < -1 || x + rx > PARCEL_SIZE {
                                continue;
                            }
                            let adjacent =
                                terrain_fx.get((x + rx + 1) as usize, (z + rz + 1) as usize);
                            let has_adjacent = adjacent.effect.contains(fx_mask);
                            let mut adjacent_strength = if has_adjacent {
                                adjacent.effect_strength
                            } else {
                                0.0
                            };

                            if rx != 0 && rz != 0 {
                                // Special case for corners - if both of the sides have strength, then
                                // apply that to the corner.
                                let adjacent_x =
                                    terrain_fx.get((x + rx + 1) as usize, (z + 1) as usize);
                                let adjacent_z =
                                    terrain_fx.get((x + 1) as usize, (z + rz + 1) as usize);
                                if adjacent_x.effect.contains(fx_mask)
                                    && adjacent_z.effect.contains(fx_mask)
                                {
                                    adjacent_strength = adjacent_strength.max(
                                        (adjacent_x.effect_strength + adjacent_z.effect_strength)
                                            * 0.5,
                                    );
                                }
                            }

                            // Strength is the average of this tile and adjacent tile strength.
                            // In the center, adjacent_strength == center_strength.
                            if adjacent_strength != 0.0 {
                                local_strength[fx][(rx * 2 + 2) as usize][(rz * 2 + 2) as usize] =
                                    (center_strength + adjacent_strength) * 0.5;
                            }
                        }
                    }

                    // Now fill in the rest of the local strength array
                    for zl in [0, 2] {
                        for xl in [0, 2] {
                            let s00 = local_strength[fx][xl][zl];
                            let s10 = local_strength[fx][xl + 2][zl];
                            let s01 = local_strength[fx][xl][zl + 2];
                            let s11 = local_strength[fx][xl + 2][zl + 2];
                            local_strength[fx][xl + 1][zl] = (s00 + s10) * 0.5;
                            local_strength[fx][xl][zl + 1] = (s00 + s01) * 0.5;
                            local_strength[fx][xl + 1][zl + 2] = (s01 + s11) * 0.5;
                            local_strength[fx][xl + 2][zl + 1] = (s10 + s11) * 0.5;
                            local_strength[fx][xl + 1][zl + 1] = (s00 + s01 + s10 + s11) * 0.25;
                        }
                    }
                }

                if elevation != 0.0 {
                    for zl in 0..=4 {
                        let zs = z * 4 + zl;
                        if !(0..=PARCEL_MESH_SIZE).contains(&zs) {
                            continue;
                        }
                        for xl in 0..=4 {
                            let xs = x * 4 + xl;
                            if !(0..=PARCEL_MESH_SIZE).contains(&xs) {
                                continue;
                            }
                            let elevation =
                                elevation * local_strength[fx][xl as usize][zl as usize];
                            let index = (zs * PARCEL_MESH_STRIDE + xs) as usize;
                            let terrain_el = &mut terrain_elevation_offset[index];
                            if elevation > 0.0 {
                                *terrain_el = terrain_el.max(elevation);
                            } else if elevation < 0.0 {
                                *terrain_el = terrain_el.min(elevation);
                            }
                        }
                    }
                }
            }

            // Now apply the effect to the terrain
            for zl in 0..=4 {
                let zs = z * 4 + zl;
                if !(0..=PARCEL_MESH_SIZE).contains(&zs) {
                    continue;
                }
                for xl in 0..=4 {
                    let xs = x * 4 + xl;
                    if !(0..=PARCEL_MESH_SIZE).contains(&xs) {
                        continue;
                    }

                    let index = (zs * PARCEL_MESH_STRIDE + xs) as usize;

                    let fx_cobbles = local_strength[0][xl as usize][zl as usize];
                    let fx_soil = local_strength[1][xl as usize][zl as usize];
                    let fx_earth = local_strength[2][xl as usize][zl as usize];
                    let tsf = &mut terrain_style_f[index];
                    tsf[0] = tsf[0].max(fx_cobbles);
                    tsf[1] = tsf[1].max(fx_soil);
                    tsf[2] = tsf[2].max(fx_earth);
                }
            }
        }
    }

    for (index, tsf) in terrain_style_f.iter().enumerate() {
        let fx_cobbles = (tsf[0] * 255.0) as u32;
        let fx_soil = (tsf[1] * 255.0) as u32;
        let fx_earth = (tsf[2] * 255.0) as u32;
        let terrain_style_0: u32 = pack_u32(fx_cobbles, fx_soil, fx_earth, 0);
        let terrain_style_1: u32 = 0;
        terrain_style[index] = [terrain_style_0, terrain_style_1];
    }

    // Generate vertices
    for z in 0..PARCEL_MESH_STRIDE_U {
        for x in 0..PARCEL_MESH_STRIDE_U {
            position.push([
                x as f32 * PARCEL_MESH_SCALE,
                shm.get(x, z) + terrain_elevation_offset[z * PARCEL_MESH_STRIDE_U + x],
                z as f32 * PARCEL_MESH_SCALE,
            ]);

            normal.push(ground_normal(&shm, &ihm, x, z).to_array());
        }
    }

    // Generate indices
    for z in 0..PARCEL_MESH_STRIDE - 1 {
        for x in 0..PARCEL_MESH_STRIDE - 1 {
            let tx = x * PARCEL_SIZE / PARCEL_MESH_SIZE;
            let tz = z * PARCEL_SIZE / PARCEL_MESH_SIZE;
            let fx = terrain_fx.get((tx + 1) as usize, (tz + 1) as usize);
            // Handle terrain holes.
            if fx.options.contains(TerrainOptions::Hole) {
                continue;
            }
            let a = (z * PARCEL_MESH_STRIDE + (x + 1)) as u32;
            let b = (z * PARCEL_MESH_STRIDE + x) as u32;
            let c = ((z + 1) * PARCEL_MESH_STRIDE + x) as u32;
            let d = ((z + 1) * PARCEL_MESH_STRIDE + (x + 1)) as u32;

            indices.push(a);
            indices.push(b);
            indices.push(d);
            indices.push(b);
            indices.push(c);
            indices.push(d);

            collider_indices.push([a, b, d]);
            collider_indices.push([b, c, d]);
        }
    }

    assert_eq!(position.len(), normal.len());
    assert_eq!(position.len(), terrain_style.len());

    // Fails only if every cell is a hole; the parcel then has ground to draw but none to stand on.
    let collider = ColliderBuilder::trimesh(
        position
            .iter()
            .map(|&vtx| rapier3d::math::Vec3::from_array(vtx))
            .collect(),
        collider_indices,
    )
    .ok()
    .map(|builder| {
        builder
            .collision_groups(InteractionGroups::new(
                collision_groups::TERRAIN,
                Group::ALL,
                InteractionTestMode::And,
            ))
            .build()
    });

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, position);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normal);
    mesh.insert_attribute(GroundMaterial::ATTRIBUTE_TERRAIN_STYLE, terrain_style);
    mesh.insert_indices(Indices::U32(indices));

    Some(GroundMeshResult { mesh, collider })
}

/// The normal of the mesh vertex at `(x, z)`, from the smoothed heights beside it, or off the
/// parcel's edge, the unsmoothed ones.
pub(crate) fn ground_normal(
    shm: &SquareArray<f32>,
    ihm: &SquareArray<f32>,
    x: usize,
    z: usize,
) -> Vec3 {
    let last = PARCEL_MESH_STRIDE_U - 1;
    let low_x = if x == 0 {
        ihm.get(x, z + 1)
    } else {
        shm.get(x - 1, z)
    };
    let high_x = if x == last {
        ihm.get(x + 2, z + 1)
    } else {
        shm.get(x + 1, z)
    };
    let low_z = if z == 0 {
        ihm.get(x + 1, z)
    } else {
        shm.get(x, z - 1)
    };
    let high_z = if z == last {
        ihm.get(x + 1, z + 2)
    } else {
        shm.get(x, z + 1)
    };
    Vec3::new(low_x - high_x, 1., low_z - high_z).normalize()
}

/// Vertices along a side of a parcel's coarse ground: one per meter.
pub(crate) const COARSE_STRIDE: usize = PARCEL_SIZE_U + 1;

/// Mesh vertices per meter along a side.
pub(crate) const MESH_PER_CELL: usize = PARCEL_MESH_SIZE_U / PARCEL_SIZE_U;

/// A parcel's ground at one vertex per meter, from its collider's trimesh: every vertex on a
/// meter's corner, which carries the smoothing and the terrain effects' elevation, and two
/// triangles per terrain cell, holes left out. Navigation reads this rather than the collider's
/// sixteen triangles to the cell. Vertices are in the parcel's coordinates, as the trimesh's are.
pub fn coarse_ground(vertices: &[rapier3d::math::Vec3], indices: &[[u32; 3]]) -> CoarseGround {
    let stride = PARCEL_MESH_STRIDE_U;
    let coarse_vertices = (0..COARSE_STRIDE)
        .flat_map(|z| (0..COARSE_STRIDE).map(move |x| (x, z)))
        .map(|(x, z)| vertices[z * MESH_PER_CELL * stride + x * MESH_PER_CELL])
        .map(|v| Vec3::from_array(v.to_array()))
        .collect();

    // A mesh quad is present when its first triangle is; each such triangle starts at the
    // quad's corner (x + 1, z) and runs through (x, z), as `compute_ground_mesh` writes it.
    let mut present = vec![false; PARCEL_MESH_SIZE_U * PARCEL_MESH_SIZE_U];
    for &[_, b, _] in indices.iter().step_by(2) {
        let (x, z) = (b as usize % stride, b as usize / stride);
        if x < PARCEL_MESH_SIZE_U && z < PARCEL_MESH_SIZE_U {
            present[z * PARCEL_MESH_SIZE_U + x] = true;
        }
    }
    let mut coarse_indices = Vec::new();
    for z in 0..PARCEL_SIZE_U {
        for x in 0..PARCEL_SIZE_U {
            // A terrain cell is a hole as a whole, so its corner quad tells.
            if !present[z * MESH_PER_CELL * PARCEL_MESH_SIZE_U + x * MESH_PER_CELL] {
                continue;
            }
            let corner = |dx: usize, dz: usize| ((z + dz) * COARSE_STRIDE + x + dx) as u32;
            let (a, b, c, d) = (corner(1, 0), corner(0, 0), corner(0, 1), corner(1, 1));
            coarse_indices.push([a, b, d]);
            coarse_indices.push([b, c, d]);
        }
    }
    CoarseGround {
        vertices: coarse_vertices,
        indices: coarse_indices,
    }
}

/// What [`coarse_ground`] returns.
pub struct CoarseGround {
    pub vertices: Vec<Vec3>,
    pub indices: Vec<[u32; 3]>,
}

fn pack_u32(n0: u32, n1: u32, n2: u32, n3: u32) -> u32 {
    n0 | (n1 << 8) | (n2 << 16) | (n3 << 24)
}

/// The heights of a parcel's mesh vertices, with a one-vertex margin, before smoothing: its own
/// contour's, averaged with its neighbors' where they overlap at the edges. An `isolated` parcel
/// (a contour thumbnail) has no neighbors: its margin repeats its own edge.
pub fn compute_interpolated_mesh(
    // `ihm` stands for 'Interpolated height map.'
    ihm: &mut SquareArray<f32>,
    shape_refs: [ShapeRef; ADJACENT_COUNT],
    shapes_table: &TerrainContoursTable,
    isolated: bool,
) {
    let mut weights = SquareArray::<f32>::new((PARCEL_MESH_STRIDE + 2) as usize, 0.);

    // Add terrain heights for center plot and all eight neighbors
    let neighbors: &[i32] = if isolated { &[0] } else { &[-1, 0, 1] };
    for z in neighbors {
        for x in neighbors {
            let shape_ref = shape_refs[(z * 3 + x + 4) as usize];
            let shape = shapes_table.get(shape_ref.shape as usize);
            if shape.has_terrain {
                accumulate(
                    &shape.height,
                    ihm,
                    &mut weights,
                    1 + x * PARCEL_MESH_SIZE,
                    1 + z * PARCEL_MESH_SIZE,
                    shape_ref.rotation,
                );
            }
        }
    }

    for z in 0..=PARCEL_MESH_SIZE_U + 2 {
        for x in 0..=PARCEL_MESH_SIZE_U + 2 {
            let w = weights.get(x, z);
            if w > 0. {
                *ihm.get_mut_ref(x, z) /= w;
            }
        }
    }

    if isolated {
        // The margin, which neighbors would fill, takes the nearest edge vertex: the contour's
        // heights clamped to the parcel, as sampling it outside would give.
        let last = PARCEL_MESH_SIZE_U + 2;
        for i in 0..=last {
            ihm.set(0, i, ihm.get(1, i));
            ihm.set(last, i, ihm.get(last - 1, i));
        }
        for i in 0..=last {
            ihm.set(i, 0, ihm.get(i, 1));
            ihm.set(i, last, ihm.get(i, last - 1));
        }
    }
}

pub fn compute_smoothed_mesh(shm: &mut SquareArray<f32>, ihm: &SquareArray<f32>) {
    // Compute smoothed mesh
    for z in 0..PARCEL_MESH_STRIDE_U {
        for x in 0..PARCEL_MESH_STRIDE_U {
            let h4 = ihm.get(x, z + 1)
                + ihm.get(x + 2, z + 1)
                + ihm.get(x + 1, z)
                + ihm.get(x + 1, z + 2);

            shm.set(x, z, h4 * 0.25);
        }
    }
}

fn accumulate(
    src: &SquareArray<i8>,
    dst: &mut SquareArray<f32>,
    weight: &mut SquareArray<f32>,
    x_offset: i32,
    z_offset: i32,
    rotation: u8,
) {
    let src_rot = RotatingSquareArray::new(src.size(), rotation, src.elts());
    let x0 = x_offset.max(0);
    let x1 = (x_offset + PARCEL_MESH_SIZE + 1).min(dst.size() as i32);
    let z0 = z_offset.max(0);
    let z1 = (z_offset + PARCEL_MESH_SIZE + 1).min(dst.size() as i32);

    for z in z0..z1 {
        for x in x0..x1 {
            *dst.get_mut_ref(x as usize, z as usize) += interpolate_square(
                &src_rot,
                (x - x_offset) as f32 * PARCEL_MESH_SCALE,
                (z - z_offset) as f32 * PARCEL_MESH_SCALE,
            ) * PARCEL_HEIGHT_SCALE;
            *weight.get_mut_ref(x as usize, z as usize) += 1.0;
        }
    }
}

/// Returns a callable object that computes the interpolated terrain height for any point
/// on the terrain plot. Note that this is before smoothing, since that happens at
/// the terrain parcel level.
fn interpolate_square(square: &RotatingSquareArray<i8>, x: f32, z: f32) -> f32 {
    // Get interpolated height - note doesn't incorporate smoothing.
    let cx = x.clamp(0., PARCEL_SIZE_F);
    let cz = z.clamp(0., PARCEL_SIZE_F);
    let x0 = cx.floor();
    let x1 = cx.ceil();
    let z0 = cz.floor();
    let z1 = cz.ceil();

    let h00 = square.get(x0 as usize, z0 as usize) as f32;
    let h01 = square.get(x0 as usize, z1 as usize) as f32;
    let h10 = square.get(x1 as usize, z0 as usize) as f32;
    let h11 = square.get(x1 as usize, z1 as usize) as f32;

    let fx = cx - x0;
    let fy = cz - z0;
    let h0 = h00 * (1. - fx) + h10 * fx;
    let h1 = h01 * (1. - fx) + h11 * fx;
    h0 * (1. - fy) + h1 * fy
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;
    use crate::{far_parcels::far_ground, FloraType, TerrainContour, PARCEL_TERRAIN_FX_AREA};

    /// A contour of `height(x, z)`, in height units, with terrain and no flora.
    fn contour(id: usize, height: impl Fn(usize, usize) -> i8) -> TerrainContour {
        let mut heights = SquareArray::new(PARCEL_SIZE_U + 1, 0);
        for z in 0..=PARCEL_SIZE_U {
            for x in 0..=PARCEL_SIZE_U {
                heights.set(x, z, height(x, z));
            }
        }
        TerrainContour {
            id,
            height: heights,
            flora: SquareArray::new(PARCEL_SIZE_U, FloraType::None),
            has_terrain: true,
            has_water: false,
        }
    }

    /// The smoothed heights of a ramp rising 8 units (4 m) toward +z, beside flat neighbors.
    fn ramp_heights(isolated: bool) -> SquareArray<f32> {
        let table =
            TerrainContoursTable::new(vec![contour(0, |_, _| 0), contour(1, |_, z| z as i8 / 2)]);
        let mut shapes = [ShapeRef::new(); ADJACENT_COUNT];
        shapes[CENTER_SHAPE].shape = 1;
        let mut ihm = SquareArray::<f32>::new((PARCEL_MESH_STRIDE + 2) as usize, 0.);
        compute_interpolated_mesh(&mut ihm, shapes, &table, isolated);
        let mut shm = SquareArray::<f32>::new(PARCEL_MESH_STRIDE_U, 0.);
        compute_smoothed_mesh(&mut shm, &ihm);
        shm
    }

    /// The far layer's ground meets the detailed ground: their vertices agree, at every meter.
    #[test]
    fn far_ground_agrees_with_the_detailed() {
        let table =
            TerrainContoursTable::new(vec![contour(0, |_, _| 0), contour(1, |x, z| (x + z) as i8)]);
        let mut shapes = [ShapeRef::new(); ADJACENT_COUNT];
        shapes[CENTER_SHAPE].shape = 1;
        shapes[CENTER_SHAPE + 1] = ShapeRef {
            shape: 1,
            rotation: 1,
        };
        let far = far_ground(shapes, &table);

        let no_fx = ParcelTerrainFx([default(); PARCEL_TERRAIN_FX_AREA]);
        let contours = Arc::new(RwLock::new(table));
        let detailed = compute_ground_mesh(shapes, &no_fx, &contours, false).unwrap();
        let attribute = |id| match detailed.mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x3(values)) => values.clone(),
            other => panic!("{other:?}"),
        };
        let positions = attribute(Mesh::ATTRIBUTE_POSITION);
        let normals = attribute(Mesh::ATTRIBUTE_NORMAL);
        assert_eq!(far.len(), COARSE_STRIDE * COARSE_STRIDE);
        for (index, (position, normal)) in far.iter().enumerate() {
            let (x, z) = (index % COARSE_STRIDE, index / COARSE_STRIDE);
            let same = z * MESH_PER_CELL * PARCEL_MESH_STRIDE_U + x * MESH_PER_CELL;
            assert_eq!(position.to_array(), positions[same]);
            assert_eq!(normal.to_array(), normals[same]);
        }
    }

    /// Flat neighbors pull a ramp's high edge down where they average with it; an isolated
    /// parcel (a thumbnail's) keeps its own heights out to the edge.
    #[test]
    fn an_isolated_parcel_keeps_its_edges() {
        let middle = PARCEL_MESH_SIZE_U / 2;
        let isolated = ramp_heights(true);
        let blended = ramp_heights(false);
        let far = isolated.get(middle, PARCEL_MESH_SIZE_U);
        assert!((far - 4.0).abs() < 0.05, "isolated far edge at {far}");
        let near = isolated.get(middle, 0);
        assert!(near.abs() < 0.05, "isolated near edge at {near}");
        let pulled = blended.get(middle, PARCEL_MESH_SIZE_U);
        assert!(pulled < 3.0, "blended far edge at {pulled}");
    }

    /// A parcel's mesh laid out as `compute_ground_mesh` writes it, its height `x + 10 z`, with
    /// the terrain cell (3, 5) a hole: the coarse ground keeps every meter's corner and leaves
    /// that one cell out.
    #[test]
    fn coarse_ground_keeps_corners_and_holes() {
        let stride = PARCEL_MESH_STRIDE_U;
        let vertices: Vec<_> = (0..stride)
            .flat_map(|z| (0..stride).map(move |x| (x, z)))
            .map(|(x, z)| {
                let (x, z) = (x as f32 * PARCEL_MESH_SCALE, z as f32 * PARCEL_MESH_SCALE);
                rapier3d::math::Vec3::new(x, x + 10. * z, z)
            })
            .collect();
        let mut indices = Vec::new();
        for z in 0..PARCEL_MESH_SIZE_U {
            for x in 0..PARCEL_MESH_SIZE_U {
                if (x / MESH_PER_CELL, z / MESH_PER_CELL) == (3, 5) {
                    continue;
                }
                let corner = |dx: usize, dz: usize| ((z + dz) * stride + x + dx) as u32;
                let (a, b, c, d) = (corner(1, 0), corner(0, 0), corner(0, 1), corner(1, 1));
                indices.push([a, b, d]);
                indices.push([b, c, d]);
            }
        }

        let coarse = coarse_ground(&vertices, &indices);
        assert_eq!(coarse.vertices.len(), COARSE_STRIDE * COARSE_STRIDE);
        assert_eq!(
            coarse.vertices[2 * COARSE_STRIDE + 1],
            Vec3::new(1., 21., 2.)
        );
        assert_eq!(
            coarse.indices.len(),
            2 * (PARCEL_SIZE_U * PARCEL_SIZE_U - 1)
        );
        let corner = |x: usize, z: usize| (z * COARSE_STRIDE + x) as u32;
        let hole = [corner(4, 5), corner(3, 5), corner(4, 6)];
        assert!(!coarse.indices.contains(&hole));
        assert!(coarse
            .indices
            .contains(&[corner(5, 5), corner(4, 5), corner(5, 6)]));
    }
}
