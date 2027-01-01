//! The planning view: what the editor shows zoomed out past where the world is drawn in detail
//! ([`Viewpoint::is_planning`]), to see which precincts have something and which are empty. Over
//! the far layer's ground, water and trees, each precinct with a file is one mesh of blocks: a box
//! for each wall and each large fixture, a tall bright marker for each entrance, and its roads.
//! They are read from its asset, without spawning its scenery.
//!
//! It is mostly for looking. The pointer meets nothing in the world, so no tool or selection acts on
//! what is not drawn; what is drawn there and can be worked on reads the pointer from [`ViewRays`].

use bevy::{
    app::Propagate,
    camera::visibility::RenderLayers,
    ecs::system::SystemParam,
    light::{NotShadowCaster, NotShadowReceiver},
    picking::{
        backend::ray::{RayId, RayMap},
        pointer::PointerId,
        PickingSystems,
    },
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task},
};
use panoply_core::{
    viewpoint::cells_touching, PrimaryCamera, Realm, Sunlight, Viewpoint, PLANNING_LAYER,
};
use panoply_exemplar::{
    Aspect, CatalogServer, ChangedExemplars, Exemplar, InstanceAspects, InstanceKind,
};
use panoply_overlays::OverlayColor;
use panoply_portals::Portal;
use panoply_precinct::{precinct_index_path, precinct_path, PrecinctAsset, PrecinctIndex};
use panoply_scenery::{
    terrain_effect_cells, SceneryColliders, TerrainEffect, WallSize, PRECINCT_SIZE, PRECINCT_SIZE_F,
};
use panoply_terrain::{
    far_ground, FarLight, FarMesh, FarParcels, HemisphereLight, ShapeRef, TerrainContoursHandle,
    TerrainContoursTable, TerrainContoursTableAsset, TerrainMap, TerrainMapAsset, TerrainTypes,
    ADJACENT_COUNT, COARSE_STRIDE, PARCEL_SIZE,
};

use crate::{
    instance_selection::ScenerySelection,
    mode_overlays::{GridLines, RealmGrid},
};

/// The shortest fixture that gets a block, along its longer side, in meters: about a wagon.
const FIXTURE_MIN_LENGTH: f32 = 2.;

/// How thick the slab is that stands for a wall with no colliders, most of which are roof tiles.
const SLAB_THICKNESS: f32 = 0.5;

/// An entrance's marker, in meters: wide enough to see from the widest zoom, and taller than a
/// house.
const ENTRANCE_WIDTH: f32 = 3.;
const ENTRANCE_HEIGHT: f32 = 12.;

/// How far above the ground roads are drawn, so that their depths do not tie.
const ROAD_LIFT: f32 = 0.1;

/// Precincts whose blocks are gathered in a frame.
const GATHERED_PER_FRAME: usize = 4;

// Linear colors.
const WALL: Vec3 = Vec3::new(0.42, 0.38, 0.32);
const SLAB: Vec3 = Vec3::new(0.30, 0.15, 0.09);
const FIXTURE: Vec3 = Vec3::new(0.24, 0.17, 0.10);
const COBBLES: Vec3 = Vec3::new(0.22, 0.21, 0.20);
const PATH: Vec3 = Vec3::new(0.26, 0.20, 0.12);
const SOIL: Vec3 = Vec3::new(0.08, 0.055, 0.035);
/// As it shows, in no light but its own.
const ENTRANCE: Vec3 = Vec3::new(1., 0.08, 0.55);

pub struct PlanningViewPlugin;

impl Plugin for PlanningViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlanningRays>()
            .add_systems(
                PreUpdate,
                set_rays_aside
                    .after(PickingSystems::ProcessInput)
                    .before(PickingSystems::Backend),
            )
            .add_systems(
                Update,
                (
                    enter_or_leave,
                    place_blocks,
                    mark_changed_blocks,
                    gather_blocks,
                    insert_blocks,
                )
                    .chain(),
            );
    }
}

/// The primary camera's rays, while the planning view is open; empty otherwise.
#[derive(Resource, Default)]
pub(crate) struct PlanningRays(HashMap<RayId, Ray3d>);

