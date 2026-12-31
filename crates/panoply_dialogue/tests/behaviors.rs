//! Every module in `assets/behaviors/` compiles against the goal types, disabling none of its
//! packages, every file in `assets/dialogue/` loads without an error, and the index of quests lists
//! those the assets declare. Here, not in
//! `panoply_goals`, since `Conversation` is this crate's goal.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use bevy::{platform::collections::HashMap, prelude::*};
use panoply_core::NavPoint;
use panoply_dialogue::{compile_sets, format::icon_path};
use panoply_saga::{
    compile_module, format_error, natives::add_natives, quest::QuestDecl, CompilationError,
    ExprType, HostState, InvocationContext, ModuleResolver, QuestIndex, ScriptModule, ScriptVm,
    StackValue, TokenLocation, VMError,
};

/// `player`, as the actors' plugin registers it, reading no world.
fn read_player(_vm: &mut ScriptVm) -> Result<StackValue, VMError> {
    Ok(StackValue::Entity(Entity::PLACEHOLDER))
}

/// `in_combat()`, as the actors' plugin registers it: never, here.
fn in_combat(ctx: &mut InvocationContext) -> Result<(), VMError> {
    ctx.ret(false)
}

/// `actor.has_threat()`, as the actors' plugin registers it: never, here.
fn has_threat(ctx: &mut InvocationContext) -> Result<(), VMError> {
    ctx.ret(false)
}

/// Resolves an import to a module the test has compiled already, and a quest from `assets/`.
struct Compiled<'h> {
    host: &'h HostState,
    modules: HashMap<String, Arc<ScriptModule>>,
}

impl ModuleResolver for Compiled<'_> {
    async fn resolve(
        &mut self,
        location: TokenLocation,
        _package: Option<&str>,
        path: &str,
    ) -> Result<Arc<ScriptModule>, CompilationError> {
        self.modules
            .get(path)
            .cloned()
            .ok_or_else(|| CompilationError::UnresolvedImport(location, path.into(), String::new()))
    }

    async fn quest(
        &mut self,
        location: TokenLocation,
        name: &str,
    ) -> Result<Arc<QuestDecl>, CompilationError> {
        FromAssets(self.host).quest(location, name).await
    }
}

/// Resolves an import by compiling its file in `assets/`.
struct FromAssets<'h>(&'h HostState);

impl ModuleResolver for FromAssets<'_> {
    async fn resolve(
        &mut self,
        location: TokenLocation,
        _package: Option<&str>,
        path: &str,
    ) -> Result<Arc<ScriptModule>, CompilationError> {
        let unresolved =
            |why: String| CompilationError::UnresolvedImport(location, path.into(), why);
        let src = std::fs::read_to_string(assets().join(path))
            .map_err(|err| unresolved(format!(": {err}")))?;
        futures_lite::future::block_on(compile_module(path, &src, self.0, &mut FromAssets(self.0)))
            .map(ScriptModule::share)
            .map_err(|err| unresolved(format!(": {}", format_error(path, &src, &err))))
    }

    async fn quest(
        &mut self,
        location: TokenLocation,
        name: &str,
    ) -> Result<Arc<QuestDecl>, CompilationError> {
        let unknown = || CompilationError::UnknownQuest(location, name.into());
        let index = quest_index();
        let path = index.get(name).ok_or_else(unknown)?;
        let module = self.resolve(location, None, path).await?;
        module.quest(name).cloned().ok_or_else(unknown)
    }
}

