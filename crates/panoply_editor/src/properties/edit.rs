//! What the property editor edits, and how its edits are made. A [`PropertyRoot`] is where a value
//! lives, named by a stable key (D49). The panel never writes a value: each widget emits a
//! [`PropertyEdit`], a root, a path within it and what to do there, and [`apply_property_edits`]
//! makes the edits after the panel has run and records each in the undo history. Then
//! [`InspectedValues`] takes a fresh copy of each value the panel shows, so the next frame's panel
//! draws what the edits left. Only the panel's walk, the edits and the roots touch reflection.
//!
//! What a root can do beyond [`PropertyRoot`] is a trait of its own, found on the root by a cast
//! through reflection (`#[reflect_trait]`), as [`AspectHolder`] is: a root that cannot do it
//! refuses the edit, and `PropertyRoot` stays the same for every kind of root.

use std::{any::Any, borrow::Cow, sync::Arc};

use bevy::{
    asset::AssetPath,
    prelude::*,
    reflect::{map::Map, Access, ParsedPath, ReflectMut, ReflectPath, TypeRegistry},
};
use panoply_exemplar::{
    annotations::ReflectPropertyMapKeys, aspect_mut, new_aspect, Aspect, Exemplar, ReflectAspect,
    ScriptedAspect,
};
use panoply_saga::scripted::AspectDecl;

use crate::{
    mode_selector::EditorModeSettings,
    undo::{UndoAction, UndoStack},
    unsaved::UnsavedAssets,
};

/// Building a path a step at a time, as the panel walks into a value.
pub trait PathSteps {
    /// The path into the field `name` of the struct, or struct variant, at this one.
    fn with_field(&self, name: &'static str) -> ParsedPath;
    /// The path into field `index` of the tuple, tuple struct or tuple variant at this one.
    fn with_tuple(&self, index: usize) -> ParsedPath;
    /// The path into item `index` of the list at this one.
    fn with_item(&self, index: usize) -> ParsedPath;
    /// The path into the value of entry `key` of the map at this one.
    fn with_key(&self, key: &str) -> ParsedPath;
}

impl PathSteps for ParsedPath {
    fn with_field(&self, name: &'static str) -> ParsedPath {
        then(self, Access::Field(name.into()))
    }

    fn with_tuple(&self, index: usize) -> ParsedPath {
        then(self, Access::TupleIndex(index))
    }

    fn with_item(&self, index: usize) -> ParsedPath {
        then(self, Access::ListIndex(index))
    }

    fn with_key(&self, key: &str) -> ParsedPath {
        then(self, Access::Key(key.to_string().into()))
    }
}

fn then(path: &ParsedPath, access: Access<'static>) -> ParsedPath {
    let mut path = path.clone();
    path.0.push(access.into());
    path
}

/// Where an inspected value lives: an exemplar, an instance, or an aspect of either, and later a
/// nav point. Each type is registered, so that what else it can do is found by a cast (see the
/// module's documentation).
pub trait PropertyRoot: Reflect {
    /// The value's name in the panel and in the undo history, as "SceneryColliders".
    fn caption(&self) -> String;

    /// What kind of thing the value is, as a pane holding it names it before its caption
    /// ("Floor: Slate"); empty for a value no pane holds, as an aspect.
    fn kind(&self) -> String {
        String::new()
    }

    /// A key naming the value, the same for the same value across reloads, never an `Entity`.
    fn key(&self) -> String;

    /// A copy of the value, or `None` if it is gone.
    fn read(&self, world: &World) -> Option<Box<dyn PartialReflect>>;

    /// Lends the value to `change`, keeping what it does unless it fails, and marks where the
    /// value is kept as unsaved.
    fn modify(
        &self,
        world: &mut World,
        change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
    ) -> Result<(), BevyError>;
}

/// A root that holds aspects, which can be added and removed: an exemplar or an instance.
#[reflect_trait]
pub trait AspectHolder {
    /// Lends the aspects to `change`, keeping what it does unless it fails, and marks where they
    /// are kept as unsaved.
    fn modify_aspects(
        &self,
        world: &mut World,
        change: &mut dyn FnMut(&mut Vec<Arc<dyn Aspect>>) -> Result<(), BevyError>,
    ) -> Result<(), BevyError>;
}

/// A root whose value belongs to an exemplar: what the value means may depend on the exemplar's
/// other aspects, its own or inherited.
#[reflect_trait]
pub trait ExemplarPart {
    /// The exemplar, if it is loaded.
    fn exemplar_id(&self, world: &World) -> Option<AssetId<Exemplar>>;
}

/// What an edit does, as the undo history names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    /// A new value for a field, or a new variant for an enum.
    Set,
    /// An optional field given its value: `Some` written at its `Option`.
    Add,
    /// An optional field's value taken away: `None` written at its `Option`.
    Remove,
    /// An item, its index given, put into a list.
    AddItem(usize),
    /// An item, its index given, taken out of a list.
    RemoveItem(usize),
    /// An entry put into a map with string keys.
    AddEntry,
    /// An entry taken out of a map with string keys.
    RemoveEntry,
    /// An entry of a map with string keys moved to another key.
    RenameKey,
    /// Aspects added to and taken from an [`AspectHolder`] root.
    Aspects,
    /// An inherited aspect copied into an [`AspectHolder`] root's own, to be edited there.
    Override,
    /// An [`AspectHolder`] root's own aspect taken out, so the inherited one shows through.
    Revert,
}

impl EditKind {
    /// The kind's words in the undo history, around the root's caption and the path. A map edit
    /// that names a key is labeled by [`edit_label`] instead.
    fn label(self, field: &str) -> String {
        match self {
            EditKind::Set => format!("Set {field}"),
            EditKind::Add => format!("Add {field}"),
            EditKind::Remove => format!("Remove {field}"),
            EditKind::AddItem(index) => format!("Add {field} item {}", index + 1),
            EditKind::RemoveItem(index) => format!("Remove {field} item {}", index + 1),
            EditKind::AddEntry => format!("Add {field} entry"),
            EditKind::RemoveEntry => format!("Remove {field} entry"),
            EditKind::RenameKey => format!("Rename {field} entry"),
            EditKind::Aspects => format!("Change {field}.aspects"),
            EditKind::Override => format!("Override {field}"),
            EditKind::Revert => format!("Revert {field}"),
        }
    }

    /// What the edit does to the value at its path, given `value` for a kind that writes or
    /// inserts one. A map or aspects edit is built by its own method of [`PropertyEdits`].
    fn op(self, value: Option<Box<dyn PartialReflect>>) -> Option<EditOp> {
        Some(match self {
            EditKind::Set | EditKind::Add | EditKind::Remove => EditOp::Write(value?),
            EditKind::AddItem(index) => EditOp::Insert(index, value?),
            EditKind::RemoveItem(index) => EditOp::Delete(index),
            EditKind::AddEntry | EditKind::RemoveEntry | EditKind::RenameKey => return None,
            EditKind::Aspects | EditKind::Override | EditKind::Revert => return None,
        })
    }
}

