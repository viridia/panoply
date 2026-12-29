//! Quests as they run: loaded from the index, moved by actions and by conditions, entering each
//! stage once, and going on from where they were when their files are edited.

use std::{path::Path, sync::mpsc, time::Duration};

use bevy::{
    asset::io::{
        AssetSourceBuilder, AssetSourceEvent, AssetSourceId, AssetWatcher,
        memory::{Dir, MemoryAssetReader},
    },
    prelude::*,
};
use panoply_core::ResetWorld;
use panoply_quests::{PanoplyQuestsPlugin, quest_fact, quest_stage, run_quest_action};
use panoply_saga::{
    ExprType, HostParam, InvocationContext, QuestIndex, Reactions, SagaHostBuilder, SagaPlugin,
    VMError,
    quest::{QuestInstance, RunningQuests},
};

const COMMON: &str = "pub action reward(amount: i32) { note(amount) }";

/// Each `on enter` notes its stage.
const LUNCH: &str = r#"
    import package::common::{reward};

    #[accessor(quest)]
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
    #[accessor(quest)]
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

/// Saves a file, as an editor would, for the app to notice.
type SaveFile = Box<dyn Fn(&str, &str)>;

/// An app whose assets are `files` and `common.saga`, which notices when one is saved.
fn app_of(files: &[(&str, &str)]) -> (App, SaveFile) {
    struct FakeWatcher;
    impl AssetWatcher for FakeWatcher {}

    let dir = Dir::default();
    for (path, text) in files.iter().chain(&[("common.saga", COMMON)]) {
        dir.insert_asset(Path::new(path), text.as_bytes().to_vec());
    }
    let reader = MemoryAssetReader { root: dir.clone() };
    let (watch, watching) = mpsc::channel();
    let mut app = App::new();
    app.add_plugins(TaskPoolPlugin::default())
        .register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || Box::new(reader.clone())).with_watcher(move |events| {
                watch.send(events).unwrap();
                Some(Box::new(FakeWatcher))
            }),
        )
        .add_plugins((
            AssetPlugin {
                watch_for_changes_override: Some(true),
                ..default()
            },
            SagaPlugin,
            PanoplyQuestsPlugin,
        ))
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

    let events = watching.try_recv().unwrap();
    let save = move |path: &str, text: &str| {
        dir.insert_asset(Path::new(path), text.as_bytes().to_vec());
        let event = AssetSourceEvent::ModifiedAsset(path.into());
        events.send_blocking(event).unwrap();
    };
    (app, Box::new(save))
}

