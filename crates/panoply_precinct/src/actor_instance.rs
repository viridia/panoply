use bevy::{asset::LoadContext, math::Vec3, reflect::TypeRegistry};
use panoply_exemplar::{AspectListDeserializer, InstanceAspects};
use panoply_saga::{scripted::AspectDecl, FormulaQueue};
use serde::{
    de::{self, DeserializeSeed, Visitor},
    ser::SerializeMap,
    Deserialize, Serialize,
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

struct ActorInstanceVisitor<'a, 'b> {
    type_registry: &'a TypeRegistry,
    load_context: &'a mut LoadContext<'b>,
    formulas: &'a mut FormulaQueue,
    parent_label: &'a str,
    scripted: &'a [Arc<AspectDecl>],
}

impl<'de> Visitor<'de> for ActorInstanceVisitor<'_, '_> {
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
                    result.aspects =
                        InstanceAspects(map.next_value_seed(AspectListDeserializer {
                            type_registry: self.type_registry,
                            load_context: self.load_context,
                            formulas: self.formulas,
                            label_prefix: self.parent_label,
                            scripted: self.scripted,
                        })?);
                }
            }
        }
        result.exemplar = exemplar.ok_or_else(|| de::Error::missing_field("exemplar"))?;
        Ok(result)
    }
}

struct ActorInstanceDeserializer<'a, 'b> {
    type_registry: &'a TypeRegistry,
    load_context: &'a mut LoadContext<'b>,
    formulas: &'a mut FormulaQueue,
    parent_label: &'a str,
    scripted: &'a [Arc<AspectDecl>],
}

impl<'de> DeserializeSeed<'de> for ActorInstanceDeserializer<'_, '_> {
    type Value = ActorInstanceData;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(ActorInstanceVisitor {
            type_registry: self.type_registry,
            load_context: self.load_context,
            formulas: self.formulas,
            parent_label: self.parent_label,
            scripted: self.scripted,
        })
    }
}

struct ActorInstanceListVisitor<'a, 'b> {
    type_registry: &'a TypeRegistry,
    load_context: &'a mut LoadContext<'b>,
    formulas: &'a mut FormulaQueue,
    parent_label: &'a str,
    scripted: &'a [Arc<AspectDecl>],
}

impl<'de> Visitor<'de> for ActorInstanceListVisitor<'_, '_> {
    type Value = Vec<ActorInstanceData>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a list of actor instances")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: de::SeqAccess<'de>,
    {
        let mut result = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(instance) = seq.next_element_seed(ActorInstanceDeserializer {
            type_registry: self.type_registry,
            load_context: self.load_context,
            formulas: self.formulas,
            parent_label: self.parent_label,
            scripted: self.scripted,
        })? {
            result.push(instance);
        }
        Ok(result)
    }
}

pub(crate) struct ActorInstanceListDeserializer<'a, 'b> {
    pub(crate) type_registry: &'a TypeRegistry,
    pub(crate) load_context: &'a mut LoadContext<'b>,
    pub(crate) formulas: &'a mut FormulaQueue,
    pub(crate) parent_label: &'a str,
    pub(crate) scripted: &'a [Arc<AspectDecl>],
}

impl<'de> DeserializeSeed<'de> for ActorInstanceListDeserializer<'_, '_> {
    type Value = Vec<ActorInstanceData>;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_seq(ActorInstanceListVisitor {
            type_registry: self.type_registry,
            load_context: self.load_context,
            formulas: self.formulas,
            parent_label: self.parent_label,
            scripted: self.scripted,
        })
    }
}
