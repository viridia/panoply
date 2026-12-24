//! Actions: functions with effects, called from effects and other actions, across modules, by full
//! name from an effect embedded in an asset, and by name through [`RunAction`].

use std::{path::Path, sync::Arc, time::Duration};

use bevy::{
    asset::io::{
        AssetSourceBuilder,
        memory::{Dir, MemoryAssetReader},
    },
    prelude::*,
};
use futures_lite::future;
use panoply_saga::{
    CompilationError, ExprType, HostParam, HostState, InvocationContext, ModuleResolver, NoImports,
    RunAction, SagaHostBuilder, SagaPlugin, ScriptModule, TokenLocation, VMError, compile_effect,
    compile_formula, compile_module,
    scripted::{self, ScriptedFields},
};

/// What `ring` has done to an entity: the counts it was given, in order.
#[derive(Component, Default)]
struct Rung(Vec<i32>);

/// `ring(target, times)`, a host command.
fn ring(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let target: Entity = ctx.arg()?;
    let times: i32 = ctx.arg()?;
    ctx.queue(move |world: &mut World| {
        world.get_mut::<Rung>(target).unwrap().0.push(times);
    })
}

fn add_ring(host: &mut HostState) {
    let param = |name: &str, ty| HostParam {
        name: name.into(),
        ty,
    };
    host.add_command(
        "ring",
        ring,
        vec![
            param("target", ExprType::Entity),
            param("times", ExprType::I32),
        ],
    );
}

fn host() -> HostState {
    let mut host = HostState::new();
    add_ring(&mut host);
    host
}

const BELLS: &str = r#"
    pub action peal(times: i32) { ring(self, times); knell() }
    action knell() { ring(self, 100) }
    pub action toll() { if loud() { peal(1) } }
    pub fn loud() -> bool { true }
"#;

/// Finds `BELLS` as `village/bells.saga`.
struct Bells<'h>(&'h HostState);

impl ModuleResolver for Bells<'_> {
    async fn resolve(
        &mut self,
        location: TokenLocation,
        _package: Option<&str>,
        path: &str,
    ) -> Result<Arc<ScriptModule>, CompilationError> {
        if path != "village/bells.saga" {
            let missing = CompilationError::UnresolvedImport(location, path.into(), String::new());
            return Err(missing);
        }
        compile_module(path, BELLS, self.0, &mut NoImports)
            .await
            .map(ScriptModule::share)
    }
}

fn effect(src: &str, host: &HostState) -> Result<ScriptModule, CompilationError> {
    let mut resolver = Bells(host);
    future::block_on(compile_effect(
        "a.dialogue.md",
        src,
        host,
        &mut resolver,
        &[],
    ))
}

fn module(src: &str, host: &HostState) -> Result<ScriptModule, CompilationError> {
    future::block_on(compile_module("top.saga", src, host, &mut Bells(host)))
}

#[test]
fn an_effect_calls_an_action_by_its_full_name() {
    let host = host();
    let module = effect(
        "ring(self, 1); package::village::bells::peal(2); ring(self, 3)",
        &host,
    )
    .unwrap();
    let mut world = World::new();
    let owner = world.spawn(Rung::default()).id();
    let effects = module.run_effect(&world, &host, owner, 0).unwrap();
    assert!(world.get::<Rung>(owner).unwrap().0.is_empty(), "buffered");
    effects.apply(&mut world);
    // The action's writes stand among its caller's, in order.
    assert_eq!(world.get::<Rung>(owner).unwrap().0, [1, 2, 100, 3]);
}

#[test]
fn an_action_calls_imported_actions_and_runs_by_name() {
    let host = host();
    let module = module(
        "import package::village::bells::{peal}; import package::village::bells;
         pub action both() { peal(1); bells::toll() }
         action hidden() { }
         pub action needs(times: i32) { }
         pub fn pure() { }",
        &host,
    )
    .unwrap();
    let mut world = World::new();
    let owner = world.spawn(Rung::default()).id();
    let run = |world: &World, name: &str| module.run_action(world, &host, owner, name);
    run(&world, "both").unwrap().apply(&mut world);
    assert_eq!(world.get::<Rung>(owner).unwrap().0, [1, 100, 1, 100]);
    for name in ["hidden", "pure", "absent"] {
        let err = run(&world, name).unwrap_err();
        assert!(matches!(err, VMError::MissingFunction(_)), "{name}: {err}");
    }
    assert!(matches!(
        run(&world, "needs").unwrap_err(),
        VMError::IncorrectParamCount(..)
    ));
}

