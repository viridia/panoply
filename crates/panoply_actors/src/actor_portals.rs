//! The player's actor through portals (R31).

use bevy::{app::Propagate, prelude::*};
use panoply_core::{Realm, Viewpoint};
use panoply_portals::PortalCrossings;

use crate::{
    actor_physics::capsule, Actor, ActorMotion, ActorParking, ActorResting, ActorScale,
    CollisionSize, PlayerActor, RouteTo, TravelTo,
};

/// Moves the player through a portal their last tick's step passed through, and the view with
/// them. Their facing, speed and fall carry on, since a portal does not turn. A route ends, its
/// points being on the near side. After `move_actors`, and before the actor's collider is placed;
/// from the next tick, the far realm is the one that steps.
pub(crate) fn cross_portals(
    mut commands: Commands,
    mut viewpoint: ResMut<Viewpoint>,
    mut players: Query<
        (
            Entity,
            &mut Actor,
            &mut ActorMotion,
            Option<&CollisionSize>,
            Option<&ActorScale>,
        ),
        (With<PlayerActor>, Without<ActorParking>),
    >,
    portals: PortalCrossings,
    realms: Query<&Realm>,
) {
    let Ok((entity, mut actor, mut motion, size, scale)) = players.single_mut() else {
        return;
    };
    let shape = capsule(size, scale);
    // An aperture may stand off the ground, so what passes through it is the body's middle.
    let middle = Vec3::Y * (shape.half_height() + shape.radius);
    let Some(crossing) = portals.crossing(
        actor.realm,
        motion.previous + middle,
        motion.position + middle,
    ) else {
        return;
    };
    let Ok(realm) = realms.get(crossing.realm) else {
        return;
    };
    // Both ends of the tick, so the actor is drawn moving on rather than across the world.
    let moved = crossing.offset + crossing.correction;
    motion.previous += moved;
    motion.position += moved;
    motion.stalled_from += moved;
    motion.last_stood = motion.position;
    actor.realm = crossing.realm;
    commands
        .entity(entity)
        .remove::<(ActorResting, TravelTo, RouteTo)>()
        .insert(Propagate(realm.layer.clone()));
    // Without the correction, which the view makes up as it trails, so the scenery does not jump.
    viewpoint.carry(crossing.realm, crossing.offset);
}

#[cfg(test)]
mod tests {
    use bevy::{camera::visibility::RenderLayers, ecs::system::RunSystemOnce};
    use panoply_portals::{Portal, PortalTarget};

    use super::*;

    fn realm(index: usize, name: &str) -> Realm {
        Realm {
            layer_index: index,
            layer: RenderLayers::layer(index),
            name: name.to_string(),
            lighting: default(),
            parcel_bounds: default(),
            precinct_bounds: default(),
        }
    }

    /// The player and the view cross together, keeping their places relative to each other, and the
    /// player's motion carries on.
    #[test]
    fn the_player_and_the_view_cross_together() {
        let mut world = World::new();
        let near = world.spawn(realm(1, "near")).id();
        let far = world.spawn(realm(2, "far")).id();
        world.spawn((
            Portal {
                size: Vec2::new(1.8, 1.6),
                offset: Vec3::Y * 0.8,
                ..default()
            },
            PortalTarget {
                realm: "far".to_string(),
                pos: Vec3::new(100., 5., 0.),
            },
            GlobalTransform::IDENTITY,
            RenderLayers::layer(1),
        ));
        let position = Vec3::new(0.02, 0., 0.);
        let previous = Vec3::new(-0.02, 0., 0.);
        let player = world
            .spawn((
                PlayerActor,
                Actor {
                    exemplar: default(),
                    realm: near,
                },
                ActorMotion {
                    previous,
                    grounded: true,
                    vertical_speed: -1.,
                    ..ActorMotion::standing_at(position, 1.5)
                },
                TravelTo::to(Vec3::X * 5., 1.5),
            ))
            .id();
        let trailing = Vec3::new(-0.5, 1.5, 0.);
        world.insert_resource(Viewpoint {
            realm: Some(near),
            follow: Some(player),
            position: position + trailing,
            azimuth: 1.,
            ..default()
        });

        world.run_system_once(cross_portals).unwrap();

        let offset = Vec3::new(100., 5., 0.);
        let motion = world.get::<ActorMotion>(player).unwrap();
        assert!(motion.position.distance(position + offset) < 1e-3);
        assert!(motion.previous.distance(previous + offset) < 1e-3);
        assert_eq!(motion.last_stood, motion.position);
        assert_eq!(motion.facing, 1.5);
        assert_eq!(motion.vertical_speed, -1.);
        assert!(motion.grounded);
        let view = world.resource::<Viewpoint>();
        assert_eq!((view.realm, view.azimuth), (Some(far), 1.));
        assert!((view.position - motion.position).distance(trailing) < 1e-3);
        assert_eq!(world.get::<Actor>(player).unwrap().realm, far);
        let layers = world.get::<Propagate<RenderLayers>>(player).unwrap();
        assert_eq!(layers.0, RenderLayers::layer(2));
        assert!(!world.entity(player).contains::<TravelTo>());

        // Its step now lies in the far realm, which has no portal, so it stays.
        world.run_system_once(cross_portals).unwrap();
        assert_eq!(world.get::<Actor>(player).unwrap().realm, far);
    }
}