/// What an edit does at its path, and what its undo does. Bevy's `apply` on a list never shortens
/// it, so items are put in and taken out by edits of their own.
enum EditOp {
    /// Writes a value over the one at the path.
    Write(Box<dyn PartialReflect>),
    /// Puts an item into the list at the path, at an index.
    Insert(usize, Box<dyn PartialReflect>),
    /// Takes the item at an index out of the list at the path.
    Delete(usize),
    /// Puts an entry, its key not yet in the map, into the map with string keys at the path.
    InsertEntry(String, Box<dyn PartialReflect>),
    /// Takes the entry of a key out of the map with string keys at the path.
    DeleteEntry(String),
    /// Moves the value of the first key to the second, not yet in the map, in the map with string
    /// keys at the path.
    MoveEntry(String, String),
    /// Takes the aspects named (by short type path) out of an [`AspectHolder`] root, then puts
    /// the others in at their indices: an undone removal puts an aspect back where it was.
    Aspects {
        add: Vec<(usize, Arc<dyn Aspect>)>,
        remove: Vec<String>,
    },
}

impl EditOp {
    /// Does the edit to the value at `path` within `root`, and returns the edit that undoes it.
    fn apply(&self, root: &mut dyn PartialReflect, path: &ParsedPath) -> Result<EditOp, BevyError> {
        let target = element_mut(root, path)?;
        match self {
            EditOp::Write(value) => {
                let replaced = target.reflect_clone()?.into_partial_reflect();
                target.try_apply(value.as_ref())?;
                Ok(EditOp::Write(replaced))
            }
            EditOp::Insert(index, item) => {
                let ReflectMut::List(list) = target.reflect_mut() else {
                    return Err(format!("{path} is not a list").into());
                };
                if *index > list.len() {
                    return Err(format!("{path} has no place {index}").into());
                }
                list.insert(*index, item.reflect_clone()?.into_partial_reflect());
                Ok(EditOp::Delete(*index))
            }
            EditOp::Delete(index) => {
                let ReflectMut::List(list) = target.reflect_mut() else {
                    return Err(format!("{path} is not a list").into());
                };
                if *index >= list.len() {
                    return Err(format!("{path} has no item {index}").into());
                }
                Ok(EditOp::Insert(*index, list.remove(*index)))
            }
            EditOp::InsertEntry(key, value) => {
                let map = map_at(target, path)?;
                if map.get(key).is_some() {
                    return Err(format!("{path} has a key {key:?} already").into());
                }
                let value = value.reflect_clone()?.into_partial_reflect();
                map.insert_boxed(Box::new(key.clone()), value);
                Ok(EditOp::DeleteEntry(key.clone()))
            }
            EditOp::DeleteEntry(key) => {
                let map = map_at(target, path)?;
                let value = map
                    .remove(key)
                    .ok_or_else(|| format!("{path} has no key {key:?}"))?;
                Ok(EditOp::InsertEntry(key.clone(), value))
            }
            EditOp::MoveEntry(from, to) => {
                let map = map_at(target, path)?;
                if map.get(to).is_some() {
                    return Err(format!("{path} has a key {to:?} already").into());
                }
                let value = map
                    .remove(from)
                    .ok_or_else(|| format!("{path} has no key {from:?}"))?;
                map.insert_boxed(Box::new(to.clone()), value);
                Ok(EditOp::MoveEntry(to.clone(), from.clone()))
            }
            EditOp::Aspects { .. } => Err("an aspects edit has no path".into()),
        }
    }

    /// Does the edit to `aspects`, and returns the edit that undoes it: the removed aspects put
    /// back at their indices, the added ones taken out.
    fn apply_aspects(
        aspects: &mut Vec<Arc<dyn Aspect>>,
        add: &[(usize, Arc<dyn Aspect>)],
        remove: &[String],
    ) -> Result<EditOp, BevyError> {
        let mut removed = Vec::new();
        for name in remove {
            let index = aspects
                .iter()
                .position(|aspect| aspect.key() == name)
                .ok_or_else(|| format!("there is no {name} to remove"))?;
            removed.push((index, name.clone()));
        }
        // Taken out from the last, so the indices kept are those before any came out.
        removed.sort_by_key(|(index, _)| std::cmp::Reverse(*index));
        let mut undo_add: Vec<(usize, Arc<dyn Aspect>)> = removed
            .iter()
            .map(|(index, _)| (*index, aspects.remove(*index)))
            .collect();
        undo_add.reverse();
        let mut undo_remove = Vec::new();
        let mut add: Vec<_> = add.iter().collect();
        add.sort_by_key(|(index, _)| *index);
        for (index, aspect) in add {
            let name = aspect.key();
            if aspects.iter().any(|had| had.key() == name) {
                return Err(format!("there is a {name} already").into());
            }
            aspects.insert((*index).min(aspects.len()), aspect.clone());
            undo_remove.push(name.to_string());
        }
        Ok(EditOp::Aspects {
            add: undo_add,
            remove: undo_remove,
        })
    }

    /// Does the edit to `root`'s value at `path`, and returns the edit that undoes it.
    fn apply_to(
        &self,
        root: &dyn PropertyRoot,
        world: &mut World,
        path: &ParsedPath,
    ) -> Result<EditOp, BevyError> {
        let mut undo = None;
        if let EditOp::Aspects { add, remove } = self {
            let registry = world.resource::<AppTypeRegistry>().clone();
            let registry = registry.read();
            let root: &dyn Reflect = root;
            let holder = registry
                .get_type_data::<ReflectAspectHolder>(Any::type_id(root))
                .and_then(|holder| holder.get(root))
                .ok_or("it holds no aspects")?;
            holder.modify_aspects(world, &mut |aspects| {
                undo = Some(Self::apply_aspects(aspects, add, remove)?);
                Ok(())
            })?;
        } else {
            root.modify(world, &mut |value| {
                undo = Some(self.apply(value, path)?);
                Ok(())
            })?;
        }
        undo.ok_or_else(|| "the edit was not made".into())
    }
}

/// The value at `path` within `root`. Reflection sees a scripted aspect as one opaque value, so
/// within one the path's first step, a field's name, is found through its declaration, and the
/// rest within that field's value.
fn element_mut<'a>(
    root: &'a mut dyn PartialReflect,
    path: &ParsedPath,
) -> Result<&'a mut dyn PartialReflect, BevyError> {
    if root.try_downcast_ref::<ScriptedAspect>().is_none() {
        return Ok(path
            .reflect_element_mut(root)
            .map_err(|error| error.to_string())?);
    }
    let aspect = root
        .try_downcast_mut::<ScriptedAspect>()
        .expect("checked above");
    let key = aspect.key().to_string();
    let Some(Access::Field(name)) = path.0.first().map(|step| &step.access) else {
        return Err(format!("{path} does not start with a field of {key}").into());
    };
    let field = aspect
        .field_mut(name)
        .ok_or_else(|| format!("{key} has no field {name}"))?;
    Ok(ParsedPath(path.0[1..].to_vec())
        .reflect_element_mut(field)
        .map_err(|error| error.to_string())?)
}

/// `target`, the value at `path`, as a map with string keys.
fn map_at<'a>(
    target: &'a mut dyn PartialReflect,
    path: &ParsedPath,
) -> Result<&'a mut dyn Map, BevyError> {
    let string_keys = target
        .get_represented_type_info()
        .and_then(|info| info.as_map().ok())
        .is_some_and(|info| info.key_ty().is::<String>());
    match target.reflect_mut() {
        ReflectMut::Map(map) if string_keys => Ok(map),
        _ => Err(format!("{path} is not a map with string keys").into()),
    }
}

