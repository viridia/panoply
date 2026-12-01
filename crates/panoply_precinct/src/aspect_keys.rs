//! The keys of the aspects a precinct's instances hold, read before the precinct itself, so the
//! modules its scripted aspects name are loaded by the time its aspects are.

use serde::de::{self, DeserializeSeed, IgnoredAny, Visitor};
use std::fmt;

extern crate rmp_serde as rmps;

/// The keys of the aspects the precinct in `bytes` gives its scenery and actors, in file order,
/// repeats kept. A precinct that does not decode gives none: the loader then fails, saying where.
pub(crate) fn aspect_keys(bytes: &[u8]) -> Vec<String> {
    let mut keys = Vec::new();
    let mut deserializer = rmps::Deserializer::from_read_ref(bytes);
    match (PrecinctKeys { keys: &mut keys }).deserialize(&mut deserializer) {
        Ok(()) => keys,
        Err(_) => Vec::new(),
    }
}

/// Reads a precinct, adding its instances' aspect keys to `keys`.
struct PrecinctKeys<'a> {
    keys: &'a mut Vec<String>,
}

impl<'de> DeserializeSeed<'de> for PrecinctKeys<'_> {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for PrecinctKeys<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a precinct")
    }

    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(field) = map.next_key::<String>()? {
            match field.as_str() {
                "scenery" => map.next_value_seed(Each(Instance::Scenery, &mut *self.keys))?,
                "actors" => map.next_value_seed(Each(Instance::Actor, &mut *self.keys))?,
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(())
    }
}

/// How an instance holds its aspects: a scenery instance as the fifth element of its tuple, an
/// actor as its map's `aspects`.
#[derive(Clone, Copy)]
enum Instance {
    Scenery,
    Actor,
}

/// Reads a list of instances.
struct Each<'a>(Instance, &'a mut Vec<String>);

impl<'de> DeserializeSeed<'de> for Each<'_> {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Each<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a list of instances")
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let Each(instance, keys) = self;
        while seq
            .next_element_seed(InstanceKeys(instance, &mut *keys))?
            .is_some()
        {}
        Ok(())
    }
}

/// Reads one instance.
struct InstanceKeys<'a>(Instance, &'a mut Vec<String>);

impl<'de> DeserializeSeed<'de> for InstanceKeys<'_> {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        match self.0 {
            Instance::Scenery => deserializer.deserialize_seq(self),
            Instance::Actor => deserializer.deserialize_map(self),
        }
    }
}

impl<'de> Visitor<'de> for InstanceKeys<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an instance")
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        for _ in 0..4 {
            if seq.next_element::<IgnoredAny>()?.is_none() {
                return Ok(());
            }
        }
        seq.next_element_seed(Keys(self.1))?;
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(())
    }

    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(field) = map.next_key::<String>()? {
            if field == "aspects" {
                map.next_value_seed(Keys(&mut *self.1))?;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(())
    }
}

/// Reads an aspect map's keys.
struct Keys<'a>(&'a mut Vec<String>);

impl<'de> DeserializeSeed<'de> for Keys<'_> {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Keys<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an aspect map")
    }

    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            map.next_value::<IgnoredAny>()?;
            self.0.push(key);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The keys of both kinds of instance are read, and nothing else: not a key of a field's own
    /// map, nor the precinct's other tables.
    #[test]
    fn reads_scenery_and_actor_keys() {
        let precinct = json!({
            "scenery_types": ["exemplars/walls.exem.json#Wall"],
            "scenery": [
                [0, 0.0, [0.0, 0.0, 0.0], null],
                [0, 90.0, [1.0, 0.0, 0.0], null, { "scripts::lever::Lever": { "a::b": 1 } }],
            ],
            "actors": [
                { "exemplar": "exemplars/characters.exem.json#Guard", "position": [0.0, 0.0, 0.0] },
                {
                    "exemplar": "exemplars/characters.exem.json#Guard",
                    "position": [0.0, 0.0, 0.0],
                    "aspects": { "ActorScale": 1.2 },
                },
            ],
            "tiers": [{ "level": 0, "aspects": { "c::d": 0 } }],
        });
        let bytes = rmps::to_vec_named(&precinct).unwrap();
        assert_eq!(
            aspect_keys(&bytes),
            vec![
                "scripts::lever::Lever".to_string(),
                "ActorScale".to_string()
            ]
        );
    }
}
