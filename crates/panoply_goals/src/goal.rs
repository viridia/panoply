//! The goal runtime: the relations that make a tree, and the walk that evaluates it.

use bevy::{ecs::component::Mutable, prelude::*};
use panoply_actors::{
    ActionFailed, ActionFinished, ActorIntent, ActorParking, DamageTaken, PlayClip, RouteTo, TurnTo,
};
use panoply_core::{screen_open, GameMode, ScreenExempt};
use panoply_saga::Reactions;

use crate::{
    node_fields::{after_node, before_node, reset_node_fields, BeforeNode},
    package::node_label,
    random::{pick, weight_problems},
    GoalPriority, GoalWhen, GoalWhenState,
};

/// How long a goal that turns its actor waits for the actor's physics to start before it looks
/// again, in seconds.
pub(crate) const MOTION_RETRY: f64 = 0.2;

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

/// Which of an actor's lanes a tree runs in: its body or its voice, each choosing its own tree, so
/// an actor can speak while it walks. A goal type's [`Goal::LANE`] says which its trees need; on a
/// tree's root, set as the tree is rooted, the lane resolved: `Body` if any goal in the tree says
/// so, else `Voice` if any does, else `Body`. A root's `lane` field states it, checked then.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[reflect(Component, Default)]
pub enum GoalLane {
    #[default]
    Body,
    Voice,
    /// From its descendants: a composite's, and a pause's, which belongs to either lane.
    Derived,
}

/// A goal type: a component of its immutable parameters, which requires its state (`State`) and
/// its `GoalEval`.
pub trait Goal: Component + Clone + std::fmt::Debug {
    /// The goal's state, whose default is the state it starts or restarts in.
    type State: Component<Mutability = Mutable> + Clone + Default + std::fmt::Debug;

    /// The lane a tree holding this goal runs in ([`GoalLane`]).
    const LANE: GoalLane = GoalLane::Body;

    /// Whether the actor must be standing for this goal to be evaluated: one that is parked gets
    /// out first ([`GoalContext::must_stand_first`]). A goal that says no but moves the actor asks
    /// that itself.
    const STANDS: bool = !matches!(Self::LANE, GoalLane::Derived);

    /// Evaluates the goal, which is on entity `node`, from `state`, which it updates. Both are
    /// copies: `state` is stored on `node` once this returns, and until then the world holds the
    /// old one.
    fn evaluate(&self, state: &mut Self::State, cx: &mut GoalContext, node: Entity) -> GoalOutcome;

    /// Undoes what a scoped goal did as it started, if it has started and not ended: it is reset,
    /// or cut short by a timeout or its tree's removal. It reads its state from the world, so
    /// nothing may exit a goal while that goal is evaluated.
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
    /// The goal's [`Goal::LANE`].
    pub lane: GoalLane,
    /// The goal's [`Goal::STANDS`].
    stands: bool,
}

