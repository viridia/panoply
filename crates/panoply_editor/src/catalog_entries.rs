//! Catalog entries (D90) in the editor: in scenery mode, the entries of the kind a tool places,
//! listed as its exemplars are; in catalogs mode, the entries of the kind chosen there
//! (`catalogs_panel`). The chosen entry's fields show in the property editor, and a field naming an
//! entry, an [`EntryRef`], is chosen from its kind's entries. A kind is added with
//! [`EditCatalogEntryAppExt::edit_catalog_entry`]; nothing else here names a kind. Catalogs mode
//! also lists the exemplars of a kind no editor mode places, added with
//! [`EditCatalogEntryAppExt::edit_exemplar_kind`], which `exemplar_list` lists and
//! `scenery_properties` inspects.

use std::{any::TypeId, marker::PhantomData, sync::Arc};

use bevy::{
    annotations::DisplayName,
    asset::AssetPath,
    platform::collections::HashMap,
    prelude::*,
    reflect::{CreateTypeData, TypeInfo},
    settings::{ReflectSettingsGroup, SaveSettingsDeferred, SettingsGroup},
};
use panoply_actors::{ActorStatus, ClipSounds, CombatRules, CombatSkill};
use panoply_exemplar::{CatalogEntry, EntryCatalog, EntryRef, InstanceKind};
use panoply_items::ItemCategory;
use panoply_particles::ParticleEffect;
use panoply_scenery::{FloorSurface, TerrainEffect};

use crate::{
    chooser::{chooser_dialog, Chooser, ItemChosen},
    exemplar_list::{placed_entry, CatalogFolders, SceneryChoices, ToolChooser, ERASE},
    mode_selector::{EditorMode, EditorModeSettings, SceneryTool},
    properties::edit::{apply_property_edits, read_inspected_values, InspectedRoots, PropertyRoot},
    shell::SAVE_DELAY,
    unsaved::{RegisterSaveable, UnsavedAssets},
};

/// The kinds of catalog entry the editor edits.
pub struct CatalogEntriesPlugin;

impl Plugin for CatalogEntriesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, save_entry_choice)
            .edit_catalog_entry::<ClipSounds>()
            .edit_catalog_entry::<CombatRules>()
            .edit_catalog_entry::<FloorSurface>()
            .edit_exemplar_kind(InstanceKind::Item)
            .edit_catalog_entry::<ItemCategory>()
            .edit_catalog_entry::<ParticleEffect>()
            .edit_catalog_entry::<CombatSkill>()
            .edit_catalog_entry::<ActorStatus>()
            .edit_catalog_entry::<TerrainEffect>();
    }
}

/// Adds a kind of catalog entry, or of exemplar, to the editor.
pub trait EditCatalogEntryAppExt {
    /// Lists `T`'s entries for the tool that places them (`placed_entry`) and in catalogs mode,
    /// shows the chosen one in the property editor, saves its files, and lets a field naming one
    /// choose it from a list.
    fn edit_catalog_entry<T: CatalogEntry>(&mut self) -> &mut Self;

    /// Lists the exemplars of `kind` in catalogs mode, captioned with the kind's name, for a kind
    /// no scenery tool places.
    fn edit_exemplar_kind(&mut self, kind: InstanceKind) -> &mut Self;
}

impl EditCatalogEntryAppExt for App {
    fn edit_catalog_entry<T: CatalogEntry>(&mut self) -> &mut Self {
        self.init_resource::<CatalogKinds>();
        self.world_mut()
            .resource_mut::<CatalogKinds>()
            .0
            .push((CatalogKind::Entries(TypeId::of::<T>()), kind_caption::<T>()));
        self.register_type::<EntryRoot<T>>()
            .register_type::<EntryRef<T>>()
            .register_type_data::<EntryRef<T>, ReflectEntryRef>()
            .register_saveable::<EntryCatalog<T>>()
            .add_systems(Update, list_entries::<T>)
            .add_systems(
                PostUpdate,
                inspect_chosen_entry::<T>
                    .after(apply_property_edits)
                    .before(read_inspected_values),
            )
    }

    fn edit_exemplar_kind(&mut self, kind: InstanceKind) -> &mut Self {
        self.init_resource::<CatalogKinds>();
        self.world_mut()
            .resource_mut::<CatalogKinds>()
            .0
            .push((CatalogKind::Exemplars(kind), kind.name().to_string()));
        self
    }
}

