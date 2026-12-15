//! New… and Clone… in scenery mode's panel, which put an exemplar into the catalog of the one
//! chosen in the tool's list: New one of the tool's kind with no aspects, extending the exemplar of
//! that kind chosen in its dialog, or nothing; Clone a copy of the chosen one, its aliases left
//! behind. A dialog asks for its name, which no exemplar in any catalog may have,
//! so that the list names it by its label alone (`named_exemplars`). The new exemplar is chosen,
//! and its catalog unsaved; undoing takes it out again and chooses what was chosen before.
//!
//! The exemplar goes into the loaded catalog under its `file#Label` path
//! (`ExemplarCatalog::add`), as though the file had held it, so precincts and the property editor
//! name it as they name any other. Saving the catalog writes it into the file.

use std::{borrow::Cow, sync::Arc};

use bevy::{
    asset::AssetPath, platform::collections::HashSet, prelude::*, settings::SaveSettingsDeferred,
};
use panoply_exemplar::{Exemplar, ExemplarCatalog, ExemplarData, InstanceKind};

use crate::{
    chooser::Chooser,
    exemplar_list::{chosen_exemplar, named_exemplars, placed_kind, SceneryChoices, ToolChooser},
    mode_selector::{EditorMode, EditorModeSettings, SceneryTool},
    shell::SAVE_DELAY,
    text_entry::{text_entry_dialog_with_list, EntryList, TextEntered},
    undo::{UndoAction, UndoStack},
    unsaved::UnsavedAssets,
};

/// The first row of New's Extends list, which extends nothing. A list with nothing selected, its
/// row hidden by the filter, extends nothing too.
const NO_EXTENDS: &str = "(none)";

/// Which of the panel's buttons opened the dialog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NewExemplar {
    /// An empty exemplar of the tool's kind.
    New,
    /// A copy of the chosen exemplar.
    Clone,
}

/// What the dialog makes, on its entity.
#[derive(Component)]
struct NewExemplarTarget {
    how: NewExemplar,
    tool: SceneryTool,
    kind: InstanceKind,
    /// The catalog it goes into, that of the chosen exemplar.
    catalog: AssetPath<'static>,
    /// The chosen exemplar, which Clone copies.
    source: AssetId<Exemplar>,
}

/// Letters, digits, `.`, `_` and `-`, as the catalogs' labels are written: a label is the part of
/// an exemplar's path after `#`.
fn exemplar_name_rule(name: &str) -> Option<&'static str> {
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-');
    (!name.chars().all(allowed)).then_some("Letters, digits, ., - and _ only")
}

/// The chosen exemplar of the current tool, and the dialog's target, if the tool places exemplars
/// and one is chosen: what New… and Clone… need to be enabled.
pub(crate) fn new_exemplar_target(
    settings: &EditorModeSettings,
    choices: &SceneryChoices,
    server: &AssetServer,
    exemplars: &Assets<Exemplar>,
) -> Option<(
    String,
    SceneryTool,
    InstanceKind,
    AssetPath<'static>,
    AssetId<Exemplar>,
)> {
    let tool = settings.scenery_tool;
    let kind = placed_kind(tool)?;
    let source = chosen_exemplar(server, exemplars, tool, &choices.choice(tool)?)?;
    let path = server.get_path(source)?;
    let label = path.label()?.to_string();
    Some((label, tool, kind, path.without_label().into_owned(), source))
}

/// Opens the dialog asking for the name of the exemplar that New… or Clone… makes, if the tool
/// has an exemplar chosen.
pub(crate) fn open_new_exemplar_dialog(
    In(how): In<NewExemplar>,
    settings: Res<EditorModeSettings>,
    choices: Res<SceneryChoices>,
    server: Res<AssetServer>,
    exemplars: Res<Assets<Exemplar>>,
    catalogs: Res<Assets<ExemplarCatalog>>,
    mut commands: Commands,
) {
    let Some((label, tool, kind, catalog, source)) =
        new_exemplar_target(&settings, &choices, &server, &exemplars)
    else {
        return;
    };
    let taken: HashSet<String> = catalogs
        .iter()
        .flat_map(|(_, catalog)| catalog.names())
        .map(str::to_string)
        .collect();
    let (title, text, list) = match how {
        NewExemplar::New => {
            let mut items: Vec<String> = named_exemplars(&server, &exemplars, Some(kind))
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            items.insert(0, NO_EXTENDS.to_string());
            let list = EntryList {
                label: "Extends".to_string(),
                items,
                selected: Some(NO_EXTENDS.to_string()),
            };
            (format!("New {kind}"), String::new(), Some(list))
        }
        NewExemplar::Clone => (format!("Clone {label}"), format!("{label}Copy"), None),
    };
    commands
        .spawn_scene(text_entry_dialog_with_list(
            &title,
            "Name",
            taken,
            Some(exemplar_name_rule),
            text,
            list,
        ))
        .insert(NewExemplarTarget {
            how,
            tool,
            kind,
            catalog,
            source,
        })
        .observe(make_exemplar);
}

