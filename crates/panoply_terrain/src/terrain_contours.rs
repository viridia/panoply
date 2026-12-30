use crate::{RotatingSquareArray, SquareArray};
use serde_repr::{Deserialize_repr, Serialize_repr};
extern crate rmp_serde as rmps;
use std::sync::{Arc, RwLock};

use super::{PARCEL_HEIGHT_SCALE, PARCEL_SIZE_U};
use bevy::{
    asset::{
        io::{AssetWriterError, Reader},
        saver::AssetSaver,
        AssetLoader, AsyncWriteExt, LoadContext,
    },
    prelude::*,
    reflect::TypePath,
};
use serde::{de::Error as _, Deserialize, Serialize};
use thiserror::Error;

const HEIGHT_STRIDE: usize = PARCEL_SIZE_U + 1;
const FLORA_STRIDE: usize = PARCEL_SIZE_U;

#[derive(Serialize_repr, Deserialize_repr, PartialEq, Debug, Default, Copy, Clone)]
#[repr(u8)]
pub enum FloraType {
    #[default]
    None = 0,
    RandomTree = 1,
    RandomShrub = 2,
    RandomHerb = 3,
}

impl FloraType {
    fn from_u8(val: u8) -> Option<FloraType> {
        match val {
            0 => Some(FloraType::None),
            1 => Some(FloraType::RandomTree),
            2 => Some(FloraType::RandomShrub),
            3 => Some(FloraType::RandomHerb),
            _ => None,
        }
    }
}

/// The fields are named and ordered as `terrain.contours` has them, so that saving it changes only
/// what was edited.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerrainContour {
    pub id: usize,

    #[serde(
        serialize_with = "serialize_height_array",
        deserialize_with = "deserialize_height_array"
    )]
    pub height: SquareArray<i8>,

    #[serde(
        serialize_with = "serialize_flora_array",
        deserialize_with = "deserialize_flora_array"
    )]
    pub flora: SquareArray<FloraType>,

    #[serde(rename = "hasWater")]
    pub has_water: bool,
    #[serde(rename = "hasTerrain")]
    pub has_terrain: bool,
}

fn deserialize_height_array<'de, D>(deserializer: D) -> Result<SquareArray<i8>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let data = deserialize_square(deserializer, HEIGHT_STRIDE)?;
    let mut res = SquareArray::<i8>::new(HEIGHT_STRIDE, 0);
    for (i, &byte) in data.iter().enumerate() {
        res.set(i % HEIGHT_STRIDE, i / HEIGHT_STRIDE, byte as i8);
    }
    Ok(res)
}

fn serialize_height_array<S>(data: &SquareArray<i8>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let mut bytes = Vec::<u8>::with_capacity(HEIGHT_STRIDE * HEIGHT_STRIDE);
    for i in 0..HEIGHT_STRIDE * HEIGHT_STRIDE {
        bytes.push(data.get(i % HEIGHT_STRIDE, i / HEIGHT_STRIDE) as u8);
    }
    serializer.serialize_bytes(bytes.as_ref())
}

fn deserialize_flora_array<'de, D>(deserializer: D) -> Result<SquareArray<FloraType>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let data = deserialize_square(deserializer, FLORA_STRIDE)?;
    let mut res = SquareArray::<FloraType>::new(FLORA_STRIDE, FloraType::None);
    for (i, &byte) in data.iter().enumerate() {
        let flora = FloraType::from_u8(byte)
            .ok_or_else(|| D::Error::custom(format!("{byte} is no flora type")))?;
        res.set(i % FLORA_STRIDE, i / FLORA_STRIDE, flora);
    }
    Ok(res)
}

/// The bytes of a square of `stride` by `stride`.
fn deserialize_square<'de, D>(deserializer: D, stride: usize) -> Result<Vec<u8>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let data = serde_bytes::ByteBuf::deserialize(deserializer)?;
    if data.len() != stride * stride {
        let (len, whole) = (data.len(), stride * stride);
        return Err(D::Error::custom(format!("{len} bytes, not {whole}")));
    }
    Ok(data.into_vec())
}

fn serialize_flora_array<S>(data: &SquareArray<FloraType>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let mut res = Vec::<u8>::with_capacity(FLORA_STRIDE * FLORA_STRIDE);
    for i in 0..FLORA_STRIDE * FLORA_STRIDE {
        res.push(data.get(i % FLORA_STRIDE, i / FLORA_STRIDE) as u8);
    }
    serializer.serialize_bytes(res.as_ref())
}