/// What a kind in catalogs mode lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CatalogKind {
    /// The catalog entries of one type.
    Entries(TypeId),
    /// The exemplars of one kind.
    Exemplars(InstanceKind),
}

/// The kinds catalogs mode lists, in the order added, each with its caption: an entry type's
/// `DisplayName`, or an exemplar kind's name.
#[derive(Resource, Default)]
pub(crate) struct CatalogKinds(pub(crate) Vec<(CatalogKind, String)>);

/// What is chosen in catalogs mode, saved between runs: the kind, by its caption, and each kind's
/// entry, by its name in the list.
#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug, Default)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "catalog_choices")]
pub struct CatalogChoices {
    pub kind: Option<String>,
    pub entries: HashMap<String, String>,
}

impl CatalogChoices {
    /// The kind chosen, or the first while none is.
    pub(crate) fn kind<'a>(&self, kinds: &'a CatalogKinds) -> Option<&'a (CatalogKind, String)> {
        kinds
            .0
            .iter()
            .find(|(_, caption)| Some(caption) == self.kind.as_ref())
            .or(kinds.0.first())
    }
}

/// The caption of kind `T`: its `DisplayName`, or its short type path.
fn kind_caption<T: CatalogEntry>() -> String {
    let info = T::type_info();
    let attributes = match info {
        TypeInfo::Struct(info) => Some(info.custom_attributes()),
        TypeInfo::TupleStruct(info) => Some(info.custom_attributes()),
        TypeInfo::Enum(info) => Some(info.custom_attributes()),
        _ => None,
    };
    attributes
        .and_then(|attributes| attributes.get::<DisplayName>())
        .map_or(info.type_path_table().short_path(), |name| name.0)
        .to_string()
}

/// A catalog entry, the property editor's pane, captioned with its kind and label.
#[derive(Reflect)]
pub(crate) struct EntryRoot<T: CatalogEntry> {
    entry: AssetPath<'static>,
    name: String,
    #[reflect(ignore)]
    kind: PhantomData<fn() -> T>,
}

impl<T: CatalogEntry> EntryRoot<T> {
    fn id(&self, server: &AssetServer) -> Option<AssetId<T>> {
        server.get_path_id(&self.entry)?.try_typed::<T>().ok()
    }
}

impl<T: CatalogEntry> PropertyRoot for EntryRoot<T> {
    fn caption(&self) -> String {
        self.name.clone()
    }

    fn kind(&self) -> String {
        kind_caption::<T>()
    }

    fn key(&self) -> String {
        self.entry.to_string()
    }

    fn read(&self, world: &World) -> Option<Box<dyn PartialReflect>> {
        let id = self.id(world.resource::<AssetServer>())?;
        let entry = world.resource::<Assets<T>>().get(id)?;
        Some(Box::new(entry.clone()))
    }

    fn modify(
        &self,
        world: &mut World,
        change: &mut dyn FnMut(&mut dyn PartialReflect) -> Result<(), BevyError>,
    ) -> Result<(), BevyError> {
        let server = world.resource::<AssetServer>().clone();
        let id = self
            .id(&server)
            .ok_or_else(|| format!("{} is not loaded", self.entry))?;
        let catalog = server
            .get_path_id(self.entry.without_label())
            .ok_or_else(|| format!("{} has no catalog", self.entry))?;
        let mut entries = world.resource_mut::<Assets<T>>();
        let mut entry = entries
            .get(id)
            .ok_or_else(|| format!("{} is not loaded", self.entry))?
            .clone();
        change(entry.as_partial_reflect_mut())?;
        // Through `get_mut`, so the change is an `AssetEvent::Modified`, which what is built from
        // the entry is rebuilt on.
        if let Some(mut slot) = entries.get_mut(id) {
            *slot = entry;
        }
        world.resource_mut::<UnsavedAssets>().mark(catalog);
        Ok(())
    }
}

