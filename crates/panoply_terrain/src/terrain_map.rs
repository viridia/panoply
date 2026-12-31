extern crate rmp_serde as rmps;
use crate::{ShapeRef, ADJACENT_COUNT};
use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    math::IRect,
    prelude::*,
    reflect::TypePath,
};
use serde::{Deserialize, Serialize};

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

    /// Sets the biome at the given parcel coords, which is that of the parcel's (0, 0) corner.
    /// Returns whether that changed it; off the map there is nothing to change.
    pub fn set_biome_at(&mut self, pt: IVec2, biome: u8) -> bool {
        if !self.contains_pt(pt) || self.biome_at(pt) == biome {
            return false;
        }
        let from_min = pt - self.bounds.min;
        self.biomes[(from_min.y * self.bounds.width() + from_min.x) as usize] = biome;
        true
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
}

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

/// The file of the terrain map of the realm called `name`.
pub fn terrain_map_path(name: &str) -> String {
    format!("terrain/maps/{name}.terrain")
}

/// Gives a realm its map as it spawns, unless it is spawned with one, as the contour thumbnails'
/// realm is.
pub(crate) fn add_terrain_map(
    add: On<Add<Realm>>,
    realms: Query<&Realm, Without<TerrainMap>>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    if let Ok(realm) = realms.get(add.entity) {
        let handle = server.load(terrain_map_path(&realm.name));
        commands.entity(add.entity).insert(TerrainMap { handle });
    }
}

/// Copies each map's bounds to its realm when they differ. It runs before `spawn_parcels`, and
/// compares rather than waits for `AssetChanged`, which comes a frame later: a parcel spawned while
/// its realm's bounds are empty takes itself to be off the map, and builds its ground without its
/// roads (D11).
pub(crate) fn sync_realm_bounds(
    mut realms: Query<(&mut Realm, &TerrainMap)>,
    maps: Res<Assets<TerrainMapAsset>>,
) {
    for (mut realm, terrain) in &mut realms {
        if let Some(map) = maps.get(&terrain.handle) {
            if realm.parcel_bounds != map.bounds {
                realm.update_bounds(map.bounds, convert_parcel_to_precinct(&map.bounds));
            }
        }
    }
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

    /// A realm takes its map's bounds whether the map loads after the realm spawns or before, and
    /// again when the map is resized.
    #[test]
    fn a_realm_takes_its_maps_bounds_whichever_comes_first() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<TerrainMapAsset>()
            .add_observer(add_terrain_map)
            .add_systems(Update, sync_realm_bounds);
        let bounds = |app: &App, realm| {
            let realm = app.world().get::<Realm>(realm).unwrap();
            (realm.parcel_bounds, realm.precinct_bounds)
        };
        let expected = (IRect::new(-1, -1, 1, 1), IRect::new(-1, -1, 1, 1));

        let early = app.world_mut().spawn(Realm::new("early", 1)).id();
        let handle = app.world().get::<TerrainMap>(early).unwrap().handle.clone();
        assert_eq!(
            handle.path().unwrap().to_string(),
            terrain_map_path("early")
        );
        app.update();
        assert_eq!(bounds(&app, early), default());
        let mut maps = app.world_mut().resource_mut::<Assets<TerrainMapAsset>>();
        maps.insert(&handle, map()).unwrap();
        app.update();
        assert_eq!(bounds(&app, early), expected);

        let mut maps = app.world_mut().resource_mut::<Assets<TerrainMapAsset>>();
        let handle = maps.add(map());
        let late = (
            Realm::new("late", 2),
            TerrainMap {
                handle: handle.clone(),
            },
        );
        let late = app.world_mut().spawn(late).id();
        assert_eq!(app.world().get::<TerrainMap>(late).unwrap().handle, handle);
        app.update();
        assert_eq!(bounds(&app, late), expected);

        let mut maps = app.world_mut().resource_mut::<Assets<TerrainMapAsset>>();
        let resized = IRect::new(-1, -1, 5, 1);
        maps.get_mut(&handle).unwrap().resize(resized);
        app.update();
        assert_eq!(bounds(&app, late), (resized, IRect::new(-1, -1, 2, 1)));
    }

    #[test]
    fn a_biome_is_set_at_one_corner_of_the_map() {
        let mut map = map();
        assert!(map.set_biome_at(IVec2::new(0, -1), 5));
        assert!(!map.set_biome_at(IVec2::new(0, -1), 5));
        assert!(!map.set_biome_at(IVec2::new(1, 0), 5));
        assert_eq!(map.biomes, [1, 5, 3, 4]);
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
