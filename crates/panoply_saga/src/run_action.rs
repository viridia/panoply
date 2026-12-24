//! Running an action by its name, as a plan does through the remote protocol.

use bevy::{asset::AssetPath, prelude::*};

use crate::{
    SagaHost, ScriptModuleAsset, TokenLocation, compiler::CompilationError,
    sema::imports::module_file,
};

/// Runs a module's `pub` action on this entity, its `self`, once the module has loaded, and is then
/// removed.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct RunAction {
    /// The action's full name, `package::trials::playground::pair`. It must take no arguments.
    pub action: String,
    /// Its module, once asked for.
    #[reflect(ignore)]
    module: Handle<ScriptModuleAsset>,
}

/// The asset path of the module `action` names, and the action's own name.
fn action_path(action: &str) -> Result<(AssetPath<'static>, &str), CompilationError> {
    let mut segments: Vec<&str> = action.split("::").collect();
    let name = segments.pop().unwrap_or_default();
    let (package, file) = module_file("", &segments, TokenLocation::default())?;
    let path = AssetPath::from(file);
    Ok(match package {
        Some(package) => (path.with_source(package), name),
        None => (path, name),
    })
}

pub(crate) fn run_actions(
    mut commands: Commands,
    mut requests: Query<(Entity, &mut RunAction)>,
    server: Res<AssetServer>,
    modules: Res<Assets<ScriptModuleAsset>>,
    host: Res<SagaHost>,
) {
    for (entity, mut request) in &mut requests {
        let action = request.action.clone();
        let (path, name) = match action_path(&action) {
            Ok(found) => found,
            Err(err) => {
                error!("RunAction: {err}");
                commands.entity(entity).remove::<RunAction>();
                continue;
            }
        };
        if request.module == Handle::default() {
            request.module = server.load(path);
        }
        if let Some(asset) = modules.get(&request.module) {
            let (module, host, name) = (asset.module.clone(), host.clone(), name.to_string());
            commands.queue(move |world: &mut World| {
                match module.run_action(world, host.get(), entity, &name) {
                    Ok(effects) => effects.apply(world),
                    Err(err) => error!("RunAction: {action} failed on {entity}: {err}"),
                }
            });
        } else if server.load_state(&request.module).is_failed() {
            error!("RunAction: {action}: its module did not load");
        } else {
            continue;
        }
        commands.entity(entity).remove::<RunAction>();
    }
}