impl TerrainContour {
    /// Get the height at a given point in the terrain contour.
    pub fn height_at(&self, x: usize, y: usize, rotation: u8) -> f32 {
        let (xr, yr) = match rotation {
            0 => (x, y),
            1 => (y, PARCEL_SIZE_U - x),
            2 => (PARCEL_SIZE_U - x, PARCEL_SIZE_U - y),
            3 => (PARCEL_SIZE_U - y, x),
            _ => panic!("Invalid rotation"),
        };
        self.height.get(xr, yr) as f32 * PARCEL_HEIGHT_SCALE
    }

    /// Get the height at a given point in the terrain contour (unscaled).
    pub fn unscaled_height_at(&self, x: usize, y: usize, rotation: u8) -> i32 {
        let (xr, yr) = match rotation {
            0 => (x, y),
            1 => (y, PARCEL_SIZE_U - x),
            2 => (PARCEL_SIZE_U - x, PARCEL_SIZE_U - y),
            3 => (PARCEL_SIZE_U - y, x),
            _ => panic!("Invalid rotation"),
        };
        self.height.get(xr, yr) as i32
    }

    /// Set the height at a given point in the terrain contour, accounting for rotation.
    pub fn set_height_at(&mut self, x: usize, y: usize, rotation: u8, value: i8) {
        let (xr, yr) = match rotation {
            0 => (x, y),
            1 => (y, PARCEL_SIZE_U - x),
            2 => (PARCEL_SIZE_U - x, PARCEL_SIZE_U - y),
            3 => (PARCEL_SIZE_U - y, x),
            _ => panic!("Invalid rotation"),
        };
        self.height.set(xr, yr, value)
    }

    /// Set the flora type at a given point in the terrain contour, accounting for rotation.
    pub fn set_flora_at(&mut self, x: usize, y: usize, rotation: u8, value: FloraType) {
        let (xr, yr) = match rotation {
            0 => (x, y),
            1 => (y, PARCEL_SIZE_U - 1 - x),
            2 => (PARCEL_SIZE_U - 1 - x, PARCEL_SIZE_U - 1 - y),
            3 => (PARCEL_SIZE_U - 1 - y, x),
            _ => panic!("Invalid rotation"),
        };
        self.flora.set(xr, yr, value);
    }

    pub fn clone_from(&mut self, other: &TerrainContour) {
        self.height.copy_from_slice(other.height.elts());
        self.flora.copy_from_slice(other.flora.elts());
        self.has_terrain = other.has_terrain;
        self.has_water = other.has_water;
    }

    /// Return a copy of the flora array, with the given rotation.
    pub fn into_flora_square(&self, rotation: u8) -> SquareArray<FloraType> {
        let flora_rotated = RotatingSquareArray::new(FLORA_STRIDE, rotation, self.flora.elts());
        flora_rotated.as_square_array()
    }
}

#[derive(Default)]
pub struct TerrainContoursTable {
    /// Array of shapes, in the order that they appear in the editor's shape catalog.
    shapes: Vec<TerrainContour>,

    /// Array, indexed by shape id, which returns the index of the shape in the shapes list.
    by_id: Vec<usize>,
}

impl TerrainContoursTable {
    /// A table of `shapes`, in catalog order, each found by its `id`.
    pub fn new(shapes: Vec<TerrainContour>) -> Self {
        let mut by_id = Vec::with_capacity(shapes.len());
        for (index, shape) in shapes.iter().enumerate() {
            if by_id.len() <= shape.id {
                by_id.resize(shape.id + 1, 0);
            }
            by_id[shape.id] = index;
        }
        Self { shapes, by_id }
    }

    /// Get a reference to a terrain shape by it's id.
    pub fn get(&self, id: usize) -> &TerrainContour {
        assert!(id < self.by_id.len());
        &self.shapes[self.by_id[id]]
    }

    /// Get a mutable reference to a terrain shape by it's id.
    pub fn get_mut(&mut self, id: usize) -> &mut TerrainContour {
        assert!(id < self.by_id.len());
        &mut self.shapes[self.by_id[id]]
    }

    /// List all terrain shapes.
    pub fn list(&self) -> &[TerrainContour] {
        &self.shapes
    }
}

#[derive(TypePath, Asset, Default, Clone)]
pub struct TerrainContoursTableAsset(pub Arc<RwLock<TerrainContoursTable>>);

/// The highest id a terrain map can name, in the 14 bits it gives one.
const MAX_CONTOUR_ID: usize = (u16::MAX >> 2) as usize;

/// The contours in the contents of a `.contours` file.
fn contours_from_bytes(bytes: &[u8]) -> Result<Vec<TerrainContour>, BevyError> {
    let shapes: Vec<TerrainContour> = rmps::from_slice(bytes)?;
    // The table is as long as the highest id, so a malformed one could take all the memory.
    if let Some(shape) = shapes.iter().find(|shape| shape.id > MAX_CONTOUR_ID) {
        return Err(format!("contour id {} is over {MAX_CONTOUR_ID}", shape.id).into());
    }
    Ok(shapes)
}