/// Updates `app` until `done`.
fn wait(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..500 {
        app.update();
        if done(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("waited too long for {what}");
}

fn running(app: &App, accessor: &str) -> Option<Entity> {
    app.world().resource::<RunningQuests>().get(accessor)
}

/// Updates `app` until its quest `quest` is as another load of its module declared it.
fn wait_for_edit(app: &mut App, quest: Entity) {
    let declared = |app: &App| {
        let instance = app.world().get::<QuestInstance>(quest).unwrap();
        std::sync::Arc::as_ptr(instance.quest())
    };
    // Held, so that the new declaration cannot be allocated where it was.
    let _old = app.world().get::<QuestInstance>(quest).unwrap().clone();
    let before = declared(app);
    wait(app, "the edit", |app| declared(app) != before);
}

const INDEX: &str = r#"{ "quest": "quest.saga" }"#;

/// An app with the one quest `src` declares, unstarted.
fn app_with(src: &str) -> (App, Entity, SaveFile) {
    let (mut app, save) = app_of(&[(QuestIndex::PATH, INDEX), ("quest.saga", src)]);
    wait(&mut app, "the quest", |app| running(app, "quest").is_some());
    let quest = running(&app, "quest").unwrap();
    (app, quest, save)
}

fn act(app: &mut App, quest: Entity, action: &str) {
    run_quest_action(app.world_mut(), quest, action).unwrap();
}

/// The name of the quest's stage, empty while unstarted.
fn stage(app: &App, entity: Entity) -> String {
    let stage = quest_stage(app.world(), entity).unwrap();
    let instance = app.world().get::<QuestInstance>(entity).unwrap();
    instance
        .quest()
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
    let (mut app, quest, _) = app_with(LUNCH);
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
    let (mut app, quest, _) = app_with(LUNCH);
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
    let (mut app, quest, _) = app_with(HASTY);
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
fn a_quest_dropped_from_the_index_goes_with_its_cells() {
    let (mut app, quest, save) = app_with(LUNCH);
    act(&mut app, quest, "accept");
    app.update();
    assert_eq!(cells(&app), 1);
    save(QuestIndex::PATH, "{}");
    wait(&mut app, "the quest to go", |app| {
        running(app, "quest").is_none()
    });
    assert!(app.world().get_entity(quest).is_err());
    assert_eq!(cells(&app), 0);
    app.update();
}

#[test]
fn an_edited_quest_goes_on_from_its_stage() {
    let (mut app, quest, save) = app_with(LUNCH);
    act(&mut app, quest, "accept");
    app.update();
    assert_eq!((notes(&app), cells(&app)), (&[1][..], 1));

    // A stage before the quest's, which is now the second.
    let edited = LUNCH.replace("stages {", "stages { Asked { next: Accepted when true }");
    save("quest.saga", &edited);
    wait_for_edit(&mut app, quest);
    assert_eq!(running(&app, "quest"), Some(quest));
    assert_eq!(quest_stage(app.world(), quest).unwrap().0, 2);
    assert_eq!(stage(&app, quest), "Accepted");
    app.update();
    // It was there already, so its `on enter` has not run again, and it watches what it did.
    assert_eq!((notes(&app), cells(&app)), (&[1][..], 1));
    app.world_mut().resource_mut::<Lunch>().0 = true;
    app.update();
    assert_eq!(stage(&app, quest), "Found");
    assert_eq!(notes(&app), [1, 2]);

    // The stage gone, the quest starts again, under a new name of its own.
    let without = edited
        .replace("Found", "Fetched")
        .replace("quest FreeLunch", "quest Lunch");
    save("quest.saga", &without);
    wait_for_edit(&mut app, quest);
    app.update();
    assert_eq!(facts(&app, quest), ["unstarted"]);
    assert_eq!((notes(&app), cells(&app)), (&[1, 2][..], 0));
    act(&mut app, quest, "accept");
    app.update();
    assert_eq!(stage(&app, quest), "Accepted");
}

/// An edit that lands between an action and the pass that enters its stage does not lose the
/// stage's `on enter`.
#[test]
fn a_stage_not_yet_entered_is_entered_after_an_edit() {
    let (mut app, quest, _) = app_with(LUNCH);
    act(&mut app, quest, "accept");
    let same = app.world().get::<QuestInstance>(quest).unwrap();
    let same = same.quest().clone();
    panoply_quests::run_quest(app.world_mut(), same).unwrap();
    app.update();
    assert_eq!(stage(&app, quest), "Accepted");
    assert_eq!(notes(&app), [1]);
}

#[test]
fn a_reset_makes_a_quest_unstarted() {
    let (mut app, quest, _) = app_with(LUNCH);
    act(&mut app, quest, "accept");
    app.update();
    assert_eq!((stage(&app, quest).as_str(), cells(&app)), ("Accepted", 1));

    app.world_mut().trigger(ResetWorld);
    app.update();
    let again = running(&app, "quest").unwrap();
    assert_eq!(facts(&app, again), ["unstarted"]);
    assert_eq!(cells(&app), 0);
    // It can be done again from the start.
    act(&mut app, again, "accept");
    app.update();
    assert_eq!(stage(&app, again), "Accepted");
    assert_eq!(notes(&app), [1, 1]);
}

/// A module that fails, or lacks the quest the index says it has, costs only its quest, which
/// runs once it is fixed.
#[test]
fn a_broken_quest_costs_only_itself() {
    let index =
        r#"{ "quest": "quest.saga", "broken": "broken.saga", "misnamed": "misnamed.saga" }"#;
    let (mut app, save) = app_of(&[
        (QuestIndex::PATH, index),
        ("quest.saga", LUNCH),
        ("broken.saga", "quest"),
        ("misnamed.saga", HASTY),
    ]);
    wait(&mut app, "the quest", |app| running(app, "quest").is_some());
    for _ in 0..50 {
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(running(&app, "broken"), None);
    assert_eq!(running(&app, "misnamed"), None);
    for name in ["broken", "misnamed"] {
        let fixed = HASTY.replace("accessor(quest)", &format!("accessor({name})"));
        save(&format!("{name}.saga"), &fixed);
        wait(&mut app, name, |app| running(app, name).is_some());
    }
}

#[test]
fn unknown_members_are_errors() {
    let (mut app, quest, _) = app_with(LUNCH);
    let world = app.world_mut();
    // An action is no fact, nor a fact an action.
    let missing = |err| matches!(err, VMError::MissingFunction(_));
    assert!(missing(quest_fact(world, quest, "accept").unwrap_err()));
    assert!(missing(
        run_quest_action(world, quest, "can_deliver").unwrap_err()
    ));
    let other = world.spawn_empty().id();
    let err = run_quest_action(world, other, "accept").unwrap_err();
    assert_eq!(err, VMError::MissingComponent("QuestInstance"));
    assert_eq!(quest_stage(world, other), None);
}
