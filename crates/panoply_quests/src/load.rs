//! Loads the quests the index lists ([`QuestIndex`]), and keeps them running as their files are
//! edited.

use bevy::prelude::*;
use panoply_saga::{QuestIndex, ScriptModuleAsset, quest::RunningQuests};

use crate::run_quest;

/// The quests the index lists.
#[derive(Resource)]
pub(crate) struct QuestLibrary {
    index: Handle<QuestIndex>,
    quests: Vec<ListedQuest>,
}

struct ListedQuest {
    accessor: String,
    path: String,
    module: Handle<ScriptModuleAsset>,
    /// Its module has loaded or changed, or has yet to load, and the quest does not run from it yet.
    waiting: bool,
}

pub(crate) fn load_quest_index(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(QuestLibrary {
        index: server.load(QuestIndex::PATH),
        quests: Vec::new(),
    });
}

/// Loads the module of each quest new to the index, and despawns each quest no longer in it.
pub(crate) fn read_quest_index(
    mut commands: Commands,
    mut library: ResMut<QuestLibrary>,
    mut events: MessageReader<AssetEvent<QuestIndex>>,
    indices: Res<Assets<QuestIndex>>,
    running: Res<RunningQuests>,
    server: Res<AssetServer>,
) {
    let changed = events.read().any(|event| {
        matches!(event, AssetEvent::Added { id } | AssetEvent::Modified { id }
            if *id == library.index.id())
    });
    if !changed {
        return;
    }
    let Some(index) = indices.get(&library.index) else {
        return;
    };
    let mut old = std::mem::take(&mut library.quests);
    let quests = index
        .iter()
        .map(|(accessor, path)| {
            let known = old
                .iter()
                .position(|quest| quest.accessor == accessor && quest.path == path);
            match known {
                Some(known) => old.swap_remove(known),
                None => ListedQuest {
                    accessor: accessor.into(),
                    path: path.into(),
                    module: server.load(path.to_string()),
                    waiting: true,
                },
            }
        })
        .collect();
    library.quests = quests;
    for quest in old {
        // One whose module moved keeps running, to go on from there.
        if index.get(&quest.accessor).is_none()
            && let Some(entity) = running.get(&quest.accessor)
        {
            commands.entity(entity).despawn();
        }
    }
}

/// Runs each quest whose module has loaded or changed. One whose module fails to load runs as last
/// loaded, if it ever did.
pub(crate) fn run_loaded_quests(
    mut commands: Commands,
    mut library: ResMut<QuestLibrary>,
    mut events: MessageReader<AssetEvent<ScriptModuleAsset>>,
    modules: Res<Assets<ScriptModuleAsset>>,
) {
    for event in events.read() {
        if let AssetEvent::Modified { id } = event {
            for quest in &mut library.quests {
                quest.waiting |= quest.module.id() == *id;
            }
        }
    }
    for listed in library.quests.iter_mut().filter(|quest| quest.waiting) {
        let Some(asset) = modules.get(&listed.module) else {
            continue;
        };
        listed.waiting = false;
        let Some(quest) = asset.module.quest(&listed.accessor).cloned() else {
            error!(
                "{}: {} declares no quest with #[accessor({})]",
                QuestIndex::PATH,
                listed.path,
                listed.accessor
            );
            continue;
        };
        commands.queue(move |world: &mut World| {
            run_quest(world, quest);
        });
    }
}
