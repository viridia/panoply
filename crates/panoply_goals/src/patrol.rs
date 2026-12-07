use bevy::prelude::*;
use panoply_actors::{rounded, ActorMotion, Pace, RouteTo};
use panoply_saga::Required;
use panoply_scenery::MarkerPath;

use crate::{
    destination::Destination,
    marker::{await_marker, find_marker},
    BodyAction, Goal, GoalContext, GoalEval, GoalOutcome,
};

/// Go round the points of `path`, a `MarkerPath` fixture in the actor's precinct by its label, in
/// order, at `pace`: a route to each in turn, rounding the corners between. Satisfied at the last
/// point; failed if a route to one fails. The point it is heading for is its state, so it goes on
/// from there however its route ends. Reset, it starts at the end of the leg nearest the actor,
/// or at the first point if the actor stands at the last (D147).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(PatrolState, GoalEval = GoalEval::of::<Patrol>())]
pub struct Patrol {
    #[reflect(@Required)]
    pub path: String,
    #[reflect(default)]
    pub pace: Pace,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct PatrolState {
    /// The index of the point it is heading for.
    pub next: usize,
    /// The route to it has been asked for.
    pub started: bool,
    /// It has reported its path missing.
    pub reported: bool,
    /// `next` has been chosen, from where the actor stood when it started (`start_point`), or as
    /// the first point if it did not stand yet.
    pub placed: bool,
}

impl Goal for Patrol {
    type State = PatrolState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(patrol) = cx.world.get::<Patrol>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let Some(state) = cx.world.get::<PatrolState>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let Some((origin, path)) = find_marker::<MarkerPath>(cx.world, cx.actor, &patrol.path)
        else {
            let mut reported = state.reported;
            let outcome = await_marker(cx, node, "path", &patrol.path, &mut reported);
            if let Some(mut state) = cx.world.get_mut::<PatrolState>(node) {
                state.reported = reported;
            }
            return outcome;
        };
        let points: Vec<Vec3> = path.points.iter().map(|&point| origin + point).collect();
        // Without its motion the actor's physics has not started, and it is nowhere yet: it has
        // reached no point, and its route waits for it.
        let motion = cx
            .world
            .get::<ActorMotion>(cx.actor)
            .map(|motion| (motion.position, motion.facing));
        let mut next = state.next;
        let mut started = state.started;
        // Placed once, at its first evaluation since a reset: an actor not standing yet, with no
        // position, starts at the first point, and the route asked for it is never re-aimed.
        let placed = true;
        if let (false, Some((position, _))) = (state.placed, motion) {
            next = start_point(&points, position);
        }
        // Past each point reached, or each corner rounded on the way on.
        while let (Some(&point), Some((position, facing))) = (points.get(next), motion) {
            let then = points.get(next + 1).copied();
            let done = Destination::at(point).reached_from(position)
                || then.is_some_and(|then| rounded(position, facing, point, then));
            if !done {
                break;
            }
            next += 1;
            started = false;
        }
        let actor = cx.actor;
        let routing = |world: &World, point: Vec3| {
            world
                .get::<RouteTo>(actor)
                .is_some_and(|route| route.goal == point)
        };
        let outcome = match points.get(next) {
            None => {
                // Near enough before the route's end: what is left of it is not this goal's.
                if points.last().is_some_and(|&last| routing(cx.world, last)) {
                    BodyAction::stop(&mut cx.world.entity_mut(cx.actor));
                }
                GoalOutcome::Satisfied
            }
            Some(&point) if !started => {
                started = true;
                GoalOutcome::Act(BodyAction::RouteTo(RouteTo {
                    must_reach: true,
                    then: points.get(next + 1).copied(),
                    ..RouteTo::new(point, 0.0, patrol.pace.speed())
                }))
            }
            Some(&point) if routing(cx.world, point) => GoalOutcome::Waiting,
            Some(_) => GoalOutcome::Failed,
        };
        if let Some(mut state) = cx.world.get_mut::<PatrolState>(node) {
            state.next = next;
            state.started = started;
            state.placed = placed;
        }
        outcome
    }
}

/// The point a patrol starts at from `position`: the end of the leg nearest it, across the
/// ground, so a patrol resumed after a pre-emption goes on near where it stopped, never back. An
/// actor short of the nearest leg's start, as one coming to the path from off it, starts at that
/// start. At the last point already, it starts again from the first, so a looping patrol walks
/// its next lap.
fn start_point(points: &[Vec3], position: Vec3) -> usize {
    let flat = position.xz();
    let nearest = points
        .windows(2)
        .enumerate()
        .map(|(leg, ends)| {
            let (a, b) = (ends[0].xz(), ends[1].xz());
            let along = (flat - a).dot(b - a) / (b - a).length_squared().max(f32::EPSILON);
            let distance = flat.distance(a.lerp(b, along.clamp(0.0, 1.0)));
            (distance, if along <= 0.0 { leg } else { leg + 1 })
        })
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
        .map_or(0, |(_, point)| point);
    let at_last =
        nearest + 1 == points.len() && Destination::at(points[nearest]).reached_from(position);
    if at_last {
        0
    } else {
        nearest
    }
}
