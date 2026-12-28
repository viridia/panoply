//! Travel by route (R43): an actor asked to go somewhere is given a route there over the
//! navigation mesh and travels its turns. The player's click asks for one (R92), as goals do; NPCs'
//! requests take turns. An actor that cannot advance replans (R22).

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use bevy::prelude::*;
use panoply_nav::{NavCosts, NavRoutes, PlannedRoute, RouteActor, RouteError, RouteQuery};

use crate::{
    actor_control::PlayerActor,
    actor_doors::{DoorWork, RouteSteps},
    capsule, ActionFailed, ActionFinished, Actor, ActorFooting, ActorHeld, ActorIntent,
    ActorMotion, ActorParking, ActorScale, CollisionSize, PlayClip, TravelTo,
};

/// How long an actor stays blocked before it replans, in seconds (R22).
const REPLAN_DELAY: f32 = 1.0;

/// How many times a blocked actor replans before it gives up, as faery's planner did.
const MAX_REPLANS: u32 = 3;

/// Travel to `goal`, or to within `reach` of it, at `speed`, in m/s, by a route over the
/// navigation mesh. While it has no [`PlannedRoute`], it waits its turn for a search, and for the
/// meshes it needs to be built; then the actor travels the route's turns. Removed when the actor
/// arrives, which triggers [`ActionFinished`]; when it gives up, which triggers [`ActionFailed`];
/// or when something pre-empts it (R45), which triggers neither. Its route and travel go with it.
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
    /// The heading the actor is to face once there, as `ActorMotion::facing` measures it. With
    /// one, an actor near the end backs up or sidesteps to it rather than turn round twice.
    #[reflect(default)]
    pub end_facing: Option<f32>,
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
            end_facing: None,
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

/// How long the searches for NPCs' routes may take in one frame. A search is started while any of
/// it is left, so each frame runs at least one if any wait, and may go over by one.
const ROUTE_BUDGET: Duration = Duration::from_millis(1);

/// The NPCs whose route requests wait for a search, and the time spent on searches this frame.
#[derive(Resource, Default)]
pub(crate) struct RouteQueue {
    /// In the order they asked. One that asks again while it waits keeps its place, so an actor
    /// after a moving target is not put back each time the target moves.
    waiting: VecDeque<Entity>,
    spent: Duration,
}

/// Starts a frame's route budget. A frame may have several fixed ticks, which share it, or a slow
/// frame's extra ticks would each spend one and slow the next.
pub(crate) fn start_route_budget(mut queue: ResMut<RouteQueue>) {
    queue.spent = Duration::ZERO;
}

