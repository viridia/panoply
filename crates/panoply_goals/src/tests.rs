use std::time::Duration;

use bevy::{
    prelude::*,
    state::{app::StatesPlugin, state::StateTransition},
};
use panoply_actors::{
    heading_toward, ActionFailed, ActionFinished, ActorIntent, ActorMotion, ActorParking,
    BlowSwing, CircleStand, DamageCause, DamageTaken, DoorWork, HomePrecinct, Pace, ParkingPose,
    ParkingStep, PlayClip, RouteTo, TurnTo, WieldedItem, Wielding,
};
use panoply_core::{GameMode, GameScreen, ScreenExempt};
use panoply_exemplar::{Aspect, ScriptedAspect};
use panoply_nav::{DoorStop, NavAreaKind, NavEdge, NavMesh, NavPolygon, PrecinctNavMesh};
use panoply_saga::{
    compile_module, ExprType, NoImports, ReactionPass, SagaHost, SagaHostBuilder, SagaPlugin,
    ScriptModule, ScriptVm, StackValue, VMError,
};
use panoply_scenery::{
    precinct::Precinct, scenery_element::SceneryElement, MarkerArea, MarkerAreaShape, MarkerPath,
    SceneryMarks, PRECINCT_SIZE_F,
};
use rapier3d::prelude::RigidBodyHandle;

use crate::{
    goal::{wake_goals, MOTION_RETRY},
    random::weight_problems,
    Contingent, Equip, Goal, GoalClock, GoalContext, GoalCooldown, GoalCooldownEnded, GoalEval,
    GoalLane, GoalOf, GoalOutcome, GoalPriority, GoalRng, GoalTarget, GoalTimeout, GoalWake,
    GoalWeight, LookAt, Maneuver, PanoplyGoalsPlugin, Park, Patrol, PatrolState, Pose, PoseState,
    Random, Repeat, Sequence, Subgoals, Travel, Unequip, VoiceQuiet, Wait, Wander, WanderState,
};

/// A voice goal, as `Speak` is: says `line` for `seconds` (1 without), then is satisfied, leaving
/// the voice quiet for [`QuietFor`]'s seconds.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(SayState, GoalEval = GoalEval::of::<Say>())]
struct Say {
    line: String,
    seconds: Option<f32>,
}

#[derive(Component, Clone, Default, Debug)]
struct SayState {
    started: Option<f64>,
}

/// The line an actor is saying.
#[derive(Component, Debug, PartialEq)]
struct Saying(String);

/// How long a voice stays quiet after a line, in seconds.
#[derive(Resource, Default)]
struct QuietFor(f64);

impl Goal for Say {
    type State = SayState;
    const LANE: GoalLane = GoalLane::Voice;

    fn evaluate(&self, state: &mut SayState, cx: &mut GoalContext, _node: Entity) -> GoalOutcome {
        let now = cx.now();
        let started = *state.started.get_or_insert(now);
        let end = started + f64::from(self.seconds.unwrap_or(1.0));
        if now >= end {
            let quiet = cx.world.resource::<QuietFor>().0;
            let mut actor = cx.world.entity_mut(cx.actor);
            actor.remove::<Saying>();
            if quiet > 0.0 {
                actor.insert(VoiceQuiet(now + quiet));
            }
            return GoalOutcome::Satisfied;
        }
        cx.world
            .entity_mut(cx.actor)
            .insert(Saying(self.line.clone()));
        cx.wake_at(end);
        GoalOutcome::Waiting
    }
}

/// What the actor is saying.
fn saying(app: &App, actor: Entity) -> Option<&str> {
    app.world()
        .get::<Saying>(actor)
        .map(|saying| saying.0.as_str())
}

/// What `alert` reads in a test's formulas.
#[derive(Resource, Default)]
struct Alert(bool);

/// What `mark` reads in a test's formulas: an entity to face.
#[derive(Resource, Default)]
struct Mark(Option<Entity>);

fn read_alert(vm: &mut ScriptVm) -> Result<StackValue, VMError> {
    vm.tracking.track_resource::<Alert>(vm.world);
    Ok(StackValue::Bool(vm.world.resource::<Alert>().0))
}

fn read_mark(vm: &mut ScriptVm) -> Result<StackValue, VMError> {
    vm.tracking.track_resource::<Mark>(vm.world);
    let mark = vm.world.resource::<Mark>().0;
    Ok(StackValue::Entity(mark.unwrap_or(Entity::PLACEHOLDER)))
}

/// An app in `mode`, with an actor.
fn world_with_actor(mode: GameMode) -> (App, Entity) {
    let mut app = App::new();
    // What spawning a scene needs, the host goal types and the test's globals register on, and
    // the mode.
    app.add_plugins((
        TaskPoolPlugin::default(),
        AssetPlugin::default(),
        bevy::scene::ScenePlugin,
        StatesPlugin,
        SagaPlugin,
        PanoplyGoalsPlugin,
    ))
    .init_resource::<Alert>()
    .init_resource::<Mark>()
    .insert_state(mode)
    .add_sub_state::<GameScreen>();
    let mut host = app.world_mut().resource_mut::<SagaHostBuilder>();
    host.0
        .add_global_prop("alert", read_alert, ExprType::Boolean);
    host.0.add_global_prop("mark", read_mark, ExprType::Entity);
    host.0.add_goal::<Say>("Say");
    app.init_resource::<QuietFor>();
    app.finish();
    app.world_mut().run_schedule(StateTransition);
    app.insert_resource(GoalRng::seeded(134));
    app.init_resource::<Time<Virtual>>();
    let actor = app.world_mut().spawn_empty().id();
    (app, actor)
}

fn set_mode(app: &mut App, mode: GameMode) {
    let world = app.world_mut();
    world.resource_mut::<NextState<GameMode>>().set(mode);
    world.run_schedule(StateTransition);
    world.flush();
}

fn set_screen(app: &mut App, screen: GameScreen) {
    let world = app.world_mut();
    world.resource_mut::<NextState<GameScreen>>().set(screen);
    world.run_schedule(StateTransition);
    world.flush();
}

fn guard_tree() -> impl Scene {
    bsn! {
        Sequence { looping: true }
        Subgoals [
            Pose { clip: "Dance1", hold: {Some(4.0)} }
            --
            Pose { clip: "StandGesture" }
        ]
    }
}

fn root(app: &mut App, actor: Entity, tree: impl Scene) {
    let world = app.world_mut();
    world.spawn_scene(tree).unwrap().insert(GoalOf(actor));
    world.flush();
}

/// The actor's `PlayClip`, as its clip and hold.
fn playing(app: &App, actor: Entity) -> Option<(String, Option<f32>)> {
    app.world()
        .get::<PlayClip>(actor)
        .map(|play| (play.clip.clone(), play.hold))
}

/// Ends the actor's action, as the body does.
fn finish(app: &mut App, actor: Entity) {
    let world = app.world_mut();
    world.entity_mut(actor).remove::<PlayClip>();
    world.trigger(ActionFinished { entity: actor });
    world.flush();
}

fn dance() -> Option<(String, Option<f32>)> {
    Some(("Dance1".to_owned(), Some(4.0)))
}

fn gesture() -> Option<(String, Option<f32>)> {
    Some(("StandGesture".to_owned(), None))
}

#[test]
fn looping_sequence_of_poses() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(&mut app, actor, guard_tree());
    let (dance, gesture) = (dance(), gesture());
    assert_eq!(playing(&app, actor), dance);
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), gesture);
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), dance);
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), gesture);
}

#[test]
fn goals_wait_in_editing() {
    let (mut app, actor) = world_with_actor(GameMode::Edit);
    root(&mut app, actor, guard_tree());
    assert_eq!(playing(&app, actor), None);
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), None);
    set_mode(&mut app, GameMode::Play);
    assert_eq!(playing(&app, actor), dance());
}

#[test]
fn an_open_screen_holds_evaluation_until_it_closes() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(&mut app, actor, guard_tree());
    set_screen(&mut app, GameScreen::SystemMenu);
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), None, "evaluated behind the screen");
    set_screen(&mut app, GameScreen::None);
    advance(&mut app, 0.0);
    assert_eq!(playing(&app, actor), gesture());
}

#[test]
fn an_exempt_actor_runs_on_behind_a_screen() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    app.world_mut().entity_mut(actor).insert(ScreenExempt);
    root(&mut app, actor, guard_tree());
    set_screen(&mut app, GameScreen::Conversation);
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), gesture(), "held behind the screen");
}

#[test]
fn an_open_screen_holds_the_goal_clock() {
    let (mut app, _) = world_with_actor(GameMode::Play);
    // Each update takes a second.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .advance_by(Duration::from_secs(1));
    app.update();
    assert_eq!(*app.world().resource::<GoalClock>(), GoalClock(1.0));
    set_screen(&mut app, GameScreen::SystemMenu);
    app.update();
    assert_eq!(*app.world().resource::<GoalClock>(), GoalClock(1.0));
    set_screen(&mut app, GameScreen::None);
    app.update();
    assert_eq!(*app.world().resource::<GoalClock>(), GoalClock(2.0));
}

#[test]
fn leaving_play_resets_goals() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(&mut app, actor, guard_tree());
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), gesture());
    set_mode(&mut app, GameMode::Edit);
    assert_eq!(playing(&app, actor), None, "still posing in editing");
    // Back in play, from the start, not the gesture it had reached.
    set_mode(&mut app, GameMode::Play);
    assert_eq!(playing(&app, actor), dance());
}

#[test]
fn sequence_ends_satisfied() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [ Pose { clip: "Wave" } ]
        },
    );
    assert_eq!(playing(&app, actor), Some(("Wave".to_owned(), None)));
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), None);
    // Another action finishing leaves it done.
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), None);
}

#[test]
fn empty_looping_sequence_waits() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(&mut app, actor, bsn! { Sequence { looping: true } });
    assert_eq!(playing(&app, actor), None);
}

const THERE: Vec3 = Vec3::new(4.0, 0.0, 2.0);

/// A Travel to `THERE` at a trot, then a wave.
fn travel_tree() -> impl Scene {
    bsn! {
        Sequence
        Subgoals [
            Travel { to: {GoalTarget::Point(THERE)}, pace: Pace::Trot }
            --
            Pose { clip: "Wave" }
        ]
    }
}

fn wave() -> Option<(String, Option<f32>)> {
    Some(("Wave".to_owned(), None))
}

fn stand_at(app: &mut App, actor: Entity, position: Vec3) {
    let world = app.world_mut();
    world
        .entity_mut(actor)
        .insert(ActorMotion::standing_at(position, 0.0));
}

/// Ends the actor's route, as the body does, with `event`.
fn end_route(app: &mut App, actor: Entity, event: impl FnOnce(Entity, &mut World)) {
    let world = app.world_mut();
    world.entity_mut(actor).remove::<RouteTo>();
    event(actor, world);
    world.flush();
}

#[test]
fn travel_routes_at_its_pace() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    root(&mut app, actor, travel_tree());
    let route = app.world().get::<RouteTo>(actor).cloned();
    let expected = RouteTo {
        must_reach: true,
        ..RouteTo::new(THERE, 0.0, Pace::Trot.speed())
    };
    assert_eq!(route, Some(expected));
}