#[test]
fn only_effects_and_actions_call_actions() {
    let host = host();
    let formula = |src: &str| {
        let mut resolver = Bells(&host);
        future::block_on(compile_formula(
            "a.dialogue.md",
            src,
            &host,
            &mut resolver,
            ExprType::Boolean,
            &[],
        ))
    };
    formula("package::village::bells::loud()").unwrap();
    let err = formula("package::village::bells::toll(); true").unwrap_err();
    assert_eq!(err.to_string(), "Only an effect may call toll");

    let hint = ": f is a pure function; declare it an `action` to let it change the world";
    for (src, callee) in [
        ("action a() { } fn f() { a() }", "a"),
        (
            "import package::village::bells::{toll}; fn f() { toll() }",
            "toll",
        ),
        (
            "import package::village::bells; fn f() { bells::toll() }",
            "toll",
        ),
    ] {
        let err = module(src, &host).unwrap_err();
        let message = format!("Only an effect may call {callee}{hint}");
        assert_eq!(err.to_string(), message, "{src}");
    }
}

#[test]
fn bad_calls_by_full_name_are_errors() {
    let host = host();
    for (src, message) in [
        (
            "package::village::bells::knell()",
            "'knell' is private to its module",
        ),
        (
            "package::village::bells::missing()",
            "Can't find the name 'missing' in this scope",
        ),
        (
            "package::village::gongs::toll()",
            "Cannot import 'village/gongs.saga'",
        ),
        (
            "package::village::bells::peal()",
            "Function expects 1 arguments, got 0",
        ),
    ] {
        let err = effect(src, &host).unwrap_err();
        assert_eq!(err.to_string(), message, "{src}");
    }
    // Nothing would take an action's result.
    assert!(module("action a() -> i32 { 1 }", &host).is_err());
}

#[test]
fn functions_and_actions_read_scripted_aspects() {
    let host = host();
    let module = module(
        "#[accessor(lock)] aspect Lock for Door { state locked: bool = false }
         #[accessor(bell)] aspect Bell for Door { state times: i32 = 0 }
         fn shut() -> bool { self.lock.locked }
         pub action sound() { if shut() { ring(self, self.bell.times) } }",
        &host,
    )
    .unwrap()
    .share();
    let mut world = World::new();
    let owner = world.spawn(Rung::default()).id();
    let states: [Box<dyn Reflect>; 2] = [Box::new(true), Box::new(7)];
    for (decl, state) in module.aspects().iter().zip(states) {
        scripted::insert(
            &mut world.entity_mut(owner),
            ScriptedFields::new(decl.clone(), true, vec![state]).unwrap(),
        );
    }
    let effects = module.run_action(&world, &host, owner, "sound").unwrap();
    effects.apply(&mut world);
    assert_eq!(world.get::<Rung>(owner).unwrap().0, [7]);
}

#[test]
fn run_action_loads_its_module_and_runs_once() {
    let dir = Dir::default();
    dir.insert_asset(Path::new("village/bells.saga"), BELLS.as_bytes().to_vec());
    let mut app = App::new();
    app.add_plugins(TaskPoolPlugin::default())
        .register_asset_source(
            "mem",
            AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: dir.clone() })),
        )
        .add_plugins((AssetPlugin::default(), SagaPlugin));
    add_ring(&mut app.world_mut().resource_mut::<SagaHostBuilder>().0);
    app.finish();

    // A first segment other than `package` is an asset source.
    for (action, rung) in [
        ("mem::village::bells::toll", vec![1, 100]),
        ("mem::village::bells::knell", vec![]),
        ("mem::village::gongs::toll", vec![]),
        ("toll", vec![]),
    ] {
        let mut request = RunAction::default();
        request.action = action.into();
        let entity = app.world_mut().spawn((Rung::default(), request)).id();
        for _ in 0..500 {
            app.update();
            if app.world().get::<RunAction>(entity).is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(app.world().get::<RunAction>(entity).is_none(), "{action}");
        app.update();
        assert_eq!(app.world().get::<Rung>(entity).unwrap().0, rung, "{action}");
    }
}
