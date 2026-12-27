//! The lines quests add to the actors that play their roles
//! ([Exemplars.md](../../../docs/Exemplars.md), Dialogue and remarks).

use bevy::prelude::*;
use panoply_precinct::InstanceLabel;
use panoply_saga::quest::{QuestInstance, RunningQuests};

use crate::DialogueSet;

/// A running quest's lines, loaded: for each role, its actor's label and the sets it adds.
#[derive(Component)]
pub(crate) struct RoleLines(Vec<(String, Vec<Handle<DialogueSet>>)>);

/// Loads the lines of each quest that starts running or is edited.
pub(crate) fn load_role_lines(
    mut commands: Commands,
    quests: Query<(Entity, &QuestInstance), Changed<QuestInstance>>,
    server: Res<AssetServer>,
) {
    for (entity, instance) in &quests {
        let roles = instance.quest().roles.iter().map(|role| {
            let sets = role.lines.iter().map(|set| server.load(set.clone()));
            (role.label.clone(), sets.collect())
        });
        commands.entity(entity).insert(RoleLines(roles.collect()));
    }
}

/// The sets running quests add to `speaker`, by its label, the quests in order of accessor.
pub(crate) fn role_sets(world: &World, speaker: Entity) -> Vec<Handle<DialogueSet>> {
    let (Some(label), Some(running)) = (
        world.get::<InstanceLabel>(speaker),
        world.get_resource::<RunningQuests>(),
    ) else {
        return Vec::new();
    };
    running
        .iter()
        .filter_map(|(_, quest)| world.get::<RoleLines>(quest))
        .flat_map(|lines| &lines.0)
        .filter(|(actor, _)| **actor == *label.0)
        .flat_map(|(_, sets)| sets.iter().cloned())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{path::Path, sync::mpsc, time::Duration};

    use bevy::asset::io::{
        memory::{Dir, MemoryAssetReader},
        AssetSourceBuilder, AssetSourceEvent, AssetSourceId, AssetWatcher,
    };
    use panoply_actors::Talk;
    use panoply_quests::{quest_stage, PanoplyQuestsPlugin};
    use panoply_saga::{
        ExprType, InvocationContext, QuestIndex, SagaHost, SagaHostBuilder, SagaPlugin, VMError,
    };

    use super::*;
    use crate::{
        choose, choose_exit,
        format::{icon_path, DEFAULT_ICON},
        open_conversation, DialogueFile, DialogueLoader, Dialogues, OpenConversation,
    };

    const LUNCH: &str = r#"
        #[accessor(free_lunch)]
        quest FreeLunch {
            title: "A Free Lunch",
            description: "The guardsman has not eaten.",
            role guard = actor("lunch-guard") { lines: ["dialogue/lunch.dialogue.md#Guard"] }

            derived can_deliver = stage == Found;
            action accept { stage = Accepted }
            action deliver { if can_deliver { stage = Done } }

            stages {
                Accepted { next: Found when has_lunch() }
                Found { }
                #[complete]
                Done { }
            }
        }
    "#;

    const LINES: &str = "# Guard {#Guard}

## @intro

```
when: !quests.free_lunch.completed
```

I am starving.

## @start

> I will find your lunch.

```
when: quests.free_lunch.unstarted
effect: quests.free_lunch.accept()
```

You are a friend.

> Here is your lunch.

```
when: quests.free_lunch.can_deliver
effect: quests.free_lunch.deliver()
order: 0
```

Bless you!
";

    /// What any guard says.
    const VILLAGE: &str = "# Guard {#Guard}

## @intro

Move along.

## @start

> Who are you?

A guard.
";

    /// What `has_lunch()` returns.
    #[derive(Resource, Default)]
    struct Lunch(bool);

    fn has_lunch(ctx: &mut InvocationContext) -> Result<(), VMError> {
        let lunch = ctx.resource::<Lunch>().is_some_and(|lunch| lunch.0);
        ctx.ret(lunch)
    }

    /// Saves a file, as an editor would, for the app to notice.
    type SaveFile = Box<dyn Fn(&str, &str)>;

    /// An app with the quest `quest` and the lines `lines`, which notices when a file is saved.
    fn app(quest: &str, lines: &str) -> (App, SaveFile) {
        struct FakeWatcher;
        impl AssetWatcher for FakeWatcher {}

        let dir = Dir::default();
        let icon = icon_path(DEFAULT_ICON);
        for (path, text) in [
            (
                QuestIndex::PATH,
                r#"{ "free_lunch": "quests/free_lunch.saga" }"#,
            ),
            ("quests/free_lunch.saga", quest),
            ("dialogue/lunch.dialogue.md", lines),
            ("dialogue/village.dialogue.md", VILLAGE),
            (icon.as_str(), ""),
        ] {
            dir.insert_asset(Path::new(path), text.as_bytes().to_vec());
        }
        let reader = MemoryAssetReader { root: dir.clone() };
        let (watch, watching) = mpsc::channel();
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default())
            .register_asset_source(
                AssetSourceId::Default,
                AssetSourceBuilder::new(move || Box::new(reader.clone())).with_watcher(
                    move |events| {
                        watch.send(events).unwrap();
                        Some(Box::new(FakeWatcher))
                    },
                ),
            )
            .add_plugins((
                AssetPlugin {
                    watch_for_changes_override: Some(true),
                    ..default()
                },
                SagaPlugin,
                PanoplyQuestsPlugin,
            ))
            .init_resource::<Lunch>();
        let host = app.world().resource::<SagaHost>().clone();
        app.init_asset::<DialogueFile>()
            .init_asset::<DialogueSet>()
            .register_asset_loader(DialogueLoader { host })
            .add_systems(Update, load_role_lines);
        let host = &mut app.world_mut().resource_mut::<SagaHostBuilder>().0;
        host.add_function("has_lunch", has_lunch, Vec::new(), ExprType::Boolean);
        app.finish();

        let events = watching.try_recv().unwrap();
        let save = move |path: &str, text: &str| {
            dir.insert_asset(Path::new(path), text.as_bytes().to_vec());
            let event = AssetSourceEvent::ModifiedAsset(path.into());
            events.send_blocking(event).unwrap();
        };
        (app, Box::new(save))
    }

    /// Updates `app` until the dialogue set `path` has loaded, if it does within a second.
    fn set_loads(app: &mut App, path: &str) -> bool {
        let handle: Handle<DialogueSet> =
            app.world().resource::<AssetServer>().load(path.to_string());
        for _ in 0..500 {
            app.update();
            let sets = app.world().resource::<Assets<DialogueSet>>();
            if sets.contains(&handle) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    /// Updates `app` until its quest runs and the lines of its roles have loaded.
    fn run_quest_and_lines(app: &mut App) {
        for _ in 0..500 {
            app.update();
            let world = app.world();
            let sets = world.resource::<Assets<DialogueSet>>();
            let quest = world.resource::<RunningQuests>().get("free_lunch");
            if let Some(lines) = quest.and_then(|quest| world.get::<RoleLines>(quest)) {
                if lines
                    .0
                    .iter()
                    .all(|(_, l)| l.iter().all(|h| sets.contains(h)))
                {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("The quest or its lines did not load");
    }

    /// A guard with the village's lines.
    fn guard(app: &mut App) -> Entity {
        assert!(set_loads(app, "dialogue/village.dialogue.md#Guard"));
        let village = app
            .world()
            .resource::<AssetServer>()
            .load("dialogue/village.dialogue.md#Guard");
        let dialogues = Dialogues {
            sets: Vec::new(),
            handles: vec![village],
        };
        app.world_mut()
            .spawn((dialogues, Talk { asked: true }))
            .id()
    }

    fn talk_to(app: &mut App, speaker: Entity) {
        let host = app.world().resource::<SagaHost>().clone();
        assert!(open_conversation(app.world_mut(), host.get(), speaker));
    }

    /// Chooses the option whose caption is `caption`.
    fn say(app: &mut App, caption: &str) {
        let index = captions(app).iter().position(|c| c == caption).unwrap();
        let host = app.world().resource::<SagaHost>().clone();
        choose(app.world_mut(), host.get(), index);
    }

    fn leave(app: &mut App) {
        let host = app.world().resource::<SagaHost>().clone();
        choose_exit(app.world_mut(), host.get());
    }

    fn captions(app: &App) -> Vec<String> {
        let open = app.world().resource::<OpenConversation>();
        open.options
            .iter()
            .filter_map(|shown| shown.option.caption.clone())
            .collect()
    }

    fn spoken(app: &App) -> Vec<String> {
        app.world().resource::<OpenConversation>().lines.clone()
    }

    fn stage(app: &App) -> i32 {
        let quests = app.world().resource::<RunningQuests>();
        let quest = quests.get("free_lunch").unwrap();
        quest_stage(app.world(), quest).unwrap().0
    }

    /// A quest from its offer to its end, by nothing but what the player says and the world does.
    #[test]
    fn dialogue_starts_and_completes_a_quest() {
        let (mut app, _) = app(LUNCH, LINES);
        let speaker = guard(&mut app);
        let label = InstanceLabel("lunch-guard".into());
        app.world_mut().entity_mut(speaker).insert(label);
        run_quest_and_lines(&mut app);

        // The quest's greeting comes before the village's, and its options after.
        talk_to(&mut app, speaker);
        assert_eq!(spoken(&app), ["I am starving."]);
        assert_eq!(
            captions(&app),
            ["Who are you?", "I will find your lunch.", "Goodbye."]
        );
        // Accepting it withdraws the offer at once, before any frame passes.
        say(&mut app, "I will find your lunch.");
        assert_eq!(stage(&app), 1);
        assert_eq!(spoken(&app), ["You are a friend."]);
        assert_eq!(captions(&app), ["Who are you?", "Goodbye."]);
        leave(&mut app);

        // Finding the lunch advances the quest, with no one talking.
        app.update();
        assert_eq!(stage(&app), 1);
        app.world_mut().resource_mut::<Lunch>().0 = true;
        app.update();
        assert_eq!(stage(&app), 2);

        // Its `order` lists it before the village's options.
        talk_to(&mut app, speaker);
        assert_eq!(
            captions(&app),
            ["Here is your lunch.", "Who are you?", "Goodbye."]
        );
        say(&mut app, "Here is your lunch.");
        assert_eq!(stage(&app), 3);
        assert_eq!(spoken(&app), ["Bless you!"]);
        leave(&mut app);
        app.update();

        talk_to(&mut app, speaker);
        assert_eq!(spoken(&app), ["Move along."]);
        assert_eq!(captions(&app), ["Who are you?", "Goodbye."]);
    }

    #[test]
    fn a_role_is_played_only_by_the_actor_with_its_label() {
        let (mut app, _) = app(LUNCH, LINES);
        run_quest_and_lines(&mut app);
        for label in [None, Some("night-guard")] {
            let speaker = guard(&mut app);
            if let Some(label) = label {
                let label = InstanceLabel(label.into());
                app.world_mut().entity_mut(speaker).insert(label);
            }
            talk_to(&mut app, speaker);
            assert_eq!(spoken(&app), ["Move along."]);
            assert_eq!(captions(&app), ["Who are you?", "Goodbye."]);
            leave(&mut app);
        }
    }

    /// Lines that name a quest which does not compile are not loaded, nor are misspelt ones, and
    /// both come back when what is wrong is fixed, whichever file that is in.
    #[test]
    fn lines_return_once_their_quest_or_their_spelling_is_fixed() {
        const SET: &str = "dialogue/lunch.dialogue.md#Guard";
        let broken = LUNCH.replace("stage == Found", "stage == Fuond");
        let (mut broken, save) = app(&broken, LINES);
        assert!(!set_loads(&mut broken, SET));
        save("quests/free_lunch.saga", LUNCH);
        assert!(set_loads(&mut broken, SET));

        let misspelt = LINES.replace("free_lunch.unstarted", "free_lnch.unstarted");
        let (mut misspelt, save) = app(LUNCH, &misspelt);
        assert!(!set_loads(&mut misspelt, SET));
        save("dialogue/lunch.dialogue.md", LINES);
        assert!(set_loads(&mut misspelt, SET));
    }
}
