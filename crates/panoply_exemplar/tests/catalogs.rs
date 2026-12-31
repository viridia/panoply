//! Exemplars taken from a catalog by path, loaded from memory.

use std::{path::Path, time::Duration};

use bevy::{
    asset::io::{
        memory::{Dir, MemoryAssetReader},
        AssetSourceBuilder,
    },
    ecs::system::RunSystemOnce,
    prelude::*,
};
use panoply_exemplar::{CatalogServer, Exemplar, ExemplarPlugin};

fn get(app: &mut App, path: &'static str) -> Option<Handle<Exemplar>> {
    app.world_mut()
        .run_system_once(move |mut catalogs: CatalogServer| catalogs.get(path))
        .unwrap()
}

/// Updates `app` until `done`.
fn wait(app: &mut App, what: &str, mut done: impl FnMut(&mut App) -> bool) {
    for _ in 0..500 {
        app.update();
        if done(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("waited too long for {what}");
}

/// The plain load of a label the file lacks leaves the file's load state at `Loading` in Bevy.
#[test]
fn a_catalog_serves_its_labels_after_one_it_lacks() {
    let dir = Dir::default();
    let src = r#"{ "A": { "kind": "Actor" } }"#;
    dir.insert_asset(Path::new("a.exem.json"), src.as_bytes().to_vec());
    let mut app = App::new();
    // A source registers before the asset plugin builds the sources.
    app.add_plugins(TaskPoolPlugin::default())
        .register_asset_source(
            "mem",
            AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: dir.clone() })),
        )
        .add_plugins((AssetPlugin::default(), ExemplarPlugin));
    app.finish();

    wait(&mut app, "the catalog", |app| {
        get(app, "mem://a.exem.json#A").is_some()
    });
    let missing = get(&mut app, "mem://a.exem.json#Missing").unwrap();
    let server = app.world().resource::<AssetServer>().clone();
    wait(&mut app, "the missing label to fail", |_| {
        server.load_state(&missing).is_failed()
    });
    let found = get(&mut app, "mem://a.exem.json#A").expect("the catalog is stuck loading");
    assert!(server.load_state(&found).is_loaded());
}