/// An edit a widget asks for: a `kind` of edit at `path` within `root`'s value, which `op` does.
pub struct PropertyEdit {
    root: Arc<dyn PropertyRoot>,
    path: ParsedPath,
    kind: EditKind,
    op: EditOp,
}

/// The edits asked for this frame, made by [`apply_property_edits`].
#[derive(Resource, Default)]
pub struct PropertyEdits(Vec<PropertyEdit>);

impl PropertyEdits {
    /// Asks for `value` to be written at `path` within `root`'s value.
    pub fn set(
        &mut self,
        root: &Arc<dyn PropertyRoot>,
        path: ParsedPath,
        value: impl PartialReflect,
    ) {
        self.push(root, path, EditKind::Set, Some(Box::new(value)));
    }

    /// Asks for a `kind` of edit at `path` within `root`'s value, with `value` for the kinds that
    /// write or insert one.
    pub fn push(
        &mut self,
        root: &Arc<dyn PropertyRoot>,
        path: ParsedPath,
        kind: EditKind,
        value: Option<Box<dyn PartialReflect>>,
    ) {
        let Some(op) = kind.op(value) else {
            error!("{kind:?} of {}{path} needs a value", root.caption());
            return;
        };
        self.0.push(PropertyEdit {
            root: root.clone(),
            path,
            kind,
            op,
        });
    }

    /// Asks for an entry of `key` holding `value` to be put into the map at `path` within
    /// `root`'s value, a map with string keys that does not hold `key`.
    pub fn add_entry(
        &mut self,
        root: &Arc<dyn PropertyRoot>,
        path: ParsedPath,
        key: String,
        value: Box<dyn PartialReflect>,
    ) {
        let op = EditOp::InsertEntry(key, value);
        self.push_op(root, path, EditKind::AddEntry, op);
    }

    /// Asks for the entry of `key` to be taken out of the map at `path` within `root`'s value.
    pub fn remove_entry(&mut self, root: &Arc<dyn PropertyRoot>, path: ParsedPath, key: String) {
        self.push_op(root, path, EditKind::RemoveEntry, EditOp::DeleteEntry(key));
    }

    /// Asks for the value of `from` to move to `to` in the map at `path` within `root`'s value,
    /// a map that does not hold `to`.
    pub fn rename_key(
        &mut self,
        root: &Arc<dyn PropertyRoot>,
        path: ParsedPath,
        from: String,
        to: String,
    ) {
        self.push_op(root, path, EditKind::RenameKey, EditOp::MoveEntry(from, to));
    }

    fn push_op(
        &mut self,
        root: &Arc<dyn PropertyRoot>,
        path: ParsedPath,
        kind: EditKind,
        op: EditOp,
    ) {
        self.0.push(PropertyEdit {
            root: root.clone(),
            path,
            kind,
            op,
        });
    }

    /// Asks for the aspects `add` to be added to `root`, after those it has, and those named
    /// `remove` (by short type path) to be taken from it, as one edit.
    pub fn change_aspects(
        &mut self,
        root: &Arc<dyn PropertyRoot>,
        add: Vec<Arc<dyn Aspect>>,
        remove: Vec<String>,
    ) {
        // Appended: an index past the end inserts at the end.
        let add = add.into_iter().map(|aspect| (usize::MAX, aspect)).collect();
        self.push_aspects(root, EditKind::Aspects, add, remove);
    }

    /// Asks for an aspects edit of `kind` (`Aspects`, `Override` or `Revert`) of `root`: the
    /// aspects `add` put in at their indices, an index past the end appending, and those named
    /// `remove` taken out, as one edit.
    pub fn push_aspects(
        &mut self,
        root: &Arc<dyn PropertyRoot>,
        kind: EditKind,
        add: Vec<(usize, Arc<dyn Aspect>)>,
        remove: Vec<String>,
    ) {
        if add.is_empty() && remove.is_empty() {
            return;
        }
        self.0.push(PropertyEdit {
            root: root.clone(),
            path: ParsedPath::empty(),
            kind,
            op: EditOp::Aspects { add, remove },
        });
    }
}

/// A count of presses that begin an edit or commit one: the primary button, and the keys that
/// commit a text or toggle a checkbox. The edits of one drag share it, so they undo as one, and two
/// values typed in one field do not.
#[derive(Resource, Default)]
pub struct EditGesture(u32);

/// The values the panel shows this frame, copied after the frame's edits.
#[derive(Resource, Default)]
pub struct InspectedValues {
    pub values: Vec<InspectedValue>,
}

/// A value the panel shows, with its root.
pub struct InspectedValue {
    pub root: Arc<dyn PropertyRoot>,
    pub value: Box<dyn PartialReflect>,
    /// For a map whose type has [`PropertyMapKeys`], the keys it may hold, or `None` while they
    /// load or for any other value.
    pub keys: Option<Vec<String>>,
    /// What the keys come from, kept loaded until the next frame reads them again.
    pub held: Vec<UntypedHandle>,
}

/// The roots of the values the panel shows, decided from the world each frame.
#[derive(Resource, Default)]
pub struct InspectedRoots {
    pub roots: Vec<Arc<dyn PropertyRoot>>,
}

/// An edit within a root, in the undo history: undoing it makes the edit that reverses it, which
/// takes its place, so redo undoes that in turn. Its `kind` names it either way.
struct PropertyAction {
    root: Arc<dyn PropertyRoot>,
    path: ParsedPath,
    kind: EditKind,
    op: EditOp,
    gesture: u32,
    /// Its name in the undo history, taken from the edit as first made: `op` turns each way.
    label: String,
}

/// An edit's name in the undo history, from `op`, the edit as asked for: "Set LightSource.radius",
/// "Add SceneryColliders item 2", the path's field names, leaving out the steps into an `Option`,
/// a newtype or a list, which the panel does not show either, and naming a map's entries by key:
/// "Set Colors.Hair". An aspects edit that adds or removes one aspect names it: "Remove
/// Marcus.Skin", "Override Marcus.Skin", "Revert Marcus.Skin". A map edit names its key, or
/// "entry" while the key is empty: "Remove Colors.Hair", "Rename Colors entry to Hair".
fn edit_label(root: &dyn PropertyRoot, path: &ParsedPath, kind: EditKind, op: &EditOp) -> String {
    let mut field = root.caption();
    if let EditOp::Aspects { add, remove } = op {
        let key = match (add.as_slice(), remove.as_slice()) {
            ([(_, aspect)], []) => Some(aspect.key()),
            ([], [key]) => Some(key.as_str()),
            _ => None,
        };
        if let Some(key) = key {
            let verb = match (kind, add.is_empty()) {
                (EditKind::Override, _) => "Override",
                (EditKind::Revert, _) => "Revert",
                (_, false) => "Add",
                (_, true) => "Remove",
            };
            return format!("{verb} {field}.{}", aspect_name(key));
        }
    }
    for step in &path.0 {
        match &step.access {
            Access::Field(name) => {
                field.push('.');
                field.push_str(name);
            }
            Access::Key(key) => field = entry_name(&field, key),
            _ => {}
        }
    }
    match op {
        EditOp::InsertEntry(key, _) => format!("Add {}", entry_name(&field, key)),
        EditOp::DeleteEntry(key) => format!("Remove {}", entry_name(&field, key)),
        EditOp::MoveEntry(from, to) => format!("Rename {} to {to}", entry_name(&field, from)),
        _ => kind.label(&field),
    }
}

