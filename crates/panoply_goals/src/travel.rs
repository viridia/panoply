use bevy::{ecs::system::SystemState, prelude::*};
use panoply_actors::{
    capsule, ActorMotion, ActorScale, CollisionSize, HomePrecinct, Pace, RouteTo,
};
use panoply_nav::{NavCosts, NavRoutes, RouteError, RouteQuery};
use panoply_saga::Required;
use panoply_scenery::{precinct::Precinct, SceneryMarks};

use crate::{
    destination::{mark_floor, Destination},
    marker::{await_marker, find_scenery},
    package::node_label,
    BodyAction, Goal, GoalContext, GoalEval, GoalOutcome,
};

/// How long a travel whose mesh is not built, or whose actor is nowhere yet, waits before it
/// chooses where to stand again, in seconds.
const STAND_RETRY: f64 = 0.5;

/// A place for a goal to go to or face.
#[derive(Reflect, Debug, Clone, PartialEq)]
pub enum GoalTarget {
    /// A point in the world.
    Point(Vec3),
    /// A fixture or wall in the actor's precinct, by its label: where it stands.
    Scenery(String),
    /// The marks named by the second of the fixture or wall labelled by the first
    /// (`SceneryMarks`): the one nearest by route length.
    Mark(String, String),
}

impl Default for GoalTarget {
    fn default() -> Self {
        Self::Point(Vec3::ZERO)
    }
}

/// Go to `to` at `pace`, by a route, to within `distance` of it. A point is gone to as it is; a
/// fixture or one of its marks, which an actor may not stand on, at the end of the shortest route
/// that comes within `distance`, the place nearest it, chosen once and stood on closely. Satisfied
/// on arrival, which is checked before anything else at every evaluation, and from then on until
/// the actor is pushed beyond a slack; failed if no route reaches it, or the actor gives up on
/// the way.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(TravelState, GoalEval = GoalEval::of::<Travel>())]
pub struct Travel {
    #[reflect(@Required)]
    pub to: GoalTarget,
    #[reflect(default)]
    pub pace: Pace,
    /// How near `to` is near enough, in m.
    #[reflect(default)]
    pub distance: f32,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct TravelState {
    /// Its `RouteTo` has been asked for.
    pub started: bool,
    /// For a fixture or its marks, where it stands: the end of the route chosen.
    pub stand: Option<Vec3>,
    /// It has arrived, and is there until pushed beyond the slack.
    pub arrived: bool,
    /// It has reported its fixture missing.
    pub reported: bool,
}

impl Goal for Travel {
    type State = TravelState;
    // One parked where it was going has arrived: `advance` asks only when it has not.
    const STANDS: bool = false;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(travel) = cx.world.get::<Travel>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let Some(mut state) = cx.world.get::<TravelState>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let outcome = advance(cx, node, &travel, &mut state);
        if let Some(mut stored) = cx.world.get_mut::<TravelState>(node) {
            *stored = state;
        }
        outcome
    }
}

/// Evaluates `travel` on `node`, from `state`, which it updates.
pub(crate) fn advance(
    cx: &mut GoalContext,
    node: Entity,
    travel: &Travel,
    state: &mut TravelState,
) -> GoalOutcome {
    let destination = match (&travel.to, state.stand) {
        (GoalTarget::Point(point), _) => Destination {
            distance: travel.distance,
            ..Destination::at(*point)
        },
        (_, Some(stand)) => Destination::stand(stand),
        (_, None) if cx.must_stand_first(node) => return GoalOutcome::Waiting,
        (_, None) => match choose_stand(cx, node, travel, &mut state.reported) {
            Ok(stand) => {
                state.stand = Some(stand);
                Destination::stand(stand)
            }
            Err(outcome) => return outcome,
        },
    };
    // Without its motion the actor's physics has not started, and it is nowhere yet.
    let position = cx
        .world
        .get::<ActorMotion>(cx.actor)
        .map(|motion| motion.position);
    state.arrived = position.is_some_and(|position| {
        if state.arrived {
            destination.kept_from(position)
        } else {
            destination.reached_from(position)
        }
    });
    // Its own route, not one a later step of a `Contingent` asked for.
    let routing = cx
        .world
        .get::<RouteTo>(cx.actor)
        .is_some_and(|route| route.goal == destination.point);
    if state.arrived {
        // Near enough before the route's end: what is left of it is not this goal's.
        if routing {
            BodyAction::stop(&mut cx.world.entity_mut(cx.actor));
        }
        return GoalOutcome::Satisfied;
    }
    if cx.must_stand_first(node) {
        return GoalOutcome::Waiting;
    }
    if !state.started {
        state.started = true;
        GoalOutcome::Act(BodyAction::RouteTo(RouteTo {
            must_reach: true,
            ..RouteTo::new(destination.point, destination.distance, travel.pace.speed())
        }))
    } else if routing {
        GoalOutcome::Waiting
    } else {
        GoalOutcome::Failed
    }
}

