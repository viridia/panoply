//! The keys of the aspects a precinct's instances hold, read before the precinct itself, so the
//! modules its scripted aspects name are loaded by the time its aspects are.

use serde::{de::IgnoredAny, Deserialize};
use std::collections::BTreeMap;

extern crate rmp_serde as rmps;

/// The keys of the aspects the precinct in `bytes` gives its scenery and actors, some perhaps more
/// than once. A precinct that does not decode gives none: the loader then fails, saying where.
pub(crate) fn aspect_keys(bytes: &[u8]) -> Vec<String> {
    let precinct: PrecinctKeys = rmps::from_slice(bytes).unwrap_or_default();
    let scenery = precinct.scenery.into_iter().map(|instance| instance.4);
    let actors = precinct.actors.into_iter().map(|actor| actor.aspects);
    scenery
        .chain(actors)
        .flat_map(BTreeMap::into_keys)
        .collect()
}

/// An aspect map, for its keys.
type Keys = BTreeMap<String, IgnoredAny>;

/// The parts of a precinct that hold aspects. Whatever the loader accepts must decode as this, or
/// the precinct loads without its scripted aspects and its next save drops them (X20): so every
/// field the loader does not require is defaulted, here and in the instances.
#[derive(Default, Deserialize)]
#[serde(default)]
struct PrecinctKeys {
    scenery: Vec<SceneryKeys>,
    actors: Vec<ActorKeys>,
}

/// A scenery instance, a tuple whose fifth element, if it has one, is its aspects.
#[derive(Deserialize)]
struct SceneryKeys(
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    #[serde(default)] Keys,
);

#[derive(Deserialize)]
struct ActorKeys {
    #[serde(default)]
    aspects: Keys,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn keys_of(precinct: serde_json::Value) -> Vec<String> {
        aspect_keys(&rmps::to_vec_named(&precinct).unwrap())
    }

    /// The keys of both kinds of instance are read, and nothing else: not a key of a field's own
    /// map, nor the precinct's other tables.
    #[test]
    fn reads_scenery_and_actor_keys() {
        let keys = keys_of(json!({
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
        }));
        assert_eq!(keys, ["scripts::lever::Lever", "ActorScale"]);
    }

    /// What the loader does not require may be missing without losing the keys that are there: a
    /// precinct's tables, and all of an instance but what the loader insists on.
    #[test]
    fn missing_fields_lose_no_keys() {
        let lever = json!({ "scripts::lever::Lever": {} });
        let scenery = json!([
            [0, 0.0, [0.0, 0.0, 0.0], null],
            [0, 0.0, [0.0, 0.0, 0.0], null, lever]
        ]);
        let actors = json!([{ "exemplar": "a#B" }, { "exemplar": "a#B", "aspects": lever }]);
        assert_eq!(
            keys_of(json!({ "scenery": scenery })),
            ["scripts::lever::Lever"]
        );
        assert_eq!(
            keys_of(json!({ "actors": actors })),
            ["scripts::lever::Lever"]
        );
        assert!(keys_of(json!({})).is_empty());
    }
}