/// The entry `key` of the map `field` names, in the undo history: "Colors.Hair", or "Colors
/// entry" for the empty key.
fn entry_name(field: &str, key: &str) -> String {
    match key.is_empty() {
        true => format!("{field} entry"),
        false => format!("{field}.{key}"),
    }
}

impl UndoAction for PropertyAction {
    fn apply(self: Box<Self>, world: &mut World) -> Box<dyn UndoAction> {
        match self.op.apply_to(self.root.as_ref(), world, &self.path) {
            Ok(op) => Box::new(PropertyAction { op, ..*self }),
            Err(error) => {
                error!("Could not undo or redo {}: {error}", self.label);
                self
            }
        }
    }

    fn label(&self) -> Cow<'static, str> {
        self.label.clone().into()
    }

    /// The edits of one drag, writing the same field, undo as one.
    fn coalesces_into(&self, earlier: &dyn UndoAction) -> bool {
        (earlier as &dyn Any)
            .downcast_ref::<PropertyAction>()
            .is_some_and(|earlier| {
                matches!(self.kind, EditKind::Set | EditKind::Add | EditKind::Remove)
                    && earlier.gesture == self.gesture
                    && earlier.kind == self.kind
                    && earlier.path == self.path
                    && earlier.root.key() == self.root.key()
            })
    }
}

/// The keys that commit a text input's text, by themselves or by moving focus, or toggle a
/// checkbox.
const COMMIT_KEYS: [KeyCode; 4] = [
    KeyCode::Enter,
    KeyCode::NumpadEnter,
    KeyCode::Tab,
    KeyCode::Space,
];

/// Counts presses into [`EditGesture`].
pub fn count_edit_gestures(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut gesture: ResMut<EditGesture>,
) {
    if buttons.just_pressed(MouseButton::Left) || keys.any_just_pressed(COMMIT_KEYS) {
        gesture.0 = gesture.0.wrapping_add(1);
    }
}

/// Makes the frame's edits, each recorded in the undo history in the current mode.
pub fn apply_property_edits(world: &mut World) {
    let edits = std::mem::take(&mut world.resource_mut::<PropertyEdits>().0);
    if edits.is_empty() {
        return;
    }
    let gesture = world.resource::<EditGesture>().0;
    let mode = world.resource::<EditorModeSettings>().editor_mode;
    for PropertyEdit {
        root,
        path,
        kind,
        op,
    } in edits
    {
        let label = edit_label(root.as_ref(), &path, kind, &op);
        match op.apply_to(root.as_ref(), world, &path) {
            Ok(undo) => world.resource_mut::<UndoStack>().push(
                mode,
                PropertyAction {
                    root,
                    path,
                    kind,
                    op: undo,
                    gesture,
                    label,
                },
            ),
            Err(error) => error!("{label} failed: {error}"),
        }
    }
}

/// Copies the value of each of [`InspectedRoots`] into [`InspectedValues`], with its keys.
pub fn read_inspected_values(world: &mut World) {
    let registry = world.resource::<AppTypeRegistry>().clone();
    let registry = registry.read();
    let values: Vec<_> = world
        .resource::<InspectedRoots>()
        .roots
        .iter()
        .filter_map(|root| {
            let value = root.read(world)?;
            let mut held = Vec::new();
            let keys = map_keys(world, &registry, root.as_ref(), value.as_ref(), &mut held);
            Some(InspectedValue {
                root: root.clone(),
                value,
                keys,
                held,
            })
        })
        .collect();
    world.resource_mut::<InspectedValues>().values = values;
}

/// The keys `value`, `root`'s value, may hold, if its type has [`PropertyMapKeys`] and `root`
/// belongs to an exemplar; `held` gets what they come from.
fn map_keys(
    world: &World,
    registry: &TypeRegistry,
    root: &dyn PropertyRoot,
    value: &dyn PartialReflect,
    held: &mut Vec<UntypedHandle>,
) -> Option<Vec<String>> {
    let value = value.try_as_reflect()?;
    let keys = registry
        .get_type_data::<ReflectPropertyMapKeys>(value.reflect_type_info().type_id())?
        .get(value)?;
    let root: &dyn Reflect = root;
    let exemplar = registry
        .get_type_data::<ReflectExemplarPart>(Any::type_id(root))?
        .get(root)?
        .exemplar_id(world)?;
    keys.property_map_keys(world, exemplar, held)
}

/// The name of the aspect `key` names: a native aspect's key itself, a scripted one's without its
/// module's path, as `Container` for `scripts::container::Container`.
pub fn aspect_name(key: &str) -> &str {
    key.rsplit_once("::").map_or(key, |(_, name)| name)
}

/// What an aspect's pane is, as the panel draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum PaneRole {
    /// One of the root's own aspects, which × takes out: where it `overrides` an inherited
    /// aspect, that one shows again.
    Own { overrides: bool },
    /// Inherited along the root's exemplar chain, shown but not edited, until overridden.
    Inherited,
    /// Required by one of the root's aspects, and missing from its resolved aspects: + adds it at
    /// its defaults, at `index` in the root's own aspects. On an instance, `blocked` says why it
    /// cannot attach at its defaults, which keeps the aspect requiring it from attaching (D121).
    Missing {
        index: usize,
        blocked: Option<String>,
    },
}

/// A root that is the pane of one aspect, of a root that holds aspects.
#[reflect_trait]
pub trait AspectPane {
    /// The aspect's key.
    fn aspect_key(&self) -> &str;

    /// What the pane is.
    fn role(&self) -> PaneRole;
}

/// The key of the aspect whose pane `root` is, and what the pane is; `None` for another root.
pub fn pane_role(registry: &TypeRegistry, root: &dyn PropertyRoot) -> Option<(String, PaneRole)> {
    let root: &dyn Reflect = root;
    let pane = registry
        .get_type_data::<ReflectAspectPane>(Any::type_id(root))?
        .get(root)?;
    Some((pane.aspect_key().to_string(), pane.role()))
}

/// A copy of the aspect `key` of the exemplar at `exemplar`, its own.
fn read_exemplar_aspect(
    world: &World,
    exemplar: &AssetPath,
    key: &str,
) -> Option<Box<dyn PartialReflect>> {
    let exemplar = world
        .resource::<Assets<Exemplar>>()
        .get(exemplar_id(world, exemplar)?)?;
    let aspect = exemplar
        .0
        .aspects
        .iter()
        .find(|aspect| aspect.key() == key)?;
    Some(aspect.clone_boxed().into_partial_reflect())
}

/// An aspect of an exemplar, its own, named by the exemplar's asset path and the aspect's key.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(ExemplarPart, AspectPane)]
pub struct ExemplarAspect {
    pub exemplar: AssetPath<'static>,
    pub aspect: String,
    /// Whether an exemplar it extends has the aspect too.
    pub overrides: bool,
}

impl AspectPane for ExemplarAspect {
    fn aspect_key(&self) -> &str {
        &self.aspect
    }

    fn role(&self) -> PaneRole {
        PaneRole::Own {
            overrides: self.overrides,
        }
    }
}

impl PropertyRoot for ExemplarAspect {
    /// The aspect's name: a scripted aspect's key without its module's path, so that an author
    /// need not know which kind an aspect is (D107).
    fn caption(&self) -> String {
        aspect_name(&self.aspect).to_string()
    }