#[test]
fn travel_already_there_is_satisfied() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    // Within the tolerance, on the same floor.
    stand_at(&mut app, actor, THERE + Vec3::new(0.2, 0.5, 0.0));
    root(&mut app, actor, travel_tree());
    assert!(app.world().get::<RouteTo>(actor).is_none(), "routed");
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn travel_arrives() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    root(&mut app, actor, travel_tree());
    stand_at(&mut app, actor, THERE);
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFinished { entity })
    });
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn travel_that_gives_up_fails() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    root(&mut app, actor, travel_tree());
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFailed { entity })
    });
    assert!(app.world().get::<RouteTo>(actor).is_none(), "routed again");
    assert_eq!(playing(&app, actor), None, "went on past the failure");
}

#[test]
fn travel_short_of_its_point_fails() {
    // Its route ended, but not there: the actor was stopped short.
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    root(&mut app, actor, travel_tree());
    stand_at(&mut app, actor, THERE - Vec3::X);
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFinished { entity })
    });
    assert_eq!(playing(&app, actor), None, "went on short of its point");
}

#[test]
fn leaving_play_stops_travel() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    app.world_mut().entity_mut(actor).insert(ActorIntent {
        heading: 0.0,
        speed: 3.0,
        ..default()
    });
    root(&mut app, actor, travel_tree());
    set_mode(&mut app, GameMode::Edit);
    let world = app.world();
    assert!(world.get::<RouteTo>(actor).is_none(), "still routed");
    assert_eq!(world.get::<ActorIntent>(actor).map(|i| i.speed), Some(0.0));
}

#[test]
fn tree_despawns_with_its_actor() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [ Pose { clip: "Wave" } ]
        },
    );
    let world = app.world_mut();
    world.entity_mut(actor).despawn();
    let left = world.query::<&Pose>().iter(world).count();
    assert_eq!(left, 0, "{left} goals left");
}

/// A goal that fails whenever it is evaluated, as a Travel with no route does.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[require(FailsState, GoalEval = GoalEval::of::<Fails>())]
struct Fails;

#[derive(Component, Clone, Default, Debug)]
struct FailsState;

impl Goal for Fails {
    type State = FailsState;

    fn evaluate(&self, _: &mut FailsState, _: &mut GoalContext, _: Entity) -> GoalOutcome {
        GoalOutcome::Failed
    }
}

fn clip(app: &App, actor: Entity) -> Option<String> {
    playing(app, actor).map(|(clip, _)| clip)
}

/// The clips played over `count` restarts of the Random that is the only child of a looping
/// sequence, each ending when the clip does.
fn draws(app: &mut App, actor: Entity, count: usize) -> Vec<String> {
    (0..count)
        .map(|_| {
            let clip = clip(app, actor).expect("nothing playing");
            finish(app, actor);
            clip
        })
        .collect()
}

#[test]
fn random_draws_by_weight() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence { looping: true }
            Subgoals [
                Random
                Subgoals [
                    Pose { clip: "Wave" } GoalWeight(3.0)
                    --
                    Pose { clip: "Labor" }
                ]
            ]
        },
    );
    let waves = draws(&mut app, actor, 400)
        .iter()
        .filter(|clip| *clip == "Wave")
        .count();
    assert!(
        (260..=340).contains(&waves),
        "{waves} waves in 400, not about 300"
    );
}

#[test]
fn random_without_repeats() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence { looping: true }
            Subgoals [
                Random { no_repeat: true }
                Subgoals [
                    Pose { clip: "Wave" } GoalWeight(10.0)
                    --
                    Pose { clip: "Labor" }
                    --
                    Pose { clip: "StandPoint" }
                ]
            ]
        },
    );
    let draws = draws(&mut app, actor, 100);
    assert!(
        draws.windows(2).all(|pair| pair[0] != pair[1]),
        "a repeat in {draws:?}"
    );
    // Not one draw alternating: all three are picked.
    for pose in ["Wave", "Labor", "StandPoint"] {
        assert!(draws.iter().any(|clip| clip == pose), "never {pose}");
    }
}

#[test]
fn random_picks_again_when_its_pick_fails() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Random
            Subgoals [
                Fails GoalWeight(1000.0)
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn random_picks_again_when_its_pick_gives_up() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    root(
        &mut app,
        actor,
        bsn! {
            Random
            Subgoals [
                Travel { to: {GoalTarget::Point(THERE)} } GoalWeight(1000.0)
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    assert!(app.world().get::<RouteTo>(actor).is_some(), "not routed");
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFailed { entity })
    });
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn random_fails_when_every_pick_does() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    // The wave plays only if the Random does not fail.
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [
                Random
                Subgoals [ Fails -- Fails ]
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    assert_eq!(playing(&app, actor), None);
}

#[test]
fn empty_random_fails() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [ Random -- Pose { clip: "Wave" } ]
        },
    );
    assert_eq!(playing(&app, actor), None);
}

#[test]
fn misplaced_and_invalid_weights_are_found() {
    let (mut app, _) = world_with_actor(GameMode::Edit);
    let world = app.world_mut();
    let tree = world
        .spawn_scene(bsn! {
            Sequence GoalWeight(1.0)
            Subgoals [
                Pose { clip: "Wave" } GoalWeight(2.0)
                --
                Random
                Subgoals [
                    Pose { clip: "Wave" } GoalWeight(0.0)
                    --
                    Pose { clip: "Labor" } GoalWeight(2.0)
                ]
            ]
        })
        .unwrap()
        .id();
    let problems = weight_problems(world, tree);
    // The root's and the Pose's under the Sequence, misplaced; the zero, invalid.
    assert_eq!(problems.len(), 3, "{problems:#?}");
}

/// Moves the game's clock on by `seconds`, and evaluates the actors whose wake has come.
fn advance(app: &mut App, seconds: f64) {
    let world = app.world_mut();
    world.resource_mut::<GoalClock>().0 += seconds;
    wake_goals(world);
    world.flush();
}

fn labor() -> Option<(String, Option<f32>)> {
    Some(("Labor".to_owned(), None))
}

#[test]
fn wait_wakes_after_its_delay() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [ Wait { delay: 2.0 } -- Pose { clip: "Wave" } ]
        },
    );
    assert_eq!(playing(&app, actor), None);
    assert_eq!(app.world().get::<GoalWake>(actor), Some(&GoalWake(2.0)));
    advance(&mut app, 1.0);
    assert_eq!(playing(&app, actor), None, "waved before the delay");
    advance(&mut app, 1.5);
    assert_eq!(playing(&app, actor), wave());
    assert!(app.world().get::<GoalWake>(actor).is_none(), "a wake left");
}

/// As the blow connects, or sooner if a goal asked for it; the dead are left alone.
#[test]
fn damage_wakes_an_actor_as_the_blow_connects() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(&mut app, actor, bsn! { Wait { delay: 2.0 } });
    let wake = |app: &App| app.world().get::<GoalWake>(actor).map(|wake| wake.0);
    let strike = |app: &mut App, connects: f32, died: bool| {
        let swing = BlowSwing {
            connects,
            ..default()
        };
        app.world_mut().trigger(DamageTaken {
            entity: actor,
            health_lost: 10.0,
            cause: DamageCause::Blow {
                striker: actor,
                swing,
                skill_sound: default(),
            },
            softened: false,
            died,
        });
        app.world_mut().flush();
    };
    strike(&mut app, 0.25, true);
    assert_eq!(wake(&app), Some(2.0));
    strike(&mut app, 0.25, false);
    assert_eq!(wake(&app), Some(0.25));
    // Evaluated, the wait goes on.
    advance(&mut app, 0.5);
    assert_eq!(wake(&app), Some(2.0));
    advance(&mut app, 1.25);
    strike(&mut app, 0.5, false);
    assert_eq!(wake(&app), Some(2.0));
}

#[test]
fn contingent_pursues_its_steps_in_order() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Contingent
            Subgoals [ Pose { clip: "Wave" } -- Pose { clip: "Labor" } ]
        },
    );
    assert_eq!(playing(&app, actor), wave());
    finish(&mut app, actor);
    // The wave, done, still holds.
    assert_eq!(playing(&app, actor), labor());
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), None);
}

#[test]
fn contingent_goes_back_to_a_step_that_no_longer_holds() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, THERE);
    root(
        &mut app,
        actor,
        bsn! {
            Contingent
            Subgoals [
                Travel { to: {GoalTarget::Point(THERE)} }
                --
                Pose { clip: "Labor", hold: {Some(4.0)} }
            ]
        },
    );
    assert!(playing(&app, actor).is_some(), "not posing at its point");
    // Pushed off its point while posing; the next evaluation finds it.
    stand_at(&mut app, actor, Vec3::ZERO);
    let world = app.world_mut();
    world.trigger(ActionFinished { entity: actor });
    world.flush();
    assert_eq!(playing(&app, actor), None, "still posing off its point");
    let route = app.world().get::<RouteTo>(actor).map(|route| route.goal);
    assert_eq!(route, Some(THERE), "not routed back");
    // Back there, it poses again.
    stand_at(&mut app, actor, THERE);
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFinished { entity })
    });
    assert_eq!(playing(&app, actor), Some(("Labor".to_owned(), Some(4.0))));
}

#[test]
fn contingent_fails_with_a_step() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [
                Contingent
                Subgoals [ Fails -- Pose { clip: "Labor" } ]
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    assert_eq!(playing(&app, actor), None);
}

#[test]
fn repeat_counts_its_passes() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [
                Repeat { count: {Some(3)} }
                Subgoals [ Pose { clip: "Wave" } ]
                --
                Pose { clip: "Labor" }
            ]
        },
    );
    let clips = draws(&mut app, actor, 4);
    assert_eq!(clips, ["Wave", "Wave", "Wave", "Labor"]);
}

#[test]
fn repeat_stops_on_a_failure() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [ Repeat Subgoals [ Fails ] -- Pose { clip: "Wave" } ]
        },
    );
    assert_eq!(playing(&app, actor), None);
}

#[test]
fn timeout_fails_a_goal_that_runs_too_long() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    // The Random picks the long pose, and picks again when it fails.
    root(
        &mut app,
        actor,
        bsn! {
            Random
            Subgoals [
                Pose { clip: "Labor", hold: {Some(10.0)} } GoalTimeout(2.0) GoalWeight(1000.0)
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    assert_eq!(playing(&app, actor), Some(("Labor".to_owned(), Some(10.0))));
    assert_eq!(app.world().get::<GoalWake>(actor), Some(&GoalWake(2.0)));
    advance(&mut app, 1.0);
    assert_eq!(playing(&app, actor), Some(("Labor".to_owned(), Some(10.0))));
    advance(&mut app, 1.0);
    assert_eq!(playing(&app, actor), wave(), "the long pose not cut short");
}

/// The items the actor holds.
fn held_items(app: &App, actor: Entity) -> Vec<Entity> {
    app.world()
        .get::<Wielding>(actor)
        .map(|wielding| wielding.iter().collect())
        .unwrap_or_default()
}

/// How many items the actor holds.
fn held(app: &App, actor: Entity) -> usize {
    held_items(app, actor).len()
}

#[test]
fn equip_holds_its_item_after_it_runs() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence { looping: true }
            Subgoals [
                Equip { item: "exemplars/weapons.exem.json#Broom" }
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    assert_eq!(held(&app, actor), 1);
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), wave());
    assert_eq!(
        held(&app, actor),
        1,
        "taken up again though held, or put away"
    );
}

