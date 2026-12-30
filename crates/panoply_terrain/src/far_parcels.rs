//! The far layer: what the zoomed-out view shows beyond the parcels loaded in detail, and all the
//! ground the planning view shows. Each far parcel is one mesh of ground, flat water and cones for
//! trees, with its color and light baked into its vertices. It is there to look at only: no
//! colliders, shadows or picking.

use std::sync::{Arc, Mutex, RwLock};

use bevy::{
    asset::RenderAssetUsages,
    camera::Exposure,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task},
};
use futures_lite::future;
use panoply_core::{
    sunlight::SUN_DIRECTION, viewpoint::cells_touching, PrimaryCamera, Realm, Sunlight, Viewpoint,
    PLANNING_LAYER,
};

use crate::{
    compute_interpolated_mesh, compute_smoothed_mesh,
    flora::{compute_flora_placement, FloraPlacementResult, TRUNK_RADIUS},
    ground_normal,
    terrain_map::{TerrainMap, TerrainMapAsset},
    BiomeSurfaceType, BiomesAsset, BiomesHandle, BiomesTable, HemisphereLight, Parcel,
    ParcelBiomes, ParcelCache, ParcelKey, ParcelTerrainFx, ParcelsPending, ShapeRef, SquareArray,
    TerrainContoursHandle, TerrainContoursTable, TerrainContoursTableAsset, TerrainFxVertexAttr,
    ADJACENT_COUNT, CENTER_SHAPE, COARSE_STRIDE, MESH_PER_CELL, PARCEL_MESH_STRIDE_U,
    PARCEL_SIZE_F, PARCEL_SIZE_U, PARCEL_TERRAIN_FX_AREA, WATER_HEIGHT,
};

/// Far parcels kept beyond the edge of the view, so that they are built before they come into it.
const FAR_MARGIN: i32 = 1;

/// Far meshes added to the world in a frame, each of which is then uploaded.
const FAR_INSERTS_PER_FRAME: usize = 16;

/// Mean linear colors of the ground textures.
const DIRT: Vec3 = Vec3::new(0.135, 0.113, 0.070);
const GRASS: Vec3 = Vec3::new(0.107, 0.139, 0.023);
const MOSS: Vec3 = Vec3::new(0.028, 0.053, 0.008);
const SAND: Vec3 = Vec3::new(0.445, 0.401, 0.209);
const SNOW: Vec3 = Vec3::new(0.506, 0.634, 0.651);
const TAIGA: Vec3 = Vec3::new(0.175, 0.170, 0.119);

const TREE: Vec3 = Vec3::new(0.055, 0.105, 0.025);

/// Linear, and as it shows: the sky it reflects is in it already.
const WATER: Vec3 = Vec3::new(0.09, 0.145, 0.19);

/// A cone's size for a tree at scale 1, in meters.
const TREE_HEIGHT: f32 = 4.4;
const TREE_RADIUS: f32 = 1.3;
const TREE_SIDES: u32 = 5;

/// A parcel of the far layer. It is hidden, not despawned, while the detailed parcel in its place
/// shows, so that it is there at once when that one goes.
#[derive(Component)]
pub(crate) struct FarParcel {
    coords: IVec2,
    contours: [ShapeRef; ADJACENT_COUNT],
    biomes: ParcelBiomes,
}

/// Builds a far parcel's mesh: `None` where there is neither ground nor water.
#[derive(Component)]
pub(crate) struct ComputeFarMeshTask(Task<Option<Mesh>>);

/// The far parcels that exist, all in one realm.
#[derive(Resource, Default)]
pub struct FarParcels {
    realm: Option<Entity>,
    parcels: HashMap<IVec2, Entity>,
    material: Handle<StandardMaterial>,
}

impl FarParcels {
    /// The material of every [`FarMesh`], which shows its vertices' colors as they are.
    pub fn material(&self) -> &Handle<StandardMaterial> {
        &self.material
    }
}