fn quest_index() -> QuestIndex {
    let text = std::fs::read_to_string(assets().join(QuestIndex::PATH)).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// What the game registers that the assets use.
fn game_host() -> HostState {
    let mut host = HostState::new();
    add_natives(&mut host);
    panoply_goals::add_goals(&mut host);
    host.add_goal::<panoply_dialogue::Conversation>("Conversation");
    host.add_goal::<panoply_dialogue::Speak>("Speak");
    panoply_actors::add_talk(&mut host);
    panoply_actors::add_trial_commands(&mut host);
    panoply_actors::add_arrived(&mut host);
    panoply_items::add_item_functions(&mut host);
    host.add_global_prop("player", read_player, ExprType::Entity);
    // `Conversant`'s Talk interaction.
    panoply_exemplar::add_interaction_fields(&mut host);
    host.add_function("in_combat", in_combat, Vec::new(), ExprType::Boolean);
    host.get_host_type_mut::<Entity>().unwrap().add_method(
        "has_threat",
        has_threat,
        Vec::new(),
        ExprType::Boolean,
    );
    host
}

fn assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// The files directly in `assets/<folder>/` whose names end `extension`, each its asset path and
/// its text.
fn files_in(folder: &str, extension: &str) -> Vec<(String, String)> {
    std::fs::read_dir(assets().join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(extension))
        .map(|path| {
            let name = format!("{folder}/{}", path.file_name().unwrap().to_string_lossy());
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect()
}

/// Warnings pass, since a draft may have them.
#[test]
fn the_dialogue_files_load() {
    let host = game_host();
    let files = files_in("dialogue", ".dialogue.md");
    assert!(!files.is_empty());
    let mut errors = Vec::new();
    for (path, text) in files {
        let mut resolver = FromAssets(&host);
        let compiled = compile_sets(&path, &text, &host, &mut resolver);
        let (sets, problems) = futures_lite::future::block_on(compiled);
        errors.extend(
            problems
                .into_iter()
                .filter_map(|(message, error)| error.then_some(message)),
        );
        for (label, set) in sets {
            for icon in set.icons() {
                if !assets().join(icon_path(&icon)).exists() {
                    errors.push(format!("{path}#{label}: no icon is named {icon}"));
                }
            }
        }
    }
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

/// The `.saga` files under `folder`, at any depth, each its asset path and its text.
fn modules_under(folder: &Path, modules: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            modules_under(&path, modules);
        } else if path.extension().is_some_and(|ext| ext == "saga") {
            let name = path.strip_prefix(assets()).unwrap();
            let name = name.to_string_lossy().replace('\\', "/");
            modules.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// Each quest in the index compiles under its name, and each quest in the assets is in the index,
/// without which it would never start, and its settings are locations that exist.
#[test]
fn the_index_lists_every_quest() {
    let locations = std::fs::read_to_string(assets().join("world.locations.json")).unwrap();
    let nav_points: Vec<NavPoint> = serde_json::from_str(&locations).unwrap();
    let host = game_host();
    let index = quest_index();
    for (name, _) in index.iter() {
        let location = TokenLocation::default();
        let quest = futures_lite::future::block_on(FromAssets(&host).quest(location, name));
        assert!(quest.is_ok(), "{name}: {}", quest.unwrap_err());
    }
    let mut modules = Vec::new();
    modules_under(&assets(), &mut modules);
    assert!(!modules.is_empty());
    for (path, src) in modules {
        // A line that starts one, since a module that declares none may need a fuller host than
        // this to compile.
        let declares = |line: &str| line.trim_start().starts_with("quest ") && line.contains('{');
        if !src.lines().any(declares) {
            continue;
        }
        let mut resolver = FromAssets(&host);
        let compiled = compile_module(&path, &src, &host, &mut resolver);
        let module = futures_lite::future::block_on(compiled)
            .unwrap_or_else(|err| panic!("{}", format_error(&path, &src, &err)));
        for quest in module.quests() {
            let listed = index.get(&quest.accessor);
            assert_eq!(
                listed,
                Some(path.as_str()),
                "{path}: quest {} is not in {}",
                quest.accessor,
                QuestIndex::PATH
            );
            for setting in &quest.settings {
                assert!(
                    nav_points.iter().any(|p| p.name == setting.location),
                    "{path}: no location is named {}",
                    setting.location
                );
            }
        }
    }
}

#[test]
fn the_behavior_modules_compile() {
    let host = game_host();
    let mut pending = files_in("behaviors", ".saga");
    // In passes, each compiling the modules whose imports have compiled. A pass that compiles
    // nothing reports its first failure.
    let mut compiled = Compiled {
        host: &host,
        modules: HashMap::default(),
    };
    while !pending.is_empty() {
        let before = pending.len();
        let mut failures = Vec::new();
        for (name, src) in std::mem::take(&mut pending) {
            match futures_lite::future::block_on(compile_module(&name, &src, &host, &mut compiled))
            {
                Ok(module) => {
                    assert!(
                        module.disabled_aspects().is_empty(),
                        "{name}: {:?}",
                        module.disabled_aspects()
                    );
                    assert!(module
                        .aspects()
                        .iter()
                        .all(|aspect| !aspect.goals.is_empty()));
                    compiled.modules.insert(name, module.share());
                }
                Err(err) => failures.push((name, src, err)),
            }
        }
        if failures.len() == before {
            let (name, src, err) = &failures[0];
            panic!("{}", format_error(name, src, err));
        }
        pending = failures
            .into_iter()
            .map(|(name, src, _)| (name, src))
            .collect();
    }
}
