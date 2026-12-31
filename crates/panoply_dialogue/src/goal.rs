//! `Conversation`, the scoped goal that holds an actor in conversation with the player.

use bevy::prelude::*;
use panoply_goals::{Goal, GoalContext, GoalEval, GoalLane, GoalOutcome, Subgoals};
use panoply_saga::SagaHost;

use crate::{end_conversation, open_conversation, OpenConversation};

/// Opens a conversation with its actor as the speaker, runs its child while it is open, as a
/// gesture, and is satisfied once it has closed. Ending however it ends, pre-empted among them,
/// it ends the conversation, so the actor never keeps the screen. Fails if the actor has nothing
/// to say, or a conversation with someone else is under way.
///
/// Joins a conversation already open with its actor, so that another tree may have opened it: a
/// prisoner talks from his voice's tree, his body held, and once freed, his body's `Converse` turns
/// him to the player and gestures for the rest of it.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(ConversationState, GoalEval = GoalEval::of::<Conversation>())]
pub struct Conversation;

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct ConversationState {
    /// The speaker, once the conversation has opened.
    pub speaker: Option<Entity>,
}

fn open_with(world: &World, speaker: Entity) -> bool {
    world
        .get_resource::<OpenConversation>()
        .is_some_and(|open| open.speaker == speaker)
}

impl Goal for Conversation {
    type State = ConversationState;
    // Its gesture is its child's: the conversation itself needs neither lane.
    const LANE: GoalLane = GoalLane::Derived;
    const STANDS: bool = true;

    fn evaluate(
        &self,
        state: &mut ConversationState,
        cx: &mut GoalContext,
        node: Entity,
    ) -> GoalOutcome {
        if state.speaker.is_none() {
            let Some(host) = cx.world.get_resource::<SagaHost>().cloned() else {
                return GoalOutcome::Failed;
            };
            if !open_with(cx.world, cx.actor) && !open_conversation(cx.world, host.get(), cx.actor)
            {
                return GoalOutcome::Failed;
            }
            state.speaker = Some(cx.actor);
        } else if !open_with(cx.world, cx.actor) {
            return GoalOutcome::Satisfied;
        }
        let child = cx
            .world
            .get::<Subgoals>(node)
            .and_then(|children| children.iter().next());
        match child.map(|child| cx.evaluate(child)) {
            Some(outcome) if outcome.running() => outcome,
            _ => GoalOutcome::Waiting,
        }
    }

    fn exit(world: &mut World, node: Entity) {
        let speaker = world
            .get::<ConversationState>(node)
            .and_then(|state| state.speaker);
        if speaker.is_some_and(|speaker| open_with(world, speaker)) {
            end_conversation(world);
        }
    }
}