impl GoalEval {
    pub fn of<T: Goal>() -> Self {
        Self {
            lane: T::LANE,
            stands: T::STANDS,
            evaluate: |cx, node| {
                let goal = cx.world.get::<T>(node).cloned();
                let state = cx.world.get::<T::State>(node).cloned();
                let (Some(goal), Some(mut state)) = (goal, state) else {
                    return GoalOutcome::Failed;
                };
                let outcome = goal.evaluate(&mut state, cx, node);
                if let Some(mut stored) = cx.world.get_mut::<T::State>(node) {
                    *stored = state;
                }
                outcome
            },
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

/// What a goal's evaluation reads and changes: the world, the actor whose tree it is, and the
/// lane the tree runs in.
pub struct GoalContext<'w> {
    pub world: &'w mut World,
    pub actor: Entity,
    pub lane: GoalLane,
}

impl GoalContext<'_> {
    /// Stops the actor's body action, if this tree runs the body: a voice tree leaves the body
    /// alone.
    pub fn stop_body(&mut self) {
        if self.lane != GoalLane::Voice {
            BodyAction::stop(&mut self.world.entity_mut(self.actor));
        }
    }

    /// Evaluates the goal on `node`, a child, so a combinator acts on its result in the same pass.
    /// The node's `timeout` and `cooldown` apply around its goal.
    pub fn evaluate(&mut self, node: Entity) -> GoalOutcome {
        let Some(eval) = self.world.get::<GoalEval>(node).copied() else {
            warn!("Goal node {node} has no goal");
            return GoalOutcome::Failed;
        };
        let outcome = match before_node(self, node) {
            BeforeNode::Evaluate if eval.stands && self.must_stand_first(node) => {
                GoalOutcome::Waiting
            }
            BeforeNode::Evaluate => (eval.evaluate)(self, node),
            BeforeNode::Outcome(outcome) => outcome,
        };
        after_node(self, node, &outcome);
        outcome
    }

    /// Whether the goal on `node` must wait for its actor to get out of what it is parked in, which
    /// this starts (R57). `ActionFinished` evaluates the actor's trees again once it is out. A goal
    /// under the one that parked it runs where it is, until it is getting out, and so does a voice
    /// tree already under way.
    pub fn must_stand_first(&mut self, node: Entity) -> bool {
        if self.lane == GoalLane::Voice {
            return false;
        }
        let Some(parking) = self.world.get::<ActorParking>(self.actor) else {
            return false;
        };
        if !parking.leaving && is_under(self.world, node, parking.goal) {
            return false;
        }
        if let Some(mut parking) = self.world.get_mut::<ActorParking>(self.actor) {
            parking.leave();
        }
        true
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

    /// Waits, to be evaluated again in `seconds` at the latest.
    pub fn wait_for(&mut self, seconds: f64) -> GoalOutcome {
        let time = self.now() + seconds;
        self.wake_at(time);
        GoalOutcome::Waiting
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

/// The root of the tree that last ran an actor's body: the first of its body trees, by priority,
/// whose evaluation acted or waited.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct ActiveGoal(pub Entity);

/// The root of the voice tree that last acted or waited, which keeps the voice until it ends or a
/// tree of a higher band takes it.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct ActiveVoice(pub Entity);

/// Until when, in `GoalContext::now`'s seconds, an actor's voice picks no new tree: set as a line
/// ends, so an actor does not talk on and on. A voice tree under way finishes.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct VoiceQuiet(pub f64);

/// The tree rooted here has failed, and been reported; gone as the tree resets.
#[derive(Component, Debug)]
pub(crate) struct GoalFailed;

/// The priority of the tree rooted at `root`.
fn priority(world: &World, root: Entity) -> GoalPriority {
    world.get::<GoalPriority>(root).copied().unwrap_or_default()
}

/// The lane of the tree rooted at `root`, resolved as it was rooted.
fn lane(world: &World, root: Entity) -> GoalLane {
    world.get::<GoalLane>(root).copied().unwrap_or_default()
}

/// Evaluates `actor`'s trees, each lane choosing its own: the body's from the highest priority
/// down until one acts or waits, taking the action it asks for; then the voice's
/// ([`evaluate_voice`]). A tree that ran before and has lost to another is pre-empted: a body
/// tree's action stops, and the tree resets, to start afresh when it next wins. While a screen is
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
    let (body, voice): (Vec<Entity>, Vec<Entity>) = roots
        .into_iter()
        .partition(|&root| lane(world, root) != GoalLane::Voice);
    let mut winner = None;
    let mut evaluated = Vec::new();
    for root in body {
        evaluated.push(root);
        let lane = GoalLane::Body;
        let outcome = GoalContext { world, actor, lane }.evaluate(root);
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
    let floor = winner.as_ref().map(|&(root, _)| priority(world, root));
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
            let lane = GoalLane::Body;
            GoalContext { world, actor, lane }.reset(lost);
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
    evaluate_voice(world, actor, voice, floor);
}

/// Chooses `actor`'s voice tree among `roots`, its voice trees by priority, highest first, none
/// below `floor`, the band of the tree running its body: a fight silences idle talk.
///
/// In each band from the top, the tree that has the voice is evaluated first, and keeps it while
/// it acts or waits; otherwise the band's trees are drawn by their weight, one that does not act
/// or wait put aside and another drawn, as a `Random` picks. While [`VoiceQuiet`] holds, or the
/// actor is parked, nothing is drawn. A tree that had the voice and was not evaluated, or lost it to
/// another, is pre-empted and resets.
fn evaluate_voice(
    world: &mut World,
    actor: Entity,
    roots: Vec<Entity>,
    floor: Option<GoalPriority>,
) {
    let now = goal_time(world);
    let active = world.get::<ActiveVoice>(actor).map(|active| active.0);
    // Read when it is checked, after the tree that had the voice was evaluated, since a remark
    // ending there quiets the voice.
    let quiet = |world: &World| {
        world
            .get::<VoiceQuiet>(actor)
            .map(|quiet| quiet.0)
            .filter(|&until| now < until)
    };
    let roots: Vec<Entity> = roots
        .into_iter()
        .filter(|&root| floor.is_none_or(|floor| priority(world, root) >= floor))
        .collect();
    let lane = GoalLane::Voice;
    let mut winner = None;
    let mut evaluated = Vec::new();
    let try_root = |world: &mut World, root: Entity, evaluated: &mut Vec<Entity>| {
        evaluated.push(root);
        let outcome = GoalContext { world, actor, lane }.evaluate(root);
        if let GoalOutcome::Act(action) = &outcome {
            warn!(
                "Voice tree {} asked actor {actor}'s body to {action:?}, which only a body tree may",
                node_label(world, root)
            );
        }
        if outcome == GoalOutcome::Failed && !world.entity(root).contains::<GoalFailed>() {
            warn!("Goal {} of actor {actor} failed", node_label(world, root));
            world.entity_mut(root).insert(GoalFailed);
        }
        outcome.running()
    };
    let mut start = 0;
    while start < roots.len() && winner.is_none() {
        let band = priority(world, roots[start]);
        let end = roots[start..]
            .iter()
            .position(|&root| priority(world, root) != band)
            .map_or(roots.len(), |len| start + len);
        let mut candidates = roots[start..end].to_vec();
        start = end;
        if let Some(active) = active.filter(|active| candidates.contains(active)) {
            if try_root(world, active, &mut evaluated) {
                winner = Some(active);
                break;
            }
            candidates.retain(|&root| root != active);
        }
        if let Some(until) = quiet(world) {
            GoalContext { world, actor, lane }.wake_at(until);
            continue;
        }
        // Its trees are evaluated again once it is out.
        if world.get::<ActorParking>(actor).is_some() {
            continue;
        }
        while !candidates.is_empty() {
            let all: Vec<usize> = (0..candidates.len()).collect();
            let index = pick(world, &candidates, &all);
            let root = candidates.remove(index);
            if try_root(world, root, &mut evaluated) {
                winner = Some(root);
                break;
            }
        }
    }
    if let Some(lost) = active.filter(|&active| Some(active) != winner) {
        let ended = evaluated.contains(&lost);
        if !ended && world.get_entity(lost).is_ok() {
            debug!(
                "Voice tree {} of actor {actor} pre-empted",
                node_label(world, lost)
            );
            GoalContext { world, actor, lane }.reset(lost);
        }
    }
    if let Ok(mut entity) = world.get_entity_mut(actor) {
        match winner {
            Some(root) => entity.insert(ActiveVoice(root)),
            None => entity.remove::<ActiveVoice>(),
        };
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
            let problems = resolve_lane(world, root)
                .into_iter()
                .chain(weight_problems(world, root))
                .chain(priority_problems(world, root));
            for problem in problems.collect::<Vec<_>>() {
                warn!("{problem}, in the tree of actor {actor}");
            }
            evaluate_goals(world, actor);
        });
    }
}

/// The first node under `node`, itself included, whose goal is in `lane`, depth first.
fn first_in_lane(world: &World, node: Entity, lane: GoalLane) -> Option<Entity> {
    if world
        .get::<GoalEval>(node)
        .is_some_and(|eval| eval.lane == lane)
    {
        return Some(node);
    }
    subgoals(world, node)
        .into_iter()
        .find_map(|child| first_in_lane(world, child, lane))
}

/// Resolves the lane of the tree rooted at `root`, as [`GoalLane`] says, from the goals in it and
/// the lane its root states, and puts it on the root. A stated `Voice` over a goal of the body
/// runs in the body's lane, which that goal needs; what is wrong is returned.
pub(crate) fn resolve_lane(world: &mut World, root: Entity) -> Option<String> {
    let body = first_in_lane(world, root, GoalLane::Body);
    let derived = if body.is_some() {
        GoalLane::Body
    } else if first_in_lane(world, root, GoalLane::Voice).is_some() {
        GoalLane::Voice
    } else {
        GoalLane::Body
    };
    let (lane, problem) = match (world.get::<GoalLane>(root).copied(), body) {
        (Some(GoalLane::Voice), Some(leaf)) => (
            GoalLane::Body,
            Some(format!(
                "Goal {} states `lane: Voice` but holds {}, a goal of the body, so it runs in the \
                 body's lane",
                node_label(world, root),
                node_label(world, leaf)
            )),
        ),
        (Some(GoalLane::Derived), _) => (
            derived,
            Some(format!(
                "Goal {} states `lane: Derived`, which only a goal type says",
                node_label(world, root)
            )),
        ),
        (Some(stated), _) => (stated, None),
        (None, _) => (derived, None),
    };
    world.entity_mut(root).insert(lane);
    problem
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

/// Whether `ancestor` is above `node` in its tree.
fn is_under(world: &World, mut node: Entity, ancestor: Entity) -> bool {
    while let Some(&SubgoalOf(parent)) = world.get::<SubgoalOf>(node) {
        if parent == ancestor {
            return true;
        }
        node = parent;
    }
    false
}

/// The actor whose tree holds `node`, found up its tree.
pub(crate) fn actor_of(world: &World, mut node: Entity) -> Option<Entity> {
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

/// Wakes an actor that has lost health, unless it died, as the blow is seen to connect (R37). An
/// evaluation before then takes the wake's place, since it sees the health lost already.
pub(crate) fn wake_on_damage(
    taken: On<DamageTaken>,
    actors: Query<Option<&GoalWake>, With<Goals>>,
    clock: Res<GoalClock>,
    mut commands: Commands,
) {
    let Ok(wake) = actors.get(taken.entity) else {
        return;
    };
    if taken.died {
        return;
    }
    let seen = clock.0 + f64::from(taken.connects_in());
    let time = wake.map_or(seen, |wake| wake.0.min(seen));
    commands.entity(taken.entity).insert(GoalWake(time));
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
        entity.remove::<(GoalWake, ActiveGoal, ActiveVoice, VoiceQuiet)>();
        for root in roots(world, actor) {
            let lane = lane(world, root);
            GoalContext { world, actor, lane }.reset(root);
        }
    }
}
