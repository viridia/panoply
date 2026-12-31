//! `.saga` modules as assets.

use core::str;
use std::sync::Arc;

use bevy::{
    asset::{AssetLoader, AssetPath, LoadContext, io::Reader},
    prelude::*,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    ModuleResolver, QuestIndex, SagaHost, ScriptModule, TokenLocation,
    compiler::{self, CompilationError, compile_module, format_error},
    quest::QuestDecl,
};

#[derive(TypePath, Asset)]
pub struct ScriptModuleAsset {
    pub module: Arc<ScriptModule>,
}

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum ModuleLoaderError {
    #[error("Could not load script module: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not decode script source from UTF-8: {0}")]
    DecodeUtf8(#[from] core::str::Utf8Error),
    #[error("{1}")]
    Compilation(compiler::CompilationError, String),
}

/// How a module loads: as an import, the modules importing it.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct ScriptModuleSettings {
    /// The asset paths of the modules whose imports are loading this one, outermost first. Empty
    /// for a module loaded for itself.
    pub importers: Vec<String>,
}

/// Loads `.saga` modules, compiled against one host.
#[derive(TypePath)]
pub struct ScriptModuleLoader {
    pub host: SagaHost,
}

impl AssetLoader for ScriptModuleLoader {
    type Asset = ScriptModuleAsset;
    type Error = ModuleLoaderError;
    type Settings = ScriptModuleSettings;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        settings: &Self::Settings,
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let path = load_context.path().to_string();
        let src = str::from_utf8(&bytes)?;
        let mut chain = settings.importers.clone();
        chain.push(path.clone());
        let mut resolver = LoadContextResolver {
            load_context,
            chain,
        };
        match compile_module(&path, src, self.host.get(), &mut resolver).await {
            Ok(module) => {
                for (name, err) in module.disabled_aspects() {
                    error!(
                        "{}\nAspect {name} is disabled",
                        format_error(&path, src, err)
                    );
                }
                Ok(ScriptModuleAsset {
                    module: module.share(),
                })
            }
            Err(err) => {
                let message = format_error(&path, src, &err);
                Err(ModuleLoaderError::Compilation(err, message))
            }
        }
    }

    fn extensions(&self) -> &[&str] {
        &["saga"]
    }
}

/// Resolves a module's imports and the quests it names, or the modules and quests an asset's
/// formulas name, by loading each module named as a nested asset of the importer's own load.
///
/// The load is immediate (`load_value`): the importer compiles against the imported module's
/// declarations and code, so it needs the module itself, not a handle. Bevy records an immediate
/// load as a loader dependency, and when a dependency changes on disk it reloads every asset that
/// depends on it, transitively. So editing a module recompiles each module importing it, and then
/// whatever loaded those (the exemplars holding their aspects), with nothing here to arrange it.
///
/// Each importer gets its own compiled copy of the module, separate from the one the asset server
/// holds for the module's own path. Nothing compares modules by identity across loads: scripted
/// aspects are found by key and fields by name.
///
/// Bevy does not notice a cycle of immediate loads; each would load the next for ever. So each
/// nested load is given the chain of modules importing it in its settings, and an import naming a
/// module already on the chain is refused.
pub struct LoadContextResolver<'l, 'c> {
    load_context: &'l mut LoadContext<'c>,
    /// The chain of modules importing this one, ending with its own path.
    chain: Vec<String>,
}

impl<'l, 'c> LoadContextResolver<'l, 'c> {
    /// A resolver for an asset that is no module, so that nothing can import it.
    pub fn new(load_context: &'l mut LoadContext<'c>) -> Self {
        Self {
            load_context,
            chain: Vec::new(),
        }
    }
}

impl ModuleResolver for LoadContextResolver<'_, '_> {
    async fn resolve(
        &mut self,
        location: TokenLocation,
        package: Option<&str>,
        path: &str,
    ) -> Result<Arc<ScriptModule>, CompilationError> {
        // In the named package's asset source, or else the importer's own.
        let source = match package {
            Some(package) => package.to_string().into(),
            None => self.load_context.path().source().clone_owned(),
        };
        let asset_path = AssetPath::from(path.to_string()).with_source(source);
        let key = asset_path.to_string();
        if self.chain.contains(&key) {
            let mut cycle = self.chain.clone();
            cycle.push(key);
            return Err(CompilationError::ImportCycle(location, cycle.join(" -> ")));
        }
        let importers = self.chain.clone();
        let loaded = self
            .load_context
            .load_builder()
            .with_settings(move |settings: &mut ScriptModuleSettings| {
                settings.importers = importers.clone();
            })
            .load_value::<ScriptModuleAsset>(asset_path.clone())
            .await;
        match loaded {
            Ok(loaded) => Ok(loaded.get().module.clone()),
            Err(err) => {
                // Bevy records a nested load as a dependency only if it succeeds. Reading the file
                // records it whatever is in it, so an asset that loads without what this module
                // gives it, as a dialogue file does, reloads once the module is fixed.
                let _ = self.load_context.read_asset(asset_path).await;
                Err(CompilationError::UnresolvedImport(
                    location,
                    key,
                    format!(": {err}"),
                ))
            }
        }
    }

    /// The quest the index of the asset's own source lists as `name`. The index and the quest's
    /// module both become dependencies of the asset.
    async fn quest(
        &mut self,
        location: TokenLocation,
        name: &str,
    ) -> Result<Arc<QuestDecl>, CompilationError> {
        let source = self.load_context.path().source().clone_owned();
        let index_path = AssetPath::from(QuestIndex::PATH).with_source(source);
        let index = self
            .load_context
            .load_builder()
            .load_value::<QuestIndex>(index_path.clone())
            .await;
        let index = match index {
            Ok(index) => index.take(),
            Err(err) => {
                // As for a module.
                let _ = self.load_context.read_asset(index_path).await;
                return Err(CompilationError::UnresolvedImport(
                    location,
                    QuestIndex::PATH.into(),
                    format!(": {err}"),
                ));
            }
        };
        let path = index
            .get(name)
            .ok_or_else(|| CompilationError::UnknownQuest(location, name.into()))?;
        let module = self.resolve(location, None, path).await?;
        module.quest(name).cloned().ok_or_else(|| {
            CompilationError::QuestNotDeclared(location, name.into(), path.to_string())
        })
    }
}
