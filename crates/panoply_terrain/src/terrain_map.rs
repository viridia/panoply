extern crate rmp_serde as rmps;
use crate::{ShapeRef, ADJACENT_COUNT};
use bevy::{
    asset::{
        io::{AssetWriterError, Reader},
        saver::AssetSaver,
        AssetLoader, LoadContext, LoadedFolder,
    },
    math::IRect,
    prelude::*,
    reflect::TypePath,
};
use futures_lite::AsyncWriteExt;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use panoply_core::{metrics::PRECINCT_SIZE, Realm};

use super::PARCEL_SIZE;

#[derive(Debug, Default, Serialize, Deserialize, TypePath, Asset, Clone)]
pub struct TerrainMapAsset {
    /** Boundary of the map relative to the world origin. */
    pub bounds: IRect,

    /** Array of indices to the terrain shapes table, includes both id and rotation. */
    pub shapes: Vec<u16>,

    /** Array of biome indices. */
    pub biomes: Vec<u8>,

    /** Terrain shape to use when off the edge of the map. */
    pub default_shape: u16,

    /** Biome to use when off the edge of the map. */
    pub default_biome: u8,
}

impl TerrainMapAsset {
    /// The contents of a `.terrain` file.
    pub fn to_bytes(&self) -> Result<Vec<u8>, rmps::encode::Error> {
        rmps::encode::to_vec_named(self)
    }

    /// The map in the contents of a `.terrain` file, which must give each parcel within its bounds a
    /// shape and a biome.
    fn from_bytes(bytes: &[u8]) -> Result<Self, BevyError> {
        let map: Self = rmps::from_slice(bytes)?;
        let IRect { min, max } = map.bounds;
        // In `i64`, since a malformed file's bounds could overflow.
        let side = |min: i32, max: i32| u64::try_from(i64::from(max) - i64::from(min)).ok();
        let area = side(min.x, max.x)
            .zip(side(min.y, max.y))
            .and_then(|(width, height)| width.checked_mul(height));
        for (what, len) in [("shapes", map.shapes.len()), ("biomes", map.biomes.len())] {
            if area != Some(len as u64) {
                return Err(format!("{len} {what} for a map from {min} to {max}").into());
            }
        }
        Ok(map)
    }

    /// Returns true if the terrain map includes the given coordinates. The bounds is
    /// considered a half-open interval: a point at `min` is considered inside, at `max` is
    /// considered outside.
    pub fn contains_pt(&self, pt: IVec2) -> bool {
        pt.x >= self.bounds.min.x
            && pt.x < self.bounds.max.x
            && pt.y >= self.bounds.min.y
            && pt.y < self.bounds.max.y
    }

    /// Return the shape id and rotation at the given parcel coords
    pub fn shape_at(&self, pt: IVec2) -> ShapeRef {
        if self.contains_pt(pt) {
            let index = ((pt.y - self.bounds.min.y) * self.bounds.width() + pt.x
                - self.bounds.min.x) as usize;
            if index >= self.shapes.len() {
                println!("OOB: {:?} {:?}", pt, self.bounds);
            }
            let d = self.shapes[index];
            let shape = d >> 2;
            let rotation = (d & 3) as u8;
            return ShapeRef { shape, rotation };
        }
        ShapeRef {
            shape: self.default_shape,
            rotation: 0,
        }
    }

    /// Set the shape id and rotation at the given parcel coords.
    pub fn set_shape_at(&mut self, pt: IVec2, shape: ShapeRef) {
        if self.contains_pt(pt) {
            let index = ((pt.y - self.bounds.min.y) * self.bounds.width() + pt.x
                - self.bounds.min.x) as usize;
            self.shapes[index] = (shape.shape << 2) | shape.rotation as u16;
        }
    }

