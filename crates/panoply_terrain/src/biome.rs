use serde_repr::{Deserialize_repr, Serialize_repr};
use std::sync::{Arc, Mutex};

use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
    reflect::TypePath,
};
use serde::{de::Error, Deserialize, Deserializer, Serialize};

use panoply_core::random::Choice;

#[derive(Serialize_repr, Deserialize_repr, PartialEq, Eq, Hash, Debug, Default, Copy, Clone)]
#[repr(u8)]
pub enum BiomeSurfaceType {
    #[default]
    Rock = 0,
    Dirt = 1,
    Grass = 2,
    Moss = 3,
    Taiga = 4,
    Sand = 5,
    Tundra = 6,
    Snow = 7,
    Chaparral = 8,
}

#[derive(Default, Serialize, Deserialize)]
pub struct FloraTableEntry {
    pub proto: Option<String>,
    probability: f32,
    /// Mean placement scale.
    #[serde(default = "default_flora_scale")]
    pub scale: f32,
    /// Each instance's scale is within this much of `scale`, either way.
    #[serde(default = "default_flora_scale_variation")]
    pub scale_variation: f32,
}

fn default_flora_scale() -> f32 {
    1.0
}

fn default_flora_scale_variation() -> f32 {
    0.15
}

impl Choice for FloraTableEntry {
    fn probability(&self) -> f32 {
        self.probability
    }
}

#[derive(Default, Deserialize)]
pub struct BiomeData {
    pub name: String,
    pub surface: BiomeSurfaceType,
    /// Marks the biome in the editor, where the ground cannot: several biomes share a surface. In
    /// the file, as `"#4fc43a"`.
    #[serde(default, deserialize_with = "hex_color")]
    pub map_color: Srgba,
    pub trees: Vec<FloraTableEntry>,
    pub shrubs: Vec<FloraTableEntry>,
    pub herbs: Vec<FloraTableEntry>,
}

fn hex_color<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Srgba, D::Error> {
    Srgba::hex(String::deserialize(deserializer)?).map_err(D::Error::custom)
}

pub struct BiomesTable {
    pub biomes: Vec<BiomeData>,
}

impl BiomesTable {
    pub fn get_biome(&self, index: u8) -> &BiomeData {
        if index as usize >= self.biomes.len() {
            &self.biomes[0]
        } else {
            &self.biomes[index as usize]
        }
    }
}

#[derive(TypePath, Asset)]
pub struct BiomesAsset(pub Arc<Mutex<BiomesTable>>);

#[derive(Default, TypePath)]
pub struct BiomesLoader;

impl AssetLoader for BiomesLoader {
    type Asset = BiomesAsset;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let biomes: Vec<BiomeData> = serde_json::from_slice(&bytes)?;

        Ok(BiomesAsset(Arc::new(Mutex::new(BiomesTable { biomes }))))
    }

    fn extensions(&self) -> &[&str] {
        &["biomes.json"]
    }
}

#[derive(Resource)]
pub struct BiomesHandle(pub Handle<BiomesAsset>);

impl FromWorld for BiomesHandle {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        BiomesHandle(server.load("terrain/terrain.biomes.json"))
    }
}