pub(crate) fn create_far_material(
    mut far: ResMut<FarParcels>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    far.material = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
}

/// The far parcels the view needs, the max exclusive: all those in view, or none when everything in
/// view is loaded in detail, as it is in play.
fn far_cells(viewpoint: &Viewpoint, lens: &PerspectiveProjection) -> Option<IRect> {
    let seen = cells_touching(viewpoint.ground_in_view(lens), PARCEL_SIZE_F);
    let detailed = viewpoint.detailed_cells(PARCEL_SIZE_F);
    (detailed.union(seen) != detailed).then(|| seen.inflate(FAR_MARGIN))
}

/// Keeps a far parcel wherever the view needs one, starts building those that are new or whose
/// terrain changed, and hides those whose detailed parcel shows, as none does in the planning view.
pub(crate) fn place_far_parcels(
    mut commands: Commands,
    viewpoint: Res<Viewpoint>,
    cameras: Query<&Projection, With<PrimaryCamera>>,
    realms: Query<(&Realm, &TerrainMap)>,
    maps: Res<Assets<TerrainMapAsset>>,
    cache: Res<ParcelCache>,
    detailed: Query<&Parcel>,
    pending: ParcelsPending,
    mut far: ResMut<FarParcels>,
    mut far_parcels: Query<(&mut FarParcel, &mut Visibility)>,
    (contours, contour_assets): (
        Res<TerrainContoursHandle>,
        Res<Assets<TerrainContoursTableAsset>>,
    ),
    (biomes, biome_assets): (Res<BiomesHandle>, Res<Assets<BiomesAsset>>),
    mut contour_events: MessageReader<AssetEvent<TerrainContoursTableAsset>>,
    mut biome_events: MessageReader<AssetEvent<BiomesAsset>>,
    (sunlight, hemisphere): (Res<Sunlight>, Res<HemisphereLight>),
) {
    // Both read whatever happens below, so that no event waits for a later frame.
    let contours_edited = contour_events
        .read()
        .any(|event| matches!(event, AssetEvent::Modified { .. }));
    let biomes_edited = biome_events
        .read()
        .any(|event| matches!(event, AssetEvent::Modified { .. }));
    let edited = contours_edited || biomes_edited;

    let cells = match cameras.single() {
        Ok(Projection::Perspective(lens)) => far_cells(&viewpoint, lens),
        _ => None,
    };
    let here = viewpoint.realm.filter(|_| cells.is_some());
    let bounds = cells.unwrap_or_default();
    let moved_realm = far.realm != here;
    far.realm = here;
    far.parcels.retain(|coords, entity| {
        let kept = !moved_realm && contains_cell(bounds, *coords);
        if !kept {
            commands.entity(*entity).despawn();
        }
        kept
    });

    let Some(realm_id) = here else { return };
    let Ok((realm, terrain)) = realms.get(realm_id) else {
        return;
    };
    let (Some(map), Some(contours), Some(biomes)) = (
        maps.get(&terrain.handle),
        contour_assets.get(&contours.0),
        biome_assets.get(&biomes.0),
    ) else {
        return;
    };

    let light = FarLight::new(&sunlight, &hemisphere);
    let compute = |coords: IVec2, shapes: [ShapeRef; ADJACENT_COUNT], corners: ParcelBiomes| {
        let (contours, biomes) = (contours.0.clone(), biomes.0.clone());
        ComputeFarMeshTask(AsyncComputeTaskPool::get().spawn(async move {
            compute_far_mesh(coords, shapes, corners, &contours, &biomes, light)
        }))
    };
    let shown = |coords: IVec2| {
        let key = ParcelKey {
            realm: realm_id,
            x: coords.x,
            z: coords.y,
        };
        let covered = !viewpoint.is_planning()
            && cache.peek(&key).is_some_and(|entity| {
                detailed
                    .get(entity)
                    .is_ok_and(|parcel| parcel.visible && pending.ground_drawn(entity, parcel))
            });
        if covered {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        }
    };

    let mut missing = Vec::new();
    for z in bounds.min.y..bounds.max.y {
        for x in bounds.min.x..bounds.max.x {
            let coords = IVec2::new(x, z);
            let mut shapes = [ShapeRef::new(); ADJACENT_COUNT];
            map.adjacent_shapes(&mut shapes, coords);
            let corners = map.adjacent_biomes(coords);
            let Some(&entity) = far.parcels.get(&coords) else {
                missing.push((coords, shapes, corners));
                continue;
            };
            let Ok((mut parcel, mut visibility)) = far_parcels.get_mut(entity) else {
                continue;
            };
            if edited || parcel.contours != shapes || parcel.biomes != corners {
                parcel.contours = shapes;
                parcel.biomes = corners;
                commands
                    .entity(entity)
                    .insert(compute(coords, shapes, corners));
            }
            visibility.set_if_neq(shown(coords));
        }
    }

    missing.sort_by(|(a, ..), (b, ..)| {
        from_viewpoint(&viewpoint, *a).total_cmp(&from_viewpoint(&viewpoint, *b))
    });
    for (coords, contours, biomes) in missing {
        let origin = coords.as_vec2() * PARCEL_SIZE_F;
        let entity = commands
            .spawn((
                Name::new(format!(
                    "FarParcel:{}:{}:{}",
                    realm.name, coords.x, coords.y
                )),
                FarParcel {
                    coords,
                    contours,
                    biomes,
                },
                compute(coords, contours, biomes),
                Transform::from_xyz(origin.x, 0., origin.y),
                shown(coords),
                realm.layer.clone().with(PLANNING_LAYER),
                NotShadowCaster,
                NotShadowReceiver,
                Pickable::IGNORE,
            ))
            .id();
        far.parcels.insert(coords, entity);
    }
}