/// The entries of kind `T`, each with its name in the list: its label, or, where two files use
/// the same label, the label and its file's name.
pub(crate) fn named_entries<T: CatalogEntry>(
    server: &AssetServer,
    catalogs: &Assets<EntryCatalog<T>>,
) -> Vec<(String, AssetId<T>)> {
    let suffix = format!(".{}", T::EXTENSION);
    let entries: Vec<(String, String, AssetId<T>)> = catalogs
        .iter()
        .filter_map(|(id, catalog)| {
            let path = server.get_path(id)?;
            let file = path.path().file_name()?.to_string_lossy().into_owned();
            let file = file.strip_suffix(&suffix).unwrap_or(&file).to_string();
            Some(
                catalog
                    .entries()
                    .map(|(label, handle)| (label.to_string(), file.clone(), handle.id()))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect();
    let mut counts = HashMap::<&str, usize>::default();
    for (label, ..) in &entries {
        *counts.entry(label.as_str()).or_default() += 1;
    }
    entries
        .iter()
        .map(|(label, file, id)| match counts[label.as_str()] {
            1 => (label.clone(), *id),
            _ => (format!("{label} ({file})"), *id),
        })
        .collect()
}

/// The entry chosen in the list of `tool`, which places entries of kind `T`: its name, and its
/// `file#Label` path, or `None` for `(erase)`.
pub(crate) fn chosen_entry<T: CatalogEntry>(
    tool: SceneryTool,
    choices: &SceneryChoices,
    server: &AssetServer,
    catalogs: &Assets<EntryCatalog<T>>,
) -> Option<(String, Option<String>)> {
    let name = choices.choice(tool)?;
    if name == ERASE {
        return Some((name, None));
    }
    let (_, id) = named_entries(server, catalogs)
        .into_iter()
        .find(|(found, _)| *found == name)?;
    let path = server.get_path(id)?.to_string();
    Some((name, Some(path)))
}

/// Whether `tool` places entries of kind `T`.
fn places<T: CatalogEntry>(tool: SceneryTool) -> bool {
    placed_entry(tool) == Some(TypeId::of::<T>())
}

/// A chooser in catalogs mode listing the entries, or exemplars, of one kind.
#[derive(Component, Clone)]
pub(crate) struct EntryChooser {
    pub(crate) kind: CatalogKind,
}

impl Default for EntryChooser {
    fn default() -> Self {
        Self {
            kind: CatalogKind::Entries(TypeId::of::<()>()),
        }
    }
}

/// Lists the entries of kind `T` in each [`ToolChooser`] whose tool places them and each
/// [`EntryChooser`] of kind `T`, once the catalog folder has loaded, and again as a file of them
/// reloads.
fn list_entries<T: CatalogEntry>(
    mut events: MessageReader<AssetEvent<EntryCatalog<T>>>,
    added: Query<(), Or<(Added<ToolChooser>, Added<EntryChooser>)>>,
    folders: Res<CatalogFolders>,
    mut was_loaded: Local<bool>,
    server: Res<AssetServer>,
    catalogs: Res<Assets<EntryCatalog<T>>>,
    mut choosers: Query<(&mut Chooser, Option<&ToolChooser>, Option<&EntryChooser>)>,
) {
    let changed = events.read().count() > 0;
    let loaded = folders.entries_loaded(&server);
    let just_loaded = loaded && !*was_loaded;
    *was_loaded = loaded;
    if !loaded || !(just_loaded || changed || !added.is_empty()) {
        return;
    }
    for (mut chooser, tool, kind) in &mut choosers {
        let lists = tool.is_some_and(|list| places::<T>(list.tool))
            || kind.is_some_and(|list| list.kind == CatalogKind::Entries(TypeId::of::<T>()));
        if !lists {
            continue;
        }
        let mut items: Vec<String> = named_entries(&server, &catalogs)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        // Every tool that places entries erases too.
        if tool.is_some() {
            items.insert(0, ERASE.to_string());
        }
        if chooser.items != items {
            chooser.items = items;
        }
    }
}

/// Saves the selection of each [`EntryChooser`] as its kind's choice. A selection the filter hides
/// is cleared in the chooser but kept as the choice.
fn save_entry_choice(
    choosers: Query<(&Chooser, &EntryChooser), Changed<Chooser>>,
    kinds: Res<CatalogKinds>,
    mut choices: ResMut<CatalogChoices>,
    mut commands: Commands,
) {
    for (chooser, list) in &choosers {
        let Some(selected) = &chooser.selected else {
            continue;
        };
        let Some((_, caption)) = kinds.0.iter().find(|(kind, _)| *kind == list.kind) else {
            continue;
        };
        if choices.entries.get(caption) != Some(selected) {
            choices.entries.insert(caption.clone(), selected.clone());
            commands.queue(SaveSettingsDeferred(SAVE_DELAY));
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct ChosenEntryParams<'w> {
    mode: Option<Res<'w, State<EditorMode>>>,
    settings: Res<'w, EditorModeSettings>,
    scenery: Res<'w, SceneryChoices>,
    catalogs: Res<'w, CatalogChoices>,
    kinds: Res<'w, CatalogKinds>,
}

impl ChosenEntryParams<'_> {
    /// The name of the entry of kind `T` chosen in the current list, `Some(None)` if the list is
    /// of kind `T` and nothing is chosen, and `None` if the list is of another kind or there is
    /// none.
    fn chosen<T: CatalogEntry>(&self) -> Option<Option<String>> {
        match self.mode.as_deref().map(State::get) {
            Some(EditorMode::Scenery) if places::<T>(self.settings.scenery_tool) => {
                Some(self.scenery.choice(self.settings.scenery_tool))
            }
            Some(EditorMode::Catalogs) => {
                let (kind, caption) = self.catalogs.kind(&self.kinds)?;
                (*kind == CatalogKind::Entries(TypeId::of::<T>()))
                    .then(|| self.catalogs.entries.get(caption).cloned())
            }
            _ => None,
        }
    }
}

/// Inspects the entry chosen in the current list, if it lists entries of kind `T`: the scenery
/// tool's, or catalogs mode's.
fn inspect_chosen_entry<T: CatalogEntry>(
    params: ChosenEntryParams,
    server: Res<AssetServer>,
    catalogs: Res<Assets<EntryCatalog<T>>>,
    mut inspected: ResMut<InspectedRoots>,
) {
    let Some(name) = params.chosen::<T>() else {
        return;
    };
    let chosen = name.and_then(|name| {
        let (_, id) = named_entries(&server, &catalogs)
            .into_iter()
            .find(|(found, _)| *found == name)?;
        Some((name, server.get_path(id)?.into_owned()))
    });
    let Some((name, entry)) = chosen else {
        if !inspected.roots.is_empty() {
            inspected.roots.clear();
        }
        return;
    };
    let root: Arc<dyn PropertyRoot> = Arc::new(EntryRoot::<T> {
        entry,
        name,
        kind: PhantomData,
    });
    let same = inspected.roots.len() == 1
        && inspected.roots[0].key() == root.key()
        && inspected.roots[0].caption() == root.caption();
    if !same {
        inspected.roots = vec![root];
    }
}

/// What the property editor needs to choose a value for an [`EntryRef`] field: its kind's
/// entries.
#[derive(Clone)]
pub(crate) struct ReflectEntryRef {
    /// Each entry of the field's kind: its name in a list, and its `file#Label` path.
    pub(crate) entries: fn(&World) -> Vec<(String, String)>,
}

impl<T: CatalogEntry> CreateTypeData<EntryRef<T>> for ReflectEntryRef {
    fn create_type_data(_: ()) -> Self {
        Self {
            entries: entry_paths::<T>,
        }
    }
}

/// Each entry of kind `T`: its name in a list, and its path.
fn entry_paths<T: CatalogEntry>(world: &World) -> Vec<(String, String)> {
    let server = world.resource::<AssetServer>();
    named_entries(server, world.resource::<Assets<EntryCatalog<T>>>())
        .into_iter()
        .filter_map(|(name, id)| Some((name, server.get_path(id)?.to_string())))
        .collect()
}

/// The path an [`EntryRef`] field's chooser last chose, on the button that opened it, for the
/// property editor to take.
#[derive(Component, Default, Clone)]
pub(crate) struct ChosenEntry(pub(crate) Option<String>);

/// Opens a chooser of the entries `kind` lists, titled `title`, which sets `button`'s
/// [`ChosenEntry`] to the path of the entry chosen.
pub(crate) fn open_entry_chooser(
    In((button, title, kind)): In<(Entity, String, ReflectEntryRef)>,
    world: &mut World,
) {
    let entries = (kind.entries)(world);
    let names = entries.iter().map(|(name, _)| name.clone()).collect();
    let paths: HashMap<String, String> = entries.into_iter().collect();
    world
        .commands()
        .spawn_scene(chooser_dialog(&title, "Choose", names))
        .insert(Name::new("EntryChooser"))
        .observe(
            move |chosen: On<ItemChosen>, mut buttons: Query<&mut ChosenEntry>| {
                if let (Some(path), Ok(mut slot)) =
                    (paths.get(&chosen.name), buttons.get_mut(button))
                {
                    slot.0 = Some(path.clone());
                }
            },
        );
    world.flush();
}
