use std::time::Duration;

use bevy::{
    prelude::*,
    state::{app::StatesPlugin, state::StateTransition},
};
use panoply_actors::{
    heading_toward, ActionFailed, ActionFinished, ActorIntent, ActorMotion, Pace, PlayClip,
    RouteTo, TurnTo,
};
use panoply_core::GameMode;

use crate::{
    goal::wake_goals, random::weight_problems, Contingent, Goal, GoalContext, GoalCooldown,
    GoalCooldownEnded, GoalEval, GoalOf, GoalOutcome, GoalRng, GoalTarget, GoalTimeout, GoalWake,
    GoalWeight, LookAt, PanoplyGoalsPlugin, Pose, Random, Repeat, Sequence, Subgoals, Travel, Wait,
};

/// An app in `mode`, with an actor.
fn world_with_actor(mode: GameMode) -> (App, Entity) {
    let mut app = App::new();
    // What spawning a scene needs, and the mode.
    app.add_plugins((
        TaskPoolPlugin::default(),
        AssetPlugin::default(),
        bevy::scene::ScenePlugin,
        StatesPlugin,
        PanoplyGoalsPlugin,
    ))
    .insert_state(mode);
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

#[derive(Component, Default)]
struct FailsState;

impl Goal for Fails {
    type State = FailsState;

    fn evaluate(_: &mut GoalContext, _: Entity) -> GoalOutcome {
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
    world
        .resource_mut::<Time<Virtual>>()
        .advance_by(Duration::from_secs_f64(seconds));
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
    assert_eq!(turn, Some(TurnTo { heading }));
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
