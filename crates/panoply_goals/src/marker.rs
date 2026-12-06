//! The scenery goals name by label: a patrol's path, a wander's area, a fixture to go to.

use bevy::prelude::*;
use panoply_actors::HomePrecinct;
use panoply_scenery::{precinct::Precinct, scenery_element::SceneryElement};

use crate::{package::node_label, GoalContext, GoalOutcome};

/// How long a goal whose marker is not there yet waits before it looks again, in seconds.
const MARKER_RETRY: f64 = 1.0;

/// A scenery element a goal found by its label.
pub(crate) struct FoundScenery {
    pub entity: Entity,
    /// Where it stands in the world.
    pub position: Vec3,
    /// Its turn about y, in radians.
    pub facing: f32,
}

impl FoundScenery {
    /// Where a point given relative to the element, as a mark is, lies in the world.
    pub fn place(&self, local: Vec3) -> Vec3 {
        self.position + Quat::from_rotation_y(self.facing) * local
    }
}

/// The scenery element labelled `label` among `actor`'s precinct's scenery. Placed from the
/// precinct and the element's place in it, not the element's `GlobalTransform`, which is not
/// propagated until the frame after both spawn, as they do together with the actor.
pub(crate) fn find_scenery(world: &mut World, actor: Entity, label: &str) -> Option<FoundScenery> {
    let home = world.get::<HomePrecinct>(actor)?.0;
    let precinct = world.get::<Precinct>(home)?.origin();
    world
        .query::<(Entity, &SceneryElement, &ChildOf)>()
        .iter(world)
        .find(|(_, element, parent)| {
            parent.parent() == home && element.label.as_deref() == Some(label)
        })
        .map(|(entity, element, _)| FoundScenery {
            entity,
            position: precinct + element.position,
            facing: element.facing,
        })
}

/// The marker `M` labelled `label` among `actor`'s precinct's scenery, and where its fixture is in
/// the world ([`find_scenery`]).
pub(crate) fn find_marker<M: Component + Clone>(
    world: &mut World,
    actor: Entity,
    label: &str,
) -> Option<(Vec3, M)> {
    let found = find_scenery(world, actor, label)?;
    let marker = world.get::<M>(found.entity)?.clone();
    Some((found.position, marker))
}

/// How long a goal's marker may be missing, in seconds, before the goal reports it: a precinct's
/// scenery takes its aspects a little after it spawns, so a first miss is no mistake.
const MARKER_PATIENCE: f64 = 3.0;

/// When a goal first found its marker missing.
#[derive(Component, Debug)]
pub(crate) struct MarkerMissing(f64);

/// What a goal on `node` does while its marker, a `kind` labelled `label`, is missing: it looks
/// again in a while, and once it has been missing for `MARKER_PATIENCE`, reports it, once, as
/// `reported` remembers.
pub(crate) fn await_marker(
    cx: &mut GoalContext,
    node: Entity,
    kind: &str,
    label: &str,
    reported: &mut bool,
) -> GoalOutcome {
    let now = cx.now();
    let since = match cx.world.get::<MarkerMissing>(node) {
        Some(missing) => missing.0,
        None => {
            cx.world.entity_mut(node).insert(MarkerMissing(now));
            now
        }
    };
    if !*reported && now - since >= MARKER_PATIENCE {
        *reported = true;
        warn!(
            "No {kind} labelled {label:?} in actor {}'s precinct, for goal {}",
            cx.actor,
            node_label(cx.world, node)
        );
    }
    cx.wake_at(now + MARKER_RETRY);
    GoalOutcome::Waiting
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn a_mark_turns_with_its_element() {
        let found = FoundScenery {
            entity: Entity::PLACEHOLDER,
            position: Vec3::new(10.0, 0.0, 0.0),
            facing: FRAC_PI_2,
        };
        // A quarter turn about y takes +x to -z.
        let placed = found.place(Vec3::new(0.65, 0.5, 0.0));
        assert!(
            placed.distance(Vec3::new(10.0, 0.5, -0.65)) < 1e-5,
            "{placed}"
        );
    }
}
