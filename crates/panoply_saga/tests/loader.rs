//! `.saga` modules loaded through the asset server: imports as nested loads, in the importer's
//! own asset source, and a cycle of imports refused rather than loaded for ever.

use std::{path::Path, time::Duration};

use bevy::{
    asset::{
        AssetPlugin, LoadState,
        io::{
            AssetSourceBuilder,
            memory::{Dir, MemoryAssetReader},
        },
    },
    prelude::*,
};
use panoply_saga::{SagaPlugin, ScriptModuleAsset};

/// An app whose `mem://` asset source holds `files`.
fn app(files: &[(&str, &str)]) -> App {
    let dir = Dir::default();
    for (path, src) in files {
        dir.insert_asset(Path::new(path), src.as_bytes().to_vec());
    }
    let mut app = App::new();
    // A source registers before the asset plugin builds the sources.
    app.add_plugins(TaskPoolPlugin::default())
        .register_asset_source(
            "mem",
            AssetSourceBuilder::new(move || {
                Box::new(MemoryAssetReader { root: dir.clone() })
            }),
        )
        .add_plugins((AssetPlugin::default(), SagaPlugin));
    app.finish();
    app
}

/// Loads `path` and updates `app` until the load ends, returning how it ended.
fn load(app: &mut App, path: &str) -> (Handle<ScriptModuleAsset>, LoadState) {
    let handle = app
        .world()
        .resource::<AssetServer>()
        .load::<ScriptModuleAsset>(path.to_string());
    for _ in 0..500 {
        app.update();
        let state = app.world().resource::<AssetServer>().load_state(&handle);
        if matches!(state, LoadState::Loaded | LoadState::Failed(_)) {
            return (handle, state);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("{path} did not finish loading");
}

#[test]
fn loads_imports_and_refuses_cycles() {
    let mut app = app(&[
        ("lib/math.saga", "pub fn double(x: i32) -> i32 { x * 2 }"),
        (
            "lib/top.saga",
            "import package::lib::math::{double}; fn test() -> i32 { double(2) }",
        ),
        ("a.saga", "import package::b::{g}; pub fn f() -> i32 { 1 }"),
        ("b.saga", "import package::a::{f}; pub fn g() -> i32 { 2 }"),
    ]);

    // `package::` is the importer's own source, so `lib/math.saga` is found in `mem://`.
    let (handle, state) = load(&mut app, "mem://lib/top.saga");
    assert!(matches!(state, LoadState::Loaded), "{state:?}");
    let modules = app.world().resource::<Assets<ScriptModuleAsset>>();
    assert!(modules.get(&handle).is_some());

    let (_, state) = load(&mut app, "mem://a.saga");
    let LoadState::Failed(error) = state else {
        panic!("{state:?}")
    };
    let message = error.to_string();
    assert!(
        message.contains("Import cycle: mem://a.saga -> mem://b.saga -> mem://a.saga"),
        "{message}"
    );
}
