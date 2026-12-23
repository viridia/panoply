//! Shut doors on a route (R52): an actor travels its route a leg at a time, stopping at each shut
//! door's use mark on the near side to face the door, open it and wait for it to swing, then goes
//! through, and shuts it from the mark on the far side without turning round, leaving it as it
//! found it. The route chose the doors when it was planned.

use std::collections::VecDeque;

use bevy::prelude::*;
use panoply_nav::{DoorStop, PlannedRoute, RouteLeg};
use panoply_scenery::{AnimationsAtRest, DoorState, LockState};

use crate::{
    actor_animation::GESTURE_HOLD, faces, heading_toward, ActorIntent, ActorMotion, PlayClip,
    RouteTo, TravelTo,
};

/// The clip an actor plays as it opens a door, reaching for it.
const OPEN_CLIP: &str = "StandPoint";

/// The longest an actor waits for a door it opened to come to rest, in seconds, in case its
/// animations never do.
const OPEN_TIMEOUT: f32 = 5.0;

/// What is left of an actor's route beyond the leg it travels: that leg's stop, then each leg
/// after with its stop. Gone once the last leg starts, so that its end is the route's.
#[derive(Component, Debug, Clone, Default)]
pub struct RouteSteps(VecDeque<RouteStep>);

#[derive(Debug, Clone)]
enum RouteStep {
    Travel(Vec<Vec3>),
    Door(DoorStop),
}

impl RouteSteps {
    /// The first leg's turns, and the steps after them.
    pub(crate) fn split(legs: Vec<RouteLeg>) -> (Vec<Vec3>, Self) {
        let mut steps: VecDeque<RouteStep> = legs
            .into_iter()
            .flat_map(|leg| {
                std::iter::once(RouteStep::Travel(leg.turns)).chain(leg.then.map(RouteStep::Door))
            })
            .collect();
        let first = match steps.pop_front() {
            Some(RouteStep::Travel(turns)) => turns,
            _ => Vec::new(),
        };
        (first, Self(steps))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the actor is on its way through a door it opened, which it has yet to shut behind
    /// it: the next door it stops at is one to shut.
    pub fn passing_door(&self) -> bool {
        self.0
            .iter()
            .find_map(|step| match step {
                RouteStep::Door(stop) => Some(!stop.open),
                RouteStep::Travel(_) => None,
            })
            .unwrap_or(false)
    }
}

/// An actor at a door on its route, opening it or shutting it behind. Removed when done, which
/// lets its route go on.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct DoorWork {
    pub stop: DoorStop,
    /// Seconds since the actor opened the door; `None` while it turns to face it.
    pub opened: Option<f32>,
}

/// Starts each actor's next step once the one before is done: the next leg's travel, or the work
/// at a door.
pub(crate) fn follow_route_steps(
    mut commands: Commands,
    mut actors: Query<
        (Entity, &RouteTo, &mut RouteSteps),
        (With<PlannedRoute>, Without<TravelTo>, Without<DoorWork>),
    >,
) {
    for (entity, request, mut steps) in &mut actors {
        let mut actor = commands.entity(entity);
        match steps.0.pop_front() {
            Some(RouteStep::Travel(turns)) => {
                actor.insert(TravelTo::through(turns, request.speed));
            }
            Some(RouteStep::Door(stop)) => {
                actor.insert(DoorWork { stop, opened: None });
            }
            None => {}
        }
        if steps.is_empty() {
            actor.remove::<RouteSteps>();
        }
    }
}

