//! Picking an actor by its bones ([`PickBones`]), where the animation has them: a body too long for
//! its capsule to cover. [`pick_world`](crate::world_pick::pick_world) casts this beside its
//! collider ray and takes the nearer hit, so a wall still hides what is behind it.

use bevy::{ecs::system::SystemParam, mesh::skinning::SkinnedMesh, prelude::*};
use panoply_core::{ToBevy, ToRapier};
use rapier3d::{
    parry::query::RayCast,
    prelude::{Capsule, Ray},
};

use crate::{actor_aspect::PickBones, Actor, ActorScale};

/// A bone at the end of a chain has no joint to say where it stops, so it is taken to be this much
/// of the length of the one it grows from.
const LAST_BONE: f32 = 0.5;

/// Casts rays at the bones of the actors picked by them.
#[derive(SystemParam)]
pub(crate) struct BonePick<'w, 's> {
    actors: Query<
        'w,
        's,
        (
            Entity,
            &'static Actor,
            &'static PickBones,
            Option<&'static ActorScale>,
        ),
    >,
    children: Query<'w, 's, &'static Children>,
    skins: Query<'w, 's, &'static SkinnedMesh>,
    parents: Query<'w, 's, &'static ChildOf>,
    transforms: Query<'w, 's, &'static GlobalTransform>,
}

impl BonePick<'_, '_> {
    /// The nearest bone along `ray`, within `range`, of an actor in `realm` that `shown` accepts:
    /// the actor, how far along the ray it was hit, and the normal there.
    pub(crate) fn pick(
        &self,
        ray: Ray3d,
        range: f32,
        realm: Entity,
        shown: impl Fn(Entity) -> bool,
    ) -> Option<(Entity, f32, Vec3)> {
        self.actors
            .iter()
            .filter(|(entity, actor, ..)| actor.realm == realm && shown(*entity))
            .filter_map(|(entity, _, bones, scale)| {
                let radius = bones.radius * scale.map_or(1.0, |scale| scale.0);
                let (distance, normal) = self
                    .bones(entity)
                    .into_iter()
                    .filter_map(|(from, to)| hit_bone(ray, range, from, to, radius))
                    .min_by(|a, b| a.0.total_cmp(&b.0))?;
                Some((entity, distance, normal))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Both ends of each of `actor`'s bones: from each joint of its skin to the one it grows from,
    /// and on past the last of each chain.
    fn bones(&self, actor: Entity) -> Vec<(Vec3, Vec3)> {
        let Some(skin) = self
            .children
            .iter_descendants(actor)
            .find_map(|entity| self.skins.get(entity).ok())
        else {
            return Vec::new();
        };
        let at = |joint| self.transforms.get(joint).ok().map(|at| at.translation());
        let grows_from = |joint| {
            let parent = self.parents.get(joint).ok()?.parent();
            skin.joints.contains(&parent).then_some(parent)
        };
        let mut bones = Vec::new();
        for &joint in &skin.joints {
            let Some((from, to)) = grows_from(joint).and_then(at).zip(at(joint)) else {
                continue;
            };
            bones.push((from, to));
            if !skin
                .joints
                .iter()
                .any(|&other| grows_from(other) == Some(joint))
            {
                bones.push((to, to + (to - from) * LAST_BONE));
            }
        }
        bones
    }
}

/// Where `ray` meets a bone `radius` thick, within `range`: how far along it, and the normal there.
fn hit_bone(ray: Ray3d, range: f32, from: Vec3, to: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    let bone = Capsule::new(from.to_rapier(), to.to_rapier(), radius);
    let ray = Ray::new(ray.origin.to_rapier(), ray.direction.to_rapier());
    let hit = bone.cast_local_ray_and_get_normal(&ray, range, true)?;
    Some((hit.time_of_impact, hit.normal.to_bevy()))
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::SystemState;

    use super::*;

    /// Straight down on (`x`, `z`), from 10 m up.
    fn down_on(x: f32, z: f32) -> Ray3d {
        Ray3d::new(Vec3::new(x, 10.0, z), Dir3::NEG_Y)
    }

    #[test]
    fn an_actor_is_picked_along_its_bones() {
        let mut world = World::new();
        let realm = world.spawn_empty().id();
        // A chain of three joints, a meter apart, trailing behind the actor.
        let at = |z| GlobalTransform::from_translation(Vec3::new(0.0, 0.0, z));
        let joints: Vec<Entity> = [-1.0, -2.0, -3.0].map(|z| world.spawn(at(z)).id()).into();
        world.entity_mut(joints[0]).add_child(joints[1]);
        world.entity_mut(joints[1]).add_child(joints[2]);
        let skin = world
            .spawn(SkinnedMesh {
                joints: joints.clone(),
                ..default()
            })
            .id();
        let actor = world
            .spawn((
                Actor {
                    realm,
                    exemplar: Handle::default(),
                },
                PickBones { radius: 0.2 },
            ))
            .add_children(&[joints[0], skin])
            .id();
        let mut state = SystemState::<BonePick>::new(&mut world);
        let mut pick = |ray, realm, shown: bool| {
            let bones = state.get(&world).unwrap();
            bones.pick(ray, 50.0, realm, |_| shown)
        };

        let (picked, distance, normal) = pick(down_on(0.1, -2.5), realm, true).unwrap();
        assert_eq!(picked, actor);
        assert!((distance - 9.83).abs() < 0.01, "{distance}");
        assert!(normal.y > 0.8, "{normal}");
        // Past the last joint, but not far past it.
        assert!(pick(down_on(0.0, -3.4), realm, true).is_some());
        assert!(pick(down_on(0.0, -4.0), realm, true).is_none());
        assert!(pick(down_on(0.3, -2.5), realm, true).is_none(), "beside it");
        assert!(pick(down_on(0.1, -2.5), realm, false).is_none(), "hidden");
        assert!(
            pick(down_on(0.1, -2.5), actor, true).is_none(),
            "in another realm"
        );
    }
}
