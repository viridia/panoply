//! Travel by route (R43): an actor asked to go somewhere is given a route there over the
//! navigation mesh and travels its turns. The player's click asks for one (R92), as goals do. An
//! actor that cannot advance replans (R22).

use bevy::prelude::*;
use panoply_nav::{NavCosts, NavRoutes, PlannedRoute, RouteActor, RouteError, RouteQuery};

use crate::{
    actor_doors::{DoorWork, RouteSteps},
    capsule, ActionFailed, ActionFinished, Actor, ActorFooting, ActorHeld, ActorIntent,
    ActorMotion, ActorScale, CollisionSize, PlayClip, TravelTo,
};

/// How long an actor stays blocked before it replans, in seconds (R22).
const REPLAN_DELAY: f32 = 1.0;

/// How many times a blocked actor replans before it gives up, as faery's planner did.
const MAX_REPLANS: u32 = 3;

/// Travel to `goal`, or to within `reach` of it, at `speed`, in m/s, by a route over the
/// navigation mesh. While it has no [`PlannedRoute`], one is asked for each tick until the meshes
/// it needs are built; then the actor travels the route's turns. Removed when the actor arrives,
/// which triggers [`ActionFinished`]; when it gives up, which triggers [`ActionFailed`]; or when
/// something pre-empts it (R45), which triggers neither. Its route and travel go with it.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct RouteTo {
    pub goal: Vec3,
    pub reach: f32,
    /// Set in place, it changes the actor's pace on the route it has.
    pub speed: f32,
    /// Give up if no route comes within `reach`, rather than going to the nearest point one can.
    #[reflect(default)]
    pub must_reach: bool,
    /// Where the actor goes after `goal`, by another request. The corner at `goal` is rounded
    /// toward it rather than walked to, and the request ends once it is rounded (`rounded`).
    #[reflect(default)]
    pub then: Option<Vec3>,
    /// How many times it has replanned, blocked.
    #[reflect(default)]
    pub replans: u32,
}

impl RouteTo {
    pub fn new(goal: Vec3, reach: f32, speed: f32) -> Self {
        Self {
            goal,
            reach,
            speed,
            must_reach: false,
            then: None,
            replans: 0,
        }
    }
}

/// What following a route adds to its actor: the route, its travel, and its work at doors.
type RouteParts = (PlannedRoute, TravelTo, RouteSteps, DoorWork);

/// A new request replaces the route and the travel of the one before.
pub(crate) fn replace_route(insert: On<Insert<RouteTo>>, mut commands: Commands) {
    commands.entity(insert.entity).remove::<RouteParts>();
}

/// A request removed takes its route and travel with it.
pub(crate) fn end_route(remove: On<Remove<RouteTo>>, mut commands: Commands) {
    commands.entity(remove.entity).try_remove::<RouteParts>();
}

/// Gives up `entity`'s request, for `reason`.
fn give_up(commands: &mut Commands, entity: Entity, reason: impl FnOnce() -> String) {
    debug!("Route of {entity}: {}", reason());
    commands.entity(entity).remove::<RouteTo>();
    commands.trigger(ActionFailed { entity });
}

/// An actor's size, as its capsule has it.
type ActorSize = (Option<&'static CollisionSize>, Option<&'static ActorScale>);