/// Adds the meshes that are built, the nearest first.
pub(crate) fn insert_far_meshes(
    mut commands: Commands,
    viewpoint: Res<Viewpoint>,
    far: Res<FarParcels>,
    mut tasks: Query<(Entity, &FarParcel, &mut ComputeFarMeshTask)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mut built: Vec<_> = tasks
        .iter_mut()
        .filter(|(.., task)| task.0.is_finished())
        .collect();
    built.sort_by(|(_, a, _), (_, b, _)| {
        from_viewpoint(&viewpoint, a.coords).total_cmp(&from_viewpoint(&viewpoint, b.coords))
    });
    for (entity, _, mut task) in built.into_iter().take(FAR_INSERTS_PER_FRAME) {
        let Some(mesh) = future::block_on(future::poll_once(&mut task.0)) else {
            continue;
        };
        let mut entity = commands.entity(entity);
        entity.remove::<ComputeFarMeshTask>();
        match mesh {
            Some(mesh) => entity.insert((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(far.material.clone()),
            )),
            None => entity.remove::<Mesh3d>(),
        };
    }
}

fn contains_cell(cells: IRect, cell: IVec2) -> bool {
    cell.cmpge(cells.min).all() && cell.cmplt(cells.max).all()
}

/// The squared distance from the viewpoint to a parcel's middle.
fn from_viewpoint(viewpoint: &Viewpoint, coords: IVec2) -> f32 {
    let middle = (coords.as_vec2() + 0.5) * PARCEL_SIZE_F;
    middle.distance_squared(viewpoint.position.xz())
}

/// The world's light, for baking: what the ground shader is given, times the camera's exposure.
#[derive(Clone, Copy)]
pub struct FarLight {
    sun: Vec3,
    sky: Vec3,
    ground: Vec3,
}

impl FarLight {
    pub fn new(sunlight: &Sunlight, hemisphere: &HemisphereLight) -> Self {
        let exposure = Exposure::default().exposure();
        let [sky, ground] = hemisphere.uniform().map(|color| color.to_vec3() * exposure);
        // A matte surface sends back 1/π of the light on it.
        let strength = sunlight.illuminance * exposure / std::f32::consts::PI;
        Self {
            sun: sunlight.color.to_linear().to_vec3() * strength,
            sky,
            ground,
        }
    }

