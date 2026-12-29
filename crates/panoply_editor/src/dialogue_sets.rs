//! The dialogue sets an actor can hold, by file, for the picker a dialogue set field's button opens
//! (`model_picker`) and for the field's row, which shows a path naming none of them as an error. They
//! are read from the files in `dialogue/` as loaded, so a set dropped for its errors is not among
//! them until its file is saved without them.

use bevy::{asset::LoadedFolder, platform::collections::HashSet, prelude::*};
use panoply_dialogue::{DialogueFile, DialogueSet};

use crate::{exemplar_list::CatalogFolders, model_picker::ModelFile};

/// The end of a dialogue file's name.
const EXTENSION: &str = ".dialogue.md";

pub struct DialogueSetsPlugin;

impl Plugin for DialogueSetsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DialogueSets>()
            .add_systems(Update, list_dialogue_sets);
    }
}

/// The files in `dialogue/` and the sets in each, entries of remarks aside, which an actor does not
/// hold but its goals name.
#[derive(Resource, Default)]
pub(crate) struct DialogueSets {
    /// Each file with a set, sorted by name; `None` until the folder has loaded.
    pub(crate) files: Option<Vec<ModelFile>>,
    /// Every set's path.
    paths: HashSet<String>,
}

impl DialogueSets {
    fn new(mut files: Vec<ModelFile>) -> Self {
        files.sort_by_key(|file| file.name.to_lowercase());
        let paths = files.iter().flat_map(|file| file.models.clone()).collect();
        Self {
            files: Some(files),
            paths,
        }
    }

    /// Whether `path` is known to name no set. An empty path names none, and is no error.
    pub(crate) fn is_missing(&self, path: &str) -> bool {
        self.files.is_some() && !path.is_empty() && !self.paths.contains(path)
    }
}

/// The name of the dialogue file at `path`, without its folder or extension.
fn file_name(path: &str) -> &str {
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    name.strip_suffix(EXTENSION).unwrap_or(name)
}

/// The set at `path` as its field's row shows it, `playground#Guardsman`: with its file, since sets
/// in several files may share a label.
pub(crate) fn set_caption(path: &str) -> String {
    match path.split_once('#') {
        Some((file, label)) => format!("{}#{label}", file_name(file)),
        None if path.is_empty() => "none".to_string(),
        None => file_name(path).to_string(),
    }
}

/// Lists the sets once the folder has loaded, and again as a file in it loads or reloads.
fn list_dialogue_sets(
    mut file_events: MessageReader<AssetEvent<DialogueFile>>,
    mut folder_events: MessageReader<AssetEvent<LoadedFolder>>,
    catalogs: Res<CatalogFolders>,
    folders: Res<Assets<LoadedFolder>>,
    files: Res<Assets<DialogueFile>>,
    sets: Res<Assets<DialogueSet>>,
    server: Res<AssetServer>,
    mut listed: ResMut<DialogueSets>,
) {
    let changed = file_events.read().count() + folder_events.read().count() > 0;
    if !changed && listed.files.is_some() {
        return;
    }
    let Some(folder) = catalogs.dialogue().and_then(|handle| folders.get(handle)) else {
        return;
    };
    let found = folder
        .handles
        .iter()
        .filter_map(|handle| {
            let id = handle.id().try_typed::<DialogueFile>().ok()?;
            let path = server.get_path(id)?.to_string();
            let models: Vec<String> = files
                .get(id)?
                .sets
                .iter()
                .filter(|set| sets.get(*set).is_some_and(|set| set.remarks.is_empty()))
                .filter_map(|set| Some(server.get_path(set)?.to_string()))
                .collect();
            let name = file_name(&path).to_string();
            (!models.is_empty()).then_some(ModelFile { name, path, models })
        })
        .collect();
    *listed = DialogueSets::new(found);
}

#[cfg(test)]
mod tests {
    use panoply_dialogue::{DialogueSetRef, Dialogues};

    use super::*;

    const GUARDSMAN: &str = "dialogue/playground.dialogue.md#Guardsman";

    #[test]
    fn a_path_is_missing_once_the_sets_are_listed_without_it() {
        assert!(
            !DialogueSets::default().is_missing("dialogue/no.dialogue.md#No"),
            "not known while loading"
        );
        let sets = DialogueSets::new(vec![ModelFile {
            name: "playground".into(),
            path: "dialogue/playground.dialogue.md".into(),
            models: vec![GUARDSMAN.into()],
        }]);
        assert!(!sets.is_missing(GUARDSMAN));
        assert!(!sets.is_missing(""), "a new item names none yet");
        assert!(sets.is_missing("dialogue/playground.dialogue.md#Guardsmen"));
        assert!(sets.is_missing("dialogue/playground.dialogue.md"));
    }

    #[test]
    fn a_set_is_shown_by_its_file_and_label() {
        assert_eq!(set_caption(GUARDSMAN), "playground#Guardsman");
        assert_eq!(
            set_caption("dialogue/up_in_arms.dialogue.md#SgtStoneArmory"),
            "up_in_arms#SgtStoneArmory"
        );
        assert_eq!(set_caption(""), "none");
    }

    #[test]
    fn a_set_is_written_as_its_bare_path() {
        let dialogues = Dialogues {
            sets: vec![DialogueSetRef(GUARDSMAN.into())],
            ..default()
        };
        let json = serde_json::json!({ "sets": [GUARDSMAN] });
        assert_eq!(serde_json::to_value(&dialogues).unwrap(), json);
        let read: Dialogues = serde_json::from_value(json).unwrap();
        assert_eq!(read.sets, dialogues.sets);
    }
}