/// Moves the primary camera's rays, which the tools and every picking backend of the world's read
/// the pointer's place from, to [`PlanningRays`] while the planning view is open.
fn set_rays_aside(
    viewpoint: Res<Viewpoint>,
    mut rays: ResMut<RayMap>,
    mut aside: ResMut<PlanningRays>,
    cameras: Query<(), With<PrimaryCamera>>,
) {
    aside.0.clear();
    if !viewpoint.is_planning() {
        return;
    }
    rays.map.retain(|&id, &mut ray| {
        let primary = cameras.contains(id.camera);
        if primary {
            aside.0.insert(id, ray);
        }
        !primary
    });
}

/// The primary camera's rays, in the planning view too: for what is drawn there and can be worked
/// on. Whatever else works in the world reads `RayMap`, which has none there.
#[derive(SystemParam)]
pub(crate) struct ViewRays<'w, 's> {
    rays: Res<'w, RayMap>,
    planning: Res<'w, PlanningRays>,
    cameras: Query<'w, 's, (), With<PrimaryCamera>>,
}

impl ViewRays<'_, '_> {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (RayId, Ray3d)> + '_ {
        self.rays
            .iter()
            .chain(self.planning.0.iter())
            .map(|(&id, &ray)| (id, ray))
            .filter(|(id, _)| self.cameras.contains(id.camera))
    }

    /// The mouse's ray, while it is inside the view.
    pub(crate) fn mouse(&self) -> Option<Ray3d> {
        self.iter()
            .find(|(id, _)| id.pointer == PointerId::Mouse)
            .map(|(_, ray)| ray)
    }
}

/// The view's own grid.
#[derive(Component)]
struct PlanningGrid;

/// Spawns the precincts' lines as the view is entered, and clears the selection, which the keys
/// would still act on though it is not drawn; removes the lines as it is left.
fn enter_or_leave(
    viewpoint: Res<Viewpoint>,
    grids: Query<Entity, With<PlanningGrid>>,
    mut selection: ResMut<ScenerySelection>,
    mut commands: Commands,
) {
    if viewpoint.is_planning() != grids.is_empty() {
        return;
    }
    for grid in &grids {
        commands.entity(grid).despawn();
    }
    if viewpoint.is_planning() {
        selection.set_if_neq(ScenerySelection::default());
        commands.spawn((
            Name::new("PlanningGrid"),
            PlanningGrid,
            RealmGrid::new(GridLines::Planning),
            OverlayColor {
                base: Color::WHITE.with_alpha(0.25),
                underlay: 0.5,
            },
            Propagate(RenderLayers::layer(PLANNING_LAYER)),
            Transform::default(),
            Visibility::default(),
        ));
    }
}

/// A precinct's blocks, while the planning view is open.
#[derive(Component)]
struct PrecinctBlocks {
    realm: Entity,
    coords: IVec2,
    asset: Handle<PrecinctAsset>,
    /// The exemplars its scenery names, held so that they stay loaded.
    exemplars: Vec<Handle<Exemplar>>,
}

/// Marks blocks to be read from their precinct's asset, once it and its exemplars have loaded.
#[derive(Component)]
#[component(storage = "SparseSet")]
struct RebuildBlocks;

/// Builds a precinct's mesh: `None` if it has nothing to show.
#[derive(Component)]
struct ComputeBlocksTask(Task<Option<Mesh>>);

/// Blocks not yet built, for `ViewReady`.
#[derive(SystemParam)]
pub(crate) struct BlocksPending<'w, 's> {
    blocks: Query<'w, 's, (), Or<(With<RebuildBlocks>, With<ComputeBlocksTask>)>>,
}

impl BlocksPending<'_, '_> {
    pub(crate) fn waiting_on(&self) -> Option<&'static str> {
        (!self.blocks.is_empty()).then_some("precinct blocks")
    }
}

