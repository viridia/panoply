use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use panoply_actors::{ActorMotion, ActorParking, Pace, ParkingPose};
use panoply_saga::Required;
use panoply_scenery::SceneryMarks;

use crate::{
    destination::mark_floor,
    goal::{actor_of, subgoals},
    marker::{await_marker, find_scenery},
    package::node_label,
    travel, BodyAction, Goal, GoalContext, GoalEval, GoalOutcome, GoalTarget, Travel, TravelState,
};

/// How near its `enter` mark an actor starts getting in from, in m: the marks lie close enough to
/// their fixture that the mesh may stop short of them.
const ENTER_REACH: f32 = 0.25;

/// Sit or lie in `fixture`, a chair or bed in the actor's precinct by its label (R56): go to the
/// nearest of its `enter` marks at `pace`, get onto the nearest of its `sit` or `sleep` marks, and
/// stay there while its child runs, or without one, until pre-empted. Once the child is satisfied
/// or fails, get out, and end as the child did. A child that is skipped leaves it parked. The
/// child may play clips but not move the actor.
///
/// Scoped: however it ends, the actor gets out, which outlasts the goal ([`ActorParking`]).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(ParkState, GoalEval = GoalEval::of::<Park>())]
pub struct Park {
    #[reflect(@Required)]
    pub fixture: String,
    #[reflect(default)]
    pub pace: Pace,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct ParkState {
    /// Its way to the `enter` mark.
    pub travel: TravelState,
    /// The actor has begun getting in.
    pub parked: bool,
    /// Whether its child was satisfied, once it has ended.
    pub ended: Option<bool>,
    /// It has reported its fixture missing.
    pub reported: bool,
}

impl Goal for Park {
    type State = ParkState;
    const STANDS: bool = false;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(park) = cx.world.get::<Park>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let Some(mut state) = cx.world.get::<ParkState>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let outcome = advance(cx, node, &park, &mut state);
        if let Some(mut stored) = cx.world.get_mut::<ParkState>(node) {
            *stored = state;
        }
        outcome
    }

    fn exit(world: &mut World, node: Entity) {
        let Some(actor) = actor_of(world, node) else {
            return;
        };
        if let Some(mut parking) = world.get_mut::<ActorParking>(actor) {
            if parking.goal == node {
                parking.leave();
            }
        }
    }
}

/// Evaluates `park` on `node`, from `state`, which it updates.
fn advance(cx: &mut GoalContext, node: Entity, park: &Park, state: &mut ParkState) -> GoalOutcome {
    if let Some(mut parking) = cx.world.get_mut::<ActorParking>(cx.actor) {
        if !state.parked || parking.goal != node {
            // Still in the fixture it was in before.
            parking.leave();
            return GoalOutcome::Waiting;
        }
        if !parking.settled() {
            return GoalOutcome::Waiting;
        }
        return run_child(cx, node, state);
    }
    match state.ended {
        Some(true) => return GoalOutcome::Satisfied,
        Some(false) => return GoalOutcome::Failed,
        // Taken out of it by something else, as when a fight starts over.
        None if state.parked => *state = ParkState::default(),
        None => {}
    }
    let travel = Travel {
        to: GoalTarget::Mark(park.fixture.clone(), "enter".to_owned()),
        pace: park.pace,
        distance: ENTER_REACH,
    };
    match travel::advance(cx, node, &travel, &mut state.travel) {
        GoalOutcome::Satisfied => {}
        outcome => return outcome,
    }
    match choose_parking(cx, node, &park.fixture, &mut state.reported) {
        Ok(parking) => {
            cx.world.entity_mut(cx.actor).insert(parking);
            state.parked = true;
            GoalOutcome::Waiting
        }
        Err(outcome) => outcome,
    }
}

/// Evaluates the child of the parked actor's goal, and gets the actor out once it ends.
fn run_child(cx: &mut GoalContext, node: Entity, state: &mut ParkState) -> GoalOutcome {
    let Some(&child) = subgoals(cx.world, node).first() else {
        return GoalOutcome::Waiting;
    };
    let satisfied = match cx.evaluate(child) {
        GoalOutcome::Act(action @ (BodyAction::RouteTo(_) | BodyAction::TurnTo(_))) => {
            warn!(
                "Goal {} moves an actor that is parked: {action:?}",
                node_label(cx.world, child)
            );
            false
        }
        GoalOutcome::Satisfied => true,
        GoalOutcome::Failed => false,
        GoalOutcome::Skipped => return GoalOutcome::Waiting,
        outcome => return outcome,
    };
    state.ended = Some(satisfied);
    if let Some(mut parking) = cx.world.get_mut::<ActorParking>(cx.actor) {
        parking.leave();
    }
    GoalOutcome::Waiting
}

/// How `cx`'s actor parks in the fixture labelled `label`: on the nearest mark there is to park
/// on. The outcome to give instead while the fixture is not there, or if it has no such mark.
fn choose_parking(
    cx: &mut GoalContext,
    node: Entity,
    label: &str,
    reported: &mut bool,
) -> Result<ActorParking, GoalOutcome> {
    let Some(found) = find_scenery(cx.world, cx.actor, label) else {
        return Err(await_marker(cx, node, "fixture", label, reported));
    };
    let Some(marks) = cx.world.get::<SceneryMarks>(found.entity) else {
        return Err(await_marker(
            cx,
            node,
            "fixture with marks",
            label,
            reported,
        ));
    };
    let Some(motion) = cx.world.get::<ActorMotion>(cx.actor) else {
        return Err(GoalOutcome::Failed);
    };
    let places = |name: &str| -> Vec<Vec3> {
        marks
            .0
            .get(name)
            .into_iter()
            .flatten()
            .map(|&local| mark_floor(found.place(local), found.position.y))
            .collect()
    };
    let nearest = [
        (ParkingPose::Sit, places("sit")),
        (ParkingPose::Sleep, places("sleep")),
    ]
    .into_iter()
    .flat_map(|(pose, places)| places.into_iter().map(move |place| (pose, place)))
    .min_by(|(_, a), (_, b)| {
        a.distance(motion.position)
            .total_cmp(&b.distance(motion.position))
    });
    let Some((pose, mark)) = nearest else {
        warn!(
            "Fixture {label:?} has no `sit` or `sleep` mark, for goal {}",
            node_label(cx.world, node)
        );
        return Err(GoalOutcome::Failed);
    };
    // A fixture's front is its +x, an actor's its +z.
    let heading = found.facing + FRAC_PI_2;
    Ok(ActorParking::new(
        pose,
        node,
        mark,
        heading,
        places("enter"),
    ))
}