#[test]
fn equip_after_an_unequip_takes_its_item_up_again() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence { looping: true }
            Subgoals [
                Equip { item: "exemplars/weapons.exem.json#Broom" }
                --
                Pose { clip: "Wave" }
                --
                Unequip
            ]
        },
    );
    let first = held_items(&app, actor);
    assert_eq!(first.len(), 1);
    finish(&mut app, actor);
    let second = held_items(&app, actor);
    assert_eq!(second.len(), 1, "not taken up again as the sequence loops");
    assert_ne!(first, second, "not put away");
}

#[test]
fn unequip_does_not_return_a_contingent_to_its_equip() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Contingent
            Subgoals [
                Equip { item: "exemplars/weapons.exem.json#Broom" }
                --
                Unequip
                --
                Pose { clip: "Labor", hold: {Some(10.0)} }
            ]
        },
    );
    assert_eq!(held(&app, actor), 0);
    finish(&mut app, actor);
    assert_eq!(
        held(&app, actor),
        0,
        "taken up again, the Contingent returned to its Equip"
    );
}

#[test]
fn unequip_puts_away_what_the_actor_holds() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    app.world_mut().spawn(WieldedItem::held_by(
        actor,
        "exemplars/weapons.exem.json#Broadsword",
    ));
    assert_eq!(held(&app, actor), 1);
    root(&mut app, actor, bsn! { Unequip });
    assert_eq!(held(&app, actor), 0);
}

#[test]
fn cooldown_skips_a_goal_until_it_is_over() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence { looping: true }
            Subgoals [ Pose { clip: "Wave" } GoalCooldown(10.0) -- Pose { clip: "Labor" } ]
        },
    );
    // The wave ends at once, so it is skipped for 10 s: a third labor is playing.
    assert_eq!(draws(&mut app, actor, 3), ["Wave", "Labor", "Labor"]);
    advance(&mut app, 10.0);
    assert_eq!(draws(&mut app, actor, 3), ["Labor", "Wave", "Labor"]);
}

#[test]
fn cooldown_counts_a_goal_cut_short() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Pose { clip: "Wave", hold: 10, when: alert, cooldown: 10 },
                Pose { clip: "Labor", hold: 10 },
            }
        }"#,
    );
    set_alert(&mut app, true);
    assert_eq!(clip(&app, actor).as_deref(), Some("Wave"));
    // Cut short by its `when`, it has had its turn.
    set_alert(&mut app, false);
    set_alert(&mut app, true);
    assert_eq!(clip(&app, actor).as_deref(), Some("Labor"));
    advance(&mut app, 10.0);
    assert_eq!(clip(&app, actor).as_deref(), Some("Wave"));
}

#[test]
fn cooldown_wakes_a_loop_it_left_with_nothing_to_do() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence { looping: true }
            Subgoals [ Pose { clip: "Wave" } GoalCooldown(10.0) ]
        },
    );
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), None, "waved again while cooling down");
    assert_eq!(app.world().get::<GoalWake>(actor), Some(&GoalWake(10.0)));
    advance(&mut app, 10.0);
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn random_of_skipped_goals_is_skipped() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    // Failed, the Random would end the sequence before the labor.
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [
                Random
                Subgoals [
                    Pose { clip: "Wave" } GoalCooldown(10.0) GoalCooldownEnded({Some(0.0)})
                ]
                --
                Pose { clip: "Labor" }
            ]
        },
    );
    assert_eq!(playing(&app, actor), labor());
}

#[test]
fn look_at_turns_to_its_target() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [ LookAt { target: {GoalTarget::Point(THERE)} } -- Pose { clip: "Wave" } ]
        },
    );
    let heading = heading_toward(Vec3::ZERO, THERE);
    let turn = app.world().get::<TurnTo>(actor).cloned();
    assert_eq!(
        turn,
        Some(TurnTo {
            heading,
            brisk: false
        })
    );
    // As the body turns it, and ends its turn.
    let world = app.world_mut();
    world
        .entity_mut(actor)
        .insert(ActorMotion::standing_at(Vec3::ZERO, heading))
        .remove::<TurnTo>();
    world.trigger(ActionFinished { entity: actor });
    world.flush();
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn look_at_turns_once_its_actor_stands() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(
        &mut app,
        actor,
        bsn! { LookAt { target: {GoalTarget::Point(THERE)} } },
    );
    assert_eq!(turning(&app, actor), None);
    stand_at(&mut app, actor, Vec3::ZERO);
    advance(&mut app, MOTION_RETRY);
    assert_eq!(
        turning(&app, actor),
        Some(heading_toward(Vec3::ZERO, THERE))
    );
}

#[test]
fn look_at_pushed_while_it_turns_turns_again() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    let near = Vec3::new(0.7, 0.0, 0.0);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [ LookAt { target: {GoalTarget::Point(near)} } -- Pose { clip: "Wave" } ]
        },
    );
    assert_eq!(turning(&app, actor), Some(heading_toward(Vec3::ZERO, near)));
    // Pushed aside before its turn ends, as a worker at a table is, and the turn then ending.
    let pushed = Vec3::new(0.0, 0.0, 0.2);
    let old = heading_toward(Vec3::ZERO, near);
    app.world_mut()
        .entity_mut(actor)
        .insert(ActorMotion::standing_at(pushed, old));
    end_turn(&mut app, actor);
    assert_eq!(turning(&app, actor), Some(heading_toward(pushed, near)));
    app.world_mut()
        .entity_mut(actor)
        .insert(ActorMotion::standing_at(
            pushed,
            heading_toward(pushed, near),
        ));
    end_turn(&mut app, actor);
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn look_at_already_facing_is_satisfied() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    // Facing 0 looks along +z.
    stand_at(&mut app, actor, Vec3::ZERO);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [
                LookAt { target: {GoalTarget::Point(Vec3::new(0.0, 1.0, 5.0))} }
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    assert!(app.world().get::<TurnTo>(actor).is_none(), "turned");
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn leaving_play_forgets_wakes() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    root(&mut app, actor, bsn! { Wait { delay: 2.0 } });
    assert!(app.world().get::<GoalWake>(actor).is_some(), "no wake");
    set_mode(&mut app, GameMode::Edit);
    assert!(app.world().get::<GoalWake>(actor).is_none(), "a wake left");
}

/// The test path's precinct, where its fixture stands in it, and its points: east, then north.
const PATH_PRECINCT: IVec2 = IVec2::new(1, 0);
const PATH_AT: Vec3 = Vec3::new(10.0, 0.0, 0.0);
const PATH_POINTS: [Vec3; 3] = [
    Vec3::ZERO,
    Vec3::new(4.0, 0.0, 0.0),
    Vec3::new(4.0, 0.0, 4.0),
];

/// The test path's points in the world.
fn path_point(index: usize) -> Vec3 {
    Vec3::new(PRECINCT_SIZE_F, 0.0, 0.0) + PATH_AT + PATH_POINTS[index]
}

/// A precinct at `coords`, with no realm, file or physics.
fn precinct_at(coords: IVec2) -> Precinct {
    Precinct {
        realm: Entity::PLACEHOLDER,
        render_layer: default(),
        coords,
        visible: true,
        asset: None,
        physics: RigidBodyHandle::invalid(),
    }
}

/// Spawns a precinct holding a path fixture labelled `label`, and makes it the actor's home. The
/// fixture's transform is not propagated, as in the frame it spawns.
fn spawn_path(app: &mut App, actor: Entity, label: &str) {
    let world = app.world_mut();
    let precinct = world.spawn(precinct_at(PATH_PRECINCT)).id();
    world.entity_mut(actor).insert(HomePrecinct(precinct));
    world.spawn((
        SceneryElement {
            label: Some(label.into()),
            position: PATH_AT,
            ..default()
        },
        MarkerPath {
            points: PATH_POINTS.to_vec(),
        },
        GlobalTransform::IDENTITY,
        ChildOf(precinct),
    ));
}

/// A patrol of `square`, then a wave.
fn patrol_tree() -> impl Scene {
    bsn! {
        Sequence
        Subgoals [
            Patrol { path: "square" }
            --
            Pose { clip: "Wave" }
        ]
    }
}

/// The goal and the point after it of the actor's route.
fn route_leg(app: &App, actor: Entity) -> Option<(Vec3, Option<Vec3>)> {
    app.world()
        .get::<RouteTo>(actor)
        .map(|route| (route.goal, route.then))
}

/// Stands the actor at `position`, facing `facing`, and ends its route, as the body does.
fn finish_leg_at(app: &mut App, actor: Entity, position: Vec3, facing: f32) {
    app.world_mut()
        .entity_mut(actor)
        .insert(ActorMotion::standing_at(position, facing));
    end_route(app, actor, |entity, world| {
        world.trigger(ActionFinished { entity })
    });
}

#[test]
fn patrol_rounds_each_corner_and_ends_at_the_last_point() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_path(&mut app, actor, "square");
    root(&mut app, actor, patrol_tree());
    assert_eq!(
        route_leg(&app, actor),
        Some((path_point(0), Some(path_point(1))))
    );
    // Rounded the first point: beyond it, facing along the next leg.
    let east = heading_toward(path_point(0), path_point(1));
    finish_leg_at(&mut app, actor, path_point(0) + Vec3::X * 0.5, east);
    assert_eq!(
        route_leg(&app, actor),
        Some((path_point(1), Some(path_point(2))))
    );
    let north = heading_toward(path_point(1), path_point(2));
    finish_leg_at(&mut app, actor, path_point(1) + Vec3::Z * 0.5, north);
    // The last point is walked to, not rounded.
    assert_eq!(route_leg(&app, actor), Some((path_point(2), None)));
    finish_leg_at(&mut app, actor, path_point(2), north);
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn patrol_routes_before_its_actor_stands() {
    // A tree spawned with its actor, before the actor's physics starts: its route waits for it.
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_path(&mut app, actor, "square");
    root(&mut app, actor, patrol_tree());
    assert_eq!(
        route_leg(&app, actor),
        Some((path_point(0), Some(path_point(1))))
    );
    // Standing once it is under way, nearer the second leg, it keeps to its route: it placed
    // itself as it started.
    let along = path_point(1).lerp(path_point(2), 0.5) + Vec3::X * 0.5;
    stand_at(&mut app, actor, along);
    wake(&mut app, actor);
    let next = app
        .world()
        .iter_entities()
        .find_map(|entity| entity.get::<PatrolState>().map(|state| state.next));
    assert_eq!(next, Some(0), "re-aimed at another point");
    assert!(
        app.world().get::<crate::ActiveGoal>(actor).is_some(),
        "the patrol failed"
    );
}