#[derive(Default, TypePath)]
pub struct TerrainContoursTableLoader;

impl AssetLoader for TerrainContoursTableLoader {
    type Asset = TerrainContoursTableAsset;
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
        let shapes = contours_from_bytes(&bytes)?;
        Ok(TerrainContoursTableAsset(Arc::new(RwLock::new(
            TerrainContoursTable::new(shapes),
        ))))
    }

    fn extensions(&self) -> &[&str] {
        &["contours"]
    }
}

#[derive(Default, TypePath)]
pub struct TerrainContoursTableSaver;

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum TerrainContoursSaverError {
    #[error("Could not save terrain contours: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not encode terrain contours: {0}")]
    Encode(#[from] rmps::encode::Error),
    #[error("Could not commit terrain contours file: {0}")]
    Commit(#[from] AssetWriterError),
}

impl TerrainContoursTableSaver {
    pub fn encode(
        &self,
        asset: &TerrainContoursTableAsset,
    ) -> Result<Vec<u8>, rmps::encode::Error> {
        let table = asset.0.read().unwrap();
        rmps::encode::to_vec_named(&table.shapes)
    }
}

impl AssetSaver for TerrainContoursTableSaver {
    type Asset = TerrainContoursTableAsset;
    type Settings = ();
    type OutputLoader = TerrainContoursTableLoader;
    type Error = TerrainContoursSaverError;

    async fn save(
        &self,
        writer: &mut bevy::asset::io::Writer,
        asset: bevy::asset::saver::SavedAsset<'_, '_, Self::Asset>,
        _settings: &Self::Settings,
        _asset_path: bevy::asset::AssetPath<'_>,
    ) -> Result<(), Self::Error> {
        let v = self.encode(&asset)?;
        writer.write_all(&v).await?;
        Ok(())
    }
}

#[derive(Resource)]
pub struct TerrainContoursHandle(pub Handle<TerrainContoursTableAsset>);

impl FromWorld for TerrainContoursHandle {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        TerrainContoursHandle(server.load("terrain/terrain.contours"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell set through a rotation is the cell a parcel turned that way shows there.
    #[test]
    fn flora_is_set_where_a_turned_parcel_shows_it() {
        for rotation in 0..4 {
            let mut contour = TerrainContour {
                id: 0,
                height: SquareArray::new(HEIGHT_STRIDE, 0),
                flora: SquareArray::new(FLORA_STRIDE, FloraType::None),
                has_water: false,
                has_terrain: true,
            };
            contour.set_flora_at(3, 1, rotation, FloraType::RandomTree);
            let shown = contour.into_flora_square(rotation);
            assert_eq!(shown.get(3, 1), FloraType::RandomTree, "turned {rotation}");
        }
    }

    #[test]
    fn malformed_contours_are_an_error() {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Raw {
            id: usize,
            height: serde_bytes::ByteBuf,
            flora: serde_bytes::ByteBuf,
            has_water: bool,
            has_terrain: bool,
        }
        let read = |id, heights: usize, flora: &[u8]| {
            let raw = Raw {
                id,
                height: serde_bytes::ByteBuf::from(vec![0; heights]),
                flora: serde_bytes::ByteBuf::from(flora),
                has_water: false,
                has_terrain: true,
            };
            contours_from_bytes(&rmps::encode::to_vec_named(&[raw]).unwrap())
        };
        let (heights, flora) = (HEIGHT_STRIDE * HEIGHT_STRIDE, FLORA_STRIDE * FLORA_STRIDE);
        assert!(read(1, heights, &vec![3; flora]).is_ok());
        assert!(read(1, heights - 1, &vec![3; flora]).is_err());
        assert!(read(1, heights, &vec![3; flora + 1]).is_err());
        assert!(read(1, heights, &vec![4; flora]).is_err());
        assert!(read(usize::MAX, heights, &vec![3; flora]).is_err());
        assert!(contours_from_bytes(b"not contours").is_err());
    }

    #[test]
    fn the_contours_file_saves_as_it_was() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/terrain/terrain.contours"
        );
        let bytes = std::fs::read(file).unwrap();
        let shapes: Vec<TerrainContour> = rmps::from_slice(&bytes).unwrap();
        let asset =
            TerrainContoursTableAsset(Arc::new(RwLock::new(TerrainContoursTable::new(shapes))));
        // Not `assert_eq`, which would print both files.
        assert!(TerrainContoursTableSaver.encode(&asset).unwrap() == bytes);
    }
}
