//! Fields any node takes beyond its goal type's, applied by the walk around the node's own
//! evaluation, so no goal type knows of them: `timeout` and `cooldown`.

use bevy::prelude::*;

use crate::{goal::exit_tree, BodyAction, GoalContext, GoalOutcome};

/// The bands a tree's `priority` names (R47), lowest first.
// TODO(PAN134b): a component on a tree's root, by which an actor's trees run.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[reflect(Default)]
pub enum GoalPriority {
    #[default]
    Idle,
    Health,
    Social,
    Mission,
    Safety,
    Ultimate,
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
            BodyAction::stop(&mut cx.world.entity_mut(cx.actor));
            exit_tree(cx.world, node);
            return BeforeNode::Outcome(GoalOutcome::Failed);
        }
    }
    BeforeNode::Evaluate
}

pub(crate) fn after_node(cx: &mut GoalContext, node: Entity, outcome: &GoalOutcome) {
    let ended = matches!(outcome, GoalOutcome::Satisfied | GoalOutcome::Failed);
    let now = cx.now();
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

/// Puts the node's fields back in their starting state; a cooldown keeps its last end.
pub(crate) fn reset_node_fields(world: &mut World, node: Entity) {
    let mut entity = world.entity_mut(node);
    if entity.contains::<GoalTimeoutState>() {
        entity.insert(GoalTimeoutState::default());
    }
    if entity.contains::<GoalCooldownState>() {
        entity.insert(GoalCooldownState::default());
    }
}
