use bevy::prelude::*;
use panoply_actors::{faces, heading_toward, ActorMotion, TurnTo};
use panoply_saga::Required;
use panoply_scenery::SceneryMarks;

use crate::{
    marker::{await_marker, find_scenery},
    package::node_label,
    BodyAction, Goal, GoalContext, GoalEval, GoalOutcome, GoalTarget,
};

/// Turn in place to face `target`: a point, a fixture, or the nearest of a fixture's marks.
/// Satisfied while the actor faces it, which is checked before anything else at every evaluation;
/// failed if its turn ends without facing it. `brisk` turns promptly rather than at ease
/// (`TurnTo`).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(LookAtState, GoalEval = GoalEval::of::<LookAt>())]
pub struct LookAt {
    #[reflect(@Required)]
    pub target: GoalTarget,
    pub brisk: bool,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct LookAtState {
    /// Its `TurnTo` has been asked for.
    pub started: bool,
    /// It has reported its fixture or its marks missing.
    pub reported: bool,
}

impl Goal for LookAt {
    type State = LookAtState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(look) = cx.world.get::<LookAt>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        // Without its motion the actor's physics has not started, and it faces nowhere yet.
        let Some((position, facing)) = cx
            .world
            .get::<ActorMotion>(cx.actor)
            .map(|motion| (motion.position, motion.facing))
        else {
            return GoalOutcome::Waiting;
        };
        let mut reported = cx
            .world
            .get::<LookAtState>(node)
            .is_some_and(|state| state.reported);
        let point = look_point(cx, node, &look.target, position, &mut reported);
        if let Some(mut state) = cx.world.get_mut::<LookAtState>(node) {
            state.reported = reported;
        }
        let point = match point {
            Ok(point) => point,
            Err(outcome) => return outcome,
        };
        let heading = heading_toward(position, point);
        if faces(facing, heading) {
            return GoalOutcome::Satisfied;
        }
        let turning = cx
            .world
            .get::<TurnTo>(cx.actor)
            .is_some_and(|turn| faces(turn.heading, heading));
        let Some(mut state) = cx.world.get_mut::<LookAtState>(node) else {
            return GoalOutcome::Failed;
        };
        if !state.started {
            state.started = true;
            GoalOutcome::Act(BodyAction::TurnTo(TurnTo {
                heading,
                brisk: look.brisk,
            }))
        } else if turning {
            GoalOutcome::Waiting
        } else {
            GoalOutcome::Failed
        }
    }
}

/// The point a look at `target` faces, from an actor at `from`: for marks, the one nearest in a
/// straight line, which, once the actor has arrived, is the one it stands at. The outcome to give
/// instead while the fixture or its marks are not there yet, or if it has no such marks.
fn look_point(
    cx: &mut GoalContext,
    node: Entity,
    target: &GoalTarget,
    from: Vec3,
    reported: &mut bool,
) -> Result<Vec3, GoalOutcome> {
    let (label, mark) = match target {
        GoalTarget::Point(point) => return Ok(*point),
        GoalTarget::Scenery(label) => (label, None),
        GoalTarget::Mark(label, mark) => (label, Some(mark)),
    };
    let Some(found) = find_scenery(cx.world, cx.actor, label) else {
        return Err(await_marker(cx, node, "fixture", label, reported));
    };
    let Some(mark) = mark else {
        return Ok(found.position);
    };
    // Its aspects come a little after it spawns.
    let Some(marks) = cx.world.get::<SceneryMarks>(found.entity) else {
        return Err(await_marker(
            cx,
            node,
            "fixture with marks",
            label,
            reported,
        ));
    };
    let nearest = marks
        .0
        .get(mark.as_str())
        .into_iter()
        .flatten()
        .map(|&local| found.place(local))
        .min_by(|a, b| {
            a.xz()
                .distance_squared(from.xz())
                .total_cmp(&b.xz().distance_squared(from.xz()))
        });
    nearest.ok_or_else(|| {
        warn!(
            "Fixture {label:?} has no marks {mark:?}, for goal {}",
            node_label(cx.world, node)
        );
        GoalOutcome::Failed
    })
}
