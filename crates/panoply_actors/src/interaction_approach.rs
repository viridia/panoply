//! A click on something that offers an interaction (R92): the player walks to where it can be used
//! from, turns to face it, and performs the interaction, as E would there.
//!
//! The walk is a [`RouteTo`], and what ends that short of the place, or replaces it, gives up the
//! interaction too.

use bevy::{
    ecs::system::SystemState,
    picking::{events::PointerClick, pointer::PointerButton},
    prelude::*,
};
use panoply_core::{
    realm_physics::{collision_groups, group_filter, owner},
    GameMode, RealmPhysics, ToBevy, ToRapier,
};
use panoply_exemplar::{first_enabled, OwnedAspects, ScriptedInteraction};
use panoply_nav::{NavRoutes, PlannedRoute, Route};
use panoply_saga::SagaHost;
use panoply_scenery::{mark_floor, SceneryMarks, SAME_FLOOR};
use rapier3d::{
    parry::query::details::ShapeCastOptions,
    prelude::{Capsule, Pose, Ray},
};

use crate::{
    action_bar::perform_interaction,
    actor_bump::AURA_GAP,
    actor_control::angle_between,
    actor_parking::{rings, STAND_SLACK, WALL_CHECK_HEIGHT},
    actor_physics::capsule,
    actor_probe::gesture_clip,
    combat_clock::{gap_between, player_can_use},
    heading_toward, Actor, ActorMotion, ActorParking, Pace, PlayClip, PlayerActor, RouteTo,
    TravelTo, TurnTo,
};

/// The marks a fixture is used from (R79).
const USE_MARKS: &str = "use";

/// How far inside an interaction's reach the walk to an actor ends, in m, and how far the actor
/// goes from where he was before the walk leads elsewhere.
const APPROACH_SLACK: f32 = 0.25;

/// How near its place the player must end to have got there, in m.
const STAND_TOLERANCE: f32 = 0.25;

/// How far off a use mark may be for the player to step straight to it, and for E to have them do
/// so first, in m.
const STEP_DISTANCE: f32 = 1.5;

/// How far from facing the target the player may end their turn, in radians, and have faced it.
const FACED: f32 = 0.2;

/// How far above the player's feet a target within their reach may be, in m: less than the height
/// of a storey.
const REACH_UP: f32 = 2.5;

/// The player is on their way to perform an interaction they clicked, or pressed E for beside its
/// use mark.
#[derive(Component, Debug, Clone)]
pub(crate) struct InteractionApproach {
    target: Entity,
    interaction: ScriptedInteraction,
    stand: Stand,
    /// The heading they are turning to, once they are there.
    turning: Option<f32>,
}

/// Where the player goes to perform an interaction.
#[derive(Debug, Clone)]
struct Stand {
    /// The goal of the route there.
    point: Vec3,
    /// How near the point the route ends.
    reach: f32,
    /// The point is itself the place, as a mark is, rather than what is to be reached.
    exact: bool,
    /// Where the target was, if it is an actor, who may move.
    seen_at: Option<Vec3>,
}

impl Stand {
    fn at_mark(point: Vec3) -> Self {
        Self {
            point,
            reach: 0.0,
            exact: true,
            seen_at: None,
        }
    }
}

/// Where a target is, for a player at some place.
struct TargetPlace {
    /// What the player faces.
    center: Vec3,
    /// Its point nearest the player.
    nearest: Vec3,
    /// How far that is across the ground, or infinity from another floor.
    gap: f32,
}

/// A click on a fixture or a wall in play. Actors have their own (`target_clicked`).
pub(crate) fn fixture_clicked(
    mut click: On<PointerClick>,
    mode: Res<State<GameMode>>,
    fixtures: Query<(), (With<OwnedAspects>, Without<Actor>)>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary
        || *mode.get() != GameMode::Play
        || !fixtures.contains(click.entity)
    {
        return;
    }
    click.propagate(false);
    let fixture = click.entity;
    commands.queue(move |world: &mut World| {
        if let Some(interaction) = offered(world, fixture) {
            approach_to_interact(world, fixture, interaction);
        }
    });
}