/// Where to stand for a travel to a fixture or its marks: the end of the shortest route from the
/// actor that comes within the travel's distance of the fixture or of one of the marks. The
/// outcome to give instead while the fixture or the mesh is not there yet, or if no route comes
/// near enough.
fn choose_stand(
    cx: &mut GoalContext,
    node: Entity,
    travel: &Travel,
    reported: &mut bool,
) -> Result<Vec3, GoalOutcome> {
    let (label, mark) = match &travel.to {
        GoalTarget::Point(point) => return Ok(*point),
        GoalTarget::Scenery(label) => (label, None::<&String>),
        GoalTarget::Mark(label, mark) => (label, Some(mark)),
    };
    let Some(found) = find_scenery(cx.world, cx.actor, label) else {
        return Err(await_marker(cx, node, "fixture", label, reported));
    };
    let points: Vec<Vec3> = match mark {
        None => vec![found.position],
        Some(mark) => {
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
            marks
                .0
                .get(mark.as_str())
                .into_iter()
                .flatten()
                .map(|&local| mark_floor(found.place(local), found.position.y))
                .collect()
        }
    };
    if points.is_empty() {
        warn!(
            "Fixture {label:?} has no marks {:?}, for goal {}",
            mark.map_or("", String::as_str),
            node_label(cx.world, node)
        );
        return Err(GoalOutcome::Failed);
    }
    let actor = cx.actor;
    let Some(start) = cx
        .world
        .get::<ActorMotion>(actor)
        .map(|motion| motion.position)
    else {
        let wake = cx.now() + STAND_RETRY;
        cx.wake_at(wake);
        return Err(GoalOutcome::Waiting);
    };
    let Some(realm) = cx
        .world
        .get::<HomePrecinct>(actor)
        .and_then(|home| cx.world.get::<Precinct>(home.0))
        .map(|precinct| precinct.realm)
    else {
        return Err(GoalOutcome::Failed);
    };
    let agent_radius = capsule(
        cx.world.get::<CollisionSize>(actor),
        cx.world.get::<ActorScale>(actor),
    )
    .radius;
    let mut nav = SystemState::<NavRoutes>::new(cx.world);
    let Ok(routes) = nav.get(cx.world) else {
        return Err(GoalOutcome::Failed);
    };
    // Routes past the standing actors are the actor's own to find, as it goes.
    let found: Vec<_> = points
        .into_iter()
        .map(|goal| {
            let query = RouteQuery {
                start,
                goal,
                reach: travel.distance,
                costs: NavCosts::default(),
                agent_radius,
                actors: Vec::new(),
            };
            (goal, routes.route(realm, &query))
        })
        .collect();
    let mut nearest: Option<(f32, Vec3)> = None;
    for (goal, route) in found {
        match route {
            Ok(route) if route.reached => {
                let length = route_length(start, &route.waypoints);
                if nearest.is_none_or(|(shortest, _)| length < shortest) {
                    nearest = Some((length, route.waypoints.last().copied().unwrap_or(start)));
                }
            }
            Ok(_) => {}
            Err(RouteError::NotReady(_)) => {
                let wake = cx.now() + STAND_RETRY;
                cx.wake_at(wake);
                return Err(GoalOutcome::Waiting);
            }
            Err(error) => debug!(
                "Travel {}: no route to {goal}: {error}",
                node_label(cx.world, node)
            ),
        }
    }
    nearest.map(|(_, end)| end).ok_or_else(|| {
        debug!(
            "Travel {}: no route comes within {} m of {label:?}",
            node_label(cx.world, node),
            travel.distance
        );
        GoalOutcome::Failed
    })
}

/// How long a route through `waypoints` is from `start`, in m.
fn route_length(start: Vec3, waypoints: &[Vec3]) -> f32 {
    let mut from = start;
    let mut length = 0.0;
    for &to in waypoints {
        length += from.distance(to);
        from = to;
    }
    length
}