    /// Return the shape id at the given parcel coords as well as all neighboring parcels.
    pub fn adjacent_shapes(&self, out: &mut [ShapeRef; ADJACENT_COUNT], pt: IVec2) {
        for z in [-1, 0, 1] {
            for x in [-1, 0, 1] {
                out[(z * 3 + x + 4) as usize] = self.shape_at(pt + IVec2::new(x, z))
            }
        }
    }

    /// Return the biome index at the given parcel coords.
    pub fn biome_at(&self, pt: IVec2) -> u8 {
        if self.contains_pt(pt) {
            return self.biomes[((pt.y - self.bounds.min.y) * self.bounds.width() + pt.x
                - self.bounds.min.x) as usize];
        }
        self.default_biome
    }

    /// Moves the map's edges to `bounds`. Each parcel inside both the old and new bounds keeps its
    /// shape and biome; parcels new to the map take the off-map defaults, so the ground they show
    /// does not change.
    pub fn resize(&mut self, bounds: IRect) {
        let area = (bounds.width() * bounds.height()) as usize;
        let mut shapes = vec![self.default_shape << 2; area];
        let mut biomes = vec![self.default_biome; area];
        let kept = bounds.intersect(self.bounds);
        for y in kept.min.y..kept.max.y {
            for x in kept.min.x..kept.max.x {
                let from = ((y - self.bounds.min.y) * self.bounds.width() + x - self.bounds.min.x)
                    as usize;
                let to = ((y - bounds.min.y) * bounds.width() + x - bounds.min.x) as usize;
                shapes[to] = self.shapes[from];
                biomes[to] = self.biomes[from];
            }
        }
        self.bounds = bounds;
        self.shapes = shapes;
        self.biomes = biomes;
    }

    /// Return the biomes at the 4 corners of the parcel.
    pub fn adjacent_biomes(&self, pt: IVec2) -> [u8; 4] {
        [
            self.biome_at(pt + IVec2::new(0, 0)),
            self.biome_at(pt + IVec2::new(1, 0)),
            self.biome_at(pt + IVec2::new(0, 1)),
            self.biome_at(pt + IVec2::new(1, 1)),
        ]
    }
}

#[derive(Component, Default)]
pub struct TerrainMap {
    /** Asset data for terrain map. */
    pub handle: Handle<TerrainMapAsset>,

    // /** Material to use when rendering terrain. */
    // pub ground_material: Handle<GroundMaterial>,
    /** Flag indicating we need to rebuild the biome texture. */
    pub needs_rebuild_biomes: bool,
}

/// Marker component that a terrain map has changed.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct TerrainMapChanged;

#[derive(Default, TypePath)]
pub struct TerrainMapLoader;

impl AssetLoader for TerrainMapLoader {
    type Asset = TerrainMapAsset;
    type Error = BevyError;
    type Settings = ();

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        TerrainMapAsset::from_bytes(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["terrain"]
    }
}

