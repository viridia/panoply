//! Quests as they run: moved by actions and by conditions, entering each stage once.

use std::{path::Path, sync::Arc, time::Duration};

use bevy::{
    asset::io::{
        AssetSourceBuilder,
        memory::{Dir, MemoryAssetReader},
    },
    prelude::*,
};
use panoply_quests::{
    PanoplyQuestsPlugin, QuestProgress, quest_fact, quest_stage, run_quest_action, spawn_quest,
};
use panoply_saga::{
    ExprType, HostParam, InvocationContext, Reactions, SagaHostBuilder, SagaPlugin,
    ScriptModuleAsset, VMError, quest::QuestDecl,
};

const COMMON: &str = "pub action reward(amount: i32) { note(amount) }";

/// Each `on enter` notes its stage.
const LUNCH: &str = r#"
    import package::common::{reward};

    quest FreeLunch {
        title: "A Free Lunch",
        description: "The guardsman has not eaten.",

        derived can_deliver = stage == Found;

        action accept { stage = Accepted }
        action deliver { if can_deliver { stage = Done } }
        action give_up { stage = Starved }

        stages {
            Accepted {
                on enter { note(1) }
                next: Found when has_lunch(),
            }
            Found { on enter { note(2) } }
            #[complete]
            Done { on enter { reward(100) } }
            #[fail]
            Starved { on enter { note(-1) } }
        }
    }
"#;

/// The first stage's `on enter` fails, and each condition holds from the start.
const HASTY: &str = r#"
    quest Hasty {
        title: "Hasty",
        description: "It cannot wait.",
        action start { stage = First }
        stages {
            First { on enter { note(1 / zero()) } next: Second when true }
            Second { on enter { note(2) } next: Third when true, next: First when true }
            Third { on enter { note(3) } }
        }
    }
    fn zero() -> i32 { 0 }
"#;

/// What `has_lunch()` returns.
#[derive(Resource, Default)]
struct Lunch(bool);

/// What `note(value)` was called with, in order.
#[derive(Resource, Default)]
struct Notes(Vec<i32>);

fn has_lunch(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let lunch = ctx.resource::<Lunch>().is_some_and(|lunch| lunch.0);
    ctx.ret(lunch)
}

fn note(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let value: i32 = ctx.arg()?;
    ctx.queue(move |world: &mut World| world.resource_mut::<Notes>().0.push(value))
}

/// An app with the one quest `src` declares, unstarted.
fn app_with(src: &str) -> (App, Entity) {
    let dir = Dir::default();
    dir.insert_asset(Path::new("common.saga"), COMMON.as_bytes().to_vec());
    dir.insert_asset(Path::new("quest.saga"), src.as_bytes().to_vec());
    let mut app = App::new();
    app.add_plugins(TaskPoolPlugin::default())
        .register_asset_source(
            "mem",
            AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: dir.clone() })),
        )
        .add_plugins((AssetPlugin::default(), SagaPlugin, PanoplyQuestsPlugin))
        .init_resource::<Lunch>()
        .init_resource::<Notes>();
    let host = &mut app.world_mut().resource_mut::<SagaHostBuilder>().0;
    host.add_function("has_lunch", has_lunch, Vec::new(), ExprType::Boolean);
    let value = HostParam {
        name: "value".into(),
        ty: ExprType::I32,
    };
    host.add_command("note", note, vec![value]);
    app.finish();

    let handle: Handle<ScriptModuleAsset> = app
        .world()
        .resource::<AssetServer>()
        .load("mem://quest.saga");
    for _ in 0..500 {
        app.update();
        let modules = app.world().resource::<Assets<ScriptModuleAsset>>();
        if let Some(asset) = modules.get(&handle) {
            let quest: Arc<QuestDecl> = asset.module.quests()[0].clone();
            let entity = spawn_quest(app.world_mut(), &quest).unwrap();
            return (app, entity);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("quest.saga did not load");
}

fn act(app: &mut App, quest: Entity, action: &str) {
    run_quest_action(app.world_mut(), quest, action).unwrap();
}

/// The name of the quest's stage, empty while unstarted.
fn stage(app: &App, entity: Entity) -> String {
    let stage = quest_stage(app.world(), entity).unwrap();
    let quest = app.world().get::<QuestProgress>(entity).unwrap().quest();
    quest
        .stage(stage)
        .map_or(String::new(), |stage| stage.name.to_string())
}

/// Which of the quest's facts hold, of the built-in ones and `can_deliver`.
fn facts(app: &App, quest: Entity) -> Vec<&'static str> {
    ["unstarted", "active", "completed", "failed", "can_deliver"]
        .into_iter()
        .filter(|fact| quest_fact(app.world(), quest, fact).unwrap())
        .collect()
}

