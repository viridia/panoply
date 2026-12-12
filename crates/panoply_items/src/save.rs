//! What a container's contents save as, in a save game's chunk (`docs/save-games.md`, Chunk
//! format): its entries, each the item, its count, and only the state play changed. Definitions,
//! config and entity ids are never saved.

use std::fmt;

use bevy::{platform::collections::HashMap, prelude::*};
use panoply_exemplar::{part_to_json, OwnedAspects, ScriptedAspect};
use panoply_saga::scripted;
use serde::{
    de::{self, SeqAccess, Visitor},
    ser::SerializeSeq,
    Deserialize, Deserializer, Serialize, Serializer,
};
use serde_json::{Map, Value};

use crate::{
    definition::{item_definition, ItemDefinition},
    stack::{settle_entry, ContainedBy, Contents, ItemType, PendingState, StackCount},
};

/// The item exemplar paths a chunk's entries name, each written once and named by its index, as a
/// precinct's `scenery_types` are.
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct ItemTypeTable(Vec<String>);

impl ItemTypeTable {
    /// The index of `path`, added if it is not in the table yet.
    pub fn intern(&mut self, path: &str) -> u32 {
        let index = match self.0.iter().position(|known| known == path) {
            Some(index) => index,
            None => {
                self.0.push(path.to_string());
                self.0.len() - 1
            }
        };
        index as u32
    }

    /// The path at `index`.
    pub fn get(&self, index: u32) -> Option<&str> {
        self.0.get(index as usize).map(String::as_str)
    }
}

/// One saved entry: written `[type, count]`, or `[type, count, extras]` when it has more, so a
/// stack of coins is a few bytes.
#[derive(Debug, PartialEq)]
pub struct SavedEntry {
    /// The item, an index into the chunk's [`ItemTypeTable`].
    pub item_type: u32,
    pub count: u32,
    pub extras: EntryExtras,
}

/// What an entry saves beyond its item and count, by name, so that it grows as save-games.md's
/// entries do: a field added later reads as absent in an older save.
#[derive(Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntryExtras {
    /// Each scripted aspect's state, by key, as an object of its fields by name: only aspects
    /// whose state differs from the authored state.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub state: Map<String, Value>,
}

impl EntryExtras {
    fn is_empty(&self) -> bool {
        self.state.is_empty()
    }
}

impl Serialize for SavedEntry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let extras = !self.extras.is_empty();
        let mut seq = serializer.serialize_seq(Some(if extras { 3 } else { 2 }))?;
        seq.serialize_element(&self.item_type)?;
        seq.serialize_element(&self.count)?;
        if extras {
            seq.serialize_element(&self.extras)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for SavedEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(SavedEntryVisitor)
    }
}

struct SavedEntryVisitor;

impl<'de> Visitor<'de> for SavedEntryVisitor {
    type Value = SavedEntry;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an item entry, [type, count] or [type, count, extras]")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<SavedEntry, A::Error> {
        let item_type = seq
            .next_element()?
            .ok_or_else(|| de::Error::invalid_length(0, &self))?;
        let count = seq
            .next_element()?
            .ok_or_else(|| de::Error::invalid_length(1, &self))?;
        let extras = seq.next_element()?.unwrap_or_default();
        Ok(SavedEntry {
            item_type,
            count,
            extras,
        })
    }
}

/// The entries of `container` as a save keeps them, their items named in `table`.
pub fn save_contents(
    world: &World,
    container: Entity,
    table: &mut ItemTypeTable,
) -> Result<Vec<SavedEntry>, BevyError> {
    let Some(contents) = world.get::<Contents>(container) else {
        return Ok(Vec::new());
    };
    let registry = world.resource::<AppTypeRegistry>().read();
    let mut saved = Vec::new();
    for entry in contents.iter() {
        let (Some(ItemType(definition)), Some(StackCount(count))) =
            (world.get::<ItemType>(entry), world.get::<StackCount>(entry))
        else {
            continue;
        };
        let path = world
            .get::<ItemDefinition>(*definition)
            .ok_or("an entry's definition is gone")?
            .path();
        let mut extras = EntryExtras::default();
        // Native aspects' state would save through save-games.md's `Aspect::save`; no item's
        // native aspect has state yet.
        let aspects = world
            .get::<OwnedAspects>(*definition)
            .into_iter()
            .flat_map(OwnedAspects::iter);
        for aspect in aspects.filter(|aspect| aspect.has_state()) {
            let Some(scripted_aspect) = aspect.as_any().downcast_ref::<ScriptedAspect>() else {
                continue;
            };
            let (_, Some(state)) = scripted::get(world, entry, aspect.key(), true) else {
                continue;
            };
            let state = part_to_json(state, &registry)?;
            if state != part_to_json(scripted_aspect.initial_state(), &registry)? {
                extras.state.insert(aspect.key().to_string(), state);
            }
        }
        saved.push(SavedEntry {
            item_type: table.intern(path),
            count: *count,
            extras,
        });
    }
    Ok(saved)
}

/// Puts `saved`, entries a save kept, into `container` as they were, merging none. An entry
/// whose definition has not resolved gets its state as it does. One whose item `table` does not
/// name is logged and left out.
pub fn restore_contents(
    world: &mut World,
    container: Entity,
    saved: &[SavedEntry],
    table: &ItemTypeTable,
) {
    for entry in saved {
        let Some(path) = table.get(entry.item_type) else {
            error!(
                "A saved entry names item {}, which the save does not list",
                entry.item_type
            );
            continue;
        };
        let definition = item_definition(world, path);
        let state: HashMap<String, Value> = entry
            .extras
            .state
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let mut spawned = world.spawn((
            ItemType(definition),
            StackCount(entry.count),
            ContainedBy(container),
        ));
        if !state.is_empty() {
            spawned.insert(PendingState(state));
        }
        let spawned = spawned.id();
        settle_entry(world, spawned);
    }
}