    fn key(&self) -> String {
        format!("{} {}", self.exemplar, self.aspect)
    }

    fn read(&self, world: &World) -> Option<Box<dyn PartialReflect>> {
        read_exemplar_aspect(world, &self.exemplar, &self.aspect)
    }

    fn modify(
        &self,
        world: &mut World,
        change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
    ) -> Result<(), BevyError> {
        let id = self
            .exemplar_id(world)
            .ok_or_else(|| format!("{} is not loaded", self.exemplar))?;
        let catalog = world
            .resource::<AssetServer>()
            .get_path_id(self.exemplar.without_label())
            .ok_or_else(|| format!("{} has no catalog", self.exemplar))?;
        world.resource_scope(|_, mut exemplars: Mut<Assets<Exemplar>>| {
            Exemplar::edit(&mut exemplars, id, |data| {
                let aspect = data
                    .aspects
                    .iter_mut()
                    .find(|aspect| aspect.key() == self.aspect)
                    .ok_or_else(|| format!("{} has no {}", self.exemplar, self.aspect))?;
                change(aspect_mut(aspect).as_partial_reflect_mut())
            })
        })?;
        world.resource_mut::<UnsavedAssets>().mark(catalog);
        Ok(())
    }
}

impl ExemplarPart for ExemplarAspect {
    fn exemplar_id(&self, world: &World) -> Option<AssetId<Exemplar>> {
        exemplar_id(world, &self.exemplar)
    }
}

fn exemplar_id(world: &World, exemplar: &AssetPath) -> Option<AssetId<Exemplar>> {
    world
        .resource::<AssetServer>()
        .get_path_id(exemplar)?
        .try_typed::<Exemplar>()
        .ok()
}

/// An aspect a root inherits, from `from`, the nearest exemplar along its chain that has it. It is
/// shown and never edited: overriding copies it into the root's own aspects.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(ExemplarPart, AspectPane)]
pub struct InheritedAspect {
    pub from: AssetPath<'static>,
    pub aspect: String,
}

impl PropertyRoot for InheritedAspect {
    fn caption(&self) -> String {
        aspect_name(&self.aspect).to_string()
    }

    /// Apart from the key of the exemplar's own aspect, so overriding or reverting it gives the
    /// pane anew.
    fn key(&self) -> String {
        format!("{} {} inherited", self.from, self.aspect)
    }

    fn read(&self, world: &World) -> Option<Box<dyn PartialReflect>> {
        read_exemplar_aspect(world, &self.from, &self.aspect)
    }

    fn modify(
        &self,
        _world: &mut World,
        _change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
    ) -> Result<(), BevyError> {
        Err(format!("{} is inherited from {}", self.aspect, self.from).into())
    }
}

impl ExemplarPart for InheritedAspect {
    fn exemplar_id(&self, world: &World) -> Option<AssetId<Exemplar>> {
        exemplar_id(world, &self.from)
    }
}

impl AspectPane for InheritedAspect {
    fn aspect_key(&self) -> &str {
        &self.aspect
    }

    fn role(&self) -> PaneRole {
        PaneRole::Inherited
    }
}

/// The modules' declarations an aspect requiring another finds it in, by key
/// ([`Aspect::required_decls`]).
#[derive(Clone, Default)]
pub struct RequiredDecls(pub Vec<Arc<AspectDecl>>);

/// An aspect one of a root's aspects requires and its resolved aspects lack (D121). Its pane is a
/// header alone; its value, the aspect at its defaults, gives the pane's icon, and is what + adds.
#[derive(Clone, Reflect)]
#[reflect(AspectPane)]
pub struct MissingAspect {
    /// The key of the root that lacks it.
    pub holder: String,
    pub aspect: String,
    /// Where + puts it in the root's own aspects.
    pub index: usize,
    /// On an instance, why it cannot attach at its defaults.
    pub blocked: Option<String>,
    #[reflect(ignore)]
    pub decls: RequiredDecls,
}

impl PropertyRoot for MissingAspect {
    fn caption(&self) -> String {
        aspect_name(&self.aspect).to_string()
    }

    fn key(&self) -> String {
        format!("{} {} missing", self.holder, self.aspect)
    }

    fn read(&self, world: &World) -> Option<Box<dyn PartialReflect>> {
        let registry = world.resource::<AppTypeRegistry>().read();
        let aspect = new_aspect(&registry, self.decls.0.iter(), &self.aspect).ok()?;
        Some(aspect.clone_boxed().into_partial_reflect())
    }

    fn modify(
        &self,
        _world: &mut World,
        _change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
    ) -> Result<(), BevyError> {
        Err(format!("{} is missing", self.aspect).into())
    }
}

impl AspectPane for MissingAspect {
    fn aspect_key(&self) -> &str {
        &self.aspect
    }

    fn role(&self) -> PaneRole {
        PaneRole::Missing {
            index: self.index,
            blocked: self.blocked.clone(),
        }
    }
}

/// `value`, an aspect's copy as the panel shows it, as an aspect to add to a root.
pub fn as_aspect(registry: &TypeRegistry, value: &dyn PartialReflect) -> Option<Arc<dyn Aspect>> {
    // A scripted aspect is one type, never registered as an aspect.
    if let Some(aspect) = value.try_downcast_ref::<ScriptedAspect>() {
        return Some(Arc::from(aspect.clone_boxed()));
    }
    let value = value.try_as_reflect()?;
    let aspect = registry
        .get_type_data::<ReflectAspect>(value.reflect_type_info().type_id())?
        .get(value)?;
    Some(Arc::from(aspect.clone_boxed()))
}

#[cfg(test)]
mod tests {
    use bevy::{
        ecs::system::RunSystemOnce,
        platform::collections::HashMap,
        reflect::{ReflectRef, TypeRegistry},
    };

    use super::*;
    use crate::properties::option_value;

    #[derive(Reflect, Clone, Default, Debug, PartialEq)]
    struct Size {
        width: f32,
        height: f32,
        depth: Option<f32>,
        parts: Vec<f32>,
        marks: HashMap<String, f32>,
    }

    #[derive(Resource, Default)]
    struct Held(Size);

    /// `text` as a path.
    fn path(text: &str) -> ParsedPath {
        ParsedPath::parse(text).unwrap()
    }

    /// The [`Size`] in [`Held`].
    #[derive(Reflect)]
    struct HeldRoot;

    impl PropertyRoot for HeldRoot {
        fn caption(&self) -> String {
            "Size".into()
        }

        fn key(&self) -> String {
            "held".into()
        }

        fn read(&self, world: &World) -> Option<Box<dyn PartialReflect>> {
            Some(Box::new(world.resource::<Held>().0.clone()))
        }