/// Spawns the blocks of each precinct in view that has a file, and keeps them until the planning
/// view is left or the realm changes.
fn place_blocks(
    viewpoint: Res<Viewpoint>,
    cameras: Query<&Projection, With<PrimaryCamera>>,
    realms: Query<&Realm>,
    server: Res<AssetServer>,
    indices: Res<Assets<PrecinctIndex>>,
    placed: Query<(Entity, &PrecinctBlocks)>,
    mut commands: Commands,
) {
    let here = viewpoint.realm.filter(|_| viewpoint.is_planning());
    let mut there = Vec::new();
    for (entity, blocks) in &placed {
        if Some(blocks.realm) == here {
            there.push(blocks.coords);
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Some(realm_id) = here else { return };
    let (Ok(realm), Ok(Projection::Perspective(lens))) = (realms.get(realm_id), cameras.single())
    else {
        return;
    };
    // The precinct cache holds the index of each realm viewed.
    let Some(index) = server
        .get_handle::<PrecinctIndex>(precinct_index_path(&realm.name))
        .and_then(|index| indices.get(&index))
    else {
        return;
    };
    // One more all round, since high ground shows from farther off than level ground.
    let cells = cells_touching(viewpoint.ground_in_view(lens), PRECINCT_SIZE_F)
        .inflate(1)
        .intersect(realm.precinct_bounds);
    for z in cells.min.y..cells.max.y {
        for x in cells.min.x..cells.max.x {
            let coords = IVec2::new(x, z);
            if !index.contains(coords) || there.contains(&coords) {
                continue;
            }
            let origin = coords.as_vec2() * PRECINCT_SIZE_F;
            commands.spawn((
                Name::new(format!("PrecinctBlocks:{}:{x}:{z}", realm.name)),
                PrecinctBlocks {
                    realm: realm_id,
                    coords,
                    asset: server.load(precinct_path(&realm.name, coords)),
                    exemplars: Vec::new(),
                },
                RebuildBlocks,
                Transform::from_xyz(origin.x, 0., origin.y),
                Visibility::default(),
                RenderLayers::layer(PLANNING_LAYER),
                NotShadowCaster,
                NotShadowReceiver,
                Pickable::IGNORE,
            ));
        }
    }
}

/// Marks the blocks whose precinct, or an exemplar it uses, changed: an undone edit, or a file
/// reloaded.
fn mark_changed_blocks(
    mut events: MessageReader<AssetEvent<PrecinctAsset>>,
    mut changed: ChangedExemplars,
    blocks: Query<(Entity, &PrecinctBlocks)>,
    mut commands: Commands,
) {
    for event in events.read() {
        let AssetEvent::Modified { id } = event else {
            continue;
        };
        for (entity, _) in blocks.iter().filter(|(_, b)| b.asset.id() == *id) {
            commands.entity(entity).insert(RebuildBlocks);
        }
    }
    let exemplars = blocks
        .iter()
        .flat_map(|(entity, blocks)| blocks.exemplars.iter().map(move |e| (entity, e)));
    for entity in changed.instances(exemplars) {
        commands.entity(entity).insert(RebuildBlocks);
    }
}

/// Reads each marked precinct's blocks and roads from its asset, and starts building its mesh.
fn gather_blocks(
    mut marked: Query<(Entity, &mut PrecinctBlocks), With<RebuildBlocks>>,
    assets: Res<Assets<PrecinctAsset>>,
    exemplars: Res<Assets<Exemplar>>,
    effects: Res<Assets<TerrainEffect>>,
    server: Res<AssetServer>,
    mut catalogs: CatalogServer,
    maps: Query<&TerrainMap>,
    map_assets: Res<Assets<TerrainMapAsset>>,
    contours: Res<TerrainContoursHandle>,
    contour_assets: Res<Assets<TerrainContoursTableAsset>>,
    (sunlight, hemisphere): (Res<Sunlight>, Res<HemisphereLight>),
    mut commands: Commands,
) {
    let Some(contours) = contour_assets.get(&contours.0) else {
        return;
    };
    let light = FarLight::new(&sunlight, &hemisphere);
    let mut budget = GATHERED_PER_FRAME;
    for (entity, mut blocks) in &mut marked {
        if budget == 0 {
            break;
        }
        let Some(asset) = assets.get(&blocks.asset) else {
            // One that cannot be read is reported by its load, and shows as empty.
            if server.load_state(&blocks.asset).is_failed() {
                commands.entity(entity).remove::<RebuildBlocks>();
            }
            continue;
        };
        let Some(map) = maps
            .get(blocks.realm)
            .ok()
            .and_then(|map| map_assets.get(&map.handle))
        else {
            continue;
        };
        // Both are asked for before either is waited on, so their catalogs load together.
        let types = catalogs.get_all::<Exemplar>(&asset.scenery_types);
        let fx_types = catalogs.get_all::<TerrainEffect>(&asset.terrain_fx_types);
        let (Some(types), Some(fx_types)) = (types, fx_types) else {
            continue;
        };
        let loaded = types
            .iter()
            .all(|exemplar| waited_for(&exemplars, &server, exemplar))
            && fx_types
                .iter()
                .all(|effect| !server.load_state(effect).is_loading());
        if !loaded {
            continue;
        }
        budget -= 1;

        let pieces: Vec<(Isometry3d, Piece)> = asset
            .scenery
            .iter()
            .flat_map(|instance| {
                let place = Isometry3d::new(
                    instance.position,
                    Quat::from_rotation_y(instance.facing.to_radians()),
                );
                let exemplar = types.get(instance.id).map(Handle::id);
                exemplar
                    .map(|exemplar| pieces_of(&exemplars, exemplar, &instance.aspects))
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |piece| (place, piece))
            })
            .collect();
        let colors: Vec<Option<Vec3>> = fx_types
            .iter()
            .map(|effect| road_color(effects.get(effect)?))
            .collect();
        let roads = roads(asset, blocks.coords, &colors, map);
        blocks.exemplars = types;

        let contours = contours.0.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let mut mesh = FarMesh::default();
            for (place, piece) in pieces {
                piece.add_to(&mut mesh, place, &light);
            }
            if !roads.is_empty() {
                add_roads(&mut mesh, &roads, &contours.read().unwrap(), &light);
            }
            (!mesh.is_empty()).then(|| mesh.build())
        });
        commands
            .entity(entity)
            .remove::<RebuildBlocks>()
            .insert(ComputeBlocksTask(task));
    }
}