/// The interaction a click on `target` asks for, however far off it is: the first it offers now.
pub(crate) fn offered(world: &World, target: Entity) -> Option<ScriptedInteraction> {
    let host = world.resource::<SagaHost>().clone();
    let aspects = world.get::<OwnedAspects>(target)?;
    first_enabled(aspects, 0.0, world, host.get(), target)
}

/// Has the player walk to where they can perform `interaction` on `target`, then perform it. With
/// no route all the way, they go as near as one leads, as for a click on the ground, and do not.
pub(crate) fn approach_to_interact(
    world: &mut World,
    target: Entity,
    interaction: ScriptedInteraction,
) {
    if !player_can_use(world, interaction.name()) {
        return;
    }
    let mut players = world.query_filtered::<Entity, With<PlayerActor>>();
    let Ok(player) = players.single(world) else {
        return;
    };
    if let Some(stand) = choose_stand(world, player, target, interaction.reach()) {
        start_approach(world, player, target, interaction, stand);
    }
}

/// Has the player step to the use mark beside them, then perform `interaction` on `target`, as a
/// door's marks are clear of its leaf's swing. Says whether they do: with no mark that near, or no
/// way to one, it is performed from where they are.
pub(crate) fn step_to_interact(
    world: &mut World,
    player: Entity,
    target: Entity,
    interaction: &ScriptedInteraction,
) -> bool {
    let Some((realm, from)) = world
        .get::<Actor>(player)
        .map(|actor| actor.realm)
        .zip(world.get::<ActorMotion>(player).map(|m| m.position))
    else {
        return false;
    };
    let Some(physics) = world.get::<RealmPhysics>(realm) else {
        return false;
    };
    let beside: Vec<Vec3> = use_marks(world, target)
        .into_iter()
        .filter(|mark| mark.distance(from) <= STEP_DISTANCE)
        .filter(|&mark| !wall_between(physics, from, mark))
        .collect();
    let Some(point) = nearest_by_route(world, player, &beside) else {
        return false;
    };
    let stand = Stand::at_mark(point);
    start_approach(world, player, target, interaction.clone(), stand);
    true
}

fn start_approach(
    world: &mut World,
    player: Entity,
    target: Entity,
    interaction: ScriptedInteraction,
    stand: Stand,
) {
    let approach = InteractionApproach {
        target,
        interaction,
        stand,
        turning: None,
    };
    world
        .entity_mut(player)
        .remove::<(RouteTo, TravelTo, TurnTo, PlayClip)>();
    if is_there(world, player, &approach) {
        turn_to_target(world, player, approach);
        return;
    }
    let Stand {
        point,
        reach,
        exact,
        ..
    } = approach.stand;
    // Facing it at the end, so that one just in front of a mark backs up to it.
    let end_facing = target_place(world, player, target)
        .filter(|_| exact)
        .map(|place| heading_toward(point, place.center));
    let speed = Pace::Trot.speed();
    let straight = exact && steps_straight(world, player, point);
    let mut player = world.entity_mut(player);
    player.insert((
        RouteTo {
            end_facing,
            ..RouteTo::new(point, reach, speed)
        },
        approach,
    ));
    if straight {
        // After the request, whose insertion clears the route before it. The navigation mesh stops
        // short of what they stand at, and a route would first lead out to it, and they would turn
        // round to walk there. Blocked, they plan a route.
        player.insert((
            TravelTo::to(point, speed),
            PlannedRoute(Route {
                waypoints: vec![point],
                reached: true,
                ..default()
            }),
        ));
    }
}

/// Whether the player is a step from `point`, with nothing solid in between.
fn steps_straight(world: &World, player: Entity, point: Vec3) -> bool {
    let (Some(actor), Some(motion)) =
        (world.get::<Actor>(player), world.get::<ActorMotion>(player))
    else {
        return false;
    };
    let from = motion.position;
    let shape = capsule(world.get(player), world.get(player));
    from.distance(point) <= STEP_DISTANCE
        && world
            .get::<RealmPhysics>(actor.realm)
            .is_some_and(|physics| clear_way(physics, &shape, from, point))
}