    /// `color` as it shows on a surface facing `normal`.
    pub fn shade(&self, color: Vec3, normal: Vec3) -> Vec3 {
        let sun = normal.dot(-SUN_DIRECTION.normalize()).max(0.);
        color * (self.ground.lerp(self.sky, 0.5 + 0.5 * normal.y) + self.sun * sun)
    }
}

/// A mesh to be seen from far off being put together, its colors and light in its vertices.
#[derive(Default)]
pub struct FarMesh {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl FarMesh {
    /// The index the next vertex gets.
    fn next(&self) -> u32 {
        self.positions.len() as u32
    }

    fn vertex(&mut self, position: Vec3, normal: Vec3, color: Vec3) {
        self.positions.push(position);
        self.normals.push(normal);
        self.colors.push(color.extend(1.).to_array());
    }

    /// Whether nothing has been added.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// A flat rectangle or other four-sided shape, all in `color`, its light already in it. The
    /// corners go counterclockwise, seen from the side that shows.
    pub fn quad(&mut self, corners: [Vec3; 4], normal: Vec3, color: Vec3) {
        let first = self.next();
        for corner in corners {
            self.vertex(corner, normal, color);
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|index| first + index));
    }

    /// A box from `min` to `max` in the coordinates of `place`, without its underside.
    pub fn add_box(
        &mut self,
        place: Isometry3d,
        min: Vec3,
        max: Vec3,
        color: Vec3,
        light: &FarLight,
    ) {
        self.add_faces(place, min, max, |normal| light.shade(color, normal));
    }

    /// As [`FarMesh::add_box`], in `color` as it is, whatever the light.
    pub fn add_glowing_box(&mut self, place: Isometry3d, min: Vec3, max: Vec3, color: Vec3) {
        self.add_faces(place, min, max, |_| color);
    }

    fn add_faces(&mut self, place: Isometry3d, min: Vec3, max: Vec3, color: impl Fn(Vec3) -> Vec3) {
        let (middle, half) = ((min + max) / 2., (max - min) / 2.);
        let faces = [
            (Vec3::Y, Vec3::NEG_Z),
            (Vec3::X, Vec3::Y),
            (Vec3::NEG_X, Vec3::Y),
            (Vec3::Z, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y),
        ];
        for (out, up) in faces {
            let right = up.cross(out);
            let corners = [-right - up, right - up, right + up, up - right]
                .map(|corner| place * (middle + (out + corner) * half));
            let normal = place.rotation * out;
            self.quad(corners, normal, color(normal));
        }
    }

    fn add_ground(
        &mut self,
        shapes: [ShapeRef; ADJACENT_COUNT],
        corners: [Vec3; 4],
        table: &TerrainContoursTable,
        light: &FarLight,
    ) {
        let first = self.next();
        for (position, normal) in far_ground(shapes, table) {
            let across = position.xz() / PARCEL_SIZE_F;
            let top = corners[0]
                .lerp(corners[1], across.x)
                .lerp(corners[2].lerp(corners[3], across.x), across.y);
            // Bare on steep hillsides, as the ground shader has it.
            let steep = ((1. - normal.y * normal.y) / 0.26).clamp(0., 1.);
            let bare = steep * steep * (3. - 2. * steep);
            self.vertex(position, normal, light.shade(top.lerp(DIRT, bare), normal));
        }
        let stride = COARSE_STRIDE as u32;
        for z in 0..PARCEL_SIZE_U as u32 {
            for x in 0..PARCEL_SIZE_U as u32 {
                let b = first + z * stride + x;
                let (a, c, d) = (b + 1, b + stride, b + stride + 1);
                self.indices.extend([a, b, d, b, c, d]);
            }
        }
    }