#[test]
fn patrol_at_its_pace() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_path(&mut app, actor, "square");
    root(
        &mut app,
        actor,
        bsn! { Patrol { path: "square", pace: Pace::Trot } },
    );
    let speed = app.world().get::<RouteTo>(actor).map(|route| route.speed);
    assert_eq!(speed, Some(Pace::Trot.speed()));
}

#[test]
fn patrol_short_of_a_corner_fails() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_path(&mut app, actor, "square");
    root(&mut app, actor, patrol_tree());
    let east = heading_toward(Vec3::ZERO, path_point(0));
    finish_leg_at(&mut app, actor, path_point(0) - Vec3::X, east);
    assert_eq!(route_leg(&app, actor), None, "routed on");
    assert_eq!(playing(&app, actor), None, "went on past the failure");
}

#[test]
fn patrol_keeps_its_point_and_a_reset_starts_near_the_actor() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_path(&mut app, actor, "square");
    root(&mut app, actor, patrol_tree());
    let east = heading_toward(path_point(0), path_point(1));
    finish_leg_at(&mut app, actor, path_point(0) + Vec3::X * 0.5, east);
    let state = |app: &App| {
        let mut states = app
            .world()
            .iter_entities()
            .filter_map(|e| e.get::<PatrolState>());
        states.next().map(|state| state.next)
    };
    assert_eq!(state(&app), Some(1));
    // Evaluated again on the way, it keeps to its leg.
    app.world_mut().entity_mut(actor).insert(GoalWake(0.0));
    advance(&mut app, 0.0);
    assert_eq!(state(&app), Some(1));
    assert_eq!(route_leg(&app, actor).map(|leg| leg.0), Some(path_point(1)));
    // Reset, it starts again from where the actor stands: short of the first leg, at its start.
    let restart_at = |app: &mut App, position: Vec3| {
        set_mode(app, GameMode::Edit);
        stand_at(app, actor, position);
        set_mode(app, GameMode::Play);
        route_leg(app, actor).map(|leg| leg.0)
    };
    assert_eq!(restart_at(&mut app, Vec3::ZERO), Some(path_point(0)));
    // Along the second leg, at its end, never back.
    let along = path_point(1).lerp(path_point(2), 0.3) + Vec3::X * 0.5;
    assert_eq!(restart_at(&mut app, along), Some(path_point(2)));
    // At the last point, from the first, as a looping patrol's next lap.
    assert_eq!(restart_at(&mut app, path_point(2)), Some(path_point(0)));
}

#[test]
fn patrol_waits_for_its_path() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    root(&mut app, actor, patrol_tree());
    assert_eq!(route_leg(&app, actor), None, "routed with no path");
    spawn_path(&mut app, actor, "square");
    advance(&mut app, 1.0);
    assert_eq!(route_leg(&app, actor).map(|leg| leg.0), Some(path_point(0)));
}

#[test]
fn patrol_ignores_other_precincts_paths() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_path(&mut app, actor, "square");
    // Its home now another precinct, without the path.
    let elsewhere = app.world_mut().spawn(precinct_at(IVec2::ZERO)).id();
    app.world_mut()
        .entity_mut(actor)
        .insert(HomePrecinct(elsewhere));
    root(&mut app, actor, patrol_tree());
    assert_eq!(
        route_leg(&app, actor),
        None,
        "routed on another precinct's path"
    );
}

/// The test area's fixture, in precinct `PATH_PRECINCT`: a 4 m square.
const AREA_AT: Vec3 = Vec3::new(10.0, 0.0, 10.0);
const AREA: MarkerArea = MarkerArea {
    shape: MarkerAreaShape::Rect {
        half_x: 2.0,
        half_z: 2.0,
    },
};

/// A mesh of one rect, from `min` to `max` in the precinct, at height 0.
fn rect_mesh(min: Vec2, max: Vec2) -> NavMesh {
    let corner = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    NavMesh {
        // Counter-clockwise from above.
        vertices: vec![
            corner(min.x, min.y),
            corner(min.x, max.y),
            corner(max.x, max.y),
            corner(max.x, min.y),
        ],
        polygons: vec![NavPolygon {
            vertices: vec![0, 1, 2, 3],
            edges: vec![NavEdge::Wall; 4],
            area: NavAreaKind::Walkable,
            door: None,
        }],
        doors: None,
    }
}

/// The southern half of the test area, as a mesh: the north is an obstacle.
fn south_half() -> NavMesh {
    rect_mesh(Vec2::new(8.0, 8.0), Vec2::new(12.0, 10.0))
}

/// Spawns a precinct with `mesh`, if it is built, holding an area fixture labelled `yard`, and
/// makes it the actor's home.
fn spawn_area(app: &mut App, actor: Entity, mesh: Option<NavMesh>) -> Entity {
    let world = app.world_mut();
    let precinct = world.spawn(precinct_at(PATH_PRECINCT)).id();
    if let Some(mesh) = mesh {
        world.entity_mut(precinct).insert(PrecinctNavMesh(mesh));
    }
    world.entity_mut(actor).insert(HomePrecinct(precinct));
    world.spawn((
        SceneryElement {
            label: Some("yard".into()),
            position: AREA_AT,
            ..default()
        },
        AREA,
        GlobalTransform::IDENTITY,
        ChildOf(precinct),
    ));
    precinct
}

/// A wander in `yard`, then a wave.
fn wander_tree() -> impl Scene {
    bsn! {
        Sequence
        Subgoals [
            Wander { area: "yard", pace: Pace::Trot }
            --
            Pose { clip: "Wave" }
        ]
    }
}

fn wander_state(app: &App) -> Option<WanderState> {
    app.world()
        .iter_entities()
        .find_map(|e| e.get::<WanderState>().cloned())
}

/// Whether `point` is in the walkable half of the test area, in the world.
fn in_south_half(point: Vec3) -> bool {
    let local = point - Vec3::new(PRECINCT_SIZE_F, 0.0, 0.0);
    (8.0..=12.0).contains(&local.x) && (8.0..=10.0).contains(&local.z) && local.y == 0.0
}

#[test]
fn wander_routes_to_a_point_on_the_mesh_in_its_area() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_area(&mut app, actor, Some(south_half()));
    root(&mut app, actor, wander_tree());
    let route = app
        .world()
        .get::<RouteTo>(actor)
        .cloned()
        .expect("no route");
    assert!(in_south_half(route.goal), "{}", route.goal);
    assert!(route.must_reach);
    assert_eq!(route.speed, Pace::Trot.speed());
}

#[test]
fn wander_arrives() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_area(&mut app, actor, Some(south_half()));
    root(&mut app, actor, wander_tree());
    let goal = app.world().get::<RouteTo>(actor).unwrap().goal;
    finish_leg_at(&mut app, actor, goal, 0.0);
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn wander_samples_again_when_its_route_gives_up() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    spawn_area(&mut app, actor, Some(south_half()));
    root(&mut app, actor, wander_tree());
    let first = wander_state(&app).unwrap();
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFailed { entity })
    });
    let route = app.world().get::<RouteTo>(actor).cloned().expect("gave up");
    assert!(in_south_half(route.goal), "{}", route.goal);
    let second = wander_state(&app).unwrap();
    assert_ne!(second.point, first.point);
    assert!(second.tries > first.tries);
    // Gives up for good once its tries are spent.
    for _ in 0..5 {
        end_route(&mut app, actor, |entity, world| {
            world.trigger(ActionFailed { entity })
        });
    }
    assert_eq!(app.world().get::<RouteTo>(actor), None, "routed on");
    assert_eq!(playing(&app, actor), None, "went on past the failure");
}

#[test]
fn wander_in_an_area_off_the_mesh_fails() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    let elsewhere = rect_mesh(Vec2::new(30.0, 30.0), Vec2::new(40.0, 40.0));
    spawn_area(&mut app, actor, Some(elsewhere));
    root(&mut app, actor, wander_tree());
    assert_eq!(
        app.world().get::<RouteTo>(actor),
        None,
        "routed off the mesh"
    );
    assert_eq!(playing(&app, actor), None, "went on past the failure");
    assert_eq!(wander_state(&app).map(|state| state.tries), Some(5));
}

#[test]
fn wander_waits_for_its_mesh() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    let precinct = spawn_area(&mut app, actor, None);
    root(&mut app, actor, wander_tree());
    assert_eq!(
        app.world().get::<RouteTo>(actor),
        None,
        "routed with no mesh"
    );
    assert_eq!(wander_state(&app).map(|state| state.tries), Some(0));
    app.world_mut()
        .entity_mut(precinct)
        .insert(PrecinctNavMesh(south_half()));
    advance(&mut app, 0.5);
    assert!(app.world().get::<RouteTo>(actor).is_some(), "no route");
}

#[test]
fn a_tree_that_routes_nowhere_stops_its_actor() {
    // As an actor walking on from a corner it rounded, whose tree then asks for no route.
    let (mut app, actor) = world_with_actor(GameMode::Play);
    app.world_mut().entity_mut(actor).insert(ActorIntent {
        heading: 0.0,
        speed: 1.5,
        ..default()
    });
    root(&mut app, actor, bsn! { Pose { clip: "Wave" } });
    let speed = app
        .world()
        .get::<ActorIntent>(actor)
        .map(|intent| intent.speed);
    assert_eq!(speed, Some(0.0));
}

/// The test bench's precinct's mesh, an L: a strip along the south from x 0 to 10, z 0 to 2, and
/// one north from its east end, x 8 to 10, z 2 to 10. Round the inner corner at (8, 2), a point
/// in the north strip is further by route than in a straight line.
fn l_mesh() -> NavMesh {
    let corner = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    NavMesh {
        // Counter-clockwise from above, as `rect_mesh`'s; the south strip's north edge is split
        // where the north strip meets it.
        vertices: vec![
            corner(0.0, 0.0),
            corner(0.0, 2.0),
            corner(8.0, 2.0),
            corner(10.0, 2.0),
            corner(10.0, 0.0),
            corner(8.0, 10.0),
            corner(10.0, 10.0),
        ],
        polygons: vec![
            NavPolygon {
                vertices: vec![0, 1, 2, 3, 4],
                edges: vec![
                    NavEdge::Wall,
                    NavEdge::Wall,
                    NavEdge::Neighbor(1),
                    NavEdge::Wall,
                    NavEdge::Wall,
                ],
                area: NavAreaKind::Walkable,
                door: None,
            },
            NavPolygon {
                vertices: vec![2, 5, 6, 3],
                edges: vec![
                    NavEdge::Wall,
                    NavEdge::Wall,
                    NavEdge::Wall,
                    NavEdge::Neighbor(0),
                ],
                area: NavAreaKind::Walkable,
                door: None,
            },
        ],
        doors: None,
    }
}

/// Where the test bench's actor starts, in its precinct: the south strip's west end.
const BENCH_START: Vec3 = Vec3::new(1.0, 0.0, 1.0);

/// The test bench's `use` marks, relative to the bench at the precinct's corner, at a table's
/// height: one in the north strip, nearer the start in a straight line than the other, at the
/// south strip's east end, but further by route.
const ROUND_THE_CORNER: Vec3 = Vec3::new(8.2, 0.85, 4.5);
const DOWN_THE_STRIP: Vec3 = Vec3::new(9.5, 0.85, 1.0);