/// Asks a route for each request without one, around the actors standing in its realm: those not
/// travelling a route of their own (R86). The player's is searched at once, outside the budget;
/// NPCs' in turn, until the frame's [`ROUTE_BUDGET`] is spent. An actor waiting its turn goes on as
/// it was, standing or walking, so one given a new route on the way does not break its stride.
///
/// A request waits while a mesh it needs is not built, its actor standing, even if the request
/// replaced one it was travelling; an NPC's goes to the back of the queue. One whose actor stands
/// off the mesh, or that must reach its goal and cannot, gives up.
pub(crate) fn plan_routes(
    mut commands: Commands,
    mut queue: ResMut<RouteQueue>,
    mut actors: Query<
        (&Actor, &ActorMotion, &RouteTo, ActorSize, &mut ActorIntent),
        Without<PlannedRoute>,
    >,
    asking: Query<
        (Entity, Has<PlayerActor>),
        (
            With<RouteTo>,
            With<Actor>,
            With<ActorMotion>,
            With<ActorIntent>,
            Without<PlannedRoute>,
        ),
    >,
    standing: Query<
        (
            &Actor,
            &ActorMotion,
            ActorSize,
            Option<&ActorFooting>,
            (Has<PlayClip>, Has<ActorParking>),
        ),
        (Without<RouteTo>, Without<ActorHeld>),
    >,
    routes: NavRoutes,
) {
    // Searches for `entity`'s route; true if it must wait for a mesh.
    let mut plan = |entity: Entity| -> bool {
        let Ok((actor, motion, request, (size, scale), mut intent)) = actors.get_mut(entity) else {
            return false;
        };
        let query = RouteQuery {
            start: motion.position,
            goal: request.goal,
            reach: request.reach,
            costs: NavCosts::default(),
            agent_radius: capsule(size, scale).radius,
            actors: standing
                .iter()
                .filter(|(other, ..)| other.realm == actor.realm)
                .map(
                    |(_, other, (size, scale), footing, (playing, parked))| RouteActor {
                        position: other.position,
                        radius: capsule(size, scale).radius,
                        immovable: ActorFooting::now(footing, playing || parked)
                            == ActorFooting::Immovable,
                    },
                )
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
                return true;
            }
            Err(error) => {
                give_up(&mut commands, entity, || {
                    format!("no route to {}: {error}", request.goal)
                });
            }
        }
        false
    };

    // Those that stopped asking, or have gone, leave the queue.
    queue.waiting.retain(|&entity| asking.contains(entity));
    for (entity, player) in &asking {
        if player {
            plan(entity);
        } else if !queue.waiting.contains(&entity) {
            queue.waiting.push_back(entity);
        }
    }
    // Each at most once a tick, though one waiting for a mesh goes back in.
    for _ in 0..queue.waiting.len() {
        if queue.spent >= ROUTE_BUDGET {
            break;
        }
        let Some(entity) = queue.waiting.pop_front() else {
            break;
        };
        let start = Instant::now();
        let waits = plan(entity);
        queue.spent += start.elapsed();
        if waits {
            queue.waiting.push_back(entity);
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
            ..default()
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

    /// An app that plans routes in a realm whose one precinct has no mesh yet, so that a search
    /// stops its actor, and the realm.
    fn unbuilt() -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<RouteQueue>()
            .add_systems(Update, plan_routes);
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
        (app, realm)
    }

    /// An actor asking for a route, walking, as from a route this request replaced.
    fn asking(app: &mut App, realm: Entity) -> Entity {
        app.world_mut()
            .spawn((
                Actor {
                    exemplar: default(),
                    realm,
                },
                ActorMotion::standing_at(Vec3::new(2.0, 0.0, 2.0), 0.0),
                ActorIntent {
                    heading: 0.0,
                    speed: 3.0,
                    ..default()
                },
                RouteTo::new(Vec3::new(8.0, 0.0, 8.0), 0.0, 3.0),
            ))
            .id()
    }

    /// Whether `actor` has been stopped by a search since it was last walking; walking again.
    fn searched(app: &mut App, actor: Entity) -> bool {
        let mut intent = app.world_mut().get_mut::<ActorIntent>(actor).unwrap();
        std::mem::replace(&mut intent.speed, 3.0) == 0.0
    }

    /// Runs a tick with `left` of the budget, and says which of `actors` were searched for.
    fn tick(app: &mut App, left: Duration, actors: &[Entity]) -> Vec<bool> {
        app.world_mut().resource_mut::<RouteQueue>().spent = ROUTE_BUDGET - left;
        app.update();
        actors.iter().map(|&actor| searched(app, actor)).collect()
    }

    /// Enough of the budget for one search, however fast.
    const ONE_SEARCH: Duration = Duration::from_nanos(1);

    #[test]
    fn an_actor_stands_while_its_mesh_is_not_built() {
        let (mut app, realm) = unbuilt();
        let actor = asking(&mut app, realm);
        app.update();
        assert!(app.world().get::<RouteTo>(actor).is_some(), "gave up");
        assert_eq!(app.world().get::<ActorIntent>(actor).unwrap().speed, 0.0);
    }

    #[test]
    fn npcs_take_turns_and_one_waiting_for_a_mesh_goes_to_the_back() {
        let (mut app, realm) = unbuilt();
        let actors = [(); 3].map(|()| asking(&mut app, realm));
        // Twice round: each is searched for again only after the others.
        for turn in (0..3).cycle().take(6) {
            let expected: Vec<bool> = (0..3).map(|i| i == turn).collect();
            assert_eq!(tick(&mut app, ONE_SEARCH, &actors), expected);
        }
    }

    #[test]
    fn asking_again_keeps_an_actors_place() {
        let (mut app, realm) = unbuilt();
        let actors = [(); 3].map(|()| asking(&mut app, realm));
        tick(&mut app, ONE_SEARCH, &actors);
        app.world_mut().entity_mut(actors[1]).insert(RouteTo::new(
            Vec3::new(4.0, 0.0, 4.0),
            0.0,
            3.0,
        ));
        assert_eq!(
            tick(&mut app, ONE_SEARCH, &actors),
            [false, true, false],
            "lost its place"
        );
    }

    #[test]
    fn a_request_removed_gives_up_its_turn() {
        let (mut app, realm) = unbuilt();
        let actors = [(); 3].map(|()| asking(&mut app, realm));
        tick(&mut app, ONE_SEARCH, &actors);
        app.world_mut().entity_mut(actors[1]).remove::<RouteTo>();
        assert_eq!(tick(&mut app, ONE_SEARCH, &actors), [false, false, true]);
    }

    #[test]
    fn the_players_search_does_not_wait_for_the_budget() {
        let (mut app, realm) = unbuilt();
        let npc = asking(&mut app, realm);
        let player = asking(&mut app, realm);
        app.world_mut().entity_mut(player).insert(PlayerActor);
        assert_eq!(
            tick(&mut app, Duration::ZERO, &[npc, player]),
            [false, true]
        );
    }
}