/// Whether there is no more to wait for from `exemplar`: it is ready, or it failed to load.
fn waited_for(
    exemplars: &Assets<Exemplar>,
    server: &AssetServer,
    exemplar: &Handle<Exemplar>,
) -> bool {
    Exemplar::is_ready(exemplars, server, exemplar) || server.load_state(exemplar).is_failed()
}

fn insert_blocks(
    mut tasks: Query<(Entity, &mut ComputeBlocksTask)>,
    far: Res<FarParcels>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (entity, mut task) in &mut tasks {
        let Some(mesh) = bevy::tasks::block_on(bevy::tasks::poll_once(&mut task.0)) else {
            continue;
        };
        let mut entity = commands.entity(entity);
        entity.remove::<ComputeBlocksTask>();
        match mesh {
            Some(mesh) => entity.insert((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(far.material().clone()),
            )),
            None => entity.remove::<Mesh3d>(),
        };
    }
}

/// A box in an instance's coordinates.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Piece {
    kind: PieceKind,
    min: Vec3,
    max: Vec3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PieceKind {
    Wall,
    /// A wall with no colliders: a roof tile, or a crop.
    Slab,
    Fixture,
    Entrance,
}

impl Piece {
    fn add_to(self, mesh: &mut FarMesh, place: Isometry3d, light: &FarLight) {
        let color = match self.kind {
            PieceKind::Wall => WALL,
            PieceKind::Slab => SLAB,
            PieceKind::Fixture => FIXTURE,
            PieceKind::Entrance => {
                mesh.add_glowing_box(place, self.min, self.max, ENTRANCE);
                return;
            }
        };
        mesh.add_box(place, self.min, self.max, color, light);
    }
}