/// Where `local`, in the bench's precinct, is in the world, on its floor.
fn on_bench_floor(local: Vec3) -> Vec3 {
    Vec3::new(PRECINCT_SIZE_F + local.x, 0.0, local.z)
}

/// Spawns the bench's precinct, with `l_mesh`, holding a fixture labelled `bench` at its corner
/// with `marks` as its `use` marks, makes it the actor's home and stands the actor at
/// `BENCH_START`.
fn spawn_bench(app: &mut App, actor: Entity, marks: Vec<Vec3>) {
    let world = app.world_mut();
    let precinct = world.spawn(precinct_at(PATH_PRECINCT)).id();
    world.entity_mut(precinct).insert(PrecinctNavMesh(l_mesh()));
    world.entity_mut(actor).insert(HomePrecinct(precinct));
    world.spawn((
        SceneryElement {
            label: Some("bench".into()),
            ..default()
        },
        SceneryMarks([("use".to_owned(), marks)].into()),
        GlobalTransform::IDENTITY,
        ChildOf(precinct),
    ));
    stand_at(app, actor, on_bench_floor(BENCH_START));
}

/// A travel to the bench's nearest `use` mark, then a held pose, each a prerequisite of the next.
fn bench_tree(distance: f32) -> impl Scene {
    bsn! {
        Contingent
        Subgoals [
            Travel {
                to: {GoalTarget::Mark("bench".into(), "use".into())},
                distance: {distance},
            }
            --
            Pose { clip: "Labor", hold: {Some(4.0)} }
        ]
    }
}

fn route_goal(app: &App, actor: Entity) -> Option<(Vec3, f32)> {
    app.world()
        .get::<RouteTo>(actor)
        .map(|route| (route.goal, route.reach))
}

#[test]
fn travel_to_a_mark_takes_the_nearest_by_route() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![ROUND_THE_CORNER, DOWN_THE_STRIP]);
    root(&mut app, actor, bench_tree(0.0));
    let (goal, reach) = route_goal(&app, actor).expect("no route");
    assert!(
        goal.distance(on_bench_floor(DOWN_THE_STRIP)) < 1e-3,
        "{goal}"
    );
    assert_eq!(reach, 0.0);
}

#[test]
fn travel_to_a_fixture_stands_nearest_it() {
    // The bench in the void north of the south strip: the nearest place is on the strip's edge.
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![]);
    let mut element = app
        .world_mut()
        .query::<&mut SceneryElement>()
        .single_mut(app.world_mut())
        .unwrap();
    element.position = Vec3::new(5.0, 0.0, 4.0);
    root(
        &mut app,
        actor,
        bsn! {
            Sequence
            Subgoals [
                Travel { to: {GoalTarget::Scenery("bench".into())}, distance: 2.5 }
                --
                Pose { clip: "Wave" }
            ]
        },
    );
    let (goal, _) = route_goal(&app, actor).expect("no route");
    let edge = on_bench_floor(Vec3::new(5.0, 0.0, 2.0));
    assert!(goal.distance(edge) < 1e-3, "{goal}");
    finish_leg_at(&mut app, actor, edge + Vec3::X * 0.05, 0.0);
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn travel_to_a_mark_out_of_reach_fails() {
    // A mark 2 m off the mesh, gone to within 1 m.
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![Vec3::new(5.0, 0.85, 4.0)]);
    root(&mut app, actor, bench_tree(1.0));
    assert_eq!(route_goal(&app, actor), None, "routed");
    assert_eq!(playing(&app, actor), None, "went on past the failure");
}

#[test]
fn travel_to_a_mark_stands_closely() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![DOWN_THE_STRIP]);
    root(&mut app, actor, bench_tree(0.0));
    let stand = on_bench_floor(DOWN_THE_STRIP);
    // Stopped 0.2 m short: near enough for a point, not for a mark.
    finish_leg_at(&mut app, actor, stand - Vec3::X * 0.2, 0.0);
    assert_eq!(playing(&app, actor), None, "posing short of its mark");
}

/// Evaluates the actor's trees, as a wake does.
fn wake(app: &mut App, actor: Entity) {
    app.world_mut().entity_mut(actor).insert(GoalWake(0.0));
    advance(app, 0.0);
}

#[test]
fn travel_keeps_to_a_mark_until_pushed_beyond_its_slack() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![DOWN_THE_STRIP]);
    root(&mut app, actor, bench_tree(0.0));
    let stand = on_bench_floor(DOWN_THE_STRIP);
    finish_leg_at(&mut app, actor, stand, 0.0);
    let labor = Some(("Labor".to_owned(), Some(4.0)));
    assert_eq!(playing(&app, actor), labor);
    // Jostled: still there.
    stand_at(&mut app, actor, stand - Vec3::X * 0.4);
    wake(&mut app, actor);
    assert_eq!(playing(&app, actor), labor, "sent back by a jostle");
    // Shoved: back to the mark.
    stand_at(&mut app, actor, stand - Vec3::X * 1.0);
    wake(&mut app, actor);
    assert_eq!(playing(&app, actor), None, "still posing off its mark");
    let goal = route_goal(&app, actor).map(|(goal, _)| goal);
    assert!(
        goal.is_some_and(|goal| goal.distance(stand) < 1e-3),
        "{goal:?}"
    );
}

#[test]
fn travel_waits_for_its_fixtures_marks() {
    // A fixture whose aspects are not applied yet.
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![DOWN_THE_STRIP]);
    let bench = app
        .world_mut()
        .query_filtered::<Entity, With<SceneryMarks>>()
        .single(app.world())
        .unwrap();
    app.world_mut().entity_mut(bench).remove::<SceneryMarks>();
    root(&mut app, actor, bench_tree(0.0));
    assert_eq!(route_goal(&app, actor), None, "routed with no marks");
    app.world_mut().entity_mut(bench).insert(SceneryMarks(
        [("use".to_owned(), vec![DOWN_THE_STRIP])].into(),
    ));
    advance(&mut app, 1.0);
    assert!(route_goal(&app, actor).is_some(), "no route");
}

/// The test chair's `enter` and `sit` marks, relative to the bench at the precinct's corner.
const BESIDE_CHAIR: Vec3 = Vec3::new(9.5, 0.0, 1.0);
const CHAIR_SEAT: Vec3 = Vec3::new(9.5, 0.5, 1.5);

/// Spawns the bench as a chair, and stands the actor at `BENCH_START`.
fn spawn_chair(app: &mut App, actor: Entity) {
    spawn_bench(app, actor, vec![]);
    let mut marks = app
        .world_mut()
        .query::<&mut SceneryMarks>()
        .single_mut(app.world_mut())
        .unwrap();
    marks.0 = [
        ("enter".to_owned(), vec![BESIDE_CHAIR]),
        ("sit".to_owned(), vec![CHAIR_SEAT]),
    ]
    .into();
}

/// Whether the actor is parked, and if so, whether it is leaving.
fn leaving(app: &App, actor: Entity) -> Option<bool> {
    app.world()
        .get::<ActorParking>(actor)
        .map(|parking| parking.leaving)
}

/// Ends the actor's way in, as `park_actors` does once it is seated.
fn settle(app: &mut App, actor: Entity) {
    let world = app.world_mut();
    world.get_mut::<ActorParking>(actor).unwrap().step = ParkingStep::Parked;
    world.trigger(ActionFinished { entity: actor });
    world.flush();
}

/// Ends the actor's way out, as `park_actors` does once it stands.
fn stand_up(app: &mut App, actor: Entity) {
    let world = app.world_mut();
    world.entity_mut(actor).remove::<ActorParking>();
    world.trigger(ActionFinished { entity: actor });
    world.flush();
}

/// Sits the actor down in the chair for `tree`, whose `Park` runs first.
fn sit_down(app: &mut App, actor: Entity, tree: impl Scene) {
    spawn_chair(app, actor);
    root(app, actor, tree);
    assert!(route_goal(app, actor).is_some(), "not on its way");
    finish_leg_at(app, actor, on_bench_floor(BESIDE_CHAIR), 0.0);
    assert_eq!(leaving(app, actor), Some(false), "not getting in");
    settle(app, actor);
}

/// Sits for 5 s, then waves.
fn sit_then_wave() -> impl Scene {
    bsn! {
        Sequence
        Subgoals [
            Park { fixture: "bench" } Subgoals [ Wait { delay: 5.0 } ]
            --
            Pose { clip: "Wave" }
        ]
    }
}

#[test]
fn park_sits_while_its_child_runs_and_gets_up_before_the_next_goal() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    sit_down(&mut app, actor, sit_then_wave());
    let parking = app.world().get::<ActorParking>(actor).unwrap();
    assert_eq!(parking.pose, ParkingPose::Sit);
    let seat = on_bench_floor(CHAIR_SEAT.with_y(0.0));
    assert!(parking.mark.distance(seat) < 1e-3, "{}", parking.mark);
    advance(&mut app, 4.0);
    assert_eq!(leaving(&app, actor), Some(false), "up too soon");
    advance(&mut app, 1.0);
    assert_eq!(leaving(&app, actor), Some(true), "still sitting");
    assert_eq!(playing(&app, actor), None, "waving as it gets up");
    stand_up(&mut app, actor);
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn park_without_a_child_lasts_until_a_higher_tree_which_waits_for_it_to_stand() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    sit_down(&mut app, actor, bsn! { Park { fixture: "bench" } });
    advance(&mut app, 1000.0);
    assert_eq!(leaving(&app, actor), Some(false));
    root(
        &mut app,
        actor,
        bsn! { Pose { clip: "Wave" } GoalPriority::Safety },
    );
    assert_eq!(leaving(&app, actor), Some(true), "kept its seat");
    assert_eq!(playing(&app, actor), None, "waving in its seat");
    stand_up(&mut app, actor);
    assert_eq!(playing(&app, actor), wave());
}

/// Its child's clip plays where it sits.
#[test]
fn park_runs_a_pose_in_the_seat() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    sit_down(
        &mut app,
        actor,
        bsn! { Park { fixture: "bench" } Subgoals [ Pose { clip: "Wave" } ] },
    );
    assert_eq!(playing(&app, actor), wave());
    assert_eq!(leaving(&app, actor), Some(false));
}

#[test]
fn park_timed_out_gets_up() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    sit_down(
        &mut app,
        actor,
        bsn! { Park { fixture: "bench" } GoalTimeout(60.0) },
    );
    advance(&mut app, 60.0);
    assert_eq!(leaving(&app, actor), Some(true));
}

/// The travel is still where it was going, so the actor does not get up to go there again.
#[test]
fn a_travel_to_where_it_parked_does_not_get_it_up() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_chair(&mut app, actor);
    let beside = on_bench_floor(BESIDE_CHAIR);
    root(
        &mut app,
        actor,
        bsn! {
            Contingent
            Subgoals [
                Travel { to: {GoalTarget::Point(beside)} }
                --
                Park { fixture: "bench" }
            ]
        },
    );
    finish_leg_at(&mut app, actor, beside, 0.0);
    assert_eq!(leaving(&app, actor), Some(false), "not getting in");
    settle(&mut app, actor);
    wake(&mut app, actor);
    assert_eq!(leaving(&app, actor), Some(false), "got up");
}