/// Asks a route for each request without one, around the actors standing in its realm: those not
/// travelling a route of their own (R86). A request waits while a mesh it needs is not built, its
/// actor standing, even if the request replaced one it was travelling; one whose actor stands off
/// the mesh, or that must reach its goal and cannot, gives up.
pub(crate) fn plan_routes(
    mut commands: Commands,
    mut actors: Query<
        (
            Entity,
            &Actor,
            &ActorMotion,
            &RouteTo,
            ActorSize,
            &mut ActorIntent,
        ),
        Without<PlannedRoute>,
    >,
    standing: Query<
        (
            &Actor,
            &ActorMotion,
            ActorSize,
            Option<&ActorFooting>,
            Has<PlayClip>,
        ),
        (Without<RouteTo>, Without<ActorHeld>),
    >,
    routes: NavRoutes,
) {
    for (entity, actor, motion, request, (size, scale), mut intent) in &mut actors {
        let query = RouteQuery {
            start: motion.position,
            goal: request.goal,
            reach: request.reach,
            costs: NavCosts::default(),
            agent_radius: capsule(size, scale).radius,
            actors: standing
                .iter()
                .filter(|(other, ..)| other.realm == actor.realm)
                .map(|(_, other, (size, scale), footing, playing)| RouteActor {
                    position: other.position,
                    radius: capsule(size, scale).radius,
                    immovable: ActorFooting::now(footing, playing) == ActorFooting::Immovable,
                })
                .collect(),
        };
        match routes.route(actor.realm, &query) {
            Ok(route) if request.must_reach && !route.reached => {
                give_up(&mut commands, entity, || {
                    format!("no route reaches {}", request.goal)
                });
            }
            Ok(route) => {
                // A leg at a time, stopping at each shut door on the way.
                let (first, steps) = RouteSteps::split(route.legs());
                let travel = TravelTo::through(first, request.speed);
                let mut actor = commands.entity(entity);
                actor.insert((travel, PlannedRoute(route)));
                if !steps.is_empty() {
                    actor.insert(steps);
                }
            }
            Err(RouteError::NotReady(_)) => {
                intent.speed = 0.0;
            }
            Err(error) => {
                give_up(&mut commands, entity, || {
                    format!("no route to {}: {error}", request.goal)
                });
            }
        }
    }
}

/// An actor blocked for [`REPLAN_DELAY`] on its route stops. Within reach of its goal, it has
/// arrived; otherwise it replans, until it has done so [`MAX_REPLANS`] times, then gives up.
pub(crate) fn replan_blocked(
    mut commands: Commands,
    mut actors: Query<(Entity, &ActorMotion, &mut RouteTo, &mut ActorIntent), With<PlannedRoute>>,
    time: Res<Time<Fixed>>,
) {
    let delay = (REPLAN_DELAY / time.timestep().as_secs_f32()).ceil() as u32;
    for (entity, motion, mut request, mut intent) in &mut actors {
        if motion.blocked_ticks() < delay {
            continue;
        }
        *intent = ActorIntent {
            heading: motion.facing,
            speed: 0.0,
        };
        let distance = (request.goal - motion.position).xz().length();
        if distance <= request.reach {
            commands.entity(entity).remove::<RouteTo>();
            commands.trigger(ActionFinished { entity });
        } else if request.replans < MAX_REPLANS {
            request.replans += 1;
            commands.entity(entity).remove::<RouteParts>();
        } else {
            let goal = request.goal;
            give_up(&mut commands, entity, || {
                format!("blocked on the way to {goal}")
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use panoply_scenery::precinct::Precinct;
    use rapier3d::prelude::RigidBodyHandle;

    use super::*;

    #[test]
    fn an_actor_stands_while_its_mesh_is_not_built() {
        let mut app = App::new();
        app.add_systems(Update, plan_routes);
        let realm = app.world_mut().spawn_empty().id();
        // Loaded, with no mesh yet.
        app.world_mut().spawn(Precinct {
            realm,
            render_layer: default(),
            coords: IVec2::ZERO,
            visible: true,
            asset: None,
            physics: RigidBodyHandle::invalid(),
        });
        // Walking, as from a route this request replaced.
        let actor = app
            .world_mut()
            .spawn((
                Actor {
                    exemplar: default(),
                    realm,
                },
                ActorMotion::standing_at(Vec3::new(2.0, 0.0, 2.0), 0.0),
                ActorIntent {
                    heading: 0.0,
                    speed: 3.0,
                },
                RouteTo::new(Vec3::new(8.0, 0.0, 8.0), 0.0, 3.0),
            ))
            .id();
        app.update();
        assert!(app.world().get::<RouteTo>(actor).is_some(), "gave up");
        assert_eq!(app.world().get::<ActorIntent>(actor).unwrap().speed, 0.0);
    }
}
