//! The goal runtime: the relations that make a tree, and the walk that evaluates it.

use bevy::prelude::*;
use panoply_actors::{ActionFailed, ActionFinished, ActorIntent, PlayClip, RouteTo, TurnTo};
use panoply_core::{screen_open, GameMode};

use crate::{
    node_fields::{after_node, before_node, reset_node_fields, BeforeNode},
    package::node_label,
    random::weight_problems,
};

/// The root of a goal tree, and the actor whose goal it is. The tree despawns with the actor.
#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
#[relationship(relationship_target = Goals)]
pub struct GoalOf(pub Entity);

/// The roots of an actor's goal trees.
#[derive(Component, Reflect, Debug, Default)]
#[reflect(Component)]
#[relationship_target(relationship = GoalOf, linked_spawn)]
pub struct Goals(Vec<Entity>);

/// A goal's parent in its tree. Not a `ChildOf`, so trees sit outside transform propagation.
#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
#[relationship(relationship_target = Subgoals)]
pub struct SubgoalOf(pub Entity);

/// A goal's children, in order, despawned with it.
#[derive(Component, Reflect, Debug, Default)]
#[reflect(Component)]
#[relationship_target(relationship = SubgoalOf, linked_spawn)]
pub struct Subgoals(Vec<Entity>);

/// What evaluating a goal gives.
#[derive(Debug, Clone, PartialEq)]
pub enum GoalOutcome {
    Satisfied,
    Failed,
    /// Not done, and nothing to do until something changes: the actor's action finishing or
    /// failing, or a wake a goal asked for.
    Waiting,
    /// The body action to take. The goal waits for it once taken.
    Act(BodyAction),
    /// Unavailable for now, which is not an error: its parent passes over it.
    Skipped,
}

/// A body action a goal asks of its actor (R43).
#[derive(Debug, Clone, PartialEq)]
pub enum BodyAction {
    PlayClip(PlayClip),
    RouteTo(RouteTo),
    TurnTo(TurnTo),
}

impl BodyAction {
    fn take(self, actor: &mut EntityWorldMut) {
        match self {
            Self::PlayClip(play) => actor.insert(play),
            Self::RouteTo(route) => actor.insert(route),
            Self::TurnTo(turn) => actor.insert(turn),
        };
    }

    /// Stops whatever body action a goal gave `actor`, which counts as pre-empting it: no
    /// `ActionFinished`. An actor stopped on its way stands where it is.
    pub(crate) fn stop(actor: &mut EntityWorldMut) {
        actor.remove::<(PlayClip, RouteTo, TurnTo)>();
        if let Some(mut intent) = actor.get_mut::<ActorIntent>() {
            intent.speed = 0.0;
        }
    }
}

/// A goal type: a component of its immutable parameters, which requires its state (`State`) and
/// its `GoalEval`.
pub trait Goal: Component + std::fmt::Debug {
    /// The goal's state, whose default is the state it starts or restarts in.
    type State: Component + Default + std::fmt::Debug;

    /// Evaluates the goal on entity `node`.
    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome;

    /// Undoes what a scoped goal did as it started, if it has started and not ended: it is reset,
    /// or cut short by a timeout or its tree's removal.
    fn exit(_world: &mut World, _node: Entity) {}
}

/// How to evaluate, exit, reset and describe a goal, whatever its type: function pointers
/// monomorphized for it, so the walk calls a node's goal without knowing its type.
#[derive(Component, Debug, Clone, Copy)]
pub struct GoalEval {
    evaluate: fn(&mut GoalContext, Entity) -> GoalOutcome,
    exit: fn(&mut World, Entity),
    reset: fn(&mut World, Entity),
    /// The goal and its state, as they print: `Wait { delay: 1.0 } WaitState { started: None }`.
    pub describe: fn(&World, Entity) -> Option<String>,
}

impl GoalEval {
    pub fn of<T: Goal>() -> Self {
        Self {
            evaluate: T::evaluate,
            exit: T::exit,
            reset: |world, node| {
                T::exit(world, node);
                world.entity_mut(node).insert(T::State::default());
            },
            describe: |world, node| {
                let goal = world.get::<T>(node)?;
                let state = world.get::<T::State>(node)?;
                Some(format!("{goal:?} {state:?}"))
            },
        }
    }
}

