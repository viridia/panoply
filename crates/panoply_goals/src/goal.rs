//! The goal runtime: the relations that make a tree, and the walk that evaluates it.

use bevy::prelude::*;
use panoply_actors::{ActionFailed, ActionFinished, ActorIntent, PlayClip, RouteTo, TurnTo};
use panoply_core::{screen_open, GameMode, ScreenExempt};
use panoply_saga::Reactions;

use crate::{
    node_fields::{after_node, before_node, reset_node_fields, BeforeNode},
    package::node_label,
    random::weight_problems,
    GoalPriority, GoalWhen, GoalWhenState,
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

impl GoalOutcome {
    /// The goal is under way: it acts, or waits for its action or a wake.
    pub fn running(&self) -> bool {
        matches!(self, Self::Act(_) | Self::Waiting)
    }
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

/// The root of the tree that last ran an actor's body: the first of its trees, by priority, whose
/// evaluation acted or waited.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct ActiveGoal(pub Entity);

/// The tree rooted here has failed, and been reported; gone as the tree resets.
#[derive(Component, Debug)]
pub(crate) struct GoalFailed;

/// The priority of the tree rooted at `root`.
fn priority(world: &World, root: Entity) -> GoalPriority {
    world.get::<GoalPriority>(root).copied().unwrap_or_default()
}

/// Evaluates `actor`'s trees from the highest priority down, until one acts or waits, and takes
/// the action it asks for. A tree that ran before and has lost to another is pre-empted: the
/// actor's action stops and the tree resets, to start afresh when it next wins. While a screen is
/// open, evaluation waits for the screen to close, as a wake due at once, unless the actor is
/// [`ScreenExempt`].
fn evaluate_goals(world: &mut World, actor: Entity) {
    if !playing(world) {
        return;
    }
    let now = goal_time(world);
    let screen = screen_open(world);
    let Ok(mut entity) = world.get_entity_mut(actor) else {
        return;
    };
    let held = screen && !entity.contains::<ScreenExempt>();
    if held {
        entity.insert(GoalWake(now));
        return;
    }
    entity.remove::<GoalWake>();
    let mut roots = roots(world, actor);
    // Stable, so trees in one band keep their order.
    roots.sort_by_key(|&root| std::cmp::Reverse(priority(world, root)));
    let mut winner = None;
    let mut evaluated = Vec::new();
    for root in roots {
        evaluated.push(root);
        let outcome = GoalContext { world, actor }.evaluate(root);
        match outcome {
            GoalOutcome::Act(action) => {
                winner = Some((root, Some(action)));
                break;
            }
            GoalOutcome::Waiting => {
                winner = Some((root, None));
                break;
            }
            // Reported as it fails, not at each evaluation it stays failed.
            GoalOutcome::Failed if !world.entity(root).contains::<GoalFailed>() => {
                warn!("Goal {} of actor {actor} failed", node_label(world, root));
                world.entity_mut(root).insert(GoalFailed);
            }
            GoalOutcome::Failed | GoalOutcome::Satisfied | GoalOutcome::Skipped => {}
        }
    }
    // The tree that ran last is pre-empted if a tree above it won. One evaluated and not running
    // ended, or was skipped, on its own; one despawned went with its package.
    let active = world.get::<ActiveGoal>(actor).map(|active| active.0);
    if let Some(lost) = active.filter(|active| !evaluated.contains(active)) {
        if world.get_entity(lost).is_ok() {
            debug!(
                "Goal {} of actor {actor} pre-empted",
                node_label(world, lost)
            );
            BodyAction::stop(&mut world.entity_mut(actor));
            GoalContext { world, actor }.reset(lost);
        }
    }
    if let Ok(mut entity) = world.get_entity_mut(actor) {
        match winner {
            Some((root, action)) => {
                entity.insert(ActiveGoal(root));
                if let Some(action) = action {
                    action.take(&mut entity);
                }
            }
            None => {
                entity.remove::<ActiveGoal>();
            }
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
            let problems = weight_problems(world, root)
                .into_iter()
                .chain(priority_problems(world, root));
            for problem in problems.collect::<Vec<_>>() {
                warn!("{problem}, in the tree of actor {actor}");
            }
            evaluate_goals(world, actor);
        });
    }
}

/// The nodes under `root` that carry a priority, which means nothing below a tree's root.
pub(crate) fn priority_problems(world: &World, root: Entity) -> Vec<String> {
    fn walk(world: &World, node: Entity, out: &mut Vec<String>) {
        for child in subgoals(world, node) {
            if world.get::<GoalPriority>(child).is_some() {
                out.push(format!(
                    "Goal {} has a priority, which only a tree's root takes",
                    node_label(world, child)
                ));
            }
            walk(world, child, out);
        }
    }
    let mut out = Vec::new();
    walk(world, root, &mut out);
    out
}

/// The actor whose tree holds `node`, found up its tree.
fn actor_of(world: &World, mut node: Entity) -> Option<Entity> {
    loop {
        if let Some(&GoalOf(actor)) = world.get::<GoalOf>(node) {
            return Some(actor);
        }
        node = world.get::<SubgoalOf>(node)?.0;
    }
}

/// Evaluates the trees of each actor a `when` of which has changed since it was last seen, after
/// the reaction pass has brought the cells up to date. Every `when` is looked at, evaluated or
/// not, so one in a tree that is not running never wakes its actor twice for one change.
pub(crate) fn wake_on_when(world: &mut World) {
    if !playing(world) || screen_open(world) || !world.contains_resource::<Reactions>() {
        return;
    }
    let mut changed = Vec::new();
    let mut whens = world.query::<(Entity, &GoalWhen, &mut GoalWhenState)>();
    world.resource_scope(|world, reactions: Mut<Reactions>| {
        for (node, when, mut state) in whens.iter_mut(world) {
            let value = reactions.value(when.cell);
            if value != state.seen {
                state.seen = value;
                changed.push(node);
            }
        }
    });
    let mut actors: Vec<Entity> = changed
        .into_iter()
        .filter_map(|node| actor_of(world, node))
        .collect();
    actors.sort();
    actors.dedup();
    for actor in actors {
        evaluate_goals(world, actor);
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
        entity.remove::<(GoalWake, ActiveGoal)>();
        for root in roots(world, actor) {
            GoalContext { world, actor }.reset(root);
        }
    }
}
