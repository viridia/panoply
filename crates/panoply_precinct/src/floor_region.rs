use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

/// Serialized schema for a floor region.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct FloorRegionSer {
    /// Index into archetypes table, `type` in the file, as faery named it.
    #[serde(rename = "type", alias = "surface_index")]
    pub surface_index: usize,

    /// List of 2d polygonal vertices.
    pub poly: Vec<Vec2>,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<Vec2>>,
}