/// Whether an actor of `shape` could go straight from `from` to `to`, whatever they touch as they
/// start. The ground is no obstacle.
fn clear_way(physics: &RealmPhysics, shape: &Capsule, from: Vec3, to: Vec3) -> bool {
    let half_height = shape.half_height();
    let body = Capsule::new_y(half_height, shape.radius - STAND_SLACK);
    let start = from + Vec3::Y * (half_height + shape.radius);
    let solid = group_filter(
        collision_groups::BLOCKING
            .difference(collision_groups::TERRAIN)
            .difference(collision_groups::FLOOR),
    );
    physics
        .world()
        .cast_shape(
            &Pose::from_translation(start.to_rapier()),
            (to - from).with_y(0.0).to_rapier(),
            &body,
            ShapeCastOptions {
                stop_at_penetration: false,
                ..ShapeCastOptions::with_max_time_of_impact(1.0)
            },
            solid,
        )
        .is_none()
}

/// What the player's approach does next.
enum ApproachStep {
    Wait,
    /// The actor approached has moved.
    Follow,
    Turn,
    Perform,
    GiveUp,
}

/// Takes the player's approach on, one fixed tick at a time.
pub(crate) fn follow_interaction_approach(world: &mut World) {
    let mut approaches =
        world.query_filtered::<(Entity, &InteractionApproach), With<PlayerActor>>();
    let Ok((player, approach)) = approaches.single(world) else {
        return;
    };
    let approach = approach.clone();
    let step = next_step(world, player, &approach);
    if matches!(step, ApproachStep::Wait) {
        return;
    }
    world.entity_mut(player).remove::<InteractionApproach>();
    let InteractionApproach {
        target,
        interaction,
        ..
    } = &approach;
    match step {
        ApproachStep::Follow => approach_to_interact(world, *target, interaction.clone()),
        ApproachStep::Turn => turn_to_target(world, player, approach),
        ApproachStep::Perform => {
            if let Some(clip) = gesture_clip(interaction) {
                world.entity_mut(player).insert(clip);
            }
            perform_interaction(world, interaction, *target);
        }
        ApproachStep::GiveUp => {
            // Not a route or a turn that has replaced its own.
            let mut player = world.entity_mut(player);
            if player
                .get::<RouteTo>()
                .is_some_and(|route| route.goal == approach.stand.point)
            {
                player.remove::<RouteTo>();
            }
        }
        ApproachStep::Wait => {}
    }
}

fn next_step(world: &mut World, player: Entity, approach: &InteractionApproach) -> ApproachStep {
    let InteractionApproach {
        target,
        interaction,
        stand,
        turning,
    } = approach;
    let host = world.resource::<SagaHost>().clone();
    if world.get_entity(*target).is_err()
        || !interaction.enabled(world, host.get(), *target)
        || !player_can_use(world, interaction.name())
    {
        return ApproachStep::GiveUp;
    }
    let route = world.get::<RouteTo>(player).map(|route| route.goal);
    if let Some(heading) = *turning {
        let turn = world.get::<TurnTo>(player).map(|turn| turn.heading);
        let faced = world
            .get::<ActorMotion>(player)
            .is_some_and(|motion| angle_between(motion.facing, heading).abs() < FACED);
        return match (route, turn) {
            (None, Some(turn)) if turn == heading => ApproachStep::Wait,
            (None, None) if faced => ApproachStep::Perform,
            _ => ApproachStep::GiveUp,
        };
    }
    match route {
        None if is_there(world, player, approach) => ApproachStep::Turn,
        None => ApproachStep::GiveUp,
        Some(goal) if goal != stand.point => ApproachStep::GiveUp,
        Some(_) => {
            // An actor is met on the way, and followed.
            let (Some(seen_at), Some(motion)) = (stand.seen_at, world.get::<ActorMotion>(*target))
            else {
                return ApproachStep::Wait;
            };
            let near = target_place(world, player, *target)
                .is_some_and(|place| place.gap <= stop_short(interaction.reach()));
            if near && !stand.exact {
                ApproachStep::Turn
            } else if motion.position.distance(seen_at) >= APPROACH_SLACK {
                ApproachStep::Follow
            } else {
                ApproachStep::Wait
            }
        }
    }
}

/// How near an actor the walk to him ends, for an interaction of `reach`.
fn stop_short(reach: f32) -> f32 {
    (reach - APPROACH_SLACK).max(reach * 0.5)
}