/// What an instance of `exemplar`, with `own` aspects, shows as: a block, if it is a wall or a
/// large fixture, and a marker, if it is an entrance, which any portal is.
fn pieces_of(
    exemplars: &Assets<Exemplar>,
    exemplar: AssetId<Exemplar>,
    own: &InstanceAspects,
) -> Vec<Piece> {
    let kind = Exemplar::chain(exemplars, exemplar)
        .into_iter()
        .find_map(|(_, data)| data.kind);
    let bounds =
        aspect::<SceneryColliders>(exemplars, exemplar, own).and_then(SceneryColliders::bounds);
    let block = match (kind, bounds) {
        (Some(InstanceKind::Wall), Some((min, max))) => Some(Piece {
            kind: PieceKind::Wall,
            min,
            max,
        }),
        (Some(InstanceKind::Wall), None) => {
            let half = aspect::<WallSize>(exemplars, exemplar, own)
                .map_or(Vec2::ONE, WallSize::meters)
                / 2.;
            Some(Piece {
                kind: PieceKind::Slab,
                min: Vec3::new(-half.x, 0., -half.y),
                max: Vec3::new(half.x, SLAB_THICKNESS, half.y),
            })
        }
        (Some(InstanceKind::Fixture), Some((min, max)))
            if (max - min).xz().max_element() >= FIXTURE_MIN_LENGTH =>
        {
            Some(Piece {
                kind: PieceKind::Fixture,
                min,
                max,
            })
        }
        _ => None,
    };
    let entrance = aspect::<Portal>(exemplars, exemplar, own).map(|_| {
        let half = ENTRANCE_WIDTH / 2.;
        Piece {
            kind: PieceKind::Entrance,
            min: Vec3::new(-half, 0., -half),
            max: Vec3::new(half, ENTRANCE_HEIGHT, half),
        }
    });
    block.into_iter().chain(entrance).collect()
}

/// The aspect of type `T` that an instance of `exemplar` with `own` aspects has: its own, or its
/// exemplar's.
fn aspect<'a, T: Aspect>(
    exemplars: &'a Assets<Exemplar>,
    exemplar: AssetId<Exemplar>,
    own: &'a InstanceAspects,
) -> Option<&'a T> {
    own.0
        .iter()
        .find_map(|aspect| aspect.as_reflect().downcast_ref::<T>())
        .or_else(|| Exemplar::find_aspect::<T>(exemplars, exemplar))
}

/// The color a terrain effect shows as, if it paints the ground.
fn road_color(effect: &TerrainEffect) -> Option<Vec3> {
    let attr = effect.vertex_attr();
    if attr.effect_strength <= 0. {
        return None;
    }
    [
        (TerrainTypes::Cobbles, COBBLES),
        (TerrainTypes::Path, PATH),
        (TerrainTypes::Soil, SOIL),
    ]
    .into_iter()
    .find(|(kind, _)| attr.effect.contains(*kind))
    .map(|(_, color)| color)
}

/// The painted ground of one parcel: its place in the precinct, in parcels, the shapes its ground
/// is built from, and each painted cell with its color.
struct ParcelRoads {
    parcel: IVec2,
    shapes: [ShapeRef; ADJACENT_COUNT],
    cells: Vec<(IVec2, Vec3)>,
}

/// The painted cells of `asset`, the precinct at `coords`, by parcel; `colors` are its terrain
/// effects', in order.
fn roads(
    asset: &PrecinctAsset,
    coords: IVec2,
    colors: &[Option<Vec3>],
    map: &TerrainMapAsset,
) -> Vec<ParcelRoads> {
    let mut parcels = HashMap::<IVec2, Vec<(IVec2, Vec3)>>::default();
    for (cell, effect) in terrain_effect_cells(asset) {
        if let Some(color) = colors.get(effect).copied().flatten() {
            let parcel = cell / PARCEL_SIZE;
            let cells = parcels.entry(parcel).or_default();
            cells.push((cell - parcel * PARCEL_SIZE, color));
        }
    }
    parcels
        .into_iter()
        .map(|(parcel, cells)| {
            let mut shapes = [ShapeRef::new(); ADJACENT_COUNT];
            map.adjacent_shapes(&mut shapes, coords * (PRECINCT_SIZE / PARCEL_SIZE) + parcel);
            ParcelRoads {
                parcel,
                shapes,
                cells,
            }
        })
        .collect()
}

