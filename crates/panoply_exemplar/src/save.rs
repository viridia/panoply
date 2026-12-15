//! Writing an edited catalog back to its file. The exemplars in memory are not the whole file: the
//! loader skips aspect types no plugin registers, serde ignores fields no type has, and the file
//! leaves out fields at their defaults and names `extends` relative to itself. So a save does not
//! write the exemplars out; it writes each edit into the file's own JSON. Both the exemplar as
//! loaded and as it is now are serialized, and only where they differ does the file change
//! ([`merge`]). What the exemplars never held is never in either, and stays as the file has it.

use std::{
    path::{Component as PathPart, Path},
    sync::Arc,
};

use bevy::{
    asset::AssetPath,
    prelude::*,
    reflect::{serde::TypedReflectSerializer, TypeRegistry},
};
use serde_json::{Map, Value};

use crate::{exemplar::ExemplarData, Exemplar, ExemplarCatalog};

/// `to`, an exemplar's path, as a catalog at `from` names it: `#Label` within the same file, else
/// the file's path relative to the catalog's folder, as `../characters.exem.json#Label`.
fn relative_reference(from: &Path, to: &AssetPath) -> String {
    let label = to.label().unwrap_or_default();
    let target = to.path();
    if target == from {
        return format!("#{label}");
    }
    let folder: Vec<PathPart> = from
        .parent()
        .map_or(Vec::new(), |dir| dir.components().collect());
    let parts: Vec<PathPart> = target.components().collect();
    let shared = folder
        .iter()
        .zip(&parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut relative: Vec<String> = vec!["..".to_string(); folder.len() - shared];
    relative.extend(
        parts[shared..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    format!("{}#{label}", relative.join("/"))
}

/// `exemplar`, whose own path is `own`, as a catalog entry, with each field the file would omit
/// left out.
fn exemplar_json(
    exemplar: &ExemplarData,
    own: &AssetPath,
    registry: &TypeRegistry,
    server: &AssetServer,
) -> Result<Value, BevyError> {
    let mut entry = Map::new();
    if let Some(kind) = exemplar.kind {
        entry.insert("kind".into(), kind.name().into());
    }
    if let Some(name) = &exemplar.display_name {
        entry.insert("display_name".into(), name.clone().into());
    }
    if !exemplar.alias.is_empty() {
        entry.insert("alias".into(), serde_json::to_value(&exemplar.alias)?);
    }
    if exemplar.is_abstract {
        entry.insert("abstract".into(), true.into());
    }
    if let Some(extends) = &exemplar.extends {
        let path = server
            .get_path(extends)
            .ok_or("the exemplar it extends has no path")?;
        entry.insert(
            "extends".into(),
            relative_reference(own.path(), &path).into(),
        );
    }
    let mut aspects = Map::new();
    for aspect in &exemplar.aspects {
        aspects.insert(aspect.key().to_string(), aspect.to_json(registry)?);
    }
    entry.insert("aspects".into(), aspects.into());
    Ok(entry.into())
}

/// `value` as JSON, serialized through reflection.
pub(crate) fn reflect_json(
    value: &dyn PartialReflect,
    registry: &TypeRegistry,
) -> Result<Value, BevyError> {
    let serializer = TypedReflectSerializer::new(value, registry);
    // Through text: a `Value` holds an `f32` widened to `f64`, which writes 1.2 as
    // 1.2000000476837158, where text writes an `f32` as its shortest decimal.
    let text = serde_json::to_string(&serializer)?;
    Ok(serde_json::from_str(&text)?)
}

/// Writes into `original` the changes from `base` to `new`. An object's key that `new` dropped, or
/// changed to `null` (a field now `None`, which the file leaves out), is removed, one it added is
/// inserted, and one whose value changed is merged in turn, so the keys `original` holds that
/// neither knows are kept. Arrays merge item by item for the same reason, an item put in or taken
/// out found by the items that did not change before and after it. Anything else that changed is
/// replaced, leaving out its `null` fields.
pub fn merge(original: &mut Value, base: &Value, new: &Value) {
    if base == new {
        return;
    }
    match (original, base, new) {
        (Value::Object(original), Value::Object(base), Value::Object(new)) => {
            for key in base.keys() {
                if !new.contains_key(key) {
                    original.shift_remove(key);
                }
            }
            for (key, value) in new {
                match (base.get(key), original.get_mut(key)) {
                    (Some(was), _) if was == value => {}
                    _ if value.is_null() => {
                        original.shift_remove(key);
                    }
                    (Some(was), Some(written)) => merge(written, was, value),
                    (_, Some(written)) => *written = without_nulls(value),
                    (_, None) => {
                        // Where the type puts it: after the nearest key before it in `new` that
                        // the file has, so a field removed and added back returns to its place.
                        let index = new
                            .keys()
                            .take_while(|earlier| *earlier != key)
                            .filter_map(|earlier| original.keys().position(|had| had == earlier))
                            .last()
                            .map_or(0, |index| index + 1);
                        original.shift_insert(index, key.clone(), without_nulls(value));
                    }
                }
            }
        }
        (Value::Array(original), Value::Array(base), Value::Array(new))
            if original.len() == base.len() =>
        {
            merge_items(original, base, new)
        }
        (original, _, new) => *original = without_nulls(new),
    }
}

/// Merges arrays item by item: the items alike in `base` and `new` at the start and at the end
/// stay as `original` has them, and between them each item merges with the one at its place,
/// `new`'s extra items going in and `base`'s extra items coming out. One item put in or taken
/// out, as the editor's edits do, leaves every other item as the file had it.
fn merge_items(original: &mut Vec<Value>, base: &[Value], new: &[Value]) {
    let shorter = base.len().min(new.len());
    let head = (0..shorter).take_while(|&i| base[i] == new[i]).count();
    let tail = (0..shorter - head)
        .take_while(|&i| base[base.len() - 1 - i] == new[new.len() - 1 - i])
        .count();
    let (was, now) = (&base[head..base.len() - tail], &new[head..new.len() - tail]);
    let paired = was.len().min(now.len());
    for i in 0..paired {
        merge(&mut original[head + i], &was[i], &now[i]);
    }
    let at = head + paired;
    original.splice(
        at..at + (was.len() - paired),
        now[paired..].iter().map(without_nulls),
    );
}

/// `value` with every object's `null` fields left out, as the file leaves out `None`.
fn without_nulls(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(key, value)| (key.clone(), without_nulls(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_nulls).collect()),
        other => other.clone(),
    }
}

/// What saving does to one exemplar's entry in its catalog's file.
enum EntryChange {
    /// An exemplar the file held, edited: the change from the first value to the second.
    Edit(Value, Value),
    /// An exemplar put into the catalog since it loaded, written whole after the file's last.
    Insert(Value),
    /// An exemplar the file held, taken out of the catalog.
    Remove,
}

/// Makes each of `changes`, by exemplar name, in `entries`, the file's exemplars.
fn change_entries(entries: &mut Map<String, Value>, changes: Vec<(String, EntryChange)>) {
    for (name, change) in changes {
        match (change, entries.get_mut(&name)) {
            (EntryChange::Edit(base, new), Some(original)) => merge(original, &base, &new),
            // The file lost the entry since it loaded: written whole, as though new.
            (EntryChange::Edit(_, new) | EntryChange::Insert(new), _) => {
                entries.insert(name, new);
            }
            (EntryChange::Remove, _) => {
                entries.shift_remove(&name);
            }
        }
    }
}

impl ExemplarCatalog {
    /// Writes the catalog's edits into `file`, its file's JSON: exemplars edited, put in and taken
    /// out. An exemplar whose data is still as loaded is not looked at.
    pub fn merge_into(
        &self,
        file: &mut Value,
        exemplars: &Assets<Exemplar>,
        registry: &TypeRegistry,
        server: &AssetServer,
    ) -> Result<(), BevyError> {
        let entries = file
            .as_object_mut()
            .ok_or("the catalog is not a JSON object")?;
        let mut changes = Vec::new();
        for (name, loaded) in &self.loaded {
            let Some(handle) = self.entries.get(name) else {
                changes.push((name.clone(), EntryChange::Remove));
                continue;
            };
            let Some(now) = exemplars.get(handle) else {
                continue;
            };
            if Arc::ptr_eq(&now.0, loaded) {
                continue;
            }
            let own = server.get_path(handle).ok_or("the exemplar has no path")?;
            let base = exemplar_json(loaded, &own, registry, server)?;
            let new = exemplar_json(&now.0, &own, registry, server)?;
            changes.push((name.clone(), EntryChange::Edit(base, new)));
        }
        for name in &self.added {
            let handle = self
                .entries
                .get(name)
                .ok_or("an exemplar added is not in the catalog")?;
            let now = exemplars
                .get(handle)
                .ok_or("an exemplar added is not loaded")?;
            let own = server.get_path(handle).ok_or("the exemplar has no path")?;
            let new = exemplar_json(&now.0, &own, registry, server)?;
            changes.push((name.clone(), EntryChange::Insert(new)));
        }
        change_entries(entries, changes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `original` after merging the change from `base` to `new`.
    fn merged(mut original: Value, base: Value, new: Value) -> Value {
        merge(&mut original, &base, &new);
        original
    }

    #[test]
    fn nothing_changed_leaves_the_file_as_it_is() {
        let original = json!({ "b": 1, "a": [1, 2], "unknown": true });
        let base = json!({ "a": [1, 2], "b": 1, "c": null });
        assert_eq!(merged(original.clone(), base.clone(), base), original);
    }

    #[test]
    fn an_edit_changes_only_its_key_and_keeps_unknown_ones() {
        let original = json!({ "shape": "box", "size": [1, 2, 3], "margin": 0.2 });
        let base = json!({ "shape": "box", "size": [1, 2, 3], "offset": null });
        let new = json!({ "shape": "box", "size": [1, 5, 3], "offset": null });
        assert_eq!(
            merged(original, base, new),
            json!({ "shape": "box", "size": [1, 5, 3], "margin": 0.2 })
        );
    }

    #[test]
    fn an_edited_field_the_file_left_out_is_written() {
        let original = json!({ "shape": "box" });
        let base = json!({ "shape": "box", "offset": null });
        let new = json!({ "shape": "box", "offset": [0, 1, 0] });
        assert_eq!(
            merged(original, base, new),
            json!({ "shape": "box", "offset": [0, 1, 0] })
        );
    }

    #[test]
    fn a_field_now_none_leaves_the_file() {
        let original = json!({ "offset": [0, 1, 0], "radius": 2, "color": "#fff" });
        let base = json!({ "offset": [0, 1, 0], "radius": 2.0, "intensity": null });
        let new = json!({ "offset": [0, 1, 0], "radius": null, "intensity": null });
        assert_eq!(
            merged(original, base, new),
            json!({ "offset": [0, 1, 0], "color": "#fff" })
        );
    }

    #[test]
    fn an_added_field_goes_where_the_type_puts_it() {
        let original = json!({ "offset": [0, 1, 0], "unknown": 1, "color": "#fff" });
        let base = json!({ "offset": [0, 1, 0], "radius": null, "color": "#fff" });
        let new = json!({ "offset": [0, 1, 0], "radius": 2.0, "color": "#fff" });
        let keys: Vec<String> = merged(original, base, new)
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["offset", "radius", "unknown", "color"]);
    }

    #[test]
    fn a_removed_aspect_leaves_the_file_and_an_unknown_one_stays() {
        let original = json!({ "Portal": { "to": "x" }, "Lock": {}, "Models": [] });
        let base = json!({ "Lock": {}, "Models": [] });
        let new = json!({ "Models": [] });
        assert_eq!(
            merged(original, base, new),
            json!({ "Portal": { "to": "x" }, "Models": [] })
        );
    }

    #[test]
    fn array_items_keep_their_unknown_keys() {
        let original = json!([{ "size": 1, "margin": 0.2 }, { "size": 2 }]);
        let base = json!([{ "size": 1 }, { "size": 2 }]);
        let new = json!([{ "size": 3 }, { "size": 2 }]);
        assert_eq!(
            merged(original, base, new),
            json!([{ "size": 3, "margin": 0.2 }, { "size": 2 }])
        );
    }

    #[test]
    fn a_resized_array_is_replaced() {
        let original = json!({ "use": [[0, 1, 0]] });
        let base = json!({ "use": [[0, 1, 0]] });
        let new = json!({ "use": [[0, 1, 0], [1, 1, 0]] });
        assert_eq!(merged(original, base, new.clone()), new);
    }

    #[test]
    fn an_item_put_in_leaves_the_others_as_they_were() {
        let original = json!([{ "a": 1, "margin": 0.2 }, { "a": 2, "margin": 0.3 }]);
        let base = json!([{ "a": 1 }, { "a": 2 }]);
        let new = json!([{ "a": 1 }, { "a": 5, "offset": null }, { "a": 2 }]);
        assert_eq!(
            merged(original, base, new),
            json!([{ "a": 1, "margin": 0.2 }, { "a": 5 }, { "a": 2, "margin": 0.3 }])
        );
    }

    #[test]
    fn an_item_taken_out_leaves_the_others_as_they_were() {
        let original = json!([{ "a": 1, "m": 1 }, { "a": 2, "m": 2 }, { "a": 3, "m": 3 }]);
        let base = json!([{ "a": 1 }, { "a": 2 }, { "a": 3 }]);
        let new = json!([{ "a": 1 }, { "a": 3 }]);
        assert_eq!(
            merged(original, base, new),
            json!([{ "a": 1, "m": 1 }, { "a": 3, "m": 3 }])
        );
    }

    #[test]
    fn an_item_taken_out_and_another_edited_merge_together() {
        let original = json!([{ "a": 1, "m": 1 }, { "a": 2, "m": 2 }, { "a": 3, "m": 3 }]);
        let base = json!([{ "a": 1 }, { "a": 2 }, { "a": 3 }]);
        let new = json!([{ "a": 9 }, { "a": 3 }]);
        assert_eq!(
            merged(original, base, new),
            json!([{ "a": 9, "m": 1 }, { "a": 3, "m": 3 }])
        );
    }

    #[test]
    fn a_changed_variant_writes_its_own_fields() {
        let original = json!({ "shape": "box", "half_extents": [1, 1, 1], "margin": 0.2 });
        let base = json!({ "shape": "box", "half_extents": [1, 1, 1], "offset": null });
        let new = json!({ "shape": "cylinder", "radius": 0, "half_height": 0, "offset": null });
        let merged = merged(original, base, new);
        assert_eq!(
            merged,
            json!({ "shape": "cylinder", "margin": 0.2, "radius": 0, "half_height": 0 })
        );
    }

    #[test]
    fn extends_is_written_relative_to_the_catalog() {
        let from = Path::new("exemplars/regional/marheim.exem.json");
        let to = |path: &'static str| AssetPath::parse(path);
        assert_eq!(
            relative_reference(
                from,
                &to("exemplars/regional/marheim.exem.json#Proto.Guard")
            ),
            "#Proto.Guard"
        );
        assert_eq!(
            relative_reference(from, &to("exemplars/regional/demo.exem.json#Proto.Guard")),
            "demo.exem.json#Proto.Guard"
        );
        assert_eq!(
            relative_reference(from, &to("exemplars/characters.exem.json#Proto.NPC")),
            "../characters.exem.json#Proto.NPC"
        );
    }

    /// The keys of `entries` after `changes`, in order.
    fn changed_keys(entries: Value, changes: Vec<(&str, EntryChange)>) -> Value {
        let Value::Object(mut entries) = entries else {
            panic!("not an object");
        };
        let changes = changes
            .into_iter()
            .map(|(name, change)| (name.to_string(), change))
            .collect();
        change_entries(&mut entries, changes);
        Value::Object(entries)
    }

    #[test]
    fn an_exemplar_added_goes_last_and_one_removed_leaves_the_file() {
        let file = json!({ "Door": { "kind": "Wall" }, "Chair": { "kind": "Fixture", "x": 1 } });
        let changed = changed_keys(
            file,
            vec![
                ("Door", EntryChange::Remove),
                (
                    "ChairCopy",
                    EntryChange::Insert(json!({ "kind": "Fixture" })),
                ),
            ],
        );
        let keys: Vec<&String> = changed.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["Chair", "ChairCopy"]);
        assert_eq!(changed["Chair"], json!({ "kind": "Fixture", "x": 1 }));
    }

    #[test]
    fn an_edit_of_an_entry_the_file_lost_writes_it_whole() {
        let changed = changed_keys(
            json!({}),
            vec![(
                "Chair",
                EntryChange::Edit(json!({ "a": 1 }), json!({ "a": 2 })),
            )],
        );
        assert_eq!(changed, json!({ "Chair": { "a": 2 } }));
    }

    #[test]
    fn key_order_is_kept() {
        let original = json!({ "z": 1, "a": 2, "m": 3 });
        let base = json!({ "a": 2, "m": 3, "z": 1 });
        let new = json!({ "a": 5, "m": 3, "z": 1 });
        let keys: Vec<String> = merged(original, base, new)
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["z", "a", "m"]);
    }
}