/// Whether the player is where the approach leads.
fn is_there(world: &World, player: Entity, approach: &InteractionApproach) -> bool {
    let stand = &approach.stand;
    if stand.exact {
        return world.get::<ActorMotion>(player).is_some_and(|motion| {
            let offset = stand.point - motion.position;
            offset.xz().length() <= STAND_TOLERANCE && offset.y.abs() < SAME_FLOOR
        });
    }
    target_place(world, player, approach.target)
        .is_some_and(|place| place.gap <= approach.interaction.reach())
}

/// Stops the player where they are and turns them to face the target, to perform the interaction
/// once they do.
fn turn_to_target(world: &mut World, player: Entity, approach: InteractionApproach) {
    let (Some(place), Some(from)) = (
        target_place(world, player, approach.target),
        world
            .get::<ActorMotion>(player)
            .map(|motion| motion.position),
    ) else {
        return;
    };
    let heading = heading_toward(from, place.center);
    world.entity_mut(player).remove::<RouteTo>().insert((
        TurnTo {
            heading,
            brisk: true,
        },
        InteractionApproach {
            turning: Some(heading),
            ..approach
        },
    ));
}

/// Where the player goes to perform an interaction of `reach` on `target`: a fixture's nearest use
/// mark by route, or within reach of its colliders if it has none; within reach of an actor, and
/// clear of the way out if he is parked.
fn choose_stand(world: &mut World, player: Entity, target: Entity, reach: f32) -> Option<Stand> {
    let from = world.get::<ActorMotion>(player)?.position;
    if let Some(motion) = world.get::<ActorMotion>(target) {
        let position = motion.position;
        let radius = capsule(world.get(target), world.get(target)).radius;
        let beside = stand_beside_parked(world, player, target, stop_short(reach) + radius);
        return Some(Stand {
            point: beside.unwrap_or(position),
            reach: match beside {
                Some(_) => 0.0,
                None => stop_short(reach) + radius,
            },
            exact: beside.is_some(),
            seen_at: Some(position),
        });
    }
    let marks = use_marks(world, target);
    let straight = marks
        .iter()
        .copied()
        .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    if let Some(straight) = straight {
        // With no route to any, or no mesh yet, the route asked for settles it.
        let point = nearest_by_route(world, player, &marks).unwrap_or(straight);
        return Some(Stand::at_mark(point));
    }
    let base = world.get::<GlobalTransform>(target)?.translation();
    let nearest = target_place(world, player, target)?.nearest;
    Some(Stand {
        point: mark_floor(nearest, base.y),
        // Half of it, since the mesh, which the route ends on, stops short of the fixture.
        reach: reach * 0.5,
        exact: false,
        seen_at: None,
    })
}

/// Where a fixture's use marks have an actor stand, if it has any.
fn use_marks(world: &World, target: Entity) -> Vec<Vec3> {
    let (Some(marks), Some(transform)) = (
        world.get::<SceneryMarks>(target),
        world.get::<GlobalTransform>(target),
    ) else {
        return Vec::new();
    };
    let (_, rotation, base) = transform.to_scale_rotation_translation();
    marks.stands(USE_MARKS, base, rotation)
}

/// The one of `points` with the shortest route from the player, if there is a route to any.
fn nearest_by_route(world: &mut World, player: Entity, points: &[Vec3]) -> Option<Vec3> {
    let realm = world.get::<Actor>(player)?.realm;
    let from = world.get::<ActorMotion>(player)?.position;
    let radius = capsule(world.get(player), world.get(player)).radius;
    let mut nav = SystemState::<NavRoutes>::new(world);
    let routes = nav.get(world).ok()?;
    routes
        .nearest_stand(realm, from, points, 0.0, radius)
        .ok()
        .flatten()
}