        fn modify(
            &self,
            world: &mut World,
            change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
        ) -> Result<(), BevyError> {
            change(&mut world.resource_mut::<Held>().0)
        }
    }

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<Held>();
        world.init_resource::<PropertyEdits>();
        world.init_resource::<EditGesture>();
        world.init_resource::<UndoStack>();
        world.init_resource::<EditorModeSettings>();
        world
    }

    /// Asks for `width` and applies it, in gesture `gesture`.
    fn edit_width(world: &mut World, gesture: u32, width: f32) {
        world.resource_mut::<EditGesture>().0 = gesture;
        let root: Arc<dyn PropertyRoot> = Arc::new(HeldRoot);
        world
            .resource_mut::<PropertyEdits>()
            .set(&root, path(".width"), width);
        apply_property_edits(world);
    }

    fn width(world: &World) -> f32 {
        world.resource::<Held>().0.width
    }

    fn undo(world: &mut World) {
        world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.undo(world));
    }

    fn redo(world: &mut World) {
        world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.redo(world));
    }

    #[test]
    fn an_edit_is_made_and_undone() {
        let mut world = world();
        edit_width(&mut world, 1, 2.);
        assert_eq!(width(&world), 2.);
        undo(&mut world);
        assert_eq!(width(&world), 0.);
        redo(&mut world);
        assert_eq!(width(&world), 2.);
    }

    #[test]
    fn a_drag_undoes_to_before_it_began() {
        let mut world = world();
        edit_width(&mut world, 1, 1.);
        edit_width(&mut world, 2, 2.);
        edit_width(&mut world, 2, 3.);
        edit_width(&mut world, 2, 4.);
        undo(&mut world);
        assert_eq!(width(&world), 1.);
        undo(&mut world);
        assert_eq!(width(&world), 0.);
    }

    /// Two values typed in one field, each committed by a key, undo apart.
    #[test]
    fn a_key_that_commits_starts_a_gesture() {
        let mut world = world();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<ButtonInput<KeyCode>>();
        for (key, value) in [(KeyCode::Enter, 1.), (KeyCode::Tab, 2.)] {
            let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            world.run_system_once(count_edit_gestures).unwrap();
            let gesture = world.resource::<EditGesture>().0;
            edit_width(&mut world, gesture, value);
        }
        undo(&mut world);
        assert_eq!(width(&world), 1.);
    }

    #[test]
    fn edits_of_other_fields_do_not_coalesce() {
        let mut world = world();
        edit_width(&mut world, 1, 2.);
        let root: Arc<dyn PropertyRoot> = Arc::new(HeldRoot);
        world
            .resource_mut::<PropertyEdits>()
            .set(&root, path(".height"), 5.0f32);
        apply_property_edits(&mut world);
        undo(&mut world);
        assert_eq!(
            world.resource::<Held>().0,
            Size {
                width: 2.,
                height: 0.,
                depth: None,
                parts: Vec::new(),
                marks: HashMap::default(),
            }
        );
    }

    /// Asks for `depth` to be added or removed, with the value the panel would build, and
    /// applies it.
    fn add_or_remove_depth(world: &mut World, gesture: u32, kind: EditKind) {
        world.resource_mut::<EditGesture>().0 = gesture;
        let mut registry = TypeRegistry::default();
        registry.register::<Size>();
        let info = <Option<f32> as bevy::reflect::Typed>::type_info();
        let value = option_value(&registry, info, kind == EditKind::Add).unwrap();
        let root: Arc<dyn PropertyRoot> = Arc::new(HeldRoot);
        world
            .resource_mut::<PropertyEdits>()
            .push(&root, path(".depth"), kind, Some(value));
        apply_property_edits(world);
    }

    fn depth(world: &World) -> Option<f32> {
        world.resource::<Held>().0.depth
    }

    #[test]
    fn an_optional_field_is_added_and_removed() {
        let mut world = world();
        add_or_remove_depth(&mut world, 1, EditKind::Add);
        assert_eq!(depth(&world), Some(0.));
        add_or_remove_depth(&mut world, 2, EditKind::Remove);
        assert_eq!(depth(&world), None);
        undo(&mut world);
        assert_eq!(depth(&world), Some(0.));
        undo(&mut world);
        assert_eq!(depth(&world), None);
        redo(&mut world);
        assert_eq!(depth(&world), Some(0.));
    }

    /// Asks for a list edit of `parts`, and applies it.
    fn edit_parts(world: &mut World, kind: EditKind, value: Option<f32>) {
        let root: Arc<dyn PropertyRoot> = Arc::new(HeldRoot);
        let value = value.map(|value| Box::new(value) as Box<dyn PartialReflect>);
        world
            .resource_mut::<PropertyEdits>()
            .push(&root, path(".parts"), kind, value);
        apply_property_edits(world);
    }

    fn parts(world: &World) -> Vec<f32> {
        world.resource::<Held>().0.parts.clone()
    }

    #[test]
    fn list_items_are_added_and_removed() {
        let mut world = world();
        world.resource_mut::<Held>().0.parts = vec![1., 2.];
        edit_parts(&mut world, EditKind::AddItem(2), Some(3.));
        assert_eq!(parts(&world), [1., 2., 3.]);
        edit_parts(&mut world, EditKind::RemoveItem(0), None);
        assert_eq!(parts(&world), [2., 3.]);
        undo(&mut world);
        assert_eq!(parts(&world), [1., 2., 3.]);
        undo(&mut world);
        assert_eq!(parts(&world), [1., 2.]);
        redo(&mut world);
        redo(&mut world);
        assert_eq!(parts(&world), [2., 3.]);
    }

    fn marks(world: &World) -> Vec<(String, f32)> {
        let mut marks: Vec<_> = world
            .resource::<Held>()
            .0
            .marks
            .clone()
            .into_iter()
            .collect();
        marks.sort_by(|a, b| a.0.cmp(&b.0));
        marks
    }

    fn mark(key: &str, value: f32) -> (String, f32) {
        (key.to_string(), value)
    }

    /// Asks for the map edit `edit` makes of `marks`, and applies it.
    fn edit_marks(
        world: &mut World,
        edit: impl FnOnce(&mut PropertyEdits, &Arc<dyn PropertyRoot>),
    ) {
        let root: Arc<dyn PropertyRoot> = Arc::new(HeldRoot);
        edit(&mut world.resource_mut::<PropertyEdits>(), &root);
        apply_property_edits(world);
    }

    #[test]
    fn map_entries_are_added_renamed_set_and_removed() {
        let mut world = world();
        world
            .resource_mut::<Held>()
            .0
            .marks
            .insert("door".into(), 1.);
        let at = || path(".marks");
        edit_marks(&mut world, |edits, root| {
            edits.add_entry(root, at(), String::new(), Box::new(0.0f32))
        });
        assert_eq!(marks(&world), [mark("", 0.), mark("door", 1.)]);
        assert_eq!(last_label(&world), "Add Size.marks entry");
        edit_marks(&mut world, |edits, root| {
            edits.rename_key(root, at(), String::new(), "seat".into())
        });
        assert_eq!(marks(&world), [mark("door", 1.), mark("seat", 0.)]);
        assert_eq!(last_label(&world), "Rename Size.marks entry to seat");
        edit_marks(&mut world, |edits, root| {
            edits.set(root, at().with_key("seat"), 2.0f32)
        });
        assert_eq!(last_label(&world), "Set Size.marks.seat");
        edit_marks(&mut world, |edits, root| {
            edits.remove_entry(root, at(), "door".into())
        });
        assert_eq!(marks(&world), [mark("seat", 2.)]);
        assert_eq!(last_label(&world), "Remove Size.marks.door");

        undo(&mut world);
        assert_eq!(marks(&world), [mark("door", 1.), mark("seat", 2.)]);
        undo(&mut world);
        undo(&mut world);
        assert_eq!(marks(&world), [mark("", 0.), mark("door", 1.)]);
        undo(&mut world);
        assert_eq!(marks(&world), [mark("door", 1.)]);
        redo(&mut world);
        redo(&mut world);
        assert_eq!(marks(&world), [mark("door", 1.), mark("seat", 0.)]);
    }

    #[test]
    fn a_key_the_map_holds_is_not_added_or_renamed_to() {
        let mut world = world();
        world
            .resource_mut::<Held>()
            .0
            .marks
            .insert("door".into(), 1.);
        world
            .resource_mut::<Held>()
            .0
            .marks
            .insert("seat".into(), 2.);
        edit_marks(&mut world, |edits, root| {
            edits.add_entry(root, path(".marks"), "door".into(), Box::new(0.0f32))
        });
        edit_marks(&mut world, |edits, root| {
            edits.rename_key(root, path(".marks"), "door".into(), "seat".into())
        });
        assert_eq!(marks(&world), [mark("door", 1.), mark("seat", 2.)]);
        assert!(world.resource::<UndoStack>().latest_label().is_none());
    }

    #[test]
    fn a_failed_edit_is_not_in_the_history() {
        let mut world = world();
        edit_width(&mut world, 1, 2.);
        edit_parts(&mut world, EditKind::RemoveItem(0), None);
        assert!(parts(&world).is_empty());
        undo(&mut world);
        assert_eq!(width(&world), 0.);
    }

    #[derive(Reflect, Clone, Debug, PartialEq)]
    enum Shape {
        Box { half_extents: Vec3 },
        Ramp { half_extents: Vec3, facing: f32 },
        Sphere { radius: f32 },
        Ball(f32),
    }

    /// `shape` as its variant `name`, as the panel would build it.
    fn switched(shape: Shape, name: &str) -> Shape {
        let mut registry = TypeRegistry::default();
        registry.register::<Shape>();
        registry.register::<Vec3>();
        registry.register::<f32>();
        let ReflectRef::Enum(current) = shape.reflect_ref() else {
            unreachable!()
        };
        let value = crate::properties::variant_value(&registry, current, name).unwrap();
        Shape::from_reflect(value.as_ref()).unwrap()
    }

    #[test]
    fn a_new_variant_keeps_the_fields_it_shares() {
        let half_extents = Vec3::new(1., 2., 3.);
        assert_eq!(
            switched(Shape::Box { half_extents }, "Ramp"),
            Shape::Ramp {
                half_extents,
                facing: 0.
            }
        );
        assert_eq!(
            switched(Shape::Box { half_extents }, "Sphere"),
            Shape::Sphere { radius: 0. }
        );
        assert_eq!(
            switched(Shape::Ball(2.), "Sphere"),
            Shape::Sphere { radius: 0. }
        );
        assert_eq!(
            switched(Shape::Sphere { radius: 2. }, "Ball"),
            Shape::Ball(0.)
        );
    }

    #[test]
    fn the_label_names_the_field() {
        let label = |text: &str, kind| {
            let op = EditOp::Write(Box::new(0.0f32));
            edit_label(&HeldRoot, &path(text), kind, &op)
        };
        assert_eq!(label(".width", EditKind::Set), "Set Size.width");
        assert_eq!(label(".0.radius.0", EditKind::Set), "Set Size.radius");
        assert_eq!(label(".depth", EditKind::Add), "Add Size.depth");
        assert_eq!(label(".0", EditKind::RemoveItem(1)), "Remove Size item 2");
        assert_eq!(label(".0[1].shape", EditKind::Set), "Set Size.shape");
    }

    #[test]
    fn an_added_entry_is_named_by_its_key() {
        let label = |key: &str| {
            let op = EditOp::InsertEntry(key.to_string(), Box::new(0.0f32));
            edit_label(&HeldRoot, &path(".marks"), EditKind::AddEntry, &op)
        };
        assert_eq!(label("Hair"), "Add Size.marks.Hair");
        assert_eq!(label(""), "Add Size.marks entry");
    }

    #[derive(Component, Reflect, Clone, Default, Debug, PartialEq)]
    struct Wings(f32);

    #[derive(Component, Reflect, Clone, Default, Debug, PartialEq)]
    struct Horns;

    #[derive(Component, Reflect, Clone, Default, Debug, PartialEq)]
    struct Tail;

    macro_rules! test_aspect {
        ($type:ident) => {
            impl panoply_exemplar::NativeAspect for $type {
                type Config = Self;

                fn config(&self) -> Self {
                    self.clone()
                }

                fn can_attach(&self, _kind: panoply_exemplar::InstanceKind) -> bool {
                    true
                }
            }
        };
    }

    test_aspect!(Wings);
    test_aspect!(Horns);
    test_aspect!(Tail);

    #[derive(Resource, Default)]
    struct HeldAspects(Vec<Arc<dyn Aspect>>);

    /// The aspects in [`HeldAspects`], as an exemplar named Marcus.
    #[derive(Reflect)]
    #[reflect(AspectHolder)]
    struct AspectsRoot;

    impl PropertyRoot for AspectsRoot {
        fn caption(&self) -> String {
            "Marcus".into()
        }

        fn key(&self) -> String {
            "aspects".into()
        }

        fn read(&self, _world: &World) -> Option<Box<dyn PartialReflect>> {
            None
        }

        fn modify(
            &self,
            _world: &mut World,
            _change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
        ) -> Result<(), BevyError> {
            Err("no fields".into())
        }
    }

    impl AspectHolder for AspectsRoot {
        fn modify_aspects(
            &self,
            world: &mut World,
            change: &mut dyn FnMut(&mut Vec<Arc<dyn Aspect>>) -> Result<(), BevyError>,
        ) -> Result<(), BevyError> {
            change(&mut world.resource_mut::<HeldAspects>().0)
        }
    }

    /// A world holding Wings, Horns and Tail, in that order, with the roots registered.
    fn aspects_world() -> World {
        let mut world = world();
        world.insert_resource(HeldAspects(vec![
            Arc::new(Wings(2.)),
            Arc::new(Horns),
            Arc::new(Tail),
        ]));
        world.init_resource::<AppTypeRegistry>();
        {
            let registry = world.resource::<AppTypeRegistry>();
            let mut registry = registry.write();
            registry.register::<AspectsRoot>();
            registry.register::<HeldRoot>();
        }
        world
    }

    fn held_aspects(world: &World) -> Vec<String> {
        world
            .resource::<HeldAspects>()
            .0
            .iter()
            .map(|aspect| aspect.key().to_string())
            .collect()
    }

    fn change_aspects(
        world: &mut World,
        root: impl PropertyRoot,
        add: Vec<Arc<dyn Aspect>>,
        remove: &[&str],
    ) {
        let root: Arc<dyn PropertyRoot> = Arc::new(root);
        let remove = remove.iter().map(|name| name.to_string()).collect();
        world
            .resource_mut::<PropertyEdits>()
            .change_aspects(&root, add, remove);
        apply_property_edits(world);
    }

    fn last_label(world: &World) -> String {
        world.resource::<UndoStack>().latest_label().unwrap()
    }

    #[test]
    fn aspects_are_added_and_removed_and_undo_in_place() {
        let mut world = aspects_world();
        change_aspects(&mut world, AspectsRoot, Vec::new(), &["Horns"]);
        assert_eq!(held_aspects(&world), ["Wings", "Tail"]);
        assert_eq!(last_label(&world), "Remove Marcus.Horns");
        undo(&mut world);
        assert_eq!(held_aspects(&world), ["Wings", "Horns", "Tail"]);
        assert_eq!(world.resource::<HeldAspects>().0[0].key(), "Wings");
        redo(&mut world);
        assert_eq!(held_aspects(&world), ["Wings", "Tail"]);

        // Several at once, one undo entry; an added aspect goes last.
        change_aspects(
            &mut world,
            AspectsRoot,
            vec![Arc::new(Horns)],
            &["Wings", "Tail"],
        );
        assert_eq!(held_aspects(&world), ["Horns"]);
        assert_eq!(last_label(&world), "Change Marcus.aspects");
        undo(&mut world);
        assert_eq!(held_aspects(&world), ["Wings", "Tail"]);
        undo(&mut world);
        assert_eq!(held_aspects(&world), ["Wings", "Horns", "Tail"]);
    }

    #[test]
    fn an_aspect_already_held_is_not_added_again() {
        let mut world = aspects_world();
        change_aspects(&mut world, AspectsRoot, vec![Arc::new(Tail)], &[]);
        assert_eq!(held_aspects(&world), ["Wings", "Horns", "Tail"]);
        assert!(world.resource::<UndoStack>().latest_label().is_none());
    }

    #[derive(Resource)]
    struct HeldScripted(ScriptedAspect);

    /// The scripted aspect in [`HeldScripted`].
    #[derive(Reflect)]
    struct ScriptedRoot;

    impl PropertyRoot for ScriptedRoot {
        fn caption(&self) -> String {
            "Lever".into()
        }

        fn key(&self) -> String {
            "scripted".into()
        }

        fn read(&self, world: &World) -> Option<Box<dyn PartialReflect>> {
            Some(Box::new(world.resource::<HeldScripted>().0.clone()))
        }

        fn modify(
            &self,
            world: &mut World,
            change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
        ) -> Result<(), BevyError> {
            change(&mut world.resource_mut::<HeldScripted>().0)
        }
    }

    /// A world holding `Lever`, a scripted aspect with a config field and a state field.
    fn scripted_world() -> World {
        let module = futures_lite::future::block_on(panoply_saga::compile_module(
            "scripts/lever.saga",
            "aspect Lever for Wall { reach: f32 = 1, state pulled: bool }",
            &panoply_saga::HostState::new(),
            &mut panoply_saga::NoImports,
        ))
        .unwrap();
        let aspect = ScriptedAspect::new(&module.aspects()[0], &TypeRegistry::new()).unwrap();
        let mut world = world();
        world.insert_resource(HeldScripted(aspect));
        world
    }

    fn lever(world: &World) -> serde_json::Value {
        let aspect = &world.resource::<HeldScripted>().0;
        aspect.to_json(&TypeRegistry::new()).unwrap()
    }

    #[test]
    fn a_scripted_field_is_edited_through_its_declaration() {
        let mut world = scripted_world();
        let root: Arc<dyn PropertyRoot> = Arc::new(ScriptedRoot);
        world
            .resource_mut::<PropertyEdits>()
            .set(&root, path(".reach"), 2.5f32);
        world
            .resource_mut::<PropertyEdits>()
            .set(&root, path(".pulled"), true);
        apply_property_edits(&mut world);
        assert_eq!(
            lever(&world),
            serde_json::json!({ "reach": 2.5, "pulled": true })
        );
        assert_eq!(last_label(&world), "Set Lever.pulled");
        undo(&mut world);
        undo(&mut world);
        assert_eq!(
            lever(&world),
            serde_json::json!({ "reach": 1.0, "pulled": false })
        );
        redo(&mut world);
        assert_eq!(
            lever(&world),
            serde_json::json!({ "reach": 2.5, "pulled": false })
        );

        // A field the declaration lacks, or one of the wrong type, is refused.
        world
            .resource_mut::<PropertyEdits>()
            .set(&root, path(".lever"), 1.0f32);
        world
            .resource_mut::<PropertyEdits>()
            .set(&root, path(".reach"), true);
        apply_property_edits(&mut world);
        assert_eq!(last_label(&world), "Set Lever.reach");
        assert_eq!(
            lever(&world),
            serde_json::json!({ "reach": 2.5, "pulled": false })
        );
    }

    #[test]
    fn a_scripted_aspect_is_named_without_its_module() {
        let root = ExemplarAspect {
            exemplar: "exemplars/walls.exem.json#Switch".into(),
            aspect: "scripts::toggle_switch::ToggleSwitch".into(),
            overrides: false,
        };
        assert_eq!(root.caption(), "ToggleSwitch");
        assert_eq!(aspect_name("Wings"), "Wings");
    }

    /// An override and a revert are aspects edits named for what they do, and undo as any other;
    /// an aspect added at an index goes there.
    #[test]
    fn overrides_reverts_and_adds_at_an_index() {
        let mut world = aspects_world();
        world.resource_mut::<HeldAspects>().0.remove(0);
        let root: Arc<dyn PropertyRoot> = Arc::new(AspectsRoot);
        let push =
            |world: &mut World, kind, add: Vec<(usize, Arc<dyn Aspect>)>, remove: &[&str]| {
                let remove = remove.iter().map(|name| name.to_string()).collect();
                world
                    .resource_mut::<PropertyEdits>()
                    .push_aspects(&root, kind, add, remove);
                apply_property_edits(world);
            };
        push(
            &mut world,
            EditKind::Override,
            vec![(usize::MAX, Arc::new(Wings(1.)))],
            &[],
        );
        assert_eq!(held_aspects(&world), ["Horns", "Tail", "Wings"]);
        assert_eq!(last_label(&world), "Override Marcus.Wings");
        push(&mut world, EditKind::Revert, Vec::new(), &["Wings"]);
        assert_eq!(held_aspects(&world), ["Horns", "Tail"]);
        assert_eq!(last_label(&world), "Revert Marcus.Wings");
        undo(&mut world);
        assert_eq!(held_aspects(&world), ["Horns", "Tail", "Wings"]);

        push(
            &mut world,
            EditKind::Aspects,
            vec![(1, Arc::new(Wings(1.)))],
            &["Wings"],
        );
        assert_eq!(held_aspects(&world), ["Horns", "Wings", "Tail"]);
    }

    /// An inherited aspect's pane is not edited: an edit of it is refused, and not in the history.
    #[test]
    fn an_inherited_aspect_refuses_an_edit() {
        let mut world = aspects_world();
        let root: Arc<dyn PropertyRoot> = Arc::new(InheritedAspect {
            from: AssetPath::from("exemplars/characters.exem.json#Marcus"),
            aspect: "Wings".into(),
        });
        world
            .resource_mut::<PropertyEdits>()
            .set(&root, path(".0"), 3.0f32);
        apply_property_edits(&mut world);
        assert!(world.resource::<UndoStack>().latest_label().is_none());
    }

    #[test]
    fn a_root_without_aspects_refuses_an_aspects_edit() {
        let mut world = aspects_world();
        change_aspects(&mut world, HeldRoot, Vec::new(), &["Horns"]);
        assert_eq!(held_aspects(&world), ["Wings", "Horns", "Tail"]);
        assert!(world.resource::<UndoStack>().latest_label().is_none());
    }
}