    fn add_water(&mut self) {
        let corners = [(0., 0.), (0., 1.), (1., 1.), (1., 0.)]
            .map(|(x, z)| Vec3::new(x * PARCEL_SIZE_F, WATER_HEIGHT, z * PARCEL_SIZE_F));
        self.quad(corners, Vec3::Y, WATER);
    }

    fn add_tree(&mut self, base: Vec3, scale: f32, light: &FarLight) {
        let first = self.next();
        let top = base + Vec3::Y * TREE_HEIGHT * scale;
        self.vertex(top, Vec3::Y, light.shade(TREE, Vec3::Y));
        for side in 0..TREE_SIDES {
            let angle = side as f32 / TREE_SIDES as f32 * std::f32::consts::TAU;
            let out = Vec3::new(angle.sin(), 0., angle.cos());
            let normal = (out + Vec3::Y * (TREE_RADIUS / TREE_HEIGHT)).normalize();
            let rim = base + out * TREE_RADIUS * scale;
            self.vertex(rim, normal, light.shade(TREE, normal));
            let next = (side + 1) % TREE_SIDES;
            self.indices
                .extend([first, first + 1 + side, first + 1 + next]);
        }
    }

    pub fn build(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// The ground's vertices, one per meter, row by row ([`COARSE_STRIDE`] to a row), and their
/// normals: the same as the detailed ground's at those places but for roads and other terrain
/// effects, so that the two meet.
pub fn far_ground(
    shapes: [ShapeRef; ADJACENT_COUNT],
    table: &TerrainContoursTable,
) -> Vec<(Vec3, Vec3)> {
    let mut interpolated = SquareArray::<f32>::new(PARCEL_MESH_STRIDE_U + 2, 0.);
    compute_interpolated_mesh(&mut interpolated, shapes, table, false);
    let mut smoothed = SquareArray::<f32>::new(PARCEL_MESH_STRIDE_U, 0.);
    compute_smoothed_mesh(&mut smoothed, &interpolated);

    let mut ground = Vec::with_capacity(COARSE_STRIDE * COARSE_STRIDE);
    for z in 0..COARSE_STRIDE {
        for x in 0..COARSE_STRIDE {
            let (mesh_x, mesh_z) = (x * MESH_PER_CELL, z * MESH_PER_CELL);
            ground.push((
                Vec3::new(x as f32, smoothed.get(mesh_x, mesh_z), z as f32),
                ground_normal(&smoothed, &interpolated, mesh_x, mesh_z),
            ));
        }
    }
    ground
}

fn compute_far_mesh(
    coords: IVec2,
    shapes: [ShapeRef; ADJACENT_COUNT],
    biomes: ParcelBiomes,
    contours: &Arc<RwLock<TerrainContoursTable>>,
    biomes_table: &Arc<Mutex<BiomesTable>>,
    light: FarLight,
) -> Option<Mesh> {
    let mut mesh = FarMesh::default();
    let center = shapes[CENTER_SHAPE];
    let flora = {
        let corners = {
            let table = biomes_table.lock().unwrap();
            biomes.map(|biome| surface_color(table.get_biome(biome).surface))
        };
        let table = contours.read().unwrap();
        let contour = table.get(center.shape as usize);
        if contour.has_terrain {
            mesh.add_ground(shapes, corners, &table, &light);
        }
        if contour.has_water {
            mesh.add_water();
        }
        contour.into_flora_square(center.rotation)
    };

    let mut placed = FloraPlacementResult::default();
    compute_flora_placement(
        coords * PARCEL_SIZE_U as i32,
        center,
        contours,
        &ParcelTerrainFx([TerrainFxVertexAttr::default(); PARCEL_TERRAIN_FX_AREA]),
        &flora,
        biomes,
        biomes_table,
        &mut placed,
    );
    for (base, radius) in placed.trunks {
        mesh.add_tree(base, radius / TRUNK_RADIUS, &light);
    }
    (!mesh.is_empty()).then(|| mesh.build())
}

fn surface_color(surface: BiomeSurfaceType) -> Vec3 {
    match surface {
        // Chaparral has no texture yet, so its ground is bare.
        BiomeSurfaceType::Rock | BiomeSurfaceType::Dirt | BiomeSurfaceType::Chaparral => DIRT,
        BiomeSurfaceType::Grass => GRASS,
        BiomeSurfaceType::Moss => MOSS,
        BiomeSurfaceType::Taiga => TAIGA,
        BiomeSurfaceType::Sand => SAND,
        BiomeSurfaceType::Tundra => TAIGA.lerp(SNOW, 0.5),
        BiomeSurfaceType::Snow => SNOW,
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;
    use crate::{FloraType, TerrainContour};

    #[test]
    fn far_parcels_are_only_for_views_wider_than_the_detail() {
        let lens = PerspectiveProjection {
            fov: PI / 4.,
            aspect_ratio: 16. / 9.,
            ..default()
        };
        let view = |camera_distance, height| Viewpoint {
            position: Vec3::new(100., height, 200.),
            elevation: PI / 4.,
            camera_distance,
            ..default()
        };
        assert_eq!(far_cells(&view(11., 0.), &lens), None);
        // Up a hill, no more is in view.
        assert_eq!(far_cells(&view(11., 20.), &lens), None);

        let wide = view(88., 0.);
        let cells = far_cells(&wide, &lens).expect("far parcels at the widest zoom");
        let seen = cells_touching(wide.ground_in_view(&lens), PARCEL_SIZE_F);
        assert_eq!(cells, seen.inflate(FAR_MARGIN));
    }

    /// Every triangle of a box faces away from its middle, or it would not be drawn.
    #[test]
    fn a_box_faces_outward() {
        let mut mesh = FarMesh::default();
        let place = Isometry3d::new(Vec3::new(5., 1., 3.), Quat::from_rotation_y(0.7));
        let light = FarLight::new(&default(), &default());
        let (min, max) = (Vec3::new(-1., 0., -2.), Vec3::new(1., 3., 2.));
        mesh.add_box(place, min, max, Vec3::ONE, &light);
        assert_eq!(mesh.indices.len(), 5 * 6);
        let middle = place * ((min + max) / 2.);
        for triangle in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.positions[triangle[i] as usize]);
            let facing = (b - a).cross(c - a);
            assert!(facing.dot(a - middle) > 0.);
            assert!(facing.normalize().dot(mesh.normals[triangle[0] as usize]) > 0.999);
        }
    }

    /// A level parcel among others like it, as the far layer draws it.
    fn far_mesh(has_terrain: bool, has_water: bool) -> Option<Mesh> {
        let contour = TerrainContour {
            id: 0,
            height: SquareArray::new(COARSE_STRIDE, 0),
            flora: SquareArray::new(PARCEL_SIZE_U, FloraType::None),
            has_water,
            has_terrain,
        };
        compute_far_mesh(
            IVec2::ZERO,
            [ShapeRef::new(); ADJACENT_COUNT],
            [0; 4],
            &Arc::new(RwLock::new(TerrainContoursTable::new(vec![contour]))),
            &Arc::new(Mutex::new(BiomesTable {
                biomes: vec![default()],
            })),
            FarLight::new(&default(), &default()),
        )
    }

    #[test]
    fn a_far_parcel_draws_the_ground_and_water_it_has() {
        let ground = COARSE_STRIDE * COARSE_STRIDE;
        let vertices = |mesh: Option<Mesh>| mesh.map(|mesh| mesh.count_vertices());
        assert_eq!(vertices(far_mesh(true, false)), Some(ground));
        assert_eq!(vertices(far_mesh(true, true)), Some(ground + 4));
        assert_eq!(vertices(far_mesh(false, true)), Some(4));
        assert_eq!(vertices(far_mesh(false, false)), None);
    }
}