/// Where the player stands beside an actor parked in a fixture, or on his way into one, no more
/// than `most` from him: the nearest place to them that a route reaches, off the marks he gets out
/// by, with no wall between. `None` if there is none, or he is not parked.
fn stand_beside_parked(
    world: &mut World,
    player: Entity,
    target: Entity,
    most: f32,
) -> Option<Vec3> {
    let parking = world.get::<ActorParking>(target)?;
    if parking.leaving {
        return None;
    }
    let (mark, exits) = (parking.mark, parking.exits.clone());
    let realm = world.get::<Actor>(player)?.realm;
    let from = world.get::<ActorMotion>(player)?.position;
    let radius = |actor| capsule(world.get(actor), world.get(actor)).radius;
    let clearance = radius(player) + radius(target) + AURA_GAP;
    let physics = world.get::<RealmPhysics>(realm)?;
    let mut places: Vec<Vec3> = rings(mark)
        .filter(|&place| (clearance..=most).contains(&place.distance(mark)))
        .filter(|&place| clear_of(place, &exits, clearance))
        .filter(|&place| !wall_between(physics, mark, place))
        .collect();
    places.sort_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    let mut nav = SystemState::<NavRoutes>::new(world);
    let grounded: Vec<Vec3> = {
        let routes = nav.get(world).ok()?;
        places
            .into_iter()
            .filter_map(|place| routes.ground_at(realm, place).ok()?)
            .filter(|place| (place.y - mark.y).abs() < SAME_FLOOR)
            .collect()
    };
    // Nearest first, so that one search is usually enough.
    grounded
        .into_iter()
        .find(|&place| nearest_by_route(world, player, &[place]).is_some())
}

/// Whether one standing at `place` leaves all of `exits` free, by `clearance`.
fn clear_of(place: Vec3, exits: &[Vec3], clearance: f32) -> bool {
    exits
        .iter()
        .all(|exit| exit.xz().distance(place.xz()) >= clearance)
}

fn wall_between(physics: &RealmPhysics, from: Vec3, to: Vec3) -> bool {
    let way = (to - from).with_y(0.0);
    let ray = Ray::new(
        (from + Vec3::Y * WALL_CHECK_HEIGHT).to_rapier(),
        way.normalize_or_zero().to_rapier(),
    );
    let walls = group_filter(collision_groups::WALL);
    physics
        .world()
        .cast_ray(&ray, way.length(), true, walls)
        .is_some()
}

/// Where `target` is for the player: an actor by his body, anything else by its colliders, since
/// its origin may be far from them, as a signpost's is, or by its origin if it has none.
fn target_place(world: &World, player: Entity, target: Entity) -> Option<TargetPlace> {
    let from = world.get::<ActorMotion>(player)?.position;
    if let Some(motion) = world.get::<ActorMotion>(target) {
        let same_floor = (motion.position.y - from.y).abs() < SAME_FLOOR;
        return Some(TargetPlace {
            center: motion.position,
            nearest: motion.position,
            gap: gap_between(world, player, target)
                .filter(|_| same_floor)
                .unwrap_or(f32::INFINITY),
        });
    }
    let realm = world.get::<Actor>(player)?.realm;
    // From the middle of the player, so that what hangs on a wall is nearest where it is level.
    let shape = capsule(world.get(player), world.get(player));
    let middle = from + Vec3::Y * (shape.half_height() + shape.radius);
    let mut nearest: Option<Vec3> = None;
    let mut bounds: Option<(Vec3, Vec3)> = None;
    if let Some(physics) = world.get::<RealmPhysics>(realm) {
        let colliders = physics.world().colliders.iter();
        for (_, collider) in colliders.filter(|(_, collider)| owner(collider) == Some(target)) {
            let point = collider
                .shape()
                .project_point(collider.position(), middle.to_rapier(), true)
                .point
                .to_bevy();
            if nearest.is_none_or(|best| point.distance(middle) < best.distance(middle)) {
                nearest = Some(point);
            }
            let aabb = collider.compute_aabb();
            let (low, high) = (aabb.mins.to_bevy(), aabb.maxs.to_bevy());
            bounds = Some(bounds.map_or((low, high), |(l, h)| (l.min(low), h.max(high))));
        }
    }
    let origin = world.get::<GlobalTransform>(target)?.translation();
    let nearest = nearest.unwrap_or(origin);
    let in_height = (-SAME_FLOOR..REACH_UP).contains(&(nearest.y - from.y));
    Some(TargetPlace {
        center: bounds.map_or(origin, |(low, high)| (low + high) * 0.5),
        nearest,
        gap: if in_height {
            nearest.xz().distance(from.xz())
        } else {
            f32::INFINITY
        },
    })
}