#[derive(Default, TypePath)]
pub struct TerrainMapSaver;

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum TerrainMapSaverError {
    #[error("Could not save terrain map: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not encode terrain map: {0}")]
    Encode(#[from] rmps::encode::Error),
    #[error("Could not commit terrain map: {0}")]
    Commit(#[from] AssetWriterError),
}

impl AssetSaver for TerrainMapSaver {
    type Asset = TerrainMapAsset;
    type Error = TerrainMapSaverError;
    type Settings = ();

    type OutputLoader = TerrainMapLoader;

    async fn save(
        &self,
        writer: &mut bevy::asset::io::Writer,
        asset: bevy::asset::saver::SavedAsset<'_, '_, Self::Asset>,
        _settings: &Self::Settings,
        _asset_path: bevy::asset::AssetPath<'_>,
    ) -> Result<(), TerrainMapSaverError> {
        let v = asset.to_bytes()?;
        writer.write_all(&v).await?;
        Ok(())
    }
}

#[derive(Resource)]
pub struct TerrainMapsHandleResource(pub Handle<LoadedFolder>);

impl FromWorld for TerrainMapsHandleResource {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        TerrainMapsHandleResource(server.load_folder("terrain/maps"))
    }
}

/** Discover terrain map assets, load them, and bind them to realm entities. */
pub fn insert_terrain_maps(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut query: Query<(Entity, &mut Realm), Without<TerrainMap>>,
    // mut materials: ResMut<Assets<GroundMaterial>>,
    // mut images: ResMut<Assets<Image>>,
    terrain_folder: Res<TerrainMapsHandleResource>,
    terrain_folder_asset: Res<Assets<LoadedFolder>>,
) {
    if let Some(st) = server.get_recursive_dependency_load_state(&terrain_folder.0) {
        if !st.is_loaded() {
            return;
        }
    }

    let files: &LoadedFolder = terrain_folder_asset.get(&terrain_folder.0).unwrap();
    for (entity, realm) in query.iter_mut() {
        let terrain_path = format!("terrain/maps/{}.terrain", realm.name);
        if !files.handles.iter().any(|handle| {
            server
                .get_path(handle.id())
                .unwrap()
                .path()
                .to_str()
                .unwrap()
                == terrain_path
        }) {
            continue;
        }
        // println!("Inserting terrain map: [{}].", realm.name);
        commands.entity(entity).insert((
            TerrainMap {
                handle: server.load(terrain_path.to_string()),
                // ground_material: create_ground_material(&mut materials, &mut images, &server),
                needs_rebuild_biomes: false,
            },
            TerrainMapChanged,
        ));
    }
}

/** React when terrain map assets change and update the realm entities. */
#[allow(clippy::too_many_arguments)]
pub fn update_terrain_maps(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut query: Query<(Entity, &mut Realm, Option<&mut TerrainMap>)>,
    mut ev_asset: MessageReader<AssetEvent<TerrainMapAsset>>,
    // mut materials: ResMut<Assets<GroundMaterial>>,
    // mut images: ResMut<Assets<Image>>,
    tm_assets: Res<Assets<TerrainMapAsset>>,
    // asset_server: Res<AssetServer>,
) {
    for ev in ev_asset.read() {
        match ev {
            AssetEvent::Added { id } | AssetEvent::LoadedWithDependencies { id } => {
                let realm_name = asset_name_from_id(&server, id);
                if let Some((re, mut realm, terrain)) =
                    query.iter_mut().find(|r| r.1.name == realm_name)
                {
                    let tm = tm_assets.get(*id).unwrap();
                    if realm.parcel_bounds != tm.bounds {
                        realm.update_bounds(tm.bounds, convert_parcel_to_precinct(&tm.bounds))
                    }
                    if terrain.is_none() {
                        commands.entity(re).insert((
                            TerrainMap {
                                handle: server.get_id_handle(*id).unwrap(),
                                // ground_material: create_ground_material(
                                //     &mut materials,
                                //     &mut images,
                                //     &asset_server,
                                // ),
                                needs_rebuild_biomes: false,
                            },
                            TerrainMapChanged,
                        ));
                        println!("Terrain map created: [{}].", realm_name);
                    } else {
                        println!("Terrain map changed: [{}].", realm_name);
                        commands.entity(re).insert(TerrainMapChanged);
                    }
                }
            }

            AssetEvent::Modified { id } => {
                let realm_name = asset_name_from_id(&server, id);
                if let Some((entity, mut realm, _)) =
                    query.iter_mut().find(|(_, r, _)| r.name == realm_name)
                {
                    // println!("Terrain map modified: [{}].", realm_name);
                    let tm = tm_assets.get(*id).unwrap();
                    if realm.parcel_bounds != tm.bounds {
                        realm.update_bounds(tm.bounds, convert_parcel_to_precinct(&tm.bounds))
                    }
                    commands.entity(entity).insert(TerrainMapChanged);
                }
            }

            AssetEvent::Removed { id } => {
                let map_name = asset_name_from_id(&server, id);
                println!("Terrain map removed: [{}].", map_name);
                for (entity, realm, _terrain) in query.iter_mut() {
                    if realm.name == map_name {
                        commands.entity(entity).remove::<TerrainMap>();
                        commands.entity(entity).remove::<TerrainMapChanged>();
                    }
                }
            }

            AssetEvent::Unused { id: _ } => {}
        }
    }
}

fn asset_name_from_id(server: &Res<AssetServer>, id: &AssetId<TerrainMapAsset>) -> String {
    let asset_path = server.get_path(*id).unwrap();
    let path = asset_path.path();
    let filename = path.file_name().expect("Asset has no file name!");
    let filename_str = filename.to_str().unwrap();
    let dot = filename_str.find('.').unwrap_or(filename_str.len());
    filename_str[0..dot].to_string()
}

const PARCELS_PER_PRECINCT: i32 = PRECINCT_SIZE / PARCEL_SIZE;

/// The bounds, in precincts, that hold every parcel within `parcel_bounds`.
fn convert_parcel_to_precinct(parcel_bounds: &IRect) -> IRect {
    let size = IVec2::splat(PARCELS_PER_PRECINCT);
    IRect {
        min: parcel_bounds.min.div_euclid(size),
        max: (parcel_bounds.max + size - 1).div_euclid(size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2 × 2 map at (-1, -1), each parcel's shape and biome numbered 1 to 4 in row order.
    fn map() -> TerrainMapAsset {
        TerrainMapAsset {
            bounds: IRect::new(-1, -1, 1, 1),
            shapes: vec![1 << 2, 2 << 2, 3 << 2, 4 << 2],
            biomes: vec![1, 2, 3, 4],
            default_shape: 9,
            default_biome: 7,
        }
    }

    #[test]
    fn a_malformed_map_is_an_error() {
        let read = |map: &TerrainMapAsset| TerrainMapAsset::from_bytes(&map.to_bytes().unwrap());
        assert_eq!(read(&map()).unwrap().shapes, map().shapes);
        let (whole, far) = (IRect::new(-1, -1, 1, 1), i32::MAX);
        let inside_out = IRect {
            min: whole.max,
            max: whole.min,
        };
        for bounds in [
            IRect::new(-1, -1, 1, 2),
            inside_out,
            IRect::new(-far, -far, far, far),
        ] {
            let malformed = TerrainMapAsset { bounds, ..map() };
            assert!(read(&malformed).is_err(), "{bounds:?}");
        }
        assert!(TerrainMapAsset::from_bytes(b"not a map").is_err());
    }

    #[test]
    fn precinct_bounds_hold_every_parcel() {
        let precincts = |x0, z0, x1, z1| convert_parcel_to_precinct(&IRect::new(x0, z0, x1, z1));
        assert_eq!(precincts(-1, -5, 1, 5), IRect::new(-1, -2, 1, 2));
        assert_eq!(precincts(-8, -4, -3, 4), IRect::new(-2, -1, 0, 1));
        assert_eq!(precincts(-8, -8, -4, -5), IRect::new(-2, -2, -1, -1));
    }

    #[test]
    fn growing_keeps_parcels_in_place_and_fills_with_defaults() {
        let mut map = map();
        map.resize(IRect::new(-2, -1, 1, 1));
        assert_eq!(map.biomes, [7, 1, 2, 7, 3, 4]);
        assert_eq!(map.shape_at(IVec2::new(-2, 0)).shape, 9);
        assert_eq!(map.shape_at(IVec2::new(0, 0)).shape, 4);
    }

    #[test]
    fn shrinking_drops_the_parcels_outside() {
        let mut map = map();
        map.resize(IRect::new(-1, 0, 1, 1));
        assert_eq!(map.biomes, [3, 4]);
        assert_eq!(map.shapes.len(), 2);
    }

    #[test]
    fn an_empty_map_grows_to_defaults() {
        let mut map = TerrainMapAsset::default();
        map.resize(IRect::new(0, 0, 1, 1));
        assert_eq!(map.biomes, [0]);
        assert_eq!(map.shapes, [0]);
    }
}