#[test]
fn a_parked_actor_starts_no_remark() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    sit_down(&mut app, actor, bsn! { Park { fixture: "bench" } });
    root(&mut app, actor, bsn! { Say { line: "Ah." } });
    assert_eq!(saying(&app, actor), None);
    assert_eq!(leaving(&app, actor), Some(false), "got up to speak");
}

#[test]
fn look_at_turns_to_a_fixture() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![]);
    root(
        &mut app,
        actor,
        bsn! { LookAt { target: {GoalTarget::Scenery("bench".into())} } },
    );
    let heading = heading_toward(
        on_bench_floor(BENCH_START),
        Vec3::new(PRECINCT_SIZE_F, 0.0, 0.0),
    );
    let turn = app.world().get::<TurnTo>(actor).cloned();
    assert_eq!(
        turn,
        Some(TurnTo {
            heading,
            brisk: false
        })
    );
}

fn look_at_bench_mark() -> impl Scene {
    bsn! { LookAt { target: {GoalTarget::Mark("bench".into(), "use".into())} } }
}

#[test]
fn look_at_a_mark_turns_to_the_nearest_in_a_straight_line() {
    // Not the nearest by route, as a travel takes.
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![DOWN_THE_STRIP, ROUND_THE_CORNER]);
    root(&mut app, actor, look_at_bench_mark());
    let heading = heading_toward(
        on_bench_floor(BENCH_START),
        on_bench_floor(ROUND_THE_CORNER),
    );
    let turn = app.world().get::<TurnTo>(actor).map(|turn| turn.heading);
    assert_eq!(turn, Some(heading));
}

#[test]
fn look_at_a_mark_waits_for_its_fixtures_marks() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    spawn_bench(&mut app, actor, vec![DOWN_THE_STRIP]);
    let bench = app
        .world_mut()
        .query_filtered::<Entity, With<SceneryMarks>>()
        .single(app.world())
        .unwrap();
    app.world_mut().entity_mut(bench).remove::<SceneryMarks>();
    root(&mut app, actor, look_at_bench_mark());
    assert_eq!(
        app.world().get::<TurnTo>(actor),
        None,
        "turned with no marks"
    );
    app.world_mut().entity_mut(bench).insert(SceneryMarks(
        [("use".to_owned(), vec![DOWN_THE_STRIP])].into(),
    ));
    advance(&mut app, 1.0);
    assert!(app.world().get::<TurnTo>(actor).is_some(), "no turn");
}

/// A package as `behaviors/test.saga` declares it: a looping sequence using a task, and a timed
/// wait.
const PACKAGE: &str = r#"
task Flourish {
    Random [ Pose { clip: "Wave" }, Pose { clip: "Labor", weight: 2 } ]
}

aspect Guard for Actor {
    goals {
        Sequence { looping: true } [
            Pose { clip: "Dance1", hold: 4 },
            Flourish,
        ],
        Wait { delay: 1, timeout: 5, when: alert, priority: Social },
    }
}"#;

/// The package `PACKAGE` declares, compiled against the app's host.
fn package(app: &App) -> (std::sync::Arc<ScriptModule>, ScriptedAspect) {
    package_of(app, PACKAGE)
}

/// The first package `src` declares, compiled against the app's host.
fn package_of(app: &App, src: &str) -> (std::sync::Arc<ScriptModule>, ScriptedAspect) {
    let host = app.world().resource::<SagaHost>().get();
    let module = futures_lite::future::block_on(compile_module(
        "behaviors/test.saga",
        src,
        host,
        &mut NoImports,
    ))
    .unwrap_or_else(|err| panic!("{err}"))
    .share();
    assert!(
        module.disabled_aspects().is_empty(),
        "{:?}",
        module.disabled_aspects()
    );
    let aspect =
        ScriptedAspect::new(&module.aspects()[0], &bevy::reflect::TypeRegistry::new()).unwrap();
    (module, aspect)
}

/// Attaches `package` to `actor` as `UpdateAspects` does, the trees spawning once it has.
fn attach_whole(package: &ScriptedAspect, app: &mut App, actor: Entity) {
    let mut entity = app.world_mut().entity_mut(actor);
    package.attach(&mut entity);
    package.attach_state(&mut entity);
    package.attached(&mut entity);
}

/// Attaches the package `src` declares to `actor`.
fn attach(app: &mut App, actor: Entity, src: &str) -> std::sync::Arc<ScriptModule> {
    let (module, package) = package_of(app, src);
    attach_whole(&package, app, actor);
    app.world_mut().flush();
    module
}

/// Sets what `alert` reads, and runs the reaction pass, which wakes the actors whose `when`
/// changed.
fn set_alert(app: &mut App, alert: bool) {
    app.world_mut().resource_mut::<Alert>().0 = alert;
    react(app);
}

fn react(app: &mut App) {
    app.world_mut().run_schedule(ReactionPass);
    app.world_mut().flush();
}

/// A lower tree acting, and a higher one whose `when` turns true.
const PRE_EMPTED: &str = r#"
aspect Guard for Actor {
    goals {
        Pose { clip: "Labor", hold: 10 },
        Pose { clip: "Wave", when: alert, priority: Social },
    }
}"#;

#[test]
fn a_higher_tree_pre_empts_a_lower_one() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(&mut app, actor, PRE_EMPTED);
    react(&mut app);
    assert_eq!(playing(&app, actor), labor_held());
    // Woken by the change, though no action has ended.
    set_alert(&mut app, true);
    assert_eq!(playing(&app, actor), wave());
    let labor = app
        .world()
        .iter_entities()
        .filter_map(|entity| Some((entity.get::<Pose>()?, entity.get::<PoseState>()?)))
        .find(|(pose, _)| pose.clip == "Labor")
        .map(|(_, state)| state.started);
    assert_eq!(labor, Some(false), "the pre-empted tree was not reset");
    // Skipped again, the lower tree starts afresh.
    set_alert(&mut app, false);
    assert_eq!(playing(&app, actor), labor_held());
}

#[test]
fn trees_in_one_band_run_in_order_and_a_satisfied_one_passes_on() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Pose { clip: "Wave" },
                Pose { clip: "Labor", hold: 10 },
            }
        }"#,
    );
    assert_eq!(playing(&app, actor), wave());
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), labor_held());
}

#[test]
fn a_when_skips_its_node_and_restarts_it_when_true() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    app.world_mut().resource_mut::<Alert>().0 = true;
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Sequence { looping: true } [
                    Pose { clip: "Wave", when: alert },
                    Pose { clip: "Labor", hold: 10 },
                ],
            }
        }"#,
    );
    react(&mut app);
    assert_eq!(playing(&app, actor), wave());
    // False mid-action: the action stops, the node resets, and its sequence passes over it.
    set_alert(&mut app, false);
    assert_eq!(playing(&app, actor), labor_held());
    let wave_started = app
        .world()
        .iter_entities()
        .filter_map(|entity| Some((entity.get::<Pose>()?, entity.get::<PoseState>()?)))
        .find(|(pose, _)| pose.clip == "Wave")
        .map(|(_, state)| state.started);
    assert_eq!(wave_started, Some(false));
    // Round the loop with it false, it is skipped.
    finish(&mut app, actor);
    assert_eq!(playing(&app, actor), labor_held());
}

#[test]
fn a_when_true_at_the_first_evaluation_is_not_skipped() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    app.world_mut().resource_mut::<Alert>().0 = true;
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals { Pose { clip: "Wave", when: alert } }
        }"#,
    );
    assert_eq!(playing(&app, actor), wave());
}

#[test]
fn a_priority_below_a_root_is_found() {
    let (mut app, _actor) = world_with_actor(GameMode::Play);
    let root = app
        .world_mut()
        .spawn_scene(bsn! {
            Sequence
            Subgoals [ Pose { clip: "Wave" } GoalPriority::Social ]
        })
        .unwrap()
        .id();
    let problems = crate::goal::priority_problems(app.world(), root);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("only a tree's root"), "{problems:?}");
}

fn labor_held() -> Option<(String, Option<f32>)> {
    Some(("Labor".to_owned(), Some(10.0)))
}

/// Faces `mark` while it is near, as the lab's path actor faces the player.
const FACING: &str = r#"
aspect Guard for Actor {
    goals {
        Contingent { when: alert, priority: Social } [
            FaceToward { target: mark },
            Repeat [ Wait { delay: 0.25 } ],
        ],
        Pose { clip: "Labor", hold: 10 },
    }
}"#;

/// The heading of the actor's turn.
fn turning(app: &App, actor: Entity) -> Option<f32> {
    app.world().get::<TurnTo>(actor).map(|turn| turn.heading)
}

#[test]
fn face_toward_turns_and_turns_again_once_its_target_moves_off() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    let mark = app
        .world_mut()
        .spawn(GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 0.0)))
        .id();
    app.world_mut().resource_mut::<Mark>().0 = Some(mark);
    let _module = attach(&mut app, actor, FACING);
    assert_eq!(playing(&app, actor), labor_held());
    set_alert(&mut app, true);
    let toward = heading_toward(Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0));
    assert_eq!(turning(&app, actor), Some(toward));
    assert_eq!(playing(&app, actor), None, "the pose was not stopped");
    // Turned: it faces the mark, and waits.
    app.world_mut()
        .entity_mut(actor)
        .insert(ActorMotion::standing_at(Vec3::ZERO, toward));
    end_turn(&mut app, actor);
    assert_eq!(turning(&app, actor), None);
    // A small step of the mark's is within its slack.
    let near = Vec3::new(5.0, 0.0, 1.0);
    app.world_mut()
        .entity_mut(mark)
        .insert(GlobalTransform::from_translation(near));
    advance(&mut app, 0.3);
    assert_eq!(
        turning(&app, actor),
        None,
        "turned for a step within its slack"
    );
    // A long one is not: the Contingent goes back to it.
    let far = Vec3::new(0.0, 0.0, -5.0);
    app.world_mut()
        .entity_mut(mark)
        .insert(GlobalTransform::from_translation(far));
    advance(&mut app, 0.3);
    assert_eq!(turning(&app, actor), Some(heading_toward(Vec3::ZERO, far)));
    // Out of the `when`, the lower tree starts again.
    set_alert(&mut app, false);
    assert_eq!(turning(&app, actor), None);
    assert_eq!(playing(&app, actor), labor_held());
}

#[test]
fn face_toward_turns_once_its_actor_stands() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let mark = app
        .world_mut()
        .spawn(GlobalTransform::from_translation(THERE))
        .id();
    app.world_mut().resource_mut::<Mark>().0 = Some(mark);
    let _module = attach(
        &mut app,
        actor,
        "aspect Guard for Actor { goals { FaceToward { target: mark } } }",
    );
    assert_eq!(turning(&app, actor), None);
    stand_at(&mut app, actor, Vec3::ZERO);
    advance(&mut app, MOTION_RETRY);
    assert_eq!(
        turning(&app, actor),
        Some(heading_toward(Vec3::ZERO, THERE))
    );
}