/// What a goal's evaluation reads and changes: the world, and the actor whose tree it is.
pub struct GoalContext<'w> {
    pub world: &'w mut World,
    pub actor: Entity,
}

impl GoalContext<'_> {
    /// Evaluates the goal on `node`, a child, so a combinator acts on its result in the same pass.
    /// The node's `timeout` and `cooldown` apply around its goal.
    pub fn evaluate(&mut self, node: Entity) -> GoalOutcome {
        let Some(eval) = self.world.get::<GoalEval>(node).copied() else {
            warn!("Goal node {node} has no goal");
            return GoalOutcome::Failed;
        };
        let outcome = match before_node(self, node) {
            BeforeNode::Evaluate => (eval.evaluate)(self, node),
            BeforeNode::Outcome(outcome) => outcome,
        };
        after_node(self, node, &outcome);
        outcome
    }

    /// Puts the goal on `node`, and every goal under it, back in its starting state, each scoped
    /// goal among them exited.
    pub fn reset(&mut self, node: Entity) {
        if let Some(eval) = self.world.get::<GoalEval>(node).copied() {
            (eval.reset)(self.world, node);
        }
        reset_node_fields(self.world, node);
        for child in subgoals(self.world, node) {
            self.reset(child);
        }
    }

    /// The time goals go by, in seconds ([`GoalClock`]).
    pub fn now(&self) -> f64 {
        goal_time(self.world)
    }

    /// Asks for the actor's trees to be evaluated again at `time`, if nothing else does it sooner
    /// (R49). Each evaluation forgets the wakes asked for before it, so a goal still waiting asks
    /// again.
    pub fn wake_at(&mut self, time: f64) {
        let mut actor = self.world.entity_mut(self.actor);
        match actor.get_mut::<GoalWake>() {
            Some(mut wake) => wake.0 = wake.0.min(time),
            None => {
                actor.insert(GoalWake(time));
            }
        }
    }

    /// Whether a goal has asked for a wake in this evaluation.
    pub fn wake_pending(&self) -> bool {
        self.world.get::<GoalWake>(self.actor).is_some()
    }
}

/// The time goals go by, in seconds: the game's clock, which stops while it is paused, and while a
/// screen is open, so a goal's deadlines hold behind it.
#[derive(Resource, Reflect, Debug, Default, Clone, Copy, PartialEq)]
#[reflect(Resource)]
pub struct GoalClock(pub f64);

fn goal_time(world: &World) -> f64 {
    world
        .get_resource::<GoalClock>()
        .map_or(0.0, |clock| clock.0)
}

pub(crate) fn tick_goal_clock(time: Res<Time<Virtual>>, mut clock: ResMut<GoalClock>) {
    clock.0 += time.delta_secs_f64();
}

/// When an actor's trees are next evaluated, in `GoalContext::now`'s seconds, though no action
/// ends: the earliest a goal asked for in the last evaluation.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct GoalWake(pub f64);

/// Exits the goal on `node` and every goal under it, without resetting them: their tree is cut
/// short.
pub(crate) fn exit_tree(world: &mut World, node: Entity) {
    if let Some(eval) = world.get::<GoalEval>(node).copied() {
        (eval.exit)(world, node);
    }
    for child in subgoals(world, node) {
        exit_tree(world, child);
    }
}

/// The children of `node`, in order.
pub(crate) fn subgoals(world: &World, node: Entity) -> Vec<Entity> {
    world
        .get::<Subgoals>(node)
        .map(|subgoals| subgoals.iter().collect())
        .unwrap_or_default()
}

/// The roots of `actor`'s trees.
fn roots(world: &World, actor: Entity) -> Vec<Entity> {
    world
        .get::<Goals>(actor)
        .map(|goals| goals.iter().collect())
        .unwrap_or_default()
}