/// Leaving play, the player no longer means to do what they clicked.
pub(crate) fn forget_interaction_approach(
    mut commands: Commands,
    approaches: Query<Entity, With<InteractionApproach>>,
) {
    for player in &approaches {
        commands.entity(player).remove::<InteractionApproach>();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures_lite::future::block_on;
    use panoply_exemplar::{
        add_interaction_fields, Exemplar, InstanceAspects, ScriptedAspect, UpdateAspects,
    };
    use panoply_saga::{compile_module, NoImports, SagaHostBuilder, SagaPlugin};
    use rapier3d::prelude::{
        ColliderBuilder, Group, InteractionGroups, InteractionTestMode, RigidBodyBuilder,
    };

    use super::*;
    use crate::CombatClock;

    const LEVER: &str = r#"
        aspect Lever for Fixture {
            state on: bool = false,
            interaction pull {
                caption: "Pull", gesture: "StandPoint", when: !on, perform: { on = true },
            }
        }
    "#;

    /// A player at the origin, facing +z, and a lever 5 m east, used from either side of it.
    struct Fixture {
        world: World,
        player: Entity,
        lever: Entity,
    }

    /// The lever's near mark.
    const NEAR_MARK: Vec3 = Vec3::new(4.2, 0.0, 0.0);

    impl Fixture {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((AssetPlugin::default(), SagaPlugin))
                .init_asset::<Exemplar>()
                .init_resource::<CombatClock>();
            let mut builder = app.world_mut().resource_mut::<SagaHostBuilder>();
            add_interaction_fields(&mut builder.0);
            app.finish();
            let mut world = std::mem::take(app.world_mut());
            let host = world.resource::<SagaHost>().clone();
            let module = block_on(compile_module(
                "scripts/lever.saga",
                LEVER,
                host.get(),
                &mut NoImports,
            ))
            .unwrap()
            .share();
            let registry = bevy::reflect::TypeRegistry::new();
            let aspect = ScriptedAspect::new(&module.aspects()[0], &registry).unwrap();
            let realm = world.spawn_empty().id();
            let player = world
                .spawn((
                    Actor {
                        exemplar: Handle::default(),
                        realm,
                    },
                    PlayerActor,
                    ActorMotion::standing_at(Vec3::ZERO, 0.0),
                ))
                .id();
            let marks = vec![Vec3::new(0.8, 0.0, 0.0), Vec3::new(-0.8, 0.0, 0.0)];
            let lever = world
                .spawn((
                    GlobalTransform::from_xyz(5.0, 0.0, 0.0),
                    SceneryMarks([(USE_MARKS.to_owned(), marks)].into()),
                    InstanceAspects(vec![Arc::new(aspect)]),
                ))
                .id();
            UpdateAspects {
                exemplar: Handle::default(),
                finish: (),
            }
            .apply(world.entity_mut(lever));
            Self {
                world,
                player,
                lever,
            }
        }

        fn click(&mut self) {
            let interaction = offered(&self.world, self.lever).expect("nothing offered");
            approach_to_interact(&mut self.world, self.lever, interaction);
        }

        fn follow(&mut self) {
            follow_interaction_approach(&mut self.world);
            self.world.flush();
        }

        fn get<C: Component + Clone>(&self) -> Option<C> {
            self.world.get::<C>(self.player).cloned()
        }

        /// Ends the player's walk with them at `at`.
        fn end_walk(&mut self, at: Vec3) {
            let mut player = self.world.entity_mut(self.player);
            player.remove::<RouteTo>();
            player.get_mut::<ActorMotion>().unwrap().position = at;
        }

        fn pulled(&self) -> bool {
            offered(&self.world, self.lever).is_none()
        }
    }

    #[test]
    fn a_click_walks_to_the_near_mark_turns_and_performs() {
        let mut fixture = Fixture::new();
        fixture.click();
        let route = fixture.get::<RouteTo>().expect("no route");
        assert!(route.goal.distance(NEAR_MARK) < 1e-3, "{route:?}");
        fixture.follow();
        assert!(!fixture.pulled(), "pulled from afar");

        fixture.end_walk(NEAR_MARK);
        fixture.follow();
        let turn = fixture.get::<TurnTo>().expect("no turn");
        assert!((turn.heading - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        fixture.follow();
        assert!(!fixture.pulled(), "pulled before facing it");

        let mut player = fixture.world.entity_mut(fixture.player);
        player.remove::<TurnTo>();
        player.get_mut::<ActorMotion>().unwrap().facing = turn.heading;
        fixture.follow();
        assert!(fixture.pulled());
        assert_eq!(fixture.get::<PlayClip>().unwrap().clip, "StandPoint");
        assert!(fixture.get::<InteractionApproach>().is_none());
    }

    #[test]
    fn a_step_from_a_mark_the_player_goes_straight_to_it_unless_something_is_between() {
        for blocked in [false, true] {
            let mut fixture = Fixture::new();
            let mut physics = RealmPhysics::default();
            if blocked {
                let body = physics.insert_body(RigidBodyBuilder::fixed().build());
                let post = ColliderBuilder::cuboid(0.1, 1.0, 0.1)
                    .translation(Vec3::new(3.6, 1.0, 0.0).to_rapier())
                    .collision_groups(InteractionGroups::new(
                        collision_groups::FIXTURE,
                        Group::ALL,
                        InteractionTestMode::And,
                    ));
                physics.insert_collider(body, post.build());
                physics.step(1.0 / 64.0);
            }
            let realm = fixture.world.get::<Actor>(fixture.player).unwrap().realm;
            fixture.world.entity_mut(realm).insert(physics);
            fixture.end_walk(NEAR_MARK - Vec3::X * 1.2);
            fixture.click();
            assert!(fixture.get::<RouteTo>().unwrap().end_facing.is_some());
            let way = fixture.get::<TravelTo>().map(|travel| travel.waypoints);
            assert_eq!(way.is_none(), blocked, "{way:?}");
            assert_eq!(fixture.get::<PlannedRoute>().is_none(), blocked);
        }
    }

    #[test]
    fn what_ends_the_walk_short_of_the_place_or_replaces_it_gives_up() {
        let mut fixture = Fixture::new();
        fixture.click();
        fixture.end_walk(Vec3::new(2.0, 0.0, 0.0));
        fixture.follow();
        assert!(fixture.get::<InteractionApproach>().is_none());

        // A click on the ground, whose route goes on.
        fixture.click();
        let elsewhere = RouteTo::new(Vec3::Z, 0.2, 3.0);
        let player = fixture.player;
        fixture.world.entity_mut(player).insert(elsewhere.clone());
        fixture.follow();
        assert!(fixture.get::<InteractionApproach>().is_none());
        assert_eq!(fixture.get::<RouteTo>(), Some(elsewhere));

        // The lever pulled by someone else.
        fixture.click();
        let interaction = offered(&fixture.world, fixture.lever).unwrap();
        let host = fixture.world.resource::<SagaHost>().clone();
        interaction.perform(&mut fixture.world, host.get(), fixture.lever);
        fixture.follow();
        assert!(fixture.get::<InteractionApproach>().is_none());
        assert!(fixture.get::<RouteTo>().is_none());
    }

    #[test]
    fn without_marks_the_walk_ends_within_reach() {
        let mut fixture = Fixture::new();
        let lever = fixture.lever;
        fixture.world.entity_mut(lever).remove::<SceneryMarks>();
        fixture.click();
        let route = fixture.get::<RouteTo>().expect("no route");
        assert_eq!((route.goal, route.reach), (Vec3::X * 5.0, 0.75));
        // Within the default 1.5 m already, there is no walk.
        fixture.end_walk(Vec3::X * 3.6);
        fixture.click();
        assert!(fixture.get::<RouteTo>().is_none());
        assert!(fixture.get::<TurnTo>().is_some());
    }

    #[test]
    fn one_on_another_floor_is_out_of_reach() {
        let mut fixture = Fixture::new();
        let lever = fixture.lever;
        fixture
            .world
            .entity_mut(lever)
            .remove::<SceneryMarks>()
            .insert(GlobalTransform::from_xyz(0.5, 3.0, 0.0));
        let place = target_place(&fixture.world, fixture.player, lever).unwrap();
        assert_eq!(place.gap, f32::INFINITY);
    }

    #[test]
    fn a_place_on_a_way_out_is_not_clear() {
        let exits = [Vec3::X, Vec3::NEG_X];
        assert!(!clear_of(Vec3::new(1.0, 0.0, 0.3), &exits, 0.5));
        assert!(clear_of(Vec3::Z, &exits, 0.5));
    }
}