#[test]
fn face_toward_without_a_target_fails() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                FaceToward { target: mark },
                Pose { clip: "Wave" },
            }
        }"#,
    );
    assert_eq!(turning(&app, actor), None);
    assert_eq!(playing(&app, actor), wave(), "went on past the failure");
}

/// Goes up to `mark` while it is near, then poses.
const APPROACHING: &str = r#"
aspect Guard for Actor {
    goals {
        Contingent { when: alert, priority: Social } [
            Approach { target: mark },
            Pose { clip: "Wave", hold: 10 },
            Repeat [ Wait { delay: 0.25 } ],
        ],
        Pose { clip: "Labor", hold: 10 },
    }
}"#;

/// Where an approached mark stands: 10 m off along z.
const MARK_AT: Vec3 = Vec3::new(0.0, 0.0, 10.0);

/// Long enough for an approach to look at its target again, in seconds.
const LOOK: f64 = 0.25;

/// An actor at the origin with the package `src`, approaching a mark at `MARK_AT`; the module
/// keeps the package alive.
fn approaching(src: &str) -> (App, Entity, Entity, std::sync::Arc<ScriptModule>) {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    let mark = app
        .world_mut()
        .spawn(GlobalTransform::from_translation(MARK_AT))
        .id();
    app.world_mut().resource_mut::<Mark>().0 = Some(mark);
    let module = attach(&mut app, actor, src);
    set_alert(&mut app, true);
    (app, actor, mark, module)
}

fn move_mark(app: &mut App, mark: Entity, to: Vec3) {
    app.world_mut()
        .entity_mut(mark)
        .insert(GlobalTransform::from_translation(to));
}

fn approach_route(app: &App, actor: Entity) -> Option<RouteTo> {
    app.world().get::<RouteTo>(actor).cloned()
}

fn wave_held() -> Option<(String, Option<f32>)> {
    Some(("Wave".to_owned(), Some(10.0)))
}

#[test]
fn approach_routes_again_once_its_target_has_moved_a_meter() {
    let (mut app, actor, mark, _module) = approaching(APPROACHING);
    let route = |to| RouteTo {
        must_reach: true,
        ..RouteTo::new(to, 1.25, Pace::Run.speed())
    };
    assert_eq!(approach_route(&app, actor), Some(route(MARK_AT)));
    // A short step leaves it the route it has.
    move_mark(&mut app, mark, MARK_AT + Vec3::X * 0.5);
    advance(&mut app, LOOK);
    assert_eq!(approach_route(&app, actor), Some(route(MARK_AT)));
    let moved = MARK_AT + Vec3::X * 1.1;
    move_mark(&mut app, mark, moved);
    advance(&mut app, LOOK);
    assert_eq!(approach_route(&app, actor), Some(route(moved)));
}

#[test]
fn approach_stops_in_range_and_holds_to_the_ranges_edge() {
    let (mut app, actor, mark, _module) = approaching(APPROACHING);
    // In range, but not yet at its stop: on it goes.
    stand_at(&mut app, actor, MARK_AT - Vec3::Z * 1.4);
    advance(&mut app, LOOK);
    assert!(approach_route(&app, actor).is_some(), "stopped early");
    stand_at(&mut app, actor, MARK_AT - Vec3::Z * 1.2);
    advance(&mut app, LOOK);
    assert_eq!(approach_route(&app, actor), None, "still on its route");
    assert_eq!(playing(&app, actor), wave_held());
    // The target steps back, but not out of range.
    move_mark(&mut app, mark, MARK_AT + Vec3::Z * 0.25);
    wake(&mut app, actor);
    assert_eq!(playing(&app, actor), wave_held(), "went after a small step");
    // Out of range: the Contingent goes back to it.
    let off = MARK_AT + Vec3::Z * 0.5;
    move_mark(&mut app, mark, off);
    wake(&mut app, actor);
    assert_eq!(playing(&app, actor), None, "still posing out of range");
    let goal = approach_route(&app, actor).map(|route| route.goal);
    assert_eq!(goal, Some(off));
}

#[derive(Resource, Default)]
struct RoutesAsked(usize);

#[test]
fn approach_changes_pace_on_the_route_it_has() {
    let (mut app, actor, _mark, _module) = approaching(APPROACHING);
    app.init_resource::<RoutesAsked>();
    app.add_observer(|_: On<Insert<RouteTo>>, mut asked: ResMut<RoutesAsked>| asked.0 += 1);
    for (off, pace) in [(4.5, Pace::Trot), (2.0, Pace::Walk)] {
        stand_at(&mut app, actor, MARK_AT - Vec3::Z * off);
        advance(&mut app, LOOK);
        let speed = approach_route(&app, actor).map(|route| route.speed);
        assert_eq!(speed, Some(pace.speed()), "{off} m off");
    }
    assert_eq!(app.world().resource::<RoutesAsked>().0, 0, "routed again");
}

#[test]
fn approach_goes_on_from_where_its_target_was() {
    let (mut app, actor, mark, _module) = approaching(APPROACHING);
    // The route ends just as the target, not yet a meter off, steps out of range.
    let moved = MARK_AT + Vec3::Z * 0.8;
    move_mark(&mut app, mark, moved);
    stand_at(&mut app, actor, MARK_AT - Vec3::Z * 1.2);
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFinished { entity })
    });
    let goal = approach_route(&app, actor).map(|route| route.goal);
    assert_eq!(goal, Some(moved));
}

#[test]
fn approach_that_gives_up_fails() {
    let (mut app, actor, _mark, _module) = approaching(APPROACHING);
    end_route(&mut app, actor, |entity, world| {
        world.trigger(ActionFailed { entity })
    });
    assert_eq!(approach_route(&app, actor), None, "routed again");
    assert_eq!(playing(&app, actor), labor_held());
}

#[test]
fn approach_without_a_target_fails() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    stand_at(&mut app, actor, Vec3::ZERO);
    let _module = attach(&mut app, actor, APPROACHING);
    set_alert(&mut app, true);
    assert_eq!(approach_route(&app, actor), None);
    assert_eq!(playing(&app, actor), labor_held());
}

#[test]
fn approach_keeps_its_route_while_at_a_door() {
    let (mut app, actor, mark, _module) = approaching(APPROACHING);
    app.world_mut().entity_mut(actor).insert(DoorWork {
        stop: DoorStop {
            door: Entity::PLACEHOLDER,
            open: true,
        },
        opened: None,
    });
    let moved = MARK_AT + Vec3::X * 3.0;
    move_mark(&mut app, mark, moved);
    advance(&mut app, LOOK);
    let goal = |app: &App| approach_route(app, actor).map(|route| route.goal);
    assert_eq!(goal(&app), Some(MARK_AT), "left the door");
    // Done there, it takes the new one.
    app.world_mut().entity_mut(actor).remove::<DoorWork>();
    advance(&mut app, LOOK);
    assert_eq!(goal(&app), Some(moved));
}

#[test]
fn approach_takes_its_range_and_urgency() {
    let (app, actor, _mark, _module) = approaching(
        r#"aspect Guard for Actor {
            goals { Approach { target: mark, range: 3, urgency: Leisurely } }
        }"#,
    );
    let route = approach_route(&app, actor).map(|route| (route.reach, route.speed));
    assert_eq!(route, Some((2.75, Pace::Walk.speed())));
}

/// Ends the actor's turn, as the body does.
/// Its stand gone, as when the player falls, an actor on its way there stops, though a swing it has
/// begun plays on.
#[test]
fn maneuver_stops_once_its_stand_is_gone() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let stand = CircleStand {
        bearing: 0.0,
        point: Vec3::X * 3.0,
        must_close: false,
        player_velocity: Vec3::ZERO,
    };
    app.world_mut().entity_mut(actor).insert((
        ActorMotion::standing_at(Vec3::ZERO, 0.0),
        ActorIntent::default(),
        stand,
    ));
    root(&mut app, actor, bsn! { Maneuver });
    assert_eq!(
        app.world().get::<RouteTo>(actor).map(|route| route.goal),
        Some(stand.point)
    );
    let swing = PlayClip {
        clip: "SlashHorizontal".into(),
        ..default()
    };
    let mut entity = app.world_mut().entity_mut(actor);
    entity.insert(swing.clone()).remove::<CircleStand>();
    entity.get_mut::<ActorIntent>().unwrap().speed = 3.0;
    advance(&mut app, 0.3);
    assert!(app.world().get::<RouteTo>(actor).is_none(), "walks on");
    assert_eq!(app.world().get::<ActorIntent>(actor).unwrap().speed, 0.0);
    assert_eq!(app.world().get::<PlayClip>(actor), Some(&swing));
}

/// A stand that moves a little does not stir an actor, unless it leaves the player out of reach.
#[test]
fn maneuver_does_not_rest_out_of_reach() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let mut stand = CircleStand {
        bearing: 0.0,
        point: Vec3::ZERO,
        must_close: false,
        player_velocity: Vec3::ZERO,
    };
    app.world_mut().entity_mut(actor).insert((
        ActorMotion::standing_at(Vec3::ZERO, 0.0),
        ActorIntent::default(),
        stand,
    ));
    root(&mut app, actor, bsn! { Maneuver });
    stand.point = Vec3::X * 0.4;
    app.world_mut().entity_mut(actor).insert(stand);
    advance(&mut app, 0.3);
    assert!(app.world().get::<RouteTo>(actor).is_none(), "stirs");
    stand.must_close = true;
    app.world_mut().entity_mut(actor).insert(stand);
    advance(&mut app, 0.3);
    assert_eq!(
        app.world().get::<RouteTo>(actor).map(|route| route.goal),
        Some(stand.point)
    );
}

/// A foe at the origin, and a player who has him in reach, or nearly, and backs away.
struct Kiting {
    app: App,
    foe: Entity,
    player: f32,
}

impl Kiting {
    const TICK: f32 = 1.0 / 64.0;
    /// How far from the player the foe stands, and how far off he can strike them.
    const STAND: f32 = 1.5;
    const REACH: f32 = 1.75;

    fn new(player: f32) -> Self {
        let (mut app, foe) = world_with_actor(GameMode::Play);
        stand_at(&mut app, foe, Vec3::ZERO);
        app.world_mut()
            .entity_mut(foe)
            .insert(ActorIntent::default());
        let mut kiting = Self { app, foe, player };
        kiting.place_stand(0.0);
        root(&mut kiting.app, foe, bsn! { Maneuver });
        kiting
    }

    fn foe_at(&self) -> Vec3 {
        self.app
            .world()
            .get::<ActorMotion>(self.foe)
            .unwrap()
            .position
    }

    fn place_stand(&mut self, speed: f32) {
        let stand = CircleStand {
            bearing: std::f32::consts::PI,
            point: Vec3::X * (self.player - Self::STAND),
            must_close: self.player - self.foe_at().x > Self::REACH,
            player_velocity: Vec3::X * speed,
        };
        self.app.world_mut().entity_mut(self.foe).insert(stand);
    }

