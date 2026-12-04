//! The marker fixtures goals name by label: a patrol's path, a wander's area.

use bevy::prelude::*;
use panoply_actors::HomePrecinct;
use panoply_scenery::{precinct::Precinct, scenery_element::SceneryElement};

use crate::{package::node_label, GoalContext, GoalOutcome};

/// How long a goal whose marker is not there yet waits before it looks again, in seconds.
const MARKER_RETRY: f64 = 1.0;

/// The marker `M` labelled `label` among `actor`'s precinct's scenery, and where its fixture is in
/// the world. From the precinct and the fixture's place in it, not the fixture's
/// `GlobalTransform`, which is not propagated until the frame after both spawn, as they do
/// together with the actor.
pub(crate) fn find_marker<M: Component + Clone>(
    world: &mut World,
    actor: Entity,
    label: &str,
) -> Option<(Vec3, M)> {
    let home = world.get::<HomePrecinct>(actor)?.0;
    let precinct = world.get::<Precinct>(home)?.origin();
    world
        .query::<(&SceneryElement, &M, &ChildOf)>()
        .iter(world)
        .find(|(element, _, parent)| {
            parent.parent() == home && element.label.as_deref() == Some(label)
        })
        .map(|(element, marker, _)| (precinct + element.position, marker.clone()))
}

/// What a goal on `node` does while its marker, a `kind` labelled `label`, is missing: a
/// precinct's scenery takes its aspects a little after it spawns, so it reports it, once, as
/// `reported` remembers, and looks again in a while.
pub(crate) fn await_marker(
    cx: &mut GoalContext,
    node: Entity,
    kind: &str,
    label: &str,
    reported: &mut bool,
) -> GoalOutcome {
    if !*reported {
        *reported = true;
        warn!(
            "No {kind} labelled {label:?} in actor {}'s precinct, for goal {}",
            cx.actor,
            node_label(cx.world, node)
        );
    }
    let wake = cx.now() + MARKER_RETRY;
    cx.wake_at(wake);
    GoalOutcome::Waiting
}