/// Lays each painted cell on the far layer's ground, whose vertices are at the cells' corners.
fn add_roads(
    mesh: &mut FarMesh,
    roads: &[ParcelRoads],
    contours: &TerrainContoursTable,
    light: &FarLight,
) {
    for road in roads {
        let origin = (road.parcel * PARCEL_SIZE).as_vec2().extend(0.).xzy();
        let ground = far_ground(road.shapes, contours);
        let at = |vertex: IVec2| ground[vertex.y as usize * COARSE_STRIDE + vertex.x as usize];
        for &(cell, color) in &road.cells {
            // Split along the same diagonal as the ground, so that it does not cut through.
            let corners = [IVec2::ZERO, IVec2::Y, IVec2::ONE, IVec2::X]
                .map(|corner| origin + at(cell + corner).0 + Vec3::Y * ROAD_LIFT);
            let normal = at(cell).1;
            mesh.quad(corners, normal, light.shade(color, normal));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use panoply_exemplar::ExemplarData;
    use panoply_scenery::{ColliderDesc, ColliderShape, ColliderType};

    use super::*;

    fn solid(half_extents: Vec3) -> Arc<dyn Aspect> {
        Arc::new(SceneryColliders(vec![ColliderDesc {
            shape: ColliderShape::Box { half_extents },
            ..default()
        }]))
    }

    /// What an instance of an exemplar of `kind` with `aspects` shows as.
    fn pieces(kind: InstanceKind, aspects: Vec<Arc<dyn Aspect>>) -> Vec<Piece> {
        let mut exemplars = Assets::<Exemplar>::default();
        let exemplar = exemplars.add(Exemplar(Arc::new(ExemplarData::new(kind, aspects))));
        pieces_of(&exemplars, exemplar.id(), &InstanceAspects::default())
    }

    #[test]
    fn a_wall_is_the_box_around_its_colliders() {
        let wall = pieces(InstanceKind::Wall, vec![solid(Vec3::new(0.5, 1.5, 0.2))]);
        // A collider rests on its offset.
        let expected = Piece {
            kind: PieceKind::Wall,
            min: Vec3::new(-0.5, 0., -0.2),
            max: Vec3::new(0.5, 3., 0.2),
        };
        assert_eq!(wall.len(), 1);
        assert_eq!(wall[0].kind, expected.kind);
        assert!(wall[0].min.abs_diff_eq(expected.min, 1e-4));
        assert!(wall[0].max.abs_diff_eq(expected.max, 1e-4));
    }

    #[test]
    fn a_wall_with_no_colliders_is_a_slab() {
        let sensor: Arc<dyn Aspect> = Arc::new(SceneryColliders(vec![ColliderDesc {
            kind: ColliderType::Sensor,
            ..default()
        }]));
        for aspects in [vec![], vec![sensor]] {
            let roof = pieces(InstanceKind::Wall, aspects);
            assert_eq!(
                roof,
                [Piece {
                    kind: PieceKind::Slab,
                    min: Vec3::new(-0.5, 0., -0.5),
                    max: Vec3::new(0.5, SLAB_THICKNESS, 0.5),
                }]
            );
        }
    }

    #[test]
    fn only_a_large_fixture_shows() {
        let fixture = |half: Vec3| pieces(InstanceKind::Fixture, vec![solid(half)]);
        assert!(fixture(Vec3::new(0.3, 4., 0.3)).is_empty());
        assert_eq!(
            fixture(Vec3::new(0.6, 0.8, 1.2))[0].kind,
            PieceKind::Fixture
        );
        assert!(pieces(InstanceKind::Fixture, vec![]).is_empty());
    }

    #[test]
    fn a_portal_is_an_entrance() {
        let cave = pieces(
            InstanceKind::Wall,
            vec![solid(Vec3::ONE), Arc::new(Portal::default())],
        );
        let kinds: Vec<_> = cave.iter().map(|piece| piece.kind).collect();
        assert_eq!(kinds, [PieceKind::Wall, PieceKind::Entrance]);
    }

    /// An instance's own colliders take the place of its exemplar's.
    #[test]
    fn an_instance_s_own_aspects_come_first() {
        let mut exemplars = Assets::<Exemplar>::default();
        let data = ExemplarData::new(InstanceKind::Fixture, vec![solid(Vec3::splat(0.2))]);
        let exemplar = exemplars.add(Exemplar(Arc::new(data)));
        let own = InstanceAspects(vec![solid(Vec3::splat(2.))]);
        assert_eq!(pieces_of(&exemplars, exemplar.id(), &own).len(), 1);
    }
}