/// Works the doors actors have stopped at, one fixed tick at a time, before they move. A door
/// gone, as while its precinct's mesh is rebuilt, is passed by.
pub(crate) fn work_doors(
    mut commands: Commands,
    mut actors: Query<(
        Entity,
        &mut DoorWork,
        &ActorMotion,
        &mut ActorIntent,
        Has<PlayClip>,
        Option<&mut RouteSteps>,
    )>,
    mut doors: Query<(&mut DoorState, Option<&LockState>, &GlobalTransform)>,
    at_rest: AnimationsAtRest,
    time: Res<Time<Fixed>>,
) {
    let dt = time.timestep().as_secs_f32();
    for (entity, mut work, motion, mut intent, playing, steps) in &mut actors {
        *intent = ActorIntent {
            heading: motion.facing,
            speed: 0.0,
        };
        let stop = work.stop;
        let Ok((mut state, lock, transform)) = doors.get_mut(stop.door) else {
            commands.entity(entity).remove::<DoorWork>();
            continue;
        };
        if stop.open && !state.open && lock.is_some_and(|lock| lock.locked) {
            // Locked since the route was planned: a new route, which leaves it out.
            commands
                .entity(entity)
                .remove::<(DoorWork, RouteSteps, TravelTo, PlannedRoute)>();
            continue;
        }
        if !stop.open {
            // Shut behind, as a hand pulls a door to, without turning round.
            if state.open {
                state.open = false;
            }
            commands.entity(entity).remove::<DoorWork>();
            continue;
        }
        match &mut work.opened {
            None if state.open => {
                // Someone else opened it: through, and leave it open.
                if let Some(mut steps) = steps {
                    steps.0.retain(
                        |step| !matches!(step, RouteStep::Door(later) if later.door == stop.door),
                    );
                }
                commands.entity(entity).remove::<DoorWork>();
            }
            None => {
                let heading = heading_toward(motion.position, transform.translation());
                if faces(motion.facing, heading) {
                    state.open = true;
                    work.opened = Some(0.0);
                    commands.entity(entity).insert(PlayClip {
                        clip: OPEN_CLIP.to_owned(),
                        hold: Some(GESTURE_HOLD),
                        ..default()
                    });
                } else {
                    intent.heading = heading;
                }
            }
            Some(elapsed) => {
                *elapsed += dt;
                // The clip is still playing on the first tick, so the door has had its change.
                if (!playing && at_rest.at_rest(stop.door)) || *elapsed > OPEN_TIMEOUT {
                    commands.entity(entity).remove::<(DoorWork, PlayClip)>();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use panoply_saga::Reactions;

    use super::*;

    /// An app that works doors, with a shut door at the origin, and an actor 1 m south of it
    /// facing away, about to open it, or to shut it if `open` is false.
    fn at_door(open: bool) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<Reactions>()
            .add_systems(Update, work_doors);
        let door = app
            .world_mut()
            .spawn((DoorState { open: false }, GlobalTransform::IDENTITY))
            .id();
        let actor = app
            .world_mut()
            .spawn((
                ActorMotion::standing_at(Vec3::new(0., 0., -1.), std::f32::consts::PI),
                ActorIntent::default(),
                DoorWork {
                    stop: DoorStop { door, open },
                    opened: None,
                },
            ))
            .id();
        (app, actor, door)
    }

    fn is_open(app: &App, door: Entity) -> bool {
        app.world().get::<DoorState>(door).unwrap().open
    }

    #[test]
    fn an_actor_faces_the_door_opens_it_and_goes_on_once_it_rests() {
        let (mut app, actor, door) = at_door(true);
        app.update();
        // Facing away: it turns toward the door, along +z, and does not open it yet.
        let intent = app.world().get::<ActorIntent>(actor).unwrap();
        assert!(faces(intent.heading, 0.), "heading {}", intent.heading);
        assert!(!is_open(&app, door));

        // As `move_actors` would turn it.
        app.world_mut()
            .get_mut::<ActorMotion>(actor)
            .unwrap()
            .facing = 0.;
        app.update();
        assert!(is_open(&app, door));
        let clip = app.world().get::<PlayClip>(actor).expect("no clip");
        assert_eq!(clip.clip, OPEN_CLIP);

        // Still reaching: it waits.
        app.update();
        assert!(app.world().get::<DoorWork>(actor).is_some());
        // The clip done and the door, which has no animations, at rest: on it goes.
        app.world_mut().entity_mut(actor).remove::<PlayClip>();
        app.update();
        assert!(app.world().get::<DoorWork>(actor).is_none());
    }

    #[test]
    fn a_door_behind_is_shut_without_turning() {
        let (mut app, actor, door) = at_door(false);
        app.world_mut().get_mut::<DoorState>(door).unwrap().open = true;
        app.update();
        assert!(!is_open(&app, door));
        assert!(app.world().get::<DoorWork>(actor).is_none());
        assert!(app.world().get::<PlayClip>(actor).is_none());
        let motion = app.world().get::<ActorMotion>(actor).unwrap();
        let intent = app.world().get::<ActorIntent>(actor).unwrap();
        assert_eq!(intent.heading, motion.facing);
    }

    #[test]
    fn a_door_locked_since_the_route_was_planned_replans() {
        let (mut app, actor, door) = at_door(true);
        app.world_mut()
            .entity_mut(door)
            .insert(LockState { locked: true });
        app.world_mut()
            .entity_mut(actor)
            .insert(PlannedRoute::default());
        app.update();
        assert!(!is_open(&app, door));
        assert!(app.world().get::<DoorWork>(actor).is_none());
        assert!(app.world().get::<PlannedRoute>(actor).is_none());
    }

    #[test]
    fn passing_a_door_lasts_from_opening_it_to_shutting_it() {
        let travel = || RouteStep::Travel(Vec::new());
        let stop = |open| {
            RouteStep::Door(DoorStop {
                door: Entity::PLACEHOLDER,
                open,
            })
        };
        let passing = |steps: Vec<RouteStep>| RouteSteps(steps.into()).passing_door();
        // On the way to it, then once it is open, then on the leg through it, then beyond.
        assert!(!passing(vec![stop(true), travel(), stop(false), travel()]));
        assert!(passing(vec![travel(), stop(false), travel()]));
        assert!(passing(vec![stop(false), travel()]));
        assert!(!passing(vec![travel()]));
    }

    #[test]
    fn a_door_found_open_is_left_open() {
        let (mut app, actor, door) = at_door(true);
        let shut = RouteStep::Door(DoorStop { door, open: false });
        app.world_mut()
            .entity_mut(actor)
            .insert(RouteSteps(vec![RouteStep::Travel(Vec::new()), shut].into()));
        app.world_mut().get_mut::<DoorState>(door).unwrap().open = true;
        app.update();
        assert!(app.world().get::<DoorWork>(actor).is_none());
        let steps = &app.world().get::<RouteSteps>(actor).unwrap().0;
        assert!(
            steps
                .iter()
                .all(|step| matches!(step, RouteStep::Travel(_))),
            "{steps:?}"
        );
    }
}
