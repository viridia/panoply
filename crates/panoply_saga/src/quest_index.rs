//! The index of the game's quests: an asset, `quests/index.quests.json`, mapping each quest's
//! accessor to the module that declares it. A quest it leaves out never loads.
//!
//! It is a map, rather than a list of modules, so that compiling a dialogue file loads only the
//! quests the file names.

use std::fmt;

use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    prelude::*,
};
use serde::{
    Deserialize, Deserializer,
    de::{Error as _, MapAccess, Visitor},
};
use smol_str::SmolStr;
use thiserror::Error;

/// The quests of an asset source, in the order its index lists them.
#[derive(Asset, TypePath, Debug, Default, Clone, PartialEq)]
pub struct QuestIndex(Vec<(SmolStr, String)>);

impl QuestIndex {
    /// Where an asset source keeps its index.
    pub const PATH: &str = "quests/index.quests.json";

    /// The path of the module that declares the quest `accessor`.
    pub fn get(&self, accessor: &str) -> Option<&str> {
        self.iter()
            .find(|(name, _)| *name == accessor)
            .map(|(_, path)| path)
    }

    /// Each quest's accessor and its module's path.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(name, path)| (name.as_str(), path.as_str()))
    }
}

impl<'de> Deserialize<'de> for QuestIndex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct IndexVisitor;

        impl<'de> Visitor<'de> for IndexVisitor {
            type Value = QuestIndex;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a map from quests' accessors to their modules' paths")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<QuestIndex, A::Error> {
                let mut index = QuestIndex::default();
                while let Some((name, path)) = map.next_entry::<String, String>()? {
                    if index.get(&name).is_some() {
                        return Err(A::Error::custom(format!("quest {name} is listed twice")));
                    }
                    index.0.push((name.into(), path));
                }
                Ok(index)
            }
        }

        deserializer.deserialize_map(IndexVisitor)
    }
}

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum QuestIndexError {
    #[error("Could not load the quest index: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not read the quest index: {0}")]
    Json(#[from] serde_json::Error),
}

/// Loads a [`QuestIndex`]. It does not load the modules listed; what does checks each declares its
/// quest.
#[derive(Default, TypePath)]
pub(crate) struct QuestIndexLoader;

impl AssetLoader for QuestIndexLoader {
    type Asset = QuestIndex;
    type Settings = ();
    type Error = QuestIndexError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<QuestIndex, QuestIndexError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &["quests.json"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_keeps_its_order_and_refuses_repeats() {
        let src = r#"{ "b": "quests/b.saga", "a": "quests/a.saga" }"#;
        let index: QuestIndex = serde_json::from_str(src).unwrap();
        let names: Vec<_> = index.iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["b", "a"]);
        assert_eq!(index.get("a"), Some("quests/a.saga"));
        assert_eq!(index.get("c"), None);

        let err = serde_json::from_str::<QuestIndex>(r#"{ "a": "x", "a": "y" }"#).unwrap_err();
        assert!(err.to_string().contains("quest a is listed twice"), "{err}");
    }
}
