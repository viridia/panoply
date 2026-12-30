//! Exemplars extending each other across catalog files, loaded from memory.

use std::{path::Path, time::Duration};

use bevy::{
    asset::io::{
        memory::{Dir, MemoryAssetReader},
        AssetSourceBuilder,
    },
    prelude::*,
};
use panoply_exemplar::{Exemplar, ExemplarPlugin};

/// Two files whose exemplars extend each other never count as loaded with their dependencies, but
/// both are ready, and a chain has each once.
#[test]
fn a_cycle_across_files_is_ready() {
    let dir = Dir::default();
    for (path, src) in [
        (
            "a.exem.json",
            r#"{ "A": { "kind": "Actor", "extends": "b.exem.json#B" } }"#,
        ),
        (
            "b.exem.json",
            r#"{ "B": { "kind": "Actor", "extends": "a.exem.json#A" } }"#,
        ),
    ] {
        dir.insert_asset(Path::new(path), src.as_bytes().to_vec());
    }
    let mut app = App::new();
    // A source registers before the asset plugin builds the sources.
    app.add_plugins(TaskPoolPlugin::default())
        .register_asset_source(
            "mem",
            AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: dir.clone() })),
        )
        .add_plugins((AssetPlugin::default(), ExemplarPlugin));
    app.finish();

    let server = app.world().resource::<AssetServer>().clone();
    let a = server.load::<Exemplar>("mem://a.exem.json#A");
    let ready =
        |app: &App| Exemplar::is_ready(app.world().resource::<Assets<Exemplar>>(), &server, &a);
    for _ in 0..500 {
        app.update();
        if ready(&app) {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(ready(&app));
    assert!(!server.is_loaded_with_dependencies(&a));
    let exemplars = app.world().resource::<Assets<Exemplar>>();
    assert_eq!(Exemplar::chain(exemplars, a.id()).len(), 2);
}