    /// The player walks away at `speed` for `secs`, the foe's body following his route in a
    /// straight line. Returns his speed in each tick.
    fn walk(&mut self, speed: f32, secs: f32) -> Vec<f32> {
        (0..(secs / Self::TICK) as u32)
            .map(|_| {
                self.player += speed * Self::TICK;
                self.place_stand(speed);
                advance(&mut self.app, f64::from(Self::TICK));
                let Some(route) = self.app.world().get::<RouteTo>(self.foe).cloned() else {
                    return 0.0;
                };
                let at = self.foe_at();
                let left = route.goal - at;
                if left.length() <= route.reach {
                    end_route(&mut self.app, self.foe, |entity, world| {
                        world.trigger(ActionFinished { entity });
                    });
                    return 0.0;
                }
                let step = left.normalize() * route.speed * Self::TICK;
                stand_at(&mut self.app, self.foe, at + step);
                route.speed
            })
            .collect()
    }
}

/// Once he has seen a player backing away or walking off, a foe follows without stopping, even for a
/// tick, which would flicker his gait; and once they stop, so does he, with them in reach.
#[test]
fn maneuver_follows_a_retreating_player_without_stopping() {
    for player in [1.5, 1.7, 2.0, 2.6, 4.0] {
        for speed in [Pace::Walk.speed(), Pace::Trot.speed()] {
            let mut kiting = Kiting::new(player);
            let speeds = kiting.walk(speed, 8.0);
            let set_out = speeds.iter().position(|&speed| speed > 0.0).unwrap();
            // From his first look at them moving: until then he may end the route he was on.
            let looked = set_out + (LOOK as f32 / Kiting::TICK).ceil() as usize;
            let stops: Vec<usize> = (looked..speeds.len())
                .filter(|&tick| speeds[tick] == 0.0)
                .collect();
            let changes = speeds[looked..]
                .windows(2)
                .filter(|pair| pair[0] != pair[1])
                .count();
            assert!(
                stops.is_empty(),
                "stood in ticks {stops:?}, from {player} m at {speed} m/s"
            );
            assert!(changes <= 2, "{changes} changes of pace, from {player} m");
            let gap = kiting.player - kiting.foe_at().x;
            // One who trots after a trotting player falls no farther behind.
            assert!(
                (1.0..=player.max(3.0) + 0.1).contains(&gap),
                "{gap} m behind"
            );

            let stopping = kiting.walk(0.0, 3.0);
            let still = stopping.iter().rev().take_while(|&&speed| speed == 0.0);
            assert!(still.count() > 64, "still moving after they stopped");
            let gap = kiting.player - kiting.foe_at().x;
            assert!((1.0..=Kiting::REACH).contains(&gap), "stopped {gap} m off");
        }
    }
}

fn end_turn(app: &mut App, actor: Entity) {
    let world = app.world_mut();
    world.entity_mut(actor).remove::<TurnTo>();
    world.trigger(ActionFinished { entity: actor });
    world.flush();
}

fn roots(app: &App, actor: Entity) -> Vec<Entity> {
    app.world()
        .get::<crate::Goals>(actor)
        .map(|goals| goals.iter().collect())
        .unwrap_or_default()
}

#[test]
fn a_package_spawns_its_trees_where_it_attaches() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let (_module, package) = package(&app);
    attach_whole(&package, &mut app, actor);
    app.world_mut().flush();
    let first = roots(&app, actor);
    assert_eq!(first.len(), 2);
    for root in first.iter() {
        let key = app.world().get::<crate::GoalPackage>(*root).unwrap();
        assert_eq!(key.0, "behaviors::test::Guard");
    }
    // The trees run as the Rust-built ones do, the task expanded in place.
    assert_eq!(playing(&app, actor), dance());
    finish(&mut app, actor);
    let clip = playing(&app, actor).map(|(clip, _)| clip);
    assert!(
        matches!(clip.as_deref(), Some("Wave" | "Labor")),
        "{clip:?}"
    );

    // Attached again, as when the actor's aspects are applied again, it replaces its trees.
    attach_whole(&package, &mut app, actor);
    app.world_mut().flush();
    let second = roots(&app, actor);
    assert_eq!(second.len(), 2);
    assert!(first
        .iter()
        .all(|root| app.world().get_entity(*root).is_err()));
    assert_eq!(playing(&app, actor), dance());

    package.detach(&mut app.world_mut().entity_mut(actor));
    app.world_mut().flush();
    assert!(roots(&app, actor).is_empty());
    assert_eq!(playing(&app, actor), None);
}

#[test]
fn trees_dump_as_text() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let (_module, package) = package(&app);
    attach_whole(&package, &mut app, actor);
    app.world_mut().flush();
    react(&mut app);
    let dump = crate::dump_trees(app.world(), actor);
    let lines: Vec<&str> = dump.lines().collect();
    let expected = [
        "behaviors::test::Guard:",
        "  Sequence { looping: true } SequenceState { index: 0 } @ behaviors/test.saga:8:9",
        "    Pose { clip: \"Dance1\", hold: Some(4.0) } PoseState { started: true, done: false } \
         @ behaviors/test.saga:9:13",
        "    Random { no_repeat: false } RandomState { chosen: None, failed: [], skipped: [] } \
         @ behaviors/test.saga:3:5, via 10:13",
        "      Pose { clip: \"Wave\", hold: None } PoseState { started: false, done: false } \
         @ behaviors/test.saga:3:14, via 10:13",
        "      Pose { clip: \"Labor\", hold: None } PoseState { started: false, done: false } \
         weight 2 @ behaviors/test.saga:3:37, via 10:13",
        "behaviors::test::Guard:",
        "  Wait { delay: 1.0 } WaitState { started: None } priority Social when alert (false) \
         timeout 5 s @ behaviors/test.saga:12:9",
    ];
    assert_eq!(lines, expected);
}

/// The lane each of the actor's trees was rooted in, in their order.
fn lanes(app: &App, actor: Entity) -> Vec<GoalLane> {
    roots(app, actor)
        .iter()
        .map(|&root| *app.world().get::<GoalLane>(root).unwrap())
        .collect()
}

#[test]
fn a_trees_lane_follows_from_its_goals() {
    use GoalLane::{Body, Voice};
    let (mut app, actor) = world_with_actor(GameMode::Edit);
    let _module = attach(
        &mut app,
        actor,
        r#"
        task Remark { Say { line: "a" } }
        aspect Guard for Actor {
            goals {
                Sequence [ Say { line: "a" }, Wait { delay: 1 }, Say { line: "b" } ],
                Sequence [ Say { line: "a" }, Pose { clip: "Wave" } ],
                Repeat [ Wait { delay: 1 } ],
                Remark { weight: 2 },
                Sequence { lane: Body } [ Remark ],
                Sequence { lane: Voice } [ Remark, Pose { clip: "Wave" } ],
            }
        }"#,
    );
    assert_eq!(lanes(&app, actor), [Voice, Body, Body, Voice, Body, Body]);
}

#[test]
fn the_body_walks_while_the_voice_speaks() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Pose { clip: "Labor", hold: 10 },
                Say { line: "Halt" },
            }
        }"#,
    );
    assert_eq!(playing(&app, actor), labor_held());
    assert_eq!(saying(&app, actor), Some("Halt"));
    // The line ending leaves the body's action alone.
    advance(&mut app, 1.0);
    assert_eq!(saying(&app, actor), None);
    assert_eq!(playing(&app, actor), labor_held());
}

#[test]
fn voice_trees_are_drawn_by_weight() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Say { line: "a", when: alert, weight: 3 },
                Say { line: "b", when: alert },
            }
        }"#,
    );
    let mut said = Vec::new();
    for _ in 0..400 {
        set_alert(&mut app, true);
        said.push(saying(&app, actor).expect("nothing said").to_owned());
        set_alert(&mut app, false);
    }
    let a = said.iter().filter(|line| *line == "a").count();
    assert!((260..=340).contains(&a), "{a} of 400 were a, not about 300");
}

#[test]
fn a_voice_tree_keeps_the_voice_until_a_higher_band_takes_it() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Say { line: "a", seconds: 5 },
                Say { line: "b", when: alert },
                Say { line: "c", when: alert, priority: Social, seconds: 5 },
            }
        }"#,
    );
    assert_eq!(saying(&app, actor), Some("a"));
    set_alert(&mut app, true);
    assert_eq!(
        saying(&app, actor),
        Some("c"),
        "the higher band did not take the voice"
    );
    let a = roots(&app, actor)[0];
    let started = app.world().get::<SayState>(a).unwrap().started;
    assert_eq!(started, None, "the pre-empted tree was not reset");
}

#[test]
fn a_voice_tree_keeps_the_voice_against_its_own_band() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Say { line: "a", seconds: 5 },
                Say { line: "b", when: alert },
            }
        }"#,
    );
    assert_eq!(saying(&app, actor), Some("a"));
    set_alert(&mut app, true);
    assert_eq!(saying(&app, actor), Some("a"));
    advance(&mut app, 5.0);
    assert_eq!(saying(&app, actor), Some("b"));
}

#[test]
fn the_bodys_band_floors_the_voice() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Pose { clip: "Wave", when: alert, priority: Mission },
                Pose { clip: "Labor", hold: 10 },
                Say { line: "gossip", priority: Social, seconds: 5 },
                Say { line: "bark", when: alert, priority: Mission },
            }
        }"#,
    );
    assert_eq!(saying(&app, actor), Some("gossip"));
    // The fight silences the gossip, and a bark of its band speaks.
    set_alert(&mut app, true);
    assert_eq!(playing(&app, actor), wave());
    assert_eq!(saying(&app, actor), Some("bark"));
    let gossip = roots(&app, actor)[2];
    assert_eq!(app.world().get::<SayState>(gossip).unwrap().started, None);
}

#[test]
fn a_remark_ending_quiets_the_voice_before_the_next_is_drawn() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    app.insert_resource(QuietFor(10.0));
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Say { line: "a" },
                Say { line: "b", weight: 0.001 },
            }
        }"#,
    );
    assert_eq!(saying(&app, actor), Some("a"));
    // The evaluation in which `a` ends draws nothing: the quiet `a` leaves already holds.
    advance(&mut app, 1.0);
    assert_eq!(
        saying(&app, actor),
        None,
        "a second remark followed at once"
    );
    advance(&mut app, 10.0);
    assert_eq!(saying(&app, actor), Some("b"));
}

#[test]
fn a_quiet_voice_finishes_its_tree_and_starts_no_other() {
    let (mut app, actor) = world_with_actor(GameMode::Play);
    app.insert_resource(QuietFor(10.0));
    let _module = attach(
        &mut app,
        actor,
        r#"aspect Guard for Actor {
            goals {
                Sequence [ Say { line: "a" }, Say { line: "b" } ],
                Say { line: "c", when: alert },
            }
        }"#,
    );
    assert_eq!(saying(&app, actor), Some("a"));
    advance(&mut app, 1.0);
    assert_eq!(
        saying(&app, actor),
        Some("b"),
        "the quiet cut the tree short"
    );
    advance(&mut app, 1.0);
    assert_eq!(saying(&app, actor), None);
    set_alert(&mut app, true);
    assert_eq!(saying(&app, actor), None, "a tree started while quiet");
    advance(&mut app, 9.0);
    assert_eq!(saying(&app, actor), None);
    advance(&mut app, 1.0);
    assert_eq!(saying(&app, actor), Some("c"));
}
