//! Fields any node takes beyond its goal type's, applied by the walk around the node's own
//! evaluation, so no goal type knows of them: `when`, `timeout` and `cooldown`. A root's
//! `priority` is read by the walk over an actor's roots.

use bevy::{
    ecs::{lifecycle::HookContext, world::DeferredWorld},
    prelude::*,
};
use panoply_saga::{CellId, Formula, Reactions, SagaHost};

use crate::{
    goal::{exit_tree, GoalFailed},
    GoalClock, GoalContext, GoalOutcome,
};

/// The band of a tree, on its root (R47), lowest first. A root without one is `Idle`. An actor's
/// trees run from the highest band down, those in one band in their order in `Goals`.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[reflect(Component, Default)]
pub enum GoalPriority {
    #[default]
    Idle,
    Health,
    Social,
    Mission,
    Safety,
    /// What the actor would give its life for, so above its own safety.
    Ultimate,
    /// What the actor cannot help, as a prisoner his chains, so above whatever it wants. A tree
    /// here that never ends shuts out every other.
    Involuntary,
}

/// Skips its node while its formula, run on the actor, is false, and restarts the node when it
/// turns true (R50). The formula is a cell of [`Reactions`], so the reaction pass keeps its value
/// current, and a change wakes the actor (`wake_on_when`).
#[derive(Component, Debug, Clone)]
#[require(GoalWhenState)]
#[component(on_remove = remove_when_cell)]
pub struct GoalWhen {
    pub formula: Formula<bool>,
    pub cell: CellId,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct GoalWhenState {
    /// The cell's value when it was last looked at, by `wake_on_when`: a change from it wakes the
    /// actor. Kept by a reset.
    pub seen: Option<bool>,
    /// The node has been evaluated with its formula true since its reset.
    pub started: bool,
    /// Its last evaluation acted or waited: the actor's action, if any, is its subtree's.
    pub holding: bool,
}

fn remove_when_cell(mut world: DeferredWorld, context: HookContext) {
    let Some(cell) = world.get::<GoalWhen>(context.entity).map(|when| when.cell) else {
        return;
    };
    if let Some(mut reactions) = world.get_resource_mut::<Reactions>() {
        reactions.remove(cell);
    }
}

/// The value of `node`'s `when` on `actor`: its cell's, or before the reaction pass has evaluated
/// the cell, the formula's own. False while it fails; `None` without one.
fn when_value(world: &World, node: Entity, actor: Entity) -> Option<bool> {
    let when = world.get::<GoalWhen>(node)?;
    let value = world
        .get_resource::<Reactions>()
        .and_then(|reactions| reactions.value(when.cell))
        .or_else(|| {
            let host = world.get_resource::<SagaHost>()?;
            when.formula.evaluate(world, host.get(), actor)
        });
    Some(value.unwrap_or(false))
}

/// Fails its node if the node runs longer than this, in seconds, stopping its body action.
#[derive(Component, Reflect, Debug, Clone, Copy, Default)]
#[reflect(Component, Default)]
#[require(GoalTimeoutState)]
pub struct GoalTimeout(pub f32);

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct GoalTimeoutState {
    /// When the node was first evaluated since its reset.
    pub started: Option<f64>,
    /// The node has ended, satisfied or failed: its time no longer runs.
    pub ended: bool,
    /// It ended by running out of time.
    pub expired: bool,
}

/// Keeps its node from starting again within this many seconds of its last end. A node still
/// cooling down is skipped, not failed: it is unavailable, which is no error.
#[derive(Component, Reflect, Debug, Clone, Copy, Default)]
#[reflect(Component, Default)]
#[require(GoalCooldownState, GoalCooldownEnded)]
pub struct GoalCooldown(pub f32);

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct GoalCooldownState {
    /// The node has started since its reset.
    pub started: bool,
    /// Its end since it started is recorded.
    pub ended: bool,
}

/// When a node with a cooldown last ended, kept apart from its state so a reset keeps it.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct GoalCooldownEnded(pub Option<f64>);

/// What the node's fields decide before its goal is evaluated.
pub(crate) enum BeforeNode {
    Evaluate,
    /// The node's outcome, without evaluating its goal.
    Outcome(GoalOutcome),
}

pub(crate) fn before_node(cx: &mut GoalContext, node: Entity) -> BeforeNode {
    let now = cx.now();
    if let Some(open) = when_value(cx.world, node, cx.actor) {
        let state = cx
            .world
            .get::<GoalWhenState>(node)
            .cloned()
            .unwrap_or_default();
        if !open {
            if state.holding {
                debug!(
                    "Goal {node}'s `when` turned false, stopping actor {}",
                    cx.actor
                );
                cx.stop_body();
            }
            if state.started {
                cx.reset(node);
            }
            return BeforeNode::Outcome(GoalOutcome::Skipped);
        }
        if let Some(mut state) = cx.world.get_mut::<GoalWhenState>(node) {
            state.started = true;
        }
    }
    if let Some(&GoalCooldown(seconds)) = cx.world.get::<GoalCooldown>(node) {
        let started = cx
            .world
            .get::<GoalCooldownState>(node)
            .is_some_and(|state| state.started);
        if !started {
            let ready = cx
                .world
                .get::<GoalCooldownEnded>(node)
                .and_then(|ended| ended.0)
                .map(|ended| ended + f64::from(seconds));
            if let Some(ready) = ready.filter(|&ready| now < ready) {
                cx.wake_at(ready);
                return BeforeNode::Outcome(GoalOutcome::Skipped);
            }
            if let Some(mut state) = cx.world.get_mut::<GoalCooldownState>(node) {
                state.started = true;
            }
        }
    }
    if let Some(&GoalTimeout(seconds)) = cx.world.get::<GoalTimeout>(node) {
        let Some(mut state) = cx.world.get_mut::<GoalTimeoutState>(node) else {
            return BeforeNode::Evaluate;
        };
        if state.expired {
            return BeforeNode::Outcome(GoalOutcome::Failed);
        }
        let started = *state.started.get_or_insert(now);
        if !state.ended && now >= started + f64::from(seconds) {
            state.expired = true;
            debug!("Goal {node} timed out after {seconds} s");
            cx.stop_body();
            exit_tree(cx.world, node);
            return BeforeNode::Outcome(GoalOutcome::Failed);
        }
    }
    BeforeNode::Evaluate
}

pub(crate) fn after_node(cx: &mut GoalContext, node: Entity, outcome: &GoalOutcome) {
    let ended = matches!(outcome, GoalOutcome::Satisfied | GoalOutcome::Failed);
    let now = cx.now();
    if let Some(mut state) = cx.world.get_mut::<GoalWhenState>(node) {
        state.holding = outcome.running();
    }
    if let Some(&GoalTimeout(seconds)) = cx.world.get::<GoalTimeout>(node) {
        let state = cx
            .world
            .get::<GoalTimeoutState>(node)
            .cloned()
            .unwrap_or_default();
        if ended {
            if let Some(mut state) = cx.world.get_mut::<GoalTimeoutState>(node) {
                state.ended = true;
            }
        } else if let Some(started) = state.started.filter(|_| !state.ended) {
            if matches!(outcome, GoalOutcome::Waiting | GoalOutcome::Act(_)) {
                cx.wake_at(started + f64::from(seconds));
            }
        }
    }
    let recording = cx
        .world
        .get::<GoalCooldownState>(node)
        .is_some_and(|state| state.started && !state.ended);
    if ended && recording {
        cx.world.entity_mut(node).insert((
            GoalCooldownState {
                started: true,
                ended: true,
            },
            GoalCooldownEnded(Some(now)),
        ));
    }
}

/// Puts the node's fields back in their starting state; a cooldown keeps its last end, and a
/// `when` the value last seen. A node with a cooldown that started and had not ended ends now, so
/// one cut short has had its turn as one that ran to its end has.
pub(crate) fn reset_node_fields(world: &mut World, node: Entity) {
    let now = world
        .get_resource::<GoalClock>()
        .map_or(0.0, |clock| clock.0);
    let mut entity = world.entity_mut(node);
    if entity
        .get::<GoalCooldownState>()
        .is_some_and(|state| state.started && !state.ended)
    {
        entity.insert(GoalCooldownEnded(Some(now)));
    }
    entity.remove::<GoalFailed>();
    if let Some(mut state) = entity.get_mut::<GoalWhenState>() {
        state.started = false;
        state.holding = false;
    }
    if entity.contains::<GoalTimeoutState>() {
        entity.insert(GoalTimeoutState::default());
    }
    if entity.contains::<GoalCooldownState>() {
        entity.insert(GoalCooldownState::default());
    }
}
