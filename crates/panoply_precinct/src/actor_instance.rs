use bevy::{math::Vec3, reflect::TypeRegistry};
use panoply_exemplar::{AspectReader, InstanceAspects};
use serde::{
    de::{self, DeserializeSeed, Visitor},
    ser::SerializeMap,
    Deserialize, Deserializer, Serialize,
};
use std::{fmt, sync::Arc};

use crate::SceneryInstanceId;

/// An actor a precinct places (D24). The exemplar is a path rather than a handle loaded with the
/// precinct, as scenery's type tables are, so a missing exemplar cannot hold up the precinct's
/// load.
#[derive(Debug, Default, Clone)]
pub struct ActorInstanceData {
    /// The actor's exemplar, as a `file#Label` path.
    pub exemplar: String,

    /// Where the actor stands, in world coordinates.
    pub position: Vec3,

    /// The way the actor faces, in degrees: 0 faces +z, 90 faces +x.
    pub facing: f32,

    /// The actor's identity: its key, once the editor has given it one.
    pub iid: SceneryInstanceId,

    /// The name text uses for the actor, unique across the game.
    pub label: Option<Arc<str>>,

    /// Aspects of this actor that override its exemplar's.
    pub aspects: InstanceAspects,
}

impl ActorInstanceData {
    /// The actor as a precinct file holds it, its aspects written through reflection.
    pub(crate) fn serializable<'a>(&'a self, registry: &'a TypeRegistry) -> ActorInstanceSer<'a> {
        ActorInstanceSer {
            actor: self,
            registry,
        }
    }
}

/// Writes an [`ActorInstanceData`] as a map, leaving out what is at its default.
pub(crate) struct ActorInstanceSer<'a> {
    actor: &'a ActorInstanceData,
    registry: &'a TypeRegistry,
}

impl Serialize for ActorInstanceSer<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let actor = self.actor;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("exemplar", &actor.exemplar)?;
        map.serialize_entry("position", &actor.position)?;
        if actor.facing != 0.0 {
            map.serialize_entry("facing", &actor.facing)?;
        }
        if let Some(key) = actor.iid.key() {
            map.serialize_entry("key", &key)?;
        }
        if let Some(label) = &actor.label {
            map.serialize_entry("label", &**label)?;
        }
        if !actor.aspects.is_empty() {
            map.serialize_entry("aspects", &actor.aspects.serializable(self.registry))?;
        }
        map.end()
    }
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "snake_case")]
enum Field {
    Exemplar,
    Position,
    Facing,
    Key,
    Label,
    Aspects,
}

/// Reads one actor.
struct ActorSeed<'r, 'a, 'b>(&'r mut AspectReader<'a, 'b>);

impl<'de> DeserializeSeed<'de> for ActorSeed<'_, '_, '_> {
    type Value = ActorInstanceData;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for ActorSeed<'_, '_, '_> {
    type Value = ActorInstanceData;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an actor instance")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: de::MapAccess<'de>,
    {
        let mut result = ActorInstanceData::default();
        let mut exemplar = None;
        while let Some(key) = map.next_key()? {
            match key {
                Field::Exemplar => exemplar = Some(map.next_value()?),
                Field::Position => result.position = map.next_value()?,
                Field::Facing => result.facing = map.next_value()?,
                Field::Key => result.iid = SceneryInstanceId::Keyed(map.next_value()?),
                Field::Label => result.label = Some(map.next_value::<String>()?.into()),
                Field::Aspects => {
                    result.aspects = InstanceAspects(map.next_value_seed(&mut *self.0)?);
                }
            }
        }
        result.exemplar = exemplar.ok_or_else(|| de::Error::missing_field("exemplar"))?;
        Ok(result)
    }
}

/// Reads a precinct's list of actors.
pub(crate) struct ActorListSeed<'r, 'a, 'b>(pub(crate) &'r mut AspectReader<'a, 'b>);

impl<'de> DeserializeSeed<'de> for ActorListSeed<'_, '_, '_> {
    type Value = Vec<ActorInstanceData>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for ActorListSeed<'_, '_, '_> {
    type Value = Vec<ActorInstanceData>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a list of actor instances")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: de::SeqAccess<'de>,
    {
        let mut result = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(instance) = seq.next_element_seed(ActorSeed(&mut *self.0))? {
            result.push(instance);
        }
        Ok(result)
    }
}