fn notes(app: &App) -> &[i32] {
    &app.world().resource::<Notes>().0
}

fn cells(app: &App) -> usize {
    app.world().resource::<Reactions>().reads().cells
}

#[test]
fn a_quest_advances_by_actions_and_conditions() {
    let (mut app, quest) = app_with(LUNCH);
    app.update();
    assert_eq!(facts(&app, quest), ["unstarted"]);
    assert_eq!(cells(&app), 0);

    act(&mut app, quest, "accept");
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(stage(&app, quest), "Accepted");
    assert_eq!(facts(&app, quest), ["active"]);
    // Entered once, however long it lasts, and waiting on its one condition.
    assert_eq!((notes(&app), cells(&app)), (&[1][..], 1));
    // Not yet: the action's own condition refuses it.
    act(&mut app, quest, "deliver");
    app.update();
    assert_eq!(stage(&app, quest), "Accepted");

    app.world_mut().resource_mut::<Lunch>().0 = true;
    app.update();
    assert_eq!(stage(&app, quest), "Found");
    assert_eq!(facts(&app, quest), ["active", "can_deliver"]);
    assert_eq!((notes(&app), cells(&app)), (&[1, 2][..], 0));

    // The last `on enter` calls an imported action.
    act(&mut app, quest, "deliver");
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(facts(&app, quest), ["completed"]);
    assert_eq!(notes(&app), [1, 2, 100]);
}

#[test]
fn an_action_wins_over_a_condition_in_its_frame() {
    let (mut app, quest) = app_with(LUNCH);
    act(&mut app, quest, "accept");
    app.update();
    app.world_mut().resource_mut::<Lunch>().0 = true;
    act(&mut app, quest, "give_up");
    app.update();
    app.update();
    assert_eq!(facts(&app, quest), ["failed"]);
    assert_eq!(notes(&app), [1, -1]);
}

#[test]
fn a_quest_takes_one_stage_a_frame_past_a_failing_hook() {
    let (mut app, quest) = app_with(HASTY);
    act(&mut app, quest, "start");
    let mut seen = Vec::new();
    for _ in 0..4 {
        app.update();
        seen.push(stage(&app, quest));
    }
    // Of two conditions that hold, the first written wins.
    assert_eq!(seen, ["First", "Second", "Third", "Third"]);
    assert_eq!(notes(&app), [2, 3]);
}

#[test]
fn a_despawned_quest_takes_its_cells() {
    let (mut app, quest) = app_with(LUNCH);
    act(&mut app, quest, "accept");
    app.update();
    assert_eq!(cells(&app), 1);
    app.world_mut().despawn(quest);
    assert_eq!(cells(&app), 0);
    app.update();
}

#[test]
fn unknown_members_are_errors() {
    let (mut app, quest) = app_with(LUNCH);
    let world = app.world_mut();
    // An action is no fact, nor a fact an action.
    let missing = |err| matches!(err, VMError::MissingFunction(_));
    assert!(missing(quest_fact(world, quest, "accept").unwrap_err()));
    assert!(missing(
        run_quest_action(world, quest, "can_deliver").unwrap_err()
    ));
    let other = world.spawn_empty().id();
    let err = run_quest_action(world, other, "accept").unwrap_err();
    assert_eq!(err, VMError::MissingComponent("QuestProgress"));
    assert_eq!(quest_stage(world, other), None);
}