/// Whether goals run: only in play, so actors hold still while they are edited.
fn playing(world: &World) -> bool {
    world
        .get_resource::<State<GameMode>>()
        .is_some_and(|mode| *mode.get() == GameMode::Play)
}

/// Evaluates each of `actor`'s trees, and takes the action one asks for. While a screen is open,
/// it waits for the screen to close, as a wake due at once.
fn evaluate_goals(world: &mut World, actor: Entity) {
    if !playing(world) {
        return;
    }
    let now = goal_time(world);
    let held = screen_open(world);
    let Ok(mut entity) = world.get_entity_mut(actor) else {
        return;
    };
    if held {
        entity.insert(GoalWake(now));
        return;
    }
    entity.remove::<GoalWake>();
    for root in roots(world, actor) {
        let outcome = GoalContext { world, actor }.evaluate(root);
        match outcome {
            GoalOutcome::Act(action) => {
                if let Ok(mut actor) = world.get_entity_mut(actor) {
                    action.take(&mut actor);
                }
            }
            GoalOutcome::Failed => {
                warn!("Goal {} of actor {actor} failed", node_label(world, root));
            }
            GoalOutcome::Satisfied | GoalOutcome::Waiting | GoalOutcome::Skipped => {}
        }
    }
    // An actor walks on from a corner it rounded (`RouteTo::then`) until its next route comes; if
    // its trees asked for none, it stops.
    if let Ok(mut actor) = world.get_entity_mut(actor) {
        if !actor.contains::<RouteTo>() {
            if let Some(mut intent) = actor.get_mut::<ActorIntent>() {
                intent.speed = 0.0;
            }
        }
    }
}

/// A tree's first evaluation, once it is rooted at its actor, after reporting what is wrong with
/// it.
pub(crate) fn evaluate_new_tree(
    insert: On<Insert<GoalOf>>,
    roots: Query<&GoalOf>,
    mut commands: Commands,
) {
    let root = insert.entity;
    if let Ok(&GoalOf(actor)) = roots.get(root) {
        commands.queue(move |world: &mut World| {
            for problem in weight_problems(world, root) {
                warn!("{problem}, in the tree of actor {actor}");
            }
            evaluate_goals(world, actor);
        });
    }
}

/// Evaluates an actor's trees when its body action finishes.
pub(crate) fn evaluate_on_finished(finished: On<ActionFinished>, mut commands: Commands) {
    let actor = finished.entity;
    commands.queue(move |world: &mut World| evaluate_goals(world, actor));
}

/// Evaluates an actor's trees when its body action gives up.
pub(crate) fn evaluate_on_failed(failed: On<ActionFailed>, mut commands: Commands) {
    let actor = failed.entity;
    commands.queue(move |world: &mut World| evaluate_goals(world, actor));
}

/// Evaluates the trees of each actor whose wake has come.
pub(crate) fn wake_goals(world: &mut World) {
    let now = goal_time(world);
    let due: Vec<Entity> = world
        .query::<(Entity, &GoalWake)>()
        .iter(world)
        .filter(|(_, wake)| wake.0 <= now)
        .map(|(actor, _)| actor)
        .collect();
    for actor in due {
        evaluate_goals(world, actor);
    }
}

/// The actors that have goal trees.
fn actors_with_goals(world: &mut World) -> Vec<Entity> {
    world
        .query_filtered::<Entity, With<Goals>>()
        .iter(world)
        .collect()
}

/// Entering play starts every actor's trees.
pub(crate) fn start_goals(world: &mut World) {
    for actor in actors_with_goals(world) {
        evaluate_goals(world, actor);
    }
}

/// Leaving play stops every actor's goals: its body action ends, and its trees go back to their
/// starting state, so the next play starts them afresh rather than resuming from whatever was
/// edited in between.
pub(crate) fn stop_goals(world: &mut World) {
    for actor in actors_with_goals(world) {
        let mut entity = world.entity_mut(actor);
        BodyAction::stop(&mut entity);
        entity.remove::<GoalWake>();
        for root in roots(world, actor) {
            GoalContext { world, actor }.reset(root);
        }
    }
}
