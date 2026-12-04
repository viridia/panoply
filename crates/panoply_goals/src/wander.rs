use std::f32::consts::TAU;

use bevy::{ecs::system::SystemState, prelude::*};
use panoply_actors::{ActorMotion, HomePrecinct, Pace, RouteTo};
use panoply_nav::NavRoutes;
use panoply_saga::Required;
use panoply_scenery::{precinct::Precinct, MarkerArea, MarkerAreaShape};
use rand::RngExt;

use crate::{
    destination::Destination,
    marker::{await_marker, find_marker},
    package::node_label,
    BodyAction, Goal, GoalContext, GoalEval, GoalOutcome, GoalRng,
};

/// How many points a wander tries before it fails: each sampled off the mesh, or whose route does
/// not reach it, counts.
const MAX_POINTS: u32 = 5;

/// How long a wander whose area's mesh is not built yet waits before it looks again, in seconds.
const MESH_RETRY: f64 = 0.5;

/// Go to a random reachable point within `area`, a `MarkerArea` fixture in the actor's precinct by
/// its label, at `pace`: a point sampled in the shape and put on the navigation mesh. A point off
/// the mesh, or one whose route does not reach it, is put aside and another sampled, as a `Random`
/// picks again (D135); after [`MAX_POINTS`] it fails, so an area with no reachable point cannot
/// spin. Satisfied on arrival; the point is its state, so it keeps to it until reset.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(WanderState, GoalEval = GoalEval::of::<Wander>())]
pub struct Wander {
    #[reflect(@Required)]
    pub area: String,
    #[reflect(default)]
    pub pace: Pace,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct WanderState {
    /// The point it is going to, on the mesh, once sampled.
    pub point: Option<Vec3>,
    /// How many points it has tried.
    pub tries: u32,
    /// It has reported its area missing.
    pub reported: bool,
}

/// A point within `area`, centered on `origin`, at the origin's height, uniform over the shape.
fn sample(rng: &mut impl RngExt, origin: Vec3, area: &MarkerArea) -> Vec3 {
    let offset = match area.shape {
        MarkerAreaShape::Circle { radius } => {
            let r = radius * rng.random::<f32>().sqrt();
            Vec2::from_angle(TAU * rng.random::<f32>()) * r
        }
        MarkerAreaShape::Rect { half_x, half_z } => Vec2::new(
            half_x * (2.0 * rng.random::<f32>() - 1.0),
            half_z * (2.0 * rng.random::<f32>() - 1.0),
        ),
    };
    origin + Vec3::new(offset.x, 0.0, offset.y)
}

impl Goal for Wander {
    type State = WanderState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(wander) = cx.world.get::<Wander>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let Some(mut state) = cx.world.get::<WanderState>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let outcome = advance(cx, node, &wander, &mut state);
        if let Some(mut stored) = cx.world.get_mut::<WanderState>(node) {
            *stored = state;
        }
        outcome
    }
}

/// Evaluates `wander` on `node`, from `state`, which it updates.
fn advance(
    cx: &mut GoalContext,
    node: Entity,
    wander: &Wander,
    state: &mut WanderState,
) -> GoalOutcome {
    let actor = cx.actor;
    if let Some(point) = state.point {
        // Without its motion the actor's physics has not started, and it is nowhere yet.
        let arrived = cx
            .world
            .get::<ActorMotion>(actor)
            .is_some_and(|motion| Destination::at(point).reached_from(motion.position));
        let routing = cx
            .world
            .get::<RouteTo>(actor)
            .is_some_and(|route| route.goal == point);
        if arrived {
            // Near enough before the route's end: what is left of it is not this goal's.
            if routing {
                BodyAction::stop(&mut cx.world.entity_mut(actor));
            }
            return GoalOutcome::Satisfied;
        }
        if routing {
            return GoalOutcome::Waiting;
        }
        debug!(
            "Wander {}: no route reached {point}, sampling again",
            node_label(cx.world, node)
        );
        state.point = None;
    }
    let Some((origin, area)) = find_marker::<MarkerArea>(cx.world, actor, &wander.area) else {
        return await_marker(cx, node, "area", &wander.area, &mut state.reported);
    };
    let Some(realm) = cx
        .world
        .get::<HomePrecinct>(actor)
        .and_then(|home| cx.world.get::<Precinct>(home.0))
        .map(|precinct| precinct.realm)
    else {
        return GoalOutcome::Failed;
    };
    let mut nav = SystemState::<NavRoutes>::new(cx.world);
    while state.tries < MAX_POINTS {
        let sampled = sample(&mut cx.world.resource_mut::<GoalRng>().0, origin, &area);
        let Ok(routes) = nav.get(cx.world) else {
            return GoalOutcome::Failed;
        };
        // An unbuilt mesh, its only error, is no try: there is nothing yet to try the point on.
        let Ok(ground) = routes.ground_at(realm, sampled) else {
            let wake = cx.now() + MESH_RETRY;
            cx.wake_at(wake);
            return GoalOutcome::Waiting;
        };
        state.tries += 1;
        if let Some(point) = ground {
            state.point = Some(point);
            return GoalOutcome::Act(BodyAction::RouteTo(RouteTo {
                must_reach: true,
                ..RouteTo::new(point, 0.0, wander.pace.speed())
            }));
        }
    }
    GoalOutcome::Failed
}