/// Observer on the dialog: makes the exemplar named, and records how to take it out again.
fn make_exemplar(
    entered: On<TextEntered>,
    targets: Query<&NewExemplarTarget>,
    exemplars: Res<Assets<Exemplar>>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    let Ok(target) = targets.get(entered.dialog) else {
        return;
    };
    let data = match target.how {
        NewExemplar::New => {
            let mut data = ExemplarData::new(target.kind, Vec::new());
            data.extends = entered
                .chosen
                .as_deref()
                .filter(|&name| name != NO_EXTENDS)
                .and_then(|name| chosen_exemplar(&server, &exemplars, target.tool, name))
                .and_then(|id| server.get_id_handle(id));
            data
        }
        NewExemplar::Clone => {
            let Some(source) = exemplars.get(target.source) else {
                warn!("Clone did nothing: the exemplar is gone");
                return;
            };
            let mut data = (*source.0).clone();
            data.alias.clear();
            data
        }
    };
    let action = ExemplarUndo {
        catalog: target.catalog.clone(),
        tool: target.tool,
        change: ExemplarChange::Add {
            name: entered.text.clone(),
            data: Arc::new(data),
        },
    };
    commands.queue(move |world: &mut World| {
        let Some(change) = action.make(world) else {
            warn!("{} did nothing: the catalog is not loaded", action.label());
            return;
        };
        let inverse = ExemplarUndo {
            catalog: action.catalog,
            tool: action.tool,
            change,
        };
        world
            .resource_mut::<UndoStack>()
            .push(EditorMode::Scenery, inverse);
    });
}

/// An exemplar put into or taken out of a catalog, as New… and Clone… and their undo do.
struct ExemplarUndo {
    /// The catalog's path.
    catalog: AssetPath<'static>,
    /// The tool whose choice follows the change.
    tool: SceneryTool,
    change: ExemplarChange,
}

enum ExemplarChange {
    /// Put the exemplar `name` into the catalog, and choose it.
    Add {
        name: String,
        data: Arc<ExemplarData>,
    },
    /// Take the exemplar `name` out of the catalog, and choose `chosen`, what was chosen before it
    /// was put in.
    Remove {
        name: String,
        chosen: Option<String>,
    },
}

impl ExemplarUndo {
    /// Makes the change, returning its inverse, or `None` if the catalog is not loaded or, for a
    /// removal, the exemplar is not in it.
    fn make(&self, world: &mut World) -> Option<ExemplarChange> {
        let server = world.resource::<AssetServer>().clone();
        let id = server.get_handle::<ExemplarCatalog>(&self.catalog)?.id();
        let chosen = world.resource::<SceneryChoices>().choice(self.tool);
        let (inverse, choose) =
            world.resource_scope(|world, mut catalogs: Mut<Assets<ExemplarCatalog>>| {
                let mut catalog = catalogs.get_mut(id)?;
                Some(match &self.change {
                    ExemplarChange::Add { name, data } => {
                        catalog.add(&server, &self.catalog, name, data.clone());
                        let inverse = ExemplarChange::Remove {
                            name: name.clone(),
                            chosen,
                        };
                        (inverse, Some(name.clone()))
                    }
                    ExemplarChange::Remove { name, chosen } => {
                        let data = catalog.remove(world.resource::<Assets<Exemplar>>(), name)?;
                        let inverse = ExemplarChange::Add {
                            name: name.clone(),
                            data,
                        };
                        (inverse, chosen.clone())
                    }
                })
            })?;
        world.resource_mut::<UnsavedAssets>().mark(id);
        choose_in_list(world, self.tool, choose);
        Some(inverse)
    }
}

/// Chooses `name` in `tool`'s list, and saves it as the tool's choice. The list shows an exemplar
/// just put in from the next frame, when its asset arrives, and keeps it selected meanwhile.
fn choose_in_list(world: &mut World, tool: SceneryTool, name: Option<String>) {
    let mut choices = world.resource::<SceneryChoices>().clone();
    if let Some(choice) = choices.choice_mut(tool) {
        *choice = name.clone();
    }
    if world.resource_mut::<SceneryChoices>().set_if_neq(choices) {
        world.commands().queue(SaveSettingsDeferred(SAVE_DELAY));
    }
    let mut lists = world.query::<(&mut Chooser, &ToolChooser)>();
    for (mut chooser, list) in lists.iter_mut(world) {
        if list.tool == tool {
            chooser.selected = name.clone();
        }
    }
}

impl UndoAction for ExemplarUndo {
    fn apply(self: Box<Self>, world: &mut World) -> Box<dyn UndoAction> {
        let Some(change) = self.make(world) else {
            warn!(
                "{} did nothing: the exemplar or its catalog is gone",
                self.label()
            );
            return self;
        };
        Box::new(ExemplarUndo {
            catalog: self.catalog,
            tool: self.tool,
            change,
        })
    }

    fn label(&self) -> Cow<'static, str> {
        match &self.change {
            ExemplarChange::Add { name, .. } => format!("Add exemplar {name}"),
            ExemplarChange::Remove { name, .. } => format!("Remove exemplar {name}"),
        }
        .into()
    }
}