/// The prisoner's own files (`behaviors/captive.saga`, his quest and its lines), run as the game
/// runs them, on an actor with a stand-in for the player's items.
#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use bevy::state::{app::StatesPlugin, state::StateTransition};
    use panoply_actors::{ActorMotion, PlayClip, Talk, TurnTo};
    use panoply_core::{GameMode, GameScreen};
    use panoply_exemplar::{Aspect, ScriptedAspect};
    use panoply_goals::PanoplyGoalsPlugin;
    use panoply_quests::{quest_fact, quest_stage, PanoplyQuestsPlugin};
    use panoply_saga::{
        quest::RunningQuests, ExprType, HostParam, InvocationContext, ReactionPass,
        SagaHostBuilder, SagaPlugin, ScriptModuleAsset, ScriptVm, StackValue, VMError,
    };

    use super::*;
    use crate::{choose, choose_exit, DialogueFile, DialogueLoader, DialogueSet, Dialogues};

    const QUEST: &str = "howling_in_the_hills";
    const HELP: &str = "You look like you could use some help.";
    const LOOK: &str = "I’ll look around for the key.";
    const FOUND: &str = "I found this key in the chest over there.";
    const WHY_ASK: &str = "Someone offers to unchain you and you stop to ask questions?";
    const MERCY: &str = "I felt bad seeing you all chained up like that.";

    /// Whether the player has the key.
    #[derive(Resource, Default)]
    struct HasKey(bool);

    /// What `player` reads.
    #[derive(Resource)]
    struct Player(Entity);

    fn has_item(ctx: &mut InvocationContext) -> Result<(), VMError> {
        let _holder: Entity = ctx.arg()?;
        let item: String = ctx.arg()?;
        let has_key = ctx.resource::<HasKey>().is_some_and(|key| key.0);
        ctx.ret(has_key && item.ends_with("#ManacleKey"))
    }

    fn take_item(ctx: &mut InvocationContext) -> Result<(), VMError> {
        ctx.queue(|world: &mut World| world.resource_mut::<HasKey>().0 = false)
    }

    fn never(ctx: &mut InvocationContext) -> Result<(), VMError> {
        ctx.ret(false)
    }

    fn read_player(vm: &mut ScriptVm) -> Result<StackValue, VMError> {
        Ok(StackValue::Entity(vm.world.resource::<Player>().0))
    }

    /// Updates `app` until `done`.
    fn wait(app: &mut App, what: &str, done: impl Fn(&World) -> bool) {
        for _ in 0..1000 {
            app.update();
            if done(app.world()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("waited too long for {what}");
    }

    /// An app in play with the game's assets, and the prisoner in it.
    fn app_with_prisoner() -> (App, Entity) {
        let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin {
                file_path: assets.to_string_lossy().into_owned(),
                ..default()
            },
            bevy::scene::ScenePlugin,
            StatesPlugin,
            SagaPlugin,
            PanoplyGoalsPlugin,
            PanoplyQuestsPlugin,
        ))
        .init_resource::<HasKey>()
        .init_resource::<Time<Virtual>>()
        .insert_state(GameMode::Play)
        .add_sub_state::<GameScreen>();
        let player = app.world_mut().spawn(GlobalTransform::from_xyz(5., 0., 0.));
        let player = player.id();
        app.insert_resource(Player(player));

        let param = |name: &str, ty| HostParam {
            name: name.into(),
            ty,
        };
        let item = || {
            vec![
                param("holder", ExprType::Entity),
                param("item", ExprType::String),
            ]
        };
        let mut counted = item();
        counted.push(param("count", ExprType::I32));
        let host = &mut app.world_mut().resource_mut::<SagaHostBuilder>().0;
        host.add_goal::<Conversation>("Conversation");
        host.add_global_prop("player", read_player, ExprType::Entity);
        host.add_function("has_item", has_item, item(), ExprType::Boolean);
        host.add_command("take_item", take_item, counted);
        host.add_function("in_combat", never, Vec::new(), ExprType::Boolean);
        panoply_actors::add_talk(host);
        panoply_actors::add_arrived(host);
        panoply_exemplar::add_interaction_fields(host);
        let host = app.world().resource::<SagaHost>().clone();
        app.init_asset::<DialogueFile>()
            .init_asset::<DialogueSet>()
            .register_asset_loader(DialogueLoader { host });
        app.finish();
        app.world_mut().run_schedule(StateTransition);

        let server = app.world().resource::<AssetServer>().clone();
        let modules: [Handle<ScriptModuleAsset>; 2] = [
            server.load("behaviors/captive.saga"),
            server.load("behaviors/standard.saga"),
        ];
        let sets: Vec<Handle<DialogueSet>> = vec![
            server.load("dialogue/shekku.dialogue.md#Shekku"),
            server.load("dialogue/howling_in_the_hills.dialogue.md#Prisoner"),
        ];
        wait(&mut app, "the prisoner's files", |world| {
            let loaded = world.resource::<Assets<ScriptModuleAsset>>();
            let lines = world.resource::<Assets<DialogueSet>>();
            modules.iter().all(|module| loaded.contains(module))
                && sets.iter().all(|set| lines.contains(set))
                && world.resource::<RunningQuests>().get(QUEST).is_some()
        });

        let packages = modules.map(|module| {
            let modules = app.world().resource::<Assets<ScriptModuleAsset>>();
            let module = modules.get(&module).unwrap().module.clone();
            assert!(module.disabled_aspects().is_empty());
            let registry = bevy::reflect::TypeRegistry::new();
            // Its module goes with it, which its formulas run in.
            let aspect = ScriptedAspect::new(&module.aspects()[0], &registry).unwrap();
            (module, aspect)
        });
        let dialogues = Dialogues {
            sets: Vec::new(),
            handles: sets,
        };
        let motion = ActorMotion::standing_at(Vec3::ZERO, 0.);
        let mut prisoner = app.world_mut().spawn((dialogues, Talk::default(), motion));
        for (_, package) in &packages {
            package.attach(&mut prisoner);
            package.attach_state(&mut prisoner);
        }
        for (_, package) in &packages {
            package.attached(&mut prisoner);
        }
        let prisoner = prisoner.id();
        app.world_mut().flush();
        // Formulas hold their modules weakly.
        app.insert_resource(Modules(packages.map(|(module, _)| module).to_vec()));
        react(&mut app);
        (app, prisoner)
    }

    #[derive(Resource)]
    #[expect(dead_code, reason = "held, not read")]
    struct Modules(Vec<std::sync::Arc<panoply_saga::ScriptModule>>);

    /// Runs the reaction pass twice, a quest that moved waking the goals that read it.
    fn react(app: &mut App) {
        for _ in 0..2 {
            app.world_mut().run_schedule(ReactionPass);
            app.world_mut().flush();
        }
    }

    fn ask_to_talk(app: &mut App, prisoner: Entity) {
        app.world_mut().get_mut::<Talk>(prisoner).unwrap().asked = true;
        react(app);
        assert!(open_with(app.world(), prisoner), "he did not answer");
    }

    fn captions(app: &App) -> Vec<String> {
        let open = app.world().resource::<OpenConversation>();
        open.options
            .iter()
            .filter_map(|shown| shown.option.caption.clone())
            .collect()
    }

    /// Chooses the option whose caption is `caption`.
    fn say(app: &mut App, caption: &str) {
        let shown = captions(app);
        let index = shown.iter().position(|c| c == caption);
        let index = index.unwrap_or_else(|| panic!("{caption:?} is not among {shown:?}"));
        let host = app.world().resource::<SagaHost>().clone();
        choose(app.world_mut(), host.get(), index);
        react(app);
    }

    fn leave(app: &mut App) {
        let host = app.world().resource::<SagaHost>().clone();
        choose_exit(app.world_mut(), host.get());
        react(app);
    }

    fn quest(app: &App) -> Entity {
        app.world().resource::<RunningQuests>().get(QUEST).unwrap()
    }

    fn stage(app: &App) -> i32 {
        quest_stage(app.world(), quest(app)).unwrap().0
    }

    fn freed(app: &App) -> bool {
        quest_fact(app.world(), quest(app), "completed").unwrap()
    }

    /// Whether the clip he plays is the one that hangs him in his manacles.
    fn hangs(app: &App, prisoner: Entity) -> bool {
        let clip = app.world().get::<PlayClip>(prisoner);
        clip.is_some_and(|play| play.clip == "Manacled")
    }

    #[test]
    fn he_hangs_and_talks_until_the_key_is_found_and_used() {
        let (mut app, prisoner) = app_with_prisoner();
        assert!(hangs(&app, prisoner));

        // Without the key, there is only the offer to look for it.
        ask_to_talk(&mut app, prisoner);
        assert!(hangs(&app, prisoner), "talking took him down");
        say(&mut app, HELP);
        assert_eq!(captions(&app), [LOOK, "Goodbye."]);
        say(&mut app, LOOK);
        assert_eq!(stage(&app), 1);
        leave_after_reply(&mut app);
        ask_to_talk(&mut app, prisoner);
        assert!(!captions(&app).iter().any(|caption| caption == FOUND));
        leave(&mut app);

        // With it, he asks why, and leaving him there frees no one.
        app.world_mut().resource_mut::<HasKey>().0 = true;
        react(&mut app);
        ask_to_talk(&mut app, prisoner);
        say(&mut app, FOUND);
        say(&mut app, WHY_ASK);
        assert!(!captions(&app).iter().any(|caption| caption == WHY_ASK));
        leave(&mut app);
        assert!(hangs(&app, prisoner) && !freed(&app));
        assert!(app.world().resource::<HasKey>().0);

        // Freed, he turns to the player, and goes on with what he was saying.
        ask_to_talk(&mut app, prisoner);
        say(&mut app, FOUND);
        say(&mut app, MERCY);
        assert!(freed(&app) && !app.world().resource::<HasKey>().0);
        assert!(!hangs(&app, prisoner));
        assert!(
            open_with(app.world(), prisoner),
            "being freed cut off his reply"
        );
        assert!(app.world().get::<TurnTo>(prisoner).is_some());
    }

    #[test]
    fn a_player_with_the_key_already_frees_him_at_once() {
        let (mut app, prisoner) = app_with_prisoner();
        app.world_mut().resource_mut::<HasKey>().0 = true;
        react(&mut app);
        assert_eq!(stage(&app), 0);
        ask_to_talk(&mut app, prisoner);
        say(&mut app, HELP);
        assert_eq!(captions(&app), [LOOK, FOUND, "Goodbye."]);
        say(&mut app, FOUND);
        assert!(stage(&app) > 0, "the quest was not accepted");
        say(&mut app, MERCY);
        assert!(freed(&app) && !hangs(&app, prisoner));
    }

    /// Reads a reply that ends the conversation to its end.
    fn leave_after_reply(app: &mut App) {
        while app.world().contains_resource::<OpenConversation>() {
            crate::next_line(app.world_mut());
        }
        react(app);
    }
}
